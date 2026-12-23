use std::str::FromStr;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn m(s: &str) -> Money {
    Money::from_str(s).unwrap()
}

fn d(s: &str) -> Date {
    Date::from_str(s).unwrap()
}

fn eval_graph(setup: impl FnOnce(&mut Graph)) -> (Graph, InterviewRegistry) {
    static BASE_TEMPLATE: std::sync::OnceLock<(Graph, InterviewRegistry)> =
        std::sync::OnceLock::new();
    let (mut g, reg) = BASE_TEMPLATE
        .get_or_init(|| {
            let mut g = Graph::new();
            let mut reg = InterviewRegistry::new();
            g.register_batch(|graph| t4a_fed_2026::register(graph, &mut reg))
                .expect("register 2026 rules");
            (g, reg)
        })
        .clone();
    setup(&mut g);
    g.recompute_all();
    let derived = g.derived_defs();
    let input_keys: Vec<String> = g
        .values()
        .iter()
        .filter(|(k, v)| !v.is_absent() && !derived.contains_key(*k))
        .map(|(k, _)| k.clone())
        .collect();
    let unread = reg.unread_fact_errors(&g, input_keys.iter());
    assert!(
        unread.is_empty(),
        "unexpected unread fact errors: {unread:?}"
    );
    (g, reg)
}

fn assert_money(g: &Graph, id: &str, expected: &str) {
    assert_eq!(
        g.get_value(id).as_money(),
        Some(m(expected)),
        "line {id} got {:?}, expected {}",
        g.get_value(id),
        expected
    );
}

fn has_diag_containing(g: &Graph, severity: Severity, needle: &str) -> bool {
    g.get_diagnostics().iter().any(|d| {
        d.severity == severity && d.message.to_lowercase().contains(&needle.to_lowercase())
    })
}

#[test]
fn f8995a_worked_example_mfj_phasein_and_above_ceiling() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-10")));
        g.set_value("us.spouse.dob", Value::Date(d("1982-06-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("495700")));
        g.set_value("us.f8995a.biz.0.qbi_input", Value::Money(m("100000")));
        g.set_value("us.f8995a.biz.0.is_sstb", Value::Bool(false));
        g.set_value("us.f8995a.biz.0.w2_wages", Value::Money(m("20000")));
        g.set_value("us.f8995a.biz.0.ubia", Value::Money(m("0")));
    });

    assert_eq!(g.get_value("us.f8995a.active").as_bool(), Some(true));
    assert_money(&g, "us.f8995a.l33", "463500");
    assert_money(&g, "us.f8995a.biz.0.l3", "20000");
    assert_money(&g, "us.f8995a.biz.0.l5", "10000");
    assert_money(&g, "us.f8995a.biz.0.l9", "5000");
    assert_money(&g, "us.f8995a.biz.0.l10", "10000");
    assert_money(&g, "us.f8995a.biz.0.l11", "10000");
    assert_money(&g, "us.f8995a.biz.0.l12", "16000");
    assert_money(&g, "us.f8995a.biz.0.l13", "16000");
    assert_money(&g, "us.f8995a.biz.0.l15", "16000");
    assert_money(&g, "us.f8995a.l16", "16000");
    assert_money(&g, "us.f8995a.l32", "16000");
    assert_money(&g, "us.f8995a.l36", "92700");
    assert_money(&g, "us.f8995a.l41", "16000");
    assert_money(&g, "us.f8995.l15", "16000");
    assert_money(&g, "us.f1040.l13a", "16000");

    // Above full ceiling ($403,500 Single ceiling = $201,750 + $75,000 + ... -> TI $300k Single > $276,750)
    // Test 25% W-2 + 2.5% UBIA vs 50% W-2 when UBIA dominates.
    let (g_ubia, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-10")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("350000")));
        g.set_value("us.f8995a.biz.0.qbi_input", Value::Money(m("100000")));
        g.set_value("us.f8995a.biz.0.is_sstb", Value::Bool(false));
        g.set_value("us.f8995a.biz.0.w2_wages", Value::Money(m("10000")));
        g.set_value("us.f8995a.biz.0.ubia", Value::Money(m("400000")));
    });
    // 50% W-2 = $5,000; 25% W-2 + 2.5% UBIA = $2,500 + $10,000 = $12,500.
    assert_money(&g_ubia, "us.f8995a.biz.0.l10", "12500");
    assert_money(&g_ubia, "us.f8995a.l41", "12500");
}

#[test]
fn f8995a_sstb_schc_loss_netting_400_active_min_reit_and_boundaries() {
    // 1) SSTB phase-in vs full elimination above ceiling
    // Threshold Single = $201,750, range = $75,000 -> halfway at TI = $239,250 (+ $16,100 std ded = $255,350 W-2).
    let (g_sstb_mid, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("255350")));
        g.set_value("us.f8995a.biz.0.qbi_input", Value::Money(m("100000")));
        g.set_value("us.f8995a.biz.0.is_sstb", Value::Bool(true));
        g.set_value("us.f8995a.biz.0.w2_wages", Value::Money(m("80000")));
        g.set_value("us.f8995a.biz.0.ubia", Value::Money(m("0")));
    });
    // App pct = 50% -> QBI=$50,000 (20%=$10,000), W-2=$40,000 (50%=$20,000); phase-in excess=0 so l26 = $10,000.
    assert_money(&g_sstb_mid, "us.f8995a.biz.0.l2", "50000");
    assert_money(&g_sstb_mid, "us.f8995a.biz.0.l4", "40000");
    assert_money(&g_sstb_mid, "us.f8995a.l41", "10000");

    // Above SSTB ceiling ($201,750 + $75,000 = $276,750): zero SSTB QBI deduction, REIT/PTP still allowed + REIT loss carryforward
    let (g_sstb_hi, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("310000")));
        g.set_value("us.f8995a.biz.0.qbi_input", Value::Money(m("100000")));
        g.set_value("us.f8995a.biz.0.is_sstb", Value::Bool(true));
        g.set_value("us.f8995a.biz.0.w2_wages", Value::Money(m("80000")));
        g.set_value("us.f8995a.biz.0.is_active", Value::Bool(false));
        g.set_value("us.f8995a.reit_ptp", Value::Money(m("-3000")));
        g.set_value("us.f8995a.reit_prior_loss", Value::Money(m("-1200")));
    });
    assert_money(&g_sstb_hi, "us.f8995a.l41", "0");
    assert_money(&g_sstb_hi, "us.f8995a.l30", "0");
    assert_money(&g_sstb_hi, "us.f8995a.l42", "4200");

    // 2) Schedule C loss netting across multiple businesses + net carryforward
    let (g_loss, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("300000")));
        g.set_value("us.f8995a.biz.0.qbi_input", Value::Money(m("60000")));
        g.set_value("us.f8995a.biz.0.w2_wages", Value::Money(m("40000")));
        g.set_value("us.f8995a.biz.1.qbi_input", Value::Money(m("40000")));
        g.set_value("us.f8995a.biz.1.w2_wages", Value::Money(m("40000")));
        g.set_value("us.f8995a.biz.2.qbi_input", Value::Money(m("-50000")));
        g.set_value("us.f8995a.biz.2.w2_wages", Value::Money(m("30000")));
        g.set_value("us.f8995a.prior_loss", Value::Money(m("-10000")));
    });
    // Total negative pool = $60,000 against $60k + $40k = $100k -> 60% reduction:
    // biz 0 adjusted QBI = $60,000 - $36,000 = $24,000; biz 1 adjusted QBI = $40,000 - $24,000 = $16,000;
    // biz 2 QBI = $0 and W-2/UBIA zeroed; schc_l6_carryforward = $0.
    assert_money(&g_loss, "us.f8995a.biz.0.l2", "24000");
    assert_money(&g_loss, "us.f8995a.biz.1.l2", "16000");
    assert_money(&g_loss, "us.f8995a.biz.2.l2", "0");
    assert_money(&g_loss, "us.f8995a.biz.2.l4", "0");
    assert_money(&g_loss, "us.f8995a.schc_l6_carryforward", "0");
    assert_money(&g_loss, "us.f8995a.l41", "8000");

    // 3) OBBBA § 199A(i) $400 active QBI minimum when W-2/UBIA limit leaves regular deduction at $0 above ceiling
    let (g_min400, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("350000")));
        g.set_value("us.f8995a.biz.0.qbi_input", Value::Money(m("5000")));
        g.set_value("us.f8995a.biz.0.w2_wages", Value::Money(m("0")));
        g.set_value("us.f8995a.biz.0.ubia", Value::Money(m("0")));
        g.set_value("us.f8995a.biz.0.is_active", Value::Bool(true));
    });
    assert_money(&g_min400, "us.f8995a.l39", "0");
    assert_money(&g_min400, "us.f8995a.l40", "400");
    assert_money(&g_min400, "us.f8995a.l41", "400");

    // 4) Unsupported boundaries: Schedule B aggregation and Schedule D cooperative
    for (key, val, needle) in [
        (
            "us.f8995a.uses_aggregation",
            Value::Bool(true),
            "schedule b",
        ),
        (
            "us.f8995a.coop_reduction",
            Value::Money(m("500")),
            "schedule d",
        ),
    ] {
        let (g_b, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
            g.set_value(key, val);
        });
        assert!(has_diag_containing(&g_b, Severity::Unsupported, needle));
    }
}

#[test]
fn f8615_worked_example_support_itemized_siblings_and_boundaries() {
    // 1) Worked example from spec Section 2.3
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("2012-05-01")));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.f8615.parent_taxable_income", Value::Money(m("100000")));
        g.set_value("us.f8615.parent_filing_status", Value::Enum("mfj".into()));
    });
    assert_eq!(g.get_value("us.f8615.required").as_bool(), Some(true));
    assert_money(&g, "us.f1040.l15", "8650");
    assert_money(&g, "us.f8615.l1", "10000");
    assert_money(&g, "us.f8615.l2", "2700");
    assert_money(&g, "us.f8615.l3", "7300");
    assert_money(&g, "us.f8615.l5", "7300");
    assert_money(&g, "us.f8615.l8", "107300");
    assert_money(&g, "us.f8615.l9", "13030");
    assert_money(&g, "us.f8615.l10", "11504");
    assert_money(&g, "us.f8615.l11", "1526");
    assert_money(&g, "us.f8615.l13", "1526");
    assert_money(&g, "us.f8615.l14", "1350");
    assert_money(&g, "us.f8615.l15", "135");
    assert_money(&g, "us.f8615.l16", "1661");
    assert_money(&g, "us.f8615.l17", "865");
    assert_money(&g, "us.f8615.l18", "1661");
    assert_money(&g, "us.f1040.l16", "1661");

    // 2) Full-time student age 20: earned <= 1/2 support -> Form 8615 applies; if earned > 1/2 support -> exempt
    let (g_student_applies, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("2006-05-01")));
        g.set_value("us.taxpayer.is_full_time_student", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("5000")));
        g.set_value("us.f8615.total_support", Value::Money(m("15000")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("4000")));
        g.set_value("us.f8615.parent_taxable_income", Value::Money(m("100000")));
        g.set_value("us.f8615.parent_filing_status", Value::Enum("mfj".into()));
    });
    assert_eq!(
        g_student_applies.get_value("us.f8615.required").as_bool(),
        Some(true)
    );

    let (g_student_exempt, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("2006-05-01")));
        g.set_value("us.taxpayer.is_full_time_student", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("10000")));
        g.set_value("us.f8615.total_support", Value::Money(m("15000")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("4000")));
    });
    assert_eq!(
        g_student_exempt.get_value("us.f8615.required").as_bool(),
        Some(false)
    );

    // 3) Line 2 $1,350 + directly connected itemized when itemizing, plus sibling allocation + both_parents_deceased
    let (g_sib, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("2012-05-01")));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.1099-int.0.box1", Value::Money(m("40000")));
        g.set_value("us.scha.medical_expenses", Value::Money(m("25000")));
        g.set_value(
            "us.f8615.directly_connected_itemized",
            Value::Money(m("2000")),
        );
        g.set_value("us.f8615.sibling_line5_total", Value::Money(m("6650")));
        g.set_value("us.f8615.parent_taxable_income", Value::Money(m("100000")));
        g.set_value("us.f8615.parent_filing_status", Value::Enum("mfj".into()));
    });
    // Line 2 = max($2,700, $1,350 + $2,000) = $3,350; Line 3 = $40,000 - $3,350 = $36,650;
    // Schedule A = $25,000 - $3,000 = $22,000 -> Line 4 = $40,000 - $22,000 = $18,000;
    // Line 5 = min($36,650, $18,000) = $18,000; l12a = $18,000 + $6,650 = $24,650.
    assert_money(&g_sib, "us.f8615.l2", "3350");
    assert_money(&g_sib, "us.f8615.l7", "6650");
    assert_money(&g_sib, "us.f8615.l12a", "24650");

    let (g_dec, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("2012-05-01")));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.f8615.both_parents_deceased", Value::Bool(true));
    });
    assert_eq!(g_dec.get_value("us.f8615.required").as_bool(), Some(false));

    // 4) QDCG boundary
    let (g_qdcg, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("2012-05-01")));
        g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.f8615.parent_taxable_income", Value::Money(m("100000")));
        g.set_value("us.f8615.parent_filing_status", Value::Enum("mfj".into()));
        g.set_value("us.f8615.parent_qdcg", Value::Money(m("5000")));
    });
    assert!(has_diag_containing(
        &g_qdcg,
        Severity::Unsupported,
        "form 8615"
    ));
}

#[test]
fn f2555_worked_example_proration_housing_deduction_and_interactions() {
    // 1) Full-year worked example from spec Section 3.3
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-08-20")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("160000")));
        g.set_value("us.f2555.qualifies_test", Value::Bool(true));
        g.set_value("us.f2555.qualifying_days", Value::Integer(365));
        g.set_value("us.f2555.l19", Value::Money(m("160000")));
        g.set_value("us.f2555.claiming_housing", Value::Bool(true));
        g.set_value("us.f2555.l28", Value::Money(m("30000")));
        g.set_value("us.f2555.l34", Value::Money(m("160000")));
    });
    assert_eq!(g.get_value("us.f2555.filed").as_bool(), Some(true));
    assert_money(&g, "us.f2555.l29b", "39870");
    assert_money(&g, "us.f2555.l32", "21264");
    assert_money(&g, "us.f2555.l36", "8736");
    assert_money(&g, "us.f2555.l40", "132900");
    assert_money(&g, "us.f2555.l42", "132900");
    assert_money(&g, "us.f2555.l45", "141636");
    assert_money(&g, "us.sch1.l8d", "-141636");
    assert_money(&g, "us.f1040.l9", "18364");
    assert_money(&g, "us.f1040.l15", "2264");
    assert_money(&g, "us.f2555.feiw_tax", "543");
    assert_money(&g, "us.f1040.l16", "543");

    // 2) Partial-year proration (276 qualifying days) + self-employed Part IX housing deduction + carryover
    let (g_se, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-08-20")));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("150000")));
        g.set_value("us.f2555.qualifies_test", Value::Bool(true));
        g.set_value("us.f2555.qualifying_days", Value::Integer(276));
        g.set_value("us.f2555.l20a", Value::Money(m("150000")));
        g.set_value("us.f2555.claiming_housing", Value::Bool(true));
        g.set_value("us.f2555.l28", Value::Money(m("40000")));
        g.set_value("us.f2555.l34", Value::Money(m("0")));
        g.set_value("us.f2555.l49_prior_carryover", Value::Money(m("10000")));
    });
    // 276/365 = 0.7562; l40 = $132,900 * 0.7562 = $100,499;
    // l29b = $109.23 * 276 = $30,147.48; l32 = round($58.26 * 276) = $16,080;
    // l33 = $30,147.48 - $16,080 = $14,067.48; l36 = $0 -> l42 = $100,499 -> l46 = $14,067.48, l47 = $49,501 ->
    // l48 = $14,067.48, l49 = $10,000 -> l50 = $24,067.48 -> sch1.l24j
    assert_money(&g_se, "us.f2555.l29b", "30147");
    assert_money(&g_se, "us.f2555.l32", "16080");
    assert_money(&g_se, "us.f2555.l40", "100499");
    assert_money(&g_se, "us.f2555.l48", "14067");
    assert_money(&g_se, "us.f2555.l49", "10000");
    assert_money(&g_se, "us.f2555.l50", "24067");
    assert_money(&g_se, "us.sch1.l24j", "24067");

    // 3) Cross-form disallowances: EIC and Schedule 8812 ACTC both forced to $0 when Form 2555 is filed
    let (g_disallowed, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-08-20")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.person.0.first_name", Value::Text("Child".into()));
        g.set_value("us.person.0.dob", Value::Date(d("2020-01-01")));
        g.set_value("us.person.0.relationship", Value::Enum("son".into()));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.0.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("20000")));
        g.set_value("us.f2555.l19", Value::Money(m("15000")));
    });
    assert_eq!(
        g_disallowed.get_value("us.f2555.filed").as_bool(),
        Some(true)
    );
    assert_money(&g_disallowed, "us.eic.credit", "0");
    assert_money(&g_disallowed, "us.sch8812.l27", "0");

    // 4) AMT FEITW boundary (positive AMT tax with Form 2555)
    let (g_amt, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-08-20")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("250000")));
        g.set_value("us.f2555.l19", Value::Money(m("120000")));
        g.set_value("us.amt.iso_spread", Value::Money(m("150000")));
    });
    assert!(has_diag_containing(
        &g_amt,
        Severity::Unsupported,
        "form 6251 line 7"
    ));
}

#[test]
fn phase7_graph_builds_without_cycles_or_baseline_errors() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1990-01-01")));
    });
    assert!(!has_diag_containing(&g, Severity::Error, "cycle"));
}

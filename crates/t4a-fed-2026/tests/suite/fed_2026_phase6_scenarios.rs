use std::str::FromStr;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};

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

fn assert_rate(g: &Graph, id: &str, expected: &str) {
    assert_eq!(
        g.get_value(id).as_rate(),
        Some(Rate::decimal(expected).unwrap()),
        "line {id} got {:?}, expected {}",
        g.get_value(id),
        expected
    );
}

fn assert_no_blocking_diags(g: &Graph) {
    let bad: Vec<_> = g
        .get_diagnostics()
        .into_iter()
        .filter(|diag| matches!(diag.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(bad.is_empty(), "unexpected blocking diagnostics: {bad:?}");
}

fn has_diag_containing(g: &Graph, severity: Severity, needle: &str) -> bool {
    g.get_diagnostics().into_iter().any(|diag| {
        diag.severity == severity
            && (diag.message.contains(needle) || diag.ids.iter().any(|id| id.contains(needle)))
    })
}

#[test]
fn graph_builds_without_cycles() {
    let mut g = Graph::new();
    let mut reg = InterviewRegistry::new();
    g.register_batch(|graph| t4a_fed_2026::register(graph, &mut reg))
        .expect("TY2026 graph builds without cycles");
    assert!(g.derived_defs().contains_key("us.f8839.l13"));
    assert!(
        g.derived_defs()
            .contains_key("us.f461.excess_business_loss")
    );
    assert!(g.derived_defs().contains_key("us.f8814.total_l15"));
}

#[test]
fn f8839_worked_example_and_carryforward() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("70000")));
        g.set_value("us.f8839.child.0.final_in_2026", Value::Bool(true));
        g.set_value(
            "us.f8839.child.0.qualified_expenses",
            Value::Money(m("20000")),
        );
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f8839.child.0.l6", "17670");
    assert_rate(&g, "us.f8839.l9", "0");
    assert_money(&g, "us.f8839.child.0.l11a", "17670");
    assert_money(&g, "us.f8839.l13", "5120");
    assert_money(&g, "us.f1040.l30", "5120");
    assert_money(&g, "us.f8839.l14", "12550");
    assert_money(&g, "us.f8839.l16", "12550");
    // Single $70,000 wages -> $53,900 taxable -> regular tax < $12,550, so nonrefundable absorbed up to l18
    let l18 = g.get_value("us.f1040.l18").as_money().unwrap();
    let l18a = g.get_value("us.f8839.l18a").as_money().unwrap();
    let l18b = g.get_value("us.f8839.l18b").as_money().unwrap();
    assert_eq!(l18a, l18);
    assert_eq!(l18a + l18b, m("12550"));
    assert_money(&g, "us.sch3.l6c", &l18a.to_string());
    assert_eq!(g.get_value("us.sch3a.required").as_bool(), Some(true));
    assert_money(&g, "us.sch3a.l8", "0");
}

#[test]
fn f8839_magi_phaseout_and_fifo_expiring_carryforward() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        // $285,080 MAGI -> $20,000 excess over $265,080 -> 0.5000 phaseout
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("285080")));
        g.set_value("us.f8839.child.0.final_in_2026", Value::Bool(true));
        g.set_value(
            "us.f8839.child.0.qualified_expenses",
            Value::Money(m("20000")),
        );
        g.set_value("us.f8839.cf_2021", Value::Money(m("5000")));
        g.set_value("us.f8839.cf_2024", Value::Money(m("2000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f8839.l8", "20000");
    assert_rate(&g, "us.f8839.l9", "0.5");
    assert_money(&g, "us.f8839.child.0.l10", "8835");
    assert_money(&g, "us.f8839.child.0.l11a", "8835");
    assert_money(&g, "us.f8839.l13", "5120");
    assert_money(&g, "us.f8839.l14", "3715");
    assert_money(&g, "us.f8839.l15", "7000");
    assert_money(&g, "us.f8839.l16", "10715");
    assert_money(&g, "us.f8839.l18a", "10715");
    assert_money(&g, "us.f8839.l18b", "0");

    // Low tax where 2021 carryforward partially expires unused after 5 years
    let (g2, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("20000")));
        g.set_value("us.f8839.cf_2021", Value::Money(m("3000")));
        g.set_value("us.f8839.cf_2024", Value::Money(m("1000")));
    });
    assert_no_blocking_diags(&g2);
    // $20k wages - $16.1k std ded = $3.9k taxable -> $390 tax
    assert_money(&g2, "us.f1040.l18", "390");
    assert_money(&g2, "us.f8839.l18a", "390");
    // $2,610 of cf_2021 expires; only $1,000 cf_2024 carries forward
    assert_money(&g2, "us.f8839.l18b", "1000");
}

#[test]
fn f8839_w2_code_t_special_needs_and_gates() {
    // 1. W-2 code T above $17,670 flows excess to Form 1040 line 1f
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.w2.0.box12a.code", Value::Text("T".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("20000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.documents.adoption_benefits", "20000");
    assert_money(&g, "us.f8839.l23", "20000");
    assert_money(&g, "us.f8839.l30", "17670");
    assert_money(&g, "us.f8839.l31", "2330");
    assert_money(&g, "us.f1040.l1f", "2330");
    assert_money(&g, "us.f1040.l1z", "102330");

    // 2. Special needs finalized in 2026 under written employer plan -> negative l31 reduces 1040 l1z
    let (g_sn, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.w2.0.box12a.code", Value::Text("T".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("5000")));
        g.set_value("us.f8839.employer_has_qualified_plan", Value::Bool(true));
        g.set_value("us.f8839.child.0.special_needs", Value::Bool(true));
        g.set_value("us.f8839.child.0.final_in_2026", Value::Bool(true));
    });
    assert_no_blocking_diags(&g_sn);
    assert_money(&g_sn, "us.f8839.l30", "17670");
    assert_money(&g_sn, "us.f8839.l31", "-12670");
    assert_money(&g_sn, "us.f1040.l1f", "-12670");
    assert_money(&g_sn, "us.f1040.l1z", "87330");
    assert_money(&g_sn, "us.f8839.l13", "5120");
    assert_money(&g_sn, "us.f8839.l14", "12550");

    // 3. MFS disallowed unless considered unmarried; S-corp >2% owner disallowed exclusion; Schedule 3-A gate
    let (g_mfs, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("80000")));
        g.set_value("us.f8839.child.0.final_in_2026", Value::Bool(true));
        g.set_value(
            "us.f8839.child.0.qualified_expenses",
            Value::Money(m("10000")),
        );
    });
    assert!(has_diag_containing(
        &g_mfs,
        Severity::Error,
        "Married filing separately"
    ));
    assert_money(&g_mfs, "us.f8839.l13", "0");

    let (g_unm, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfs".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.f8839.mfs_considered_unmarried", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("80000")));
        g.set_value("us.f8839.child.0.final_in_2026", Value::Bool(true));
        g.set_value(
            "us.f8839.child.0.qualified_expenses",
            Value::Money(m("10000")),
        );
        g.set_value("us.sch3a.ssn_citizenship_verified", Value::Bool(false));
    });
    assert_money(&g_unm, "us.f8839.l13", "5120");
    assert!(has_diag_containing(
        &g_unm,
        Severity::Unsupported,
        "Schedule 3-A line 8"
    ));
    let expected_l32 =
        (m("5120") - g_unm.get_value("us.sch3a.l8").as_money().unwrap()).non_negative();
    assert_money(&g_unm, "us.f1040.l32", &expected_l32.to_string());

    // 4. Foreign non-final zero + prior_year_foreign_benefits + S-corp >2% + interaction check
    let (g_edge, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-04-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("80000")));
        g.set_value("us.f8839.scorp_over_2pct_owner", Value::Bool(true));
        g.set_value("us.f8839.child.0.foreign_child", Value::Bool(true));
        g.set_value(
            "us.f8839.child.0.expenses_paid_2025",
            Value::Money(m("8000")),
        );
        g.set_value(
            "us.f8839.child.0.prior_year_foreign_benefits",
            Value::Money(m("2000")),
        );
        g.set_value("us.f8839.child.0.l22", Value::Money(m("4000")));
        g.set_value("us.f461.l8_other", Value::Money(m("-300000")));
    });
    assert_money(&g_edge, "us.f8839.child.0.l5", "0");
    assert_money(&g_edge, "us.f8839.l30", "0");
    assert_money(&g_edge, "us.f8839.l31", "4000");
    assert!(has_diag_containing(
        &g_edge,
        Severity::Unsupported,
        "Prior Year Foreign Adoption Benefits"
    ));
    assert!(has_diag_containing(
        &g_edge,
        Severity::Unsupported,
        "simultaneous MAGI computation"
    ));
}

#[test]
fn f461_worked_example_mfj_and_capital_rules() {
    // IRS Draft Form 461 Instructions p. 2 Example: Single, -$400k Sch C, +$50k l8, +$10k non-biz cap gain
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-10")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("150000")));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.gross_receipts", Value::Money(m("100000")));
        g.set_value("us.schc.0.other_expenses", Value::Money(m("500000")));
        g.set_value("us.f461.l8_other", Value::Money(m("50000")));
        g.set_value("us.schd.filed", Value::Bool(true));
        g.set_value("us.schd.l8a.d", Value::Money(m("20000")));
        g.set_value("us.schd.l8a.e", Value::Money(m("10000")));
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f461.l2", "-400000");
    assert_money(&g, "us.f461.l3", "10000");
    assert_money(&g, "us.f461.l8", "50000");
    assert_money(&g, "us.f461.l9", "-340000");
    assert_money(&g, "us.f461.l10", "10000");
    assert_money(&g, "us.f461.l11", "0");
    assert_money(&g, "us.f461.l12", "10000");
    assert_money(&g, "us.f461.l13", "-10000");
    assert_money(&g, "us.f461.l14", "-350000");
    assert_money(&g, "us.f461.l15", "256000");
    assert_money(&g, "us.f461.l16", "-94000");
    assert_money(&g, "us.f461.excess_business_loss", "94000");
    assert_money(&g, "us.sch1.l8p", "94000");
    assert_eq!(g.get_value("us.f461.required").as_bool(), Some(true));
    assert!(has_diag_containing(
        &g,
        Severity::Info,
        "Form 172 NOL carryover"
    ));

    // Non-business capital loss (-$3,000 capped 1040 l7a) is added back on l11; MFJ $512k threshold; farming allocation notice
    let (g2, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-03-10")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.spouse.dob", Value::Date(d("1982-06-10")));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.schc.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.schc.0.other_expenses", Value::Money(m("450000")));
        g.set_value("us.f461.l6_farm", Value::Money(m("-100000")));
        g.set_value("us.schd.filed", Value::Bool(true));
        g.set_value("us.schd.l8a.d", Value::Money(m("5000")));
        g.set_value("us.schd.l8a.e", Value::Money(m("15000")));
    });
    assert_no_blocking_diags(&g2);
    assert_money(&g2, "us.f461.l3", "-3000");
    assert_money(&g2, "us.f461.l11", "3000");
    assert_money(&g2, "us.f461.l13", "3000");
    assert_money(&g2, "us.f461.l14", "-550000");
    assert_money(&g2, "us.f461.l15", "512000");
    assert_money(&g2, "us.f461.excess_business_loss", "38000");
    assert_eq!(g2.get_value("us.f461.required").as_bool(), Some(true));
    assert!(has_diag_containing(
        &g2,
        Severity::Info,
        "allocate the § 461(l) threshold to farming losses"
    ));
}

#[test]
fn f8814_worked_example_apfd_pab_and_ceiling_checks() {
    // IRS Draft Form 8814 Instructions pp. 4-5 Example: $2,190 QDiv, $610 CGD -> l9=$78, l10=$22, l15=$135
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-01-15")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.spouse.dob", Value::Date(d("1984-02-20")));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.f8814.child.0.elected", Value::Bool(true));
        g.set_value("us.f8814.child.0.l2a", Value::Money(m("2190")));
        g.set_value("us.f8814.child.0.l2b", Value::Money(m("2190")));
        g.set_value("us.f8814.child.0.l3", Value::Money(m("610")));
        g.set_value(
            "us.f8814.child.0.private_activity_bond_amt",
            Value::Money(m("450")),
        );
    });
    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f8814.child.0.l4", "2800");
    assert_money(&g, "us.f8814.child.0.l6", "100");
    assert_rate(&g, "us.f8814.child.0.l7", "0.7821");
    assert_rate(&g, "us.f8814.child.0.l8", "0.2179");
    assert_money(&g, "us.f8814.total_l9", "78");
    assert_money(&g, "us.f8814.total_l10", "22");
    assert_money(&g, "us.f8814.total_l12", "0");
    assert_money(&g, "us.f8814.total_l15", "135");
    assert_money(&g, "us.schb.l5", "78");
    assert_money(&g, "us.f1040.l3a", "78");
    assert_money(&g, "us.f1040.l3b", "78");
    assert_money(&g, "us.f1040.l7a", "22");
    assert_money(&g, "us.f6251.l2g", "450");
    assert_eq!(g.get_value("us.f1040.l3c.form8814").as_bool(), Some(true));
    assert_eq!(g.get_value("us.f1040.l7b.noschd").as_bool(), Some(true));
    assert_eq!(g.get_value("us.f1040.l7b.child").as_bool(), Some(true));
    assert_eq!(g.get_value("us.f1040.l16.box1_8814").as_bool(), Some(true));
    assert_eq!(
        g.get_value("us.f8814.line_c_multiple").as_bool(),
        Some(false)
    );

    // Alaska PFD NII exclusion + multi-child + Sch 1 l8z / EIC investment income
    let (g2, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-05")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("260000")));
        g.set_value("us.f8814.child.0.elected", Value::Bool(true));
        g.set_value("us.f8814.child.0.l1a", Value::Money(m("2000")));
        g.set_value("us.f8814.child.0.l2a", Value::Money(m("1700")));
        g.set_value("us.f8814.child.0.alaska_pfd", Value::Money(m("1700")));
        g.set_value("us.f8814.child.1.elected", Value::Bool(true));
        g.set_value("us.f8814.child.1.l1a", Value::Money(m("2000")));
    });
    assert_no_blocking_diags(&g2);
    // Child 0: l4=$3,700, l6=$1,000, all l12=$1,000; APFD is 1700/3700 (45.95%), excluded -> nii ~ $541
    // Child 1: l4=$2,000, l6=$0, l15=$65
    assert_money(&g2, "us.f8814.total_l12", "1000");
    assert_money(&g2, "us.sch1.l8z", "1000");
    assert_money(&g2, "us.eic.investment_income", "1000");
    assert_money(&g2, "us.f8814.total_l15", "200");
    assert_eq!(
        g2.get_value("us.f8814.line_c_multiple").as_bool(),
        Some(true)
    );
    assert!(g2.get_value("us.f8814.total_l12_nii").as_money().unwrap() < m("1000"));
    assert_eq!(
        g2.get_value("us.f8960.l12").as_money(),
        g2.get_value("us.f8814.total_l12_nii").as_money()
    );

    // Ceiling >= $13,500 and l2b > l2a emit errors and zero transfers
    let (g_err, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-05-05")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
        g.set_value("us.f8814.child.0.elected", Value::Bool(true));
        g.set_value("us.f8814.child.0.l1a", Value::Money(m("13500")));
        g.set_value("us.f8814.child.1.elected", Value::Bool(true));
        g.set_value("us.f8814.child.1.l2a", Value::Money(m("1000")));
        g.set_value("us.f8814.child.1.l2b", Value::Money(m("1500")));
    });
    assert!(has_diag_containing(
        &g_err,
        Severity::Error,
        "$13,500 or more"
    ));
    assert!(has_diag_containing(
        &g_err,
        Severity::Error,
        "line 2b qualified dividends cannot exceed"
    ));
    assert_money(&g_err, "us.f8814.total_l12", "0");
    assert_money(&g_err, "us.f8814.total_l15", "0");
}

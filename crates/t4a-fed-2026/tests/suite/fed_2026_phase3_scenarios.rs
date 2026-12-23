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

fn seed_section_b_art_painting(g: &mut Graph, appraised_fmv: &str, basis: &str) {
    g.set_value("us.f8283.b.l2.property_type", Value::Enum("c".into()));
    g.set_value(
        "us.f8283.b.l3.0.description",
        Value::Text("Oil painting".into()),
    );
    g.set_value("us.f8283.b.l3.0.condition", Value::Text("Excellent".into()));
    g.set_value(
        "us.f8283.b.l3.0.appraised_fmv",
        Value::Money(m(appraised_fmv)),
    );
    g.set_value(
        "us.f8283.b.l3.0.date_acquired",
        Value::Date(d("2020-01-10")),
    );
    g.set_value(
        "us.f8283.b.l3.0.acquisition_manner",
        Value::Text("Purchase".into()),
    );
    g.set_value("us.f8283.b.l3.0.basis", Value::Money(m(basis)));
    g.set_value(
        "us.f8283.b.l3.0.category",
        Value::Enum("capital_gain_first".into()),
    );
    g.set_value("us.f8283.b.l3.0.held_over_12_months", Value::Bool(true));
    g.set_value("us.f8283.b.l3.0.acknowledgment", Value::Bool(true));
    g.set_value("us.f8283.b.p5.unrelated_use", Value::Bool(false));
    g.set_value(
        "us.f8283.b.p4.appraiser_name",
        Value::Text("Jane Appraiser".into()),
    );
    g.set_value(
        "us.f8283.b.p4.title",
        Value::Text("Certified Appraiser".into()),
    );
    g.set_value(
        "us.f8283.b.p4.identifying_number",
        Value::Text("12-3456789".into()), // pii-ok: synthetic appraiser TIN
    );
    g.set_value(
        "us.f8283.b.p4.business_address",
        Value::Text("100 Main St".into()),
    );
    g.set_value(
        "us.f8283.b.p4.city_state_zip",
        Value::Text("Boston, MA 02101".into()),
    );
    g.set_value("us.f8283.b.p4.signed", Value::Bool(true));
    g.set_value("us.f8283.b.p4.date_signed", Value::Date(d("2026-09-15")));
    g.set_value(
        "us.f8283.b.p4.appraisal_received_on_time",
        Value::Bool(true),
    );
    g.set_value("us.f8283.b.p4.fee_not_percentage", Value::Bool(true));
    g.set_value("us.f8283.b.p5.date_received", Value::Date(d("2026-09-20")));
    g.set_value(
        "us.f8283.b.p5.donee_name",
        Value::Text("Civic Art Museum".into()),
    );
    g.set_value(
        "us.f8283.b.p5.donee_ein",
        Value::Text("12-3456780".into()), // pii-ok: synthetic donee EIN
    );
    g.set_value(
        "us.f8283.b.p5.donee_address",
        Value::Text("200 Museum Way".into()),
    );
    g.set_value(
        "us.f8283.b.p5.donee_city_state_zip",
        Value::Text("Boston, MA 02102".into()),
    );
    g.set_value(
        "us.f8283.b.p5.authorized_title",
        Value::Text("Curator".into()),
    );
    g.set_value("us.f8283.b.p5.signed", Value::Bool(true));
    g.set_value("us.f8283.b.p5.date_signed", Value::Date(d("2026-09-25")));
}

#[test]
fn phase3_worked_example_1_f8283_and_scha_charity_floor_carryover() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-05-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("200000")));

        // Section A: publicly traded stock $10,000 (cols E/F/G & basis waived)
        g.set_value(
            "us.f8283.a.l1.0.donee",
            Value::Text("Community Foundation".into()),
        );
        g.set_value(
            "us.f8283.a.l1.0.description",
            Value::Text("100 sh Public Stock".into()),
        );
        g.set_value(
            "us.f8283.a.l1.0.date_contributed",
            Value::Date(d("2026-06-15")),
        );
        g.set_value("us.f8283.a.l1.0.fmv", Value::Money(m("10000")));
        g.set_value(
            "us.f8283.a.l1.0.is_publicly_traded_security",
            Value::Bool(true),
        );
        g.set_value("us.f8283.a.l1.0.held_over_12_months", Value::Bool(true));

        // Section B: oil painting $12,000 (< $20k art threshold)
        seed_section_b_art_painting(g, "12000", "3000");

        g.set_value("us.scha.charity_cash", Value::Money(m("15000")));
        g.set_value(
            "us.scha.charity_carryover.cash_first.2022",
            Value::Money(m("4000")),
        );
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l11b", "200000");
    assert_eq!(g.get_value("us.f8283.required").as_bool(), Some(true));
    assert_eq!(
        g.get_value("us.f8283.a.l1.0.col_g_waived").as_bool(),
        Some(true)
    );
    assert_money(&g, "us.f8283.noncash_before_limits", "22000");
    assert_money(&g, "us.scha.l11", "15000");
    assert_money(&g, "us.scha.l12", "22000");
    assert_money(&g, "us.scha.ws.charity.floor", "1000");
    assert_money(&g, "us.scha.l13", "36000");
    assert_money(&g, "us.scha.l14", "4000");
    assert_money(&g, "us.scha.l15", "40000");
    assert_money(&g, "us.scha.l18", "40000");

    // Sub-check: AGI = $100,000, Sec B $35,000 -> 30% cap $30,000 - $500 floor = $29,500;
    // § 170(d)(1)(C) carries forward $5,500 (not $5,000).
    let (g_sub, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-05-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        seed_section_b_art_painting(g, "35000", "5000");
        g.set_value("us.f8283.b.p4.appraisal_attached", Value::Bool(true));
    });
    assert_no_blocking_diags(&g_sub);
    assert_money(&g_sub, "us.scha.ws.charity.floor", "500");
    assert_money(&g_sub, "us.scha.l13", "29500");
    assert_money(
        &g_sub,
        "us.scha.ws.charity_carryover.carryforward_2027.2026",
        "5500",
    );
}

#[test]
fn phase3_worked_example_2_f5329_all_active_parts_and_able_subcheck() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-10")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("60000")));

        // Part I: code 1 $10,000 w/ Exception 03 $2,000 -> $800, plus code S $4,000 -> $1,000
        g.set_value("us.1099-r.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-r.0.ira_sep_simple", Value::Bool(true));
        g.set_value("us.1099-r.0.box1", Value::Money(m("10000")));
        g.set_value("us.1099-r.0.box2a", Value::Money(m("10000")));
        g.set_value("us.1099-r.0.box7", Value::Text("1".into()));
        g.set_value("us.1099-r.0.exception_amount", Value::Money(m("2000")));
        g.set_value("us.1099-r.0.exception_code", Value::Text("03".into()));
        g.set_value("us.1099-r.0.exception_confirmed", Value::Bool(true));

        g.set_value("us.1099-r.1.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-r.1.ira_sep_simple", Value::Bool(true));
        g.set_value("us.1099-r.1.box1", Value::Money(m("4000")));
        g.set_value("us.1099-r.1.box2a", Value::Money(m("4000")));
        g.set_value("us.1099-r.1.box7", Value::Text("S".into()));

        // Part III: $9,000 Traditional IRA contribution ($7,500 cap -> $1,500 excess @ 6% = $90)
        g.set_value(
            "us.ira.taxpayer.traditional_contribution",
            Value::Money(m("9000")),
        );
        g.set_value("us.f5329.taxpayer.dec31_trad_fmv", Value::Money(m("20000")));

        // Part VII: $5,000 HSA self-only 12 months ($4,400 cap -> $600 excess @ 6% = $36)
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("self_only".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("5000")));
        g.set_value("us.f5329.taxpayer.dec31_hsa_fmv", Value::Money(m("5000")));

        // Part IX: missed RMDs ($4k @ 10% = $400; $2k @ 25% = $500) -> $900
        g.set_value("us.f5329.taxpayer.l52a", Value::Money(m("10000")));
        g.set_value("us.f5329.taxpayer.l53a", Value::Money(m("6000")));
        g.set_value("us.f5329.taxpayer.l52b", Value::Money(m("5000")));
        g.set_value("us.f5329.taxpayer.l53b", Value::Money(m("3000")));
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f5329.taxpayer.l1", "14000");
    assert_money(&g, "us.f5329.taxpayer.l2", "2000");
    assert_money(&g, "us.f5329.taxpayer.l3", "12000");
    assert_money(&g, "us.f5329.taxpayer.l4", "1800");
    assert_money(&g, "us.sch2.l5", "1800");

    assert_money(&g, "us.f5329.taxpayer.l15", "1500");
    assert_money(&g, "us.f5329.taxpayer.l17", "90");
    assert_money(&g, "us.f5329.taxpayer.l47", "600");
    assert_money(&g, "us.f5329.taxpayer.l49", "36");
    assert_money(&g, "us.f5329.taxpayer.l54a", "400");
    assert_money(&g, "us.f5329.taxpayer.l54b", "500");
    assert_money(&g, "us.f5329.taxpayer.l55", "900");
    assert_money(&g, "us.sch2.l18", "1026");
    assert_money(&g, "us.sch2.l21", "2826");
    assert_money(&g, "us.f1040.l23", "2826");

    // Sub-check Part VIII: ABLE excess over $20,000 TY2026 limit
    let (g_able, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1992-01-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("45000")));
        g.set_value("us.able.taxpayer.contributions", Value::Money(m("22000")));
        g.set_value("us.able.taxpayer.year_end_value", Value::Money(m("25000")));
    });
    assert_no_blocking_diags(&g_able);
    assert_money(&g_able, "us.f5329.taxpayer.l50", "2000");
    assert_money(&g_able, "us.f5329.taxpayer.l51", "120");
    assert_money(&g_able, "us.sch2.l18", "120");
    assert_money(&g_able, "us.sch2.l21", "120");
}

#[test]
fn phase3_worked_example_3_f2210_regular_method_and_safe_harbor_subcheck() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-03-20")));
        // Single taxable income $114,175 + $16,100 std ded = $130,275 -> regular tax $20,000, withholding $0.
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("130275")));
        g.set_value("us.w2.0.box2", Value::Money(m("0")));

        g.set_value("us.prior.agi_2025", Value::Money(m("140000")));
        g.set_value("us.prior.tax_2025", Value::Money(m("16000")));
        g.set_value("us.prior.return_filed_12_months", Value::Bool(true));

        g.set_value("us.estimated_payment.0.date", Value::Date(d("2026-04-30")));
        g.set_value("us.estimated_payment.0.amount", Value::Money(m("2000")));
        g.set_value("us.estimated_payment.1.date", Value::Date(d("2026-06-15")));
        g.set_value("us.estimated_payment.1.amount", Value::Money(m("3000")));
        g.set_value("us.estimated_payment.2.date", Value::Date(d("2026-09-15")));
        g.set_value("us.estimated_payment.2.amount", Value::Money(m("4000")));
        g.set_value("us.estimated_payment.3.date", Value::Date(d("2027-01-15")));
        g.set_value("us.estimated_payment.3.amount", Value::Money(m("4000")));
        g.set_value("us.f2210.compute_regular_penalty", Value::Bool(true));
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f2210.l4", "20000");
    assert_money(&g, "us.f2210.l5", "18000");
    assert_money(&g, "us.f2210.l6", "0");
    assert_money(&g, "us.f2210.l8", "16000");
    assert_money(&g, "us.f2210.l9", "16000");
    for col in ["a", "b", "c", "d"] {
        assert_money(&g, &format!("us.f2210.l10.{col}"), "4000");
    }
    assert_money(&g, "us.f2210.l17.a", "4000");
    assert_money(&g, "us.f2210.l17.b", "3000");
    assert_money(&g, "us.f2210.l17.c", "3000");
    assert_money(&g, "us.f2210.l17.d", "3000");
    assert_money(&g, "us.f2210.ws.b.l14", "207.28");
    assert_money(&g, "us.f2210.l19", "207");
    assert_money(&g, "us.f1040.l38", "207");

    // Sub-check: 2025 AGI > $150,000 -> 110% safe harbor ($27,500) met by withholding -> $0 penalty.
    let (g_safe, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-03-20")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("185000")));
        g.set_value("us.w2.0.box2", Value::Money(m("27500")));
        g.set_value("us.prior.agi_2025", Value::Money(m("180000")));
        g.set_value("us.prior.tax_2025", Value::Money(m("25000")));
        g.set_value("us.prior.return_filed_12_months", Value::Bool(true));
        g.set_value("us.f2210.compute_regular_penalty", Value::Bool(true));
    });
    assert_no_blocking_diags(&g_safe);
    assert_money(&g_safe, "us.f2210.l8", "27500");
    assert_money(&g_safe, "us.f2210.l9", "27500");
    assert_money(&g_safe, "us.f2210.l6", "27500");
    assert_money(&g_safe, "us.f2210.l19", "0");
    assert_money(&g_safe, "us.f2210.penalty", "0");
    assert_money(&g_safe, "us.f1040.l38", "0");
}

#[test]
fn phase3_worked_example_4_f1116_core_and_904j_subcheck() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1960-05-01")));
        g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));

        // U.S. W-2 $50,000 + Foreign general wages $20,000 + Foreign passive interest $10,000 = $80,000 AGI
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("50000")));
        g.set_value("us.w2.1.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.1.box1", Value::Money(m("20000")));

        g.set_value("us.1099-int.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-int.0.box1", Value::Money(m("10000")));
        g.set_value("us.1099-int.0.box6", Value::Money(m("1500")));

        g.set_value(
            "us.f1116.general.gross_foreign_income",
            Value::Money(m("20000")),
        );
        g.set_value("us.f1116.general.tax_paid", Value::Money(m("5000")));

        g.set_value(
            "us.f1116.passive.gross_foreign_income",
            Value::Money(m("10000")),
        );
        g.set_value(
            "us.f1116.passive.foreign_qdcg_confirmed_zero",
            Value::Bool(true),
        );
    });

    assert_no_blocking_diags(&g);
    assert_money(&g, "us.f1040.l11b", "80000");
    assert_money(&g, "us.sch1a.l37", "5700");
    assert_money(&g, "us.f1040.l14", "23850");
    assert_money(&g, "us.f1040.l15", "56150");
    assert_money(&g, "us.f1040.l16", "7065");
    assert_money(&g, "us.f1116.l18", "61850");
    assert_money(&g, "us.f1116.passive.l24", "883");
    assert_money(&g, "us.f1116.general.l24", "1766");
    assert_money(&g, "us.f1116.l35", "2649");
    assert_money(&g, "us.sch3.l1", "2649");
    assert_money(&g, "us.f1040.l22", "4416");

    // Sub-check: § 904(j) direct election for MFJ with <= $600 statement foreign tax
    let (g_904j, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1982-01-15")));
        g.set_value("us.spouse.dob", Value::Date(d("1983-06-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("110000")));
        g.set_value("us.1099-div.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("4000")));
        g.set_value("us.1099-div.0.box1b", Value::Money(m("4000")));
        g.set_value("us.1099-div.0.box7", Value::Money(m("320")));
        g.set_value("us.1099-int.0.owner", Value::Enum("spouse".into()));
        g.set_value("us.1099-int.0.box1", Value::Money(m("2000")));
        g.set_value("us.1099-int.0.box6", Value::Money(m("180")));
    });
    assert_no_blocking_diags(&g_904j);
    assert_eq!(
        g_904j
            .get_value("us.f1116.direct_election_applied")
            .as_bool(),
        Some(true)
    );
    assert_money(&g_904j, "us.sch3.l1", "500");
    assert_money(&g_904j, "us.f6251.l8", "500");
}

#[test]
fn phase3_explicit_unsupported_and_error_boundaries() {
    // Form 8283 boundaries: >$500 non-good clothing, 60-day appraisal error, >$500k unattached, easement box b, CWA missing
    let (g_ch, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("90000")));
        g.set_value("us.f8283.a.l1.0.donee", Value::Text("Thrift".into()));
        g.set_value("us.f8283.a.l1.0.description", Value::Text("Coat".into()));
        g.set_value(
            "us.f8283.a.l1.0.date_contributed",
            Value::Date(d("2026-05-01")),
        );
        g.set_value("us.f8283.a.l1.0.fmv", Value::Money(m("600")));
        g.set_value(
            "us.f8283.a.l1.0.is_clothing_or_household",
            Value::Bool(true),
        );
        g.set_value("us.f8283.a.l1.0.is_good_used_condition", Value::Bool(false));
    });
    assert!(has_diag_containing(
        &g_ch,
        Severity::Unsupported,
        "us.f8283.a.l1.0.fmv"
    ));

    let (g_60d, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("90000")));
        seed_section_b_art_painting(g, "12000", "3000");
        g.set_value("us.f8283.b.p4.date_signed", Value::Date(d("2026-07-01")));
    });
    assert!(has_diag_containing(
        &g_60d,
        Severity::Error,
        "us.f8283.b.p4.date_signed"
    ));

    let (g_500k, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("1500000")));
        seed_section_b_art_painting(g, "600000", "100000");
        g.set_value("us.f8283.b.l2.property_type", Value::Enum("e".into()));
        g.set_value("us.f8283.b.p4.appraisal_attached", Value::Bool(false));
    });
    assert!(has_diag_containing(
        &g_500k,
        Severity::Unsupported,
        "us.f8283.b.p4.appraisal_attached"
    ));

    let (g_ease, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("200000")));
        g.set_value("us.f8283.b.l2.property_type", Value::Enum("b".into()));
        g.set_value("us.f8283.b.l3.0.appraised_fmv", Value::Money(m("50000")));
    });
    assert!(has_diag_containing(
        &g_ease,
        Severity::Unsupported,
        "us.f8283.b.l2.property_type"
    ));

    let (g_cwa, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.itemizes_deductions", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("100000")));
        g.set_value("us.f8283.a.l1.0.donee", Value::Text("Charity".into()));
        g.set_value("us.f8283.a.l1.0.description", Value::Text("Laptop".into()));
        g.set_value(
            "us.f8283.a.l1.0.date_contributed",
            Value::Date(d("2026-04-01")),
        );
        g.set_value("us.f8283.a.l1.0.fmv", Value::Money(m("800")));
        g.set_value("us.f8283.a.l1.0.acknowledgment", Value::Bool(false));
    });
    assert!(has_diag_containing(
        &g_cwa,
        Severity::Error,
        "us.f8283.a.l1.0.acknowledgment"
    ));

    // Form 5329 boundaries: Part II unconfirmed, Part V, Part VI, Part IX RC waiver, Parts X & XI Trump Accounts
    for (label, key, val) in [
        (
            "part2",
            "us.f5329.taxpayer.l5_input",
            Value::Money(m("500")),
        ),
        ("part5", "us.f5329.taxpayer.l26", Value::Money(m("500"))),
        ("part6", "us.f5329.taxpayer.l34", Value::Money(m("500"))),
        (
            "rc_waiver",
            "us.f5329.taxpayer.rc_waiver_requested",
            Value::Bool(true),
        ),
        ("part10", "us.f5329.taxpayer.l57", Value::Money(m("500"))),
        ("part11", "us.f5329.taxpayer.l62", Value::Money(m("100"))),
    ] {
        let (g_b, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
            g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("60000")));
            g.set_value(key, val);
        });
        assert!(
            g_b.get_diagnostics()
                .into_iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported for Form 5329 boundary {label}"
        );
    }

    // Form 2210 & Form 1040-ES boundaries: Box A, D, f1040es.* (Box C / Schedule AI implemented in Phase 4)
    for (key, val) in [
        ("us.f2210.boxA", Value::Bool(true)),
        ("us.f2210.boxD", Value::Bool(true)),
        ("us.f1040es.2027.installment_1", Value::Money(m("1000"))),
    ] {
        let (g_b, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("1985-01-01")));
            g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("60000")));
            g.set_value(key, val);
        });
        assert!(
            g_b.get_diagnostics()
                .into_iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported for Form 2210 boundary {key}"
        );
    }

    // Form 1116 boundaries: § 904(b)(2)(B) >= $20k QDCG, sanctioned/§ 962 basket, Form 2555, Sch B carryover
    // (§ 951A and branch implemented in Phase 5; sanctioned and § 962 remain Unsupported)
    let (g_qdcg, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("80000")));
        g.set_value("us.1099-div.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.1099-div.0.box1a", Value::Money(m("25000")));
        g.set_value("us.1099-div.0.box1b", Value::Money(m("25000")));
        g.set_value("us.1099-div.0.box7", Value::Money(m("2500")));
        g.set_value(
            "us.f1116.passive.gross_foreign_income",
            Value::Money(m("25000")),
        );
        g.set_value(
            "us.f1116.passive.foreign_qualified_dividends",
            Value::Money(m("25000")),
        );
    });
    assert!(has_diag_containing(
        &g_qdcg,
        Severity::Unsupported,
        "foreign_capital_gain_net"
    ));

    for (key, val) in [
        ("us.f1116.sanctioned.tax_paid", Value::Money(m("500"))),
        ("us.f1116.section_951a.elects_sec962", Value::Bool(true)),
        ("us.f2555.elected", Value::Bool(true)),
        ("us.f1116.has_carryover_or_carryback", Value::Bool(true)),
    ] {
        let (g_b, _) = eval_graph(|g| {
            g.set_value("us.filing_status", Value::Enum("single".into()));
            g.set_value("us.taxpayer.dob", Value::Date(d("1980-01-15")));
            g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
            g.set_value("us.w2.0.box1", Value::Money(m("80000")));
            g.set_value(
                "us.f1116.general.gross_foreign_income",
                Value::Money(m("10000")),
            );
            g.set_value("us.f1116.general.tax_paid", Value::Money(m("1000")));
            g.set_value(key, val);
        });
        assert!(
            g_b.get_diagnostics()
                .into_iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported for Form 1116 boundary {key}"
        );
    }
}

#[test]
fn phase3_w2_code_w_without_hsa_coverage_triggers_error_and_f5329_excess() {
    // 1. Omitted HDHP coverage alongside W-2 box 12 code W blocks filing and records excess.
    let (g_missing, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-12")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("75000")));
        g.set_value("us.w2.0.box12a.code", Value::Text("W".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("1500")));
    });
    assert!(has_diag_containing(
        &g_missing,
        Severity::Error,
        "monthly HDHP coverage"
    ));
    assert_money(&g_missing, "us.f8889.taxpayer.l3", "0");
    assert_money(&g_missing, "us.f8889.taxpayer.l9", "1500");
    assert_money(&g_missing, "us.f5329.taxpayer.l47", "1500");

    // 2. Explicit zero HDHP coverage ("none") + Dec 31 HSA FMV computes 6% excess tax cleanly.
    let (g_none, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-12")));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("75000")));
        g.set_value("us.w2.0.box12a.code", Value::Text("W".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("1500")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("none".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(0));
        g.set_value("us.hsa.taxpayer.year_end_value", Value::Money(m("2000")));
    });
    assert_no_blocking_diags(&g_none);
    assert_money(&g_none, "us.f8889.taxpayer.l3", "0");
    assert_money(&g_none, "us.f8889.taxpayer.l9", "1500");
    assert_money(&g_none, "us.f5329.taxpayer.l47", "1500");
    assert_money(&g_none, "us.f5329.taxpayer.l49", "90");
    assert_money(&g_none, "us.sch2.l18", "90");
}

#[test]
fn phase3_nondependent_person0_and_claimed_person1_counts() {
    let (g, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("hoh".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1985-03-10")));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("unmarried".into()),
        );
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("65000")));

        // Person 0: nondependent qualifying child for HOH/EIC only
        g.set_value("us.person.0.dob", Value::Date(d("2016-05-01")));
        g.set_value("us.person.0.relationship", Value::Enum("daughter".into()));
        g.set_value("us.person.0.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.0.ssn_valid_for_eic", Value::Bool(true));
        g.set_value("us.person.0.child_for_care_or_hoh_only", Value::Bool(true));

        // Person 1: claimed dependent
        g.set_value("us.person.1.dob", Value::Date(d("2018-09-12")));
        g.set_value("us.person.1.relationship", Value::Enum("son".into()));
        g.set_value("us.person.1.citizenship", Value::Enum("us_citizen".into()));
        g.set_value("us.person.1.months_lived_with_taxpayer", Value::Integer(12));
        g.set_value("us.person.1.has_valid_tin", Value::Bool(true));
        g.set_value("us.person.1.ssn_valid_for_employment", Value::Bool(true));
    });
    assert_no_blocking_diags(&g);
    assert_eq!(g.get_value("us.dependents.ctc_count").as_integer(), Some(1));
    assert_eq!(g.get_value("us.dependents.total").as_integer(), Some(1));
    assert_eq!(
        g.get_value("us.eic.qualifying_children").as_integer(),
        Some(2)
    );
}

#[test]
fn f8889_married_family_sharing_single_hsa_default_and_allocated() {
    // 1. MFJ both family HDHP, single active HSA ($8,750 W-2 Code W on taxpayer, $0 spouse)
    let (g_single_hsa, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-12")));
        g.set_value("us.spouse.dob", Value::Date(d("1987-08-22")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.spouse.months_eligible", Value::Integer(12));
        g.set_value("us.hsa.spouse.is_eligibility_confirmed", Value::Bool(true));
        g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
        g.set_value("us.w2.0.box1", Value::Money(m("150000")));
        g.set_value("us.w2.0.box12a.code", Value::Text("W".into()));
        g.set_value("us.w2.0.box12a.amount", Value::Money(m("8750")));
        g.set_value("us.hsa.taxpayer.year_end_value", Value::Money(m("25000")));
    });
    assert_no_blocking_diags(&g_single_hsa);
    assert_money(&g_single_hsa, "us.f8889.taxpayer.l6", "8750");
    assert_money(&g_single_hsa, "us.f8889.taxpayer.l8", "8750");
    assert_money(&g_single_hsa, "us.f8889.spouse.l6", "0");
    assert_money(&g_single_hsa, "us.f8889.taxpayer.excess_contributions", "0");
    assert_money(&g_single_hsa, "us.f5329.taxpayer.l49", "0");

    // 2. MFJ both family HDHP, separate HSAs ($6,000 + $2,750): default 50/50 gives $4,375 each
    let (g_default, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-12")));
        g.set_value("us.spouse.dob", Value::Date(d("1987-08-22")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.spouse.months_eligible", Value::Integer(12));
        g.set_value("us.hsa.spouse.is_eligibility_confirmed", Value::Bool(true));
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("6000")));
        g.set_value("us.hsa.spouse.contributions", Value::Money(m("2750")));
        g.set_value("us.hsa.taxpayer.year_end_value", Value::Money(m("10000")));
    });
    assert_no_blocking_diags(&g_default);
    assert_money(&g_default, "us.f8889.taxpayer.l6", "4375");
    assert_money(&g_default, "us.f8889.spouse.l6", "4375");
    assert_money(&g_default, "us.f8889.taxpayer.excess_contributions", "1625");
    assert_money(&g_default, "us.f5329.taxpayer.l47", "1625");

    // 3. Agreed 6000 / 2750 allocation clears excess to $0
    let (g_agreed, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-12")));
        g.set_value("us.spouse.dob", Value::Date(d("1987-08-22")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.spouse.months_eligible", Value::Integer(12));
        g.set_value("us.hsa.spouse.is_eligibility_confirmed", Value::Bool(true));
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("6000")));
        g.set_value("us.hsa.spouse.contributions", Value::Money(m("2750")));
        g.set_value("us.hsa.taxpayer.family_allocation", Value::Money(m("6000")));
        g.set_value(
            "us.hsa.taxpayer.is_family_allocation_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.family_allocation", Value::Money(m("2750")));
        g.set_value(
            "us.hsa.spouse.is_family_allocation_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.taxpayer.year_end_value", Value::Money(m("10000")));
    });
    assert_no_blocking_diags(&g_agreed);
    assert_money(&g_agreed, "us.f8889.taxpayer.l6", "6000");
    assert_money(&g_agreed, "us.f8889.spouse.l6", "2750");
    assert_money(&g_agreed, "us.f8889.taxpayer.excess_contributions", "0");
    assert_money(&g_agreed, "us.f5329.taxpayer.l47", "0");
    assert_money(&g_agreed, "us.f5329.taxpayer.l49", "0");

    // 4. Over-allocation ($6,000 + $6,000) emits validation error
    let (g_over, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1986-04-12")));
        g.set_value("us.spouse.dob", Value::Date(d("1987-08-22")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.spouse.months_eligible", Value::Integer(12));
        g.set_value("us.hsa.spouse.is_eligibility_confirmed", Value::Bool(true));
        g.set_value("us.hsa.taxpayer.family_allocation", Value::Money(m("6000")));
        g.set_value(
            "us.hsa.taxpayer.is_family_allocation_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.family_allocation", Value::Money(m("6000")));
        g.set_value(
            "us.hsa.spouse.is_family_allocation_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("6000")));
        g.set_value("us.hsa.spouse.contributions", Value::Money(m("6000")));
        g.set_value("us.hsa.taxpayer.year_end_value", Value::Money(m("10000")));
        g.set_value("us.hsa.spouse.year_end_value", Value::Money(m("10000")));
    });
    assert!(has_diag_containing(
        &g_over,
        Severity::Error,
        "shared family contribution pool"
    ));

    // 5. Married family HDHP + age 55+ -> $1,000 catch-up stays on Line 7, Line 8 = Line 6 + $1,000
    let (g_catchup, _) = eval_graph(|g| {
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        g.set_value("us.taxpayer.dob", Value::Date(d("1968-01-15")));
        g.set_value("us.spouse.dob", Value::Date(d("1970-06-01")));
        g.set_value("us.hsa.taxpayer.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.taxpayer.months_eligible", Value::Integer(12));
        g.set_value(
            "us.hsa.taxpayer.is_eligibility_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.coverage", Value::Enum("family".into()));
        g.set_value("us.hsa.spouse.months_eligible", Value::Integer(12));
        g.set_value("us.hsa.spouse.is_eligibility_confirmed", Value::Bool(true));
        g.set_value("us.hsa.taxpayer.family_allocation", Value::Money(m("8750")));
        g.set_value(
            "us.hsa.taxpayer.is_family_allocation_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.spouse.family_allocation", Value::Money(m("0")));
        g.set_value(
            "us.hsa.spouse.is_family_allocation_confirmed",
            Value::Bool(true),
        );
        g.set_value("us.hsa.taxpayer.contributions", Value::Money(m("9750")));
        g.set_value("us.hsa.spouse.contributions", Value::Money(m("1000")));
    });
    assert_no_blocking_diags(&g_catchup);
    assert_money(&g_catchup, "us.f8889.taxpayer.l3", "8750");
    assert_money(&g_catchup, "us.f8889.taxpayer.l6", "8750");
    assert_money(&g_catchup, "us.f8889.taxpayer.l7", "1000");
    assert_money(&g_catchup, "us.f8889.taxpayer.l8", "9750");
    assert_money(&g_catchup, "us.f8889.spouse.l6", "0");
    assert_money(&g_catchup, "us.f8889.spouse.l7", "1000");
    assert_money(&g_catchup, "us.f8889.spouse.l8", "1000");
    assert_money(&g_catchup, "us.f8889.taxpayer.excess_contributions", "0");
    assert_money(&g_catchup, "us.f8889.spouse.excess_contributions", "0");
}

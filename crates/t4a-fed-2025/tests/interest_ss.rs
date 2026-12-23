use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}
fn graph(status: &str) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum(status.into()));
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1980-01-01".parse().unwrap()),
    );
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g
}
fn set(g: &mut Graph, id: &str, n: i64) {
    g.set_value(id, Value::Money(d(n)));
}
fn value(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap()
}
fn ss(g: &Graph) -> Money {
    value(g, "us.f1040.ws.ssbenefits.l18")
}

#[test]
fn schedule_b_payer_rows_reconcile_normalized_documents_and_refuse_overflow() {
    // f1040sb (2025) p.1 lines 1 and 5; the existing recipient normalization
    // remains the source for both the individual rows and their totals.
    let mut g = graph("single");
    set(&mut g, "us.1099-int.0.box1", 2100);
    set(&mut g, "us.1099-int.0.box3", 100);
    set(&mut g, "us.1099-oid.0.box1", 300);
    set(&mut g, "us.1099-g.0.interest", 50);
    assert_eq!(value(&g, "us.schb.l1.0.amount"), d(2200));
    assert_eq!(value(&g, "us.schb.l1.1.amount"), d(300));
    assert_eq!(value(&g, "us.schb.l1.2.amount"), d(50));
    assert_eq!(value(&g, "us.schb.l2"), d(2550));
    g.set_value("us.1099-int.0.is_amortization_elected", Value::Bool(true));
    g.set_value(
        "us.1099-int.0.is_interest_net_of_premium",
        Value::Bool(false),
    );
    set(&mut g, "us.1099-int.0.box11", 10);
    assert_eq!(value(&g, "us.schb.l1.0.amount"), d(2190));
    assert_eq!(value(&g, "us.schb.l2"), d(2540));
    set(&mut g, "us.1099-div.0.box1a", 4800);
    assert_eq!(value(&g, "us.schb.l5.0.amount"), d(4800));
    assert_eq!(value(&g, "us.schb.l6"), d(4800));
    assert_eq!(
        g.get_value("us.schb.l1.0.source"),
        &Value::Text("us.1099-int.0".into())
    );
    assert!(!g.derived_defs().contains_key("us.schb.l1.0.payer"));

    let mut overflow = graph("single");
    for index in 0..15 {
        set(&mut overflow, &format!("us.1099-int.{index}.box1"), 200);
    }
    assert_eq!(
        overflow.get_value("us.schb.payer_rows_supported"),
        &Value::Bool(false)
    );
    assert!(overflow.get_diagnostics().iter().any(|diag| {
        diag.severity == t4a_graph::Severity::Unsupported && diag.ids.contains(&"us.schb.l1".into())
    }));
}

#[test]
fn pub915_2025_examples_1_2_3_4() {
    // Pub 915 pp.7-10. Pension is already classified as fully taxable on the recipient form.
    for (status, benefits, pension, wages, interest, ira, expected) in [
        ("single", 5980, 18600, 9400, 990, 0, 2990),
        ("mfj", 5600, 15500, 14000, 250, 1000, 0),
        ("mfj", 10000, 38000, 0, 2500, 0, 6275),
        ("mfs", 4000, 0, 8000, 0, 0, 3400),
    ] {
        let mut g = graph(status);
        set(&mut g, "us.ssa-1099.0.box5", benefits);
        set(&mut g, "us.1099-r.0.box1", pension);
        set(&mut g, "us.1099-r.0.box2a", pension);
        g.set_value("us.1099-r.0.box7", Value::Text("7".into()));
        g.set_value(
            "us.1099-r.0.box2b.taxable_amount_not_determined",
            Value::Bool(false),
        );
        g.set_value("us.1099-r.0.box7.ira_sep_simple", Value::Bool(false));
        set(&mut g, "us.w2.0.box1", wages);
        set(&mut g, "us.1099-int.0.box1", interest);
        set(&mut g, "us.ira_contributions.spouse", ira);
        if ira > 0 {
            g.set_value("us.spouse.dob", Value::Date("1980-01-01".parse().unwrap()));
            set(&mut g, "us.ira.taxpayer.compensation", 0);
            set(&mut g, "us.ira.spouse.compensation", 14000);
        }
        g.set_value("us.married.lived_apart_all_year", Value::Bool(false));
        g.recompute_all();
        assert_eq!(ss(&g), d(expected), "{status} benefits {benefits}");
        assert_eq!(value(&g, "us.f1040.ws.ssbenefitsp915.l19"), d(expected));
    }
}

#[test]
fn pub915_quick_check_repayment_and_joint_negative_examples() {
    let mut g = graph("single");
    set(&mut g, "us.ssa-1099.0.box5", 1500);
    // Use ordinary income here to isolate the quick worksheet's identical total.
    set(&mut g, "us.w2.0.box1", 17000);
    set(&mut g, "us.1099-int.0.box1", 700);
    g.recompute_all();
    assert_eq!(value(&g, "us.f1040.ws.ssquick.le"), d(18450));
    assert_eq!(ss(&g), Money::ZERO);
    // Pub 915 p.5: 2,700 gross less 500 repaid is already represented by box 5.
    set(&mut g, "us.ssa-1099.0.box3", 2700);
    set(&mut g, "us.ssa-1099.0.box4", 500);
    set(&mut g, "us.ssa-1099.0.box5", 2200);
    g.recompute_all();
    assert_eq!(value(&g, "us.f1040.ws.ssbenefits.l1"), d(2200));
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    set(&mut g, "us.ssa-1099.0.box5", 3000);
    set(&mut g, "us.ssa-1099.1.box5", -500);
    g.recompute_all();
    assert_eq!(value(&g, "us.f1040.ws.ssbenefits.l1"), d(2500));
}

#[test]
fn social_security_thresholds_bands_caps_and_mfs_apart() {
    for (status, base, band) in [
        ("single", 25000, 9000),
        ("mfj", 32000, 12000),
        ("mfs", 25000, 9000),
        ("hoh", 25000, 9000),
        ("qss", 25000, 9000),
    ] {
        let mut g = graph(status);
        g.set_value("us.married.lived_apart_all_year", Value::Bool(true));
        set(&mut g, "us.ssa-1099.0.box5", 40000);
        for (provisional, expected) in [
            (base - 1, 0),
            (base, 0),
            (base + 2, 1),
            (base + band, band / 2),
            (base + band + 20, band / 2 + 17),
            (200000, 34000),
        ] {
            set(&mut g, "us.w2.0.box1", provisional - 20000);
            g.recompute_all();
            assert_eq!(ss(&g), d(expected), "{status}, provisional {provisional}");
        }
    }
}

#[test]
fn schedule_b_threshold_tests_each_income_separately() {
    let mut g = graph("single");
    for (interest, dividend, required) in [
        (1500, 1500, false),
        (1501, 0, true),
        (0, 1501, true),
        (1000, 1000, false),
    ] {
        set(&mut g, "us.1099-int.0.box1", interest);
        set(&mut g, "us.1099-div.0.box1a", dividend);
        g.recompute_all();
        assert_eq!(g.get_value("us.schb.required").as_bool(), Some(required));
    }
}

#[test]
fn pub550_financed_cd_gift_cash_note_and_qualified_dividend_examples() {
    let mut g = graph("single");
    for interest in [575, 35] {
        set(&mut g, "us.1099-int.0.box1", interest);
        g.recompute_all();
        assert_eq!(value(&g, "us.schb.l4"), d(interest));
    }
    g.set_value(
        "us.1099-int.0.box1",
        Value::Money("163.20".parse().unwrap()),
    );
    g.recompute_all();
    assert_eq!(value(&g, "us.schb.l4"), d(163));
    for (ordinary, qualified, disqualified, expected) in
        [(500, 500, 500, 0), (500, 500, 0, 500), (1000, 200, 200, 0)]
    {
        set(&mut g, "us.1099-div.0.box1a", ordinary);
        set(&mut g, "us.1099-div.0.box1b", qualified);
        set(&mut g, "us.1099-div.0.nonqualified_amount", disqualified);
        g.recompute_all();
        assert_eq!(value(&g, "us.schb.l6"), d(ordinary));
        assert_eq!(value(&g, "us.documents.qualified_dividends"), d(expected));
    }
}

#[test]
fn pub550_previous_inclusion_examples_and_premium_example() {
    let mut g = graph("single");
    for (gross, prior, bank, expected) in [("413.60", "406.40", 0, 7), ("500", "200", 300, 600)] {
        g.set_value("us.1099-int.0.box3", Value::Money(gross.parse().unwrap()));
        g.set_value(
            "us.1099-int.0.previously_reported_interest",
            Value::Money(prior.parse().unwrap()),
        );
        g.set_value(
            "us.1099-int.0.has_verified_prior_inclusion",
            Value::Bool(true),
        );
        set(&mut g, "us.1099-int.1.box1", bank);
        g.recompute_all();
        assert_eq!(value(&g, "us.schb.l4"), d(expected));
    }
    g = graph("single");
    set(&mut g, "us.1099-int.0.box1", 10000);
    g.set_value(
        "us.1099-int.0.box11",
        Value::Money("1118.17".parse().unwrap()),
    );
    g.set_value(
        "us.1099-int.0.is_interest_net_of_premium",
        Value::Bool(false),
    );
    g.set_value("us.1099-int.0.is_amortization_elected", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.schb.l4"), d(8882));
    // Already netted interest must never suffer the same premium twice.
    g.set_value(
        "us.1099-int.0.box1",
        Value::Money("8881.83".parse().unwrap()),
    );
    g.set_value(
        "us.1099-int.0.is_interest_net_of_premium",
        Value::Bool(true),
    );
    g.recompute_all();
    assert_eq!(value(&g, "us.schb.l4"), d(8882));
}

#[test]
fn oid_tax_exempt_periodic_interest_and_premium_are_not_taxable() {
    let mut g = graph("single");
    set(&mut g, "us.1099-oid.0.box11", 500);
    set(&mut g, "us.1099-oid.0.box2", 200);
    set(&mut g, "us.1099-oid.0.box6", 50);
    set(&mut g, "us.1099-oid.0.box10", 20);
    g.set_value("us.1099-oid.0.is_oid_net_of_premium", Value::Bool(false));
    g.set_value(
        "us.1099-oid.0.is_interest_net_of_premium",
        Value::Bool(false),
    );
    g.recompute_all();
    assert_eq!(value(&g, "us.schb.l4"), Money::ZERO);
    assert_eq!(value(&g, "us.documents.tax_exempt_interest"), d(630));
}

#[test]
fn unsupported_pub550_bond_and_foreign_examples_are_explicit() {
    // Pub 550 pp.8,12-15,24,26-27,49: frozen, divorce, reissue, inheritance,
    // annual election, HH exchange, education exclusion, accrual, retirement bonds,
    // nominees and independent constant-yield computations cannot be inferred from boxes.
    for flag in [
        "us.investment.has_frozen_deposit",
        "us.investment.has_bond_history",
        "us.investment.has_specialty_debt",
        "us.investment.has_education_exclusion",
        "us.investment.has_nominee",
        // us.foreign.has_accounts is no longer a blanket boundary: tests/fbar.rs covers the
        // details-missing Error and the cited FBAR determination.
        "us.foreign.has_trust",
    ] {
        let mut g = graph("single");
        g.set_value(flag, Value::Bool(true));
        g.recompute_all();
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|x| format!("{:?}", x.severity) == "Unsupported"),
            "{flag}"
        );
    }
}

#[test]
fn pub915_lump_sum_example_requires_election_review() {
    // Pub 915 pp.11-14: 11,000 total includes 2,000 for 2024; current-year
    // worksheet alone gives 3,000, versus 2,500 under the election.
    let mut g = graph("single");
    set(&mut g, "us.ssa-1099.0.box5", 11000);
    set(&mut g, "us.w2.0.box1", 25500);
    g.set_value("us.ss.has_lump_sum", Value::Bool(true));
    g.recompute_all();
    assert_eq!(ss(&g), d(3000));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|x| x.message.contains("us.ss.has_lump_sum"))
    );
}

#[test]
fn tax_exempt_premiums_market_discount_and_ambiguous_reporting() {
    let mut g = graph("single");
    set(&mut g, "us.1099-int.0.box8", 500);
    set(&mut g, "us.1099-int.0.box13", 50);
    set(&mut g, "us.1099-int.0.box10", 100);
    g.set_value(
        "us.1099-int.0.is_interest_net_of_premium",
        Value::Bool(false),
    );
    g.set_value(
        "us.1099-int.0.is_market_discount_elected",
        Value::Bool(true),
    );
    g.recompute_all();
    assert_eq!(value(&g, "us.documents.tax_exempt_interest"), d(450));
    assert_eq!(value(&g, "us.schb.l4"), d(100));
    g.set_value("us.1099-int.0.is_interest_net_of_premium", Value::Absent);
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|x| x.message.contains("is_interest_net_of_premium"))
    );
    g.set_value(
        "us.1099-int.0.is_interest_net_of_premium",
        Value::Bool(true),
    );
    g.recompute_all();
    assert_eq!(value(&g, "us.documents.tax_exempt_interest"), d(500));
}

#[test]
fn oid_premium_uses_oid_not_periodic_interest_and_refund_interest_is_taxable() {
    let mut g = graph("single");
    set(&mut g, "us.1099-oid.0.box1", 500);
    set(&mut g, "us.1099-oid.0.box2", 200);
    set(&mut g, "us.1099-oid.0.box6", 50);
    set(&mut g, "us.1099-oid.0.box10", 20);
    set(&mut g, "us.1099-g.0.interest", 30);
    g.set_value("us.1099-oid.0.is_oid_net_of_premium", Value::Bool(false));
    g.set_value(
        "us.1099-oid.0.is_interest_net_of_premium",
        Value::Bool(false),
    );
    g.set_value("us.1099-oid.0.is_amortization_elected", Value::Bool(true));
    g.recompute_all();
    assert_eq!(value(&g, "us.schb.l4"), d(660));
    assert_eq!(value(&g, "us.documents.tax_exempt_interest"), Money::ZERO);
    assert_eq!(g.get_value("us.schb.required").as_bool(), Some(true));
}

#[test]
fn negative_net_benefits_and_missing_mfs_answer_do_not_silently_file() {
    let mut g = graph("single");
    set(&mut g, "us.ssa-1099.0.box5", -4000);
    g.recompute_all();
    assert_eq!(ss(&g), Money::ZERO);
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|x| x.message.contains("repayment_credit"))
    );
    let mut g = graph("mfs");
    set(&mut g, "us.ssa-1099.0.box5", 4000);
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|x| x.message.contains("Confirm whether you lived apart"))
    );
    g.set_value("us.married.lived_apart_all_year", Value::Bool(true));
    g.recompute_all();
    assert_eq!(g.get_value("us.f1040.l6d").as_bool(), Some(true));
}

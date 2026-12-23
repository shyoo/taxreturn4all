use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;
fn d(n: i64) -> Money {
    Money::from_dollars(n)
}
fn graph() -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1986-01-01".parse().unwrap()),
    );
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g
}
fn amounts(g: &mut Graph, facts: &[(&str, i64)]) {
    for (key, n) in facts {
        g.set_value(*key, Value::Money(d(*n)));
    }
    g.recompute_all();
}
fn check(g: &Graph, key: &str, n: i64) {
    assert_eq!(g.get_value(key).as_money(), Some(d(n)), "{key}");
}
fn joint(g: &mut Graph) {
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.spouse.dob", Value::Date("1986-01-01".parse().unwrap()));
}
#[test]
fn pub590a_2025_general_compensation_spousal_age_and_missed_contribution_examples() {
    for (comp, expected) in [(24000, 7000), (3500, 3500)] {
        let mut g = graph();
        amounts(
            &mut g,
            &[
                ("us.w2.0.box1", comp),
                ("us.ira_contributions.taxpayer", 7000),
            ],
        );
        check(&g, "us.ira.taxpayer.contribution_limit", expected);
    }
    let mut g = graph();
    joint(&mut g);
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 30000),
            ("us.ira.taxpayer.compensation", 0),
            ("us.ira.spouse.compensation", 30000),
            ("us.ira_contributions.taxpayer", 7000),
            ("us.ira_contributions.spouse", 7000),
        ],
    );
    check(&g, "us.sch1.l20", 14000);
    let mut g = graph();
    joint(&mut g);
    for p in ["taxpayer", "spouse"] {
        g.set_value(
            format!("us.{p}.dob"),
            Value::Date("1972-01-01".parse().unwrap()),
        );
    }
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 51800),
            ("us.ira.taxpayer.compensation", 3800),
            ("us.ira.spouse.compensation", 48000),
            ("us.ira_contributions.taxpayer", 8000),
            ("us.ira_contributions.spouse", 8000),
        ],
    );
    check(&g, "us.sch1.l20", 16000);
    g.set_value("us.filing_status", Value::Enum("single".into()));
    amounts(&mut g, &[("us.w2.0.box1", 3800)]);
    check(&g, "us.ira.taxpayer.contribution_limit", 3800);
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 30000),
            ("us.ira_contributions.taxpayer", 3000),
        ],
    );
    check(&g, "us.sch1.l20", 3000);
}
#[test]
fn pub590a_2025_reduced_deduction_examples_and_published_rounding_discrepancy() {
    let mut g = graph();
    joint(&mut g);
    g.set_value("us.taxpayer.covered_by_workplace_plan", Value::Bool(true));
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 117500),
            ("us.1099-int.0.box1", 9000),
            ("us.ira_contributions.taxpayer", 7000),
            ("us.ira_contributions.spouse", 7000),
        ],
    );
    // Publication prints 6,825 although both worksheet line4 and i1040 p98 require rounding UP to $10.
    check(&g, "us.ira.taxpayer.deduction", 6830);
    check(&g, "us.ira.spouse.deduction", 7000);
    check(&g, "us.f8606.taxpayer.l1", 170);
    amounts(
        &mut g,
        &[("us.w2.0.box1", 45500), ("us.1099-int.0.box1", 193000)],
    );
    check(&g, "us.ira.taxpayer.deduction", 0);
    check(&g, "us.ira.spouse.deduction", 5250);
    check(&g, "us.f8606.spouse.l1", 1750);
    let mut g = graph();
    g.set_value("us.taxpayer.covered_by_workplace_plan", Value::Bool(true));
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 72000),
            ("us.1099-int.0.box1", 18000),
            ("us.ira_contributions.taxpayer", 7000),
        ],
    );
    check(&g, "us.ira.taxpayer.deduction", 0);
    check(&g, "us.f8606.taxpayer.l1", 7000);
}
#[test]
fn ira_phaseout_edges_and_mfs_spouse_coverage() {
    for (magi, expected) in [(79000, 7000), (79001, 7000), (88999, 200), (89000, 0)] {
        let mut g = graph();
        g.set_value("us.taxpayer.covered_by_workplace_plan", Value::Bool(true));
        amounts(
            &mut g,
            &[
                ("us.w2.0.box1", magi),
                ("us.ira_contributions.taxpayer", 7000),
            ],
        );
        check(&g, "us.sch1.l20", expected);
    }
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfs".into()));
    g.set_value("us.spouse.covered_by_workplace_plan", Value::Bool(true));
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 5000),
            ("us.ira_contributions.taxpayer", 5000),
        ],
    );
    check(&g, "us.sch1.l20", 3500);
    g.set_value("us.spouse.lived_apart_all_year", Value::Bool(true));
    g.recompute_all();
    check(&g, "us.sch1.l20", 5000);
}
#[test]
fn pub590b_2025_rose_worksheet_1_1_and_8606_override() {
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 70000),
            ("us.ira_contributions.taxpayer", 2000),
            ("us.ira.taxpayer.elected_deduction", 1500),
            ("us.ira.taxpayer.prior_basis", 300),
            ("us.ira.taxpayer.additional_conversions", 5000),
            ("us.ira.taxpayer.year_end_value", 20000),
        ],
    );
    for (key, n) in [
        ("us.ira.taxpayer.preliminary_taxable", 4540),
        ("us.f8606.taxpayer.l1", 500),
        ("us.f8606.taxpayer.l13", 460),
        ("us.f8606.taxpayer.l14", 340),
        ("us.f8606.taxpayer.l17", 460),
        ("us.f8606.taxpayer.l18", 4540),
    ] {
        check(&g, key, n);
    }
}
#[test]
fn i8606_2025_line4_election_and_synthetic_pro_rata_basis() {
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 40000),
            ("us.ira_contributions.taxpayer", 4000),
            ("us.ira.taxpayer.elected_deduction", 3000),
            ("us.ira.taxpayer.contributions_in_2026", 0),
        ],
    );
    check(&g, "us.f8606.taxpayer.l1", 1000);
    check(&g, "us.f8606.taxpayer.l4", 0);
    check(&g, "us.f8606.taxpayer.l14", 1000);
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.ira.taxpayer.prior_basis", 6000),
            ("us.ira.taxpayer.year_end_value", 90000),
            ("us.ira.taxpayer.additional_distributions", 10000),
        ],
    );
    check(&g, "us.f8606.taxpayer.l12", 600);
    check(&g, "us.f8606.taxpayer.l14", 5400);
    check(&g, "us.f1040.l4b", 9400);
}
#[test]
fn pub590b_2025_roth_ordering_amelia_example() {
    let mut g = graph();
    for key in [
        "us.ira.taxpayer.roth_history_confirmed",
        "us.ira.taxpayer.roth_is_age_59_half",
    ] {
        g.set_value(key, Value::Bool(true));
    }
    amounts(
        &mut g,
        &[
            ("us.ira.taxpayer.roth_distributions", 7000),
            ("us.ira.taxpayer.roth_contribution_basis", 5000),
            ("us.ira.taxpayer.roth_conversion_basis", 80000),
        ],
    );
    check(&g, "us.f8606.taxpayer.l23", 2000);
    check(&g, "us.f8606.taxpayer.l25c", 0);
}
#[test]
fn pub590a_2025_excess_and_absorption_examples() {
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 31000),
            ("us.ira_contributions.taxpayer", 7500),
            ("us.ira.taxpayer.excise_year_end_value", 7505),
        ],
    );
    check(&g, "us.f5329.taxpayer.l15", 500);
    check(&g, "us.f5329.taxpayer.l17", 30);
    check(&g, "us.sch2.l8", 30);
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.w2.0.box1", 1500),
            ("us.ira_contributions.taxpayer", 1100),
            ("us.retirement.taxpayer.prior_traditional_excess", 400),
            (
                "us.retirement.taxpayer.prior_traditional_excess_tax_paid",
                24,
            ),
        ],
    );
    check(&g, "us.f5329.taxpayer.l10", 400);
    check(&g, "us.f5329.taxpayer.l14", 0);
    check(&g, "us.sch1.l20", 1500);
}
#[test]
fn pub590a_2025_timely_corrected_earnings_exception_21() {
    let mut g = graph();
    g.set_value(
        "us.retirement.taxpayer.exception_confirmed",
        Value::Bool(true),
    );
    g.set_value(
        "us.retirement.taxpayer.exception_code",
        Value::Enum("21".into()),
    );
    // Principal timely returned is excluded from entered tax-year contributions. Earnings remain taxable.
    amounts(
        &mut g,
        &[
            ("us.ira.taxpayer.additional_distributions", 50),
            ("us.ira.taxpayer.prior_basis", 0),
            ("us.ira.taxpayer.year_end_value", 0),
            ("us.retirement.taxpayer.early_taxable", 50),
            ("us.retirement.taxpayer.exception_amount", 50),
        ],
    );
    check(&g, "us.f1040.l4b", 50);
    check(&g, "us.f5329.taxpayer.l4", 0);
    check(&g, "us.f5329.taxpayer.l17", 0);
}
#[test]
fn pub590b_2025_early_distribution_and_simple_25_percent() {
    let mut g = graph();
    g.set_value("us.1099-r.0.box7", Value::Enum("1".into()));
    g.set_value("us.1099-r.0.box7.ira_sep_simple", Value::Bool(true));
    amounts(
        &mut g,
        &[
            ("us.1099-r.0.box1", 3000),
            ("us.1099-r.0.box2a", 3000),
            ("us.ira.taxpayer.prior_basis", 0),
            ("us.ira.taxpayer.year_end_value", 0),
        ],
    );
    check(&g, "us.f1040.l4b", 3000);
    check(&g, "us.f5329.taxpayer.l4", 300);
    check(&g, "us.sch2.l8", 300);
    // A direct Schedule 2 entry for the same distribution must not be added silently.
    g.set_value(
        "us.early_distribution.is_code1_no_exception",
        Value::Bool(true),
    );
    amounts(&mut g, &[("us.early_distribution.taxable", 3000)]);
    assert!(g.get_diagnostics().iter().any(|d| {
        matches!(d.severity, t4a_graph::Severity::Unsupported)
            && d.ids.iter().any(|id| id == "us.early_distribution.taxable")
    }));
    g.set_value("us.early_distribution.is_code1_no_exception", Value::Absent);
    g.set_value("us.early_distribution.taxable", Value::Absent);
    g.set_value("us.1099-r.0.box7", Value::Enum("S".into()));
    g.recompute_all();
    check(&g, "us.f5329.taxpayer.l4", 750);
}
#[test]
fn i5329_2025_roth_full_liquidation_example() {
    let mut g = graph();
    g.set_value(
        "us.ira.taxpayer.roth_full_liquidation_confirmed",
        Value::Bool(true),
    );
    amounts(
        &mut g,
        &[
            ("us.retirement.taxpayer.prior_roth_excess", 1000),
            ("us.retirement.taxpayer.prior_roth_excess_tax_paid", 60),
            ("us.ira.taxpayer.roth_qualified_distributions", 800),
        ],
    );
    check(&g, "us.f5329.taxpayer.l18", 1000);
    check(&g, "us.f5329.taxpayer.l20", 1000);
    check(&g, "us.f5329.taxpayer.l24", 0);
}
#[test]
fn missing_basis_and_specialty_exception_are_explicit_diagnostics() {
    let mut g = graph();
    amounts(
        &mut g,
        &[
            ("us.ira.taxpayer.additional_distributions", 1000),
            ("us.retirement.taxpayer.exception_amount", 100),
            ("us.retirement.taxpayer.early_taxable", 1000),
        ],
    );
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("Confirm aggregate prior IRA basis"))
    );
    assert!(g.get_diagnostics().iter().any(|d| {
        d.ids
            .iter()
            .any(|i| i == "us.retirement.taxpayer.exception_amount")
    }));
}

#[test]
fn pub590a_2025_roth_worksheet_example_and_phaseout_edges() {
    // p40 prose says MAGI150000 and result6530; p44 actual worksheet says151000 and6540.
    for (income, capacity) in [(150000, 7000), (151000, 6540), (164999, 200), (165000, 0)] {
        let mut g = graph();
        amounts(
            &mut g,
            &[
                ("us.w2.0.box1", income),
                ("us.ira.taxpayer.roth_contributions", 7000),
                ("us.ira.taxpayer.roth_year_end_value", 7000),
            ],
        );
        check(&g, "us.ira.taxpayer.roth_capacity", capacity);
    }
}

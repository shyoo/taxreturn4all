use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];
fn d(n: i64) -> Value {
    Value::Money(Money::from_dollars(n))
}
fn graph() -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1980-06-15".parse().unwrap()),
    );
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g
}
fn coverage(g: &mut Graph, owner: &str, values: [&str; 12]) {
    for (month, val) in MONTHS.iter().zip(values) {
        g.set_value(
            format!("us.hsa.{owner}.months.{month}.coverage"),
            Value::Enum(val.into()),
        );
    }
    g.set_value(
        format!("us.hsa.{owner}.is_eligibility_confirmed"),
        Value::Bool(true),
    );
}
fn amount(g: &Graph, line: &str) -> Money {
    g.get_value(&format!("us.f8889.taxpayer.{line}"))
        .as_money()
        .unwrap()
}
#[test]
fn pub969_page6_last_month_worked_examples_preserve_future_obligation() {
    // IRS examples expressly put recapture on the 2026 return; it is not 2025 income.
    let mut g = graph();
    let mut months = ["none"; 12];
    months[11] = "family";
    coverage(&mut g, "taxpayer", months);
    g.set_value("us.hsa.taxpayer.use_last_month_rule", Value::Bool(true));
    g.set_value("us.hsa.taxpayer.contributions", d(8550));
    assert_eq!(amount(&g, "ws.limit.limitation"), Money::from_cents(71250));
    assert_eq!(amount(&g, "l13"), Money::from_dollars(8550));
    assert_eq!(
        amount(&g, "future_testing_obligation"),
        Money::from_cents(783750)
    );
    assert_eq!(amount(&g, "l18"), Money::ZERO);
    let mut months = ["self_only"; 12];
    months[10] = "family";
    months[11] = "family";
    coverage(&mut g, "taxpayer", months);
    assert_eq!(amount(&g, "ws.limit.total"), Money::from_dollars(60100));
    assert_eq!(amount(&g, "ws.limit.limitation"), Money::from_cents(500833));
    assert_eq!(
        amount(&g, "future_testing_obligation"),
        Money::from_cents(354167)
    );
}
#[test]
fn pub969_pages6_7_catch_up_and_medicare_example() {
    let mut g = graph();
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1960-07-15".parse().unwrap()),
    );
    coverage(&mut g, "taxpayer", ["self_only"; 12]);
    g.set_value("us.hsa.taxpayer.contributions", d(5300));
    assert_eq!(amount(&g, "l3"), Money::from_dollars(5300));
    let mut months = ["none"; 12];
    months[..6].fill("self_only");
    coverage(&mut g, "taxpayer", months);
    assert_eq!(amount(&g, "l3"), Money::from_dollars(2650));
    assert_eq!(amount(&g, "l13"), Money::from_dollars(2650));
    assert_eq!(
        amount(&g, "excess_contributions"),
        Money::from_dollars(2650)
    );
}
#[test]
fn monthly_limit_and_age55_edges() {
    let mut g = graph();
    coverage(&mut g, "taxpayer", ["self_only"; 12]);
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1971-01-01".parse().unwrap()),
    );
    assert_eq!(amount(&g, "l3"), Money::from_dollars(4300));
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1970-12-31".parse().unwrap()),
    );
    assert_eq!(amount(&g, "l3"), Money::from_dollars(5300));
    coverage(&mut g, "taxpayer", ["none"; 12]);
    assert_eq!(amount(&g, "l3"), Money::ZERO);
}
#[test]
fn married_family_allocation_and_separate_catch_up() {
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1968-01-01".parse().unwrap()),
    );
    g.set_value("us.spouse.dob", Value::Date("1970-01-01".parse().unwrap()));
    coverage(&mut g, "taxpayer", ["family"; 12]);
    coverage(&mut g, "spouse", ["self_only"; 12]);
    assert_eq!(amount(&g, "l6"), Money::from_dollars(4275));
    assert_eq!(amount(&g, "l7"), Money::from_dollars(1000));
    assert_eq!(amount(&g, "l8"), Money::from_dollars(5275));
    g.set_value("us.hsa.taxpayer.family_allocation", d(6000));
    g.set_value(
        "us.hsa.taxpayer.is_family_allocation_confirmed",
        Value::Bool(true),
    );
    g.set_value("us.hsa.spouse.family_allocation", d(2550));
    g.set_value(
        "us.hsa.spouse.is_family_allocation_confirmed",
        Value::Bool(true),
    );
    assert_eq!(amount(&g, "l8"), Money::from_dollars(7000));
}
#[test]
fn employer_adjustment_excess_return_and_qualified_distributions() {
    let mut g = graph();
    coverage(&mut g, "taxpayer", ["self_only"; 12]);
    g.set_value("us.hsa.taxpayer.contributions", d(4000));
    // Mapping is a derived node; use owner-assigned W-2 code W as the external document input.
    g.set_value("us.w2.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.w2.0.box12a.code", Value::Enum("W".into()));
    g.set_value("us.w2.0.box12a.amount", d(1500));
    g.set_value("us.hsa.taxpayer.employer_for_prior_year", d(200));
    g.set_value("us.hsa.taxpayer.employer_next_year_for_current", d(100));
    assert_eq!(amount(&g, "l9"), Money::from_dollars(1400));
    assert_eq!(amount(&g, "l13"), Money::from_dollars(2900));
    assert_eq!(
        amount(&g, "excess_contributions"),
        Money::from_dollars(1100)
    );
    g.set_value("us.hsa.taxpayer.returned_personal_excess", d(1100));
    assert_eq!(amount(&g, "excess_contributions"), Money::ZERO);
}
#[test]
fn taxable_distribution_penalty_and_partial_exception() {
    let mut g = graph();
    g.set_value("us.1099-sa.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.1099-sa.0.box1", d(5000));
    g.set_value("us.1099-sa.0.box3", Value::Enum("1".into()));
    g.set_value("us.1099-sa.0.box5.hsa", Value::Bool(true));
    g.set_value("us.hsa.taxpayer.qualified_expenses", d(3000));
    g.set_value(
        "us.hsa.taxpayer.is_expense_qualification_confirmed",
        Value::Bool(true),
    );
    assert_eq!(amount(&g, "l16"), Money::from_dollars(2000));
    assert_eq!(amount(&g, "l17b"), Money::from_dollars(400));
    g.set_value("us.hsa.taxpayer.exception_distributions", d(500));
    g.set_value("us.hsa.taxpayer.is_exception_confirmed", Value::Bool(true));
    assert_eq!(amount(&g, "l17b"), Money::from_dollars(300));
    assert_eq!(g.get_value("us.f8889.taxpayer.l17a"), &Value::Bool(true));
}
#[test]
fn prior_testing_failure_recapture_and_death_disability_exception() {
    let mut g = graph();
    g.set_value("us.hsa.taxpayer.prior_testing_failed", Value::Bool(true));
    g.set_value("us.hsa.taxpayer.prior_testing_contributions", d(8300));
    g.set_value("us.hsa.taxpayer.prior_testing_monthly_limit", d(5000));
    assert_eq!(amount(&g, "l18"), Money::from_dollars(3300));
    assert_eq!(amount(&g, "l21"), Money::from_dollars(330));
    g.set_value(
        "us.hsa.taxpayer.is_testing_failure_death_or_disability",
        Value::Bool(true),
    );
    assert_eq!(amount(&g, "l18"), Money::ZERO);
}
#[test]
fn pub969_page7_qualified_funding_distribution_example_is_explicitly_unsupported() {
    // June 18 and August 17 IRA funding distributions have separate testing periods.
    // The unsupported diagnostic prevents treating these as ordinary deductible contributions.
    let mut g = graph();
    g.set_value("us.hsa.taxpayer.qualified_funding_distribution", d(4300));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("qualified_funding_distribution"))
    );
}

#[test]
fn contribution_ceiling_and_f5329_excess_are_exact_at_edge() {
    let mut g = graph();
    coverage(&mut g, "taxpayer", ["self_only"; 12]);
    g.set_value("us.hsa.taxpayer.contributions", d(4300));
    assert_eq!(amount(&g, "l13"), Money::from_dollars(4300));
    assert_eq!(amount(&g, "excess_contributions"), Money::ZERO);
    g.set_value("us.hsa.taxpayer.contributions", d(4301));
    assert_eq!(amount(&g, "l13"), Money::from_dollars(4300));
    assert_eq!(amount(&g, "excess_contributions"), Money::from_dollars(1));
    assert_eq!(g.get_value("us.sch1.l13"), &d(4300));
}

#[test]
fn timely_returned_excess_with_earnings_is_not_medical_income_or_penalty() {
    let mut g = graph();
    coverage(&mut g, "taxpayer", ["self_only"; 12]);
    g.set_value("us.hsa.taxpayer.contributions", d(5000));
    g.set_value("us.1099-sa.0.owner", Value::Enum("taxpayer".into()));
    g.set_value("us.1099-sa.0.box1", d(750));
    g.set_value("us.1099-sa.0.box2", d(50));
    g.set_value("us.1099-sa.0.box3", Value::Enum("2".into()));
    g.set_value("us.1099-sa.0.box5.hsa", Value::Bool(true));
    g.set_value("us.hsa.taxpayer.returned_personal_excess", d(700));
    g.set_value("us.hsa.taxpayer.returned_excess_distributions", d(750));
    g.set_value(
        "us.hsa.taxpayer.is_distribution_exclusion_confirmed",
        Value::Bool(true),
    );
    assert_eq!(amount(&g, "l13"), Money::from_dollars(4300));
    assert_eq!(amount(&g, "excess_contributions"), Money::ZERO);
    assert_eq!(amount(&g, "l14b"), Money::from_dollars(750));
    assert_eq!(amount(&g, "l16"), Money::ZERO);
    assert_eq!(amount(&g, "l17b"), Money::ZERO);
    assert_eq!(g.get_value("us.sch1.l8z"), &d(50));
}

#[test]
fn prior_excess_absorption_increases_hsa_deduction_without_a_graph_cycle() {
    let mut g = graph();
    coverage(&mut g, "taxpayer", ["self_only"; 12]);
    g.set_value("us.hsa.taxpayer.contributions", d(4000));
    g.set_value("us.retirement.taxpayer.prior_hsa_excess", d(500));
    g.set_value("us.retirement.taxpayer.prior_hsa_excess_tax_paid", d(30));
    assert_eq!(amount(&g, "l13"), Money::from_dollars(4300));
}

#[test]
fn agreed_family_shares_cannot_duplicate_the_common_pool() {
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    coverage(&mut g, "taxpayer", ["family"; 12]);
    coverage(&mut g, "spouse", ["family"; 12]);
    for owner in ["taxpayer", "spouse"] {
        g.set_value(format!("us.hsa.{owner}.family_allocation"), d(6000));
        g.set_value(
            format!("us.hsa.{owner}.is_family_allocation_confirmed"),
            Value::Bool(true),
        );
    }
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("allocations must add"))
    );
}

//! FTB 3532 (2025), Head of Household Filing Status Schedule, on the federal and California
//! rules together: the qualifying person comes from the federal qualifying child/relative
//! tests. Every person and amount is invented.
use t4a_ca_2025::California2025;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;
use t4a_state::StateModule;

fn text(s: &str) -> Value {
    Value::Enum(s.into())
}

fn date(y: i32, m: u8, d: u8) -> Value {
    Value::Date(Date::new(y, m, d))
}

/// A never-married head of household with one son living at home all year (as in P03).
fn graph() -> Graph {
    let mut g = Graph::new();
    t4a_fed_2025::register(&mut g, &mut InterviewRegistry::new()).unwrap();
    California2025.register_rules(&mut g).unwrap();
    for (id, value) in [
        ("us.filing_status", text("hoh")),
        ("us.taxpayer.marital_status_dec31", text("never_married")),
        ("us.taxpayer.dob", date(1991, 7, 30)),
        ("us.taxpayer.paid_over_half_home_costs", Value::Bool(true)),
        ("ca.residency", text("full_year_resident")),
        ("ca.health_coverage.full_year", Value::Bool(true)),
    ] {
        g.set_value(id, value);
    }
    child(&mut g, 0, "son", date(2021, 8, 9));
    g.recompute_all();
    g
}

fn child(g: &mut Graph, n: usize, relationship: &str, dob: Value) {
    for (field, value) in [
        ("relationship", text(relationship)),
        ("dob", dob),
        ("citizenship", text("us_citizen")),
        ("months_lived_with_taxpayer", Value::Integer(12)),
        ("gross_income", Value::Money(Money::ZERO)),
        ("taxpayer_provided_over_half_support", Value::Bool(true)),
    ] {
        g.set_value(format!("us.person.{n}.{field}"), value);
    }
}

/// Diagnostics raised by the FTB 3532 completeness check.
fn problems(g: &Graph) -> Vec<(Severity, String)> {
    g.diagnostics_by_node()
        .filter(|(node, _)| *node == "ca.f3532.check")
        .map(|(_, d)| (d.severity, d.message.clone()))
        .collect()
}

fn has(g: &Graph, severity: Severity, needle: &str) -> bool {
    problems(g)
        .iter()
        .any(|(s, m)| *s == severity && m.contains(needle))
}

fn checked(g: &Graph, id: &str) -> bool {
    g.get_value(id) == &Value::Bool(true)
}

#[test]
fn i3532_never_married_defaults_to_box_1a_and_prints_the_first_child() {
    let g = graph();
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert!(checked(&g, "ca.f3532.required"));
    assert!(checked(&g, "ca.f3532.l1a"));
    for id in [
        "ca.f3532.l1b",
        "ca.f3532.l1e",
        "ca.f3532.l1f",
        "ca.f3532.l2b",
    ] {
        assert!(!checked(&g, id), "{id}");
    }
    assert!(checked(&g, "ca.f3532.l2a"));
    assert_eq!(g.get_value("ca.f3532.person"), &Value::Integer(0));
    assert_eq!(
        g.get_value("ca.f3532.l3.dob"),
        &Value::Text("08/09/2021".into())
    );
    // Under 19: "If not, go to line 4", so 3a/3b stay unanswered.
    for id in ["l3a.yes", "l3a.no", "l3b.yes", "l3b.no"] {
        assert!(!checked(&g, &format!("ca.f3532.{id}")), "{id}");
    }
    assert_eq!(g.get_value("ca.f3532.l4"), &Value::Money(Money::ZERO));
    assert_eq!(g.get_value("ca.f3532.l5"), &Value::Integer(365));
}

#[test]
fn i3532_line_1_other_marital_statuses_need_the_explicit_box() {
    let mut g = graph();
    g.set_value("us.taxpayer.marital_status_dec31", text("divorced"));
    assert!(has(&g, Severity::Error, "line 1"));
    assert!(!checked(&g, "ca.f3532.l1a"));
    g.set_value("ca.ftb3532.marital_status", text("final_decree"));
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert!(checked(&g, "ca.f3532.l1d"));
    // A married-at-year-end box contradicts a federal "divorced".
    g.set_value("ca.ftb3532.marital_status", text("married_lived_apart"));
    assert!(has(&g, Severity::Error, "conflicts"));
}

#[test]
fn i3532_married_filer_living_with_spouse_in_last_six_months_cannot_qualify() {
    let mut g = graph();
    g.set_value("us.taxpayer.marital_status_dec31", text("married"));
    g.set_value("ca.ftb3532.marital_status", text("married_lived_together"));
    g.set_value("ca.ftb3532.lived_together.0.from", date(2025, 1, 1));
    g.set_value("ca.ftb3532.lived_together.0.to", date(2025, 3, 31));
    g.set_value(
        "us.taxpayer.spouse_lived_in_home_last_6_months",
        Value::Bool(false),
    );
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert!(checked(&g, "ca.f3532.l1f"));
    assert_eq!(
        g.get_value("ca.f3532.l1f.0.from"),
        &Value::Text("01/01/2025".into())
    );
    assert_eq!(
        g.get_value("ca.f3532.l1f.0.to"),
        &Value::Text("03/31/2025".into())
    );
    // A second period that runs into July.
    g.set_value("ca.ftb3532.lived_together.1.from", date(2025, 6, 1));
    g.set_value("ca.ftb3532.lived_together.1.to", date(2025, 7, 15));
    assert!(has(&g, Severity::Error, "after June 30"));
    g.set_value("ca.ftb3532.lived_together.1.from", Value::Absent);
    g.set_value("ca.ftb3532.lived_together.1.to", Value::Absent);
    // The federal fact says the spouse lived in the home in the last six months.
    g.set_value(
        "us.taxpayer.spouse_lived_in_home_last_6_months",
        Value::Bool(true),
    );
    assert!(has(&g, Severity::Error, "last six months"));
    // A third lived-together period has no room on the form.
    g.set_value(
        "us.taxpayer.spouse_lived_in_home_last_6_months",
        Value::Bool(false),
    );
    g.set_value("ca.ftb3532.lived_together.2.from", date(2025, 5, 1));
    g.set_value("ca.ftb3532.lived_together.2.to", date(2025, 5, 2));
    assert!(has(&g, Severity::Unsupported, "two lived-together periods"));
}

#[test]
fn i3532_married_filer_needs_a_child_as_qualifying_person() {
    let mut g = graph();
    g.set_value("us.taxpayer.marital_status_dec31", text("married"));
    g.set_value("ca.ftb3532.marital_status", text("married_lived_apart"));
    g.set_value(
        "us.taxpayer.spouse_lived_in_home_last_6_months",
        Value::Bool(false),
    );
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert!(checked(&g, "ca.f3532.l1e"));
    g.set_value("us.person.0.relationship", text("nephew"));
    assert!(has(&g, Severity::Error, "considered unmarried"));
}

fn parent_graph(gross_income: i64) -> Graph {
    let mut g = graph();
    child(&mut g, 0, "parent", date(1958, 4, 2));
    g.set_value(
        "us.person.0.gross_income",
        Value::Money(Money::from_dollars(gross_income)),
    );
    g.set_value("ca.ftb3532.qualifying_person", Value::Integer(0));
    g
}

#[test]
fn i3532_line_4_qualifying_relative_gross_income_must_be_under_5200() {
    let g = parent_graph(5_200);
    assert!(has(&g, Severity::Error, "less than $5200"));
    let g = parent_graph(5_199);
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert!(checked(&g, "ca.f3532.l2d"));
    assert_eq!(
        g.get_value("ca.f3532.l4"),
        &Value::Money(Money::from_dollars(5_199))
    );
    // A 67-year-old parent answers 3a and 3b.
    assert!(checked(&g, "ca.f3532.l3a.no"));
    assert!(checked(&g, "ca.f3532.l3b.no"));
    assert!(!checked(&g, "ca.f3532.l3a.yes"));
    assert_eq!(g.get_value("ca.f3532.l5"), &Value::Integer(365));
}

#[test]
fn i3532_parent_living_elsewhere_is_unsupported() {
    let mut g = parent_graph(1_000);
    g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(0));
    g.set_value(
        "us.person.0.taxpayer_paid_over_half_parent_home",
        Value::Bool(true),
    );
    assert!(has(&g, Severity::Unsupported, "parent rule"));
}

#[test]
fn i3532_person_19_or_older_answers_lines_3a_and_3b() {
    let mut g = graph();
    g.set_value("us.person.0.dob", date(2004, 3, 1));
    g.set_value("us.person.0.is_full_time_student", Value::Bool(true));
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert!(checked(&g, "ca.f3532.l3a.yes"));
    assert!(!checked(&g, "ca.f3532.l3a.no"));
    assert!(checked(&g, "ca.f3532.l3b.no"));
    assert!(!checked(&g, "ca.f3532.l3b.yes"));
}

#[test]
fn i3532_line_5_under_183_days_is_an_error_and_explicit_days_print() {
    let mut g = graph();
    g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(7));
    assert!(has(&g, Severity::Error, "enter the number of days"));
    g.set_value("ca.ftb3532.person.0.days", Value::Integer(182));
    assert!(has(&g, Severity::Error, "more than half the year"));
    g.set_value("ca.ftb3532.person.0.days", Value::Integer(183));
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert_eq!(g.get_value("ca.f3532.l5"), &Value::Integer(183));
}

#[test]
fn i3532_birth_in_2025_is_365_days() {
    let mut g = graph();
    g.set_value("us.person.0.dob", date(2025, 10, 3));
    g.set_value("us.person.0.months_lived_with_taxpayer", Value::Integer(3));
    g.set_value(
        "us.person.0.residency_birth_death_exception_confirmed",
        Value::Bool(true),
    );
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert_eq!(g.get_value("ca.f3532.l5"), &Value::Integer(365));
}

#[test]
fn i3532_part_ii_unrelated_person_cannot_qualify() {
    let mut g = graph();
    child(&mut g, 1, "unrelated", date(1990, 1, 1));
    g.set_value("ca.ftb3532.qualifying_person", Value::Integer(1));
    assert!(has(&g, Severity::Error, "must be related to you"));
    for id in ["l2a", "l2b", "l2c", "l2d", "l2e"] {
        assert!(!checked(&g, &format!("ca.f3532.{id}")), "{id}");
    }
}

#[test]
fn i3532_explicit_qualifying_person_choice_prints_that_person() {
    let mut g = graph();
    child(&mut g, 1, "daughter", date(2016, 2, 17));
    assert_eq!(g.get_value("ca.f3532.person"), &Value::Integer(0));
    g.set_value("ca.ftb3532.qualifying_person", Value::Integer(1));
    assert!(problems(&g).is_empty(), "{:?}", problems(&g));
    assert_eq!(g.get_value("ca.f3532.person"), &Value::Integer(1));
    assert_eq!(
        g.get_value("ca.f3532.l3.dob"),
        &Value::Text("02/17/2016".into())
    );
    // A listed person who is not a qualifying child or relative is refused.
    g.set_value("us.person.1.months_lived_with_taxpayer", Value::Integer(2));
    assert!(has(&g, Severity::Error, "does not pass"));
    // A nonresident-alien qualifying person is outside the supported cases.
    g.set_value("us.person.1.months_lived_with_taxpayer", Value::Integer(12));
    g.set_value("us.person.1.citizenship", text("other"));
    assert!(has(&g, Severity::Unsupported, "not a U.S. citizen"));
}

#[test]
fn i3532_other_filing_statuses_print_nothing() {
    let mut g = graph();
    g.set_value("us.filing_status", text("single"));
    assert!(!checked(&g, "ca.f3532.required"));
    assert!(!checked(&g, "ca.f3532.l1a"));
    assert!(g.get_value("ca.f3532.l5").is_absent());
    assert!(problems(&g).is_empty());
}

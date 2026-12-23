use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::{Money, Rate};
fn graph(status: &str, wages: i64) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum(status.into()));
    for p in ["taxpayer", "spouse"] {
        g.set_value(
            format!("us.{p}.dob"),
            Value::Date("1980-06-01".parse().unwrap()),
        );
    }
    g.set_value("us.eic.opt_out", Value::Bool(true));
    amount(&mut g, "us.w2.0.box1", wages);
    g
}
fn amount(g: &mut Graph, id: &str, n: i64) {
    g.set_value(id, Value::Money(Money::from_dollars(n)));
}
fn check(g: &Graph, id: &str, n: i64) {
    assert_eq!(
        g.get_value(id).as_money(),
        Some(Money::from_dollars(n)),
        "{id}"
    );
}
fn contribution(g: &mut Graph, n: i64) {
    g.set_value("us.w2.0.box12a.code", Value::Text("D".into()));
    amount(g, "us.w2.0.box12a.amount", n);
}
#[test]
fn f8880_2025_line4_official_example() {
    let mut g = graph("mfj", 45000);
    amount(&mut g, "us.taxpayer.saver_distributions", 5000);
    amount(&mut g, "us.spouse.saver_distributions", 2000);
    amount(
        &mut g,
        "us.spouse.saver_distributions_non_joint_years",
        2000,
    );
    g.recompute_all();
    check(&g, "us.f8880.l4.a", 5000);
    check(&g, "us.f8880.l4.b", 7000);
}
#[test]
fn every_rate_threshold_includes_upper_endpoint_and_qss_uses_other_column() {
    for (status, limits) in [
        ("single", [23750, 25500, 39500]),
        ("mfs", [23750, 25500, 39500]),
        ("qss", [23750, 25500, 39500]),
        ("hoh", [35625, 38250, 59250]),
        ("mfj", [47500, 51000, 79000]),
    ] {
        let mut g = graph(status, 0);
        contribution(&mut g, 2000);
        for (i, limit) in limits.into_iter().enumerate() {
            for (agi, rate) in [(limit, [50, 20, 10][i]), (limit + 1, [20, 10, 0][i])] {
                amount(&mut g, "us.w2.0.box1", agi);
                g.recompute_all();
                assert_eq!(
                    g.get_value("us.f8880.l9").as_rate(),
                    Some(Rate::new(rate, 100)),
                    "{status} {agi}"
                );
                check(&g, "us.f8880.l10", 20 * rate as i64);
            }
        }
    }
}
#[test]
fn synthetic_spec_examples_and_credit_limit() {
    let mut g = graph("single", 24000);
    amount(&mut g, "us.ira.taxpayer.roth_contributions", 1500);
    g.recompute_all();
    check(&g, "us.f8880.l6.a", 1500);
    check(&g, "us.f8880.l10", 300);
    check(&g, "us.sch3.l4", 300);
    let mut g = graph("mfj", 45000);
    contribution(&mut g, 3000);
    amount(&mut g, "us.ira.spouse.roth_contributions", 1000);
    g.recompute_all();
    check(&g, "us.f8880.l7", 3000);
    check(&g, "us.f8880.l10", 1500);
    assert_eq!(g.get_value("us.f8880.l12"), g.get_value("us.f8880.l11"));
    let mut g = graph("hoh", 36000);
    amount(&mut g, "us.ira.taxpayer.roth_contributions", 2500);
    g.recompute_all();
    check(&g, "us.f8880.l10", 400);
    let mut g = graph("single", 20000);
    contribution(&mut g, 2000);
    amount(&mut g, "us.taxpayer.saver_distributions", 1200);
    g.recompute_all();
    check(&g, "us.f8880.l10", 400);
}
#[test]
fn age_student_dependent_and_nonjoint_spouse() {
    for (dob, expected) in [("2008-01-01", 1000), ("2008-01-02", 0)] {
        let mut g = graph("single", 20000);
        contribution(&mut g, 2000);
        g.set_value("us.taxpayer.dob", Value::Date(dob.parse().unwrap()));
        g.recompute_all();
        check(&g, "us.f8880.l10", expected);
    }
    for flag in [
        "us.taxpayer.is_student_5_months",
        "us.taxpayer.claimed_as_dependent",
    ] {
        let mut g = graph("single", 15000);
        contribution(&mut g, 1000);
        g.set_value(flag, Value::Bool(true));
        g.recompute_all();
        check(&g, "us.f8880.l10", 0);
    }
    let mut g = graph("single", 20000);
    amount(&mut g, "us.spouse.voluntary_employee_contrib", 2000);
    g.recompute_all();
    check(&g, "us.f8880.l6.b", 0);
}
#[test]
fn w2_codes_owner_and_code_g_employee_portion() {
    for code in ["D", "E", "F", "H", "S", "AA", "BB", "EE"] {
        let mut g = graph("single", 20000);
        contribution(&mut g, 1000);
        g.set_value("us.w2.0.box12a.code", Value::Text(code.into()));
        g.recompute_all();
        check(&g, "us.f8880.l2.a", 1000);
    }
    let mut g = graph("mfj", 45000);
    contribution(&mut g, 2000);
    g.set_value("us.w2.0.owner", Value::Enum("spouse".into()));
    g.set_value("us.w2.0.box12a.code", Value::Text("G".into()));
    amount(&mut g, "us.w2.0.box12a.saver_eligible_amount", 500);
    g.recompute_all();
    check(&g, "us.f8880.l2.a", 0);
    check(&g, "us.f8880.l2.b", 500);
}
#[test]
fn traditional_5498_contributions_reused_and_able_requires_confirmation() {
    let mut g = graph("single", 25000);
    amount(&mut g, "us.5498.0.box1", 1000);
    g.set_value("us.5498.0.box7.ira", Value::Bool(true));
    g.recompute_all();
    check(&g, "us.f8880.l1.a", 1000);
    check(&g, "us.f8880.l8", 24000);
    check(&g, "us.f8880.l10", 200);
    let mut g = graph("single", 20000);
    amount(&mut g, "us.taxpayer.able_contrib_2025", 1000);
    g.set_value(
        "us.taxpayer.able_designated_beneficiary_confirmed",
        Value::Bool(true),
    );
    g.recompute_all();
    check(&g, "us.f8880.l10", 500);
}

#[test]
fn unsupported_allocations_and_foreign_adjustments_are_explicit() {
    let mut g = graph("single", 20000);
    contribution(&mut g, 2000);
    g.set_value("us.w2.0.box12a.code", Value::Text("G".into()));
    g.set_value("us.f8880.has_foreign_agi_adjustment", Value::Bool(true));
    amount(&mut g, "us.taxpayer.able_contrib_2025", 1000);
    g.recompute_all();
    for id in [
        "us.w2.0.box12a.saver_eligible_amount",
        "us.f8880.has_foreign_agi_adjustment",
        "us.taxpayer.able_contrib_2025",
    ] {
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.ids.contains(&id.to_string())),
            "missing {id}"
        );
    }
}

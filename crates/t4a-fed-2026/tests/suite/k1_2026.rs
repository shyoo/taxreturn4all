//! TY2026 Schedule K-1 (Forms 1065, 1120-S, 1041) & Schedule E Parts II–III tests.
//! Spec: `research/specs/2026/us/schedule-k1.md`. All entities and amounts are synthetic.

use t4a_fed_2026::register;
use t4a_graph::{Diagnostic, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn m(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn base_graph(status: &str) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum(status.into()));
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1984-03-15".parse().unwrap()),
    );
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    if status == "mfj" {
        g.set_value("us.spouse.dob", Value::Date("1985-07-22".parse().unwrap()));
        g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    }
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g
}

fn blocking(g: &Graph) -> Vec<Diagnostic> {
    g.get_diagnostics()
        .into_iter()
        .filter(|x| matches!(x.severity, Severity::Error | Severity::Unsupported))
        .collect()
}

#[test]
fn worked_example_1_partnership_1065_se_qbi_and_incremental_parity() {
    let mut g = base_graph("mfj");
    g.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(true));
    g.set_value("us.k1.0.basis_at_risk_confirmed", Value::Bool(true));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(80_000)));
    g.set_value("us.k1.0.guaranteed_payments", Value::Money(d(20_000)));
    g.set_value("us.k1.0.se_earnings", Value::Money(d(100_000)));
    g.set_value("us.k1.0.qbi_income", Value::Money(d(80_000)));
    g.set_value("us.k1.0.interest", Value::Money(d(1_000)));

    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
    assert_eq!(m(&g, "us.sche.l29a_k"), d(100_000));
    assert_eq!(m(&g, "us.sche.l32"), d(100_000));
    assert_eq!(m(&g, "us.sche.l41"), d(100_000));
    assert_eq!(m(&g, "us.schse.taxpayer.l4a"), d(92_350));
    assert_eq!(m(&g, "us.schse.taxpayer.l10"), d(11_451));
    assert_eq!(m(&g, "us.schse.taxpayer.l11"), d(2_678));
    assert_eq!(m(&g, "us.schse.taxpayer.l12"), d(14_129));
    assert_eq!(m(&g, "us.sch1.l15"), d(7_065));
    assert_eq!(m(&g, "us.f1040.l11b"), d(93_935));
    assert_eq!(m(&g, "us.f8995.l11"), d(61_735));
    assert_eq!(m(&g, "us.f8995.l15"), d(12_347));
    assert_eq!(m(&g, "us.f1040.l15"), d(49_388));

    let inc_tax = m(&g, "us.f1040.l24");
    g.recompute_all();
    assert_eq!(m(&g, "us.f1040.l24"), inc_tax);
}

#[test]
fn worked_example_2_scorp_1120s_passive_niit_and_f8995a_phasein() {
    let mut g = base_graph("single");
    g.set_value("us.w2.0.box1", Value::Money(d(210_000)));
    g.set_value("us.k1.0.entity_type", Value::Enum("1120s".into()));
    g.set_value("us.k1.0.materially_participated", Value::Bool(false));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(30_000)));
    g.set_value("us.k1.0.lt_cap_gain", Value::Money(d(10_000)));
    g.set_value("us.k1.0.qbi_income", Value::Money(d(30_000)));
    g.set_value("us.k1.0.qbi_w2_wages", Value::Money(d(10_000)));

    g.set_value("us.k1.1.entity_type", Value::Enum("1120s".into()));
    g.set_value("us.k1.1.materially_participated", Value::Bool(false));
    g.set_value("us.k1.1.basis_at_risk_confirmed", Value::Bool(true));
    g.set_value("us.k1.1.net_rental_real_estate", Value::Money(d(-12_000)));

    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
    assert_eq!(m(&g, "us.sche.l29a_h"), d(30_000));
    assert_eq!(m(&g, "us.sche.l29b_g"), d(12_000));
    assert_eq!(m(&g, "us.sche.l32"), d(18_000));
    assert_eq!(m(&g, "us.f1040.l7a"), d(10_000));
    assert_eq!(m(&g, "us.f1040.l11b"), d(238_000));
    assert_eq!(m(&g, "us.f8960.l12"), d(28_000));
    assert_eq!(m(&g, "us.f8960.l17"), d(1_064));
    assert_eq!(m(&g, "us.f8995a.l16"), d(5_731));
    assert_eq!(m(&g, "us.f8995a.l41"), d(5_731));
    assert_eq!(m(&g, "us.f8995.l15"), d(5_731));
    assert_eq!(m(&g, "us.f1040.l15"), d(216_169));
}

#[test]
fn worked_example_3_trust_1041_and_1065_part1_royalties() {
    let mut g = base_graph("single");
    g.set_value("us.k1.0.entity_type", Value::Enum("1041".into()));
    g.set_value("us.k1.0.interest", Value::Money(d(2_500)));
    g.set_value("us.k1.0.ordinary_dividends", Value::Money(d(4_000)));
    g.set_value("us.k1.0.qualified_dividends", Value::Money(d(3_000)));
    g.set_value("us.k1.0.royalties", Value::Money(d(5_000)));
    g.set_value("us.k1.0.ordinary_income", Value::Money(d(6_000)));
    g.set_value("us.k1.0.reit_dividends", Value::Money(d(1_500)));

    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
    assert_eq!(m(&g, "us.schb.l4"), d(2_500));
    assert_eq!(m(&g, "us.schb.l6"), d(4_000));
    assert_eq!(m(&g, "us.f1040.l3a"), d(3_000));
    assert_eq!(m(&g, "us.sche.l34a_d"), d(6_000));
    assert_eq!(m(&g, "us.sche.l34a_f"), d(5_000));
    assert_eq!(m(&g, "us.sche.l37"), d(11_000));
    assert_eq!(m(&g, "us.f8995.l15"), Money::ZERO);

    // Form 1065 Box 7 royalties route to Schedule E Part I Line 4 (us.sche.l23b / l24).
    g.set_value("us.k1.1.entity_type", Value::Enum("1065".into()));
    g.set_value("us.k1.1.royalties", Value::Money(d(2_200)));
    assert!(blocking(&g).is_empty(), "{:?}", blocking(&g));
    assert_eq!(m(&g, "us.sche.l23b"), d(2_200));
    assert_eq!(m(&g, "us.sche.l26"), d(2_200));
    assert_eq!(m(&g, "us.sche.l41"), d(13_200));
}

#[test]
fn k1_validation_errors_and_unsupported_boundaries() {
    // 1. Missing/invalid entity_type & 1120-S guaranteed payments -> Severity::Error
    let mut g_err = base_graph("single");
    g_err.set_value("us.k1.0.ordinary_income", Value::Money(d(5_000)));
    assert!(
        blocking(&g_err)
            .iter()
            .any(|d| d.severity == Severity::Error)
    );
    g_err.set_value("us.k1.0.entity_type", Value::Enum("1120s".into()));
    g_err.set_value("us.k1.0.guaranteed_payments", Value::Money(d(1_000)));
    assert!(
        blocking(&g_err)
            .iter()
            .any(|d| d.severity == Severity::Error)
    );

    // 2. Qualified dividends > ordinary dividends -> Severity::Error
    let mut g_div = base_graph("single");
    g_div.set_value("us.k1.0.entity_type", Value::Enum("1041".into()));
    g_div.set_value("us.k1.0.ordinary_dividends", Value::Money(d(500)));
    g_div.set_value("us.k1.0.qualified_dividends", Value::Money(d(800)));
    assert!(
        blocking(&g_div)
            .iter()
            .any(|d| d.severity == Severity::Error)
    );

    // 3. Unsupported boundaries
    for (field, val) in [
        ("is_ptp", Value::Bool(true)),
        ("has_foreign_k2_k3_or_ftc", Value::Bool(true)),
        ("sec_179_deduction", Value::Money(d(1_000))),
        ("sec_1231_gain_loss", Value::Money(d(2_000))),
        ("collectibles_or_1250", Value::Money(d(500))),
        ("amt_items", Value::Money(d(300))),
        ("unreimbursed_expenses", Value::Money(d(400))),
        ("niit_adjustment", Value::Money(d(250))),
    ] {
        let mut g = base_graph("single");
        g.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
        g.set_value(format!("us.k1.0.{field}"), val);
        assert!(
            blocking(&g)
                .iter()
                .any(|d| d.severity == Severity::Unsupported),
            "expected Unsupported for {field}"
        );
    }

    // 4. Net passive loss > passive income & unconfirmed basis/at-risk loss
    let mut g_loss = base_graph("single");
    g_loss.set_value("us.k1.0.entity_type", Value::Enum("1065".into()));
    g_loss.set_value("us.k1.0.ordinary_income", Value::Money(d(-4_000)));
    assert!(blocking(&g_loss).iter().any(|d| {
        d.ids
            .iter()
            .any(|id| id == "us.k1.0.basis_at_risk_confirmed")
    }));
    g_loss.set_value("us.k1.0.basis_at_risk_confirmed", Value::Bool(true));
    assert!(
        blocking(&g_loss)
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );
}

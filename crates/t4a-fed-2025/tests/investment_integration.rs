//! Cross-form transfer regressions, independently derived from the printed source lines.
use t4a_fed_2025::register;
use t4a_graph::{Graph, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn graph() -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(100_000)));
    g
}
fn put(g: &mut Graph, id: &str, n: i64) {
    g.set_value(id, Value::Money(Money::from_dollars(n)));
}
fn dollars(g: &Graph, id: &str) -> i64 {
    g.get_value(id).as_money().unwrap().cents() / 100
}

#[test]
fn elected_smaller_itemized_deduction_controls_amt_addback() {
    // i1040sca line18 / i6251 line2a: election selects actual taxes rather than standard deduction.
    let mut g = graph();
    put(&mut g, "us.scha.taxes.income", 5_000);
    g.set_value("us.scha.itemize_election", Value::Bool(true));
    g.recompute_all();
    assert_eq!(dollars(&g, "us.f1040.l12e"), 5_000);
    assert_eq!(dollars(&g, "us.f6251.l2a"), 5_000);
    g.set_value("us.scha.itemize_election", Value::Bool(false));
    g.recompute_all();
    assert_eq!(dollars(&g, "us.f1040.l12e"), 15_750);
    assert_eq!(dollars(&g, "us.f6251.l2a"), 15_750);
}

#[test]
fn investment_interest_must_actually_be_deducted_for_niit() {
    // i8960 p17 line9a only permits interest deducted on Schedule A.
    let mut g = graph();
    put(&mut g, "us.1099-int.0.box1", 10_000);
    put(&mut g, "us.scha.investment_interest.paid", 1_000);
    g.recompute_all();
    assert_eq!(dollars(&g, "us.scha.l9"), 1_000);
    assert_eq!(dollars(&g, "us.f8960.l9a"), 0);
    g.set_value("us.scha.itemize_election", Value::Bool(true));
    g.recompute_all();
    assert_eq!(dollars(&g, "us.f8960.l9a"), 1_000);
}

#[test]
fn no_1116_election_transfers_same_credit_to_amt() {
    // i6251 p10 explicitly makes the election credit equal for AMT and regular tax.
    let mut g = graph();
    for id in [
        "is_eligible_individual",
        "has_only_passive_foreign_income",
        "has_all_income_on_qualified_statements",
        "has_no_line12_reductions",
        "has_no_special_cases",
        "elect_without_1116",
    ] {
        g.set_value(format!("us.foreign_tax.{id}"), Value::Bool(true));
    }
    put(&mut g, "us.1099-div.0.box7", 200);
    g.set_value("us.1099-div.0.foreign_tax.is_eligible", Value::Bool(true));
    put(&mut g, "us.1099-div.0.foreign_tax.refundable_excess", 0);
    put(&mut g, "us.1099-div.0.foreign_tax.related_payment_tax", 0);
    g.recompute_all();
    assert_eq!(dollars(&g, "us.sch3.l1"), 200);
    assert_eq!(dollars(&g, "us.f6251.l8"), 200);
    assert_eq!(dollars(&g, "us.f1040.l20"), 200);
}

#[test]
fn separated_spouse_itemization_forces_schedule_a() {
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfs".into()));
    g.set_value("us.spouse.itemizes_separate", Value::Bool(true));
    put(&mut g, "us.scha.taxes.income", 1_000);
    g.recompute_all();
    assert_eq!(dollars(&g, "us.std_deduction.total"), 0);
    assert_eq!(dollars(&g, "us.f1040.l12e"), 1_000);
    assert_eq!(dollars(&g, "us.f6251.l2a"), 1_000);
}

#[test]
fn brokerage_state_withholding_flows_to_schedule_a_and_sales_tax_election() {
    // i1040sca (2025) p.3 line5a: deduct paid income tax, or elect sales tax.
    let mut g = graph();
    let root = "us.1099-b.0";
    for (field, amount) in [("box1d", 1_000), ("box1e", 1_000), ("box16", 200)] {
        put(&mut g, &format!("{root}.{field}"), amount);
    }
    g.set_value(format!("{root}.box2"), Value::Enum("short".into()));
    for field in ["records_complete", "wash_sale_reviewed", "box12"] {
        g.set_value(format!("{root}.{field}"), Value::Bool(true));
    }
    put(&mut g, "us.w2.0.box17", 300);
    g.recompute_all();
    assert_eq!(dollars(&g, "us.scha.l5a"), 500);
    assert!(!g.get_diagnostics().iter().any(|d| matches!(
        d.severity,
        t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
    )));
    put(&mut g, "us.scha.taxes.sales", 100);
    g.set_value("us.scha.sales_tax_election", Value::Bool(true));
    g.recompute_all();
    assert_eq!(dollars(&g, "us.scha.l5a"), 100);
}

#[test]
fn direct_capital_totals_round_after_aggregation() {
    // i1040gi (2025) p.23: add cents before rounding amounts figuring one line.
    let mut g = graph();
    for n in 0..2 {
        let root = format!("us.1099-b.{n}");
        g.set_value(
            format!("{root}.box1d"),
            Value::Money(Money::from_cents(10_049)),
        );
        put(&mut g, &format!("{root}.box1e"), 50);
        g.set_value(format!("{root}.box2"), Value::Enum("long".into()));
        for field in ["records_complete", "wash_sale_reviewed", "box12"] {
            g.set_value(format!("{root}.{field}"), Value::Bool(true));
        }
    }
    g.recompute_all();
    assert_eq!(dollars(&g, "us.schd.l8a.d"), 201);
    assert_eq!(dollars(&g, "us.schd.l8a.e"), 100);
    assert_eq!(dollars(&g, "us.schd.l8a.h"), 101);
    assert_eq!(dollars(&g, "us.f1040.l7a"), 101);
    // Column h uses the printed rounded columns, even where rounding the net differs.
    for n in 0..2 {
        g.set_value(
            format!("us.1099-b.{n}.box1d"),
            Value::Money(Money::from_cents(10_020)),
        );
        g.set_value(
            format!("us.1099-b.{n}.box1e"),
            Value::Money(Money::from_cents(5_030)),
        );
    }
    g.recompute_all();
    assert_eq!(dollars(&g, "us.schd.l8a.d"), 200);
    assert_eq!(dollars(&g, "us.schd.l8a.e"), 101);
    assert_eq!(dollars(&g, "us.schd.l8a.h"), 99);
}

#[test]
fn malformed_itemized_amount_is_a_blocking_diagnostic() {
    let mut g = graph();
    g.set_value("us.scha.medical.0.paid", Value::Text("unreviewed".into()));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Error
                && d.ids.iter().any(|id| id == "us.scha.medical.0.paid"))
    );
}

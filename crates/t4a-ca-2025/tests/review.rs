//! Independent regression review against cached FTB booklets.
use t4a_ca_2025::California2025;
use t4a_graph::{Graph, Severity, Value};
use t4a_money::Money;
use t4a_state::StateModule;

fn dollars(amount: i64) -> Value {
    Value::Money(Money::from_dollars(amount))
}

fn graph() -> Graph {
    let mut graph = Graph::new();
    California2025.register_rules(&mut graph).unwrap();
    for (id, value) in [
        ("us.filing_status", Value::Enum("single".into())),
        ("ca.residency", Value::Enum("full_year_resident".into())),
        ("ca.health_coverage.full_year", Value::Bool(true)),
        ("us.f1040.l11b", dollars(10_000)),
        ("ca.ftb3514.eligibility_confirmed", Value::Bool(true)),
        ("ca.ftb3514.investment_income", dollars(0)),
        ("ca.ftb3514.qualifying_children_count", Value::Integer(1)),
        ("us.w2.0.box15", Value::Enum("CA".into())),
        ("us.w2.0.box16", dollars(10_000)),
    ] {
        graph.set_value(id, value);
    }
    graph.recompute_all();
    graph
}

#[test]
fn ftb540_p17_use_tax_rejects_contradictory_or_negative_purchases() {
    let mut g = graph();
    g.set_value("ca.use_tax.method", Value::Enum("none".into()));
    g.set_value("ca.use_tax.purchases_1000_or_more", dollars(2000));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("require a use-tax"))
    );
    g.set_value("ca.use_tax.method", Value::Enum("worksheet".into()));
    g.set_value("ca.use_tax.local_rate", Value::Enum("9.25".into()));
    g.set_value("ca.use_tax.other_state_tax_paid", dollars(-1));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("cannot be negative"))
    );
    g.set_value("ca.use_tax.other_state_tax_paid", dollars(0));
    assert_eq!(
        g.get_value("ca.f540.l91").as_money(),
        Some(Money::from_dollars(185))
    );
}

#[test]
fn ftb540_p16_withholding_requires_state_identifier_and_recomputes() {
    let mut g = graph();
    g.set_value("us.w2.0.box17", dollars(1000));
    assert_eq!(
        g.get_value("ca.f540.l71").as_money(),
        Some(Money::from_dollars(1000))
    );
    g.set_value("us.w2.0.box15", Value::Absent);
    assert_eq!(g.get_value("ca.f540.l71").as_money(), Some(Money::ZERO));
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.message.contains("withholding requires box 15"))
    );
}

#[test]
fn ftb3514_p7_only_california_wages_and_state_changes_recompute() {
    let mut graph = graph();
    assert_eq!(graph.get_value("ca.f3514.l13"), &dollars(10_000));
    assert_eq!(graph.get_value("ca.f3514.l20"), &dollars(1162));
    // Form 540 line 12 includes all states; FTB 3514 line 13 only California.
    graph.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    assert_eq!(graph.get_value("ca.f540.l12"), &dollars(10_000));
    assert_eq!(graph.get_value("ca.f3514.l13"), &dollars(0));
    assert_eq!(graph.get_value("ca.f3514.l20"), &dollars(0));
    graph.set_value("us.w2.0.box15", Value::Enum("CA".into()));
    assert_eq!(graph.get_value("ca.f3514.l20"), &dollars(1162));
}

#[test]
fn ftb3514_p5_investment_income_must_be_explicit_and_recomputes() {
    let mut graph = graph();
    graph.set_value("ca.ftb3514.investment_income", Value::Absent);
    assert!(
        graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ca.ftb3514.investment_income"))
    );
    graph.set_value("ca.ftb3514.investment_income", dollars(4814));
    assert_eq!(graph.get_value("ca.f3514.l20"), &dollars(1162));
    graph.set_value("ca.ftb3514.investment_income", dollars(4815));
    assert_eq!(graph.get_value("ca.f3514.l20"), &dollars(0));
}

#[test]
fn ftb3514_p7_missing_w2_state_requires_clarification() {
    let mut graph = graph();
    graph.set_value("us.w2.0.box15", Value::Absent);
    assert!(graph.get_diagnostics().iter().any(
        |d| d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "us.w2.0.box15")
    ));
}

#[test]
fn schedule_ca_p59_hsa_code_and_amount_changes_recompute() {
    let mut graph = graph();
    graph.set_value("us.w2.0.box12a.code", Value::Enum("W".into()));
    graph.set_value("us.w2.0.box12a.amount", dollars(1200));
    assert_eq!(graph.get_value("ca.f540.l17"), &dollars(11_200));
    graph.set_value("us.w2.0.box12a.code", Value::Enum("D".into()));
    assert_eq!(graph.get_value("ca.f540.l17"), &dollars(10_000));
    graph.set_value("us.w2.0.box12a.code", Value::Enum("W".into()));
    graph.set_value("us.w2.0.box12a.amount", dollars(1500));
    assert_eq!(graph.get_value("ca.f540.l17"), &dollars(11_500));
}

#[test]
fn schedule_p_low_itemizer_can_owe_amt_below_phaseout_start() {
    let mut graph = graph();
    graph.set_value("us.f1040.l11b", dollars(100_000));
    graph.set_value("ca.itemized.property_taxes", dollars(90_000));
    // Schedule P lines 3,15,21: AMTI = 10,000 + 90,000 = 100,000.
    // Exemption 92,749; TMT = round((100,000 - 92,749) * 7%) = 508.
    // Regular CA tax on $10,000 Single = $100; AMT = $508 - $100 = $408.
    assert!(
        !graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("Schedule P")),
        "unexpected Schedule P Unsupported: {:?}",
        graph.get_diagnostics()
    );
    assert_eq!(graph.get_value("ca.schp.l3"), &dollars(90_000));
    assert_eq!(graph.get_value("ca.schp.l21"), &dollars(100_000));
    assert_eq!(graph.get_value("ca.schp.l24"), &dollars(508));
    assert_eq!(graph.get_value("ca.schp.l26"), &dollars(408));
    assert_eq!(graph.get_value("ca.f540.l61"), &dollars(408));
}

#[test]
fn schedule_p_line17_line18_and_preserved_unsupported_guards() {
    // Line 18 itemized limitation reversal + Line 17 <$1M Schedule C exclusion
    let mut g = graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.f1040.l11b", dollars(600_000));
    g.set_value("ca.itemized.property_taxes", dollars(15_000));
    g.set_value("ca.itemized.mortgage_interest", dollars(20_000));
    g.set_value("us.schc.0.gross_receipts", dollars(3_000));
    g.set_value("us.sch1.l3", dollars(3_000));
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("Schedule P")),
        "unexpected Schedule P Unsupported: {:?}",
        g.get_diagnostics()
    );
    assert!(
        g.get_value("ca.schp.l18").as_money().unwrap() > Money::ZERO,
        "expected Schedule P line 18 itemized limitation reversal above threshold"
    );
    assert_eq!(g.get_value("ca.schp.l17"), &dollars(3_000));

    // Preserved Unsupported guards
    for (fact, val, expected_substr) in [
        ("ca.amt.prior_credit", Value::Bool(true), "Schedule P"),
        ("us.f6251.l2i", dollars(5_000), "Schedule P"),
        (
            "ca.itemized.investment_interest",
            dollars(1_000),
            "Schedule P",
        ),
        ("us.sch1.l8a", dollars(2_000), "Schedule P"),
        ("us.1099-int.0.box9", dollars(500), "Private-activity bond"),
    ] {
        let mut g_guard = graph();
        g_guard.set_value(fact, val);
        assert!(
            g_guard
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported && d.message.contains(expected_substr)),
            "expected Unsupported containing {expected_substr:?} for {fact}: {:?}",
            g_guard.get_diagnostics()
        );
    }

    // >= $1M Schedule C with depreciation must still emit Unsupported
    let mut g_big = graph();
    g_big.set_value("us.schc.0.gross_receipts", dollars(1_200_000));
    g_big.set_value("us.schc.0.exp.l13", dollars(25_000));
    g_big.set_value("us.sch1.l3", dollars(100_000));
    assert!(
        g_big
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("Schedule P")),
        "expected Unsupported for >= $1M Schedule C with depreciation"
    );

    // Under-age-24 child AMT exemption still emits Unsupported
    let mut g_child = graph();
    g_child.set_value("us.f1040.l11b", dollars(50_000));
    g_child.set_value("ca.amt_child_limitation_applies", Value::Bool(true));
    assert!(
        g_child
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("24")),
        "expected Unsupported for under-age-24 child AMT exemption: {:?}",
        g_child.get_diagnostics()
    );
}

#[test]
fn ftb3506_expenses_require_count_and_both_joint_income_amounts() {
    let mut graph = graph();
    graph.set_value("ca.ftb3506.eligibility_confirmed", Value::Bool(true));
    graph.set_value("ca.ftb3506.qualified_expenses", dollars(3000));
    assert!(graph.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported
            && d.ids
                .iter()
                .any(|id| id == "ca.ftb3506.qualifying_persons_count")
    }));
    graph.set_value("ca.ftb3506.qualifying_persons_count", Value::Integer(1));
    assert!(
        graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ca.taxpayer.earned_income"))
    );
    graph.set_value("ca.taxpayer.earned_income", dollars(10_000));
    graph.set_value("us.filing_status", Value::Enum("mfj".into()));
    assert!(
        graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ca.spouse.earned_income"))
    );
    // Explicit zero income is valid data and gives zero credit without a missing-data diagnostic.
    graph.set_value("ca.spouse.earned_income", dollars(0));
    assert_eq!(graph.get_value("ca.f3506.l12"), &dollars(0));
    assert!(
        !graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.ids.iter().any(|id| id == "ca.spouse.earned_income"))
    );
}

#[test]
fn schedule_p_child_itemizer_cannot_use_adult_exemption_shortcut() {
    let mut graph = graph();
    graph.set_value(
        "us.taxpayer.dob",
        Value::Date("2010-06-01".parse().unwrap()),
    );
    graph.set_value("us.f1040.l11b", dollars(80_000));
    graph.set_value("ca.itemized.property_taxes", dollars(79_000));
    // Schedule P line22 child limitation can apply below the adult exemption.
    assert!(
        graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("Schedule P"))
    );
}

#[test]
fn different_california_status_requires_supported_allocation() {
    let mut graph = graph();
    graph.set_value("ca.filing_status", Value::Enum("mfs".into()));
    assert!(
        graph
            .get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("filing status"))
    );
}

#[test]
fn ftb_schca_capital_loss_transfer_and_schedule_ca_boundary() {
    let mut g = graph();
    g.set_value("us.f1040.l7a", dollars(-3000));
    assert_eq!(
        g.get_value("ca.schca.l7a.a").as_money(),
        Some(Money::from_dollars(-3000))
    );
}

#[test]
fn ftb540_p11_exactly_one_filing_status_box_follows_the_status() {
    let boxes = [
        ("single", "ca.f540.l1.single"),
        ("mfj", "ca.f540.l2.joint"),
        ("mfs", "ca.f540.l3.separate"),
        ("hoh", "ca.f540.l4.hoh"),
        ("qss", "ca.f540.l5.survivor"),
    ];
    let mut g = graph();
    for (status, checked) in boxes {
        g.set_value("us.filing_status", Value::Enum(status.into()));
        for (_, id) in boxes {
            assert_eq!(
                g.get_value(id),
                &Value::Bool(id == checked),
                "{id} for filing status {status}"
            );
        }
    }
}

#[test]
fn ftb540_p16_line_71_includes_california_1099r_box_14() {
    // FTB 540 Booklet (2025) p.16, Line 71 lists Form 1099-R box 14 with W-2 box 17. The P05
    // oracle run found our line 71 left out two 1099-R amounts (1,500 + 450).
    let mut g = graph();
    g.set_value("us.w2.0.box17", dollars(100));
    g.set_value("us.1099-r.0.box14", dollars(1500));
    g.set_value("us.1099-r.0.box15", Value::Enum("CA".into()));
    g.set_value("us.1099-r.1.box14", dollars(450));
    g.set_value("us.1099-r.1.box15", Value::Enum("CA".into()));
    g.set_value("us.1099-r.2.box14", dollars(70));
    g.set_value("us.1099-r.2.box15", Value::Enum("NY".into()));
    assert_eq!(
        g.get_value("ca.f540.l71").as_money(),
        Some(Money::from_dollars(2050))
    );
    g.set_value("us.1099-r.2.box15", Value::Absent);
    assert!(g.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "us.1099-r.2.box15")
    }));
}

#[test]
fn ftb540_p16_line_71_includes_all_cited_withholding_sources() {
    // FTB 540 Booklet (2025) p.16, Line 71 lists:
    // W-2 box 17, W-2G box 15, 1099-DIV box 16, 1099-INT box 17, 1099-K box 8,
    // 1099-MISC box 16, 1099-NEC box 5, 1099-OID box 14, and 1099-R box 14.
    let mut g = graph();
    g.set_value("us.w2.0.box17", dollars(100));
    g.set_value("us.1099-int.0.box17", dollars(25));
    g.set_value("us.1099-int.0.box15", Value::Enum("CA".into()));
    g.set_value("us.1099-div.0.box16", dollars(50));
    g.set_value("us.1099-div.0.box14", Value::Enum("CA".into()));
    g.set_value("us.1099-misc.0.box16", dollars(75));
    g.set_value("us.1099-misc.0.box17", Value::Enum("CA".into()));
    g.set_value("us.1099-nec.0.box5", dollars(150));
    g.set_value("us.1099-nec.0.box6", Value::Enum("CA".into()));
    g.set_value("us.1099-oid.0.box14", dollars(30));
    g.set_value("us.1099-oid.0.box12", Value::Enum("CA".into()));
    g.set_value("us.1099-k.0.box8", dollars(40));
    g.set_value("us.1099-k.0.box6", Value::Enum("CA".into()));
    g.set_value("us.w2g.0.box15", dollars(60));
    g.set_value("us.w2g.0.box13", Value::Enum("CA".into()));
    g.set_value("us.1099-r.0.box14", dollars(200));
    g.set_value("us.1099-r.0.box15", Value::Enum("CA".into()));

    assert_eq!(
        g.get_value("ca.f540.l71").as_money(),
        Some(Money::from_dollars(730))
    );

    g.set_value("us.1099-int.0.box15", Value::Absent);
    assert!(g.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported && d.ids.iter().any(|id| id == "us.1099-int.0.box15")
    }));
}

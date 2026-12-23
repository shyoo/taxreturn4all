use t4a_fed_2025::register;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(value: i64) -> Value {
    Value::Money(Money::from_dollars(value))
}
fn election(tax: i64) -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    for (id, v) in [
        ("us.filing_status", Value::Enum("single".into())),
        ("us.w2.0.box1", d(65_750)),
        ("us.1099-div.0.box1a", d(10_000)),
        ("us.1099-div.0.box7", d(tax)),
        ("us.1099-div.0.foreign_tax.refundable_excess", d(0)),
        ("us.1099-div.0.foreign_tax.related_payment_tax", d(0)),
    ] {
        g.set_value(id, v);
    }
    for id in [
        "us.foreign_tax.elect_without_1116",
        "us.foreign_tax.is_eligible_individual",
        "us.foreign_tax.has_only_passive_foreign_income",
        "us.foreign_tax.has_all_income_on_qualified_statements",
        "us.foreign_tax.has_no_line12_reductions",
        "us.foreign_tax.has_no_special_cases",
        "us.1099-div.0.foreign_tax.is_eligible",
    ] {
        g.set_value(id, Value::Bool(true));
    }
    g
}
fn ftc_unsupported(g: &Graph) -> bool {
    g.get_diagnostics().iter().any(|v| {
        v.severity == Severity::Unsupported
            && v.citation
                .as_deref()
                .is_some_and(|c| c.starts_with("i1116") || c.starts_with("irs.i1116"))
    })
}

#[test]
fn i1116_2025_p3_refundable_tax_example() {
    let mut g = election(25);
    g.set_value("us.1099-div.0.foreign_tax.refundable_excess", d(10));
    assert_eq!(g.get_value("us.f1116.ws.election.l1"), &d(15));
    assert_eq!(g.get_value("us.sch3.l1"), &d(15));
    assert!(!ftc_unsupported(&g));
}

#[test]
fn i1116_2025_p3_related_dividend_payments_example() {
    let mut g = election(25);
    g.set_value("us.1099-div.0.foreign_tax.related_payment_tax", d(25));
    assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    assert!(!ftc_unsupported(&g));
}

#[test]
fn election_thresholds_and_total_creditable_not_regular_tax_limit() {
    let mut g = election(300);
    assert_eq!(g.get_value("us.sch3.l1"), &d(300));
    assert!(!ftc_unsupported(&g));
    g.set_value("us.1099-div.0.box7", d(301));
    assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    assert!(ftc_unsupported(&g));
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.1099-div.0.box7", d(600));
    assert_eq!(g.get_value("us.sch3.l1"), &d(600));
    g.set_value("us.1099-div.0.box7", d(601));
    assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    assert!(ftc_unsupported(&g));
    // Having no regular tax does not make 601 eligible for the 600 election.
    g.set_value("us.w2.0.box1", d(0));
    g.set_value("us.1099-div.0.box1a", d(0));
    assert!(ftc_unsupported(&g));
}

#[test]
fn regular_tax_limits_credit_and_no_carryover_is_generated() {
    let mut g = election(300);
    g.set_value("us.w2.0.box1", d(6_000));
    // AGI 16,000 - standard deduction 15,750 = 250; table tax 26.
    assert_eq!(g.get_value("us.f1040.l16"), &d(26));
    assert_eq!(g.get_value("us.sch3.l1"), &d(26));
    assert_eq!(g.get_value("us.foreign_tax.carryover"), &Value::Absent);
}

#[test]
fn missing_confirmations_and_full_form_cases_are_explicit() {
    for id in [
        "us.foreign_tax.has_no_line12_reductions",
        "us.foreign_tax.has_all_income_on_qualified_statements",
        "us.foreign_tax.elect_without_1116",
        "us.foreign_tax.has_only_passive_foreign_income",
    ] {
        let mut g = election(50);
        g.set_value(id, Value::Absent);
        assert!(ftc_unsupported(&g), "{id}");
        assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    }
    for id in [
        "us.f1116.ws.other.l1",
        "us.f8978.l14",
        "us.scha.taxes.foreign_income",
    ] {
        let mut g = election(50);
        g.set_value(id, d(0));
        assert!(ftc_unsupported(&g), "{id}");
        assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    }
    {
        let mut g = election(50);
        g.set_value("us.f2555.elected", Value::Bool(true));
        g.set_value("us.f2555.qualifies_test", Value::Bool(true));
        g.set_value("us.f2555.qualifying_days", Value::Integer(365));
        g.set_value("us.f2555.l19", d(10_000));
        assert!(ftc_unsupported(&g), "us.f2555.l43");
        assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    }
    let mut g = election(50);
    g.set_value("us.1099-div.0.foreign_tax.is_eligible", Value::Absent);
    assert!(ftc_unsupported(&g));
}

#[test]
fn multiple_int_and_div_statements_sum_after_creditability_adjustments() {
    let mut g = election(200);
    for (id, v) in [
        ("us.1099-int.0.box6", d(110)),
        ("us.1099-int.0.foreign_tax.refundable_excess", d(10)),
        ("us.1099-int.0.foreign_tax.related_payment_tax", d(0)),
        ("us.1099-int.0.foreign_tax.is_eligible", Value::Bool(true)),
    ] {
        g.set_value(id, v);
    }
    assert_eq!(g.get_value("us.sch3.l1"), &d(300));
    assert!(!ftc_unsupported(&g));
}

#[test]
fn combined_statement_taxes_round_once_at_total_line() {
    let mut g = election(0);
    let cents = Value::Money(Money::from_cents(49));
    g.set_value("us.1099-div.0.box7", cents.clone());
    g.set_value("us.1099-int.0.box6", cents);
    g.set_value("us.1099-int.0.foreign_tax.refundable_excess", d(0));
    g.set_value("us.1099-int.0.foreign_tax.related_payment_tax", d(0));
    g.set_value("us.1099-int.0.foreign_tax.is_eligible", Value::Bool(true));
    assert_eq!(g.get_value("us.f1116.ws.election.l1"), &d(1));
}

#[test]
fn every_supplied_full_form_1116_fact_is_unsupported_including_zero() {
    for id in [
        "us.f1116.l1",
        "us.f1116.ws.other.l1",
        "us.f1116.section_951a.gross_foreign_income",
    ] {
        let mut g = election(50);
        g.set_value(id, d(0));
        assert!(ftc_unsupported(&g), "{id}");
        assert_eq!(
            g.get_value("us.foreign_tax.full_form_review"),
            &Value::Bool(false)
        );
        assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    }
}

#[test]
fn schedule_a_foreign_tax_deduction_conflicts_with_credit_election() {
    let mut g = election(50);
    g.set_value("us.scha.taxes.foreign_income", d(50));
    assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    assert!(g.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Error
            && diag.message.contains("both deducted and credited")
            && diag
                .ids
                .contains(&"us.scha.taxes.foreign_income".to_owned())
    }));
}

#[test]
fn ty2025_form_1116_passive_and_general_baskets_compute_cleanly() {
    let mut g = election(450);
    g.set_value("us.w2.0.box1", d(100_000));
    g.set_value("us.f1116.passive.gross_foreign_income", d(4_500));
    assert_eq!(g.get_value("us.f1116.full_form_active"), &Value::Bool(true));
    assert!(
        g.get_value("us.f1116.l35").as_money().unwrap() > Money::ZERO,
        "passive Form 1116 should compute positive credit"
    );
    assert_eq!(g.get_value("us.sch3.l1"), g.get_value("us.f1116.l35"));
    assert!(
        !ftc_unsupported(&g),
        "passive Form 1116 with gross_foreign_income should have zero Unsupported: {:?}",
        g.get_diagnostics()
    );

    // Add general category income and tax; both baskets sum into line 35.
    let passive_only = g.get_value("us.f1116.l25").as_money().unwrap();
    g.set_value("us.f1116.general.gross_foreign_income", d(20_000));
    g.set_value("us.f1116.general.tax_paid", d(1_000));
    let general_credit = g.get_value("us.f1116.l26").as_money().unwrap();
    assert!(general_credit > Money::ZERO);
    assert_eq!(
        g.get_value("us.f1116.l35").as_money().unwrap(),
        passive_only + general_credit
    );
}

#[test]
fn ty2025_form_1116_line18_adds_back_sch1a_l37_and_handles_carryover_and_amt() {
    let mut g = election(450);
    g.set_value("us.w2.0.box1", d(80_000));
    // Age 65+ with valid SSN triggers TY2025 Schedule 1-A senior deduction (Line 37).
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1955-01-15".parse().unwrap()),
    );
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.f1116.passive.gross_foreign_income", d(4_500));
    let l11b = g.get_value("us.f1040.l11b").as_money().unwrap();
    let l14 = g.get_value("us.f1040.l14").as_money().unwrap();
    let sch1a_l37 = g.get_value("us.sch1a.l37").as_money().unwrap();
    assert!(
        sch1a_l37 > Money::ZERO,
        "expected non-zero TY2025 senior deduction on Schedule 1-A line 37"
    );
    assert_eq!(
        g.get_value("us.f1116.l18").as_money().unwrap(),
        (l11b - l14 + sch1a_l37).non_negative()
    );

    // Prior-year carryover raises line 14 and unused credit flows to excess_credit.
    g.set_value("us.f1116.passive.l10_input", d(5_000));
    assert_eq!(g.get_value("us.f1116.passive.l14"), &d(5_450));
    let l24 = g.get_value("us.f1116.passive.l24").as_money().unwrap();
    assert_eq!(
        g.get_value("us.f1116.passive.excess_credit")
            .as_money()
            .unwrap(),
        (Money::from_dollars(5_450) - l24).non_negative()
    );

    // AMT Form 1116 feeds Form 6251 line 8 without cycles.
    assert_eq!(g.get_value("us.f6251.l8"), g.get_value("us.f1116.amt.l35"));

    // QDCG >= $20,000 emits Unsupported.
    g.set_value("us.f1116.passive.foreign_qualified_dividends", d(25_000));
    assert!(ftc_unsupported(&g));

    // section_951a remains explicitly Unsupported.
    let mut g_gilti = election(450);
    g_gilti.set_value("us.f1116.passive.gross_foreign_income", d(4_500));
    g_gilti.set_value("us.f1116.section_951a.gross_foreign_income", d(1_000));
    assert!(ftc_unsupported(&g_gilti));
    assert_eq!(
        g_gilti.get_value("us.f1116.full_form_active"),
        &Value::Bool(false)
    );
}

#[test]
fn ty2025_form_1116_conflicts_with_schedule_a_foreign_tax_deduction() {
    let mut g = election(450);
    g.set_value("us.f1116.passive.gross_foreign_income", d(4_500));
    g.set_value("us.scha.taxes.foreign_income", d(100));
    assert_eq!(
        g.get_value("us.f1116.full_form_active"),
        &Value::Bool(false)
    );
    assert_eq!(g.get_value("us.sch3.l1"), &d(0));
    assert!(g.get_diagnostics().iter().any(|diag| {
        diag.severity == Severity::Error
            && diag.message.contains("both deducted")
            && diag
                .ids
                .contains(&"us.scha.taxes.foreign_income".to_owned())
    }));
}

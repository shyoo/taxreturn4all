//! Integration tests for Federal Form 2210 Part III Regular Method (Section A & Section B)
//! and Form 1040 Line 35a/36/37/38 flow.
//!
//! Scenarios follow `research/PENALTY-REGULAR-SCENARIOS-2025.md` (`PR3`, `PR4`, `PR4-B1`, `PR4-B2`)
//! and `research/specs/2025/us/f2210-regular.md`.

use std::path::PathBuf;
use t4a_fed_2025::register;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn graph() -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    for (id, value) in [
        ("us.filing_status", Value::Enum("single".into())),
        (
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        ),
        (
            "us.taxpayer.dob",
            Value::Date("1980-06-15".parse().unwrap()),
        ),
        ("us.taxpayer.ssn_valid_for_employment", Value::Bool(true)),
        ("us.eic.opt_out", Value::Bool(true)),
    ] {
        g.set_value(id, value);
    }
    g
}

fn d(dollars: i64) -> Value {
    Value::Money(Money::from_dollars(dollars))
}

fn c(cents: i64) -> Money {
    Money::from_cents(cents)
}

fn m(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn i(g: &Graph, id: &str) -> i64 {
    g.get_value(id).as_integer().unwrap_or(0)
}

fn dt(y: i32, mo: u8, day: u8) -> Value {
    Value::Date(Date::new(y, mo, day))
}

// =============================================================================================
// Scenario PR3: Federal Form 2210 Part III Regular Method — Uneven Payments & All 4 Rate Periods
// =============================================================================================

#[test]
fn test_scenario_pr3_f2210_regular_method_uneven_payments_all_rate_periods() {
    let mut g = graph();

    // Schedule C net profit = $160,000 ($0 W-2 wages, $0 withholding)
    g.set_value("us.schc.0.gross_receipts", d(160_000));

    // Prior-year (2024) safe harbor: 12-month return, 2024 AGI = $120,000 (<= $150k -> 100%), tax = $16,000
    g.set_value("us.prior.return_filed_12_months", Value::Bool(true));
    g.set_value("us.prior.agi_2024", d(120_000));
    g.set_value("us.prior.tax_2024", d(16_000));

    // Uneven 2025 estimated payments (total = $12,000)
    g.set_value("us.f2210.compute_regular_penalty", Value::Bool(true));
    g.set_value("us.estimated_payment.0.date", dt(2025, 4, 15));
    g.set_value("us.estimated_payment.0.amount", d(1_000));
    g.set_value("us.estimated_payment.1.date", dt(2025, 6, 13));
    g.set_value("us.estimated_payment.1.amount", d(2_000));
    g.set_value("us.estimated_payment.2.date", dt(2025, 10, 10));
    g.set_value("us.estimated_payment.2.amount", d(5_000));
    g.set_value("us.estimated_payment.3.date", dt(2026, 1, 15));
    g.set_value("us.estimated_payment.3.amount", d(4_000));
    g.set_value("us.f2210.return_filed_date", dt(2026, 4, 15));
    g.set_value("us.f2210.return_balance_paid", d(28_980));

    // Form 1040 base tax verification
    assert_eq!(m(&g, "us.sch2.l4"), Money::from_dollars(22_607));
    assert_eq!(m(&g, "us.f1040.l11b"), Money::from_dollars(148_696));
    assert_eq!(m(&g, "us.f1040.l12e"), Money::from_dollars(15_750));
    assert_eq!(m(&g, "us.f1040.l13a"), Money::from_dollars(26_589));
    assert_eq!(m(&g, "us.f1040.l15"), Money::from_dollars(106_357));
    assert_eq!(m(&g, "us.f1040.l16"), Money::from_dollars(18_373));
    assert_eq!(m(&g, "us.f1040.l24"), Money::from_dollars(40_980));
    assert_eq!(m(&g, "us.f1040.l26"), Money::from_dollars(12_000));
    assert_eq!(m(&g, "us.f1040.l33"), Money::from_dollars(12_000));

    // Form 2210 Part I
    assert_eq!(m(&g, "us.f2210.l1"), Money::from_dollars(18_373));
    assert_eq!(m(&g, "us.f2210.l2"), Money::from_dollars(22_607));
    assert_eq!(m(&g, "us.f2210.l4"), Money::from_dollars(40_980));
    assert_eq!(m(&g, "us.f2210.l5"), Money::from_dollars(36_882));
    assert_eq!(m(&g, "us.f2210.l6"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l8"), Money::from_dollars(16_000));
    assert_eq!(m(&g, "us.f2210.l9"), Money::from_dollars(16_000));

    // Part III, Section A
    for col in ["a", "b", "c", "d"] {
        assert_eq!(
            m(&g, &format!("us.f2210.l10.{col}")),
            Money::from_dollars(4_000)
        );
    }
    assert_eq!(m(&g, "us.f2210.l11.a"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "us.f2210.l11.b"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "us.f2210.l11.c"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l11.d"), Money::from_dollars(9_000));

    assert_eq!(m(&g, "us.f2210.l14.b"), Money::from_dollars(3_000));
    assert_eq!(m(&g, "us.f2210.l14.c"), Money::from_dollars(5_000));
    assert_eq!(m(&g, "us.f2210.l14.d"), Money::from_dollars(9_000));

    assert_eq!(m(&g, "us.f2210.l15.a"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "us.f2210.l15.b"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l15.c"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l15.d"), Money::ZERO);

    assert_eq!(m(&g, "us.f2210.l16.b"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "us.f2210.l16.c"), Money::from_dollars(5_000));
    assert_eq!(m(&g, "us.f2210.l16.d"), Money::ZERO);

    assert_eq!(m(&g, "us.f2210.l17.a"), Money::from_dollars(3_000));
    assert_eq!(m(&g, "us.f2210.l17.b"), Money::from_dollars(4_000));
    assert_eq!(m(&g, "us.f2210.l17.c"), Money::from_dollars(4_000));
    assert_eq!(m(&g, "us.f2210.l17.d"), Money::from_dollars(4_000));

    // Part III, Section B Penalty Worksheet (exact cents)
    assert_eq!(m(&g, "us.f2210.ws.b.l4.a"), c(3721));
    assert_eq!(m(&g, "us.f2210.ws.b.l4.b"), c(1151));
    assert_eq!(m(&g, "us.f2210.ws.b.l7.a"), c(1764));
    assert_eq!(m(&g, "us.f2210.ws.b.l7.b"), c(7058));
    assert_eq!(m(&g, "us.f2210.ws.b.l7.c"), c(1151));
    assert_eq!(m(&g, "us.f2210.ws.b.l10.a"), c(192));
    assert_eq!(m(&g, "us.f2210.ws.b.l10.b"), c(767));
    assert_eq!(m(&g, "us.f2210.ws.b.l10.c"), c(7058));
    assert_eq!(m(&g, "us.f2210.ws.b.l13.c"), c(1151));
    assert_eq!(m(&g, "us.f2210.ws.b.l13.d"), c(6904));
    assert_eq!(m(&g, "us.f2210.ws.b.l14"), c(30917));

    assert_eq!(m(&g, "us.f2210.l19"), Money::from_dollars(309));
    assert_eq!(m(&g, "us.f2210.penalty"), Money::from_dollars(309));
    assert_eq!(m(&g, "us.f1040.l38"), Money::from_dollars(309));
    assert_eq!(m(&g, "us.f1040.l37"), Money::from_dollars(29_289));
    assert!(
        g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn test_phase1_opt_in_default_remains_zero() {
    // Without `compute_regular_penalty = true` or `uses_regular_method = true`, penalty remains $0
    let mut g = graph();
    g.set_value("us.schc.0.gross_receipts", d(160_000));
    g.set_value("us.prior.tax_2024", d(16_000));
    g.set_value("us.prior.agi_2024", d(120_000));
    g.set_value("us.estimated_payment.0.date", dt(2025, 4, 15));
    g.set_value("us.estimated_payment.0.amount", d(1_000));

    assert_eq!(m(&g, "us.f2210.penalty"), Money::ZERO);
    assert_eq!(m(&g, "us.f1040.l38"), Money::ZERO);
}

// =============================================================================================
// Scenario PR4: Federal Form 2210 Part III — Q2 Overpayment Curing Q1 Underpayment
// =============================================================================================

#[test]
fn test_scenario_pr4_q2_overpayment_curing_q1_underpayment() {
    let mut g = graph();

    g.set_value("us.w2.0.box1", d(100_000));
    g.set_value("us.w2.0.box2", d(4_000));
    g.set_value("us.f1040.l2b", d(20_000));
    g.set_value("us.prior.return_filed_12_months", Value::Bool(true));
    g.set_value("us.prior.agi_2024", d(100_000));
    g.set_value("us.prior.tax_2024", d(12_000));

    g.set_value("us.f2210.uses_regular_method", Value::Bool(true));
    g.set_value("us.estimated_payment.0.date", dt(2025, 5, 20));
    g.set_value("us.estimated_payment.0.amount", d(5_000));
    g.set_value("us.estimated_payment.1.date", dt(2025, 9, 15));
    g.set_value("us.estimated_payment.1.amount", d(1_000));
    g.set_value("us.estimated_payment.2.date", dt(2026, 1, 15));
    g.set_value("us.estimated_payment.2.amount", d(2_000));

    assert_eq!(m(&g, "us.f1040.l24"), Money::from_dollars(17_867));
    assert_eq!(m(&g, "us.f2210.l5"), Money::from_dollars(16_080));
    assert_eq!(m(&g, "us.f2210.l6"), Money::from_dollars(4_000));
    assert_eq!(m(&g, "us.f2210.l9"), Money::from_dollars(12_000));

    // Section A
    assert_eq!(m(&g, "us.f2210.l11.a"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "us.f2210.l11.b"), Money::from_dollars(6_000));
    assert_eq!(m(&g, "us.f2210.l11.c"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "us.f2210.l11.d"), Money::from_dollars(3_000));
    assert_eq!(m(&g, "us.f2210.l12.c"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "us.f2210.l17.a"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "us.f2210.l17.b"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l17.c"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l17.d"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.l18.b"), Money::from_dollars(1_000));

    // Section B: 35 days in RP1 Col (a) -> $13.42 -> $13
    assert_eq!(i(&g, "us.f2210.ws.b.l3.a"), 35);
    assert_eq!(m(&g, "us.f2210.ws.b.l4.a"), c(1342));
    assert_eq!(m(&g, "us.f2210.ws.b.l14"), c(1342));
    assert_eq!(m(&g, "us.f2210.l19"), Money::from_dollars(13));
    assert_eq!(m(&g, "us.f1040.l38"), Money::from_dollars(13));
    assert_eq!(m(&g, "us.f1040.l37"), Money::from_dollars(5_880));
    assert!(g.get_diagnostics().is_empty());
}

// =============================================================================================
// Q2-Q4 Equal-Quarter Withholding in FIFO Pool (Anti-Double-Counting Check)
// =============================================================================================

#[test]
fn test_q2_q4_withholding_prevents_principal_double_counting() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", d(100_000));
    g.set_value("us.w2.0.box2", d(4_000));
    g.set_value("us.f1040.l2b", d(20_000));
    g.set_value("us.prior.return_filed_12_months", Value::Bool(true));
    g.set_value("us.prior.agi_2024", d(100_000));
    g.set_value("us.prior.tax_2024", d(12_000));
    g.set_value("us.f2210.compute_regular_penalty", Value::Bool(true));

    // No estimated payments: l10 = $3,000/qtr, wh = $1,000/qtr
    // True cumulative shortfall:
    // 4/15-6/15 (61d): $2,000; 6/15-9/15 (92d): $4,000; 9/15-1/15 (122d): $6,000; 1/15-4/15 (90d): $8,000
    assert_eq!(m(&g, "us.f2210.l17.a"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "us.f2210.l17.b"), Money::from_dollars(3_000));
    assert_eq!(m(&g, "us.f2210.l17.c"), Money::from_dollars(3_000));
    assert_eq!(m(&g, "us.f2210.l17.d"), Money::from_dollars(3_000));

    // Verify FIFO Q2-Q4 WH stops Col (a) on 9/15 (0 RP3/RP4 penalty for Col (a))
    // Col (a): $1,000 cured on 6/15 (61d RP1) + $1,000 cured on 9/15 (76d RP1 + 77d RP2)
    assert_eq!(m(&g, "us.f2210.ws.b.l10.a"), Money::ZERO);
    assert_eq!(m(&g, "us.f2210.ws.b.l13.a"), Money::ZERO);
    // Col (b): $1,000 cured on 1/15, $2,000 unpaid through 4/15 -> RP4 Col (b) = $2,000 * 105*7/36500 + $1,000 * 15*7/36500 = $43.15
    assert_eq!(m(&g, "us.f2210.ws.b.l13.b"), c(4315));
    // Col (c): $3,000 unpaid through 4/15 -> RP4 Col (c) = $3,000 * 105*7/36500 = $60.41
    assert_eq!(m(&g, "us.f2210.ws.b.l13.c"), c(6041));
    // Col (d): $3,000 unpaid through 4/15 -> RP4 Col (d) = $3,000 * 90*7/36500 = $51.78
    assert_eq!(m(&g, "us.f2210.ws.b.l13.d"), c(5178));
    assert!(g.get_diagnostics().is_empty());
}

// =============================================================================================
// Form 1040 Line 35a / 36 / 37 / 38 Flow Checks
// =============================================================================================

#[test]
fn test_f1040_overpayment_offset_and_exhausted_by_l38() {
    // Case 1: Overpayment $500 (l34 = $500) partially offset by penalty $200 (l38 = $200) -> l35a = $300, l37 = $0
    {
        let mut g = graph();
        g.set_value("us.w2.0.box1", d(50_000));
        g.set_value("us.w2.0.box2", d(4_375));
        g.set_value("us.f2210.entered_penalty", d(200));
        assert_eq!(m(&g, "us.f1040.l24"), Money::from_dollars(3_875));
        assert_eq!(m(&g, "us.f1040.l34"), Money::from_dollars(500));
        assert_eq!(m(&g, "us.f1040.l38"), Money::from_dollars(200));
        assert_eq!(m(&g, "us.f1040.l35a"), Money::from_dollars(300));
        assert_eq!(m(&g, "us.f1040.l37"), Money::ZERO);

        // Requesting $300 applied to next year's estimated tax succeeds; > $300 emits error
        g.set_value("us.refund.apply_to_estimated_tax", d(300));
        assert_eq!(m(&g, "us.f1040.l36"), Money::from_dollars(300));
        assert_eq!(m(&g, "us.f1040.l35a"), Money::ZERO);
        assert!(g.get_diagnostics().is_empty());
    }

    // Case 2: Penalty $600 exceeds overpayment $500 -> l35a = $0, l36 = $0, l37 = $100
    {
        let mut g = graph();
        g.set_value("us.w2.0.box1", d(50_000));
        g.set_value("us.w2.0.box2", d(4_375));
        g.set_value("us.f2210.entered_penalty", d(600));
        assert_eq!(m(&g, "us.f1040.l34"), Money::from_dollars(500));
        assert_eq!(m(&g, "us.f1040.l38"), Money::from_dollars(600));
        assert_eq!(m(&g, "us.f1040.l36"), Money::ZERO);
        assert_eq!(m(&g, "us.f1040.l35a"), Money::ZERO);
        assert_eq!(m(&g, "us.f1040.l37"), Money::from_dollars(100));
    }
}

// =============================================================================================
// Boundary Checks: PR4-B1 (Schedule AI / Box C) & PR4-B2 (Box A / Box B / Box D)
// =============================================================================================

#[test]
fn test_pr4_b1_b2_f2210_unsupported_boundaries() {
    // PR4-B1: Box C / Schedule AI
    {
        let mut g = graph();
        g.set_value("us.f2210.boxC", Value::Bool(true));
        let _ = g.get_value("us.f2210.penalty");
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == "unsupported.f2210.annualized")),
            "expected unsupported.f2210.annualized; got {:?}",
            g.get_diagnostics()
        );
    }

    // PR4-B2: Box A full waiver, Box B partial waiver, Box D actual withholding dates
    for (flag, expected_id) in [
        ("us.f2210.boxA", "unsupported.f2210.full_waiver"),
        (
            "us.f2210.request_full_waiver",
            "unsupported.f2210.full_waiver",
        ),
        ("us.f2210.boxB", "unsupported.f2210.partial_waiver"),
        ("us.f2210.boxD", "unsupported.f2210.actual_withholding"),
    ] {
        let mut g = graph();
        g.set_value(flag, Value::Bool(true));
        let _ = g.get_value("us.f2210.penalty");
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.ids.iter().any(|id| id == expected_id)),
            "expected {expected_id} for {flag}; got {:?}",
            g.get_diagnostics()
        );
    }
}

// =============================================================================================
// AcroForm Field Map Structure & Node Check (`forms/2025/f2210.fields.toml`)
// =============================================================================================

#[test]
fn test_f2210_regular_field_map_valid() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let g = graph();

    let map_path = root.join("forms/2025/f2210.fields.toml");
    let map_str = std::fs::read_to_string(&map_path).expect("read f2210.fields.toml");
    let parsed: toml::Value = toml::from_str(&map_str).expect("parse f2210.fields.toml");
    assert_eq!(parsed["form"].as_str(), Some("f2210"));
    assert_eq!(parsed["jurisdiction"].as_str(), Some("us"));

    let fields = parsed["fields"].as_array().expect("fields array");
    let mapped_ids: Vec<&str> = fields
        .iter()
        .filter_map(|f| f.get("id").and_then(|v| v.as_str()))
        .collect();

    for expected in [
        "us.f2210.l9.more_no",
        "us.f2210.l9.more_yes",
        "us.f2210.l0.box_a",
        "us.f2210.l0.box_b",
        "us.f2210.l0.box_c",
        "us.f2210.l0.box_d",
        "us.f2210.l0.box_e",
        "us.f2210.l10.a",
        "us.f2210.l11.d",
        "us.f2210.l12.b",
        "us.f2210.l15.a",
        "us.f2210.l17.c",
        "us.f2210.l18.b",
        "us.f2210.l19",
    ] {
        assert!(
            mapped_ids.contains(&expected),
            "missing expected field {expected} in f2210.fields.toml"
        );
    }

    for id in mapped_ids {
        if !id.starts_with("id.") {
            assert!(
                g.derived_defs().contains_key(id),
                "f2210.fields.toml references unknown node {id}"
            );
        }
    }
}

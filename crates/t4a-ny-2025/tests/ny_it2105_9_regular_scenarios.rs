//! Integration tests for NY Form IT-2105.9 Part 3 Regular Method (Schedule A & Schedule B).
//!
//! Scenarios follow `research/PENALTY-REGULAR-SCENARIOS-2025.md` (`PR1`, `PR2`, `PR4-B3`)
//! and `research/specs/2025/ny/it2105_9-regular.md`.

use std::path::PathBuf;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_money::{Money, Rate};
use t4a_ny_2025::NewYork2025;
use t4a_ny_2025::it2105_9_regular::nys_truncated_factor;
use t4a_pdf::FieldMap;
use t4a_state::StateModule;

fn build_graph() -> Graph {
    let mut g = Graph::new();
    NewYork2025
        .register_rules(&mut g)
        .expect("register NY 2025");
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.foreign_financial_account", Value::Bool(false));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));
    g.set_value(
        "us.taxpayer.can_be_claimed_as_dependent",
        Value::Bool(false),
    );
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    g.set_value("ny.deduction_choice", Value::Text("standard".into()));
    g
}

fn d(dollars: i64) -> Value {
    Value::Money(Money::from_dollars(dollars))
}

fn m(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn r(g: &Graph, id: &str) -> Rate {
    g.get_value(id)
        .as_rate()
        .unwrap_or_else(|| panic!("expected Rate at {id}, got {:?}", g.get_value(id)))
}

fn dt(y: i32, mo: u8, day: u8) -> Value {
    Value::Date(Date::new(y, mo, day))
}

// =============================================================================================
// Scenario PR1: NY Form IT-2105.9 Part 3 on Form IT-201 Resident
// =============================================================================================

#[test]
fn test_scenario_pr1_it201_regular_method_uneven_late_and_carryforward() {
    let mut g = build_graph();

    // Header & residency: Single, full-year NYS resident in Albany County
    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.county", Value::Text("Albany".into()));
    g.set_value("ny.school_district.name", Value::Text("Albany".into()));
    g.set_value("ny.school_district.code", Value::Text("005".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.sales_use_tax", d(0));

    // Income & withholding: $40,000 wages + $60,000 taxable interest = $100,000 AGI; $1,200 WH
    g.set_value("us.f1040.l1z", d(40_000));
    g.set_value("us.f1040.l2b", d(60_000));
    g.set_value("us.f1040.l11b", d(100_000));
    g.set_value("us.w2.0.box1", d(40_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(40_000));
    g.set_value("us.w2.0.box17", d(1_200));

    // Prior-year (2024) safe harbor: 12-month return, 2024 NYAGI = $85,000 (<= $150k -> 100%), tax = $4,000
    g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
    g.set_value(
        "ny.it2105_9.prior_year.had_tax_liability",
        Value::Bool(true),
    );
    g.set_value("ny.it2105_9.prior_year.tax", d(4_000));
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(85_000));

    // 2025 dated estimated payments (total = $2,450; unequal & late -> auto-selects Regular Method)
    g.set_value("ny.it2105_9.estimated_payment.0.date", dt(2025, 4, 15));
    g.set_value("ny.it2105_9.estimated_payment.0.amount", d(200));
    g.set_value("ny.it2105_9.estimated_payment.1.date", dt(2025, 5, 6));
    g.set_value("ny.it2105_9.estimated_payment.1.amount", d(1_500));
    g.set_value("ny.it2105_9.estimated_payment.2.date", dt(2025, 11, 10));
    g.set_value("ny.it2105_9.estimated_payment.2.amount", d(250));
    g.set_value("ny.it2105_9.estimated_payment.3.date", dt(2026, 1, 10));
    g.set_value("ny.it2105_9.estimated_payment.3.amount", d(500));

    g.set_value("ny.it2105_9.return_filed_date", dt(2026, 4, 15));
    g.set_value("ny.it2105_9.return_balance_paid", d(1_302));

    // Form IT-201 base checks
    assert_eq!(m(&g, "ny.it201.l33"), Money::from_dollars(100_000));
    assert_eq!(m(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(m(&g, "ny.it201.l38"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it201.l39"), Money::from_dollars(4_952));
    assert_eq!(m(&g, "ny.it201.l62"), Money::from_dollars(4_952));
    assert_eq!(m(&g, "ny.it201.l72"), Money::from_dollars(1_200));
    assert_eq!(m(&g, "ny.it201.l75"), Money::from_dollars(2_450));
    assert_eq!(m(&g, "ny.it201.l76"), Money::from_dollars(3_650));

    // Form IT-2105.9 Part 1
    assert_eq!(m(&g, "ny.it2105_9.l1"), Money::from_dollars(4_952));
    assert_eq!(m(&g, "ny.it2105_9.l12"), Money::from_dollars(4_952));
    assert_eq!(m(&g, "ny.it2105_9.l13"), Money::from_dollars(4_457));
    assert_eq!(m(&g, "ny.it2105_9.l14"), Money::from_dollars(1_200));
    assert_eq!(m(&g, "ny.it2105_9.l15"), Money::from_dollars(3_752));
    assert_eq!(m(&g, "ny.it2105_9.l16"), Money::from_dollars(4_000));
    assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(4_000));

    // Short Method suppressed when Regular Method is active
    assert_eq!(
        g.get_value("ny.it2105_9.uses_regular_method_active")
            .as_bool(),
        Some(true)
    );
    assert_eq!(m(&g, "ny.it2105_9.l24"), Money::ZERO);

    // Part 3, Schedule A (Lines 25-29)
    for col in ["a", "b", "c", "d"] {
        assert_eq!(
            m(&g, &format!("ny.it2105_9.l25.{col}")),
            Money::from_dollars(1_000)
        );
    }
    assert_eq!(m(&g, "ny.it2105_9.l26.a"), Money::from_dollars(500));
    assert_eq!(m(&g, "ny.it2105_9.l26.b"), Money::from_dollars(1_800));
    assert_eq!(m(&g, "ny.it2105_9.l26.c"), Money::from_dollars(300));
    assert_eq!(m(&g, "ny.it2105_9.l26.d"), Money::from_dollars(1_050));

    assert_eq!(m(&g, "ny.it2105_9.l27.a"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l27.b"), Money::from_dollars(-500));
    assert_eq!(m(&g, "ny.it2105_9.l27.c"), Money::from_dollars(300));
    assert_eq!(m(&g, "ny.it2105_9.l27.d"), Money::from_dollars(-400));

    assert_eq!(m(&g, "ny.it2105_9.l28.a"), Money::from_dollars(500));
    assert_eq!(m(&g, "ny.it2105_9.l28.b"), Money::from_dollars(1_300));
    assert_eq!(m(&g, "ny.it2105_9.l28.c"), Money::from_dollars(600));
    assert_eq!(m(&g, "ny.it2105_9.l28.d"), Money::from_dollars(650));

    assert_eq!(
        m(&g, "ny.it2105_9.l29.a.underpayment"),
        Money::from_dollars(500)
    );
    assert_eq!(m(&g, "ny.it2105_9.l29.a.overpayment"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l29.b.underpayment"), Money::ZERO);
    assert_eq!(
        m(&g, "ny.it2105_9.l29.b.overpayment"),
        Money::from_dollars(300)
    );
    assert_eq!(
        m(&g, "ny.it2105_9.l29.c.underpayment"),
        Money::from_dollars(400)
    );
    assert_eq!(m(&g, "ny.it2105_9.l29.c.overpayment"), Money::ZERO);
    assert_eq!(
        m(&g, "ny.it2105_9.l29.d.underpayment"),
        Money::from_dollars(350)
    );
    assert_eq!(m(&g, "ny.it2105_9.l29.d.overpayment"), Money::ZERO);

    // Part 3, Schedule B (Lines 30-39)
    assert_eq!(m(&g, "ny.it2105_9.l30.a"), Money::from_dollars(500));
    assert_eq!(m(&g, "ny.it2105_9.l30.b"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l30.c"), Money::from_dollars(400));
    assert_eq!(m(&g, "ny.it2105_9.l30.d"), Money::from_dollars(350));

    assert_eq!(r(&g, "ny.it2105_9.l31"), Rate::new(546, 100_000));
    assert_eq!(m(&g, "ny.it2105_9.l32"), Money::from_dollars(3));
    assert_eq!(m(&g, "ny.it2105_9.l34"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l36"), Money::from_dollars(8));
    assert_eq!(r(&g, "ny.it2105_9.l37"), Rate::new(2341, 100_000));
    assert_eq!(m(&g, "ny.it2105_9.l38"), Money::from_dollars(8));
    assert_eq!(m(&g, "ny.it2105_9.l39"), Money::from_dollars(19));
    assert_eq!(m(&g, "ny.it2105_9.penalty"), Money::from_dollars(19));

    // Form IT-201 balance due flow
    assert_eq!(m(&g, "ny.it201.l81"), Money::from_dollars(19));
    assert_eq!(m(&g, "ny.it201.l80"), Money::from_dollars(1_321));
    assert_eq!(
        m(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(-1_321)
    );
    assert_eq!(NewYork2025.form_required("it2105_9", &g), Some(true));
    assert!(
        g.get_value("ny.ny7.diagnostics").as_bool() == Some(true) && g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn test_scenario_pr1_pmt_prefix_equivalence() {
    let mut g = build_graph();
    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("us.f1040.l1z", d(40_000));
    g.set_value("us.f1040.l2b", d(60_000));
    g.set_value("us.f1040.l11b", d(100_000));
    g.set_value("us.w2.0.box1", d(40_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(40_000));
    g.set_value("us.w2.0.box17", d(1_200));
    g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
    g.set_value(
        "ny.it2105_9.prior_year.had_tax_liability",
        Value::Bool(true),
    );
    g.set_value("ny.it2105_9.prior_year.tax", d(4_000));
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(85_000));

    // Use `ny.it2105_9.pmt.{0..3}` shorthand
    g.set_value("ny.it2105_9.pmt.0.date", dt(2025, 4, 15));
    g.set_value("ny.it2105_9.pmt.0.amount", d(200));
    g.set_value("ny.it2105_9.pmt.1.date", dt(2025, 5, 6));
    g.set_value("ny.it2105_9.pmt.1.amount", d(1_500));
    g.set_value("ny.it2105_9.pmt.2.date", dt(2025, 11, 10));
    g.set_value("ny.it2105_9.pmt.2.amount", d(250));
    g.set_value("ny.it2105_9.pmt.3.date", dt(2026, 1, 10));
    g.set_value("ny.it2105_9.pmt.3.amount", d(500));

    assert_eq!(m(&g, "ny.it2105_9.l39"), Money::from_dollars(19));
    assert_eq!(m(&g, "ny.it201.l81"), Money::from_dollars(19));
    assert!(g.get_diagnostics().is_empty());
}

// =============================================================================================
// Scenario PR2: NY Form IT-2105.9 Part 3 on Form IT-203 Nonresident (Actual-Date Withholding)
// =============================================================================================

#[test]
fn test_scenario_pr2_it203_actual_withholding_and_early_return_payment() {
    let mut g = build_graph();

    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("nonresident".into()));
    g.set_value("ny.it203.required", Value::Bool(true));
    g.set_value("ny.it203b.required", Value::Bool(true));

    // $100,000 federal wages, $75,000 NY source (75% via IT-203-B Sch A: 150/200 working days), $2,400 NY withheld
    g.set_value("us.f1040.l1z", d(100_000));
    g.set_value("us.f1040.l11b", d(100_000));
    g.set_value("ny.it203b.sch_a.1.l1a", Value::Integer(200));
    g.set_value("ny.it203b.sch_a.1.l1i", Value::Integer(50));
    g.set_value("ny.it203b.sch_a.1.l1o", d(100_000));
    g.set_value("us.w2.0.box1", d(100_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(75_000));
    g.set_value("us.w2.0.box17", d(2_400));

    // Prior-year 2024 nonresident safe harbor: $3,200 (2024 NYAGI = $80,000 <= $150,000)
    g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
    g.set_value(
        "ny.it2105_9.prior_year.had_tax_liability",
        Value::Bool(true),
    );
    g.set_value("ny.it2105_9.prior_year.tax", d(3_200));
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(80_000));

    // Actual-date withholding election
    g.set_value("ny.it2105_9.actual_withholding_dates", Value::Bool(true));
    g.set_value("ny.it2105_9.withholding_event.0.date", dt(2025, 3, 31));
    g.set_value("ny.it2105_9.withholding_event.0.amount", d(1_000));
    g.set_value("ny.it2105_9.withholding_event.1.date", dt(2025, 5, 20));
    g.set_value("ny.it2105_9.withholding_event.1.amount", d(600));
    g.set_value("ny.it2105_9.withholding_event.2.date", dt(2025, 8, 15));
    g.set_value("ny.it2105_9.withholding_event.2.amount", d(400));
    g.set_value("ny.it2105_9.withholding_event.3.date", dt(2025, 12, 1));
    g.set_value("ny.it2105_9.withholding_event.3.amount", d(400));

    // Return filed and $1,314 balance paid on 2026-03-16 (30 days before April 15)
    g.set_value("ny.it2105_9.return_filed_date", dt(2026, 3, 16));
    g.set_value("ny.it2105_9.return_balance_paid", d(1_314));

    // Form IT-203 base checks
    assert_eq!(m(&g, "ny.it203.l38"), Money::from_dollars(4_952));
    assert_eq!(g.get_value("ny.it203.l45").as_rate(), Some(Rate::new(3, 4)));
    assert_eq!(m(&g, "ny.it203.l46"), Money::from_dollars(3_714));
    assert_eq!(m(&g, "ny.it203.l58"), Money::from_dollars(3_714));
    assert_eq!(m(&g, "ny.it203.l62"), Money::from_dollars(2_400));

    // Part 1
    assert_eq!(m(&g, "ny.it2105_9.l1"), Money::from_dollars(3_714));
    assert_eq!(m(&g, "ny.it2105_9.l13"), Money::from_dollars(3_343));
    assert_eq!(m(&g, "ny.it2105_9.l14"), Money::from_dollars(2_400));
    assert_eq!(m(&g, "ny.it2105_9.l15"), Money::from_dollars(1_314));
    assert_eq!(m(&g, "ny.it2105_9.l16"), Money::from_dollars(3_200));
    assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(3_200));

    // Schedule A (Lines 25-29)
    for col in ["a", "b", "c", "d"] {
        assert_eq!(
            m(&g, &format!("ny.it2105_9.l25.{col}")),
            Money::from_dollars(800)
        );
    }
    assert_eq!(m(&g, "ny.it2105_9.l26.a"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l26.b"), Money::from_dollars(600));
    assert_eq!(m(&g, "ny.it2105_9.l26.c"), Money::from_dollars(400));
    assert_eq!(m(&g, "ny.it2105_9.l26.d"), Money::from_dollars(400));

    assert_eq!(m(&g, "ny.it2105_9.l27.b"), Money::from_dollars(200));
    assert_eq!(m(&g, "ny.it2105_9.l27.c"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l27.d"), Money::from_dollars(-400));

    assert_eq!(m(&g, "ny.it2105_9.l28.a"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l28.b"), Money::from_dollars(800));
    assert_eq!(m(&g, "ny.it2105_9.l28.c"), Money::from_dollars(400));
    assert_eq!(m(&g, "ny.it2105_9.l28.d"), Money::ZERO);

    assert_eq!(
        m(&g, "ny.it2105_9.l29.a.overpayment"),
        Money::from_dollars(200)
    );
    assert_eq!(m(&g, "ny.it2105_9.l29.a.underpayment"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l29.b.underpayment"), Money::ZERO);
    assert_eq!(
        m(&g, "ny.it2105_9.l29.c.underpayment"),
        Money::from_dollars(400)
    );
    assert_eq!(
        m(&g, "ny.it2105_9.l29.d.underpayment"),
        Money::from_dollars(800)
    );

    // Schedule B (Lines 30-39)
    assert_eq!(m(&g, "ny.it2105_9.l32"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l34"), Money::ZERO);
    assert_eq!(r(&g, "ny.it2105_9.l35"), Rate::new(2003, 100_000));
    assert_eq!(m(&g, "ny.it2105_9.l36"), Money::from_dollars(8));
    assert_eq!(r(&g, "ny.it2105_9.l37"), Rate::new(1560, 100_000));
    assert_eq!(m(&g, "ny.it2105_9.l38"), Money::from_dollars(12));
    assert_eq!(m(&g, "ny.it2105_9.l39"), Money::from_dollars(20));

    // IT-203 balance due
    assert_eq!(m(&g, "ny.it203.l71"), Money::from_dollars(20));
    assert_eq!(m(&g, "ny.it203.l70"), Money::from_dollars(1_334));
    assert_eq!(NewYork2025.form_required("it2105_9", &g), Some(true));
    assert!(
        g.get_value("ny.ny7.diagnostics").as_bool() == Some(true) && g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

// =============================================================================================
// Worked Examples, Two-Step Truncation, Early Return by Jan 31, and Sunday Rule
// =============================================================================================

#[test]
fn test_nys_two_step_truncation_and_it2105_9_instruction_examples() {
    let rate = Rate::new(95, 1000);
    assert_eq!(
        nys_truncated_factor(61, rate, 365),
        Rate::new(1587, 100_000)
    );
    assert_eq!(
        nys_truncated_factor(92, rate, 365),
        Rate::new(2394, 100_000)
    );
    assert_eq!(
        nys_truncated_factor(107, rate, 365),
        Rate::new(2784, 100_000)
    );
    assert_eq!(nys_truncated_factor(15, rate, 365), Rate::new(389, 100_000));
    assert_eq!(
        nys_truncated_factor(90, rate, 365),
        Rate::new(2341, 100_000)
    );
    assert_eq!(
        nys_truncated_factor(85, rate, 365),
        Rate::new(2211, 100_000)
    );
    assert_eq!(nys_truncated_factor(21, rate, 365), Rate::new(546, 100_000));
    assert_eq!(nys_truncated_factor(11, rate, 365), Rate::new(285, 100_000));

    // IT-2105.9-I p. 3-4 Example 1: l30.a = $5,000, no Table 1 payments -> l31 = .01587, l32 = $79
    {
        let mut g = build_graph();
        g.set_value("ny.it2105_9.l1", d(22_223)); // 90% = $20,001 -> use prior year $20,000
        g.set_value("ny.it2105_9.l14", d(0));
        g.set_value("ny.it2105_9.ws_l15.a", d(22_223));
        g.set_value("ny.it2105_9.prior_year.tax", d(20_000));
        g.set_value("ny.it2105_9.prior_year.ny_agi", d(100_000));
        g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
        g.set_value("ny.it2105_9.uses_regular_method", Value::Bool(true));
        assert_eq!(m(&g, "ny.it2105_9.l30.a"), Money::from_dollars(5_000));
        assert_eq!(r(&g, "ny.it2105_9.l31"), Rate::new(1587, 100_000));
        assert_eq!(m(&g, "ny.it2105_9.l32"), Money::from_dollars(79));
    }

    // IT-2105.9-I p. 4 Example 3: l30.a = $5,000, $3,000 paid 4/26/25 (11d), $2,000 unpaid -> $40
    {
        let mut g = build_graph();
        g.set_value("ny.it2105_9.l1", d(22_223));
        g.set_value("ny.it2105_9.l14", d(0));
        g.set_value("ny.it2105_9.ws_l15.a", d(22_223));
        g.set_value("ny.it2105_9.prior_year.tax", d(20_000));
        g.set_value("ny.it2105_9.prior_year.ny_agi", d(100_000));
        g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
        g.set_value("ny.it2105_9.estimated_payment.0.date", dt(2025, 4, 26));
        g.set_value("ny.it2105_9.estimated_payment.0.amount", d(3_000));
        assert_eq!(m(&g, "ny.it2105_9.l30.a"), Money::from_dollars(5_000));
        assert_eq!(m(&g, "ny.it2105_9.l32"), Money::from_dollars(40));
    }
}

#[test]
fn test_jan_31_early_return_and_sunday_june_15_rule() {
    // Jan 31 early return rule: filing & paying full balance by 2026-01-31 puts return_balance_paid in l26.d -> l30.d = $0
    let mut g = build_graph();
    g.set_value("ny.it2105_9.l1", d(5_000));
    g.set_value("ny.it2105_9.l14", d(0));
    g.set_value("ny.it2105_9.ws_l15.a", d(5_000));
    g.set_value("ny.it2105_9.prior_year.tax", d(4_000));
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(80_000));
    g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
    g.set_value("ny.it2105_9.uses_regular_method", Value::Bool(true));
    g.set_value("ny.it2105_9.estimated_payment.0.date", dt(2025, 4, 15));
    g.set_value("ny.it2105_9.estimated_payment.0.amount", d(1_000));
    // Sunday June 15, 2025 -> paid Monday June 16, 2025 is timely for Col B
    g.set_value("ny.it2105_9.estimated_payment.1.date", dt(2025, 6, 16));
    g.set_value("ny.it2105_9.estimated_payment.1.amount", d(1_000));
    g.set_value("ny.it2105_9.estimated_payment.2.date", dt(2025, 9, 15));
    g.set_value("ny.it2105_9.estimated_payment.2.amount", d(1_000));
    g.set_value("ny.it2105_9.return_filed_date", dt(2026, 1, 25));
    g.set_value("ny.it2105_9.return_balance_paid", d(2_000));

    assert_eq!(m(&g, "ny.it2105_9.l26.b"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l26.d"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "ny.it2105_9.l30.d"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l39"), Money::ZERO);
    assert!(g.get_diagnostics().is_empty());
}

// =============================================================================================
// Boundary Checks: PR4-B3 (Worksheets 1-4c Annualized) & Actual-Date Withholding Validation
// =============================================================================================

#[test]
fn test_pr4_b3_ny_annualized_worksheets_unsupported_and_wh_validation() {
    // PR4-B3: NY Annualized Income Installment Method (Worksheets 1-4c) -> Unsupported
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.it2105_9.uses_regular_method", Value::Bool(true));
        g.set_value("ny.it2105_9.annualized", Value::Bool(true));
        let _ = g.get_value("ny.ny7.diagnostics");

        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported
                    && d.message.contains("Worksheets 1–4c")),
            "expected Unsupported diagnostic for NY Annualized Income Installment Method; got {:?}",
            g.get_diagnostics()
        );
    }

    // Actual-date withholding sum mismatch -> Error diagnostic
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.it2105_9.l14", d(2_400));
        g.set_value("ny.it2105_9.actual_withholding_dates", Value::Bool(true));
        g.set_value("ny.it2105_9.withholding_event.0.date", dt(2025, 3, 31));
        g.set_value("ny.it2105_9.withholding_event.0.amount", d(1_000));
        let _ = g.get_value("ny.ny7.diagnostics");

        assert!(
            g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error && d.message.contains("Line 14")),
            "expected Error diagnostic when actual withholding sum != Line 14; got {:?}",
            g.get_diagnostics()
        );
    }
}

// =============================================================================================
// AcroForm Field Map Validation (`forms/2025/it2105_9.fields.toml`)
// =============================================================================================

#[test]
fn test_it2105_9_regular_field_map_valid() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let g = build_graph();

    let map_path = root.join("forms/2025/it2105_9.fields.toml");
    let map_str = std::fs::read_to_string(&map_path).expect("read it2105_9.fields.toml");
    let map = FieldMap::parse(&map_str).expect("parse it2105_9.fields.toml");
    assert_eq!(map.form, "it2105_9");
    assert_eq!(map.jurisdiction, "ny");
    assert_eq!(map.year, 2025);

    for expected in [
        "ny.it2105_9.l25.a",
        "ny.it2105_9.l26.d",
        "ny.it2105_9.l27.b",
        "ny.it2105_9.l28.c",
        "ny.it2105_9.l29.d",
        "ny.it2105_9.l30.a",
        "ny.it2105_9.l31",
        "ny.it2105_9.l32",
        "ny.it2105_9.l35",
        "ny.it2105_9.l37",
        "ny.it2105_9.l38",
        "ny.it2105_9.l39",
    ] {
        assert!(
            map.fields.iter().any(|f| f.id == expected),
            "missing expected Part 3 field {expected} in it2105_9.fields.toml"
        );
    }

    for f in &map.fields {
        if !f.id.starts_with("id.") {
            assert!(
                g.derived_defs().contains_key(&f.id),
                "it2105_9.fields.toml references unknown node {}",
                f.id
            );
        }
    }
}

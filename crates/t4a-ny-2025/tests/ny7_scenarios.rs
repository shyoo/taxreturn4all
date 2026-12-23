//! Integration tests for NY-7:
//! - Form IT-2105.9 (Underpayment of Estimated Tax by Individuals and Fiduciaries)
//! - Form IT-209 (Claim for Noncustodial Parent New York State Earned Income Credit)
//! - Form IT-227 (New York State Voluntary Contributions)
//!
//! Scenarios follow `research/NY7-SCENARIOS-2025.md` (`NY7-1`, `NY7-2`, `NY7-3`, `NY7-4`)
//! and `research/specs/2025/ny/ny7-it2105_9-it209-it227.md`.

use std::path::PathBuf;
use t4a_graph::{Graph, Severity, Value};
use t4a_money::{Money, Rate};
use t4a_ny_2025::NewYork2025;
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

fn b(g: &Graph, id: &str) -> bool {
    g.get_value(id)
        .as_bool()
        .unwrap_or_else(|| panic!("expected Bool at {id}, got {:?}", g.get_value(id)))
}

// =============================================================================================
// Scenario NY7-1: Form IT-201 Single, Full-Year Resident — Form IT-2105.9 Safe Harbor & Short Method
// =============================================================================================

#[test]
fn test_scenario_ny7_1_it201_safe_harbor_and_short_method_penalty() {
    let mut g = build_graph();

    // Header & residency (Albany County, non-NYC, non-Yonkers)
    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.county", Value::Text("Albany".into()));
    g.set_value("ny.school_district.name", Value::Text("Albany".into()));
    g.set_value("ny.school_district.code", Value::Text("005".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.sales_use_tax", d(0));

    // Income & withholding: $90,000 wages + $2,000 taxable interest = $92,000 FAGI; $2,000 NY withheld
    g.set_value("us.f1040.l1z", d(90_000));
    g.set_value("us.f1040.l2b", d(2_000));
    g.set_value("us.f1040.l11b", d(92_000));
    g.set_value("us.w2.0.box1", d(90_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(90_000));
    g.set_value("us.w2.0.box17", d(2_000));
    g.set_value("ny.estimated_payments_made", d(0));

    // Form IT-2105.9 inputs (2024 full 12-month return, 2024 NYAGI = $70,000, 2024 tax = $3,000)
    g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
    g.set_value(
        "ny.it2105_9.prior_year.had_tax_liability",
        Value::Bool(true),
    );
    g.set_value("ny.it2105_9.prior_year.tax", d(3_000));
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(70_000));
    g.set_value("ny.it2105_9.star_credit_received", d(0));
    g.set_value("ny.it2105_9.short_method_eligible", Value::Bool(true));
    g.set_value("ny.it2105_9.paid_on_or_after_apr15", Value::Bool(true));
    g.set_value("ny.it2105_9.days_paid_before_apr15", Value::Integer(0));

    // Form IT-201 lines
    assert_eq!(m(&g, "ny.it201.l1"), Money::from_dollars(90_000));
    assert_eq!(m(&g, "ny.it201.l2"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "ny.it201.l17"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it201.l19"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it201.l24"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it201.l33"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(m(&g, "ny.it201.l35"), Money::from_dollars(84_000));
    assert_eq!(m(&g, "ny.it201.l37"), Money::from_dollars(84_000));
    assert_eq!(m(&g, "ny.it201.l38"), Money::from_dollars(84_000));
    assert_eq!(m(&g, "ny.it201.l39"), Money::from_dollars(4_472));
    assert_eq!(m(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l44"), Money::from_dollars(4_472));
    assert_eq!(m(&g, "ny.it201.l46"), Money::from_dollars(4_472));
    assert_eq!(m(&g, "ny.it201.l58"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l59"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l60"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l61"), Money::from_dollars(4_472));
    assert_eq!(m(&g, "ny.it201.l62"), Money::from_dollars(4_472));
    assert_eq!(m(&g, "ny.it201.l72"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "ny.it201.l75"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l76"), Money::from_dollars(2_000));

    // Form IT-2105.9 Part 1
    assert_eq!(m(&g, "ny.it2105_9.l1"), Money::from_dollars(4_472));
    for l in [
        "l2", "l3", "l4", "l5", "l6", "l7", "l7a", "l8", "l9", "l9a", "l10",
    ] {
        assert_eq!(m(&g, &format!("ny.it2105_9.{l}")), Money::ZERO);
    }
    assert_eq!(m(&g, "ny.it2105_9.l11"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l12"), Money::from_dollars(4_472));
    assert_eq!(m(&g, "ny.it2105_9.l13"), Money::from_dollars(4_025));
    assert_eq!(m(&g, "ny.it2105_9.l14"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "ny.it2105_9.l15"), Money::from_dollars(2_472));
    assert_eq!(m(&g, "ny.it2105_9.ws_l15.a"), Money::from_dollars(2_472));
    assert_eq!(g.get_value("ny.it2105_9.ws_l15.e").as_integer(), Some(1));
    assert_eq!(m(&g, "ny.it2105_9.ws_l15.f"), Money::from_dollars(300));
    assert_eq!(m(&g, "ny.it2105_9.l16"), Money::from_dollars(3_000));
    assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(3_000));

    // Form IT-2105.9 Part 2 (Short Method)
    assert_eq!(m(&g, "ny.it2105_9.l18"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "ny.it2105_9.l19"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l20"), Money::from_dollars(2_000));
    assert_eq!(m(&g, "ny.it2105_9.l21"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l22"), Money::from_dollars(63));
    assert_eq!(m(&g, "ny.it2105_9.l23"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l24"), Money::from_dollars(63));

    // Form IT-201 balance due lines
    assert_eq!(m(&g, "ny.it201.l81"), Money::from_dollars(63));
    assert_eq!(m(&g, "ny.it201.l80"), Money::from_dollars(2_535));
    assert_eq!(
        m(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(-2_535)
    );
    assert_eq!(NewYork2025.form_required("it2105_9", &g), Some(true));
    assert!(
        g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );

    // High-income 110% prior-year safe harbor check (2024 NYAGI = $160,000 > $150,000 -> l16 = $3,300)
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(160_000));
    assert_eq!(m(&g, "ny.it2105_9.l16"), Money::from_dollars(3_300));
    assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(3_300));
    assert_eq!(m(&g, "ny.it2105_9.l21"), Money::from_dollars(1_300));
    assert_eq!(m(&g, "ny.it2105_9.l22"), Money::from_dollars(82));
    assert_eq!(m(&g, "ny.it2105_9.l24"), Money::from_dollars(82));
}

// =============================================================================================
// Scenario NY7-2: Form IT-203 Nonresident — Form IT-2105.9 Early Payment & Form IT-227
// =============================================================================================

#[test]
fn test_scenario_ny7_2_it203_nonresident_it2105_9_early_payment_and_it227() {
    let mut g = build_graph();

    // Header & residency: Single, Full-Year Nonresident (Jersey City, NJ)
    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("nonresident".into()));
    g.set_value("ny.it203.required", Value::Bool(true));
    g.set_value("ny.it203b.required", Value::Bool(true));

    // Federal wages $100,000; Form IT-203-B Schedule A: 220 total working days, 110 outside NYS -> 110 in NYS ($50,000)
    g.set_value("us.f1040.l1z", d(100_000));
    g.set_value("us.f1040.l11b", d(100_000));
    g.set_value("ny.it203b.sch_a.1.l1a", Value::Integer(220));
    g.set_value("ny.it203b.sch_a.1.l1i", Value::Integer(110));
    g.set_value("ny.it203b.sch_a.1.l1o", d(100_000));

    // NY withholding $1,000
    g.set_value("us.w2.0.box1", d(100_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(50_000));
    g.set_value("us.w2.0.box17", d(1_000));

    // Form IT-227 voluntary contributions: $25 Wildlife (Line 1) + $25 Breast Cancer Research (Line 3) = $50
    g.set_value("ny.it227.l1", d(25));
    g.set_value("ny.it227.l3", d(25));

    // Form IT-2105.9 inputs: 2024 tax = $2,500, 2024 NYAGI = $55,000, paid 10 days early (April 5, 2026)
    g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
    g.set_value(
        "ny.it2105_9.prior_year.had_tax_liability",
        Value::Bool(true),
    );
    g.set_value("ny.it2105_9.prior_year.tax", d(2_500));
    g.set_value("ny.it2105_9.prior_year.ny_agi", d(55_000));
    g.set_value("ny.it2105_9.short_method_eligible", Value::Bool(true));
    g.set_value("ny.it2105_9.paid_on_or_after_apr15", Value::Bool(false));
    g.set_value("ny.it2105_9.days_paid_before_apr15", Value::Integer(10));

    // Form IT-227 assertions
    assert_eq!(m(&g, "ny.it227.l1"), Money::from_dollars(25));
    assert_eq!(m(&g, "ny.it227.l3"), Money::from_dollars(25));
    assert_eq!(m(&g, "ny.it227.p2.l1"), Money::from_dollars(50));
    assert_eq!(m(&g, "ny.it227.part2.l1"), Money::from_dollars(50));

    // Form IT-203 income & tax assertions
    assert_eq!(m(&g, "ny.it203.l1.fed"), Money::from_dollars(100_000));
    assert_eq!(m(&g, "ny.it203.l1.nys"), Money::from_dollars(50_000));
    assert_eq!(m(&g, "ny.it203.l19.fed"), Money::from_dollars(100_000));
    assert_eq!(m(&g, "ny.it203.l19.nys"), Money::from_dollars(50_000));
    assert_eq!(m(&g, "ny.it203.l31.fed"), Money::from_dollars(100_000));
    assert_eq!(m(&g, "ny.it203.l31.nys"), Money::from_dollars(50_000));
    assert_eq!(m(&g, "ny.it203.l32"), Money::from_dollars(100_000));
    assert_eq!(m(&g, "ny.it203.l33"), Money::from_dollars(8_000));
    assert_eq!(m(&g, "ny.it203.l34"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it203.l36"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it203.l37"), Money::from_dollars(92_000));
    assert_eq!(m(&g, "ny.it203.l38"), Money::from_dollars(4_952));
    assert_eq!(m(&g, "ny.it203.l39"), Money::ZERO);
    assert_eq!(m(&g, "ny.it203.l44"), Money::from_dollars(4_952));
    assert_eq!(g.get_value("ny.it203.l45").as_rate(), Some(Rate::new(1, 2)));
    assert_eq!(m(&g, "ny.it203.l46"), Money::from_dollars(2_476));
    assert_eq!(m(&g, "ny.it203.l50"), Money::from_dollars(2_476));
    assert_eq!(m(&g, "ny.it203.l55"), Money::ZERO);
    assert_eq!(m(&g, "ny.it203.l56"), Money::ZERO);
    assert_eq!(m(&g, "ny.it203.l57"), Money::from_dollars(50));
    assert_eq!(m(&g, "ny.it203.l58"), Money::from_dollars(2_526));
    assert_eq!(m(&g, "ny.it203.l59"), Money::from_dollars(2_526));
    assert_eq!(m(&g, "ny.it203.l62"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it203.l65"), Money::ZERO);
    assert_eq!(m(&g, "ny.it203.l66"), Money::from_dollars(1_000));

    // Form IT-2105.9 Part 1 & Part 2 assertions (Note: Line 1 excludes Line 57 voluntary contributions!)
    assert_eq!(m(&g, "ny.it2105_9.l1"), Money::from_dollars(2_476));
    assert_eq!(m(&g, "ny.it2105_9.l11"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l12"), Money::from_dollars(2_476));
    assert_eq!(m(&g, "ny.it2105_9.l13"), Money::from_dollars(2_228));
    assert_eq!(m(&g, "ny.it2105_9.l14"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l15"), Money::from_dollars(1_476));
    assert_eq!(m(&g, "ny.it2105_9.l16"), Money::from_dollars(2_500));
    assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(2_228));
    assert_eq!(m(&g, "ny.it2105_9.l18"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l19"), Money::ZERO);
    assert_eq!(m(&g, "ny.it2105_9.l20"), Money::from_dollars(1_000));
    assert_eq!(m(&g, "ny.it2105_9.l21"), Money::from_dollars(1_228));
    assert_eq!(m(&g, "ny.it2105_9.l22"), Money::from_dollars(78));
    assert_eq!(m(&g, "ny.it2105_9.l23"), Money::from_dollars(3));
    assert_eq!(m(&g, "ny.it2105_9.l24"), Money::from_dollars(75));

    // Form IT-203 balance due lines
    assert_eq!(m(&g, "ny.it203.l71"), Money::from_dollars(75));
    assert_eq!(m(&g, "ny.it203.l70"), Money::from_dollars(1_601));
    assert_eq!(NewYork2025.form_required("it227", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it2105_9", &g), Some(true));
    assert!(
        g.get_value("ny.ny7.diagnostics").as_bool() == Some(true) && g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

// =============================================================================================
// Scenario NY7-3: Form IT-201 Single — Form IT-209 Noncustodial Parent EIC vs. Regular NYS EIC
// =============================================================================================

#[test]
fn test_scenario_ny7_3_it209_noncustodial_parent_eic_wins() {
    let mut g = build_graph();

    // Header & residency: Single, Full-Year NYS resident (Onondaga County, non-NYC)
    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.county", Value::Text("Onondaga".into()));
    g.set_value("ny.school_district.name", Value::Text("Syracuse".into()));
    g.set_value("ny.school_district.code", Value::Text("618".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.sales_use_tax", d(0));

    // Wages & withholding: $18,000 wages, $200 NY withheld
    g.set_value("us.f1040.l1z", d(18_000));
    g.set_value("us.f1040.l11b", d(18_000));
    g.set_value("us.w2.0.box1", d(18_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(18_000));
    g.set_value("us.w2.0.box17", d(200));

    // Federal EIC (childless, at $18,000 Single) = $83
    g.set_value("us.f1040.l27a", d(83));

    // Form IT-209 inputs (noncustodial child Lucas Miller, age 6)
    g.set_value("ny.it209.claim_credit", Value::Bool(true));
    g.set_value("ny.it209.taxpayer_age", Value::Integer(32));
    g.set_value("ny.it209.noncustodial_children_count", Value::Integer(1));
    g.set_value("ny.it209.scu_order_in_effect", Value::Bool(true));
    g.set_value("ny.it209.support_payments_current", Value::Bool(true));
    g.set_value("ny.it209.has_valid_ssn", Value::Bool(true));
    g.set_value("ny.it209.filed_form_2555", Value::Bool(false));
    g.set_value("ny.it209.investment_income", d(0));
    g.set_value("ny.it209.claimed_federal_eic", Value::Bool(true));
    g.set_value(
        "ny.it209.claimed_federal_eic_with_children",
        Value::Bool(false),
    );
    g.set_value("ny.it209.federal_eic_amount", d(83));

    // Form IT-201 income & tax lines
    assert_eq!(m(&g, "ny.it201.l1"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it201.l17"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it201.l19"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it201.l24"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it201.l33"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(m(&g, "ny.it201.l35"), Money::from_dollars(10_000));
    assert_eq!(m(&g, "ny.it201.l37"), Money::from_dollars(10_000));
    assert_eq!(m(&g, "ny.it201.l38"), Money::from_dollars(10_000));
    assert_eq!(m(&g, "ny.it201.l39"), Money::from_dollars(409));
    assert_eq!(m(&g, "ny.it201.l40"), Money::from_dollars(45));
    assert_eq!(m(&g, "ny.it201.l43"), Money::from_dollars(45));
    assert_eq!(m(&g, "ny.it201.l44"), Money::from_dollars(364));
    assert_eq!(m(&g, "ny.it201.l46"), Money::from_dollars(364));
    assert_eq!(m(&g, "ny.it201.l58"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l61"), Money::from_dollars(364));
    assert_eq!(m(&g, "ny.it201.l62"), Money::from_dollars(364));

    // Form IT-209 Part 1 & Part 2 Eligibility (Lines 1-12)
    for l in 1..=7 {
        assert!(b(&g, &format!("ny.it209.l{l}")), "expected l{l} == true");
    }
    assert!(!b(&g, "ny.it209.l8"));
    assert!(!b(&g, "ny.it209.l9"));
    assert!(!b(&g, "ny.it209.l10"));
    assert!(b(&g, "ny.it209.l11"));
    assert!(!b(&g, "ny.it209.l12"));

    // Form IT-209 Part 3 & Part 4
    assert_eq!(m(&g, "ny.it209.l13"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it209.l14"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l15"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l16"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it209.l17"), Money::from_dollars(18_000));
    assert_eq!(m(&g, "ny.it209.l18"), Money::from_dollars(4_328));
    assert!(b(&g, "ny.it209.l19"));
    assert!(!b(&g, "ny.it209.l20"));
    assert_eq!(m(&g, "ny.it209.l21"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l22"), Money::from_dollars(4_328));
    assert_eq!(m(&g, "ny.it209.l24"), Money::from_dollars(866));
    assert_eq!(m(&g, "ny.it209.l25"), Money::from_dollars(83));
    assert!(b(&g, "ny.it209.l26"));
    assert!(!b(&g, "ny.it209.l27"));
    assert_eq!(m(&g, "ny.it209.l28"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l29"), Money::from_dollars(83));
    assert_eq!(m(&g, "ny.it209.l31"), Money::from_dollars(208));
    assert_eq!(m(&g, "ny.it209.l32"), Money::from_dollars(866));

    // Form IT-209 Schedule B (Regular NYS EIC $0 vs Noncustodial EIC $866)
    assert!(b(&g, "ny.it209.l33"));
    assert!(!b(&g, "ny.it209.l34"));
    assert_eq!(m(&g, "ny.it209.l35"), Money::from_dollars(83));
    assert_eq!(m(&g, "ny.it209.l37"), Money::from_dollars(25));
    assert_eq!(m(&g, "ny.it209.l38a"), Money::from_dollars(409));
    assert_eq!(m(&g, "ny.it209.l38b"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l38c"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l38d"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l38e"), Money::from_dollars(409));
    assert_eq!(m(&g, "ny.it209.l38"), Money::from_dollars(409));
    assert_eq!(m(&g, "ny.it209.l39"), Money::from_dollars(409));
    assert_eq!(m(&g, "ny.it209.l40"), Money::from_dollars(45));
    assert_eq!(m(&g, "ny.it209.l41"), Money::from_dollars(45));
    assert_eq!(m(&g, "ny.it209.l42"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l43"), Money::from_dollars(866));
    assert_eq!(
        g.get_value("ny.it209.selected_credit").as_str(),
        Some("noncustodial_eic")
    );

    // Form IT-209 Schedule C
    assert!(!b(&g, "ny.it209.l44"));
    assert_eq!(m(&g, "ny.it209.l45"), Money::ZERO);

    // Form IT-201 payment & refund lines
    assert_eq!(m(&g, "ny.it201.l65"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l66"), Money::from_dollars(866));
    assert_eq!(m(&g, "ny.it201.l70"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l72"), Money::from_dollars(200));
    assert_eq!(m(&g, "ny.it201.l76"), Money::from_dollars(1_066));
    assert_eq!(m(&g, "ny.it201.l77"), Money::from_dollars(702));
    assert_eq!(m(&g, "ny.it201.l78"), Money::from_dollars(702));
    assert_eq!(m(&g, "ny.it201.l78b"), Money::from_dollars(702));
    assert_eq!(m(&g, "ny.it201.l80"), Money::ZERO);

    assert_eq!(NewYork2025.form_required("it209", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it215", &g), Some(false));
    assert!(
        g.get_value("ny.ny7.diagnostics").as_bool() == Some(true) && g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn test_scenario_ny7_3b_it209_schedule_b_crossover_and_schedule_c_nyc_eic() {
    let mut g = build_graph();

    // Single, Full-Year NYS & Full-Year NYC resident (Kings County)
    g.set_value("us.filing_status", Value::Text("single".into()));
    g.set_value("ny.filing_status", Value::Text("single".into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.county", Value::Text("Kings".into()));
    g.set_value("ny.school_district.name", Value::Text("Brooklyn".into()));
    g.set_value("ny.school_district.code", Value::Text("075".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(true));
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(12));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.sales_use_tax", d(0));

    // 1 custodial dependent child (Maya, age 5) -> Item H count = 1, Empire State child credit = $330
    g.set_value("ny.it201.item_h.count", Value::Integer(1));
    g.set_value("ny.empire_state_child_credit_it213", d(330));

    // Wages & NYS/NYC withholding
    g.set_value("us.f1040.l1z", d(22_000));
    g.set_value("us.f1040.l11b", d(22_000));
    g.set_value("us.w2.0.box1", d(22_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(22_000));
    g.set_value("us.w2.0.box17", d(400));
    g.set_value("us.w2.0.box19", d(300));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    // Federal EIC (1 custodial qualifying child at $22,000 Single) = $4,232
    g.set_value("us.f1040.l27a", d(4_232));

    // Form IT-209 inputs (noncustodial child Noah, age 9)
    g.set_value("ny.it209.claim_credit", Value::Bool(true));
    g.set_value("ny.it209.taxpayer_age", Value::Integer(35));
    g.set_value("ny.it209.noncustodial_children_count", Value::Integer(1));
    g.set_value("ny.it209.scu_order_in_effect", Value::Bool(true));
    g.set_value("ny.it209.support_payments_current", Value::Bool(true));
    g.set_value("ny.it209.has_valid_ssn", Value::Bool(true));
    g.set_value("ny.it209.filed_form_2555", Value::Bool(false));
    g.set_value("ny.it209.investment_income", d(0));
    g.set_value("ny.it209.claimed_federal_eic", Value::Bool(true));
    g.set_value(
        "ny.it209.claimed_federal_eic_with_children",
        Value::Bool(true),
    );
    g.set_value("ny.it209.federal_eic_amount", d(4_232));

    // Form IT-209 Part 3 & Part 4 ($22,000 earned income -> Col a $4,328 -> 20% = $866; Col b $0 -> 2.5x = $0)
    assert_eq!(m(&g, "ny.it209.l16"), Money::from_dollars(22_000));
    assert_eq!(m(&g, "ny.it209.l17"), Money::from_dollars(22_000));
    assert_eq!(m(&g, "ny.it209.l18"), Money::from_dollars(4_328));
    assert!(b(&g, "ny.it209.l19"));
    assert!(!b(&g, "ny.it209.l20"));
    assert_eq!(m(&g, "ny.it209.l21"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l22"), Money::from_dollars(4_328));
    assert_eq!(m(&g, "ny.it209.l24"), Money::from_dollars(866));
    assert_eq!(m(&g, "ny.it209.l25"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l28"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l29"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l31"), Money::ZERO);
    assert_eq!(m(&g, "ny.it209.l32"), Money::from_dollars(866));

    // Form IT-209 Schedule B (Regular NYS EIC $1,230 > Line 43 $866 -> routes to IT-201 Line 65!)
    assert!(b(&g, "ny.it209.l33"));
    assert!(b(&g, "ny.it209.l34"));
    assert_eq!(m(&g, "ny.it209.l35"), Money::from_dollars(4_232));
    assert_eq!(m(&g, "ny.it209.l37"), Money::from_dollars(1_270));
    assert_eq!(m(&g, "ny.it209.l38"), Money::from_dollars(554));
    assert_eq!(m(&g, "ny.it209.l39"), Money::from_dollars(554));
    assert_eq!(m(&g, "ny.it209.l40"), Money::from_dollars(40));
    assert_eq!(m(&g, "ny.it209.l41"), Money::from_dollars(40));
    assert_eq!(m(&g, "ny.it209.l42"), Money::from_dollars(1_230));
    assert_eq!(m(&g, "ny.it209.l43"), Money::from_dollars(866));
    assert_eq!(
        g.get_value("ny.it209.selected_credit").as_str(),
        Some("nys_eic")
    );

    // Form IT-209 Schedule C (NYC EIC: 16% of $4,232 = $677)
    assert!(b(&g, "ny.it209.l44"));
    assert_eq!(m(&g, "ny.it209.l45"), Money::from_dollars(677));

    // Form IT-201 payment & refund lines
    assert_eq!(m(&g, "ny.it201.l65"), Money::from_dollars(1_230));
    assert_eq!(m(&g, "ny.it201.l66"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l70"), Money::from_dollars(677));
    assert_eq!(NewYork2025.form_required("it209", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it215", &g), Some(false));
    assert!(
        g.get_value("ny.ny7.diagnostics").as_bool() == Some(true) && g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

// =============================================================================================
// Scenario NY7-4: Form IT-201 MFJ — Multi-Fund Voluntary Contributions on Form IT-227
// =============================================================================================

#[test]
fn test_scenario_ny7_4_it227_mfj_multi_fund_contributions() {
    let mut g = build_graph();

    // MFJ, Full-Year NYS residents (Monroe County, non-NYC, non-Yonkers)
    g.set_value("us.filing_status", Value::Text("mfj".into()));
    g.set_value("ny.filing_status", Value::Text("mfj".into()));
    g.set_value("ny.residency", Value::Text("full_year_resident".into()));
    g.set_value("ny.county", Value::Text("Monroe".into()));
    g.set_value("ny.school_district.name", Value::Text("Rochester".into()));
    g.set_value("ny.school_district.code", Value::Text("534".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.sales_use_tax", d(0));

    // Wages & withholding: $70,000 + $50,000 = $120,000; $3,800 + $2,700 = $6,500 NY withheld
    g.set_value("us.f1040.l1z", d(120_000));
    g.set_value("us.f1040.l11b", d(120_000));
    g.set_value("us.w2.0.box1", d(70_000));
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", d(70_000));
    g.set_value("us.w2.0.box17", d(3_800));
    g.set_value("us.w2.1.box1", d(50_000));
    g.set_value("us.w2.1.box15", Value::Text("NY".into()));
    g.set_value("us.w2.1.box16", d(50_000));
    g.set_value("us.w2.1.box17", d(2_700));

    // Form IT-227 voluntary contributions across 13 funds totaling $934
    let contributions = [
        (1, 100),  // Return a Gift to Wildlife
        (2, 50),   // Missing and Exploited Children
        (3, 75),   // Breast Cancer Research
        (4, 50),   // Alzheimer's Fund
        (5, 4),    // Olympic Fund ($2 taxpayer + $2 spouse)
        (7, 100),  // 9/11 Memorial
        (8, 50),   // Volunteer Firefighting
        (11, 100), // Homeless Veterans
        (16, 25),  // Love Your Library Fund
        (23, 150), // Gifts to Food Banks Fund
        (25, 50),  // Gift to The Arts Fund
        (27, 80),  // NYS Campaign Finance Fund ($40 taxpayer + $40 spouse)
        (36, 100), // Childhood Cancer Research Fund
    ];
    for (line, amount) in contributions {
        g.set_value(format!("ny.it227.l{line}"), d(amount));
    }

    // Verify all 36 Form IT-227 lines and Part 2 Line 1 total
    for n in 1..=36 {
        let expected = contributions
            .iter()
            .find(|(l, _)| *l == n)
            .map(|(_, amt)| Money::from_dollars(*amt))
            .unwrap_or(Money::ZERO);
        assert_eq!(m(&g, &format!("ny.it227.l{n}")), expected);
    }
    assert_eq!(m(&g, "ny.it227.p2.l1"), Money::from_dollars(934));
    assert_eq!(m(&g, "ny.it227.part2.l1"), Money::from_dollars(934));

    // Form IT-201 lines
    assert_eq!(m(&g, "ny.it201.l1"), Money::from_dollars(120_000));
    assert_eq!(m(&g, "ny.it201.l17"), Money::from_dollars(120_000));
    assert_eq!(m(&g, "ny.it201.l19"), Money::from_dollars(120_000));
    assert_eq!(m(&g, "ny.it201.l24"), Money::from_dollars(120_000));
    assert_eq!(m(&g, "ny.it201.l33"), Money::from_dollars(120_000));
    assert_eq!(m(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(m(&g, "ny.it201.l35"), Money::from_dollars(103_950));
    assert_eq!(m(&g, "ny.it201.l37"), Money::from_dollars(103_950));
    assert_eq!(m(&g, "ny.it201.l38"), Money::from_dollars(103_950));
    assert_eq!(m(&g, "ny.it201.l39"), Money::from_dollars(5_467));
    assert_eq!(m(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l44"), Money::from_dollars(5_467));
    assert_eq!(m(&g, "ny.it201.l46"), Money::from_dollars(5_467));
    assert_eq!(m(&g, "ny.it201.l58"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l59"), Money::ZERO);
    assert_eq!(m(&g, "ny.it201.l60"), Money::from_dollars(934));
    assert_eq!(m(&g, "ny.it201.l61"), Money::from_dollars(6_401));
    assert_eq!(m(&g, "ny.it201.l62"), Money::from_dollars(6_401));
    assert_eq!(m(&g, "ny.it201.l72"), Money::from_dollars(6_500));
    assert_eq!(m(&g, "ny.it201.l76"), Money::from_dollars(6_500));
    assert_eq!(m(&g, "ny.it201.l77"), Money::from_dollars(99));
    assert_eq!(m(&g, "ny.it201.l78"), Money::from_dollars(99));
    assert_eq!(m(&g, "ny.it201.l78b"), Money::from_dollars(99));
    assert_eq!(m(&g, "ny.it201.l80"), Money::ZERO);

    assert_eq!(NewYork2025.form_required("it227", &g), Some(true));
    assert!(
        g.get_value("ny.ny7.diagnostics").as_bool() == Some(true) && g.get_diagnostics().is_empty(),
        "diagnostics: {:?}",
        g.get_diagnostics()
    );
}

// =============================================================================================
// Worked Examples from Primary Sources (`research/specs/2025/ny/ny7-it2105_9-it209-it227.md` §5)
// =============================================================================================

#[test]
fn test_worked_examples_5_1_and_5_2_from_spec() {
    // Worked Example 5.1: Form IT-2105.9 Line 23 Example (`nys.it2105-9i.2025 p. 2`)
    // Underpayment on Line 21 = $2,050, paid 7 days before April 15, 2026:
    // Line 22 = round($2,050 * 0.06313) = $129
    // Line 23 = round($2,050 * 7 * 0.00026) = $4
    // Line 24 = $129 - $4 = $125
    {
        let mut g = build_graph();
        g.set_value("ny.it2105_9.l1", d(3_500));
        g.set_value("ny.it2105_9.l14", d(1_100));
        g.set_value("ny.it2105_9.ws_l15.a", d(2_400));
        g.set_value("ny.it2105_9.prior_year.tax", d(3_150));
        g.set_value("ny.it2105_9.prior_year.ny_agi", d(80_000));
        g.set_value("ny.it2105_9.prior_year.full_12_months", Value::Bool(true));
        g.set_value("ny.it2105_9.short_method_eligible", Value::Bool(true));
        g.set_value("ny.it2105_9.days_paid_before_apr15", Value::Integer(7));

        assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(3_150));
        assert_eq!(m(&g, "ny.it2105_9.l20"), Money::from_dollars(1_100));
        assert_eq!(m(&g, "ny.it2105_9.l21"), Money::from_dollars(2_050));
        assert_eq!(m(&g, "ny.it2105_9.l22"), Money::from_dollars(129));
        assert_eq!(m(&g, "ny.it2105_9.l23"), Money::from_dollars(4));
        assert_eq!(m(&g, "ny.it2105_9.l24"), Money::from_dollars(125));
    }

    // Worked Example 5.2: Form IT-209 Line 18 Example (`nys.it209i.2025 p. 5`)
    // Earned income on Line 16 = $5,000 -> Column a lookup = $1,709 -> Line 24 = round($1,709 * 0.20) = $342
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.residency", Value::Text("full_year_resident".into()));
        g.set_value("us.f1040.l1z", d(5_000));
        g.set_value("us.f1040.l11b", d(5_000));
        g.set_value("ny.it209.claim_credit", Value::Bool(true));
        g.set_value("ny.it209.taxpayer_age", Value::Integer(30));
        g.set_value("ny.it209.noncustodial_children_count", Value::Integer(1));
        g.set_value("ny.it209.scu_order_in_effect", Value::Bool(true));
        g.set_value("ny.it209.support_payments_current", Value::Bool(true));

        assert_eq!(m(&g, "ny.it209.l16"), Money::from_dollars(5_000));
        assert_eq!(m(&g, "ny.it209.l18"), Money::from_dollars(1_709));
        assert_eq!(m(&g, "ny.it209.l22"), Money::from_dollars(1_709));
        assert_eq!(m(&g, "ny.it209.l24"), Money::from_dollars(342));
    }
}

// =============================================================================================
// Boundary, Cap, and Disqualification Diagnostic Tests
// =============================================================================================

#[test]
fn test_it2105_9_boundary_and_unsupported_diagnostics() {
    // 1. De minimis $299 vs $300 threshold on Line 15
    {
        let mut g = build_graph();
        g.set_value("ny.it2105_9.l1", d(1_299));
        g.set_value("ny.it2105_9.l14", d(1_000));
        g.set_value("ny.it2105_9.ws_l15.a", d(299));
        g.set_value("ny.it2105_9.short_method_eligible", Value::Bool(true));
        assert_eq!(m(&g, "ny.it2105_9.l15"), Money::from_dollars(299));
        assert_eq!(g.get_value("ny.it2105_9.ws_l15.e").as_integer(), Some(0));
        assert_eq!(m(&g, "ny.it2105_9.l21"), Money::ZERO);
        assert_eq!(m(&g, "ny.it2105_9.l24"), Money::ZERO);
    }
    {
        let mut g = build_graph();
        g.set_value("ny.it2105_9.l1", d(1_300));
        g.set_value("ny.it2105_9.l14", d(1_000));
        g.set_value("ny.it2105_9.ws_l15.a", d(300));
        g.set_value("ny.it2105_9.short_method_eligible", Value::Bool(true));
        assert_eq!(m(&g, "ny.it2105_9.l15"), Money::from_dollars(300));
        assert_eq!(g.get_value("ny.it2105_9.ws_l15.e").as_integer(), Some(1));
        assert_eq!(m(&g, "ny.it2105_9.l17"), Money::from_dollars(1_170));
        assert_eq!(m(&g, "ny.it2105_9.l21"), Money::from_dollars(170));
        assert!(m(&g, "ny.it2105_9.l24") > Money::ZERO);
    }

    // 2. Annualized Income Installment Method & Farmers/Fishermen / Waiver Unsupported + Invalid Days Error
    {
        let mut g = build_graph();
        g.set_value("ny.it2105_9.annualized", Value::Bool(true));
        g.set_value("ny.it2105_9.farmers_fishermen", Value::Bool(true));
        g.set_value("ny.it2105_9.days_paid_before_apr15", Value::Integer(400));
        let _ = g.get_value("ny.ny7.diagnostics");

        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.message.contains("Annualized Income Installment Method")
        }));
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Unsupported && d.message.contains("farmers and fishermen")
        }));
        assert!(
            diags.iter().any(|d| {
                d.severity == Severity::Error && d.message.contains("between 0 and 365")
            })
        );
    }
}

#[test]
fn test_it209_mutual_exclusion_and_disqualification_diagnostics() {
    // 1. Simultaneous Form IT-215 and Form IT-209 claim -> Error diagnostic
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.residency", Value::Text("full_year_resident".into()));
        g.set_value("us.f1040.l1z", d(18_000));
        g.set_value("us.f1040.l11b", d(18_000));
        g.set_value("us.w2.0.box1", d(18_000));
        g.set_value("us.f1040.l27a", d(83));
        g.set_value("ny.it209.claim_credit", Value::Bool(true));
        g.set_value("ny.it209.taxpayer_age", Value::Integer(32));
        g.set_value("ny.it209.noncustodial_children_count", Value::Integer(1));
        g.set_value("ny.it209.scu_order_in_effect", Value::Bool(true));
        g.set_value("ny.it209.support_payments_current", Value::Bool(true));
        g.set_value("ny.it215.claim_credit", Value::Bool(true));
        let _ = g.get_value("ny.ny7.diagnostics");

        assert!(g.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Error && d.message.contains("may not claim both")
        }));
    }

    // 2. Nonresident, under age 18, unpaid support, investment income > $11,950, and IT-209-ATT recertification
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.residency", Value::Text("nonresident".into()));
        g.set_value("us.f1040.l1z", d(18_000));
        g.set_value("us.f1040.l11b", d(18_000));
        g.set_value("us.w2.0.box1", d(18_000));
        g.set_value("ny.it209.claim_credit", Value::Bool(true));
        g.set_value("ny.it209.taxpayer_age", Value::Integer(17));
        g.set_value("ny.it209.noncustodial_children_count", Value::Integer(1));
        g.set_value("ny.it209.scu_order_in_effect", Value::Bool(true));
        g.set_value("ny.it209.support_due_amount", d(3_600));
        g.set_value("ny.it209.support_paid_amount", d(3_000)); // < $3,600 due
        g.set_value("ny.it209.investment_income", d(11_951)); // > $11,950 cap
        g.set_value("ny.it209.l12", Value::Bool(true));
        let _ = g.get_value("ny.ny7.diagnostics");

        assert_eq!(m(&g, "ny.it209.l32"), Money::ZERO);
        assert_eq!(m(&g, "ny.it209.l42"), Money::ZERO);
        assert_eq!(m(&g, "ny.it209.l43"), Money::ZERO);

        let diags = g.get_diagnostics();
        assert!(
            diags
                .iter()
                .any(|d| { d.severity == Severity::Error && d.message.contains("Line 1") })
        );
        assert!(
            diags
                .iter()
                .any(|d| { d.severity == Severity::Error && d.message.contains("Line 2") })
        );
        assert!(
            diags
                .iter()
                .any(|d| { d.severity == Severity::Error && d.message.contains("Line 5") })
        );
        assert!(
            diags
                .iter()
                .any(|d| { d.severity == Severity::Error && d.message.contains("Line 10") })
        );
        assert!(
            diags.iter().any(|d| {
                d.severity == Severity::Unsupported && d.message.contains("IT-209-ATT")
            })
        );
    }
}

#[test]
fn test_it227_cap_and_nonresident_campaign_fund_diagnostics() {
    // 1. Single filer exceeding $2 Olympic Fund cap and $40 Campaign Finance Fund cap
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.residency", Value::Text("full_year_resident".into()));
        g.set_value("ny.it227.l5", d(3));
        g.set_value("ny.it227.l27", d(41));
        let _ = g.get_value("ny.ny7.diagnostics");

        let diags = g.get_diagnostics();
        assert!(
            diags
                .iter()
                .any(|d| { d.severity == Severity::Error && d.message.contains("Olympic Fund") })
        );
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Error && d.message.contains("Campaign Finance Fund")
        }));
    }

    // 2. MFJ filer exceeding $4 Olympic Fund cap and $80 Campaign Finance Fund cap
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("mfj".into()));
        g.set_value("ny.residency", Value::Text("full_year_resident".into()));
        g.set_value("ny.it227.l5", d(5));
        g.set_value("ny.it227.l27", d(81));
        let _ = g.get_value("ny.ny7.diagnostics");

        let diags = g.get_diagnostics();
        assert!(
            diags
                .iter()
                .any(|d| { d.severity == Severity::Error && d.message.contains("Olympic Fund") })
        );
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Error && d.message.contains("Campaign Finance Fund")
        }));
    }

    // 3. Full-year nonresident contributing to Line 27 (NYS Campaign Finance Fund) -> Error
    {
        let mut g = build_graph();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value("ny.residency", Value::Text("nonresident".into()));
        g.set_value("ny.it227.l27", d(20));
        let _ = g.get_value("ny.ny7.diagnostics");

        let diags = g.get_diagnostics();
        assert!(diags.iter().any(|d| {
            d.severity == Severity::Error
                && d.message
                    .contains("full-year nonresidents are not eligible")
        }));
    }
}

// =============================================================================================
// PDF Field Map Validation Tests
// =============================================================================================

#[test]
fn test_it2105_9_it209_it227_field_maps_valid() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let g = build_graph();

    for (form_file, expected_form) in [
        ("forms/2025/it2105_9.fields.toml", "it2105_9"),
        ("forms/2025/it209.fields.toml", "it209"),
        ("forms/2025/it227.fields.toml", "it227"),
    ] {
        let map_path = root.join(form_file);
        let map_str = std::fs::read_to_string(&map_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", map_path.display()));
        let map = FieldMap::parse(&map_str)
            .unwrap_or_else(|e| panic!("failed to parse {}: {e}", map_path.display()));
        assert_eq!(map.form, expected_form);
        assert_eq!(map.jurisdiction, "ny");
        assert_eq!(map.year, 2025);

        for f in &map.fields {
            if !f.id.starts_with("id.") {
                assert!(
                    g.derived_defs().contains_key(&f.id),
                    "field map {} references unknown node {}",
                    form_file,
                    f.id
                );
            }
        }
    }
}

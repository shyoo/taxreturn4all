//! Comprehensive TY2025 Yonkers resident income tax surcharge, Form Y-203 nonresident
//! earnings tax, and MCTMT scenarios and tests.
//!
//! Verifies:
//! - Scenario NY5-1: MFJ Full-Year Yonkers Residents, Standard Deduction, Empire State Child Credit,
//!   Yonkers Resident Income Tax Surcharge (Worksheet A), W-2 Yonkers Withholding, Overpayment/Refund.
//! - Scenario NY5-2: Single, Full-Year NYS Resident Outside Yonkers, W-2 Wages in Yonkers, Form Y-203
//!   Nonresident Earnings Tax (Exclusion Table Lookup), Transfer to Line 56.
//! - Scenario NY5-3: Single, Full-Year NYS & NYC Resident, Sole Proprietor in MCTD Zone 1 & Zone 2
//!   Exceeding $50,000 Thresholds, Computing MCTMT Lines 54a–54e.
//! - Unit tests for Form Y-203 36-cell exclusion table lookup.
//! - Unit tests for MCTMT MFJ individual $50,000 threshold rules.
//! - Validation of `forms/2025/y203.fields.toml` mapping integrity.

use std::collections::HashSet;
use t4a_graph::{Graph, Severity, Value};
use t4a_money::Money;
use t4a_ny_2025::FilingStatus;
use t4a_ny_2025::NewYork2025;
use t4a_ny_2025::yonkers_mctmt::YonkersMctmtParams;
use t4a_pdf::FieldMap;
use t4a_state::StateModule;

fn dollars(amount: i64) -> Value {
    Value::Money(Money::from_dollars(amount))
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn init_ny_graph(status: FilingStatus) -> Graph {
    let mut g = Graph::new();
    NewYork2025
        .register_rules(&mut g)
        .expect("registered NY rules");

    let status_str = match status {
        FilingStatus::Single => "single",
        FilingStatus::Mfj => "mfj",
        FilingStatus::Mfs => "mfs",
        FilingStatus::Hoh => "hoh",
        FilingStatus::Qss => "qss",
    };

    g.set_value("us.filing_status", Value::Enum(status_str.into()));
    g.set_value("ny.filing_status", Value::Enum(status_str.into()));
    g.set_value("ny.residency", Value::Enum("full_year_resident".into()));
    g.set_value("ny.foreign_financial_account", Value::Bool(false));
    g.set_value(
        "us.taxpayer.can_be_claimed_as_dependent",
        Value::Bool(false),
    );
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));
    g
}

// =================================================================================================
// Scenario NY5-1: MFJ Full-Year Yonkers Residents, Worksheet A Surcharge, Withholding, Refund
// =================================================================================================
#[test]
fn scenario_ny5_1_mfj_full_year_yonkers_resident_worksheet_a_and_withholding() {
    let mut g = init_ny_graph(FilingStatus::Mfj);

    // Identity and residency
    g.set_value("ny.address.street", Value::Text("100 Riverdale Ave".into()));
    g.set_value("ny.address.city", Value::Text("Yonkers".into()));
    g.set_value("ny.address.zip", Value::Text("10701".into()));
    g.set_value("ny.county", Value::Text("Westchester".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("Yonkers City SD".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("716".into()));

    // Yonkers residency (Item D2)
    g.set_value("ny.yonkers.living_quarters", Value::Bool(true));
    g.set_value("ny.yonkers.months_lived_taxpayer", Value::Integer(12));
    g.set_value("ny.yonkers.months_lived_spouse", Value::Integer(12));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(true));

    // NYC residency (Item E)
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.days_in_city", Value::Integer(0));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));

    // Federal Form 1040 income amounts
    g.set_value("us.f1040.l1z", dollars(62_000));
    g.set_value("us.f1040.l11b", dollars(62_000));

    // Form W-2: Liam Davis (primary)
    g.set_value("us.w2.0.box1", dollars(42_000));
    g.set_value("us.w2.0.box2", dollars(3_200));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(42_000));
    g.set_value("us.w2.0.box17", dollars(1_650));
    g.set_value("us.w2.0.box18", dollars(42_000));
    g.set_value("us.w2.0.box19", dollars(350));
    g.set_value("us.w2.0.box20", Value::Text("YONKERS".into()));

    // Form W-2: Olivia Davis (spouse)
    g.set_value("us.w2.1.box1", dollars(20_000));
    g.set_value("us.w2.1.box2", dollars(1_100));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(20_000));
    g.set_value("us.w2.1.box17", dollars(650));
    g.set_value("us.w2.1.box18", dollars(20_000));
    g.set_value("us.w2.1.box19", dollars(150));
    g.set_value("us.w2.1.box20", Value::Text("YONKERS".into()));

    // Dependents & Form IT-213: Noah Davis (age 3)
    g.set_value("ny.dependents.count", Value::Integer(1));
    g.set_value("ny.it201.item_h.count", Value::Integer(1));
    g.set_value("ny.it213.claim_credit", Value::Bool(true));
    g.set_value("ny.it213.child.0.age_dec31", Value::Integer(3));

    g.recompute_all();

    // Verify Item D2 fields
    assert_eq!(g.get_value("ny.it201.item_d2_1.yes").as_bool(), Some(true));
    assert_eq!(g.get_value("ny.it201.item_d2_1.no").as_bool(), Some(false));
    assert_eq!(
        g.get_value("ny.it201.item_d2_2").as_integer(),
        Some(12),
        "Item D2(2) taxpayer months"
    );
    assert_eq!(
        g.get_value("ny.it201.item_d2_3").as_integer(),
        Some(12),
        "Item D2(3) spouse months"
    );
    assert!(
        g.get_value("ny.it201.item_d2_4.yes").is_absent(),
        "Item D2(4) blank when D2(1) is Yes"
    );

    // Form IT-201 Page 1 & 2 Income and Tax
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(62_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(62_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(62_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(62_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(45_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(44_950));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(44_950));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(2_141));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(2_141));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(2_141));

    // Yonkers Worksheet A breakdown
    assert_eq!(money(&g, "ny.yonkers.ws_a.la"), Money::from_dollars(2_141));
    assert_eq!(money(&g, "ny.yonkers.ws_a.lb"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.yonkers.ws_a.lj"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.yonkers.ws_a.ll"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.yonkers.ws_a.lm"), Money::from_dollars(1_141));
    assert_eq!(money(&g, "ny.yonkers.ws_a.lo"), Money::from_dollars(191));

    // Form IT-201 Page 3 Taxes
    assert_eq!(money(&g, "ny.it201.l54"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l54e"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l55"), Money::from_dollars(191));
    assert_eq!(money(&g, "ny.it201.l56"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l57"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(191));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(2_332));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(2_332));

    // Form IT-201 Page 4 Refundable Credits, Withholding, Payments, and Refund
    assert_eq!(money(&g, "ny.it201.l63"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_300));
    assert_eq!(money(&g, "ny.it201.l73"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it201.l74"),
        Money::from_dollars(500),
        "Line 74 total Yonkers tax withheld"
    );
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_800));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(1_468));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(1_468));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(1_468)
    );

    // Form requirements & Diagnostics
    assert_eq!(
        NewYork2025.form_required("y203", &g),
        Some(false),
        "Form Y-203 should not be required for full-year Yonkers resident"
    );
    let diagnostics = g.get_diagnostics();
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NY5-1 should have no error or unsupported diagnostics: {:?}",
        diagnostics
    );
}

// =================================================================================================
// Scenario NY5-2: Single White Plains Resident, W-2 Yonkers Wages, Form Y-203 Exclusion Table
// =================================================================================================
#[test]
fn scenario_ny5_2_single_white_plains_resident_yonkers_w2_wages_y203_exclusion() {
    let mut g = init_ny_graph(FilingStatus::Single);

    // Identity and residency
    g.set_value("ny.address.street", Value::Text("200 Hamilton Ave".into()));
    g.set_value("ny.address.city", Value::Text("White Plains".into()));
    g.set_value("ny.address.zip", Value::Text("10601".into()));
    g.set_value("ny.county", Value::Text("Westchester".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("White Plains City SD".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("688".into()));

    // Yonkers residency & work (Item D2)
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.yonkers.worked_in_yonkers", Value::Bool(true));

    // NYC residency (Item E)
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.days_in_city", Value::Integer(0));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));

    // Federal Form 1040 income amounts
    g.set_value("us.f1040.l1z", dollars(24_000));
    g.set_value("us.f1040.l11b", dollars(24_000));

    // Form W-2: Maya Lin
    g.set_value("us.w2.0.box1", dollars(24_000));
    g.set_value("us.w2.0.box2", dollars(1_200));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(24_000));
    g.set_value("us.w2.0.box17", dollars(750));
    g.set_value("us.w2.0.box18", dollars(24_000));
    g.set_value("us.w2.0.box19", dollars(105));
    g.set_value("us.w2.0.box20", Value::Text("YONKERS".into()));

    g.recompute_all();

    // Verify Item D2 fields
    assert_eq!(g.get_value("ny.it201.item_d2_1.yes").as_bool(), Some(false));
    assert_eq!(g.get_value("ny.it201.item_d2_1.no").as_bool(), Some(true));
    assert!(
        g.get_value("ny.it201.item_d2_2").is_absent(),
        "Item D2(2) absent when D2(1) is No"
    );
    assert!(
        g.get_value("ny.it201.item_d2_3").is_absent(),
        "Item D2(3) absent when D2(1) is No"
    );
    assert_eq!(
        g.get_value("ny.it201.item_d2_4.yes").as_bool(),
        Some(true),
        "Item D2(4) Yes when worked in Yonkers"
    );
    assert_eq!(
        g.get_value("ny.it201.item_d2_4.no").as_bool(),
        Some(false),
        "Item D2(4) No is false"
    );

    // Form Y-203 line computations
    assert_eq!(
        money(&g, "ny.y203.l1"),
        Money::from_dollars(24_000),
        "Y-203 Line 1 wages"
    );
    assert_eq!(money(&g, "ny.y203.l2"), Money::ZERO);
    assert_eq!(money(&g, "ny.y203.l3"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.y203.l3a"), Money::ZERO);
    assert_eq!(money(&g, "ny.y203.l3b"), Money::from_dollars(24_000));
    assert_eq!(
        money(&g, "ny.y203.l4"),
        Money::from_dollars(1_000),
        "Y-203 Line 4 exclusion from 36-cell table ($24,000 tier 3, 12 months = $1,000)"
    );
    assert_eq!(
        money(&g, "ny.y203.l5"),
        Money::from_dollars(23_000),
        "Y-203 Line 5 taxable"
    );
    assert_eq!(
        money(&g, "ny.y203.l6"),
        Money::from_dollars(115),
        "Y-203 Line 6 tax ($23,000 * 0.5% = $115)"
    );

    // Form IT-201 Page 1 & 2
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(16_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(16_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(16_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(717));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(40));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(677));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(677));

    // Form IT-201 Page 3 Taxes
    assert_eq!(money(&g, "ny.it201.l54"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l54e"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l55"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it201.l56"),
        Money::from_dollars(115),
        "IT-201 Line 56 transferred from Form Y-203 Line 6"
    );
    assert_eq!(money(&g, "ny.it201.l57"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(115));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(792));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(792));

    // Form IT-201 Page 4 Withholding, Payments, and Refund
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(750));
    assert_eq!(
        money(&g, "ny.it201.l74"),
        Money::from_dollars(105),
        "Line 74 Yonkers tax withheld"
    );
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(855));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(63));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(63));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(63)
    );

    // Form requirements & Diagnostics
    assert_eq!(
        NewYork2025.form_required("y203", &g),
        Some(true),
        "Form Y-203 must be required when Line 56 > 0"
    );
    let diagnostics = g.get_diagnostics();
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NY5-2 should have no error or unsupported diagnostics: {:?}",
        diagnostics
    );
}

// =================================================================================================
// Scenario NY5-3: Single NYC Resident Sole Proprietor in MCTD Zone 1 & Zone 2
// =================================================================================================
#[test]
fn scenario_ny5_3_single_nyc_resident_sole_proprietorship_mctd_zone1_zone2() {
    let mut g = init_ny_graph(FilingStatus::Single);

    // Identity and residency
    g.set_value(
        "ny.address.street",
        Value::Text("45-10 Court Square".into()),
    );
    g.set_value("ny.address.city", Value::Text("Long Island City".into()));
    g.set_value("ny.address.zip", Value::Text("11101".into()));
    g.set_value("ny.county", Value::Text("Queens".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("New York City Public Schools".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("001".into()));

    // NYC residency: full-year NYC resident leaves Item E blank, sets Item F (months = 12)
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(12));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(true));

    // Yonkers residency (None)
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));
    g.set_value("ny.yonkers.full_year_resident", Value::Bool(false));
    g.set_value("ny.yonkers.worked_in_yonkers", Value::Bool(false));

    // Federal Form 1040 income & adjustments
    // Business 1 (Zone 1): $65,000 net profit -> $60,028 net SE earnings
    // Business 2 (Zone 2): $58,000 net profit -> $53,563 net SE earnings
    // Schedule 1 Line 3 business income: $123,000
    // Schedule 1 Line 15 1/2 SE tax deduction: $8,690
    // FAGI: $114,310
    g.set_value("us.sch1.l3", dollars(123_000));
    g.set_value("us.f1040.l8", dollars(123_000));
    g.set_value("us.sch1.l26", dollars(8_690));
    g.set_value("us.f1040.l10", dollars(8_690));
    g.set_value("us.f1040.l11b", dollars(114_310));

    // MCTMT earnings allocations
    g.set_value("ny.mctmt.zone1.taxpayer_earnings", dollars(60_028));
    g.set_value("ny.mctmt.zone2.taxpayer_earnings", dollars(53_563));

    // Estimated tax payments
    g.set_value("ny.estimated_payments_made", dollars(10_500));

    g.recompute_all();

    // Form IT-201 Page 1 & 2
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(123_000));
    assert_eq!(money(&g, "ny.it201.l18"), Money::from_dollars(8_690));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(114_310));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(114_310));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(106_310));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(106_310));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(106_310));

    // Line 39: Tax Computation Worksheet 7
    assert_eq!(
        money(&g, "ny.it201.l39"),
        Money::from_dollars(5_886),
        "NYS tax via Tax Computation Worksheet 7"
    );
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(5_886));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(5_886));

    // NYC Resident Tax (Lines 47 through 54)
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(106_310));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(3_996));
    assert_eq!(money(&g, "ny.it201.l48"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(3_996));
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(3_996));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(3_996));

    // MCTMT (Lines 54a through 54e)
    assert_eq!(
        money(&g, "ny.it201.l54a"),
        Money::from_dollars(60_028),
        "Line 54a Zone 1 net earnings base"
    );
    assert_eq!(
        money(&g, "ny.it201.l54b"),
        Money::from_dollars(53_563),
        "Line 54b Zone 2 net earnings base"
    );
    assert_eq!(
        money(&g, "ny.it201.l54c"),
        Money::from_dollars(360),
        "Line 54c Zone 1 tax ($60,028 * 0.0060 = $360)"
    );
    assert_eq!(
        money(&g, "ny.it201.l54d"),
        Money::from_dollars(182),
        "Line 54d Zone 2 tax ($53,563 * 0.0034 = $182)"
    );
    assert_eq!(
        money(&g, "ny.it201.l54e"),
        Money::from_dollars(542),
        "Line 54e total MCTMT ($360 + $182 = $542)"
    );

    // Yonkers Taxes (Lines 55–57)
    assert_eq!(money(&g, "ny.it201.l55"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l56"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l57"), Money::ZERO);

    // Total NYC/Yonkers/MCTMT and Total Taxes
    assert_eq!(
        money(&g, "ny.it201.l58"),
        Money::from_dollars(4_538),
        "Line 58 total local tax ($3,996 + $542)"
    );
    assert_eq!(
        money(&g, "ny.it201.l61"),
        Money::from_dollars(10_424),
        "Line 61 total taxes ($5,886 + $4,538)"
    );
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(10_424));

    // Page 4 Credits, Payments, and Refund
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(63));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(236));
    assert_eq!(money(&g, "ny.it201.l75"), Money::from_dollars(10_500));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(10_799));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(375));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(375));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(375)
    );

    // Form requirements & Diagnostics
    let diagnostics = g.get_diagnostics();
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported),
        "NY5-3 should have no error or unsupported diagnostics: {:?}",
        diagnostics
    );
}

// =================================================================================================
// Unit Tests: Form Y-203 36-Cell Exclusion Table Lookup
// =================================================================================================
#[test]
fn test_y203_exclusion_table_all_36_cells() {
    let params = YonkersMctmtParams::load();
    let y = &params.yonkers_nonresident;

    // Expected statutory table (nys.blank.y203.2025 p. 1)
    let expected: [(u8, i64, i64, i64); 12] = [
        (1, 250, 167, 83),
        (2, 500, 333, 167),
        (3, 750, 500, 250),
        (4, 1000, 667, 333),
        (5, 1250, 833, 417),
        (6, 1500, 1000, 500),
        (7, 1750, 1167, 583),
        (8, 2000, 1333, 667),
        (9, 2250, 1500, 750),
        (10, 2500, 1667, 833),
        (11, 2750, 1833, 917),
        (12, 3000, 2000, 1000),
    ];

    for (m, t1, t2, t3) in expected {
        // Tier 1: $0 to $10,000 (test at $5,000 and boundary $10,000)
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(5_000), m),
            Money::from_dollars(t1),
            "Tier 1 month {m}"
        );
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(10_000), m),
            Money::from_dollars(t1),
            "Tier 1 month {m} boundary"
        );

        // Tier 2: $10,001 to $20,000 (test at $15,000 and boundary $20,000)
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(15_000), m),
            Money::from_dollars(t2),
            "Tier 2 month {m}"
        );
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(20_000), m),
            Money::from_dollars(t2),
            "Tier 2 month {m} boundary"
        );

        // Tier 3: $20,001 to $30,000 (test at $25,000 and boundary $30,000)
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(25_000), m),
            Money::from_dollars(t3),
            "Tier 3 month {m}"
        );
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(30_000), m),
            Money::from_dollars(t3),
            "Tier 3 month {m} boundary"
        );

        // Over $30,000: $0 exclusion
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(30_001), m),
            Money::ZERO,
            "Over $30,000 month {m}"
        );
        assert_eq!(
            y.lookup_exclusion(Money::from_dollars(100_000), m),
            Money::ZERO,
            "Over $30,000 month {m} high income"
        );
    }
}

// =================================================================================================
// Unit Tests: MCTMT MFJ Individual $50,000 Threshold Rules
// =================================================================================================
#[test]
fn test_mctmt_mfj_individual_50k_threshold_rules() {
    // Case A: Spouse 1 earns $55,000, Spouse 2 earns $30,000 -> only Spouse 1 exceeds $50k
    let mut g1 = init_ny_graph(FilingStatus::Mfj);
    g1.set_value("ny.mctmt.zone1.taxpayer_earnings", dollars(55_000));
    g1.set_value("ny.mctmt.zone1.spouse_earnings", dollars(30_000));
    g1.recompute_all();
    assert_eq!(
        money(&g1, "ny.it201.l54a"),
        Money::from_dollars(55_000),
        "Case A: Only Spouse 1 exceeds $50,000, base should be $55,000"
    );
    assert_eq!(
        money(&g1, "ny.it201.l54c"),
        Money::from_dollars(330), // $55,000 * 0.0060 = $330
        "Case A: MCTMT Zone 1 tax"
    );

    // Case B: Spouse 1 earns $40,000, Spouse 2 earns $45,000 (total $85,000 > $50,000, but neither alone)
    let mut g2 = init_ny_graph(FilingStatus::Mfj);
    g2.set_value("ny.mctmt.zone1.taxpayer_earnings", dollars(40_000));
    g2.set_value("ny.mctmt.zone1.spouse_earnings", dollars(45_000));
    g2.recompute_all();
    assert_eq!(
        money(&g2, "ny.it201.l54a"),
        Money::ZERO,
        "Case B: Neither spouse independently exceeds $50,000, base must be $0"
    );
    assert_eq!(
        money(&g2, "ny.it201.l54c"),
        Money::ZERO,
        "Case B: MCTMT Zone 1 tax must be $0"
    );

    // Case C: Spouse 1 earns $60,000, Spouse 2 earns $60,000 (both exceed $50,000)
    let mut g3 = init_ny_graph(FilingStatus::Mfj);
    g3.set_value("ny.mctmt.zone1.taxpayer_earnings", dollars(60_000));
    g3.set_value("ny.mctmt.zone1.spouse_earnings", dollars(60_000));
    g3.recompute_all();
    assert_eq!(
        money(&g3, "ny.it201.l54a"),
        Money::from_dollars(120_000),
        "Case C: Both spouses exceed $50,000, combined base must be $120,000"
    );
    assert_eq!(
        money(&g3, "ny.it201.l54c"),
        Money::from_dollars(720), // $120,000 * 0.0060 = $720
        "Case C: MCTMT Zone 1 tax ($120k * 0.0060 = $720)"
    );
}

// =================================================================================================
// Unit Tests: Form Y-203 Field Map Validation
// =================================================================================================
#[test]
fn test_y203_fields_toml_validation() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../forms/2025/y203.fields.toml");
    let toml_str =
        std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("read {}", path.display()));
    let map = FieldMap::parse(&toml_str).expect("parsed y203.fields.toml");

    assert_eq!(map.form, "y203");
    assert_eq!(map.source, "nys.blank.y203.2025");
    assert_eq!(map.year, 2025);
    assert_eq!(map.jurisdiction, "ny");

    // Verify key fields are mapped
    let mapped_ids: HashSet<_> = map.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(mapped_ids.contains("id.taxpayer.name.full"));
    assert!(mapped_ids.contains("id.taxpayer.ssn"));
    assert!(mapped_ids.contains("ny.y203.l0.item_a_1.no"));
    assert!(mapped_ids.contains("ny.y203.l0.item_a_1.yes"));
    assert!(mapped_ids.contains("ny.y203.l0.item_b.no"));
    assert!(mapped_ids.contains("ny.y203.l0.item_b.yes"));
    assert!(mapped_ids.contains("ny.y203.l0.item_c.no"));
    assert!(mapped_ids.contains("ny.y203.l0.item_c.yes"));
    assert!(mapped_ids.contains("ny.y203.l1"));
    assert!(mapped_ids.contains("ny.y203.l2"));
    assert!(mapped_ids.contains("ny.y203.l3"));
    assert!(mapped_ids.contains("ny.y203.l3a"));
    assert!(mapped_ids.contains("ny.y203.l3b"));
    assert!(mapped_ids.contains("ny.y203.l4"));
    assert!(mapped_ids.contains("ny.y203.l5"));
    assert!(mapped_ids.contains("ny.y203.l6"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l7"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l14"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l15"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l19"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l20"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l21"));
    assert!(mapped_ids.contains("ny.y203.sch_a.l22"));
    assert!(mapped_ids.contains("ny.y203.sch_c.l26.col1"));
    assert!(mapped_ids.contains("ny.y203.sch_c.l30"));
    assert!(mapped_ids.contains("ny.y203.sch_c.l32"));
}

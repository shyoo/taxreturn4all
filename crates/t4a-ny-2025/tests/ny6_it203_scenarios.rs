//! NY6: Nonresident and Part-Year Resident Scenarios (Form IT-203, IT-203-B, IT-203-ATT, Y-203)
//!
//! Verifies:
//! - Scenario NY6-1: Single NJ commuter, Form IT-203-B Schedule A wage allocation (180/240 days = 75.00%),
//!   out-of-state interest excluded from NYS column, NYS Tax Rate Schedule tax, income percentage 0.7389,
//!   allocated NYS tax $2,854, W-2 withholding $3,000, refund $146.
//! - Scenario NY6-2: MFJ part-year resident couple moved CT -> NY July 1, 2025, 1 dependent child,
//!   50% residency split of wages and interest, Form IT-203-B Schedule B living quarters,
//!   standard deduction $16,050, dependent exemption $1,000, base tax $4,340, income pct 0.5000,
//!   allocated NYS tax $2,170, W-2 withholding $2,400, refund $230.
//! - Scenario NY6-3: Single high-income nonresident NJ commuter, $130k wages (115/230 days = 50.00% = $65k NYS wages),
//!   $10k capital gain excluded from NY column, Federal NYAGI $140,000 > $107,650 triggering
//!   Tax Computation Worksheet 7 recapture ($7,719 on Line 38), income pct 0.4643,
//!   allocated NYS tax $3,584, W-2 withholding $4,500, refund $916.
//! - Scenario NY6-4: Single full-year CT resident commuter working 100% in Yonkers, $60k wages,
//!   Tax Table lookup Line 38 $2,697, Form Y-203 Yonkers nonresident earnings tax $300 on Line 53,
//!   income pct 1.0000, allocated NYS tax $2,697, total tax $2,997, NYS withholding $2,800 + Yonkers $300,
//!   refund $103.
//! - Edge cases: Income percentage over 100%, and zero/negative income yielding Rate::ZERO.
//! - FieldMap parsing and integrity verification for all three field maps.

use std::collections::HashSet;
use std::path::PathBuf;
use t4a_graph::{Graph, Value};
use t4a_money::{Money, Rate};
use t4a_ny_2025::FilingStatus;
use t4a_ny_2025::NewYork2025;
use t4a_pdf::FieldMap;
use t4a_state::StateModule;

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn rate(g: &Graph, id: &str) -> Rate {
    g.get_value(id).as_rate().unwrap_or(Rate::ZERO)
}

fn integer(g: &Graph, id: &str) -> i64 {
    g.get_value(id).as_integer().unwrap_or(0)
}

fn boolean(g: &Graph, id: &str) -> bool {
    g.get_value(id).as_bool().unwrap_or(false)
}

fn text(g: &Graph, id: &str) -> String {
    g.get_value(id).as_str().unwrap_or("").to_string()
}

fn init_it203_graph(status: FilingStatus, residency: &str) -> Graph {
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
    g.set_value("ny.residency", Value::Enum(residency.into()));
    g.set_value("ny.residency_status", Value::Enum(residency.into()));
    g.set_value("ny.it203.required", Value::Bool(true));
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
// Scenario NY6-1: Single NJ Commuter, Wage Allocation Schedule A, Interest Excluded, Refund $146
// =================================================================================================
#[test]
fn test_scenario_ny6_1_single_nonresident_commuter_wage_allocation() {
    let mut g = init_it203_graph(FilingStatus::Single, "nonresident");

    // Federal income facts
    g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(80_000)));
    g.set_value("us.f1040.l2b", Value::Money(Money::from_dollars(1_200)));

    // Form IT-203-B Schedule A: Job 1 wage allocation
    g.set_value("ny.it203b.sch_a.1.l1a", Value::Integer(365));
    g.set_value("ny.it203b.sch_a.1.l1b", Value::Integer(104));
    g.set_value("ny.it203b.sch_a.1.l1c", Value::Integer(10));
    g.set_value("ny.it203b.sch_a.1.l1d", Value::Integer(5));
    g.set_value("ny.it203b.sch_a.1.l1e", Value::Integer(6));
    g.set_value("ny.it203b.sch_a.1.l1f", Value::Integer(0));
    g.set_value("ny.it203b.sch_a.1.l1i", Value::Integer(60));
    g.set_value("ny.it203b.sch_a.1.l1j", Value::Integer(0));
    g.set_value(
        "ny.it203b.sch_a.1.l1o",
        Value::Money(Money::from_dollars(80_000)),
    );

    // W-2 NY withholding
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(80_000)));
    g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(3_000)));

    // Page 1 Items
    g.set_value("us.dependents.count", Value::Integer(0));
    g.set_value("ny.it203.item_h", Value::Bool(false));
    g.set_value("ny.living_quarters_in_nys", Value::Bool(false));
    g.set_value("ny.it203.item_d2_1", Value::Bool(false));
    g.set_value("ny.it203.item_d2_4", Value::Bool(false));

    // Verify Schedule A lines
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1g"), 125);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1h"), 240);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1k"), 60);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1l"), 180);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1m"), 240);
    assert_eq!(
        rate(&g, "ny.it203b.sch_a.1.l1n"),
        Rate::decimal("0.7500").unwrap()
    );
    assert_eq!(
        money(&g, "ny.it203b.sch_a.1.l1p"),
        Money::from_dollars(60_000)
    );
    assert_eq!(
        money(&g, "ny.it203b.sch_a.total_allocated_wages"),
        Money::from_dollars(60_000)
    );

    // Verify Page 1 Items
    assert!(boolean(&g, "ny.it203.item_a.single"));
    assert!(!boolean(&g, "ny.it203.item_b.yes"));
    assert!(boolean(&g, "ny.it203.item_b.no"));
    assert!(!boolean(&g, "ny.it203.item_c.yes"));
    assert!(boolean(&g, "ny.it203.item_c.no"));
    assert!(!boolean(&g, "ny.it203.item_d1.yes"));
    assert!(!boolean(&g, "ny.it203.item_d2_1.yes"));
    assert!(!boolean(&g, "ny.it203.item_d2_4.yes"));
    assert!(!boolean(&g, "ny.it203.item_h_1.yes"));
    assert_eq!(integer(&g, "ny.it203.item_i_count"), 0);

    // Verify Page 2 Dual-Column Lines
    assert_eq!(money(&g, "ny.it203.l1.fed"), Money::from_dollars(80_000));
    assert_eq!(money(&g, "ny.it203.l1.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l2.fed"), Money::from_dollars(1_200));
    assert_eq!(money(&g, "ny.it203.l2.nys"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l17.fed"), Money::from_dollars(81_200));
    assert_eq!(money(&g, "ny.it203.l17.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l18.fed"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l18.nys"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l19.fed"), Money::from_dollars(81_200));
    assert_eq!(money(&g, "ny.it203.l19.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l23.fed"), Money::from_dollars(81_200));
    assert_eq!(money(&g, "ny.it203.l23.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l30.fed"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l30.nys"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l31.fed"), Money::from_dollars(81_200));
    assert_eq!(money(&g, "ny.it203.l31.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l32"), Money::from_dollars(81_200));

    // Verify Page 3 Tax Calculation
    assert_eq!(money(&g, "ny.it203.l33"), Money::from_dollars(8_000));
    assert!(boolean(&g, "ny.it203.l33.standard"));
    assert!(!boolean(&g, "ny.it203.l33.itemized"));
    assert_eq!(money(&g, "ny.it203.l34"), Money::from_dollars(73_200));
    assert_eq!(money(&g, "ny.it203.l35"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l36"), Money::from_dollars(73_200));
    assert_eq!(money(&g, "ny.it203.l37"), Money::from_dollars(73_200));
    assert_eq!(money(&g, "ny.it203.l38"), Money::from_dollars(3_862));
    assert_eq!(money(&g, "ny.it203.l39"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l40"), Money::from_dollars(3_862));
    assert_eq!(money(&g, "ny.it203.l44"), Money::from_dollars(3_862));
    assert_eq!(rate(&g, "ny.it203.l45"), Rate::decimal("0.7389").unwrap());
    assert_eq!(money(&g, "ny.it203.l46"), Money::from_dollars(2_854));
    assert_eq!(money(&g, "ny.it203.l50"), Money::from_dollars(2_854));
    assert_eq!(money(&g, "ny.it203.l55"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l58"), Money::from_dollars(2_854));

    // Verify Page 4 Payments, Withholding, Overpayment & Refund
    assert_eq!(money(&g, "ny.it203.l59"), Money::from_dollars(2_854));
    assert_eq!(money(&g, "ny.it203.l62"), Money::from_dollars(3_000));
    assert_eq!(money(&g, "ny.it203.l66"), Money::from_dollars(3_000));
    assert_eq!(money(&g, "ny.it203.l67"), Money::from_dollars(146));
    assert_eq!(money(&g, "ny.it203.l68"), Money::from_dollars(146));
    assert_eq!(money(&g, "ny.it203.l68b"), Money::from_dollars(146));
    assert_eq!(money(&g, "ny.it203.l69"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l70"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it203.refund_or_owed"),
        Money::from_dollars(146)
    );
}

// =================================================================================================
// Scenario NY6-2: MFJ Part-Year Residents, Split Income, Schedule B Quarters, Refund $230
// =================================================================================================
#[test]
fn test_scenario_ny6_2_mfj_part_year_resident_split_income() {
    let mut g = init_it203_graph(FilingStatus::Mfj, "part_year_resident");

    // Federal income facts
    g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(100_000)));
    g.set_value("us.f1040.l2b", Value::Money(Money::from_dollars(2_000)));

    // NYS resident period income (July 1 - December 31)
    g.set_value(
        "ny.wages.resident_period",
        Value::Money(Money::from_dollars(50_000)),
    );
    g.set_value("ny.it203.l2.nys", Value::Money(Money::from_dollars(1_000)));

    // Part-year residency move dates and months
    g.set_value("ny.part_year.move_date", Value::Text("07012025".into()));
    g.set_value("ny.part_year.last_day_status", Value::Text("1".into()));
    g.set_value("ny.it203.item_g_months_ny_tp", Value::Integer(6));
    g.set_value("ny.it203.item_g_months_nonny_tp", Value::Integer(6));
    g.set_value("ny.it203.item_g_months_ny_sp", Value::Integer(6));
    g.set_value("ny.it203.item_g_months_nonny_sp", Value::Integer(6));

    // Living quarters in NYS (Item H and Form IT-203-B Schedule B)
    g.set_value("ny.living_quarters_in_nys", Value::Bool(true));
    g.set_value("ny.it203.item_h", Value::Bool(true));
    g.set_value("ny.it203.item_h_days", Value::Integer(0));
    g.set_value("ny.it203b.sch_b.quarters_maintained", Value::Bool(true));
    g.set_value("ny.it203b.sch_b.full_year", Value::Bool(false));
    g.set_value("ny.it203b.sch_b.days_in_nys", Value::Integer(184));

    // 1 Dependent child
    g.set_value("us.dependents.count", Value::Integer(1));

    // W-2 NY withholding
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(50_000)));
    g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(2_400)));

    // Verify Page 1 Items
    assert!(boolean(&g, "ny.it203.item_a.mfj"));
    assert!(!boolean(&g, "ny.it203.item_b.yes"));
    assert!(!boolean(&g, "ny.it203.item_c.yes"));
    assert!(boolean(&g, "ny.it203.item_h_1.yes"));
    assert_eq!(integer(&g, "ny.it203.item_i_count"), 1);
    assert_eq!(text(&g, "ny.it203.l0.itemg_date"), "07012025");
    assert!(boolean(&g, "ny.it203.item_g_status_tp_1"));

    // Verify Page 2 Dual-Column Lines
    assert_eq!(money(&g, "ny.it203.l1.fed"), Money::from_dollars(100_000));
    assert_eq!(money(&g, "ny.it203.l1.nys"), Money::from_dollars(50_000));
    assert_eq!(money(&g, "ny.it203.l2.fed"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it203.l2.nys"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it203.l17.fed"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it203.l17.nys"), Money::from_dollars(51_000));
    assert_eq!(money(&g, "ny.it203.l19.fed"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it203.l19.nys"), Money::from_dollars(51_000));
    assert_eq!(money(&g, "ny.it203.l23.fed"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it203.l23.nys"), Money::from_dollars(51_000));
    assert_eq!(money(&g, "ny.it203.l31.fed"), Money::from_dollars(102_000));
    assert_eq!(money(&g, "ny.it203.l31.nys"), Money::from_dollars(51_000));
    assert_eq!(money(&g, "ny.it203.l32"), Money::from_dollars(102_000));

    // Verify Page 3 Tax Calculation
    assert_eq!(money(&g, "ny.it203.l33"), Money::from_dollars(16_050));
    assert!(boolean(&g, "ny.it203.l33.standard"));
    assert_eq!(money(&g, "ny.it203.l34"), Money::from_dollars(85_950));
    assert_eq!(money(&g, "ny.it203.l35"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it203.l36"), Money::from_dollars(84_950));
    assert_eq!(money(&g, "ny.it203.l37"), Money::from_dollars(84_950));
    assert_eq!(money(&g, "ny.it203.l38"), Money::from_dollars(4_340));
    assert_eq!(money(&g, "ny.it203.l39"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l40"), Money::from_dollars(4_340));
    assert_eq!(money(&g, "ny.it203.l44"), Money::from_dollars(4_340));
    assert_eq!(rate(&g, "ny.it203.l45"), Rate::decimal("0.5000").unwrap());
    assert_eq!(money(&g, "ny.it203.l46"), Money::from_dollars(2_170));
    assert_eq!(money(&g, "ny.it203.l50"), Money::from_dollars(2_170));
    assert_eq!(money(&g, "ny.it203.l58"), Money::from_dollars(2_170));

    // Verify Page 4 Payments and Refund
    assert_eq!(money(&g, "ny.it203.l59"), Money::from_dollars(2_170));
    assert_eq!(money(&g, "ny.it203.l62"), Money::from_dollars(2_400));
    assert_eq!(money(&g, "ny.it203.l66"), Money::from_dollars(2_400));
    assert_eq!(money(&g, "ny.it203.l67"), Money::from_dollars(230));
    assert_eq!(money(&g, "ny.it203.l68"), Money::from_dollars(230));
    assert_eq!(money(&g, "ny.it203.l68b"), Money::from_dollars(230));
    assert_eq!(money(&g, "ny.it203.l70"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it203.refund_or_owed"),
        Money::from_dollars(230)
    );
}

// =================================================================================================
// Scenario NY6-3: High-Income Nonresident, Worksheet 7 Recapture, Refund $916
// =================================================================================================
#[test]
fn test_scenario_ny6_3_single_high_income_worksheet_7_recapture() {
    let mut g = init_it203_graph(FilingStatus::Single, "nonresident");

    // Federal income facts
    g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(130_000)));
    g.set_value("us.f1040.l7", Value::Money(Money::from_dollars(10_000)));

    // Form IT-203-B Schedule A: Job 1 wage allocation (115/230 = 50.00%)
    g.set_value("ny.it203b.sch_a.1.l1a", Value::Integer(365));
    g.set_value("ny.it203b.sch_a.1.l1b", Value::Integer(104));
    g.set_value("ny.it203b.sch_a.1.l1c", Value::Integer(11));
    g.set_value("ny.it203b.sch_a.1.l1d", Value::Integer(5));
    g.set_value("ny.it203b.sch_a.1.l1e", Value::Integer(15));
    g.set_value("ny.it203b.sch_a.1.l1f", Value::Integer(0));
    g.set_value("ny.it203b.sch_a.1.l1i", Value::Integer(115));
    g.set_value("ny.it203b.sch_a.1.l1j", Value::Integer(0));
    g.set_value(
        "ny.it203b.sch_a.1.l1o",
        Value::Money(Money::from_dollars(130_000)),
    );

    // W-2 NY withholding
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(130_000)));
    g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(4_500)));

    // Schedule A allocations
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1g"), 135);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1h"), 230);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1k"), 115);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1l"), 115);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1m"), 230);
    assert_eq!(
        rate(&g, "ny.it203b.sch_a.1.l1n"),
        Rate::decimal("0.5000").unwrap()
    );
    assert_eq!(
        money(&g, "ny.it203b.sch_a.1.l1p"),
        Money::from_dollars(65_000)
    );

    // Page 2 Dual-Column Lines
    assert_eq!(money(&g, "ny.it203.l1.fed"), Money::from_dollars(130_000));
    assert_eq!(money(&g, "ny.it203.l1.nys"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it203.l7.fed"), Money::from_dollars(10_000));
    assert_eq!(money(&g, "ny.it203.l7.nys"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l17.fed"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it203.l17.nys"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it203.l19.fed"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it203.l19.nys"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it203.l31.fed"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it203.l31.nys"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it203.l32"), Money::from_dollars(140_000));

    // Page 3 Tax Calculation (Worksheet 7 recapture triggers because NYAGI $140,000 > $107,650)
    assert_eq!(money(&g, "ny.it203.l33"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it203.l34"), Money::from_dollars(132_000));
    assert_eq!(money(&g, "ny.it203.l35"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l36"), Money::from_dollars(132_000));
    assert_eq!(money(&g, "ny.it203.l37"), Money::from_dollars(132_000));
    assert_eq!(money(&g, "ny.it203.l38"), Money::from_dollars(7_720));
    assert_eq!(money(&g, "ny.it203.l39"), Money::ZERO);
    assert_eq!(money(&g, "ny.it203.l40"), Money::from_dollars(7_720));
    assert_eq!(money(&g, "ny.it203.l44"), Money::from_dollars(7_720));
    assert_eq!(rate(&g, "ny.it203.l45"), Rate::decimal("0.4643").unwrap());
    assert_eq!(money(&g, "ny.it203.l46"), Money::from_dollars(3_584));
    assert_eq!(money(&g, "ny.it203.l50"), Money::from_dollars(3_584));
    assert_eq!(money(&g, "ny.it203.l58"), Money::from_dollars(3_584));

    // Page 4 Payments and Refund
    assert_eq!(money(&g, "ny.it203.l59"), Money::from_dollars(3_584));
    assert_eq!(money(&g, "ny.it203.l62"), Money::from_dollars(4_500));
    assert_eq!(money(&g, "ny.it203.l66"), Money::from_dollars(4_500));
    assert_eq!(money(&g, "ny.it203.l67"), Money::from_dollars(916));
    assert_eq!(money(&g, "ny.it203.l68"), Money::from_dollars(916));
    assert_eq!(money(&g, "ny.it203.l68b"), Money::from_dollars(916));
    assert_eq!(money(&g, "ny.it203.l70"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it203.refund_or_owed"),
        Money::from_dollars(916)
    );
}

// =================================================================================================
// Scenario NY6-4: Single Nonresident Working in Yonkers, Form Y-203 Tax, Tax Table, Refund $103
// =================================================================================================
#[test]
fn test_scenario_ny6_4_single_nonresident_yonkers_worker() {
    let mut g = init_it203_graph(FilingStatus::Single, "nonresident");

    // Federal income facts
    g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(60_000)));

    // Form IT-203-B Schedule A: Job 1 wage allocation (100% NY / Yonkers)
    g.set_value("ny.it203b.sch_a.1.l1a", Value::Integer(365));
    g.set_value("ny.it203b.sch_a.1.l1b", Value::Integer(104));
    g.set_value("ny.it203b.sch_a.1.l1c", Value::Integer(11));
    g.set_value("ny.it203b.sch_a.1.l1d", Value::Integer(5));
    g.set_value("ny.it203b.sch_a.1.l1e", Value::Integer(10));
    g.set_value("ny.it203b.sch_a.1.l1f", Value::Integer(0));
    g.set_value("ny.it203b.sch_a.1.l1i", Value::Integer(0));
    g.set_value("ny.it203b.sch_a.1.l1j", Value::Integer(0));
    g.set_value(
        "ny.it203b.sch_a.1.l1o",
        Value::Money(Money::from_dollars(60_000)),
    );

    // Item D2: Worked in Yonkers
    g.set_value("ny.yonkers.worked_in_yonkers", Value::Bool(true));
    g.set_value("ny.yonkers.maintained_quarters", Value::Bool(false));
    g.set_value(
        "ny.yonkers_nonresident_earnings_tax",
        Value::Money(Money::from_dollars(300)),
    );

    // W-2 NY & Yonkers withholding
    g.set_value("us.w2.0.box15", Value::Text("NY".into()));
    g.set_value("us.w2.0.box16", Value::Money(Money::from_dollars(60_000)));
    g.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(2_800)));
    g.set_value("us.w2.0.box19", Value::Money(Money::from_dollars(300)));
    g.set_value("us.w2.0.box20", Value::Text("YONKERS".into()));

    // Schedule A allocations
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1h"), 235);
    assert_eq!(integer(&g, "ny.it203b.sch_a.1.l1l"), 235);
    assert_eq!(
        rate(&g, "ny.it203b.sch_a.1.l1n"),
        Rate::decimal("1.0000").unwrap()
    );
    assert_eq!(
        money(&g, "ny.it203b.sch_a.1.l1p"),
        Money::from_dollars(60_000)
    );

    // Page 1 Item D2
    assert!(!boolean(&g, "ny.it203.item_d2_1.yes"));
    assert!(boolean(&g, "ny.it203.item_d2_4.yes"));

    // Page 2 Dual-Column Lines
    assert_eq!(money(&g, "ny.it203.l1.fed"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l1.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l17.fed"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l17.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l19.fed"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l19.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l31.fed"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l31.nys"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it203.l32"), Money::from_dollars(60_000));

    // Page 3 Tax Calculation (Tax Table lookup for Single $52,000 taxable income -> $2,697)
    assert_eq!(money(&g, "ny.it203.l33"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it203.l34"), Money::from_dollars(52_000));
    assert_eq!(money(&g, "ny.it203.l36"), Money::from_dollars(52_000));
    assert_eq!(money(&g, "ny.it203.l37"), Money::from_dollars(52_000));
    assert_eq!(money(&g, "ny.it203.l38"), Money::from_dollars(2_697));
    assert_eq!(money(&g, "ny.it203.l40"), Money::from_dollars(2_697));
    assert_eq!(money(&g, "ny.it203.l44"), Money::from_dollars(2_697));
    assert_eq!(rate(&g, "ny.it203.l45"), Rate::decimal("1.0000").unwrap());
    assert_eq!(money(&g, "ny.it203.l46"), Money::from_dollars(2_697));
    assert_eq!(money(&g, "ny.it203.l50"), Money::from_dollars(2_697));

    // Local Taxes: Line 53 Yonkers tax transferred
    assert_eq!(money(&g, "ny.it203.l53"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it203.l55"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it203.l58"), Money::from_dollars(2_997));

    // Page 4 Payments, Withholding, Refund
    assert_eq!(money(&g, "ny.it203.l59"), Money::from_dollars(2_997));
    assert_eq!(money(&g, "ny.it203.l62"), Money::from_dollars(2_800));
    assert_eq!(money(&g, "ny.it203.l64"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it203.l66"), Money::from_dollars(3_100));
    assert_eq!(money(&g, "ny.it203.l67"), Money::from_dollars(103));
    assert_eq!(money(&g, "ny.it203.l68"), Money::from_dollars(103));
    assert_eq!(money(&g, "ny.it203.l68b"), Money::from_dollars(103));
    assert_eq!(money(&g, "ny.it203.l70"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it203.refund_or_owed"),
        Money::from_dollars(103)
    );
}

// =================================================================================================
// Edge Cases: Income Percentage > 100%, and Zero / Negative Income Rules
// =================================================================================================
#[test]
fn test_edge_case_income_percentage_over_100_percent() {
    let mut g = init_it203_graph(FilingStatus::Single, "nonresident");

    // Fed wages $50,000
    g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(50_000)));
    // NYS wages $50,000 (100% NY source)
    g.set_value(
        "ny.it203.l1.nys_override",
        Value::Money(Money::from_dollars(50_000)),
    );

    // NYS addition on line 20: non-NY municipal bond interest $12,500
    // (e.g. from a business conducted partly in NYS, increasing NYS AGI beyond Fed AGI)
    g.set_value(
        "ny.it203.l20.nys",
        Value::Money(Money::from_dollars(12_500)),
    );

    // Line 31 Fed = $50,000; Line 31 NYS = $50,000 + $12,500 = $62,500
    assert_eq!(money(&g, "ny.it203.l31.fed"), Money::from_dollars(50_000));
    assert_eq!(money(&g, "ny.it203.l31.nys"), Money::from_dollars(62_500));

    // Income percentage Line 45 = 62,500 / 50,000 = 1.2500 (125.00%)
    assert_eq!(rate(&g, "ny.it203.l45"), Rate::decimal("1.2500").unwrap());

    // Tax on Line 37 ($50,000 - $8,000 = $42,000):
    let base_tax = money(&g, "ny.it203.l44");
    assert!(base_tax > Money::ZERO);

    // Allocated tax on Line 46 = Line 44 * 1.2500
    let expected_allocated = base_tax
        .mul_rate(Rate::decimal("1.2500").unwrap())
        .round_dollars();
    assert_eq!(money(&g, "ny.it203.l46"), expected_allocated);
}

#[test]
fn test_edge_case_zero_or_negative_nys_or_fed_income() {
    let mut g = init_it203_graph(FilingStatus::Single, "nonresident");

    // Fed wages $50,000, but NYS wages $0
    g.set_value("us.f1040.l1z", Value::Money(Money::from_dollars(50_000)));
    g.set_value("ny.it203.l1.nys_override", Value::Money(Money::ZERO));

    // Line 31 NYS is $0 -> Line 45 income percentage must be 0.0000
    assert_eq!(money(&g, "ny.it203.l31.nys"), Money::ZERO);
    assert_eq!(rate(&g, "ny.it203.l45"), Rate::ZERO);
    assert_eq!(money(&g, "ny.it203.l46"), Money::ZERO);
}

// =================================================================================================
// FieldMap Validation Tests (Form IT-203, IT-203-B, IT-203-ATT)
// =================================================================================================
#[test]
fn test_it203_it203b_it203att_field_maps_valid() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    // 1. Form IT-203 Field Map
    let it203_path = repo_root.join("forms/2025/it203.fields.toml");
    let it203_str = std::fs::read_to_string(&it203_path).expect("read it203.fields.toml");
    let it203_map = FieldMap::parse(&it203_str).expect("parsed it203.fields.toml");
    assert_eq!(it203_map.form, "it203");
    assert_eq!(it203_map.source, "nys.blank.it203.2025");
    assert_eq!(it203_map.year, 2025);
    assert_eq!(it203_map.jurisdiction, "ny");
    assert_eq!(it203_map.fields.len(), 246);

    let it203_ids: HashSet<_> = it203_map.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(it203_ids.contains("id.taxpayer.name.first"));
    assert!(it203_ids.contains("id.taxpayer.ssn"));
    assert!(it203_ids.contains("ny.it203.l0.itema.single"));
    assert!(it203_ids.contains("ny.it203.l1.fed"));
    assert!(it203_ids.contains("ny.it203.l1.nys"));
    assert!(it203_ids.contains("ny.it203.l32"));
    assert!(it203_ids.contains("ny.it203.l44"));
    assert!(it203_ids.contains("ny.it203.l45"));
    assert!(it203_ids.contains("ny.it203.l46"));
    assert!(it203_ids.contains("ny.it203.l58"));
    assert!(it203_ids.contains("ny.it203.l62"));
    assert!(it203_ids.contains("ny.it203.l68"));

    // 2. Form IT-203-B Field Map
    let it203b_path = repo_root.join("forms/2025/it203b.fields.toml");
    let it203b_str = std::fs::read_to_string(&it203b_path).expect("read it203b.fields.toml");
    let it203b_map = FieldMap::parse(&it203b_str).expect("parsed it203b.fields.toml");
    assert_eq!(it203b_map.form, "it203b");
    assert_eq!(it203b_map.source, "nys.blank.it203b.2025");
    assert_eq!(it203b_map.year, 2025);
    assert_eq!(it203b_map.jurisdiction, "ny");
    assert_eq!(it203b_map.fields.len(), 116);

    let it203b_ids: HashSet<_> = it203b_map.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(it203b_ids.contains("id.taxpayer.name"));
    assert!(it203b_ids.contains("id.taxpayer.ssn"));
    assert!(it203b_ids.contains("ny.it203b.sch_a.1.l1a"));
    assert!(it203b_ids.contains("ny.it203b.sch_a.1.l1h"));
    assert!(it203b_ids.contains("ny.it203b.sch_a.1.l1n"));
    assert!(it203b_ids.contains("ny.it203b.sch_a.1.l1p"));
    assert!(it203b_ids.contains("ny.it203b.sch_b.l0.quarters_maintained"));
    assert!(it203b_ids.contains("ny.it203b.sch_c.l1.yes"));

    // 3. Form IT-203-ATT Field Map
    let it203att_path = repo_root.join("forms/2025/it203att.fields.toml");
    let it203att_str = std::fs::read_to_string(&it203att_path).expect("read it203att.fields.toml");
    let it203att_map = FieldMap::parse(&it203att_str).expect("parsed it203att.fields.toml");
    assert_eq!(it203att_map.form, "it203att");
    assert_eq!(it203att_map.source, "nys.blank.it203att.2025");
    assert_eq!(it203att_map.year, 2025);
    assert_eq!(it203att_map.jurisdiction, "ny");
    assert_eq!(it203att_map.fields.len(), 121);

    let it203att_ids: HashSet<_> = it203att_map.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(it203att_ids.contains("id.taxpayer.name"));
    assert!(it203att_ids.contains("id.taxpayer.ssn"));
    assert!(it203att_ids.contains("ny.it203att.l1"));
    assert!(it203att_ids.contains("ny.it203att.l8"));
    assert!(it203att_ids.contains("ny.it203att.l13"));
    assert!(it203att_ids.contains("ny.it203att.l17"));
    assert!(it203att_ids.contains("ny.it203att.l20"));
    assert!(it203att_ids.contains("ny.it203att.l33"));
}

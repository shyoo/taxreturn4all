//! Comprehensive scenario and integration tests for New York State TY2025 refundable credits (NY-3 increment).
//!
//! Specification: `research/specs/2025/ny/ny-credits.md`
//! Scenarios: `research/NY3-CREDITS-SCENARIOS-2025.md` (`NC1`–`NC5`)

use t4a_graph::{Graph, Severity, Value};
use t4a_money::{Money, Rate};
use t4a_ny_2025::NewYork2025;
use t4a_state::StateModule;

fn dollars(amount: i64) -> Value {
    Value::Money(Money::from_dollars(amount))
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn rate(g: &Graph, id: &str) -> Option<Rate> {
    g.get_value(id).as_rate()
}

fn init_ny_graph() -> Graph {
    let mut g = Graph::new();
    NewYork2025
        .register_rules(&mut g)
        .expect("registered NY rules");
    // Standard default inputs for full-year NY resident return outside NYC and Yonkers
    g.set_value("ny.residency", Value::Enum("full_year_resident".into()));
    g.set_value("ny.foreign_financial_account", Value::Bool(false));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(false));
    g.set_value(
        "us.taxpayer.can_be_claimed_as_dependent",
        Value::Bool(false),
    );
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));
    g
}

// =============================================================================================
// Scenario NC1: Head of Household with 1 Young Child Claiming Form IT-215 (NYS EIC) with Exact
// Household Credit Reduction and Form IT-213 (Empire State Child Credit)
// =============================================================================================
#[test]
fn test_scenario_nc1_hoh_young_child_eic_child_credit() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("hoh".into()));
    g.set_value("ny.filing_status", Value::Enum("hoh".into()));

    // Income & Federal return lines
    g.set_value("us.f1040.l1z", dollars(24_000));
    g.set_value("us.f1040.l11b", dollars(24_000));
    g.set_value("us.f1040.l27a", dollars(4_220));

    // W-2
    g.set_value("us.w2.0.box1", dollars(24_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(24_000));
    g.set_value("us.w2.0.box17", dollars(600));

    // Dependent & Credits inputs
    g.set_value("ny.dependents.count", Value::Integer(1));
    g.set_value("ny.it201.item_h.count", Value::Integer(1));
    g.set_value("ny.it213.claim_credit", Value::Bool(true));
    g.set_value("ny.it213.child.0.age_dec31", Value::Integer(3));

    g.set_value("ny.it215.claim_credit", Value::Bool(true));
    g.set_value("ny.it215.claimed_federal_eic", Value::Bool(true));

    g.recompute_all();

    // Verify Form IT-201 parent lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l32"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(11_200));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(12_800));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(11_800));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(11_800));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(473));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(60));
    assert_eq!(money(&g, "ny.it201.l43"), Money::from_dollars(60));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(413));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(413));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(413));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(413));

    // Verify Form IT-213 schedule lines
    assert_eq!(g.get_value("ny.it213.l1").as_integer(), Some(1));
    assert_eq!(money(&g, "ny.it213.l2"), Money::from_dollars(1_000));
    assert_eq!(g.get_value("ny.it213.l3").as_integer(), Some(0));
    assert_eq!(money(&g, "ny.it213.l4"), Money::ZERO);
    assert_eq!(money(&g, "ny.it213.l5"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it213.l6"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it213.l7"), Money::ZERO);
    assert_eq!(money(&g, "ny.it213.l8"), Money::ZERO);
    assert_eq!(money(&g, "ny.it213.l9"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it201.l63"), Money::from_dollars(1_000));

    // Verify Form IT-215 schedule lines
    assert_eq!(money(&g, "ny.it215.l6"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it215.l9"), Money::from_dollars(24_000));
    assert_eq!(money(&g, "ny.it215.l10"), Money::from_dollars(4_220));
    assert_eq!(money(&g, "ny.it215.l12"), Money::from_dollars(1_266));
    assert_eq!(money(&g, "ny.it215.wsb.l1"), Money::from_dollars(473));
    assert_eq!(money(&g, "ny.it215.wsb.l5"), Money::from_dollars(473));
    assert_eq!(money(&g, "ny.it215.l13"), Money::from_dollars(473));
    assert_eq!(money(&g, "ny.it215.l14"), Money::from_dollars(60));
    assert_eq!(money(&g, "ny.it215.l15"), Money::from_dollars(60));
    assert_eq!(money(&g, "ny.it215.l16"), Money::from_dollars(1_206));
    assert_eq!(money(&g, "ny.it201.l65"), Money::from_dollars(1_206));

    // Verify Payments and Overpayment / Refund
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(600));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(2_806));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(2_393));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(2_393));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    // Diagnostics check
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

// =============================================================================================
// Scenario NC2: MFJ Parents Claiming Form IT-216 (Child and Dependent Care Credit) and Form IT-213
// (Empire State Child Credit)
// =============================================================================================
#[test]
fn test_scenario_nc2_mfj_child_care_and_child_credit() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));

    // Income & Federal return lines
    g.set_value("us.f1040.l1z", dollars(58_000));
    g.set_value("us.f1040.l11b", dollars(58_000));

    // W-2s
    g.set_value("us.w2.0.box1", dollars(32_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(32_000));
    g.set_value("us.w2.0.box17", dollars(1_100));

    g.set_value("us.w2.1.box1", dollars(26_000));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(26_000));
    g.set_value("us.w2.1.box17", dollars(900));

    g.set_value("us.taxpayer.earned_income", dollars(32_000));
    g.set_value("us.spouse.earned_income", dollars(26_000));

    // Dependents
    g.set_value("ny.dependents.count", Value::Integer(2));
    g.set_value("ny.it201.item_h.count", Value::Integer(2));

    // IT-213 inputs: Emma age 2, Noah age 6
    g.set_value("ny.it213.claim_credit", Value::Bool(true));
    g.set_value("ny.it213.child.0.age_dec31", Value::Integer(2));
    g.set_value("ny.it213.child.1.age_dec31", Value::Integer(6));

    // IT-216 inputs: Child care expenses $3,600 and $2,800
    g.set_value("ny.it216.claim_credit", Value::Bool(true));
    g.set_value("ny.it216.person.0.expenses_paid", dollars(3_600));
    g.set_value("ny.it216.person.0.under_4_dec31", Value::Bool(true));
    g.set_value("ny.it216.person.1.expenses_paid", dollars(2_800));
    g.set_value("ny.it216.person.1.under_4_dec31", Value::Bool(false));

    g.recompute_all();

    // Verify Form IT-201 parent lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(58_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(58_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(58_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(58_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(41_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(39_950));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(39_950));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(1_866));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(1_866));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(1_866));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(1_866));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(1_866));

    // Verify Form IT-213 schedule lines
    assert_eq!(g.get_value("ny.it213.l1").as_integer(), Some(1));
    assert_eq!(money(&g, "ny.it213.l2"), Money::from_dollars(1_000));
    assert_eq!(g.get_value("ny.it213.l3").as_integer(), Some(1));
    assert_eq!(money(&g, "ny.it213.l4"), Money::from_dollars(330));
    assert_eq!(money(&g, "ny.it213.l5"), Money::from_dollars(1_330));
    assert_eq!(money(&g, "ny.it213.l6"), Money::from_dollars(58_000));
    assert_eq!(money(&g, "ny.it213.l7"), Money::ZERO);
    assert_eq!(money(&g, "ny.it213.l8"), Money::ZERO);
    assert_eq!(money(&g, "ny.it213.l9"), Money::from_dollars(1_330));
    assert_eq!(money(&g, "ny.it201.l63"), Money::from_dollars(1_330));

    // Verify Form IT-216 schedule lines
    assert_eq!(g.get_value("ny.it216.l3").as_integer(), Some(2));
    assert_eq!(money(&g, "ny.it216.l3a"), Money::from_dollars(6_400));
    assert_eq!(money(&g, "ny.it216.l5"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it216.l6"), Money::from_dollars(32_000));
    assert_eq!(money(&g, "ny.it216.l7"), Money::from_dollars(26_000));
    assert_eq!(money(&g, "ny.it216.l8"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it216.l9"), Money::from_dollars(58_000));
    assert_eq!(
        rate(&g, "ny.it216.l10"),
        Some(Rate::decimal("0.20").unwrap())
    );
    assert_eq!(money(&g, "ny.it216.l11"), Money::from_dollars(1_200));
    assert_eq!(money(&g, "ny.it216.l12"), Money::from_dollars(1_200));
    assert_eq!(
        rate(&g, "ny.it216.l13"),
        Some(Rate::decimal("0.737").unwrap())
    );
    assert_eq!(money(&g, "ny.it216.l14"), Money::from_dollars(884));
    assert_eq!(money(&g, "ny.it201.l64"), Money::from_dollars(884));

    // Verify Payments and Overpayment / Refund
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(4_214));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(2_348));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(2_348));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    // Diagnostics check
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

// =============================================================================================
// Scenario NC3: Full-Year NYC Resident Claiming Form IT-215 NYS EIC (Line 65) and NYC EIC
// (Line 70, Worksheet C)
// =============================================================================================
#[test]
fn test_scenario_nc3_nyc_resident_nys_and_nyc_eic() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("hoh".into()));
    g.set_value("ny.filing_status", Value::Enum("hoh".into()));
    g.set_value("ny.county", Value::Text("Bronx".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(true));
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(12));

    // Income & Federal return lines
    g.set_value("us.f1040.l1z", dollars(21_000));
    g.set_value("us.f1040.l11b", dollars(21_000));
    g.set_value("us.f1040.l27a", dollars(4_328));

    // W-2
    g.set_value("us.w2.0.box1", dollars(21_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(21_000));
    g.set_value("us.w2.0.box17", dollars(500));
    g.set_value("us.w2.0.box19", dollars(400));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    // Dependent
    g.set_value("ny.dependents.count", Value::Integer(1));
    g.set_value("ny.it201.item_h.count", Value::Integer(1));

    // IT-213 inputs: Marcus age 8
    g.set_value("ny.it213.claim_credit", Value::Bool(true));
    g.set_value("ny.it213.child.0.age_dec31", Value::Integer(8));

    // IT-215 inputs
    g.set_value("ny.it215.claim_credit", Value::Bool(true));
    g.set_value("ny.it215.claimed_federal_eic", Value::Bool(true));

    g.recompute_all();

    // Specific assertions required by prompt for NC3 (including NY-2 + NY-3 integration):
    assert_eq!(money(&g, "ny.it213.l9"), Money::from_dollars(330));
    assert_eq!(money(&g, "ny.it215.l16"), Money::from_dollars(1_228));
    assert_eq!(money(&g, "ny.it215.l27"), Money::from_dollars(779));
    assert_eq!(money(&g, "ny.it201.l63"), Money::from_dollars(330));
    assert_eq!(money(&g, "ny.it201.l65"), Money::from_dollars(1_228));
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(63));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(15));
    assert_eq!(money(&g, "ny.it201.l70"), Money::from_dollars(779));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(353));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(70));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(283));
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(8_800));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(272));
    assert_eq!(money(&g, "ny.it201.l48"), Money::from_dollars(20));
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(252));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(252));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(252));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(535));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(535));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(500));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(400));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_315));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(2_780));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(2_780));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    // Diagnostics check
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );

    // Detailed IT-215 / Worksheet C calculations
    assert_eq!(money(&g, "ny.it215.l10"), Money::from_dollars(4_328));
    assert_eq!(money(&g, "ny.it215.l12"), Money::from_dollars(1_298));
    assert_eq!(money(&g, "ny.it215.l13"), Money::from_dollars(353));
    assert_eq!(money(&g, "ny.it215.l14"), Money::from_dollars(70));
    assert_eq!(money(&g, "ny.it215.l15"), Money::from_dollars(70));

    // NYC Rate Worksheet
    assert_eq!(
        money(&g, "ny.it215.nyc_rate_ws.l1"),
        Money::from_dollars(21_000)
    );
    assert_eq!(
        money(&g, "ny.it215.nyc_rate_ws.l2"),
        Money::from_dollars(19_999)
    );
    assert_eq!(
        money(&g, "ny.it215.nyc_rate_ws.l3"),
        Money::from_dollars(1_001)
    );
    assert_eq!(
        rate(&g, "ny.it215.nyc_rate_ws.l4"),
        Some(Rate::decimal("0.0200").unwrap())
    );
    assert_eq!(
        rate(&g, "ny.it215.nyc_rate_ws.l5"),
        Some(Rate::decimal("0.20").unwrap())
    );
    assert_eq!(
        rate(&g, "ny.it215.nyc_rate_ws.l6"),
        Some(Rate::decimal("0.1800").unwrap())
    );

    // Worksheet C
    assert_eq!(money(&g, "ny.it215.wsc.l1"), Money::from_dollars(4_328));
    assert_eq!(
        rate(&g, "ny.it215.wsc.l2"),
        Some(Rate::decimal("0.1800").unwrap())
    );
    assert_eq!(money(&g, "ny.it215.wsc.l3"), Money::from_dollars(779));
}

// =============================================================================================
// Scenario NC4: Low-Income Senior Renter Claiming Form IT-214 (Real Property Tax Credit, Line 67)
// =============================================================================================
#[test]
fn test_scenario_nc4_low_income_senior_renter_real_property_tax_credit() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    // Income & W-2
    g.set_value("us.f1040.l1z", dollars(12_000));
    g.set_value("us.f1040.l11b", dollars(12_000));
    g.set_value("us.w2.0.box1", dollars(12_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(12_000));
    g.set_value("us.w2.0.box17", dollars(150));

    // Form IT-214 inputs: Arthur age 67, senior renter, $400/mo rent with no utilities included
    g.set_value("ny.it214.claim_credit", Value::Bool(true));
    g.set_value("ny.it214.residence_same_six_months", Value::Bool(true));
    g.set_value("ny.it214.senior_65_or_older", Value::Bool(true));
    g.set_value("ny.it214.occupancy_type", Value::Enum("renter".into()));
    g.set_value("ny.it214.total_rent_paid", dollars(4_800));
    g.set_value("ny.it214.months_rent_paid", Value::Integer(12));
    g.set_value(
        "ny.it214.rent_includes_utilities",
        Value::Enum("none".into()),
    );

    g.recompute_all();

    // Verify Form IT-201 parent lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(12_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(12_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(12_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(12_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(161));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(45));
    assert_eq!(money(&g, "ny.it201.l43"), Money::from_dollars(45));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(116));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(116));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(116));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(116));

    // Verify Form IT-214 schedule lines
    assert_eq!(money(&g, "ny.it214.l8"), Money::from_dollars(12_000));
    assert_eq!(
        rate(&g, "ny.it214.l9"),
        Some(Rate::decimal("0.060").unwrap())
    );
    assert_eq!(money(&g, "ny.it214.l10"), Money::from_dollars(720));
    assert_eq!(money(&g, "ny.it214.l11"), Money::from_dollars(4_800));
    assert_eq!(money(&g, "ny.it214.l12"), Money::from_dollars(4_800));
    assert_eq!(money(&g, "ny.it214.l13"), Money::from_dollars(400));
    assert_eq!(money(&g, "ny.it214.l14"), Money::from_dollars(1_200));
    assert_eq!(money(&g, "ny.it214.l18"), Money::from_dollars(1_200));
    assert_eq!(money(&g, "ny.it214.l19"), Money::from_dollars(720));
    assert_eq!(money(&g, "ny.it214.l20"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it201.l67"), Money::from_dollars(200));

    // Verify Payments and Overpayment / Refund
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(350));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(234));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(234));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    // Diagnostics check
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

// =============================================================================================
// Scenario NC5: Resident Family Paying Undergraduate College Tuition Claiming Form IT-272
// (College Tuition Credit, Line 68)
// =============================================================================================
#[test]
fn test_scenario_nc5_mfj_undergraduate_college_tuition_credit() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));

    // Income & W-2s
    g.set_value("us.f1040.l1z", dollars(85_000));
    g.set_value("us.f1040.l11b", dollars(85_000));

    g.set_value("us.w2.0.box1", dollars(50_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(50_000));
    g.set_value("us.w2.0.box17", dollars(2_400));

    g.set_value("us.w2.1.box1", dollars(35_000));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(35_000));
    g.set_value("us.w2.1.box17", dollars(1_400));

    // Dependent
    g.set_value("ny.dependents.count", Value::Integer(1));
    g.set_value("ny.it201.item_h.count", Value::Integer(1));

    // Form IT-272 inputs: Jessica undergraduate tuition $8,500 - $2,500 Excelsior = $6,000 net
    g.set_value("ny.it272.claim_credit", Value::Bool(true));
    g.set_value("ny.it272.student.0.is_undergraduate", Value::Bool(true));
    g.set_value("ny.it272.student.0.tuition_expenses_paid", dollars(8_500));
    g.set_value("ny.it272.student.0.scholarships_grants", dollars(2_500));

    g.recompute_all();

    // Verify Form IT-201 parent lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(68_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(67_950));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(67_950));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(3_405));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(3_405));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(3_405));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(3_405));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(3_405));

    // Verify Form IT-272 schedule lines
    assert_eq!(money(&g, "ny.it272.l3"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it272.l4"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it272.l5"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it272.l6"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it272.l7"), Money::from_dollars(240));
    assert_eq!(money(&g, "ny.it201.l68"), Money::from_dollars(240));

    // Verify Payments and Overpayment / Refund
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(3_800));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(4_040));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(635));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(635));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    // Diagnostics check
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

// =============================================================================================
// Boundary & Diagnostic Tests for all 5 credit forms
// =============================================================================================

#[test]
fn test_it213_phaseout_and_direct_input() {
    // 1. Phaseout calculation above threshold (MFJ, threshold $110,000)
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));
    g.set_value("us.f1040.l11b", dollars(150_000));
    g.set_value("ny.it213.claim_credit", Value::Bool(true));
    g.set_value("ny.it213.child.0.age_dec31", Value::Integer(2)); // $1,000 tentative

    g.recompute_all();

    // FAGI $150,000 -> excess $40,000 -> phaseout $40,000 * 1.65% = $660
    // Credit: $1,000 - $660 = $340
    assert_eq!(money(&g, "ny.it213.l6"), Money::from_dollars(150_000));
    assert_eq!(money(&g, "ny.it213.l7"), Money::from_dollars(40_000));
    assert_eq!(money(&g, "ny.it213.l8"), Money::from_dollars(660));
    assert_eq!(money(&g, "ny.it213.l9"), Money::from_dollars(340));
    assert_eq!(money(&g, "ny.it201.l63"), Money::from_dollars(340));

    // 2. Direct input fallback when no IT-213 schedule inputs provided
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.empire_state_child_credit_it213", dollars(500));
    g2.recompute_all();
    assert_eq!(money(&g2, "ny.it201.l63"), Money::from_dollars(500));
}

#[test]
fn test_it216_expense_caps_and_direct_input() {
    // 1. One child with $5,000 expenses paid -> capped at $3,000
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.f1040.l1z", dollars(30_000));
    g.set_value("us.f1040.l11b", dollars(30_000));
    g.set_value("ny.it216.claim_credit", Value::Bool(true));
    g.set_value("ny.it216.l3", Value::Integer(1));
    g.set_value("ny.it216.l3a", dollars(5_000));
    g.recompute_all();

    assert_eq!(money(&g, "ny.it216.l5"), Money::from_dollars(3_000));
    assert_eq!(money(&g, "ny.it216.l8"), Money::from_dollars(3_000));

    // 2. Direct input fallback when no IT-216 schedule inputs provided
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.child_care_credit_it216", dollars(450));
    g2.recompute_all();
    assert_eq!(money(&g2, "ny.it201.l64"), Money::from_dollars(450));
}

#[test]
fn test_it215_scope_diagnostics_and_direct_input() {
    // 1. Noncustodial parent EIC on Line 66 emits Unsupported
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.it201.l66", dollars(500));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("Noncustodial parent NYS EIC")),
        "should emit Unsupported for Form IT-209 noncustodial EIC"
    );

    // 2. Investment income exceeded emits Error
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.it215.claim_credit", Value::Bool(true));
    g2.set_value("us.eic.investment_income", dollars(15_000));
    g2.recompute_all();
    assert!(
        g2.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message.contains("Investment income exceeds $11,950")),
        "should emit Error for investment income > $11,950"
    );
    assert_eq!(money(&g2, "ny.it215.l16"), Money::ZERO);

    // 3. Direct input fallback
    let mut g3 = init_ny_graph();
    g3.set_value("us.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.eic_it215", dollars(800));
    g3.recompute_all();
    assert_eq!(money(&g3, "ny.it201.l65"), Money::from_dollars(800));
}

#[test]
fn test_it214_table_b_and_disqualifications() {
    // 1. Under-65 renter claiming Table B credit
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.f1040.l11b", dollars(10_000));
    g.set_value("ny.it214.claim_credit", Value::Bool(true));
    g.set_value("ny.it214.residence_same_six_months", Value::Bool(true));
    g.set_value("ny.it214.senior_65_or_older", Value::Bool(false));
    g.set_value("ny.it214.occupancy_type", Value::Enum("renter".into()));
    g.set_value("ny.it214.total_rent_paid", dollars(3_600)); // $300/mo
    g.set_value("ny.it214.months_rent_paid", Value::Integer(12));

    g.recompute_all();

    // FAGI $10,000 -> Table 1 rate 0.055 -> Line 10 = $550
    // Rent $3,600 * 25% = $900 -> Line 18 = $900 > Line 19 ($550) -> credit allowed
    // Table B for FAGI $10,000 ($9,000 to $14,000) = $60
    assert_eq!(money(&g, "ny.it214.l20"), Money::from_dollars(60));
    assert_eq!(money(&g, "ny.it201.l67"), Money::from_dollars(60));

    // 2. Disqualification: Real property market value > $85,000 emits Error
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.it214.claim_credit", Value::Bool(true));
    g2.set_value("ny.it214.property_value_over_85k", Value::Bool(true));
    g2.recompute_all();
    assert!(
        g2.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message.contains("market value exceeds $85,000")),
        "should emit Error for property value > $85,000"
    );
    assert_eq!(money(&g2, "ny.it214.l20"), Money::ZERO);

    // 3. Disqualification: Monthly adjusted rent > $450 emits Error
    let mut g3 = init_ny_graph();
    g3.set_value("us.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.it214.claim_credit", Value::Bool(true));
    g3.set_value("ny.it214.total_rent_paid", dollars(6_000));
    g3.set_value("ny.it214.months_rent_paid", Value::Integer(12)); // $500/mo > $450
    g3.recompute_all();
    assert!(
        g3.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error && d.message.contains("rent exceeds $450")),
        "should emit Error for rent > $450"
    );

    // 4. Direct input fallback
    let mut g4 = init_ny_graph();
    g4.set_value("us.filing_status", Value::Enum("single".into()));
    g4.set_value("ny.filing_status", Value::Enum("single".into()));
    g4.set_value("ny.real_property_tax_credit_it214", dollars(150));
    g4.recompute_all();
    assert_eq!(money(&g4, "ny.it201.l67"), Money::from_dollars(150));
}

#[test]
fn test_it272_part2_and_itemized_deduction_unsupported() {
    // 1. Part 2: Low tuition < $5,000 ($3,000 paid) -> credit is lesser of $3,000 or $200 = $200
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.it272.claim_credit", Value::Bool(true));
    g.set_value("ny.it272.student.0.tuition_expenses_paid", dollars(3_000));
    g.set_value("ny.it272.student.0.scholarships_grants", dollars(0));
    g.recompute_all();

    assert_eq!(money(&g, "ny.it272.l3"), Money::from_dollars(3_000));
    assert_eq!(money(&g, "ny.it272.l5"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it201.l68"), Money::from_dollars(200));

    // 2. Very low tuition (< $200): $120 paid -> credit is $120
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.it272.claim_credit", Value::Bool(true));
    g2.set_value("ny.it272.student.0.tuition_expenses_paid", dollars(120));
    g2.set_value("ny.it272.student.0.scholarships_grants", dollars(0));
    g2.recompute_all();

    assert_eq!(money(&g2, "ny.it272.l3"), Money::from_dollars(120));
    assert_eq!(money(&g2, "ny.it272.l5"), Money::from_dollars(120));
    assert_eq!(money(&g2, "ny.it201.l68"), Money::from_dollars(120));

    // 3. Itemized deduction election emits Unsupported
    let mut g3 = init_ny_graph();
    g3.set_value("us.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.it272.claim_credit", Value::Bool(true));
    g3.set_value("ny.it272.elect_itemized_deduction", Value::Bool(true));
    g3.recompute_all();
    assert!(
        g3.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("Form IT-196 itemized deductions")),
        "should emit Unsupported for IT-272 itemized deduction election"
    );

    // 4. Direct input fallback
    let mut g4 = init_ny_graph();
    g4.set_value("us.filing_status", Value::Enum("single".into()));
    g4.set_value("ny.filing_status", Value::Enum("single".into()));
    g4.set_value("ny.college_tuition_credit_it272", dollars(300));
    g4.recompute_all();
    assert_eq!(money(&g4, "ny.it201.l68"), Money::from_dollars(300));
}

//! California Rental Real Estate Adjustments Integration Tests: Scenarios RE1-RE4 & Boundaries
//! Tests FTB 3885A, FTB 3801, Schedule CA Line 5 and Form 540 integration.
use t4a_ca_2025::California2025;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;
use t4a_state::StateModule;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn ca_graph() -> Graph {
    let mut g = Graph::new();
    t4a_fed_2025::register(&mut g, &mut InterviewRegistry::new()).unwrap();
    California2025.register_rules(&mut g).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ca.filing_status", Value::Enum("single".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("never_married".into()),
    );
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1980-06-15".parse().unwrap()),
    );
    g.set_value("us.taxpayer.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g.set_value("ca.residency", Value::Enum("full_year_resident".into()));
    g.set_value("ca.health_coverage.full_year", Value::Bool(true));
    g
}

#[test]
fn scenario_re1_california_rental_profit() {
    let mut g = ca_graph();
    g.set_value("us.w2.0.box1", Value::Money(d(75_000)));

    // Property A
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value(
        "us.rental.property.0.prior_unallowed_loss",
        Value::Money(Money::ZERO),
    );

    g.set_value("us.rental.property.0.l3", Value::Money(d(24_000)));
    g.set_value("us.rental.property.0.l5", Value::Money(d(200)));
    g.set_value("us.rental.property.0.l7", Value::Money(d(800)));
    g.set_value("us.rental.property.0.l9", Value::Money(d(1_200)));
    g.set_value("us.rental.property.0.l11", Value::Money(d(1_800)));
    g.set_value("us.rental.property.0.l12", Value::Money(d(6_000)));
    g.set_value("us.rental.property.0.l14", Value::Money(d(1_000)));
    g.set_value("us.rental.property.0.l16", Value::Money(d(2_500)));
    g.set_value(
        "us.rental.property.0.depreciation_override",
        Value::Money(d(4_500)),
    );

    // FTB 3885A lines
    assert_eq!(g.get_value("ca.ftb3885a.0.l6"), &Value::Money(d(4_500)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l7"), &Value::Money(d(4_500)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8a"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8b"), &Value::Money(d(0)));

    // FTB 3801 Side 2 Step 1
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_d"),
        &Value::Money(d(6_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_e"),
        &Value::Money(d(0))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_f"),
        &Value::Money(d(6_000))
    );

    // FTB 3801 Side 1
    assert_eq!(g.get_value("ca.ftb3801.l1a"), &Value::Money(d(6_000)));
    assert_eq!(g.get_value("ca.ftb3801.l1b"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.ftb3801.l1d"), &Value::Money(d(6_000)));
    assert_eq!(g.get_value("ca.ftb3801.l3"), &Value::Money(d(6_000)));

    // FTB 3801 Side 2 Step 4
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_c"),
        &Value::Money(d(6_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_d"),
        &Value::Money(d(6_000))
    );
    assert_eq!(g.get_value("ca.ftb3801.step4.0.col_e"), &Value::Money(d(0)));

    // Schedule CA Line 5 & Form 540
    assert_eq!(g.get_value("ca.schca.s1.l5.b"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.schca.s1.l5.c"), &Value::Money(d(0)));
    assert_eq!(
        g.get_value("ca.schca.part1_b.l5.col_b"),
        &Value::Money(d(0))
    );
    assert_eq!(
        g.get_value("ca.schca.part1_b.l5.col_c"),
        &Value::Money(d(0))
    );

    assert_eq!(g.get_value("ca.f540.l13"), &Value::Money(d(81_000)));
    assert_eq!(g.get_value("ca.f540.l14"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l16"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l17"), &Value::Money(d(81_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re2_california_rental_loss_with_exception() {
    let mut g = ca_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ca.filing_status", Value::Enum("mfj".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("married".into()),
    );
    g.set_value("us.spouse.dob", Value::Date("1982-04-10".parse().unwrap()));
    g.set_value("us.spouse.ssn_valid_for_employment", Value::Bool(true));
    g.set_value("us.w2.0.box1", Value::Money(d(60_000)));
    g.set_value("us.w2.1.box1", Value::Money(d(30_000)));

    // Property A
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value(
        "us.rental.property.0.prior_unallowed_loss",
        Value::Money(Money::ZERO),
    );

    g.set_value("us.rental.property.0.l3", Value::Money(d(18_000)));
    g.set_value("us.rental.property.0.l5", Value::Money(d(300)));
    g.set_value("us.rental.property.0.l7", Value::Money(d(1_200)));
    g.set_value("us.rental.property.0.l9", Value::Money(d(1_500)));
    g.set_value("us.rental.property.0.l12", Value::Money(d(12_000)));
    g.set_value("us.rental.property.0.l14", Value::Money(d(2_000)));
    g.set_value("us.rental.property.0.l16", Value::Money(d(5_000)));
    g.set_value(
        "us.rental.property.0.depreciation_override",
        Value::Money(d(10_000)),
    );

    // FTB 3885A
    assert_eq!(g.get_value("ca.ftb3885a.0.l6"), &Value::Money(d(10_000)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l7"), &Value::Money(d(10_000)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8a"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8b"), &Value::Money(d(0)));

    // FTB 3801 Side 2 Step 1
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_d"),
        &Value::Money(d(-14_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_e"),
        &Value::Money(d(0))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_f"),
        &Value::Money(d(-14_000))
    );

    // FTB 3801 Side 1
    assert_eq!(g.get_value("ca.ftb3801.l1b"), &Value::Money(d(14_000)));
    assert_eq!(g.get_value("ca.ftb3801.l1d"), &Value::Money(d(-14_000)));
    assert_eq!(g.get_value("ca.ftb3801.l3"), &Value::Money(d(-14_000)));
    assert_eq!(g.get_value("ca.ftb3801.l4"), &Value::Money(d(14_000)));
    assert_eq!(g.get_value("ca.ftb3801.l5"), &Value::Money(d(150_000)));
    assert_eq!(g.get_value("ca.ftb3801.l6"), &Value::Money(d(90_000)));
    assert_eq!(g.get_value("ca.ftb3801.l7"), &Value::Money(d(60_000)));
    assert_eq!(g.get_value("ca.ftb3801.l8"), &Value::Money(d(25_000)));
    assert_eq!(g.get_value("ca.ftb3801.l9"), &Value::Money(d(14_000)));
    assert_eq!(g.get_value("ca.ftb3801.l11"), &Value::Money(d(14_000)));

    // Allocations
    assert_eq!(
        g.get_value("ca.rental.property.0.allowed_loss"),
        &Value::Money(d(14_000))
    );
    assert_eq!(
        g.get_value("ca.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(0))
    );

    // FTB 3801 Side 2 Step 4
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_c"),
        &Value::Money(d(-14_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_d"),
        &Value::Money(d(-14_000))
    );
    assert_eq!(g.get_value("ca.ftb3801.step4.0.col_e"), &Value::Money(d(0)));

    // Schedule CA Line 5 & Form 540
    assert_eq!(g.get_value("ca.schca.s1.l5.b"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.schca.s1.l5.c"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l13"), &Value::Money(d(76_000)));
    assert_eq!(g.get_value("ca.f540.l14"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l16"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l17"), &Value::Money(d(76_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re3_california_magi_phaseout_and_carryforward() {
    let mut g = ca_graph();
    g.set_value("us.w2.0.box1", Value::Money(d(120_000)));

    // Property A (duplex)
    g.set_value("us.rental.property.0.property_type", Value::Integer(2));
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value(
        "us.rental.property.0.prior_unallowed_loss",
        Value::Money(Money::ZERO),
    );

    g.set_value("us.rental.property.0.l3", Value::Money(d(28_000)));
    g.set_value("us.rental.property.0.l5", Value::Money(d(500)));
    g.set_value("us.rental.property.0.l7", Value::Money(d(2_500)));
    g.set_value("us.rental.property.0.l9", Value::Money(d(2_000)));
    g.set_value("us.rental.property.0.l11", Value::Money(d(3_000)));
    g.set_value("us.rental.property.0.l12", Value::Money(d(18_000)));
    g.set_value("us.rental.property.0.l14", Value::Money(d(4_000)));
    g.set_value("us.rental.property.0.l16", Value::Money(d(8_000)));
    g.set_value(
        "us.rental.property.0.depreciation_override",
        Value::Money(d(12_000)),
    );

    // FTB 3885A
    assert_eq!(g.get_value("ca.ftb3885a.0.l6"), &Value::Money(d(12_000)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l7"), &Value::Money(d(12_000)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8a"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8b"), &Value::Money(d(0)));

    // FTB 3801 Side 2 Step 1
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_d"),
        &Value::Money(d(-22_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_e"),
        &Value::Money(d(0))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_f"),
        &Value::Money(d(-22_000))
    );

    // FTB 3801 Side 1
    assert_eq!(g.get_value("ca.ftb3801.l1b"), &Value::Money(d(22_000)));
    assert_eq!(g.get_value("ca.ftb3801.l1d"), &Value::Money(d(-22_000)));
    assert_eq!(g.get_value("ca.ftb3801.l3"), &Value::Money(d(-22_000)));
    assert_eq!(g.get_value("ca.ftb3801.l4"), &Value::Money(d(22_000)));
    assert_eq!(g.get_value("ca.ftb3801.l5"), &Value::Money(d(150_000)));
    assert_eq!(g.get_value("ca.ftb3801.l6"), &Value::Money(d(120_000)));
    assert_eq!(g.get_value("ca.ftb3801.l7"), &Value::Money(d(30_000)));
    assert_eq!(g.get_value("ca.ftb3801.l8"), &Value::Money(d(15_000)));
    assert_eq!(g.get_value("ca.ftb3801.l9"), &Value::Money(d(15_000)));
    assert_eq!(g.get_value("ca.ftb3801.l11"), &Value::Money(d(15_000)));

    // Allocations
    assert_eq!(
        g.get_value("ca.rental.property.0.allowed_loss"),
        &Value::Money(d(15_000))
    );
    assert_eq!(
        g.get_value("ca.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(7_000))
    );

    // FTB 3801 Side 2 Step 4
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_c"),
        &Value::Money(d(-15_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_d"),
        &Value::Money(d(-15_000))
    );
    assert_eq!(g.get_value("ca.ftb3801.step4.0.col_e"), &Value::Money(d(0)));

    // Schedule CA Line 5 & Form 540
    assert_eq!(g.get_value("ca.schca.s1.l5.b"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.schca.s1.l5.c"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l13"), &Value::Money(d(105_000)));
    assert_eq!(g.get_value("ca.f540.l14"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l16"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l17"), &Value::Money(d(105_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re4_california_ads_depreciation_difference_addition() {
    let mut g = ca_graph();
    g.set_value("us.w2.0.box1", Value::Money(d(80_000)));

    // Foreign Property A
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.is_foreign", Value::Bool(true));
    g.set_value(
        "us.rental.property.0.building_basis",
        Value::Money(d(360_000)),
    );
    g.set_value(
        "us.rental.property.0.prior_depreciation",
        Value::Money(d(52_500)),
    );
    g.set_value(
        "us.rental.property.0.placed_in_service_year",
        Value::Integer(2020),
    );
    g.set_value(
        "us.rental.property.0.placed_in_service_month",
        Value::Integer(8),
    );

    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value(
        "us.rental.property.0.prior_unallowed_loss",
        Value::Money(Money::ZERO),
    );

    g.set_value("us.rental.property.0.l3", Value::Money(d(20_000)));
    g.set_value("us.rental.property.0.l7", Value::Money(d(1_500)));
    g.set_value("us.rental.property.0.l9", Value::Money(d(2_000)));
    g.set_value("us.rental.property.0.l11", Value::Money(d(2_500)));
    g.set_value("us.rental.property.0.l14", Value::Money(d(3_000)));
    g.set_value("us.rental.property.0.l16", Value::Money(d(4_000)));

    // California nonconforming 40-year ADS override ($9,000 CA vs $12,000 Fed)
    g.set_value(
        "ca.rental.property.0.ca_depreciation_override",
        Value::Money(d(9_000)),
    );

    // FTB 3885A
    assert_eq!(g.get_value("ca.ftb3885a.0.l6"), &Value::Money(d(9_000)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l7"), &Value::Money(d(12_000)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8a"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.ftb3885a.0.l8b"), &Value::Money(d(3_000)));

    // FTB 3801 Side 2 Step 1
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_d"),
        &Value::Money(d(-5_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_e"),
        &Value::Money(d(3_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.property.0.col_f"),
        &Value::Money(d(-2_000))
    );

    // FTB 3801 Side 1
    assert_eq!(g.get_value("ca.ftb3801.l1b"), &Value::Money(d(2_000)));
    assert_eq!(g.get_value("ca.ftb3801.l1d"), &Value::Money(d(-2_000)));
    assert_eq!(g.get_value("ca.ftb3801.l3"), &Value::Money(d(-2_000)));
    assert_eq!(g.get_value("ca.ftb3801.l4"), &Value::Money(d(2_000)));
    assert_eq!(g.get_value("ca.ftb3801.l5"), &Value::Money(d(150_000)));
    assert_eq!(g.get_value("ca.ftb3801.l6"), &Value::Money(d(80_000)));
    assert_eq!(g.get_value("ca.ftb3801.l7"), &Value::Money(d(70_000)));
    assert_eq!(g.get_value("ca.ftb3801.l8"), &Value::Money(d(25_000)));
    assert_eq!(g.get_value("ca.ftb3801.l9"), &Value::Money(d(2_000)));
    assert_eq!(g.get_value("ca.ftb3801.l11"), &Value::Money(d(2_000)));

    // Allocations
    assert_eq!(
        g.get_value("ca.rental.property.0.allowed_loss"),
        &Value::Money(d(2_000))
    );
    assert_eq!(
        g.get_value("ca.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(0))
    );

    // FTB 3801 Side 2 Step 4
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_c"),
        &Value::Money(d(-2_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_d"),
        &Value::Money(d(-5_000))
    );
    assert_eq!(
        g.get_value("ca.ftb3801.step4.0.col_e"),
        &Value::Money(d(3_000))
    );

    // Schedule CA Line 5 & Form 540
    assert_eq!(g.get_value("ca.schca.s1.l5.b"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.schca.s1.l5.c"), &Value::Money(d(3_000)));
    assert_eq!(
        g.get_value("ca.schca.part1_b.l5.col_b"),
        &Value::Money(d(0))
    );
    assert_eq!(
        g.get_value("ca.schca.part1_b.l5.col_c"),
        &Value::Money(d(3_000))
    );

    // CA AGI: $75,000 fed AGI + $3,000 additions = $78,000 CA AGI
    assert_eq!(g.get_value("ca.f540.l13"), &Value::Money(d(75_000)));
    assert_eq!(g.get_value("ca.f540.l14"), &Value::Money(d(0)));
    assert_eq!(g.get_value("ca.f540.l16"), &Value::Money(d(3_000)));
    assert_eq!(g.get_value("ca.f540.l17"), &Value::Money(d(78_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn test_california_unsupported_boundaries() {
    // 1. Real estate professional nonconformity emits unsupported
    let mut g1 = ca_graph();
    g1.set_value("us.rental.real_estate_professional", Value::Bool(true));
    g1.get_value("ca.rental.scope");
    assert!(
        g1.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 2. Commercial rental property emits unsupported
    let mut g2 = ca_graph();
    g2.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g2.set_value(
        "us.rental.property.0.commercial_or_nonresidential",
        Value::Bool(true),
    );
    g2.get_value("ca.rental.scope");
    assert!(
        g2.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 3. Property type > 2 emits unsupported
    let mut g3 = ca_graph();
    g3.set_value("us.rental.property.0.property_type", Value::Integer(3));
    g3.get_value("ca.rental.scope");
    assert!(
        g3.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 4. Personal use days > 0 emits unsupported
    let mut g4 = ca_graph();
    g4.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g4.set_value("us.rental.property.0.personal_use_days", Value::Integer(10));
    g4.get_value("ca.rental.scope");
    assert!(
        g4.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 5. Bonus depreciation on rental property emits unsupported
    let mut g5 = ca_graph();
    g5.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g5.set_value(
        "ca.rental.property.0.bonus_depreciation",
        Value::Money(d(5_000)),
    );
    g5.get_value("ca.rental.scope");
    assert!(
        g5.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 6. Section 179 on rental property emits unsupported
    let mut g6 = ca_graph();
    g6.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g6.set_value("ca.rental.property.0.section_179", Value::Money(d(2_500)));
    g6.get_value("ca.rental.scope");
    assert!(
        g6.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 7. FTB 3801 other passive activities emits unsupported
    let mut g7 = ca_graph();
    g7.set_value(
        "ca.ftb3801.other_passive_activities",
        Value::Money(d(1_000)),
    );
    g7.get_value("ca.rental.scope");
    assert!(
        g7.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 8. Passthrough entity rental emits unsupported
    let mut g8 = ca_graph();
    g8.set_value("ca.rental.passthrough_entity", Value::Bool(true));
    g8.get_value("ca.rental.scope");
    assert!(
        g8.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );
}

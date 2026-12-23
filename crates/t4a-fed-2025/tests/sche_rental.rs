//! Schedule E (Form 1040) Part I & Form 8582 Integration Tests: Scenarios RE1-RE4 & Boundaries
use t4a_fed_2025::register;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::InterviewRegistry;
use t4a_money::Money;

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn fed_graph() -> Graph {
    let mut g = Graph::new();
    register(&mut g, &mut InterviewRegistry::new()).unwrap();
    g.set_value("us.filing_status", Value::Enum("single".into()));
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
    g
}

#[test]
fn scenario_re1_single_filer_net_rental_profit() {
    let mut g = fed_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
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

    assert_eq!(
        g.get_value("us.rental.property.0.l20"),
        &Value::Money(d(18_000))
    );
    assert_eq!(
        g.get_value("us.rental.property.0.l21"),
        &Value::Money(d(6_000))
    );
    assert_eq!(g.get_value("us.rental.property.0.l22"), &Value::Money(d(0)));

    assert_eq!(g.get_value("us.sche.l23a"), &Value::Money(d(24_000)));
    assert_eq!(g.get_value("us.sche.l23c"), &Value::Money(d(6_000)));
    assert_eq!(g.get_value("us.sche.l23d"), &Value::Money(d(4_500)));
    assert_eq!(g.get_value("us.sche.l23e"), &Value::Money(d(18_000)));
    assert_eq!(g.get_value("us.sche.l24"), &Value::Money(d(6_000)));
    assert_eq!(g.get_value("us.sche.l25"), &Value::Money(d(0)));
    assert_eq!(g.get_value("us.sche.l26"), &Value::Money(d(6_000)));

    assert_eq!(g.get_value("us.sch1.l5"), &Value::Money(d(6_000)));
    assert_eq!(g.get_value("us.f8582.required"), &Value::Bool(false));
    assert_eq!(
        g.get_value("us.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(0))
    );
    assert_eq!(g.get_value("us.f1040.l11a"), &Value::Money(d(81_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re2_mfj_rental_loss_with_exception() {
    let mut g = fed_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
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

    assert_eq!(
        g.get_value("us.rental.property.0.l20"),
        &Value::Money(d(32_000))
    );
    assert_eq!(
        g.get_value("us.rental.property.0.l21"),
        &Value::Money(d(-14_000))
    );
    assert_eq!(g.get_value("us.f8582.required"), &Value::Bool(false));
    assert_eq!(
        g.get_value("us.rental.property.0.l22"),
        &Value::Money(d(14_000))
    );

    assert_eq!(g.get_value("us.sche.l23a"), &Value::Money(d(18_000)));
    assert_eq!(g.get_value("us.sche.l23c"), &Value::Money(d(12_000)));
    assert_eq!(g.get_value("us.sche.l23d"), &Value::Money(d(10_000)));
    assert_eq!(g.get_value("us.sche.l23e"), &Value::Money(d(32_000)));
    assert_eq!(g.get_value("us.sche.l24"), &Value::Money(d(0)));
    assert_eq!(g.get_value("us.sche.l25"), &Value::Money(d(14_000)));
    assert_eq!(g.get_value("us.sche.l26"), &Value::Money(d(-14_000)));

    assert_eq!(g.get_value("us.sch1.l5"), &Value::Money(d(-14_000)));
    assert_eq!(
        g.get_value("us.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(0))
    );
    assert_eq!(g.get_value("us.f1040.l11a"), &Value::Money(d(76_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re3_single_filer_magi_phaseout_and_carryforward() {
    let mut g = fed_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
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

    assert_eq!(
        g.get_value("us.rental.property.0.l20"),
        &Value::Money(d(50_000))
    );
    assert_eq!(
        g.get_value("us.rental.property.0.l21"),
        &Value::Money(d(-22_000))
    );
    assert_eq!(g.get_value("us.f8582.required"), &Value::Bool(true));

    assert_eq!(g.get_value("us.f8582.l1b"), &Value::Money(d(22_000)));
    assert_eq!(g.get_value("us.f8582.l1d"), &Value::Money(d(-22_000)));
    assert_eq!(g.get_value("us.f8582.l3"), &Value::Money(d(-22_000)));
    assert_eq!(g.get_value("us.f8582.l4"), &Value::Money(d(22_000)));
    assert_eq!(g.get_value("us.f8582.l5"), &Value::Money(d(150_000)));
    assert_eq!(g.get_value("us.f8582.l6"), &Value::Money(d(120_000)));
    assert_eq!(g.get_value("us.f8582.l7"), &Value::Money(d(30_000)));
    assert_eq!(g.get_value("us.f8582.l8"), &Value::Money(d(15_000)));
    assert_eq!(g.get_value("us.f8582.l9"), &Value::Money(d(15_000)));
    assert_eq!(g.get_value("us.f8582.l11"), &Value::Money(d(15_000)));

    assert_eq!(
        g.get_value("us.rental.property.0.l22"),
        &Value::Money(d(15_000))
    );
    assert_eq!(
        g.get_value("us.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(7_000))
    );

    assert_eq!(g.get_value("us.sche.l25"), &Value::Money(d(15_000)));
    assert_eq!(g.get_value("us.sche.l26"), &Value::Money(d(-15_000)));
    assert_eq!(g.get_value("us.sch1.l5"), &Value::Money(d(-15_000)));
    assert_eq!(g.get_value("us.f1040.l11a"), &Value::Money(d(105_000)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re4_foreign_residential_ads_depreciation() {
    let mut g = fed_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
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

    // ADS 30-year depreciation check on line 18
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(12_000))
    );
    assert_eq!(
        g.get_value("us.rental.property.0.l20"),
        &Value::Money(d(25_000))
    );
    assert_eq!(
        g.get_value("us.rental.property.0.l21"),
        &Value::Money(d(-5_000))
    );

    // Exception applies: loss $5,000 <= $25,000 allowance, MAGI $80,000 <= $100,000
    assert_eq!(g.get_value("us.f8582.required"), &Value::Bool(false));
    assert_eq!(
        g.get_value("us.rental.property.0.l22"),
        &Value::Money(d(5_000))
    );
    assert_eq!(g.get_value("us.sche.l25"), &Value::Money(d(5_000)));
    assert_eq!(g.get_value("us.sche.l26"), &Value::Money(d(-5_000)));
    assert_eq!(g.get_value("us.sch1.l5"), &Value::Money(d(-5_000)));
    assert_eq!(g.get_value("us.f1040.l11a"), &Value::Money(d(75_000)));
    assert_eq!(
        g.get_value("us.rental.property.0.unallowed_loss_carryforward"),
        &Value::Money(d(0))
    );

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Diagnostics should have no unsupported items: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn scenario_re4b_pre_2018_foreign_rental_uses_40yr_ads_and_pre_1987_emits_unsupported() {
    // Pre-2018 (2016) foreign residential uses 40-year ADS (Pub 946 p.33 fn.1)
    let mut g = fed_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.is_foreign", Value::Bool(true));
    g.set_value(
        "us.rental.property.0.building_basis",
        Value::Money(d(480_000)),
    );
    g.set_value(
        "us.rental.property.0.prior_depreciation",
        Value::Money(d(100_500)),
    );
    g.set_value(
        "us.rental.property.0.placed_in_service_year",
        Value::Integer(2016),
    );
    g.set_value(
        "us.rental.property.0.placed_in_service_month",
        Value::Integer(8),
    );
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value("us.rental.property.0.l3", Value::Money(d(20_000)));
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(12_000))
    );
    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Pre-2018 foreign rental should not emit Unsupported: {:?}",
        g.get_diagnostics()
    );

    // Pre-1987 foreign rental emits Unsupported diagnostic instead of silently returning $0
    g.set_value(
        "us.rental.property.0.placed_in_service_year",
        Value::Integer(1986),
    );
    assert_eq!(g.get_value("us.rental.property.0.l18"), &Value::Money(d(0)));
    assert!(
        g.get_diagnostics().iter().any(|diag| {
            diag.severity == Severity::Unsupported
                && diag.message.contains("Foreign rental depreciation")
        }),
        "Pre-1987 foreign rental must emit Unsupported diagnostic: {:?}",
        g.get_diagnostics()
    );
}

#[test]
fn test_unsupported_rental_boundaries() {
    // 1. Raw us.sche.net_rental_royalty without properties emits unsupported
    let mut g1 = fed_graph();
    g1.set_value("us.w2.0.box1", Value::Money(d(50_000)));
    g1.set_value("us.sche.net_rental_royalty", Value::Money(d(5_000)));
    g1.get_value("us.sch1.l5");
    assert!(
        g1.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 2. Real estate professional status emits unsupported
    let mut g2 = fed_graph();
    g2.set_value("us.rental.real_estate_professional", Value::Bool(true));
    g2.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g2.set_value("us.rental.property.0.l3", Value::Money(d(10_000)));
    g2.get_value("us.sch1.scope");
    assert!(
        g2.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 3. Commercial property emits unsupported
    let mut g3 = fed_graph();
    g3.set_value(
        "us.rental.property.0.commercial_or_nonresidential",
        Value::Bool(true),
    );
    g3.get_value("us.sch1.scope");
    assert!(
        g3.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 4. Personal use days > 0 emits unsupported
    let mut g4 = fed_graph();
    g4.set_value("us.rental.property.0.personal_use_days", Value::Integer(15));
    g4.get_value("us.sch1.scope");
    assert!(
        g4.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );

    // 5. Form 8582 other passive activities emits unsupported
    let mut g5 = fed_graph();
    g5.set_value("us.f8582.other_passive_activities", Value::Money(d(3_000)));
    g5.get_value("us.sch1.scope");
    assert!(
        g5.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported)
    );
}

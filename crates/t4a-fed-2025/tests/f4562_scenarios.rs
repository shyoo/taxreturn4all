//! Form 4562 (Depreciation and Amortization) Integration Tests: Scenarios D1-D4 & Boundaries
//! All test cases use 100% synthetic data from `research/F4562-SCENARIOS-2025.md` and `research/specs/2025/us/f4562.md`.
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
fn scenario_d1_domestic_27_5_yr_rental_and_prior_year_macrs() {
    let mut g = fed_graph();
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value("us.rental.property.0.l3", Value::Money(d(30_000)));

    // Property A: Domestic residential rental placed in service August 2025 (Month 8), $275,000 basis
    g.set_value("us.f4562.sche.0.gds.l19i.basis", Value::Money(d(275_000)));
    g.set_value(
        "us.f4562.sche.0.gds.l19i.placed_in_service_month",
        Value::Integer(8),
    );

    // Property B: Prior-year MACRS depreciation = $5,000
    g.set_value(
        "us.f4562.sche.0.l17.prior_year_macrs",
        Value::Money(d(5_000)),
    );

    // Verify Form 4562 lines (Pub 946 Table A-6 Month 8 = 1.364% -> $3,751)
    assert_eq!(g.get_value("us.f4562.sche.0.l12"), &Value::Money(d(0)));
    assert_eq!(g.get_value("us.f4562.sche.0.l14"), &Value::Money(d(0)));
    assert_eq!(g.get_value("us.f4562.sche.0.l17"), &Value::Money(d(5_000)));
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19i.c"),
        &Value::Money(d(275_000))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19i.d"),
        &Value::Text("27.5 yrs".into())
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19i.e"),
        &Value::Enum("MM".into())
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19i.f"),
        &Value::Enum("S/L".into())
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19i.g"),
        &Value::Money(d(3_751))
    );
    assert_eq!(g.get_value("us.f4562.sche.0.l21"), &Value::Money(d(0)));
    assert_eq!(g.get_value("us.f4562.sche.0.l22"), &Value::Money(d(8_751)));

    // Verify return-level summary and rental alias
    assert_eq!(
        g.get_value("us.f4562.rental.0.l22"),
        &Value::Money(d(8_751))
    );
    assert_eq!(g.get_value("us.f4562.l17"), &Value::Money(d(5_000)));
    assert_eq!(g.get_value("us.f4562.l19i.g"), &Value::Money(d(3_751)));
    assert_eq!(g.get_value("us.f4562.l22"), &Value::Money(d(8_751)));
    assert_eq!(g.get_value("us.f4562.required"), &Value::Bool(true));

    // Verify downstream Schedule E Line 18 and Line 23d
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(8_751))
    );
    assert_eq!(g.get_value("us.sche.l23d"), &Value::Money(d(8_751)));

    assert!(
        !g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Unexpected unsupported diagnostics: {:?}",
        g.get_diagnostics()
    );

    // Also verify exact non-table straight-line rational mode ($275,000 * 9 / 660 = $3,750)
    g.set_value("us.f4562.sche.0.gds.l19i.use_exact_sl", Value::Bool(true));
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19i.g"),
        &Value::Money(d(3_750))
    );
    assert_eq!(g.get_value("us.f4562.sche.0.l22"), &Value::Money(d(8_750)));
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(8_750))
    );
}

#[test]
fn scenario_d2_foreign_30_yr_ads_and_40_pct_pre_jan_20_bonus() {
    let mut g = fed_graph();
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value("us.rental.property.0.l3", Value::Money(d(36_000)));

    // Foreign Residential Building: 30-year ADS (Line 20c), Month 5 (May 2025), $360,000 basis
    g.set_value("us.f4562.sche.0.ads.l20c.basis", Value::Money(d(360_000)));
    g.set_value(
        "us.f4562.sche.0.ads.l20c.placed_in_service_month",
        Value::Integer(5),
    );

    // Rental Appliance: 5-year GDS (Line 19b), acquired Jan 15, 2025 (pre-Jan 20 -> 40% bonus), $10,000 cost
    // Part II Line 14: $10,000 * 40% = $4,000
    g.set_value(
        "us.f4562.sche.0.l14.qualified_property_basis",
        Value::Money(d(10_000)),
    );
    g.set_value(
        "us.f4562.sche.0.l14.acquired_after_jan_19_2025",
        Value::Bool(false),
    );
    // Remaining basis after $4,000 bonus = $6,000 on Line 19b (5-yr 200% DB HY -> 20% = $1,200)
    g.set_value("us.f4562.sche.0.gds.l19b.basis", Value::Money(d(6_000)));

    // Verify Form 4562 lines
    assert_eq!(g.get_value("us.f4562.sche.0.l14"), &Value::Money(d(4_000)));
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19b.c"),
        &Value::Money(d(6_000))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19b.g"),
        &Value::Money(d(1_200))
    );
    // Pub 946 Table A-13 Month 5 = 2.093% -> round($360,000 * 0.02093) = $7,535
    assert_eq!(
        g.get_value("us.f4562.sche.0.l20c.c"),
        &Value::Money(d(360_000))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l20c.g"),
        &Value::Money(d(7_535))
    );
    assert_eq!(g.get_value("us.f4562.sche.0.l22"), &Value::Money(d(12_735)));
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(12_735))
    );

    // Also verify exact non-table straight-line rational mode ($360,000 * 15 / 720 = $7,500)
    g.set_value("us.f4562.sche.0.ads.l20c.use_exact_sl", Value::Bool(true));
    assert_eq!(
        g.get_value("us.f4562.sche.0.l20c.g"),
        &Value::Money(d(7_500))
    );
    assert_eq!(g.get_value("us.f4562.sche.0.l22"), &Value::Money(d(12_700)));
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(12_700))
    );
}

#[test]
fn scenario_d3_schedule_c_5yr_7yr_gds_and_section_179() {
    let mut g = fed_graph();
    g.set_value("us.schc.0.active", Value::Bool(true));
    g.set_value("us.schc.0.gross_receipts", Value::Money(d(250_000)));
    g.set_value("us.schc.0.exp.l18", Value::Money(d(70_000)));

    // Equipment 1 (7-yr office furniture): cost $40,000, elected Sec 179 = $30,000, remaining basis $10,000
    // Equipment 2 (5-yr server): cost $20,000, elected Sec 179 = $0, basis $20,000
    // Total Sec 179 property placed in service (Line 2) = $60,000
    g.set_value(
        "us.f4562.schc.0.l2.total_sec179_property_cost",
        Value::Money(d(60_000)),
    );
    g.set_value("us.f4562.schc.0.sec179.0.cost", Value::Money(d(40_000)));
    g.set_value(
        "us.f4562.schc.0.sec179.0.elected_cost",
        Value::Money(d(30_000)),
    );
    g.set_value("us.f4562.schc.0.l14.elect_out", Value::Bool(true));
    g.set_value("us.f4562.schc.0.gds.l19b.basis", Value::Money(d(20_000)));
    g.set_value("us.f4562.schc.0.gds.l19c.basis", Value::Money(d(10_000)));

    // Part I Section 179 assertions
    assert_eq!(
        g.get_value("us.f4562.schc.0.l1"),
        &Value::Money(d(2_500_000))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l2"), &Value::Money(d(60_000)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l3"),
        &Value::Money(d(4_000_000))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l4"), &Value::Money(d(0)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l5"),
        &Value::Money(d(2_500_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l6.b"),
        &Value::Money(d(40_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l6.c"),
        &Value::Money(d(30_000))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l7"), &Value::Money(d(0)));
    assert_eq!(g.get_value("us.f4562.schc.0.l8"), &Value::Money(d(30_000)));
    assert_eq!(g.get_value("us.f4562.schc.0.l9"), &Value::Money(d(30_000)));
    assert_eq!(g.get_value("us.f4562.schc.0.l10"), &Value::Money(d(0)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l11"),
        &Value::Money(d(180_000))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l12"), &Value::Money(d(30_000)));
    assert_eq!(g.get_value("us.f4562.schc.0.l13"), &Value::Money(d(0)));

    // Part II & Part III assertions
    assert_eq!(g.get_value("us.f4562.schc.0.l14"), &Value::Money(d(0)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l19b.c"),
        &Value::Money(d(20_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l19b.g"),
        &Value::Money(d(4_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l19c.c"),
        &Value::Money(d(10_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l19c.g"),
        &Value::Money(d(1_429))
    );

    // Part IV Total & Schedule C / Schedule 1 / Schedule SE integration
    assert_eq!(g.get_value("us.f4562.schc.0.l22"), &Value::Money(d(35_429)));
    assert_eq!(g.get_value("us.f4562.biz.0.l22"), &Value::Money(d(35_429)));
    assert_eq!(g.get_value("us.f4562.l22"), &Value::Money(d(35_429)));
    assert_eq!(g.get_value("us.f4562.required"), &Value::Bool(true));

    assert_eq!(g.get_value("us.schc.0.l13"), &Value::Money(d(35_429)));
    assert_eq!(g.get_value("us.schc.0.l28"), &Value::Money(d(105_429)));
    assert_eq!(g.get_value("us.schc.0.l31"), &Value::Money(d(144_571)));
    assert_eq!(g.get_value("us.sch1.l3"), &Value::Money(d(144_571)));
    assert_eq!(
        g.get_value("us.schse.taxpayer.l2"),
        &Value::Money(d(144_571))
    );
}

#[test]
fn scenario_d4_multi_property_39_yr_nonresidential_and_amortization() {
    let mut g = fed_graph();
    g.set_value("us.rental.property.0.property_type", Value::Integer(1));
    g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
    g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
    g.set_value(
        "us.rental.property.0.active_participation",
        Value::Bool(true),
    );
    g.set_value("us.rental.property.0.l3", Value::Money(d(60_000)));

    // Commercial Property 1: 39-year GDS nonresidential (Line 19j row 0), Month 3 (March 2025), $780,000 basis
    g.set_value("us.f4562.sche.0.gds.l19j.0.basis", Value::Money(d(780_000)));
    g.set_value(
        "us.f4562.sche.0.gds.l19j.0.placed_in_service_month",
        Value::Integer(3),
    );

    // Commercial Property 2: 39-year GDS nonresidential (Line 19j row 1), Month 9 (Sept 2025), $1,170,000 basis
    g.set_value(
        "us.f4562.sche.0.gds.l19j.1.basis",
        Value::Money(d(1_170_000)),
    );
    g.set_value(
        "us.f4562.sche.0.gds.l19j.1.placed_in_service_month",
        Value::Integer(9),
    );

    // Part VI Amortization:
    // Current-year amortization (Line 42 row 0): IRC § 197 intangibles, start 2025-05-01 (8 months in 2025), $90,000 over 180 months
    g.set_value(
        "us.f4562.sche.0.amort.0.description",
        Value::Text("IRC 197 goodwill".into()),
    );
    g.set_value(
        "us.f4562.sche.0.amort.0.code_section",
        Value::Text("197".into()),
    );
    g.set_value("us.f4562.sche.0.amort.0.cost", Value::Money(d(90_000)));
    g.set_value("us.f4562.sche.0.amort.0.months", Value::Integer(180));
    g.set_value(
        "us.f4562.sche.0.amort.0.current_year_months",
        Value::Integer(8),
    );
    // Prior-year amortization (Line 43): $1,500
    g.set_value(
        "us.f4562.sche.0.l43.prior_year_amortization",
        Value::Money(d(1_500)),
    );

    // Verify 39-year GDS individual rows and aggregate
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19j.0.c"),
        &Value::Money(d(780_000))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19j.0.g"),
        &Value::Money(d(15_857))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19j.1.c"),
        &Value::Money(d(1_170_000))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19j.1.g"),
        &Value::Money(d(8_763))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19j.c"),
        &Value::Money(d(1_950_000))
    );
    assert_eq!(
        g.get_value("us.f4562.sche.0.l19j.g"),
        &Value::Money(d(24_620))
    );
    assert_eq!(g.get_value("us.f4562.sche.0.l22"), &Value::Money(d(24_620)));
    assert_eq!(
        g.get_value("us.rental.property.0.l18"),
        &Value::Money(d(24_620))
    );

    // Verify Part VI Amortization lines
    assert_eq!(
        g.get_value("us.f4562.sche.0.l42.0.f"),
        &Value::Money(d(4_000))
    );
    assert_eq!(g.get_value("us.f4562.sche.0.l42"), &Value::Money(d(4_000)));
    assert_eq!(g.get_value("us.f4562.sche.0.l43"), &Value::Money(d(1_500)));
    assert_eq!(g.get_value("us.f4562.sche.0.l44"), &Value::Money(d(5_500)));
    assert_eq!(
        g.get_value("us.rental.property.0.l19"),
        &Value::Money(d(5_500))
    );

    // Verify Schedule C Part V Line 48 / Line 27b amortization integration as well
    g.set_value("us.schc.0.active", Value::Bool(true));
    g.set_value("us.f4562.schc.0.amort.0.cost", Value::Money(d(90_000)));
    g.set_value("us.f4562.schc.0.amort.0.months", Value::Integer(180));
    g.set_value(
        "us.f4562.schc.0.amort.0.current_year_months",
        Value::Integer(8),
    );
    g.set_value(
        "us.f4562.schc.0.l43.prior_year_amortization",
        Value::Money(d(1_500)),
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l44"), &Value::Money(d(5_500)));
    assert_eq!(g.get_value("us.schc.0.l48"), &Value::Money(d(5_500)));
    assert_eq!(g.get_value("us.schc.0.l27b"), &Value::Money(d(5_500)));
}

#[test]
fn section_179_phaseout_mfs_suv_cap_and_income_carryover() {
    let mut g = fed_graph();
    g.set_value("us.filing_status", Value::Enum("mfs".into()));
    g.set_value(
        "us.taxpayer.marital_status_dec31",
        Value::Enum("married".into()),
    );
    g.set_value("us.schc.0.active", Value::Bool(true));
    // Total Section 179 property placed in service = $4,500,000 ($500,000 over $4,000,000 threshold)
    // Reduced dollar limit (Line 5) = $2,500,000 - $500,000 = $2,000,000.
    // MFS default 50% share = $1,000,000.
    g.set_value(
        "us.f4562.schc.0.l2.total_sec179_property_cost",
        Value::Money(d(4_500_000)),
    );
    g.set_value("us.f4562.schc.0.sec179.0.cost", Value::Money(d(600_000)));
    g.set_value(
        "us.f4562.schc.0.sec179.0.elected_cost",
        Value::Money(d(600_000)),
    );

    // Heavy SUV on Listed Property Part V Line 26 row 0: cost $80,000, 100% business use, elected Sec 179 = $50,000
    // Capped at $31,300 on Line 25 / Line 7!
    g.set_value(
        "us.f4562.schc.0.listed.gt50.0.cost",
        Value::Money(d(80_000)),
    );
    g.set_value(
        "us.f4562.schc.0.listed.gt50.0.bus_use_pct",
        Value::Integer(100),
    );
    g.set_value(
        "us.f4562.schc.0.listed.gt50.0.is_heavy_suv",
        Value::Bool(true),
    );
    g.set_value(
        "us.f4562.schc.0.listed.gt50.0.elected_sec179",
        Value::Money(d(50_000)),
    );
    g.set_value("us.f4562.schc.0.l14.elect_out", Value::Bool(true));

    // Business income limit = $400,000
    g.set_value(
        "us.f4562.schc.0.l11.business_income_limit",
        Value::Money(d(400_000)),
    );

    assert_eq!(g.get_value("us.f4562.schc.0.l4"), &Value::Money(d(500_000)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l5"),
        &Value::Money(d(1_000_000))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l29"), &Value::Money(d(31_300)));
    assert_eq!(g.get_value("us.f4562.schc.0.l7"), &Value::Money(d(31_300)));
    assert_eq!(g.get_value("us.f4562.schc.0.l8"), &Value::Money(d(631_300)));
    assert_eq!(g.get_value("us.f4562.schc.0.l9"), &Value::Money(d(631_300)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l11"),
        &Value::Money(d(400_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l12"),
        &Value::Money(d(400_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l13"),
        &Value::Money(d(231_300))
    );
}

#[test]
fn part_v_listed_property_luxury_auto_caps_and_le50_straight_line() {
    let mut g = fed_graph();
    g.set_value("us.schc.0.active", Value::Bool(true));

    // Vehicle 0: Passenger auto >50% business use (80% business use), cost $60,000, placed in service after Jan 19, 2025 with bonus
    // 2025 § 280F Year 1 limit with bonus = $20,200 * 80% = $16,160 total (Part V Line 25 bonus + Line 26 col h)
    g.set_value(
        "us.f4562.schc.0.listed.item.0.cost",
        Value::Money(d(60_000)),
    );
    g.set_value(
        "us.f4562.schc.0.listed.item.0.business_pct",
        Value::Integer(80),
    );
    g.set_value(
        "us.f4562.schc.0.listed.item.0.is_passenger_auto",
        Value::Bool(true),
    );
    g.set_value(
        "us.f4562.schc.0.listed.item.0.special_allowance_elected",
        Value::Bool(true),
    );

    // Vehicle 1: Listed property <=50% business use (40% business use), cost $25,000, 5-year ADS S/L HY (10% in Year 1)
    // Depreciable basis = $25,000 * 40% = $10,000; Year 1 S/L HY = 10% -> $1,000 on Line 27.1.h
    g.set_value(
        "us.f4562.schc.0.listed.item.1.cost",
        Value::Money(d(25_000)),
    );
    g.set_value(
        "us.f4562.schc.0.listed.item.1.business_pct",
        Value::Integer(40),
    );
    g.set_value(
        "us.f4562.schc.0.listed.item.1.recovery_period",
        Value::Integer(5),
    );

    assert_eq!(g.get_value("us.f4562.schc.0.l25"), &Value::Money(d(16_160)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l26.0.e"),
        &Value::Money(d(31_840))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l26.0.h"), &Value::Money(d(0)));

    assert_eq!(
        g.get_value("us.f4562.schc.0.l27.1.e"),
        &Value::Money(d(10_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l27.1.h"),
        &Value::Money(d(1_000))
    );
    assert_eq!(g.get_value("us.f4562.schc.0.l28"), &Value::Money(d(17_160)));
    assert_eq!(g.get_value("us.f4562.schc.0.l21"), &Value::Money(d(17_160)));
    assert_eq!(g.get_value("us.f4562.schc.0.l22"), &Value::Money(d(17_160)));

    // Now opt out of bonus depreciation: 2025 § 280F Year 1 limit without bonus = $12,200 * 80% = $9,760
    g.set_value("us.f4562.schc.0.l14.elect_out", Value::Bool(true));
    assert_eq!(g.get_value("us.f4562.schc.0.l25"), &Value::Money(d(0)));
    assert_eq!(
        g.get_value("us.f4562.schc.0.l26.0.e"),
        &Value::Money(d(48_000))
    );
    assert_eq!(
        g.get_value("us.f4562.schc.0.l26.0.h"),
        &Value::Money(d(9_600))
    ); // min($48,000 * 20% = $9,600, $9,760 cap) = $9,600
}

#[test]
fn prior_year_only_macrs_does_not_require_attaching_f4562() {
    let mut g = fed_graph();
    g.set_value("us.schc.0.active", Value::Bool(true));
    g.set_value(
        "us.f4562.schc.0.l17.prior_year_macrs",
        Value::Money(d(3_200)),
    );

    assert_eq!(g.get_value("us.f4562.schc.0.l22"), &Value::Money(d(3_200)));
    assert_eq!(g.get_value("us.schc.0.l13"), &Value::Money(d(3_200)));
    // Per i4562 p.2 Who Must File: prior-year-only non-listed MACRS does not require Form 4562
    assert_eq!(g.get_value("us.f4562.required"), &Value::Bool(false));
}

#[test]
fn unsupported_boundaries_emit_diagnostics() {
    let mut g = fed_graph();
    g.set_value(
        "us.f4562.schc.0.l15.election_168f1_amount",
        Value::Money(d(1_000)),
    );
    let _ = g.get_value("us.f4562.l22");
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Expected Unsupported diagnostic for Line 15 § 168(f)(1) property"
    );

    let mut g2 = fed_graph();
    g2.set_value("us.f4562.sche.0.gds.l19i.basis", Value::Money(d(275_000)));
    g2.set_value(
        "us.f4562.sche.0.gds.l19i.placed_in_service_year",
        Value::Integer(2023),
    );
    let _ = g2.get_value("us.f4562.l22");
    assert!(
        g2.get_diagnostics()
            .iter()
            .any(|diag| diag.severity == Severity::Unsupported),
        "Expected Unsupported diagnostic for non-2025 placed_in_service_year on Part III Line 19i"
    );
}

#[test]
fn f4562_field_map_parses_and_covers_all_parts() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let fields_path = manifest_dir.join("../../forms/2025/f4562.fields.toml");
    let content = std::fs::read_to_string(&fields_path).expect("read forms/2025/f4562.fields.toml");
    let parsed: toml::Value = toml::from_str(&content).expect("parse f4562.fields.toml");

    assert_eq!(parsed.get("form").and_then(|v| v.as_str()), Some("f4562"));
    assert_eq!(
        parsed.get("jurisdiction").and_then(|v| v.as_str()),
        Some("us")
    );
    assert_eq!(parsed.get("year").and_then(|v| v.as_integer()), Some(2025));
    assert_eq!(
        parsed.get("source").and_then(|v| v.as_str()),
        Some("irs.f4562.2025")
    );
    assert_eq!(
        parsed.get("pdf").and_then(|v| v.as_str()),
        Some("research/cache/irs.f4562.2025.pdf")
    );
    assert_eq!(parsed.get("sequence").and_then(|v| v.as_str()), Some("179"));

    let fields = parsed
        .get("fields")
        .and_then(|v| v.as_array())
        .expect("fields array");
    assert!(fields.len() >= 60, "expected >= 60 mapped Form 4562 fields");

    let mut by_id = std::collections::BTreeMap::new();
    for entry in fields {
        let id = entry.get("id").and_then(|v| v.as_str()).expect("id");
        let field = entry.get("field").and_then(|v| v.as_str()).expect("field");
        by_id.insert(id.to_string(), field.to_string());
    }

    assert_eq!(
        by_id.get("us.f4562.l1").map(String::as_str),
        Some("topmostSubform[0].Page1[0].f1_4[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l12").map(String::as_str),
        Some("topmostSubform[0].Page1[0].f1_20[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l14").map(String::as_str),
        Some("topmostSubform[0].Page1[0].f1_22[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l19b.g").map(String::as_str),
        Some("topmostSubform[0].Page1[0].SectionBTable[0].Line19b[0].f1_37[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l19i.0.g").map(String::as_str),
        Some("topmostSubform[0].Page1[0].SectionBTable[0].Line19i_1[0].f1_79[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l22").map(String::as_str),
        Some("topmostSubform[0].Page2[0].f2_2[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l28").map(String::as_str),
        Some("topmostSubform[0].Page2[0].f2_57[0]")
    );
    assert_eq!(
        by_id.get("us.f4562.l44").map(String::as_str),
        Some("topmostSubform[0].Page3[0].f3_14[0]")
    );
}

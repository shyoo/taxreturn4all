//! Scenario and integration tests for New York State TY2025 Form IT-112-R & Form IT-201-ATT (NY-5B increment).
//!
//! Specification: `research/specs/2025/ny/ny5-yonkers-mctmt-it112r.md`
//! Scenarios: `research/NY5-SCENARIOS-2025.md` (`NY5-4`)

use t4a_graph::{Graph, Severity, Value};
use t4a_money::Money;
use t4a_ny_2025::NewYork2025;
use t4a_state::StateModule;

fn dollars(amount: i64) -> Value {
    Value::Money(Money::from_dollars(amount))
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn get_str<'a>(g: &'a Graph, id: &str) -> Option<&'a str> {
    g.get_value(id).as_str()
}

fn init_ny_graph() -> Graph {
    let mut g = Graph::new();
    NewYork2025
        .register_rules(&mut g)
        .expect("registered NY rules");
    g.set_value("ny.residency", Value::Enum("full_year_resident".into()));
    g.set_value("ny.foreign_financial_account", Value::Bool(false));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));
    g.set_value(
        "us.taxpayer.can_be_claimed_as_dependent",
        Value::Bool(false),
    );
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    g
}

/// Scenario NY5-4: Single, CT Out-of-State Wages, Form IT-112-R Resident Credit, 4-Decimal Limitation Fraction.
///
/// Hand-derived from `research/NY5-SCENARIOS-2025.md` § Scenario NY5-4.
#[test]
fn test_scenario_ny5_4_single_ct_resident_credit() {
    let mut g = init_ny_graph();

    // 1. Filing Status & Residency
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));

    // 2. Income facts
    // Federal Form 1040: Line 1z wages $80,000 (CT W-2), Line 2b interest $1,000, FAGI $81,000
    g.set_value("us.f1040.l1z", dollars(80_000));
    g.set_value("us.f1040.l2b", dollars(1_000));
    g.set_value("us.f1040.l11b", dollars(81_000));

    // Form IT-201 Line 1 wages and Line 2 interest
    g.set_value("ny.it201.l1", dollars(80_000));
    g.set_value("ny.it201.l2", dollars(1_000));

    // 3. Form IT-112-R facts
    g.set_value("ny.it112r.required", Value::Bool(true));
    g.set_value("ny.it112r.other_state", Value::Text("CT".into()));
    g.set_value("ny.it112r.col_b.l1", dollars(80_000)); // CT sourced wages
    g.set_value("ny.it112r.tax_paid_taxpayer", dollars(3_200)); // 2025 CT tax imposed
    g.set_value("ny.it112r.prepayments", dollars(3_500)); // CT withholding

    // 4. NY payments: $700 estimated payments
    g.set_value("ny.estimated_payments_made", dollars(700));

    // Recompute graph
    g.recompute_all();

    // Verify diagnostics: zero errors, zero unsupported
    let diags = g.get_diagnostics();
    let errors: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    let unsupported: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Unsupported)
        .collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    assert!(
        unsupported.is_empty(),
        "unexpected unsupported: {unsupported:?}"
    );

    // Verify Form IT-201 Step 4–6: AGI, Deductions, and Tax
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(81_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(81_000)); // NYAGI
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000)); // Standard deduction
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(73_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(73_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(73_000)); // Taxable income
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(3_851)); // NYS tax
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO); // Household credit ($81k > $28k ceiling)

    // Verify Form IT-112-R Part 1: Lines 1–22
    // Column A
    assert_eq!(money(&g, "ny.it112r.col_a.l1"), Money::from_dollars(80_000));
    assert_eq!(money(&g, "ny.it112r.col_a.l2"), Money::from_dollars(1_000));
    assert_eq!(
        money(&g, "ny.it112r.col_a.l16"),
        Money::from_dollars(81_000)
    );
    assert_eq!(money(&g, "ny.it112r.col_a.l17"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it112r.col_a.l18"),
        Money::from_dollars(81_000)
    );
    assert_eq!(money(&g, "ny.it112r.col_a.l19"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it112r.col_a.l20"),
        Money::from_dollars(81_000)
    );
    assert_eq!(
        money(&g, "ny.it112r.col_a.l22"),
        Money::from_dollars(81_000)
    );

    // Column B
    assert_eq!(money(&g, "ny.it112r.col_b.l1"), Money::from_dollars(80_000));
    assert_eq!(money(&g, "ny.it112r.col_b.l2"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it112r.col_b.l16"),
        Money::from_dollars(80_000)
    );
    assert_eq!(money(&g, "ny.it112r.col_b.l17"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it112r.col_b.l18"),
        Money::from_dollars(80_000)
    );
    assert_eq!(
        money(&g, "ny.it112r.col_b.l20"),
        Money::from_dollars(80_000)
    );
    assert_eq!(
        money(&g, "ny.it112r.col_b.l22"),
        Money::from_dollars(80_000)
    );

    // Verify Form IT-112-R Part 2: Lines 23–30
    assert_eq!(get_str(&g, "ny.it112r.l23"), Some("CT"));
    assert_eq!(money(&g, "ny.it112r.l24a"), Money::from_dollars(3_200));
    assert_eq!(money(&g, "ny.it112r.l24b"), Money::ZERO);
    assert_eq!(money(&g, "ny.it112r.l24"), Money::from_dollars(3_200));
    assert_eq!(money(&g, "ny.it112r.l25"), Money::from_dollars(3_851)); // Line 39 - Line 40

    // Line 26: 4-decimal limitation fraction ($80,000 / $81,000 = 0.9877)
    assert_eq!(
        g.get_value("ny.it112r.l26").as_rate(),
        Some(t4a_money::Rate::new(9877, 10_000))
    );

    // Line 27: limitation amount $3,851 * 0.9877 = $3,803.6327 -> $3,804
    assert_eq!(money(&g, "ny.it112r.l27"), Money::from_dollars(3_804));

    // Line 28: min(Line 24 $3,200, Line 27 $3,804) = $3,200
    assert_eq!(money(&g, "ny.it112r.l28"), Money::from_dollars(3_200));
    assert_eq!(money(&g, "ny.it112r.l29"), Money::ZERO);
    assert_eq!(money(&g, "ny.it112r.l30"), Money::from_dollars(3_200));

    // Verify Form IT-112-R Part 3: Lines 31–34
    assert_eq!(money(&g, "ny.it112r.l31"), Money::from_dollars(3_851));
    assert_eq!(money(&g, "ny.it112r.l32"), Money::ZERO);
    assert_eq!(money(&g, "ny.it112r.l33"), Money::from_dollars(3_851));
    assert_eq!(money(&g, "ny.it112r.l34"), Money::from_dollars(3_200));

    // Verify Form IT-112-R Part 4: Lines 35–37
    assert_eq!(money(&g, "ny.it112r.l35"), Money::from_dollars(3_500));
    assert_eq!(money(&g, "ny.it112r.l36"), Money::from_dollars(300)); // Overpayment $3,500 - $3,200
    assert_eq!(money(&g, "ny.it112r.l37"), Money::ZERO); // Balance due

    // Verify Form IT-201 Step 6–8: Line Transfers, Total Taxes, and Refund
    assert_eq!(money(&g, "ny.it201.l41"), Money::from_dollars(3_200)); // Transferred from IT-112-R Line 34
    assert_eq!(money(&g, "ny.it201.l42"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l43"), Money::from_dollars(3_200));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(651)); // $3,851 - $3,200
    assert_eq!(money(&g, "ny.it201.l45"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(651)); // Total NYS taxes
    assert_eq!(money(&g, "ny.it201.l58"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(651)); // Total taxes
    assert_eq!(money(&g, "ny.it201.l72"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l75"), Money::from_dollars(700)); // Estimated payments
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(700));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(49)); // Overpayment $700 - $651
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(49)); // Refund

    // Form required
    assert_eq!(NewYork2025.form_required("it201", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it112r", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it201att", &g), Some(false));
}

/// Test limitation capping when other state tax imposed exceeds NY limitation (Line 24 > Line 27).
#[test]
fn test_it112r_limitation_cap() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));

    g.set_value("us.f1040.l1z", dollars(80_000));
    g.set_value("us.f1040.l2b", dollars(1_000));
    g.set_value("us.f1040.l11b", dollars(81_000));

    g.set_value("ny.it201.l1", dollars(80_000));
    g.set_value("ny.it201.l2", dollars(1_000));

    g.set_value("ny.it112r.required", Value::Bool(true));
    g.set_value("ny.it112r.other_state", Value::Text("NJ".into()));
    g.set_value("ny.it112r.col_b.l1", dollars(80_000));
    // High other state tax: $5,000 imposed (exceeds Line 27 limitation of $3,804)
    g.set_value("ny.it112r.tax_paid_taxpayer", dollars(5_000));

    g.recompute_all();

    assert_eq!(money(&g, "ny.it112r.l24"), Money::from_dollars(5_000));
    assert_eq!(money(&g, "ny.it112r.l27"), Money::from_dollars(3_804));
    // Line 28 capped at Line 27 limitation $3,804
    assert_eq!(money(&g, "ny.it112r.l28"), Money::from_dollars(3_804));
    assert_eq!(money(&g, "ny.it112r.l34"), Money::from_dollars(3_804));
    assert_eq!(money(&g, "ny.it201.l41"), Money::from_dollars(3_804));
    // Net NYS tax on line 44: $3,851 - $3,804 = $47
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(47));
}

/// Test PTET paid on taxpayer behalf (Line 24b) combined with direct tax paid (Line 24a).
#[test]
fn test_it112r_ptet_combination() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    g.set_value("us.f1040.l1z", dollars(50_000));
    g.set_value("us.f1040.l11b", dollars(50_000));
    g.set_value("ny.it201.l1", dollars(50_000));

    g.set_value("ny.it112r.required", Value::Bool(true));
    g.set_value("ny.it112r.other_state", Value::Text("CT".into()));
    g.set_value("ny.it112r.col_b.l1", dollars(50_000));
    g.set_value("ny.it112r.tax_paid_taxpayer", dollars(1_200));
    g.set_value("ny.it112r.ptet_paid_entity", dollars(800));

    g.recompute_all();

    assert_eq!(money(&g, "ny.it112r.l24a"), Money::from_dollars(1_200));
    assert_eq!(money(&g, "ny.it112r.l24b"), Money::from_dollars(800));
    assert_eq!(money(&g, "ny.it112r.l24"), Money::from_dollars(2_000));
}

/// Test Part 4 balance due when prepayments are less than other state tax liability.
#[test]
fn test_it112r_part4_balance_due() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    g.set_value("us.f1040.l1z", dollars(60_000));
    g.set_value("us.f1040.l11b", dollars(60_000));
    g.set_value("ny.it201.l1", dollars(60_000));

    g.set_value("ny.it112r.required", Value::Bool(true));
    g.set_value("ny.it112r.other_state", Value::Text("MA".into()));
    g.set_value("ny.it112r.col_b.l1", dollars(60_000));
    g.set_value("ny.it112r.tax_paid_taxpayer", dollars(3_000));
    // Prepayments of $2,200 (less than $3,000 tax liability)
    g.set_value("ny.it112r.prepayments", dollars(2_200));

    g.recompute_all();

    assert_eq!(money(&g, "ny.it112r.l35"), Money::from_dollars(2_200));
    assert_eq!(money(&g, "ny.it112r.l36"), Money::ZERO); // Overpayment is 0
    assert_eq!(money(&g, "ny.it112r.l37"), Money::from_dollars(800)); // Balance due $3,000 - $2,200
}

/// Test Form IT-201-ATT summary transfers to Form IT-201 and IT-112-R.
#[test]
fn test_it201att_summary_transfers() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    g.set_value("us.f1040.l1z", dollars(80_000));
    g.set_value("us.f1040.l11b", dollars(80_000));
    g.set_value("ny.it201.l1", dollars(80_000));

    // Form IT-201-ATT summary inputs
    g.set_value("ny.it201att.l7", dollars(250)); // Nonrefundable credits -> Line 42
    g.set_value("ny.it201att.l10", dollars(150)); // NYC nonrefundable credits -> Line 53
    g.set_value("ny.it201att.l18", dollars(400)); // Other refundable credits -> Line 71
    g.set_value("ny.it201att.l21", dollars(300)); // Add-on taxes base -> IT-112-R Line 31
    g.set_value("ny.it201att.l30", dollars(300)); // Net other NYS taxes -> Line 45
    g.set_value("ny.it201att.l34", dollars(175)); // Other NYC taxes -> Line 51

    g.recompute_all();

    // Verify transfers to Form IT-201
    assert_eq!(money(&g, "ny.it201.l42"), Money::from_dollars(250));
    assert_eq!(money(&g, "ny.it201.l53"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201.l71"), Money::from_dollars(400));
    assert_eq!(money(&g, "ny.it201.l45"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it201.l51"), Money::from_dollars(175));

    // Verify IT-112-R Line 31 receives Line 21 tax base
    assert_eq!(
        money(&g, "ny.it112r.l31"),
        money(&g, "ny.it201.l39") + Money::from_dollars(300)
    );

    // Verify form_required for IT-201-ATT
    assert_eq!(NewYork2025.form_required("it201att", &g), Some(true));
}

/// Test diagnostics: state missing error, col_b exceeds col_a warning, and unsupported scopes.
#[test]
fn test_it112r_diagnostics_boundaries() {
    // 1. Missing other state postal code produces Error
    let mut g1 = init_ny_graph();
    g1.set_value("us.filing_status", Value::Enum("single".into()));
    g1.set_value("ny.filing_status", Value::Enum("single".into()));
    g1.set_value("ny.it112r.required", Value::Bool(true));
    g1.set_value("ny.it112r.tax_paid_taxpayer", dollars(1_000));
    // ny.it112r.other_state left empty
    g1.recompute_all();

    assert!(
        g1.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Error && d.message.contains("valid 2-letter state postal code")
        }),
        "should emit Error for missing other state postal code"
    );

    // 2. Column B exceeds Column A produces Warning
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("us.f1040.l1z", dollars(50_000));
    g2.set_value("us.f1040.l11b", dollars(50_000));
    g2.set_value("ny.it201.l1", dollars(50_000));
    g2.set_value("ny.it112r.required", Value::Bool(true));
    g2.set_value("ny.it112r.other_state", Value::Text("PA".into()));
    // Column B $60,000 exceeds Column A $50,000
    g2.set_value("ny.it112r.col_b.l1", dollars(60_000));
    g2.recompute_all();

    assert!(
        g2.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Warning
                && d.message.contains("Column B income exceeds Column A")
        }),
        "should emit Warning when Column B exceeds Column A"
    );
    // Fraction should be 1.2000
    assert_eq!(
        g2.get_value("ny.it112r.l26").as_rate(),
        Some(t4a_money::Rate::new(12, 10))
    );

    // 3. Form IT-112-C Canadian province credit produces Unsupported
    let mut g3 = init_ny_graph();
    g3.set_value("us.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.it112c.claimed", Value::Bool(true));
    g3.recompute_all();

    assert!(
        g3.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.message.contains("Canadian province credit")
        }),
        "should emit Unsupported for Form IT-112-C"
    );

    // 4. Dual residency apportionment produces Unsupported
    let mut g4 = init_ny_graph();
    g4.set_value("us.filing_status", Value::Enum("single".into()));
    g4.set_value("ny.filing_status", Value::Enum("single".into()));
    g4.set_value("ny.it112r.dual_residency", Value::Bool(true));
    g4.recompute_all();

    assert!(
        g4.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Unsupported && d.message.contains("Dual residency")
        }),
        "should emit Unsupported for dual residency"
    );
}

/// Test PDF field map loading for Form IT-112-R and Form IT-201-ATT.
#[test]
fn test_it112r_and_it201att_field_maps_valid() {
    let it112r_toml = include_str!("../../../forms/2025/it112r.fields.toml");
    let it112r_map =
        t4a_pdf::FieldMap::parse(it112r_toml).expect("it112r.fields.toml parses cleanly");
    assert_eq!(it112r_map.form, "it112r");
    assert_eq!(it112r_map.sequence, "112");
    assert!(
        it112r_map.fields.len() >= 60,
        "it112r has {} mapped fields",
        it112r_map.fields.len()
    );

    let it201att_toml = include_str!("../../../forms/2025/it201att.fields.toml");
    let it201att_map =
        t4a_pdf::FieldMap::parse(it201att_toml).expect("it201att.fields.toml parses cleanly");
    assert_eq!(it201att_map.form, "it201att");
    assert_eq!(it201att_map.sequence, "241");
    assert!(
        it201att_map.fields.len() >= 40,
        "it201att has {} mapped fields",
        it201att_map.fields.len()
    );
}

//! Scenario and integration tests for New York State TY2025 Form IT-360.1 & Form IT-201-ATT (NY-6B increment).
//!
//! Specification: `research/specs/2025/ny/it360_1-it201att.md`
//! Scenarios: `research/NY6-IT360-ATT-SCENARIOS-2025.md` (`NY6B-1` through `NY6B-4`)

use t4a_graph::{Graph, Severity, Value};
use t4a_money::{Money, Rate};
use t4a_ny_2025::it360_1::It360_1Params;
use t4a_ny_2025::{FilingStatus, NewYork2025};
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
    g.set_value("ny.extension_payment_it370", dollars(0));
    g.set_value("ny.estimated_payments_made", dollars(0));
    g.set_value("ny.prior_year_overpayment_applied", dollars(0));
    g.set_value("ny.refund.apply_to_529", dollars(0));
    g.set_value("ny.refund.apply_to_2026_estimated_tax", dollars(0));
    g.set_value("ny.sales_use_tax", dollars(0));
    g
}

// =================================================================================================
// 1. Parameter Integrity & Validation Tests
// =================================================================================================

#[test]
fn test_it360_1_params_load_and_deny_unknown_fields() {
    let params = It360_1Params::load();

    // Standard deduction proration table: 12 entries per filing status
    assert_eq!(params.standard_deduction.single.len(), 12);
    assert_eq!(params.standard_deduction.single_dependent.len(), 12);
    assert_eq!(params.standard_deduction.mfj.len(), 12);
    assert_eq!(params.standard_deduction.mfs.len(), 12);
    assert_eq!(params.standard_deduction.hoh.len(), 12);
    assert_eq!(params.standard_deduction.qss.len(), 12);

    // Verify row 6 (6 months) vs row 12 (full year)
    assert_eq!(
        params.lookup_standard_deduction(FilingStatus::Single, false, 6),
        Money::from_dollars(4_000)
    );
    assert_eq!(
        params.lookup_standard_deduction(FilingStatus::Single, false, 12),
        Money::from_dollars(8_000)
    );
    assert_eq!(
        params.lookup_standard_deduction(FilingStatus::Single, true, 6),
        Money::from_dollars(1_550)
    );
    assert_eq!(
        params.lookup_standard_deduction(FilingStatus::Mfj, false, 6),
        Money::from_dollars(8_025)
    );
    assert_eq!(
        params.lookup_standard_deduction(FilingStatus::Mfj, false, 12),
        Money::from_dollars(16_050)
    );
    assert_eq!(
        params.lookup_standard_deduction(FilingStatus::Hoh, false, 6),
        Money::from_dollars(5_600)
    );

    // Dependent exemption proration chart: 12 entries
    assert_eq!(params.dependent_exemption.months.len(), 12);
    assert_eq!(
        params.lookup_dependent_exemption(6),
        Money::from_dollars(500)
    );
    assert_eq!(
        params.lookup_dependent_exemption(12),
        Money::from_dollars(1_000)
    );

    // NYC Part-Year Tax Rates
    assert_eq!(
        params.compute_tax(FilingStatus::Single, Money::from_dollars(26_000)),
        Money::from_dollars(896)
    );

    // NYC Part-Year Household Credit
    assert_eq!(
        params.lookup_household_credit(
            FilingStatus::Single,
            Money::from_dollars(12_000),
            0,
            6,
            false
        ),
        Money::from_dollars(5) // (10 * 6) / 12 = 5
    );
    assert_eq!(
        params.lookup_household_credit(
            FilingStatus::Single,
            Money::from_dollars(60_000),
            0,
            6,
            false
        ),
        Money::ZERO
    );

    // NYC School Tax Credit Fixed Table 2: 12 entries
    assert_eq!(params.school_tax_credit_fixed.table2_single.len(), 12);
    assert_eq!(params.school_tax_credit_fixed.table2_mfj.len(), 12);
    assert_eq!(
        params.school_tax_credit_fixed.table2_single[5],
        Money::from_dollars(31) // month 6
    );
    assert_eq!(
        params.school_tax_credit_fixed.table2_single[11],
        Money::from_dollars(63) // month 12
    );
    assert_eq!(
        params.school_tax_credit_fixed.table2_mfj[5],
        Money::from_dollars(63) // month 6
    );
    assert_eq!(
        params.school_tax_credit_fixed.table2_mfj[11],
        Money::from_dollars(125) // month 12
    );

    // Yonkers resident surcharge rate: 16.75%
    assert_eq!(params.yonkers_resident.rate, Rate::new(1675, 10_000));

    // Verify deny_unknown_fields rejects rogue keys
    let bad_toml = r#"
        [standard_deduction]
        source = "test"
        single = []
        single_dependent = []
        mfj = []
        mfs = []
        hoh = []
        qss = []
        extra_rogue_key = 123
    "#;
    assert!(toml::from_str::<It360_1Params>(bad_toml).is_err());
}

// =================================================================================================
// 2. PDF Field Map Integrity Tests
// =================================================================================================

#[test]
fn test_it360_1_and_it201att_field_maps_valid() {
    let it360_1_toml = include_str!("../../../forms/2025/it360_1.fields.toml");
    let it360_1_map = FieldMap::parse(it360_1_toml).expect("it360_1.fields.toml parses cleanly");
    assert_eq!(it360_1_map.form, "it360_1");
    assert_eq!(it360_1_map.sequence, "360");
    assert_eq!(it360_1_map.source, "nys.blank.it360-1.2025");
    assert!(
        it360_1_map.fields.len() >= 100,
        "Form IT-360.1 has {} mapped fields",
        it360_1_map.fields.len()
    );

    let mapped_it360: std::collections::HashSet<_> =
        it360_1_map.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(mapped_it360.contains("ny.it360_1.l0.box_a"));
    assert!(mapped_it360.contains("ny.it360_1.l0.box_b"));
    assert!(mapped_it360.contains("ny.it360_1.l1.col_a"));
    assert!(mapped_it360.contains("ny.it360_1.l1.col_b"));
    assert!(mapped_it360.contains("ny.it360_1.l1.col_c"));
    assert!(mapped_it360.contains("ny.it360_1.l16.col_a"));
    assert!(mapped_it360.contains("ny.it360_1.l16.col_b"));
    assert!(mapped_it360.contains("ny.it360_1.l44"));
    assert!(mapped_it360.contains("ny.it360_1.l47"));
    assert!(mapped_it360.contains("ny.it360_1.l48"));
    assert!(mapped_it360.contains("ny.it360_1.l55"));
    assert!(mapped_it360.contains("ny.it360_1.l73.col1"));
    assert!(mapped_it360.contains("ny.it360_1.l74"));
    assert!(mapped_it360.contains("ny.it360_1.l77"));

    let it201att_toml = include_str!("../../../forms/2025/it201att.fields.toml");
    let it201att_map = FieldMap::parse(it201att_toml).expect("it201att.fields.toml parses cleanly");
    assert_eq!(it201att_map.form, "it201att");
    assert_eq!(it201att_map.sequence, "241");
    assert_eq!(it201att_map.source, "nys.blank.it201att.2025");
    assert!(
        it201att_map.fields.len() >= 100,
        "Form IT-201-ATT has {} mapped fields",
        it201att_map.fields.len()
    );

    let mapped_it201att: std::collections::HashSet<_> =
        it201att_map.fields.iter().map(|f| f.id.as_str()).collect();
    assert!(mapped_it201att.contains("ny.it201att.l0.conviction.no"));
    assert!(mapped_it201att.contains("ny.it201att.l5"));
    assert!(mapped_it201att.contains("ny.it201att.l7"));
    assert!(mapped_it201att.contains("ny.it201att.l8"));
    assert!(mapped_it201att.contains("ny.it201att.l10"));
    assert!(mapped_it201att.contains("ny.it201att.l15"));
    assert!(mapped_it201att.contains("ny.it201att.l18"));
    assert!(mapped_it201att.contains("ny.it201att.l20a.code"));
    assert!(mapped_it201att.contains("ny.it201att.l20a.amount"));
    assert!(mapped_it201att.contains("ny.it201att.l21"));
    assert!(mapped_it201att.contains("ny.it201att.l22"));
    assert!(mapped_it201att.contains("ny.it201att.l25"));
    assert!(mapped_it201att.contains("ny.it201att.l30"));
    assert!(mapped_it201att.contains("ny.it201att.l32"));
    assert!(mapped_it201att.contains("ny.it201att.l34"));
}

// =================================================================================================
// 3. Scenario NY6B-1: Single, 6 Months NYC / 6 Months Westchester
// =================================================================================================

#[test]
fn scenario_ny6b_1_single_part_year_nyc_resident() {
    let mut g = init_ny_graph(FilingStatus::Single);

    // Identity and residency facts
    g.set_value("ny.address.street", Value::Text("123 Main St".into()));
    g.set_value("ny.address.city", Value::Text("White Plains".into()));
    g.set_value("ny.address.zip", Value::Text("10601".into()));
    g.set_value("ny.county", Value::Text("Westchester".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("White Plains City SD".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("701".into()));

    // NYC residency items (Item E & Item F)
    g.set_value("ny.nyc_resident", Value::Enum("part_year".into()));
    g.set_value("ny.nyc.living_quarters", Value::Bool(true));
    g.set_value("ny.nyc.days_in_city", Value::Integer(181));
    g.set_value("ny.nyc.months", Value::Integer(6));
    g.set_value("ny.it201.item_f", Value::Integer(6));

    // Yonkers residency (Item D2)
    g.set_value("ny.yonkers_resident", Value::Enum("nonresident".into()));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));

    // Federal Form 1040 income amounts
    g.set_value("us.f1040.l1z", dollars(60_000));
    g.set_value("us.f1040.l11b", dollars(60_000));

    // Form W-2: Sophia Vance
    g.set_value("us.w2.0.box1", dollars(60_000));
    g.set_value("us.w2.0.box2", dollars(5_200));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(60_000));
    g.set_value("us.w2.0.box17", dollars(2_400));
    g.set_value("us.w2.0.box18", dollars(30_000));
    g.set_value("us.w2.0.box19", dollars(900));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    // Form IT-360.1 inputs
    g.set_value("ny.it360_1.required", Value::Bool(true));
    g.set_value("ny.it360_1.residency_change_box", Value::Text("nyc".into()));
    g.set_value("ny.it360_1.l0.box_a", Value::Bool(true));
    g.set_value("ny.it360_1.col_a.l1", dollars(60_000));
    g.set_value("ny.it360_1.col_b.l1", dollars(30_000));
    g.set_value("ny.it360_1.nyc_months", Value::Integer(6));

    g.recompute_all();

    // 1. Verify Form IT-360.1 Part 1 Allocation
    assert_eq!(g.get_value("ny.it360_1.box_a").as_bool(), Some(true));
    assert_eq!(
        money(&g, "ny.it360_1.l1.col_a"),
        Money::from_dollars(60_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l1.col_b"),
        Money::from_dollars(30_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l16.col_a"),
        Money::from_dollars(60_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l16.col_b"),
        Money::from_dollars(30_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l18.col_a"),
        Money::from_dollars(60_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l18.col_b"),
        Money::from_dollars(30_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l20.col_a"),
        Money::from_dollars(60_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l20.col_b"),
        Money::from_dollars(30_000)
    );

    // 2. Verify Form IT-360.1 Part 3 & 4 NYC Tax Computation
    assert_eq!(g.get_value("ny.it360_1.l39").as_integer(), Some(6));
    assert_eq!(money(&g, "ny.it360_1.l40"), Money::from_dollars(500));
    assert_eq!(g.get_value("ny.it360_1.l41").as_integer(), Some(0));
    assert_eq!(money(&g, "ny.it360_1.l42"), Money::ZERO);
    assert_eq!(money(&g, "ny.it360_1.l43"), Money::from_dollars(30_000));
    assert_eq!(money(&g, "ny.it360_1.l44"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it360_1.l45"), Money::from_dollars(26_000));
    assert_eq!(money(&g, "ny.it360_1.l46"), Money::ZERO);
    assert_eq!(money(&g, "ny.it360_1.l47"), Money::from_dollars(26_000));
    assert_eq!(money(&g, "ny.it360_1.l48"), Money::from_dollars(896));
    assert_eq!(money(&g, "ny.it360_1.l49"), Money::ZERO);
    assert_eq!(money(&g, "ny.it360_1.l50"), Money::from_dollars(896));
    assert_eq!(money(&g, "ny.it360_1.l55"), Money::from_dollars(896));

    // 3. Verify Form IT-201 Lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(52_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(2_697));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(2_697));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(2_697));
    assert_eq!(money(&g, "ny.it201.l50"), Money::from_dollars(896));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(896));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(896));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(3_593));
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(31));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(53));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_400));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(900));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_384));
    assert_eq!(money(&g, "ny.it201.l80"), Money::from_dollars(209));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        -Money::from_dollars(209)
    );

    // Form requirement & zero diagnostics
    assert_eq!(NewYork2025.form_required("it360_1", &g), Some(true));
    let diags = g.get_diagnostics();
    let errors_or_unsupported: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported)
        .collect();
    assert!(
        errors_or_unsupported.is_empty(),
        "Unexpected errors or unsupported diagnostics: {:?}",
        errors_or_unsupported
    );
}

// =================================================================================================
// 4. Scenario NY6B-2: MFJ, 8 Months Yonkers / 4 Months Poughkeepsie, 1 Child
// =================================================================================================

#[test]
fn scenario_ny6b_2_mfj_part_year_yonkers_resident() {
    let mut g = init_ny_graph(FilingStatus::Mfj);

    // Address and county
    g.set_value("ny.address.street", Value::Text("45 Academy St".into()));
    g.set_value("ny.address.city", Value::Text("Poughkeepsie".into()));
    g.set_value("ny.address.zip", Value::Text("12601".into()));
    g.set_value("ny.county", Value::Text("Dutchess".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("Poughkeepsie City SD".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("151".into()));

    // Yonkers residency (Item D2)
    g.set_value("ny.yonkers_resident", Value::Enum("part_year".into()));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(true));
    g.set_value("ny.yonkers.months_lived_taxpayer", Value::Integer(8));
    g.set_value("ny.yonkers.months_lived_spouse", Value::Integer(8));
    g.set_value("ny.yonkers.worked_in_yonkers", Value::Bool(false));

    // NYC residency (Item E)
    g.set_value("ny.nyc_resident", Value::Enum("nonresident".into()));
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));

    // Dependents & Empire State Child Credit
    g.set_value("ny.dependents.count", Value::Integer(1));
    g.set_value("ny.it201.item_h.count", Value::Integer(1));
    g.set_value("ny.it201.item_h", Value::Integer(1));
    g.set_value("us.dependents.count", Value::Integer(1));
    g.set_value("ny.empire_state_child_credit_it213", dollars(660));

    // Federal Form 1040 income amounts
    g.set_value("us.f1040.l1z", dollars(80_000));
    g.set_value("us.f1040.l11b", dollars(80_000));

    // Primary W-2: Marcus Reed
    g.set_value("us.w2.0.box1", dollars(50_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(50_000));
    g.set_value("us.w2.0.box17", dollars(1_800));
    g.set_value("us.w2.0.box18", dollars(30_000));
    g.set_value("us.w2.0.box19", dollars(150));
    g.set_value("us.w2.0.box20", Value::Text("YONKERS".into()));

    // Spouse W-2: Elena Reed
    g.set_value("us.w2.1.box1", dollars(30_000));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(30_000));
    g.set_value("us.w2.1.box17", dollars(900));
    g.set_value("us.w2.1.box18", dollars(20_000));
    g.set_value("us.w2.1.box19", dollars(100));
    g.set_value("us.w2.1.box20", Value::Text("YONKERS".into()));

    // Form IT-360.1 inputs
    g.set_value("ny.it360_1.required", Value::Bool(true));
    g.set_value(
        "ny.it360_1.residency_change_box",
        Value::Text("yonkers".into()),
    );
    g.set_value("ny.it360_1.l0.box_b", Value::Bool(true));
    g.set_value("ny.it360_1.col_a.l1", dollars(80_000));
    g.set_value("ny.it360_1.col_c.l1", dollars(50_000));
    g.set_value("ny.it360_1.yonkers_months", Value::Integer(8));

    g.recompute_all();

    // 1. Verify Form IT-201 State Base
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(80_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(80_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(80_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(63_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(62_950));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(3_131));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(3_131));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(3_131));
    assert_eq!(money(&g, "ny.it201.l63"), Money::from_dollars(660));

    // 2. Verify Form IT-360.1 Part 5 Surcharge Allocation
    assert_eq!(g.get_value("ny.it360_1.box_b").as_bool(), Some(true));
    assert_eq!(
        money(&g, "ny.it360_1.l1.col_a"),
        Money::from_dollars(80_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l1.col_c"),
        Money::from_dollars(50_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l16.col_a"),
        Money::from_dollars(80_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l16.col_c"),
        Money::from_dollars(50_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l20.col_a"),
        Money::from_dollars(80_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l20.col_c"),
        Money::from_dollars(50_000)
    );
    assert_eq!(money(&g, "ny.it360_1.l56"), Money::from_dollars(3_131));
    assert_eq!(money(&g, "ny.it360_1.l57"), Money::from_dollars(660));
    assert_eq!(money(&g, "ny.it360_1.l64"), Money::from_dollars(660));
    assert_eq!(money(&g, "ny.it360_1.l65"), Money::from_dollars(2_471));
    assert_eq!(
        g.get_value("ny.it360_1.l73").as_rate(),
        Some(Rate::new(6250, 10_000))
    );
    assert_eq!(money(&g, "ny.it360_1.l74"), Money::from_dollars(1_544));
    assert_eq!(
        g.get_value("ny.it360_1.l76").as_rate(),
        Some(Rate::new(1675, 10_000))
    );
    assert_eq!(money(&g, "ny.it360_1.l77"), Money::from_dollars(259));

    // 3. Verify Form IT-201 Final Reconciliation
    assert_eq!(money(&g, "ny.it201.l57"), Money::from_dollars(259));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(259));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(3_390));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_700));
    assert_eq!(money(&g, "ny.it201.l74"), Money::from_dollars(250));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_610));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(220));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(220));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(220)
    );

    // Form requirement & zero diagnostics
    assert_eq!(NewYork2025.form_required("it360_1", &g), Some(true));
    let diags = g.get_diagnostics();
    let errors_or_unsupported: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported)
        .collect();
    assert!(
        errors_or_unsupported.is_empty(),
        "Unexpected errors or unsupported diagnostics: {:?}",
        errors_or_unsupported
    );
}

// =================================================================================================
// 5. Scenario NY6B-3: Single, Yonkers Part-Year Resident & Nonresident Worker
// =================================================================================================

#[test]
fn scenario_ny6b_3_single_yonkers_part_year_and_nonresident_worker() {
    let mut g = init_ny_graph(FilingStatus::Single);

    // Address and county
    g.set_value("ny.address.street", Value::Text("200 Gramatan Ave".into()));
    g.set_value("ny.address.city", Value::Text("Mount Vernon".into()));
    g.set_value("ny.address.zip", Value::Text("10550".into()));
    g.set_value("ny.county", Value::Text("Westchester".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("Mount Vernon City SD".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("410".into()));

    // Yonkers residency & nonresident work (Item D2)
    g.set_value("ny.yonkers_resident", Value::Enum("part_year".into()));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(true));
    g.set_value("ny.yonkers.months_lived_taxpayer", Value::Integer(6));
    g.set_value("ny.yonkers.worked_in_yonkers", Value::Bool(true));

    // NYC residency (Item E)
    g.set_value("ny.nyc_resident", Value::Enum("nonresident".into()));
    g.set_value("ny.nyc.living_quarters", Value::Bool(false));

    // Federal Form 1040 income amounts
    g.set_value("us.f1040.l1z", dollars(70_000));
    g.set_value("us.f1040.l11b", dollars(70_000));

    // Form W-2: Julian Hayes
    g.set_value("us.w2.0.box1", dollars(70_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(70_000));
    g.set_value("us.w2.0.box17", dollars(2_800));
    g.set_value("us.w2.0.box18", dollars(70_000));
    g.set_value("us.w2.0.box19", dollars(450));
    g.set_value("us.w2.0.box20", Value::Text("YONKERS".into()));

    // Form IT-360.1 inputs
    g.set_value("ny.it360_1.required", Value::Bool(true));
    g.set_value(
        "ny.it360_1.residency_change_box",
        Value::Text("yonkers".into()),
    );
    g.set_value("ny.it360_1.l0.box_b", Value::Bool(true));
    g.set_value("ny.it360_1.col_a.l1", dollars(70_000));
    g.set_value("ny.it360_1.col_c.l1", dollars(35_000));
    g.set_value("ny.it360_1.yonkers_months", Value::Integer(6));

    // Form Y-203 inputs
    g.set_value("ny.y203.wages", dollars(35_000));
    g.set_value("ny.y203.months_nonresident", Value::Integer(6));

    g.recompute_all();

    // 1. Verify Form IT-201 State Base
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(70_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(70_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(62_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(3_247));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(3_247));

    // 2. Verify Form IT-360.1 Part 5 Surcharge
    assert_eq!(g.get_value("ny.it360_1.box_b").as_bool(), Some(true));
    assert_eq!(
        money(&g, "ny.it360_1.l20.col_a"),
        Money::from_dollars(70_000)
    );
    assert_eq!(
        money(&g, "ny.it360_1.l20.col_c"),
        Money::from_dollars(35_000)
    );
    assert_eq!(money(&g, "ny.it360_1.l56"), Money::from_dollars(3_247));
    assert_eq!(money(&g, "ny.it360_1.l65"), Money::from_dollars(3_247));
    assert_eq!(
        g.get_value("ny.it360_1.l73").as_rate(),
        Some(Rate::new(5000, 10_000))
    );
    assert_eq!(money(&g, "ny.it360_1.l74"), Money::from_dollars(1_624));
    assert_eq!(money(&g, "ny.it360_1.l77"), Money::from_dollars(272));

    // 3. Verify Form Y-203 Nonresident Earnings Tax
    assert_eq!(money(&g, "ny.y203.l1"), Money::from_dollars(35_000));
    assert_eq!(money(&g, "ny.y203.l3b"), Money::from_dollars(35_000));
    assert_eq!(money(&g, "ny.y203.l4"), Money::ZERO);
    assert_eq!(money(&g, "ny.y203.l5"), Money::from_dollars(35_000));
    assert_eq!(money(&g, "ny.y203.l6"), Money::from_dollars(175));

    // 4. Verify Form IT-201 Final Reconciliation
    assert_eq!(money(&g, "ny.it201.l56"), Money::from_dollars(175));
    assert_eq!(money(&g, "ny.it201.l57"), Money::from_dollars(272));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(447));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(3_694));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_800));
    assert_eq!(money(&g, "ny.it201.l74"), Money::from_dollars(450));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_250));
    assert_eq!(money(&g, "ny.it201.l80"), Money::from_dollars(444));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        -Money::from_dollars(444)
    );

    // Form requirements & zero diagnostics
    assert_eq!(NewYork2025.form_required("it360_1", &g), Some(true));
    assert_eq!(NewYork2025.form_required("y203", &g), Some(true));
    let diags = g.get_diagnostics();
    let errors_or_unsupported: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported)
        .collect();
    assert!(
        errors_or_unsupported.is_empty(),
        "Unexpected errors or unsupported diagnostics: {:?}",
        errors_or_unsupported
    );
}

// =================================================================================================
// 6. Scenario NY6B-4: Single, Full-Year NYC Resident, Form IT-201-ATT All Parts
// =================================================================================================

#[test]
fn scenario_ny6b_4_single_full_year_nyc_resident_it201att_all_parts() {
    let mut g = init_ny_graph(FilingStatus::Single);

    // Address and county
    g.set_value("ny.address.street", Value::Text("500 West 42nd St".into()));
    g.set_value("ny.address.city", Value::Text("New York".into()));
    g.set_value("ny.address.zip", Value::Text("10036".into()));
    g.set_value("ny.county", Value::Text("New York".into()));
    g.set_value(
        "ny.school_district.name",
        Value::Text("NYC Central Office".into()),
    );
    g.set_value("ny.school_district.code", Value::Text("339".into()));

    // NYC residency items (full-year NYC)
    g.set_value("ny.nyc_resident", Value::Enum("full_year".into()));
    g.set_value("ny.nyc.full_year_resident", Value::Bool(true));
    g.set_value("ny.nyc.months", Value::Integer(12));
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(12));
    g.set_value("ny.it201.item_f", Value::Integer(12));

    // Yonkers residency (Item D2)
    g.set_value("ny.yonkers_resident", Value::Enum("nonresident".into()));
    g.set_value("ny.yonkers.living_quarters", Value::Bool(false));

    // Federal Form 1040 income amounts
    g.set_value("us.f1040.l1z", dollars(85_000));
    g.set_value("us.f1040.l11b", dollars(85_000));

    // Form W-2: Chloe Bennett
    g.set_value("us.w2.0.box1", dollars(85_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(85_000));
    g.set_value("us.w2.0.box17", dollars(4_200));
    g.set_value("us.w2.0.box18", dollars(85_000));
    g.set_value("us.w2.0.box19", dollars(2_800));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    // Form IT-201-ATT Inputs
    g.set_value("ny.it201att.line_a.no", Value::Bool(true));
    g.set_value("ny.it201att.l5", dollars(500)); // Section B: Solar energy system credit
    g.set_value("ny.it201att.l8", dollars(200)); // Section C: NYC resident UBT credit
    g.set_value("ny.it201att.l15", dollars(300)); // Section D: NYS claim of right credit
    g.set_value(
        "ny.it201att.l20a.code",
        Value::Text("101".into()), // Code 101: Solar recapture
    );
    g.set_value("ny.it201att.l20a.amount", dollars(150));
    g.set_value("ny.it201att.l32", dollars(100)); // Part 3: NYC separate lump-sum tax

    g.recompute_all();

    // 1. Verify Form IT-201-ATT Derivations
    assert_eq!(money(&g, "ny.it201att.l5"), Money::from_dollars(500));
    assert_eq!(money(&g, "ny.it201att.l7"), Money::from_dollars(500));
    assert_eq!(money(&g, "ny.it201att.l8"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it201att.l10"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it201att.l15"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it201att.l18"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it201att.l20"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201att.l21"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201att.l22"), Money::from_dollars(500));
    assert_eq!(money(&g, "ny.it201att.l23"), Money::from_dollars(4_071));
    assert_eq!(money(&g, "ny.it201att.l24"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201att.l25"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201att.l30"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201att.l32"), Money::from_dollars(100));
    assert_eq!(money(&g, "ny.it201att.l34"), Money::from_dollars(100));

    // 2. Verify Form IT-201 State Base
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(77_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(4_071));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l42"), Money::from_dollars(500));
    assert_eq!(money(&g, "ny.it201.l43"), Money::from_dollars(500));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(3_571));
    assert_eq!(money(&g, "ny.it201.l45"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(3_721));

    // 3. Verify Form IT-201 NYC Base
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(77_000));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(2_860));
    assert_eq!(money(&g, "ny.it201.l48"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(2_860));
    assert_eq!(money(&g, "ny.it201.l51"), Money::from_dollars(100));
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(2_960));
    assert_eq!(money(&g, "ny.it201.l53"), Money::from_dollars(200));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(2_760));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(2_760));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(6_481));
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(63));
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(169));
    assert_eq!(money(&g, "ny.it201.l71"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(4_200));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(2_800));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(7_532));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(1_051));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(1_051));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(1_051)
    );

    // Form requirement & zero diagnostics
    assert_eq!(NewYork2025.form_required("it201att", &g), Some(true));
    let diags = g.get_diagnostics();
    let errors_or_unsupported: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error || d.severity == Severity::Unsupported)
        .collect();
    assert!(
        errors_or_unsupported.is_empty(),
        "Unexpected errors or unsupported diagnostics: {:?}",
        errors_or_unsupported
    );
}

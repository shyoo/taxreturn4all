//! Scenario and integration tests for New York State TY2025 Form IT-196 (NY-4 increment).
//!
//! Verifies:
//! - Hand-derived scenarios NM1, NM2, and NM3 from `research/NY4-ITEMIZED-MODS-SCENARIOS-2025.md`.
//! - 10% medical floor (lines 3, 4) and 2% miscellaneous floor (lines 27, 28) + Addition K disallowed union dues addback (line 44).
//! - Worksheet 4 ($475k–$525k NYAGI), flat 50% ($525k–$1M NYAGI) on Line 46, and >$10M 25% charitable gifts limitation on Line 47.
//! - Married Filing Separately spouse itemizes rule (`ny.mfs_spouse_itemizes = true`).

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

fn get_bool(g: &Graph, id: &str) -> bool {
    g.get_value(id).as_bool().unwrap_or(false)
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

#[test]
fn scenario_nm1_mfj_itemized_no_phaseout() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.deduction_choice", Value::Enum("itemized".into()));

    // Federal income lines
    g.set_value("us.f1040.l1z", dollars(180_000));
    g.set_value("us.f1040.l11b", dollars(180_000));

    // Taxpayer W-2 (Empire Tech Solutions LLC)
    g.set_value("us.w2.0.box1", dollars(100_000));
    g.set_value("us.w2.0.box2", dollars(9_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(100_000));
    g.set_value("us.w2.0.box17", dollars(5_000));

    // Spouse W-2 (Capital Region Health Inc.)
    g.set_value("us.w2.1.box1", dollars(80_000));
    g.set_value("us.w2.1.box2", dollars(7_200));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(80_000));
    g.set_value("us.w2.1.box17", dollars(4_500));

    // Form IT-196 deduction inputs
    g.set_value("ny.it196.l5.tax_type", Value::Enum("income_tax".into()));
    g.set_value("ny.it196.l5", dollars(9_500));
    g.set_value("ny.it196.l6", dollars(18_000));
    g.set_value("ny.it196.l10", dollars(16_000));
    g.set_value("ny.it196.l16", dollars(6_000));

    g.recompute_all();

    // Verify zero Error and zero Unsupported diagnostics
    let diags = g.get_diagnostics();
    let errors: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    let unsupp: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Unsupported)
        .collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    assert!(unsupp.is_empty(), "unexpected unsupported: {unsupp:?}");

    // Form IT-196 Line-by-Line verification
    assert_eq!(money(&g, "ny.it196.l1"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l2"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it196.l3"), Money::from_dollars(18_000));
    assert_eq!(money(&g, "ny.it196.l4"), Money::from_dollars(0));
    assert!(get_bool(&g, "ny.it196.l5.box_5a"));
    assert!(!get_bool(&g, "ny.it196.l5.box_5b"));
    assert_eq!(money(&g, "ny.it196.l5"), Money::from_dollars(9_500));
    assert_eq!(money(&g, "ny.it196.l6"), Money::from_dollars(18_000));
    assert_eq!(money(&g, "ny.it196.l7"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l8"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l9"), Money::from_dollars(27_500));
    assert_eq!(money(&g, "ny.it196.l10"), Money::from_dollars(16_000));
    assert_eq!(money(&g, "ny.it196.l11"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l12"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l14"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l15"), Money::from_dollars(16_000));
    assert_eq!(money(&g, "ny.it196.l16"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it196.l16a"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l16b"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l17"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l18"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l19"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it196.l20"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l25"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l26"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it196.l27"), Money::from_dollars(3_600));
    assert_eq!(money(&g, "ny.it196.l28"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l39"), Money::from_dollars(0));
    assert!(!get_bool(&g, "ny.it196.fagi_over_204400"));
    assert!(!get_bool(&g, "ny.it196.l0.fagi_over_204400.yes"));
    assert!(get_bool(&g, "ny.it196.l0.fagi_over_204400.no"));
    assert_eq!(money(&g, "ny.it196.l40"), Money::from_dollars(49_500));
    assert_eq!(money(&g, "ny.it196.l41"), Money::from_dollars(9_500));
    assert_eq!(money(&g, "ny.it196.l42"), Money::from_dollars(40_000));
    assert_eq!(money(&g, "ny.it196.l43"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l44"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l45"), Money::from_dollars(40_000));
    assert_eq!(money(&g, "ny.it196.l46"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l47"), Money::from_dollars(40_000));
    assert_eq!(money(&g, "ny.it196.l48"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l49"), Money::from_dollars(40_000));

    // Form IT-201 Line-by-Line verification
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it201.l18"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it201.l32"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(180_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(40_000));
    assert!(!get_bool(&g, "ny.it201.l34.standard"));
    assert!(get_bool(&g, "ny.it201.l34.itemized"));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(7_700));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(7_700));
    assert_eq!(money(&g, "ny.it201.l59"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(7_700));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(9_500));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(9_500));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(1_800));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(1_800));
}

#[test]
fn scenario_nm2_single_nyc_worksheet_3_25_pct_phaseout() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.deduction_choice", Value::Enum("itemized".into()));

    // NYC full-year residency
    g.set_value("ny.nyc.full_year_resident", Value::Bool(true));
    g.set_value("ny.nyc_resident", Value::Enum("full_year".into()));
    g.set_value("ny.nyc.months", Value::Integer(12));
    g.set_value("ny.nyc.months_lived_taxpayer", Value::Integer(12));

    // Federal income lines
    g.set_value("us.f1040.l1z", dollars(320_000));
    g.set_value("us.f1040.l11b", dollars(320_000));

    // Form W-2 (Manhattan Financial Advisory LLC)
    g.set_value("us.w2.0.box1", dollars(320_000));
    g.set_value("us.w2.0.box2", dollars(58_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(320_000));
    g.set_value("us.w2.0.box17", dollars(19_500));
    g.set_value("us.w2.0.box18", dollars(320_000));
    g.set_value("us.w2.0.box19", dollars(11_500));
    g.set_value("us.w2.0.box20", Value::Text("NYC".into()));

    // Form IT-196 deduction inputs
    g.set_value("ny.it196.l5.tax_type", Value::Enum("income_tax".into()));
    g.set_value("ny.it196.l5", dollars(20_000));
    g.set_value("ny.it196.l6", dollars(12_000));
    g.set_value("ny.it196.l10", dollars(18_000));
    g.set_value("ny.it196.l16", dollars(8_000));

    g.recompute_all();

    // Verify zero Error and zero Unsupported diagnostics
    let diags = g.get_diagnostics();
    let errors: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    let unsupp: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Unsupported)
        .collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    assert!(unsupp.is_empty(), "unexpected unsupported: {unsupp:?}");

    // Form IT-196 Line-by-Line verification
    assert_eq!(money(&g, "ny.it196.l1"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l2"), Money::from_dollars(320_000));
    assert_eq!(money(&g, "ny.it196.l3"), Money::from_dollars(32_000));
    assert_eq!(money(&g, "ny.it196.l4"), Money::from_dollars(0));
    assert!(get_bool(&g, "ny.it196.l5.box_5a"));
    assert!(!get_bool(&g, "ny.it196.l5.box_5b"));
    assert_eq!(money(&g, "ny.it196.l5"), Money::from_dollars(20_000));
    assert_eq!(money(&g, "ny.it196.l6"), Money::from_dollars(12_000));
    assert_eq!(money(&g, "ny.it196.l7"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l8"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l9"), Money::from_dollars(32_000));
    assert_eq!(money(&g, "ny.it196.l10"), Money::from_dollars(18_000));
    assert_eq!(money(&g, "ny.it196.l15"), Money::from_dollars(18_000));
    assert_eq!(money(&g, "ny.it196.l16"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it196.l19"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it196.l20"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l25"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l26"), Money::from_dollars(320_000));
    assert_eq!(money(&g, "ny.it196.l27"), Money::from_dollars(6_400));
    assert_eq!(money(&g, "ny.it196.l28"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l39"), Money::from_dollars(0));
    assert!(get_bool(&g, "ny.it196.fagi_over_204400"));
    assert!(get_bool(&g, "ny.it196.l0.fagi_over_204400.yes"));
    assert!(!get_bool(&g, "ny.it196.l0.fagi_over_204400.no"));
    assert_eq!(money(&g, "ny.it196.l40"), Money::from_dollars(58_000));
    assert_eq!(money(&g, "ny.it196.l41"), Money::from_dollars(20_000));
    assert_eq!(money(&g, "ny.it196.l42"), Money::from_dollars(38_000));
    assert_eq!(money(&g, "ny.it196.l43"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l44"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l45"), Money::from_dollars(38_000));
    assert_eq!(money(&g, "ny.it196.l46"), Money::from_dollars(9_500));
    assert_eq!(money(&g, "ny.it196.l47"), Money::from_dollars(28_500));
    assert_eq!(money(&g, "ny.it196.l48"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l49"), Money::from_dollars(28_500));

    // Form IT-201 Line-by-Line verification
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(320_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(320_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(320_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(28_500));
    assert!(!get_bool(&g, "ny.it201.l34.standard"));
    assert!(get_bool(&g, "ny.it201.l34.itemized"));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(291_500));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(291_500));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(291_500));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(19_968));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(19_968));
    assert_eq!(money(&g, "ny.it201.l47"), Money::from_dollars(291_500));
    assert_eq!(money(&g, "ny.it201.l47a"), Money::from_dollars(11_174));
    assert_eq!(money(&g, "ny.it201.l48"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l49"), Money::from_dollars(11_174));
    assert_eq!(money(&g, "ny.it201.l52"), Money::from_dollars(11_174));
    assert_eq!(money(&g, "ny.it201.l54"), Money::from_dollars(11_174));
    assert_eq!(money(&g, "ny.it201.l58"), Money::from_dollars(11_174));
    assert_eq!(money(&g, "ny.it201.l59"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(31_142));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(31_142));
    assert_eq!(money(&g, "ny.it201.l69"), Money::from_dollars(0));
    // NYC School Tax Credit (rate reduction) on l69a: ceiling is $500k, so single with taxable income
    // $291,500 gets $21 + 0.228% * ($291,500 - $12,000) = $21 + $637.26 = $658.26 -> $658.
    assert_eq!(money(&g, "ny.it201.l69a"), Money::from_dollars(658));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(19_500));
    assert_eq!(money(&g, "ny.it201.l73"), Money::from_dollars(11_500));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(31_658));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(516));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(516));
    assert_eq!(money(&g, "ny.it201.l80"), Money::from_dollars(0));
}

#[test]
fn scenario_nm3_mfj_millionaire_pease_charity_limit() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.deduction_choice", Value::Enum("itemized".into()));

    // Federal income lines
    g.set_value("us.f1040.l1z", dollars(1_500_000));
    g.set_value("us.f1040.l11b", dollars(1_500_000));

    // Form W-2 (Hudson Executive Management LLC)
    g.set_value("us.w2.0.box1", dollars(1_500_000));
    g.set_value("us.w2.0.box2", dollars(420_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(1_500_000));
    g.set_value("us.w2.0.box17", dollars(105_000));

    // Form IT-196 deduction inputs
    g.set_value("ny.it196.l5.tax_type", Value::Enum("income_tax".into()));
    g.set_value("ny.it196.l5", dollars(95_000));
    g.set_value("ny.it196.l6", dollars(60_000));
    g.set_value("ny.it196.l10", dollars(40_000));
    g.set_value("ny.it196.l16", dollars(50_000));

    g.recompute_all();

    // Verify zero Error and zero Unsupported diagnostics
    let diags = g.get_diagnostics();
    let errors: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    let unsupp: Vec<_> = diags
        .iter()
        .filter(|d| d.severity == Severity::Unsupported)
        .collect();
    assert!(errors.is_empty(), "unexpected errors: {errors:?}");
    assert!(unsupp.is_empty(), "unexpected unsupported: {unsupp:?}");

    // Form IT-196 Line-by-Line verification
    assert_eq!(money(&g, "ny.it196.l1"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l2"), Money::from_dollars(1_500_000));
    assert_eq!(money(&g, "ny.it196.l3"), Money::from_dollars(150_000));
    assert_eq!(money(&g, "ny.it196.l4"), Money::from_dollars(0));
    assert!(get_bool(&g, "ny.it196.l5.box_5a"));
    assert!(!get_bool(&g, "ny.it196.l5.box_5b"));
    assert_eq!(money(&g, "ny.it196.l5"), Money::from_dollars(95_000));
    assert_eq!(money(&g, "ny.it196.l6"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ny.it196.l7"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l8"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l9"), Money::from_dollars(155_000));
    assert_eq!(money(&g, "ny.it196.l10"), Money::from_dollars(40_000));
    assert_eq!(money(&g, "ny.it196.l15"), Money::from_dollars(40_000));
    assert_eq!(money(&g, "ny.it196.l16"), Money::from_dollars(50_000));
    assert_eq!(money(&g, "ny.it196.l19"), Money::from_dollars(50_000));
    assert_eq!(money(&g, "ny.it196.l20"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l25"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l26"), Money::from_dollars(1_500_000));
    assert_eq!(money(&g, "ny.it196.l27"), Money::from_dollars(30_000));
    assert_eq!(money(&g, "ny.it196.l28"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l39"), Money::from_dollars(0));
    assert!(get_bool(&g, "ny.it196.fagi_over_204400"));
    assert!(get_bool(&g, "ny.it196.l0.fagi_over_204400.yes"));
    assert!(!get_bool(&g, "ny.it196.l0.fagi_over_204400.no"));

    // Line 40 Pease Worksheet verification
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l1"),
        Money::from_dollars(245_000)
    );
    assert_eq!(money(&g, "ny.it196.ws_l40.l2"), Money::from_dollars(0));
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l3"),
        Money::from_dollars(245_000)
    );
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l4"),
        Money::from_dollars(196_000)
    );
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l5"),
        Money::from_dollars(1_500_000)
    );
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l6"),
        Money::from_dollars(408_850)
    );
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l7"),
        Money::from_dollars(1_091_150)
    );
    assert_eq!(money(&g, "ny.it196.ws_l40.l8"), Money::from_dollars(32_735));
    assert_eq!(money(&g, "ny.it196.ws_l40.l9"), Money::from_dollars(32_735));
    assert_eq!(
        money(&g, "ny.it196.ws_l40.l10"),
        Money::from_dollars(212_265)
    );
    assert_eq!(money(&g, "ny.it196.l40"), Money::from_dollars(212_265));

    // Worksheet 2 Subtractions & final deductions
    assert_eq!(money(&g, "ny.it196.l41"), Money::from_dollars(82_308));
    assert_eq!(money(&g, "ny.it196.l42"), Money::from_dollars(129_957));
    assert_eq!(money(&g, "ny.it196.l43"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l44"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l45"), Money::from_dollars(129_957));
    assert_eq!(money(&g, "ny.it196.l46"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l47"), Money::from_dollars(25_000));
    assert_eq!(money(&g, "ny.it196.l48"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it196.l49"), Money::from_dollars(25_000));

    // Form IT-201 Line-by-Line verification
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(1_500_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(1_500_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(1_500_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(25_000));
    assert!(!get_bool(&g, "ny.it201.l34.standard"));
    assert!(get_bool(&g, "ny.it201.l34.itemized"));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(1_475_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(1_475_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(1_475_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(101_037));
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(101_037));
    assert_eq!(money(&g, "ny.it201.l59"), Money::from_dollars(0));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(101_037));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(105_000));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(105_000));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(3_963));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(3_963));
}

#[test]
fn test_medical_misc_floors_and_union_dues_addback() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.deduction_choice", Value::Enum("itemized".into()));

    // FAGI = $100,000
    g.set_value("us.f1040.l1z", dollars(100_000));
    g.set_value("us.f1040.l11b", dollars(100_000));

    // 10% Medical floor test:
    // Medical expenses = $15,000; 10% floor on $100k = $10,000; allowable = $5,000
    g.set_value("ny.it196.l1", dollars(15_000));

    // 2% Misc floor test with partial disallowance:
    // Union dues = $3,000, education = $1,000, tax prep = $500, other = $500 -> total = $5,000
    // 2% floor on $100k = $2,000; allowable misc = $3,000 (Line 28)
    g.set_value("ny.it196.l21", dollars(3_000));
    g.set_value("ny.it196.union_dues", dollars(3_000));
    g.set_value("ny.it196.l22", dollars(1_000));
    g.set_value("ny.it196.l23", dollars(500));
    g.set_value("ny.it196.l24", dollars(500));

    g.recompute_all();

    // Verify medical floor
    assert_eq!(money(&g, "ny.it196.l2"), Money::from_dollars(100_000));
    assert_eq!(money(&g, "ny.it196.l3"), Money::from_dollars(10_000));
    assert_eq!(money(&g, "ny.it196.l4"), Money::from_dollars(5_000));

    // Verify 2% misc floor
    assert_eq!(money(&g, "ny.it196.l25"), Money::from_dollars(5_000));
    assert_eq!(money(&g, "ny.it196.l26"), Money::from_dollars(100_000));
    assert_eq!(money(&g, "ny.it196.l27"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it196.l28"), Money::from_dollars(3_000));

    // Addition K:
    // Allowed ratio = 3000 / 5000 = 0.6000
    // Disallowed ratio = 1 - 0.6000 = 0.4000
    // Disallowed union dues addback on Line 44 = $3,000 * 0.4000 = $1,200
    assert_eq!(money(&g, "ny.it196.l44"), Money::from_dollars(1_200));

    // Now test 2% misc floor with FULL disallowance (Line 28 = $0):
    // Total misc = $1,500 < $2,000 floor; union dues = $1,500
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.deduction_choice", Value::Enum("itemized".into()));
    g2.set_value("us.f1040.l1z", dollars(100_000));
    g2.set_value("us.f1040.l11b", dollars(100_000));
    g2.set_value("ny.it196.l21", dollars(1_500));
    g2.set_value("ny.it196.union_dues", dollars(1_500));

    g2.recompute_all();

    assert_eq!(money(&g2, "ny.it196.l25"), Money::from_dollars(1_500));
    assert_eq!(money(&g2, "ny.it196.l27"), Money::from_dollars(2_000));
    assert_eq!(money(&g2, "ny.it196.l28"), Money::from_dollars(0));
    // When Line 28 = $0, full union dues ($1,500) is added back on Line 44
    assert_eq!(money(&g2, "ny.it196.l44"), Money::from_dollars(1_500));
}

#[test]
fn test_worksheet_4_flat_50_and_tier2_millionaire() {
    // 1. Worksheet 4 ($475k to $525k NYAGI):
    // Single filer, NYAGI = $500,000. Line 45 = $40,000.
    // Excess = $500k - $475k = $25,000. Factor = 25000 / 50000 = 0.5000.
    // 25% of Line 45 = $10,000. Additional reduction = 0.5000 * $10,000 = $5,000.
    // Total Line 46 reduction = $10,000 + $5,000 = $15,000. Line 47 = $40,000 - $15,000 = $25,000.
    let mut g1 = init_ny_graph();
    g1.set_value("us.filing_status", Value::Enum("single".into()));
    g1.set_value("ny.filing_status", Value::Enum("single".into()));
    g1.set_value("ny.deduction_choice", Value::Enum("itemized".into()));
    g1.set_value("us.f1040.l1z", dollars(500_000));
    g1.set_value("us.f1040.l11b", dollars(500_000));
    g1.set_value("ny.it196.l14", dollars(40_000)); // Investment interest (protected from Pease limit) gives Line 40/45 = $40,000

    g1.recompute_all();

    assert_eq!(money(&g1, "ny.it201.l33"), Money::from_dollars(500_000));
    assert_eq!(money(&g1, "ny.it196.l45"), Money::from_dollars(40_000));
    assert_eq!(money(&g1, "ny.it196.l46"), Money::from_dollars(15_000));
    assert_eq!(money(&g1, "ny.it196.l47"), Money::from_dollars(25_000));

    // 2. Flat 50% ($525k to $1,000,000 NYAGI):
    // Single filer, NYAGI = $700,000. Line 45 = $40,000.
    // Line 46 = 50% of Line 45 = $20,000. Line 47 = $40,000 - $20,000 = $20,000.
    let mut g2 = init_ny_graph();
    g2.set_value("us.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.filing_status", Value::Enum("single".into()));
    g2.set_value("ny.deduction_choice", Value::Enum("itemized".into()));
    g2.set_value("us.f1040.l1z", dollars(700_000));
    g2.set_value("us.f1040.l11b", dollars(700_000));
    g2.set_value("ny.it196.l14", dollars(40_000)); // Investment interest gives Line 40/45 = $40,000

    g2.recompute_all();

    assert_eq!(money(&g2, "ny.it201.l33"), Money::from_dollars(700_000));
    assert_eq!(money(&g2, "ny.it196.l45"), Money::from_dollars(40_000));
    assert_eq!(money(&g2, "ny.it196.l46"), Money::from_dollars(20_000));
    assert_eq!(money(&g2, "ny.it196.l47"), Money::from_dollars(20_000));

    // 3. Over $10,000,000 NYAGI (25% charitable limit):
    // Single filer, NYAGI = $12,000,000. Line 19 charitable gifts = $100,000.
    // Mortgage interest = $50,000 (all non-charity is 100% disallowed).
    // Line 46 = $0. Line 47 = 25% of Line 19 = $25,000.
    let mut g3 = init_ny_graph();
    g3.set_value("us.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.filing_status", Value::Enum("single".into()));
    g3.set_value("ny.deduction_choice", Value::Enum("itemized".into()));
    g3.set_value("us.f1040.l1z", dollars(12_000_000));
    g3.set_value("us.f1040.l11b", dollars(12_000_000));
    g3.set_value("ny.it196.l10", dollars(50_000));
    g3.set_value("ny.it196.l16", dollars(100_000));

    g3.recompute_all();

    assert_eq!(money(&g3, "ny.it201.l33"), Money::from_dollars(12_000_000));
    assert_eq!(money(&g3, "ny.it196.l19"), Money::from_dollars(100_000));
    assert_eq!(money(&g3, "ny.it196.l46"), Money::from_dollars(0));
    assert_eq!(money(&g3, "ny.it196.l47"), Money::from_dollars(25_000));
    assert_eq!(money(&g3, "ny.it196.l49"), Money::from_dollars(25_000));
    assert_eq!(money(&g3, "ny.it201.l34"), Money::from_dollars(25_000));
}

#[test]
fn test_mfs_spouse_itemizes_rule() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfs".into()));
    g.set_value("ny.filing_status", Value::Enum("mfs".into()));
    g.set_value("ny.mfs_spouse_itemizes", Value::Bool(true));

    // Wages $50k
    g.set_value("us.f1040.l1z", dollars(50_000));
    g.set_value("us.f1040.l11b", dollars(50_000));

    // Itemized deduction = $3,000 (which is less than MFS standard deduction $8,000)
    g.set_value("ny.it196.l10", dollars(3_000));

    g.recompute_all();

    // Spouse itemizing forces itemized deduction
    assert_eq!(money(&g, "ny.it196.l49"), Money::from_dollars(3_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(3_000));
    assert!(!get_bool(&g, "ny.it201.l34.standard"));
    assert!(get_bool(&g, "ny.it201.l34.itemized"));

    // If taxpayer attempts to choose "standard", an Error diagnostic is emitted
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));
    g.recompute_all();

    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message.contains(
                    "Married Filing Separately taxpayers must itemize if their spouse itemizes"
                )),
        "should emit Error diagnostic when MFS taxpayer selects standard while spouse itemizes"
    );
    // Still forces itemized deduction
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(3_000));
    assert!(!get_bool(&g, "ny.it201.l34.standard"));
    assert!(get_bool(&g, "ny.it201.l34.itemized"));
}

//! Comprehensive scenario and integration tests for New York State TY2025 Form IT-201.
//!
//! Verifies:
//! - Independent scenarios N1, N2, N3, and N4 from `research/NY1-SCENARIOS-2025.md`.
//! - Worked Examples 1 and 2 from `research/specs/2025/ny/it201.md`.
//! - Form requirements and StateCover Albany PO Box routing (`research/specs/2025/ny/paper-filing-ny.md`).
//! - Unsupported and Error diagnostic boundaries.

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
    g.set_value(
        "us.taxpayer.can_be_claimed_as_dependent",
        Value::Bool(false),
    );
    g.set_value("us.f1040.itemizes", Value::Bool(false));
    g.set_value("ny.deduction_choice", Value::Enum("standard".into()));
    g
}

#[test]
fn scenario_n1_single_standard_tax_table_refund() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    // Income & Withholding
    g.set_value("us.f1040.l1z", dollars(48_250));
    g.set_value("us.f1040.l2b", dollars(150));
    g.set_value("us.f1040.l11b", dollars(48_400));

    // W-2
    g.set_value("us.w2.0.box1", dollars(48_250));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(48_250));
    g.set_value("us.w2.0.box17", dollars(2_100));

    g.recompute_all();

    // Verify lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(48_250));
    assert_eq!(money(&g, "ny.it201.l2"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(48_400));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(48_400));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(48_400));
    assert_eq!(money(&g, "ny.it201.l32"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(48_400));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(40_400));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(40_400));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(40_400));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(2_059));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l43"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(2_059));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(2_059));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(2_059));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(2_059));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_100));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(2_100));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(41));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(41));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(41)
    );

    // No error or unsupported diagnostics
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );

    // Form requirements
    assert_eq!(NewYork2025.form_required("it201", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it2", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it1099r", &g), Some(false));

    // Cover letter: refund return goes to PO Box 61000
    let cover = NewYork2025.export_cover(&g).expect("cover letter");
    assert!(
        cover
            .mailing_address
            .iter()
            .any(|line| line.contains("61000"))
    );
}

#[test]
fn scenario_n2_mfj_muni_addition_treasury_subtraction_rate_schedule() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));

    // Income & Federal AGI
    g.set_value("us.f1040.l1z", dollars(89_700));
    g.set_value("us.f1040.l2b", dollars(400));
    g.set_value("us.f1040.l11b", dollars(90_100));

    // W-2s
    g.set_value("us.w2.0.box1", dollars(52_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(52_000));
    g.set_value("us.w2.0.box17", dollars(2_200));

    g.set_value("us.w2.1.box1", dollars(37_700));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box16", dollars(37_700));
    g.set_value("us.w2.1.box17", dollars(1_500));

    // Dependents
    g.set_value("ny.dependents.count", Value::Integer(2));

    // Modifications: Line 20 non-NY muni bond interest, Line 28 US Treasury interest
    g.set_value("ny.bond_interest_non_ny", dollars(300));
    g.set_value("ny.us_obligation_interest", dollars(400));

    g.recompute_all();

    // Verify lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(89_700));
    assert_eq!(money(&g, "ny.it201.l2"), Money::from_dollars(400));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(90_100));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(90_100));
    assert_eq!(money(&g, "ny.it201.l20"), Money::from_dollars(300));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(90_400));
    assert_eq!(money(&g, "ny.it201.l28"), Money::from_dollars(400));
    assert_eq!(money(&g, "ny.it201.l32"), Money::from_dollars(400));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(90_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(73_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(71_950));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(71_950));
    // Rate schedule: $1,202 + 5.5% * ($71,950 - $27,900) = $3,624.75 -> $3,625
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(3_625));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(3_625));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(3_625));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(3_625));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(3_625));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(3_700));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(3_700));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(75));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(75));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(75)
    );

    // Zero diagnostics
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );

    let cover = NewYork2025.export_cover(&g).expect("cover letter");
    assert!(
        cover
            .mailing_address
            .iter()
            .any(|line| line.contains("61000"))
    );
}

#[test]
fn scenario_n3_single_high_income_worksheet_7_recapture_amount_owed() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    // Income & Federal AGI
    g.set_value("us.f1040.l1z", dollars(130_000));
    g.set_value("us.f1040.l11b", dollars(130_000));

    // W-2
    g.set_value("us.w2.0.box1", dollars(130_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(130_000));
    g.set_value("us.w2.0.box17", dollars(6_850));

    g.recompute_all();

    // Verify lines
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(130_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(130_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(130_000));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(130_000));
    assert_eq!(money(&g, "ny.it201.l32"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(130_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(122_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(122_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(122_000));
    // Tax computation worksheet 7 tax: $7,006
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(7_006));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(7_006));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(7_006));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(7_006));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(7_006));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(6_850));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(6_850));
    assert_eq!(money(&g, "ny.it201.l77"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l78"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l80"), Money::from_dollars(156));
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(-156)
    );

    // Zero diagnostics
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );

    // Cover letter: balance due without EFW goes to PO Box 15555 (payment enclosed)
    let cover = NewYork2025.export_cover(&g).expect("cover letter");
    assert!(
        cover
            .mailing_address
            .iter()
            .any(|line| line.contains("15555"))
    );

    // When paying by EFW, goes to PO Box 61000
    g.set_value("ny.pay_by_electronic_funds_withdrawal", Value::Bool(true));
    let cover_efw = NewYork2025.export_cover(&g).expect("cover letter");
    assert!(
        cover_efw
            .mailing_address
            .iter()
            .any(|line| line.contains("61000"))
    );
}

#[test]
fn scenario_n4_mfj_retirees_pensions_social_security_household_credit() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));

    // Income
    g.set_value("us.f1040.l2b", dollars(20_000));
    g.set_value("us.f1040.l4b", dollars(3_000));
    g.set_value("us.f1040.l5b", dollars(6_000));
    g.set_value("us.f1040.l6b", dollars(2_000));
    g.set_value("us.f1040.l11b", dollars(31_000));

    // Subtractions & Exclusions
    g.set_value("ny.pension_nys_govt", dollars(4_000));
    g.set_value("ny.pension_exclusion_taxpayer", dollars(3_000));
    g.set_value("ny.pension_exclusion_spouse", dollars(2_000));

    // Withholding from 1099-R
    g.set_value("us.1099-r.0.box14", dollars(100));
    g.set_value("us.1099-r.0.box15", Value::Enum("NY".into()));
    g.set_value("us.1099-r.1.box14", dollars(50));
    g.set_value("us.1099-r.1.box15", Value::Enum("NY".into()));

    g.recompute_all();

    // Verify lines
    assert_eq!(money(&g, "ny.it201.l2"), Money::from_dollars(20_000));
    assert_eq!(money(&g, "ny.it201.l9"), Money::from_dollars(3_000));
    assert_eq!(money(&g, "ny.it201.l10"), Money::from_dollars(6_000));
    assert_eq!(money(&g, "ny.it201.l15"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(31_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(31_000));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(31_000));
    assert_eq!(money(&g, "ny.it201.l26"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l27"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l29"), Money::from_dollars(5_000));
    assert_eq!(money(&g, "ny.it201.l32"), Money::from_dollars(11_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(20_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(3_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(3_950));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(3_950));
    // Tax Table lookup for MFJ on $3,950: $159
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(159));
    // Household credit Table 2 for MFJ (2 individuals, AGI $31,000): $25
    assert_eq!(money(&g, "ny.it201.l40"), Money::from_dollars(25));
    assert_eq!(money(&g, "ny.it201.l43"), Money::from_dollars(25));
    assert_eq!(money(&g, "ny.it201.l44"), Money::from_dollars(134));
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(134));
    assert_eq!(money(&g, "ny.it201.l61"), Money::from_dollars(134));
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(134));
    // Withholding from 1099-R: $150
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(150));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(16));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(16));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);
    assert_eq!(
        money(&g, "ny.it201.refund_or_owed"),
        Money::from_dollars(16)
    );

    // Zero diagnostics
    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );

    // Form 1099-R withholding triggers Form IT-1099-R requirement
    assert_eq!(NewYork2025.form_required("it1099r", &g), Some(true));
}

#[test]
fn worked_example_1_single_standard_tax_table_efw() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    g.set_value("us.f1040.l1z", dollars(65_000));
    g.set_value("us.f1040.l11b", dollars(65_000));

    g.set_value("us.w2.0.box1", dollars(65_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(65_000));
    g.set_value("us.w2.0.box17", dollars(2_900));

    // EFW fields
    g.set_value("ny.pay_by_electronic_funds_withdrawal", Value::Bool(true));
    g.set_value("ny.efw.amount", dollars(72));

    g.recompute_all();

    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(65_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(57_000));
    // Tax table for Single on $57,000 is $2,972
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(2_972));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(2_972));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(2_900));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(2_900));
    assert_eq!(money(&g, "ny.it201.l80"), Money::from_dollars(72));

    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

#[test]
fn worked_example_2_mfj_worksheet_1_pension_exclusion_529_deduction() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));

    g.set_value("us.f1040.l1z", dollars(140_000));
    g.set_value("us.f1040.l5b", dollars(18_000));
    g.set_value("us.f1040.l11b", dollars(158_000));

    // W-2s
    g.set_value("us.w2.0.box1", dollars(95_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box17", dollars(4_200));

    g.set_value("us.w2.1.box1", dollars(45_000));
    g.set_value("us.w2.1.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.1.box17", dollars(1_800));

    // 1099-R
    g.set_value("us.1099-r.0.box14", dollars(500));
    g.set_value("us.1099-r.0.box15", Value::Enum("NY".into()));

    // Dependents
    g.set_value("ny.dependents.count", Value::Integer(2));

    // Subtractions
    g.set_value("ny.pension_exclusion_taxpayer", dollars(18_000));
    g.set_value("ny.nys_529_contributions", dollars(8_000));

    g.recompute_all();

    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(140_000));
    assert_eq!(money(&g, "ny.it201.l10"), Money::from_dollars(18_000));
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(158_000));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(158_000));
    assert_eq!(money(&g, "ny.it201.l29"), Money::from_dollars(18_000));
    assert_eq!(money(&g, "ny.it201.l30"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l32"), Money::from_dollars(26_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(132_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(16_050));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(115_950));
    assert_eq!(money(&g, "ny.it201.l36"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(113_950));
    // Worksheet 1 tax: $6,097
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(6_097));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(6_097));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(6_500));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(6_500));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(403));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(403));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

#[test]
fn unsupported_jurisdiction_and_scope_diagnostics() {
    // 1. NYC living quarters
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.nyc.living_quarters", Value::Bool(true));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("New York City")),
        "should emit Unsupported for NYC"
    );

    // 2. Part-year Yonkers
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.yonkers.months_lived_taxpayer", Value::Integer(6));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("Part-year Yonkers")),
        "should emit Unsupported for Part-year Yonkers"
    );

    // 3. Mixed-residency MFJ Yonkers
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.filing_status", Value::Enum("mfj".into()));
    g.set_value("ny.yonkers.months_lived_taxpayer", Value::Integer(12));
    g.set_value("ny.yonkers.months_lived_spouse", Value::Integer(0));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported
                && d.message.contains("mixed Yonkers residency")),
        "should emit Unsupported for mixed-residency Yonkers"
    );

    // 4. Itemized deductions (IT-196)
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.deduction_choice", Value::Enum("itemized".into()));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("itemized")),
        "should emit Unsupported for Itemized deductions"
    );

    // 5. IT-225 Additions & Subtractions
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.other_additions_it225", dollars(500));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("IT-225 additions")),
        "should emit Unsupported for IT-225 additions"
    );

    // 6. Voluntary contributions (IT-227)
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.voluntary_contributions_it227", dollars(50));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("IT-227")),
        "should emit Unsupported for IT-227"
    );

    // 7. Missing state on W-2 with withholding
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.w2.0.box17", dollars(1_000));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Unsupported && d.message.contains("requires box 15")),
        "should emit Unsupported for missing W-2 state code"
    );
}

#[test]
fn error_diagnostics_validation() {
    // 1. Item C Yes with dependents claimed
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.taxpayer.can_be_claimed_as_dependent", Value::Bool(true));
    g.set_value("ny.dependents.count", Value::Integer(1));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error && d.message.contains("cannot claim dependents")),
        "should emit Error for Item C Yes with dependents"
    );

    // 2. 2026 estimated tax allocation exceeding overpayment
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.w2.0.box17", dollars(1_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("ny.refund.apply_to_2026_estimated_tax", dollars(2_000));
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message.contains("cannot exceed overpayment")),
        "should emit Error for estimated tax exceeding overpayment"
    );

    // 3. EFW amount mismatch with line 80
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.f1040.l1z", dollars(50_000));
    g.set_value("us.f1040.l11b", dollars(50_000));
    g.set_value("ny.pay_by_electronic_funds_withdrawal", Value::Bool(true));
    g.set_value("ny.efw.amount", dollars(100)); // L80 will not be 100
    g.recompute_all();
    assert!(
        g.get_diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error
                && d.message
                    .contains("Electronic funds withdrawal amount must equal")),
        "should emit Error for EFW amount mismatch"
    );
}

#[test]
fn line22_worksheet_and_export_cover_hooks() {
    use t4a_state::StateModule;

    // 1. Line 22 7-line basis recovery worksheet (IT-201-I p.8):
    // Nonqualified withdrawals (L1) = $8,000
    // Total contributions (L2) = $12,000
    // Current 2025 contributions = $5,000 (single cap $5,000), prior subtractions = $4,000 -> L3 = $9,000
    // Excess contributions (L4 = L2 - L3) = $3,000
    // Prior additions (L5) = $1,000
    // Basis recovery (L6 = L4 + L5) = $4,000
    // Current year addition (L7 = L1 - L6) = $4,000
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("ny.nys_529_nonqualified_withdrawal", dollars(8_000));
    g.set_value("ny.529_total_contributions", dollars(12_000));
    g.set_value("ny.nys_529_contributions", dollars(5_000));
    g.set_value("ny.529_prior_subtractions", dollars(4_000));
    g.set_value("ny.529_prior_additions", dollars(1_000));
    g.recompute_all();
    assert_eq!(g.get_value("ny.it201.l22"), &dollars(4_000));

    // 2. Export cover mailing address and form_required hooks (IT-201-I p.26)
    let ny = NewYork2025;
    let mut g_due = init_ny_graph();
    g_due.set_value("us.filing_status", Value::Enum("single".into()));
    g_due.set_value("ny.filing_status", Value::Enum("single".into()));
    g_due.set_value("us.f1040.l1z", dollars(50_000));
    g_due.set_value("us.f1040.l11b", dollars(50_000));
    g_due.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g_due.set_value("us.w2.0.box17", dollars(1_000));
    g_due.recompute_all();
    assert_eq!(ny.form_required("it201", &g_due), Some(true));
    assert_eq!(ny.form_required("it2", &g_due), Some(true));
    assert_eq!(ny.form_required("it201v", &g_due), Some(true));
    let cover_due = ny.export_cover(&g_due).expect("NY cover");
    assert_eq!(
        cover_due.mailing_address,
        vec![
            "STATE PROCESSING CENTER".to_string(),
            "PO BOX 15555".to_string(),
            "ALBANY NY 12212-5555".to_string(),
        ]
    );

    g_due.set_value("us.w2.0.box17", dollars(5_000));
    g_due.recompute_all();
    assert_eq!(ny.form_required("it201v", &g_due), Some(false));
    let cover_refund = ny.export_cover(&g_due).expect("NY cover");
    assert_eq!(
        cover_refund.mailing_address,
        vec![
            "STATE PROCESSING CENTER".to_string(),
            "PO BOX 61000".to_string(),
            "ALBANY NY 12261-0001".to_string(),
        ]
    );
}

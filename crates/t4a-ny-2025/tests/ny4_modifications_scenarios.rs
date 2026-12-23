//! Integration tests for New York State Form IT-225 modifications (NY-4 increment).
//!
//! Specifications:
//! - `research/specs/2025/ny/it196-it225.md`
//! - `research/NY4-ITEMIZED-MODS-SCENARIOS-2025.md` (`NM4`)

use t4a_graph::{Graph, Severity, Value};
use t4a_money::Money;
use t4a_ny_2025::NewYork2025;
use t4a_ny_2025::modifications::ModificationsParams;
use t4a_state::StateModule;

fn dollars(amount: i64) -> Value {
    Value::Money(Money::from_dollars(amount))
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn text<'a>(g: &'a Graph, id: &str) -> Option<&'a str> {
    g.get_value(id).as_str()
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
fn test_modifications_params_load_and_deny_unknown_fields() {
    let params = ModificationsParams::load();
    assert_eq!(params.schedule_a.source, "nys.it225i.2025");
    assert_eq!(params.schedule_b.source, "nys.it225i.2025");
    assert_eq!(params.it201_exclusions.source, "nys.it225i.2025");

    assert!(params.schedule_a.individual_codes.len() >= 48);
    assert!(params.schedule_a.entity_codes.len() >= 45);
    assert!(params.schedule_b.individual_codes.len() >= 62);
    assert!(params.schedule_b.entity_codes.len() >= 60);
    assert_eq!(params.it201_exclusions.entries.len(), 12);

    // Verify deserialization rejects unknown fields
    let invalid_toml = r#"
        [schedule_a]
        source = "nys.it225i.2025"
        individual_codes = []
        entity_codes = []
        extra_key = "forbidden"

        [schedule_b]
        source = "nys.it225i.2025"
        individual_codes = []
        entity_codes = []

        [it201_exclusions]
        source = "nys.it225i.2025"
        entries = []
    "#;
    assert!(toml::from_str::<ModificationsParams>(invalid_toml).is_err());
}

#[test]
fn test_scenario_nm4_single_it225_modifications_standard_deduction() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));

    // Income & Withholding (Genesee Precision Manufacturing LLC)
    g.set_value("us.f1040.l1z", dollars(85_000));
    g.set_value("us.f1040.l11b", dollars(85_000));

    // W-2
    g.set_value("us.w2.0.box1", dollars(85_000));
    g.set_value("us.w2.0.box15", Value::Enum("NY".into()));
    g.set_value("us.w2.0.box16", dollars(85_000));
    g.set_value("us.w2.0.box17", dollars(4_200));

    // Form IT-225 Schedule A Part 1 Additions:
    // A-201: $1,500 (Personal income taxes & UBT deducted in arriving at FAGI)
    // A-209: $2,500 (IRC § 168(k) bonus depreciation addback)
    g.set_value("ny.it225.add.0.code", Value::Text("A-201".into()));
    g.set_value("ny.it225.add.0.amount", dollars(1_500));
    g.set_value("ny.it225.add.1.code", Value::Text("A-209".into()));
    g.set_value("ny.it225.add.1.amount", dollars(2_500));

    // Form IT-225 Schedule B Part 1 Subtractions:
    // S-210: $1,200 (New York depreciation allowed - regular MACRS)
    // S-118: $2,800 (Military combat pay)
    g.set_value("ny.it225.sub.0.code", Value::Text("S-210".into()));
    g.set_value("ny.it225.sub.0.amount", dollars(1_200));
    g.set_value("ny.it225.sub.1.code", Value::Text("S-118".into()));
    g.set_value("ny.it225.sub.1.amount", dollars(2_800));

    g.recompute_all();

    // -----------------------------------------------------------------------------------------
    // Form IT-225 Line-by-Line Assertions (NM4 Section 2)
    // -----------------------------------------------------------------------------------------
    assert_eq!(text(&g, "ny.it225.l1a.code"), Some("A-201"));
    assert_eq!(money(&g, "ny.it225.l1a.a"), Money::from_dollars(1_500));
    assert_eq!(money(&g, "ny.it225.l1a.b"), Money::ZERO);

    assert_eq!(text(&g, "ny.it225.l1b.code"), Some("A-209"));
    assert_eq!(money(&g, "ny.it225.l1b.a"), Money::from_dollars(2_500));
    assert_eq!(money(&g, "ny.it225.l1b.b"), Money::ZERO);

    assert_eq!(money(&g, "ny.it225.l2"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it225.l3"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l4"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it225.l6"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l7"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l8"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l9"), Money::from_dollars(4_000));

    assert_eq!(text(&g, "ny.it225.l10a.code"), Some("S-210"));
    assert_eq!(money(&g, "ny.it225.l10a.a"), Money::from_dollars(1_200));
    assert_eq!(money(&g, "ny.it225.l10a.b"), Money::ZERO);

    assert_eq!(text(&g, "ny.it225.l10b.code"), Some("S-118"));
    assert_eq!(money(&g, "ny.it225.l10b.a"), Money::from_dollars(2_800));
    assert_eq!(money(&g, "ny.it225.l10b.b"), Money::ZERO);

    assert_eq!(money(&g, "ny.it225.l11"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it225.l12"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l13"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it225.l15"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l16"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l17"), Money::ZERO);
    assert_eq!(money(&g, "ny.it225.l18"), Money::from_dollars(4_000));

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Line-by-Line Assertions (NM4 Section 3)
    // -----------------------------------------------------------------------------------------
    assert_eq!(money(&g, "ny.it201.l1"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l17"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l18"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l19"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l20"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l21"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l22"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l23"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l24"), Money::from_dollars(89_000));
    assert_eq!(money(&g, "ny.it201.l25"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l26"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l27"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l28"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l29"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l30"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l31"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l32"), Money::from_dollars(4_000));
    assert_eq!(money(&g, "ny.it201.l33"), Money::from_dollars(85_000));
    assert_eq!(money(&g, "ny.it201.l34"), Money::from_dollars(8_000));
    assert_eq!(money(&g, "ny.it201.l35"), Money::from_dollars(77_000));
    assert_eq!(money(&g, "ny.it201.l36"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l37"), Money::from_dollars(77_000));
    assert_eq!(money(&g, "ny.it201.l38"), Money::from_dollars(77_000));
    assert_eq!(money(&g, "ny.it201.l39"), Money::from_dollars(4_071));
    assert_eq!(money(&g, "ny.it201.l40"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l46"), Money::from_dollars(4_071));
    assert_eq!(money(&g, "ny.it201.l59"), Money::ZERO);
    assert_eq!(money(&g, "ny.it201.l62"), Money::from_dollars(4_071));
    assert_eq!(money(&g, "ny.it201.l72"), Money::from_dollars(4_200));
    assert_eq!(money(&g, "ny.it201.l76"), Money::from_dollars(4_200));
    assert_eq!(money(&g, "ny.it201.l77"), Money::from_dollars(129));
    assert_eq!(money(&g, "ny.it201.l78"), Money::from_dollars(129));
    assert_eq!(money(&g, "ny.it201.l80"), Money::ZERO);

    // Diagnostic validation: zero Error and zero Unsupported diagnostics
    let diags = g.get_diagnostics();
    for d in &diags {
        assert_ne!(
            d.severity,
            Severity::Error,
            "unexpected error diagnostic: {}",
            d.message
        );
        assert_ne!(
            d.severity,
            Severity::Unsupported,
            "unexpected unsupported diagnostic: {}",
            d.message
        );
    }

    // Form attachment requirement check
    assert_eq!(NewYork2025.form_required("it225", &g), Some(true));
    assert_eq!(NewYork2025.form_required("it201", &g), Some(true));
}

#[test]
fn test_part2_entity_additions_and_subtractions() {
    let mut g = init_ny_graph();
    g.set_value("us.filing_status", Value::Enum("single".into()));
    g.set_value("ny.filing_status", Value::Enum("single".into()));
    g.set_value("us.f1040.l1z", dollars(100_000));
    g.set_value("us.f1040.l11b", dollars(100_000));

    // Entity additions in Schedule A Part 2:
    // EA-105: $3,000 (Special additional mortgage recording tax)
    // EA-901: $2,000 (Beneficiary's share of fiduciary adjustment)
    g.set_value("ny.it225.ea.0.code", Value::Text("EA-105".into()));
    g.set_value("ny.it225.ea.0.amount", dollars(3_000));
    g.set_value("ny.it225.ea.1.code", Value::Text("EA-901".into()));
    g.set_value("ny.it225.ea.1.amount", dollars(2_000));

    // Entity subtractions in Schedule B Part 2:
    // ES-101: $1,500 (START-UP NY wages)
    // ES-901: $1,000 (Beneficiary's share of fiduciary adjustment)
    g.set_value("ny.it225.es.0.code", Value::Text("ES-101".into()));
    g.set_value("ny.it225.es.0.amount", dollars(1_500));
    g.set_value("ny.it225.es.1.code", Value::Text("ES-901".into()));
    g.set_value("ny.it225.es.1.amount", dollars(1_000));

    g.recompute_all();

    assert_eq!(text(&g, "ny.it225.l5a.code"), Some("EA-105"));
    assert_eq!(money(&g, "ny.it225.l5a.a"), Money::from_dollars(3_000));
    assert_eq!(text(&g, "ny.it225.l5b.code"), Some("EA-901"));
    assert_eq!(money(&g, "ny.it225.l5b.a"), Money::from_dollars(2_000));
    assert_eq!(money(&g, "ny.it225.l6"), Money::from_dollars(5_000));
    assert_eq!(money(&g, "ny.it225.l8"), Money::from_dollars(5_000));
    assert_eq!(money(&g, "ny.it225.l9"), Money::from_dollars(5_000));

    assert_eq!(text(&g, "ny.it225.l14a.code"), Some("ES-101"));
    assert_eq!(money(&g, "ny.it225.l14a.a"), Money::from_dollars(1_500));
    assert_eq!(text(&g, "ny.it225.l14b.code"), Some("ES-901"));
    assert_eq!(money(&g, "ny.it225.l14b.a"), Money::from_dollars(1_000));
    assert_eq!(money(&g, "ny.it225.l15"), Money::from_dollars(2_500));
    assert_eq!(money(&g, "ny.it225.l17"), Money::from_dollars(2_500));
    assert_eq!(money(&g, "ny.it225.l18"), Money::from_dollars(2_500));

    // Transferred to Form IT-201
    assert_eq!(money(&g, "ny.it201.l23"), Money::from_dollars(5_000));
    assert_eq!(money(&g, "ny.it201.l31"), Money::from_dollars(2_500));

    let diags = g.get_diagnostics();
    assert!(
        diags
            .iter()
            .all(|d| d.severity != Severity::Error && d.severity != Severity::Unsupported),
        "unexpected diagnostics: {diags:?}"
    );
}

#[test]
fn test_direct_line_exclusion_error_diagnostics() {
    let exclusions = [
        (
            "ny.it225.add.0.code",
            "ny.it225.add.0.amount",
            "A-103",
            "Line 22",
        ),
        (
            "ny.it225.add.0.code",
            "ny.it225.add.0.amount",
            "A-104",
            "Line 21",
        ),
        (
            "ny.it225.add.0.code",
            "ny.it225.add.0.amount",
            "A-113",
            "Line 20",
        ),
        (
            "ny.it225.ea.0.code",
            "ny.it225.ea.0.amount",
            "EA-113",
            "Line 20",
        ),
        (
            "ny.it225.sub.0.code",
            "ny.it225.sub.0.amount",
            "S-103",
            "Line 30",
        ),
        (
            "ny.it225.sub.0.code",
            "ny.it225.sub.0.amount",
            "S-104",
            "Line 30",
        ),
        (
            "ny.it225.sub.0.code",
            "ny.it225.sub.0.amount",
            "S-106",
            "Line 29",
        ),
        (
            "ny.it225.es.0.code",
            "ny.it225.es.0.amount",
            "ES-106",
            "Line 29",
        ),
        (
            "ny.it225.sub.0.code",
            "ny.it225.sub.0.amount",
            "S-107",
            "Line 26",
        ),
        (
            "ny.it225.es.0.code",
            "ny.it225.es.0.amount",
            "ES-107",
            "Line 26",
        ),
        (
            "ny.it225.sub.0.code",
            "ny.it225.sub.0.amount",
            "S-125",
            "Line 28",
        ),
        (
            "ny.it225.es.0.code",
            "ny.it225.es.0.amount",
            "ES-125",
            "Line 28",
        ),
    ];

    for (code_id, amount_id, code, expected_line) in exclusions {
        let mut g = init_ny_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ny.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l1z", dollars(50_000));
        g.set_value("us.f1040.l11b", dollars(50_000));

        g.set_value(code_id, Value::Text(code.into()));
        g.set_value(amount_id, dollars(1_000));

        g.recompute_all();

        let diags = g.get_diagnostics();
        let found = diags.iter().any(|d| {
            d.severity == Severity::Error
                && d.message.contains(code)
                && d.message.contains(expected_line)
        });
        assert!(
            found,
            "expected Error diagnostic mentioning {code} and {expected_line}, got: {diags:?}"
        );
    }
}

#[test]
fn test_missing_code_error_diagnostic() {
    let cases = [
        ("ny.it225.add.0.amount", "Schedule A Part 1"),
        ("ny.it225.ea.0.amount", "Schedule A Part 2"),
        ("ny.it225.sub.0.amount", "Schedule B Part 1"),
        ("ny.it225.es.0.amount", "Schedule B Part 2"),
    ];

    for (amt_id, sec_name) in cases {
        let mut g = init_ny_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ny.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l1z", dollars(50_000));
        g.set_value("us.f1040.l11b", dollars(50_000));

        g.set_value(amt_id, dollars(500));

        g.recompute_all();

        let diags = g.get_diagnostics();
        let found = diags.iter().any(|d| {
            d.severity == Severity::Error
                && d.message.contains(sec_name)
                && d.message.contains("no modification code")
        });
        assert!(
            found,
            "expected Error diagnostic for missing code in {sec_name}, got: {diags:?}"
        );
    }
}

#[test]
fn test_unknown_code_error_diagnostic() {
    let cases = [
        (
            "ny.it225.add.0.code",
            "ny.it225.add.0.amount",
            "A-999",
            "Schedule A Part 1",
        ),
        (
            "ny.it225.ea.0.code",
            "ny.it225.ea.0.amount",
            "EA-999",
            "Schedule A Part 2",
        ),
        (
            "ny.it225.sub.0.code",
            "ny.it225.sub.0.amount",
            "S-999",
            "Schedule B Part 1",
        ),
        (
            "ny.it225.es.0.code",
            "ny.it225.es.0.amount",
            "ES-999",
            "Schedule B Part 2",
        ),
    ];

    for (code_id, amt_id, code, sec_name) in cases {
        let mut g = init_ny_graph();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("ny.filing_status", Value::Enum("single".into()));
        g.set_value("us.f1040.l1z", dollars(50_000));
        g.set_value("us.f1040.l11b", dollars(50_000));

        g.set_value(code_id, Value::Text(code.into()));
        g.set_value(amt_id, dollars(500));

        g.recompute_all();

        let diags = g.get_diagnostics();
        let found = diags.iter().any(|d| {
            d.severity == Severity::Error
                && d.message
                    .contains("Unrecognized Form IT-225 modification code")
                && d.message.contains(code)
        });
        assert!(
            found,
            "expected Error diagnostic for unknown code {code} in {sec_name}, got: {diags:?}"
        );
    }
}

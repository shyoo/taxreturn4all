//! Integration tests for California Form 540NR and Schedule CA (540NR) (TY2025).
//!
//! Scenarios `CA-NR1` through `CA-NR4` are independent answer keys derived directly from
//! registered FTB primary sources (`ftb.f540nr.2025`, `ftb.b540nr.2025`, `ftb.schcanr.2025`,
//! `ftb.ischcanr.2025`) in `research/CA-540NR-SCENARIOS-2025.md`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use t4a_ca_2025::rules::California2025;
use t4a_graph::{Date, Graph, Severity, Value};
use t4a_model::interview::InterviewRegistry;
use t4a_money::{Money, Rate};
use t4a_state::StateModule;

fn d(dollars: i64) -> Value {
    Value::Money(Money::from_dollars(dollars))
}

fn txt(s: &str) -> Value {
    Value::Text(s.to_string())
}

fn eval_ca_540nr(status: &str, fed_agi: i64, facts: &[(&str, Value)]) -> Graph {
    let mut g = Graph::new();
    California2025.register_rules(&mut g).unwrap();
    for (id, v) in [
        ("us.filing_status", txt(status)),
        ("us.f1040.l11b", d(fed_agi)),
        ("ca.health_coverage.full_year", Value::Bool(true)),
        ("ca.ftb3514.opt_out", Value::Bool(true)),
    ]
    .into_iter()
    .chain(facts.iter().cloned())
    {
        g.set_value(id, v);
    }
    g.recompute_all();
    g
}

fn money(g: &Graph, id: &str) -> Money {
    g.get_value(id)
        .as_money()
        .unwrap_or_else(|| panic!("expected Money at `{id}`, got {:?}", g.get_value(id)))
}

fn rate(g: &Graph, id: &str) -> Rate {
    g.get_value(id)
        .as_rate()
        .unwrap_or_else(|| panic!("expected Rate at `{id}`, got {:?}", g.get_value(id)))
}

fn int(g: &Graph, id: &str) -> i64 {
    g.get_value(id)
        .as_integer()
        .unwrap_or_else(|| panic!("expected Integer at `{id}`, got {:?}", g.get_value(id)))
}

fn boolean(g: &Graph, id: &str) -> bool {
    g.get_value(id)
        .as_bool()
        .unwrap_or_else(|| panic!("expected Bool at `{id}`, got {:?}", g.get_value(id)))
}

fn text(g: &Graph, id: &str) -> String {
    g.get_value(id)
        .as_str()
        .unwrap_or_else(|| panic!("expected Text at `{id}`, got {:?}", g.get_value(id)))
        .to_string()
}

/// Scenario `CA-NR1`: Nonresident Single (Nevada resident, California commuter wages,
/// out-of-state interest and dividends, standard deduction).
/// Source: `research/CA-540NR-SCENARIOS-2025.md` § Scenario CA-NR1.
#[test]
fn scenario_ca_nr1_nonresident_single_nv_commuter() {
    let g = eval_ca_540nr(
        "single",
        94_000,
        &[
            ("ca.residency.status", txt("nonresident")),
            ("ca.f540nr.domicile_state", txt("NV")),
            ("ca.f540nr.nonresident_full_year_state", txt("NV")),
            ("ca.f540nr.days_in_ca", Value::Integer(120)),
            ("ca.f540nr.owned_ca_property", Value::Bool(false)),
            ("us.f1040.l1a", d(90_000)),
            ("us.f1040.l1z", d(90_000)),
            ("us.f1040.l2b", d(2_500)),
            ("us.f1040.l3b", d(1_500)),
            ("us.w2.0.box1", d(90_000)),
            ("us.w2.0.box2", d(10_500)),
            ("us.w2.0.box15", txt("CA")),
            ("us.w2.0.box16", d(60_000)),
            ("us.w2.0.box17", d(3_000)),
            ("ca.interest.resident_amount", d(0)),
            ("ca.dividends.resident_amount", d(0)),
        ],
    );

    assert!(
        g.get_diagnostics().is_empty(),
        "unexpected diagnostics in CA-NR1: {:?}",
        g.get_diagnostics()
    );

    // Residency & form gating
    assert!(boolean(&g, "ca.f540nr.required"));
    assert_eq!(California2025.form_required("f540nr", &g), Some(true));
    assert_eq!(California2025.form_required("schcanr", &g), Some(true));
    assert_eq!(California2025.form_required("f540", &g), Some(false));
    assert_eq!(California2025.form_required("schca", &g), Some(false));

    // Schedule CA (540NR) Part I
    assert_eq!(text(&g, "ca.schcanr.p1.l2a.taxpayer"), "NV");
    assert_eq!(text(&g, "ca.schcanr.p1.l5.taxpayer"), "NV");
    assert_eq!(int(&g, "ca.schcanr.p1.l6.taxpayer"), 120);
    assert!(!boolean(&g, "ca.schcanr.p1.l7.taxpayer"));
    assert!(boolean(&g, "ca.schcanr.p1.l7.taxpayer_no"));

    // Schedule CA (540NR) Part II
    for (id, expected) in [
        ("ca.schcanr.l1a.a", 90_000),
        ("ca.schcanr.l1a.d", 90_000),
        ("ca.schcanr.l1a.e", 60_000),
        ("ca.schcanr.l1z.a", 90_000),
        ("ca.schcanr.l1z.b", 0),
        ("ca.schcanr.l1z.c", 0),
        ("ca.schcanr.l1z.d", 90_000),
        ("ca.schcanr.l1z.e", 60_000),
        ("ca.schcanr.l2b.a", 2_500),
        ("ca.schcanr.l2b.d", 2_500),
        ("ca.schcanr.l2b.e", 0),
        ("ca.schcanr.l3b.a", 1_500),
        ("ca.schcanr.l3b.d", 1_500),
        ("ca.schcanr.l3b.e", 0),
        ("ca.schcanr.s1.l10.a", 94_000),
        ("ca.schcanr.s1.l10.b", 0),
        ("ca.schcanr.s1.l10.c", 0),
        ("ca.schcanr.s1.l10.d", 94_000),
        ("ca.schcanr.s1.l10.e", 60_000),
        ("ca.schcanr.s1.l26.a", 0),
        ("ca.schcanr.s1.l26.d", 0),
        ("ca.schcanr.s1.l26.e", 0),
        ("ca.schcanr.s1.l27.a", 94_000),
        ("ca.schcanr.s1.l27.b", 0),
        ("ca.schcanr.s1.l27.c", 0),
        ("ca.schcanr.s1.l27.d", 94_000),
        ("ca.schcanr.s1.l27.e", 60_000),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }

    // Schedule CA (540NR) Parts III & IV
    assert_eq!(money(&g, "ca.schcanr.s2.l30"), Money::from_dollars(5_706));
    assert_eq!(money(&g, "ca.schcanr.l1"), Money::from_dollars(60_000));
    assert_eq!(money(&g, "ca.schcanr.l2"), Money::from_dollars(5_706));
    assert_eq!(rate(&g, "ca.schcanr.l3"), Rate::new(6383, 10_000));
    assert_eq!(text(&g, "ca.schcanr.l3.int"), "0");
    assert_eq!(text(&g, "ca.schcanr.l3.dec"), "6383");
    assert_eq!(money(&g, "ca.schcanr.l4"), Money::from_dollars(3_642));
    assert_eq!(money(&g, "ca.schcanr.l5"), Money::from_dollars(56_358));

    // Form 540NR Line-by-Line
    assert!(boolean(&g, "ca.f540nr.l1"));
    assert!(!boolean(&g, "ca.f540nr.l6"));
    assert_eq!(int(&g, "ca.f540nr.l7.count"), 1);
    for (id, expected) in [
        ("ca.f540nr.l7", 153),
        ("ca.f540nr.l8", 0),
        ("ca.f540nr.l9", 0),
        ("ca.f540nr.l10", 0),
        ("ca.f540nr.l11", 153),
        ("ca.f540nr.l12", 60_000),
        ("ca.f540nr.l13", 94_000),
        ("ca.f540nr.l14", 0),
        ("ca.f540nr.l15", 94_000),
        ("ca.f540nr.l16", 0),
        ("ca.f540nr.l17", 94_000),
        ("ca.f540nr.l18", 5_706),
        ("ca.f540nr.l19", 88_294),
        ("ca.f540nr.l31", 4_651),
        ("ca.f540nr.l32", 60_000),
        ("ca.f540nr.l35", 56_358),
        ("ca.f540nr.l37", 2_970),
        ("ca.f540nr.l39", 98),
        ("ca.f540nr.l40", 2_872),
        ("ca.f540nr.l41", 0),
        ("ca.f540nr.l42", 2_872),
        ("ca.f540nr.l61", 0),
        ("ca.f540nr.l62", 0),
        ("ca.f540nr.l63", 2_872),
        ("ca.f540nr.l71", 0),
        ("ca.f540nr.l72", 0),
        ("ca.f540nr.l73", 0),
        ("ca.f540nr.l74", 2_872),
        ("ca.f540nr.l81", 3_000),
        ("ca.f540nr.l82", 0),
        ("ca.f540nr.l88", 3_000),
        ("ca.f540nr.l91", 0),
        ("ca.f540nr.l92", 3_000),
        ("ca.f540nr.l101", 128),
        ("ca.f540nr.l102", 0),
        ("ca.f540nr.l103", 128),
        ("ca.f540nr.l104", 0),
        ("ca.f540nr.l111", 128),
        ("ca.f540nr.l114", 0),
        ("ca.f540nr.l120", 0),
        ("ca.f540nr.l125", 128),
        ("ca.f540nr.l126", 0),
        ("ca.summary.agi", 60_000),
        ("ca.summary.taxable_income", 56_358),
        ("ca.summary.total_tax", 2_872),
        ("ca.summary.total_payments", 3_000),
        ("ca.summary.refund", 128),
        ("ca.summary.amount_owed", 0),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }
    assert!(boolean(&g, "ca.f540nr.l31.tax_table"));
    assert!(!boolean(&g, "ca.f540nr.l31.tax_rate_schedule"));
    assert_eq!(rate(&g, "ca.f540nr.l36"), Rate::new(527, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l36.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l36.dec"), "0527");
    assert_eq!(rate(&g, "ca.f540nr.l38"), Rate::new(6383, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l38.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l38.dec"), "6383");
    assert!(boolean(&g, "ca.f540nr.l91.full_year_coverage"));
}

/// Scenario `CA-NR2`: Part-Year Resident MFJ (mid-year move CA -> TX July 1, 2025,
/// 50% income split, Schedule Y Tax Rate Schedule).
/// Source: `research/CA-540NR-SCENARIOS-2025.md` § Scenario CA-NR2.
#[test]
fn scenario_ca_nr2_part_year_mfj_ca_to_tx() {
    let g = eval_ca_540nr(
        "mfj",
        202_000,
        &[
            ("ca.residency.status", txt("part_year")),
            ("ca.f540nr.domicile_state", txt("TX")),
            ("ca.f540nr.spouse.domicile_state", txt("TX")),
            (
                "ca.f540nr.became_nonresident_date",
                Value::Date(Date::new(2025, 7, 1)),
            ),
            (
                "ca.f540nr.spouse.became_nonresident_date",
                Value::Date(Date::new(2025, 7, 1)),
            ),
            ("ca.f540nr.state_after_ca", txt("TX")),
            ("ca.f540nr.spouse.state_after_ca", txt("TX")),
            ("ca.f540nr.days_in_ca", Value::Integer(181)),
            ("ca.f540nr.spouse.days_in_ca", Value::Integer(181)),
            ("ca.f540nr.owned_ca_property", Value::Bool(true)),
            ("ca.f540nr.spouse.owned_ca_property", Value::Bool(true)),
            (
                "ca.f540nr.prior_ca_residency",
                txt("01/01/2015 - 12/31/2024"),
            ),
            (
                "ca.f540nr.spouse.prior_ca_residency",
                txt("01/01/2015 - 12/31/2024"),
            ),
            ("us.f1040.l1a", d(200_000)),
            ("us.f1040.l1z", d(200_000)),
            ("us.f1040.l2b", d(2_000)),
            ("us.w2.0.box1", d(120_000)),
            ("us.w2.0.box2", d(14_000)),
            ("us.w2.0.box15", txt("CA")),
            ("us.w2.0.box16", d(60_000)),
            ("us.w2.0.box17", d(3_600)),
            ("us.w2.1.box1", d(80_000)),
            ("us.w2.1.box2", d(8_000)),
            ("us.w2.1.box15", txt("CA")),
            ("us.w2.1.box16", d(40_000)),
            ("us.w2.1.box17", d(2_200)),
            ("ca.interest.resident_amount", d(1_000)),
        ],
    );

    assert!(
        g.get_diagnostics().is_empty(),
        "unexpected diagnostics in CA-NR2: {:?}",
        g.get_diagnostics()
    );

    // Schedule CA (540NR) Part I
    assert_eq!(text(&g, "ca.schcanr.p1.l2a.taxpayer"), "TX");
    assert_eq!(text(&g, "ca.schcanr.p1.l2a.spouse"), "TX");
    assert_eq!(text(&g, "ca.schcanr.p1.l4.state_taxpayer"), "TX");
    assert_eq!(text(&g, "ca.schcanr.p1.l4.state_spouse"), "TX");
    assert_eq!(int(&g, "ca.schcanr.p1.l6.taxpayer"), 181);
    assert_eq!(int(&g, "ca.schcanr.p1.l6.spouse"), 181);
    assert!(boolean(&g, "ca.schcanr.p1.l7.taxpayer"));
    assert!(boolean(&g, "ca.schcanr.p1.l7.spouse"));

    // Schedule CA (540NR) Part II
    for (id, expected) in [
        ("ca.schcanr.l1z.a", 200_000),
        ("ca.schcanr.l1z.d", 200_000),
        ("ca.schcanr.l1z.e", 100_000),
        ("ca.schcanr.l2b.a", 2_000),
        ("ca.schcanr.l2b.d", 2_000),
        ("ca.schcanr.l2b.e", 1_000),
        ("ca.schcanr.s1.l10.a", 202_000),
        ("ca.schcanr.s1.l10.d", 202_000),
        ("ca.schcanr.s1.l10.e", 101_000),
        ("ca.schcanr.s1.l26.a", 0),
        ("ca.schcanr.s1.l26.d", 0),
        ("ca.schcanr.s1.l26.e", 0),
        ("ca.schcanr.s1.l27.a", 202_000),
        ("ca.schcanr.s1.l27.b", 0),
        ("ca.schcanr.s1.l27.c", 0),
        ("ca.schcanr.s1.l27.d", 202_000),
        ("ca.schcanr.s1.l27.e", 101_000),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }

    // Schedule CA (540NR) Parts III & IV
    assert_eq!(money(&g, "ca.schcanr.s2.l30"), Money::from_dollars(11_412));
    assert_eq!(money(&g, "ca.schcanr.l1"), Money::from_dollars(101_000));
    assert_eq!(money(&g, "ca.schcanr.l2"), Money::from_dollars(11_412));
    assert_eq!(rate(&g, "ca.schcanr.l3"), Rate::new(5000, 10_000));
    assert_eq!(text(&g, "ca.schcanr.l3.int"), "0");
    assert_eq!(text(&g, "ca.schcanr.l3.dec"), "5000");
    assert_eq!(money(&g, "ca.schcanr.l4"), Money::from_dollars(5_706));
    assert_eq!(money(&g, "ca.schcanr.l5"), Money::from_dollars(95_294));

    // Form 540NR Line-by-Line
    assert!(boolean(&g, "ca.f540nr.l2"));
    assert_eq!(int(&g, "ca.f540nr.l7.count"), 2);
    for (id, expected) in [
        ("ca.f540nr.l7", 306),
        ("ca.f540nr.l11", 306),
        ("ca.f540nr.l12", 100_000),
        ("ca.f540nr.l13", 202_000),
        ("ca.f540nr.l14", 0),
        ("ca.f540nr.l15", 202_000),
        ("ca.f540nr.l16", 0),
        ("ca.f540nr.l17", 202_000),
        ("ca.f540nr.l18", 11_412),
        ("ca.f540nr.l19", 190_588),
        ("ca.f540nr.l31", 10_602),
        ("ca.f540nr.l32", 101_000),
        ("ca.f540nr.l35", 95_294),
        ("ca.f540nr.l37", 5_298),
        ("ca.f540nr.l39", 153),
        ("ca.f540nr.l40", 5_145),
        ("ca.f540nr.l42", 5_145),
        ("ca.f540nr.l62", 0),
        ("ca.f540nr.l63", 5_145),
        ("ca.f540nr.l71", 0),
        ("ca.f540nr.l72", 0),
        ("ca.f540nr.l74", 5_145),
        ("ca.f540nr.l81", 5_800),
        ("ca.f540nr.l88", 5_800),
        ("ca.f540nr.l92", 5_800),
        ("ca.f540nr.l101", 655),
        ("ca.f540nr.l103", 655),
        ("ca.f540nr.l111", 655),
        ("ca.f540nr.l125", 655),
        ("ca.summary.agi", 101_000),
        ("ca.summary.taxable_income", 95_294),
        ("ca.summary.total_tax", 5_145),
        ("ca.summary.total_payments", 5_800),
        ("ca.summary.refund", 655),
        ("ca.summary.amount_owed", 0),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }
    assert!(!boolean(&g, "ca.f540nr.l31.tax_table"));
    assert!(boolean(&g, "ca.f540nr.l31.tax_rate_schedule"));
    assert_eq!(rate(&g, "ca.f540nr.l36"), Rate::new(556, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l36.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l36.dec"), "0556");
    assert_eq!(rate(&g, "ca.f540nr.l38"), Rate::new(5000, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l38.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l38.dec"), "5000");
}

/// Scenario `CA-NR3`: Nonresident Single (Washington resident, California Schedule E
/// rental real estate, itemized deductions with disallowed state sales tax, Schedule X).
/// Source: `research/CA-540NR-SCENARIOS-2025.md` § Scenario CA-NR3.
#[test]
fn scenario_ca_nr3_nonresident_single_wa_rental_and_itemized() {
    let g = eval_ca_540nr(
        "single",
        155_000,
        &[
            ("ca.residency.status", txt("nonresident")),
            ("ca.f540nr.domicile_state", txt("WA")),
            ("ca.f540nr.nonresident_full_year_state", txt("WA")),
            ("ca.f540nr.days_in_ca", Value::Integer(14)),
            ("ca.f540nr.owned_ca_property", Value::Bool(true)),
            ("us.f1040.l1a", d(140_000)),
            ("us.f1040.l1z", d(140_000)),
            ("us.f1040.l2b", d(3_000)),
            ("us.sch1.l5", d(12_000)),
            ("us.w2.0.box1", d(140_000)),
            ("us.w2.0.box2", d(18_000)),
            ("us.w2.0.box15", txt("WA")),
            ("us.w2.0.box16", d(0)),
            ("us.w2.0.box17", d(0)),
            ("ca.rental.nonresident_ca_net_income", d(12_000)),
            // Federal Schedule A itemized deductions ($27,000 total; $2,000 WA sales tax disallowed)
            ("us.scha.l5a", d(2_000)),
            ("us.scha.l5b", d(6_000)),
            ("us.scha.l5e", d(8_000)),
            ("us.scha.l8e", d(14_000)),
            ("us.scha.l11", d(5_000)),
            ("ca.estimated_payments_made", d(800)),
        ],
    );

    assert!(
        g.get_diagnostics().is_empty(),
        "unexpected diagnostics in CA-NR3: {:?}",
        g.get_diagnostics()
    );

    // Schedule CA (540NR) Part I
    assert_eq!(text(&g, "ca.schcanr.p1.l2a.taxpayer"), "WA");
    assert_eq!(text(&g, "ca.schcanr.p1.l5.taxpayer"), "WA");
    assert_eq!(int(&g, "ca.schcanr.p1.l6.taxpayer"), 14);
    assert!(boolean(&g, "ca.schcanr.p1.l7.taxpayer"));

    // Schedule CA (540NR) Part II
    for (id, expected) in [
        ("ca.schcanr.l1z.a", 140_000),
        ("ca.schcanr.l1z.d", 140_000),
        ("ca.schcanr.l1z.e", 0),
        ("ca.schcanr.l2b.a", 3_000),
        ("ca.schcanr.l2b.d", 3_000),
        ("ca.schcanr.l2b.e", 0),
        ("ca.schcanr.s1.l5.a", 12_000),
        ("ca.schcanr.s1.l5.d", 12_000),
        ("ca.schcanr.s1.l5.e", 12_000),
        ("ca.schcanr.s1.l10.a", 155_000),
        ("ca.schcanr.s1.l10.d", 155_000),
        ("ca.schcanr.s1.l10.e", 12_000),
        ("ca.schcanr.s1.l27.a", 155_000),
        ("ca.schcanr.s1.l27.d", 155_000),
        ("ca.schcanr.s1.l27.e", 12_000),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }

    // Schedule CA (540NR) Part III (Itemized Deductions) & Part IV
    for (id, expected) in [
        ("ca.schcanr.s2.l5a.a", 2_000),
        ("ca.schcanr.s2.l5a.b", 2_000),
        ("ca.schcanr.s2.l5b.a", 6_000),
        ("ca.schcanr.s2.l5e.a", 8_000),
        ("ca.schcanr.s2.l7", 6_000),
        ("ca.schcanr.s2.l8e.a", 14_000),
        ("ca.schcanr.s2.l10", 14_000),
        ("ca.schcanr.s2.l11.a", 5_000),
        ("ca.schcanr.s2.l14", 5_000),
        ("ca.schcanr.s2.l18", 25_000),
        ("ca.schcanr.s2.l26", 25_000),
        ("ca.schcanr.s2.l28", 25_000),
        ("ca.schcanr.s2.l29", 25_000),
        ("ca.schcanr.s2.l30", 25_000),
        ("ca.schcanr.l1", 12_000),
        ("ca.schcanr.l2", 25_000),
        ("ca.schcanr.l4", 1_935),
        ("ca.schcanr.l5", 10_065),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }
    assert_eq!(rate(&g, "ca.schcanr.l3"), Rate::new(774, 10_000));
    assert_eq!(text(&g, "ca.schcanr.l3.int"), "0");
    assert_eq!(text(&g, "ca.schcanr.l3.dec"), "0774");

    // Form 540NR Line-by-Line
    for (id, expected) in [
        ("ca.f540nr.l7", 153),
        ("ca.f540nr.l11", 153),
        ("ca.f540nr.l12", 0),
        ("ca.f540nr.l13", 155_000),
        ("ca.f540nr.l14", 0),
        ("ca.f540nr.l15", 155_000),
        ("ca.f540nr.l16", 0),
        ("ca.f540nr.l17", 155_000),
        ("ca.f540nr.l18", 25_000),
        ("ca.f540nr.l19", 130_000),
        ("ca.f540nr.l31", 8_529),
        ("ca.f540nr.l32", 12_000),
        ("ca.f540nr.l35", 10_065),
        ("ca.f540nr.l37", 660),
        ("ca.f540nr.l39", 12),
        ("ca.f540nr.l40", 648),
        ("ca.f540nr.l42", 648),
        ("ca.f540nr.l62", 0),
        ("ca.f540nr.l63", 648),
        ("ca.f540nr.l71", 0),
        ("ca.f540nr.l72", 0),
        ("ca.f540nr.l74", 648),
        ("ca.f540nr.l81", 0),
        ("ca.f540nr.l82", 800),
        ("ca.f540nr.l88", 800),
        ("ca.f540nr.l92", 800),
        ("ca.f540nr.l101", 152),
        ("ca.f540nr.l103", 152),
        ("ca.f540nr.l111", 152),
        ("ca.f540nr.l125", 152),
        ("ca.summary.agi", 12_000),
        ("ca.summary.taxable_income", 10_065),
        ("ca.summary.total_tax", 648),
        ("ca.summary.total_payments", 800),
        ("ca.summary.refund", 152),
        ("ca.summary.amount_owed", 0),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }
    assert_eq!(rate(&g, "ca.f540nr.l36"), Rate::new(656, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l36.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l36.dec"), "0656");
    assert_eq!(rate(&g, "ca.f540nr.l38"), Rate::new(774, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l38.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l38.dec"), "0774");
}

/// Scenario `CA-NR4`: Part-Year Resident High Earner (New York to California move
/// April 1, 2025, stock sale realized while resident, exemption phase-out to $0,
/// and Line 72 Behavioral Health Services Tax).
/// Source: `research/CA-540NR-SCENARIOS-2025.md` § Scenario CA-NR4.
#[test]
fn scenario_ca_nr4_part_year_single_high_earner_exemption_phaseout_and_bhst() {
    let g = eval_ca_540nr(
        "single",
        2_020_000,
        &[
            ("ca.residency.status", txt("part_year")),
            ("ca.f540nr.domicile_state", txt("CA")),
            (
                "ca.f540nr.became_resident_date",
                Value::Date(Date::new(2025, 4, 1)),
            ),
            ("ca.f540nr.state_before_ca", txt("NY")),
            ("ca.f540nr.days_in_ca", Value::Integer(275)),
            ("ca.f540nr.owned_ca_property", Value::Bool(true)),
            ("us.f1040.l1a", d(800_000)),
            ("us.f1040.l1z", d(800_000)),
            ("us.f1040.l2b", d(20_000)),
            ("us.f1040.l7", d(1_200_000)),
            ("us.w2.0.box1", d(800_000)),
            ("us.w2.0.box2", d(240_000)),
            ("us.w2.0.box15", txt("CA")),
            ("us.w2.0.box16", d(600_000)),
            ("us.w2.0.box17", d(65_000)),
            ("ca.interest.resident_amount", d(15_000)),
            ("ca.capital_gains.resident_amount", d(1_200_000)),
            ("ca.estimated_payments_made", d(160_000)),
        ],
    );

    assert!(
        g.get_diagnostics().is_empty(),
        "unexpected diagnostics in CA-NR4: {:?}",
        g.get_diagnostics()
    );

    // Schedule CA (540NR) Part I
    assert_eq!(text(&g, "ca.schcanr.p1.l2a.taxpayer"), "CA");
    assert_eq!(text(&g, "ca.schcanr.p1.l3.state_taxpayer"), "NY");
    assert_eq!(int(&g, "ca.schcanr.p1.l6.taxpayer"), 275);
    assert!(boolean(&g, "ca.schcanr.p1.l7.taxpayer"));

    // Schedule CA (540NR) Part II
    for (id, expected) in [
        ("ca.schcanr.l1z.a", 800_000),
        ("ca.schcanr.l1z.d", 800_000),
        ("ca.schcanr.l1z.e", 600_000),
        ("ca.schcanr.l2b.a", 20_000),
        ("ca.schcanr.l2b.d", 20_000),
        ("ca.schcanr.l2b.e", 15_000),
        ("ca.schcanr.l7.a", 1_200_000),
        ("ca.schcanr.l7.d", 1_200_000),
        ("ca.schcanr.l7.e", 1_200_000),
        ("ca.schcanr.s1.l10.a", 2_020_000),
        ("ca.schcanr.s1.l10.d", 2_020_000),
        ("ca.schcanr.s1.l10.e", 1_815_000),
        ("ca.schcanr.s1.l27.a", 2_020_000),
        ("ca.schcanr.s1.l27.d", 2_020_000),
        ("ca.schcanr.s1.l27.e", 1_815_000),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }

    // Schedule CA (540NR) Parts III & IV
    assert_eq!(money(&g, "ca.schcanr.s2.l30"), Money::from_dollars(5_706));
    assert_eq!(money(&g, "ca.schcanr.l1"), Money::from_dollars(1_815_000));
    assert_eq!(money(&g, "ca.schcanr.l2"), Money::from_dollars(5_706));
    assert_eq!(rate(&g, "ca.schcanr.l3"), Rate::new(8985, 10_000));
    assert_eq!(text(&g, "ca.schcanr.l3.int"), "0");
    assert_eq!(text(&g, "ca.schcanr.l3.dec"), "8985");
    assert_eq!(money(&g, "ca.schcanr.l4"), Money::from_dollars(5_127));
    assert_eq!(money(&g, "ca.schcanr.l5"), Money::from_dollars(1_809_873));

    // Form 540NR Line-by-Line
    for (id, expected) in [
        ("ca.f540nr.l7", 153),
        ("ca.f540nr.l11", 153),
        ("ca.f540nr.l12", 600_000),
        ("ca.f540nr.l13", 2_020_000),
        ("ca.f540nr.l14", 0),
        ("ca.f540nr.l15", 2_020_000),
        ("ca.f540nr.l16", 0),
        ("ca.f540nr.l17", 2_020_000),
        ("ca.f540nr.l18", 5_706),
        ("ca.f540nr.l19", 2_014_294),
        ("ca.f540nr.l31", 228_595),
        ("ca.f540nr.l32", 1_815_000),
        ("ca.f540nr.l35", 1_809_873),
        ("ca.f540nr.l37", 205_421),
        ("ca.f540nr.l39", 0),
        ("ca.f540nr.l40", 205_421),
        ("ca.f540nr.l42", 205_421),
        ("ca.f540nr.l62", 0),
        ("ca.f540nr.l63", 205_421),
        ("ca.f540nr.l71", 0),
        ("ca.f540nr.l72", 8_099),
        ("ca.f540nr.l74", 213_520),
        ("ca.f540nr.l81", 65_000),
        ("ca.f540nr.l82", 160_000),
        ("ca.f540nr.l88", 225_000),
        ("ca.f540nr.l92", 225_000),
        ("ca.f540nr.l101", 11_480),
        ("ca.f540nr.l103", 11_480),
        ("ca.f540nr.l111", 11_480),
        ("ca.f540nr.l125", 11_480),
        ("ca.summary.agi", 1_815_000),
        ("ca.summary.taxable_income", 1_809_873),
        ("ca.summary.total_tax", 213_520),
        ("ca.summary.total_payments", 225_000),
        ("ca.summary.refund", 11_480),
        ("ca.summary.amount_owed", 0),
    ] {
        assert_eq!(money(&g, id), Money::from_dollars(expected), "{id}");
    }
    assert_eq!(rate(&g, "ca.f540nr.l36"), Rate::new(1135, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l36.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l36.dec"), "1135");
    assert_eq!(rate(&g, "ca.f540nr.l38"), Rate::new(8985, 10_000));
    assert_eq!(text(&g, "ca.f540nr.l38.int"), "0");
    assert_eq!(text(&g, "ca.f540nr.l38.dec"), "8985");
}

#[test]
fn part_year_renters_credit_and_special_credits_proration() {
    // Part-year resident renting for 6..=12 months receives monthly prorated Renter's Credit
    for (months, single_expected, mfj_expected) in [
        (6, 30, 60),
        (7, 35, 70),
        (8, 40, 80),
        (9, 45, 90),
        (10, 50, 100),
        (11, 55, 110),
        (12, 60, 120),
    ] {
        let g_single = eval_ca_540nr(
            "single",
            45_000,
            &[
                ("ca.residency.status", txt("part_year")),
                ("ca.f540nr.days_in_ca", Value::Integer(200)),
                ("ca.renters.paid_rent_half_year", Value::Bool(true)),
                ("ca.renters.months_in_ca", Value::Integer(months)),
                ("us.f1040.l1a", d(45_000)),
                ("us.f1040.l1z", d(45_000)),
                ("us.w2.0.box15", txt("CA")),
                ("us.w2.0.box16", d(30_000)),
            ],
        );
        assert_eq!(
            money(&g_single, "ca.f540nr.l61"),
            Money::from_dollars(single_expected),
            "single months={months}"
        );

        let g_mfj = eval_ca_540nr(
            "mfj",
            90_000,
            &[
                ("ca.residency.status", txt("part_year")),
                ("ca.f540nr.days_in_ca", Value::Integer(200)),
                ("ca.renters.paid_rent_half_year", Value::Bool(true)),
                ("ca.renters.months_in_ca", Value::Integer(months)),
                ("us.f1040.l1a", d(90_000)),
                ("us.f1040.l1z", d(90_000)),
                ("us.w2.0.box15", txt("CA")),
                ("us.w2.0.box16", d(60_000)),
            ],
        );
        assert_eq!(
            money(&g_mfj, "ca.f540nr.l61"),
            Money::from_dollars(mfj_expected),
            "mfj months={months}"
        );
    }

    // Full-year nonresident is not eligible for Renter's Credit (requires CA resident >= 6 months)
    let g_nr = eval_ca_540nr(
        "single",
        45_000,
        &[
            ("ca.residency.status", txt("nonresident")),
            ("ca.f540nr.days_in_ca", Value::Integer(220)),
            ("ca.renters.paid_rent_half_year", Value::Bool(true)),
            ("ca.renters.months_in_ca", Value::Integer(8)),
            ("us.f1040.l1a", d(45_000)),
            ("us.f1040.l1z", d(45_000)),
            ("us.w2.0.box15", txt("CA")),
            ("us.w2.0.box16", d(30_000)),
        ],
    );
    assert_eq!(money(&g_nr, "ca.f540nr.l61"), Money::ZERO);

    // Special credit proration on Lines 51-55: Joint Custody HOH ($610 max, 30% of net tax)
    let g_special = eval_ca_540nr(
        "single",
        94_000,
        &[
            ("ca.residency.status", txt("nonresident")),
            ("ca.f540nr.joint_custody_hoh", Value::Bool(true)),
            ("us.f1040.l1a", d(90_000)),
            ("us.f1040.l1z", d(90_000)),
            ("us.f1040.l2b", d(4_000)),
            ("us.w2.0.box15", txt("CA")),
            ("us.w2.0.box16", d(60_000)),
        ],
    );
    // Base tax L31 = $4,651; personal exemption $153 -> net tax $4,498; 30% = $1,349 -> capped at $610
    assert_eq!(money(&g_special, "ca.f540nr.l51"), Money::from_dollars(610));
    assert_eq!(rate(&g_special, "ca.f540nr.l54"), Rate::new(6383, 10_000));
    // Prorated by Line 38 (0.6383): $610 * 0.6383 = $389.363 -> $389
    assert_eq!(money(&g_special, "ca.f540nr.l55"), Money::from_dollars(389));
}

#[test]
fn unsupported_scope_boundaries_emit_explicit_diagnostics() {
    for (fact, val) in [
        ("ca.f540nr.military", Value::Bool(true)),
        ("ca.other_state_tax_credit.claimed", Value::Bool(true)),
        ("ca.passthrough.apportionment_required", Value::Bool(true)),
        (
            "ca.stock_options.multistate_allocation_required",
            Value::Bool(true),
        ),
        (
            "ca.deferred_comp.nonresident_distribution",
            Value::Bool(true),
        ),
        ("ca.installment_sale.change_of_residency", Value::Bool(true)),
        ("ca.like_kind_exchange.ca_clawback", Value::Bool(true)),
        ("ca.alimony.pre2019_executed", Value::Bool(true)),
        (
            "ca.mfs.community_property_allocation_required",
            Value::Bool(true),
        ),
        ("ca.f540nr.l41_input", d(100)),
        ("ca.f540nr.l60_input", d(100)),
        ("ca.f540nr.l71_input", d(100)),
        ("ca.f540nr.l73_input", d(100)),
        ("ca.f540nr.l85_input", d(100)),
        ("ca.f540nr.l86_input", d(100)),
        ("ca.f540nr.l87_input", d(100)),
        ("ca.f540nr.l91_input", d(100)),
        ("ca.f540nr.l113_input", d(100)),
        ("ca.f540nr.l120_input", d(100)),
    ] {
        let g = eval_ca_540nr(
            "single",
            94_000,
            &[
                ("ca.residency.status", txt("nonresident")),
                ("us.f1040.l1a", d(90_000)),
                ("us.f1040.l1z", d(90_000)),
                ("us.w2.0.box15", txt("CA")),
                ("us.w2.0.box16", d(60_000)),
                (fact, val),
            ],
        );
        assert!(
            g.get_diagnostics()
                .iter()
                .any(|diag| diag.severity == Severity::Unsupported
                    && diag.ids.iter().any(|id| id == fact)),
            "expected Unsupported diagnostic referencing `{fact}`, got {:?}",
            g.get_diagnostics()
        );
    }
}

#[test]
fn interview_registry_registers_residency_and_540nr_questions() {
    let mut registry = InterviewRegistry::new();
    California2025.register_interview(&mut registry);
    let g_nr = eval_ca_540nr(
        "single",
        94_000,
        &[("ca.residency.status", txt("nonresident"))],
    );
    let visible: Vec<&str> = registry
        .questions()
        .iter()
        .filter(|q| q.condition.as_ref().is_none_or(|c| c(&g_nr)))
        .map(|q| q.fact.as_str())
        .collect();
    assert!(visible.contains(&"ca.residency.status"));
    assert!(visible.contains(&"ca.f540nr.domicile_state"));
    assert!(visible.contains(&"ca.f540nr.days_in_ca"));
    assert!(visible.contains(&"ca.schcanr.l1a.ca_source"));
    assert!(visible.contains(&"ca.interest.resident_amount"));
    assert!(visible.contains(&"ca.renters_credit.months_in_ca"));
}

#[test]
fn f540nr_and_schcanr_pdf_field_maps_validate_and_fill() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let f540nr_map = t4a_pdf::FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f540nr.fields.toml")).unwrap(),
    )
    .unwrap();
    let schcanr_map = t4a_pdf::FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/schcanr.fields.toml")).unwrap(),
    )
    .unwrap();

    let f540nr_pdf_path = root.join(&f540nr_map.pdf);
    let schcanr_pdf_path = root.join(&schcanr_map.pdf);
    if !f540nr_pdf_path.exists() || !schcanr_pdf_path.exists() {
        return;
    }

    let f540nr_doc = lopdf::Document::load(&f540nr_pdf_path).unwrap();
    let schcanr_doc = lopdf::Document::load(&schcanr_pdf_path).unwrap();

    f540nr_map.validate(&f540nr_doc).unwrap();
    schcanr_map.validate(&schcanr_doc).unwrap();

    // Fill Form 540NR and Schedule CA (540NR) with Scenario CA-NR1 values
    let mut f540nr_values = BTreeMap::new();
    f540nr_values.insert(
        "id.taxpayer.name.first".into(),
        t4a_pdf::Value::Text("JORDAN".into()),
    );
    f540nr_values.insert(
        "id.taxpayer.name.last".into(),
        t4a_pdf::Value::Text("TAYLOR".into()),
    );
    f540nr_values.insert(
        "id.taxpayer.ssn".into(),
        t4a_pdf::Value::Text("000005401".into()),
    );
    f540nr_values.insert("ca.f540nr.l1.single".into(), t4a_pdf::Value::Checkbox(true));
    f540nr_values.insert(
        "ca.f540nr.l19".into(),
        t4a_pdf::Value::Money(Money::from_dollars(88_294)),
    );
    f540nr_values.insert(
        "ca.f540nr.l31".into(),
        t4a_pdf::Value::Money(Money::from_dollars(4_651)),
    );
    f540nr_values.insert(
        "ca.f540nr.l35".into(),
        t4a_pdf::Value::Money(Money::from_dollars(56_358)),
    );
    f540nr_values.insert("ca.f540nr.l36.int".into(), t4a_pdf::Value::Text("0".into()));
    f540nr_values.insert(
        "ca.f540nr.l36.dec".into(),
        t4a_pdf::Value::Text("0527".into()),
    );
    f540nr_values.insert(
        "ca.f540nr.l74".into(),
        t4a_pdf::Value::Money(Money::from_dollars(2_872)),
    );
    f540nr_values.insert(
        "ca.f540nr.l125".into(),
        t4a_pdf::Value::Money(Money::from_dollars(128)),
    );
    t4a_pdf::fill(f540nr_doc, &f540nr_map, &f540nr_values).unwrap();

    let mut schcanr_values = BTreeMap::new();
    schcanr_values.insert(
        "id.taxpayer.name".into(),
        t4a_pdf::Value::Text("JORDAN TAYLOR".into()),
    );
    schcanr_values.insert(
        "id.taxpayer.ssn".into(),
        t4a_pdf::Value::Text("000005401".into()),
    );
    schcanr_values.insert(
        "ca.schcanr.p1.l1.domicile_state.taxpayer".into(),
        t4a_pdf::Value::Text("NV".into()),
    );
    schcanr_values.insert(
        "ca.schcanr.l1z.a".into(),
        t4a_pdf::Value::Money(Money::from_dollars(90_000)),
    );
    schcanr_values.insert(
        "ca.schcanr.l1z.e".into(),
        t4a_pdf::Value::Money(Money::from_dollars(60_000)),
    );
    schcanr_values.insert(
        "ca.schcanr.l1".into(),
        t4a_pdf::Value::Money(Money::from_dollars(60_000)),
    );
    schcanr_values.insert("ca.schcanr.l3.int".into(), t4a_pdf::Value::Text("0".into()));
    schcanr_values.insert(
        "ca.schcanr.l3.dec".into(),
        t4a_pdf::Value::Text("6383".into()),
    );
    schcanr_values.insert(
        "ca.schcanr.l5".into(),
        t4a_pdf::Value::Money(Money::from_dollars(56_358)),
    );
    t4a_pdf::fill(schcanr_doc, &schcanr_map, &schcanr_values).unwrap();
}

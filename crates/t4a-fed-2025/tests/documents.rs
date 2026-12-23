use std::collections::BTreeMap;
use t4a_fed_2025::register;
use t4a_graph::{Graph, Severity, Value};
use t4a_model::{Document, InterviewRegistry, Scenario};
use t4a_money::Money;

fn graph() -> Graph {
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
    g.set_value("us.eic.opt_out", Value::Bool(true));
    g
}
fn apply(g: &mut Graph, document: Document, index: usize) {
    let mut facts = BTreeMap::new();
    document.populate_graph_facts(index, &mut facts);
    for (id, value) in facts {
        g.set_value(id, value);
    }
    g.recompute_all();
}
fn amount(g: &Graph, id: &str, dollars: i64) {
    assert_eq!(
        g.get_value(id).as_money(),
        Some(Money::from_dollars(dollars)),
        "{id}"
    );
}
fn blocked(g: &Graph, fragment: &str) -> bool {
    g.get_diagnostics().iter().any(|d| {
        matches!(d.severity, Severity::Unsupported | Severity::Error)
            && d.ids.iter().any(|id| id.contains(fragment))
    })
}

#[test]
fn five_hand_computed_document_fixtures_and_incremental_recomputation() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic/2025");
    for name in [
        "documents-wages-investment",
        "documents-social-security",
        "documents-ira-basis",
        "documents-hsa-excess",
        "documents-early-retirement",
    ] {
        let scenario = Scenario::from_file(dir.join(format!("{name}.toml"))).unwrap();
        let mut g = graph();
        scenario.populate_graph(&mut g);
        assert!(
            g.get_diagnostics()
                .iter()
                .all(|d| !matches!(d.severity, Severity::Unsupported | Severity::Error)),
            "{name}: {:?}",
            g.get_diagnostics()
        );
        for (id, expected) in scenario.expected {
            assert_eq!(
                g.get_value(&id).as_money(),
                Some(expected.parse::<Money>().unwrap()),
                "{name} {id}"
            );
        }
        g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(95_000)));
        let values = g.values().clone();
        let diagnostics = g.get_diagnostics();
        g.recompute_all();
        assert_eq!(&values, g.values(), "{name}");
        assert_eq!(diagnostics, g.get_diagnostics(), "{name}");
    }
}

#[test]
fn w2_codes_do_not_duplicate_wages_and_uncollected_medicare_is_reconciled() {
    // W-2 recipient instructions pp.7,9: C/V included in box1; Q is exempt;
    // B/N go to Schedule2 and Form8959 line19, not federal income-tax withholding.
    let mut g = graph();
    apply(
        &mut g,
        Document::new("synthetic", "w2", "taxpayer")
            .with_box("1", Money::from_dollars(50_000))
            .with_box("5", Money::from_dollars(50_000))
            .with_box("6", Money::from_dollars(705))
            .with_box("12a.code", Value::Enum("B".into()))
            .with_box("12a.amount", Money::from_dollars(20))
            .with_box("12b.code", Value::Enum("C".into()))
            .with_box("12b.amount", Money::from_dollars(100))
            .with_box("12c.code", Value::Enum("Q".into()))
            .with_box("12c.amount", Money::from_dollars(500)),
        0,
    );
    amount(&g, "us.f1040.l1a", 50_000);
    amount(&g, "us.f1040.l1i", 500);
    amount(&g, "us.sch2.l13", 20);
    amount(&g, "us.f8959.l19", 725);
    amount(&g, "us.f1040.l25a", 0);
    g.set_value("us.w2.0.box12a.amount", Value::Money(Money::ZERO));
    amount(&g, "us.sch2.l13", 0);
}

#[test]
fn government_payments_rtaa_refund_interest_and_oid_withholding_route_once() {
    // Continuous-use 1099-G recipient instructions p.5 boxes1-5; OID p.5.
    let mut g = graph();
    apply(
        &mut g,
        Document::new("synthetic", "1099-g", "taxpayer")
            .with_box("1", Money::from_dollars(1000))
            .with_box("5", Money::from_dollars(200))
            .with_box("4", Money::from_dollars(100)),
        0,
    );
    g.set_value(
        "us.1099-g.0.interest",
        Value::Money(Money::from_dollars(50)),
    );
    apply(
        &mut g,
        Document::new("synthetic", "1099-oid", "taxpayer")
            .with_box("1", Money::from_dollars(100))
            .with_box("3", Money::from_dollars(20))
            .with_box("4", Money::from_dollars(10)),
        0,
    );
    amount(&g, "us.sch1.l7", 1000);
    amount(&g, "us.sch1.l8z", 200);
    amount(&g, "us.f1040.l2b", 150);
    amount(&g, "us.sch1.l18", 20);
    amount(&g, "us.f1040.l25b", 110);
    amount(&g, "us.f1040.l11a", 1330);
}

#[test]
fn private_activity_interest_is_a_subset_and_reaches_amt() {
    let mut g = graph();
    apply(
        &mut g,
        Document::new("synthetic", "1099-int", "taxpayer")
            .with_box("8", Money::from_dollars(1000))
            .with_box("9", Money::from_dollars(200)),
        0,
    );
    apply(
        &mut g,
        Document::new("synthetic", "1099-div", "taxpayer")
            .with_box("12", Money::from_dollars(500))
            .with_box("13", Money::from_dollars(100)),
        0,
    );
    amount(&g, "us.f1040.l2a", 1500);
    amount(&g, "us.f6251.l2g", 300);
    g.set_value("us.1099-int.0.box13", Value::Money(Money::from_dollars(50)));
    assert!(blocked(&g, "private_activity_premium_allocation"));
}

#[test]
fn source_withholding_cents_are_combined_before_destination_rounding() {
    let mut g = graph();
    apply(
        &mut g,
        Document::new("synthetic", "ssa-1099", "taxpayer")
            .with_box("5", Money::ZERO)
            .with_box("6", Money::from_cents(49)),
        0,
    );
    apply(
        &mut g,
        Document::new("synthetic", "1099-int", "taxpayer").with_box("4", Money::from_cents(49)),
        0,
    );
    amount(&g, "us.f1040.l25b", 1);
}

#[test]
fn forms5498_reconcile_contributions_and_values_without_duplicate_conversion_income() {
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(50_000)));
    apply(
        &mut g,
        Document::new("synthetic", "5498", "taxpayer")
            .with_box("1", Money::from_dollars(2000))
            .with_box("3", Money::from_dollars(5000))
            .with_box("5", Money::from_dollars(20_000))
            .with_box("7.ira", true),
        0,
    );
    amount(&g, "us.sch1.l20", 2000);
    amount(&g, "us.f1040.l4a", 0);
    amount(&g, "us.ira.taxpayer.account_value", 20_000);
    // The complete explicit ledger supersedes a late statement, rather than adding it.
    g.set_value(
        "us.ira_contributions.taxpayer",
        Value::Money(Money::from_dollars(3000)),
    );
    amount(&g, "us.sch1.l20", 3000);
    apply(
        &mut g,
        Document::new("synthetic", "5498-sa", "taxpayer")
            .with_box("2", Money::from_dollars(5000))
            .with_box("3", Money::from_dollars(1000))
            .with_box("5", Money::from_dollars(6000))
            .with_box("6.hsa", true),
        0,
    );
    // SA boxes2/3 are calendar-year totals and next-year deposits; they cannot infer
    // personal tax-year contributions or replace the owner contribution ledger.
    amount(&g, "us.documents.taxpayer.hsa_year_end_value", 6000);
    amount(&g, "us.f8889.l13", 0);
}

#[test]
fn unsupported_document_paths_are_explicit_and_clear_after_removal() {
    let mut g = graph();
    apply(
        &mut g,
        Document::new("synthetic", "1099-r", "taxpayer")
            .with_box("1", Money::from_dollars(10_000))
            .with_box("7", Value::Enum("7".into()))
            .with_box("7.ira_sep_simple", false),
        0,
    );
    assert!(blocked(&g, "box2a"));
    g.set_value("us.1099-r.0.box2a", Value::Money(Money::from_dollars(8000)));
    assert!(!blocked(&g, "box2a"));
    amount(&g, "us.f1040.l5b", 8000);
    // Every special code in the verified 2025 Table1 is rejected pending its own
    // transaction calculation, including numeric codes and valid combined codes.
    for code in [
        "3", "4", "5", "6", "8", "9", "A", "B", "C", "D", "E", "F", "G", "H", "J", "K", "L", "M",
        "N", "P", "Q", "R", "T", "U", "W", "Y7", "1M", "?",
    ] {
        g.set_value("us.1099-r.0.box7", Value::Enum(code.into()));
        assert!(blocked(&g, "box7"), "{code}");
    }
    for (kind, field) in [
        ("w2", "8"),
        ("1099-g", "6"),
        ("1099-div", "3"),
        ("5498", "4"),
        ("1098", "4"),
    ] {
        apply(
            &mut g,
            Document::new("synthetic", kind, "taxpayer").with_box(field, Money::from_dollars(100)),
            0,
        );
        assert!(blocked(&g, &format!("us.{kind}.0.box{field}")), "{kind}");
    }
}

#[test]
fn pub936_mapping_examples_require_mortgage_qualification_instead_of_automatic_points_deduction() {
    // Verified Pub936 pp.8-9: refinance $2000 points -> $67 or $550 with
    // improvements; seller-points example $1750 current; p15 $2500/.09=27778.
    // These calculations belong to Schedule A; a source box alone cannot prove them.
    for (interest, points) in [(0, 2000), (0, 1750), (2500, 0)] {
        let mut g = graph();
        apply(
            &mut g,
            Document::new("synthetic", "1098", "taxpayer")
                .with_box("1", Money::from_dollars(interest))
                .with_box("6", Money::from_dollars(points)),
            0,
        );
        assert!(blocked(&g, "us.1098.0"));
    }
}

#[test]
fn elective_deferrals_are_informational_up_to_the_line_1h_limit() {
    // i1040 (2025) p.24, Line 1h: $23,500 across all plans, $16,500 with only SIMPLE plans.
    let w2 = |code: &str, deferred: i64| {
        Document::new("synthetic", "w2", "taxpayer")
            .with_box("1", Money::from_dollars(80_000))
            .with_box("12a.code", Value::Enum(code.into()))
            .with_box("12a.amount", Money::from_dollars(deferred))
    };
    let mut g = graph();
    apply(&mut g, w2("D", 20_000), 0);
    apply(&mut g, w2("AA", 3_500), 1);
    amount(&g, "us.f1040.l1a", 160_000);
    assert!(!blocked(&g, "box12"), "{:?}", g.get_diagnostics());
    assert!(!blocked(&g, "excess_elective_deferrals"));
    g.set_value(
        "us.w2.1.box12a.amount",
        Value::Money(Money::from_dollars(3_501)),
    );
    g.recompute_all();
    assert!(blocked(
        &g,
        "us.documents.taxpayer.excess_elective_deferrals"
    ));

    let mut g = graph();
    apply(&mut g, w2("S", 16_500), 0);
    assert!(!blocked(&g, "excess_elective_deferrals"));
    g.set_value(
        "us.w2.0.box12a.amount",
        Value::Money(Money::from_dollars(16_501)),
    );
    g.recompute_all();
    assert!(blocked(
        &g,
        "us.documents.taxpayer.excess_elective_deferrals"
    ));
}

#[test]
fn i1040gi_lines_4a_and_5a_stay_blank_for_fully_taxable_distributions() {
    // i1040gi (2025) p.27: a fully taxable IRA distribution goes on line 4b, "don't make an entry
    // on line 4a"; p.28 says the same of line 5a for a fully taxable pension. The P05 oracle run
    // left both blank where we printed the gross amount.
    let mut g = graph();
    g.set_value("us.ira.taxpayer.prior_basis", Value::Money(Money::ZERO));
    g.set_value(
        "us.ira.taxpayer.year_end_value",
        Value::Money(Money::from_dollars(120_000)),
    );
    for (index, ira, gross, taxable) in [(0, true, 15_000, 15_000), (1, false, 38_000, 38_000)] {
        apply(
            &mut g,
            Document::new("synthetic", "1099-r", "taxpayer")
                .with_box("1", Money::from_dollars(gross))
                .with_box("2a", Money::from_dollars(taxable))
                .with_box("7", "7")
                .with_box("7.ira_sep_simple", ira),
            index,
        );
    }
    amount(&g, "us.f1040.l4a", 0);
    amount(&g, "us.f1040.l4b", 15_000);
    amount(&g, "us.f1040.l5a", 0);
    amount(&g, "us.f1040.l5b", 38_000);
    // A partly taxable pension still shows its gross amount on line 5a.
    g.set_value(
        "us.1099-r.1.box2a",
        Value::Money(Money::from_dollars(30_000)),
    );
    g.recompute_all();
    amount(&g, "us.f1040.l5a", 38_000);
    amount(&g, "us.f1040.l5b", 30_000);
}

#[test]
fn schedule_1a_parts_ii_to_iv_stay_blank_without_qualifying_amounts() {
    // Schedule 1-A (2025) pp.1-2: fill out Part II, III or IV only with qualified tips, overtime
    // or vehicle loan interest. The P05 oracle run left them blank where we printed lines
    // 8/9, 16/17 and 25/26. Part V (seniors) still uses line 3.
    let mut g = graph();
    g.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(60_000)));
    g.recompute_all();
    for line in ["8", "9", "16", "17", "25", "26", "13", "21", "30"] {
        amount(&g, &format!("us.sch1a.l{line}"), 0);
    }
    amount(&g, "us.sch1a.l31", 60_000);
}

#[test]
fn w2_box14_mandatory_ca_sdi_and_pfl_flow_to_scha_l5a_and_validate_slots() {
    // CA SDI & CA PFL are mandatory state taxes deductible on Schedule A Line 5a (irs.i1040sca.2025 p.3).
    let mut g = graph();
    apply(
        &mut g,
        Document::new("synthetic", "w2", "taxpayer")
            .with_box("1", Money::from_dollars(90_000))
            .with_box("17", Money::from_dollars(4_000))
            .with_box("14.0.label", "CA SDI")
            .with_box("14.0.amount", Money::from_cents(59_620))
            .with_box("14.1.label", "CA PFL")
            .with_box("14.1.amount", Money::from_cents(10_410)),
        0,
    );
    // 4000.00 + 596.20 + 104.10 = 4700.30 -> rounded to whole dollars: 4700.00.
    amount(&g, "us.scha.l5a", 4_700);
    assert!(!blocked(&g, "box14"));

    // CA VPDI / VDPI / NY 414(h) are informational / excluded from federal SALT with zero Unsupported.
    let mut g_info = graph();
    apply(
        &mut g_info,
        Document::new("synthetic", "w2", "taxpayer")
            .with_box("1", Money::from_dollars(90_000))
            .with_box("14.0.label", "CA VPDI")
            .with_box("14.0.amount", Money::from_dollars(300))
            .with_box("14.1.label", "VPDI")
            .with_box("14.1.amount", Money::from_dollars(150))
            .with_box("14.2.label", "NY 414(h)")
            .with_box("14.2.amount", Money::from_dollars(500)),
        0,
    );
    amount(&g_info, "us.scha.l5a", 0);
    assert!(!blocked(&g_info, "box14"));

    // Unrecognized Box 14 label emits Unsupported.
    let mut g_unk = graph();
    apply(
        &mut g_unk,
        Document::new("synthetic", "w2", "taxpayer")
            .with_box("1", Money::from_dollars(50_000))
            .with_box("14.0.label", "MISC_UNKN")
            .with_box("14.0.amount", Money::from_dollars(250)),
        0,
    );
    assert!(g_unk.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Unsupported && d.ids.iter().any(|id| id.contains("box14"))
    }));

    // Negative Box 14 amount emits Error.
    let mut g_neg = graph();
    apply(
        &mut g_neg,
        Document::new("synthetic", "w2", "taxpayer")
            .with_box("1", Money::from_dollars(50_000))
            .with_box("14.0.label", "CA SDI")
            .with_box("14.0.amount", Money::from_dollars(-50)),
        0,
    );
    assert!(
        g_neg.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Error && d.ids.iter().any(|id| id.contains("box14"))
        })
    );
}

#[test]
fn form_1099r_qcd_rules_cap_mfj_and_eligibility_checks() {
    // Eligible taxpayer (DOB 1954-05-01, age 71 in 2025): $25k IRA dist with $10k QCD.
    let mut g = graph();
    g.set_value(
        "us.taxpayer.dob",
        Value::Date("1954-05-01".parse().unwrap()),
    );
    apply(
        &mut g,
        Document::new("synthetic", "1099-r", "taxpayer")
            .with_box("1", Money::from_dollars(25_000))
            .with_box("2a", Money::from_dollars(25_000))
            .with_box("7", "7")
            .with_box("7.ira_sep_simple", true)
            .with_box("has_qcd", true)
            .with_box("qcd_amount", Money::from_dollars(10_000)),
        0,
    );
    amount(&g, "us.ira.taxpayer.qcd_excluded", 10_000);
    amount(&g, "us.f1040.l4a", 25_000);
    amount(&g, "us.f1040.l4b", 15_000);
    assert!(!g.get_diagnostics().iter().any(|d| {
        d.severity == Severity::Error
            && d.ids
                .iter()
                .any(|id| id.contains("qcd") || id.contains("dob"))
    }));

    // Annual cap: $108,000 per eligible owner in TY2025 (irs.n-24-80.2024 p.5; irs.i1040gi.2025 p.27).
    let mut g_cap = graph();
    g_cap.set_value(
        "us.taxpayer.dob",
        Value::Date("1950-01-01".parse().unwrap()),
    );
    apply(
        &mut g_cap,
        Document::new("synthetic", "1099-r", "taxpayer")
            .with_box("1", Money::from_dollars(120_000))
            .with_box("2a", Money::from_dollars(120_000))
            .with_box("7", "7")
            .with_box("7.ira_sep_simple", true)
            .with_box("has_qcd", true)
            .with_box("qcd_amount", Money::from_dollars(120_000)),
        0,
    );
    amount(&g_cap, "us.ira.taxpayer.qcd_excluded", 108_000);
    amount(&g_cap, "us.f1040.l4b", 12_000);

    // MFJ per-spouse cap: $108,000 taxpayer + $108,000 spouse = $216,000 combined exclusion.
    let mut g_mfj = graph();
    g_mfj.set_value("us.filing_status", Value::Enum("mfj".into()));
    g_mfj.set_value(
        "us.taxpayer.dob",
        Value::Date("1950-01-01".parse().unwrap()),
    );
    g_mfj.set_value("us.spouse.dob", Value::Date("1955-06-30".parse().unwrap()));
    apply(
        &mut g_mfj,
        Document::new("synthetic", "1099-r", "taxpayer")
            .with_box("1", Money::from_dollars(115_000))
            .with_box("2a", Money::from_dollars(115_000))
            .with_box("7", "7")
            .with_box("7.ira_sep_simple", true)
            .with_box("has_qcd", true)
            .with_box("qcd_amount", Money::from_dollars(115_000)),
        0,
    );
    apply(
        &mut g_mfj,
        Document::new("synthetic", "1099-r", "spouse")
            .with_box("1", Money::from_dollars(110_000))
            .with_box("2a", Money::from_dollars(110_000))
            .with_box("7", "7")
            .with_box("7.ira_sep_simple", true)
            .with_box("has_qcd", true)
            .with_box("qcd_amount", Money::from_dollars(110_000)),
        1,
    );
    amount(&g_mfj, "us.ira.taxpayer.qcd_excluded", 108_000);
    amount(&g_mfj, "us.ira.spouse.qcd_excluded", 108_000);
    amount(&g_mfj, "us.f1040.l4b", 9_000);

    // Under-age-70½ error (DOB 1956-01-01).
    let mut g_young = graph();
    g_young.set_value(
        "us.taxpayer.dob",
        Value::Date("1956-01-01".parse().unwrap()),
    );
    apply(
        &mut g_young,
        Document::new("synthetic", "1099-r", "taxpayer")
            .with_box("1", Money::from_dollars(10_000))
            .with_box("2a", Money::from_dollars(10_000))
            .with_box("7", "7")
            .with_box("7.ira_sep_simple", true)
            .with_box("has_qcd", true)
            .with_box("qcd_amount", Money::from_dollars(5_000)),
        0,
    );
    amount(&g_young, "us.ira.taxpayer.qcd_excluded", 0);
    assert!(
        g_young
            .get_diagnostics()
            .iter()
            .any(|d| { d.severity == Severity::Error && d.message.to_lowercase().contains("70") })
    );

    // Non-IRA 1099-R with QCD emits Error.
    let mut g_non_ira = graph();
    g_non_ira.set_value(
        "us.taxpayer.dob",
        Value::Date("1950-01-01".parse().unwrap()),
    );
    apply(
        &mut g_non_ira,
        Document::new("synthetic", "1099-r", "taxpayer")
            .with_box("1", Money::from_dollars(10_000))
            .with_box("2a", Money::from_dollars(10_000))
            .with_box("7", "7")
            .with_box("7.ira_sep_simple", false)
            .with_box("has_qcd", true)
            .with_box("qcd_amount", Money::from_dollars(2_000)),
        0,
    );
    assert!(
        g_non_ira.get_diagnostics().iter().any(|d| {
            d.severity == Severity::Error && d.ids.iter().any(|id| id.contains("qcd"))
        })
    );
}

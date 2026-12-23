//! Parity comparison: classification rules, report safety, and a round trip of every
//! synthetic parity scenario through our own printout (fixtures/parity/README.md).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use t4a_cli::parity::{
    LineStatus, OursSide, ParityError, Verdict, compare, run_parity, session_with_identity,
    write_report,
};
use t4a_extract::ExtractOutput;
use t4a_graph::Value;
use t4a_money::Money;

fn printout(forms: &[&str], values: &[(&str, &str)]) -> ExtractOutput {
    ExtractOutput {
        tax_year: 2025,
        pages_total: forms.len(),
        pages_recognised: forms.len(),
        duplicate_pages_skipped: 0,
        per_form_page_counts: forms.iter().map(|f| (f.to_string(), 1)).collect(),
        values: values
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        unmatched_amount_count: 0,
    }
}

fn readable() -> BTreeMap<String, String> {
    [
        ("us.f1040.l1z", "f1040"),
        ("us.f1040.l2b", "f1040"),
        ("us.f1040.l0.filing.single", "f1040"),
        ("us.schb.l4", "schb"),
        ("us.sch1a.l1", "sch1a"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

fn engine(values: &[(&str, Value)]) -> BTreeMap<String, Value> {
    values
        .iter()
        .map(|(k, v)| (k.to_string(), v.clone()))
        .collect()
}

fn money(n: i64) -> Value {
    Value::Money(Money::from_dollars(n))
}

fn status(report: &t4a_cli::parity::ParityReport, id: &str) -> LineStatus {
    report.rows.iter().find(|r| r.id == id).unwrap().status
}

#[test]
fn a_line_matches_only_when_the_oracle_prints_our_value() {
    // The engine and our printout say 80,000; the oracle says 99,999. Nothing else (no
    // scenario expectation) can turn this into a match.
    let eng = engine(&[("us.f1040.l1z", money(80_000))]);
    let ours: OursSide = Ok((
        printout(&["f1040"], &[("us.f1040.l1z", "80000")]),
        vec!["f1040".into()],
    ));
    let oracle = printout(&["f1040"], &[("us.f1040.l1z", "99999")]);
    let report = compare("s", "o.pdf", vec![], &eng, &readable(), &oracle, &ours);
    assert_eq!(status(&report, "us.f1040.l1z"), LineStatus::Differ);
    assert_eq!(report.verdict(), Verdict::Differences);
}

#[test]
fn blank_zero_and_unchecked_read_the_same() {
    let eng = engine(&[
        ("us.f1040.l1z", money(50_000)),
        ("us.f1040.l2b", money(0)),
        ("us.f1040.l0.filing.single", Value::Bool(true)),
    ]);
    let ours: OursSide = Ok((
        printout(
            &["f1040"],
            &[
                ("us.f1040.l1z", "50000"),
                ("us.f1040.l0.filing.single", "true"),
            ],
        ),
        vec!["f1040".into()],
    ));
    let oracle = printout(
        &["f1040"],
        &[
            ("us.f1040.l1z", "50,000.00"),
            ("us.f1040.l2b", "0"),
            ("us.f1040.l0.filing.single", "true"),
        ],
    );
    let report = compare("s", "o.pdf", vec![], &eng, &readable(), &oracle, &ours);
    assert!(report.rows.iter().all(|r| r.status == LineStatus::Match));
    assert_eq!(report.verdict(), Verdict::MatchOnComparedLines);
}

#[test]
fn oracle_values_without_an_engine_rule_and_render_defects_are_distinct() {
    let eng = engine(&[("us.f1040.l1z", money(50_000))]);
    let ours: OursSide = Ok((
        printout(&["f1040"], &[("us.f1040.l1z", "49000")]),
        vec!["f1040".into()],
    ));
    let oracle = printout(
        &["f1040"],
        &[("us.f1040.l1z", "49000"), ("us.f1040.l2b", "12")],
    );
    let report = compare("s", "o.pdf", vec![], &eng, &readable(), &oracle, &ours);
    // Oracle agrees with our printout but our printout disagrees with our engine.
    assert_eq!(status(&report, "us.f1040.l1z"), LineStatus::Render);
    assert_eq!(status(&report, "us.f1040.l2b"), LineStatus::NoRule);
}

#[test]
fn engine_lines_count_only_on_printed_forms_and_form_sets_are_compared() {
    // Schedule 1-A is computed but filed by neither side: not a difference.
    let eng = engine(&[
        ("us.f1040.l1z", money(50_000)),
        ("us.sch1a.l1", money(50_000)),
        ("us.schb.l4", money(2_000)),
    ]);
    let ours: OursSide = Ok((
        printout(&["f1040"], &[("us.f1040.l1z", "50000")]),
        vec!["f1040".into()],
    ));
    // The oracle files Schedule B, which our printout omitted.
    let oracle = printout(
        &["f1040", "schb"],
        &[("us.f1040.l1z", "50000"), ("us.schb.l4", "2000")],
    );
    let report = compare("s", "o.pdf", vec![], &eng, &readable(), &oracle, &ours);
    assert!(report.rows.iter().all(|r| r.id != "us.sch1a.l1"));
    assert_eq!(status(&report, "us.schb.l4"), LineStatus::Differ);
    assert_eq!(
        report.form_differences(),
        vec![("schb".to_string(), "oracle only")]
    );
}

#[test]
fn any_error_or_unsupported_diagnostic_makes_the_run_not_comparable() {
    // An unsupported upstream path can leave every downstream line looking right.
    let eng = engine(&[("us.f1040.l1z", money(50_000))]);
    let ours: OursSide = Ok((
        printout(&["f1040"], &[("us.f1040.l1z", "50000")]),
        vec!["f1040".into()],
    ));
    let oracle = printout(&["f1040"], &[("us.f1040.l1z", "50000")]);
    let report = compare(
        "s",
        "o.pdf",
        vec!["[Unsupported] Schedule E".into()],
        &eng,
        &readable(),
        &oracle,
        &ours,
    );
    assert_eq!(report.verdict(), Verdict::NotComparable);
}

#[test]
fn missing_printout_falls_back_to_engine_and_says_so() {
    let eng = engine(&[("us.f1040.l1z", money(50_000))]);
    let ours: OursSide = Err("identity missing".into());
    let oracle = printout(&["f1040"], &[("us.f1040.l1z", "50000")]);
    let report = compare("s", "o.pdf", vec![], &eng, &readable(), &oracle, &ours);
    assert_eq!(status(&report, "us.f1040.l1z"), LineStatus::Match);
    assert!(report.to_markdown().contains("identity missing"));
    assert!(report.form_differences().is_empty());
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("t4a_parity_test_{}_{name}", std::process::id()))
}

#[test]
fn report_never_overwrites_an_existing_file_or_lands_in_the_repo() {
    let report = compare(
        "s",
        "o.pdf",
        vec![],
        &BTreeMap::new(),
        &readable(),
        &printout(&[], &[]),
        &Err("n/a".into()),
    );
    // An existing path, as when --out aliases the scenario or the oracle PDF.
    let existing = temp("existing.md");
    std::fs::write(&existing, "keep").unwrap();
    assert!(matches!(
        write_report(&report, &existing),
        Err(ParityError::ReportExists)
    ));
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "keep");
    std::fs::remove_file(&existing).unwrap();

    let in_repo = root().join("target").join("parity-report-test.md");
    assert!(matches!(
        write_report(&report, &in_repo),
        Err(ParityError::ReportInRepo)
    ));

    let fresh = temp("fresh.md");
    write_report(&report, &fresh).unwrap();
    assert!(
        std::fs::read_to_string(&fresh)
            .unwrap()
            .contains("# Parity report")
    );
    std::fs::remove_file(&fresh).unwrap();
}

/// Schedule CA (540) Part I prints Section A (Form 1040 lines, `ca.schca.l*`) and Sections B/C
/// (Schedule 1 lines, `ca.schca.s1.l*`) under the ids of `forms/2025/schca.fields.toml`, so a
/// printout carrying differences in every section reads back with the engine's ids and amounts.
#[test]
fn schedule_ca_sections_a_b_and_c_print_and_read_back() {
    let scenario: t4a_model::Scenario = r#"
[meta]
id = "synthetic-2025-schca-sections"
tax_year = 2025
jurisdictions = ["us", "ca"]
provenance = "synthetic"
source = "Synthetic regression for Schedule CA (540) Part I ids"

[facts]
"us.filing_status" = "single"
"us.taxpayer.marital_status_dec31" = "never_married"
"us.taxpayer.dob" = "1985-02-03"
"us.taxpayer.ssn_valid_for_employment" = true
"us.eic.opt_out" = true
"us.taxpayer.is_eligible_educator" = true
"us.taxpayer.educator_expenses" = "250.00"
"ca.residency" = "full_year_resident"
"ca.health_coverage.full_year" = true
"ca.use_tax.method" = "none"
"ca.ftb3514.opt_out" = true
"ca.interest.other_state_municipal" = "150.00"

[[documents]]
kind = "w2"
owner = "taxpayer"
boxes = { "1" = "52000.00", "2" = "5200.00", "15" = "CA", "16" = "52000.00", "17" = "1800.00" }

[[documents]]
kind = "1099-int"
owner = "taxpayer"
boxes = { "1" = "300.00", "3" = "700.00" }

[[documents]]
kind = "1099-g"
owner = "taxpayer"
boxes = { "1" = "4000.00" }
"#
    .parse()
    .unwrap();
    let session = session_with_identity(&scenario, &BTreeMap::new()).unwrap();
    let pdf = temp("schca-sections.pdf");
    let response = session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: pdf.display().to_string(),
        })
        .unwrap();
    let printed = t4a_extract::extract_file(&pdf).unwrap();
    std::fs::remove_file(&pdf).unwrap();
    assert!(response.forms.iter().any(|f| f == "schca"), "{response:?}");

    let expected = [
        // Section A
        ("ca.schca.l1a.a", "52000"),
        ("ca.schca.l1z.a", "52000"),
        ("ca.schca.l2b.c", "150"),
        ("ca.schca.l2b.a", "1000"),
        ("ca.schca.l2b.b", "700"),
        // Section B
        ("ca.schca.s1.l7.a", "4000"),
        ("ca.schca.s1.l7.b", "4000"),
        ("ca.schca.s1.l10.a", "57000"),
        ("ca.schca.s1.l10.b", "4700"),
        ("ca.schca.s1.l10.c", "150"),
        // Section C
        ("ca.schca.s1.l11.a", "250"),
        ("ca.schca.s1.l11.b", "250"),
        ("ca.schca.s1.l26.a", "250"),
        ("ca.schca.s1.l26.b", "250"),
        ("ca.schca.s1.l27.a", "56750"),
        ("us.f1040.l11b", "56750"),
        ("ca.f540.l14", "4450"),
        ("ca.f540.l16", "150"),
        ("ca.schca.s1.l27.b", "4450"),
        ("ca.schca.s1.l27.c", "150"),
    ];
    for (id, amount) in expected {
        assert_eq!(
            printed.values.get(id).map(String::as_str),
            Some(amount),
            "{id}"
        );
    }
}

#[test]
fn parity_refuses_non_synthetic_scenarios() {
    let scenario = root().join("fixtures/ats/2025/ats-2025-s01.toml");
    let err = run_parity(&scenario, Path::new("unused.pdf"), None).unwrap_err();
    assert!(matches!(err, ParityError::NotSynthetic(_)));
}

#[test]
fn schedule_b_payer_amounts_survive_the_actual_pdf_export() {
    // Registered official f1040sb (2025) p.1 requires payer amounts at lines 1/5.
    let scenario = t4a_model::Scenario::from_file(
        root().join("fixtures/parity/2025/parity-2025-p02-mfj-investor.toml"),
    )
    .unwrap();
    let identity = BTreeMap::from([
        (
            "id.1099-int.0.payer.name".into(),
            "Synthetic Interest Payer".into(),
        ),
        (
            "id.1099-div.0.payer.name".into(),
            "Synthetic Dividend Payer".into(),
        ),
    ]);
    let session = session_with_identity(&scenario, &identity).unwrap();
    let path = temp("schedule-b-payers.pdf");
    session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: path.display().to_string(),
        })
        .unwrap();
    let printed = t4a_extract::extract_file(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    assert_eq!(printed.values["us.schb.l1.0.amount"], "2300");
    assert_eq!(printed.values["us.schb.l5.0.amount"], "4800");
    assert!(!printed.values.keys().any(|id| id.ends_with(".payer")));
}

#[test]
fn schedule_c_expenses_print_on_their_own_part_ii_lines() {
    // Schedule C (2025) p.1, Part II: each expense is entered on its own line 8-27a and line 28
    // adds lines 8 through 27b. The P04 oracle run found lines 8, 18, 22, 24a and 25 blank on
    // our printout although line 28 included them.
    let scenario = t4a_model::Scenario::from_file(
        root().join("fixtures/parity/2025/parity-2025-p04-self-employed.toml"),
    )
    .unwrap();
    let session = session_with_identity(&scenario, &BTreeMap::new()).unwrap();
    let path = temp("schedule-c-expenses.pdf");
    session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: path.display().to_string(),
        })
        .unwrap();
    let printed = t4a_extract::extract_file(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    for (id, amount) in [
        ("us.schc.0.l8", "1200"),
        ("us.schc.0.l18", "2400"),
        ("us.schc.0.l22", "900"),
        ("us.schc.0.l24a", "1800"),
        ("us.schc.0.l25", "600"),
        ("us.schc.0.l28", "6900"),
        ("us.schc.0.l31", "89100"),
    ] {
        assert_eq!(
            printed.values.get(id).map(String::as_str),
            Some(amount),
            "{id}"
        );
    }
}

#[test]
fn hoh_children_printout_fills_schedule_8812_dependents_and_ftb_3514_part_i() {
    // The P03 oracle run found our printout blank where the forms ask for entries:
    // - Schedule 8812 (2025) pp.1-2: the field map's line ids did not reach the engine's lines.
    //   With 16b under $5,100, the line 20 "Next" note says to skip Part II-B (lines 21-26).
    // - i1040gi (2025) pp.17-18, 41: the Dependents rows (5) and (7) boxes.
    // - FTB 3514 Booklet (2025) pp.4-5: Part I lines 1a-3 and Part II line 4. Per p.10 (Step 10),
    //   Part IX line 34 is completed only for the Foster Youth Tax Credit.
    let scenario = t4a_model::Scenario::from_file(
        root().join("fixtures/parity/2025/parity-2025-p03-hoh-children.toml"),
    )
    .unwrap();
    let session = session_with_identity(&scenario, &BTreeMap::new()).unwrap();
    let path = temp("hoh-children-credits.pdf");
    session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: path.display().to_string(),
        })
        .unwrap();
    let printed = t4a_extract::extract_file(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    for (id, value) in [
        ("us.sch8812.l1", "24585"),
        ("us.sch8812.l12", "4400"),
        ("us.sch8812.l12.yes", "true"),
        ("us.sch8812.l16b", "3400"),
        ("us.sch8812.l19.yes", "true"),
        ("us.sch8812.l20", "3300"),
        ("us.sch8812.l20.next.no", "true"),
        ("us.sch8812.l27", "3300"),
        ("us.f1040.l0.dependent.0.lived", "true"),
        ("us.f1040.l0.dependent.0.us", "true"),
        ("us.f1040.l0.dependent.0.ctc", "true"),
        ("us.f1040.l0.dependent.1.ctc", "true"),
        ("ca.f3514.l1a.no", "true"),
        ("ca.f3514.l1b.no", "true"),
        ("ca.f3514.l2", "24585"),
        ("ca.f3514.l3", "6894"),
        ("ca.f3514.l4", "85"),
        ("ca.f3532.l1a", "true"),
        ("ca.f3532.l2a", "true"),
        ("ca.f3532.l5", "365"),
    ] {
        assert_eq!(
            printed.values.get(id).map(String::as_str),
            Some(value),
            "{id}"
        );
    }
    for id in [
        "us.sch8812.l21",
        "us.sch8812.l23",
        "us.sch8812.l24",
        "us.sch8812.l26",
        "us.f1040.l0.dependent.0.odc",
        "ca.f3514.l34",
        "ca.f3532.l1b",
        "ca.f3532.l2b",
        "ca.f3532.l3a.yes",
        "ca.f3532.l3a.no",
        "ca.f3532.l3b.yes",
        "ca.f3532.l3b.no",
        "ca.f3532.l4",
    ] {
        assert!(
            printed
                .values
                .get(id)
                .is_none_or(|v| v == "0" || v.is_empty()),
            "{id} printed {:?}",
            printed.values.get(id)
        );
    }
}

/// Every parity scenario, printed by us and read back as if it were the oracle, must match
/// on every compared line. This proves the comparison path end to end before any oracle run,
/// and pins which forms each scenario files.
fn parity_scenario_round_trip(id: &str, forms: &[&str]) {
    let path = root().join(format!("fixtures/parity/2025/{id}.toml"));
    let scenario = t4a_model::Scenario::from_file(&path).unwrap();
    let session = session_with_identity(&scenario, &BTreeMap::new()).unwrap();
    let pdf = temp(&format!("{id}.pdf"));
    let response = session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: pdf.display().to_string(),
        })
        .unwrap();
    assert_eq!(response.forms, forms, "{id}");
    let report = run_parity(&path, &pdf, None).unwrap();
    std::fs::remove_file(&pdf).unwrap();
    assert_eq!(
        report.verdict(),
        Verdict::MatchOnComparedLines,
        "{}",
        report.summary()
    );
    assert!(report.rows.len() > 50, "{id} compared too few lines");
    assert!(
        !report
            .rows
            .iter()
            .any(|r| r.id.starts_with("ca.schca.") && r.status == LineStatus::NoRule),
        "{id}: Schedule CA line without an engine rule"
    );
    if id == "parity-2025-p06-foreign-accounts" {
        for line in ["us.schb.l7a.yes", "us.schb.l7a.fbar.yes", "us.schb.l8.no"] {
            assert_eq!(status(&report, line), LineStatus::Match, "{id} {line}");
        }
    }
    if forms.contains(&"f3532") {
        // FTB 540 Booklet (2025) p.5: an HOH return carries FTB 3532.
        assert_eq!(status(&report, "ca.f3532.l5"), LineStatus::Match, "{id}");
        if id == "parity-2025-p08-hoh-dependent-parent" {
            // f3532 (2025) lines 1b, 2d, 3a/3b, 4: surviving spouse, dependent parent, age >= 19, gross income.
            for line in [
                "ca.f3532.l1b",
                "ca.f3532.l2d",
                "ca.f3532.l3a.no",
                "ca.f3532.l3b.no",
                "ca.f3532.l4",
            ] {
                assert_eq!(status(&report, line), LineStatus::Match, "{id} {line}");
            }
        } else {
            assert_eq!(status(&report, "ca.f3532.l2a"), LineStatus::Match, "{id}");
            let marital_line = if id == "parity-2025-p07-hoh-divorced-student" {
                // f3532 (2025) lines 1d, 3a/3b: final decree, adult student, not disabled.
                for line in ["ca.f3532.l3a.yes", "ca.f3532.l3b.no"] {
                    assert_eq!(status(&report, line), LineStatus::Match, "{id} {line}");
                }
                "ca.f3532.l1d"
            } else {
                "ca.f3532.l1a"
            };
            assert_eq!(status(&report, marital_line), LineStatus::Match, "{id}");
        }
    }
    if forms.contains(&"schca") {
        // Section A lines print under the field map's ids, so they are compared.
        for line in ["ca.schca.l5b.a", "ca.schca.l6b.a", "ca.schca.l6b.b"] {
            assert_eq!(status(&report, line), LineStatus::Match, "{id} {line}");
        }
    }
}

// Individual tests let libtest schedule the expensive PDF cases in parallel and
// report each scenario separately. Their temporary PDF names include the scenario.
#[test]
fn parity_round_trip_p01_single_w2() {
    parity_scenario_round_trip("parity-2025-p01-single-w2", &["f1040", "f540"]);
}

#[test]
fn parity_round_trip_p02_mfj_investor() {
    parity_scenario_round_trip(
        "parity-2025-p02-mfj-investor",
        &[
            "f1040", "sch2", "scha", "schb", "schd", "f8959", "f8960", "f1040v", "f540",
        ],
    );
}

#[test]
fn parity_round_trip_p03_hoh_children() {
    parity_scenario_round_trip(
        "parity-2025-p03-hoh-children",
        &["f1040", "scheic", "sch8812", "f540", "f3514", "f3532"],
    );
}

#[test]
fn parity_round_trip_p04_self_employed() {
    parity_scenario_round_trip(
        "parity-2025-p04-self-employed",
        &["f1040", "sch1", "sch2", "schc", "schse", "f8995", "f1040v"],
    );
}

#[test]
fn parity_round_trip_p05_retirees() {
    parity_scenario_round_trip(
        "parity-2025-p05-retirees",
        &["f1040", "sch1a", "schb", "f540", "schca"],
    );
}

#[test]
fn parity_round_trip_p06_foreign_accounts() {
    // Schedule B is filed because of foreign accounts alone (interest is below
    // the threshold); the shared assertions check its Part III boxes.
    parity_scenario_round_trip("parity-2025-p06-foreign-accounts", &["f1040", "schb"]);
}

#[test]
fn parity_round_trip_p07_hoh_divorced_student() {
    parity_scenario_round_trip(
        "parity-2025-p07-hoh-divorced-student",
        &["f1040", "scheic", "sch8812", "f540", "f3514", "f3532"],
    );
}

#[test]
fn parity_round_trip_p08_hoh_dependent_parent() {
    parity_scenario_round_trip(
        "parity-2025-p08-hoh-dependent-parent",
        &["f1040", "sch8812", "f540", "f3532"],
    );
}

#[test]
fn parity_round_trip_p09_dependent_care() {
    parity_scenario_round_trip(
        "parity-2025-p09-dependent-care",
        &["f1040", "sch3", "f2441", "sch8812", "f540", "f3506"],
    );
}

#[test]
fn parity_round_trip_p10_education_8863() {
    parity_scenario_round_trip(
        "parity-2025-p10-education-8863",
        &["f1040", "sch3", "f8863", "f540"],
    );
}

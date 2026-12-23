use t4a_graph::{Date, Graph, Value};
use t4a_model::document::{
    W2Box14Category, classify_w2_box14_label, normalize_ein, parse_doc_box_value,
};
use t4a_model::{
    Choice, Document, FilingStatus, InterviewRegistry, PersonIdentity, QuestionDef, QuestionKind,
    ResidencyKind, ResidencyPeriod, SaveFile, Scenario,
};
use t4a_money::Money;

#[test]
fn test_filing_status() {
    assert_eq!("mfj".parse::<FilingStatus>().unwrap(), FilingStatus::Mfj);
    assert_eq!(FilingStatus::Mfj.as_str(), "mfj");
    assert!(FilingStatus::Mfj.is_married());
    assert!(!FilingStatus::Single.is_married());
}

#[test]
fn test_person_identity_redaction() {
    let id = PersonIdentity {
        first_name: Some("Jane".to_string()),
        middle_initial: None,
        last_name: Some("Doe".to_string()),
        ssn_or_itin: Some("synthetic-taxpayer-id".to_string()),
    };

    let debug_str = format!("{:?}", id);
    let display_str = format!("{}", id);

    assert_eq!(debug_str, "[REDACTED IDENTITY]");
    assert_eq!(display_str, "[REDACTED IDENTITY]");
    assert!(!debug_str.contains("Jane"));
    assert!(!debug_str.contains("synthetic-taxpayer-id"));
}

#[test]
fn test_scenario_loader() {
    let toml_str = r#"
[meta]
id = "demo-s01"
tax_year = 2025
jurisdictions = ["us", "demo_state"]
provenance = "synthetic"
source = "Demo Scenario 1"
notes = "Toy scenario for engine proof"

[facts]
"us.filing_status" = "mfj"
"us.taxpayer.dob" = "1980-05-01"
"us.spouse.dob" = "1982-03-15"

[[documents]]
kind = "w2"
owner = "taxpayer"
boxes = { "1" = "50000.00", "2" = "4000.00" }

[[documents]]
kind = "w2"
owner = "spouse"
boxes = { "1" = "35000.00", "2" = "2500.00" }

[expected]
"us.demo.l1" = "85000"
"#;

    let scenario = Scenario::from_toml_str(toml_str).unwrap();
    assert_eq!(scenario.meta.tax_year, 2025);
    assert_eq!(scenario.documents.len(), 2);

    let mut graph = Graph::new();
    scenario.populate_graph(&mut graph);

    assert_eq!(
        graph.get_value("us.filing_status"),
        &Value::Enum("mfj".to_string())
    );
    assert_eq!(
        graph.get_value("us.taxpayer.dob"),
        &Value::Date(Date::new(1980, 5, 1))
    );
    assert_eq!(
        graph.get_value("us.w2.0.box1"),
        &Value::Money(Money::from_dollars(50_000))
    );
    assert_eq!(
        graph.get_value("us.w2.1.box1"),
        &Value::Money(Money::from_dollars(35_000))
    );
    assert_eq!(graph.get_value("us.w2.count"), &Value::Integer(2));
}

#[test]
fn test_save_file_round_trip() {
    let mut save = SaveFile::new(2025, vec!["us".to_string(), "ca".to_string()]);
    save.facts.insert(
        "us.filing_status".to_string(),
        Value::Enum("single".to_string()),
    );
    let doc = Document::new("doc-0", "w2", "taxpayer")
        .with_box("1", Value::Money(Money::from_dollars(45_000)));
    save.documents.push(doc);

    let bytes = save.to_json_bytes().unwrap();
    let loaded = SaveFile::from_json_bytes(&bytes).unwrap();

    assert_eq!(save, loaded);
    assert_eq!(loaded.schema_version, 1);
}

#[test]
fn test_interview_registry_and_conditional_questions() {
    let mut registry = InterviewRegistry::new();
    registry.add_section("filing_status", "Filing Status");
    registry.add_section("spouse_info", "Spouse Information");

    registry.register_question(
        QuestionDef::new(
            "us.filing_status",
            QuestionKind::Choice,
            "filing_status",
            "What is your filing status?",
        )
        .with_choices(vec![
            Choice::new("single", "Single"),
            Choice::new("mfj", "Married Filing Jointly"),
        ])
        .with_required(true),
    );

    // Spouse DOB question is only relevant if married
    registry.register_question(
        QuestionDef::new(
            "us.spouse.dob",
            QuestionKind::Date,
            "spouse_info",
            "What is your spouse's date of birth?",
        )
        .with_condition(|graph| {
            matches!(
                graph.get_value("us.filing_status"),
                Value::Enum(s) if s == "mfj" || s == "mfs"
            )
        }),
    );

    let mut graph = Graph::new();
    graph.set_value("us.filing_status", Value::Enum("single".to_string()));

    // Page 1: filing status
    let page1 = registry.get_page(Some("filing_status"), &graph).unwrap();
    assert_eq!(page1.questions.len(), 1);
    assert_eq!(page1.questions[0].fact, "us.filing_status");
    assert_eq!(page1.progress.done, 1);
    assert_eq!(page1.progress.total, 1); // spouse question not relevant yet!

    // If filing status changed to MFJ:
    graph.set_value("us.filing_status", Value::Enum("mfj".to_string()));
    let page2 = registry.get_page(Some("spouse_info"), &graph).unwrap();
    assert_eq!(page2.questions.len(), 1);
    assert_eq!(page2.questions[0].fact, "us.spouse.dob");
    assert_eq!(page2.progress.done, 1);
    assert_eq!(page2.progress.total, 2); // now total is 2!
}

#[test]
fn test_residency_period() {
    let p = ResidencyPeriod::full_year("ca");
    assert_eq!(p.kind, ResidencyKind::FullYearResident);
    assert_eq!(p.state, "ca");
}

#[test]
fn test_load_all_ats_2025_scenarios() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let fixtures_dir = std::path::Path::new(&manifest_dir).join("../../fixtures/ats/2025");
    let mut count = 0;
    for entry in std::fs::read_dir(&fixtures_dir).expect("fixtures/ats/2025 exists") {
        let entry = entry.unwrap();
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("toml") {
            let scenario = Scenario::from_file(&path).unwrap();
            assert_eq!(scenario.meta.tax_year, 2025);
            assert_eq!(scenario.meta.provenance, "irs-ats");
            let mut graph = Graph::new();
            scenario.populate_graph(&mut graph);
            count += 1;
        }
    }
    assert_eq!(count, 8, "All 8 in-scope ATS scenarios must be loadable");
}

#[test]
fn test_normalize_ein() {
    assert_eq!(
        normalize_ein("12-3456789"),    // pii-ok: synthetic test EIN
        Some("12-3456789".to_string())  // pii-ok: synthetic test EIN
    );
    assert_eq!(
        normalize_ein(" 123456789 "),   // pii-ok: synthetic test EIN
        Some("12-3456789".to_string())  // pii-ok: synthetic test EIN
    );
    assert_eq!(normalize_ein(""), None);
    assert_eq!(normalize_ein("   "), None);
    assert_eq!(normalize_ein("12-345"), None);
    assert_eq!(normalize_ein("12-345678A"), None);
}

#[test]
fn test_w2_employer_key_from_box_b_and_override() {
    let mut save = SaveFile::new(2025, vec!["us".to_string()]);
    save.documents.push(
        Document::new("doc-0", "w2", "taxpayer")
            .with_box("1", Value::Money(Money::from_dollars(60_000)))
            .with_box("b", Value::Text("123456789".into())), // pii-ok: synthetic test EIN
    );
    save.documents.push(
        Document::new("doc-1", "w2", "taxpayer")
            .with_box("1", Value::Money(Money::from_dollars(50_000)))
            .with_box("b", Value::Text("98-7654321".into())), // pii-ok: synthetic test EIN
    );
    save.documents.push(
        Document::new("doc-2", "w2", "taxpayer")
            .with_box("1", Value::Money(Money::from_dollars(10_000)))
            .with_box("b", Value::Text("invalid-ein".into())),
    );
    save.facts.insert(
        "us.w2.1.employer_key".to_string(),
        Value::Text("override-emp".into()),
    );

    let mut graph = Graph::new();
    save.populate_graph(&mut graph);

    assert_eq!(
        graph.get_value("us.w2.0.employer_key"),
        &Value::Text("12-3456789".into()) // pii-ok: synthetic test EIN
    );
    assert_eq!(
        graph.get_value("us.w2.1.employer_key"),
        &Value::Text("override-emp".into())
    );
    assert!(graph.get_value("us.w2.2.employer_key").is_absent());
}

#[test]
fn test_w2_box12_overflow_ty2025_continuation_projection() {
    let mut save = SaveFile::new(2025, vec!["us".to_string(), "ca".to_string()]);
    let w2 = Document::new("doc-0", "w2", "taxpayer")
        .with_box("b", Value::Text("12-3456789".into())) // pii-ok: synthetic test EIN
        .with_box("1", Value::Money(Money::from_dollars(120_000)))
        .with_box("12a.code", Value::Enum("C".into()))
        .with_box("12a.amount", Value::Money(Money::from_dollars(180)))
        .with_box("12b.code", Value::Enum("D".into()))
        .with_box("12b.amount", Value::Money(Money::from_dollars(23_500)))
        .with_box("12c.code", Value::Enum("DD".into()))
        .with_box("12c.amount", Value::Money(Money::from_dollars(14_200)))
        .with_box("12d.code", Value::Enum("V".into()))
        .with_box("12d.amount", Value::Money(Money::from_dollars(5_000)))
        .with_box("12.4.code", Value::Enum("W".into()))
        .with_box("12.4.amount", Value::Money(Money::from_dollars(4_300)))
        .with_box("12.5.code", Value::Enum("AA".into()))
        .with_box("12.5.amount", Value::Money(Money::from_dollars(1_000)));
    save.documents.push(w2);

    let mut graph = Graph::new();
    save.populate_graph(&mut graph);

    // Real W-2 count remains 1 and primary W-2 has no 12.4 / 12.5 nodes (avoiding double count).
    assert_eq!(graph.get_value("us.w2.count"), &Value::Integer(1));
    assert!(graph.get_value("us.w2.0.box12.4.code").is_absent());
    assert!(graph.get_value("us.w2.0.box12.5.code").is_absent());

    // Overflow items 5 & 6 land on continuation W-2 index 1 with box12a..b.
    assert_eq!(
        graph.get_value("us.w2.1.owner"),
        &Value::Enum("taxpayer".into())
    );
    assert_eq!(
        graph.get_value("us.w2.1.employer_key"),
        &Value::Text("12-3456789".into()) // pii-ok: synthetic test EIN
    );
    assert_eq!(
        graph.get_value("us.w2.1.box12a.code"),
        &Value::Enum("W".into())
    );
    assert_eq!(
        graph.get_value("us.w2.1.box12a.amount"),
        &Value::Money(Money::from_dollars(4_300))
    );
    assert_eq!(
        graph.get_value("us.w2.1.box12b.code"),
        &Value::Enum("AA".into())
    );
    assert_eq!(
        graph.get_value("us.w2.1.box12b.amount"),
        &Value::Money(Money::from_dollars(1_000))
    );
}

#[test]
fn test_w2_box12_overflow_ty2025_preserves_second_w2_index_and_pa_box16() {
    let mut save = SaveFile::new(2025, vec!["us".to_string(), "pa".to_string()]);
    let w2_0 = Document::new("doc-0", "w2", "taxpayer")
        .with_box("b", Value::Text("11-2233445".into())) // pii-ok: synthetic test EIN
        .with_box("1", Value::Money(Money::from_dollars(80_000)))
        .with_box("15", Value::Text("PA".into()))
        .with_box("16", Value::Money(Money::from_dollars(82_000)))
        .with_box("12a.code", Value::Enum("C".into()))
        .with_box("12a.amount", Value::Money(Money::from_dollars(100)))
        .with_box("12b.code", Value::Enum("D".into()))
        .with_box("12b.amount", Value::Money(Money::from_dollars(2_000)))
        .with_box("12c.code", Value::Enum("DD".into()))
        .with_box("12c.amount", Value::Money(Money::from_dollars(9_000)))
        .with_box("12d.code", Value::Enum("W".into()))
        .with_box("12d.amount", Value::Money(Money::from_dollars(3_000)))
        .with_box("12.4.code", Value::Enum("E".into()))
        .with_box("12.4.amount", Value::Money(Money::from_dollars(1_500)));
    let w2_1 = Document::new("doc-1", "w2", "spouse")
        .with_box("1", Value::Money(Money::from_dollars(50_000)));
    save.documents.push(w2_0);
    save.documents.push(w2_1);

    let mut graph = Graph::new();
    save.populate_graph(&mut graph);

    assert_eq!(graph.get_value("us.w2.count"), &Value::Integer(2));
    assert_eq!(
        graph.get_value("us.w2.1.box1"),
        &Value::Money(Money::from_dollars(50_000))
    );
    assert_eq!(
        graph.get_value("us.w2.1.owner"),
        &Value::Enum("spouse".into())
    );
    // Continuation lands at index 2 (after both real W-2s), carrying PA Box 16 = $0 guard.
    assert_eq!(
        graph.get_value("us.w2.2.box12a.code"),
        &Value::Enum("E".into())
    );
    assert_eq!(graph.get_value("us.w2.2.box15"), &Value::Text("PA".into()));
    assert_eq!(graph.get_value("us.w2.2.box16"), &Value::Money(Money::ZERO));
}

#[test]
fn test_w2_box12_overflow_ty2026_stays_direct_on_primary_w2() {
    let mut save = SaveFile::new(2026, vec!["us".to_string()]);
    let w2 = Document::new("doc-0", "w2", "taxpayer")
        .with_box("1", Value::Money(Money::from_dollars(120_000)))
        .with_box("12a.code", Value::Enum("C".into()))
        .with_box("12a.amount", Value::Money(Money::from_dollars(180)))
        .with_box("12b.code", Value::Enum("D".into()))
        .with_box("12b.amount", Value::Money(Money::from_dollars(23_500)))
        .with_box("12c.code", Value::Enum("DD".into()))
        .with_box("12c.amount", Value::Money(Money::from_dollars(14_200)))
        .with_box("12d.code", Value::Enum("V".into()))
        .with_box("12d.amount", Value::Money(Money::from_dollars(5_000)))
        .with_box("12.4.code", Value::Enum("TP".into()))
        .with_box("12.4.amount", Value::Money(Money::from_dollars(4_000)))
        .with_box("12.5.code", Value::Enum("TT".into()))
        .with_box("12.5.amount", Value::Money(Money::from_dollars(2_500)));
    save.documents.push(w2);

    let mut graph = Graph::new();
    save.populate_graph(&mut graph);

    assert_eq!(graph.get_value("us.w2.count"), &Value::Integer(1));
    assert_eq!(
        graph.get_value("us.w2.0.box12.4.code"),
        &Value::Enum("TP".into())
    );
    assert_eq!(
        graph.get_value("us.w2.0.box12.4.amount"),
        &Value::Money(Money::from_dollars(4_000))
    );
    assert_eq!(
        graph.get_value("us.w2.0.box12.5.code"),
        &Value::Enum("TT".into())
    );
    assert_eq!(
        graph.get_value("us.w2.0.box12.5.amount"),
        &Value::Money(Money::from_dollars(2_500))
    );
    // No continuation W-2 is synthesized for TY2026.
    assert!(graph.get_value("us.w2.1.owner").is_absent());
}

#[test]
fn test_classify_w2_box14_label_vpdi_sdi_414h_and_unrecognized() {
    // California VPDI variants (explicit CA prefix or CA/blank Box 15) -> Informational.
    for label in [
        "VPDI",
        "vpdi",
        "CA VPDI",
        "CA-VPDI",
        "CAVPDI",
        "VPDI - CA",
        "VPDI EE",
        "CA Voluntary Plan DI",
        "Voluntary Plan Disability Insurance",
    ] {
        assert_eq!(
            classify_w2_box14_label(label, Some("CA")),
            W2Box14Category::Informational,
            "expected Informational for {label:?} on CA W-2"
        );
        assert_eq!(
            classify_w2_box14_label(label, None),
            W2Box14Category::Informational,
            "expected Informational for {label:?} when Box 15 is blank"
        );
    }

    // Unprefixed VPDI on a non-CA W-2 (e.g., NJ private plan disability with excess-credit rules)
    // stays Unclassified so we never suppress another state's rules.
    assert_eq!(
        classify_w2_box14_label("VPDI", Some("NJ")),
        W2Box14Category::Unclassified
    );
    // Explicit CA VPDI label remains Informational even on a multi-state W-2.
    assert_eq!(
        classify_w2_box14_label("CA VPDI", Some("NJ")),
        W2Box14Category::Informational
    );

    // Mandatory California SDI / PFL -> CaliforniaMandatorySdi.
    for label in ["CASDI", "CA SDI", "CA-SDI", "CA PFL", "CASDI/PFL"] {
        assert_eq!(
            classify_w2_box14_label(label, Some("CA")),
            W2Box14Category::CaliforniaMandatorySdi
        );
        assert_eq!(
            classify_w2_box14_label(label, None),
            W2Box14Category::CaliforniaMandatorySdi
        );
    }
    assert_eq!(
        classify_w2_box14_label("SDI", Some("CA")),
        W2Box14Category::CaliforniaMandatorySdi
    );
    // Bare "SDI" without CA in Box 15 could be NJ/NY/RI SDI -> Unclassified.
    assert_eq!(
        classify_w2_box14_label("SDI", None),
        W2Box14Category::Unclassified
    );
    assert_eq!(
        classify_w2_box14_label("SDI", Some("NJ")),
        W2Box14Category::Unclassified
    );

    // New York IRC § 414(h) retirement pickup contributions -> NewYork414h.
    for label in ["414(h)", "414H", "NY 414(h)", "IRC 414(h) pickup"] {
        assert_eq!(
            classify_w2_box14_label(label, Some("NY")),
            W2Box14Category::NewYork414h
        );
    }

    // Unrecognized or non-informational items remain Unclassified.
    for label in ["", "   ", "Union dues", "Auto lease", "RRTA", "Bldg 414"] {
        assert_eq!(
            classify_w2_box14_label(label, Some("CA")),
            W2Box14Category::Unclassified,
            "expected Unclassified for {label:?}"
        );
    }
}

#[test]
fn test_w2_box14_vpdi_projection_ty2025_vs_ty2026_and_save_round_trip() {
    let w2 = Document::new("doc-0", "w2", "taxpayer")
        .with_box("1", Value::Money(Money::from_dollars(150_000)))
        .with_box("15", parse_doc_box_value("w2", "15", "CA"))
        .with_box(
            "14.0.label",
            parse_doc_box_value("w2", "14.0.label", "VPDI"),
        )
        .with_box(
            "14.0.amount",
            parse_doc_box_value("w2", "14.0.amount", "1450.25"),
        )
        .with_box(
            "14.1.label",
            parse_doc_box_value("w2", "14.1.label", "Union dues"),
        )
        .with_box(
            "14.1.amount",
            parse_doc_box_value("w2", "14.1.amount", "300.00"),
        );

    // TY2025 omits informational California VPDI from graph projection while still projecting
    // unrecognized Box 14 items ("Union dues") and preserving both in SaveFile JSON.
    let mut save_2025 = SaveFile::new(2025, vec!["us".to_string(), "ca".to_string()]);
    save_2025.documents.push(w2.clone());
    let bytes = save_2025.to_json_bytes().unwrap();
    let reloaded_2025 = SaveFile::from_json_bytes(&bytes).unwrap();
    assert_eq!(
        reloaded_2025.documents[0].boxes.get("14.0.label"),
        Some(&Value::Text("VPDI".into()))
    );
    assert_eq!(
        reloaded_2025.documents[0].boxes.get("14.0.amount"),
        Some(&Value::Money(Money::from_cents(145_025)))
    );

    let mut g25 = Graph::new();
    reloaded_2025.populate_graph(&mut g25);
    assert!(g25.get_value("us.w2.0.box14.0.label").is_absent());
    assert!(g25.get_value("us.w2.0.box14.0.amount").is_absent());
    assert_eq!(
        g25.get_value("us.w2.0.box14.1.label"),
        &Value::Text("Union dues".into())
    );
    assert_eq!(
        g25.get_value("us.w2.0.box14.1.amount"),
        &Value::Money(Money::from_dollars(300))
    );

    // Negative VPDI amount on TY2025 is NOT suppressed so invalid data surfaces diagnostics.
    let mut save_neg = SaveFile::new(2025, vec!["us".to_string(), "ca".to_string()]);
    save_neg.documents.push(
        Document::new("doc-0", "w2", "taxpayer")
            .with_box("15", Value::Enum("CA".into()))
            .with_box("14.0.label", Value::Text("VPDI".into()))
            .with_box("14.0.amount", Value::Money(Money::from_dollars(-50))),
    );
    let mut g_neg = Graph::new();
    save_neg.populate_graph(&mut g_neg);
    assert_eq!(
        g_neg.get_value("us.w2.0.box14.0.amount"),
        &Value::Money(Money::from_dollars(-50))
    );

    // TY2026 projects ALL Box 14 items directly into the graph for native rule evaluation.
    let mut save_2026 = SaveFile::new(2026, vec!["us".to_string(), "ca".to_string()]);
    save_2026.documents.push(w2);
    let mut g26 = Graph::new();
    save_2026.populate_graph(&mut g26);
    assert_eq!(
        g26.get_value("us.w2.0.box14.0.label"),
        &Value::Text("VPDI".into())
    );
    assert_eq!(
        g26.get_value("us.w2.0.box14.0.amount"),
        &Value::Money(Money::from_cents(145_025))
    );
}

#[test]
fn test_1099_div_zero_box2c_and_foreign_tax_omitted_from_graph_while_nonzero_projected() {
    let div_zero = Document::new("doc-0", "1099-div", "taxpayer")
        .with_box("1a", Value::Money(Money::from_cents(512_345)))
        .with_box("1b", Value::Money(Money::from_cents(410_000)))
        .with_box("2a", Value::Money(Money::ZERO))
        .with_box("2b", Value::Money(Money::ZERO))
        .with_box("2c", Value::Money(Money::ZERO))
        .with_box("2d", Value::Money(Money::ZERO))
        .with_box("5", Value::Money(Money::from_cents(18_525)))
        .with_box("7", Value::Money(Money::ZERO));
    let int_zero = Document::new("doc-1", "1099-int", "taxpayer")
        .with_box("1", Value::Money(Money::from_cents(32_150)))
        .with_box("6", Value::Money(Money::ZERO));

    let mut save = SaveFile::new(2025, vec!["us".to_string()]);
    save.documents.push(div_zero);
    save.documents.push(int_zero);
    let reloaded = SaveFile::from_json_bytes(&save.to_json_bytes().unwrap()).unwrap();

    // Persisted document boxes remain intact in .t4a save files.
    assert_eq!(
        reloaded.documents[0].boxes.get("2c"),
        Some(&Value::Money(Money::ZERO))
    );
    assert_eq!(
        reloaded.documents[0].boxes.get("7"),
        Some(&Value::Money(Money::ZERO))
    );
    assert_eq!(
        reloaded.documents[1].boxes.get("6"),
        Some(&Value::Money(Money::ZERO))
    );

    // Zero box2c / box7 / 1099-INT box6 are omitted from graph projection while other boxes project.
    let mut g = Graph::new();
    reloaded.populate_graph(&mut g);
    assert!(g.get_value("us.1099-div.0.box2c").is_absent());
    assert!(g.get_value("us.1099-div.0.box7").is_absent());
    assert!(g.get_value("us.1099-int.0.box6").is_absent());
    assert_eq!(
        g.get_value("us.1099-div.0.box1a"),
        &Value::Money(Money::from_cents(512_345))
    );
    assert_eq!(
        g.get_value("us.1099-div.0.box5"),
        &Value::Money(Money::from_cents(18_525))
    );

    // Positive, negative, or non-money Box 2c / foreign tax still project into the graph.
    let mut save_nonzero = SaveFile::new(2025, vec!["us".to_string()]);
    save_nonzero.documents.push(
        Document::new("doc-0", "1099-div", "taxpayer")
            .with_box("2a", Value::Money(Money::from_dollars(250)))
            .with_box("2c", Value::Money(Money::from_dollars(100)))
            .with_box("7", Value::Money(Money::from_cents(1_950))),
    );
    save_nonzero.documents.push(
        Document::new("doc-1", "1099-div", "taxpayer")
            .with_box("2c", Value::Money(Money::from_dollars(-5))),
    );
    save_nonzero.documents.push(
        Document::new("doc-2", "1099-div", "taxpayer")
            .with_box("2c", Value::Text("invalid".into())),
    );
    save_nonzero.documents.push(
        Document::new("doc-3", "1099-int", "taxpayer")
            .with_box("6", Value::Money(Money::from_cents(825))),
    );

    let mut g_nz = Graph::new();
    save_nonzero.populate_graph(&mut g_nz);
    assert_eq!(
        g_nz.get_value("us.1099-div.0.box2c"),
        &Value::Money(Money::from_dollars(100))
    );
    assert_eq!(
        g_nz.get_value("us.1099-div.0.box7"),
        &Value::Money(Money::from_cents(1_950))
    );
    assert_eq!(
        g_nz.get_value("us.1099-div.1.box2c"),
        &Value::Money(Money::from_dollars(-5))
    );
    assert_eq!(
        g_nz.get_value("us.1099-div.2.box2c"),
        &Value::Text("invalid".into())
    );
    assert_eq!(
        g_nz.get_value("us.1099-int.0.box6"),
        &Value::Money(Money::from_cents(825))
    );
}

#[test]
fn document_projects_direct_foreign_tax_creditability_facts() {
    let mut save = SaveFile::new(2025, vec!["us".to_string()]);
    save.documents.push(
        Document::new("div-0", "1099-div", "taxpayer")
            .with_box("1a", Value::Money(Money::from_dollars(1_200)))
            .with_box("7", Value::Money(Money::from_cents(2_450)))
            .with_box("foreign_tax.is_eligible", Value::Bool(true))
            .with_box("foreign_tax.refundable_excess", Value::Money(Money::ZERO))
            .with_box(
                "foreign_tax.related_payment_tax",
                Value::Money(Money::from_cents(150)),
            ),
    );
    save.documents.push(
        Document::new("int-0", "1099-int", "taxpayer")
            .with_box("1", Value::Money(Money::from_dollars(500)))
            .with_box("6", Value::Money(Money::from_cents(900)))
            .with_box("foreign_tax.is_eligible", Value::Bool(true))
            .with_box("foreign_tax.refundable_excess", Value::Money(Money::ZERO))
            .with_box("foreign_tax.related_payment_tax", Value::Money(Money::ZERO)),
    );

    let json = save.to_json_bytes().expect("serialize");
    let reloaded = SaveFile::from_json_bytes(&json).expect("deserialize");
    let mut g = Graph::new();
    reloaded.populate_graph(&mut g);

    assert_eq!(
        g.get_value("us.1099-div.0.box7"),
        &Value::Money(Money::from_cents(2_450))
    );
    assert_eq!(
        g.get_value("us.1099-div.0.foreign_tax.is_eligible"),
        &Value::Bool(true)
    );
    assert_eq!(
        g.get_value("us.1099-div.0.foreign_tax.refundable_excess"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(
        g.get_value("us.1099-div.0.foreign_tax.related_payment_tax"),
        &Value::Money(Money::from_cents(150))
    );
    assert!(
        g.get_value("us.1099-div.0.boxforeign_tax.is_eligible")
            .is_absent()
    );

    assert_eq!(
        g.get_value("us.1099-int.0.box6"),
        &Value::Money(Money::from_cents(900))
    );
    assert_eq!(
        g.get_value("us.1099-int.0.foreign_tax.is_eligible"),
        &Value::Bool(true)
    );
    assert_eq!(
        g.get_value("us.1099-int.0.foreign_tax.refundable_excess"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(
        g.get_value("us.1099-int.0.foreign_tax.related_payment_tax"),
        &Value::Money(Money::ZERO)
    );
}

#[test]
fn form_1098_normalizes_dates_and_omits_zero_optional_boxes() {
    use t4a_model::document::{parse_doc_box_value, populate_documents_graph_facts};

    let d1 = Document::new("m1", "1098", "taxpayer")
        .with_box("1", parse_doc_box_value("1098", "1", "7500.00"))
        .with_box("2", parse_doc_box_value("1098", "2", "620000.00"))
        .with_box("3", parse_doc_box_value("1098", "3", "07/01/20"))
        .with_box("4", parse_doc_box_value("1098", "4", "0.00"))
        .with_box("5", parse_doc_box_value("1098", "5", "0.00"))
        .with_box("6", parse_doc_box_value("1098", "6", "0.00"))
        .with_box("7", parse_doc_box_value("1098", "7", "true"))
        .with_box("9", parse_doc_box_value("1098", "9", "1"))
        .with_box(
            "10",
            parse_doc_box_value("1098", "10", "REAL ESTATE TAXES PAID $0.00"),
        );
    let d2 = Document::new("m2", "1098", "taxpayer")
        .with_box("1", parse_doc_box_value("1098", "1", "10200.00"))
        .with_box("2", parse_doc_box_value("1098", "2", "614000.00"))
        .with_box("3", parse_doc_box_value("1098", "3", "07/01/2020"))
        .with_box("11", parse_doc_box_value("1098", "11", "06/01/2025"))
        .with_box(
            "10",
            parse_doc_box_value("1098", "10", "Property tax $4,200.00"),
        );

    assert_eq!(d1.boxes["3"], Value::Date("2020-07-01".parse().unwrap()));
    assert_eq!(d1.boxes["7"], Value::Bool(true));
    assert_eq!(d1.boxes["9"], Value::Integer(1));
    assert_eq!(d2.boxes["11"], Value::Date("2025-06-01".parse().unwrap()));

    let mut out = std::collections::BTreeMap::new();
    let counts = populate_documents_graph_facts(
        &[d1, d2],
        2025,
        &std::collections::BTreeMap::new(),
        &mut out,
    );
    assert_eq!(counts.get("1098"), Some(&2));
    assert_eq!(
        out.get("us.1098.0.box1"),
        Some(&Value::Money(Money::from_dollars(7_500)))
    );
    assert!(!out.contains_key("us.1098.0.box4"));
    assert!(!out.contains_key("us.1098.0.box5"));
    assert!(!out.contains_key("us.1098.0.box6"));
    assert!(!out.contains_key("us.1098.0.box10"));
    assert_eq!(
        out.get("us.1098.1.box10"),
        Some(&Value::Text("Property tax $4,200.00".into()))
    );
    assert_eq!(
        out.get("us.1098.1.box11"),
        Some(&Value::Date("2025-06-01".parse().unwrap()))
    );
}

#[test]
fn sa_documents_normalize_account_type_and_omit_zero_optional_boxes() {
    use std::collections::BTreeMap;
    use t4a_model::document::populate_documents_graph_facts;

    let d_5498 = Document::new("sa1", "5498-sa", "taxpayer")
        .with_box("1", Value::Money(Money::ZERO))
        .with_box("2", Value::Money(Money::from_dollars(4_300)))
        .with_box("3", Value::Money(Money::ZERO))
        .with_box("4", Value::Money(Money::ZERO))
        .with_box("5", Value::Money(Money::from_dollars(12_500)));
    let d_5498_archer = Document::new("sa2", "5498-sa", "spouse")
        .with_box("1", Value::Money(Money::from_dollars(500)));
    let d_1099_sa = Document::new("sa3", "1099-sa", "taxpayer")
        .with_box("1", Value::Money(Money::from_dollars(750)))
        .with_box("2", Value::Money(Money::ZERO))
        .with_box("4", Value::Money(Money::ZERO))
        .with_box("5", Value::Enum("HSA".into()));

    let mut out = BTreeMap::new();
    let counts = populate_documents_graph_facts(
        &[d_5498, d_5498_archer, d_1099_sa],
        2025,
        &BTreeMap::new(),
        &mut out,
    );
    assert_eq!(counts.get("5498-sa"), Some(&2));
    assert_eq!(counts.get("1099-sa"), Some(&1));

    // Omitted Box 6 on 5498-SA with Box 1 == 0 defaults to HSA; zero boxes 1/3/4 omitted.
    assert_eq!(out.get("us.5498-sa.0.box6.hsa"), Some(&Value::Bool(true)));
    assert!(!out.contains_key("us.5498-sa.0.box1"));
    assert!(!out.contains_key("us.5498-sa.0.box3"));
    assert!(!out.contains_key("us.5498-sa.0.box4"));
    assert!(!out.contains_key("us.5498-sa.0.box6"));
    // When Box 1 (Archer MSA) > 0, do NOT auto-default to HSA.
    assert!(!out.contains_key("us.5498-sa.1.box6.hsa"));
    assert_eq!(
        out.get("us.5498-sa.1.box1"),
        Some(&Value::Money(Money::from_dollars(500)))
    );
    // 1099-SA enum string "HSA" normalizes to box5.hsa = true; zero boxes 2/4 omitted.
    assert_eq!(out.get("us.1099-sa.0.box5.hsa"), Some(&Value::Bool(true)));
    assert!(!out.contains_key("us.1099-sa.0.box2"));
    assert!(!out.contains_key("us.1099-sa.0.box4"));
    assert!(!out.contains_key("us.1099-sa.0.box5"));
}

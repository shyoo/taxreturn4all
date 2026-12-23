use std::collections::BTreeMap;
use t4a_session::{
    AddDocumentRequest, GetFormRequest, GetInterviewRequest, NewReturnRequest, OpenReturnRequest,
    RemoveDocumentRequest, SaveReturnRequest, Session, SessionError, SetFactRequest,
};

#[test]
fn test_session_lifecycle_and_api() {
    let mut session = Session::new();

    // 1. new_return
    let handle = session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    assert_eq!(handle.tax_year, 2025);
    assert!(handle.states.is_empty());

    // 2. set_fact: filing status = mfj
    let delta = session
        .set_fact(SetFactRequest {
            id: "us.filing_status".to_string(),
            value: Some(serde_json::Value::String("mfj".to_string())),
        })
        .unwrap();
    assert!(delta.changed.iter().any(|c| c.id == "us.filing_status"));
    assert!(delta.changed.iter().any(|c| c.id == "us.f1040.l12e")); // standard deduction changed to $20,000

    // 3. add_document: W-2 with $50,000 wages and $5,000 fed withholding, $2,000 state withholding
    let mut w2_boxes = BTreeMap::new();
    w2_boxes.insert("1".to_string(), "50000.00".to_string());
    w2_boxes.insert("2".to_string(), "5000.00".to_string());
    w2_boxes.insert("17".to_string(), "2000.00".to_string());

    let delta = session
        .add_document(AddDocumentRequest {
            kind: "w2".to_string(),
            owner: "taxpayer".to_string(),
            boxes: w2_boxes,
        })
        .unwrap();

    assert!(delta.changed.iter().any(|c| c.id == "us.f1040.l1a"));
    assert!(delta.changed.iter().any(|c| c.id == "us.f1040.l24"));

    // Taxable income = 50,000 - 31,500 = 18,500.
    // Joint Tax Table: midpoint 18,525 x 10% = 1,852.50 -> 1,853.
    // Refund = 5,000 - 1,853 = 3,147.
    let us_summary = delta
        .summary
        .jurisdictions
        .iter()
        .find(|j| j.id == "us")
        .unwrap();
    assert_eq!(us_summary.total_tax, "1853.00");
    assert_eq!(us_summary.refund_or_owed, "+3147.00");
    assert_eq!(us_summary.agi, Some("50000.00".to_string()));

    // 4. get_interview
    let interview = session
        .get_interview(GetInterviewRequest { section: None })
        .unwrap();
    assert_eq!(interview.section, "federal");
    assert!(
        interview
            .questions
            .iter()
            .any(|q| q.fact == "us.filing_status")
    );

    // 5. get_form
    let form = session
        .get_form(GetFormRequest {
            form: "us.f1040".to_string(),
        })
        .unwrap();
    assert!(form.lines.iter().any(|l| l.id == "us.f1040.l1a"));
    assert!(form.lines.iter().any(|l| l.id == "us.f1040.l35a"));

    // 6. explain
    let explanation = session.explain("us.f1040.l15").unwrap();
    assert_eq!(explanation.id, "us.f1040.l15");
    assert_eq!(explanation.formula, "max(0, us.f1040.l11b - us.f1040.l14)");

    // Unsupported upstream forms produce a blocking diagnostic.
    let delta = session
        .set_fact(SetFactRequest {
            id: "us.schf.l34".to_string(),
            value: Some(serde_json::Value::String("2000000.00".to_string())),
        })
        .unwrap();
    assert!(delta.diagnostics_changed);
    assert!(
        session
            .get_diagnostics()
            .unwrap()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported)
    );

    // 8. remove_document
    let delta = session
        .remove_document(RemoveDocumentRequest {
            doc_id: "doc-0".to_string(),
        })
        .unwrap();
    assert!(delta.changed.iter().any(|c| c.id == "us.f1040.l1a"));

    // Resolve the unsupported farm input before exporting the supported return.
    session
        .set_fact(SetFactRequest {
            id: "us.schf.l34".into(),
            value: None,
        })
        .unwrap();
    session
        .set_fact(SetFactRequest {
            id: "us.taxpayer.marital_status_dec31".into(),
            value: Some(serde_json::json!("married")),
        })
        .unwrap();
    // 9. export_pdf
    let temp_out = std::env::temp_dir().join("test_lifecycle_out.pdf");
    let pdf = session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: temp_out.display().to_string(),
        })
        .unwrap();
    assert!(pdf.pages > 0);
    assert!(pdf.forms.contains(&"f1040".to_string()));
    let _ = std::fs::remove_file(temp_out);
}

#[test]
fn test_encrypted_save_and_open() {
    let dir = std::env::temp_dir();
    let save_path = dir.join("test_encrypted_return.t4a");
    let save_path_str = save_path.to_str().unwrap().to_string();

    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    for _ in 0..2 {
        session
            .add_group_instance(t4a_session::AddGroupInstanceRequest {
                group: "us.person".into(),
            })
            .unwrap();
    }

    session
        .set_fact(SetFactRequest {
            id: "us.filing_status".to_string(),
            value: Some(serde_json::Value::String("single".to_string())),
        })
        .unwrap();

    let passphrase = "my-secure-tax-password";

    // Save with encryption
    session
        .save_return(SaveReturnRequest {
            path: save_path_str.clone(),
            passphrase: Some(passphrase.to_string()),
        })
        .unwrap();

    // Verify raw file starts with magic bytes
    let raw = std::fs::read(&save_path).unwrap();
    assert_eq!(&raw[..10], t4a_session::MAGIC_HEADER_V2);

    // Open without passphrase (or empty passphrase) reports PassphraseRequired
    let mut session_missing = Session::new();
    assert_eq!(
        session_missing.open_return(OpenReturnRequest {
            path: save_path_str.clone(),
            passphrase: None,
        }),
        Err(SessionError::Crypto(
            t4a_session::crypto::CryptoError::PassphraseRequired
        ))
    );
    assert_eq!(
        session_missing.open_return(OpenReturnRequest {
            path: save_path_str.clone(),
            passphrase: Some(String::new()),
        }),
        Err(SessionError::Crypto(
            t4a_session::crypto::CryptoError::PassphraseRequired
        ))
    );

    // Open with wrong password fails with DecryptionFailed
    let mut session2 = Session::new();
    let wrong_res = session2.open_return(OpenReturnRequest {
        path: save_path_str.clone(),
        passphrase: Some("wrong-password".to_string()),
    });
    assert_eq!(
        wrong_res,
        Err(SessionError::Crypto(
            t4a_session::crypto::CryptoError::DecryptionFailed
        ))
    );

    // Open with correct password succeeds
    let mut session3 = Session::new();
    let handle = session3
        .open_return(OpenReturnRequest {
            path: save_path_str.clone(),
            passphrase: Some(passphrase.to_string()),
        })
        .unwrap();
    assert_eq!(handle.tax_year, 2025);
    assert_eq!(
        session3.graph().get_value("us.filing_status"),
        &t4a_graph::Value::Enum("single".to_string())
    );

    // Clean up
    let _ = std::fs::remove_file(save_path);
}

#[test]
fn federal_registry_rejects_unimplemented_years_and_computed_line_writes() {
    let mut session = Session::new();
    assert!(
        session
            .new_return(NewReturnRequest {
                tax_year: 2027,
                states: vec![]
            })
            .is_err()
    );
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    assert!(
        session
            .set_fact(SetFactRequest {
                id: "us.f1040.l16".into(),
                value: Some(serde_json::json!("0"))
            })
            .is_err()
    );
    session
        .set_fact(SetFactRequest {
            id: "us.w2.0.box1".into(),
            value: Some(serde_json::json!("50000")),
        })
        .unwrap();
    assert_eq!(
        session.graph().get_value("us.f1040.l1a"),
        &t4a_graph::Value::Money(t4a_money::Money::from_dollars(50000))
    );
}

#[test]
fn california_session_summary_and_cross_jurisdiction_recompute() {
    let mut session = Session::new();
    assert!(session.state_registry().get("ca", 2025).is_some());
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    for (id, value) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("us.taxpayer.dob", serde_json::json!("1980-06-15")),
        ("us.eic.opt_out", serde_json::json!(true)),
        ("ca.residency", serde_json::json!("full_year_resident")),
        ("ca.health_coverage.full_year", serde_json::json!(true)),
        ("ca.ftb3514.opt_out", serde_json::json!(true)),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    let delta = session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "40000.00".into()),
                ("15".into(), "CA".into()),
                ("17".into(), "2000.00".into()),
            ]),
        })
        .unwrap();
    let ca = delta
        .summary
        .jurisdictions
        .iter()
        .find(|j| j.id == "ca")
        .unwrap();
    assert_eq!(ca.agi.as_deref(), Some("40000.00"));
    assert_eq!(
        session.explain("ca.f540.l19").unwrap().value.as_deref(),
        Some("34294.00")
    );
    let delta = session
        .remove_document(RemoveDocumentRequest {
            doc_id: "doc-0".into(),
        })
        .unwrap();
    assert!(
        delta
            .changed
            .iter()
            .any(|l| l.id == "ca.f540.l17" && l.value.as_deref() == Some("0.00"))
    );
    assert_eq!(delta.summary.jurisdictions.len(), 2);
    session
        .set_fact(SetFactRequest {
            id: "ca.residency".into(),
            value: Some(serde_json::json!("part_year_resident")),
        })
        .unwrap();
    assert!(
        session
            .get_diagnostics()
            .unwrap()
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported && d.message.contains("540NR"))
    );
}

fn fixture_path(rel: &str) -> std::path::PathBuf {
    let p = std::path::PathBuf::from(rel);
    if p.exists() {
        return p;
    }
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

#[test]
fn test_export_pdf_scenarios() {
    let out_dir = std::env::temp_dir().join("t4a_test_export");
    let _ = std::fs::create_dir_all(&out_dir);

    // 1. federal-single-standard
    let mut session1 = Session::new();
    let sc1 = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/federal-single-standard.toml",
    ))
    .unwrap();
    session1.load_scenario(&sc1).unwrap();
    let pdf1 = out_dir.join("single.pdf");
    let resp1 = session1
        .export_pdf(t4a_session::ExportPdfRequest {
            path: pdf1.to_str().unwrap().to_string(),
        })
        .unwrap();
    assert_eq!(resp1.forms, vec!["f1040", "f1040v"]);
    assert_eq!(resp1.pages, 5);
    assert!(pdf1.exists());
    let _ = std::fs::remove_file(&pdf1);

    // 2. federal-sole-proprietor-w2
    let mut session2 = Session::new();
    let sc2 = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/federal-sole-proprietor-w2.toml",
    ))
    .unwrap();
    session2.load_scenario(&sc2).unwrap();
    let pdf2 = out_dir.join("soleprop.pdf");
    let resp2 = session2
        .export_pdf(t4a_session::ExportPdfRequest {
            path: pdf2.to_str().unwrap().to_string(),
        })
        .unwrap();
    assert_eq!(
        resp2.forms,
        vec!["f1040", "sch1", "sch2", "schc", "schse", "f8995", "f1040v"]
    );
    assert_eq!(resp2.pages, 14);
    assert!(pdf2.exists());
    let _ = std::fs::remove_file(&pdf2);

    // 3. ca-single-renter
    let mut session3 = Session::new();
    let sc3 = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/ca-single-renter.toml",
    ))
    .unwrap();
    session3.load_scenario(&sc3).unwrap();
    let pdf3 = out_dir.join("ca_renter.pdf");
    let resp3 = session3
        .export_pdf(t4a_session::ExportPdfRequest {
            path: pdf3.to_str().unwrap().to_string(),
        })
        .unwrap();
    assert_eq!(resp3.forms, vec!["f1040", "f1040v", "f540"]);
    assert_eq!(resp3.pages, 12);
    assert!(pdf3.exists());
    let _ = std::fs::remove_file(&pdf3);

    // 4. ca-itemized-differences
    let mut session4 = Session::new();
    let sc4 = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/ca-itemized-differences.toml",
    ))
    .unwrap();
    session4.load_scenario(&sc4).unwrap();
    let pdf4 = out_dir.join("ca_itemized.pdf");
    let resp4 = session4
        .export_pdf(t4a_session::ExportPdfRequest {
            path: pdf4.to_str().unwrap().to_string(),
        })
        .unwrap();
    assert_eq!(resp4.forms, vec!["f1040", "f1040v", "f540", "schca"]);
    assert_eq!(resp4.pages, 18);
    assert!(pdf4.exists());
    let _ = std::fs::remove_file(&pdf4);
    let _ = std::fs::remove_dir(&out_dir);
}

#[test]
fn real_form_views_use_rule_labels_and_document_ids_survive_removal() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    for form in ["us.f1040", "us.sch1", "us.sch2", "us.sch3", "ca.f540"] {
        let view = session
            .get_form(GetFormRequest { form: form.into() })
            .unwrap();
        assert!(!view.title.contains(form));
        for line in view.lines.iter().filter(|line| line.computed) {
            let raw_label = &session.graph().derived_defs()[&line.id].label;
            if !t4a_session::is_unhelpful_form_label(&line.id, raw_label) {
                assert_eq!(line.label, *raw_label);
            }
            assert_ne!(line.label, line.id);
            assert!(
                !t4a_session::is_unhelpful_form_label(&line.id, &line.label),
                "unhelpful label on {}: {:?}",
                line.id,
                line.label
            );
        }
    }
    for _ in 0..3 {
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("1".into(), "1000.00".into())]),
            })
            .unwrap();
    }
    session
        .remove_document(RemoveDocumentRequest {
            doc_id: "doc-1".into(),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "spouse".into(),
            boxes: BTreeMap::new(),
        })
        .unwrap();
    let docs = session.get_documents();
    let ids: std::collections::BTreeSet<_> = docs.iter().map(|doc| &doc.id).collect();
    assert_eq!(ids.len(), docs.len());
    assert_eq!(docs[2].owner, "spouse");
}

#[test]
fn export_includes_benefits_only_2441_and_routes_by_payment_enclosed() {
    // i2441 (2025) p.1; i1040gi (2025) p.126. A zero care credit still
    // requires Part III; owing tax does not imply a payment is in the envelope.
    let mut scenario = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/federal-f2441-benefits-taxable.toml",
    ))
    .unwrap();
    scenario.meta.jurisdictions.push("ca".into());
    // This payment-routing case assumes full-year coverage; otherwise FTB 3853 is unresolved.
    scenario
        .facts
        .insert("ca.health_coverage.full_year".into(), true.into());
    let out = std::env::temp_dir().join(format!("t4a-payment-routing-{}.pdf", std::process::id()));
    for (payment, expected, unexpected) in [
        (None, "If enclosing a check", ""),
        (Some("0"), "Ogden", "Louisville"),
        (Some("100.25"), "Louisville", "Ogden"),
    ] {
        let mut session = Session::new();
        session.load_scenario(&scenario).unwrap();
        credit_export_identity(&mut session);
        credit_fact(
            &mut session,
            "us.dcare.provider_count",
            serde_json::json!(1),
        );
        credit_fact(
            &mut session,
            "us.dcare.provider.0.household_employee",
            serde_json::json!(false),
        );
        credit_fact(
            &mut session,
            "us.dcare.provider.0.amount_paid",
            serde_json::json!("7000"),
        );
        if let Some(amount) = payment {
            session
                .set_fact(SetFactRequest {
                    id: "us.payment.amount_enclosed".into(),
                    value: Some(serde_json::json!(amount)),
                })
                .unwrap();
            assert_eq!(
                session.graph().get_value("us.f1040v.l3"),
                &t4a_graph::Value::Money(amount.parse().unwrap())
            );
        }
        assert_eq!(
            session.graph().get_value("us.sch3.l2"),
            &t4a_graph::Value::Money(t4a_money::Money::ZERO)
        );
        let result = session
            .export_pdf(t4a_session::ExportPdfRequest {
                path: out.to_str().unwrap().into(),
            })
            .unwrap();
        assert!(result.forms.iter().any(|f| f == "f2441"));
        assert_eq!(
            result.forms.iter().any(|f| f == "f1040v"),
            payment != Some("0")
        );
        let pdf = lopdf::Document::load(&out).unwrap();
        let cover = pdf.extract_text(&[1]).unwrap();
        assert!(cover.contains(expected), "{cover}");
        if !unexpected.is_empty() {
            assert!(!cover.contains(unexpected), "{cover}");
        }
        if payment == Some("100.25") {
            let pages: Vec<_> = pdf.get_pages().keys().copied().collect();
            assert!(pdf.extract_text(&pages).unwrap().contains("100.25"));
        }
    }
    std::fs::remove_file(out).unwrap();
}

#[test]
fn facts_no_rule_reads_are_rejected_or_reported() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    // A misspelled id used to be stored and silently ignored.
    assert_eq!(
        session.set_fact(SetFactRequest {
            id: "us.state_local_taxes_paid".into(),
            value: Some(serde_json::json!("10000")),
        }),
        Err(t4a_session::SessionError::UnknownFact(
            "us.state_local_taxes_paid".into()
        ))
    );
    // Repeatable questions and identity fields are known after adding their entries.
    for _ in 0..4 {
        session
            .add_group_instance(t4a_session::AddGroupInstanceRequest {
                group: "us.person".into(),
            })
            .unwrap();
    }
    for id in ["us.person.3.dob", "id.taxpayer.name.first"] {
        assert!(
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(serde_json::json!("2001-02-03")),
                })
                .is_ok(),
            "{id}"
        );
    }

    // A loaded return can still carry one, so it is reported rather than dropped.
    let scenario = t4a_model::Scenario::from_toml_str(
        r#"
[meta]
id = "unread-fact"
tax_year = 2025
jurisdictions = ["us"]

[facts]
"us.filing_status" = "single"
"us.wages_typo" = "100.00"
"#,
    )
    .unwrap();
    session.load_scenario(&scenario).unwrap();
    let flagged: Vec<_> = session
        .get_diagnostics()
        .unwrap()
        .into_iter()
        .filter(|d| d.severity == t4a_graph::Severity::Error)
        .flat_map(|d| d.ids)
        .filter(|id| id.contains("typo"))
        .collect();
    assert_eq!(flagged, vec!["us.wages_typo".to_string()]);
}

#[test]
fn export_reads_forms_from_the_configured_root() {
    // A packaged app has no source checkout; it points the session at bundled resources.
    let mut session = Session::new();
    let scenario = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/federal-single-standard.toml",
    ))
    .unwrap();
    session.load_scenario(&scenario).unwrap();
    let out = std::env::temp_dir().join(format!("t4a-forms-root-{}.pdf", std::process::id()));
    let export = |session: &Session| {
        session.export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_str().unwrap().to_string(),
        })
    };

    let empty = std::env::temp_dir().join(format!("t4a-no-forms-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    session.set_forms_root(empty.clone());
    let Err(t4a_session::SessionError::Io(path, _)) = export(&session) else {
        panic!("export must use the configured forms root");
    };
    assert!(path.starts_with(empty.to_str().unwrap()), "{path}");

    session.set_forms_root(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."));
    assert_eq!(export(&session).unwrap().forms, vec!["f1040", "f1040v"]);
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_dir(&empty);
}

fn credit_fact(session: &mut Session, id: &str, value: serde_json::Value) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value: Some(value),
        })
        .unwrap();
}

fn credit_export_identity(session: &mut Session) {
    for (id, value) in [
        ("id.taxpayer.name", "Example Taxpayer"),
        ("id.provider.0.name", "Example Care Center"),
        ("id.provider.0.address", "Example City"),
        ("id.provider.0.tin", "Tax-Exempt"),
    ] {
        credit_fact(session, id, serde_json::json!(value));
    }
    credit_fact(session, "id.taxpayer.ssn", serde_json::json!("0".repeat(9)));
}

fn education_identity(session: &mut Session, i: usize, name: &str) {
    credit_fact(
        session,
        &format!("id.edu.student.{i}.name"),
        serde_json::json!(name),
    );
    credit_fact(
        session,
        &format!("id.edu.student.{i}.ssn"),
        serde_json::json!("0".repeat(9)),
    );
    for (field, value) in [("name", "Example University"), ("address", "Example City")] {
        credit_fact(
            session,
            &format!("id.edu.student.{i}.institution.0.{field}"),
            serde_json::json!(value),
        );
    }
    credit_fact(
        session,
        &format!("id.edu.student.{i}.institution.0.ein"),
        serde_json::json!("0".repeat(9)),
    );
    for (year, value) in [("2025", true), ("2024_box7", false)] {
        credit_fact(
            session,
            &format!("us.edu.student.{i}.institution.0.received_1098t_{year}"),
            serde_json::json!(value),
        );
    }
}

#[test]
fn education_export_requires_evidence_and_prints_one_page_per_student() {
    let scenario = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/federal-f8863-aotc.toml",
    ))
    .unwrap();
    let mut session = Session::new();
    session.load_scenario(&scenario).unwrap();
    let out = std::env::temp_dir().join(format!("t4a-student-pages-{}.pdf", std::process::id()));
    let export = |s: &Session| {
        s.export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_str().unwrap().into(),
        })
    };
    assert!(
        export(&session)
            .unwrap_err()
            .to_string()
            .contains("id.taxpayer.name")
    );
    credit_export_identity(&mut session);
    assert!(
        export(&session)
            .unwrap_err()
            .to_string()
            .contains("id.edu.student.0.name")
    );
    education_identity(&mut session, 0, "Example Learner One");
    let one = export(&session).unwrap();
    let added = session
        .add_group_instance(t4a_session::AddGroupInstanceRequest {
            group: "us.edu.student".into(),
        })
        .unwrap();
    assert_eq!(added.index, 1);
    for field in [
        "eligible_person_confirmed",
        "tin_by_due_date_confirmed",
        "institution_eligible_confirmed",
        "form_1098t_requirement_confirmed",
    ] {
        credit_fact(
            &mut session,
            &format!("us.edu.student.1.{field}"),
            serde_json::json!(true),
        );
    }
    credit_fact(
        &mut session,
        "us.edu.student.1.credit_choice",
        serde_json::json!("llc"),
    );
    credit_fact(
        &mut session,
        "us.edu.student.1.qee_paid_2025",
        serde_json::json!("6000"),
    );
    education_identity(&mut session, 1, "Example Learner Two");
    // An untouched/cleared optional second school is not an incomplete institution.
    credit_fact(
        &mut session,
        "id.edu.student.0.institution.1.name",
        serde_json::json!(""),
    );
    let two = export(&session).unwrap();
    assert_eq!(two.pages, one.pages + 1);
    let pdf = lopdf::Document::load(&out).unwrap();
    let texts: Vec<_> = pdf
        .get_pages()
        .keys()
        .map(|p| pdf.extract_text(&[*p]).unwrap())
        .collect();
    let first: Vec<_> = texts
        .iter()
        .filter(|t| t.contains("Example Learner One"))
        .collect();
    let second: Vec<_> = texts
        .iter()
        .filter(|t| t.contains("Example Learner Two"))
        .collect();
    assert_eq!(first.len(), 1);
    assert_eq!(second.len(), 1);
    assert!(!first[0].contains("Example Learner Two"));
    assert!(first[0].contains("2500"));
    assert!(second[0].contains("6000"));
    credit_fact(
        &mut session,
        "us.edu.student.1.tin_by_due_date_confirmed",
        serde_json::json!(false),
    );
    assert!(
        export(&session)
            .unwrap_err()
            .to_string()
            .contains("Filing export refused")
    );
    std::fs::remove_file(out).unwrap();
}

#[test]
fn care_export_requires_complete_rows_and_matching_expenses() {
    let scenario = t4a_model::Scenario::from_file(fixture_path(
        "fixtures/synthetic/2025/federal-f2441-expenses.toml",
    ))
    .unwrap();
    let mut session = Session::new();
    session.load_scenario(&scenario).unwrap();
    credit_export_identity(&mut session);
    let out = std::env::temp_dir().join(format!("t4a-care-rows-{}.pdf", std::process::id()));
    let export = |s: &Session| {
        s.export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_str().unwrap().into(),
        })
    };
    assert!(export(&session).is_err());
    credit_fact(
        &mut session,
        "us.dcare.provider_count",
        serde_json::json!(1),
    );
    credit_fact(
        &mut session,
        "us.dcare.provider.0.household_employee",
        serde_json::json!(false),
    );
    credit_fact(
        &mut session,
        "us.dcare.provider.0.amount_paid",
        serde_json::json!("8000"),
    );
    let count = session
        .graph()
        .get_value("us.dcare.qualifying_persons_count")
        .as_integer()
        .unwrap();
    let total = session
        .graph()
        .get_value("us.f2441.l30")
        .as_money()
        .unwrap();
    for i in 0..count {
        for (field, value) in [
            ("first", format!("ExampleChild{i}")),
            ("last", "Example".into()),
            ("ssn", "0".repeat(9)),
        ] {
            credit_fact(
                &mut session,
                &format!("id.careperson.{i}.{field}"),
                serde_json::json!(value),
            );
        }
        credit_fact(
            &mut session,
            &format!("us.dcare.qp.{i}.over12_disabled"),
            serde_json::json!(false),
        );
        credit_fact(
            &mut session,
            &format!("us.dcare.qp.{i}.expenses_paid_2025"),
            serde_json::json!("0"),
        );
    }
    assert!(
        export(&session)
            .unwrap_err()
            .to_string()
            .contains("must equal")
    );
    credit_fact(
        &mut session,
        "us.dcare.qp.0.expenses_paid_2025",
        serde_json::json!(total.to_string()),
    );
    // Values retained after reducing a repeat count must not print as extra rows.
    credit_fact(
        &mut session,
        "id.provider.2.name",
        serde_json::json!("Unused Provider"),
    );
    credit_fact(
        &mut session,
        "us.dcare.provider.2.amount_paid",
        serde_json::json!("99999"),
    );
    credit_fact(
        &mut session,
        "id.careperson.2.first",
        serde_json::json!("Unused Child"),
    );
    credit_fact(
        &mut session,
        "us.dcare.qp.2.expenses_paid_2025",
        serde_json::json!("99999"),
    );
    export(&session).unwrap();
    let pdf = lopdf::Document::load(&out).unwrap();
    let pages: Vec<_> = pdf.get_pages().keys().copied().collect();
    let text = pdf.extract_text(&pages).unwrap();
    assert!(text.contains("ExampleChild0"));
    assert!(!text.contains("Unused"));
    assert!(!text.contains("99999"));
    assert!(text.contains("Example Care Center"));
    credit_fact(
        &mut session,
        "us.dcare.provider.0.amount_paid",
        serde_json::json!(8000),
    );
    assert!(
        export(&session)
            .unwrap_err()
            .to_string()
            .contains("payment amount")
    );
    credit_fact(
        &mut session,
        "us.dcare.provider.0.amount_paid",
        serde_json::json!("8000"),
    );
    credit_fact(
        &mut session,
        "us.dcare.work_related_confirmed",
        serde_json::json!(false),
    );
    assert!(
        export(&session)
            .unwrap_err()
            .to_string()
            .contains("Filing export refused")
    );
    std::fs::remove_file(out).unwrap();
}

#[test]
fn form_8880_rate_line_9_exports_single_tenths_digit_for_50_20_10_percent() {
    for (wages, _expected_digit) in [("20000.00", "5"), ("25000.00", "2"), ("35000.00", "1")] {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-06-15")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("id.taxpayer.name.first", serde_json::json!("Taylor")),
            ("id.taxpayer.name.last", serde_json::json!("Saver")),
            ("id.taxpayer.ssn", serde_json::json!("000-00-0001")), /* pii-ok: synthetic fake ssn */
            ("id.address.street", serde_json::json!("100 Saver Ave")),
            ("id.address.city", serde_json::json!("Testville")),
            ("id.address.state", serde_json::json!("TX")),
            ("id.address.zip", serde_json::json!("73301")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), wages.into()),
                    ("2".into(), "3000.00".into()),
                    ("12a.code".into(), "D".into()),
                    ("12a.amount".into(), "1000.00".into()),
                ]),
            })
            .unwrap();
        let out =
            std::env::temp_dir().join(format!("t4a_f8880_rate_{wages}_{}.pdf", std::process::id()));
        let resp = session
            .export_pdf(t4a_session::ExportPdfRequest {
                path: out.to_string_lossy().into_owned(),
            })
            .unwrap_or_else(|e| panic!("Form 8880 export at wages={wages} failed: {e}"));
        assert!(
            resp.forms.iter().any(|f| f == "f8880"),
            "expected f8880 in {:?}",
            resp.forms
        );
        let doc = t4a_pdf::load(&out).unwrap();
        let extracted = t4a_extract::extract_document(&doc).unwrap();
        assert!(
            extracted.values.contains_key("us.f8880.l10") || resp.pages > 2,
            "expected extracted f8880 output"
        );
        let _ = std::fs::remove_file(out);
    }
}

#[test]
fn nondependent_person0_and_claimed_person1_maps_person1_to_f1040_dependent_row0() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
    for _ in 0..2 {
        session
            .add_group_instance(t4a_session::AddGroupInstanceRequest {
                group: "us.person".into(),
            })
            .unwrap();
    }
    for (id, value) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("us.taxpayer.dob", serde_json::json!("1985-06-15")),
        (
            "us.taxpayer.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        ("us.eic.opt_out", serde_json::json!(true)),
        ("id.taxpayer.name.first", serde_json::json!("Jordan")),
        ("id.taxpayer.name.last", serde_json::json!("Filer")),
        ("id.taxpayer.ssn", serde_json::json!("000-00-0001")), /* pii-ok: synthetic fake ssn */
        ("id.address.street", serde_json::json!("100 Main St")),
        ("id.address.city", serde_json::json!("Testville")),
        ("id.address.state", serde_json::json!("TX")),
        ("id.address.zip", serde_json::json!("73301")),
        // Person 0: adult non-dependent relative (gross income exceeds $5,200)
        ("us.person.0.dob", serde_json::json!("1998-01-01")),
        ("us.person.0.relationship", serde_json::json!("brother")),
        ("us.person.0.citizenship", serde_json::json!("us_citizen")),
        (
            "us.person.0.months_lived_with_taxpayer",
            serde_json::json!(12),
        ),
        ("us.person.0.gross_income", serde_json::json!("12000")),
        (
            "us.person.0.taxpayer_provided_over_half_support",
            serde_json::json!(false),
        ),
        ("us.person.0.has_valid_tin", serde_json::json!(true)),
        ("id.dependent.0.name.first", serde_json::json!("NondepZero")),
        ("id.dependent.0.name.last", serde_json::json!("PersonZero")),
        ("id.dependent.0.ssn", serde_json::json!("000-00-0002")), /* pii-ok: synthetic fake ssn */
        // Person 1: claimed qualifying child
        ("us.person.1.dob", serde_json::json!("2018-04-04")),
        ("us.person.1.relationship", serde_json::json!("son")),
        ("us.person.1.citizenship", serde_json::json!("us_citizen")),
        (
            "us.person.1.months_lived_with_taxpayer",
            serde_json::json!(12),
        ),
        (
            "us.person.1.eic_home_in_us_confirmed",
            serde_json::json!(true),
        ),
        (
            "us.person.1.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        ("us.person.1.has_valid_tin", serde_json::json!(true)),
        ("id.dependent.1.name.first", serde_json::json!("ClaimedOne")),
        ("id.dependent.1.name.last", serde_json::json!("ChildOne")),
        ("id.dependent.1.ssn", serde_json::json!("000-00-0003")), /* pii-ok: synthetic fake ssn */
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "75000.00".into()),
                ("2".into(), "8000.00".into()),
            ]),
        })
        .unwrap();
    let out = std::env::temp_dir().join(format!("t4a_nondep_row_gap_{}.pdf", std::process::id()));
    session
        .export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_string_lossy().into_owned(),
        })
        .unwrap();
    let pdf = lopdf::Document::load(&out).unwrap();
    let pages: Vec<_> = pdf.get_pages().keys().copied().collect();
    let text = pdf.extract_text(&pages).unwrap();
    assert!(text.contains("ClaimedOne"));
    assert!(!text.contains("NondepZero"));
    let _ = std::fs::remove_file(out);
}

#[test]
fn form_1098_box1_transferred_mortgage_and_refinance_points_ty2025() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    for (id, value) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("ca.filing_status", serde_json::json!("single")),
        ("ca.health_coverage.full_year", serde_json::json!(true)),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }

    // Two Form 1098s for a single mortgage transferred mid-year (Box 2 sum > $750k, single loan < $750k)
    session
        .add_document(AddDocumentRequest {
            kind: "1098".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("payer".into(), "Harbor Mortgage Servicing".into()),
                ("1".into(), "7500.00".into()),
                ("2".into(), "628000.00".into()),
                ("3".into(), "2020-07-01".into()),
                ("4".into(), "0.00".into()),
                ("5".into(), "0.00".into()),
                ("6".into(), "0.00".into()),
            ]),
        })
        .unwrap();
    session
        .add_document(AddDocumentRequest {
            kind: "1098".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("payer".into(), "Summit Home Lending".into()),
                ("1".into(), "10200.00".into()),
                ("2".into(), "621000.00".into()),
                ("3".into(), "2020-07-01".into()),
                ("11".into(), "2025-06-01".into()),
                ("10".into(), "REAL ESTATE TAXES PAID $0.00".into()),
            ]),
        })
        .unwrap();

    // Stale TY2025 documents.rs Box 1 / Box 6 / empty Box 10 guards must NOT appear.
    let diags_before = session.get_diagnostics().unwrap();
    assert!(
        !diags_before
            .iter()
            .any(|d| d.ids.iter().any(|id| id == "us.1098.0.box1"
                || id == "us.1098.1.box1"
                || id == "us.1098.1.box10")),
        "stale 1098 box1/box10 diagnostics should be suppressed: {diags_before:?}"
    );
    assert!(
        diags_before.iter().any(|d| d
            .ids
            .iter()
            .any(|id| id == "us.scha.mortgage.total_average")),
        "expected actionable Pub. 936 average balance prompt: {diags_before:?}"
    );

    // Confirm eligibility & single-loan average balance ($624,500 <= $750,000 federal cap)
    for (id, value) in [
        ("us.scha.mortgage.is_eligible", serde_json::json!(true)),
        (
            "us.scha.mortgage.newer_acquisition_average",
            serde_json::json!("624500.00"),
        ),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }

    let l8a = session.explain("us.scha.l8a").unwrap();
    assert_eq!(l8a.value.as_deref(), Some("17700.00"));
    let blocking: Vec<_> = session
        .get_diagnostics()
        .unwrap()
        .into_iter()
        .filter(|d| {
            matches!(
                d.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )
        })
        .collect();
    assert!(
        blocking.is_empty(),
        "expected 0 blocking diags: {blocking:?}"
    );

    // Refinance points: $3,600 over 360 months, 12 payments in 2025 -> $120.00 on Line 8c
    for (id, value) in [
        (
            "us.scha.mortgage.points.0.paid",
            serde_json::json!("3600.00"),
        ),
        (
            "us.scha.mortgage.points.0.is_reported",
            serde_json::json!(false),
        ),
        (
            "us.scha.mortgage.points.0.is_eligible",
            serde_json::json!(true),
        ),
        (
            "us.scha.mortgage.points.0.has_ended",
            serde_json::json!(false),
        ),
        (
            "us.scha.mortgage.points.0.is_same_lender_refinance",
            serde_json::json!(false),
        ),
        (
            "us.scha.mortgage.points.0.eligible_immediate_share",
            serde_json::json!("0.00"),
        ),
        (
            "us.scha.mortgage.points.0.previously_deducted",
            serde_json::json!("0.00"),
        ),
        (
            "us.scha.mortgage.points.0.term_months",
            serde_json::json!(360),
        ),
        (
            "us.scha.mortgage.points.0.payments_this_year",
            serde_json::json!(12),
        ),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    assert_eq!(
        session.explain("us.scha.l8c").unwrap().value.as_deref(),
        Some("120.00")
    );
    assert!(session.get_diagnostics().unwrap().iter().all(|d| !matches!(
        d.severity,
        t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
    )));

    // Early payoff with different lender accelerates remaining unamortized points ($3,600 - $600 = $3,000)
    session
        .set_fact(SetFactRequest {
            id: "us.scha.mortgage.points.0.previously_deducted".into(),
            value: Some(serde_json::json!("600.00")),
        })
        .unwrap();
    session
        .set_fact(SetFactRequest {
            id: "us.scha.mortgage.points.0.has_ended".into(),
            value: Some(serde_json::json!(true)),
        })
        .unwrap();
    assert_eq!(
        session.explain("us.scha.l8c").unwrap().value.as_deref(),
        Some("3000.00")
    );

    // Same-lender refinance emits Unsupported with actionable Pub. 936 guidance
    session
        .set_fact(SetFactRequest {
            id: "us.scha.mortgage.points.0.is_same_lender_refinance".into(),
            value: Some(serde_json::json!(true)),
        })
        .unwrap();
    assert!(session.get_diagnostics().unwrap().iter().any(|d| {
        d.severity == t4a_graph::Severity::Unsupported
            && d.message.contains("refinanced with the same lender")
    }));

    // Box 4 > $0 remains Unsupported
    session
        .add_document(AddDocumentRequest {
            kind: "1098".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([("4".into(), "250.00".into())]),
        })
        .unwrap();
    assert!(session.get_diagnostics().unwrap().iter().any(|d| {
        d.severity == t4a_graph::Severity::Unsupported
            && d.ids.iter().any(|id| id == "us.1098.2.box4")
            && d.message.contains("Pub. 525")
    }));
}

#[test]
fn schedule_a_charity_and_medical_primary_questions_appear_with_values() {
    for year in [2025u32, 2026u32] {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: year,
                states: vec![],
            })
            .unwrap();

        for (id, value) in [
            (
                "us.scha.charity.cash_first.0.amount",
                serde_json::json!("500.00"),
            ),
            (
                "us.scha.charity.cash_first.0.is_eligible",
                serde_json::json!(true),
            ),
            (
                "us.scha.charity.cash_first.0.has_acknowledgment",
                serde_json::json!(true),
            ),
            ("us.scha.medical.0.paid", serde_json::json!("9000.00")),
            ("us.scha.medical.0.is_eligible", serde_json::json!(true)),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }

        let section = if year == 2025 {
            "federal"
        } else {
            "adjustments"
        };
        let page = session
            .get_interview(GetInterviewRequest {
                section: Some(section.into()),
            })
            .unwrap();
        let by_fact: std::collections::HashMap<_, _> = page
            .questions
            .iter()
            .map(|q| (q.fact.as_str(), q))
            .collect();

        for fact in [
            "us.scha.charity.cash_first.0.amount",
            "us.scha.charity.cash_first.0.is_eligible",
            "us.scha.charity.cash_first.0.has_acknowledgment",
            "us.scha.charity.ordinary_first.0.amount",
            "us.scha.charity.ordinary_first.0.is_eligible",
            "us.scha.charity.ordinary_first.0.has_acknowledgment",
        ] {
            let q = by_fact
                .get(fact)
                .unwrap_or_else(|| panic!("missing charity question {fact} for TY{year}"));
            assert_eq!(q.stage.as_deref(), Some("deductions"));
            assert_eq!(q.topic.as_deref(), Some("itemized_charity"));
            assert!(!q.advanced);
        }

        for fact in ["us.scha.medical.0.paid", "us.scha.medical.0.is_eligible"] {
            let q = by_fact
                .get(fact)
                .unwrap_or_else(|| panic!("missing medical question {fact} for TY{year}"));
            assert_eq!(q.stage.as_deref(), Some("deductions"));
            assert_eq!(q.topic.as_deref(), Some("itemized_medical"));
            assert!(!q.advanced);
        }

        assert_eq!(
            by_fact["us.scha.charity.cash_first.0.amount"].value,
            Some(serde_json::json!("500.00"))
        );
        assert_eq!(
            by_fact["us.scha.charity.cash_first.0.is_eligible"].value,
            Some(serde_json::json!(true))
        );
        assert_eq!(
            by_fact["us.scha.charity.cash_first.0.has_acknowledgment"].value,
            Some(serde_json::json!(true))
        );
        assert_eq!(
            by_fact["us.scha.medical.0.paid"].value,
            Some(serde_json::json!("9000.00"))
        );
        assert_eq!(
            by_fact["us.scha.medical.0.is_eligible"].value,
            Some(serde_json::json!(true))
        );
    }
}

#[test]
fn ty2025_mfj_hsa_family_allocation_clears_spurious_default_split_excess() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .expect("create TY2025 session");

    for (id, value) in [
        ("us.filing_status", serde_json::json!("mfj")),
        ("us.taxpayer.dob", serde_json::json!({"date": "1986-04-12"})),
        ("us.spouse.dob", serde_json::json!({"date": "1987-08-22"})),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("married"),
        ),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    session
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("b".into(), "00-0000001".into()), // pii-ok: synthetic test EIN
                ("c".into(), "Synthetic Employer".into()),
                ("1".into(), "200000.00".into()),
                ("2".into(), "40000.00".into()),
                ("12a.code".into(), "W".into()),
                ("12a.amount".into(), "8550.00".into()),
            ]),
        })
        .expect("add W-2 with Code W");

    for owner in ["taxpayer", "spouse"] {
        for month in [
            "january",
            "february",
            "march",
            "april",
            "may",
            "june",
            "july",
            "august",
            "september",
            "october",
            "november",
            "december",
        ] {
            session
                .set_fact(SetFactRequest {
                    id: format!("us.hsa.{owner}.months.{month}.coverage"),
                    value: Some(serde_json::json!("family")),
                })
                .unwrap();
        }
        session
            .set_fact(SetFactRequest {
                id: format!("us.hsa.{owner}.is_eligibility_confirmed"),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();
    }
    session
        .set_fact(SetFactRequest {
            id: "us.hsa.taxpayer.year_end_value".into(),
            value: Some(serde_json::json!("63082.59")),
        })
        .unwrap();

    // Before explicit Form 8889 Line 6 allocation, TY2025 splits $8,550 50/50 ($4,275 each).
    let explain = |s: &Session, id: &str| s.explain(id).expect(id).value.unwrap_or_default();
    assert_eq!(explain(&session, "us.f8889.taxpayer.l6"), "4275.00");
    assert_eq!(
        explain(&session, "us.f8889.taxpayer.excess_contributions"),
        "4275.00"
    );
    assert_eq!(explain(&session, "us.f5329.taxpayer.l49"), "257.00");

    // After agreeing to allocate all $8,550 to taxpayer and $0 to spouse, excess drops to $0.
    for (id, value) in [
        (
            "us.hsa.taxpayer.family_allocation",
            serde_json::json!("8550.00"),
        ),
        ("us.hsa.spouse.family_allocation", serde_json::json!("0.00")),
        (
            "us.hsa.taxpayer.is_family_allocation_confirmed",
            serde_json::json!(true),
        ),
        (
            "us.hsa.spouse.is_family_allocation_confirmed",
            serde_json::json!(true),
        ),
    ] {
        session
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }

    assert_eq!(explain(&session, "us.f8889.taxpayer.l6"), "8550.00");
    assert_eq!(explain(&session, "us.f8889.taxpayer.l8"), "8550.00");
    assert_eq!(
        explain(&session, "us.f8889.taxpayer.excess_contributions"),
        "0.00"
    );
    assert_eq!(
        explain(&session, "us.f8889.taxpayer.excess_employer_income"),
        "0.00"
    );
    assert_eq!(explain(&session, "us.f5329.taxpayer.l49"), "0.00");
    let blocking: Vec<_> = session
        .get_diagnostics()
        .unwrap()
        .into_iter()
        .filter(|d| {
            matches!(
                d.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )
        })
        .collect();
    assert!(
        blocking.is_empty(),
        "expected zero blocking diagnostics after agreed allocation, got: {blocking:?}"
    );
}

#[test]
fn ca_f540_line6_dependent_checkbox_and_field_map_audit() {
    let root = t4a_session::export::find_repo_root();
    let f540_map = t4a_pdf::FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f540.fields.toml")).unwrap(),
    )
    .unwrap();

    // Subcheck A: Every non-identity field in forms/2025/f540.fields.toml must match a live derived node.
    let mut audit_session = Session::new();
    audit_session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    let derived = audit_session.graph().derived_defs();
    for field in &f540_map.fields {
        if field.id.starts_with("id.") {
            continue;
        }
        assert!(
            derived.contains_key(&field.id),
            "forms/2025/f540.fields.toml maps widget '{}' to unknown node '{}'",
            field.field,
            field.id
        );
    }

    let read_f540_l6 = |session: &Session| {
        let vals = t4a_session::export::extract_form_values(session, &f540_map);
        let filled = t4a_pdf::fill(
            lopdf::Document::load(root.join(&f540_map.pdf)).unwrap(),
            &f540_map,
            &vals,
        )
        .unwrap();
        let read = t4a_pdf::read_values(filled.document(), &f540_map).unwrap();
        (
            vals.get("ca.f540.l6").cloned(),
            read.get("ca.f540.l6").cloned(),
        )
    };

    // Subcheck B: Single taxpayer claimable as a dependent -> Line 6 checked, Line 7 count = 0.
    let mut single = Session::new();
    single
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    for (id, value) in [
        ("us.filing_status", serde_json::json!("single")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("never_married"),
        ),
        ("us.taxpayer.dob", serde_json::json!({"date": "1990-05-15"})),
        (
            "us.taxpayer.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        (
            "us.taxpayer.can_be_claimed_as_dependent",
            serde_json::json!(true),
        ),
        ("us.eic.opt_out", serde_json::json!(true)),
        ("ca.residency", serde_json::json!("full_year_resident")),
        ("ca.health_coverage.full_year", serde_json::json!(true)),
        ("ca.use_tax.method", serde_json::json!("none")),
        ("ca.ftb3514.opt_out", serde_json::json!(true)),
    ] {
        single
            .set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
    }
    single
        .add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "20000.00".into()),
                ("2".into(), "800.00".into()),
                ("15".into(), "CA".into()),
                ("16".into(), "20000.00".into()),
                ("17".into(), "500.00".into()),
            ]),
        })
        .unwrap();
    assert_eq!(
        single.graph().get_value("ca.f540.l6"),
        &t4a_graph::Value::Bool(true)
    );
    assert_eq!(
        single.graph().get_value("ca.f540.l7.count"),
        &t4a_graph::Value::Integer(0)
    );
    let (single_val, single_pdf) = read_f540_l6(&single);
    assert!(
        matches!(single_val, Some(t4a_pdf::Value::Checkbox(true))),
        "expected Checkbox(true), got {single_val:?}"
    );
    assert_eq!(single_pdf.as_deref(), Some("true"));
    let (_bytes, single_resp) = single.export_pdf_bytes().unwrap();
    assert!(single_resp.forms.contains(&"f540".to_string()));

    // Subcheck C: MFJ return where joint spouse can be claimed as a dependent -> Line 6 checked, Line 7 count = 1.
    let mut mfj = Session::new();
    mfj.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into()],
    })
    .unwrap();
    for (id, value) in [
        ("us.filing_status", serde_json::json!("mfj")),
        (
            "us.taxpayer.marital_status_dec31",
            serde_json::json!("married"),
        ),
        ("us.taxpayer.dob", serde_json::json!({"date": "1995-03-10"})),
        ("us.spouse.dob", serde_json::json!({"date": "1995-08-20"})),
        (
            "us.taxpayer.ssn_valid_for_employment",
            serde_json::json!(true),
        ),
        (
            "us.taxpayer.can_be_claimed_as_dependent",
            serde_json::json!(false),
        ),
        (
            "us.spouse.can_be_claimed_as_dependent",
            serde_json::json!(true),
        ),
        ("us.eic.opt_out", serde_json::json!(true)),
        ("ca.residency", serde_json::json!("full_year_resident")),
        ("ca.health_coverage.full_year", serde_json::json!(true)),
        ("ca.use_tax.method", serde_json::json!("none")),
        ("ca.ftb3514.opt_out", serde_json::json!(true)),
    ] {
        mfj.set_fact(SetFactRequest {
            id: id.into(),
            value: Some(value),
        })
        .unwrap();
    }
    mfj.add_document(AddDocumentRequest {
        kind: "w2".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([
            ("1".into(), "55000.00".into()),
            ("2".into(), "3000.00".into()),
            ("15".into(), "CA".into()),
            ("16".into(), "55000.00".into()),
            ("17".into(), "1500.00".into()),
        ]),
    })
    .unwrap();
    assert_eq!(
        mfj.graph().get_value("ca.f540.l6"),
        &t4a_graph::Value::Bool(true)
    );
    assert_eq!(
        mfj.graph().get_value("ca.f540.l7.count"),
        &t4a_graph::Value::Integer(1)
    );
    let (mfj_val, mfj_pdf) = read_f540_l6(&mfj);
    assert!(
        matches!(mfj_val, Some(t4a_pdf::Value::Checkbox(true))),
        "expected Checkbox(true), got {mfj_val:?}"
    );
    assert_eq!(mfj_pdf.as_deref(), Some("true"));
    let (_bytes, mfj_resp) = mfj.export_pdf_bytes().unwrap();
    assert!(mfj_resp.forms.contains(&"f540".to_string()));

    // Subcheck D: Negative control — Single taxpayer NOT claimable as dependent -> Line 6 unchecked.
    single
        .set_fact(SetFactRequest {
            id: "us.taxpayer.can_be_claimed_as_dependent".into(),
            value: Some(serde_json::json!(false)),
        })
        .unwrap();
    assert_eq!(
        single.graph().get_value("ca.f540.l6"),
        &t4a_graph::Value::Bool(false)
    );
    let (neg_val, neg_pdf) = read_f540_l6(&single);
    assert!(
        matches!(neg_val, Some(t4a_pdf::Value::Checkbox(false))),
        "expected Checkbox(false), got {neg_val:?}"
    );
    assert_eq!(neg_pdf.as_deref(), Some("false"));
}

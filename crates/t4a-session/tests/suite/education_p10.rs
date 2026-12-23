//! Scenario P10: Education credits, per-academic-period expenses, and Form 8863.
//! Independent oracle is research/P10-EDUCATION-8863-2025.md.

use serde_json::json;
use t4a_graph::{Severity, Value};
use t4a_model::Scenario;
use t4a_money::Money;
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, ExportPdfRequest, GetInterviewRequest,
    NewReturnRequest, OpenReturnRequest, SaveReturnRequest, Session, SetFactRequest,
};

fn scenario() -> Scenario {
    Scenario::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parity/2025/parity-2025-p10-education-8863.toml"),
    )
    .unwrap()
}

fn set(s: &mut Session, id: &str, value: Option<serde_json::Value>) {
    s.set_fact(SetFactRequest {
        id: id.into(),
        value,
    })
    .unwrap();
}

fn add_student(s: &mut Session) -> usize {
    s.add_group_instance(AddGroupInstanceRequest {
        group: "us.edu.student".into(),
    })
    .unwrap()
    .index
}

fn set_identities(s: &mut Session) {
    // Taxpayer and spouse identity
    for (id, val) in [
        ("id.taxpayer.name.first", "Alex"),
        ("id.taxpayer.name.last", "Taylor"),
        ("id.taxpayer.ssn", "000-00-1010"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.taxpayer.street", "123 Education Way"),
        ("id.taxpayer.city", "Sacramento"),
        ("id.taxpayer.state", "CA"),
        ("id.taxpayer.zip", "95814"),
        ("id.spouse.name.first", "Jordan"),
        ("id.spouse.name.last", "Taylor"),
        ("id.spouse.ssn", "000-00-1011"), /* pii-ok: synthetic test fixture fake ssn */
    ] {
        set(s, id, Some(json!(val)));
    }

    // Student 0 identity & institution
    for (id, val) in [
        ("id.edu.student.0.name", "Sam Taylor"),
        ("id.edu.student.0.ssn", "000-00-2020"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.edu.student.0.institution.0.name", "State University"),
        (
            "id.edu.student.0.institution.0.address",
            "100 Campus Dr, Berkeley, CA 94720",
        ),
        (
            "id.edu.student.0.institution.0.ein",
            "12-3456789", /* pii-ok: synthetic test fixture fake ein */
        ),
    ] {
        set(s, id, Some(json!(val)));
    }

    // Student 1 identity & institution
    for (id, val) in [
        ("id.edu.student.1.name", "Riley Taylor"),
        ("id.edu.student.1.ssn", "000-00-2021"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.edu.student.1.institution.0.name", "City College"),
        (
            "id.edu.student.1.institution.0.address",
            "200 College Ave, Sacramento, CA 95818",
        ),
        (
            "id.edu.student.1.institution.0.ein",
            "98-7654321", /* pii-ok: synthetic test fixture fake ein */
        ),
    ] {
        set(s, id, Some(json!(val)));
    }
}

fn assert_oracle(s: &Session) {
    let sc = scenario();
    for (id, expected) in &sc.expected {
        let value = s.graph().get_value(id);
        match value {
            Value::Money(m) => {
                let exp_m = expected.parse::<Money>().unwrap_or_else(|_| {
                    panic!("failed to parse expected money for {id}: {expected}")
                });
                assert_eq!(*m, exp_m, "line {id} mismatch");
            }
            Value::Integer(n) => assert_eq!(n.to_string(), *expected, "line {id} mismatch"),
            Value::Bool(b) => assert_eq!(b.to_string(), *expected, "line {id} mismatch"),
            Value::Rate(r) => {
                let exp_r = t4a_money::Rate::decimal(expected).unwrap_or_else(|_| {
                    panic!("failed to parse expected rate for {id}: {expected}")
                });
                assert_eq!(*r, exp_r, "line {id} mismatch");
            }
            Value::Enum(e) | Value::Text(e) => {
                assert_eq!(e, expected, "line {id} mismatch");
            }
            _ => panic!("unexpected value kind for {id}: {value:?}"),
        }
    }
    let diagnostics = s.get_diagnostics().unwrap();
    let blocking: Vec<_> = diagnostics
        .iter()
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        .collect();
    assert!(
        blocking.is_empty(),
        "unexpected blocking diagnostics: {:?}",
        blocking
    );
}

#[test]
fn test_p10_scenario_parity_calculation() {
    let mut s = Session::new();
    s.load_scenario(&scenario()).unwrap();
    assert_oracle(&s);
}

#[test]
fn test_p10_interview_entry_encrypted_save_reopen_and_pdf_roundtrip() {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into()],
    })
    .unwrap();

    // Add two students
    assert_eq!(add_student(&mut s), 0);
    assert_eq!(add_student(&mut s), 1);

    // Apply scenario facts
    let sc = scenario();
    for (id, v) in sc.to_graph_facts() {
        if id.starts_with("us.w2.") || id.starts_with("us.1099-int.") {
            continue;
        }
        let value = match v {
            Value::Bool(b) => json!(b),
            Value::Integer(n) => json!(n),
            Value::Money(m) => json!(m.to_string()),
            Value::Date(d) => json!({"date": d.to_string()}),
            Value::Enum(t) | Value::Text(t) => json!(t),
            _ => panic!("unexpected input {id}"),
        };
        set(&mut s, &id, Some(value));
    }

    // Add documents
    for doc in sc.documents {
        s.add_document(AddDocumentRequest {
            kind: doc.kind,
            owner: doc.owner,
            boxes: doc.boxes,
        })
        .unwrap();
    }

    // Set identities
    set_identities(&mut s);

    // Assert scenario matches
    assert_oracle(&s);

    // Verify interview page structure
    let fed_page = s
        .get_interview(GetInterviewRequest {
            section: Some("federal".into()),
        })
        .unwrap();
    let student_group = fed_page
        .groups
        .iter()
        .find(|g| g.group == "us.edu.student")
        .expect("us.edu.student repeat group should exist");
    assert_eq!(student_group.instances.len(), 2);

    // Save encrypted return
    let save_path = std::env::temp_dir().join(format!("t4a_p10_{}.t4a", std::process::id()));
    s.save_return(SaveReturnRequest {
        path: save_path.to_str().unwrap().into(),
        passphrase: Some("synthetic-p10-passphrase".into()),
    })
    .unwrap();

    // Verify encryption format and zero plaintext leak
    let raw_bytes = std::fs::read(&save_path).unwrap();
    assert_eq!(&raw_bytes[..10], t4a_session::MAGIC_HEADER_V2);
    assert!(!raw_bytes.windows(b"Taylor".len()).any(|w| w == b"Taylor"));
    assert!(
        !raw_bytes
            .windows(b"Berkeley".len())
            .any(|w| w == b"Berkeley")
    );

    // Reopen encrypted return in fresh session
    let mut reopened = Session::new();
    reopened
        .open_return(OpenReturnRequest {
            path: save_path.to_str().unwrap().into(),
            passphrase: Some("synthetic-p10-passphrase".into()),
        })
        .unwrap();
    let _ = std::fs::remove_file(save_path);

    assert_oracle(&reopened);
    assert_eq!(reopened.group_counts().get("us.edu.student"), Some(&2));

    // Export return package to PDF
    let pdf_path = std::env::temp_dir().join(format!("t4a_p10_{}.pdf", std::process::id()));
    let result = reopened
        .export_pdf(ExportPdfRequest {
            path: pdf_path.to_str().unwrap().into(),
        })
        .unwrap();

    assert_eq!(result.forms, ["f1040", "sch3", "f8863", "f540"]);

    // Extract PDF and verify all values
    let pdf_doc = lopdf::Document::load(&pdf_path).unwrap();
    let _ = std::fs::remove_file(&pdf_path);

    let extracted = t4a_extract::extract_document(&pdf_doc).unwrap();

    // Form 8863 should have exactly 3 pages (Page 1 summary + 2 student Page 2s)
    assert_eq!(
        *extracted
            .per_form_page_counts
            .get("f8863")
            .expect("f8863 in counts"),
        3
    );

    // Form 8863 Page 1 summary lines (unindexed)
    assert_eq!(extracted.values.get("us.f8863.l1"), Some(&"2500".into()));
    assert_eq!(extracted.values.get("us.f8863.l8"), Some(&"1000".into()));
    assert_eq!(extracted.values.get("us.f8863.l9"), Some(&"1500".into()));
    assert_eq!(extracted.values.get("us.f8863.l10"), Some(&"6000".into()));
    assert_eq!(extracted.values.get("us.f8863.l11"), Some(&"6000".into()));
    assert_eq!(extracted.values.get("us.f8863.l12"), Some(&"1200".into()));
    assert_eq!(extracted.values.get("us.f8863.l13"), Some(&"180000".into()));
    assert_eq!(extracted.values.get("us.f8863.l18"), Some(&"1200".into()));
    assert_eq!(extracted.values.get("us.f8863.l19"), Some(&"2700".into()));

    // Form 8863 Page 2 Student 0 (AOTC) mapped to us.f8863.0.*
    assert_eq!(extracted.values.get("us.f8863.0.l27"), Some(&"4000".into()));
    assert_eq!(extracted.values.get("us.f8863.0.l28"), Some(&"2000".into()));
    assert_eq!(extracted.values.get("us.f8863.0.l29"), Some(&"500".into()));
    assert_eq!(extracted.values.get("us.f8863.0.l30"), Some(&"2500".into()));

    // Form 8863 Page 2 Student 1 (LLC) mapped to us.f8863.1.*
    assert_eq!(extracted.values.get("us.f8863.1.l31"), Some(&"6000".into()));

    // Schedule 3 & Form 1040 lines
    assert_eq!(extracted.values.get("us.sch3.l3"), Some(&"2700".into()));
    assert_eq!(extracted.values.get("us.sch3.l8"), Some(&"2700".into()));
    assert_eq!(extracted.values.get("us.f1040.l20"), Some(&"2700".into()));
    assert_eq!(extracted.values.get("us.f1040.l29"), Some(&"1000".into()));

    // California Form 540 lines
    assert_eq!(extracted.values.get("ca.f540.l12"), Some(&"110000".into()));
    assert_eq!(extracted.values.get("ca.f540.l18"), Some(&"11412".into()));
    assert_eq!(extracted.values.get("ca.f540.l19"), Some(&"98588".into()));
    assert_eq!(extracted.values.get("ca.f540.l31"), Some(&"2986".into()));
    assert_eq!(extracted.values.get("ca.f540.l32"), Some(&"306".into()));
    assert_eq!(extracted.values.get("ca.f540.l35"), Some(&"2680".into()));
    assert_eq!(extracted.values.get("ca.f540.l71"), Some(&"3200".into()));
    assert_eq!(extracted.values.get("ca.f540.l78"), Some(&"3200".into()));
    assert_eq!(extracted.values.get("ca.f540.l97"), Some(&"520".into()));
    assert_eq!(extracted.values.get("ca.f540.l115"), Some(&"520".into()));
}

#[test]
fn test_p10_boundary_missing_1098t_or_ein_refuses_export_or_errors() {
    // 1. Missing Form 1098-T requirement confirmation emits error diagnostic and disqualifies credit
    let mut s = Session::new();
    s.load_scenario(&scenario()).unwrap();
    set(
        &mut s,
        "us.edu.student.0.form_1098t_requirement_confirmed",
        None,
    );

    let diags = s.get_diagnostics().unwrap();
    let has_error = diags.iter().any(|d| {
        d.severity == Severity::Error
            && d.ids
                .iter()
                .any(|id| id == "us.edu.student.0.form_1098t_requirement_confirmed")
    });
    assert!(
        has_error,
        "missing 1098-T confirmation should emit error diagnostic: {:?}",
        diags
    );
    assert_eq!(
        s.graph().get_value("us.f8863.eligibility_confirmed"),
        &Value::Bool(false)
    );

    // 2. Missing institution EIN for Student 0 refuses PDF export
    let mut s2 = Session::new();
    s2.load_scenario(&scenario()).unwrap();
    set_identities(&mut s2);
    // Remove EIN for student 0
    set(&mut s2, "id.edu.student.0.institution.0.ein", None);

    let pdf_path =
        std::env::temp_dir().join(format!("t4a_p10_missing_ein_{}.pdf", std::process::id()));
    let res = s2.export_pdf(ExportPdfRequest {
        path: pdf_path.to_str().unwrap().into(),
    });
    assert!(res.is_err(), "missing institution EIN should refuse export");
    let err_msg = res.unwrap_err().to_string();
    assert!(
        err_msg.contains("id.edu.student.0.institution.0.ein"),
        "expected error about missing EIN, got: {err_msg}"
    );

    // 3. Unanswered Form 1098-T question on Line 22 refuses PDF export
    let mut s3 = Session::new();
    s3.load_scenario(&scenario()).unwrap();
    set_identities(&mut s3);
    set(
        &mut s3,
        "us.edu.student.0.institution.0.received_1098t_2025",
        None,
    );

    let res3 = s3.export_pdf(ExportPdfRequest {
        path: pdf_path.to_str().unwrap().into(),
    });
    assert!(
        res3.is_err(),
        "unanswered line 22 question should refuse export"
    );
    let err_msg3 = res3.unwrap_err().to_string();
    assert!(
        err_msg3.contains("1098-T") && err_msg3.contains("line 22"),
        "expected error about line 22, got: {err_msg3}"
    );
}

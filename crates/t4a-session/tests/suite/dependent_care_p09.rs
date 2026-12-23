//! P09 independent oracle is research/P09-DEPENDENT-CARE-2025.md, not engine output.
use serde_json::json;
use t4a_graph::{Severity, Value};
use t4a_model::Scenario;
use t4a_money::{Money, Rate};
use t4a_pdf::{FieldMap, fill, read_values};
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, ExportPdfRequest, NewReturnRequest,
    OpenReturnRequest, SaveReturnRequest, Session, SetFactRequest,
};

fn scenario() -> Scenario {
    Scenario::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parity/2025/parity-2025-p09-dependent-care.toml"),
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

fn add_person(s: &mut Session) {
    s.add_group_instance(AddGroupInstanceRequest {
        group: "us.person".into(),
    })
    .unwrap();
}

fn assert_oracle(s: &Session) {
    for (id, expected) in scenario().expected {
        let value = s.graph().get_value(&id);
        match value {
            Value::Money(m) => assert_eq!(*m, expected.parse::<Money>().unwrap(), "{id}"),
            Value::Integer(n) => assert_eq!(n.to_string(), expected, "{id}"),
            Value::Bool(b) => assert_eq!(b.to_string(), expected, "{id}"),
            Value::Rate(r) => assert_eq!(*r, Rate::decimal(&expected).unwrap(), "{id}"),
            _ => panic!("{id}: {value:?}"),
        }
    }
    assert!(
        s.get_diagnostics()
            .unwrap()
            .iter()
            .all(|d| !matches!(d.severity, Severity::Error | Severity::Unsupported)),
        "unexpected diagnostics: {:?}",
        s.get_diagnostics().unwrap()
    );
}

#[test]
fn p09_oracle_parity_matches_scenario() {
    let mut s = Session::new();
    s.load_scenario(&scenario()).unwrap();
    assert_oracle(&s);
}

#[test]
fn p09_interview_entry_encrypted_save_reopen_and_export() {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into()],
    })
    .unwrap();

    // Two dependent children in household
    add_person(&mut s);
    add_person(&mut s);

    for (id, v) in scenario().to_graph_facts() {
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

    for doc in scenario().documents {
        s.add_document(AddDocumentRequest {
            kind: doc.kind,
            owner: doc.owner,
            boxes: doc.boxes,
        })
        .unwrap();
    }

    // Set identity facts for export
    for (id, value) in [
        ("id.taxpayer.name", "Synthetic Taxpayer"),
        ("id.taxpayer.ssn", "000-00-0001"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.spouse.name", "Synthetic Spouse"),
        ("id.spouse.ssn", "000-00-0002"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.0.name.first", "Child"),
        ("id.dependent.0.name.last", "One"),
        ("id.dependent.0.ssn", "000-00-0091"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.0.relationship", "son"),
        ("id.dependent.1.name.first", "Child"),
        ("id.dependent.1.name.last", "Two"),
        ("id.dependent.1.ssn", "000-00-0092"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.1.relationship", "daughter"),
        ("id.careperson.0.first", "Child"),
        ("id.careperson.0.last", "One"),
        ("id.careperson.0.ssn", "000-00-0091"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.careperson.1.first", "Child"),
        ("id.careperson.1.last", "Two"),
        ("id.careperson.1.ssn", "000-00-0092"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.provider.0.name", "Sunshine Daycare Center"),
        ("id.provider.0.address", "123 Sunny St, San Jose, CA 95112"),
        ("id.provider.0.tin", "12-3456789"), /* pii-ok: synthetic test fixture fake ein */
    ] {
        set(&mut s, id, Some(json!(value)));
    }

    assert_oracle(&s);

    // Encrypted save & reopen round trip
    let path = std::env::temp_dir().join(format!("t4a_p09_{}.t4a", std::process::id()));
    s.save_return(SaveReturnRequest {
        path: path.to_str().unwrap().into(),
        passphrase: Some("synthetic-p09-passphrase".into()),
    })
    .unwrap();
    let raw = std::fs::read(&path).unwrap();
    assert_eq!(&raw[..10], t4a_session::MAGIC_HEADER_V2);
    assert!(
        !raw.windows(b"Sunshine Daycare Center".len())
            .any(|w| w == b"Sunshine Daycare Center")
    );

    let mut fresh = Session::new();
    fresh
        .open_return(OpenReturnRequest {
            path: path.to_str().unwrap().into(),
            passphrase: Some("synthetic-p09-passphrase".into()),
        })
        .unwrap();
    let _ = std::fs::remove_file(&path);
    assert_oracle(&fresh);

    // Export PDF package
    let pdf_path = std::env::temp_dir().join(format!("t4a_p09_{}.pdf", std::process::id()));
    let result = fresh
        .export_pdf(ExportPdfRequest {
            path: pdf_path.to_str().unwrap().into(),
        })
        .unwrap();
    assert_eq!(
        result.forms,
        ["f1040", "sch3", "f2441", "sch8812", "f540", "f3506"]
    );
    let pdf = lopdf::Document::load(&pdf_path).unwrap();
    let _ = std::fs::remove_file(&pdf_path);

    // Verify extraction on combined export document
    let printed = t4a_extract::extract_document(&pdf).unwrap();
    for (id, expected) in scenario().expected {
        if let Some(actual) = printed.values.get(&id) {
            assert_eq!(actual, &expected, "printed {id}");
        }
    }

    // Individual form extraction and field reading
    let root = t4a_session::export::find_repo_root();
    let f1040_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f1040.fields.toml")).unwrap(),
    )
    .unwrap();
    let sch3_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/sch3.fields.toml")).unwrap(),
    )
    .unwrap();
    let f2441_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f2441.fields.toml")).unwrap(),
    )
    .unwrap();
    let f540_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f540.fields.toml")).unwrap(),
    )
    .unwrap();
    let f3506_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f3506.fields.toml")).unwrap(),
    )
    .unwrap();

    let f1040_vals = t4a_session::export::extract_form_values(&fresh, &f1040_map);
    let sch3_vals = t4a_session::export::extract_form_values(&fresh, &sch3_map);
    let f2441_vals = t4a_session::export::extract_form_values(&fresh, &f2441_map);
    let f540_vals = t4a_session::export::extract_form_values(&fresh, &f540_map);
    let f3506_vals = t4a_session::export::extract_form_values(&fresh, &f3506_map);

    let f1040_filled = fill(
        lopdf::Document::load(root.join(&f1040_map.pdf)).unwrap(),
        &f1040_map,
        &f1040_vals,
    )
    .unwrap();
    let f1040_read = read_values(f1040_filled.document(), &f1040_map).unwrap();
    assert_eq!(
        f1040_read.get("us.f1040.l1a").map(String::as_str),
        Some("80000")
    );
    assert_eq!(
        f1040_read.get("us.f1040.l20").map(String::as_str),
        Some("600")
    );

    let sch3_filled = fill(
        lopdf::Document::load(root.join(&sch3_map.pdf)).unwrap(),
        &sch3_map,
        &sch3_vals,
    )
    .unwrap();
    let sch3_read = read_values(sch3_filled.document(), &sch3_map).unwrap();
    assert_eq!(sch3_read.get("us.sch3.l2").map(String::as_str), Some("600"));

    let f2441_filled = fill(
        lopdf::Document::load(root.join(&f2441_map.pdf)).unwrap(),
        &f2441_map,
        &f2441_vals,
    )
    .unwrap();
    let f2441_read = read_values(f2441_filled.document(), &f2441_map).unwrap();
    assert_eq!(
        f2441_read.get("us.f2441.l0.student").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f2441_read.get("us.f2441.l4").map(String::as_str),
        Some("76800")
    );
    assert_eq!(
        f2441_read.get("us.f2441.l5").map(String::as_str),
        Some("7200")
    );
    assert_eq!(
        f2441_read.get("us.f2441.l11").map(String::as_str),
        Some("600")
    );
    assert_eq!(
        f2441_read.get("us.f2441.l12").map(String::as_str),
        Some("3000")
    );
    assert_eq!(
        f2441_read.get("us.f2441.l25").map(String::as_str),
        Some("3000")
    );
    assert_eq!(
        f2441_read.get("us.f2441.l31").map(String::as_str),
        Some("3000")
    );

    let f540_filled = fill(
        lopdf::Document::load(root.join(&f540_map.pdf)).unwrap(),
        &f540_map,
        &f540_vals,
    )
    .unwrap();
    let f540_read = read_values(f540_filled.document(), &f540_map).unwrap();
    assert_eq!(
        f540_read.get("ca.f540.l40").map(String::as_str),
        Some("204")
    );

    let f3506_filled = fill(
        lopdf::Document::load(root.join(&f3506_map.pdf)).unwrap(),
        &f3506_map,
        &f3506_vals,
    )
    .unwrap();
    let f3506_read = read_values(f3506_filled.document(), &f3506_map).unwrap();
    assert_eq!(
        f3506_read.get("ca.f3506.l4").map(String::as_str),
        Some("76800")
    );
    assert_eq!(
        f3506_read.get("ca.f3506.l5").map(String::as_str),
        Some("7200")
    );
    assert_eq!(
        f3506_read.get("ca.f3506.l6").map(String::as_str),
        Some("3000")
    );
    assert_eq!(
        f3506_read.get("ca.f3506.l8").map(String::as_str),
        Some("600")
    );
    assert_eq!(
        f3506_read.get("ca.f3506.l12").map(String::as_str),
        Some("204")
    );
}

#[test]
fn p09_omitting_monthly_facts_for_student_spouse_with_wages_emits_unsupported_and_refuses_export() {
    let mut s = Session::new();
    s.load_scenario(&scenario()).unwrap();

    // Clear all monthly facts for spouse
    for m in 1..=12 {
        set(
            &mut s,
            &format!("us.spouse.dcare.month.{m}.earned_income"),
            None,
        );
        set(
            &mut s,
            &format!("us.spouse.dcare.month.{m}.student_or_disabled"),
            None,
        );
    }
    // Set student_disabled_months to 8
    set(
        &mut s,
        "us.spouse.dcare.student_disabled_months",
        Some(json!(8)),
    );

    // Verify diagnostic
    let diags = s.get_diagnostics().unwrap();
    let unsupported = diags.iter().find(|d| {
        d.ids
            .iter()
            .any(|id| id == "us.dcare.monthly_earned_income")
    });
    assert!(
        unsupported.is_some(),
        "Expected unsupported diagnostic for us.dcare.monthly_earned_income, got: {:?}",
        diags
    );
    assert_eq!(unsupported.unwrap().severity, Severity::Unsupported);

    // Provide required identity facts so export would otherwise proceed
    for (id, value) in [
        ("id.taxpayer.name", "Synthetic Taxpayer"),
        ("id.taxpayer.ssn", "000-00-0001"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.spouse.name", "Synthetic Spouse"),
        ("id.spouse.ssn", "000-00-0002"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.0.name.first", "Child"),
        ("id.dependent.0.name.last", "One"),
        ("id.dependent.0.ssn", "000-00-0091"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.0.relationship", "son"),
        ("id.dependent.1.name.first", "Child"),
        ("id.dependent.1.name.last", "Two"),
        ("id.dependent.1.ssn", "000-00-0092"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.1.relationship", "daughter"),
        ("id.careperson.0.first", "Child"),
        ("id.careperson.0.last", "One"),
        ("id.careperson.0.ssn", "000-00-0091"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.careperson.1.first", "Child"),
        ("id.careperson.1.last", "Two"),
        ("id.careperson.1.ssn", "000-00-0092"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.provider.0.name", "Sunshine Daycare Center"),
        ("id.provider.0.address", "123 Sunny St, San Jose, CA 95112"),
        ("id.provider.0.tin", "12-3456789"), /* pii-ok: synthetic test fixture fake ein */
    ] {
        set(&mut s, id, Some(json!(value)));
    }

    // Verify export is refused
    let pdf_path = std::env::temp_dir().join(format!("t4a_p09_refusal_{}.pdf", std::process::id()));
    if pdf_path.exists() {
        let _ = std::fs::remove_file(&pdf_path);
    }
    let res = s.export_pdf(ExportPdfRequest {
        path: pdf_path.to_str().unwrap().into(),
    });
    assert!(
        res.is_err(),
        "export should be refused when unsupported diagnostic is present"
    );
    let err_msg = format!("{:?}", res.unwrap_err());
    assert!(
        err_msg.contains("us.dcare.monthly_earned_income"),
        "error message should cite us.dcare.monthly_earned_income: {err_msg}"
    );
    assert!(
        !pdf_path.exists(),
        "destination file should not be created on refusal"
    );
}

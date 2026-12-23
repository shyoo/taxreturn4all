//! P07's independent oracle is research/P07-HOUSEHOLD-2025.md, not engine output.
use serde_json::json;
use t4a_graph::{Severity, Value};
use t4a_model::{Question, Scenario};
use t4a_money::Money;
use t4a_pdf::{FieldMap, fill, read_values};
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, ExportPdfRequest, GetInterviewRequest,
    NewReturnRequest, OpenReturnRequest, RemoveGroupInstanceRequest, SaveReturnRequest, Session,
    SetFactRequest,
};

fn scenario() -> Scenario {
    Scenario::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parity/2025/parity-2025-p07-hoh-divorced-student.toml"),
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

fn add(s: &mut Session) {
    s.add_group_instance(AddGroupInstanceRequest {
        group: "us.person".into(),
    })
    .unwrap();
}

fn page(s: &Session, section: &str) -> t4a_model::InterviewPage {
    s.get_interview(GetInterviewRequest {
        section: Some(section.into()),
    })
    .unwrap()
}

fn question(s: &Session, id: &str) -> Question {
    for section in ["federal", "california"] {
        let p = page(s, section);
        if let Some(q) = p
            .questions
            .iter()
            .chain(
                p.groups
                    .iter()
                    .flat_map(|g| g.instances.iter())
                    .flat_map(|i| i.questions.iter()),
            )
            .find(|q| q.fact == id)
        {
            return q.clone();
        }
    }
    panic!("missing concrete interview question {id}");
}

fn loaded() -> Session {
    let mut s = Session::new();
    s.load_scenario(&scenario()).unwrap();
    s
}

fn assert_oracle(s: &Session) {
    for (id, expected) in scenario().expected {
        let value = s.graph().get_value(&id);
        match value {
            Value::Money(m) => assert_eq!(*m, expected.parse::<Money>().unwrap(), "{id}"),
            Value::Integer(n) => assert_eq!(n.to_string(), expected, "{id}"),
            Value::Bool(b) => assert_eq!(b.to_string(), expected, "{id}"),
            _ => panic!("{id}: {value:?}"),
        }
    }
    assert!(
        s.get_diagnostics()
            .unwrap()
            .iter()
            .all(|d| !matches!(d.severity, Severity::Error | Severity::Unsupported))
    );
}

#[test]
fn p07_can_be_entered_with_concrete_interview_questions_and_reopened_encrypted() {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into()],
    })
    .unwrap();
    assert!(
        page(&s, "federal")
            .questions
            .iter()
            .all(|q| !q.fact.starts_with("us.person."))
    );
    add(&mut s);
    add(&mut s);
    set(&mut s, "us.filing_status", Some(json!("hoh")));
    for (id, v) in scenario().to_graph_facts() {
        // Source-document facts are added as documents below.
        if id.starts_with("us.w2.") || id.starts_with("us.1099-int.") {
            continue;
        }
        let q = question(&s, &id);
        // The federal interview groups all unmarried statuses. FTB separately asks for the decree.
        let value = if id == "us.taxpayer.marital_status_dec31" {
            json!("unmarried")
        } else {
            match v {
                Value::Bool(b) => json!(b),
                Value::Integer(n) => json!(n),
                Value::Money(m) => json!(m.to_string()),
                Value::Date(d) => json!({"date":d.to_string()}),
                Value::Enum(t) | Value::Text(t) => json!(t),
                _ => panic!("unexpected input {id}"),
            }
        };
        if q.kind == t4a_model::QuestionKind::Choice {
            assert!(
                q.choices.as_ref().is_some_and(|choices| choices
                    .iter()
                    .any(|c| Some(c.value.as_str()) == value.as_str())),
                "{id}: {value}, {:?}",
                q.choices
            );
        }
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
    for (id, value) in [
        ("id.dependent.0.name.first", "Synthetic"),
        ("id.dependent.0.name.last", "Student"),
        ("id.dependent.0.ssn", "000-00-0001"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.1.name.first", "Synthetic"),
        ("id.dependent.1.name.last", "Child"),
        ("id.dependent.1.ssn", "000-00-0002"), /* pii-ok: synthetic test fixture fake ssn */
    ] {
        question(&s, id);
        set(&mut s, id, Some(json!(value)));
    }
    assert_oracle(&s);
    let definitions = s.interview_registry().questions();
    let ids: std::collections::BTreeSet<_> = definitions.iter().map(|q| &q.fact).collect();
    assert_eq!(ids.len(), definitions.len(), "duplicate interview controls");
    let path = std::env::temp_dir().join(format!("t4a_p07_{}.t4a", std::process::id()));
    s.save_return(SaveReturnRequest {
        path: path.to_str().unwrap().into(),
        passphrase: Some("synthetic-household-passphrase".into()),
    })
    .unwrap();
    assert!(
        !std::fs::read(&path)
            .unwrap()
            .windows(b"Synthetic".len())
            .any(|w| w == b"Synthetic")
    );
    let mut fresh = Session::new();
    fresh
        .open_return(OpenReturnRequest {
            path: path.to_str().unwrap().into(),
            passphrase: Some("synthetic-household-passphrase".into()),
        })
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert_oracle(&fresh);
    assert_eq!(fresh.group_counts().get("us.person"), Some(&2));
    assert_eq!(
        question(&fresh, "id.dependent.0.name.last").value,
        Some(json!("Student"))
    );
    let path = std::env::temp_dir().join(format!("t4a_p07_{}.pdf", std::process::id()));
    let result = fresh
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap();
    assert_eq!(
        result.forms,
        ["f1040", "scheic", "sch8812", "f540", "f3514", "f3532"]
    );
    let pdf = lopdf::Document::load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let printed = t4a_extract::extract_document(&pdf).unwrap();
    // Mapped financial lines only; research/P07-HOUSEHOLD-2025.md records PDF coverage limits.
    for (id, expected) in scenario().expected {
        if let Some(actual) = printed.values.get(&id) {
            assert_eq!(actual, &expected, "printed {id}");
        }
    }
    for (id, expected) in [
        ("us.f1040.l34", "8894"),
        ("ca.f540.l115", "469"),
        ("ca.f3532.l1d", "true"),
        ("ca.f3532.l3a.yes", "true"),
        ("ca.f3532.l3b.no", "true"),
        ("ca.f3532.l5", "365"),
    ] {
        assert_eq!(
            printed.values.get(id).map(String::as_str),
            Some(expected),
            "{id}"
        );
    }

    let root = t4a_session::export::find_repo_root();
    let f1040_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f1040.fields.toml")).unwrap(),
    )
    .unwrap();
    let scheic_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/scheic.fields.toml")).unwrap(),
    )
    .unwrap();
    let f540_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f540.fields.toml")).unwrap(),
    )
    .unwrap();
    let f3514_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f3514.fields.toml")).unwrap(),
    )
    .unwrap();

    let f1040_vals = t4a_session::export::extract_form_values(&fresh, &f1040_map);
    let scheic_vals = t4a_session::export::extract_form_values(&fresh, &scheic_map);
    let f540_vals = t4a_session::export::extract_form_values(&fresh, &f540_map);
    let f3514_vals = t4a_session::export::extract_form_values(&fresh, &f3514_map);

    // Form 1040 widget bindings and read_values round trip
    let f1040_filled = fill(
        lopdf::Document::load(root.join(&f1040_map.pdf)).unwrap(),
        &f1040_map,
        &f1040_vals,
    )
    .unwrap();
    let f1040_read = read_values(f1040_filled.document(), &f1040_map).unwrap();
    assert_eq!(
        f1040_read
            .get("id.dependent.0.name.first")
            .map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f1040_read
            .get("id.dependent.0.name.last")
            .map(String::as_str),
        Some("Student")
    );
    assert_eq!(
        f1040_read.get("id.dependent.0.ssn").map(String::as_str),
        Some("000000001")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        f1040_read
            .get("id.dependent.0.relationship")
            .map(String::as_str),
        Some("Son")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.0.ctc")
            .map(String::as_str),
        Some("false")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.0.odc")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f1040_read
            .get("id.dependent.1.name.first")
            .map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f1040_read
            .get("id.dependent.1.name.last")
            .map(String::as_str),
        Some("Child")
    );
    assert_eq!(
        f1040_read.get("id.dependent.1.ssn").map(String::as_str),
        Some("000000002")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        f1040_read
            .get("id.dependent.1.relationship")
            .map(String::as_str),
        Some("Daughter")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.1.ctc")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.1.odc")
            .map(String::as_str),
        Some("false")
    );
    assert!(!f1040_vals.contains_key("id.dependent.2.name.first"));
    assert!(!f1040_vals.contains_key("id.qualifying.child.name"));

    // Schedule EIC widget bindings and read_values round trip
    let scheic_filled = fill(
        lopdf::Document::load(root.join(&scheic_map.pdf)).unwrap(),
        &scheic_map,
        &scheic_vals,
    )
    .unwrap();
    let scheic_read = read_values(scheic_filled.document(), &scheic_map).unwrap();
    assert_eq!(
        scheic_read.get("us.scheic.l1.0").map(String::as_str),
        Some("Synthetic Student")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l2.0").map(String::as_str),
        Some("000000001")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        scheic_read.get("us.scheic.l3.0.digit0").map(String::as_str),
        Some("2")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l3.0.digit1").map(String::as_str),
        Some("0")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l3.0.digit2").map(String::as_str),
        Some("0")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l3.0.digit3").map(String::as_str),
        Some("4")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l4a.0.yes").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l4a.0.no").map(String::as_str),
        Some("false")
    );
    assert!(!scheic_vals.contains_key("us.scheic.l4b.0.yes"));
    assert!(!scheic_vals.contains_key("us.scheic.l4b.0.no"));
    assert_eq!(
        scheic_read.get("us.scheic.l5.0").map(String::as_str),
        Some("Son")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l6.0").map(String::as_str),
        Some("12")
    );

    assert_eq!(
        scheic_read.get("us.scheic.l1.1").map(String::as_str),
        Some("Synthetic Child")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l2.1").map(String::as_str),
        Some("000000002")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        scheic_read.get("us.scheic.l3.1.digit0").map(String::as_str),
        Some("2")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l3.1.digit1").map(String::as_str),
        Some("0")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l3.1.digit2").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l3.1.digit3").map(String::as_str),
        Some("6")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l5.1").map(String::as_str),
        Some("Daughter")
    );
    assert_eq!(
        scheic_read.get("us.scheic.l6.1").map(String::as_str),
        Some("12")
    );
    assert!(!scheic_vals.contains_key("us.scheic.l1.2"));

    // Form 540 widget bindings and read_values round trip
    let f540_filled = fill(
        lopdf::Document::load(root.join(&f540_map.pdf)).unwrap(),
        &f540_map,
        &f540_vals,
    )
    .unwrap();
    let f540_read = read_values(f540_filled.document(), &f540_map).unwrap();
    assert_eq!(
        f540_read
            .get("id.dependent.0.name.first")
            .map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f540_read
            .get("id.dependent.0.name.last")
            .map(String::as_str),
        Some("Student")
    );
    assert_eq!(
        f540_read.get("id.dependent.0.ssn").map(String::as_str),
        Some("000000001")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        f540_read
            .get("id.dependent.0.relationship")
            .map(String::as_str),
        Some("Son")
    );
    assert_eq!(
        f540_read
            .get("id.dependent.1.name.first")
            .map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f540_read
            .get("id.dependent.1.name.last")
            .map(String::as_str),
        Some("Child")
    );
    assert_eq!(
        f540_read.get("id.dependent.1.ssn").map(String::as_str),
        Some("000000002")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        f540_read
            .get("id.dependent.1.relationship")
            .map(String::as_str),
        Some("Daughter")
    );
    assert_eq!(
        f540_read.get("ca.f540.l10.count").map(String::as_str),
        Some("2")
    );
    assert!(!f540_vals.contains_key("id.dependent.2.name.first"));

    // FTB 3514 widget bindings and read_values round trip
    let f3514_filled = fill(
        lopdf::Document::load(root.join(&f3514_map.pdf)).unwrap(),
        &f3514_map,
        &f3514_vals,
    )
    .unwrap();
    let f3514_read = read_values(f3514_filled.document(), &f3514_map).unwrap();
    assert_eq!(
        f3514_read.get("ca.f3514.l5.0").map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l6.0").map(String::as_str),
        Some("Student")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l7.0").map(String::as_str),
        Some("000000001")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        f3514_read.get("ca.f3514.l8.0").map(String::as_str),
        Some("03/01/2004")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l9a.0.yes").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l9a.0.no").map(String::as_str),
        Some("false")
    );
    assert!(!f3514_vals.contains_key("ca.f3514.l9b.0.no"));
    assert_eq!(
        f3514_read.get("ca.f3514.l10.0").map(String::as_str),
        Some("Son")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l11.0").map(String::as_str),
        Some("365")
    );

    assert_eq!(
        f3514_read.get("ca.f3514.l5.1").map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l6.1").map(String::as_str),
        Some("Child")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l7.1").map(String::as_str),
        Some("000000002")
    ); /* pii-ok: synthetic test fixture fake ssn */
    assert_eq!(
        f3514_read.get("ca.f3514.l8.1").map(String::as_str),
        Some("02/17/2016")
    );
    assert!(!f3514_vals.contains_key("ca.f3514.l9a.1.yes"));
    assert_eq!(
        f3514_read.get("ca.f3514.l10.1").map(String::as_str),
        Some("Daughter")
    );
    assert_eq!(
        f3514_read.get("ca.f3514.l11.1").map(String::as_str),
        Some("365")
    );
    assert!(!f3514_vals.contains_key("ca.f3514.l5.2"));
}

#[test]
fn household_removal_preserves_identity_days_and_explicit_qualifying_person() {
    let mut s = loaded();
    assert_eq!(s.group_counts().get("us.person"), Some(&2)); // pre-group fixtures remain editable
    assert_eq!(
        question(&s, "ca.ftb3532.person.0.days").kind,
        t4a_model::QuestionKind::Count
    );
    assert!(
        !page(&s, "california")
            .questions
            .iter()
            .any(|q| q.fact.contains("person.*"))
    );
    set(&mut s, "id.dependent.1.name.last", Some(json!("Survivor")));
    set(&mut s, "ca.ftb3532.person.1.days", Some(json!(300)));
    set(&mut s, "ca.ftb3532.qualifying_person", Some(json!(1)));
    let remove = |s: &mut Session, index| {
        s.remove_group_instance(RemoveGroupInstanceRequest {
            group: "us.person".into(),
            index,
        })
    };
    assert!(
        remove(&mut s, 1)
            .unwrap_err()
            .to_string()
            .contains("ca.ftb3532.qualifying_person")
    );
    remove(&mut s, 0).unwrap();
    assert_eq!(
        question(&s, "id.dependent.0.name.last").value,
        Some(json!("Survivor"))
    );
    assert_eq!(
        question(&s, "ca.ftb3532.person.0.days").value,
        Some(json!(300))
    );
    assert_eq!(
        s.graph().get_value("ca.ftb3532.qualifying_person"),
        &Value::Integer(0)
    );
    assert_eq!(s.graph().get_value("ca.f3532.l5"), &Value::Integer(300));
    assert!(remove(&mut s, 0).is_err());
    set(&mut s, "ca.ftb3532.qualifying_person", None);
    remove(&mut s, 0).unwrap();
    assert!(
        !s.save_file()
            .facts
            .keys()
            .any(|id| id.starts_with("us.person.")
                || id.starts_with("id.dependent.")
                || id.starts_with("ca.ftb3532.person."))
    );
    for _ in 0..4 {
        add(&mut s);
    }
    assert!(
        s.add_group_instance(AddGroupInstanceRequest {
            group: "us.person".into()
        })
        .is_err()
    );
}

#[test]
fn p07_released_dependency_claim_stays_unsupported_and_preserves_destination() {
    let mut s = loaded();
    set(
        &mut s,
        "us.person.0.custodial_parent_released_claim",
        Some(json!(true)),
    );
    let path = std::env::temp_dir().join(format!("t4a_p07_refused_{}.pdf", std::process::id()));
    std::fs::write(&path, b"existing destination").unwrap();
    let error = s
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap_err();
    assert!(error.to_string().contains("us.person.0.relationship"));
    assert_eq!(std::fs::read(&path).unwrap(), b"existing destination");
    std::fs::remove_file(path).unwrap();
    set(
        &mut s,
        "us.person.0.custodial_parent_released_claim",
        Some(json!(false)),
    );
    assert_oracle(&s);
}

#[test]
fn adult_student_answer_changes_eic_without_losing_the_qualifying_relative() {
    // Pub 501 pp.12,19-22; i1040gi p.52 one-child row 24,550 to under 24,600;
    // FTB 3514 p.28 one-child row 24,551 through 24,600. See the P07 derivation.
    let mut s = loaded();
    set(
        &mut s,
        "us.person.0.is_full_time_student",
        Some(json!(false)),
    );
    assert_eq!(
        s.graph().get_value("us.dependents.count"),
        &Value::Integer(2)
    );
    assert_eq!(
        s.graph().get_value("us.dependents.odc_count"),
        &Value::Integer(1)
    );
    assert_eq!(
        s.graph().get_value("us.eic.qualifying_children"),
        &Value::Integer(1)
    );
    assert_eq!(
        s.graph().get_value("us.f1040.l27a"),
        &Value::Money(Money::from_dollars(4132))
    );
    assert_eq!(
        s.graph().get_value("us.f1040.l34"),
        &Value::Money(Money::from_dollars(6132))
    );
    // California's aggregate confirmation is intentionally independent; review it too.
    set(
        &mut s,
        "ca.ftb3514.qualifying_children_count",
        Some(json!(1)),
    );
    assert_eq!(
        s.graph().get_value("ca.f540.l75"),
        &Value::Money(Money::from_dollars(250))
    );
    assert_eq!(
        s.graph().get_value("ca.f540.l115"),
        &Value::Money(Money::from_dollars(370))
    );
}

#[test]
fn household_export_refuses_invalid_identities_and_excess_counts() {
    let mut s = loaded();
    let export_err = |s: &Session| {
        let path = std::env::temp_dir().join(format!("t4a_p07_refusal_{}.pdf", std::process::id()));
        let res = s.export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        });
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        res.unwrap_err().to_string()
    };

    // 0. Entirely missing dependent identities are refused before any id.dependent.* is entered
    assert!(export_err(&s).contains(
        "Required dependent information missing: id.dependent.0.name.first (Form 1040 p.1)"
    ));

    for (id, value) in [
        ("id.dependent.0.name.first", "Synthetic"),
        ("id.dependent.0.name.last", "Student"),
        ("id.dependent.0.ssn", "000-00-0001"), /* pii-ok: synthetic test fixture fake ssn */
        ("id.dependent.1.name.first", "Synthetic"),
        ("id.dependent.1.name.last", "Child"),
        ("id.dependent.1.ssn", "000-00-0002"), /* pii-ok: synthetic test fixture fake ssn */
    ] {
        set(&mut s, id, Some(json!(value)));
    }

    // 1. Invalid SSN format
    set(&mut s, "id.dependent.0.ssn", Some(json!("000-00-BAD"))); /* pii-ok: synthetic test fixture invalid ssn */
    assert!(
        export_err(&s)
            .contains("Required dependent information invalid: id.dependent.0.ssn (Form 1040 p.1)")
    );
    set(&mut s, "id.dependent.0.ssn", Some(json!("000-00-0001"))); /* pii-ok: synthetic test fixture fake ssn */

    // 2. Missing dependent name
    set(&mut s, "id.dependent.0.name.first", Some(json!("")));
    assert!(export_err(&s).contains(
        "Required dependent information missing: id.dependent.0.name.first (Form 1040 p.1)"
    ));
    set(
        &mut s,
        "id.dependent.0.name.first",
        Some(json!("Synthetic")),
    );

    // 3. Form 1040 dependents > 4 refusal (Form 1040 p.1)
    s.graph_mut()
        .set_value("us.dependents.count", Value::Integer(5));
    assert!(export_err(&s).contains("More than four dependents require an attached statement"));
    s.graph_mut()
        .set_value("us.dependents.count", Value::Integer(2));

    // 4. Schedule EIC children > 3 refusal (Schedule EIC p.1)
    s.graph_mut()
        .set_value("us.eic.qualifying_children", Value::Integer(4));
    assert!(export_err(&s).contains(
        "More than three qualifying children on Schedule EIC require an attached statement"
    ));
    s.graph_mut()
        .set_value("us.eic.qualifying_children", Value::Integer(2));

    // 5. Form 540 dependents > 3 refusal (FTB 540 Booklet p.12)
    s.graph_mut()
        .set_value("ca.f540.l10.count", Value::Integer(4));
    assert!(
        export_err(&s)
            .contains("More than three dependents on Form 540 require an attached statement")
    );
    s.graph_mut()
        .set_value("ca.f540.l10.count", Value::Integer(2));

    // 6. FTB 3514 children > 3 refusal (FTB 3514 Booklet p.4)
    s.graph_mut()
        .set_value("ca.ftb3514.qualifying_children_count", Value::Integer(4));
    assert!(
        export_err(&s).contains(
            "More than three qualifying children on FTB 3514 require an attached statement"
        )
    );
    s.graph_mut()
        .set_value("ca.ftb3514.qualifying_children_count", Value::Integer(2));
}

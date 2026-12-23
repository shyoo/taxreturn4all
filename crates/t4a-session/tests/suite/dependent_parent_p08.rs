//! P08's independent oracle is research/P08-DEPENDENT-PARENT-2025.md, not engine output.
use serde_json::json;
use t4a_graph::{Severity, Value};
use t4a_model::{Question, Scenario};
use t4a_money::Money;
use t4a_pdf::{FieldMap, fill, read_values};
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, ExportPdfRequest, GetInterviewRequest,
    NewReturnRequest, OpenReturnRequest, SaveReturnRequest, Session, SetFactRequest,
};

fn scenario() -> Scenario {
    Scenario::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/parity/2025/parity-2025-p08-hoh-dependent-parent.toml"),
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

fn loaded_with_identity() -> Session {
    let mut s = Session::new();
    s.load_scenario(&scenario()).unwrap();
    for (id, value) in [
        ("id.dependent.0.name.first", "Synthetic"),
        ("id.dependent.0.name.last", "Parent"),
        ("id.dependent.0.ssn", "000-00-0008"), /* pii-ok: synthetic test fixture fake ssn */
    ] {
        set(&mut s, id, Some(json!(value)));
    }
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
            .all(|d| !matches!(d.severity, Severity::Error | Severity::Unsupported)),
        "unexpected diagnostics: {:?}",
        s.get_diagnostics().unwrap()
    );
}

#[test]
fn p08_can_be_entered_with_concrete_interview_questions_and_reopened_encrypted() {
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
    set(&mut s, "us.filing_status", Some(json!("hoh")));
    for (id, v) in scenario().to_graph_facts() {
        if id.starts_with("us.w2.") || id.starts_with("us.1099-int.") {
            continue;
        }
        let q = question(&s, &id);
        let value = match v {
            Value::Bool(b) => json!(b),
            Value::Integer(n) => json!(n),
            Value::Money(m) => json!(m.to_string()),
            Value::Date(d) => json!({"date": d.to_string()}),
            Value::Enum(t) | Value::Text(t) => json!(t),
            _ => panic!("unexpected input {id}"),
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
        ("id.dependent.0.name.last", "Parent"),
        ("id.dependent.0.ssn", "000-00-0008"), /* pii-ok: synthetic test fixture fake ssn */
    ] {
        question(&s, id);
        set(&mut s, id, Some(json!(value)));
    }
    assert_oracle(&s);
    assert_eq!(
        s.graph().get_value("us.hoh.qualifying_people"),
        &Value::Text("0:qr".into())
    );
    assert_eq!(s.graph().get_value("ca.f3532.person"), &Value::Integer(0));
    assert_eq!(
        s.graph().get_value("ca.f3532.l3.dob"),
        &Value::Text("09/20/1955".into())
    );

    let path = std::env::temp_dir().join(format!("t4a_p08_{}.t4a", std::process::id()));
    s.save_return(SaveReturnRequest {
        path: path.to_str().unwrap().into(),
        passphrase: Some("synthetic-p08-passphrase".into()),
    })
    .unwrap();
    let raw = std::fs::read(&path).unwrap();
    assert_eq!(&raw[..10], t4a_session::MAGIC_HEADER_V2);
    assert!(!raw.windows(b"Parent".len()).any(|w| w == b"Parent"));

    let mut fresh = Session::new();
    fresh
        .open_return(OpenReturnRequest {
            path: path.to_str().unwrap().into(),
            passphrase: Some("synthetic-p08-passphrase".into()),
        })
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert_oracle(&fresh);
    assert_eq!(fresh.group_counts().get("us.person"), Some(&1));
    assert_eq!(
        question(&fresh, "id.dependent.0.name.last").value,
        Some(json!("Parent"))
    );

    let pdf_path = std::env::temp_dir().join(format!("t4a_p08_{}.pdf", std::process::id()));
    let result = fresh
        .export_pdf(ExportPdfRequest {
            path: pdf_path.to_str().unwrap().into(),
        })
        .unwrap();
    assert_eq!(result.forms, ["f1040", "sch8812", "f540", "f3532"]);
    let pdf = lopdf::Document::load(&pdf_path).unwrap();
    std::fs::remove_file(&pdf_path).unwrap();
    let printed = t4a_extract::extract_document(&pdf).unwrap();
    for (id, expected) in scenario().expected {
        if let Some(actual) = printed.values.get(&id) {
            assert_eq!(actual, &expected, "printed {id}");
        }
    }
    for (id, expected) in [
        ("us.f1040.l0.dependent.0.lived", "true"),
        ("us.f1040.l0.dependent.0.odc", "true"),
        ("us.f1040.l19", "500"),
        ("us.f1040.l24", "3075"),
        ("us.f1040.l34", "725"),
        ("us.sch8812.l7", "500"),
        ("us.sch8812.l14", "500"),
        ("ca.f540.l10", "475"),
        ("ca.f540.l33", "46"),
        ("ca.f540.l115", "1054"),
        ("ca.f3532.l1b", "true"),
        ("ca.f3532.l2d", "true"),
        ("ca.f3532.l3a.no", "true"),
        ("ca.f3532.l3b.no", "true"),
        ("ca.f3532.l4", "1800"),
        ("ca.f3532.l5", "365"),
    ] {
        assert_eq!(
            printed.values.get(id).map(String::as_str),
            Some(expected),
            "{id}"
        );
    }

    // Widget-level round trip across f1040, sch8812, f540, and f3532
    let root = t4a_session::export::find_repo_root();
    let f1040_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f1040.fields.toml")).unwrap(),
    )
    .unwrap();
    let sch8812_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/sch8812.fields.toml")).unwrap(),
    )
    .unwrap();
    let f540_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f540.fields.toml")).unwrap(),
    )
    .unwrap();
    let f3532_map = FieldMap::parse(
        &std::fs::read_to_string(root.join("forms/2025/f3532.fields.toml")).unwrap(),
    )
    .unwrap();

    let f1040_vals = t4a_session::export::extract_form_values(&fresh, &f1040_map);
    let sch8812_vals = t4a_session::export::extract_form_values(&fresh, &sch8812_map);
    let f540_vals = t4a_session::export::extract_form_values(&fresh, &f540_map);
    let f3532_vals = t4a_session::export::extract_form_values(&fresh, &f3532_map);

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
        Some("Parent")
    );
    assert_eq!(
        f1040_read
            .get("id.dependent.0.relationship")
            .map(String::as_str),
        Some("Parent")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.0.lived")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.0.odc")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f1040_read
            .get("us.f1040.l0.dependent.0.ctc")
            .map(String::as_str),
        Some("false")
    );

    let sch8812_filled = fill(
        lopdf::Document::load(root.join(&sch8812_map.pdf)).unwrap(),
        &sch8812_map,
        &sch8812_vals,
    )
    .unwrap();
    let sch8812_read = read_values(sch8812_filled.document(), &sch8812_map).unwrap();
    assert_eq!(
        sch8812_read.get("us.sch8812.l6").map(String::as_str),
        Some("1")
    );
    assert_eq!(
        sch8812_read.get("us.sch8812.l7").map(String::as_str),
        Some("500")
    );
    assert_eq!(
        sch8812_read.get("us.sch8812.l14").map(String::as_str),
        Some("500")
    );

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
        Some("Parent")
    );
    assert_eq!(
        f540_read
            .get("id.dependent.0.relationship")
            .map(String::as_str),
        Some("Parent")
    );
    assert_eq!(
        f540_read.get("ca.f540.l10.count").map(String::as_str),
        Some("1")
    );

    let f3532_filled = fill(
        lopdf::Document::load(root.join(&f3532_map.pdf)).unwrap(),
        &f3532_map,
        &f3532_vals,
    )
    .unwrap();
    let f3532_read = read_values(f3532_filled.document(), &f3532_map).unwrap();
    assert_eq!(
        f3532_read.get("ca.f3532.l1b").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f3532_read.get("ca.f3532.l2d").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f3532_read
            .get("id.f3532.person.name.first")
            .map(String::as_str),
        Some("Synthetic")
    );
    assert_eq!(
        f3532_read
            .get("id.f3532.person.name.last")
            .map(String::as_str),
        Some("Parent")
    );
    assert_eq!(
        f3532_read.get("id.f3532.person.ssn").map(String::as_str),
        Some("000000008") /* pii-ok: synthetic test fixture fake ssn */
    );
    assert_eq!(
        f3532_read.get("ca.f3532.l3.dob").map(String::as_str),
        Some("09/20/1955")
    );
    assert_eq!(
        f3532_read.get("ca.f3532.l3a.no").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f3532_read.get("ca.f3532.l3b.no").map(String::as_str),
        Some("true")
    );
    assert_eq!(
        f3532_read.get("ca.f3532.l4").map(String::as_str),
        Some("1800")
    );
    assert_eq!(
        f3532_read.get("ca.f3532.l5").map(String::as_str),
        Some("365")
    );
}

#[test]
fn p08_separate_home_dependent_parent_qualifies_federal_hoh_and_hits_explicit_ca_ftb3532_boundary()
{
    // IRS Form 1040 Instructions (2025) p.14 Test 1 and Pub 501 (2025) p.9 ("Special rule for
    // parent"): an unmarried taxpayer who pays over half the cost of keeping up a home that was
    // the main home for all of 2025 of a dependent parent qualifies for Federal HOH even if the
    // parent did not live with the taxpayer and without requiring paid_over_half_home_costs on
    // the taxpayer's own home. On California FTB 3532 Line 5 (< 183 days), hoh.rs emits an
    // explicit Unsupported diagnostic citing FTB Pub 1540 (2025) p.6.
    let mut s = loaded_with_identity();
    set(
        &mut s,
        "us.taxpayer.paid_over_half_home_costs",
        Some(json!(false)),
    );
    set(
        &mut s,
        "us.person.0.months_lived_with_taxpayer",
        Some(json!(0)),
    );
    set(
        &mut s,
        "us.person.0.taxpayer_paid_over_half_parent_home",
        Some(json!(true)),
    );
    set(&mut s, "ca.ftb3532.person.0.days", Some(json!(0)));

    assert_eq!(
        s.graph().get_value("us.status.qualifies_hoh"),
        &Value::Bool(true)
    );
    assert_eq!(s.graph().get_value("us.status.valid"), &Value::Bool(true));
    assert_eq!(
        s.graph().get_value("us.f1040.l0.dependent.0.lived"),
        &Value::Bool(false)
    );
    assert_eq!(
        s.graph().get_value("us.f1040.l0.dependent.0.odc"),
        &Value::Bool(true)
    );
    assert_eq!(
        s.graph().get_value("us.f1040.l19"),
        &Value::Money(Money::from_dollars(500))
    );
    assert_eq!(
        s.graph().get_value("us.f1040.l34"),
        &Value::Money(Money::from_dollars(725))
    );

    let diags = s.get_diagnostics().unwrap();
    assert!(
        diags.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids == ["ca.ftb3532.person.0.days"]
                && d.citation
                    .as_deref()
                    .is_some_and(|c| c.contains("FTB Pub 1540 (2025) p.6"))
        }),
        "expected CA FTB 3532 separate-home Unsupported diagnostic, got {diags:?}"
    );

    let refused_path =
        std::env::temp_dir().join(format!("t4a_p08_sep_ca_{}.pdf", std::process::id()));
    std::fs::write(&refused_path, b"keep-existing").unwrap();
    let err = s
        .export_pdf(ExportPdfRequest {
            path: refused_path.to_str().unwrap().into(),
        })
        .unwrap_err()
        .to_string();
    assert!(err.contains("Filing export refused"), "{err}");
    assert!(err.contains("ca.ftb3532.person.0.days"), "{err}");
    assert_eq!(std::fs::read(&refused_path).unwrap(), b"keep-existing");
    std::fs::remove_file(&refused_path).unwrap();

    // Federal-only return with the same separate-home dependent parent exports cleanly.
    let mut fed_sc = scenario();
    fed_sc.meta.jurisdictions = vec!["us".into()];
    fed_sc.facts.retain(|k, _| !k.starts_with("ca."));
    fed_sc
        .facts
        .insert("us.taxpayer.paid_over_half_home_costs".into(), false.into());
    fed_sc
        .facts
        .insert("us.person.0.months_lived_with_taxpayer".into(), 0.into());
    fed_sc.facts.insert(
        "us.person.0.taxpayer_paid_over_half_parent_home".into(),
        true.into(),
    );
    let mut fed = Session::new();
    fed.load_scenario(&fed_sc).unwrap();
    for (id, value) in [
        ("id.dependent.0.name.first", "Synthetic"),
        ("id.dependent.0.name.last", "Parent"),
        ("id.dependent.0.ssn", "000-00-0008"), /* pii-ok: synthetic test fixture fake ssn */
    ] {
        set(&mut fed, id, Some(json!(value)));
    }
    assert!(
        fed.get_diagnostics()
            .unwrap()
            .iter()
            .all(|d| !matches!(d.severity, Severity::Error | Severity::Unsupported)),
        "unexpected federal diagnostics: {:?}",
        fed.get_diagnostics().unwrap()
    );
    let fed_pdf = std::env::temp_dir().join(format!("t4a_p08_sep_fed_{}.pdf", std::process::id()));
    let resp = fed
        .export_pdf(ExportPdfRequest {
            path: fed_pdf.to_str().unwrap().into(),
        })
        .unwrap();
    assert_eq!(resp.forms, ["f1040", "sch8812"]);
    let printed = t4a_extract::extract_file(&fed_pdf).unwrap();
    std::fs::remove_file(&fed_pdf).unwrap();
    assert_eq!(
        printed
            .values
            .get("us.f1040.l0.dependent.0.lived")
            .map(String::as_str),
        None
    );
    assert_eq!(
        printed
            .values
            .get("us.f1040.l0.dependent.0.odc")
            .map(String::as_str),
        Some("true")
    );
    assert_eq!(
        printed.values.get("us.f1040.l19").map(String::as_str),
        Some("500")
    );
    assert_eq!(
        printed.values.get("us.f1040.l34").map(String::as_str),
        Some("725")
    );
}

#[test]
fn p08_qualifying_relative_and_hoh_boundaries() {
    // 1. Multiple Support Agreement (Form 2120) is an explicit Unsupported boundary.
    let mut msa = loaded_with_identity();
    set(
        &mut msa,
        "us.person.0.multiple_support_agreement",
        Some(json!(true)),
    );
    let diags = msa.get_diagnostics().unwrap();
    assert!(
        diags.iter().any(|d| {
            d.severity == Severity::Unsupported
                && d.ids == ["us.person.0.relationship"]
                && d.citation
                    .as_deref()
                    .is_some_and(|c| c.contains("Pub 501 (2025) pp.5-23"))
        }),
        "expected MSA Unsupported diagnostic, got {diags:?}"
    );
    let msa_pdf = std::env::temp_dir().join(format!("t4a_p08_msa_{}.pdf", std::process::id()));
    assert!(
        msa.export_pdf(ExportPdfRequest {
            path: msa_pdf.to_str().unwrap().into(),
        })
        .is_err()
    );
    assert!(!msa_pdf.exists());

    // 2. Gross income >= $5,200 disqualifies the parent from QR dependency and HOH in Fed & CA.
    let mut over_income = loaded_with_identity();
    set(
        &mut over_income,
        "us.person.0.gross_income",
        Some(json!("5200.00")),
    );
    assert_eq!(
        over_income.graph().get_value("us.dependents.count"),
        &Value::Integer(0)
    );
    assert_eq!(
        over_income.graph().get_value("us.dependents.odc_count"),
        &Value::Integer(0)
    );
    assert_eq!(
        over_income.graph().get_value("us.f1040.l19"),
        &Value::Money(Money::ZERO)
    );
    assert_eq!(
        over_income.graph().get_value("us.status.qualifies_hoh"),
        &Value::Bool(false)
    );
    assert_eq!(
        over_income.graph().get_value("us.status.valid"),
        &Value::Bool(false)
    );
    assert_eq!(
        over_income.graph().get_value("ca.f3532.person"),
        &Value::Absent
    );
    set(
        &mut over_income,
        "ca.ftb3532.qualifying_person",
        Some(json!(0)),
    );
    let diags = over_income.get_diagnostics().unwrap();
    assert!(
        diags.iter().any(|d| {
            d.severity == Severity::Error
                && d.ids == ["us.person.0.gross_income"]
                && d.message.contains("$5200")
        }),
        "expected CA FTB 3532 $5200 gross income error, got {diags:?}"
    );

    // 3. Unrelated 12-month household member & non-cohabiting grandparent:
    //    - fail HOH under "hoh"
    //    - qualify as ODC + CA Line 10 dependent under "single" and export ["f1040", "sch8812", "f540"].
    for (case_name, relationship, months, legal) in [
        (
            "unrelated_household_member",
            "other_member_of_household",
            12,
            true,
        ),
        ("non_cohabiting_grandparent", "grandparent", 0, false),
    ] {
        let mut s = loaded_with_identity();
        set(
            &mut s,
            "us.person.0.relationship",
            Some(json!(relationship)),
        );
        set(
            &mut s,
            "us.person.0.months_lived_with_taxpayer",
            Some(json!(months)),
        );
        set(
            &mut s,
            "us.person.0.household_relationship_is_legal",
            Some(json!(legal)),
        );
        assert_eq!(
            s.graph().get_value("us.status.qualifies_hoh"),
            &Value::Bool(false),
            "{case_name}"
        );
        assert_eq!(
            s.graph().get_value("us.status.valid"),
            &Value::Bool(false),
            "{case_name}"
        );
        assert_eq!(
            s.graph().get_value("ca.f3532.person"),
            &Value::Absent,
            "{case_name}"
        );
        assert!(
            s.get_diagnostics().unwrap().iter().any(|d| {
                d.severity == Severity::Error && d.ids == ["ca.ftb3532.qualifying_person"]
            }),
            "{case_name}"
        );

        // Switch to Single filing status and clear HOH-only FTB 3532 inputs
        set(&mut s, "us.filing_status", Some(json!("single")));
        set(&mut s, "ca.ftb3532.marital_status", None);
        set(&mut s, "ca.ftb3532.person.0.days", None);

        assert_eq!(
            s.graph().get_value("us.status.valid"),
            &Value::Bool(true),
            "{case_name}"
        );
        assert_eq!(
            s.graph().get_value("us.dependents.count"),
            &Value::Integer(1),
            "{case_name}"
        );
        assert_eq!(
            s.graph().get_value("us.dependents.odc_count"),
            &Value::Integer(1),
            "{case_name}"
        );
        assert_eq!(
            s.graph().get_value("us.f1040.l19"),
            &Value::Money(Money::from_dollars(500)),
            "{case_name}"
        );
        assert_eq!(
            s.graph().get_value("ca.f540.l10"),
            &Value::Money(Money::from_dollars(475)),
            "{case_name}"
        );
        assert!(
            s.get_diagnostics()
                .unwrap()
                .iter()
                .all(|d| !matches!(d.severity, Severity::Error | Severity::Unsupported)),
            "{case_name} diagnostics: {:?}",
            s.get_diagnostics().unwrap()
        );
        let pdf_path =
            std::env::temp_dir().join(format!("t4a_p08_{case_name}_{}.pdf", std::process::id()));
        let resp = s
            .export_pdf(ExportPdfRequest {
                path: pdf_path.to_str().unwrap().into(),
            })
            .unwrap();
        assert_eq!(
            resp.forms,
            ["f1040", "sch8812", "f1040v", "f540"],
            "{case_name}"
        );
        std::fs::remove_file(&pdf_path).unwrap();
    }
}

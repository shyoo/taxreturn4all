//! "Add another" students, Schedule C businesses and vehicles (docs/ENGINE_API.md).
use std::collections::BTreeMap;
use t4a_graph::Value;
use t4a_model::{RepeatError, RepeatGroup};
use t4a_money::Money;
use t4a_session::{
    AddDocumentRequest, AddGroupInstanceRequest, GetInterviewRequest, NewReturnRequest,
    OpenReturnRequest, RemoveDocumentRequest, RemoveGroupInstanceRequest, SaveReturnRequest,
    Session, SessionError, SetFactRequest,
};

fn session() -> Session {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec![],
    })
    .unwrap();
    s
}

fn set(s: &mut Session, id: &str, value: serde_json::Value) -> Result<(), SessionError> {
    s.set_fact(SetFactRequest {
        id: id.into(),
        value: Some(value),
    })
    .map(|_| ())
}

fn add(s: &mut Session, group: &str) -> Result<usize, SessionError> {
    s.add_group_instance(AddGroupInstanceRequest {
        group: group.into(),
    })
    .map(|c| c.index)
}

fn remove(s: &mut Session, group: &str, index: usize) -> Result<(), SessionError> {
    s.remove_group_instance(RemoveGroupInstanceRequest {
        group: group.into(),
        index,
    })
    .map(|_| ())
}

fn nec(s: &mut Session, amount: &str) {
    s.add_document(AddDocumentRequest {
        kind: "1099-nec".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([("1".into(), amount.into())]),
    })
    .unwrap();
}

fn money(s: &Session, id: &str) -> Money {
    s.graph().get_value(id).as_money().unwrap_or(Money::ZERO)
}

fn d(n: i64) -> Money {
    Money::from_dollars(n)
}

fn group<'a>(groups: &'a [RepeatGroup], path: &str) -> &'a RepeatGroup {
    groups.iter().find(|g| g.group == path).unwrap()
}

fn page(s: &Session) -> t4a_model::InterviewPage {
    s.get_interview(GetInterviewRequest {
        section: Some("federal".into()),
    })
    .unwrap()
}

#[test]
fn document_business_selectors_are_concrete_and_follow_document_removal() {
    let mut s = session();
    assert!(!page(&s).questions.iter().any(|q| q.fact.ends_with(".schc")));
    for kind in ["1099-nec", "1099-k"] {
        for _ in 0..2 {
            s.add_document(AddDocumentRequest {
                kind: kind.into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([(
                    if kind == "1099-k" { "1a" } else { "1" }.into(),
                    "1000".into(),
                )]),
            })
            .unwrap();
        }
    }
    let selectors: Vec<_> = page(&s)
        .questions
        .into_iter()
        .filter(|q| q.fact.ends_with(".schc"))
        .collect();
    assert_eq!(selectors.len(), 4);
    assert!(
        selectors
            .iter()
            .all(|q| !q.fact.contains('*') && q.kind == t4a_model::QuestionKind::Count)
    );
    add(&mut s, "us.schc").unwrap();
    add(&mut s, "us.schc").unwrap();
    set(&mut s, "us.1099-nec.1.schc", serde_json::json!(1)).unwrap();
    let doc = s
        .get_documents()
        .into_iter()
        .find(|doc| doc.kind == "1099-nec")
        .unwrap();
    s.remove_document(RemoveDocumentRequest { doc_id: doc.id })
        .unwrap();
    let interview = page(&s);
    let selector = interview
        .questions
        .iter()
        .find(|q| q.fact == "us.1099-nec.0.schc")
        .unwrap();
    assert_eq!(selector.value, Some(serde_json::json!(1)));
    assert!(
        !interview
            .questions
            .iter()
            .any(|q| q.fact == "us.1099-nec.1.schc")
    );
}

fn is_instance_fact(id: &str) -> bool {
    ["us.edu.student.", "id.edu.student.", "us.f7206."]
        .iter()
        .any(|p| id.starts_with(p))
        || id
            .strip_prefix("us.schc.")
            .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

#[test]
fn numbered_questions_are_hidden_until_an_instance_is_added() {
    let mut s = session();
    let p = page(&s);
    assert!(!p.questions.iter().any(|q| is_instance_fact(&q.fact)));
    for path in ["us.edu.student", "us.schc"] {
        let g = group(&p.groups, path);
        assert_eq!((g.count, g.max, g.can_add), (0, 5, true));
        assert!(g.instances.is_empty());
    }
    // Inactive answers can be neither entered nor counted toward progress.
    let err = set(&mut s, "us.schc.0.gross_receipts", "1000".into()).unwrap_err();
    assert!(matches!(
        err,
        SessionError::RepeatGroup(RepeatError::NotAdded { .. })
    ));
    let err = set(&mut s, "id.edu.student.0.name", "Example Learner".into()).unwrap_err();
    assert!(err.to_string().contains("us.edu.student.0"), "{err}");
    s.set_fact(SetFactRequest {
        id: "us.schc.0.gross_receipts".into(),
        value: None,
    })
    .unwrap();
    let before = page(&s).progress.total;

    assert_eq!(add(&mut s, "us.schc").unwrap(), 0);
    let p = page(&s);
    assert!(p.progress.total > before);
    let business = &group(&p.groups, "us.schc").instances[0];
    assert_eq!(
        (business.id.as_str(), business.title.as_str()),
        ("us.schc.0", "Business 1")
    );
    assert!(
        business
            .questions
            .iter()
            .any(|q| q.fact == "us.schc.0.gross_receipts")
    );
    assert!(
        business
            .questions
            .iter()
            .all(|q| !q.fact.contains(".vehicle."))
    );
    assert!(
        !business
            .questions
            .iter()
            .any(|q| q.fact.starts_with("us.schc.1."))
    );
    let vehicles = &business.groups[0];
    assert_eq!(
        (
            vehicles.group.as_str(),
            vehicles.kind.as_str(),
            vehicles.count,
            vehicles.max
        ),
        ("us.schc.0.vehicle", "us.schc.vehicle", 0, 1)
    );
    // Questions only reach the page through their instance.
    assert!(!p.questions.iter().any(|q| is_instance_fact(&q.fact)));
    set(&mut s, "us.schc.0.gross_receipts", "1000".into()).unwrap();
    assert!(set(&mut s, "us.schc.0.vehicle.0.miles_business", 100.into()).is_err());
}

#[test]
fn limits_parents_and_unknown_groups_are_enforced() {
    let mut s = session();
    for i in 0..5 {
        assert_eq!(add(&mut s, "us.schc").unwrap(), i);
    }
    let err = add(&mut s, "us.schc").unwrap_err();
    assert!(matches!(
        err,
        SessionError::RepeatGroup(RepeatError::Limit { max: 5, .. })
    ));
    assert!(!group(&page(&s).groups, "us.schc").can_add);
    assert_eq!(add(&mut s, "us.schc.4.vehicle").unwrap(), 0);
    assert!(matches!(
        add(&mut s, "us.schc.4.vehicle").unwrap_err(),
        SessionError::RepeatGroup(RepeatError::Limit { max: 1, .. })
    ));
    for bad in [
        "us.schc.5.vehicle",
        "us.schc.01.vehicle",
        "us.foo",
        "us.schc.0",
    ] {
        assert!(matches!(
            add(&mut s, bad).unwrap_err(),
            SessionError::RepeatGroup(RepeatError::UnknownGroup(_))
        ));
    }
    remove(&mut s, "us.schc", 0).unwrap();
    remove(&mut s, "us.schc", 0).unwrap();
    assert!(matches!(
        add(&mut s, "us.schc.3.vehicle").unwrap_err(),
        SessionError::RepeatGroup(RepeatError::ParentInactive { .. })
    ));
    assert!(matches!(
        remove(&mut s, "us.schc", 3).unwrap_err(),
        SessionError::RepeatGroup(RepeatError::NoInstance { index: 3, .. })
    ));
    // The vehicle on former business 5 moved to business 3 with it.
    assert_eq!(s.group_counts().get("us.schc.2.vehicle"), Some(&1));
    for i in 0..5 {
        assert_eq!(add(&mut s, "us.edu.student").unwrap(), i);
    }
    assert!(add(&mut s, "us.edu.student").is_err());
    // The limits are the engine's: index 5 is read by no rule and asked by no question.
    let registry = s.interview_registry();
    for id in ["us.schc.5.gross_receipts", "us.edu.student.5.qee_paid_2025"] {
        assert!(!registry.is_known_fact(s.graph(), id), "{id}");
    }
    assert!(!registry.is_known_fact(s.graph(), "us.schc.0.vehicle.1.miles_business"));
}

#[test]
fn removing_a_middle_business_moves_later_businesses_vehicles_and_documents() {
    let mut s = session();
    for _ in 0..3 {
        add(&mut s, "us.schc").unwrap();
    }
    for (i, receipts) in [(0, "1000"), (1, "2000"), (2, "3000")] {
        set(
            &mut s,
            &format!("us.schc.{i}.gross_receipts"),
            receipts.into(),
        )
        .unwrap();
        set(
            &mut s,
            &format!("us.schc.{i}.accounting_method"),
            "cash".into(),
        )
        .unwrap();
    }
    add(&mut s, "us.schc.1.vehicle").unwrap();
    set(&mut s, "us.schc.1.vehicle.0.miles_business", 100.into()).unwrap();
    add(&mut s, "us.schc.2.vehicle").unwrap();
    set(&mut s, "us.schc.2.vehicle.0.miles_business", 200.into()).unwrap();
    set(&mut s, "us.f7206.1.health_premiums", "700".into()).unwrap();
    set(&mut s, "us.f7206.2.health_premiums", "900".into()).unwrap();
    nec(&mut s, "500");
    set(&mut s, "us.1099-nec.0.schc", 2.into()).unwrap();
    assert_eq!(money(&s, "us.schc.2.l1"), d(3500));
    let total = money(&s, "us.schc.l31");

    let current = page(&s);
    let blocked = &group(&current.groups, "us.schc").instances[2];
    assert!(!blocked.removable);
    assert_eq!(blocked.blocked_by, ["us.1099-nec.0.box1"]);
    let err = remove(&mut s, "us.schc", 2).unwrap_err();
    assert!(err.to_string().contains("us.1099-nec.0.box1"), "{err}");

    remove(&mut s, "us.schc", 1).unwrap();
    let facts = &s.save_file().facts;
    assert!(
        !facts
            .keys()
            .any(|id| id.starts_with("us.schc.2.") || id.starts_with("us.f7206.2."))
    );
    assert!(!facts.values().any(|v| *v == Value::Integer(100)));
    assert!(!facts.values().any(|v| *v == Value::Money(d(700))));
    assert_eq!(facts["us.schc.1.gross_receipts"], Value::Money(d(3000)));
    assert_eq!(
        facts["us.schc.1.vehicle.0.miles_business"],
        Value::Integer(200)
    );
    assert_eq!(facts["us.f7206.1.health_premiums"], Value::Money(d(900)));
    assert_eq!(facts["us.1099-nec.0.schc"], Value::Integer(1));
    // Former business 3, its 1099-NEC and its vehicle are now business 2's.
    assert_eq!(money(&s, "us.schc.1.l1"), d(3500));
    assert!(money(&s, "us.schc.1.l9") > Money::ZERO);
    assert_eq!(money(&s, "us.schc.0.l9"), Money::ZERO);
    assert_eq!(money(&s, "us.schc.2.l1"), Money::ZERO);
    assert!(money(&s, "us.schc.l31") < total);
    let counts = s.group_counts();
    assert_eq!(counts.get("us.schc"), Some(&2));
    assert_eq!(counts.get("us.schc.1.vehicle"), Some(&1));
    assert_eq!(counts.get("us.schc.0.vehicle"), None);
    assert_eq!(counts.get("us.schc.2.vehicle"), None);

    // A 1099-NEC with no business chosen is reported on business 1, which therefore
    // cannot be removed until the form is reassigned.
    nec(&mut s, "50");
    let err = remove(&mut s, "us.schc", 0).unwrap_err();
    assert!(err.to_string().contains("us.1099-nec.1.box1"), "{err}");
    set(&mut s, "us.1099-nec.1.schc", 1.into()).unwrap();
    remove(&mut s, "us.schc", 0).unwrap();
    let facts = &s.save_file().facts;
    assert_eq!(facts["us.1099-nec.0.schc"], Value::Integer(0));
    assert_eq!(facts["us.1099-nec.1.schc"], Value::Integer(0));
    assert_eq!(money(&s, "us.schc.0.l1"), d(3550));
    assert_eq!(s.group_counts().get("us.schc.0.vehicle"), Some(&1));
}

#[test]
fn removing_a_vehicle_keeps_its_business() {
    let mut s = session();
    add(&mut s, "us.schc").unwrap();
    set(&mut s, "us.schc.0.gross_receipts", "1000".into()).unwrap();
    add(&mut s, "us.schc.0.vehicle").unwrap();
    set(&mut s, "us.schc.0.vehicle.0.miles_business", 100.into()).unwrap();
    set(&mut s, "us.schc.0.vehicle.0.parking_tolls", "25".into()).unwrap();
    assert!(money(&s, "us.schc.0.l9") > d(25));
    remove(&mut s, "us.schc.0.vehicle", 0).unwrap();
    assert!(
        !s.save_file()
            .facts
            .keys()
            .any(|id| id.contains(".vehicle."))
    );
    assert_eq!(money(&s, "us.schc.0.l9"), Money::ZERO);
    assert_eq!(money(&s, "us.schc.0.l1"), d(1000));
    assert_eq!(s.group_counts().get("us.schc"), Some(&1));
    assert_eq!(s.group_counts().get("us.schc.0.vehicle"), None);
}

fn student_identity(s: &mut Session, i: usize, name: &str) {
    set(s, &format!("id.edu.student.{i}.name"), name.into()).unwrap();
    set(s, &format!("id.edu.student.{i}.ssn"), "0".repeat(9).into()).unwrap();
}

#[test]
fn removing_a_middle_student_keeps_identity_with_its_own_expenses() {
    let scenario = t4a_model::Scenario::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/synthetic/2025/federal-f8863-aotc.toml"),
    )
    .unwrap();
    let mut s = Session::new();
    s.load_scenario(&scenario).unwrap();
    // The fixture's student is implied by its answers; nothing else is listed.
    assert_eq!(s.group_counts().get("us.edu.student"), Some(&1));
    student_identity(&mut s, 0, "Example Learner One");
    for (i, name, qee) in [
        (1, "Example Learner Two", "6000"),
        (2, "Example Learner Three", "3000"),
    ] {
        assert_eq!(add(&mut s, "us.edu.student").unwrap(), i);
        set(
            &mut s,
            &format!("us.edu.student.{i}.qee_paid_2025"),
            qee.into(),
        )
        .unwrap();
        set(
            &mut s,
            &format!("us.edu.student.{i}.credit_choice"),
            "llc".into(),
        )
        .unwrap();
        student_identity(&mut s, i, name);
        set(
            &mut s,
            &format!("id.edu.student.{i}.institution.0.name"),
            format!("{name} School").into(),
        )
        .unwrap();
    }
    assert!(money(&s, "us.f8863.2.aqee") > Money::ZERO);
    remove(&mut s, "us.edu.student", 1).unwrap();
    let facts = &s.save_file().facts;
    assert_eq!(
        facts["id.edu.student.1.name"],
        Value::Text("Example Learner Three".into())
    );
    assert_eq!(
        facts["id.edu.student.1.institution.0.name"],
        Value::Text("Example Learner Three School".into())
    );
    assert_eq!(
        facts["us.edu.student.1.qee_paid_2025"],
        Value::Money(d(3000))
    );
    assert_eq!(
        facts["id.edu.student.0.name"],
        Value::Text("Example Learner One".into())
    );
    assert!(!facts.keys().any(|id| id.contains("edu.student.2.")));
    assert!(!facts.values().any(|v| *v == Value::Money(d(6000))));
    assert_eq!(money(&s, "us.f8863.1.aqee"), d(3000));
    assert_eq!(money(&s, "us.f8863.2.aqee"), Money::ZERO);
    assert_eq!(s.group_counts().get("us.edu.student"), Some(&2));
}

#[test]
fn credit_evidence_and_identity_questions_stay_conditional_per_student() {
    let mut s = session();
    add(&mut s, "us.edu.student").unwrap();
    add(&mut s, "us.edu.student").unwrap();
    let facts = |s: &Session, i: usize| -> Vec<String> {
        group(&page(s).groups, "us.edu.student").instances[i]
            .questions
            .iter()
            .map(|q| q.fact.clone())
            .collect()
    };
    let first = facts(&s, 0);
    assert!(first.contains(&"us.edu.student.0.qee_paid_2025".to_string()));
    for hidden in [
        "us.edu.student.0.eligible_person_confirmed",
        "id.edu.student.0.name",
        "us.edu.student.0.tax_free_assistance_2025",
    ] {
        assert!(!first.contains(&hidden.to_string()), "{hidden}");
    }
    // Filer-level education confirmations are ordinary questions, shown once any student
    // has expenses.
    assert!(
        !page(&s)
            .questions
            .iter()
            .any(|q| q.fact == "us.edu.residency_confirmed")
    );

    set(&mut s, "us.edu.student.1.qee_paid_2025", "4000".into()).unwrap();
    let second = facts(&s, 1);
    for shown in [
        "us.edu.student.1.eligible_person_confirmed",
        "us.edu.student.1.tin_by_due_date_confirmed",
        "us.edu.student.1.form_1098t_requirement_confirmed",
        "id.edu.student.1.name",
        "id.edu.student.1.institution.0.ein",
        "us.edu.student.1.tax_free_assistance_2025",
    ] {
        assert!(second.contains(&shown.to_string()), "{shown}");
    }
    assert!(!facts(&s, 0).contains(&"us.edu.student.0.eligible_person_confirmed".to_string()));
    assert!(
        page(&s)
            .questions
            .iter()
            .any(|q| q.fact == "us.edu.residency_confirmed")
    );
    // Missing evidence is still an Error naming the student's own confirmation.
    let diagnostics = s.get_diagnostics().unwrap();
    assert!(diagnostics.iter().any(|d| {
        d.severity == t4a_graph::Severity::Error
            && d.ids
                .iter()
                .any(|id| id == "us.edu.student.1.eligible_person_confirmed")
    }));

    // Removing the first student moves the second student's gate with it.
    remove(&mut s, "us.edu.student", 0).unwrap();
    assert!(facts(&s, 0).contains(&"us.edu.student.0.eligible_person_confirmed".to_string()));
    let diagnostics = s.get_diagnostics().unwrap();
    assert!(diagnostics.iter().any(|d| {
        d.ids
            .iter()
            .any(|id| id == "us.edu.student.0.eligible_person_confirmed")
    }));
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.ids.iter().any(|id| id.starts_with("us.edu.student.1.")))
    );
}

#[test]
fn removing_a_document_keeps_later_documents_business_assignments() {
    let mut s = session();
    add(&mut s, "us.schc").unwrap();
    add(&mut s, "us.schc").unwrap();
    nec(&mut s, "100");
    nec(&mut s, "200");
    set(&mut s, "us.1099-nec.1.schc", 1.into()).unwrap();
    assert_eq!(money(&s, "us.schc.1.l1"), d(200));
    let first = s.get_documents()[0].id.clone();
    s.remove_document(RemoveDocumentRequest { doc_id: first })
        .unwrap();
    assert_eq!(s.save_file().facts["us.1099-nec.0.schc"], Value::Integer(1));
    assert!(!s.save_file().facts.contains_key("us.1099-nec.1.schc"));
    assert_eq!(money(&s, "us.schc.1.l1"), d(200));
    assert_eq!(money(&s, "us.schc.0.l1"), Money::ZERO);
}

#[test]
fn save_and_open_keep_empty_entries_and_accept_older_saves() {
    let dir = std::env::temp_dir();
    let path = dir.join(format!("t4a-repeat-{}.t4a", std::process::id()));
    let path_str = path.to_str().unwrap().to_string();
    let mut s = session();
    add(&mut s, "us.schc").unwrap();
    add(&mut s, "us.schc").unwrap();
    add(&mut s, "us.schc.1.vehicle").unwrap();
    add(&mut s, "us.edu.student").unwrap();
    let counts = s.group_counts();
    s.save_return(SaveReturnRequest {
        path: path_str.clone(),
        passphrase: Some("synthetic".into()),
    })
    .unwrap();
    let mut reopened = Session::new();
    reopened
        .open_return(OpenReturnRequest {
            path: path_str.clone(),
            passphrase: Some("synthetic".into()),
        })
        .unwrap();
    assert_eq!(reopened.group_counts(), counts);
    assert_eq!(
        serde_json::to_value(&reopened.save_file().groups).unwrap(),
        serde_json::json!({ "us.edu.student": 1, "us.schc": 2, "us.schc.1.vehicle": 1 })
    );

    // A save from before groups existed: its answered instances become the list.
    let mut legacy = t4a_model::SaveFile::new(2025, vec!["us".into()]);
    legacy.facts.insert(
        "us.edu.student.2.qee_paid_2025".into(),
        Value::Money(d(1000)),
    );
    legacy.facts.insert(
        "us.schc.0.vehicle.0.miles_business".into(),
        Value::Integer(10),
    );
    std::fs::write(&path, legacy.to_json_bytes().unwrap()).unwrap();
    assert!(
        !String::from_utf8(legacy.to_json_bytes().unwrap())
            .unwrap()
            .contains("groups")
    );
    reopened
        .open_return(OpenReturnRequest {
            path: path_str.clone(),
            passphrase: None,
        })
        .unwrap();
    let counts = reopened.group_counts();
    assert_eq!(counts.get("us.edu.student"), Some(&3));
    assert_eq!(counts.get("us.schc"), Some(&1));
    assert_eq!(counts.get("us.schc.0.vehicle"), Some(&1));
    let students = page(&reopened);
    let students = group(&students.groups, "us.edu.student");
    assert_eq!(students.instances.len(), 3);
    assert!(
        students.instances[1]
            .questions
            .iter()
            .all(|q| q.value.is_none())
    );

    for (bad, count) in [("us.schc", 6), ("us.schc.0.vehicle", 2), ("us.unknown", 1)] {
        let mut file = t4a_model::SaveFile::new(2025, vec!["us".into()]);
        file.groups.insert(bad.into(), count);
        std::fs::write(&path, file.to_json_bytes().unwrap()).unwrap();
        let err = Session::new()
            .open_return(OpenReturnRequest {
                path: path_str.clone(),
                passphrase: None,
            })
            .unwrap_err();
        assert!(err.to_string().contains(bad), "{err}");
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn page_groups_serialize_in_the_documented_shape() {
    let mut s = session();
    add(&mut s, "us.schc").unwrap();
    add(&mut s, "us.schc.0.vehicle").unwrap();
    let json = serde_json::to_value(page(&s)).unwrap();
    let business = json["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["group"] == "us.schc")
        .unwrap();
    let keys = |v: &serde_json::Value| {
        let mut k: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        k.sort();
        k
    };
    assert_eq!(
        keys(business),
        [
            "can_add",
            "citation",
            "count",
            "group",
            "help",
            "instances",
            "kind",
            "label",
            "max"
        ]
    );
    let instance = &business["instances"][0];
    assert_eq!(
        keys(instance),
        [
            "blocked_by",
            "groups",
            "id",
            "index",
            "questions",
            "removable",
            "title"
        ]
    );
    assert_eq!(instance["groups"][0]["group"], "us.schc.0.vehicle");
    assert_eq!(
        instance["groups"][0]["instances"][0]["id"],
        "us.schc.0.vehicle.0"
    );
    assert_eq!(
        instance["groups"][0]["instances"][0]["groups"],
        serde_json::json!([])
    );
    let change = s
        .remove_group_instance(RemoveGroupInstanceRequest {
            group: "us.schc.0.vehicle".into(),
            index: 0,
        })
        .unwrap();
    assert_eq!(
        keys(&serde_json::to_value(change).unwrap()),
        ["delta", "group", "index"]
    );
}

fn setup_full_student(
    s: &mut Session,
    i: usize,
    name: &str,
    school: &str,
    qee: &str,
    choice: &str,
) {
    for field in [
        "eligible_person_confirmed",
        "tin_by_due_date_confirmed",
        "institution_eligible_confirmed",
        "form_1098t_requirement_confirmed",
    ] {
        set(s, &format!("us.edu.student.{i}.{field}"), true.into()).unwrap();
    }
    set(
        s,
        &format!("us.edu.student.{i}.credit_choice"),
        choice.into(),
    )
    .unwrap();
    set(s, &format!("us.edu.student.{i}.qee_paid_2025"), qee.into()).unwrap();
    set(s, &format!("id.edu.student.{i}.name"), name.into()).unwrap();
    set(
        s,
        &format!("id.edu.student.{i}.ssn"),
        format!("11122333{i}").into(),
    )
    .unwrap();
    set(
        s,
        &format!("id.edu.student.{i}.institution.0.name"),
        school.into(),
    )
    .unwrap();
    set(
        s,
        &format!("id.edu.student.{i}.institution.0.address"),
        "100 College Way".into(),
    )
    .unwrap();
    set(
        s,
        &format!("id.edu.student.{i}.institution.0.ein"),
        "123456789".into(),
    )
    .unwrap();
    set(
        s,
        &format!("us.edu.student.{i}.institution.0.received_1098t_2025"),
        true.into(),
    )
    .unwrap();
    set(
        s,
        &format!("us.edu.student.{i}.institution.0.received_1098t_2024_box7"),
        false.into(),
    )
    .unwrap();
}

fn setup_filer_identity(s: &mut Session) {
    for (id, val) in [
        ("id.taxpayer.name", "Synthetic Taxpayer"),
        ("id.taxpayer.ssn", "987654321"),
        ("id.taxpayer.address", "100 Test St"),
        ("id.taxpayer.city", "Testville"),
        ("id.taxpayer.state", "CA"),
        ("id.taxpayer.zip", "90210"),
    ] {
        set(s, id, val.into()).unwrap();
    }
}

#[test]
fn multi_student_middle_removal_pdf_export_and_evidence_integrity() {
    let scenario = t4a_model::Scenario::from_file(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/synthetic/2025/federal-f8863-aotc.toml"),
    )
    .unwrap();
    let mut s = Session::new();
    s.load_scenario(&scenario).unwrap();
    setup_filer_identity(&mut s);
    setup_full_student(
        &mut s,
        0,
        "Student Alpha",
        "Alpha University",
        "2500",
        "aotc",
    );

    assert_eq!(add(&mut s, "us.edu.student").unwrap(), 1);
    setup_full_student(&mut s, 1, "Student Beta", "Beta College", "6000", "llc");

    assert_eq!(add(&mut s, "us.edu.student").unwrap(), 2);
    setup_full_student(&mut s, 2, "Student Gamma", "Gamma Institute", "3000", "llc");

    let out = std::env::temp_dir().join(format!("t4a-verify-f8863-{}.pdf", std::process::id()));
    let res = s
        .export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_str().unwrap().into(),
        })
        .unwrap();

    let pdf = lopdf::Document::load(&out).unwrap();
    let texts: Vec<String> = pdf
        .get_pages()
        .keys()
        .map(|p| pdf.extract_text(&[*p]).unwrap())
        .collect();
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Student Alpha") && t.contains("Alpha University"))
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Student Beta") && t.contains("Beta College"))
    );
    assert!(
        texts
            .iter()
            .any(|t| t.contains("Student Gamma") && t.contains("Gamma Institute"))
    );

    // Removing middle student (Student 1) moves Student 2 to index 1 and purges Student 1.
    remove(&mut s, "us.edu.student", 1).unwrap();
    assert_eq!(s.group_counts().get("us.edu.student"), Some(&2));

    let facts = &s.save_file().facts;
    assert_eq!(
        facts["id.edu.student.1.name"],
        Value::Text("Student Gamma".into())
    );
    assert_eq!(
        facts["id.edu.student.1.institution.0.name"],
        Value::Text("Gamma Institute".into())
    );
    assert_eq!(
        facts["us.edu.student.1.qee_paid_2025"],
        Value::Money(d(3000))
    );
    assert!(!facts.keys().any(|k| k.contains("edu.student.2.")));
    assert!(
        !facts
            .values()
            .any(|v| matches!(v, Value::Text(t) if t == "Student Beta" || t == "Beta College"))
    );

    let res2 = s
        .export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_str().unwrap().into(),
        })
        .unwrap();
    assert!(res.forms.contains(&"f8863".to_string()));
    assert!(res2.forms.contains(&"f8863".to_string()));

    let pdf2 = lopdf::Document::load(&out).unwrap();
    let texts2: Vec<String> = pdf2
        .get_pages()
        .keys()
        .map(|p| pdf2.extract_text(&[*p]).unwrap())
        .collect();

    // In first export, all 3 students were exported; in second export, Student 1 is gone and Student 2 shifted to 1.
    assert_eq!(
        texts.iter().filter(|t| t.contains("Student Alpha")).count(),
        1
    );
    assert_eq!(
        texts.iter().filter(|t| t.contains("Student Beta")).count(),
        1
    );
    assert_eq!(
        texts.iter().filter(|t| t.contains("Student Gamma")).count(),
        1
    );

    assert_eq!(
        texts2
            .iter()
            .filter(|t| t.contains("Student Alpha"))
            .count(),
        1
    );
    assert_eq!(
        texts2
            .iter()
            .filter(|t| t.contains("Student Gamma"))
            .count(),
        1
    );
    assert_eq!(
        texts2.iter().filter(|t| t.contains("Student Beta")).count(),
        0
    );
    assert_eq!(
        texts2.iter().filter(|t| t.contains("Beta College")).count(),
        0
    );

    // Missing confirmation on surviving student blocks export
    set(
        &mut s,
        "us.edu.student.1.institution_eligible_confirmed",
        false.into(),
    )
    .unwrap();
    assert!(
        s.export_pdf(t4a_session::ExportPdfRequest {
            path: out.to_str().unwrap().into(),
        })
        .unwrap_err()
        .to_string()
        .contains("Filing export refused")
    );

    std::fs::remove_file(out).ok();
}

#[test]
fn multi_business_vehicles_1099k_and_business_zero_removal() {
    let mut s = session();
    for _ in 0..3 {
        add(&mut s, "us.schc").unwrap();
    }
    for (i, receipts) in [(0, "1000"), (1, "2000"), (2, "3000")] {
        set(
            &mut s,
            &format!("us.schc.{i}.gross_receipts"),
            receipts.into(),
        )
        .unwrap();
        set(
            &mut s,
            &format!("us.schc.{i}.accounting_method"),
            "cash".into(),
        )
        .unwrap();
    }

    add(&mut s, "us.schc.0.vehicle").unwrap();
    set(&mut s, "us.schc.0.vehicle.0.miles_business", 150.into()).unwrap();
    set(&mut s, "us.schc.0.vehicle.0.parking_tolls", "15".into()).unwrap();

    add(&mut s, "us.schc.1.vehicle").unwrap();
    set(&mut s, "us.schc.1.vehicle.0.miles_business", 250.into()).unwrap();
    set(&mut s, "us.schc.1.vehicle.0.parking_tolls", "25".into()).unwrap();

    add(&mut s, "us.schc.2.vehicle").unwrap();
    set(&mut s, "us.schc.2.vehicle.0.miles_business", 350.into()).unwrap();
    set(&mut s, "us.schc.2.vehicle.0.parking_tolls", "35".into()).unwrap();

    // 1099-K pointing to business 0
    s.add_document(AddDocumentRequest {
        kind: "1099-k".into(),
        owner: "taxpayer".into(),
        boxes: BTreeMap::from([("1a".into(), "1500".into())]),
    })
    .unwrap();
    set(&mut s, "us.1099-k.0.schc", 0.into()).unwrap();

    // 1099-NEC pointing to business 2
    nec(&mut s, "2500");
    set(&mut s, "us.1099-nec.0.schc", 2.into()).unwrap();

    // Business 0 is blocked by 1099-K; business 2 is blocked by 1099-NEC
    let err0 = remove(&mut s, "us.schc", 0).unwrap_err();
    assert!(err0.to_string().contains("us.1099-k.0.box1a"), "{err0}");
    let err2 = remove(&mut s, "us.schc", 2).unwrap_err();
    assert!(err2.to_string().contains("us.1099-nec.0.box1"), "{err2}");

    // Remove middle business (Business 1)
    remove(&mut s, "us.schc", 1).unwrap();
    assert_eq!(s.group_counts().get("us.schc"), Some(&2));
    assert_eq!(s.group_counts().get("us.schc.0.vehicle"), Some(&1));
    assert_eq!(s.group_counts().get("us.schc.1.vehicle"), Some(&1));

    let facts = &s.save_file().facts;
    assert_eq!(
        facts["us.schc.1.vehicle.0.miles_business"],
        Value::Integer(350)
    );
    assert_eq!(
        facts["us.schc.1.vehicle.0.parking_tolls"],
        Value::Money(d(35))
    );
    assert_eq!(facts["us.1099-nec.0.schc"], Value::Integer(1));
    assert_eq!(
        facts["us.schc.0.vehicle.0.miles_business"],
        Value::Integer(150)
    );

    // Reassign 1099-K to business 1, unblocking business 0
    set(&mut s, "us.1099-k.0.schc", 1.into()).unwrap();

    // Remove business 0 (which has vehicle 0!)
    remove(&mut s, "us.schc", 0).unwrap();
    assert_eq!(s.group_counts().get("us.schc"), Some(&1));
    assert_eq!(s.group_counts().get("us.schc.0.vehicle"), Some(&1));

    let facts = &s.save_file().facts;
    assert_eq!(
        facts["us.schc.0.vehicle.0.miles_business"],
        Value::Integer(350)
    );
    assert_eq!(
        facts["us.schc.0.vehicle.0.parking_tolls"],
        Value::Money(d(35))
    );
    assert_eq!(facts["us.1099-k.0.schc"], Value::Integer(0));
    assert_eq!(facts["us.1099-nec.0.schc"], Value::Integer(0));
    assert_eq!(money(&s, "us.schc.0.l1"), d(7000));
    assert!(money(&s, "us.schc.0.l9") > d(35));

    // Business 0 is now blocked by both documents
    assert!(!group(&page(&s).groups, "us.schc").instances[0].removable);

    // Encrypted save & open roundtrip
    let save_path =
        std::env::temp_dir().join(format!("t4a-verify-schc-{}.t4a", std::process::id()));
    let save_str = save_path.to_str().unwrap().to_string();
    s.save_return(SaveReturnRequest {
        path: save_str.clone(),
        passphrase: Some("synthetic-secret".into()),
    })
    .unwrap();

    let mut reopened = Session::new();
    reopened
        .open_return(OpenReturnRequest {
            path: save_str,
            passphrase: Some("synthetic-secret".into()),
        })
        .unwrap();
    assert_eq!(reopened.group_counts(), s.group_counts());
    assert_eq!(money(&reopened, "us.schc.0.l1"), d(7000));
    assert_eq!(money(&reopened, "us.schc.0.l9"), money(&s, "us.schc.0.l9"));

    // Removing vehicle 0 zeros out line 9 while preserving Business 0
    remove(&mut reopened, "us.schc.0.vehicle", 0).unwrap();
    assert_eq!(money(&reopened, "us.schc.0.l9"), Money::ZERO);
    assert_eq!(money(&reopened, "us.schc.0.l1"), d(7000));
    assert_eq!(reopened.group_counts().get("us.schc"), Some(&1));
    assert_eq!(reopened.group_counts().get("us.schc.0.vehicle"), None);

    std::fs::remove_file(save_path).ok();
}

#[test]
fn rental_property_group_adds_removes_renumbers_federal_and_ca_facts_with_compat() {
    let mut s = Session::new();
    s.new_return(NewReturnRequest {
        tax_year: 2025,
        states: vec!["ca".into()],
    })
    .unwrap();

    // Rental questions are hidden from federal & california pages until added.
    let fed_page = page(&s);
    assert!(
        !fed_page
            .questions
            .iter()
            .any(|q| q.fact.starts_with("us.rental.property."))
    );
    let ca_page = s
        .get_interview(GetInterviewRequest {
            section: Some("california".into()),
        })
        .unwrap();
    assert!(
        !ca_page.questions.iter().any(
            |q| q.fact.starts_with("ca.rental.property.") || q.fact.starts_with("ca.ftb3885a.")
        )
    );

    let rg = group(&fed_page.groups, "us.rental.property");
    assert_eq!((rg.count, rg.max, rg.can_add), (0, 3, true));
    assert!(rg.instances.is_empty());

    // Add 3 rental properties; 4th is rejected at max 3.
    for i in 0..3 {
        assert_eq!(add(&mut s, "us.rental.property").unwrap(), i);
        set(
            &mut s,
            &format!("us.rental.property.{i}.address.street"),
            format!("{} Oak Ave", 100 + i).into(),
        )
        .unwrap();
        set(
            &mut s,
            &format!("us.rental.property.{i}.l3"),
            format!("{}.00", (i + 1) * 10_000).into(),
        )
        .unwrap();
        set(
            &mut s,
            &format!("us.rental.property.{i}.l18_user"),
            format!("{}.00", (i + 1) * 2_000).into(),
        )
        .unwrap();
        set(
            &mut s,
            &format!("ca.rental.property.{i}.ca_depreciation_override"),
            format!("{}.00", (i + 1) * 3_000).into(),
        )
        .unwrap();
    }
    let err = add(&mut s, "us.rental.property").unwrap_err();
    assert!(matches!(
        err,
        SessionError::RepeatGroup(RepeatError::Limit { max: 3, .. })
    ));

    // California rental questions live on the federal us.rental.property instance card.
    let full_page = page(&s);
    let rg_full = group(&full_page.groups, "us.rental.property");
    assert_eq!((rg_full.count, rg_full.can_add), (3, false));
    assert!(
        rg_full.instances[0]
            .questions
            .iter()
            .any(|q| q.fact == "ca.rental.property.0.ca_depreciation_override")
    );
    assert_eq!(money(&s, "ca.ftb3885a.0.l8a"), d(1000));
    assert_eq!(money(&s, "ca.ftb3885a.1.l8a"), d(2000));
    assert_eq!(money(&s, "ca.ftb3885a.2.l8a"), d(3000));

    // Removing property 0 removes its federal + CA facts and shifts 1->0 and 2->1.
    remove(&mut s, "us.rental.property", 0).unwrap();
    assert_eq!(s.group_counts().get("us.rental.property"), Some(&2));
    let facts = &s.save_file().facts;
    assert_eq!(
        facts
            .get("us.rental.property.0.address.street")
            .and_then(Value::as_str),
        Some("101 Oak Ave")
    );
    assert_eq!(
        facts
            .get("us.rental.property.1.address.street")
            .and_then(Value::as_str),
        Some("102 Oak Ave")
    );
    assert!(!facts.contains_key("us.rental.property.2.address.street"));
    assert!(!facts.contains_key("ca.rental.property.2.ca_depreciation_override"));
    assert_eq!(money(&s, "ca.ftb3885a.0.l8a"), d(2000));
    assert_eq!(money(&s, "ca.ftb3885a.1.l8a"), d(3000));
    assert_eq!(money(&s, "ca.ftb3885a.2.l8a"), Money::ZERO);
    assert_eq!(money(&s, "us.sche.l23a"), d(50_000));

    // Direct set_fact backward compatibility without calling add_group_instance first.
    let mut compat = Session::new();
    compat
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ca".into()],
        })
        .unwrap();
    set(&mut compat, "us.rental.property.1.l3", "15000.00".into()).unwrap();
    set(
        &mut compat,
        "ca.rental.property.1.ca_depreciation_override",
        "4000.00".into(),
    )
    .unwrap();
    assert_eq!(compat.group_counts().get("us.rental.property"), Some(&2));
    assert_eq!(money(&compat, "us.sche.l23a"), d(15_000));
    remove(&mut compat, "us.rental.property", 0).unwrap();
    assert_eq!(compat.group_counts().get("us.rental.property"), Some(&1));
    assert_eq!(money(&compat, "us.rental.property.0.l3"), d(15_000));
    assert_eq!(
        compat
            .save_file()
            .facts
            .get("ca.rental.property.0.ca_depreciation_override"),
        Some(&Value::Money(d(4000)))
    );

    // Direct load_scenario backward compatibility infers property count from facts.
    let scenario = t4a_model::Scenario::from_toml_str(
        r#"
[meta]
id = "rental-compat"
name = "Rental compat"
tax_year = 2025
jurisdictions = ["us", "ca"]
source = "synthetic"

[facts]
"us.rental.property.0.l3" = "12000.00"
"us.rental.property.1.l3" = "8000.00"
"ca.rental.property.1.ca_depreciation_override" = "1500.00"
"#,
    )
    .unwrap();
    let mut loaded = Session::new();
    loaded.load_scenario(&scenario).unwrap();
    assert_eq!(loaded.group_counts().get("us.rental.property"), Some(&2));
    let loaded_page = page(&loaded);
    let rg_loaded = group(&loaded_page.groups, "us.rental.property");
    assert_eq!(rg_loaded.count, 2);
}

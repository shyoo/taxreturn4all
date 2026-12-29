use super::*;
use t4a_money::Money;
use tauri::Manager;

#[test]
fn commands_compute_and_roundtrip_synthetic_ca_return() {
    let app = tauri::test::mock_app();
    app.manage(Mutex::new(Session::new()));
    let state = || app.state::<Mutex<Session>>();
    let fixture: t4a_model::Scenario =
        include_str!("../../../fixtures/synthetic/2025/ca-single-renter.toml")
            .parse()
            .unwrap();
    let handle = new_return(state(), fixture.meta.tax_year, vec!["ca".into()]).unwrap();
    assert_eq!(handle.states, ["ca"]);
    for (id, value) in &fixture.facts {
        set_fact(
            state(),
            id.clone(),
            Some(serde_json::to_value(value).unwrap()),
        )
        .unwrap();
    }
    for document in &fixture.documents {
        add_document(
            state(),
            document.kind.clone(),
            Some(document.owner.clone()),
            document.boxes.clone(),
        )
        .unwrap();
    }
    let summary = get_summary(state()).unwrap();
    let expected = |id: &str| fixture.expected[id].parse::<Money>().unwrap().to_string();
    assert_eq!(
        summary.jurisdictions[0].agi.as_ref().unwrap(),
        &expected("us.f1040.l11a")
    );
    let ca = &summary.jurisdictions[1];
    assert_eq!(ca.total_tax, expected("ca.f540.l64"));
    assert_eq!(ca.agi.as_ref().unwrap(), &expected("ca.f540.l17"));
    assert_eq!(ca.refund_or_owed, format!("+{}", expected("ca.f540.l115")));
    for (id, amount) in &fixture.expected {
        let explanation = explain(state(), id.clone()).unwrap();
        assert_eq!(
            explanation.value,
            Some(amount.parse::<Money>().unwrap().to_string()),
            "{id}"
        );
    }
    assert!(
        !explain(state(), "us.f1040.l15".into())
            .unwrap()
            .citations
            .is_empty()
    );
    assert!(!get_interview(state(), None).unwrap().questions.is_empty());
    assert!(
        !get_form(state(), "ca.f540".into())
            .unwrap()
            .lines
            .is_empty()
    );
    let diagnostics = get_diagnostics(state()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir
        .path()
        .join("synthetic.t4a")
        .to_string_lossy()
        .into_owned();
    let passphrase = Some("synthetic command roundtrip".into());
    assert_eq!(
        save_return(state(), path.clone(), passphrase.clone(), None).unwrap(),
        serde_json::json!({})
    );
    assert!(serde_json::from_slice::<serde_json::Value>(&std::fs::read(&path).unwrap()).is_err());
    new_return(state(), 2025, vec![]).unwrap();
    let missing = open_return(state(), path.clone(), None).unwrap_err();
    assert_eq!(missing.code, "crypto");
    assert!(missing.message.contains("passphrase required"));
    let wrong = open_return(state(), path.clone(), Some("wrong".into())).unwrap_err();
    assert_eq!(wrong.code, "crypto");
    assert!(wrong.message.contains("decryption failed"));
    assert_eq!(open_return(state(), path, passphrase).unwrap(), handle);
    assert_eq!(get_summary(state()).unwrap(), summary);
    assert_eq!(get_diagnostics(state()).unwrap(), diagnostics);
    let docs = get_documents(state()).unwrap();
    assert_eq!(docs[0].data["1"], "40000.00");
    let mut data = docs[0].data.clone();
    data.insert("1".into(), "41000.00".into());
    update_document(state(), docs[0].id.clone(), data, Some("spouse".into())).unwrap();
    assert_eq!(get_documents(state()).unwrap()[0].owner, "spouse");
    assert_eq!(
        get_summary(state()).unwrap().jurisdictions[0]
            .agi
            .as_deref(),
        Some("41000.00")
    );
    remove_document(state(), docs[0].id.clone()).unwrap();
    assert!(get_documents(state()).unwrap().is_empty());
    assert_eq!(
        get_form(state(), "missing".into()).unwrap_err().code,
        "not_found"
    );
    assert_eq!(
        explain(state(), "missing".into()).unwrap_err().code,
        "not_found"
    );
    assert_eq!(
        new_return(state(), 2027, vec![]).unwrap_err().code,
        "unsupported"
    );
    assert_eq!(
        new_return(state(), 2026, vec!["ca".into(), "ny".into()])
            .unwrap()
            .tax_year,
        2026
    );
    assert_eq!(
        new_return(state(), 2026, vec!["ma".into()])
            .unwrap_err()
            .code,
        "unsupported"
    );
}

#[test]
fn poisoned_session_returns_structured_error() {
    let app = tauri::test::mock_app();
    app.manage(Mutex::new(Session::new()));
    let state = app.state::<Mutex<Session>>();
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = state.lock().unwrap();
        panic!("synthetic poison test");
    }));
    let error = get_summary(state).unwrap_err();
    assert_eq!(
        serde_json::to_value(error).unwrap()["code"],
        "session_unavailable"
    );
}

#[test]
fn group_commands_add_answer_and_remove_entries() {
    let app = tauri::test::mock_app();
    app.manage(Mutex::new(Session::new()));
    let state = || app.state::<Mutex<Session>>();
    new_return(state(), 2025, vec![]).unwrap();
    let answer = |id: &str, value: serde_json::Value| set_fact(state(), id.into(), Some(value));
    assert_eq!(
        answer("us.schc.0.gross_receipts", "1000".into())
            .unwrap_err()
            .code,
        "invalid_group"
    );
    for expected in 0..2 {
        let change = add_group_instance(state(), "us.schc".into()).unwrap();
        assert_eq!((change.group.as_str(), change.index), ("us.schc", expected));
    }
    answer("us.schc.0.gross_receipts", "1000".into()).unwrap();
    answer("us.schc.1.gross_receipts", "2000".into()).unwrap();
    assert_eq!(
        add_group_instance(state(), "us.schc.1.vehicle".into())
            .unwrap()
            .index,
        0
    );
    answer("us.schc.1.vehicle.0.miles_business", 10.into()).unwrap();
    let page = get_interview(state(), Some("federal".into())).unwrap();
    let businesses = page.groups.iter().find(|g| g.group == "us.schc").unwrap();
    assert_eq!(businesses.instances[1].groups[0].count, 1);
    let change = remove_group_instance(state(), "us.schc".into(), 0).unwrap();
    assert!(
        change
            .delta
            .changed
            .iter()
            .any(|c| c.id == "us.schc.1.l1" && c.value.as_deref() == Some("0.00"))
    );
    let page = get_interview(state(), Some("federal".into())).unwrap();
    let businesses = page.groups.iter().find(|g| g.group == "us.schc").unwrap();
    assert_eq!(businesses.count, 1);
    assert_eq!(businesses.instances[0].groups[0].count, 1);
    assert_eq!(
        remove_group_instance(state(), "us.schc".into(), 4)
            .unwrap_err()
            .code,
        "invalid_group"
    );
    assert_eq!(
        add_group_instance(state(), "us.schc.0.vehicle".into())
            .unwrap_err()
            .code,
        "invalid_group"
    );
}

#[test]
fn group_commands_student_and_encrypted_save_lifecycle() {
    let app = tauri::test::mock_app();
    app.manage(Mutex::new(Session::new()));
    let state = || app.state::<Mutex<Session>>();
    new_return(state(), 2025, vec![]).unwrap();
    let answer = |id: &str, value: serde_json::Value| set_fact(state(), id.into(), Some(value));

    // Adding 3 students
    for expected in 0..3 {
        let change = add_group_instance(state(), "us.edu.student".into()).unwrap();
        assert_eq!(
            (change.group.as_str(), change.index),
            ("us.edu.student", expected)
        );
    }
    answer("id.edu.student.0.name", "Student Alpha".into()).unwrap();
    answer("us.edu.student.0.qee_paid_2025", "2000".into()).unwrap();
    answer("id.edu.student.1.name", "Student Beta".into()).unwrap();
    answer("us.edu.student.1.qee_paid_2025", "4000".into()).unwrap();
    answer("id.edu.student.2.name", "Student Gamma".into()).unwrap();
    answer("us.edu.student.2.qee_paid_2025", "6000".into()).unwrap();

    let page = get_interview(state(), Some("federal".into())).unwrap();
    let students = page
        .groups
        .iter()
        .find(|g| g.group == "us.edu.student")
        .unwrap();
    assert_eq!(students.count, 3);
    assert_eq!(students.instances[1].title, "Student 2");

    // Remove middle student (Student 1)
    remove_group_instance(state(), "us.edu.student".into(), 1).unwrap();
    let page = get_interview(state(), Some("federal".into())).unwrap();
    let students = page
        .groups
        .iter()
        .find(|g| g.group == "us.edu.student")
        .unwrap();
    assert_eq!(students.count, 2);
    // Student 1 now has Student Gamma's name
    let st1_name = students.instances[1]
        .questions
        .iter()
        .find(|q| q.fact == "id.edu.student.1.name");
    assert_eq!(
        st1_name.and_then(|q| q.value.as_ref()),
        Some(&serde_json::Value::String("Student Gamma".into()))
    );

    // Encrypted save & open roundtrip
    let dir = std::env::temp_dir();
    let path = dir.join(format!("t4a-tauri-student-{}.t4a", std::process::id()));
    let path_str = path.to_str().unwrap().to_string();
    save_return(state(), path_str.clone(), Some("tauri-secret".into()), None).unwrap();

    // Reopen in fresh return
    new_return(state(), 2025, vec![]).unwrap();
    open_return(state(), path_str.clone(), Some("tauri-secret".into())).unwrap();
    let page = get_interview(state(), Some("federal".into())).unwrap();
    let students = page
        .groups
        .iter()
        .find(|g| g.group == "us.edu.student")
        .unwrap();
    assert_eq!(students.count, 2);

    // Limit enforcement via Tauri: max 5 students
    assert_eq!(
        add_group_instance(state(), "us.edu.student".into())
            .unwrap()
            .index,
        2
    );
    assert_eq!(
        add_group_instance(state(), "us.edu.student".into())
            .unwrap()
            .index,
        3
    );
    assert_eq!(
        add_group_instance(state(), "us.edu.student".into())
            .unwrap()
            .index,
        4
    );
    assert_eq!(
        add_group_instance(state(), "us.edu.student".into())
            .unwrap_err()
            .code,
        "invalid_group"
    );

    std::fs::remove_file(path).ok();
}

#[test]
fn list_jurisdictions_and_list_forms_reflect_active_return() {
    let app = tauri::test::mock_app();
    app.manage(Mutex::new(Session::new()));
    let state = || app.state::<Mutex<Session>>();

    let default_jurs = list_jurisdictions(state(), None).unwrap();
    let explicit_jurs = list_jurisdictions(state(), Some(2025)).unwrap();
    assert_eq!(default_jurs, explicit_jurs);
    assert!(
        default_jurs
            .iter()
            .any(|j| j.code == "ca" && j.display_name == "California")
    );
    assert!(
        default_jurs
            .iter()
            .any(|j| j.code == "ny" && j.display_name == "New York")
    );
    let jurs_2026 = list_jurisdictions(state(), Some(2026)).unwrap();
    assert_eq!(jurs_2026.len(), 42);
    for code in [
        "ca", "ny", "ga", "il", "nj", "nm", "wa", "oh", "mi", "ia", "ky", "al", "ct", "wi", "ne",
        "mn", "pr", "ri", "vt",
    ] {
        assert!(jurs_2026.iter().any(|j| j.code == code), "missing {code}");
    }

    new_return(state(), 2025, vec![]).unwrap();
    let fed_only = list_forms(state()).unwrap();
    assert!(fed_only.iter().any(|f| f.id == "us.f1040"));
    assert!(
        !fed_only
            .iter()
            .any(|f| f.id.starts_with("ca.") || f.id.starts_with("ny."))
    );

    new_return(state(), 2025, vec!["ca".into()]).unwrap();
    let with_ca = list_forms(state()).unwrap();
    assert!(with_ca.iter().any(|f| f.id == "ca.f540"));
    assert!(!with_ca.iter().any(|f| f.id.starts_with("ny.")));

    new_return(state(), 2025, vec!["ca".into(), "ny".into()]).unwrap();
    let with_ca_ny = list_forms(state()).unwrap();
    assert!(with_ca_ny.iter().any(|f| f.id == "us.f1040"));
    assert!(with_ca_ny.iter().any(|f| f.id == "ca.f540"));
    assert!(with_ca_ny.iter().any(|f| f.id == "ny.it201"));
}

#[test]
fn close_guard_prevents_close_only_when_dirty_until_confirmed() {
    let app = tauri::test::mock_app();
    app.manage(CloseGuardState::default());
    let guard = || app.state::<CloseGuardState>();

    assert!(!should_prevent_close(&guard()));

    set_unsaved_changes(guard(), true);
    assert!(should_prevent_close(&guard()));

    set_unsaved_changes(guard(), false);
    assert!(!should_prevent_close(&guard()));

    set_unsaved_changes(guard(), true);
    assert!(should_prevent_close(&guard()));

    guard().allow_close.store(true, Ordering::SeqCst);
    assert!(!should_prevent_close(&guard()));

    set_unsaved_changes(guard(), true);
    assert!(should_prevent_close(&guard()));
}

#[test]
fn autosave_and_history_commands_roundtrip_and_enforce_retention() {
    let app = tauri::test::mock_app();
    let hist_dir = tempfile::tempdir().unwrap();
    let save_dir = tempfile::tempdir().unwrap();
    let mut initial = Session::new();
    initial.set_history_dir(hist_dir.path().to_path_buf());
    app.manage(Mutex::new(initial));
    let state = || app.state::<Mutex<Session>>();

    let defaults = get_autosave_settings(state()).unwrap();
    assert!(defaults.enabled);
    assert_eq!(defaults.max_age_days, 14);
    assert_eq!(defaults.max_snapshots, 50);

    let updated = save_autosave_settings(
        state(),
        t4a_session::AutoSaveSettingsUpdate {
            enabled: Some(true),
            interval_secs: Some(10),
            max_age_days: Some(14),
            max_snapshots: Some(2),
        },
    )
    .unwrap();
    assert_eq!(updated.settings.max_snapshots, 2);

    new_return(state(), 2025, vec!["ca".into()]).unwrap();
    set_fact(
        state(),
        "id.taxpayer.name.first".into(),
        Some(serde_json::json!("DraftOne")),
    )
    .unwrap();
    let auto_draft = autosave_return(state(), None, None, None, Some(true)).unwrap();
    assert!(!auto_draft.saved_to_file);
    assert!(auto_draft.history_saved);

    set_fact(
        state(),
        "id.taxpayer.name.first".into(),
        Some(serde_json::json!("ManualSaveTwo")),
    )
    .unwrap();
    let file_path = save_dir
        .path()
        .join("return.t4a")
        .to_string_lossy()
        .into_owned();
    save_return(state(), file_path.clone(), Some("pw-1".into()), None).unwrap();

    set_fact(
        state(),
        "id.taxpayer.name.first".into(),
        Some(serde_json::json!("AutoSaveThree")),
    )
    .unwrap();
    let auto_file = autosave_return(
        state(),
        Some(file_path.clone()),
        Some("pw-1".into()),
        None,
        Some(true),
    )
    .unwrap();
    assert!(auto_file.saved_to_file);
    assert!(auto_file.history_saved);
    assert_eq!(auto_file.pruned_count, 1);

    let snaps = list_history_snapshots(state()).unwrap();
    assert_eq!(snaps.len(), 2);
    assert!(snaps[0].encrypted_with_passphrase);

    let older_id = snaps[1].id.clone();
    let err = restore_history_snapshot(state(), older_id.clone(), None).unwrap_err();
    assert_eq!(err.code, "crypto");

    let restored =
        restore_history_snapshot(state(), older_id.clone(), Some("pw-1".into())).unwrap();
    assert_eq!(restored.snapshot.id, older_id);
    assert_eq!(
        explain(state(), "id.taxpayer.name.first".into())
            .unwrap()
            .value
            .as_deref(),
        Some("ManualSaveTwo")
    );

    let del = delete_history_snapshot(state(), older_id).unwrap();
    assert_eq!(del["deleted"], true);
    assert_eq!(list_history_snapshots(state()).unwrap().len(), 1);

    let cleared = clear_history_snapshots(state()).unwrap();
    assert_eq!(cleared["deleted_count"], 1);
    assert!(list_history_snapshots(state()).unwrap().is_empty());
}

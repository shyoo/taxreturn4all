//! Filing readiness uses all current diagnostics, independently of form or emitting node.
use std::path::PathBuf;

use serde_json::json;
use t4a_graph::{DerivedNodeDef, Severity, Value};
use t4a_session::{
    ExportPdfRequest, OpenReturnRequest, SaveReturnRequest, Session, SetFactRequest,
};

const SENTINEL: &[u8] = b"preserve an existing destination on refusal";

fn scenario(name: &str) -> t4a_model::Scenario {
    t4a_model::Scenario::from_file(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(name),
    )
    .unwrap()
}

fn load(sc: &t4a_model::Scenario) -> Session {
    let mut s = Session::new();
    s.load_scenario(sc).unwrap();
    s
}

fn standard() -> Session {
    load(&scenario(
        "fixtures/synthetic/2025/federal-single-standard.toml",
    ))
}

fn path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("t4a_filing_export_{}_{name}", std::process::id()))
}

fn set(s: &mut Session, id: &str, value: Option<serde_json::Value>) {
    s.set_fact(SetFactRequest {
        id: id.into(),
        value,
    })
    .unwrap();
}

fn refused(s: &Session, name: &str, ids: &[&str]) {
    let output = path(name);
    let req = ExportPdfRequest {
        path: output.to_str().unwrap().into(),
    };
    // Check both a fresh path and preservation of an existing file.
    assert!(!output.exists());
    for existing in [false, true] {
        if existing {
            std::fs::write(&output, SENTINEL).unwrap();
        }
        let error = s.export_pdf(req.clone()).unwrap_err().to_string();
        assert!(error.contains("Filing export refused"), "{error}");
        for id in ids {
            assert!(error.contains(id), "{id}: {error}");
        }
        if existing {
            assert_eq!(std::fs::read(&output).unwrap(), SENTINEL);
            std::fs::remove_file(&output).unwrap();
        } else {
            assert!(!output.exists());
        }
    }
}

#[test]
fn non_credit_boundaries_block_even_after_eic_opt_out_and_with_zero_inputs() {
    for (i, (id, value)) in [
        ("us.sche.l41", json!("0")),
        ("us.f8814.l12", json!("0")),
        ("us.schf.l34", json!("0")),
        ("us.w2.0.box13.statutory", json!(true)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut s = standard(); // EIC is explicitly declined in this fixture.
        set(&mut s, id, Some(value));
        assert!(
            s.get_diagnostics()
                .unwrap()
                .iter()
                .any(|d| d.severity == Severity::Unsupported && d.ids == [id])
        );
        // Calculations remain available for exploration.
        assert!(s.graph().get_value("us.f1040.l11b").as_money().is_some());
        refused(&s, &format!("boundary_{i}.pdf"), &[id]);
        set(&mut s, id, None);
        assert!(
            s.get_diagnostics()
                .unwrap()
                .iter()
                .all(|d| !matches!(d.severity, Severity::Error | Severity::Unsupported))
        );
    }
}

#[test]
fn california_error_and_unsupported_are_both_reported_before_reading_resources() {
    let mut s = load(&scenario(
        "fixtures/parity/2025/parity-2025-p03-hoh-children.toml",
    ));
    // Existing cited FTB 3532 and residency rules supply the diagnoses; no tax rules change.
    set(&mut s, "ca.ftb3532.person.0.days", Some(json!(182)));
    set(&mut s, "ca.residency", Some(json!("part_year_resident")));
    let diagnostics = s.get_diagnostics().unwrap();
    for (severity, id) in [
        (Severity::Error, "ca.ftb3532.person.0.days"),
        (Severity::Unsupported, "ca.residency"),
    ] {
        assert!(
            diagnostics
                .iter()
                .any(|d| d.severity == severity && d.ids == [id]),
            "{diagnostics:?}"
        );
    }
    s.set_forms_root(path("missing_resources"));
    refused(
        &s,
        "california.pdf",
        &["ca.ftb3532.person.0.days", "ca.residency"],
    );
}

#[test]
fn unread_saved_fact_is_not_lost_by_using_only_graph_diagnostics() {
    let file = path("unread.t4a");
    let mut save = standard().save_file().clone();
    save.facts.insert(
        "us.misspelled_income".into(),
        Value::Money(t4a_money::Money::from_dollars(100)),
    );
    std::fs::write(&file, save.to_json_bytes().unwrap()).unwrap();
    let mut s = Session::new();
    s.open_return(OpenReturnRequest {
        path: file.to_str().unwrap().into(),
        passphrase: None,
    })
    .unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(
        s.graph()
            .get_diagnostics()
            .iter()
            .all(|d| d.severity != Severity::Error)
    );
    refused(&s, "unread.pdf", &["us.misspelled_income"]);
}

#[test]
fn required_unimplemented_form_stays_blocked_through_encrypted_save_and_reopen() {
    let mut sc = scenario("fixtures/synthetic/2025/federal-single-standard.toml");
    sc.meta.required_forms = vec!["us.f8911".into()];
    sc.meta.expected_unsupported = vec!["us.f8911".into()];
    let s = load(&sc);
    refused(&s, "required.pdf", &["us.f8911", &sc.meta.source]);
    let file = path("required.t4a");
    s.save_return(SaveReturnRequest {
        path: file.to_str().unwrap().into(),
        passphrase: Some("synthetic".into()),
    })
    .unwrap();
    let mut reopened = Session::new();
    reopened
        .open_return(OpenReturnRequest {
            path: file.to_str().unwrap().into(),
            passphrase: Some("synthetic".into()),
        })
        .unwrap();
    std::fs::remove_file(file).unwrap();
    refused(&reopened, "reopened.pdf", &["us.f8911", &sc.meta.source]);
}

#[test]
fn warnings_and_information_allow_export_then_an_error_without_fact_ids_refuses_it() {
    let mut s = standard();
    s.graph_mut()
        .register_derived(DerivedNodeDef::new(
            "test.advisory",
            "Synthetic advisory",
            "test only",
            vec![],
            vec![],
            |c| {
                c.emit_warning("Synthetic warning", vec![], None);
                c.emit_info("Synthetic information", vec![], None);
                Value::Bool(true)
            },
        ))
        .unwrap();
    s.graph_mut().recompute_all();
    let output = path("advisory.pdf");
    let response = s
        .export_pdf(ExportPdfRequest {
            path: output.to_str().unwrap().into(),
        })
        .unwrap();
    assert!(response.forms.contains(&"f1040".into()));
    assert!(std::fs::read(&output).unwrap().starts_with(b"%PDF-"));
    std::fs::remove_file(output).unwrap();
    s.graph_mut()
        .register_derived(DerivedNodeDef::new(
            "test.unrelated",
            "Synthetic error",
            "test only",
            vec![],
            vec![],
            |c| {
                c.emit_error("Synthetic error without IDs", vec![], None);
                Value::Absent
            },
        ))
        .unwrap();
    s.graph_mut().recompute_all();
    refused(&s, "no_ids.pdf", &["Synthetic error without IDs"]);
}

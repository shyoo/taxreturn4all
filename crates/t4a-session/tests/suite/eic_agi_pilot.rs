//! Public Direct File EIC pilot (fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml):
//! printed package contents and export refusal while EIC eligibility is unresolved.
//! Expected amounts are the fixture's independently derived TY2025 oracle
//! (research/PUBLIC-EIC-PILOT-IMPLEMENTATION.md), not engine output.
use t4a_session::{ExportPdfRequest, GetInterviewRequest, Session, SetFactRequest};

const PILOT: &str = "fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml";

fn pilot() -> Session {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(PILOT);
    let scenario = t4a_model::Scenario::from_file(path).unwrap();
    let mut session = Session::new();
    session.load_scenario(&scenario).unwrap();
    session
}

fn set(session: &mut Session, id: &str, value: Option<serde_json::Value>) {
    session
        .set_fact(SetFactRequest {
            id: id.into(),
            value,
        })
        .unwrap();
}

fn out(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "t4a_eic_agi_pilot_{}_{name}.pdf",
        std::process::id()
    ))
}

#[test]
fn pilot_package_prints_derived_lines_without_schedule_eic() {
    let session = pilot();
    let path = out("ok");
    let response = session
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap();
    // f1040sei (2025) p.1: attach Schedule EIC only if you have a qualifying child.
    assert_eq!(response.forms, vec!["f1040", "sch1"]);
    let printed = t4a_extract::extract_document(&lopdf::Document::load(&path).unwrap()).unwrap();
    std::fs::remove_file(&path).unwrap();
    for (id, value) in [
        ("us.f1040.l1z", "7300"),
        ("us.sch1.l7", "8502"),
        ("us.f1040.l8", "8502"),
        ("us.f1040.l11b", "15802"),
        ("us.f1040.l15", "52"),
        ("us.f1040.l16", "6"),
        ("us.f1040.l25d", "1220"),
        ("us.f1040.l27a", "251"),
        ("us.f1040.l34", "1465"),
    ] {
        assert_eq!(
            printed.values.get(id).map(String::as_str),
            Some(value),
            "{id}"
        );
    }
}

#[test]
fn export_refuses_unresolved_eic_eligibility() {
    // Missing evidence: i1040gi (2025) p.40 Step 1 q.2 (SSN) and p.42 Step 4 q.3 (main home).
    for id in [
        "us.taxpayer.ssn_valid_for_eic",
        "us.main_home_in_us_over_half_year",
    ] {
        let mut session = pilot();
        set(&mut session, id, None);
        let diagnostics = session.get_diagnostics().unwrap();
        assert!(
            diagnostics
                .iter()
                .any(|d| d.severity == t4a_graph::Severity::Error && d.ids == [id]),
            "{id}: {diagnostics:?}"
        );
        let path = out("missing");
        let error = session
            .export_pdf(ExportPdfRequest {
                path: path.to_str().unwrap().into(),
            })
            .unwrap_err();
        assert!(
            error.to_string().contains("Filing export refused"),
            "{id}: {error}"
        );
        assert!(!path.exists());
    }
    // Unsupported eligibility: Form 8862 recertification (i1040gi (2025) p.43).
    let mut session = pilot();
    set(
        &mut session,
        "us.eic.prior_disallowance",
        Some(serde_json::json!("8862_required")),
    );
    assert!(session.get_diagnostics().unwrap().iter().any(|d| {
        d.severity == t4a_graph::Severity::Unsupported && d.ids == ["us.eic.prior_disallowance"]
    }));
    let path = out("8862");
    let error = session
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap_err();
    assert!(
        error.to_string().contains("Filing export refused"),
        "{error}"
    );
    // Electing out of the EIC (line 27c) resolves the question without a confirmation.
    set(
        &mut session,
        "us.eic.prior_disallowance",
        Some(serde_json::json!("none")),
    );
    set(&mut session, "us.taxpayer.ssn_valid_for_eic", None);
    set(
        &mut session,
        "us.eic.opt_out",
        Some(serde_json::json!(true)),
    );
    session
        .export_pdf(ExportPdfRequest {
            path: path.to_str().unwrap().into(),
        })
        .unwrap();
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn pilot_answers_are_registered_ui_questions() {
    let session = pilot();
    let page = session
        .get_interview(GetInterviewRequest { section: None })
        .unwrap();
    let find = |id: &str| page.questions.iter().find(|q| q.fact == id);
    // The required marital-status answer must be selectable, not an empty choice list.
    let choices: Vec<_> = find("us.taxpayer.marital_status_dec31")
        .and_then(|q| q.choices.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|c| c.value)
        .collect();
    assert_eq!(choices, ["married", "unmarried"]);
    for id in [
        "us.filing_status",
        "us.taxpayer.dob",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.taxpayer.is_qualifying_child_of_another",
        "us.eic.prior_disallowance",
        "us.taxpayer.ssn_valid_for_eic",
        "us.main_home_in_us_over_half_year",
    ] {
        assert!(find(id).is_some(), "{id} is not asked");
    }
}

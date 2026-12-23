//! Integration tests verifying multi-state PDF export and state generalization.

use std::path::PathBuf;
use std::sync::Arc;

use lopdf::Document;
use t4a_graph::Graph;
use t4a_model::ResidencyKind;
use t4a_session::{ExportPdfRequest, GetFormRequest, NewReturnRequest, Session};
use t4a_state::{StateCover, StateModule};

struct TestSecondStateModule;

impl StateModule for TestSecondStateModule {
    fn state_code(&self) -> &str {
        "ds"
    }

    fn display_name(&self) -> &str {
        "Demo State"
    }

    fn tax_year(&self) -> u32 {
        2025
    }

    fn supported_residency_kinds(&self) -> &[ResidencyKind] {
        &[ResidencyKind::FullYearResident]
    }

    fn register_rules(&self, graph: &mut Graph) -> Result<(), t4a_graph::GraphError> {
        graph.register_input("ds.fds1.l1", "DS Line 1 text");
        graph.register_derived(t4a_graph::DerivedNodeDef::new(
            "ds.fds1.derived",
            "DS Derived",
            "echo l1",
            vec![],
            vec!["ds.fds1.l1".to_string()],
            |ctx| ctx.get("ds.fds1.l1").clone(),
        ))?;
        Ok(())
    }

    fn form_required(&self, form: &str, _graph: &Graph) -> Option<bool> {
        if form == "fds1" { Some(true) } else { None }
    }

    fn export_cover(&self, _graph: &Graph) -> Option<StateCover> {
        Some(StateCover {
            mailing_address: vec![
                "Demo State Tax Department".into(),
                "100 State St".into(),
                "Demoville DS 00001".into(),
            ],
            attachments: vec![
                "Attach DS W-2 to Form DS-1.".into(),
                "Sign Form DS-1 before mailing.".into(),
            ],
        })
    }
}

fn fixture_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

struct TempFormsRoot {
    path: PathBuf,
}

impl TempFormsRoot {
    fn setup() -> Self {
        let repo_root = fixture_path("");
        let path =
            std::env::temp_dir().join(format!("t4a_test_multi_state_{}", std::process::id()));
        let forms_2025 = path.join("forms/2025");
        let forms_official = path.join("forms/official/2025");
        std::fs::create_dir_all(&forms_2025).unwrap();
        std::fs::create_dir_all(&forms_official).unwrap();

        // Copy needed official forms
        for form_toml in [
            "f1040.fields.toml",
            "f1040v.fields.toml",
            "f540.fields.toml",
        ] {
            std::fs::copy(
                repo_root.join("forms/2025").join(form_toml),
                forms_2025.join(form_toml),
            )
            .unwrap();
        }
        for form_pdf in ["f1040.pdf", "f1040v.pdf", "f540.pdf"] {
            std::fs::copy(
                repo_root.join("forms/official/2025").join(form_pdf),
                forms_official.join(form_pdf),
            )
            .unwrap();
        }

        // Create synthetic field map for second state "ds"
        let fds1_map = r#"form = "fds1"
jurisdiction = "ds"
year = 2025
source = "ds.test.2025"
pdf = "forms/official/2025/fds1.pdf"
sequence = "00"
complete = false

[[fields]]
id = "ds.fds1.l1"
field = "topmostSubform[0].Page1[0].f1_5[0]"
kind = "text"
page = 1
rect = [51.4, 107.968, 294.45, 121.969]
pii = false
"#;
        std::fs::write(forms_2025.join("fds1.fields.toml"), fds1_map).unwrap();

        // Use f1040v.pdf as template for fds1.pdf
        std::fs::copy(
            repo_root.join("forms/official/2025/f1040v.pdf"),
            forms_official.join("fds1.pdf"),
        )
        .unwrap();

        Self { path }
    }
}

impl Drop for TempFormsRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

#[test]
fn second_state_prints_after_ca_with_cover_and_is_skipped_when_not_on_return() {
    let temp_root = TempFormsRoot::setup();
    let out_dir = std::env::temp_dir().join(format!("t4a_multi_test_out_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&out_dir);

    // 1. Both CA and DS on return: second state forms print after CA with DS cover
    {
        let mut session = Session::new();
        session.set_forms_root(temp_root.path.clone());
        session.register_state_module(Arc::new(TestSecondStateModule));

        let mut scenario = t4a_model::Scenario::from_file(fixture_path(
            "fixtures/synthetic/2025/ca-single-renter.toml",
        ))
        .unwrap();
        scenario.meta.jurisdictions = vec!["us".into(), "ca".into(), "ds".into()];
        scenario
            .facts
            .insert("ds.fds1.l1".into(), "Demo text value".into());
        session.load_scenario(&scenario).unwrap();

        let pdf_path = out_dir.join("ca_and_ds.pdf");
        let resp = session
            .export_pdf(ExportPdfRequest {
                path: pdf_path.to_str().unwrap().to_string(),
            })
            .unwrap();

        // Forms must include federal, California, and the second state in that order
        assert_eq!(resp.forms, vec!["f1040", "f1040v", "f540", "fds1"]);
        assert!(pdf_path.exists());

        // Verify PDF document pages and contents
        let doc = Document::load(&pdf_path).unwrap();
        // US: 1 cover + 2 f1040 + 2 f1040v = 5 pages
        // CA: 1 cover + 6 f540 = 7 pages
        // DS: 1 cover + 2 fds1 = 3 pages
        // Total = 15 pages
        assert_eq!(doc.get_pages().len(), 15);

        // Verify DS cover exists on page 13 (5 fed + 7 ca + 1 ds cover)
        let page_13_id = doc.get_pages().get(&13).copied().unwrap();
        let page_13_content = doc.get_page_content(page_13_id).unwrap();
        let content_str = String::from_utf8_lossy(&page_13_content);
        assert!(
            content_str.contains("Demo State Tax Department"),
            "Page 13 should contain DS cover mailing address"
        );
        assert!(
            content_str.contains("Attach DS W-2 to Form DS-1."),
            "Page 13 should contain DS cover attachment instructions"
        );

        let _ = std::fs::remove_file(&pdf_path);
    }

    // 2. DS NOT on return: second state form fds1 is skipped, only CA is exported
    {
        let mut session = Session::new();
        session.set_forms_root(temp_root.path.clone());
        session.register_state_module(Arc::new(TestSecondStateModule));

        let mut scenario = t4a_model::Scenario::from_file(fixture_path(
            "fixtures/synthetic/2025/ca-single-renter.toml",
        ))
        .unwrap();
        scenario.meta.jurisdictions = vec!["us".into(), "ca".into()];
        session.load_scenario(&scenario).unwrap();

        let pdf_path = out_dir.join("ca_only.pdf");
        let resp = session
            .export_pdf(ExportPdfRequest {
                path: pdf_path.to_str().unwrap().to_string(),
            })
            .unwrap();

        // DS is skipped because it is not on the return
        assert_eq!(resp.forms, vec!["f1040", "f1040v", "f540"]);
        assert!(!resp.forms.contains(&"fds1".to_string()));

        let doc = Document::load(&pdf_path).unwrap();
        // 5 fed + 7 ca = 12 pages
        assert_eq!(doc.get_pages().len(), 12);

        let _ = std::fs::remove_file(&pdf_path);
    }

    // 3. CA NOT on return: CA is skipped, second state form fds1 is printed after federal
    {
        let mut session = Session::new();
        session.set_forms_root(temp_root.path.clone());
        session.register_state_module(Arc::new(TestSecondStateModule));

        let mut scenario = t4a_model::Scenario::from_file(fixture_path(
            "fixtures/synthetic/2025/federal-single-standard.toml",
        ))
        .unwrap();
        scenario.meta.jurisdictions = vec!["us".into(), "ds".into()];
        session.load_scenario(&scenario).unwrap();

        let pdf_path = out_dir.join("ds_only.pdf");
        let resp = session
            .export_pdf(ExportPdfRequest {
                path: pdf_path.to_str().unwrap().to_string(),
            })
            .unwrap();

        // CA is skipped; DS is printed
        assert_eq!(resp.forms, vec!["f1040", "f1040v", "fds1"]);
        assert!(!resp.forms.contains(&"f540".to_string()));

        let doc = Document::load(&pdf_path).unwrap();
        // 5 fed + 3 ds = 8 pages
        assert_eq!(doc.get_pages().len(), 8);

        // DS cover is on page 6 (5 fed + 1 ds cover)
        let page_6_id = doc.get_pages().get(&6).copied().unwrap();
        let page_6_content = doc.get_page_content(page_6_id).unwrap();
        let content_str = String::from_utf8_lossy(&page_6_content);
        assert!(content_str.contains("Demo State Tax Department"));

        let _ = std::fs::remove_file(&pdf_path);
    }

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn test_ny_it201_form_view_title() {
    let mut session = Session::new();
    session
        .new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec!["ny".into()],
        })
        .unwrap();

    let form_view = session
        .get_form(GetFormRequest {
            form: "ny.it201".into(),
        })
        .unwrap();

    assert_eq!(
        form_view.title,
        "Form IT-201 — New York Resident Income Tax Return"
    );
    assert_eq!(form_view.form, "ny.it201");
    assert!(!form_view.lines.is_empty());
}

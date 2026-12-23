//! The CLI uses the same filing refusal policy as the desktop Session API.
use std::path::PathBuf;
use std::process::Command;

#[test]
fn pdf_refuses_partial_scenarios_without_overwriting_and_calculation_stays_available() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/synthetic/2025/federal-single-standard.toml");
    let base = t4a_model::Scenario::from_file(&fixture).unwrap();
    let temp = std::env::temp_dir();
    let input = temp.join(format!("t4a_cli_filing_{}.toml", std::process::id()));
    let output = temp.join(format!("t4a_cli_filing_{}.pdf", std::process::id()));
    for (case, id) in [(0, "us.schf.l34"), (1, "us.f8911"), (2, "us.unread_income")] {
        let mut sc = base.clone();
        if case == 1 {
            sc.meta.required_forms.push(id.into());
        } else {
            sc.facts
                .insert(id.into(), toml::Value::String("400".into()));
        }
        // Test-corpus expectations do not waive filing blockers.
        if case == 2 {
            sc.meta.recorded_only.push(id.into());
        } else {
            sc.meta.expected_unsupported.push(id.into());
        }
        std::fs::write(&input, toml::to_string(&sc).unwrap()).unwrap();
        std::fs::write(&output, b"existing destination").unwrap();
        let result = Command::new(env!("CARGO_BIN_EXE_t4a"))
            .arg("pdf")
            .arg(&input)
            .arg("--out")
            .arg(&output)
            .output()
            .unwrap();
        assert!(!result.status.success());
        let error = String::from_utf8(result.stderr).unwrap();
        assert!(
            error.contains("Filing export refused") && error.contains(id),
            "{error}"
        );
        assert_eq!(std::fs::read(&output).unwrap(), b"existing destination");
        let result = Command::new(env!("CARGO_BIN_EXE_t4a"))
            .arg("compute")
            .arg(&input)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(String::from_utf8_lossy(&result.stdout).contains("us.f1040.l11b"));
    }
    let result = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("pdf")
        .arg(fixture)
        .arg("--out")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(std::fs::read(&output).unwrap().starts_with(b"%PDF-"));
    std::fs::remove_file(input).unwrap();
    std::fs::remove_file(output).unwrap();
}

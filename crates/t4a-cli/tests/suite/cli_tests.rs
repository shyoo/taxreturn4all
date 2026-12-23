use std::path::PathBuf;
use std::process::Command;
use t4a_cli::{check_expected, compute_lines, explain_line, run_scenario};

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/synthetic/2025/federal-single-standard.toml")
}

#[test]
fn test_cli_library_run_scenario() {
    let p = fixture_path();
    let (scen, graph, diags) = run_scenario(&p).unwrap();

    assert_eq!(scen.meta.tax_year, 2025);
    assert!(diags.is_empty());

    let lines = compute_lines(&graph);
    assert_eq!(lines.get("us.f1040.l1a").unwrap(), "80000.00");
    assert_eq!(lines.get("us.f1040.l24").unwrap(), "9055.00");

    let mismatches = check_expected(&scen, &graph);
    assert!(mismatches.is_empty(), "Mismatches: {:?}", mismatches);

    let exp = explain_line(&graph, "us.f1040.l15").unwrap();
    assert_eq!(exp.formula, "max(0, us.f1040.l11b - us.f1040.l14)");
    assert_eq!(exp.value, Some("64250.00".to_string()));
}

#[test]
fn test_cli_mismatch_detected() {
    let p = fixture_path();
    let (mut scen, graph, _) = run_scenario(&p).unwrap();

    // Intentionally introduce an incorrect expectation
    scen.expected
        .insert("us.f1040.l1a".to_string(), "99999".to_string());
    let mismatches = check_expected(&scen, &graph);
    assert_eq!(mismatches.len(), 1);
    assert!(mismatches[0].contains("us.f1040.l1a"));
}

#[test]
fn test_cli_binary_execution() {
    let fixture = fixture_path();
    let bin_path = env!("CARGO_BIN_EXE_t4a");

    // 1. t4a compute <fixture>
    let output = Command::new(bin_path)
        .arg("compute")
        .arg(&fixture)
        .output()
        .expect("failed to run t4a compute");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("us.f1040.l1a = 80000.00"));

    // 2. t4a compute <fixture> --json
    let output = Command::new(bin_path)
        .arg("compute")
        .arg(&fixture)
        .arg("--json")
        .output()
        .expect("failed to run t4a compute --json");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        parsed["lines"]["us.f1040.l1a"].as_str().unwrap(),
        "80000.00"
    );

    // 3. t4a check <fixture>
    let output = Command::new(bin_path)
        .arg("check")
        .arg(&fixture)
        .output()
        .expect("failed to run t4a check");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("OK: all 5 expected lines matched"));

    // 4. t4a explain <fixture> us.f1040.l15
    let output = Command::new(bin_path)
        .arg("explain")
        .arg(&fixture)
        .arg("us.f1040.l15")
        .output()
        .expect("failed to run t4a explain");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("Formula:  max(0, us.f1040.l11b - us.f1040.l14)"));
    assert!(stdout.contains("Value:    64250.00"));
}

#[test]
fn check_refuses_unsupported_inputs_even_when_expected_lines_match() {
    let mut scenario = std::fs::read_to_string(fixture_path()).unwrap();
    scenario = scenario.replace("[facts]", "[facts]\n\"us.schf.l34\" = \"0.00\"");
    let path = std::env::temp_dir().join(format!("t4a-unsupported-{}.toml", std::process::id()));
    std::fs::write(&path, scenario).unwrap();
    let (scenario, g, diagnostics) = run_scenario(&path).unwrap();
    assert!(check_expected(&scenario, &g).is_empty());
    assert!(
        diagnostics
            .iter()
            .any(|d| d.severity == t4a_graph::Severity::Unsupported)
    );
    let result = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("check")
        .arg(&path)
        .output()
        .unwrap();
    std::fs::remove_file(path).unwrap();
    assert!(!result.status.success());
}

#[test]
fn california_joint_fixtures_compute_check_and_explain() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic/2025");
    for name in [
        "ca-single-renter",
        "ca-mfj-exemption-phaseout",
        "ca-hsa-nonconformity",
        "ca-caleitc-young-child",
        "ca-behavioral-health-million",
        "ca-itemized-differences",
    ] {
        let path = root.join(format!("{name}.toml"));
        let (scenario, graph, diagnostics) = run_scenario(&path).unwrap();
        let mismatches = check_expected(&scenario, &graph);
        assert!(mismatches.is_empty(), "{name}: {mismatches:?}");
        assert!(
            diagnostics.iter().all(|d| !matches!(
                d.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )),
            "{name}: {diagnostics:?}"
        );
        let explanation = explain_line(&graph, "ca.f540.l19").unwrap();
        assert!(!explanation.citations.is_empty());
        let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
            .arg("check")
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn california_binary_compute_and_explain() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/synthetic/2025/ca-single-renter.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("compute")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();
    assert!(output.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["lines"]["ca.f540.l17"], "40000.00");
    assert_eq!(parsed["lines"]["us.f1040.l11a"], "40000.00");
    let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("explain")
        .arg(&path)
        .arg("ca.f540.l19")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("34294.00"));
    assert!(stdout.contains("FTB"));
}

#[test]
fn test_cli_extract_command() {
    let bin_path = env!("CARGO_BIN_EXE_t4a");
    let pdf_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../forms/official/2025/f1040.pdf");
    let temp_dir = std::env::temp_dir();
    let safe_json = temp_dir.join(format!("t4a-cli-extract-{}.json", std::process::id()));
    let safe_scenario = temp_dir.join(format!("t4a-cli-extract-{}.toml", std::process::id()));

    // 1. Safe JSON extraction
    let output = Command::new(bin_path)
        .arg("extract")
        .arg(&pdf_path)
        .arg("--out")
        .arg(&safe_json)
        .output()
        .expect("failed to run t4a extract");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(safe_json.exists());
    let json_content = std::fs::read_to_string(&safe_json).unwrap();
    assert!(json_content.contains("\"tax_year\": 2025"));
    assert!(json_content.contains("\"pages_recognised\": 2"));
    let _ = std::fs::remove_file(&safe_json);

    // 2. Safe Scenario extraction
    let output = Command::new(bin_path)
        .arg("extract")
        .arg(&pdf_path)
        .arg("--out")
        .arg(&safe_scenario)
        .arg("--as-scenario")
        .output()
        .expect("failed to run t4a extract --as-scenario");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(safe_scenario.exists());
    let toml_content = std::fs::read_to_string(&safe_scenario).unwrap();
    assert!(toml_content.contains("[expected]"));
    assert!(toml_content.contains("tax_year = 2025"));
    let _ = std::fs::remove_file(&safe_scenario);

    // 3. Refusal to write inside repository working tree
    let forbidden =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/cli_forbidden.json");
    let output = Command::new(bin_path)
        .arg("extract")
        .arg(&pdf_path)
        .arg("--out")
        .arg(&forbidden)
        .output()
        .expect("failed to run t4a extract");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("refusing to write output inside repository working tree"));
}

#[test]
fn ty2026_phase7_ca540nr_ny_it203_y203_mctmt_cli_checks() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bin = env!("CARGO_BIN_EXE_t4a");

    for fixture_rel in [
        "fixtures/synthetic/2026/fed-2026-f2555-feie.toml",
        "fixtures/synthetic/2026/fed-2026-f8995a-qbi.toml",
        "fixtures/synthetic/2026/ny-ca-2026-phase3-y203-mctmt.toml",
    ] {
        let fixture = root.join(fixture_rel);
        let check_out = Command::new(bin)
            .arg("check")
            .arg(&fixture)
            .output()
            .unwrap();
        assert!(
            check_out.status.success(),
            "{fixture_rel}: {}{}",
            String::from_utf8_lossy(&check_out.stdout),
            String::from_utf8_lossy(&check_out.stderr)
        );
    }

    let phase7 = root.join("fixtures/synthetic/2026/fed-2026-f2555-feie.toml");
    let comp = Command::new(bin)
        .arg("compute")
        .arg(&phase7)
        .arg("--json")
        .output()
        .unwrap();
    assert!(comp.status.success());
    let parsed: serde_json::Value = serde_json::from_slice(&comp.stdout).unwrap();
    assert_eq!(parsed["lines"]["us.f2555.l45"], "141636.00");
    assert_eq!(parsed["lines"]["us.f1040.l16"], "543.00");

    let phase3_states = root.join("fixtures/synthetic/2026/ny-ca-2026-phase3-y203-mctmt.toml");
    for (line_id, needle) in [
        ("ca.f540nr.l35", "CA"),
        ("ny.it203.l53", "65.00"),
        ("ny.it203.l52f", "1200.00"),
    ] {
        let exp = Command::new(bin)
            .arg("explain")
            .arg(&phase3_states)
            .arg(line_id)
            .output()
            .unwrap();
        assert!(exp.status.success(), "explain {line_id}");
        let stdout = String::from_utf8_lossy(&exp.stdout);
        assert!(stdout.contains(needle), "{line_id}: {stdout}");
    }
}

#[test]
fn cli_amend_command_computes_1040x_and_exports_pdf() {
    use std::collections::BTreeMap;
    use t4a_session::{
        AddDocumentRequest, NewReturnRequest, SaveReturnRequest, Session, SetFactRequest,
    };

    let tmp = std::env::temp_dir().join(format!("t4a_cli_amend_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let orig_path = tmp.join("orig.t4a");
    let amend_path = tmp.join("amend.t4a");
    let pdf_path = tmp.join("f1040x_out.pdf");

    let build = |with_ira: bool, dest: &std::path::Path| {
        let mut s = Session::new();
        s.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            (
                "us.taxpayer.dob",
                serde_json::json!({ "date": "1985-06-15" }),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("id.taxpayer.name.first", serde_json::json!("Alex")),
            ("id.taxpayer.name.last", serde_json::json!("Parker")),
            (
                "id.taxpayer.ssn",
                serde_json::json!("900-00-0001"), // pii-ok: synthetic test SSN
            ),
        ] {
            s.set_fact(SetFactRequest {
                id: id.into(),
                value: Some(value),
            })
            .unwrap();
        }
        s.add_document(AddDocumentRequest {
            kind: "w2".into(),
            owner: "taxpayer".into(),
            boxes: BTreeMap::from([
                ("1".into(), "75000.00".into()),
                ("2".into(), "8000.00".into()),
            ]),
        })
        .unwrap();
        if with_ira {
            s.set_fact(SetFactRequest {
                id: "us.ira_contributions.taxpayer".into(),
                value: Some(serde_json::json!("7000.00")),
            })
            .unwrap();
        }
        s.save_return(SaveReturnRequest {
            path: dest.display().to_string(),
            passphrase: Some("pw-orig".into()),
        })
        .unwrap();
    };
    build(false, &orig_path);
    build(true, &amend_path);

    let bin = env!("CARGO_BIN_EXE_t4a");
    let out = Command::new(bin)
        .args([
            "amend",
            "--original",
            &orig_path.display().to_string(),
            "--amended",
            &amend_path.display().to_string(),
            "--original-passphrase",
            "pw-orig",
            "--amended-passphrase",
            "pw-orig",
            "--explanation",
            "Added forgotten Traditional IRA contribution.",
            "--output-pdf",
            &pdf_path.display().to_string(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(parsed["refund"], "1540.00");
    assert_eq!(parsed["export_ready"], true);
    assert!(pdf_path.exists());
    let pdf_bytes = std::fs::read(&pdf_path).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    let _ = std::fs::remove_dir_all(&tmp);
}

//! `t4a fbar`: the FBAR worksheet for a synthetic scenario (research/specs/2025/us/fbar.md).
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn scenario() -> PathBuf {
    root().join("fixtures/synthetic/2025/fbar-korea-accounts.toml")
}
fn identity() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fbar-korea-identity.toml")
}

#[test]
fn fbar_markdown_lists_every_item_per_filer_and_says_to_file_separately() {
    let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("fbar")
        .arg(scenario())
        .arg("--identity")
        .arg(identity())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    // FinCEN FBAR instructions (v1.4) p.8 and i1040sb (2025) p.3: filed separately, never
    // attached to the return; this program does not file it.
    assert!(text.contains("**File this separately.**"), "{text}");
    assert!(text.contains("BSA E-Filing System"));
    assert!(text.contains("does not file, sign or submit it"));
    // Due April 15, 2026 with the automatic extension to October 15, 2026 (FinCEN p.8;
    // P.L. 114-41 sec. 2006(b)(11)).
    assert!(text.contains("Due 2026-04-15; automatic extension to 2026-10-15"));
    // Taxpayer: aggregate $20,317 > $10,000 (FinCEN p.4); spouse: $5,542, no FBAR.
    assert!(text.contains("## Taxpayer: FBAR required"));
    assert!(text.contains("$20,317.00"));
    assert!(text.contains("## Spouse: FBAR not required"));
    // Every account of the required filer is listed, including the two under $10,000.
    for value in ["| 13853 |", "| 3464 |", "| 3000 |"] {
        assert!(text.contains(value), "{value} missing:\n{text}");
    }
    // Item 15 conversion at the Treasury rate for 2025-12-31, rounded up (FinCEN p.10).
    assert!(text.contains("20000000.00 Korea-Won / 1443.75 Korea-Won per U.S. dollar"));
    assert!(text.contains("rounded up to the next whole dollar"));
    // Items 16-23 from facts and the fictitious identity file.
    assert!(text.contains("| 16. Type of account | Securities |"));
    assert!(text.contains("Synthetic Example Savings Bank"));
    assert!(text.contains("SYNTHACCT0000001"));
    assert!(text.contains("| 23. Country (two-letter code) | KR |"));
    // Account 2 has no address in the identity file: shown as not entered, never invented.
    assert!(text.contains("(not entered: `id.foreign_account.1.institution.address`"));
    assert!(!text.contains("## Unresolved"), "{text}");
}

#[test]
fn fbar_json_is_machine_readable() {
    let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("fbar")
        .arg(scenario())
        .arg("--json")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let w = &v["worksheet"];
    assert_eq!(w["due_date"], "2026-04-15");
    assert_eq!(w["extended_due_date"], "2026-10-15");
    let filers = w["filers"].as_array().unwrap();
    assert_eq!(filers.len(), 2);
    assert_eq!(filers[0]["person"], "taxpayer");
    assert_eq!(filers[0]["required"], true);
    assert_eq!(filers[0]["accounts"].as_array().unwrap().len(), 3);
    assert_eq!(filers[0]["accounts"][0]["part"], "II");
    assert_eq!(filers[0]["accounts"][0]["item15_max_value_usd"], "13853.00");
    assert_eq!(filers[0]["accounts"][0]["exchange_rate"], "1443.75");
    // Without --identity, items 17-22 are null rather than guessed.
    assert!(filers[0]["accounts"][0]["identity"]["number"].is_null());
    assert_eq!(filers[1]["person"], "spouse");
    assert_eq!(filers[1]["required"], false);
    assert!(v["unresolved"].as_array().unwrap().is_empty());
}

#[test]
fn fbar_scenario_passes_check() {
    let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("check")
        .arg(scenario())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn fbar_2026_usd_worksheet_and_check_succeed() {
    let path = root().join("fixtures/synthetic/2026/fbar-usd-accounts.toml");
    let check_out = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("check")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        check_out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&check_out.stdout),
        String::from_utf8_lossy(&check_out.stderr)
    );

    let md_out = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("fbar")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        md_out.status.success(),
        "{}",
        String::from_utf8_lossy(&md_out.stderr)
    );
    let md = String::from_utf8(md_out.stdout).unwrap();
    assert!(md.contains("calendar year 2026"), "{md}");
    assert!(
        md.contains("Due 2027-04-15; automatic extension to 2027-10-15"),
        "{md}"
    );
    assert!(md.contains("## Taxpayer: FBAR required"), "{md}");
    assert!(md.contains("$16,601.00"), "{md}");
    assert!(md.contains("| 14500 |"), "{md}");
    assert!(md.contains("| 2101 |"), "{md}");
    assert!(!md.contains("## Unresolved"), "{md}");

    let json_out = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("fbar")
        .arg(&path)
        .arg("--json")
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&json_out.stdout).unwrap();
    let w = &v["worksheet"];
    assert_eq!(w["calendar_year"], 2026);
    assert_eq!(w["due_date"], "2027-04-15");
    assert_eq!(w["extended_due_date"], "2027-10-15");
    assert_eq!(w["filers"][0]["person"], "taxpayer");
    assert_eq!(w["filers"][0]["required"], true);
    assert_eq!(w["filers"][0]["aggregate_max_value_usd"], "16601.00");
    assert!(v["unresolved"].as_array().unwrap().is_empty());
}

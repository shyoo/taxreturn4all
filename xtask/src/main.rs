//! `cargo xtask <task>` — repository maintenance.
//!
//! Tasks:
//! - `pii-scan [--staged]` — fail if tracked (or staged) content looks like taxpayer PII.
//! - `fetch-sources [--update] [--filter <substr>]` — validate `research/sources/*.toml`,
//!   download matching entries into `T4A_CACHE_DIR` (or `research/cache/`), and verify SHA-256
//!   (`--update` records hashes for new entries).
//! - `pdf-fields <pdf>` — dump every AcroForm field (name, type, page, rectangle) to help mapping.
//! - `pdf-migrate-batch [--year 2026]` — audit prior-year `.fields.toml` maps against cached draft PDFs.
//! - `coverage-report [--json]` — print a coverage scorecard across `us` and all 52 sub-federal jurisdictions.
//! - `verify-formal [--z3] [--tla] [--lean] [--all]` — run Z3 proofs, TLA+ TLC model checks, and Lean 4 checks.
//! - `import-aeneas [--from-dir <dir>] [--run-id <id>]` — import Aeneas-generated Lean 4 files into `formal/aeneas/`.
//! - `formal-coverage [--json]` — print formal verification coverage and TCB summary.
//! - `test-fast [--jobs N]` — run all workspace test binaries in parallel while preserving intra-binary `OnceLock` caches.
//! - `verify-landing [--jobs N]` — run `fmt`, `pii-scan`, `clippy`, `test-fast`, and Playwright E2E end-to-end.

use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::OnceLock;

mod coverage;
mod formal;
mod landing;
mod pdf;
mod pii;
mod sources;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("pii-scan") => pii::run(args.iter().any(|a| a == "--staged")),
        Some("fetch-sources") => match parse_fetch_sources_args(&args[1..]) {
            Ok((update, filter)) => sources::run(update, filter.as_deref()),
            Err(msg) => {
                eprintln!("{msg}");
                eprintln!("usage: cargo xtask fetch-sources [--update] [--filter <substr>]");
                ExitCode::FAILURE
            }
        },
        Some("pdf-fields") => pdf::run(args.get(1)),
        Some("pdf-migrate") => pdf::run_migrate(&args[1..]),
        Some("pdf-migrate-batch") => pdf::run_migrate_batch(&args[1..]),
        Some("coverage-report") => coverage::run(&args[1..]),
        Some("verify-formal") => formal::run(&args[1..]),
        Some("import-aeneas") => formal::run_import_aeneas(&args[1..]),
        Some("formal-coverage") => formal::run_formal_coverage(&args[1..]),
        Some("test-fast") => landing::run_test_fast(&args[1..]),
        Some("verify-landing") => landing::run_verify_landing(&args[1..]),
        _ => {
            eprintln!(
                "usage: cargo xtask pii-scan [--staged] | fetch-sources [--update] [--filter <substr>] | pdf-fields <pdf> | pdf-migrate <old-map.fields.toml> <new-blank.pdf> [--year 2026] [--source <id>] [--pdf <filename>] [--write <out.fields.toml>] [--json] | pdf-migrate-batch [--year 2026] [--from-year 2025] [--cache-dir <dir>] [--json] | coverage-report [--json] | verify-formal [--z3] [--tla] [--lean] [--all] | import-aeneas [--from-dir <dir>] [--run-id <id>] | formal-coverage [--json] | test-fast [--jobs N] | verify-landing [--jobs N]"
            );
            ExitCode::FAILURE
        }
    }
}

fn parse_fetch_sources_args(args: &[String]) -> Result<(bool, Option<String>), String> {
    let mut update = false;
    let mut filter: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--update" {
            update = true;
        } else if arg == "--filter" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "fetch-sources: --filter requires a value".to_string())?;
            filter = Some(val.clone());
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--filter=") {
            if val.is_empty() {
                return Err("fetch-sources: --filter= requires a non-empty value".to_string());
            }
            filter = Some(val.to_string());
        } else {
            return Err(format!("fetch-sources: unknown argument {arg:?}"));
        }
        i += 1;
    }
    Ok((update, filter))
}

pub(crate) fn repo_root() -> PathBuf {
    static REPO_ROOT: OnceLock<PathBuf> = OnceLock::new();
    REPO_ROOT
        .get_or_init(|| {
            let out = Command::new("git")
                .args(["rev-parse", "--show-toplevel"])
                .output()
                .expect("git must be on PATH");
            PathBuf::from(String::from_utf8_lossy(&out.stdout).trim())
        })
        .clone()
}

pub(crate) fn git(args: &[&str]) -> Vec<u8> {
    let out = Command::new("git")
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("git must be on PATH");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

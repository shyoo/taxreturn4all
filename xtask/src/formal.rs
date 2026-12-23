//! Formal verification runner (`cargo xtask verify-formal`).
//!
//! Orchestrates Z3 SMT proofs, TLA+ TLC model checking, and Lean 4 executable
//! golden-vector parity checks.

use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use crate::repo_root;

const TLA2TOOLS_URL: &str =
    "https://github.com/tlaplus/tlaplus/releases/latest/download/tla2tools.jar";

#[derive(Debug, Default, Clone, Copy)]
struct FormalTargets {
    z3: bool,
    tla: bool,
    lean: bool,
}

impl FormalTargets {
    fn all() -> Self {
        Self {
            z3: true,
            tla: true,
            lean: true,
        }
    }

    fn any(self) -> bool {
        self.z3 || self.tla || self.lean
    }
}

pub fn run(args: &[String]) -> ExitCode {
    let mut targets = FormalTargets::default();
    for arg in args {
        match arg.as_str() {
            "--z3" => targets.z3 = true,
            "--tla" => targets.tla = true,
            "--lean" => targets.lean = true,
            "--all" => targets = FormalTargets::all(),
            other => {
                eprintln!("verify-formal: unknown argument {other:?}");
                eprintln!("usage: cargo xtask verify-formal [--z3] [--tla] [--lean] [--all]");
                return ExitCode::FAILURE;
            }
        }
    }
    if !targets.any() {
        targets = FormalTargets::all();
    }

    let root = repo_root();

    if targets.z3
        && let Err(msg) = run_z3(&root)
    {
        eprintln!("verify-formal --z3 failed: {msg}");
        return ExitCode::FAILURE;
    }
    if targets.tla
        && let Err(msg) = run_tla(&root)
    {
        eprintln!("verify-formal --tla failed: {msg}");
        return ExitCode::FAILURE;
    }
    if targets.lean
        && let Err(msg) = run_lean(&root)
    {
        eprintln!("verify-formal --lean failed: {msg}");
        return ExitCode::FAILURE;
    }

    println!("All selected formal verification checks passed.");
    ExitCode::SUCCESS
}

fn run_z3(root: &Path) -> Result<(), String> {
    let python = find_python()?;
    let scripts = [
        "formal/z3/verify_money.py",
        "formal/z3/verify_brackets.py",
        "formal/z3/verify_invariants.py",
    ];
    for script in scripts {
        println!("==> Running {script}...");
        let status = Command::new(&python)
            .arg(script)
            .current_dir(root)
            .status()
            .map_err(|e| format!("failed to execute {python} {script}: {e}"))?;
        if !status.success() {
            return Err(format!("{script} exited with {status}"));
        }
    }
    Ok(())
}

fn find_python() -> Result<String, String> {
    for candidate in ["python", "python3"] {
        if let Ok(out) = Command::new(candidate).arg("--version").output()
            && out.status.success()
        {
            return Ok(candidate.to_string());
        }
    }
    Err("neither `python` nor `python3` was found on PATH".to_string())
}

fn run_tla(root: &Path) -> Result<(), String> {
    let jar = ensure_tla2tools_jar(root)?;
    let tla_dir = root.join("formal/tla");
    let specs = [
        ("FactGraph.cfg", "FactGraph.tla"),
        ("SessionSafety.cfg", "SessionSafety.tla"),
    ];
    for (cfg, spec) in specs {
        println!("==> Running TLC on {spec} ({cfg})...");
        let status = Command::new("java")
            .arg("-cp")
            .arg(&jar)
            .args([
                "tlc2.TLC", "-workers", "auto", "-metadir", "states", "-cleanup", "-config", cfg,
                spec,
            ])
            .current_dir(&tla_dir)
            .status()
            .map_err(|e| format!("failed to run java TLC on {spec}: {e}"))?;
        if !status.success() {
            return Err(format!("TLC failed on {spec} with {status}"));
        }
    }
    Ok(())
}

fn ensure_tla2tools_jar(root: &Path) -> Result<PathBuf, String> {
    let cache_jar = root.join("formal/.cache/tla2tools.jar");
    if cache_jar.is_file() {
        return Ok(cache_jar);
    }

    if let Some(parent) = cache_jar.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
    }

    println!(
        "==> Downloading tla2tools.jar to {}...",
        cache_jar.display()
    );
    let agent = ureq::Agent::config_builder()
        .user_agent(concat!("taxreturn4all/", env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    let response = agent
        .get(TLA2TOOLS_URL)
        .call()
        .map_err(|e| format!("failed to download {TLA2TOOLS_URL}: {e}"))?;

    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| format!("failed to read tla2tools.jar response body: {e}"))?;

    let tmp_jar = cache_jar.with_extension("jar.tmp");
    fs::write(&tmp_jar, &bytes)
        .map_err(|e| format!("failed to write {}: {e}", tmp_jar.display()))?;
    fs::rename(&tmp_jar, &cache_jar)
        .map_err(|e| format!("failed to move {} into place: {e}", tmp_jar.display()))?;

    Ok(cache_jar)
}

fn run_lean(root: &Path) -> Result<(), String> {
    let lean_dir = root.join("formal/lean");
    let path_env = build_elan_path();

    println!("==> Running `lake build` in formal/lean/...");
    let mut build_cmd = Command::new("lake");
    build_cmd.arg("build").current_dir(&lean_dir);
    if let Some(ref p) = path_env {
        build_cmd.env("PATH", p);
    }
    let status = build_cmd
        .status()
        .map_err(|e| format!("failed to run `lake build`: {e}"))?;
    if !status.success() {
        return Err(format!("`lake build` exited with {status}"));
    }

    println!("==> Running `lake exe t4a-vectors` and checking golden JSON...");
    let mut exe_cmd = Command::new("lake");
    exe_cmd.args(["exe", "t4a-vectors"]).current_dir(&lean_dir);
    if let Some(ref p) = path_env {
        exe_cmd.env("PATH", p);
    }
    let output = exe_cmd
        .output()
        .map_err(|e| format!("failed to run `lake exe t4a-vectors`: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "`lake exe t4a-vectors` exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let live_raw = String::from_utf8(output.stdout)
        .map_err(|e| format!("`lake exe t4a-vectors` produced invalid UTF-8: {e}"))?;
    let golden_path = root.join("crates/t4a-testkit/tests/lean_vectors.json");
    let golden_raw = fs::read_to_string(&golden_path)
        .map_err(|e| format!("failed to read {}: {e}", golden_path.display()))?;

    let live_norm = live_raw.replace("\r\n", "\n");
    let golden_norm = golden_raw.replace("\r\n", "\n");
    if live_norm.trim() != golden_norm.trim() {
        return Err(format!(
            "live `lake exe t4a-vectors` output differs from {}",
            golden_path.display()
        ));
    }

    let live_json: serde_json::Value =
        serde_json::from_str(&live_norm).map_err(|e| format!("invalid live JSON: {e}"))?;
    let golden_json: serde_json::Value =
        serde_json::from_str(&golden_norm).map_err(|e| format!("invalid golden JSON: {e}"))?;
    if live_json != golden_json {
        return Err("parsed JSON mismatch between live Lean output and golden vectors".to_string());
    }

    println!("  [PASS] Lean 4 build & golden vector parity verified.");
    Ok(())
}

fn build_elan_path() -> Option<OsString> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let elan_bin = PathBuf::from(home).join(".elan").join("bin");
    if !elan_bin.is_dir() {
        return None;
    }
    let current = std::env::var_os("PATH").unwrap_or_default();
    let mut joined = OsString::from(elan_bin.as_os_str());
    if !current.is_empty() {
        joined.push(if cfg!(windows) { ";" } else { ":" });
        joined.push(current);
    }
    Some(joined)
}

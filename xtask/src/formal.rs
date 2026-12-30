//! Formal verification runner (`cargo xtask verify-formal`, `cargo xtask import-aeneas`).
//!
//! Orchestrates Z3 SMT proofs, TLA+ TLC model checking, Lean 4 executable
//! golden-vector parity checks, and importing Aeneas-generated Lean 4 code.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde::Serialize;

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
        "formal/z3/verify_phaseouts.py",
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
    let all_params = "formal/z3/verify_all_params.py";
    if root.join(all_params).is_file() {
        println!("==> Running {all_params}...");
        let status = Command::new(&python)
            .arg(all_params)
            .current_dir(root)
            .status()
            .map_err(|e| format!("failed to execute {python} {all_params}: {e}"))?;
        if !status.success() {
            return Err(format!("{all_params} exited with {status}"));
        }
    }
    Ok(())
}

fn find_java_from_home(java_home: Option<&OsStr>) -> PathBuf {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    if let Some(home) = java_home
        && !home.is_empty()
    {
        let candidate = PathBuf::from(home).join("bin").join(exe);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("java")
}

fn find_java() -> PathBuf {
    find_java_from_home(std::env::var_os("JAVA_HOME").as_deref())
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
    let java = find_java();
    let tla_dir = root.join("formal/tla");
    let specs = [
        ("FactGraph.cfg", "FactGraph.tla"),
        ("SessionSafety.cfg", "SessionSafety.tla"),
    ];
    for (cfg, spec) in specs {
        println!("==> Running TLC on {spec} ({cfg})...");
        let status = Command::new(&java)
            .arg("-cp")
            .arg(&jar)
            .args([
                "tlc2.TLC", "-workers", "auto", "-metadir", "states", "-cleanup", "-config", cfg,
                spec,
            ])
            .current_dir(&tla_dir)
            .status()
            .map_err(|e| format!("failed to run {} TLC on {spec}: {e}", java.display()))?;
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

    println!("==> Checking formal/lean (and formal/aeneas if present) for sorry/admit/axiom...");
    verify_lean_no_sorry_or_axiom(root)?;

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

    let aeneas_dir = root.join("formal/aeneas");
    if aeneas_dir.join("lakefile.toml").is_file() {
        ensure_aeneas_cache(&aeneas_dir, path_env.as_deref())?;
        println!("==> Running `lake build` in formal/aeneas/...");
        run_lake_build(&aeneas_dir, path_env.as_deref())?;
        println!("  [PASS] Aeneas Lean 4 package built.");
    }
    Ok(())
}

fn ensure_aeneas_cache(aeneas_dir: &Path, path_env: Option<&OsStr>) -> Result<(), String> {
    let manifest_uses_mathlib = fs::read_to_string(aeneas_dir.join("lake-manifest.json"))
        .is_ok_and(|s| s.contains("\"mathlib\""));
    let lakefile_uses_aeneas =
        fs::read_to_string(aeneas_dir.join("lakefile.toml")).is_ok_and(|s| s.contains("aeneas"));
    if !manifest_uses_mathlib && !lakefile_uses_aeneas {
        return Ok(());
    }
    let mathlib_build = aeneas_dir.join(".lake/packages/mathlib/.lake/build");
    if mathlib_build.is_dir() {
        return Ok(());
    }
    println!("==> Running `lake exe cache get` in formal/aeneas/...");
    let mut cmd = Command::new("lake");
    cmd.args(["exe", "cache", "get"]).current_dir(aeneas_dir);
    if let Some(p) = path_env {
        cmd.env("PATH", p);
    }
    let status = cmd.status().map_err(|e| {
        format!(
            "failed to run `lake exe cache get` in {}: {e}",
            aeneas_dir.display()
        )
    })?;
    if !status.success() {
        return Err(format!(
            "`lake exe cache get` in {} exited with {status} (refusing to compile Mathlib4 from source)",
            aeneas_dir.display()
        ));
    }
    Ok(())
}

fn run_lake_build(dir: &Path, path_env: Option<&OsStr>) -> Result<(), String> {
    let mut build_cmd = Command::new("lake");
    build_cmd.arg("build").current_dir(dir);
    if let Some(p) = path_env {
        build_cmd.env("PATH", p);
    }
    let status = build_cmd
        .status()
        .map_err(|e| format!("failed to run `lake build` in {}: {e}", dir.display()))?;
    if !status.success() {
        return Err(format!(
            "`lake build` in {} exited with {status}",
            dir.display()
        ));
    }
    Ok(())
}

fn lake_is_available(path_env: Option<&OsStr>) -> bool {
    let mut cmd = Command::new("lake");
    cmd.arg("--version");
    if let Some(p) = path_env {
        cmd.env("PATH", p);
    }
    cmd.output().is_ok_and(|out| out.status.success())
}

const DEFAULT_AENEAS_LAKEFILE: &str = "\
name = \"t4a-aeneas\"
version = \"0.1.0\"
defaultTargets = [\"T4aMoneyCore\", \"T4AAeneas\"]

[[require]]
name = \"aeneas\"
git = \"https://github.com/AeneasVerif/aeneas.git\"
rev = \"b8ec57b5a8512e6d1a9dead60da7dca591be77ab\"
subDir = \"backends/lean\"

[[lean_lib]]
name = \"T4aMoneyCore\"
srcDir = \"generated/t4a_money_core\"

[[lean_lib]]
name = \"T4AAeneas\"
";

const DEFAULT_AENEAS_ROOT_LEAN: &str = "\
-- Aeneas-extracted Lean 4 root module for Tax Return 4 All.
-- Generated modules imported from CI live under `generated/`.
";

#[derive(Debug, PartialEq, Eq)]
struct ImportAeneasSummary {
    lean_files_copied: usize,
    copied_toolchain: bool,
    scaffolded_lakefile: bool,
    scaffolded_root_module: bool,
}

#[derive(Debug, PartialEq, Eq)]
struct ImportAeneasArgs {
    from_dir: Option<PathBuf>,
    run_id: Option<String>,
    crates: Vec<String>,
}

fn parse_import_aeneas_args(args: &[String]) -> Result<ImportAeneasArgs, String> {
    let mut from_dir: Option<PathBuf> = None;
    let mut run_id: Option<String> = None;
    let mut crates: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--from-dir" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "import-aeneas: --from-dir requires a path".to_string())?;
            from_dir = Some(PathBuf::from(val));
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--from-dir=") {
            if val.is_empty() {
                return Err("import-aeneas: --from-dir= requires a non-empty path".to_string());
            }
            from_dir = Some(PathBuf::from(val));
        } else if arg == "--run-id" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "import-aeneas: --run-id requires a value".to_string())?;
            run_id = Some(val.clone());
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--run-id=") {
            if val.is_empty() {
                return Err("import-aeneas: --run-id= requires a non-empty value".to_string());
            }
            run_id = Some(val.to_string());
        } else if arg == "--crate" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "import-aeneas: --crate requires a crate name".to_string())?;
            validate_crate_arg(val)?;
            crates.push(val.clone());
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--crate=") {
            validate_crate_arg(val)?;
            crates.push(val.to_string());
        } else {
            return Err(format!("import-aeneas: unknown argument {arg:?}"));
        }
        i += 1;
    }
    if from_dir.is_some() && run_id.is_some() {
        return Err("import-aeneas: pass either --from-dir or --run-id, not both".to_string());
    }
    Ok(ImportAeneasArgs {
        from_dir,
        run_id,
        crates,
    })
}

fn validate_crate_arg(val: &str) -> Result<(), String> {
    if val.is_empty() || val == "." || val == ".." || val.contains('/') || val.contains('\\') {
        return Err(format!("import-aeneas: invalid --crate name {val:?}"));
    }
    Ok(())
}

fn download_aeneas_artifact(run_id: Option<&str>, dest_dir: &Path) -> Result<String, String> {
    let resolved_id = match run_id {
        Some(id) => id.to_string(),
        None => {
            let out = Command::new("gh")
                .args([
                    "run",
                    "list",
                    "--workflow",
                    "aeneas.yml",
                    "--status",
                    "success",
                    "--limit",
                    "1",
                    "--json",
                    "databaseId",
                    "--jq",
                    ".[0].databaseId",
                ])
                .output()
                .map_err(|e| format!("failed to run `gh run list`: {e}"))?;
            if !out.status.success() {
                return Err(format!(
                    "`gh run list` exited with {}: {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if id.is_empty() || id == "null" {
                return Err("no successful `aeneas.yml` workflow run found via `gh`".to_string());
            }
            id
        }
    };

    fs::create_dir_all(dest_dir)
        .map_err(|e| format!("failed to create {}: {e}", dest_dir.display()))?;

    println!("==> Downloading aeneas-lean-generated from run {resolved_id}...");
    let status = Command::new("gh")
        .args([
            "run",
            "download",
            &resolved_id,
            "-n",
            "aeneas-lean-generated",
            "-D",
        ])
        .arg(dest_dir)
        .status()
        .map_err(|e| format!("failed to run `gh run download`: {e}"))?;
    if !status.success() {
        return Err(format!(
            "`gh run download` for run {resolved_id} exited with {status}"
        ));
    }
    Ok(resolved_id)
}

fn import_aeneas_from_dir(
    root: &Path,
    src_dir: &Path,
    crates: &[String],
) -> Result<ImportAeneasSummary, String> {
    if !src_dir.is_dir() {
        return Err(format!(
            "artifact directory does not exist: {}",
            src_dir.display()
        ));
    }

    let mut lean_files = Vec::new();
    collect_files_with_ext(src_dir, "lean", ".lake", &mut lean_files);
    if !crates.is_empty() {
        let allowed: BTreeSet<&str> = crates.iter().map(String::as_str).collect();
        lean_files.retain(|p| {
            p.strip_prefix(src_dir)
                .ok()
                .and_then(|rel| rel.components().next())
                .and_then(|c| c.as_os_str().to_str())
                .is_some_and(|top| allowed.contains(top))
        });
    }
    lean_files.sort();
    if lean_files.is_empty() {
        return if crates.is_empty() {
            Err(format!(
                "no .lean files found in artifact directory {}",
                src_dir.display()
            ))
        } else {
            Err(format!(
                "no .lean files found for crate(s) [{}] in artifact directory {}",
                crates.join(", "),
                src_dir.display()
            ))
        };
    }

    let aeneas_dir = root.join("formal/aeneas");
    let generated_dir = aeneas_dir.join("generated");
    if crates.is_empty() {
        if generated_dir.exists() {
            fs::remove_dir_all(&generated_dir).map_err(|e| {
                format!("failed to clean existing {}: {e}", generated_dir.display())
            })?;
        }
        fs::create_dir_all(&generated_dir)
            .map_err(|e| format!("failed to create {}: {e}", generated_dir.display()))?;
    } else {
        fs::create_dir_all(&generated_dir)
            .map_err(|e| format!("failed to create {}: {e}", generated_dir.display()))?;
        for crate_name in crates {
            let crate_dir = generated_dir.join(crate_name);
            if crate_dir.exists() {
                fs::remove_dir_all(&crate_dir).map_err(|e| {
                    format!("failed to clean existing {}: {e}", crate_dir.display())
                })?;
            }
        }
    }

    for src_file in &lean_files {
        let rel = src_file.strip_prefix(src_dir).map_err(|e| {
            format!(
                "failed to compute relative path for {}: {e}",
                src_file.display()
            )
        })?;
        let dst_file = generated_dir.join(rel);
        if let Some(parent) = dst_file.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create {}: {e}", parent.display()))?;
        }
        fs::copy(src_file, &dst_file).map_err(|e| {
            format!(
                "failed to copy {} to {}: {e}",
                src_file.display(),
                dst_file.display()
            )
        })?;
    }

    let src_toolchain = src_dir.join("lean-toolchain");
    let copied_toolchain = if src_toolchain.is_file() {
        let dst_toolchain = aeneas_dir.join("lean-toolchain");
        let content = fs::read_to_string(&src_toolchain)
            .map_err(|e| format!("failed to read {}: {e}", src_toolchain.display()))?;
        fs::write(&dst_toolchain, content)
            .map_err(|e| format!("failed to write {}: {e}", dst_toolchain.display()))?;
        true
    } else {
        false
    };

    let lakefile_path = aeneas_dir.join("lakefile.toml");
    let scaffolded_lakefile = if !lakefile_path.exists() {
        fs::write(&lakefile_path, DEFAULT_AENEAS_LAKEFILE)
            .map_err(|e| format!("failed to write {}: {e}", lakefile_path.display()))?;
        true
    } else {
        false
    };

    let root_module_path = aeneas_dir.join("T4AAeneas.lean");
    let scaffolded_root_module = if !root_module_path.exists() {
        fs::write(&root_module_path, DEFAULT_AENEAS_ROOT_LEAN)
            .map_err(|e| format!("failed to write {}: {e}", root_module_path.display()))?;
        true
    } else {
        false
    };

    Ok(ImportAeneasSummary {
        lean_files_copied: lean_files.len(),
        copied_toolchain,
        scaffolded_lakefile,
        scaffolded_root_module,
    })
}

pub fn run_import_aeneas(args: &[String]) -> ExitCode {
    let ImportAeneasArgs {
        from_dir,
        run_id,
        crates,
    } = match parse_import_aeneas_args(args) {
        Ok(parsed) => parsed,
        Err(msg) => {
            eprintln!("{msg}");
            eprintln!(
                "usage: cargo xtask import-aeneas [--from-dir <dir>] [--run-id <id>] [--crate <name>]..."
            );
            return ExitCode::FAILURE;
        }
    };

    let root = repo_root();
    let mut temp_download_dir: Option<PathBuf> = None;
    let artifact_dir = match from_dir {
        Some(dir) => dir,
        None => {
            let nonce = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let tmp = std::env::temp_dir().join(format!("t4a_aeneas_import_{nonce}"));
            temp_download_dir = Some(tmp.clone());
            if let Err(msg) = download_aeneas_artifact(run_id.as_deref(), &tmp) {
                let _ = fs::remove_dir_all(&tmp);
                eprintln!("import-aeneas failed: {msg}");
                return ExitCode::FAILURE;
            }
            tmp
        }
    };

    let summary = import_aeneas_from_dir(&root, &artifact_dir, &crates);
    if let Some(tmp) = temp_download_dir {
        let _ = fs::remove_dir_all(&tmp);
    }

    let summary = match summary {
        Ok(s) => s,
        Err(msg) => {
            eprintln!("import-aeneas failed: {msg}");
            return ExitCode::FAILURE;
        }
    };

    println!(
        "Imported {} generated Lean file(s) into formal/aeneas/generated/ (toolchain: {}, scaffolded lakefile: {}, scaffolded T4AAeneas.lean: {}).",
        summary.lean_files_copied,
        if summary.copied_toolchain {
            "copied"
        } else {
            "unchanged"
        },
        if summary.scaffolded_lakefile {
            "yes"
        } else {
            "no"
        },
        if summary.scaffolded_root_module {
            "yes"
        } else {
            "no"
        }
    );

    let path_env = build_elan_path();
    let aeneas_dir = root.join("formal/aeneas");
    if lake_is_available(path_env.as_deref()) {
        if let Err(msg) = ensure_aeneas_cache(&aeneas_dir, path_env.as_deref()) {
            eprintln!("import-aeneas failed: {msg}");
            return ExitCode::FAILURE;
        }
        println!("==> Running `lake build` in formal/aeneas/...");
        if let Err(msg) = run_lake_build(&aeneas_dir, path_env.as_deref()) {
            eprintln!("import-aeneas failed: {msg}");
            return ExitCode::FAILURE;
        }
        println!("  [PASS] formal/aeneas built successfully.");
    } else {
        println!("  [SKIP] `lake` not found on PATH; skipping `lake build` in formal/aeneas/.");
    }

    ExitCode::SUCCESS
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

const FORBIDDEN_LEAN_TOKENS: &[&str] = &["sorry", "admit", "axiom"];

/// Strips Lean `--` line comments, nested `/- ... -/` block comments, and double-quoted strings,
/// returning `(line_number, token)` pairs for any forbidden proof-escape tokens found.
fn find_forbidden_lean_tokens(src: &str) -> Vec<(usize, String)> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut line = 1usize;
    let mut block_depth = 0usize;
    let mut found = Vec::new();

    while i < len {
        let b = bytes[i];
        if block_depth > 0 {
            if b == b'/' && i + 1 < len && bytes[i + 1] == b'-' {
                block_depth += 1;
                i += 2;
            } else if b == b'-' && i + 1 < len && bytes[i + 1] == b'/' {
                block_depth -= 1;
                i += 2;
            } else {
                if b == b'\n' {
                    line += 1;
                }
                i += 1;
            }
            continue;
        }

        if b == b'-' && i + 1 < len && bytes[i + 1] == b'-' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'-' {
            block_depth = 1;
            i += 2;
            continue;
        }
        if b == b'"' {
            i += 1;
            while i < len {
                match bytes[i] {
                    b'\\' => {
                        if i + 1 < len && bytes[i + 1] == b'\n' {
                            line += 1;
                        }
                        i += 2;
                    }
                    b'"' => {
                        i += 1;
                        break;
                    }
                    b'\n' => {
                        line += 1;
                        i += 1;
                    }
                    _ => i += 1,
                }
            }
            continue;
        }

        if is_lean_ident_start(b) {
            let start = i;
            let start_line = line;
            i += 1;
            while i < len && is_lean_ident_continue(bytes[i]) {
                i += 1;
            }
            let tok = &src[start..i];
            if FORBIDDEN_LEAN_TOKENS.contains(&tok) {
                found.push((start_line, tok.to_string()));
            }
            continue;
        }

        if b == b'\n' {
            line += 1;
        }
        i += 1;
    }

    found
}

fn is_lean_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_lean_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'\''
}

fn collect_files_with_ext(dir: &Path, ext: &str, skip_dir: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name == skip_dir {
                continue;
            }
            collect_files_with_ext(&path, ext, skip_dir, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(path);
        }
    }
}

fn is_template_lean_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with("_Template.lean"))
}

fn verify_lean_no_sorry_or_axiom(root: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    for subdir in ["formal/lean", "formal/aeneas"] {
        let dir = root.join(subdir);
        if dir.is_dir() {
            collect_files_with_ext(&dir, "lean", ".lake", &mut files);
        }
    }
    files.retain(|p| !is_template_lean_file(p));
    files.sort();

    let mut violations = Vec::new();
    for file in &files {
        let src = fs::read_to_string(file)
            .map_err(|e| format!("failed to read {}: {e}", file.display()))?;
        let rel = file
            .strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        for (line_no, tok) in find_forbidden_lean_tokens(&src) {
            violations.push(format!("{rel}:{line_no}:{tok}"));
        }
    }

    if !violations.is_empty() {
        return Err(format!(
            "forbidden Lean proof tokens detected:\n  {}",
            violations.join("\n  ")
        ));
    }
    println!(
        "  [PASS] Zero sorry/admit/axiom across {} Lean file(s).",
        files.len()
    );
    Ok(())
}

#[derive(Debug, Serialize)]
struct FormalCoverageReport {
    lean: LeanCoverage,
    aeneas: AeneasCoverage,
    kani: KaniCoverage,
    z3: Z3Coverage,
    tla: TlaCoverage,
    tax_engine_scope: TaxEngineScope,
    tcb: Vec<String>,
}

#[derive(Debug, Serialize)]
struct LeanCoverage {
    files: usize,
    spec_files: usize,
    theorems_and_lemmas: usize,
    forbidden_tokens: usize,
    golden_vectors: usize,
}

#[derive(Debug, Serialize)]
struct AeneasCoverage {
    ready_kernel_crates: Vec<String>,
    extracted_crates: usize,
    lean_files: usize,
    proof_files: usize,
    proof_theorems: usize,
    kernel_backed_fed_2026_modules: usize,
}

#[derive(Debug, Serialize)]
struct KaniCoverage {
    proof_harnesses: usize,
}

#[derive(Debug, Serialize)]
struct Z3Coverage {
    scripts: usize,
    bracket_tables: usize,
    documented_cliffs: usize,
    param_files_total: usize,
    param_files_verified: usize,
}

#[derive(Debug, Serialize)]
struct TlaCoverage {
    specs: usize,
    invariants: Vec<String>,
}

#[derive(Debug, Serialize)]
struct TaxEngineScope {
    fed_2026_rule_modules: usize,
    pure_verified_kernels: usize,
}

fn count_lean_theorems(src: &str) -> usize {
    src.lines()
        .map(str::trim_start)
        .filter(|l| {
            !l.starts_with("--")
                && (l.starts_with("theorem ")
                    || l.starts_with("lemma ")
                    || l.starts_with("private theorem ")
                    || l.starts_with("private lemma "))
        })
        .count()
}

fn count_kani_harnesses(crates_dir: &Path) -> usize {
    let mut rs_files = Vec::new();
    collect_files_with_ext(crates_dir, "rs", "target", &mut rs_files);
    rs_files
        .iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .map(|s| s.matches("#[kani::proof]").count())
        .sum()
}

fn collect_tla_invariants(tla_dir: &Path) -> Vec<String> {
    let mut cfg_files = Vec::new();
    collect_files_with_ext(tla_dir, "cfg", "states", &mut cfg_files);
    cfg_files.sort();
    let mut invs = BTreeSet::new();
    for cfg in cfg_files {
        let Ok(src) = fs::read_to_string(&cfg) else {
            continue;
        };
        let mut in_inv = false;
        for raw in src.lines() {
            let line = raw.split("\\*").next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line
                .strip_prefix("INVARIANTS")
                .or_else(|| line.strip_prefix("INVARIANT"))
            {
                in_inv = true;
                for name in rest.split_whitespace() {
                    invs.insert(name.to_string());
                }
            } else if line.starts_with("SPECIFICATION")
                || line.starts_with("CONSTANT")
                || line.starts_with("PROPERTY")
                || line.starts_with("CONSTRAINT")
                || line.starts_with("INIT")
                || line.starts_with("NEXT")
                || line.starts_with("SYMMETRY")
            {
                in_inv = false;
            } else if in_inv {
                for name in line.split_whitespace() {
                    invs.insert(name.to_string());
                }
            }
        }
    }
    invs.into_iter().collect()
}

pub fn run_formal_coverage(args: &[String]) -> ExitCode {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            other => {
                eprintln!("formal-coverage: unknown argument {other:?}");
                eprintln!("usage: cargo xtask formal-coverage [--json]");
                return ExitCode::FAILURE;
            }
        }
    }

    let root = repo_root();

    let mut lean_files = Vec::new();
    collect_files_with_ext(&root.join("formal/lean"), "lean", ".lake", &mut lean_files);
    let mut lean_spec_files = Vec::new();
    let lean_spec_dir = root.join("formal/lean/T4A/Spec");
    if lean_spec_dir.is_dir() {
        collect_files_with_ext(&lean_spec_dir, "lean", ".lake", &mut lean_spec_files);
    }
    let mut lean_theorems = 0usize;
    let mut lean_forbidden = 0usize;
    for f in &lean_files {
        if let Ok(src) = fs::read_to_string(f) {
            lean_theorems += count_lean_theorems(&src);
            lean_forbidden += find_forbidden_lean_tokens(&src).len();
        }
    }

    let golden_vectors =
        fs::read_to_string(root.join("crates/t4a-testkit/tests/lean_vectors.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| {
                v.as_object().map(|obj| {
                    obj.values()
                        .filter_map(|arr| arr.as_array().map(Vec::len))
                        .sum::<usize>()
                })
            })
            .unwrap_or(0);

    let ready_kernel_crates: Vec<String> = ["crates/t4a-money-core", "crates/t4a-tax-kernel"]
        .into_iter()
        .filter(|rel| root.join(rel).join("Cargo.toml").is_file())
        .map(str::to_string)
        .collect();

    let aeneas_dir = root.join("formal/aeneas");
    let aeneas_generated_dir = aeneas_dir.join("generated");
    let mut aeneas_all_files = Vec::new();
    let mut aeneas_files = Vec::new();
    let mut aeneas_proof_files = Vec::new();
    let mut aeneas_proof_theorems = 0usize;
    let mut aeneas_crates = 0usize;
    if aeneas_dir.is_dir() {
        collect_files_with_ext(&aeneas_dir, "lean", ".lake", &mut aeneas_all_files);
        aeneas_all_files.retain(|p| !is_template_lean_file(p));
        for f in &aeneas_all_files {
            if let Ok(src) = fs::read_to_string(f) {
                lean_forbidden += find_forbidden_lean_tokens(&src).len();
                if !f.starts_with(&aeneas_generated_dir) {
                    aeneas_proof_theorems += count_lean_theorems(&src);
                }
            }
            if f.starts_with(&aeneas_generated_dir) {
                aeneas_files.push(f.clone());
            } else {
                aeneas_proof_files.push(f.clone());
            }
        }
        if let Ok(entries) = fs::read_dir(&aeneas_generated_dir) {
            aeneas_crates = entries
                .flatten()
                .filter(|e| {
                    let p = e.path();
                    if !p.is_dir() || e.file_name() == ".lake" {
                        return false;
                    }
                    let mut crate_lean = Vec::new();
                    collect_files_with_ext(&p, "lean", ".lake", &mut crate_lean);
                    crate_lean.iter().any(|f| !is_template_lean_file(f))
                })
                .count();
        }
    }

    let kani_harnesses = count_kani_harnesses(&root.join("crates"));

    let mut z3_scripts = Vec::new();
    collect_files_with_ext(
        &root.join("formal/z3"),
        "py",
        "__pycache__",
        &mut z3_scripts,
    );
    z3_scripts.retain(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("verify_"))
    });
    let bracket_tables = fs::read_to_string(root.join("formal/z3/bracket_vectors.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("entries").and_then(|e| e.as_array()).map(Vec::len))
        .unwrap_or(0);
    let documented_cliffs = fs::read_to_string(root.join("formal/z3/known_cliffs.toml"))
        .ok()
        .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
        .and_then(|v| {
            v.as_table().map(|t| {
                t.values()
                    .filter_map(|arr| arr.as_array().map(Vec::len))
                    .sum::<usize>()
            })
        })
        .unwrap_or(0);

    let (z3_param_files_total, z3_param_files_verified) =
        fs::read_to_string(root.join("formal/z3/param_coverage.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .map(|v| {
                let total = v
                    .get("param_files_total")
                    .or_else(|| v.get("total_files"))
                    .or_else(|| v.get("total"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                let verified = v
                    .get("param_files_verified")
                    .or_else(|| v.get("verified_files"))
                    .or_else(|| v.get("verified"))
                    .and_then(serde_json::Value::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0);
                (total, verified)
            })
            .unwrap_or((0, 0));

    let tla_dir = root.join("formal/tla");
    let mut tla_specs = Vec::new();
    collect_files_with_ext(&tla_dir, "tla", "states", &mut tla_specs);
    let tla_invariants = collect_tla_invariants(&tla_dir);

    let mut rule_files = Vec::new();
    collect_files_with_ext(
        &root.join("crates/t4a-fed-2026/src/rules"),
        "rs",
        "target",
        &mut rule_files,
    );
    rule_files.retain(|p| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name != "mod.rs" && name != "interview_catalog.rs"
    });
    let kernel_backed_fed_2026_modules = rule_files
        .iter()
        .filter(|p| {
            fs::read_to_string(p)
                .map(|src| src.contains("t4a_tax_kernel"))
                .unwrap_or(false)
        })
        .count();

    let mut tcb = vec![
        "rustc (stable) & LLVM codegen".to_string(),
        "Lean 4 type-checking kernel".to_string(),
        "Z3 SMT solver".to_string(),
        "TLC2 model checker (bounded parameters)".to_string(),
    ];
    if aeneas_crates == 0 {
        tcb.push(
            "Hand-transcribed shadow specs (Lean/Z3/TLA+) linked via vectors & conformance until Phase 1 Aeneas extraction lands"
                .to_string(),
        );
    } else if aeneas_crates < ready_kernel_crates.len() {
        tcb.push(format!(
            "Aeneas/Lean 4 code-linked proofs active for {aeneas_crates}/{} kernel crate(s); remaining kernel crate(s) linked via vectors & conformance until Phase 2B split-file import",
            ready_kernel_crates.len()
        ));
    } else {
        tcb.push(
            "Charon + Aeneas Rust-to-Lean 4 extraction soundness (all kernel crates code-linked)"
                .to_string(),
        );
    }

    let report = FormalCoverageReport {
        lean: LeanCoverage {
            files: lean_files.len(),
            spec_files: lean_spec_files.len(),
            theorems_and_lemmas: lean_theorems,
            forbidden_tokens: lean_forbidden,
            golden_vectors,
        },
        aeneas: AeneasCoverage {
            ready_kernel_crates,
            extracted_crates: aeneas_crates,
            lean_files: aeneas_files.len(),
            proof_files: aeneas_proof_files.len(),
            proof_theorems: aeneas_proof_theorems,
            kernel_backed_fed_2026_modules,
        },
        kani: KaniCoverage {
            proof_harnesses: kani_harnesses,
        },
        z3: Z3Coverage {
            scripts: z3_scripts.len(),
            bracket_tables,
            documented_cliffs,
            param_files_total: z3_param_files_total,
            param_files_verified: z3_param_files_verified,
        },
        tla: TlaCoverage {
            specs: tla_specs.len(),
            invariants: tla_invariants,
        },
        tax_engine_scope: TaxEngineScope {
            fed_2026_rule_modules: rule_files.len(),
            pure_verified_kernels: aeneas_crates,
        },
        tcb,
    };

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).expect("serialize formal coverage")
        );
    } else {
        println!("Formal Verification Coverage");
        println!("----------------------------");
        println!(
            "Lean 4:      {} files ({} spec files), {} theorems/lemmas, {} sorry/admit/axiom, {} golden vectors",
            report.lean.files,
            report.lean.spec_files,
            report.lean.theorems_and_lemmas,
            report.lean.forbidden_tokens,
            report.lean.golden_vectors
        );
        if report.aeneas.proof_files > 0 || report.aeneas.proof_theorems > 0 {
            println!(
                "Aeneas:      {} kernel crate(s) ready ({}), {} extracted crates, {} generated Lean files, {} proof file(s) ({} theorems/lemmas), {} TY2026 kernel-backed rule module(s)",
                report.aeneas.ready_kernel_crates.len(),
                if report.aeneas.ready_kernel_crates.is_empty() {
                    "none".to_string()
                } else {
                    report.aeneas.ready_kernel_crates.join(", ")
                },
                report.aeneas.extracted_crates,
                report.aeneas.lean_files,
                report.aeneas.proof_files,
                report.aeneas.proof_theorems,
                report.aeneas.kernel_backed_fed_2026_modules
            );
        } else {
            println!(
                "Aeneas:      {} kernel crate(s) ready ({}), {} extracted crates, {} generated Lean files, {} TY2026 kernel-backed rule module(s)",
                report.aeneas.ready_kernel_crates.len(),
                if report.aeneas.ready_kernel_crates.is_empty() {
                    "none".to_string()
                } else {
                    report.aeneas.ready_kernel_crates.join(", ")
                },
                report.aeneas.extracted_crates,
                report.aeneas.lean_files,
                report.aeneas.kernel_backed_fed_2026_modules
            );
        }
        println!(
            "Kani:        {} #[kani::proof] harnesses",
            report.kani.proof_harnesses
        );
        println!(
            "Z3 SMT:      {} scripts, {} bracket vector tables, {} cited cliffs/roundings, {}/{} param files verified",
            report.z3.scripts,
            report.z3.bracket_tables,
            report.z3.documented_cliffs,
            report.z3.param_files_verified,
            report.z3.param_files_total
        );
        println!(
            "TLA+ / TLC:  {} specs, {} invariants ({})",
            report.tla.specs,
            report.tla.invariants.len(),
            report.tla.invariants.join(", ")
        );
        println!(
            "Engine:      {} pure verified kernels / {} TY2026 federal rule modules",
            report.tax_engine_scope.pure_verified_kernels,
            report.tax_engine_scope.fed_2026_rule_modules
        );
        println!("TCB:");
        for item in &report.tcb {
            println!("  - {item}");
        }
    }

    if report.lean.forbidden_tokens > 0 {
        eprintln!(
            "formal-coverage: found {} forbidden Lean tokens (sorry/admit/axiom)",
            report.lean.forbidden_tokens
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::{
        ImportAeneasArgs, ImportAeneasSummary, find_forbidden_lean_tokens, find_java_from_home,
        import_aeneas_from_dir, parse_import_aeneas_args, verify_lean_no_sorry_or_axiom,
    };

    #[test]
    fn find_java_prefers_existing_java_home_binary_and_falls_back() {
        assert_eq!(find_java_from_home(None), PathBuf::from("java"));
        assert_eq!(
            find_java_from_home(Some(OsStr::new(""))),
            PathBuf::from("java")
        );

        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let temp_home = std::env::temp_dir().join(format!("t4a_java_home_{nonce}"));
        let bin_dir = temp_home.join("bin");
        fs::create_dir_all(&bin_dir).expect("create temp java bin");
        let exe_name = if cfg!(windows) { "java.exe" } else { "java" };
        let fake_java = bin_dir.join(exe_name);
        // Without the executable file, fall back to PATH `java`.
        assert_eq!(
            find_java_from_home(Some(temp_home.as_os_str())),
            PathBuf::from("java")
        );
        fs::write(&fake_java, b"").expect("write fake java");
        assert_eq!(find_java_from_home(Some(temp_home.as_os_str())), fake_java);
        let _ = fs::remove_dir_all(&temp_home);
    }

    #[test]
    fn lean_scanner_ignores_comments_strings_and_substrings() {
        let clean = r#"
-- sorry in a line comment
/- sorry and /- nested admit -/ axiom -/
def msg : String := "sorry \"admit\" axiom \\"
def sorry_count : Nat := 0
def axiomFree : Bool := true
theorem ok : True := by trivial
"#;
        assert!(find_forbidden_lean_tokens(clean).is_empty());
    }

    #[test]
    fn lean_scanner_catches_bare_sorry_admit_and_axiom() {
        let bad = r#"
theorem bad1 : True := by
  sorry

theorem bad2 : True := by
  admit

axiom bad3 : False
"#;
        let found = find_forbidden_lean_tokens(bad);
        assert_eq!(
            found,
            vec![
                (3, "sorry".to_string()),
                (6, "admit".to_string()),
                (8, "axiom".to_string()),
            ]
        );
    }

    #[test]
    fn parse_import_aeneas_args_handles_flags_and_conflicts() {
        assert_eq!(
            parse_import_aeneas_args(&[]),
            Ok(ImportAeneasArgs {
                from_dir: None,
                run_id: None,
                crates: vec![],
            })
        );
        assert_eq!(
            parse_import_aeneas_args(&["--from-dir".into(), "/tmp/art".into()]),
            Ok(ImportAeneasArgs {
                from_dir: Some(PathBuf::from("/tmp/art")),
                run_id: None,
                crates: vec![],
            })
        );
        assert_eq!(
            parse_import_aeneas_args(&["--from-dir=/tmp/art".into()]),
            Ok(ImportAeneasArgs {
                from_dir: Some(PathBuf::from("/tmp/art")),
                run_id: None,
                crates: vec![],
            })
        );
        assert_eq!(
            parse_import_aeneas_args(&["--run-id".into(), "12345".into()]),
            Ok(ImportAeneasArgs {
                from_dir: None,
                run_id: Some("12345".into()),
                crates: vec![],
            })
        );
        assert_eq!(
            parse_import_aeneas_args(&["--run-id=12345".into()]),
            Ok(ImportAeneasArgs {
                from_dir: None,
                run_id: Some("12345".into()),
                crates: vec![],
            })
        );
        assert_eq!(
            parse_import_aeneas_args(&[
                "--crate".into(),
                "t4a_money_core".into(),
                "--crate=t4a_tax_kernel".into()
            ]),
            Ok(ImportAeneasArgs {
                from_dir: None,
                run_id: None,
                crates: vec!["t4a_money_core".into(), "t4a_tax_kernel".into()],
            })
        );
        assert!(parse_import_aeneas_args(&["--crate".into(), "../bad".into()]).is_err());
        assert!(parse_import_aeneas_args(&["--crate=a/b".into()]).is_err());
        assert!(
            parse_import_aeneas_args(&[
                "--from-dir".into(),
                "/tmp/a".into(),
                "--run-id".into(),
                "9".into()
            ])
            .is_err()
        );
        assert!(parse_import_aeneas_args(&["--bogus".into()]).is_err());
    }

    #[test]
    fn import_aeneas_from_dir_copies_lean_files_toolchain_and_scaffolds_once() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let base = std::env::temp_dir().join(format!("t4a_import_aeneas_test_{nonce}"));
        let root = base.join("repo");
        let artifact = base.join("artifact");
        let money_dir = artifact.join("t4a_money_core");
        let kernel_dir = artifact.join("t4a_tax_kernel");
        fs::create_dir_all(&money_dir).expect("create money artifact dir");
        fs::create_dir_all(&kernel_dir).expect("create kernel artifact dir");
        fs::create_dir_all(&root).expect("create fake repo root");

        fs::write(
            money_dir.join("T4aMoneyCore.lean"),
            "def moneyZero : Int := 0\n",
        )
        .expect("write money lean");
        fs::write(
            kernel_dir.join("T4aTaxKernel.lean"),
            "def kernelZero : Int := 0\n",
        )
        .expect("write kernel lean");
        fs::write(
            artifact.join("lean-toolchain"),
            "leanprover/lean4:v4.36.0\n",
        )
        .expect("write toolchain");

        // Stale file in generated/ must be replaced on full import.
        let stale = root.join("formal/aeneas/generated/stale.lean");
        fs::create_dir_all(stale.parent().unwrap()).expect("create stale dir");
        fs::write(&stale, "-- stale\n").expect("write stale file");

        let first = import_aeneas_from_dir(&root, &artifact, &[]).expect("first import");
        assert_eq!(
            first,
            ImportAeneasSummary {
                lean_files_copied: 2,
                copied_toolchain: true,
                scaffolded_lakefile: true,
                scaffolded_root_module: true,
            }
        );
        assert!(!stale.exists());
        assert_eq!(
            fs::read_to_string(
                root.join("formal/aeneas/generated/t4a_money_core/T4aMoneyCore.lean")
            )
            .expect("read money lean"),
            "def moneyZero : Int := 0\n"
        );
        assert_eq!(
            fs::read_to_string(
                root.join("formal/aeneas/generated/t4a_tax_kernel/T4aTaxKernel.lean")
            )
            .expect("read kernel lean"),
            "def kernelZero : Int := 0\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("formal/aeneas/lean-toolchain")).expect("read toolchain"),
            "leanprover/lean4:v4.36.0\n"
        );
        assert!(root.join("formal/aeneas/lakefile.toml").is_file());
        assert!(root.join("formal/aeneas/T4AAeneas.lean").is_file());

        // Custom lakefile/root module must not be overwritten on a subsequent import.
        let custom_lakefile = "name = \"custom\"\n";
        let custom_root = "-- custom root\n";
        fs::write(root.join("formal/aeneas/lakefile.toml"), custom_lakefile)
            .expect("write custom lakefile");
        fs::write(root.join("formal/aeneas/T4AAeneas.lean"), custom_root)
            .expect("write custom root");

        let second = import_aeneas_from_dir(&root, &artifact, &[]).expect("second import");
        assert_eq!(
            second,
            ImportAeneasSummary {
                lean_files_copied: 2,
                copied_toolchain: true,
                scaffolded_lakefile: false,
                scaffolded_root_module: false,
            }
        );
        assert_eq!(
            fs::read_to_string(root.join("formal/aeneas/lakefile.toml")).expect("read lakefile"),
            custom_lakefile
        );
        assert_eq!(
            fs::read_to_string(root.join("formal/aeneas/T4AAeneas.lean")).expect("read root"),
            custom_root
        );

        // Selective --crate import replaces only the named crate and leaves siblings intact.
        fs::write(
            money_dir.join("T4aMoneyCore.lean"),
            "def moneyZero : Int := 1\n",
        )
        .expect("update money lean");
        fs::write(
            kernel_dir.join("T4aTaxKernel.lean"),
            "def kernelZero : Int := 999\n",
        )
        .expect("update kernel lean");
        let third = import_aeneas_from_dir(&root, &artifact, &["t4a_money_core".into()])
            .expect("selective import");
        assert_eq!(third.lean_files_copied, 1);
        assert_eq!(
            fs::read_to_string(
                root.join("formal/aeneas/generated/t4a_money_core/T4aMoneyCore.lean")
            )
            .expect("read updated money lean"),
            "def moneyZero : Int := 1\n"
        );
        assert_eq!(
            fs::read_to_string(
                root.join("formal/aeneas/generated/t4a_tax_kernel/T4aTaxKernel.lean")
            )
            .expect("read preserved kernel lean"),
            "def kernelZero : Int := 0\n"
        );

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn verify_lean_skips_template_files_only() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("t4a_lean_template_test_{nonce}"));
        let gen_dir = root.join("formal/aeneas/generated/t4a_tax_kernel");
        fs::create_dir_all(&gen_dir).expect("create gen dir");
        fs::write(
            gen_dir.join("FunsExternal_Template.lean"),
            "axiom placeholder : True\n",
        )
        .expect("write template");
        fs::write(gen_dir.join("Funs.lean"), "def okVal : Nat := 0\n").expect("write funs");
        assert!(verify_lean_no_sorry_or_axiom(&root).is_ok());

        fs::write(
            gen_dir.join("Funs.lean"),
            "theorem bad : True := by sorry\n",
        )
        .expect("write bad funs");
        assert!(verify_lean_no_sorry_or_axiom(&root).is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn import_aeneas_from_dir_errors_when_no_lean_files() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let base = std::env::temp_dir().join(format!("t4a_import_aeneas_empty_{nonce}"));
        let root = base.join("repo");
        let empty = base.join("empty");
        fs::create_dir_all(&root).expect("create repo");
        fs::create_dir_all(&empty).expect("create empty artifact");

        assert!(import_aeneas_from_dir(&root, &empty, &[]).is_err());
        assert!(!root.join("formal/aeneas").exists());
        let _ = fs::remove_dir_all(&base);
    }
}

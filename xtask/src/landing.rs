use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use crate::repo_root;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TestBinary {
    pub crate_name: String,
    pub target_name: String,
    pub manifest_dir: PathBuf,
    pub executable: PathBuf,
}

#[derive(Default)]
struct SuiteTotals {
    passed: usize,
    failed: usize,
    ignored: usize,
    failed_outputs: Vec<(String, String, Option<i32>)>,
}

fn format_secs(ms: u128) -> String {
    let whole = ms / 1000;
    let frac = (ms % 1000) / 10;
    format!("{whole}.{frac:02}s")
}

fn parse_jobs_arg(args: &[String]) -> Result<Option<usize>, String> {
    let mut jobs: Option<usize> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--jobs" {
            let val = args
                .get(i + 1)
                .ok_or_else(|| "--jobs requires a positive integer value".to_string())?;
            let parsed = val
                .parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("invalid --jobs value {val:?}"))?;
            jobs = Some(parsed);
            i += 1;
        } else if let Some(val) = arg.strip_prefix("--jobs=") {
            let parsed = val
                .parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| format!("invalid --jobs= value {val:?}"))?;
            jobs = Some(parsed);
        } else {
            return Err(format!("unknown argument {arg:?}"));
        }
        i += 1;
    }
    Ok(jobs)
}

pub(crate) fn binary_priority_rank(crate_name: &str, target_name: &str) -> u8 {
    match (crate_name, target_name) {
        (_, "all_states_conformance") => 0,
        ("t4a-cli", "integration") => 1,
        ("t4a-session", "integration") => 2,
        (_, "official") => 3,
        ("t4a-extract", "integration") => 4,
        (_, "t4a_states_2026") => 5,
        (_, "t4a_states_2025") => 6,
        (_, "states_2026_scenarios") => 7,
        (_, "formal_drift_conformance") => 8,
        (_, "capital") => 9,
        ("t4a-fed-2026", "integration") => 10,
        _ => 11,
    }
}

pub(crate) fn sort_binaries_heaviest_first(bins: &mut [TestBinary]) {
    bins.sort_by(|a, b| {
        let ra = binary_priority_rank(&a.crate_name, &a.target_name);
        let rb = binary_priority_rank(&b.crate_name, &b.target_name);
        (ra, &a.crate_name, &a.target_name).cmp(&(rb, &b.crate_name, &b.target_name))
    });
}

pub(crate) fn parse_test_result_counts(output: &str) -> (usize, usize, usize) {
    let mut passed = 0usize;
    let mut failed = 0usize;
    let mut ignored = 0usize;
    for line in output.lines() {
        if let Some(rest) = line.trim_start().strip_prefix("test result:")
            && let Some((_, tail)) = rest.split_once('.')
        {
            for part in tail.split(';') {
                let mut words = part.split_whitespace();
                if let (Some(num_str), Some(label)) = (words.next(), words.next())
                    && let Ok(n) = num_str.parse::<usize>()
                {
                    match label {
                        "passed" => passed += n,
                        "failed" => failed += n,
                        "ignored" => ignored += n,
                        _ => {}
                    }
                }
            }
        }
    }
    (passed, failed, ignored)
}

fn compile_and_collect_test_binaries(root: &Path) -> Result<Vec<TestBinary>, String> {
    let out = Command::new("cargo")
        .args(["test", "--workspace", "--no-run", "--message-format=json"])
        .current_dir(root)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("failed to invoke cargo test --no-run: {e}"))?;

    if !out.status.success() {
        return Err(format!(
            "cargo test --workspace --no-run failed (exit {:?}):\n{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    let mut seen = BTreeSet::new();
    let mut binaries = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Ok(msg) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if msg["reason"].as_str() != Some("compiler-artifact") {
            continue;
        }
        if msg["profile"]["test"].as_bool() != Some(true) {
            continue;
        }
        let Some(exe) = msg["executable"].as_str().filter(|s| !s.is_empty()) else {
            continue;
        };
        let exe_path = PathBuf::from(exe);
        if !seen.insert(exe_path.clone()) {
            continue;
        }
        let manifest_dir = msg["manifest_path"]
            .as_str()
            .and_then(|p| Path::new(p).parent())
            .map_or_else(|| root.to_path_buf(), Path::to_path_buf);
        let crate_name = manifest_dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown")
            .to_string();
        let target_name = msg["target"]["name"]
            .as_str()
            .unwrap_or("unknown")
            .to_string();
        binaries.push(TestBinary {
            crate_name,
            target_name,
            manifest_dir,
            executable: exe_path,
        });
    }

    sort_binaries_heaviest_first(&mut binaries);
    Ok(binaries)
}

fn execute_binaries_parallel(
    binaries: &[TestBinary],
    jobs: Option<usize>,
) -> Result<SuiteTotals, String> {
    if binaries.is_empty() {
        return Err("no workspace test binaries found".to_string());
    }
    let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
    let concurrency = jobs
        .unwrap_or_else(|| (cpus / 4).clamp(2, 4))
        .min(binaries.len());
    let per_bin_threads = (cpus / 2).clamp(4, 10);

    let next_idx = AtomicUsize::new(0);
    let any_failed = AtomicBool::new(false);
    let totals = Mutex::new(SuiteTotals::default());

    std::thread::scope(|scope| {
        for _ in 0..concurrency {
            scope.spawn(|| {
                let mut local_passed = 0usize;
                let mut local_failed = 0usize;
                let mut local_ignored = 0usize;
                let mut local_failures = Vec::new();
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= binaries.len() {
                        break;
                    }
                    let bin = &binaries[idx];
                    let res = Command::new(&bin.executable)
                        .arg(format!("--test-threads={per_bin_threads}"))
                        .current_dir(&bin.manifest_dir)
                        .env("CARGO_MANIFEST_DIR", &bin.manifest_dir)
                        .output();
                    match res {
                        Ok(out) => {
                            let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
                            if !out.stderr.is_empty() {
                                if !combined.is_empty() && !combined.ends_with('\n') {
                                    combined.push('\n');
                                }
                                combined.push_str(&String::from_utf8_lossy(&out.stderr));
                            }
                            let (p, f, ig) = parse_test_result_counts(&combined);
                            local_passed += p;
                            local_failed += f;
                            local_ignored += ig;
                            if !out.status.success() || f > 0 {
                                any_failed.store(true, Ordering::Relaxed);
                                local_failures.push((
                                    format!("{} ({})", bin.crate_name, bin.target_name),
                                    combined,
                                    out.status.code(),
                                ));
                            }
                        }
                        Err(err) => {
                            any_failed.store(true, Ordering::Relaxed);
                            local_failed += 1;
                            local_failures.push((
                                format!("{} ({})", bin.crate_name, bin.target_name),
                                format!("failed to spawn {}: {err}", bin.executable.display()),
                                None,
                            ));
                        }
                    }
                }
                let mut guard = totals.lock().expect("suite totals lock poisoned");
                guard.passed += local_passed;
                guard.failed += local_failed;
                guard.ignored += local_ignored;
                guard.failed_outputs.extend(local_failures);
            });
        }
    });

    let summary = totals.into_inner().expect("suite totals lock poisoned");
    if any_failed.load(Ordering::Relaxed) || !summary.failed_outputs.is_empty() {
        for (name, output, code) in &summary.failed_outputs {
            eprintln!("FAIL {name} (exit {:?}):\n{output}", code);
        }
    }
    Ok(summary)
}

pub(crate) fn run_test_fast(args: &[String]) -> ExitCode {
    let jobs = match parse_jobs_arg(args) {
        Ok(jobs) => jobs,
        Err(msg) => {
            eprintln!("test-fast: {msg}");
            return ExitCode::FAILURE;
        }
    };
    let root = repo_root();
    let started = Instant::now();
    let binaries = match compile_and_collect_test_binaries(&root) {
        Ok(bins) => bins,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    let compile_ms = started.elapsed().as_millis();
    let exec_started = Instant::now();
    let totals = match execute_binaries_parallel(&binaries, jobs) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("test-fast: {err}");
            return ExitCode::FAILURE;
        }
    };
    let exec_ms = exec_started.elapsed().as_millis();
    let total_ms = started.elapsed().as_millis();
    println!(
        "test-fast: {} passed, {} failed, {} ignored across {} binaries (build={}, exec={}, total={})",
        totals.passed,
        totals.failed,
        totals.ignored,
        binaries.len(),
        format_secs(compile_ms),
        format_secs(exec_ms),
        format_secs(total_ms),
    );
    if totals.failed > 0 || !totals.failed_outputs.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn run_cmd_captured(cmd: &str, args: &[&str], cwd: &Path) -> Result<u128, String> {
    let started = Instant::now();
    let out = Command::new(cmd)
        .args(args)
        .current_dir(cwd)
        .output()
        .map_err(|e| format!("failed to run `{cmd} {}`: {e}", args.join(" ")))?;
    let elapsed_ms = started.elapsed().as_millis();
    if !out.status.success() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "`{cmd} {}` failed (exit {:?}):\n{stdout}\n{stderr}",
            args.join(" "),
            out.status.code()
        ));
    }
    Ok(elapsed_ms)
}

fn run_playwright_e2e(root: &Path) -> Result<u128, String> {
    let app_dir = root.join("app");
    let pw_cli = app_dir.join("node_modules/@playwright/test/cli.js");
    if !pw_cli.is_file() {
        return Err(format!("Playwright CLI not found at {}", pw_cli.display()));
    }
    let started = Instant::now();
    let status = Command::new("node")
        .arg(&pw_cli)
        .arg("test")
        .current_dir(&app_dir)
        .status()
        .map_err(|e| format!("failed to spawn node playwright test: {e}"))?;
    let elapsed_ms = started.elapsed().as_millis();
    if !status.success() {
        return Err(format!("Playwright E2E failed (exit {:?})", status.code()));
    }
    Ok(elapsed_ms)
}

pub(crate) fn run_verify_landing(args: &[String]) -> ExitCode {
    let jobs = match parse_jobs_arg(args) {
        Ok(jobs) => jobs,
        Err(msg) => {
            eprintln!("verify-landing: {msg}");
            return ExitCode::FAILURE;
        }
    };
    let root = repo_root();
    // Ensure CARGO_HOME/git root OnceLocks are initialized before threads start.
    static WARMED: OnceLock<()> = OnceLock::new();
    WARMED.get_or_init(|| {});

    let total_started = Instant::now();

    // Stage 1: cargo fmt + pii-scan + frontend E2E build + sequential Cargo owner (clippy -> tests compile -> e2e bins)
    let stage1_started = Instant::now();
    let app_dir = root.join("app");
    let (fmt_res, pii_res, web_build_res, cargo_res) = std::thread::scope(|scope| {
        let fmt_handle =
            scope.spawn(|| run_cmd_captured("cargo", &["fmt", "--all", "--check"], &root));
        let pii_handle = scope.spawn(|| {
            let t = Instant::now();
            let code = crate::pii::run(false);
            (code, t.elapsed().as_millis())
        });
        let web_build_handle = scope.spawn(|| {
            run_cmd_captured(
                "node",
                &["scripts/e2e-webserver.mjs", "--build-only"],
                &app_dir,
            )
        });
        let cargo_handle =
            scope.spawn(|| -> Result<(Vec<TestBinary>, u128, u128, u128), String> {
                let clippy_ms = run_cmd_captured(
                    "cargo",
                    &[
                        "clippy",
                        "--workspace",
                        "--all-targets",
                        "--",
                        "-D",
                        "warnings",
                    ],
                    &root,
                )?;
                let t_bins = Instant::now();
                let bins = compile_and_collect_test_binaries(&root)?;
                let compile_tests_ms = t_bins.elapsed().as_millis();
                let build_e2e_ms = run_cmd_captured(
                    "cargo",
                    &[
                        "build",
                        "--profile",
                        "test",
                        "-p",
                        "t4a-session",
                        "--example",
                        "ui_driver",
                        "-p",
                        "t4a-cli",
                        "--bin",
                        "t4a",
                    ],
                    &root,
                )?;
                Ok((bins, clippy_ms, compile_tests_ms, build_e2e_ms))
            });
        (
            fmt_handle.join().expect("fmt thread panicked"),
            pii_handle.join().expect("pii thread panicked"),
            web_build_handle.join().expect("web build thread panicked"),
            cargo_handle.join().expect("cargo build thread panicked"),
        )
    });
    let stage1_ms = stage1_started.elapsed().as_millis();

    let mut stage1_failed = false;
    let fmt_ms = match fmt_res {
        Ok(ms) => ms,
        Err(err) => {
            eprintln!("{err}");
            stage1_failed = true;
            0
        }
    };
    let (pii_code, pii_ms) = pii_res;
    if pii_code != ExitCode::SUCCESS {
        stage1_failed = true;
    }
    let web_build_ms = match web_build_res {
        Ok(ms) => ms,
        Err(err) => {
            eprintln!("{err}");
            stage1_failed = true;
            0
        }
    };
    let (binaries, clippy_ms, compile_tests_ms, build_e2e_ms) = match cargo_res {
        Ok(res) => res,
        Err(err) => {
            eprintln!("{err}");
            return ExitCode::FAILURE;
        }
    };
    if stage1_failed {
        return ExitCode::FAILURE;
    }

    // Stage 2: Parallel execution of all workspace test binaries
    let stage2_started = Instant::now();
    let totals = match execute_binaries_parallel(&binaries, jobs) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("verify-landing: {err}");
            return ExitCode::FAILURE;
        }
    };
    let stage2_ms = stage2_started.elapsed().as_millis();
    if totals.failed > 0 || !totals.failed_outputs.is_empty() {
        return ExitCode::FAILURE;
    }

    // Stage 3: Playwright E2E suite (ui_driver and t4a already built in Stage 1)
    let e2e_ms = match run_playwright_e2e(&root) {
        Ok(ms) => ms,
        Err(err) => {
            eprintln!("verify-landing: {err}");
            return ExitCode::FAILURE;
        }
    };

    let total_ms = total_started.elapsed().as_millis();
    println!(
        "verify-landing: Stage 1={} (fmt={}, pii={}, web={}, clippy={}, compile_tests={}, build_e2e={}) | Stage 2 rust={} ({} passed, {} ignored, {} binaries) | Stage 3 e2e={} | TOTAL={}",
        format_secs(stage1_ms),
        format_secs(fmt_ms),
        format_secs(pii_ms),
        format_secs(web_build_ms),
        format_secs(clippy_ms),
        format_secs(compile_tests_ms),
        format_secs(build_e2e_ms),
        format_secs(stage2_ms),
        totals.passed,
        totals.ignored,
        binaries.len(),
        format_secs(e2e_ms),
        format_secs(total_ms),
    );
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{
        TestBinary, binary_priority_rank, format_secs, parse_test_result_counts,
        sort_binaries_heaviest_first,
    };
    use std::path::PathBuf;

    #[test]
    fn sorts_heaviest_binaries_before_small_crates() {
        let mut bins = vec![
            TestBinary {
                crate_name: "t4a-money".into(),
                target_name: "t4a_money".into(),
                manifest_dir: PathBuf::from("crates/t4a-money"),
                executable: PathBuf::from("money.exe"),
            },
            TestBinary {
                crate_name: "t4a-session".into(),
                target_name: "integration".into(),
                manifest_dir: PathBuf::from("crates/t4a-session"),
                executable: PathBuf::from("sess.exe"),
            },
            TestBinary {
                crate_name: "t4a-testkit".into(),
                target_name: "all_states_conformance".into(),
                manifest_dir: PathBuf::from("crates/t4a-testkit"),
                executable: PathBuf::from("conf.exe"),
            },
            TestBinary {
                crate_name: "t4a-cli".into(),
                target_name: "integration".into(),
                manifest_dir: PathBuf::from("crates/t4a-cli"),
                executable: PathBuf::from("cli.exe"),
            },
        ];
        sort_binaries_heaviest_first(&mut bins);
        let names: Vec<_> = bins
            .iter()
            .map(|b| format!("{}/{}", b.crate_name, b.target_name))
            .collect();
        assert_eq!(
            names,
            vec![
                "t4a-testkit/all_states_conformance",
                "t4a-cli/integration",
                "t4a-session/integration",
                "t4a-money/t4a_money",
            ]
        );
        assert!(
            binary_priority_rank("t4a-pdf", "official")
                < binary_priority_rank("t4a-fed-2025", "capital")
        );
    }

    #[test]
    fn parses_cargo_test_summary_lines() {
        let sample = "\
running 128 tests
test a ... ok
test result: ok. 128 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.70s

test result: FAILED. 20 passed; 1 failed; 2 ignored; 0 measured; 0 filtered out; finished in 1.25s
";
        assert_eq!(parse_test_result_counts(sample), (148, 1, 2));
        assert_eq!(format_secs(94_530), "94.53s");
    }
}

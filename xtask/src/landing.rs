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

const DEFAULT_LANDING_WARN_SECS: u64 = 120;

#[derive(Default)]
struct SuiteTotals {
    passed: usize,
    failed: usize,
    ignored: usize,
    timings: Vec<(u128, String)>,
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
        (_, "t4a_states_2025") => 0,
        (_, "all_states_conformance") => 1,
        ("t4a-pdf", "official") => 2,
        ("t4a-cli", "integration") => 3,
        ("t4a-session", "integration") => 4,
        ("t4a-fed-2025", "itemized") => 5,
        (_, "tax_invariants_proptest") => 6,
        ("t4a-fed-2025", "capital") => 7,
        ("t4a-fed-2025", "federal") => 8,
        (_, "t4a_states_2026") => 9,
        ("t4a-fed-2026", "integration") => 10,
        ("t4a-fed-2025", "f8880") => 11,
        (_, "fixture_corpus") => 12,
        ("t4a-fed-2025", "fbar") => 13,
        (_, "states_2026_scenarios") => 14,
        ("t4a-extract", "integration") => 15,
        (_, "formal_drift_conformance") => 16,
        _ => 17,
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

pub(crate) fn compute_parallel_budget(
    cpus: usize,
    jobs: Option<usize>,
    bin_count: usize,
    parallel_with_e2e: bool,
) -> (usize, usize, usize, usize) {
    let (concurrency, per_bin_threads, default_inner_threads, heavy_inner_threads) =
        if parallel_with_e2e {
            (
                jobs.unwrap_or_else(|| (cpus / 4).clamp(2, 5))
                    .min(bin_count),
                (cpus / 4).clamp(4, 6),
                (cpus / 6).clamp(2, 4),
                (cpus / 3).clamp(4, 8),
            )
        } else if cpus <= 4 {
            // Keep 4-vCPU CI runners saturated (Run 2 measured 191.78s at (2,2,2,3) vs 162.85s baseline).
            (jobs.unwrap_or(2).min(bin_count), 4, 3, 4)
        } else {
            (
                jobs.unwrap_or_else(|| (cpus / 4).clamp(2, 4))
                    .min(bin_count),
                (cpus / 3).clamp(4, 6),
                (cpus / 4).clamp(3, 5),
                (cpus / 2).clamp(4, 8),
            )
        };
    (
        concurrency,
        per_bin_threads,
        default_inner_threads,
        heavy_inner_threads,
    )
}

fn execute_binaries_parallel(
    binaries: &[TestBinary],
    jobs: Option<usize>,
    parallel_with_e2e: bool,
) -> Result<SuiteTotals, String> {
    if binaries.is_empty() {
        return Err("no workspace test binaries found".to_string());
    }
    let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
    let (concurrency, per_bin_threads, default_inner_threads, heavy_inner_threads) =
        compute_parallel_budget(cpus, jobs, binaries.len(), parallel_with_e2e);

    let next_idx = AtomicUsize::new(0);
    let any_failed = AtomicBool::new(false);
    let totals = Mutex::new(SuiteTotals::default());

    std::thread::scope(|scope| {
        for _ in 0..concurrency {
            scope.spawn(|| {
                let mut local_passed = 0usize;
                let mut local_failed = 0usize;
                let mut local_ignored = 0usize;
                let mut local_timings = Vec::new();
                let mut local_failures = Vec::new();
                loop {
                    let idx = next_idx.fetch_add(1, Ordering::Relaxed);
                    if idx >= binaries.len() {
                        break;
                    }
                    let bin = &binaries[idx];
                    let label = format!("{} ({})", bin.crate_name, bin.target_name);
                    let inner_threads = if matches!(
                        bin.target_name.as_str(),
                        "all_states_conformance" | "official"
                    ) {
                        heavy_inner_threads
                    } else {
                        default_inner_threads
                    };
                    let bin_started = Instant::now();
                    let res = Command::new(&bin.executable)
                        .arg(format!("--test-threads={per_bin_threads}"))
                        .current_dir(&bin.manifest_dir)
                        .env("CARGO_MANIFEST_DIR", &bin.manifest_dir)
                        .env("T4A_INNER_THREADS", inner_threads.to_string())
                        .output();
                    let bin_ms = bin_started.elapsed().as_millis();
                    local_timings.push((bin_ms, label.clone()));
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
                                local_failures.push((label, combined, out.status.code()));
                            }
                        }
                        Err(err) => {
                            any_failed.store(true, Ordering::Relaxed);
                            local_failed += 1;
                            local_failures.push((
                                label,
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
                guard.timings.extend(local_timings);
                guard.failed_outputs.extend(local_failures);
            });
        }
    });

    let mut summary = totals.into_inner().expect("suite totals lock poisoned");
    summary
        .timings
        .sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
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
    let totals = match execute_binaries_parallel(&binaries, jobs, false) {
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
    if !totals.timings.is_empty() {
        let top: Vec<String> = totals
            .timings
            .iter()
            .take(5)
            .map(|(ms, name)| format!("{name}={}", format_secs(*ms)))
            .collect();
        println!("test-fast slowest: {}", top.join(", "));
    }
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
    let cpus = std::thread::available_parallelism().map_or(2, |n| n.get());
    let started = Instant::now();
    let mut cmd = Command::new("node");
    cmd.arg(&pw_cli)
        .arg("test")
        .env("T4A_E2E_FAST_REPORTER", "1")
        .current_dir(&app_dir);
    if std::env::var_os("PW_WORKERS").is_none() {
        cmd.env("PW_WORKERS", (cpus / 3).clamp(2, 6).to_string());
    }
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn node playwright test: {e}"))?;
    let elapsed_ms = started.elapsed().as_millis();
    if !status.success() {
        return Err(format!("Playwright E2E failed (exit {:?})", status.code()));
    }
    Ok(elapsed_ms)
}

pub(crate) fn resolve_warn_threshold_ms(env_val: Option<&str>) -> u128 {
    let secs = env_val
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(DEFAULT_LANDING_WARN_SECS);
    u128::from(secs) * 1000
}

pub(crate) fn format_landing_budget_warning(
    total_ms: u128,
    threshold_ms: u128,
    stage1_ms: u128,
    stage2_ms: u128,
    stage3_ms: u128,
    slowest_binaries: &[(u128, String)],
) -> Option<String> {
    if total_ms <= threshold_ms {
        return None;
    }
    let mut lines = vec![
        format!(
            "WARNING: verify-landing exceeded the 2-minute performance budget ({} > {}).",
            format_secs(total_ms),
            format_secs(threshold_ms),
        ),
        "Action required: optimize test / build performance so landing stays under 2 minutes."
            .to_string(),
        format!(
            "Breakdown: Stage 1 (lint/build)={} | Stage 2 (rust tests)={} | Stage 3 (playwright e2e)={}",
            format_secs(stage1_ms),
            format_secs(stage2_ms),
            format_secs(stage3_ms),
        ),
    ];
    if !slowest_binaries.is_empty() {
        let top: Vec<String> = slowest_binaries
            .iter()
            .take(5)
            .map(|(ms, name)| format!("{name}={}", format_secs(*ms)))
            .collect();
        lines.push(format!("Slowest Rust test binaries: {}", top.join(", ")));
    }
    Some(lines.join("\n"))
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
                // `cargo test --workspace --no-run` already builds `t4a` (`CARGO_BIN_EXE_t4a`).
                // Pass `--workspace` here too so Cargo reuses unified workspace feature rlibs
                // instead of recompiling all crates for a single package.
                let t4a_exe =
                    root.join("target/debug")
                        .join(if cfg!(windows) { "t4a.exe" } else { "t4a" });
                let build_e2e_ms = if t4a_exe.is_file() {
                    run_cmd_captured(
                        "cargo",
                        &["build", "--profile", "test", "--workspace", "--examples"],
                        &root,
                    )?
                } else {
                    run_cmd_captured(
                        "cargo",
                        &[
                            "build",
                            "--profile",
                            "test",
                            "--workspace",
                            "--examples",
                            "--bins",
                        ],
                        &root,
                    )?
                };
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

    // Stages 2+3: Run parallel workspace test binaries and Playwright E2E concurrently
    // (`ui_driver`, `t4a`, and `app/build` are already built in Stage 1).
    let parallel_started = Instant::now();
    let (rust_res, e2e_res) = std::thread::scope(|scope| {
        let rust_handle = scope.spawn(|| {
            let t = Instant::now();
            let res = execute_binaries_parallel(&binaries, jobs, true);
            (res, t.elapsed().as_millis())
        });
        let e2e_handle = scope.spawn(|| run_playwright_e2e(&root));
        (
            rust_handle.join().expect("rust test thread panicked"),
            e2e_handle.join().expect("playwright e2e thread panicked"),
        )
    });
    let parallel_ms = parallel_started.elapsed().as_millis();

    let mut stage23_failed = false;
    let (totals_opt, rust_ms) = rust_res;
    let totals = match totals_opt {
        Ok(t) => {
            if t.failed > 0 || !t.failed_outputs.is_empty() {
                stage23_failed = true;
            }
            Some(t)
        }
        Err(err) => {
            eprintln!("verify-landing: {err}");
            stage23_failed = true;
            None
        }
    };
    let e2e_ms = match e2e_res {
        Ok(ms) => ms,
        Err(err) => {
            eprintln!("verify-landing: {err}");
            stage23_failed = true;
            0
        }
    };
    if stage23_failed {
        return ExitCode::FAILURE;
    }
    let totals = totals.expect("totals present when stage23 succeeded");

    let total_ms = total_started.elapsed().as_millis();
    println!(
        "verify-landing: Stage 1={} (fmt={}, pii={}, web={}, clippy={}, compile_tests={}, build_e2e={}) | Stage 2+3 parallel={} (rust={}: {} passed, {} ignored, {} binaries; e2e={}) | TOTAL={}",
        format_secs(stage1_ms),
        format_secs(fmt_ms),
        format_secs(pii_ms),
        format_secs(web_build_ms),
        format_secs(clippy_ms),
        format_secs(compile_tests_ms),
        format_secs(build_e2e_ms),
        format_secs(parallel_ms),
        format_secs(rust_ms),
        totals.passed,
        totals.ignored,
        binaries.len(),
        format_secs(e2e_ms),
        format_secs(total_ms),
    );
    let warn_env = std::env::var("T4A_VERIFY_LANDING_WARN_SECS").ok();
    let threshold_ms = resolve_warn_threshold_ms(warn_env.as_deref());
    if let Some(warning) = format_landing_budget_warning(
        total_ms,
        threshold_ms,
        stage1_ms,
        rust_ms,
        e2e_ms,
        &totals.timings,
    ) {
        eprintln!("{warning}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{
        DEFAULT_LANDING_WARN_SECS, TestBinary, binary_priority_rank, compute_parallel_budget,
        format_landing_budget_warning, format_secs, parse_test_result_counts,
        resolve_warn_threshold_ms, sort_binaries_heaviest_first,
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
            binary_priority_rank("t4a-states-2025", "t4a_states_2025")
                < binary_priority_rank("t4a-pdf", "official")
        );
        assert!(
            binary_priority_rank("t4a-pdf", "official")
                < binary_priority_rank("t4a-fed-2025", "capital")
        );
    }

    #[test]
    fn landing_budget_warning_triggers_only_above_threshold() {
        assert_eq!(
            resolve_warn_threshold_ms(None),
            u128::from(DEFAULT_LANDING_WARN_SECS) * 1000
        );
        assert_eq!(resolve_warn_threshold_ms(Some("")), 120_000);
        assert_eq!(resolve_warn_threshold_ms(Some("0")), 120_000);
        assert_eq!(resolve_warn_threshold_ms(Some("bad")), 120_000);
        assert_eq!(resolve_warn_threshold_ms(Some("95")), 95_000);

        let slowest = vec![
            (18_420, "t4a-testkit (all_states_conformance)".to_string()),
            (11_150, "t4a-cli (integration)".to_string()),
            (8_030, "t4a-session (integration)".to_string()),
        ];
        assert!(
            format_landing_budget_warning(119_999, 120_000, 10_000, 50_000, 59_999, &slowest)
                .is_none()
        );
        assert!(
            format_landing_budget_warning(120_000, 120_000, 10_000, 50_000, 60_000, &slowest)
                .is_none()
        );
        let warning =
            format_landing_budget_warning(120_001, 120_000, 10_000, 50_000, 60_001, &slowest)
                .expect("expected warning above threshold");
        assert!(
            warning.contains("WARNING: verify-landing exceeded the 2-minute performance budget")
        );
        assert!(warning.contains("Action required: optimize test / build performance"));
        assert!(warning.contains("Stage 1 (lint/build)=10.00s"));
        assert!(warning.contains("Stage 2 (rust tests)=50.00s"));
        assert!(warning.contains("Stage 3 (playwright e2e)=60.00s"));
        assert!(warning.contains("t4a-testkit (all_states_conformance)=18.42s"));
        assert!(warning.contains("t4a-cli (integration)=11.15s"));
    }

    #[test]
    fn computes_parallel_budget_for_ci_and_workstation_hosts() {
        // 4-vCPU CI runner running `test-fast`: keep runner saturated without inner explosion.
        assert_eq!(compute_parallel_budget(4, None, 84, false), (2, 4, 3, 4));
        // Respect explicit --jobs override and cap at binary count.
        assert_eq!(compute_parallel_budget(4, Some(1), 84, false), (1, 4, 3, 4));
        assert_eq!(compute_parallel_budget(4, None, 1, false), (1, 4, 3, 4));
        // 20-core workstation preserves existing throughput budgets.
        assert_eq!(compute_parallel_budget(20, None, 84, false), (4, 6, 5, 8));
        assert_eq!(compute_parallel_budget(20, None, 84, true), (5, 5, 3, 6));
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

use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use t4a_cli::{check_diagnostics, check_expected, run_scenario};
use t4a_graph::Diagnostic;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn collect_toml_recursive(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.map(|entry| entry.unwrap().path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_toml_recursive(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "toml") {
            out.push(path);
        }
    }
}

#[test]
fn every_2025_public_fixture_passes_cli_check() {
    let mut all_paths = Vec::new();
    for (corpus, dir) in [
        ("ats", root().join("fixtures/ats/2025")),
        ("ats-2026", root().join("fixtures/ats/2026")),
        ("synthetic", root().join("fixtures/synthetic/2025")),
        ("synthetic-2026", root().join("fixtures/synthetic/2026")),
    ] {
        let mut paths: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect();
        paths.sort();
        assert!(!paths.is_empty(), "empty fixture corpus: {}", dir.display());
        if corpus == "ats" {
            for number in ["01", "02", "03", "04", "05", "08", "12", "13"] {
                assert!(paths.contains(&dir.join(format!("ats-2025-s{number}.toml"))));
            }
        }
        if corpus == "ats-2026" {
            for number in ["01", "02", "03", "04", "05", "06", "12", "13", "14"] {
                assert!(paths.contains(&dir.join(format!("ats-2026-s{number}.toml"))));
            }
        }
        all_paths.extend(paths);
    }
    let states_dir = root().join("fixtures/states/2025");
    if states_dir.is_dir() {
        collect_toml_recursive(&states_dir, &mut all_paths);
    }
    let states_2026_dir = root().join("fixtures/states/2026");
    if states_2026_dir.is_dir() {
        collect_toml_recursive(&states_2026_dir, &mut all_paths);
    }
    let workers = std::env::var("T4A_INNER_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .min(all_paths.len().max(1));
    let next = AtomicUsize::new(0);
    let failures = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut worker_failures = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= all_paths.len() {
                            break;
                        }
                        check_fixture(&all_paths[idx], &mut worker_failures);
                    }
                    worker_failures
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));

    // Verify the compiled `t4a check` binary end-to-end on one representative fixture without
    // spawning 345 redundant child processes.
    let smoke = root().join("fixtures/ats/2025/ats-2025-s01.toml");
    let output = Command::new(env!("CARGO_BIN_EXE_t4a"))
        .arg("check")
        .arg(&smoke)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}:\n{}\n{}",
        smoke.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn check_fixture(path: &std::path::Path, failures: &mut Vec<String>) {
    match run_scenario(path) {
        Ok((scenario, graph, diagnostics)) => {
            assert!(
                !scenario.expected.is_empty(),
                "vacuous oracle: {}",
                path.display()
            );
            let mut mismatches = check_expected(&scenario, &graph);
            mismatches.extend(check_diagnostics(&scenario, &diagnostics));
            if !mismatches.is_empty() {
                failures.push(format!(
                    "{}:\n  {}",
                    path.display(),
                    mismatches.join("\n  ")
                ));
            }
        }
        Err(err) => {
            failures.push(format!("{}: {err}", path.display()));
        }
    }
}

#[test]
fn unsupported_oracles_require_exact_boundaries_and_never_accept_errors() {
    let (scenario, _, diagnostics) =
        run_scenario(root().join("fixtures/ats/2025/ats-2025-s13.toml")).unwrap();
    assert!(check_diagnostics(&scenario, &diagnostics).is_empty());

    // A newly supported attachment must force a review of the old oracle.
    assert!(!check_diagnostics(&scenario, &[]).is_empty());
    let mut changed = diagnostics.clone();
    changed.push(Diagnostic::unsupported(
        "new boundary",
        vec!["us.new".into()],
        None,
    ));
    assert!(!check_diagnostics(&scenario, &changed).is_empty());
    changed = diagnostics.clone();
    changed.push(Diagnostic::error(
        "invalid input",
        vec!["us.f8911".into()],
        None,
    ));
    assert!(!check_diagnostics(&scenario, &changed).is_empty());

    let mut undeclared = scenario;
    undeclared.meta.expected_unsupported.clear();
    assert!(!check_diagnostics(&undeclared, &diagnostics).is_empty());
}

#[test]
fn unread_facts_fail_unless_recorded_and_recorded_facts_must_stay_unread() {
    let run = |recorded_only: &str| {
        let path = std::env::temp_dir().join(format!(
            "t4a-unread-{}-{}.toml",
            std::process::id(),
            recorded_only.len()
        ));
        std::fs::write(
            &path,
            format!(
                "[meta]\nid = \"unread\"\ntax_year = 2025\njurisdictions = [\"us\"]\n\
                 recorded_only = [{recorded_only}]\n\n[facts]\n\
                 \"us.filing_status\" = \"single\"\n\"us.state_local_taxes_paid\" = \"10\"\n"
            ),
        )
        .unwrap();
        let (scenario, _, diagnostics) = run_scenario(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        check_diagnostics(&scenario, &diagnostics)
            .into_iter()
            .filter(|f| f.contains("us.state_local_taxes_paid") || f.contains("recorded_only"))
            .collect::<Vec<_>>()
    };
    // A misspelled id that nothing reads is an error, not a silent no-op.
    assert_eq!(run("").len(), 1);
    // A source fact deliberately kept verbatim is allowed when declared.
    assert!(run("\"us.state_local_taxes_paid\"").is_empty());
    // Declaring a fact a rule reads is stale and must be reviewed.
    assert_eq!(
        run("\"us.state_local_taxes_paid\", \"us.filing_status\"").len(),
        1
    );
}

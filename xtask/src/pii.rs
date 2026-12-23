//! PII guard. Real taxpayer data must never be committed; this is the backstop.
//!
//! Flags, per line of every text file:
//! - SSN/ITIN-shaped numbers (`ddd-dd-dddd`, `ddd dd dddd`);
//! - EIN-shaped numbers (`dd-ddddddd`);
//! - any term from the local denylist (names, street, employer, account numbers), read from
//!   `$T4A_PII_DENYLIST` or `~/.taxreturn4all/pii-denylist.txt`. The denylist itself lives outside
//!   the repo because it *is* PII.
//!
//! Also flags any PDF outside `forms/official/` (filled PDFs carry the taxpayer's data).
//!
//! A line containing the marker `pii-ok` is exempt — use it only for obviously fictitious values
//! (e.g. IRS ATS scenario SSNs), and say why in the same comment.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};

use regex::Regex;

use crate::git;

const ALLOW_MARKER: &str = "pii-ok";
const OFFICIAL_PDF_DIR: &str = "forms/official/";

struct Finding {
    path: String,
    line: usize,
    kind: &'static str,
}

fn may_contain_ssn_or_ein(line: &str) -> bool {
    let bytes = line.as_bytes();
    if bytes.len() < 10 {
        return false;
    }
    let mut digits = 0usize;
    let mut has_sep = false;
    for &b in bytes {
        if b.is_ascii_digit() {
            digits += 1;
        } else if b == b'-' || b == b' ' {
            has_sep = true;
        }
        if digits >= 9 && has_sep {
            return true;
        }
    }
    false
}

pub fn run(staged: bool) -> ExitCode {
    let denylist = load_denylist();
    let patterns = [
        (
            "SSN/ITIN-shaped number",
            Regex::new(r"\b\d{3}[- ]\d{2}[- ]\d{4}\b").unwrap(),
        ),
        ("EIN-shaped number", Regex::new(r"\b\d{2}-\d{7}\b").unwrap()),
    ];

    let paths = list_paths(staged);
    let next = AtomicUsize::new(0);
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(paths.len().max(1));

    let mut findings: Vec<Finding> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut local_findings = Vec::new();
                    loop {
                        let idx = next.fetch_add(1, Ordering::Relaxed);
                        if idx >= paths.len() {
                            break;
                        }
                        let path = &paths[idx];
                        if path.to_ascii_lowercase().ends_with(".pdf")
                            && !path.starts_with(OFFICIAL_PDF_DIR)
                        {
                            local_findings.push(Finding {
                                path: path.clone(),
                                line: 0,
                                kind: "PDF outside forms/official/",
                            });
                            continue;
                        }
                        let Some(bytes) = read_blob(path, staged) else {
                            continue;
                        };
                        if bytes.contains(&0) {
                            continue; // binary
                        }
                        let text = String::from_utf8_lossy(&bytes);
                        for (line_idx, line) in text.lines().enumerate() {
                            if line.contains(ALLOW_MARKER) {
                                continue;
                            }
                            if may_contain_ssn_or_ein(line) {
                                for (kind, re) in &patterns {
                                    if re.is_match(line) {
                                        local_findings.push(Finding {
                                            path: path.clone(),
                                            line: line_idx + 1,
                                            kind,
                                        });
                                    }
                                }
                            }
                            if !denylist.is_empty() {
                                let lower = line.to_lowercase();
                                if denylist.iter().any(|term| lower.contains(term)) {
                                    local_findings.push(Finding {
                                        path: path.clone(),
                                        line: line_idx + 1,
                                        kind: "denylisted term",
                                    });
                                }
                            }
                        }
                    }
                    local_findings
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap())
            .collect()
    });
    findings.sort_by(|a, b| (&a.path, a.line, a.kind).cmp(&(&b.path, b.line, b.kind)));

    if findings.is_empty() {
        println!("pii-scan: {} file(s) clean", paths.len());
        return ExitCode::SUCCESS;
    }
    eprintln!(
        "pii-scan: possible PII found — not committing. Matched text is deliberately not printed."
    );
    for f in &findings {
        eprintln!("  {}:{}  {}", f.path, f.line, f.kind);
    }
    eprintln!(
        "If a match is fictitious (e.g. an IRS test-scenario SSN), add `{ALLOW_MARKER}` with a reason on that line."
    );
    ExitCode::FAILURE
}

fn list_paths(staged: bool) -> Vec<String> {
    let out = if staged {
        git(&[
            "diff",
            "--cached",
            "--name-only",
            "--diff-filter=ACMR",
            "-z",
        ])
    } else {
        git(&["ls-files", "-z"])
    };
    out.split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned())
        .collect()
}

fn read_blob(path: &str, staged: bool) -> Option<Vec<u8>> {
    if staged {
        Some(git(&["show", &format!(":{path}")]))
    } else {
        std::fs::read(crate::repo_root().join(path)).ok()
    }
}

fn denylist_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("T4A_PII_DENYLIST") {
        return Some(PathBuf::from(p));
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    Some(
        Path::new(&home)
            .join(".taxreturn4all")
            .join("pii-denylist.txt"),
    )
}

fn load_denylist() -> Vec<String> {
    let Some(path) = denylist_path() else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    text.lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

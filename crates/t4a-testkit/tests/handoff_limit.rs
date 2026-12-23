//! Repository check enforcing the `HANDOFF.md` line-count budget from `AGENTS.md`.
//!
//! - `< 200` lines: passes cleanly.
//! - `200..=250` lines: passes with a warning to stderr.
//! - `> 250` lines: fails the test suite (and therefore landing).

use std::path::{Path, PathBuf};

const HANDOFF_TARGET_MAX_LINES: usize = 200;
const HANDOFF_HARD_MAX_LINES: usize = 250;

#[derive(Debug, PartialEq, Eq)]
enum LineCheck {
    Clean,
    Warning(String),
    ExceedsLimit(String),
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn evaluate_handoff_lines(line_count: usize) -> LineCheck {
    if line_count > HANDOFF_HARD_MAX_LINES {
        LineCheck::ExceedsLimit(format!(
            "HANDOFF.md has {line_count} lines, exceeding the {HANDOFF_HARD_MAX_LINES}-line \
             landing limit (target < {HANDOFF_TARGET_MAX_LINES}). Move older entries to \
             docs/activity_history.md."
        ))
    } else if line_count >= HANDOFF_TARGET_MAX_LINES {
        LineCheck::Warning(format!(
            "WARNING: HANDOFF.md has {line_count} lines (target < {HANDOFF_TARGET_MAX_LINES}; \
             > {HANDOFF_HARD_MAX_LINES} fails tests). Move older entries to \
             docs/activity_history.md."
        ))
    } else {
        LineCheck::Clean
    }
}

#[test]
fn handoff_md_stays_within_line_limit() {
    let root = repo_root();
    let handoff_path = root.join("HANDOFF.md");
    let history_path = root.join("docs/activity_history.md");

    let handoff = std::fs::read_to_string(&handoff_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", handoff_path.display()));
    let history = std::fs::read_to_string(&history_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", history_path.display()));
    assert!(
        !history.trim().is_empty(),
        "{} must not be empty",
        history_path.display()
    );

    let line_count = handoff.lines().count();
    match evaluate_handoff_lines(line_count) {
        LineCheck::Clean => {}
        LineCheck::Warning(msg) => eprintln!("{msg}"),
        LineCheck::ExceedsLimit(msg) => panic!("{msg}"),
    }
}

#[test]
fn handoff_line_thresholds_match_policy() {
    assert_eq!(evaluate_handoff_lines(0), LineCheck::Clean);
    assert_eq!(evaluate_handoff_lines(199), LineCheck::Clean);

    assert!(matches!(evaluate_handoff_lines(200), LineCheck::Warning(_)));
    assert!(matches!(evaluate_handoff_lines(250), LineCheck::Warning(_)));

    assert!(matches!(
        evaluate_handoff_lines(251),
        LineCheck::ExceedsLimit(_)
    ));
}

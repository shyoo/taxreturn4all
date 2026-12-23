# Review of delegated comparison tooling (t1280)

Coordinator decision, 2026-10-29: set aside commit `6b709ae` on
`warmstart/t1280-use-requested-antigravity-3-8-flash-high`. Do not merge or use it
for private parity. No replacement implementation was written during review.
The worker's final five branch checks passed; the findings below are gaps in
behavior and coverage, not a claim that those checks failed.

## Blocking findings

1. **Expected values can conceal an engine mismatch.** In
   `compare_scenario_with_extracted`, `matches` is true when either the computed
   value equals the target OR `scenario.expected[line_id]` equals the target.
   For example, a computed wage of 80,000 with expected and extracted wages of
   99,999 is labeled Matching. The comparison must depend on the computed value;
   expectations may be reported separately but cannot establish engine parity.
   Existing mismatch tests do not alter scenario.expected to match the target.

2. **Output may overwrite an input.** `run_comparison_cli` reads both source files,
   then calls `fs::write(out_path, ...)` without checking whether the destination
   aliases the scenario or extracted file. An external --out equal to either input
   passes the repository guard and destroys that source. The preservation test
   uses three distinct paths and misses this case. Revision must protect input
   aliases, including filesystem aliases, before writing any report.

3. **Coverage metadata and dependency treatment are unreliable.**
   `ReviewedCoverage::is_unimplemented_boundary` declares `us.sch2.l4`
   unsupported and describes it as premium-tax-credit repayment; the actual
   `sch2.rs` registers it as implemented self-employment tax from `us.schse.l12`.
   The real repayment boundary is `us.sch2.l2`. The table also omits the Schedule E
   form prefix. Nonzero downstream amounts only check observed diagnostics, while
   zero downstream amounts additionally treat every cataloged absent boundary as
   unresolved. Thus an omitted rental can leave a nonzero AGI looking resolved,
   while an unrelated absent unsupported form can block an otherwise resolved
   zero. Dependency resolution needs explicit applicable evidence/coverage states,
   tested against both zero and nonzero affected totals.

## Required before reconsideration

Add synthetic regressions for all three findings, independently review the
coverage metadata against registered rules, and rerun all five project checks.
Also review classification precedence: a missing extracted target currently
hides unsupported/missing-evidence status, and the form-line selector accepts
many non-form internal facts. Preserve sanitized errors, local-only operation,
external detailed reports, and explicit limits on parity claims.

Name t1280 in the next `land_work` call's `set_aside`. Passing the existing test
suite does not establish that this tool is safe or accurate enough for the
private baseline.

## Replacement for synthetic runs (t1287, 2026-10-30)

`t4a parity` (`crates/t4a-cli/src/parity.rs`) was written fresh rather than revising
`6b709ae`, and it is restricted to synthetic scenario provenance. Regressions in
`crates/t4a-cli/tests/parity.rs` cover the three findings:

1. A line matches only when the oracle's printed value equals ours. `[expected]` is not
   read.
2. Reports open with `create_new` and refuse repository paths, so an alias of either
   input fails without writing.
3. Instead of a hand-kept coverage table, any Error or Unsupported diagnostic makes the
   whole run not comparable.

It does not establish anything about the private baseline, which still needs its own
reviewed tool.

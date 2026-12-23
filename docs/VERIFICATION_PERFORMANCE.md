# Verification performance

Keep the landing checks in Project Settings (or run the full workspace checks in `AGENTS.md`):

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo xtask pii-scan
npm --prefix app run test:e2e
```

## Current optimization status (`2026-11-21`+)

- **`t4a-graph` & `t4a-session` speedups:** `topo_index` (`O(N)` dirty vector in `propagate_recompute`
  and allocation-free `recompute_all`), `Graph::register_batch` (used by `t4a-fed-2025` and
  `t4a-fed-2026`), `Graph::set_input_deferred` during load/reopen, cached `StateRegistry` and base
  `(Graph, InterviewRegistry)` session templates, and zero-copy `Session::{save,open}_return_bytes`.
- **Test profile & parallel runners:** Scoped `[profile.test.package.*]` `opt-level = 3` for heavy
  pure third-party crates (`argon2`, `blake2`, `chacha20poly1305`, `lopdf`, `flate2`, `miniz_oxide`,
  `serde_json`, `toml`) while keeping `opt-level = 1` + debug/overflow assertions on all workspace
  crates; parallelized `t4a-testkit::all_states_conformance` and `t4a-cli::fixture_corpus`; and
  scaled `app/playwright.config.ts` local workers.
- These cut `cargo test --workspace` from ~`478s` to ~`79s` (`6.1x`, `all_states_conformance`
  `14.6x` faster from `389.3s` to `26.6s` on the 52-state suite).

## Baseline history (`2026-11-03`)

The root Cargo manifest gives the test profile basic optimization (`opt-level = 1`).
Debug assertions and integer overflow checks stay enabled, including the graph's
undeclared-dependency read checks. No scenarios, assertions or doctests are skipped.
The first run after changing the profile rebuilds test artifacts; subsequent runs
reuse them. The browser check also builds its Rust driver and CLI with
`--profile test`, retaining the same `target/debug` executable paths and safety
checks while avoiding unoptimized engine execution. Development and release
profile settings are unchanged.

Cargo already runs tests within an executable in parallel, but executes test
executables sequentially. Increasing `cargo test -j` controls build concurrency;
it does not parallelize those executables. The seven parity PDF scenarios are
individual tests so the standard test harness can schedule them concurrently.
Each scenario uses a distinct temporary PDF path. The public fixture corpus runs
read-only CLI checks in at most four workers (or fewer on smaller machines), waits
for all workers, and collects failures in fixture order. Every fixture still runs.

Run the browser check after the Rust suite. On Windows, rebuilding the CLI while
the corpus is executing it can fail with Access Denied on `target/debug/t4a.exe`.
The browser suite already uses two Playwright workers. Concurrent Cargo commands
also contend for the same build-directory lock.

For measurements, record the Cargo `Finished` build time separately from test
execution time. Each executable's `test result` summary gives its wall time;
the complete command's wall time includes compilation and doctests. Avoid running
other CPU-heavy checks during a timing comparison. Cold and cached runs should
be reported separately.

Measured on Windows with 20 logical processors (2026-11-03):

| Test executable | Unoptimized, original | Optimized, original serial loops | Optimized, parallel cases |
| --- | ---: | ---: | ---: |
| FTB 3532 (12 tests) | 13.59 s | 4.31 s | 4.04 s |
| Public fixture corpus (55 fixtures, 3 tests) | Not completed | 61.45 s | 19.29 s |
| CLI parity/PDF comparisons (13 tests → 19 tests) | Not completed | 42.24 s | 10.49 s |

The unoptimized workspace run was stopped after collecting the FTB measurement;
it is not a fresh measurement of the previously reported 15–17 minute suite.
The profile-only run was stopped after the serial-loop measurements. The final
configuration is validated with a complete workspace run. The first optimized
build took 50.18 seconds; rebuilding only the changed tests took 1.96 seconds.
The complete final `cargo test --workspace` command passed 416 tests in 273.23
seconds (4 minutes 33 seconds), including the 1.96-second incremental build and
doctests. This is the Rust command's time, not the entire landing pipeline's time.

The browser command passed all ten scenarios in 195.14 seconds with its original
unoptimized engine, then 107.35 seconds with `--profile test`, including the first
optimized driver/CLI builds. Playwright's test-run portion fell from 3.2 minutes
to 1.4 minutes; worker count, timeouts, retries and assertions are unchanged.
Formatting, workspace Clippy with warnings denied, and the PII scan also pass.

If cross-executable scheduling is still needed, evaluate [cargo-nextest](https://nexte.st/)
with bounded concurrency and explicit resource limits for PDF/encryption tests. Keep
`cargo test --workspace --doc` as a separate check because nextest does not replace
doctests. This would require installing a runner and changing the Warmstart checks;
the current improvements use the existing commands and toolchain.

References: [Cargo test execution](https://doc.rust-lang.org/cargo/commands/cargo-test.html),
[Cargo profile settings](https://doc.rust-lang.org/cargo/reference/profiles.html).

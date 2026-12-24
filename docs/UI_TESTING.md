# Automated UI scenarios

Run from `app/` with Rust stable and Node 22.12+ or Node 24:

```sh
npm ci
npx playwright install chromium
npm run test:e2e
```

On Linux use `npx playwright install --with-deps chromium` for browser system dependencies.
The command builds the Rust session driver and `t4a` CLI (for PDF read-back), starts Vite on a dedicated port 4173 and runs Chromium.
No installed desktop app is required. Run separately from `npm run build`/`npm run check`, which
rewrite SvelteKit generated files. On Windows finish Cargo builds first: the linker cannot replace
a running driver executable.

```sh
npm run test:e2e:headed
npm run test:e2e -- --grep "vehicles"
npm run test:e2e:types
npm run test:e2e:report
```

`app/e2e/driver.ts` supplies a fresh real Rust Session process and temporary directory per test.
A browser-only Tauri invoke shim forwards the production `TauriEngine` client's commands over stdio
to `crates/t4a-session/examples/ui_driver.rs`. The application has no test route or test mode.
Native file pickers return a synthetic temporary path; encryption, disk saves, reopen, tax rules,
interview generation and PDF output are real. The driver can inject a failed answer/refresh or delay
a mutation to exercise recovery. Unknown commands fail instead of returning demo data.

| Scenario | Regression detected |
|---|---|
| W-2 through forms and PDF | Document edits do not reach the reviewed 1040 oracle, meter/forms diverge, explanations or export break |
| Three students, remove middle | Survivor's expenses/identity change, evidence disappears or navigation loses answers |
| Keyboard add, pending and limits | Keyboard action/focus breaks, duplicate mutation creates extra entries, maximum/re-add breaks |
| Three businesses and vehicles | Vehicle moves to wrong business, switching leaks values, removed inputs reappear |
| Document reassignment | Referenced business can be removed or count selector routes documents incorrectly |
| Failed answer and retry | Draft disappears on navigation, list/save accepts unsaved input, retry fails |
| Failed question refresh | Stale inputs stay editable or retry fails to restore current entries |
| Encrypted reopen in fresh process/browser | Identity leaks in plaintext, wrong passphrase succeeds, answers/empty entries disappear |
| Direct File EIC pilot (AGI above earned income) | Interview/W-2/1099-G entry stops reaching the cited TY2025 EIC oracle, export prints while EIC evidence or Form 8862 is unresolved, refusal is silent, printed 1040 fields diverge |
| P07 household | Household entry or source-derived Federal/CA totals regress; student evidence disappears through encrypted reopen; mapped 3532/PDF lines differ |
| EIC boundary on a shared line (Schedule E) | An EIC Unsupported boundary reported on a line other rules share (Schedule 1 line 5) stops refusing export, or the refusal does not name it |

The W-2 oracle comes from `fixtures/synthetic/2025/federal-single-standard.toml`, including its cited
derivation. The EIC pilot oracle is `fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml`
(derivation in `research/PUBLIC-EIC-PILOT-IMPLEMENTATION.md`); that scenario unchecks California,
answers every fact through interview radios/date input and the W-2/1099-G box editors, checks that
three unresolved states (no SSN confirmation, no main-home confirmation, Form 8862 required) show
an alert and write no file, then reads the exported flattened 1040/Schedule 1 back with
`t4a extract` (built by `npm run test:e2e`). Review oracle changes together with browser assertions. These scenarios complement the
calculation corpus and PDF round-trip tests.

Failures retain a screenshot, DOM error context and trace in `app/test-results/`; the HTML report
lives in `app/playwright-report/`. Both are gitignored. Open a trace with
`npx playwright show-trace <path-to-trace.zip>`; see
[Playwright's trace documentation](https://playwright.dev/docs/trace-viewer).
Use synthetic inputs only: traces record screen contents, answers and invocation arguments.
Temporary return/PDF files are removed during teardown.

Add scenarios to the spec files under `app/e2e/` (`scenarios.spec.ts`, `guided_flow.spec.ts`,
`import_flows.spec.ts`, `multi_state_discovery.spec.ts`, `ty2026_flow.spec.ts`, `wave4_flows.spec.ts`,
and `yoy_and_pdf_import.spec.ts` — `27` automated E2E tests total), using `start`, `group`, `question`, `answer` and `add`.
Perform the action under test through the UI; reserve `driver.call` for unrelated prerequisite setup
or assertions on actual engine state. Wait on visible/persisted state instead of sleeps. Focus money
inputs before filling them so focus formatting completes before replacing their text. Uncaught page
errors fail tests. The GitHub Actions UI workflow runs the required Rust checks and UI checks on pushes/pull requests and
retains synthetic failure artifacts for seven days.

For local verification, run `cargo xtask verify-landing` (which runs formatting, Clippy, Rust workspace and Tauri tests, frontend checks, Playwright E2E, and `pii-scan`). GitHub Actions CI runs the same verification suite on pushes and pull requests. Install Chromium once locally (`npx --prefix app playwright install chromium`) before running browser tests.

Remaining: installed WebView/Tauri IPC/resource paths, OS file dialogs, complete-return interview
coverage and human screen-reader usability. The shim exercises real client serialization and engine
behavior but bypasses Tauri's command dispatcher, which has separate IPC tests. Keyboard assertions
do not establish full accessibility conformance.

For staged Windows release checks, native dialogs and explicit manual acceptance boundaries, see
[Desktop validation](DESKTOP_VALIDATION.md). The desktop harness also has a separate
`npm run test:desktop:types` check, which runs in Linux CI; native smoke requires Windows.

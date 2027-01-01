# Tax Return 4 All — Desktop App

A fast, calm, transparent desktop client for independent US federal and state tax return
verification and planning (not recommended for filing; e-file is not supported and there are no
plans to add it). **Tier 1 (primary focus):** Federal, California, New York, and the 9
no-income-tax states. **Tier 2 (best-effort):** all remaining state/territory modules (`53` total
TY2025 jurisdictions with 117 bundled official PDF maps; `42` active and `10` deferred TY2026
jurisdictions). Filled TY2026 PDF forms will become available once final agency forms are ready
(for verification only, not real filing).

## Architecture

- **Desktop Shell**: [Tauri 2](https://v2.tauri.app/) in `src-tauri/` (independent Cargo workspace,
  excluded from the root `Cargo.toml` for fast engine builds).
- **Frontend**: SvelteKit (`@sveltejs/adapter-static`), Svelte 5 runes, and TypeScript strict mode.
- **Engine Client**: Implements [`docs/ENGINE_API.md`](../docs/ENGINE_API.md) (`src/lib/engine/types.ts`):
  - `MockEngine` (`src/lib/engine/mock.ts`): In-memory engine with synthetic responses for standalone
    browser development and Vitest unit tests.
  - `TauriEngine` (`src/lib/engine/tauri.ts`): Dispatches all `58` IPC commands via Tauri `invoke`.
  - `src-tauri/src/{lib,updater}.rs`: Holds `Mutex<t4a_session::Session>` in Tauri managed state and exposes
    all `58` commands wired to `t4a-session`, `t4a-import`, `t4a-agent`, and in-app updates across TY2025 and TY2026 crates.

## Core Features & Screens

1. **Welcome / Start or Open Return (`WelcomeView.svelte`):**
   - Tax year selection (TY2025 full, TY2026 Wave-1/Phase-3) and multi-state picker.
   - Open saved `.t4a` files with native `Browse...` picker and on-demand `UnlockReturnDialog`
     passphrase prompt for encrypted envelopes.
2. **Hybrid Civic Ledger Shell (`Sidebar.svelte`, `TopBar.svelte`, `InspectorPane.svelte`):**
   - Collapsible left navigation rail with inline Federal/State interview outline, slim top bar
     with live `RefundMeter` badges, Undo, and `Ctrl+K`/`Cmd+K` unified Search dialog (screens,
     sections, lines, and all tax fields), and a dockable right Inspector Pane displaying live
     ledger summaries, audit diagnostics, and Explain traces.
3. **Guided Interview (`PersonalWizard.svelte`, `HealthCoverageStep.svelte`, `IncomeHub.svelte`, `TopicHub.svelte`, `InterviewView.svelte`):**
   - Curated 5-step Personal & Family Wizard (including Pub 501 Filing Status recommendation and Step 5 Health Coverage), Income/Topic hubs,
     guided Tier 1/2 wizards, 12-column dense ledger sheets, floating `(i)` Explain popovers, WAI-ARIA roving radio groups,
     manual `<DateInput>`, repeatable lists (`us.person`, `us.edu.student`, `us.schc`, `vehicle`,
     `us.rental.property`), and `AdvancedFieldsDrawer`.
4. **Document Entry & Importers (`DocumentsView.svelte`, `ImportPanels.svelte`, `AiIntakePanel.svelte`):**
   - Box editors for all `16` paper forms: `W-2`, `1099-INT`, `1099-DIV`, `1099-B` (multi-line), `1099-NEC`, `1099-MISC`, `1099-K`, `1099-R`, `1099-G`, `SSA-1099`, `W-2G`, `1098`, `1098-E`, `1098-T`, `1099-SA`, and `5498-SA`.
   - 1099-B CSV brokerage importer (`import_1099b_csv`), prior-year `.t4a` carryover importer
     (`import_prior_return`), offline W-2/1099/1098 PDF scanner (`preview_pdf_documents`), optional
     BYOA AI document intake (off by default, local PII pseudonymization), duplicate detection, and
     encrypted auto-save version history (`HistoryModal.svelte`).
5. **Forms View, Review & YoY (`FormsView.svelte`, `ReviewView.svelte`, `ExplainDrawer.svelte`):**
   - Browse computed Federal and state lines with *"Why this number?"* formula/citation drill-down.
   - Audit KPI strip, filterable diagnostics (`error`, `warning`, `info`, `unsupported`) with Jump-to-Fix,
     and Year-over-Year comparison table (`compare_prior_return`).
6. **Export Filled Tax Forms (PDF) (`ExportView.svelte`):**
   - Refuses export when any `Error` or `Unsupported` diagnostic (or TY2026 pending-forms gate)
     is active; otherwise fills and flattens official AcroForm PDFs in sequence order with a
     "not recommended for filing" cover notice and collapsed optional reference mailing checklist.

## Running the App

### Browser Dev Mode (against `MockEngine`)

```sh
cd app
npm install
npm run dev
```

### Tauri Desktop Shell & Windows Packaging

```sh
cd app
npx tauri dev
```

From the repo root (or via `npm --prefix app run deploy`), `scripts/deploy.ps1` builds and stages
portable/installer artifacts (`-NoRun`, `-Installer`, `-Clean`). See [`docs/DESKTOP_VALIDATION.md`](../docs/DESKTOP_VALIDATION.md).

## Checks & Verification

Run from `app/` (plus `pii-scan` from repository root):

```sh
npm run check                 # TypeScript & Svelte diagnostics
npm run lint                  # ESLint code checks
npm run test                  # Vitest unit tests
npm run test:e2e:types        # Playwright E2E TypeScript check
npm run test:desktop:types    # Desktop smoke TypeScript check
npm run test:e2e              # Playwright Chromium scenarios (uses real Rust ui_driver + t4a)
npm run test:desktop          # Windows release build + WebView2 CDP + native Save/Open smoke
npm run build                 # Production static SPA build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

From repository root: `cargo xtask pii-scan`.

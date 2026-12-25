# Tax Return 4 All — agent guide

How to work in this codebase. Read [`HANDOFF.md`](HANDOFF.md) first: it is the only file that
carries current state (keep it `< 200` lines; historical activity belongs in
[`docs/activity_history.md`](docs/activity_history.md)). Then [`docs/PLAN.md`](docs/PLAN.md)
(roadmap and decisions) and [`docs/CONVENTIONS.md`](docs/CONVENTIONS.md) (line ids, citations,
params, PII, tests).

## Before you start

- Stack: Rust 2024 Cargo workspace (`crates/*`, `xtask`); Tauri 2 + SvelteKit 5 desktop app under
  `app/` (`app/src-tauri/` is an independent Cargo workspace excluded from the root workspace).
- Run `git config core.hooksPath .githooks` once per checkout to enable the PII guard.
- `research/cache/` (or `$T4A_CACHE_DIR`) is downloaded via `cargo xtask fetch-sources`, never
  hand-edited, and gitignored.

## Checks

Run these core workspace checks and make them pass before you report done:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `cargo xtask pii-scan`

When touching `app/` or tax parameters/specs, also run the applicable checks:

- `cargo clippy --manifest-path app/src-tauri/Cargo.toml --all-targets -- -D warnings`
- `cargo test --manifest-path app/src-tauri/Cargo.toml`
- `npm --prefix app run check && npm --prefix app test` (includes `ui_guidelines.spec.ts` static layout guardrails)
- `npm --prefix app run test:e2e`
- **Visual & geometry verification (required whenever changing `app/src/lib/` templates or CSS):** Read [`docs/UI_GUIDELINES.md`](docs/UI_GUIDELINES.md) *before* editing, then inspect rendered screenshots and `uxaudit_probe.mjs` auto-flags (`stretchedInputs`, `stretchedButtons`, `mismatchedQuestionGrids`, `midPageBackButtons`, `horizontalOverflow`) via `node app/scripts/uxaudit_browser.mjs` on every modified screen — Vitest jsdom has no real CSS layout engine and will NOT catch stretched inputs or broken grids.
- `cargo xtask verify-landing` — runs `fmt`, `pii-scan`, `clippy`, parallel Rust tests, and Playwright E2E end-to-end. It enforces a **2-minute (`120s`) performance budget** and emits a `WARNING` with stage timings and the slowest Rust test binaries whenever exceeded (override threshold only for diagnostics via `T4A_VERIFY_LANDING_WARN_SECS`). If that warning fires, optimize test or build performance so landing stays under 2 minutes.
- `cargo xtask verify-formal --z3` (or `--all`) and `cargo xtask coverage-report`

## When you commit

- Work on a branch, never directly on `main`.
- One coherent commit per task where it is safe to squash; explain *why*, not *what*.
- ⛔ Never commit generated output, dependency directories, credentials, or anything gitignored.
- ⛔ Never commit real taxpayer data. Never read any local folder holding real taxpayer returns unless
  you are the coordinating agent running the redacting extractor. Fixtures are synthetic or IRS ATS.
- Update [`HANDOFF.md`](HANDOFF.md) in the same commit with current state and what is next
  (replaced in place, never stacked), and record completed activity in
  [`docs/activity_history.md`](docs/activity_history.md). Keep `HANDOFF.md` under 200 lines
  (`cargo test --workspace` warns at 200–250 lines and fails above 250).

## House rules

- **Make it hard to make a mistake (core design philosophy).** Preventing user omissions and silent
  misentries is the primary design principle of Tax Return 4 All:
  - **Proactive plausibility checks & warnings:** Flag suspiciously incomplete or contradictory
    entries inline with a 1-click fix CTA (e.g., Form 1098 Box 1 interest unusually low relative to
    Box 2 principal or a lone Box 11 acquisition date suggesting a missing 2nd servicer Form 1098;
    capital loss carryover vs `-$3,000` annual deduction confusion).
  - **Clarifying Yes/No gates for trap-prone inputs:** Gate easily misunderstood fields behind
    explicit plain-English Yes/No questions (e.g., *"Did you sell or exchange investments inside
    your HSA?"*, *"Was this mortgage transferred to a new servicer or refinanced?"*, *"Did you pay
    discount points?"*).
  - **Import-complete by default:** Multi-form documents (e.g., consolidated brokerage 1099s)
    extract every nonzero section in one pass by default so users never forget sibling forms.
  - **Source-first guidance (Rule 5c) & actionable attention warnings (Rule 5b):** Always tell the
    user *where* to find the figure and route every warning straight to the offending control.
- **No tax rule from memory.** Every parameter and line formula carries a citation to an IRS / FTB /
  NYS-DTF / state DOR source registered in `research/sources/*.toml`
  ([`docs/CONVENTIONS.md#citations`](docs/CONVENTIONS.md#citations)). If you cannot cite it, emit
  an `unsupported` diagnostic instead of guessing.
- **No floats in tax math.** Use `t4a_money::Money` / `Rate`; `clippy::float_arithmetic` is denied.
- **Year crates are immutable once a year ships.** Fix TY2026 in `t4a-*-2026`, never by editing
  shipped TY2025 tax math in `t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, or `t4a-states-2025`.
- **Clean room.** Commercial tax software may be run only through its ordinary user interface,
  with synthetic inputs, and never to file or pay. No reverse engineering: never inspect its
  binaries, data files, traffic or memory ([`docs/CLEANROOM.md`](docs/CLEANROOM.md)). No code from
  GPL/AGPL projects.
- **Consistent compact UI & independent UX audit.** Before changing any `app/` form, view, or CSS, read
  [`docs/DESIGN.md`](docs/DESIGN.md) and [`docs/UI_GUIDELINES.md`](docs/UI_GUIDELINES.md) (and `/ui-craft`).
  For comprehensive human-lens, anti-AI-slop, and WCAG 2.2 AA auditing, run `/uxaudit` (mirrored in
  `.claude/skills/uxaudit/` and `.agents/skills/uxaudit/`, with profile in [`docs/UX_AUDIT_PROFILE.md`](docs/UX_AUDIT_PROFILE.md)):
  - ⛔ **No inline expansion (owner rule).** Clicking Add/Edit for any record (document, crypto
    sale, donation item, lot…) opens a modal dialog or a dedicated page — never an editor expanding
    in the middle of the page. Pages list saved records compactly; cover each Add flow with
    `expectOpensSeparateSurface()` (`app/e2e/driver.ts`).
  - Never stretch text, money, code, or file inputs — **nor standalone action buttons** (like
    `Add another …`) — edge-to-edge across wide desktop cards.
  - Never wrap `<QuestionRenderer>` (which uses 12-column `grid-column: span var(--q-span, 12)`)
    inside `repeat(auto-fit/auto-fill, ...)` grids; always use `repeat(12, minmax(0, 1fr))`.
  - Keep controls on compact single-line rows, avoid box-in-box nesting, use flat underline tabs
    (`role="tablist"` / `role="tab"`) + a compact `[+]` add button on repeat groups (never place
    destructive `Remove` buttons inside tabs — anchor `Remove` inside the active panel), hide
    parent overview banners when a detail/topic view is open so `← Back` stays at the top, use
    slide switches (`role="switch"`) for binary settings (green `.t4a-checkbox.is-verified` for
    human attestations), and pair destructive/nav/add actions with `Icon.svelte` pictograms.
  - **Actionable attention warnings (Rule 5b):** Never show an unexplained sidebar `!` (`Needs attention`).
    Sidebar dots, topic cards, and `<AttentionBanner>` must share `progress.ts` attribution
    (`stageAttentionItems`, `topicBlockingDiagnostics`, `personalStepAttentionItems`,
    `documentSectionAttentionItems`, `canSkipTopic`) including `advanced: true` and routed facts,
    and must never display `"Not needed"` on a topic with a blocking diagnostic.
  - **Source-first questions (Rule 5c):** Until the user is explicitly typing directly from a
    labeled tax-form box, every non-obvious question must state inline **where to get that
    information** (exact prior-year form + line number, custodian statement, or import), never
    ask for *this year's* computed line as the source, and clarify common lookalikes.
  - Always verify visually with `uxaudit_browser.mjs` (`0` `uxaudit_probe` auto-flags).

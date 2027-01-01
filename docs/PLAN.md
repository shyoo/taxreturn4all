# Tax Return 4 All — Implementation Plan

Status: **agreed 2026-10-21** — design decisions recorded in §10. **M0–M6 (TY2025) are complete** and **M7 (TY2026) is in progress**; see [`HANDOFF.md`](../HANDOFF.md) for current state.

## 1. Goal

A free, local-first independent US individual income tax return verifier and planner, written in Rust, that:

- computes US Federal (Form 1040 family, Form 1040-X) and state returns from rules grounded
  in IRS / FTB / NYS-DTF / state DOR primary sources, with every computed line traceable to its citation;
- produces filled, flattened official IRS/state PDFs for side-by-side verification and reference
  (not recommended for filing; e-file is not supported and there are no plans to add it);
- focuses Tier-1 maintenance on Federal, CA, NY, and the 9 no-income-tax states while keeping
  remaining states available on a best-effort Tier-2 basis;
- compares official-form output for synthetic inputs, with differences resolved against primary sources;
- has a guided UI that is clearly easier than incumbent software.

Non-goals: e-file (not supported and not planned), business returns (1065/1120/1041),
multi-user/cloud hosting, tax advice, or recommending primary return filing without separate
preparation/verification.

## 2. Guiding principles

1. **Sources over memory.** No rule, rate, threshold or line formula is written from recall. Each one
   carries a citation (form + line, instructions page, IRC §, Rev. Proc., FTB pub) and the citation is
   checked in review.
2. **Year-versioned and immutable.** Each tax year is its own rule set and parameter file. Fixing
   TY2026 never changes a TY2025 result.
3. **Explainability is a feature.** The engine records *why* each number is what it is; the UI shows it.
4. **Local-first, zero telemetry.** Taxpayer data never leaves the machine. No network calls except
   optional, explicit form downloads from irs.gov / ftb.ca.gov.
5. **PII never enters the repo.** Real data lives only outside the repo or in gitignored paths; a
   commit hook blocks SSN/EIN/account-number patterns.
6. **Clean room.** Commercial software may be used only as a black-box oracle: synthetic inputs in, printed forms out.
   See §8.

## 3. Architecture

Cargo workspace:

| Crate | Responsibility |
|---|---|
| `t4a-money` | Fixed-point money type (integer cents), IRS rounding rules (whole-dollar rounding per 1040 instructions), percentage/limit helpers. No floats anywhere in tax math. |
| `t4a-graph` | **Fact graph** engine: typed nodes (inputs, derived facts, form lines), dependency tracking, incremental recompute, per-node explanation trace + citation. Modeled on the idea behind the IRS Direct File "Fact Graph" (public-domain US-government work) — design inspiration only, implemented fresh in Rust. |
| `t4a-model` | Taxpayer data model: filing status, people/dependents, source documents (W-2, 1099-INT/DIV/B/R/SA/G/NEC/MISC, 1098, 1098-E/T, 5498-SA, K-1 1065/1120-S/1041), residency periods per state. Versioned serde schema for the save file. |
| `t4a-fed-<year>` | Federal rules for one tax year: parameter file (brackets, standard deduction, phase-outs, limits — each with citation) + form line definitions + worksheets. |
| `t4a-state` | `StateModule` trait: consumes the federal result (AGI, itemized items, etc.) plus state-specific inputs; supports full-year resident, part-year, nonresident. Registry of states per year. |
| `t4a-ca-<year>` | California for one year: 540, Schedule CA (540), 540NR, CA credits, CA/federal nonconformity adjustments (e.g. HSA, certain deductions). |
| `t4a-ny-<year>` | New York for one year: IT-201, IT-203, IT-196, IT-225, NYC/Yonkers/MCTMT, NY credits. |
| `t4a-states-<year>` / `t4a-states-common` | Remaining sub-federal jurisdictions (50 states/DC/PR for TY2025; `40` non-CA/NY TY2026 jurisdictions across all `42` active sub-federal TY2026 modules with Tier-2 Waves A–F PY/NR + OSTC) implementing `StateModule`. |
| `t4a-pdf` | Fills official AcroForm and coordinate-overlay PDFs (`forms/<year>/<form>.fields.toml`), flattens, assembles the filing package in attachment-sequence order plus cover sheet, and provides AcroForm diff / map-migration helpers (`cargo xtask pdf-migrate`). |
| `t4a-extract` | Redacting text-layer extractor for flattened official 2025 US/CA/NY PDF printouts (PII allowlist + strict token validation). |
| `t4a-import` | Importers: brokerage 1099-B CSV → 8949 lots, prior-year `.t4a` carryovers & exact-cents YoY comparison, offline W-2/1099 PDF scan. |
| `t4a-session` | Stateful session runtime driving the UI/desktop app: encrypted `.t4a` save/open, filing gate, repeat-group management, explanations. |
| `app/` | Tauri 2 + SvelteKit 5 desktop app (`src-tauri/` + frontend) calling `t4a-session` over Tauri IPC (`docs/ENGINE_API.md`). |
| `t4a-cli` | Headless runner: scenario check, PDF export, FBAR worksheet, parity oracle comparison, extraction, and PDF import. |
| `t4a-testkit` | Workspace-wide conformance suite (`all_states_conformance`) and repo policy checks. |

Key engine decisions:
- Rules are **Rust code** organized as one module per form, each line a small function with a
  `#[cite("...")]`-style annotation, rather than an external DSL. Rationale: type safety, speed,
  testability; a DSL can be added later if non-programmers need to author rules.
- Parameters (numbers that change yearly) live in per-year TOML files with a `source` field per value,
  so yearly updates are mostly data edits.
- Diagnostics are first-class: missing inputs, limits hit, "you may qualify for X", and
  out-of-scope situations (refuse rather than guess: the tool must say "not supported" instead of
  silently producing a wrong return).

## 4. Research plan (grounding the rules)

### 4.1 Source hierarchy
1. Internal Revenue Code, Treasury Regulations; California Revenue & Taxation Code.
2. Current-year form **instructions** (1040 instructions, schedule instructions, FTB 540 booklet,
   Schedule CA instructions).
3. Current-year forms themselves (line text, checkboxes, worksheets).
4. IRS Publications (17, 501, 505, 523, 525, 527, 550, 551, 590-A/B, 936, 969, 970, 535/334 …) and
   FTB publications (1001 *Supplemental Guidelines to CA Adjustments*, 1005, 1031 …).
5. Revenue Procedures with inflation adjustments (e.g. the Rev. Proc. for each tax year) and
   legislation changing the year (e.g. the 2025 reconciliation act's provisions: SALT cap change,
   new deductions for seniors / tips / overtime / car-loan interest, CTC amount).
6. IRS/FTB FAQs and notices — lowest weight, only to resolve ambiguity.

### 4.2 Source registry
`research/sources/*.toml`: every document we rely on — URL, title, revision date, retrieval date,
SHA-256. A `xtask fetch-sources` command downloads them into a gitignored cache and verifies hashes,
so anyone can reproduce exactly which edition we coded against. Official fillable PDFs needed for
output are tracked the same way.

### 4.3 Per-form specs
For each form/schedule/worksheet, a spec file `research/specs/<year>/<form>.md` written *from the
instructions*: line id, label, formula in plain terms, inputs, conditions, worksheet references,
citation. Specs are written by one agent and **independently verified** by a second against the
source (two-person rule) before implementation. Each spec also lists the worked examples found in
the publications — those become unit tests.

### 4.4 Public ground-truth test corpora (no PII)
- IRS MeF **ATS test scenarios** (Pub 1436, published per tax year): fictitious taxpayers across
  many forms. They exist to test e-file schemas, not tax math: the TY2025 set is printed on a draft
  1040 with pre-P.L. 119-21 amounts. Use them as realistic *inputs*; expected values are kept only
  where unaffected by later law and are otherwise re-derived by hand with citations.
  Each partial fixture declares exact expected unsupported diagnostic IDs and required
  form prefixes; CI checks supported numeric lines and requires those boundaries to
  remain explicit. Unsupported downstream totals are not numeric answer keys. See
  `research/ats-2025.md` for the per-scenario audit and remaining source omissions.
- FTB e-file test cases for California, if published for the year.
- Tax Table / Tax Computation Worksheet / Qualified Dividends & Capital Gain Tax Worksheet:
  exhaustive property tests against the published tables.

### 4.5 Scope matrix
Supported forms and jurisdictions per year are tracked in [`HANDOFF.md`](../HANDOFF.md) and
generated live by `cargo xtask coverage-report`. Phase-1 federal scope (driven by the seed profile
and the most common filers):
1040, Schedules 1, 2, 3, A, B, C, D, SE, Forms 8949, 8889 (HSA), 8606 (IRA basis / Roth
conversions), 8995 (QBI), 8812 (child tax credit), 8959 / 8960 (Additional Medicare / NIIT),
2441 (dependent care), 1116-exempt foreign tax credit path, 5329 (if needed), estimated-tax
penalty 2210 (simplified), plus all worksheets they call.
Phase-1 California: 540, Schedule CA (540), CA HSA/IRA/itemized nonconformity, renter's credit,
dependent/exemption credits, CalEITC/YCTC (3514), mental health services tax, use tax line,
540-ES carry-forward. 540NR (part-year/nonresident) in a later phase.

## 5. PDF output

- Fill the official fillable PDFs published by IRS/FTB; never draw our own substitute forms (avoids the
  substitute-form approval rules in IRS Pub 1167 / FTB Pub 1006).
- Per-form field map files (`forms/<year>/<form>.fields.toml`), generated by a tool that lists the
  AcroForm fields, then hand-mapped to line ids. A test asserts every mapped field exists in the PDF
  and every required line is mapped.
- Output package: forms in attachment-sequence order, supporting statements where a line needs an
  explanation, a cover sheet (where to mail, what to sign, what to attach — W-2 copies, payment
  voucher 1040-V / FTB 3582).
- California FTB 2D barcode / fill-in paper acceptance: verified in
  [`ftb-barcode-paper-acceptance.md`](../research/specs/2025/ca/ftb-barcode-paper-acceptance.md)
  (official downloadable FTB fill-in PDFs filled and flattened as-is with the 2D barcode box blank
  are accepted by mail without synthesizing unapproved barcodes).

## 6. UI

Target experience: fast and calm.
- **Guided interview** generated from the fact graph (only asks what is relevant given prior
  answers), with a **forms view** alongside for people who want to see line 1z directly.
- Live **refund/owed meter** for Federal and each state, updated incrementally (Rust engine makes this
  instant).
- **"Why this number?"** on every line: the explanation trace with plain-English text and source
  citation links.
- Document-first entry: pick "W-2", type boxes as they appear on the paper form (same layout), or
  import a CSV/prior-year file.
- Review screen: diagnostics, missing items, "double-check this" flags, year-over-year comparison
  with last year's t4a file.
- Save file stored locally, optionally encrypted with a passphrase.
- Accessibility (keyboard-first, screen-reader labels), dark mode, no upsells, no dark patterns.

## 7. Testing strategy

| Layer | What |
|---|---|
| Unit | Every line function; every worked example from instructions/publications. |
| Property | Tax table vs. computation equivalence, monotonicity, phase-out continuity, rounding. |
| Corpus | IRS ATS scenarios (and FTB test cases) → expected line values. |
| PDF | Field-map completeness; render → extract → compare values round-trip. |
| **Parity** | Synthetic scenario → our engine and a supplied official-form PDF → extracted line-by-line comparison; resolve differences from primary sources. |
| Private seed | The user's real past returns, reduced locally to line values only (no identity fields) and stored **outside the repo**; a test target reads them via an env var path and is skipped when absent. Never in CI, never committed. |

## 8. Clean-room protocol

See `docs/CLEANROOM.md` for ordinary-interface-only synthetic comparisons and the
prohibitions on reverse engineering, real data, filing and paying. Resolve differences
against primary sources. No code from GPL/AGPL tax projects is copied.

## 9. Phases

Current execution status and test counts live in [`HANDOFF.md`](../HANDOFF.md) and
[`docs/activity_history.md`](activity_history.md).

| Phase | Deliverable | Exit criteria | Status |
|---|---|---|---|
| **M0 Foundations** | Workspace, money type, CI checks (fmt, clippy -D warnings, test), PII commit guard, CLEANROOM.md, source registry + fetch tool, formal invariants. | `cargo test` green; guard blocks a planted fake SSN. | Complete |
| **M1 Engine + simple 1040** | Fact graph, model, TY params, 1040 for W-2 + interest + standard deduction, tax table/QDCGT worksheet, CLI. | ATS simple scenarios pass (expected values re-derived under enacted law, §4.4). | Complete |
| **M2 PDF** | Official 1040 + 1040-X + schedules + state forms filled and assembled. | Round-trip test passes; printed output checked. | Complete (`114` maps across `44` jurisdictions; `cargo xtask pdf-migrate` / `pdf-migrate-batch` audited for TY2026 in [`docs/TY2026_PDF_MIGRATION.md`](TY2026_PDF_MIGRATION.md)) |
| **M3 Federal phase-1 scope** | All forms in §4.5 federal list plus 4562/8283/FBAR/rentals. | ATS + synthetic scenarios pass; unified filing gate enforced. | Complete |
| **M4 California & States** | 540/540NR + Schedule CA, New York IT-201/IT-203, and 50 additional states/DC/PR. | FTB/NYS/state examples + 8-check `t4a-testkit` conformance pass. | Complete (`52/52` TY2025) |
| **M5 UI** | Guided interview, forms view, meter, explain, review, encrypted save/load, PDF export, desktop installers. | Browser E2E + Windows desktop smoke pass (`test:desktop`); manual VM/SR checks open. | Complete (manual VM/SR pending) |
| **M6 Parity** | Harness + independently source-checked synthetic scenarios (`P01`–`P10`). | Zero unexplained diffs; private clean-room runs archived externally. | Complete |
| **M7 Next tax year** | Roll to TY2026 (`t4a-fed-2026` `21` forms incl. Phases 1–7, FBAR/8938, Schedule K-1 `1065`/`1120-S`/`1041`, Form 8962/1095-A PTC; TY2025/TY2026 Form 1040-X `amend.rs`; `t4a-ca-2026`; `t4a-ny-2026` incl. `Y-203` & MCTMT; `t4a-states-2026` covering `42` active sub-federal jurisdictions incl. `nm` unblocked `2026-12-28` + 9 final 2026 state forms reconciled (`az, ga, hi, ks, mo, ne, nj, ok, va`) with Tier-2 Waves A–F complete; formal Z3/TLA+ drift conformance + expanded `t4a-agent`/`t4a-import` multi-doc AI/PDF ingestion; `pdf-migrate-batch` PDF audit; Android target under `app/src-tauri/gen/android/` + `.github/workflows/android.yml`). | Same suites green on the new year; 42-state `Forms View` audit green; export gate holds until final 2026 agency PDFs are mapped. | In Progress |
| Later | Remaining 10 deferred TY2026 states (re-audited `2026-12-28`: `ar, dc, id, ma, md, me, mt, nd, or, sc`), final IRS 2026 Form 1040/schedules intake, late-2026 final agency PDF maps (`cargo xtask pdf-migrate`), TY2025 encrypted/XFA state PDFs, and final signed Android APK / iOS (macOS) builds. | — | Planned |

M1 research specs, M2 PDF tooling and M5 UI shell can run in parallel once the M0 workspace and the
engine's command API are fixed.

## 10. Design decisions (decided 2026-10-21)

| # | Decision | Choice |
|---|---|---|
| 1 | First tax year | **TY2025 first** (final forms + owner's completed 2025 return as ground truth), then roll to **TY2026** when its forms are final (Dec 2026 – Jan 2027). |
| 2 | UI technology | **Tauri 2 desktop** with a SvelteKit + TypeScript frontend (static adapter). Engine stays pure Rust and WASM-compatible so a browser build stays possible. |
| 3 | License | **Apache-2.0** (updated from initial `MIT OR Apache-2.0` on 2026-12-23). Consequence: no code copied from GPL/AGPL tax projects (see CLEANROOM.md). |
| 4 | Seed returns | **Local redacting extractor.** A tool pulls only line ids + amounts from the owner's returns into a private JSON outside the repo, dropping names, SSNs, addresses, account numbers and employer IDs. Delegated agents never touch the source folder. |
| 5 | Primary public corpus | IRS ATS scenarios (Pub 1436) for TY2025, plus FTB test cases if published. |
| 6 | Product positioning (`2027-01-01`) | Reframed as an **independent tax return verifier & planner** (not recommended for filing). **e-File** is not supported and there are no plans to support it. Keep existing TY2025 PDF export and planned TY2026 verification-only PDF export once final agency forms are ready. **Tier 1 (primary focus):** Federal + CA + NY + 9 no-income-tax states; **Tier 2 (best-effort):** all remaining state/territory modules. |

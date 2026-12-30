# Testing & IRS ATS Assurance Plan

Comprehensive plan for raising confidence in Tax Return 4 All's calculation correctness, rule-boundary honesty, PDF fidelity, and parser/UI safety—incorporating the **IRS Assurance Testing System (ATS)** alongside a six-pillar verification architecture.

See also [`docs/FORMAL_VERIFICATION_PLAN.md`](FORMAL_VERIFICATION_PLAN.md) (Z3, TLA+, Lean 4, Aeneas, and Kani roadmap), [`docs/CLEANROOM.md`](CLEANROOM.md), [`research/ats-2025.md`](../research/ats-2025.md), and [`research/PUBLIC-1040-DATASETS.md`](../research/PUBLIC-1040-DATASETS.md).

## 1. Executive Summary & Current Baseline Audit

Tax Return 4 All already has a strong foundation, with **662 TOML fixture files** gated by `crates/t4a-cli/tests/suite/fixture_corpus.rs` and `992` SHA-256-verified primary sources under `research/sources/*.toml`:

| Corpus / Layer | Current State | Key Gap |
| --- | --- | --- |
| `fixtures/ats/2025/` | `8` resident IRS ATS scenarios (`S01`–`S05`, `S08`, `S12`, `S13`), audited in [`research/ats-2025.md`](../research/ats-2025.md) | Partial boundaries still declared on `S01` (`us.schh`, `us.f5695`) and `S08` (1099-R Code `G`) even after TY2025 backports landed |
| `fixtures/ats/2026/` | **`9` resident scenarios (`S01`–`S06`, `S12`–`S14`)** audited in [`research/ats-2026.md`](../research/ats-2026.md) & gated in `fixture_corpus.rs` | Caught & fixed real `t4a-fed-2026` `us.f8959.l24` bug (`s06` blank Box 5, `s14` `$0.50` rounding tie) |
| `fixtures/parity/2025/` | `10` synthetic parity scenarios (`P01`–`P10`) round-tripped through our own PDF export/extract | `P07`–`P10` lack external oracle PDF runs; **0 TY2026 parity scenarios** |
| `fixtures/synthetic/` | `47` TY2025 + `31` TY2026 hand-derived scenarios | Needs broader multi-form interaction coverage (e.g. AMT + QDCGT + FTC, multi-state PY/NR) |
| `fixtures/states/` | `271` TY2025 + `295` TY2026 scenarios (`52` TY2025 / `42` active TY2026 jurisdictions) | TY2026 PDF export remains gated pending final agency blanks; 10 states deferred |
| Formal & Conformance | Z3 (`5` scripts, `130/130` param files), TLA+/TLC (`FactGraph`, `SessionSafety`, `13` invariants), zero-`sorry` Lean 4 (`16` files / `11` IRS specs / `174` theorems / `242` golden vectors cross-wired to `t4a-tax-kernel`), **Aeneas Phases 1B & 2B (`formal/aeneas/`, `2/2` extracted crates, `4` proof files / `71` theorems/lemmas directly on extracted Rust, zero-axiom `FunsExternal.lean`)**, `50/50` TY2026 kernel-backed rule modules, `18` Kani harnesses (green on CI), `475/475` mutants caught, `formal_drift_conformance.rs` | Optional: extend `t4a-tax-kernel` to CA Schedule P AMT & NY IT-201 recapture worksheets |
| Property / Fuzz / Mutation / Coverage | Deterministic seeded suite `crates/t4a-testkit/tests/tax_invariants_proptest.rs` (zero external deps, `<5s`) + TY2026 node-expectation audit `crates/t4a-fed-2026/tests/suite/node_expectation_audit.rs` + `.github/workflows/nightly-assurance.yml` (`cargo-llvm-cov`, scoped `cargo-mutants` slice, scoped `kani` job for `18` harnesses, formal scorecard) | Expand nightly `cargo-mutants` slices beyond core kernels after first nightly baseline |
| MeF Business Rules | None | ~1,000+ IRS cross-field rejection rules (`F1040-*`, `F8812-*`, `IND-*`, `R0000-*`) are not checked offline |
| UI & PDF End-to-End | Vitest, Playwright E2E, `t4a-extract` round-trip, `/uxaudit` | Expand synthetic ingestion corpus (scanned/text PDFs) and keep PR gate under the 120s `verify-landing` budget |

## 2. IRS Assurance Testing System (ATS) — Deep Dive & Incorporation Strategy

### What IRS ATS Is

The **Assurance Testing System (ATS)** is the IRS Modernized e-File (MeF) pre-production testing environment. Software developers and transmitters must pass ATS before routing live returns through production MeF. For individual returns, ATS is governed by **Publication 1436** (*Assurance Testing System (ATS) Guidelines for Modernized e-File (MeF) Individual Tax Returns*), already pinned in [`research/sources/ats-2025.toml`](../research/sources/ats-2025.toml) as `irs.p1436.2026`.

### Tier A — Publicly Accessible ATS Scenarios (No IRS Registration Required)

1. **TY2025 1040 ATS (`fixtures/ats/2025/`) — Refresh Partial Boundaries**
   - Review the `8` existing resident scenarios (`S01`–`S05`, `S08`, `S12`, `S13`) against the TY2025 backports that brought TY2025 to `21/21` federal forms parity:
     - `S01` currently lists `expected_unsupported = ["us.schh", "us.f5695"]` (`us.schh` and `us.f5695` are now implemented in TY2025 — audit whether remaining household/FUTA or energy-carryforward omissions keep it partial or allow tightened numeric assertions).
     - `S08` currently flags Form 1099-R Codes `Q`/`G` as unsupported (review against `t4a-model` Code `G` direct rollover projection while keeping genuine taxable-Code-G/Code-Q boundaries explicit).
   - **Rule:** Never edit shipped TY2025 tax math (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`) to fit a fixture; re-derive any updated expected values strictly from final enacted TY2025 IRS sources.

2. **TY2026 1040 ATS (`fixtures/ats/2026/`) — New Intake**
   - **Status:** TY2026 Form 1040 MeF ATS opened **October 13, 2026** on `irs.gov` (`tax-year-2026-form-1040-series-and-extensions-modernized-e-file-mef-assurance-testing-system-ats-information`).
   - **Action:**
     1. Register `irs.p1436.2026` (already pinned — verify revision/hash) and all published TY2026 Form 1040 ATS scenario PDFs (`Scenarios 1, 2, 4, 5, 6, 12, 13, 14`) in a new `research/sources/ats-2026.toml`. Together those cover Form 1040, Schedules `1`/`1-A`/`2`/`3`/`3-A`/`A`/`C`/`D`/`E`/`F`/`H`/`SE`/`EIC`/`8812`, Forms `W-2`/`W-2G`, and Forms `2441`/`3800`/`4136`/`4562-B`/`5695`/`7205`/`7207`/`7220`/`8283`/`8862`/`8863`/`8888`.
     2. Audit every PDF packet in `research/ats-2026.md` (separating enacted-law math from draft PDF placeholders and documenting omissions/required binary attachments).
     3. Create `fixtures/ats/2026/*.toml` with `required_forms` and `expected_unsupported` contracts, **strip all fictitious identities (names, SSNs, EINs, addresses)** per [`fixtures/README.md`](../fixtures/README.md), and gate them in `crates/t4a-cli/tests/suite/fixture_corpus.rs`.
     4. Independently compute every `[expected]` line from final enacted TY2026 IRS instructions/publications — never copy draft ATS printouts blindly and never populate expectations from engine output.

### Tier B — Free IRS e-Services "Software Developer" Registration (Owner Decision Gate)

Beyond the public scenario PDFs, the IRS publishes **MeF XML Schemas and Business Rules** (`.xlsm`/CSV/PDF + diff files) exclusively through the **e-Services Secure Object Repository (SOR) Mailbox**:

1. **Registration steps (free):**
   - Create an IRS e-Services account.
   - Submit an online IRS e-file Provider Application selecting **Software Developer** (applicants whose *only* role is software development are generally exempt from ERO/Transmitter fingerprinting and suitability background checks).
   - Receive an **ETIN** (Electronic Transmitter Identification Number) and **Software ID (SIN)**.
   - Retrieve MeF schema and business-rule packages from the **SOR Mailbox** (note: IRS purges SOR mailbox messages and attachments after **60 days**, so download and archive each release promptly).
2. **High-ROI payoff even without e-file — Offline MeF Business-Rule Conformance Suite:**
   - MeF business rules encode **~1,000+ exact cross-field validation rules** (e.g. `F1040-*`, `F8812-*`, `IND-*`, `R0000-*`) covering calculation identities, checkbox mutual exclusivity, mandatory attachment triggers, and eligibility consistency.
   - Encode the applicable subset into an offline `t4a-testkit` / `t4a-cli` conformance suite and run it over **every fixture and every proptest-generated return**. Any violation reveals either a real calculation/attachment bug or an unmodeled IRS consistency constraint.
3. **Live ATS XML Transmission (Deferred):**
   - Submitting live XML test returns through IRS ATS requires an MeF XML serializer, ETIN/Test EFIN, A2A/ISS transmission plumbing, and coordination with the IRS e-Help Desk (`866-255-0654`). Because Tax Return 4 All is currently local-first paper filing (no e-file), live transmission should stay **deferred** behind its own milestone if e-file is ever adopted — decoupled cleanly from the offline Business-Rule Conformance Suite.

### State ATS / PATS Programs

California FTB PATS (Pub 1345 / 1436X), New York NYS-DTF MeF ATS, and the FTA State Exchange System (SES) require Software Developer Letters of Intent (LOIs) and credentials. Treat state LOI enrollment as optional owner-approved expansion; until then, continue validating against cited state booklet worked examples, `t4a-testkit` 8-check state conformance, and clean-room synthetic parity runs.

### Why ATS Alone Is Not Enough

- **Small sample size:** Only ~6–8 resident Form 1040 scenarios per tax year.
- **Schema focus, not exhaustive math:** ATS verifies e-file transmission and schema formatting, not every phase-out boundary, worksheet interaction, or rounding tie.
- **Draft/blank forms:** Packets frequently contain blank Form 1040s or pre-enacted-law draft figures (e.g. TY2025 pre-P.L. 119-21 drafts documented in `research/ats-2025.md`).
- **Missing complex interactions:** Rare coverage of combined AMT + QDCGT + Form 1116 FTC, multi-state PY/NR + OSTC, noncovered RSU 1099-B basis, Form 8962 401% FPL cliffs, and multi-year carryover roll-forwards.

## 3. Six-Pillar High-Confidence Testing Architecture

| Pillar | Purpose | Primary Tools & Targets |
| --- | --- | --- |
| **1. IRS ATS & Public-Domain Corpora** | Real-world IRS scenarios + public-domain reference cases + offline business-rule checks | `fixtures/ats/2025/`, `fixtures/ats/2026/`, `research/PUBLIC-1040-DATASETS.md` (IRS Direct File CC0 pilot + pinned VITA/TCE Form 6744 Rev. 10-2026), optional offline MeF Business-Rule Checker |
| **2. Independent Multi-Oracle Differential Testing** | Catch shared-assumption bugs by comparing against independent implementations | Clean-room commercial parity (`P07`–`P10` backlog + new `P11`–`P20` across TY2025/TY2026), candidate CC0 **PSL Tax-Calculator** harness (after license/input provenance review), independent citation-derived worksheet checkers |
| **3. Property-Based, Metamorphic & Fuzz Testing** | Explore edge cases across thousands of synthetic returns | `proptest` suites covering conservation laws, bounded monotonicity, preferential dominance, state isolation, incremental==cold determinism, PDF `$0` round-trip, and parser no-panic fuzzing |
| **4. Mutation Testing & Branch Coverage** | Verify test assertions actually catch bugs and expose untested branches | `cargo-mutants` on `t4a-money-core`, `t4a-fed-2026`, `t4a-ca-2026`, `t4a-ny-2026`, `t4a-states-common`; `cargo-llvm-cov` (`cargo xtask test-coverage`) per form module |
| **5. Code-Linked Formal Verification** | Unbounded mathematical proofs & exhaustive bounded model checking directly on Rust | Aeneas/Lean 4 (`formal/aeneas/`), Kani (CBMC on `ubuntu-latest` CI), Z3 parameter/phase-out proofs, TLA+/TLC (`docs/FORMAL_VERIFICATION_PLAN.md`) |
| **6. E2E PDF, Document Ingestion & CI Tiering** | Protect user-visible accuracy while keeping PR landing fast | Full PDF field round-trip + synthetic ingestion corpus (`t4a-import`/`t4a-agent`), Fast PR Gate (`<120s` `verify-landing`) vs Nightly Deep Assurance CI |

### Pillar Details

#### Pillar 1 — IRS ATS & Public-Domain Government Corpora
- Complete TY2026 ATS intake (`research/sources/ats-2026.toml`, `research/ats-2026.md`, `fixtures/ats/2026/*.toml`) and audit TY2025 `S01`/`S08`.
- Follow [`research/PUBLIC-1040-DATASETS.md`](../research/PUBLIC-1040-DATASETS.md):
  - Pilot the pinned **IRS Direct File** (public-domain / CC0) EIC AGI-vs-earned-income scenario (`single-eitc-agi-exceeds-earned-income`), verifying upstream loader defaults and re-deriving expectations for the target tax year.
  - Pin the TY2026 **VITA/TCE Form 6744** (Rev. 10-2026) packet and any published training supplement corrections; never copy copyrighted third-party screenshots or log in to commercial Practice Lab.
- Keep `expected_unsupported` strict: every new rule implementation must fail `fixture_corpus.rs` until its oracle is reviewed.

#### Pillar 2 — Independent Multi-Oracle Differential Testing
- **Clean-room commercial parity (`docs/CLEANROOM.md`):**
  - Complete pending external oracle PDF comparisons for `parity-2025-p07` through `p10`.
  - Expand to **`P11`–`P20`** covering TY2025 and TY2026 high-complexity returns: multi-lot `1099-B` / RSU noncovered basis / wash sales / capital loss carryover, Backdoor Roth Form `8606`, multi-category Form `1116` + AMT, Schedule E domestic + foreign ADS + Form `8582` PAL, Form `8962` PTC (incl. 401% FPL cliff), K-1 (`1065`/`1120-S`) + Form `8995-A` + Form `461` EBL, Form `2555` FEIE, Form `1040-X` amended delta, and CA `540NR` + NY `IT-203` multi-state OSTC.
- **Open-source differential candidate (clean-room compliant only):**
  - Evaluate **PSL Tax-Calculator** (CC0 license; verify individual synthetic input provenance before adding any harness).
  - Explicitly **exclude** AGPL/GPL projects (**PolicyEngine US** AGPL-3.0, **OpenTaxSolver** GPLv2) from code/fixture reuse under [`docs/CLEANROOM.md`](CLEANROOM.md).
- **Independent worksheet reference checkers:** For high-error-rate worksheets (QDCGT, Schedule D Tax Worksheet, Social Security benefits, Form 8962 PTC, Form 6251 AMT), keep minimal citation-derived reference implementations in test code and assert `$0` divergence against graph rules.

#### Pillar 3 — Property-Based, Metamorphic & Fuzz Testing
Implemented with zero external dependencies (deterministic SplitMix64 PRNG, `<10s` fast gate runtime) in `crates/t4a-testkit/tests/tax_invariants_proptest.rs`, alongside TY2026 derived-node expectation auditing in `crates/t4a-fed-2026/tests/suite/node_expectation_audit.rs`:
1. **Accounting conservation & credit caps:** 100 randomized TY2025/TY2026 returns asserting `l34 - l37 == l33 - l24` (when `l38 == 0`), mutual exclusion `l34 == 0 || l37 == 0`, `l21 <= l18`, `l22 >= 0`, withholding linearity, and Form `1040-X` `col_b == col_c - col_a` & mutual exclusion of `amount_you_owe` / `overpayment`.
2. **Form 8959 rounding-tie & split invariance:** 200+ randomized single W-2s (incl. odd-thousand `$0.50` ties such as `$1,000`, `$3,000`, `$35,000`, `$199,000`) asserting `us.f8959.l24 == $0` and `l25d == Box 2`, 50 blank-Box-5 checks, and 50 multi-W-2 split-invariance pairs.
3. **Preferential-rate dominance & zero-gain collapse:** 200 randomized QDCGT & 47-line Schedule D Tax Worksheet inputs on TY2026 asserting `qdcgt.l25 <= regular_tax(l1)`, `schd_ws.lines[47] <= regular_tax(l1)`, non-negativity, and zero-gain collapse `== regular_tax(l1)`.
4. **TY2025 vs TY2026 structural differential:** Curated edge-case suite across all 5 filing statuses asserting zero unexpected blockers/panics and expected statutory relationships (higher TY2026 standard deduction, matching wages/AGI, zero ordinary `f8959.l24`).
5. **Parser & crypto header fuzzing:** 500 seeded mutated inputs to `t4a_model::document::parse_doc_box_value` and `Session::open_return_bytes` (corrupted `T4A_ENC_01`/`T4A_ENC_02` and random bytes) verifying clean `Err`/typed values with zero panics.
6. **Node-expectation audit:** `node_expectation_audit.rs` enumerates all registered TY2026 derived nodes, scans `crates/t4a-fed-2026/tests/`, `fixtures/ats/2026/`, and `fixtures/synthetic/2026/`, executes direct assertions in `critical_blind_spot_expectations()` for previously unreferenced critical lines (while verifying TY2026 Reserved `us.f8962.l29` stays absent), and enforces a regression floor.

#### Pillar 4 — Mutation Testing & Branch Coverage (`cargo-mutants` + `cargo-llvm-cov`)
- **Mutation testing (`cargo-mutants`):** Run targeted slices nightly (or per-PR on touched math files) against `t4a-money-core`, `t4a-fed-2026`, `t4a-ca-2026`, `t4a-ny-2026`, and `t4a-states-common`. Track surviving mutants in boundary comparisons (`<` vs `<=`), rounding signs, phase-out floors, and `non_negative()` clamps.
- **Coverage auditing (`cargo-llvm-cov`):** Add an optional `cargo xtask test-coverage` report summarizing line and branch coverage per form module (`f1040`, `schd`, `f8889`, `f8962`, `f1116`, `f8995a`, etc.) so untested branches are visible alongside `cargo xtask coverage-report` and `cargo xtask formal-coverage`.

#### Pillar 5 — Code-Linked Formal Verification
Execute the roadmap in [`docs/FORMAL_VERIFICATION_PLAN.md`](FORMAL_VERIFICATION_PLAN.md):
- Unblock `.github/workflows/aeneas.yml` (fixed in task `t1792`: `charon version`, `miri` component, `charon toolchain-version`, aligned freshness diff, and removing unused `Hash` derive on `ExactRate`).
- **Phase 1B & 2B *(Complete for `t4a-money-core` & `t4a-tax-kernel`)*:** Imported unmodified `t4a_money_core/T4aMoneyCore.lean` (run `52632019850`) and `-split-files` `t4a_tax_kernel/T4aTaxKernel/{Types,Funs}.lean` (run `52688390286`, after fixing 3 Aeneas Lean collisions in `aa405f4f1`) into `formal/aeneas/` (`Aeneas@b8ec57b5`, Lean `v4.38.0-rc2`, `lake-manifest.json`), wired zero-axiom `external/T4aTaxKernel/FunsExternal.lean` (all `19` external symbols), and proved **`71` zero-`sorry`/zero-`admit`/zero-`axiom` theorems/lemmas** across `T4AAeneas/MoneyProofs.lean` (`36`) and `T4AAeneas/TaxKernelProofs.lean` (`35`) directly on extracted Rust (`lake build` `3,676` jobs green, `0` errors, `0` warnings).
- **Phase 2 *(Complete)*:** Extracted `t4a-tax-kernel` (Waves 2A–2D, **`50/50` TY2026 federal rule modules** + `t4a-states-common` + `amend.rs`) and `11` spec-first Lean 4 IRS modules (`242` golden vectors).
- **Phase 3 *(Complete)*:** Added `18` Kani bounded model checking harnesses (`t4a-money`: 6, `t4a-graph`: 4, `t4a-model`: 4, `t4a-session`: 4; scoped in `nightly-assurance.yml`).
- **L3 Z3 expansion *(Complete)*:** `130/130` (`100.0%`) parameter TOMLs & inline Rust `PARAMS_TOML` verified via `formal/z3/verify_all_params.py`.

#### Pillar 6 — E2E PDF, Document Ingestion & CI Tiering
- **PDF & ingestion regression:** Expand synthetic PDF/CSV ingestion fixtures in `t4a-import` and `t4a-agent` (multi-page consolidated 1099s, multi-employer W-2s with Box 12/14, Form 1098 transfers, 1099-R Code G/H/Q/B) and assert `$0` export→extract drift across every supported form map.
- **Two-tier CI budget:**
  - **Fast PR Gate (`cargo xtask verify-landing`, `<120s` budget):** `fmt`, `pii-scan`, `clippy -D warnings`, parallel Rust unit/fixture tests (incl. `ats/2025` + `ats/2026`, `node_expectation_audit`, and deterministic `tax_invariants_proptest`), fast formal check, and Playwright E2E.
  - **Nightly Deep Assurance CI (`.github/workflows/nightly-assurance.yml`, `cron: '0 6 * * *'` + `workflow_dispatch`):** `cargo xtask verify-formal --all` + expanded `cargo xtask formal-coverage --json` trust scorecard artifact (tracking `lean.spec_files`, `aeneas.kernel_backed_fed_2026_modules`, Z3 `130/130` parameter files, and full `Graph`/`Session` TLA+ protocols), `cargo-llvm-cov` coverage report (`t4a-money-core`, `t4a-tax-kernel` if present, `t4a-fed-2026`), targeted `cargo-mutants` slice on pure kernels, armed Kani gate (ready for `#[kani::proof]` harnesses), `python3 scripts/diff_taxcalc.py --self-test`, `node_expectation_audit`, and `tax_invariants_proptest`.

## 4. Phased Roadmap (T0–T4)

| Phase | Deliverables | Effort | ROI | Exit Criteria |
| --- | --- | --- | --- | --- |
| **T0 — Unblock Aeneas & Refresh TY2025 ATS** | Fix `aeneas.yml` / `extract-aeneas.sh` / `ExactRate` *(done in `t1792`)*; audit TY2025 `S01` & `S08` boundaries *(done `2026-12-28` in `research/ats-2025.md`)* | Small | High | `aeneas.yml` green on GitHub; `aeneas-lean-generated` artifact uploaded; `S01`/`S08` audit committed |
| **T1 — TY2026 ATS, Tier B Guide & Differential Harness** | `research/sources/ats-2026.toml`, `research/ats-2026.md`, `fixtures/ats/2026/*.toml` *(9 scenarios, done `2026-12-28`)*; `internal_docs/IRS_ESERVICES_SOFTWARE_DEVELOPER_GUIDE.md` (gitignored internal guide) *(done `2026-12-28`)*; CC0 PSL Tax-Calculator harness `scripts/diff_taxcalc.py` + `docs/TAXCALC_DIFFERENTIAL_TESTING.md` *(done `2026-12-28`: 1,639/1,813 TY2025 & 1,593/1,644 TY2026 exact)*; `proptest` invariants & parser fuzzing in `t4a-testkit`; Direct File CC0 pilot | Medium | Very High | All TY2026 ATS cases pass `fixture_corpus.rs`; `proptest` smoke passes in PR gate + nightly 10k run |
| **T2 — Parity Expansion & Nightly Coverage/Mutation** | Complete `P07`–`P10` oracle runs; add `P11`–`P20` scenarios; nightly `cargo-mutants` + `cargo-llvm-cov` workflow | Medium | High | Zero unexplained parity diffs across `P01`–`P20`; mutation/coverage reports published weekly |
| **T3 — Code-Linked Proofs (Aeneas 1B/2 + Kani)** | Commit `formal/aeneas/generated/`; prove `t4a-money-core` & `t4a-tax-kernel`; Kani harnesses on `ubuntu-latest` | Large | Very High | Zero-`sorry` `lake build` on `formal/aeneas/`; CI freshness diff & Kani pass |
| **T4 — Optional Tier B MeF Business Rules & PSL Differential** | Enroll free IRS e-Services Software Developer account; archive SOR schemas/business rules; build offline rule checker; evaluate CC0 PSL Tax-Calculator differential harness | Medium–Large | High | Offline MeF rule checker green across full fixture + fuzzed corpus |

## 5. Open Owner Decisions

1. **IRS e-Services Software Developer Registration (Tier B):** Authorize registering a free IRS e-Services account (Software Developer role only — generally exempt from fingerprinting/suitability checks) to download official MeF 1040 XML Schemas and Business Rules from the SOR Mailbox for offline conformance testing? *(Optionally also enroll in CA FTB PATS / NY NYS-DTF / FTA SES LOIs?)*
2. **PSL Tax-Calculator Differential Pilot:** Authorize evaluating a separate clean-room differential-testing harness against CC0-licensed PSL Tax-Calculator (after verifying individual synthetic input provenance)?

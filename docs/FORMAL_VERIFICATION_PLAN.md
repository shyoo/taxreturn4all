# Formal Verification Expansion Plan

Roadmap for turning Tax Return 4 All's formal verification suite from a small set of hand-transcribed shadow models into a code-linked, CI-enforced, multi-layer assurance pipeline. For the broader IRS ATS, differential parity, property testing, mutation testing, and nightly CI roadmap, see [`docs/TESTING_ASSURANCE_PLAN.md`](TESTING_ASSURANCE_PLAN.md).

## 1. Baseline Audit (Pre-Phase 0)

| Layer | Existing Artifacts | Measured Coverage & Gaps |
| --- | --- | --- |
| **Lean 4** | `formal/lean/T4A/{Money,Brackets,Carryover,Vectors}.lean` (`lean v4.36.0`) | ~467 LOC modeling 3 primitives (`divRoundHalfAway`/`roundDollars`, generic `evalBrackets`, generic `applyFifo`) on unbounded `Int`. **Zero code-to-proof link**: linked to Rust only via 69 finite test vectors in `crates/t4a-testkit/tests/lean_vectors.rs`. `Brackets.lean` does not model sorting or `i64`/`i128` overflow bounds. |
| **Z3 SMT** | `formal/z3/{verify_money,verify_brackets,verify_invariants}.py`, `known_cliffs.toml`, `bracket_vectors.json` | Strongest existing layer for progressive/flat bracket TOMLs (94 files + 4 inline Rust schedules), but **no** phase-out, FPL, credit-limit, AMT, QBI, or dependent-care table checks. `verify_money.py` and `verify_invariants.py` mirror Rust in Python. `formal_drift_conformance.rs` allowed `±2c` tolerance on bracket evaluators. |
| **TLA+ / TLC** | `formal/tla/{FactGraph,SessionSafety}.tla` (TLC 2.19) | Toy 4-node graph (`MaxDocs = 2`, 400 distinct states) and 6-fact session (`MaxSchC = 2, MaxVehicles = 1`, 800,316 states). Omits `explicit_derived_overrides` / `mask_self`, batch `propagate_inputs`, `remove_input_deferred`, `HistoryStore` autosave/restore, `update_document_with_owner`, Form 1040-X `amend`, and carryover roll-forward. Only checked against Rust via a single 65-step deterministic RNG trace. |
| **CI Enforcement** | `.github/workflows/ci.yml` | Runs `check`, `e2e`, and `desktop`. **`cargo xtask verify-formal` did not run in CI**, and nothing blocked `sorry`, `admit`, or `axiom` in Lean files. |
| **Tax Engine Scope** | `crates/t4a-fed-2026/src/rules/` (50+ modules) | `< 2%` of actual tax computation covered. Zero formal coverage of QDCGT / 47-line Schedule D Tax Worksheet, Social Security benefits, apportionment/OSTC, QBI (8995/8995-A), EIC/CTC/ACTC, Form 8962 PTC, AMT (6251 / CA Sch P), Form 1116 FTC, Form 8606, Form 8889/5329, or `export.rs` / `crypto.rs`. |

## 2. Strengths, Constraints & Platform Reality

### Architectural Strengths
- `[workspace.lints.rust] unsafe_code = "forbid"` — pure safe Rust throughout.
- `[workspace.lints.clippy] float_arithmetic = "deny"` — exact integer/rational `Money` (`i64` cents) and `Rate` (`i128` ratio) arithmetic everywhere.
- Several high-value helpers (`t4a-money`, `t4a-states-common::{apportionment,ostc,tax,carryover}`, `t4a-fed-2026/src/tax_computation.rs`) are already pure or nearly pure functions.

### Hard Constraints
1. **Immutable TY2025 year crates:** Never refactor shipped `t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, or `t4a-states-2025` tax math for extraction. Extractable pure kernels live in shared crates (`t4a-money-core`, `t4a-tax-kernel`) consumed by **TY2026+** and shared helpers.
2. **Graph-closure coupling:** Most federal/state rules currently mix `EvalContext` reads and `Params::load()` (`OnceLock`) inside closures (`|c| { ... }`). Separating pure worksheet kernels (`fn compute_*(in: &Input, p: &Params) -> Output`) from thin graph glue (`|c| compute_*(read(c), &p)`) makes the math directly extractable with zero runtime overhead.
3. **Windows/macOS app targets vs headless CI verification:** Tax Return 4 All targets **Windows and macOS only** (no Linux desktop build). Charon/Aeneas (OCaml/OPAM + custom `rustc` driver) and Kani (CBMC) are Linux/Unix-first.
   - Run Charon/Aeneas extraction and Kani on headless **`ubuntu-latest` CI** runners (macOS developers can also run `./scripts/extract-aeneas.sh` locally with Nix or Charon+Aeneas on `PATH`).
   - Commit Aeneas-generated `.lean` files under a **separate `formal/aeneas/` Lake project** pinned to Aeneas's required `lean-toolchain` (decoupled from `formal/lean/lean-toolchain` `v4.36.0`).
   - Native Windows and macOS developers run `lake build` directly on `formal/aeneas/` and `formal/lean/`, while CI enforces extraction freshness (`diff -ru formal/aeneas/generated aeneas-out`).

## 3. Five-Layer Verification Architecture

| Layer | Tool | Targets | What It Proves |
| --- | --- | --- | --- |
| **L1. Code-level functional proofs** | **Rust → Charon → Aeneas → Lean 4** | Pure kernels: `t4a-money-core`, `t4a-tax-kernel` (brackets, FIFO, apportionment, OSTC, QDCGT, Sch D WS, SS benefits, Cap Loss Carryover, QBI 8995/8995-A, EIC/CTC/ACTC, Form 8962, 8606, 8889, 1040-X diff) | Unbounded mathematical correctness + panic/overflow-freedom directly on real Rust code (eliminates spec-implementation drift). |
| **L2. Safety & stateful Rust checks** | **Kani** (CBMC bounded model checker); *Verus optional later* | `t4a-money` (incl. `parse_scaled`), `t4a-graph` (CSR `TopoNode`, `mask_self`, incremental == cold), `t4a-model` (repeat-group renumbering, `parse_doc_box_value`), `t4a-session` (`validate_filing_export` refusal gate, `T4A_ENC_02` framing) | Zero panics/overflows/UB; export cannot succeed with `Error`/`Unsupported` diagnostic; bounded graph & repeat-group soundness on unmodified Rust. |
| **L3. Parameter-table SMT proofs** | **Z3 (Python)** (native Windows + Linux CI) | All `params*.toml`, `phase2-params.toml`, `params-f8962.toml`, and all 52 state TOMLs (TY2025 + TY2026) | Continuity, monotonicity, bounds, and undocumented-cliff detection across brackets, phase-outs (EITC, CTC, QBI, AMT, OBBBA SALT & Sch 1-A, IRA/Roth, Dependent Care, Education, 8839, PAL, CA credits), and FPL tables. |
| **L4. Protocol & state-machine conformance** | **TLA+ (TLC)** + stateful shrinking & metamorphic Rust tests | `FactGraph.tla` / `SessionSafety.tla` + live `t4a-graph` and `t4a-session` | Models `mask_self`, `explicit_derived_overrides`, batch updates, `HistoryStore`, `update_document_with_owner`, `1040-X`, and carryover roll-forward; checks thousands of transitions and metamorphic tax invariants against real Rust. |
| **L5. Governance & CI** | **GitHub Actions + `xtask`** | `.github/workflows/ci.yml`, `.github/workflows/nightly-assurance.yml`, `xtask/src/formal.rs` | Runs formal suite in CI (`find_java()` prefers JDK 21 `$JAVA_HOME`), blocks `sorry`/`admit`/`axiom`, verifies Aeneas freshness (Phase 1+), auto-runs `formal/z3/verify_all_params.py` when present, and prints the expanded `cargo xtask formal-coverage [--json]` trust scorecard + Trusted Computing Base (TCB) ledger. |

### 100% Coverage Target Across Every Formal Layer

| Layer | 100% Target | Scorecard Field (`cargo xtask formal-coverage --json`) |
| --- | --- | --- |
| **Aeneas / Lean 4 (Code + Spec)** | Pure kernels (`t4a-money-core`, `t4a-tax-kernel`) extracted via Charon/Aeneas plus spec-based IRS definitions under `formal/lean/T4A/Spec/` covering every TY2026 federal rule module | `lean.spec_files`, `aeneas.extracted_crates`, `aeneas.kernel_backed_fed_2026_modules` / `tax_engine_scope.fed_2026_rule_modules` |
| **Z3 SMT** | `130/130` TOML parameter files verified for continuity, monotonicity, bounds, and cited cliffs via `formal/z3/verify_all_params.py` + `formal/z3/param_coverage.json` | `z3.param_files_verified` / `z3.param_files_total`, `z3.scripts`, `z3.documented_cliffs` |
| **TLA+ / TLC** | Full `Graph` (`mask_self`, `explicit_derived_overrides`, batch propagation, deferred removal) & `Session` (`HistoryStore`, `update_document_with_owner`, Form 1040-X `amend`, carryover roll-forward) protocols | `tla.specs`, `tla.invariants` |
| **Kani** | Panic/overflow-freedom and export refusal gates across `t4a-money`, `t4a-graph`, `t4a-model`, and `t4a-session` | `kani.proof_harnesses` |
| **Nightly Assurance** | `.github/workflows/nightly-assurance.yml` (`cron: '0 6 * * *'` + `workflow_dispatch`): formal + scorecard artifact, `cargo-llvm-cov`, `cargo-mutants` on pure kernels, armed Kani gate, `diff_taxcalc.py --self-test`, node-expectation audit, and deterministic invariant suite | Uploaded artifacts: `formal-coverage-scorecard`, `llvm-cov-report`, `cargo-mutants-report` |

## 4. Phased Roadmap

### Phase 0 — CI Gate, Zero-`sorry` Scanner, Expanded Z3 & Stateful Conformance *(Implemented)*
- [x] Document this roadmap in `docs/FORMAL_VERIFICATION_PLAN.md`.
- [x] Add `formal/z3/verify_phaseouts.py` covering live TY2025/TY2026 TOML parameters: Form 8962 FPL & Table 2 (249 TY2025 / 167 TY2026 entries) + repayment caps, SALT cap & MFS symmetry, EITC trapezoid, CTC & OBBBA Schedule 1-A deductions, QBI (`[qbi]` / `[f8995a]` consistency), AMT exemption & breakpoint continuity, Dependent Care rate tables, IRA/Roth, Student Loan Interest, Education Credits, Form 8839, Rental PAL, and CA exemption/itemized/YCTC/FYTC/Dependent Care/Renter's/AMT parameters.
- [x] Tighten `formal/z3/verify_brackets.py` to emit `slice_rounded_cents` and tighten `crates/t4a-testkit/tests/formal_drift_conformance.rs` to exact `0c` parity on incremental/flat bracket schedules.
- [x] Add zero-`sorry` / zero-`admit` / zero-`axiom` Lean scanner in `xtask/src/formal.rs` (comment- and string-aware, unit-tested) and run `verify_phaseouts.py` from `cargo xtask verify-formal --z3`.
- [x] Add `cargo xtask formal-coverage [--json]` reporting Lean/Aeneas/Kani/Z3/TLA+ counts, tax-engine scope, and TCB assumptions.
- [x] Add parallel `formal` job (`ubuntu-latest`) in `.github/workflows/ci.yml` running `cargo xtask verify-formal --all` and `cargo xtask formal-coverage`.
- [x] Upgrade `crates/t4a-testkit/tests/formal_drift_conformance.rs` with:
  - `graph_state_machine_incremental_matches_cold_across_200_seeds` (200 seeded × 40-op sequences with delta-shrinking over `set_value`, wildcard deps, `remove_input_deferred`, `propagate_inputs`, `reads_self`/`mask_self`, `explicit_derived_overrides`, and `recompute_all`),
  - expanded `Session` traces exercising `update_document_with_owner` and `autosave_return`/`list_history_snapshots`/`restore_history_snapshot` across multiple seeds,
  - `metamorphic_tax_invariants_hold_across_random_returns` (24 seeded synthetic TY2025 CA & TY2026 NY returns verifying withholding linearity, nonrefundable credit caps, W-2 Box 15 state isolation, and `regular_tax` monotonicity).

### Phase 1A — Pure `t4a-money-core` Kernel & Charon/Aeneas CI Extraction *(Implemented)*
- [x] Extract pure `#![no_std]`, zero-dependency arithmetic kernel `crates/t4a-money-core` (`ExactRate`, `abs_i64`/`abs_i128`/`abs_to_u128`, `non_negative_cents`, `div_round_half_away`/`_i128`, `round_dollars_cents`, `truncate_dollars_cents`, `mul_div_round`, `mul_rate_cents`/`_dollars_cents`, `div_rate_ceil_dollars_cents`, `gcd_u128`, `normalize_rate`, `pow10_i128`, `round_rate_places`, `clamp_unit_rate`, `mul_rates`, `cmp_rates`) written strictly in primitive integer ops/loops for clean Aeneas Lean 4 translation.
- [x] Delegate `crates/t4a-money` arithmetic methods to `t4a-money-core` with zero public API change (immutable TY2025 crates untouched).
- [x] Add `scripts/extract-aeneas.sh` (portable across macOS and headless Linux CI, supporting `--check`/`--out`/`--fetch-prebuilt` with pinned SHA-256 prebuilt release `nightly-2026.12.26-b8ec57b` or `PATH`/`nix run` fallback).
- [x] Add `.github/workflows/aeneas.yml` (`ubuntu-latest` headless extraction runner using the pinned prebuilt Aeneas+Charon bundle + host-only `nightly-2026-11-25` Rust toolchain — replacing the Nix cross-target build that ran out of disk in run `#51488743030` — uploading `aeneas-lean-generated` incl. `lean-toolchain` and gating freshness once `formal/aeneas/generated/` is committed). Hardened (`2026-12-28`, `t1792`): switched `charon --version` → `charon version` (fixing run `#52018456429` exit code 2), discovered channel via `charon toolchain-version`, added `miri` component for Charon's full-MIR sysroot, aligned freshness `diff` against `aeneas-out`, added `DYLD_LIBRARY_PATH` on macOS, and removed unused `Hash` derive on `ExactRate` in `t4a-money-core`.
- [x] Expand `cargo xtask formal-coverage [--json]` into a backwards-compatible trust scorecard (`lean.spec_files`, `aeneas.kernel_backed_fed_2026_modules`, `z3.param_files_total`, `z3.param_files_verified`), add `find_java()` preferring `$JAVA_HOME` JDK 21 in `run_tla()`, auto-invoke `formal/z3/verify_all_params.py` when present, and add `.github/workflows/nightly-assurance.yml`.
- [x] Reach 100% target across spec-based IRS definitions under `formal/lean/T4A/Spec/` (`11` spec files, `174` theorems/lemmas, `242` golden vectors), Z3 `130/130` parameter files (`formal/z3/verify_all_params.py` + `formal/z3/param_coverage.json`), and full `Graph`/`Session` TLA+ protocols (`13` invariants, `0` errors).
- [x] Track `ready_kernel_crates` in `cargo xtask formal-coverage [--json]`.

### Phase 1B & 2B — Committed Extracted Lean 4 Code & Proofs (`formal/aeneas/`) *(Complete for Both Kernel Crates: `t4a-money-core` & `t4a-tax-kernel`)*
- [x] **Phase 1B (`t4a-money-core`):** Imported `t4a_money_core/T4aMoneyCore.lean` from green `.github/workflows/aeneas.yml` run `52632019850` (SHA-256 identical) via `cargo xtask import-aeneas --crate t4a_money_core --run-id 52632019850`, pinned `AeneasVerif/aeneas@b8ec57b5a8512e6d1a9dead60da7dca591be77ab` (`subDir = "backends/lean"`, Lean `v4.38.0-rc2`), committed `formal/aeneas/lake-manifest.json`, and added automatic `lake exe cache get` Mathlib4 pre-fetch (`ensure_aeneas_cache`) + per-crate freshness `diff` + `formal/aeneas/.lake` CI caching.
- [x] `cargo xtask verify-formal --lean` automatically scans both `formal/lean/` and `formal/aeneas/` (skipping `*_Template.lean` stubs) for zero `sorry`/`admit`/`axiom`, builds `formal/lean/`, verifies golden vector parity, and builds `formal/aeneas/`.
- [x] Proved **`36` zero-`sorry`, zero-`admit`, zero-`axiom` theorems/lemmas** in `formal/aeneas/T4AAeneas/MoneyProofs.lean` directly on the Aeneas-extracted Rust functions (`abs_i64`, `abs_i128`, total `abs_to_u128`, total `non_negative_cents`, `div_round_half_away`, `div_round_half_away_i128`, `round_dollars_cents` tie-breaking/symmetry/idempotency/monotonicity — tightening `round_dollars_cents_neg` to `I64.min + 101` for exact two's-complement asymmetry — total `truncate_dollars_cents`, `mul_div_round`, `mul_rate_cents`, `mul_rate_dollars_cents`, `div_rate_ceil_dollars_cents`, total `clamp_unit_rate`, `cmp_rates`, loop proof `pow10_i128`, and total Euclidean loop proof `gcd_u128`). `formal/lean/T4A/Money.lean` remains retained for `t4a-vectors` on Lean `v4.36.0`.
- [x] **Phase 2B (`t4a-tax-kernel`):** Resolved 3 Aeneas Lean codegen collisions (`aa405f4f1`: param `brackets` → `rows`, `BoundaryScalar::Bool` → `Flag`, `is_positive_cents` helper for short-circuit `Bool`s), imported unmodified `-split-files` output (`Types.lean`, `Funs.lean`, `FunsExternal_Template.lean`) from green `aeneas.yml` run `52688390286`, wired zero-axiom `formal/aeneas/external/T4aTaxKernel/FunsExternal.lean` (all `19` symbols bridging to `T4aMoneyCore`), and proved **`35` zero-`sorry`/zero-`admit`/zero-`axiom` theorems/lemmas** in `formal/aeneas/T4AAeneas/TaxKernelProofs.lean` (`71` total Aeneas proof theorems/lemmas across `4` proof files; `lake build` `3,676` jobs green, `0` errors, `0` warnings; TCB updated to `"Charon + Aeneas Rust-to-Lean 4 extraction soundness (all kernel crates code-linked)"`). Covers `@[step]` `t4a_money_core` bridges, `min_i64`/`max_i64`/`min_u32`, `brackets.eval_flat_tax`, `brackets.eval_brackets_sorted` (nonpos/empty/single-bracket loop), `f8959` (`w2_has_blank_box5_with_box6`, `compute_f8959_part1_2_tax` exact & zero-below-threshold, `compute_f8959_part5_withholding` empty & single blank-Box-5 bug-fix proof), `itemized` (`medical_deduction`, `disallowed_salt_income_tax`), `apportionment.prorate_by_ratio`, `ostc` (`eval_proportional_ostc_zero_guard`, `eval_flat_rate_ostc_caps`), and `penalties_and_intake` (`is_boundary_scalar_triggered`, `clamp_cents_to_cap`, `compute_excess_ss_tax_cents`).

### Phase 2 — Pure Tax Kernel Crate (`t4a-tax-kernel`) + Aeneas/Lean 4 Expansion *(Implemented)*
Created `crates/t4a-tax-kernel` (pure structs/slices/fixed arrays, no `HashMap`/`OnceLock`/`serde`/`Hash`, consumed by `t4a-states-common`, `t4a-fed-2026`, and `amend.rs` while leaving TY2025 untouched) — **`50/50` (`100%`) `t4a-fed-2026` rule modules delegated**:
- [x] **Wave 2A (Shared primitives):** `brackets`, `carryover`, `apportionment`, `ostc`, `itemized`.
- [x] **Wave 2B (Core Federal TY2026 worksheets):** `f8959`, `tax_computation`, `ss_benefits`, `capital`, `f8812`, `eic`.
- [x] **Wave 2C (Core forms, credits & schedules):** `core_forms` (10 modules + Form 1040-X `amend.rs`), `credits_retirement` (`f8995`, `f8995a`, `f8962`, `f6251`, `f8889`, `f8880`, `retirement`, `f5329`), `schedules_ace` (`scha`, `schc`, `sche`), plus Lean 4 specs (`CoreForms`, `QbiAmtHsa`, `SchedulesAce`).
- [x] **Wave 2D (Remaining 24 TY2026 federal modules → `50/50`):** `international_credits` (`f1116`, `foreign_tax_credit`, `f2555`, `fbar`, `f8839`, `f5695`), `business_assets` (`f4562`, `f4797`, `f8829`, `f461`, `f8582`, `k1`), `family_education` (`f2441`, `f8863`, `f8615`, `f8814`, `f8283`, `schh`), `penalties_and_intake` (`f2210`, `schai`, `filing_status`, `boundaries`, `documents`, `document_fields`), plus Lean 4 specs (`InternationalBusiness`, `FamilyEducationPenalties`) and direct `t4a_tax_kernel` parity in `lean_vectors.rs`.

### Phase 3 — Kani Bounded Model Checking *(Implemented — runs on `ubuntu-latest` nightly CI)*
Added `18` `#[cfg(kani)]` harnesses (zero runtime cost; scoped in `.github/workflows/nightly-assurance.yml` to `-p t4a-money -p t4a-graph -p t4a-model -p t4a-session`):
- [x] `t4a-money` (`6` harnesses): `round_dollars`, `mul_rate`, `div_round_half_away`, `rate_new`, `clamp_unit_rate`, `from_str`/`parse_scaled` panic-freedom.
- [x] `t4a-graph` (`4` harnesses): 3-node DAG `set_value` & `propagate_inputs` == `recompute_all`, `reads_self`/`mask_self`/override soundness, cycle rejection.
- [x] `t4a-model` (`4` harnesses): repeat-group `add`/`remove`/renumbering bounds & zero orphans; `parse_doc_box_value` (`w2`, `1099-r`, `1099-b`) panic-freedom.
- [x] `t4a-session` (`4` harnesses): `validate_filing_diagnostics` refusal gate (extracted from `validate_filing_export`, avoiding `OnceLock`/`getrandom`), `T4A_ENC_02`/`T4A_ENC_01` header framing & `MODE_PASSPHRASE` enforcement.

### Phase 4 — Updated TLA+ Specs & Selective Deepening *(TLA+ Complete; State Kernels Optional)*
- [x] Upgraded `FactGraph.tla` (`mask_self`, `explicit_derived_overrides`, batch updates, deferred removal) and `SessionSafety.tla` (`HistoryStore`, `update_document_with_owner`, Form 1040-X `amend`, carryover roll-forward) — `13` unique invariants verified exhaustively by TLC (`0` errors).
- [x] Route TY2026 resident CA Schedule P zero-floor subtraction through the existing extracted tax-kernel helper. Isolate the ordinary MFS add-back and exemption phaseout in pure California worksheet functions. `TaxKernelProofs.lean` verifies the shared subtraction, the line 26 zero boundary, the 25% and 7% cent rounding used by Schedule P, and the two floors in federal Form 6251 lines 9 and 11. California tests cover the worksheet composition and filing diagnostics.
- [ ] Optional future expansion: directly extract the CA Schedule P worksheet composition and evaluate NY IT-201 recapture arithmetic.
- Re-evaluate **Verus** only if unbounded deductive verification of `t4a-graph`'s CSR topo-sort/propagation is desired beyond Kani + TLA+.

## 5. Key Risks & Mitigations

| Risk | Mitigation |
| --- | --- |
| **Aeneas Lean version lag** vs `formal/lean/` (`v4.36.0`) | Isolate Aeneas proofs in `formal/aeneas/` with its own `lean-toolchain` and Lake project. |
| **Charon nightly / `i128` / loop friction** | Phase 1 pilot on `t4a-money-core` validates `i64`/`i128` and `gcd` extraction before refactoring tax rules in Phase 2. |
| **No WSL2 on Windows dev host** | Extraction & Kani run in `ubuntu-latest` CI; committed `.lean` outputs allow native Windows `lake build`. |
| **Annual inflation parameter churn** | Keep Aeneas proofs parametric over input parameter structs; validate live TOMLs via Z3 (`verify_brackets.py`, `verify_phaseouts.py`). |

# Tax Return 4 All — Handoff

**Current state and what to do next, not a changelog.** Keep this file under 200 lines
(`cargo test --workspace` warns at 200–250 lines and fails above 250). Record completed
activity in [`docs/activity_history.md`](docs/activity_history.md) and replace state here in place.

## Where things stand

- **Coverage & verification (`2026-12-29`):** `53/53` jurisdictions (`us` + `52` sub-federal TY2025),
  `992/992` SHA-256-verified sources (`research/sources/*.toml`), `221/221` verified specs (100% active + `10` `DEFERRED.md` TY2026 notes), `685` scenarios, and `117` official TY2025 PDF maps (`44` jurisdictions; `117` bundled official blank PDFs under `forms/official/2025/`, 100% offline).
- **TY2025 (beta complete; immutable math crates except approved exceptions) + Form 1040-X (`amend.rs`):**
  Full TY2025 `t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, and `t4a-states-2025` (`52` sub-federal modules, `117` PDF maps incl. `f1040x`, `f8995a`, `f1116`, `caschd`, and CA `schca` Side 5/6) with full **`21/21` federal forms parity** with TY2026 (incl. Forms 8995-A, 1116, K-1, 8962, 4797, 8829, 461, Sch H, 5695, 8839, 8814, 8615, 2555, QCD, CA SDI/PFL, and CA Sch P AMT) plus Form 1040-X amended returns.
- **TY2026 Multi-Year (early preview; PDF export strictly gated):**
  - **Federal (`21` forms in `Session::list_forms()`):** Phases 1–7, FBAR / Form 8938 screen, Schedule K-1, Form 8962/1095-A PTC (`167` Table 2 FPL brackets), and `50/50` rule modules backed by pure `#![no_std]` `t4a-tax-kernel`.
  - **CA & NY Phase 3 (`t4a-ca-2026`, `t4a-ny-2026`):** CA Form 540/540NR, Sch D/CA/P, FTB 3885A/3801/3532/3506 (`FTB 3514/5805`, L51–53 stay `Unsupported`); NY IT-201/203/112-R/360.1/Y-203 & MCTMT (`IT-2105.9`, `IT-209`, `IT-227` stay `Unsupported`).
  - **CA Schedule P (540) AMT:** `t4a-ca-2026/src/amt_kernel.rs` holds pure MFS add-back and exemption arithmetic and uses the code-linked shared tax-kernel zero-floor subtraction. The graph applies the conservative 2025 thresholds and flags positive floor AMT for review pending verified TY2026 parameters.
  - **Tier-2 States (`42` active TY2026 sub-federal jurisdictions):** `9` no-income-tax + `31` active income-tax states (incl. `nm` unblocked `2026-12-28` and `9` reconciled final 2026 state forms: `az, ga, hi, ks, mo, ne, nj, ok, va`), all `form_required -> Some(false)` pending `forms/2026/` maps (`docs/TY2026_PDF_MIGRATION.md`: `1` exact, `8` shifted_only, `19` needs_mapping_review, `89` missing_draft_pdf).
  - **Deferred TY2026 states (`10`):** `ar, dc, id, ma, md, me, mt, nd, or, sc`.
- **Desktop App, Document Intake & UX (`app/`, `t4a-agent`, `t4a-import`, `t4a-session`):**
  - **Tauri 2 + SvelteKit 5:** `58` IPC commands (`src-tauri/src/{lib,updater}.rs`), `5`-step Personal & Family wizard (incl. Step 5 Health Coverage), `16` paper document editors (`W-2`, `1099-INT/DIV/B/NEC/MISC/K/R/G/SA`, `5498-SA`, `1098/E/T`, `SSA-1099`, `W-2G`) with multi-line 1099-B, optional BYOA AI intake (`t4a-agent`, off by default, local PII masking, live progress streaming, `agy`/Codex/Claude CLI + HTTP providers), offline PDF/CSV import, duplicate detection, and encrypted `.t4a` saves (`T4A_ENC_02`) with resume state and auto-save version history (`HistoryStore`, default 14 days / 50 snapshots).
  - **UI Craft & Guardrails:** Offline `Inter Variable` + `JetBrains Mono Variable` fonts, tabular numerals, left-rail `FormsView` column strip, `ExportView` full `list_export_forms()` preview + interactive mailing checklist, red needs-fix highlighting + unified `resolveDiagnosticRoute()` / `<AttentionBanner>` (Rule 5b), source-first questions (Rule 5c), guided Tier 1/2 wizards (`app/src/lib/components/guided/`), and synchronous `< 1280px` CSS hiding of `InspectorPane` / toggle.
  - **Verification:** `npm --prefix app run lint` clean (`0` errors/warnings, enforced in `ci.yml`), `ui_guidelines.spec.ts`, `axe(0)` across `59/59` `/uxaudit` screens, and full Playwright E2E suite.
- **Formal Verification & Testing Assurance (`docs/FORMAL_VERIFICATION_PLAN.md`, `docs/TESTING_ASSURANCE_PLAN.md`):**
  - **Aeneas Phases 1B & 2B Complete (`formal/aeneas/`, Lean `v4.38.0-rc2`, `AeneasVerif/aeneas@b8ec57b5`):** `2/2` pure `#![no_std]` kernel crates code-linked (`t4a_money_core`, `t4a_tax_kernel` via zero-axiom `FunsExternal.lean`), **`76` code-linked theorems/lemmas** (`MoneyProofs.lean`: `36`, `TaxKernelProofs.lean`: `40`), including resident CA Schedule P rates and zero-AMT arithmetic and federal Form 6251 final tax.
  - **Spec-first Lean 4 (`formal/lean/`):** `16` files (`11` IRS specs), `174` theorems/lemmas, `242` golden vectors. **Kani:** `18` harnesses. **Mutation testing:** `475/475` caught (`0` missed, `0` timeouts). **Z3 SMT (`5` scripts):** `130/130` param files (`9,323` checks, `30` proofs). **TLA+ / TLC:** `2` specs, `13` invariants. **Tier A ATS:** `9` TY2026 fixtures (`ats-2026.toml` `14/14`). **Tier B guide:** gitignored `internal_docs/IRS_ESERVICES_SOFTWARE_DEVELOPER_GUIDE.md`. **PSL Tax-Calculator diff:** `scripts/diff_taxcalc.py` (`1,639/1,813` TY2025 & `1,593/1,644` TY2026 exact).
- **Releases, CI & Public Presence (`docs/RELEASING.md`):**
  - **Linux packaging:** Tagged builds include an amd64 Debian package targeting Debian 13+ and Ubuntu 24.04+. The release workflow offers Linux-only draft builds and requires the `.deb` for zero-rebuild RC promotion. Verify installation and TY2025 PDF export from the first packaged Linux RC.
  - **Platform checks:** Desktop CI runs native Tauri Clippy and tests on Ubuntu 24.04 alongside Windows and macOS. Linux installs updates through the downloaded Debian package. Android debug builds are experimental and manual-only.
  - Repo is **`PUBLIC`** (Apache-2.0); website `taxreturn4all.com` (`shyoo/taxreturn4all-site`). Latest final release before `v0.1.6-rc.1`: **`v0.1.5`** (Windows zero-UAC NSIS `-setup.exe`, `.msi`, `-portable.zip`; Developer ID signed & Apple-notarized macOS `aarch64`/`x64` `.dmg`; GitHub provenance attestations; zero-rebuild `/release promote` via core `X.Y.Z` RC stamping; dev `+build` update suppression).
  - **Pre-`v0.1.6-rc.1` hardening (`2026-12-29`):** Fixed `ci.yml` so `main` pushes never cancel mid-flight and `changes · detect` runs full CI when the prior `main` run did not succeed; added `eslint` to `web · lint`; upgraded all 5 workflows to Node 24 official GitHub Actions (`checkout@v7`, `setup-node@v7`, `cache@v6`, `upload-artifact@v7`, `download-artifact@v8`, `setup-java@v6`, `setup-python@v7`, `attest-build-provenance@v4`); synced Beta & macOS signing copy across `README.md`, `WelcomeView.svelte`, and `release.yml`.
  - **CI & Landing Performance:** `sccache` + Playwright caching + `PW_WORKERS=2` + 4-vCPU `test-fast` budget `(2,4,3,4)` in `ci.yml`; `cargo xtask verify-landing` enforces a `120s` budget (`~108–114s` warm).

## Retained engineering notes & owner decisions

- **No inline expansion (owner rule, `UX-117`, `2026-12-19`):** Add/Edit for any record opens a modal or dedicated page, never an editor mid-page (`docs/UI_GUIDELINES.md` Rule 4b; guarded by `ui_guidelines.spec.ts` and `expectOpensSeparateSurface()`).
- **License & build caps:** Licensed under **Apache-2.0** only (`LICENSE`). `debug = "line-tables-only"`; `scripts/prune-target.mjs` caps `target/` at `18 GiB` (`12 GiB` low-water) and `app/src-tauri/target/` at `8 GiB` (`5 GiB` low-water), with `.warmstart/project.json` setting `workspaces.pruneOnRelease: ["app/src-tauri/target"]`.
- **Versioning:** Git tags drive versions (`scripts/version.mjs`); never edit `version` in `package.json`, `Cargo.toml`, or `tauri.conf.json` to cut a release.
- **Open owner decision:** FBAR open question 4 (joint Schedule B line 7a/7b) awaits owner decision.

## Next tasks & human-only gates

- **Next engineering tasks (deferred past `v0.1.6`):** Decide on IRS e-Services Software Developer enrollment, verify TY2026 CA Schedule P parameters against the final FTB edition when available, and evaluate direct extraction of CA Schedule P composition and NY IT-201 recapture arithmetic.
- **Verify the next RC and promote:** Install and test the Windows, macOS, and Linux builds, including synthetic TY2025 PDF export from the installed Debian package, then run `/release promote`.
- **Installed-package clean-VM MSI/NSIS test & screen-reader walkthrough (`docs/DESKTOP_VALIDATION.md`):** Test `.msi` / `-setup.exe` in a clean VM/account with Narrator/NVDA, high contrast, and 200% scaling.
- **Real-taxpayer commercial-software parity comparison:** Run owner's prior-year packet locally outside the repo; the TY2025 refinance-points PDF discrepancy from `t1571` remains unverified in the comparison software.
- **Android CI / Windows & Android signing / iOS / final TY2026 intake:** Configure signing if publishing, run `tauri ios init` on macOS, intake final 2026 IRS Form 1040/schedules, and re-audit the `10` deferred TY2026 states when published.

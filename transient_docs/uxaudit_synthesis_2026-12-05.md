# Dual-Model `/uxaudit` Synthesis (`2026-12-05`)

Synthesized from two independent audit-only runs on commit `99f33ee60` across all **37 desktop & mobile screens**:
- **Gemini Neon (`gemini-4-neon`, `high`, `t1470`):** [`transient_docs/uxaudit_all_gemini_2026-12-05.md`](uxaudit_all_gemini_2026-12-05.md) — **64 / 100 (Grade D)** (`7` root-cause `🔴` blockers)
- **Opus 5.5 (`claude-opus-5-5`, `medium`, `t1471`):** [`transient_docs/uxaudit_all_opus_2026-12-05.md`](uxaudit_all_opus_2026-12-05.md) — **62 / 100 (Grade D)** (`1` `🔴` blocker, `31` `🟠` broken/misleading)

---

## 1. Cross-Model Convergence & Unique Catches

| Finding ID | Consensus / Finder | Severity | Disp. | Issue Summary |
| --- | --- | --- | --- | --- |
| `UX-101` | Both (`F-01` / `21 #1`) | 🔴 | `D, A` | `AdvancedFieldsDrawer.svelte` uses nonexistent `--bg-app` token -> completely transparent background over underlying page text; search ranks date-of-death above `"deduction"` |
| `UX-102` | Both (`F-02` + `19 #1`) | 🔴 | `A, B, C` | Form 2210 boolean safe-harbor inputs (`us.prior.no_tax_liability_2024`, `return_filed_12_months`) render as `$ 0.00` (Gemini `🔴`), AND `us.estimated_payments_made` is missing from guided `Payments` topic (Opus `🔴`), while `Prior tax 2025` confuses TY2025 filers |
| `UX-103` | Both (`F-03` / `31 #1`) | 🔴 | `A, C` | TY2026 `ExportView.svelte` lacks an up-front Draft Export Locked banner, keeps Export buttons enabled, and displays `(2025)` form titles, blanks, and `TaxReturn2025` filename |
| `UX-104` | Both (`F-04` / `30 #1–3`) | 🔴 | `A, C` | `ExportView.svelte` hardcodes static forms (`FTB 3582` payment voucher + check instructions shown on a `$2,406` CA refund!), prefills fake `AlexParker` paths with no `Browse...` Save-As picker, and has `C:\\path\\to\\original_return.t4a` double-backslash placeholder |
| `UX-105` | Both (`F-05` / `25–27`) | 🔴 | `D, A, C` | `FormsView.svelte` long `LINE ID` pills smash over `OFFICIAL DESCRIPTION`, rows sort lexicographically (`l10` before `l1a`), internal `ws.*` / `agi_before_passive_loss` / phantom `$41,863` SS worksheet lines flood Form 1040, `.count` lines print as `$2.00`, CA 540 shows raw `ca.f540.l*` / `is_blind`, and stale `Why?` inspector persists across tabs |
| `UX-106` | Both (`F-06` / `32 #1–3`) | 🔴 | `A, B, C` | Contradictory duplicate California residency questions (`ca.residency.status` offering `Form 540NR` followed by legacy `ca.residency` calling it `(not supported)`), plus leaked `snake_case` slugs in CA/NY residency & use tax |
| `UX-107` | Both (`F-07` / `38 #1`) | 🔴 | `D` | Mobile `ReviewView` (`390×844`) clips summary KPI cards, all `Jump to Fix →` buttons (`right: 395px > 390px`), and truncates `Proceed to Export PDF →` to `Proceed to Ex` |
| `UX-108` | Both (`F-08` / `10 #1, 12`) | 🟠 | `A, B, C` | `MoneyInput.svelte` shows double `$ $0.00` prefix; computed Schedule E lines (`us.sche.l23a`–`l26`) revert typed input and inflate blank progress (`8 of 138`) + false `"Entered"` badges; Property-A depreciation shows with `0` rental properties |
| `UX-109` | Both (`F-09` / `13, 15, 16, 17, 20`) | 🟠 | `B, A` | Topic copy & input defects: duplicate Education educator labels (`×2`); dummy `Schedule A mortgage no interest/no points` & raw Schedule A labels; raw `schd_l7..l21`, `Capital k1 *`, and `"Repeat *"` boilerplate; incomplete HSA copy; raw 8-item Form 1116 checklist |
| `UX-110` | Both (`F-10` / `07 #1–4`) | 🟠 | `A, B, D` | Household person card dumps 38–40 fields (`2,869px`), 18 full-width relationship radios, zero-indexed `Person 0 ...` labels, yes/no `Highest AGI` phrasing, and ungated tiebreaker / Form 8332 / Form 2120 rules |
| `UX-111` | Opus `05 #1` + Both `28/29` | 🟠 | `C, A` | Premature `"Selected filing status does not meet eligibility facts"` error when `us.filing_status` is still blank on Married Step 2; raw `Affected identifiers: <fact_id>` printed on diagnostic cards; no post-Jump-to-Fix focus/highlight |
| `UX-112` | Both (`22, 23, 34, 35, 36`) | 🟠/🟡 | `A, B, D` | `CommandPalette` lists New York on a CA-only return & uses mismatched screen names; `DocumentsView` doesn't auto-select W-2 and shows raw `StagedIntake JSON`/`schema_version`; Illinois emits premature `"Tier 1"` diagnostic & `IL` breadcrumb; mobile top bar stacks 3 rows (`155px`); `TopBar` shows `$0.00` refund & `TY2025` before return exists |
| `UX-113` | Both (`01, 02, 14, 23, 27`) | 🟡 | `A, B, D` | Inconsistent money formatting (`$31500.00` / `$92000.00` vs `$93,250.00`), hardcoded `"Official IRS and California forms"` Welcome copy, `1099-G + Add` wrap, `1 errors` pluralization, `uxaudit_driver.mjs` stale `app/build` auto-detection |

### Owner-Decision Items (`Disp. E` — Noted Without Guessing)
1. **California MFS Community Property Notice (`09 #1`):** Should an automatic California community-property reminder / informational diagnostic surface when a CA filer selects MFS?
2. **`Proceed to Export PDF →` CTA State on Review (`29 #5`):** Should `Proceed to Export PDF →` remain enabled on TY2025 (with blocking-error warning) or be hard-disabled whenever blocking Review errors exist? *(Kept enabled with pre-export warning banner in Fix Run so existing refusal/error-guard workflows continue intact pending owner preference.)*

---

## 2. Separate Fix Run Verification Plan

- Strictly preserve immutable TY2025 math crates (`t4a-fed-2025`, `t4a-ca-2025`, `t4a-ny-2025`, `t4a-states-2025`); apply all fixes in `app/`, `crates/t4a-session` presentation layer, and `t4a-*-2026`.
- Add permanent Vitest (`interview_ux_invariants.spec.ts`) and Playwright E2E (`interview_ux_audit.spec.ts`) assertions for every `🔴`/`🟠` defect class.
- Re-run `uxaudit_sweep.mjs --scope all` and visually verify every fixed screen PNG + full workspace CI + Windows installers rebuild + `test:desktop`.

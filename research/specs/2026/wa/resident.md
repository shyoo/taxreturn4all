# Washington Individual Income Tax & Capital Gains Excise Tax Boundary — TY2026

| | |
|---|---|
| Form | `none` for individual income tax (`wa.summary.*` via `NoIncomeTaxState` + Tier 1 capital gains boundary hook) |
| Sources | `wa-dor.income-tax.2026`, `wa-dor.capital-gains-tax.2026`, `wa-dor.capital-gains-owe.2026`, `wa-dor.capital-gains-faq.2026`, `wa-leg.rcw-82-87-040.2026`, `wa-leg.rcw-82-87-060.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Partially supported (Tier 1): `$0` individual wage/ordinary income tax is supported for all residency statuses; Washington Capital Gains Excise Tax (`RCW 82.87`) above the published TY2026 **`$290,000`** standard deduction triggers an explicit `Unsupported` diagnostic (`wa.capital_gains`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wa.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`NoIncomeTaxState`) |
| `wa.capital_gains.wa_long_term_gains` | Money (optional) | Net long-term capital gains allocated to Washington after `RCW 82.87.050` exemptions (real estate, retirement accounts, etc.) | `RCW 82.87.040`; `wa-dor.capital-gains-owe.2026` |
| `us.schd.l15` | Money | Federal net long-term capital gain or (loss) from Schedule D Line 15 (conservative proxy when `wa.capital_gains.wa_long_term_gains` is absent) | `research/specs/2026/us/f1040-core.md` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.w2.*.box15` / `.box17` | Text / Money | Employer state postal code (`"WA"`) and state income tax withheld | Form W-2 boxes 15, 17 |
| `us.1099-*` / `us.w2g.*` state boxes | Text / Money | State tax withheld matching `"WA"` | Federal information returns |
| `wa.unsupported.*` | Any | Escape-hatch marker for out-of-scope Washington tax items | Engine boundary convention |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wa.summary.agi` | Washington Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `wa-dor.income-tax.2026` |
| `wa.summary.total_tax` | Washington individual income tax | `$0.00` for ordinary/wage income; Tier 1 does **not** compute `RCW 82.87` capital gains excise tax (guarded by `wa.capital_gains.scope`) | dollars | `wa-dor.income-tax.2026`; `wa-leg.rcw-82-87-040.2026` |
| `wa.summary.refund_or_owed` | Washington refund or amount owed | `sum_state_w2_withholding("WA") + sum_state_1099_withholding("WA") - wa.summary.total_tax` | dollars | `wa-dor.income-tax.2026` |
| `wa.scope` | Washington scope & zero-withholding check | Emits `Unsupported` for `wa.unsupported.*`; emits `Warning` if WA state withholding `> $0` | n/a | `wa-dor.income-tax.2026` |
| `wa.capital_gains.scope` | Washington Capital Gains Excise Tax Tier 1 boundary | Let `ltcg = wa.capital_gains.wa_long_term_gains` if present, else `us.schd.l15`. If `ltcg > $290,000`, emit `Diagnostic::unsupported` with ID `wa.capital_gains` | n/a | `wa-dor.capital-gains-owe.2026`; `wa-leg.rcw-82-87-040.2026`; `wa-leg.rcw-82-87-060.2026` |

## Conditions and edge cases

1. **No Individual Wage / Ordinary Income Tax for TY2026:**
   - Per `wa-dor.income-tax.2026`, *"Washington does not currently have an individual income tax."*
   - Senate Bill 6346 (enacted in 2026) establishes a 9.9% individual income tax on AGI over `$1,000,000`, taking effect **January 1, 2028** (first returns due April 2029); it does **not** apply to TY2026 (`wa-dor.income-tax.2026`).
2. **Washington Capital Gains Excise Tax (`RCW 82.87`) — TY2026 Thresholds & Tier 1 `Unsupported` Boundary:**
   - **TY2026 Standard Deduction (`$290,000`):** Per `wa-dor.capital-gains-owe.2026`, the official TY2026 standard deduction is **`$290,000`** per individual, married couple, or domestic partnership (`RCW 82.87.060(1)`, shared single deduction regardless of joint or separate filing). Individuals whose gains are exempt or `<= $290,000` owe `$0` and need not file (`wa-dor.capital-gains-faq.2026`).
   - **TY2026 Other Published Thresholds (`wa-dor.capital-gains-owe.2026`):** Charitable donation threshold **`$290,000`**; maximum charitable deduction **`$116,000`**; QFOSB maximum income **`$11,578,000`**.
   - **Tiered Statutory Rates (`wa-leg.rcw-82-87-040.2026`):** `7%` on the first `$1,000,000` of taxable Washington capital gains; `9.9%` (`7%` + `2.90%`) on taxable Washington capital gains exceeding `$1,000,000`.
   - **Tier 1 Boundary Guard (must never silently return `$0`):**
     - If `wa.capital_gains.wa_long_term_gains` (or fallback `us.schd.l15` when `wa_long_term_gains` is absent) `> $290,000`, `wa.capital_gains.scope` MUST emit `Diagnostic::unsupported` (`wa.capital_gains`).
     - If `wa.capital_gains.wa_long_term_gains` is explicitly set `<= $290,000` (e.g., all Schedule D gains are exempt real estate or retirement account gains under `RCW 82.87.050`), no `Unsupported` diagnostic is emitted and `wa.summary.total_tax` is `$0`.
     - **MFS Combined Spousal Deduction Note (Tier 2):** Under `RCW 82.87.060(1)` (`wa-leg.rcw-82-87-060.2026`), spouses/domestic partners share a combined `$290,000` standard deduction even when filing separate returns.
3. **Erroneous State Income Tax Withholding on W-2 / 1099:** Non-zero `"WA"` state withholding triggers a `Severity::Warning` diagnostic in `wa.scope`, and `wa.summary.refund_or_owed` equals the overwithheld amount.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`wa-single-w2`) | Single WA resident, W-2 `$120,000`, Box 15 `"WA"`, Box 17 `$0`, no capital gains | `wa.summary.agi = 120000`, `wa.summary.total_tax = 0`, `wa.summary.refund_or_owed = 0` |
| Synthetic TY2026 Under Threshold (`wa-ltcg-under-threshold`) | Single WA resident, W-2 `$100,000` + LTCG `$290,000` (`<= $290,000` TY2026 std ded) | `wa.summary.agi = 390000`, `wa.summary.total_tax = 0`, `wa.summary.refund_or_owed = 0` |
| Synthetic TY2026 Over Threshold (`wa-ltcg-over-threshold-boundary`) | Single WA resident, W-2 `$100,000` + `wa.capital_gains.wa_long_term_gains = 350000` (`> $290,000`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["wa.capital_gains"]`) |
| Synthetic TY2026 Exempt Override (`wa-real-estate-exempt-override`) | MFJ WA residents, federal LTCG `$400,000` from exempt real estate (`wa.capital_gains.wa_long_term_gains = 0`) | `wa.summary.agi = 400000`, `wa.summary.total_tax = 0`, `wa.summary.refund_or_owed = 0` |

## Changes from prior year

- **Standard deduction & thresholds (`wa-dor.capital-gains-owe.2026`):** Increased for TY2026 from `$278,000` (TY2025) to **`$290,000`**; charitable donation threshold increased from `$278,000` to **`$290,000`**; maximum charitable deduction increased from `$111,000` to **`$116,000`**; QFOSB maximum income increased from `$11,095,000` to **`$11,578,000`**.
- **Prepayment option (`wa-dor.capital-gains-faq.2026`, `wa-dor.capital-gains-tax.2026`):** Starting with TY2026, taxpayers may prepay Washington capital gains excise tax up to six months before the April 15, 2027 due date (beginning Oct. 15, 2026).

## Open questions

- **Tier 2 Full `RCW 82.87` Calculator:** Defer full computation (`7%` / `9.9%` tiered brackets, exemptions, QFOSB, charitable deduction above `$290,000`, B&O/other-state credits, and MFS combined spousal cap) to Tier 2; `wa.capital_gains.scope` guards the `$290,000` boundary with `Diagnostic::unsupported`.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter wa-2026`: verified 6/6 pinned sources (`wa-dor.income-tax.2026`, `wa-dor.capital-gains-tax.2026`, `wa-dor.capital-gains-owe.2026`, `wa-dor.capital-gains-faq.2026`, `wa-leg.rcw-82-87-040.2026`, `wa-leg.rcw-82-87-060.2026`).
  - Audited cached WA DOR & RCW sources directly: confirmed no individual income tax for TY2026 (SB 6346 `9.9%` over `$1M` eff. Jan. 1, 2028), TY2026 capital gains standard deduction **`$290,000`**, charitable donation threshold **`$290,000`**, max charitable deduction **`$116,000`**, QFOSB max income **`$11,578,000`**, tiered `7%` / `9.9%` rates (`RCW 82.87.040`), shared spousal standard deduction (`RCW 82.87.060(1)`), and TY2026 prepayment option starting Oct. 15, 2026.
  - Confirmed `crates/t4a-states-2025/src/wa.rs` compatibility (`primary_form() = None`, `wa.summary.{agi,total_tax,refund_or_owed}`, `wa.capital_gains.scope` `> $290,000` conservative `Unsupported` boundary `wa.capital_gains`) and verified all 4 worked examples in Python `Decimal`.

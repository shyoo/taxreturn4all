# Form NJ-1040: New Jersey Resident Income Tax Return — TY2026

| | |
|---|---|
| Form | `nj.nj1040` (`nj1040`) |
| Sources | **2026 Primary:** `nj-dot.nj1040.2026`, `nj-dot.nj1040i.2026`, `nj-dot.njit35.2026`, `nj-dot.njwt.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26; updated 2026-12-28 for published 2026 NJ-1040 / NJ-1040I — verified by independent TY2026 Spec Verifier, 2026-12-28) |
| Scope | Tier 1 full-year resident core (`nj.residency == "full_year_resident"`): Form NJ-1040 wages, taxable/exempt interest (including U.S. Treasury exemption), ordinary dividends, Schedule NJ-DOP capital gains (with no loss carryover — net losses floored at `$0`), personal/senior/blind/disabled/veteran/dependent/college exemptions (`$1,000` / `$1,500` / `$6,000`), **Pension & Other Retirement Income Exclusions (Lines 28a/28b chart & Worksheet D per `nj-dot.nj1040i.2026` pp. 20–21)**, Worksheet F medical deduction (`> 2%` NJ Gross Income), Worksheet H Property Tax Deduction (`$15,000` max, `18%` rent, halved for MFS same home) vs. refundable Property Tax Credit (`$50` / `$25` MFS), **2026 `$50`-bin NJ Tax Table (`< $100,000`, pp. 54–62) & Table A / Table B `1.4%–10.75%` Rate Schedules**, `$10,000`/`$20,000` filing thresholds, NJ withholding, and NJ estimated payments. **Explicit `Unsupported` boundaries:** part-year/nonresident (`nj.nonresident_part_year`), Schedule NJ-COJ (`nj.other_state_credit`), NJ EITC (`nj.eitc`), NJ Child Tax Credit (`nj.child_tax_credit`, age `<= 5` on `2026-12-31`, `dob >= 2021-01-01`, `l42 <= $80,000`, TY2026 tiers `$1,250/$1,000/$750/$500/$250` per `NJ-1040I` p. 44), Child & Dependent Care Credit (`nj.child_dependent_care_credit`), business/pass-through income (`nj.business_income`), Use Tax (`nj.use_tax`), Shared Responsibility Payment (`nj.shared_responsibility_payment`), `NJ-2450` excess UI/DI/FLI (`nj.excess_ui_di_fli`), and paper PDF export pending 2026 AcroForm field-map verification. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single` (1), `mfj` (2), `mfs` (3), `hoh` (4), `qss` (5) | `nj-dot.nj1040i.2026` p. 3 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Age 65+ on `2026-12-31` (`dob <= 1961-12-31`); age 62+ (`dob <= 1964-12-31`) | `nj-dot.nj1040i.2026` p. 2 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Bool | Blind/disabled exemption (`$1,000` each) | `nj-dot.nj1040i.2026` p. 2 |
| `us.dependents.count` / `us.person.N.dob` | Int / Date | Federal dependents (`$1,500` each); `dob >= 2021-01-01` detects age `<= 5` NJ CTC boundary | `nj-dot.nj1040i.2026` p. 2 |
| `us.w2.*.box1` / `box15` / `box16` / `box17` | Money / Text | Wages (`box16` if `box15 == "NJ"`, else `box1`) and NJ withholding (`box17`) | `nj-dot.njwt.2026`; `nj-dot.nj1040i.2025` baseline |
| `us.1099-int.*.box1` / `box3` / `box8` | Money | Taxable interest (`box1`), U.S. Treasury interest (`box3`, exempt), tax-exempt bond interest (`box8`) | `nj-dot.nj1040i.2025` baseline |
| `us.1099-div.*.box1a` / `box2a` | Money | Ordinary dividends (`box1a - box2a`) and capital gain distributions (`box2a` -> Sch NJ-DOP) | `nj-dot.nj1040i.2025` baseline |
| `us.1099-r.*.box1` / `box2a` / `box14` / `box15` | Money / Text | Pension/annuity/IRA distributions and NJ withholding | `nj-dot.nj1040i.2026` p. 2 |
| `us.schd.l7` / `us.schd.l15` | Money | Federal net ST/LT capital gain/loss (floored at `$0` in NJ — no net loss deduction) | `nj-dot.nj1040i.2025` baseline |
| `us.f1040.l27a` / `us.scha.l1` | Money | Federal EIC (triggers `nj.eitc` if `> 0`); medical expenses fallback | `nj-dot.nj1040i.2026` p. 2 |
| `nj.residency` / `nj.estimated_payments` | Enum / Money | Residency (`full_year_resident`) and 2026 NJ-1040-ES payments | `nj-dot.nj1040.2026`; `nj-dot.nj1040i.2026` |
| `nj.other_state_credit_claimed` | Bool | Claiming Schedule NJ-COJ credit -> `Unsupported` | `nj-dot.nj1040i.2026` p. 4 Line 17 |
| `nj.taxpayer.is_veteran` / `is_disabled` / `spouse.*` | Bool | Veteran (`$6,000` each); disabled (`$1,000` each) | `nj-dot.nj1040i.2026` p. 2 |
| `nj.dependents.college_count` | Int | Full-time college dependents under age 22 (`$1,000` each) | `nj-dot.nj1040i.2026` p. 2 |
| `nj.interest.non_nj_muni` / `nj_exempt` | Money | Out-of-state muni interest (taxable Line 16a) vs NJ muni (exempt Line 16b) | `nj-dot.nj1040i.2025` baseline |
| `nj.retirement.military_pension` / `nj.medical_expenses` | Money | Exempt U.S. military pension; NJ medical expenses | `nj-dot.nj1040i.2026` p. 2 |
| `nj.property_tax.{residency_type,taxes_paid,rent_paid,mfs_same_home}` | Enum / Money / Bool | Property tax / 18% rent inputs and MFS same-home half-cap flag | `nj-dot.njit35.2026` |
| `nj.health_coverage.uninsured` / `nj.unsupported.*` | Bool / Any | Health coverage gap (`true` -> `Unsupported`, default `false`); boundary markers | Engine boundary convention |

## Lines

All dollar amounts round to whole dollars (`ROUND_HALF_UP`).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nj.nj1040.l6`..`l13` | Exemptions | `l6`: `$1,000` (`$2,000` MFJ); `l7`: `65+ * $1,000`; `l8`: `blind/disabled * $1,000`; `l9`: `veteran * $6,000`; `l10+l11`: `deps * $1,500`; `l12`: `college * $1,000`; `l13 = sum(l6..l12)` | dollars | `nj-dot.nj1040i.2026` pp. 2, 4 Line 4 |
| `nj.nj1040.l15`..`l27` | NJ Income Categories & Total Income | Wages (`l15`), interest ex U.S. Treasury (`l16a`), ordinary dividends (`l17`), net gains floored at `$0` (`l19`), pension/IRA (`l20a`); `l27 = sum(l15..l26)` | dollars | `nj-dot.nj1040i.2026` p. 4 Line 1 |
| `nj.nj1040.l28c` / `l29` | Retirement Exclusion & NJ Gross Income | `l28a` (`$100k/$75k/$50k` — prorated by `months_resident/12` for part-year residents when `l27 <= $100k` — or `50%/37.5%/25%` / `25%/18.75%/12.5%` of `l20a` chart, age 62+/disabled); `l28b` (Worksheet D / E: same chart with percentages of `l27`, minus `l28a`, earned `<= $3,000`); `l28c = l28a + l28b`. `l29 = max(0, l27 - l28c)` | dollars | `nj-dot.nj1040i.2026` pp. 20–22, p. 4 Lines 2–3 |
| `nj.nj1040.l30`..`l39` | Exemptions, Medical & Taxable Income | `l30 = l13`, `l31 = max(0, medical - 0.02 * l29)`, `l38 = l30 + l31 + ...`, `l39 = max(0, l29 - l38)` | dollars | `nj-dot.nj1040i.2026` p. 4 Lines 4–13 |
| `nj.nj1040.l40a` / `l41` | Property Tax Deduction | `l40a = taxes_paid + 0.18 * rent_paid` (halved if `mfs_same_home`). If `l29 > threshold` (`$10k`/`$20k`), `ded = min(l40a, $15,000)` (`$7,500` MFS same home) if tax savings `>= $50` (`$25`); else `$0` | dollars | `nj-dot.njit35.2026`; `nj-dot.nj1040i.2026` pp. 1, 4 Line 14 |
| `nj.nj1040.l42` | New Jersey Taxable Income | `max(0, l39 - l41)` | dollars | `nj-dot.nj1040i.2026` p. 4 Line 15 |
| `nj.nj1040.l43` | Tax on Line 42 | `round_dollars(eval_brackets(l42, table(status)))` (`Table A` for `single`/`mfs`; `Table B` for `mfj`/`hoh`/`qss`). 2026 `$50`-bin midpoint Tax Table (`l42 < $100,000`, pp. 54–62). | dollars | `nj-dot.nj1040i.2026` p. 3 (`Table A`/`Table B`), p. 4 Line 16 |
| `nj.nj1040.l45`..`l54` | Balance of Tax & Total Tax Due | `l45 = l43 - l44` (`l44 = $0`), `l54 = l50` (`$0` if `l29 <= $10k/$20k` filing threshold) | dollars | `nj-dot.nj1040i.2026` pp. 1, 4 |
| `nj.nj1040.l55`..`l68` | Withholding, Prop Tax Credit & Refund/Owed | `l55 = Σ NJ withholding`, `l56 = $50` (`$25` MFS) if eligible & `l41 == $0`, `l57 = nj.estimated_payments`, `l66 = l55 + l56 + l57`, `l67 = max(0, l54 - l66)`, `l68 = max(0, l66 - l54)` | dollars | `nj-dot.nj1040i.2026` pp. 1–2, 4 |
| `nj.summary.agi` | Summary NJ Gross Income | `nj.nj1040.l29` | dollars | `StateSummaryConfig` |
| `nj.summary.total_tax` | Summary total tax | `nj.nj1040.l54` | dollars | `StateSummaryConfig` |
| `nj.summary.refund_or_owed` | Summary refund (+) or owed (-) | `nj.nj1040.l66 - nj.nj1040.l54` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **Table A & Table B Tax Rate Schedules (`nj-dot.nj1040i.2026` p. 3):**
   - **Table A (`single` / `mfs`):** `1.4%` (`$0–$20k`), `1.75%` (`$20k–$35k`), `3.5%` (`$35k–$40k`), `5.525%` (`$40k–$75k`), `6.37%` (`$75k–$500k`), `8.97%` (`$500k–$1M`), `10.75%` (`>$1M`).
   - **Table B (`mfj` / `hoh` / `qss`):** `1.4%` (`$0–$20k`), `1.75%` (`$20k–$50k`), `2.45%` (`$50k–$70k`), `3.5%` (`$70k–$80k`), `5.525%` (`$80k–$150k`), `6.37%` (`$150k–$500k`), `8.97%` (`$500k–$1M`), `10.75%` (`>$1M`). *(Note: `1040esi.pdf` p. 3 continues to print `-$1,154.50` in the `$70k–$80k` shortcut; exact cumulative marginal brackets give `-$1,155.00`, avoiding a discontinuity at `$70,000`.)*
   - For `$0 < l42 < $100,000`, `nj.rs` computes from the published 2026 `$50`-bin midpoint NJ Tax Table (`nj-dot.nj1040i.2026` pp. 54–62) with no fallback `Info` diagnostic.
2. **No Standard Deduction & No Federal Below-AGI Tie-In:** New Jersey uses Gross Income Tax (`NJ-1040`); federal standard deduction, Schedule 1-A, `§ 170(p)`, and `§ 199A` do not apply.
3. **Pension / Retirement Exclusion (`nj.nj1040.l28a` / `l28b`):** Unblocked `2026-12-28` using the published 2026 `NJ-1040I` chart & Worksheets D/E (pp. 20–22): for `l27` in `$100,001–$125,000` (`50%/37.5%/25%`) and `$125,001–$150,000` (`25%/18.75%/12.5%`), Line 28a applies percentages to `eligible_l20a` while Line 28b (Worksheets D/E) applies percentages to `l27`. For part-year residents, when entire-year income (`l27`) is `$0–$100,000`, the `$100k/$75k/$50k` maximum exclusion is prorated by `months_resident / 12` (not prorated when `l27 > $100,000`).
4. **Other Explicit `Unsupported` Boundaries:** `nj.nonresident_part_year`, `nj.other_state_credit`, `nj.eitc` (`us.f1040.l27a > $0`), `nj.child_tax_credit` (`dob >= 2021-01-01` age `<= 5` & `l42 <= $80,000` & not `mfs`), `nj.child_dependent_care_credit`, `nj.business_income`, `nj.shared_responsibility_payment`, `nj.excess_ui_di_fli`, and `nj.pdf_2026_unavailable`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single Homeowner (`nj-single-w2-homeowner`) | Single (1988), NJ W-2 `$120,000`, NJ wh `$5,000`, property taxes `$12,000` | `l13 = 1000`, `l29 = 120000`, `l39 = 119000`, `l41 = 12000`, `l42 = 107000`, Table A `l43 = 4690` (`4689.65 -> 4690`), `l68 = 310` |
| Synthetic TY2026 MFJ Homeowner (`nj-mfj-dependents-homeowner`) | MFJ, NJ W-2 `$120,000`, 2 children (ages 9 & 11), NJ wh `$4,000`, property taxes `$12,000` | `l13 = 5000`, `l29 = 120000`, `l39 = 115000`, `l41 = 12000`, `l42 = 103000`, Table B `l43 = 2916` (`2915.75 -> 2916`), `l68 = 1084` |
| Synthetic TY2026 Single Renter `< $100k` (`nj-single-w2-renter`) | Single (1988), NJ W-2 `$65,000`, NJ wh `$2,500`, rent `$24,000` (`18% = $4,320`) | `l29 = 65000`, `l39 = 64000`, `l41 = 4320`, `l42 = 59680`, 2026 Tax Table `l43 = 1805`, `l68 = 695` |
| Synthetic TY2026 CTC Boundary (`nj-child-tax-credit-boundary`) | MFJ with 1 child age 3 (`dob = 2023-06-01`), W-2 `$55,000` (`l42 <= $80,000`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["nj.child_tax_credit"]`) |

## Changes from prior year

- **Table A & Table B, Exemptions & Property Tax Deduction (`nj-dot.nj1040i.2026` pp. 1–4; `nj-dot.njit35.2026`):** Brackets (`1.4%–10.75%`), `$1,000`/`$1,500`/`$6,000` exemptions, `$15,000` (`$7,500` MFS) property tax deduction / `$50` (`$25`) credit, `$10,000`/`$20,000` filing thresholds, and `$150,000` pension exclusion limit confirmed unchanged for TY2026.

## Open questions

- **2026 `Form NJ-1040` / `NJ-1040I` Publication:** Resolved 2026-12-28: `nj-dot.nj1040i.2026` published printed `< $100,000` `$50`-bin Tax Table (pp. 54–62), Line 28a/28b Pension Exclusion chart & Worksheet D (pp. 20–21), and updated TY2026 NJ Child Tax Credit amounts (`$1,250/$1,000/$750/$500/$250`, p. 44). Paper PDF export remains gated pending AcroForm field-map verification.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter nj-2026`: verified 4/4 pinned sources (`nj-dot.nj1040.2026`, `nj-dot.nj1040i.2026`, `nj-dot.njit35.2026`, `nj-dot.njwt.2026`).
  - Audited cached sources directly: confirmed Table A & Table B `1.4%–10.75%` brackets (`nj1040esi` p. 3, including the printed `-$1,154.50` shortcut quirk vs. continuous cumulative `-$1,155.00`), exemptions (`$1,000` regular/65+/blind-disabled/college, `$1,500` dependent, `$6,000` veteran; `nj1040esi` p. 2), `$10,000`/`$20,000` filing thresholds (`p. 1`), `$15,000`/`$7,500` property tax deduction & `$50`/`$25` credit (`njit35`), `Info` diagnostic `< $100k`, `dob <= 1961-12-31` (65+ on Dec. 31 per `NJ-1040I` p. 8 rule), and `nj.pension_exclusion` `Unsupported` boundary (`<= $150,000`, age 62+ `dob <= 1964-12-31` per `nj1040esi` p. 2).
  - Cross-checked `crates/t4a-states-2025/src/nj.rs` & `params/nj.toml`: clarified `nj.nj1040` `primary_form()`, explicit `nj.summary.{agi,total_tax,refund_or_owed}` rows, and Z3-compatible `[tax_brackets]` incremental thresholds/rates (no `base` jump).
  - Recomputed all 3 numeric worked examples (`nj-single-w2-homeowner`, `nj-mfj-dependents-homeowner`, `nj-single-w2-renter`) in Python `Decimal` (`ROUND_HALF_UP`): exact match.

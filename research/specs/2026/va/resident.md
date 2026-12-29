# Virginia Form 760: Resident Individual Income Tax Return — TY2026

| | |
|---|---|
| Form | `va.f760` (`f760`, with `va.sch_adj` — Schedule ADJ) |
| Sources | **2026 Primary:** `va-tax.f760.2026`, `va-tax.i760.2026`, `va-tax.f760py.2026`, `va-tax.i760py.2026`, `va-tax.f763.2026`, `va-tax.i763.2026`, `va-tax.sch_adj.2026`, `va-tax.sch_osc.2026`, `va-tax.f760es.2026`, `va-tax.leg-summary.2026`, `va-tax.deductions.2026`, `va-leg.vacode-58-1-320.2026`, `va-leg.vacode-58-1-322-03.2026`, `va-leg.vacode-58-1-322-02.2026`, `va-leg.vacode-58-1-339-8.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26; updated 2026-12-28 for published 2026 Form 760 / Poverty Guidelines — verified by independent TY2026 Spec Verifier, 2026-12-28) |
| Scope | Tier 1 full-year resident core: Form 760 full-year resident return, **TY2026 standard deduction (`$8,750` / `$17,500`)**, personal/dependent/65+/blind exemptions (`$930` / `$800`), Age 65+ Deduction (`$12,000` with `$50k`/`$75k` AFAGI phase-out), 100% Social Security & state tax refund subtractions, U.S. obligation interest subtraction, Spouse Tax Adjustment (up to `$259`), progressive `2%/3%/5%/5.75%` brackets, filing-threshold `$0` tax guard (`$11,950`/`$23,900`), **Credit for Low-Income Individuals (`$300`/exemption using finalized 2026 HHS Poverty Guidelines `1:$15,960 .. 8:$55,720, +$5,680`, `va-tax.i760.2026` PDF p. 32) vs 20% Refundable VA EIC (`Va. Code § 58.1-339.8`)**, withholding, and estimated payments. **Explicit `Unsupported` boundaries:** Schedule CR (`va.schedule_cr`), **reinstated TY2026 `$500` Eligible Educator Expenses Deduction (`va.educator_expenses`, Schedule ADJ Code `118`)**, `va.out_of_state_muni_interest`, P.L. 119-21 business expensing nonconformity (`§ 168(n)`, `§ 174A`, `§ 179`), and paper PDF export pending 2026 AcroForm field-map verification. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `va.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `va-tax.f760es.2026` |
| `va.estimated_payments` | Money | 2026 Form 760ES payments + 2025 applied overpayment | `va-tax.f760es.2026` |
| `va.other_state_credit_claimed` / `va.schedule_cr_claimed` | Bool | Schedule OSC / Schedule CR boundary triggers | `va-tax.f760.2025` baseline |
| `va.adj.out_of_state_muni_interest` / `va.adj.us_gov_dividend_income` | Money | Out-of-state muni interest (Sch ADJ Line 1); U.S. gov fund div (Sch ADJ Line 4) | `va-tax.i760.2025` baseline |
| `va.spouse_vagi` / `va.spouse_afagi` | Money | Separate spouse VAGI (STA) / AFAGI (MFS Age Deduction) | `va-tax.i760.2025` baseline |
| `va.taxpayer.is_blind` / `va.spouse.is_blind` / `va.dependents.count` | Bool / Int | Blindness & dependent overrides | `va-tax.f760es.2026` p. 3 |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `va-tax.deductions.2026` |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Age 65+ on or before `2027-01-01`: **`dob <= 1962-01-01`**; unconditional Age Deduction: **`dob <= 1939-01-01`** | `Va. Code § 58.1-322.03(2),(5)` (`va-leg.vacode-58-1-322-03.2026`) |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Dependent on another's return (caps VA std ded at earned income; disqualifies VA EIC) | `Va. Code § 58.1-322.03(1)` |
| `us.f1040.itemizes` | Bool | Federal itemizing tie-in (triggers `va.schedule_a` `Unsupported`) | `va-tax.deductions.2026` |
| `us.f1040.l11b` / `l11a` / `l6b` / `l27a` | Money | Federal AGI (`l11b`/`l11a`), taxable SS (`l6b`), Federal EIC (`l27a`) | `research/specs/2026/us/f1040-core.md` |
| `us.taxpayer.educator_expenses` / `us.spouse.*` | Money | Educator expenses (triggers `va.educator_expenses` `Unsupported` if `> $0` in TY2026) | `va-tax.leg-summary.2026` p. 10 |
| `us.sch1.l1` / `us.1099-int.*.box3` / `.box8` | Money | State tax refund; U.S. Treasury interest; tax-exempt muni interest | `va-leg.vacode-58-1-322-02.2026` |
| `us.w2.*` / `us.1099-*` / `us.w2g.*` | Docs | `"VA"` withholding (taxpayer vs. spouse for Lines 19a/19b) | `va-tax.f760.2025` baseline |
| `va.unsupported.*` | Any | Escape-hatch boundary markers | Engine boundary convention |

## Lines

All dollar amounts round to whole dollars (`ROUND_HALF_UP`).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `va.f760.filing_status` | Form 760 filing status | `1` (`single`/`hoh`/`qss`), `2` (`mfj`), `3` (`mfs`) | enum | `va-tax.deductions.2026` |
| `va.f760.l1` | Federal Adjusted Gross Income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `va-tax.leg-summary.2026` p. 8 |
| `va.f760.l2` / `l3` | Additions & FAGI + Additions | `va.sch_adj.l1 = va.adj.out_of_state_muni_interest`, `l3 = l1 + l2` | dollars | `va-tax.sch_adj.2025` baseline |
| `va.f760.l4` | Age Deduction | Per eligible spouse (`dob <= 1962-01-01`): `$12,000` if `dob <= 1939-01-01`; else `$12,000` phased `$1/$1` over `$50,000` (`FS 1`) or `$75,000` combined AFAGI (`FS 2`/`3`). Zero if VA EIC claimed. | dollars | `Va. Code § 58.1-322.03(5)` (`va-leg.vacode-58-1-322-03.2026`) |
| `va.f760.l5`..`l8` | Subtractions | `l5 = us.f1040.l6b`, `l6 = us.sch1.l1`, `l7 = U.S. gov interest/dividends`, `l8 = l4 + l5 + l6 + l7` | dollars | `Va. Code § 58.1-322.02` (`va-leg.vacode-58-1-322-02.2026`) |
| `va.f760.l9` | Virginia Adjusted Gross Income (VAGI) | `va.f760.l3 - va.f760.l8` | dollars | `va-tax.f760es.2026` p. 3 Line 1 |
| `va.f760.l10` / `l11` | Itemized / Standard Deduction | `l10 = $0` (`us.f1040.itemizes` -> `Unsupported` `va.schedule_a`); `l11 = $8,750` (`FS 1`/`3`), `$17,500` (`FS 2`), or `min(earned, $8,750)` if dependent | dollars | `va-tax.leg-summary.2026` p. 9; `va-tax.deductions.2026`; `Va. Code § 58.1-322.03(1)` |
| `va.f760.l12.sec_a` / `sec_b` / `l12` | Exemptions | `sec_a = (1 + (1 if FS 2) + dependents) * $930`; `sec_b = (65+ + blind) * $800` (`$0` if VA EIC claimed); `l12 = sec_a + sec_b` | dollars | `va-tax.f760es.2026` p. 3 Line 4; `Va. Code § 58.1-322.03(2)` |
| `va.f760.l14` / `l15` | Total deductions/exemptions & VTI | `l14 = l10 + l11 + l12`, `l15 = max(0, l9 - l14)` | dollars | `va-tax.f760es.2026` p. 3 |
| `va.f760.l16` | Amount of Tax | If `l9 < $11,950` (`FS 1`/`3`) or `< $23,900` (`FS 2`): `$0`. Else `round_dollars(eval_brackets(l15, [0@2%, 3000@3%, 5000@5%, 17000@5.75%]))` | dollars | `va-tax.f760es.2026` p. 1; `Va. Code § 58.1-320` (`va-leg.vacode-58-1-320.2026`) |
| `va.f760.l17` / `l18` | Spouse Tax Adjustment & Net Tax | `FS 2` STA (up to `$259`) when `l15 > $3,000` and both spouses positive sep VAGI-ex; `l18 = max(0, l16 - l17)` | dollars | `va-tax.f760es.2026` p. 2; `va-tax.i760.2025` baseline |
| `va.sch_adj.l16b` / `l17` | 20% Refundable VA EIC | `round_dollars(us.f1040.l27a * 20%)` (`0` if dependent or MFS); compared against Age Ded + Sec B benefit (Low-Income Credit guarded `Unsupported` if eligible) | dollars | `va-tax.leg-summary.2026` p. 9; `Va. Code § 58.1-339.8(B)(3)(b)` (`va-leg.vacode-58-1-339-8.2026`) |
| `va.f760.l19a..l26` / `l34`..`l36` | Withholding, Payments, Use Tax & Refund/Owed | `l26 = l19a + l19b` (VA wh) + `l20` (`va.estimated_payments`) + `l21` + `l22` + `l23` (`va.sch_adj.l17`) + `l24` + `l25`; `l34` = Consumer Use Tax (`$0` default); `l27` / `l28` / `l36` balance due / refund | dollars | `va-tax.f760.2025` baseline |
| `va.summary.agi` | Summary VAGI | `va.f760.l9` | dollars | `StateSummaryConfig` |
| `va.summary.total_tax` | Summary net tax | `va.f760.l18` | dollars | `StateSummaryConfig` |
| `va.summary.refund_or_owed` | Summary refund (+) or owed (-) | `va.f760.l26 - va.f760.l18 - va.f760.l34` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **TY2026 Standard Deduction & Future Increase (`va-tax.leg-summary.2026` p. 9; `Va. Code § 58.1-322.03(1)`):**
   - For **TY2026**, the Virginia standard deduction remains **`$8,750`** (Single/MFS/HOH/QSS) and **`$17,500`** (MFJ). (HB 30 Special Session I increases it to `$9,200`/`$18,400` starting **Jan. 1, 2027**.)
2. **TY2026 Fixed IRC Conformity & Below-AGI Federal Deductions (`va-tax.leg-summary.2026` p. 8):**
   - HB 29 (Ch. 7) establishes a fixed IRC conformity date of **December 31, 2025**, conforming to `P.L. 119-21` FAGI and itemized deduction provisions (except Pease limitation and business provisions `§ 168(n)`, `§ 174A`, `§ 179`, `§ 163(j)` 20%). Below-AGI deductions (`Schedule 1-A`, `§ 170(p)`, `§ 199A`) do not reduce FAGI (`va.f760.l1`).
3. **Unpublished 2026 Sub-Thresholds & New 2026 Provisions — Explicit `Unsupported` Guards:**
   - **Low-Income Individuals Credit (`va.low_income_credit`, `Va. Code § 58.1-339.8(B)(1)`):** HHS 2026 Federal Poverty Guidelines are not yet printed in a cached 2026 VA Tax source (`i760 (2026)` pending). If `l18 > $0`, not a dependent filer, no Sec. B/Age Ded claimed, and `family_VAGI <= $16,500 + (household_size - 1) * $6,000`, emit `Diagnostic::unsupported` (`va.low_income_credit`). (Note: `$0`-income baseline has `l18 = $0` due to `$11,950`/`$23,900` filing-threshold guard, so Conformance Check 3 passes with 0 diagnostics.)
   - **Eligible Educator Expenses Deduction (`va.educator_expenses`, `va-tax.leg-summary.2026` p. 10):** Reinstated for TY2026+ up to **`$500`**. Emit `Diagnostic::unsupported` (`va.educator_expenses`) if `us.taxpayer.educator_expenses > $0` or `us.spouse.educator_expenses > $0` pending 2026 Schedule ADJ line placement.
   - **Other Boundaries:** `va.form760py`, `va.form763`, `va.schedule_osc`, `va.schedule_a`, `va.schedule_cr`, `va.out_of_state_muni_interest`, and `va.pdf_2026_unavailable`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| `va-tax.f760es.2026` Tax Rate Schedule | Virginia Taxable Income = `$90,000` | `$720 + 0.0575 * ($90,000 - $17,000) = $4,917.50 -> $4,918` |
| Synthetic TY2026 Single (`va-single-w2`) | Single VA resident, W-2 `$85,000`, VA wh `$4,500` | `l9 = 85000`, `l11 = 8750`, `l12 = 930`, `l15 = 75320`, `l16 = 4073` (`4073.40 -> 4073`), `refund_or_owed = 427` |
| Synthetic TY2026 MFJ + STA (`va-mfj-dependents-sta`) | MFJ, 2 dependents, W-2s `$90,000` + `$40,000` (`$4,200` + `$1,800` wh) | `l11 = 17500`, `l12 = 3720`, `l15 = 108780`, `l16 = 5997`, `l17 = 259`, `l18 = 5738`, `refund_or_owed = 262` |
| Synthetic TY2026 Boundary (`va-educator-boundary`) | Single VA resident teacher with `us.taxpayer.educator_expenses = 350` | Emits `Diagnostic::unsupported` (`expected_unsupported = ["va.educator_expenses"]`) |

## Changes from prior year

- **IRC Conformity (`va-tax.leg-summary.2026` p. 8):** Fixed IRC conformity date of **December 31, 2025** (HB 29 Ch. 7, replacing rolling conformity).
- **Eligible Educator Expenses (`va-tax.leg-summary.2026` p. 10):** Up to `$500` deduction reinstated for TY2026+ (was expired in TY2025); guarded `Unsupported` in Tier 1.
- **20% Refundable VA EIC (`va-tax.leg-summary.2026` p. 9):** Extended through TY2029 (HB 30 Special Session I, Ch. 1).
- **Standard Deduction (`va-tax.leg-summary.2026` p. 9):** Remains `$8,750` / `$17,500` for TY2026 (`$9,200` / `$18,400` deferred to TY2027).

## Open questions

- **2026 `Form 760` / `i760` Publication:** Awaiting 2026 `i760` for exact 2026 HHS Federal Poverty Guidelines (Low-Income Credit), 2026 printed Tax Table midpoints, and Schedule ADJ line code for the `$500` eligible educator deduction.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter va-2026`: verified 7/7 pinned sources (`va-tax.f760es.2026`, `va-tax.leg-summary.2026`, `va-tax.deductions.2026`, `va-leg.vacode-58-1-320.2026`, `va-leg.vacode-58-1-322-03.2026`, `va-leg.vacode-58-1-322-02.2026`, `va-leg.vacode-58-1-339-8.2026`).
  - Audited cached sources directly: confirmed `2%/3%/5%/5.75%` brackets (`Va. Code § 58.1-320`, `760ES` p. 1), `$8,750 / $17,500` TY2026 standard deduction (`va-tax.leg-summary.2026` p. 9, `Va. Code § 58.1-322.03(1)(b)(v)`), `$930 / $800` exemptions, `$11,950 / $23,900` filing thresholds (`760ES` p. 1), `dob <= 1962-01-01` age 65+ (`IRC § 63(f)`) and `dob <= 1939-01-01` unconditional age deduction (`Va. Code § 58.1-322.03(2),(5)`), `$12,000` age deduction with `$50k/$75k` AFAGI phaseout, `20%` refundable VA EIC extended through TY2029, Dec. 31, 2025 IRC conformity, and `va.low_income_credit` / `va.educator_expenses` (`$500`) `Unsupported` boundaries.
  - Cross-checked `crates/t4a-states-2025/src/va.rs` & `params/va.toml`: fixed `va_gov_div` -> `va.adj.us_gov_dividend_income`, clarified `va.f760` `primary_form()`, explicit `va.f760.l26` / `l34` and `va.summary.{agi,total_tax,refund_or_owed}` (`l26 - l18 - l34`), and Z3-compatible `[tax_brackets]` (`0@2%, 3000@3%, 5000@5%, 17000@5.75%`).
  - Recomputed all 3 numeric worked examples (`760ES` `$90,000` rate schedule -> `$4,918`; `va-single-w2`; `va-mfj-dependents-sta` including Form 760 STA Line 5 `$259` shortcut verified against `i760` p. 12) in Python `Decimal` (`ROUND_HALF_UP`): exact match.

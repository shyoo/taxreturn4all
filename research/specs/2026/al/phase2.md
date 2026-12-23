# Alabama Tier 2: Form 40 Part-Year, Form 40NR (Nonresident) & Schedule CR / Schedule OC Part A (Credit for Taxes Paid to Other States) — TY2026

| | |
|---|---|
| Form | `al.f40` Part-Year (`Form 40` Residents and Part-Year Residents), `al.f40nr` (`Form 40NR` Individual Nonresident Income Tax Return), `al.schcr` (`Schedule CR` & `Schedule OC` Part A Credit for Taxes Paid to Other States) |
| Sources | **2026 Primary:** `aldor.f40es.2026`, `aldor.filing_info.2026`, `aldor.obbba.2026`, `aldor.obbba_exec.2026`<br>**Baseline Structural Reference (pending 2026 Form 40/40NR release):** `aldor.f40.2025`, `aldor.f40_fillable.2025`, `aldor.f40bk.2025`, `aldor.f40taxtable.2025`, `aldor.fedinctaxded.2025`, `aldor.stdded40.2025`, `aldor.schcr.2025`, `aldor.f40nr.2025`, `aldor.f40nrbk.2025` |
| Author | Antigravity, 2026-11-30 |
| Verifier | verified (independent review, 2026-11-30) |
| Scope | Tier 2 expansion of [`research/specs/2026/al/resident.md`](resident.md): **Form 40 Part-Year Resident** (resident-period income only, full standard deduction and personal/dependent exemptions, prorated federal income tax deduction `AL AGI / Federal AGI`), **Form 40NR Nonresident** (Alabama-source income, Column B everywhere AGI vs Column C Alabama ATI ratio on `Line 10` prorating standard deduction, federal income tax deduction, personal exemption, and dependent exemption), and **Schedule CR + Schedule OC Part A** (`Credit for Taxes Paid to Other States`, available to Full-Year Residents and Part-Year Residents for the same residency period; disallowed for Nonresidents on Form 40NR and no-tax/local/foreign jurisdictions). Preserves Tier 1 gates (`al.itemizes_deductions`, `al.overtime_deduction_2026`, `al.portable_benefit_deduction_2026`, `al.local_tax_applicable`, `al.mfs_joint_federal_return`, `al.nonresident_part_year_dual`, `al.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `al.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `aldor.f40bk.2025` p. 5; `aldor.f40nrbk.2025` pp. 4–5 |
| `al.f40nr.al_wages` | Money | Override for Alabama-sourced W-2 wages (`Form 40NR` Line 5 Col C / `Form 40` PY Line 5). Defaults to `sum_state_w2_wages("AL")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("AL")` (or `us.f1040.l1z` if no W-2 state codes are present). | `aldor.f40bk.2025` p. 8; `aldor.f40nrbk.2025` p. 7 |
| `al.f40nr.al_other_income` | Money | Override for Alabama-sourced taxable interest, dividends, pensions (while PY resident), Schedule C, Schedule D, Schedule E, Schedule F, and other income (`Form 40NR` Part I Line 9 Col C / `Form 40` PY Lines 6–7; defaults `$0` for NR; for PY includes all non-wage AL gross income during residency) | `aldor.f40nrbk.2025` pp. 11–12 |
| `al.f40nr.al_adjustments` | Money | Override for Alabama-sourced Part II adjustments to income (`Form 40NR` Part II Line 8 Col C / `Form 40` PY Line 9; defaults `$0` for NR, `prorate(all_adjustments, al_wages / total_wages)` or full adjustments if residency income equals federal; note on `Form 40NR`, Alimony Paid `us.sch1.l19a` belongs in Part III Line 1 prorated by `Line 10` rather than Part II) | `aldor.f40nrbk.2025` p. 13; `aldor.f40nr.2025` p. 2 Part II–III |
| `al.other_state_credit_claimed` | Bool | Claiming Schedule CR / Schedule OC Part A Credit for Taxes Paid to Other States | `aldor.schcr.2025` p. 1; `aldor.f40bk.2025` p. 10, p. 22 |
| `al.ostc.other_state` | Text | Other U.S. state or U.S. territory USPS code (foreign countries/cities do not use Schedule CR; AL has no wage reciprocity agreements) | `aldor.f40bk.2025` p. 10 |
| `al.ostc.qualifying_income` | Money | Portion of Alabama AGI attributable to the other state and taxed by both (`Schedule CR` Col C, capped at Col B other-state taxable income / AL AGI) | `aldor.schcr.2025` p. 1; `aldor.f40bk.2025` p. 22 |
| `al.ostc.tax_paid` | Money | Income tax due the other state as shown on that state's return or Form W-2G (`Schedule CR` Col D) | `aldor.schcr.2025` p. 1; `aldor.f40bk.2025` p. 10 |
| `al.ostc.is_local_or_foreign` | Bool | True if tax paid to a foreign country or local/city tax (`Error` & `$0` because Schedule CR covers U.S. states/territories only; foreign taxes use unmodeled `Schedule OC Section B, Part I`) | `aldor.f40bk.2025` p. 10 |
| `al.nr.part_year_same_period_ostc` | Bool | For Part-Year Residents claiming `Schedule CR`: confirms the other-state return covers the same Alabama residency period (`aldor.f40bk.2025` p. 10; defaults `true` if `al.residency == "part_year_resident"` and `al.other_state_credit_claimed`, emits `Unsupported` if explicitly `false`) | `aldor.f40bk.2025` p. 10 |

## Lines

### 1. Part-Year Resident (`Form 40`) and Nonresident (`Form 40NR`) Apportionment

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `al.f40nr.l9b` | Everywhere Adjusted Total Income | Full-year Alabama-basis gross income minus Part II adjustments (`al.f40.l8 - al.f40.l9` computed on all sources) | dollars | `aldor.f40nr.2025` p. 1 Line 9 Col B |
| `al.f40nr.l9c` | Alabama Adjusted Total Income | For NR: `(al.f40nr.al_wages + al.f40nr.al_other_income) - al.f40nr.al_adjustments`. For PY: Alabama-period income minus Alabama-period adjustments. For FY: `al.f40.l10`. | dollars | `aldor.f40nr.2025` p. 1 Line 9 Col C |
| `al.f40nr.l10` | Alabama percentage of Adjusted Total Income | For NR: `round_4(max(0, l9c) / l9b)` clamped `[0, 1.0000]` (if `l9c > 0 && l9b <= 0`, `1.0000`; if `l9c <= 0`, `0.0000`). For PY (`Form 40 Line 12` ratio): `round_4(max(0, al_agi) / fed_agi)` clamped `[0, 1.0000]`. For FY: `1.0000`. | 4 dec (`0.0000`–`1.0000`) | `aldor.f40nr.2025` Line 10; `aldor.f40nrbk.2025` p. 8; `aldor.f40bk.2025` pp. 5, 8 |
| `al.f40.l10` | Alabama Adjusted Gross Income | FY: everywhere `l8 - l9`. PY: Alabama-period `l9c` (`Form 40` reports only residency-period income). NR: `al.f40nr.l12c` (`al.f40nr.l9c - prorated_other_adj`, floored at `$0` for downstream deductions/taxable income). | dollars | `aldor.f40bk.2025` p. 5; `aldor.f40nr.2025` Line 12 Col C |
| `al.f40.l11` | Optional Standard Deduction | Sliding-scale lookup using **All-Sources AGI** (`Form 40NR Line 12 Col B`, equal to `l9b` when Part III Other Adjustments are `$0`; `al.f40.l10` on Form 40 FY/PY), then **for Nonresidents only**: `round_dollars(base_std_ded * al.f40nr.l10)`. Part-Year Residents receive the **full** lookup amount (`aldor.f40bk.2025` p. 5). `$0` if itemizing. | dollars | `aldor.f40bk.2025` pp. 5, 9; `aldor.f40nrbk.2025` p. 9 |
| `al.f40.l12` | Federal income tax deduction | `round_dollars(al.f40.ws.fed_tax_ded.l6 * fed_ded_ratio)`, where `fed_ded_ratio` = `1.0000` (FY), `round_4(max(0, al.f40.l10) / max(0, fed_agi))` clamped `[0, 1]` using `us.f1040.l11b` fallback `l11a` (PY per `aldor.f40bk.2025` pp. 5, 8), or `al.f40nr.l10` (NR per `aldor.f40nr.2025` Part IV Line 6–7). | dollars | `aldor.f40bk.2025` pp. 5, 8, 31; `aldor.f40nr.2025` p. 1 Line 14 & p. 2 Part IV |
| `al.f40.l13` | Personal exemption | FY/PY: full `$1,500` (Single/MFS) or `$3,000` (MFJ/HoF). NR: `round_dollars(full_personal_exemption * al.f40nr.l10)`. | dollars | `aldor.f40bk.2025` p. 5; `aldor.f40nr.2025` p. 1 Line 15 |
| `al.f40.l14` | Dependent exemption | Per-dependent amount (`$1,000` / `$500` / `$300`) looked up using everywhere AGI (`Form 40NR Line 12 Col B` for NR, `l10` for FY/PY) `* count`, then **for Nonresidents only**: `round_dollars(full_dep_exemption * al.f40nr.l10)`. Part-Year Residents receive the full amount. | dollars | `aldor.f40bk.2025` pp. 5, 10; `aldor.f40nrbk.2025` p. 9 & `aldor.f40nr.2025` p. 2 Part V |
| `al.f40.l16` | Alabama Taxable Income | `max(0, al.f40.l10 - (l11 + l12 + l13 + l14))` | dollars | `aldor.f40.2025` Line 16; `aldor.f40nr.2025` Line 18 |
| `al.f40.l17` | Income tax due before credits | `compute_al_tax(al.f40.l16, status, params)` (`$100`-band midpoint `< $100k`; `$4,958/$4,918 + 5%` above `$100k`) | dollars | `aldor.f40es.2026`; `aldor.f40.2025` Line 17; `aldor.f40nr.2025` Line 19 |

### 2. Credit for Taxes Paid to Other States (`Schedule CR` + `Schedule OC Part A`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `al.schcr.l26` | AL AGI attributable to other state | For eligible FY/PY (`al.other_state_credit_claimed && eligible_other_state && !nr`): `min(max(0, al.ostc.qualifying_income), max(0, al.f40.l10))`, else `$0`. | dollars | `aldor.schcr.2025` Col C & Line 26 |
| `al.schcr.col_d` | Tax due other state (return) | Eligible `max(0, al.ostc.tax_paid)`, else `$0`. | dollars | `aldor.schcr.2025` Col D |
| `al.schcr.col_e` | Tax on other-state income using AL rates | `compute_al_tax(al.schcr.l26, status, params)` (`$0` if `l26 == 0`). | dollars | `aldor.schcr.2025` Col E; `aldor.f40bk.2025` p. 22 |
| `al.schcr.l27` | Per-state Schedule CR credit | `min(al.schcr.col_d, al.schcr.col_e)` | dollars | `aldor.schcr.2025` Col F & Line 27 |
| `al.schoc.part_a.a3` | Other state % of AL AGI | `clamp_unit(round_4(al.schcr.l26 / max(0, al.f40.l10)))` (`0.0000` if `l10 <= 0` or ineligible) | 4 dec | `aldor.f40_fillable.2025` Sch OC Part A Line A3 |
| `al.schoc.part_a.a4` | Proportional AL tax cap | `round_dollars(al.f40.l17 * al.schoc.part_a.a3)` | dollars | `aldor.f40_fillable.2025` Sch OC Part A Line A4 |
| `al.schoc.part_a.a6` | Allowable Credit for Taxes Paid to Other States | `min(al.schcr.l27, al.schoc.part_a.a4, al.f40.l17)` | dollars | `aldor.f40_fillable.2025` Sch OC Part A Lines A5–A6; `aldor.f40bk.2025` p. 10 |
| `al.f40.l18` | Net tax due Alabama | `max(0, al.f40.l17 - al.schoc.part_a.a6)` (flows to `al.f40.l21` -> `al.summary.total_tax`) | dollars | `aldor.f40.2025` Line 18 |

## Conditions and edge cases

1. **Part-Year Residents vs. Nonresidents (`aldor.f40bk.2025` p. 5; `aldor.f40nrbk.2025` pp. 8–9):**
   - **Part-Year Resident (`Form 40`):** Reports only income earned while an Alabama resident; receives **full (unprorated)** Standard Deduction, Personal Exemption, and Dependent Exemption; **prorates** the Federal Income Tax Deduction by `round_4(AL AGI / Federal AGI)` clamped to `[0, 1]`. Note: a taxpayer who was a part-year resident AND also had Alabama-source income while a nonresident in the same year must file both `Form 40` and `Form 40NR` (`aldor.f40bk.2025` p. 5); keep `al.nonresident_part_year_dual` gated `Unsupported` if explicitly signaled.
   - **Nonresident (`Form 40NR`):** Computes `Line 10 = round_4(AL Adjusted Total Income Col C / Everywhere Adjusted Total Income Col B)` clamped `[0, 1]` and multiplies **all four** of Standard Deduction (looked up on `Col B, Line 12` everywhere AGI), Federal Income Tax Deduction, Personal Exemption, and Dependent Exemption (tier looked up on `Col B, Line 12` everywhere AGI) by `Line 10`.
   - When `al.residency == "nonresident"` and `AL Adjusted Total Income <= 0`, `Line 10 = 0`, `al.f40.l16 = 0`, and `al.summary.total_tax = 0`.
2. **Schedule CR + Schedule OC Part A Rules (`aldor.f40bk.2025` pp. 10, 22; `aldor.f40nrbk.2025` p. 2):**
   - Only **Full-Year Residents** and **Part-Year Residents** (covering the same residency period) may claim `Schedule CR`. Nonresidents claiming `al.other_state_credit_claimed = true` receive an `Error` diagnostic and `$0` credit (`Form 40NR` has no Schedule CR).
   - No wage reciprocity agreements (`is_wage_reciprocal("al", _) == false`).
   - Claiming for a no-income-tax state or setting `al.ostc.is_local_or_foreign = true` emits an `Error` diagnostic and computes `$0`.
   - `Schedule OC Part A` caps `Schedule CR` at `min(Col F, round_dollars(current_tax * (other_state_al_agi / total_al_agi)), current_tax)`.
3. **Preserved Tier 1 Scope Gates:** `al.itemizes_deductions`, `al.overtime_deduction_2026` (Act 2026-604), `al.portable_benefit_deduction_2026` (Act 2025-119), `al.local_tax_applicable`, `al.mfs_joint_federal_return`, and `al.unsupported.*` remain active.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 Federal Single `$16,100` standard deduction -> `$13,170` federal tax on `$100,000` W-2):

| Scenario | Inputs | Expected |
|---|---|---|
| **AL Nonresident (zero AL source)** | Single, `al.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `al.f40nr.l9b = 100000`, `al.f40nr.l9c = 0`, `al.f40nr.l10 = 0.0000`, `al.f40.l16 = 0`, `al.f40.l17 = 0`, `al.summary.total_tax = 0` |
| **AL Nonresident (mixed AL `$40k` + TX `$60k`)** | Single, `al.residency = "nonresident"`, AL W-2 `$40,000` (`box15="AL"`, `$1,700` WH) + TX W-2 `$60,000` | `al.f40nr.l9b = 100000`, `al.f40nr.l9c = 40000`, `al.f40nr.l10 = 0.4000`, `al.f40.l11 = 1000`, `al.f40.l12 = 5268`, `al.f40.l13 = 600`, `al.f40.l16 = 33132`, `al.f40.l17 = 1618`, `al.summary.total_tax = 1618`, `al.summary.refund_or_owed = 82` |
| **AL Part-Year Resident (`$40k` AL period, `$100k` total)** | Single, `al.residency = "part_year_resident"`, AL W-2 `$40,000` + prior-state W-2 `$60,000` | `al.f40.l10 = 40000`, `al.f40.l11 = 2500` (full), `al.f40.l12 = 5268` (`0.4000 * 13170`), `al.f40.l13 = 1500` (full), `al.f40.l16 = 30732`, `al.f40.l17 = 1498`, `al.summary.total_tax = 1498` |
| **AL Full-Year Resident Schedule CR (`NY` `$40k`, `$3k` paid)** | Single, `al.residency = "full_year_resident"`, AL W-2 `$60,000` + NY W-2 `$40,000`, `al.other_state_credit_claimed = true`, `al.ostc.other_state = "NY"`, `al.ostc.qualifying_income = 40000`, `al.ostc.tax_paid = 3000` | `al.f40.l10 = 100000`, `al.f40.l12 = 13170`, `al.f40.l16 = 82830`, `al.f40.l17 = 4103`, `al.schcr.col_e = 1963`, `al.schoc.part_a.a3 = 0.4000`, `al.schoc.part_a.a4 = 1641`, `al.schoc.part_a.a6 = 1641`, `al.f40.l18 = 2462`, `al.summary.total_tax = 2462` |

## Verification log

- **2026-11-30 (Independent two-person review):**
  - Cross-checked cached PDFs directly via `pymupdf`: `aldor.f40nr.2025.pdf` (pp. 1–2, Lines 5–20 & Parts I–V), `aldor.f40nrbk.2025.pdf` (pp. 4–5, 8–10, 13–14: Line 10 clamping/proration, Col. B Line 12 standard/dependent lookup, Part II/III adjustments, Part IV federal deduction), `aldor.f40bk.2025.pdf` (pp. 5, 8–10, 22, 31: part-year unprorated std ded/exemptions, prorated fed tax deduction, Schedule CR eligibility & example), `aldor.schcr.2025.pdf` (p. 1), and `aldor.f40_fillable.2025.pdf` (pp. 9–10 + embedded JS `PERC`/`UNPERC`/`SCHOCLINEA3PA` confirming 4-decimal `0.4000` / `40.00%` rounding and `ROUND_HALF_UP`).
  - Reconciled Tier 1 gate/node IDs against `crates/t4a-states-2026/src/al.rs` (`al.overtime_deduction_2026`, `al.portable_benefit_deduction_2026`, `al.mfs_joint_federal_return`) and fixed `al.f40nr.al_adjustments` ratio typo plus `Form 40NR Line 12 Col B` / Part III Alimony Paid notes.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): Federal Single tax `$13,170`; NR zero AL `total_tax = $0`; NR mixed `$40k/$100k` (`l10 = 0.4000`, `l11 = $1,000`, `l12 = $5,268`, `l13 = $600`, `l16 = $33,132`, `l17 = $1,618`, `refund_or_owed = $82`); PY `$40k/$100k` (`l11 = $2,500`, `l12 = $5,268`, `l13 = $1,500`, `l16 = $30,732`, `l17 = $1,498`); FY Sch CR (`l16 = $82,830`, `l17 = $4,103`, `col_e = $1,963`, `a3 = 0.4000`, `a4 = $1,641`, `a6 = $1,641`, `l18 = $2,462`). Exact match.

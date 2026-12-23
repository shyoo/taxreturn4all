# Louisiana Tier 2: Form IT-540B (Nonresident & Part-Year Resident) & Form R-10606 / Schedule C (Credit for Taxes Paid to Other States) — TY2026

| | |
|---|---|
| Form | `la.it540b` (`Form IT-540B` Nonresident and Part-Year Resident Return & `NPR Worksheet`), `la.r10606` (`Form R-10606` / `Schedule C` Line 1A–1B Credit for Taxes Paid to Other States) |
| Sources | **2026 Primary:** `la-ldor.rib26-019.2026` (`$12,838 / $25,676` std ded, `$12,324` age 65+ ret exempt), `la-ldor.r10606.2026` (`R-10606 (1/26)`), `la-leg.rs47-32.2026` (`3%` flat rate)<br>**Baseline Structural Reference:** `la-ldor.it540.2025`, `la-ldor.it540i.2025`, `la-ldor.it540b.2025`, `la-ldor.it540bi.2025`, `la-leg.act11-2024-3es.2024` |
| Author | Antigravity, 2026-11-30 |
| Verifier | verified (independent review, 2026-11-30) |
| Scope | Tier 2 expansion of [`research/specs/2026/la/resident.md`](resident.md): **Form IT-540B** (`Part-Year Resident` & `Nonresident` computation with `Line 9` ratio `LA AGI / Fed AGI` **truncated toward zero** to 4 decimal places / 2-decimal percentage `"DO NOT ROUND UP"` capped at `100%`, full TY2026 RIB 26-019 standard deduction `$12,838 / $25,676`, prorated excess federal medical itemized deductions on `Line 11E`, and 3% flat tax), plus **Schedule C Line 1 + Form R-10606** (Resident-only credit for taxes paid to other states, rounding Column 3 and Column 6 ratios to 4 decimal places / 2-decimal percentages, rounding Column 4 deductions and Column 7 tax limitation to nearest whole dollar, and checking reverse-credit state exclusions under `La. R.S. 47:33`). Preserves Tier 1 `la.scope` gates (`la.sche.other_state_muni_interest`, `la.child_care_claimed`, `la.use_tax`, `la.ev_road_usage_fee`, `la.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `la.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `la-ldor.it540.2025`; `la-ldor.it540b.2025` p. 1 |
| `la.npr.la_wages` | Money | Override for Louisiana-sourced wages (`IT-540B NPR Worksheet Line 1`). Defaults to `sum_state_w2_wages("LA")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("LA")` (or `us.f1040.l1z` if no W-2 state codes present). | `la-ldor.it540bi.2025` p. 6; `la-ldor.it540b.2025` NPR Line 1 |
| `la.npr.la_other_income` | Money | Override for LA-sourced non-wage income net of LA-sourced adjustments and Schedule E-NR modifications (`NPR Worksheet Lines 2–20` Louisiana column; defaults `$0` for NR; for PY reflects LA-resident-period + NR LA-source net income/modifications). | `la-ldor.it540bi.2025` pp. 6–11 |
| `la.other_state_credit_claimed` | Bool | Claiming Schedule C Line 1 (`Form R-10606`) Credit for Taxes Paid to Other States | `la-ldor.it540.2025` Sch C; `la-ldor.r10606.2026` p. 2 |
| `la.ostc.other_state` | Text | Other U.S. state USPS code (LA has no wage reciprocity agreements; credit disallowed under `La. R.S. 47:33` if the other state grants a nonresident reverse credit against taxes payable to LA) | `la-ldor.r10606.2026` p. 2; `la-ldor.it540i.2025` p. 5 |
| `la.ostc.qualifying_income` | Money | Income earned in the other state and taxed by both states (`R-10606 Col 2`, limited to `la.it540.l7` LA AGI) | `la-ldor.r10606.2026` p. 2 Col 2 |
| `la.ostc.tax_paid` | Money | Net tax liability paid to the other state (`R-10606 Col 8`) | `la-ldor.r10606.2026` p. 2 Col 8 |
| `la.ostc.is_local_or_foreign` | Bool | True if tax paid to a city or foreign country (`Error` & `$0` because `R-10606` covers U.S. states only) | `la-ldor.it540i.2025` p. 5 |

## Lines

### 1. Form IT-540B Nonresident / Part-Year Computation

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `la.it540b.l7` | Federal Adjusted Gross Income (`IT-540B Line 7`) | `max(0, round_dollars(us_fagi))` (`NPR Worksheet` Federal Col Line 12) | dollars | `la-ldor.it540b.2025` Line 7; `la-ldor.it540bi.2025` p. 4 |
| `la.it540b.l8` | Louisiana Adjusted Gross Income (`IT-540B Line 8`) | For PY/NR: `max(0, round_dollars(la.npr.la_wages + la.npr.la_other_income))` (`0` for FY). (`NPR Worksheet Line 21`). | dollars | `la-ldor.it540b.2025` Line 8; `la-ldor.it540bi.2025` p. 4 |
| `la.it540b.l9` | Ratio of LA AGI to Federal AGI (`IT-540B Line 9`) | For PY/NR: `0.0000` if `l8 == 0`; `1.0000` if `l8 >= l7` (including `l7 == 0 < l8`, per `La. R.S. 47:293(10)`); else `truncate_4(l8 / l7)` (**truncate toward zero** — *"Carry out to two decimal places in the percentage. DO NOT ROUND UP"*). `1.0000` for FY. | 4 dec truncated (`0.0000`–`1.0000`) | `la-ldor.it540b.2025` Line 9; `la-ldor.it540bi.2025` p. 4 |
| `la.it540.l7` | Louisiana Adjusted Gross Income | FY: everywhere `us_fagi + additions - subtractions`. PY/NR: `la.it540b.l8`. | dollars | `la-ldor.it540.2025` Line 7; `la-ldor.it540b.2025` Line 8 |
| `la.it540.l8` | Louisiana Standard Deduction (`RIB 26-019`) | Full TY2026 standard deduction: `$12,838` (Single/MFS) or `$25,676` (MFJ/HoH/QSS) (**not prorated** on `IT-540B Line 10` — applied directly in full against Louisiana AGI!) | dollars | `la-ldor.rib26-019.2026`; `la-ldor.it540b.2025` p. 2 Lines 10, 12 |
| `la.it540.l9d` | Excess Federal Itemized Deductions (prorated on `IT-540B Line 11E`) | FY: `max(0, med_ded - fed_std_ded)` if itemizing. PY/NR: `round_dollars(max(0, med_ded - fed_std_ded) * la.it540b.l9)` (`IT-540B Lines 11D–11E`). | dollars | `la-ldor.it540b.2025` Lines 11A–11E |
| `la.it540.l10` | Louisiana Taxable Income | `max(0, la.it540.l7 - la.it540.l8 - la.it540.l9d)` | dollars | `la-ldor.it540.2025` Line 10; `la-ldor.it540b.2025` Line 12 |
| `la.it540.l11` | Louisiana Income Tax (`3%`) | `round_dollars(la.it540.l10 * 3%)` | dollars | `la-leg.rs47-32.2026`; `la-ldor.it540b.2025` Line 13 |

### 2. Credit for Taxes Paid to Other States (`Form R-10606 (1/26)` & `Schedule C Line 1`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `la.r10606.col2` | Income earned in other state (`Col 2`) | Eligible FY resident `min(max(0, la.ostc.qualifying_income), max(0, income_base))`, else `$0`, where `income_base` is `la.sche.l1` (`Schedule E Line 1`) if Schedule E is completed (`la.it540.l7.sch_e`), else `la.it540.l7` (`Form IT-540 Line 7`) | dollars | `la-ldor.r10606.2026` p. 2 Col 2 |
| `la.r10606.col3` | Ratio of income earned (`Col 3`) | `clamp_unit(round_4(la.r10606.col2 / max(0, income_base)))` using the same `income_base` (`la.sche.l1` if Schedule E completed, else `la.it540.l7`) (*"Round the percentage to two places after the decimal, for example: 48.32 percent"*) | 4 dec (`0.0000`–`1.0000`) | `la-ldor.r10606.2026` p. 2 Col 3 |
| `la.r10606.col4` | Deductions attributable to other state (`Col 4`) | `round_dollars((la.it540.l8 + la.it540.l9d) * la.r10606.col3)` | dollars | `la-ldor.r10606.2026` p. 2 Col 4 |
| `la.r10606.col5` | Taxable income attributable to other state (`Col 5`) | `max(0, la.r10606.col2 - la.r10606.col4)` | dollars | `la-ldor.r10606.2026` p. 2 Col 5 |
| `la.r10606.col6` | Ratio of taxable income (`Col 6`) | `clamp_unit(round_4(la.r10606.col5 / max(0, la.it540.l10)))` (`0.0000` if `l10 <= 0`) | 4 dec (`0.0000`–`1.0000`) | `la-ldor.r10606.2026` p. 2 Col 6 |
| `la.r10606.col7` | LA tax on income earned in other state (`Col 7`) | `round_dollars(la.it540.l11 * la.r10606.col6)` | dollars | `la-ldor.r10606.2026` p. 2 Col 7 |
| `la.r10606.col9` | Allowable Credit (`Col 9` -> `Sch C Line 1B`) | `min(la.r10606.col7, max(0, la.ostc.tax_paid))` (`$0` if NR, PY, or ineligible) | dollars | `la-ldor.r10606.2026` p. 2 Col 8–9 |
| `la.it540.l12` | Nonrefundable Priority 1 Credits (`Schedule C Line 6`) | `la.r10606.col9` (reduces `la.it540.l13 = max(0, l11 - l12)` -> `l19` -> `l22` -> `l24` -> `la.summary.total_tax`) | dollars | `la-ldor.it540.2025` Lines 12–13, 19, 22, 24 |

## Conditions and edge cases

1. **`IT-540B` Line 9 Truncation vs `R-10606` Standard Rounding:**
   - `IT-540B Line 9` explicitly instructs: *"Divide Line 8 by Line 7. Carry out to two decimal places in the percentage. **DO NOT ROUND UP.**"* Implemented using `compute_apportionment_ratio_truncated(..., decimal_places = 4, cap_at_one = true)`. Note that `IT-540B` subtracts the full TY2026 Louisiana standard deduction (`Line 10`: `$12,838 / $25,676`) from Louisiana AGI (`Line 8`), and only prorates Excess Federal Itemized Deductions (`Line 11E`) by `Line 9`!
   - By contrast, `Form R-10606 (1/26)` Columns 3 and 6 instruct: *"Round the percentage to two places after the decimal, for example: 48.32 percent"* (`ROUND_HALF_UP` to 4 decimal places, capped at `1.0000`), and Columns 4 and 7 round to nearest whole dollar.
2. **Resident-Only OSTC & Reverse-Credit Bar (`la-ldor.it540b.2025` Sch C-NR; `la-ldor.r10606.2026` p. 2; `la-ldor.it540i.2025` p. 5):**
   - `Form IT-540B` `Schedule C-NR` omits `Line 1 (Credit for Tax Liabilities Paid to Other States)`, and `R-10606i` specifies *"Pursuant to La. R.S. 47:33, if you are a resident of Louisiana..."*. Therefore:
     - Claiming `la.other_state_credit_claimed = true` as a **Nonresident** emits an `Error` diagnostic and computes `$0`.
     - Claiming `la.other_state_credit_claimed = true` as a **Part-Year Resident** (claiming resident-period double-taxed credit on a separate Form IT-540 vs IT-540B split) emits `Unsupported` (`la.ostc.part_year_requires_resident_schedule_c`).
     - Claiming for a city/foreign country (`la.ostc.is_local_or_foreign = true`) or a no-income-tax state emits `Error` and `$0`.
   - Louisiana EIC (`IT-540 Line 16`) also applies on `Form IT-540` only (`Form IT-540B` omits EIC completely; `IT-540B Lines 16–18` are Refundable Child Care Credit, Refundable School Readiness Credit, and Schedule F-NR Refundable Priority 2 Credits): set `la.it540.l16 = 0` for Nonresidents and Part-Year Residents (`la-ldor.it540b.2025` p. 2).
3. **Preserved Tier 1 Scope Gates:** `la.sche.other_state_muni_interest`, `la.child_care_claimed` (child care / school readiness credits), `la.use_tax` (Line 23A / 24A), `la.ev_road_usage_fee` (Line 23B / 24B), and `la.unsupported.*` remain active in `la.scope` (while `la.credit_forward_2025` remains a supported Line 28 / Line 29 payment input).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP` / `ROUND_DOWN` for `IT-540B L9`, TY2026 `3%` rate and `RIB 26-019` `$12,838` Single standard deduction):

| Scenario | Inputs | Expected |
|---|---|---|
| **LA Nonresident (zero LA source)** | Single, `la.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `la.it540b.l8 = 0`, `la.it540b.l9 = 0.0000`, `la.it540.l10 = 0`, `la.it540.l11 = 0`, `la.summary.total_tax = 0` |
| **LA Nonresident (mixed LA `$40k` + TX `$60k`)** | Single, `la.residency = "nonresident"`, LA W-2 `$40,000` (`box15="LA"`, `$900` WH) + TX W-2 `$60,000` | `la.it540b.l7 = 100000`, `la.it540b.l8 = 40000`, `la.it540b.l9 = 0.4000`, `la.it540.l8 = 12838`, `la.it540.l10 = 27162`, `la.it540.l11 = 815`, `la.summary.total_tax = 815`, `la.summary.refund_or_owed = 85` |
| **LA Part-Year Truncated Ratio (`$20k` LA / `$30k` Fed = `0.6666`)** | Single, `la.residency = "part_year_resident"`, LA W-2 `$20,000` + prior-state W-2 `$10,000` (`FAGI = $30,000`) | `la.it540b.l7 = 30000`, `la.it540b.l8 = 20000`, `la.it540b.l9 = 0.6666` (truncated, not `0.6667`), `la.it540.l10 = 7162`, `la.it540.l11 = 215`, `la.summary.total_tax = 215` |
| **LA Full-Year Resident R-10606 (`NY` `$40k`, `$3k` paid)** | Single, `la.residency = "full_year_resident"`, LA W-2 `$60,000` + NY W-2 `$40,000`, `la.other_state_credit_claimed = true`, `la.ostc.other_state = "NY"`, `la.ostc.qualifying_income = 40000`, `la.ostc.tax_paid = 3000` | `la.it540.l7 = 100000`, `la.it540.l10 = 87162`, `la.it540.l11 = 2615`, `la.r10606.col3 = 0.4000`, `la.r10606.col4 = 5135`, `la.r10606.col5 = 34865`, `la.r10606.col6 = 0.4000`, `la.r10606.col7 = 1046`, `la.it540.l12 = 1046`, `la.summary.total_tax = 1569` |

## Verification log

- **2026-11-30 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/la-ldor.rib26-019.2026.pdf` (p. 1: `$12,838` / `$25,676` std ded, `$12,324` retirement exemption), `research/cache/la-ldor.r10606.2026.pdf` (pp. 1–2: Columns 1–9, `La. R.S. 47:33` reverse-credit rule, 2-decimal-percent rounding on Cols 3 & 6, whole-dollar rounding on Cols 4 & 7, `IT-540 Line 7 or Schedule E Line 1` base), `research/cache/la-ldor.it540b.2025.pdf` (pp. 1–7: Lines 7–49, NPR Worksheet Lines 1–21, Schedule C-NR omitting OSTC), `research/cache/la-ldor.it540bi.2025.pdf` (pp. 2–10: `Line 9` `"Do not round up"` / `La. R.S. 47:293(10)` rule, unprorated Line 10 std ded, prorated Line 11E medical excess), `research/cache/la-ldor.it540.2025.pdf` (pp. 2–4, 8), and `research/cache/la-ldor.it540i.2025.pdf` (pp. 4–5). Cross-checked node IDs in `crates/t4a-states-2026/src/la.rs` and `params/la.toml`.
  - **Corrections made:** (1) aligned `la.r10606.col2` and `col3` income base to `la.sche.l1` when Schedule E is completed (`la.it540.l7.sch_e`), else `la.it540.l7`, per `R-10606i (1/26)` p. 2; (2) fixed `la.it540.l12` downstream tax flow to `l19 -> l22 -> l24 -> la.summary.total_tax` (not `l25`, which is Priority 2 overpayment); (3) replaced nonexistent/misnamed Tier 1 gate references (`la.it540.l16a`, `l17`, `l22`, `l23a`, `l23b`, `la.credit_forward_2025`) with actual `la.rs` `la.scope` gates (`la.sche.other_state_muni_interest`, `la.child_care_claimed`, `la.use_tax`, `la.ev_road_usage_fee`, `la.unsupported.*`); (4) clarified `IT-540B` EIC omission (`IT-540B` omits EIC; Lines 16–18 are Child Care / School Readiness / Sch F-NR) and cleaned up Worked Example 3 title.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_DOWN` 4-dec for `IT-540B Line 9`, `ROUND_HALF_UP` for `R-10606` ratios and dollar amounts): exact match (`total_tax` = `0`, `815`, `215`, `1569`; `refund_or_owed` = `85` in Ex 2).

# Mississippi Tier 2: Form 80-205 (Non-Resident / Part-Year Resident Return) & Form 80-160 (Credit for Income Tax Paid to Another State) — TY2026

| | |
|---|---|
| Form | `ms.f80205` (`Form 80-205` Non-Resident / Part-Year Resident Individual Income Tax Return), `ms.f80160` (`Form 80-160` Tax Credit For Income Tax Paid To One Or More Other States) on `Form 80-105` Line 18 |
| Sources | **2026 Primary:** `ms-leg.hb1.2025` (Build Up Mississippi Act, `Miss. Code Ann. § 27-7-5(1)(b)(ii)(3)` — `0%` on first `$10,000`, `4.0%` on excess), `ms-dor.pub89-700.2026` (`Pub. 89-700-25-1`, rev. 07/25 updated Jan. 13, 2026)<br>**Baseline Structural Reference (pending 2026 Form 80-205 / 80-160 / 80-100 release):** `ms-dor.f80-205.2025`, `ms-dor.f80-160.2025`, `ms-dor.f80-100.2025`, `ms-dor.f80-105.2025`, `ms-dor.f80-107.2025`, `ms-dor.f80-108.2025`, `ms-leg.hb531.2022` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Tier 2 expansion of [`research/specs/2026/ms/resident.md`](resident.md): **Form 80-205** (`Part-Year Resident` & `Nonresident` computation with Mississippi-source AGI `Line 13a`, all-sources AGI `Line 13b`, `Line 13c` proration ratio capped at `100%` (`0.00000000`–`1.00000000`, 8 decimal places = `xx.xxxxxx %`), prorated standard deduction `Line 14b` and exemptions `Line 15b`, and TY2026 `HB 1` step rate `0%` on first `$10,000` / `4.0%` on excess), plus **Form 80-160** (Full-Year Resident-only credit on `Form 80-105 Line 18` applying all three `Miss. Code Ann. § 27-7-77` limits, including the **MS tax-rate cap** applying `0%` on the first `$10,000` and **`4.0%`** on the excess of other-state net taxable income `Line 4`; disallowed on `Form 80-205` and for no-income-tax / local / foreign jurisdictions). Preserves Tier 1 `ms.scope` gates (`ms.itemized_deductions`, `ms.combined_split`, `ms.gaming_withholding`, `ms.macs_contribution`, `ms.mpact_contribution`, `ms.catastrophe_savings`, `ms.first_time_home_buyer`, `ms.able_contribution`, `ms.form_80401_credits`, `ms.unsupported.*`) plus `ms.nr.mixed_spousal_residency`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`, `$0.50` rounds up, per `ms-dor.f80-100.2025` p. 22).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ms.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ms-dor.f80-100.2025` p. 4; `ms-dor.f80-205.2025` p. 1 |
| `ms.f80205.ms_wages` | Money | Override for Mississippi-sourced wages (`Form 80-205 Line 39` Col B). Defaults to `sum_state_w2_wages("MS")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("MS")` (or `us.f1040.l1z` if no W-2 state codes are present). | `ms-dor.f80-205.2025` p. 2 Line 39; `ms-dor.f80-100.2025` p. 10 |
| `ms.f80205.ms_other_income` | Money | Override for MS-sourced non-wage income (`Form 80-205 Lines 40–49` Col B; defaults `$0` for nonresidents; for part-year residents includes non-wage income earned while an MS resident plus MS-source non-wage income during nonresidency). | `ms-dor.f80-205.2025` p. 2 Lines 40–49; `ms-dor.f80-100.2025` pp. 4, 10–12 |
| `ms.f80205.ms_adjustments` | Money | Optional override for MS-allocated adjustments (`Form 80-205 Line 66` Col B). When omitted, prorates proratable adjustments (`Lines 51, 52, 54, 55, 59, 60, 62`, i.e., `ms.f80105.l65a` excluding unprorated `us.sch1.l18` early withdrawal penalty, `ms.national_guard_reserve_exclusion`, `us.sch1.l23`, and `ms.organ_donation_expense` unless explicitly allocated) by `clamp_unit(ms_gross / all_gross)` per `Form 80-100` pp. 12–13. | `ms-dor.f80-205.2025` p. 2 Lines 51–66; `ms-dor.f80-100.2025` pp. 12–13 |
| `ms.nr.mixed_spousal_residency` | Bool | True if married filing jointly/combined where one spouse is a full-year MS resident and the other is a nonresident/part-year resident (`Unsupported` pending per-spouse `Form 80-205` Column A/B split). | `ms-dor.f80-100.2025` pp. 14, 24 FAQ #1 |
| `ms.other_state_credit_claimed` | Bool | Claiming Credit for Income Tax Paid to Another State (`Form 80-160` / `Form 80-105 Line 18`) | `ms-dor.f80-160.2025` p. 1; `ms-dor.f80-100.2025` pp. 7–8 |
| `ms.ostc.other_state` | Text | Other U.S. state USPS code (`"DC"` allowed; MS has no wage reciprocity agreements) | `ms-dor.f80-160.2025` pp. 1–2 |
| `ms.ostc.qualifying_income` | Money | Total income earned in the other state and taxed by Mississippi (`Form 80-160 Line 1` Col 3, capped at `ms.f80105.l66` MS AGI) | `ms-dor.f80-160.2025` p. 2 Line 1 |
| `ms.ostc.other_state_deductions` | Money | Standard or itemized deductions claimed on the other state's return (`Form 80-160 Line 2` Col 3; defaults `$0`) | `ms-dor.f80-160.2025` p. 2 Line 2 |
| `ms.ostc.other_state_exemptions` | Money | Exemption amount claimed on the other state's return (`Form 80-160 Line 3` Col 3; defaults `$0`) | `ms-dor.f80-160.2025` p. 2 Line 3 |
| `ms.ostc.tax_paid` | Money | Income tax due and paid to the other state from the other state's return, excluding W-2 withholding and other-state credits (`Form 80-160 Line 9` Col 3) | `ms-dor.f80-160.2025` p. 2 Line 9; `ms-dor.f80-100.2025` p. 8 |
| `ms.ostc.is_local_or_foreign` | Bool | True if tax paid to a city/county political subdivision or foreign country/territory (`Error` & `$0` since `Form 80-160` covers another U.S. state only) | `ms-dor.f80-160.2025` pp. 1–2 |

## Lines

### 1. Non-Resident / Part-Year Resident Calculation (`Form 80-205`)

All `Form 80-105` income/adjustment/exemption/withholding/summary nodes in `crates/t4a-states-2026/src/ms.rs` remain intact (`ms.f80105.l49a`, `l65a`, `l66`, `l7..l12`, `l14a`, `l15a`, `l24`, `l25`, `l28`, `l29`, `l34`, `l35`, `ms.summary.*`). For `part_year_resident` and `nonresident`, `Form 80-205` computes:

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ms.f80205.l13a` | Mississippi adjusted gross income (`Form 80-205 Line 67` MS Only -> `Line 13a`, `Line 16`) | For PY/NR: `round_dollars(effective_ms_wages + ms.f80205.ms_other_income - effective_ms_adjustments)` (may be negative or zero). For FY: `ms.f80105.l66`. | dollars | `ms-dor.f80-205.2025` p. 1 Lines 13a, 16 & p. 2 Line 67; `ms-dor.f80-100.2025` p. 14 |
| `ms.f80205.l13b` | Adjusted gross income from all sources (`Form 80-205 Line 67` All Sources -> `Line 13b`) | `ms.f80105.l66` (`ms.f80105.l49a - ms.f80105.l65a` computed across all sources) | dollars | `ms-dor.f80-205.2025` p. 1 Line 13b & p. 2 Line 67 |
| `ms.f80205.l13c` | Mississippi proration ratio (`Form 80-205 Line 13c`) | For PY/NR: `0.00000000` if `l13a <= 0`; `1.00000000` if `l13a >= l13b` (including `l13b <= 0 < l13a`); else `round_8(l13a / l13b)` (`xx.xxxxxx %` per fillable widget `13c2` 6 fractional percent digits, capped at `100%`). For FY: `1.00000000`. | 8 dec (`0.00000000`–`1.00000000`) | `ms-dor.f80-205.2025` p. 1 Line 13c (`13c1`/`13c2`); `ms-dor.f80-100.2025` p. 14 |
| `ms.f80205.l14b` | Prorated Mississippi deductions (`Form 80-205 Line 14b` -> `Line 17`) | FY: `ms.f80105.l14a`. PY/NR: `round_dollars(ms.f80105.l14a * ms.f80205.l13c)` (`$2,300` Single/MFS, `$3,400` HoH, `$4,600` MFJ/QSS prorated by `Line 13c`; itemized deductions remain gated `Unsupported`). | dollars | `ms-dor.f80-205.2025` p. 1 Lines 14a–14b, 17; `ms-dor.pub89-700.2026` p. 1 |
| `ms.f80205.l15b` | Prorated Mississippi exemptions (`Form 80-205 Line 15b` -> `Line 18`) | FY: `ms.f80105.l15a`. PY/NR: `round_dollars(ms.f80105.l15a * ms.f80205.l13c)` (where `l15a` is `ms.f80105.l12`, or `l12 / 2` for MFS). | dollars | `ms-dor.f80-205.2025` p. 1 Lines 15a–15b, 18; `ms-dor.f80-100.2025` p. 15 |
| `ms.f80205.l19` / `ms.f80105.l16a` | Mississippi taxable income | FY: `max(0, ms.f80105.l13a - ms.f80105.l14a - ms.f80105.l15a)`. PY/NR: `max(0, ms.f80205.l13a - ms.f80205.l14b - ms.f80205.l15b)`. | dollars | `ms-dor.f80-205.2025` p. 1 Line 19; `ms-dor.f80-105.2025` Line 16 |
| `ms.f80205.l20` / `ms.f80105.l17` | Income tax due (`4.0%` over `$10,000`) | `round_dollars(max(0, taxable_income - $10,000) * 4.0%)` | dollars | `ms-leg.hb1.2025` § 1; `ms-dor.pub89-700.2026` p. 1; `ms-dor.f80-205.2025` Line 20 |
| `ms.summary.agi` | Summary AGI | FY: `ms.f80105.l66`. PY/NR: `ms.f80205.l13a` (Mississippi-only AGI). | dollars | `ms-dor.f80-105.2025` Line 66; `ms-dor.f80-205.2025` Line 13a |

### 2. Credit for Income Tax Paid to Another State (`Form 80-160` -> `Form 80-105 Line 18`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ms.f80160.l1` | Out-of-state total income (`Form 80-160 Line 1` Col 3) | Eligible FY resident (`ms.other_state_credit_claimed && eligible_other_state && ms.residency == "full_year_resident"`): `min(max(0, ms.ostc.qualifying_income), max(0, ms.f80105.l66))`, else `$0`. | dollars | `ms-dor.f80-160.2025` p. 1–2 Line 1 |
| `ms.f80160.l2` | Other-state deductions (`Form 80-160 Line 2` Col 3) | Eligible `max(0, ms.ostc.other_state_deductions)` (`$0` if omitted or ineligible) | dollars | `ms-dor.f80-160.2025` p. 2 Line 2 |
| `ms.f80160.l3` | Other-state exemptions (`Form 80-160 Line 3` Col 3) | Eligible `max(0, ms.ostc.other_state_exemptions)` (`$0` if omitted or ineligible) | dollars | `ms-dor.f80-160.2025` p. 2 Line 3 |
| `ms.f80160.l4` | Other-state net taxable income (`Form 80-160 Line 4` Col 3 & Col 6) | `max(0, ms.f80160.l1 - ms.f80160.l2 - ms.f80160.l3)` | dollars | `ms-dor.f80-160.2025` p. 2 Line 4; `Miss. Code Ann. § 27-7-77` |
| `ms.f80160.l5` | Multi-state share ratio (`Form 80-160 Line 5` Col 3) | `1.0000` when `l4 > 0` for single-state return (`round_4(col3 / col6)` = `xx.xx %` per `AFNumber_Format(2)`), else `0.0000`. | 4 dec (`0.0000`–`1.0000`) | `ms-dor.f80-160.2025` p. 1–2 Line 5 |
| `ms.f80160.l6` | Tax on first `$10,000` at MS `0%` rate (`Form 80-160 Line 6`) | `$0` (`min($10,000, ms.f80160.l4) * 0%`) | dollars | `ms-dor.f80-160.2025` p. 2 Line 6 |
| `ms.f80160.l7` | Tax on excess over `$10,000` at TY2026 MS `4.0%` rate (`Form 80-160 Line 7`) | `round_dollars(max(0, ms.f80160.l4 - $10,000) * 4.0% * ms.f80160.l5)` | dollars | `ms-dor.f80-160.2025` p. 2 Line 7; `ms-leg.hb1.2025` § 1 |
| `ms.f80160.l8` | MS tax-rate cap on other-state income (`Form 80-160 Line 8`) | `ms.f80160.l6 + ms.f80160.l7` | dollars | `ms-dor.f80-160.2025` p. 2 Line 8; `Miss. Code Ann. § 27-7-77(3)` |
| `ms.f80160.l10` | Lesser of MS-rate cap or other-state tax paid (`Form 80-160 Line 10`) | `min(ms.f80160.l8, max(0, ms.ostc.tax_paid))` (`$0` if ineligible) | dollars | `ms-dor.f80-160.2025` p. 2 Lines 9–10 |
| `ms.f80160.l12` / `ms.f80105.l18` | Allowable credit for tax paid to another state (`Form 80-160 Line 12`) | `min(ms.f80160.l10, ms.f80105.l17)` (`$0` for PY/NR). Reduces `ms.f80105.l20 = max(0, l17 - l18 - l19)` -> `l23` -> `ms.summary.total_tax`. | dollars | `ms-dor.f80-160.2025` p. 2 Lines 11–12; `ms-dor.f80-105.2025` Line 18 |

## Conditions and edge cases

1. **Form 80-205 Proration & 8-Decimal Ratio Precision (`ms-dor.f80-205.2025` p. 1; `ms-dor.f80-100.2025` pp. 12–15):**
   - `Form 80-205` prorates **both** the standard/itemized deduction (`Line 14b = Line 14a * Line 13c`) and total exemptions (`Line 15b = Line 15a * Line 13c`) by `Line 13c = Line 13a / Line 13b`, capped at `100%` (`1.00000000`).
   - Fillable `Form 80-205` widget `13c2` enforces a 6-digit fractional percentage mask (`xx.xxxxxx %`, `max_len=6`, `fmt='999999'`), corresponding to `8` decimal places on the fractional `Rate` (`0.33333333` = `33.333333%`, `ROUND_HALF_UP`). Note that printed instructions (`Form 80-100` p. 14) state no fixed decimal count and cap the ratio at `100%` (`1.00000000`), even though PDF widget `13c1` has `max_len=2`.
   - Under `Form 80-100` pp. 12–13, federal-style adjustments on `Lines 51–52, 54–55, 59–65` are prorated by `Line 50 (MS Only) / Line 50 (Total All Sources)` (capped at `100%`), whereas early withdrawal penalty (`Line 53`) and National Guard/Reserve exclusion (`Line 56`) are not auto-prorated unless supplied via `ms.f80205.ms_adjustments`.
2. **Form 80-160 Tax-Rate Cap & Resident-Only Rule (`ms-dor.f80-160.2025` pp. 1–2; `ms-dor.f80-100.2025` p. 7; `Miss. Code Ann. § 27-7-77`):**
   - Unlike proportional-credit states (`NE`, `CO`, `LA`), Mississippi's third statutory limitation under `Miss. Code Ann. § 27-7-77` applies the **Mississippi rate schedule directly** to the other state's net taxable income (`Form 80-160 Line 4 = Line 1 - Line 2 - Line 3`): the first `$10,000` is taxed at **`0%`** (`Line 6 = $0`) and only the excess above `$10,000` is taxed at **`4.0%`** in TY2026 (`Line 7`, updated from `4.4%` on the 2025 form per `HB 1` / `Pub. 89-700-25-1`). Thus, any other-state net taxable income of `$10,000` or less yields a `$0` Mississippi credit regardless of tax paid to the other state.
   - `Form 80-160` is allowed **only to legal residents** filing `Form 80-105` (or fiduciary `Form 81-110`); `Form 80-100` p. 7 explicitly marks `Line 18` *"not applicable on the Non-Resident Return"* (which covers `Form 80-205` for both Nonresidents and Part-Year Residents). Claiming `ms.other_state_credit_claimed = true` when `ms.residency` is `"nonresident"` or `"part_year_resident"` emits an `Error` diagnostic and computes `$0`.
   - Mississippi has **no** interstate wage reciprocity agreements (`is_wage_reciprocal("ms", _) == false`). Local/foreign taxes (`ms.ostc.is_local_or_foreign = true`) and no-income-tax states (`AK, FL, NV, NH, SD, TN, TX, WA, WY`) emit `Error` and `$0`.
3. **Preserved Tier 1 Scope Gates & Stale Boundary Fixture Replacement:**
   - Removing `ms.nonresident` and `ms.other_state_credit` from `ms.scope` in Tier 2 renders stale Tier 1 fixture `fixtures/states/2026/ms/ms-high-earner-unsupported.toml` obsolete (note: despite its filename, that fixture actually tested `ms.other_state_credit_claimed = true` -> `expected_unsupported = ["ms.other_state_credit"]`; there is no `ms.high_earner_over_500k` gate in `ms.rs`) and it should be deleted when Tier 2 is implemented.
   - All remaining `ms.scope` gates in `crates/t4a-states-2026/src/ms.rs` stay active: `ms.itemized_deductions` (tested by `ms-itemized-unsupported.toml`), `ms.combined_split`, `ms.gaming_withholding`, `ms.macs_contribution`, `ms.mpact_contribution`, `ms.catastrophe_savings`, `ms.first_time_home_buyer`, `ms.able_contribution`, `ms.form_80401_credits`, `ms.unsupported.*`, plus new `ms.nr.mixed_spousal_residency`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `0%` on first `$10,000` and `4.0%` on excess):

| Scenario | Inputs | Expected |
|---|---|---|
| **MS Nonresident (zero MS source)** | Single, `ms.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ms.f80205.l13a = 0`, `ms.f80205.l13b = 100000`, `ms.f80205.l13c = 0.00000000`, `ms.f80205.l14b = 0`, `ms.f80205.l15b = 0`, `ms.f80205.l19 = 0`, `ms.f80205.l20 = 0`, `ms.summary.agi = 0`, `ms.summary.total_tax = 0` |
| **MS Nonresident (mixed TX + MS W-2s)** | Single, `ms.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`) + MS W-2 `$40,000` (`box15="MS"`, `$1,300` WH) | `ms.f80205.l13a = 40000`, `ms.f80205.l13b = 100000`, `ms.f80205.l13c = 0.40000000`, `ms.f80205.l14b = 920`, `ms.f80205.l15b = 2400`, `ms.f80205.l19 = 36680`, `ms.f80205.l20 = 1067`, `ms.summary.agi = 40000`, `ms.summary.total_tax = 1067`, `ms.summary.refund_or_owed = 233` |
| **MS Part-Year Resident (8-decimal ratio & proration)** | MFJ (1 earner), `ms.residency = "part_year_resident"`, 2 dependents, MS W-2 `$30,000` (`box15="MS"`, `$500` WH) + GA W-2 `$60,000` (`box15="GA"`) | `ms.f80205.l13a = 30000`, `ms.f80205.l13b = 90000`, `ms.f80205.l13c = 0.33333333`, `ms.f80205.l14b = 1533` (`4600 * 0.33333333`), `ms.f80205.l15b = 5000` (`15000 * 0.33333333`), `ms.f80205.l19 = 23467`, `ms.f80205.l20 = 539`, `ms.summary.total_tax = 539`, `ms.summary.refund_or_owed = -39` |
| **MS Resident Form 80-160 (`LA`, MS rate-cap rule)** | Single, `ms.residency = "full_year_resident"`, MS W-2 `$60,000` + LA W-2 `$40,000`, `ms.other_state_credit_claimed = true`, `ms.ostc.other_state = "LA"`, `ms.ostc.qualifying_income = 40000`, `ms.ostc.other_state_deductions = 12838`, `ms.ostc.tax_paid = 815` | `ms.f80105.l16a = 91700`, `ms.f80105.l17 = 3268`, `ms.f80160.l4 = 27162`, `ms.f80160.l5 = 1.0000`, `ms.f80160.l7 = 686` (`(27162 - 10000) * 0.04`), `ms.f80160.l12 = 686`, `ms.f80105.l18 = 686`, `ms.f80105.l20 = 2582`, `ms.summary.total_tax = 2582` |

## Verification log

- **2026-12-02 (Authoring & primary PDF extraction):**
  - Read `research/cache/ms-dor.f80-205.2025.pdf` (pp. 1–3 & widget metadata: `13c1`/`13c2` `999999` 6-fractional-percent-digit mask = 8-decimal ratio), `ms-dor.f80-160.2025.pdf` (pp. 1–2 & widget `3-5` `AFNumber_Format(2)` = 2-decimal percentage / 4-decimal ratio; `Lines 1–12` three `Miss. Code Ann. § 27-7-77` limits), `ms-dor.f80-100.2025.pdf` (pp. 4–15, 22, 24, 27: `ROUND_HALF_UP`, adjustment proration on p. 12, `Line 13c` capped at `100%` on p. 14, `Line 18` not applicable on `Form 80-205` on p. 7), `ms-leg.hb1.2025.pdf` (p. 6: `4%` over `$10,000` for TY2026), and `ms-dor.pub89-700.2026.pdf` (p. 2 / booklet p. 1: `$2,300`/`$3,400`/`$4,600` std ded, `$6,000`/`$8,000`/`$12,000` + `$1,500` exemptions, `0%`/`4.0%` TY2026 rates).
  - Cross-checked existing node IDs and `ms.scope` gates in `crates/t4a-states-2026/src/ms.rs`, `params/ms.toml`, and `fixtures/states/2026/ms/ms-high-earner-unsupported.toml`.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): NR zero (`total_tax = $0`), NR mixed (`ratio = 0.40000000`, `l14b = $920`, `l15b = $2,400`, `l19 = $36,680`, `l20 = $1,067`, `refund = $233`), PY 8-decimal (`ratio = 0.33333333`, `l14b = $1,533`, `l15b = $5,000`, `l19 = $23,467`, `l20 = $539`, `owed = -$39`), FY `Form 80-160` LA (`l4 = $27,162`, `l7 = $686`, `l12 = $686`, `total_tax = $2,582`). Exact match.
- **2026-12-02 (Independent two-person review):**
  - Independently opened and verified `ms-dor.f80-205.2025.pdf` (pp. 1–3, Col A = All Sources vs Col B = MS Only, widget `13c1` `max_len=2` & `13c2` `max_len=6` `999999`), `ms-dor.f80-160.2025.pdf` (pp. 1–2, widget `3-5` `AFNumber_Format(2)`, 2025 `4.4%` Line 7 rate, three `§ 27-7-77` limits), `ms-dor.f80-100.2025.pdf` (pp. 4–16, 22, 24, 27), `ms-dor.f80-105.2025.pdf` (pp. 1–2), `ms-leg.hb1.2025.pdf` (p. 6: TY2026 `4%` over `$10,000`), and `ms-dor.pub89-700.2026.pdf` (p. 2) via `pymupdf`.
  - Confirmed `ms.f80205.*` and `ms.f80160.*` node IDs introduce no DAG cycles and preserve all Tier 1 `ms.scope` gates in `crates/t4a-states-2026/src/ms.rs`; confirmed `fixtures/states/2026/ms/ms-high-earner-unsupported.toml` tests `ms.other_state_credit_claimed = true`; clarified unprorated adjustment exclusions (`ms.organ_donation_expense`, `us.sch1.l23`) and `13c1`/`13c2` widget vs instruction details.
  - Independently recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): exact match.

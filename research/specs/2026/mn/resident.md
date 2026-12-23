# Minnesota (MN) TY2026 Full-Year Resident Specification

**Status**: verified (independent review, 2026-11-26)

- **Verifier:** Independent Wave 4A Spec Verifier (2026-11-26; all 901 Tax Table rows, 26 cached sources, and 6 worked examples verified)
- **Tax Year:** 2026 (Calendar Year 2026)
- **Primary Form:** 2026 Form M1, *Individual Income Tax* (and Schedules M1M, M1DQC, M1CWFC, M1C, M1REF, M1W, NIIT, M1NC)
- **Filing Statuses:** Single (`S`), Married Filing Jointly (`MFJ`), Qualifying Surviving Spouse (`QSS`), Married Filing Separately (`MFS`), Head of Household (`HoH`) — must match federal Form 1040 filing status `[mn-dor.m1-inst.2026, p. 9]`.
- **Rounding:** Round all dollar amounts on Form M1 and schedules to the nearest whole dollar (`.50` rounds up — standard half-up) `[mn-dor.m1-inst.2026, p. 9; mn-dor.it-alg.2026, p. 1]`. Ratio fields on Schedules M1CWFC and NIIT round to 5 decimal places `[mn-dor.m1cwfc.2026, p. 2; mn-dor.niit.2026, p. 1]`.

---

## 1. Federal Conformity & TY2026 Legislative Baseline

1. **IRC Conformity Date (`2026 Minn. Laws ch. 128`):** Minnesota updated its statutory Internal Revenue Code tie date from May 1, 2023 to **May 1, 2026** (and `Schedule M1NC` instructions reference May 27, 2026), incorporating federal changes enacted in 2025 (`P.L. 119-21` / OBBBA) that affect **federal adjusted gross income (FAGI)**, except for enumerated Minnesota decoupling items `[mn-leg.ch128.2026; mn-dor.m1nc.2026, p. 3; mn-dor.tax-law-changes.2026]`.
2. **No Pass-Through of Federal Below-AGI Schedule 1-A Deductions:** Because `Form M1, line 1` starts from **FAGI (`Form 1040, line 11a`)** rather than federal taxable income (`line 15`), federal below-the-line deductions enacted by `P.L. 119-21` (qualified tips, overtime compensation, passenger vehicle loan interest, and the enhanced senior deduction) do **not** reduce Minnesota taxable income `[mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 11]`.
3. **Enumerated TY2026 Decoupling & Additions/Subtractions (`2026 Minn. Laws ch. 128`):**
   - **Disallowed educational assistance (`Schedule M1M, line 7`):** Employer student loan payments and employer-paid educational assistance exceeding `$5,250` that were excluded from FAGI must be added back `[mn-dor.m1m.2026, pp. 1, 3; mn-dor.tax-law-changes.2026]`.
   - **Armed services hazardous duty pay (`Schedule M1M, line 8`):** Federally nontaxable armed forces service pay for Sinai Peninsula of Egypt, Kenya, Mali, Burkina Faso, and Chad must be added back `[mn-dor.m1m.2026, pp. 1, 3]`.
   - **Qualified transportation fringe benefits (`Schedule M1M, line 9`):** Federal monthly exclusion is `$340/month` for parking and `$340/month` for commuter/transit; Minnesota caps each exclusion at `$335/month` (`max $60/year` per benefit category per spouse) `[mn-dor.m1m.2026, pp. 1, 4]`.
   - **529 distributions (`Schedule M1M, line 6`):** Expands the K-12 add-back to also include 529 distributions used for qualified postsecondary credentialing expenses (`lesser of Form 1099-Q earnings or total K-12 + credentialing distributions`) `[mn-dor.m1m.2026, pp. 1, 3; mn-dor.tax-law-changes.2026]`.
   - **Charitable contribution 1% floor (`Schedule M1M, line 13` and `Schedule M1SA`):** Non-itemizer charitable contribution subtraction (`Minn. Stat. § 290.0132, subd. 7`) now subtracts `1%` of FAGI from eligible contributions first, then `50%` of any excess over `$500` `[mn-dor.m1m.2026, pp. 1, 4; mn-leg.ch128.2026]`.
   - **Post-May 27, 2026 federal nonconformity (`Schedule M1NC`):** Early childhood educator expenses (`M1NC line 1`) and any post-May 27, 2026 federal FAGI adjustments (`line 36`) plus recalculated rental loss (`line 37`), taxable Social Security (`line 38`), IRA (`line 39`), and student loan interest (`line 40`) adjustments flow from `M1NC line 41` into `Schedule M1M line 11` (positive) or `line 42` (negative), and `M1NC line 43` defines Minnesota AGI `[mn-dor.m1nc.2026, pp. 1–7]`.
   - **Critical access dental loan assistance (`M1M line 35`) & Nursing Facility Workforce Wage Supplement (`M1M line 40`):** New subtractions enacted for TY2026 `[mn-dor.m1m.2026, p. 2; mn-dor.tax-law-changes.2026]`.

---

## 2. Filing Requirements (Full-Year Residents)

A full-year Minnesota resident (domiciled in MN for all of 2026 or maintaining a year-round abode in MN while physically present `>= 183` days) must file Form M1 if `[mn-dor.m1-inst.2026, p. 6]`:
1. Required to file a federal income tax return, **or**
2. Elected to receive 2026 advance Child Tax Credit payments on the 2025 return, **or**
3. Gross income equals or exceeds the statutory threshold (`standard deduction` for filing status/age, or `$5` for `MFS`; dependents compare gross income against their `Worksheet for Line 4 — Dependent Standard Deduction`) `[mn-dor.m1-inst.2026, p. 6]`:

| Filing Status | Age Condition | 2026 Gross Income Threshold | Citation |
| --- | --- | --- | --- |
| Single | Under 65 (`born >= 1962-01-02`) | `$15,300` | `mn-dor.m1-inst.2026, p. 6` |
| Single | 65+ (`born < 1962-01-02`) | `$17,300` | `mn-dor.m1-inst.2026, p. 6` |
| MFJ | Both under 65 | `$30,600` | `mn-dor.m1-inst.2026, p. 6` |
| MFJ | One 65+ | `$32,200` | `mn-dor.m1-inst.2026, p. 6` |
| MFJ | Both 65+ | `$33,800` | `mn-dor.m1-inst.2026, p. 6` |
| HoH | Under 65 | `$23,000` | `mn-dor.m1-inst.2026, p. 6` |
| HoH | 65+ | `$25,000` | `mn-dor.m1-inst.2026, p. 6` |
| QSS | Under 65 | `$30,600` | `mn-dor.m1-inst.2026, p. 6` |
| QSS | 65+ | `$32,200` | `mn-dor.m1-inst.2026, p. 6` |
| MFS | Any age | `$5` | `mn-dor.m1-inst.2026, p. 6` |

---

## 3. Inputs

### Federal & Demographic Inputs
- `filing_status`: `Single` | `MarriedFilingJointly` | `QualifyingSurvivingSpouse` | `MarriedFilingSeparately` | `HeadOfHousehold`
- `federal_agi`: `Form 1040, line 11a` (`Form M1, line 1`) `[mn-dor.m1-inst.2026, p. 11]`
- `federal_total_income`: `Form 1040, line 9` (used on `M1M line 14` Alternate Social Security Worksheet) `[mn-dor.m1m.2026, p. 5]`
- `federal_tax_exempt_interest`: `Form 1040, line 2a` (used on `M1M line 14` Alternate Social Security Worksheet) `[mn-dor.m1m.2026, p. 5]`
- `federal_ss_total`: `Form 1040, line 6a` `[mn-dor.m1-inst.2026, p. 11]`
- `federal_ss_taxable`: `Form 1040, line 6b` `[mn-dor.m1-inst.2026, p. 11]`
- `federal_sch1_total_deductions`: `Schedule 1, line 26` `[mn-dor.m1m.2026, p. 5]`
- `federal_sch1_student_loan_interest`: `Schedule 1, line 21` `[mn-dor.m1m.2026, p. 5]`
- `federal_state_tax_refund`: `Schedule 1, line 1` (`Form M1, line 6`) `[mn-dor.m1-inst.2026, p. 14]`
- `federal_earned_income`: Earned income for Dependent Standard Deduction (`1040 line 1z + Sch 1 lines 3, 6, 8r, 8t, 8u - Sch 1 line 15`) `[mn-dor.m1-inst.2026, p. 13]` and for `Schedule M1CWFC` (`1040 line 1z` + optional combat pay / net SE via EIC Worksheet B) `[mn-dor.m1cwfc.2026, p. 5]`
- `federal_investment_income_eic`: Investment income for `Schedule M1CWFC` eligibility (`< $12,200`) `[mn-dor.m1cwfc.2026, p. 3]`
- `federal_form_8960_l8` / `federal_form_8960_l11`: Total investment income and deductions for `Schedule NIIT` `[mn-dor.niit.2026, p. 1]`
- `is_dependent_of_another`: bool (taxpayer or spouse on joint return can be claimed as a dependent by another) `[mn-dor.m1-inst.2026, pp. 13–14]`
- `spouse_itemizes_mfs`: bool (for `MFS` standard deduction disallowance) `[mn-dor.m1-inst.2026, p. 13]`
- `age_65_plus_count` & `blind_count`: Number of qualifying checkboxes (`born < 1962-01-02`, blind on `2026-12-31`; for `MFS`, spouse boxes only if spouse has no gross income and cannot be claimed as a dependent) `[mn-dor.m1-inst.2026, pp. 12–13]`
- `dependent_count`: Number of dependents claimed on `Schedule M1DQC, row 6` `[mn-dor.m1dqc.2026, pp. 1–2]`
- `qualifying_children_under_18`: Count from `Schedule M1DQC, row 11` (`M1CWFC line 7`) `[mn-dor.m1cwfc.2026, pp. 1, 5]`
- `qualifying_older_children`: Count from `Schedule M1DQC, row 12` (`M1CWFC line 5`: `0, 1, 2, 3+`) `[mn-dor.m1cwfc.2026, pp. 1, 5]`
- `taxpayer_or_spouse_age_19_to_64`: bool & `us_main_residence_gt_half_year`: bool (required for childless `M1CWFC` WFC) `[mn-dor.m1cwfc.2026, p. 3]`
- `eic_disqualified` / `mfs_cwfc_separated_exception`: `M1CWFC` eligibility flags `[mn-dor.m1cwfc.2026, pp. 3–4]`

### Minnesota-Specific Inputs (Tier 1 & Scope Gates)
- `mn_non_mn_muni_bond_interest`: Out-of-state municipal bond interest (`M1M line 1`) `[mn-dor.m1m.2026, p. 3]`
- `mn_non_mn_muni_fund_dividends`: Non-MN portion or full mutual fund tax-exempt dividends if `< 95%` MN bonds (`M1M line 2`) `[mn-dor.m1m.2026, p. 3]`
- `mn_us_bond_interest_net`: Net U.S. obligation interest/dividends included in FAGI (`M1M line 16` & `NIIT line 3`) `[mn-dor.m1m.2026, p. 6; mn-dor.niit.2026, p. 3]`
- `mn_withholding`: Minnesota tax withheld from `Schedule M1W, line 4` (`Form M1, line 20`) `[mn-dor.m1w.2026, p. 1]`
- `mn_estimated_and_ext_payments`: 2026 estimated & extension payments (`Form M1, line 21`) `[mn-dor.m1-inst.2026, p. 18]`
- `mn_class_2a_ag_net_gain` / `mn_class_2a_ag_deductions`: Class 2a agricultural land disposition items excluded from NIIT (`NIIT lines 2, 7`) `[mn-dor.niit.2026, pp. 2–3]`
- **Out-of-Scope Trigger Flags (`mn.scope`):** Part-year/nonresident (`M1NR`), `M1SA` itemized deductions claimed, other `Schedule M1M` / `M1MB` / `M1NC` adjustments (e.g., `M1M lines 3–11`, `l13`, `l15`, `l17–l42`), `M1MT` AMT, `M1LS`/`M1HOME`/`M1529` recapture, `M1C` nonrefundable credits, `M1REF` credits other than `M1CWFC` (`M1CD`, `M1ED`, `M1RENT`, `M1PSC`, `M1RCR`, etc.), 2026 advance CTC reconciliation (`M1CWFC lines A–C, 19–27`), or PTE tax adjustment (`Adjusted Gross Income Worksheet for PTE Deductions`) `[mn-dor.m1.2026; mn-dor.m1-inst.2026]`.

---

## 4. Computation & Line Mapping

### 4.1 Schedule M1M — Income Additions & Subtractions (Renumbered for TY2026)

| Node / Line | Formula / Rule | Citation |
| --- | --- | --- |
| `mn.m1m.l1` | `round(mn_non_mn_muni_bond_interest)` | `mn-dor.m1m.2026, pp. 1, 3` |
| `mn.m1m.l2` | `round(mn_non_mn_muni_fund_dividends)` | `mn-dor.m1m.2026, pp. 1, 3` |
| `mn.m1m.l3..l11` | Other additions (`$0` in Tier-1 baseline; `$0` -> `Unsupported` if non-zero claimed, including new TY2026 `l7` disallowed educational assistance `>$5,250`, `l8` Sinai/Africa hazardous duty pay, `l9` excess transit/parking benefits `>$335/mo`, `l11` `M1NC l41` positive) | `mn-dor.m1m.2026, pp. 1, 3–4` |
| **`mn.m1m.l12`** | **Total additions** = `sum(l1..l11)` *(shifted from `l10` in TY2025)* | `mn-dor.m1m.2026, p. 1` |
| `mn.m1m.l13` | Non-itemizer charitable contribution subtraction (`$0` in Tier-1 baseline; `50%` of `(eligible_charity - 1% * FAGI - $500)`, non-negative; `$0` -> `Unsupported` if non-zero claimed) | `mn-dor.m1m.2026, pp. 1, 4` |
| **`mn.m1m.l14`** | **Social Security benefit subtraction** (see §4.2) *(shifted from `l12` in TY2025)* | `mn-dor.m1m.2026, pp. 1, 4–5` |
| **`mn.m1m.l16`** | **Net interest or mutual fund dividends from U.S. bonds** = `round(mn_us_bond_interest_net)` *(shifted from `l14` in TY2025)* | `mn-dor.m1m.2026, pp. 1, 6` |
| `mn.m1m.l15, l17..l42` | Other subtractions (`$0` in Tier-1 baseline; `$0` -> `Unsupported` if non-zero claimed) | `mn-dor.m1m.2026, pp. 1–2` |
| **`mn.m1m.l43`** | **Total subtractions** = `sum(l13..l42)` *(shifted from `l40` in TY2025)* | `mn-dor.m1m.2026, p. 2` |

### 4.2 Social Security Benefit Subtraction (`Schedule M1M, line 14`)

Under `Minn. Stat. § 290.0132, subd. 26`, full-year residents take the **greater of** the **Simplified Method** and the **Alternative Method**, capped at `Form 1040, line 6b` (`federal_ss_taxable`) (assuming no Tier 1 RRB benefits on `M1M line 19`) `[mn-dor.m1m.2026, pp. 4–5; mn-dor.inflation-adj.2026; mn-leg.stat-290-0132.2026]`.

1. **Simplified Method (`Worksheet for line 14, steps 1–8`):**
   - Phaseout thresholds (`step 2`):
     - `MFJ / QSS`: **`$110,780`**
     - `Single / HoH`: **`$86,410`**
     - `MFS`: **`$55,390`**
   - If `FAGI <= threshold`, `simplified = federal_ss_taxable`.
   - Else:
     - `step4 = min(10, ceil((FAGI - threshold) / step_size))` where `step_size = $4,000` (`$2,000` if `MFS`) `[mn-dor.m1m.2026, p. 5]`.
     - `reduction = round(federal_ss_taxable * step4 * 0.10)`.
     - `simplified = max(0, federal_ss_taxable - reduction)`.
2. **Alternative Method (`Worksheet for line 14, steps 9–28`, unindexed statutory amounts):**
   - `provisional_income (step 19)`:
     `max(0, (federal_total_income - federal_ss_taxable) + round(0.50 * federal_ss_total) + federal_tax_exempt_interest - max(0, federal_sch1_total_deductions - federal_sch1_student_loan_interest))` `[mn-dor.m1m.2026, p. 5]`.
   - Threshold (`step 20`) & Max Subtraction (`step 23`):
     - `MFJ / QSS`: threshold **`$88,630`**, max **`$5,840`**
     - `Single / HoH`: threshold **`$69,250`**, max **`$4,560`**
     - `MFS`: threshold **`$44,315`**, max **`$2,920`**
   - `excess (step 21) = max(0, provisional_income - threshold)`
   - `reduction (step 22) = round(excess * 0.20)`
   - `alt_cap (step 24) = max(0, max_sub - reduction)`
   - `alternative (step 28) = min(alt_cap, federal_ss_taxable)`
3. **Result (`step 30` -> `M1M line 14`):** `max(simplified, alternative)`.

### 4.3 Standard Deduction (`Form M1, line 4`) & Phaseout (`Minn. Stat. § 290.0123`)

1. **MFS / Nonresident Alien Disallowance:** If `filing_status == MFS` and `spouse_itemizes_mfs`, standard deduction is `$0` (unless `M1SA` is filed, out of scope in Tier 1) `[mn-dor.m1-inst.2026, pp. 12–13]`.
2. **Base Standard Deduction (`before phaseout`):**
   - **Non-dependents (`Standard Deduction Table for Line 4`):**
     - `Single`: **`$15,300`** `+ $2,000 * boxes` (max 2 boxes -> `$17,300` / `$19,300`)
     - `MFJ`: **`$30,600`** `+ $1,600 * boxes` (max 4 boxes -> `$32,200` / `$33,800` / `$35,400` / `$37,000`)
     - `QSS`: **`$30,600`** `+ $1,600 * boxes` (max 2 boxes -> `$32,200` / `$33,800`)
     - `MFS`: **`$15,300`** `+ $1,600 * boxes` (max 4 boxes -> `$16,900` / `$18,500` / `$20,100` / `$21,700`)
     - `HoH`: **`$23,000`** `+ $2,000 * boxes` (max 2 boxes -> `$25,000` / `$27,000`) `[mn-dor.m1-inst.2026, p. 13; mn-dor.inflation-adj.2026]`.
   - **Dependents (`Worksheet for Line 4 — Dependent Standard Deduction`):**
     - `step1`: If `federal_earned_income > $950`, `federal_earned_income + $350`; else **`$1,300`** `[mn-dor.m1-inst.2026, p. 13; mn-dor.inflation-adj.2026]`. *(Note: `min = $1,300` and `earned_add = $350` are unchanged from TY2025 per `inflation-adjusted-amounts-2026.pdf` and `m1-inst-26_2.pdf` p. 13.)*
     - `step5`: `$15,300 + boxes * ($1,600 if married or QSS else $2,000)` `[mn-dor.m1-inst.2026, p. 13]`.
     - `step6`: `min(step1, step5)`.
3. **High-Income Limitation (`Worksheet A` & `Worksheet B`, `Minn. Stat. § 290.0123, subd. 5`):**
   - `threshold_1`: **`$244,400`** (`$122,200` for `MFS`) `[mn-dor.m1-inst.2026, pp. 13–14; mn-dor.inflation-adj.2026]`.
   - `threshold_2`: **`$337,800`** (`$168,900` for `MFS`), so `step2_cap = threshold_2 - threshold_1 = $93,400` (`$46,700` for `MFS`) `[mn-dor.m1-inst.2026, p. 14]`.
   - `80% cap threshold`: **`$1,107,750`** (all filing statuses) `[mn-dor.m1-inst.2026, pp. 3, 14; mn-dor.inflation-adj.2026]`.
   - Note minor instruction ambiguity on exact boundary `$244,400` (`"greater than $244,400"` on p. 13 vs `"less than $244,400"` on p. 14); if `FAGI == $244,400`, `step2 = 0` so reduction is `$0` either way. At `FAGI > $1,107,750`: **Worksheet B** applies: `reduction = round(base_sd * 0.80)`, `allowed_sd = base_sd - reduction` (`20%` of `base_sd`).
   - Otherwise, for `threshold_1 < FAGI <= $1,107,750`: **Worksheet A** applies:
     - `step2 = $93,400` (`$46,700` MFS) if `FAGI > threshold_2` else `FAGI - threshold_1`
     - `step3 = step2 * 0.03`
     - `step4 = (FAGI - threshold_2)` if `FAGI > threshold_2` else `0`
     - `step5 = step4 * 0.10`
     - `step6 = step3 + step5`
     - `step8 = base_sd * 0.80`
     - `step9 = round(min(step6, step8))`
     - `allowed_sd = base_sd - step9` `[mn-dor.m1-inst.2026, p. 14]`.

### 4.4 Dependent Exemptions (`Form M1, line 5`, `Minn. Stat. § 290.0121`)

1. If `is_dependent_of_another` or `dependent_count == 0`, `mn.m1.l5 = $0` `[mn-dor.m1-inst.2026, p. 14]`.
2. Otherwise (`Worksheet for Line 5 — Dependent Exemptions`):
   - `gross_exempt (step 3) = dependent_count * $5,300` `[mn-dor.m1-inst.2026, p. 14; mn-dor.inflation-adj.2026]`.
   - Phaseout thresholds (`step 5`):
     - `MFJ / QSS`: **`$366,700`**
     - `HoH`: **`$305,600`**
     - `Single`: **`$244,500`**
     - `MFS`: **`$183,350`** `[mn-dor.m1-inst.2026, p. 14; mn-dor.inflation-adj.2026]`.
   - If `FAGI <= threshold`: `mn.m1.l5 = gross_exempt`.
   - Else `excess = FAGI - threshold`:
     - If `excess > $122,500` (`$61,250` for `MFS`), `mn.m1.l5 = $0`.
     - Else `steps = ceil(excess / $2,500)` (`ceil(excess / $1,250)` for `MFS`), `rate = steps * 0.02`, `reduction = round(gross_exempt * rate)`, `mn.m1.l5 = max(0, gross_exempt - reduction)` `[mn-dor.m1-inst.2026, p. 14]`.

### 4.5 Form M1 Lines 1–13 (Taxable Income & Income Tax)

| Node / Line | Formula / Rule | Citation |
| --- | --- | --- |
| `mn.m1.l1` | `round(federal_agi)` | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 11` |
| `mn.m1.l2` | `mn.m1m.l12` (additions from `M1M line 12` + `M1MB line 12`) | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 12` |
| `mn.m1.l3` | `l1 + l2` | `mn-dor.m1.2026, p. 1` |
| `mn.m1.l4` | Standard deduction (or `Schedule M1SA, line 29` if itemizing — out of scope) | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, pp. 12–14` |
| `mn.m1.l5` | Dependent exemptions (`§4.4`) | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 14` |
| `mn.m1.l6` | `round(federal_state_tax_refund)` | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 14` |
| `mn.m1.l7` | `mn.m1m.l43` (subtractions from `M1M line 43` + `M1MB line 26`) | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 15` |
| `mn.m1.l8` | `l4 + l5 + l6 + l7` | `mn-dor.m1.2026, p. 1` |
| `mn.m1.l9` | `max(0, l3 - l8)` (**Minnesota taxable income**) | `mn-dor.m1.2026, p. 1` |
| `mn.m1.l10` | **Tax from table (`< $90,000`) or schedules (`>= $90,000`)** (see §4.6) | `mn-dor.m1-inst.2026, pp. 16, 32–39; mn-dor.it-alg.2026` |
| `mn.m1.l11` | `Schedule M1MT` AMT (`$0` in Tier-1 baseline; `Unsupported` if non-zero) | `mn-dor.m1.2026, p. 1; mn-dor.m1-inst.2026, p. 16` |
| `mn.m1.l12` | `l10 + l11` | `mn-dor.m1.2026, p. 1` |
| `mn.m1.l13` | `l12` (full-year resident; `Schedule M1NR` out of scope) | `mn-dor.m1.2026, p. 1` |

### 4.6 Tax Computation (`Form M1, line 10`, `Minn. Stat. § 290.06, subd. 2c`)

- **Rates:** `5.35%`, `6.80%`, `7.85%`, `9.85%` `[mn-dor.inflation-adj.2026; mn-leg.stat-290-06.2026]`.
- **Tax Table (`l9 < $90,000`):** `[mn-dor.m1-inst.2026, pp. 32–38; mn-dor.it-alg.2026, pp. 1–2]`
  *(Up from `$86,800` in TY2025! Verified across all 901 rows on pp. 32–38 of `m1-inst-26_2.pdf`.)*
  - `$0 <= l9 < $20`: Tax = **`$0`**.
  - `$20 <= l9 < $100`: Evaluated at `$50` midpoint (`$50 * 5.35% = $2.675 -> $3` for all statuses). *(Note: `$60` midpoint of `[20, 100)` yields `$3.21 -> $3` as well.)*
  - `$100 <= l9 < $90,000`: Bin `[lo, lo + 100)` with `lo = floor(l9 / 100) * 100`, midpoint `mid = lo + 50`, apply piecewise bracket schedule to `mid`, then round half-up to nearest dollar.
- **Tax Rate Schedules (`l9 >= $90,000`):** `[mn-dor.it-alg.2026, pp. 1–2; mn-dor.m1-inst.2026, p. 39]`
  Compute piecewise schedule tax on `l9` and round half-up to nearest dollar:

| Filing Status | 5.35% Bracket | 6.80% Bracket | 7.85% Bracket | 9.85% Bracket |
| --- | --- | --- | --- | --- |
| **Single** | `$0 – $33,310` | `$33,310 – $109,430`<br>(`$1,782.09` + `6.80%` over `$33,310`; at `$90,000`: `$5,637.01` + `6.80%`) | `$109,430 – $203,150`<br>(`$6,958.25` + `7.85%` over `$109,430`) | `> $203,150`<br>(`$14,315.27` + `9.85%` over `$203,150`) |
| **MFJ / QSS** | `$0 – $48,700` | `$48,700 – $193,480`<br>(`$2,605.45` + `6.80%` over `$48,700`; at `$90,000`: `$5,413.85` + `6.80%`) | `$193,480 – $337,930`<br>(`$12,450.49` + `7.85%` over `$193,480`) | `> $337,930`<br>(`$23,789.82` + `9.85%` over `$337,930`) |
| **MFS** | `$0 – $24,350` | `$24,350 – $96,740`<br>(`$1,302.73` + `6.80%` over `$24,350`; at `$90,000`: `$5,766.93` + `6.80%`) | `$96,740 – $168,965`<br>(`$6,225.25` + `7.85%` over `$96,740`*) | `> $168,965`<br>(`$11,894.91` + `9.85%` over `$168,965`) |
| **HoH** | `$0 – $41,010` | `$41,010 – $164,800`<br>(`$2,194.04` + `6.80%` over `$41,010`; at `$90,000`: `$5,525.36` + `6.80%`) | `$164,800 – $270,060`<br>(`$10,611.76` + `7.85%` over `$164,800`) | `> $270,060`<br>(`$18,874.67` + `9.85%` over `$270,060`) |

*\*Editorial typo note: `m1-inst-26_2.pdf` p. 39 misprints the subtraction offset in the MFS 7.85% row as `96,470`, whereas `it-algorithm-26.pdf` p. 2 and `inflation-adjusted-amounts-2026.pdf` confirm the true bracket boundary is `$96,740` (`$6,225.25 = ($24,350 * 5.35%) + (($96,740 - $24,350) * 6.80%)`, exact `$6,225.245 -> $6,225.25`).*

### 4.7 Net Investment Income Tax (`Schedule NIIT`, `Minn. Stat. § 290.033`)

- `mn.niit.l1`: `round(federal_form_8960_l8)` (total investment income) `[mn-dor.niit.2026, pp. 1, 3]`.
- `mn.niit.l2`: `min(l1, round(mn_class_2a_ag_net_gain))` (net gain on Class 2a agricultural land in MN) `[mn-dor.niit.2026, pp. 1, 3]`.
- `mn.niit.l3`: `min(l1, round(mn_us_bond_interest_net))` (U.S. bond interest/dividends included in Form 8960, net of related Form 8960 line 11 expenses) `[mn-dor.niit.2026, pp. 1, 3]`.
- `mn.niit.l5`: `max(0, l1 - (l2 + l3))`.
- `mn.niit.l6`: `round(federal_form_8960_l11)` (reduced by expenses already netted in `l3`) `[mn-dor.niit.2026, p. 3]`.
- `mn.niit.l7`: `min(l2, l6, round(mn_class_2a_ag_deductions))`.
- `mn.niit.l8`: `max(0, l6 - l7)`.
- `mn.niit.l9 / l10`: `max(0, l5 - l8)`.
- `mn.niit.l11`: `max(0, l10 - $1,000,000)` (`$1,000,000` statutory threshold, unindexed, same for all filing statuses) `[mn-dor.niit.2026, p. 1; mn-leg.stat-290-033.2026]`.
- `mn.niit.l12`: `round(l11 * 0.01)` (`1%`).
- `mn.niit.l13 / l14`: For full-year residents, `100%` is allocated to MN (`l13 = l10`, `l14 = 1.00000`) `[mn-dor.niit.2026, p. 3]`.
- `mn.niit.l15`: `round(l12 * l14)` -> feeds **`Form M1, line 14a`** (box `(d)`) `[mn-dor.niit.2026, pp. 1, 3]`.

### 4.8 Child & Working Family Credits (`Schedule M1CWFC`, `Minn. Stat. §§ 290.0661, 290.0671`)

1. **Eligibility Gates (`Schedule M1CWFC instructions, pp. 3–4`):**
   - Full-year or part-year MN resident (`full-year nonresident -> $0`).
   - Not banned from claiming federal EIC (`2-yr` / `10-yr` ban) and not a dependent/qualifying child of another person.
   - `MFS` is ineligible unless the spouse meets the statutory separated-with-qualifying-child exception (`mfs_cwfc_separated_exception`).
   - Investment income must be **`< $12,200`** (if `>= $12,200`, check federal Form 1040 line 27 Step 2 — excess investment income disqualifies) `[mn-dor.m1cwfc.2026, p. 3]`.
   - If `qualifying_children_under_18 == 0` **and** `qualifying_older_children == 0`: taxpayer or spouse must be age `19–64` AND main residence of taxpayer (and spouse) must be in the U.S. for more than half of 2026 `[mn-dor.m1cwfc.2026, p. 3]`.
2. **Working Family Credit (`lines 1–6`):**
   - `mn.m1cwfc.l1`: `Form M1, line 1` (FAGI).
   - `mn.m1cwfc.l2`: `round(federal_earned_income)` (`Worksheet for Earned Income`).
   - `mn.m1cwfc.l3`: `min(l2, $9,690)` (capped at **`$9,690`** earned income limit) `[mn-dor.m1cwfc.2026, pp. 1, 3; mn-dor.inflation-adj.2026]`.
   - `mn.m1cwfc.l4`: `round(max(0, l3) * 0.04)` (**max `$388`** with `0` older children; `$9,690 * 0.04 = $387.60 -> $388`).
   - `mn.m1cwfc.l5` (qualifying older children on `M1DQC row 12`):
     - `0` older children: **`$0`**
     - `1` older child: **`$1,020`** (`max WFC = $1,408`)
     - `2` older children: **`$2,330`** (`max WFC = $2,718`)
     - `3+` older children: **`$2,770`** (`max WFC = $3,158`) `[mn-dor.m1cwfc.2026, pp. 1, 3; mn-dor.inflation-adj.2026]`.
   - `mn.m1cwfc.l6`: `l4 + l5`.
3. **Child Tax Credit (`lines 7–9`):**
   - `mn.m1cwfc.l7`: `qualifying_children_under_18` (`M1DQC row 11`).
   - `mn.m1cwfc.l8`: `l7 * $1,800` (`$1,800` per child under 18) `[mn-dor.m1cwfc.2026, pp. 1, 3; mn-dor.inflation-adj.2026]`.
   - `mn.m1cwfc.l9`: `l6 + l8` (total unreduced credits).
4. **Shared Phaseout (`lines 10–15`):**
   - `mn.m1cwfc.l10`: `max(l1, l2)` (`greater of FAGI or earned income`).
   - `mn.m1cwfc.l11`: **`$38,770`** if `MFJ` (`QSS` uses `$32,680` — note statute & form state `$38,770` for *"married filing jointly"* only, *"or $32,680 for any other filing status"*) `[mn-dor.m1cwfc.2026, p. 1; mn-leg.stat-290-0661.2026]`.
   - If `l10 <= l11`: `l15 = l9`.
   - Else:
     - `l12 = l10 - l11`
     - `l13`: **`9%` (`0.09`)** if `l5 > 0` **and** `l8 == 0` (at least one older child, zero CTC children); otherwise **`12%` (`0.12`)** `[mn-dor.m1cwfc.2026, pp. 2–3]`.
     - `l14 = round(l12 * l13)`
     - `l15 = max(0, l9 - l14)`.
   - `l16`: Full-year resident skips (`l15` carries directly to `Schedule M1REF, line 2` when no 2026 advance CTC payments were received) `[mn-dor.m1cwfc.2026, p. 2]`. *(Advance CTC reconciliation `lines 19–27 -> Form M1 l14b` is out of scope if non-zero `line A` was received.)*

### 4.9 Form M1 Lines 14–26 (Tax After Credits, Payments, Refund / Balance Due)

| Node / Line | Formula / Rule | Citation |
| --- | --- | --- |
| `mn.m1.l14a` | `mn.niit.l15` (plus M1HOME/M1529/M1LS recapture if any — out of scope) | `mn-dor.m1.2026, p. 2; mn-dor.niit.2026, p. 1` |
| `mn.m1.l14b` | Repayment of advance CTC (`M1CWFC line 27`; `$0` in Tier-1 baseline) | `mn-dor.m1.2026, p. 2; mn-dor.m1-inst.2026, p. 17` |
| `mn.m1.l15` | `l13 + l14a + l14b` (**Tax before credits**) | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l16` | Nonrefundable credits (`Schedule M1C, line 19`; `$0` in Tier-1 baseline) | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l17` | `max(0, l15 - l16)` | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l18` | Nongame Wildlife Fund contribution (`$0` unless elected) | `mn-dor.m1.2026, p. 2; mn-dor.m1-inst.2026, p. 18` |
| `mn.m1.l19` | `l17 + l18` (**Total tax / liability**) | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l20` | `mn.m1w.l4` (`round(mn_withholding)`) | `mn-dor.m1.2026, p. 2; mn-dor.m1w.2026, p. 1` |
| `mn.m1.l21` | `round(mn_estimated_and_ext_payments)` | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l22` | `Schedule M1REF, line 14` (`mn.m1cwfc.l15` on `M1REF l2` in Tier 1) | `mn-dor.m1.2026, p. 2; mn-dor.m1ref.2026, p. 1` |
| `mn.m1.l23` | `l20 + l21 + l22` (**Total payments**) | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l24` | `max(0, l23 - l19)` (**Refund**) | `mn-dor.m1.2026, p. 2` |
| `mn.m1.l26` | `max(0, l19 - l23)` (**Amount you owe**) | `mn-dor.m1.2026, p. 2` |
| `mn.summary.*` | `total_tax = l19 - l18` (excluding voluntary wildlife gift) or `l19`; `payments_and_credits = l23`; `refund = l24`; `amount_owed = l26` | `mn-dor.m1.2026, p. 2` |

---

## 5. Edge Cases & Out-of-Scope Boundaries (`mn.scope`)

- **Out-of-Scope (`Unsupported`):**
  - Part-year / nonresident / Michigan or North Dakota reciprocity returns (`Schedule M1NR` / `M1M line 20`).
  - Itemized deductions (`Schedule M1SA`, now has 1% FAGI floor on charitable contributions + itemized phaseout at `$244,400`/`$122,200` and `$1,107,750`).
  - Non-zero unmodeled `M1M` items (especially new TY2026 `M1M line 7` educational assistance, `line 8` Sinai/Africa pay, `line 9` transit benefits, `line 13` non-itemizer charitable subtraction, `line 15` K-12 subtraction, `line 18` M1R senior/disabled subtraction, `line 31` M1QPEN public pension, `line 35` dental loans, `line 40` nursing wage supplement), `Schedule M1MB`, or `Schedule M1NC`.
  - `Schedule M1MT` (AMT), `Schedule M1C` (Marriage Credit `M1MA`, Long-Term Care, `M1CR` other-state credit, Student Loan Credit, etc.), `Schedule M1REF` credits beyond `M1CWFC` (`M1CD` decoupled in TY2026, `M1ED`, `M1RENT`, `M1PSC`, `M1RCR`, PTE credit), advance CTC reconciliation (`M1CWFC line A > 0`), or PTE tax AGI add-back worksheet.
- **Important Edge Cases:**
  1. **MFS and Childless/Qualifying Older Child `M1CWFC` Thresholds:** Unlike `MFS` standard deduction / dependent exemption which use half the MFJ threshold, `M1CWFC line 11` gives `$38,770` **only** to `MFJ` and `$32,680` to `Single`, `HoH`, `QSS`, and eligible separated `MFS` filers `[mn-dor.m1cwfc.2026, p. 1]`.
  2. **QSS vs MFJ on `M1CWFC line 11` vs `Standard Deduction / Exemptions / SS`:** `QSS` uses the MFJ table for Standard Deduction (`$30,600`), Standard Deduction phaseout (`$244,400`), Dependent Exemption phaseout (`$366,700`), Social Security subtraction (`$110,780`), and Tax Brackets (`$48,700/...`), **but** `M1CWFC line 11` explicitly limits `$38,770` to `married filing jointly` (`$32,680` for any other status) `[mn-dor.m1cwfc.2026, p. 1; mn-dor.m1-inst.2026, pp. 13–14]`.
  3. **Tax Table Cutoff Jump (`$86,800` -> `$90,000`):** In TY2026, taxable income from `$86,800` to `$89,999` uses the `$100` Tax Table midpoint rather than exact Schedule calculation; Schedule calculation begins at `$90,000` `[mn-dor.it-alg.2026, pp. 1–2]`.

---

## 6. Worked Examples (Python `Decimal` `ROUND_HALF_UP` Verified)

### Example 1: Single Resident Below `$90,000` (Tax Table + M1M Additions/Subtractions)
- **Inputs:** `Single`, `FAGI = $78,000`, `mn_non_mn_muni_bond_interest = $1,200` (`M1M l1`), `mn_us_bond_interest_net = $800` (`M1M l16`), `mn_withholding = $4,000`, `0` dependents.
- **Calculation:**
  - `M1 l2` (`M1M l12`) = `$1,200` -> `M1 l3` = `$79,200`
  - `M1 l4` (Std Ded) = `$15,300`; `M1 l5` = `$0`; `M1 l7` (`M1M l43`) = `$800` -> `M1 l8` = `$16,100`
  - `M1 l9` (Taxable Income) = `$79,200 - $16,100 = $63,100`
  - `M1 l10`: `$63,100 < $90,000` -> Tax Table bin `[63,100, 63,200)`, midpoint `$63,150`:
    `$1,782.085 + ($63,150 - $33,310) * 6.80% = $1,782.085 + $2,029.12 = $3,811.205 -> $3,811` (matches printed `m1-inst-26_2.pdf` Tax Table)
  - `M1 l19` = `$3,811`; `M1 l20/l23` = `$4,000` -> **`M1 l24` Refund = `$189`**.

### Example 2: MFJ High Earner (Worksheet A Std Ded Limitation + Dep Exemption Phaseout + Schedule Tax + 1% NIIT)
- **Inputs:** `MFJ`, `FAGI = $375,000` (includes `$50,000` U.S. Treasury bond interest), `dependent_count = 2`, `mn_us_bond_interest_net = $50,000` (`M1M l16` & `NIIT l3`), `federal_form_8960_l8 = $1,250,000`, `mn_withholding = $20,000`.
- **Calculation:**
  - `M1 l4` (Worksheet A, `$244,400 < $375,000 <= $1,107,750`):
    - `step2 = $93,400` (capped because `$375,000 > $337,800`), `step3 = $93,400 * 3% = $2,802`
    - `step4 = $375,000 - $337,800 = $37,200`, `step5 = $37,200 * 10% = $3,720`
    - `step6 = $6,522`, `step8 = $30,600 * 80% = $24,480`, `step9 = $6,522`
    - `M1 l4 = $30,600 - $6,522 = $24,078`
  - `M1 l5` (Dep Exemption Worksheet): `2 * $5,300 = $10,600`; `excess = $375,000 - $366,700 = $8,300`; `ceil(8,300 / 2,500) = 4` steps (`8%`); `reduction = round($10,600 * 0.08) = $848` -> `M1 l5 = $9,752`
  - `M1 l7` (`M1M l43`) = `$50,000`; `M1 l8` = `$24,078 + $9,752 + $50,000 = $83,830`
  - `M1 l9` = `$375,000 - $83,830 = $291,170`
  - `M1 l10` (`>= $90,000`, MFJ `$193,480–$337,930`): `round($12,450.49 + ($291,170 - $193,480) * 7.85%) = round($20,119.155) = $20,119`
  - `NIIT l10` = `$1,250,000 - $50,000 = $1,200,000`; `NIIT l11 = $200,000`; `NIIT l12/l15` = `$2,000` -> `M1 l14a = $2,000`
  - `M1 l15/l19` = `$22,119`; `M1 l20/l23` = `$20,000` -> **`M1 l26` Amount Owed = `$2,119`**.

### Example 3: Single Dependent Filer (Earned + Unearned Income)
- **Inputs:** `Single`, `is_dependent_of_another = true`, `FAGI = $9,200` (`earned = $8,500`, `unearned = $700`), `mn_withholding = $300`.
- **Calculation:**
  - `M1 l4` (`Worksheet for Line 4 — Dependent Standard Deduction`): `earned ($8,500) > $950` -> `step1 = $8,500 + $350 = $8,850`; `step5 = $15,300`; `M1 l4 = min($8,850, $15,300) = $8,850`
  - `M1 l5` = `$0` (dependents cannot claim exemptions)
  - `M1 l9` = `$9,200 - $8,850 = $350`
  - `M1 l10`: Tax Table bin `[300, 400)`, midpoint `$350`: `round($350 * 5.35%) = round($18.725) = $19`
  - **`M1 l24` Refund = `$300 - $19 = $281`**.

### Example 4: Head of Household with Social Security Subtraction + CTC + WFC
- **Inputs:** `HoH`, `FAGI = $58,000` (`earned = $38,000`), `federal_ss_total = $20,000`, `federal_ss_taxable = $17,000`, `dependent_count = 2` (`1` child `< 18`, `1` older child), `mn_withholding = $800`, investment income `$0`.
- **Calculation:**
  - `M1M l14` (Social Security): `FAGI ($58,000) <= $86,410` (HoH simplified threshold) -> full `$17,000` subtracted (`Alternate` also checked, yields `$4,560`, so `$17,000` wins)
  - `M1 l4` = `$23,000`; `M1 l5` = `2 * $5,300 = $10,600`; `M1 l7` = `$17,000` -> `M1 l8 = $50,600`
  - `M1 l9` = `$58,000 - $50,600 = $7,400`
  - `M1 l10`: Tax Table `[7,400, 7,500)`, midpoint `$7,450`: `round($7,450 * 5.35%) = round($398.575) = $399`
  - `Schedule M1CWFC`:
    - `l4` = `round(min($38,000, $9,690) * 4%) = $388`
    - `l5` (`1` older child) = `$1,020` -> `l6 = $1,408`
    - `l8` (`1` child `< 18`) = `$1,800` -> `l9 = $3,208`
    - `l10 = $58,000`, `l11 = $32,680` -> `l12 = $25,320`; `l13 = 12%` (child `< 18` present) -> `l14 = round($25,320 * 0.12) = $3,038`; `l15 = $3,208 - $3,038 = $170`
  - `M1 l19 = $399`; `M1 l20 = $800`, `M1 l22 = $170` -> `M1 l23 = $970` -> **`M1 l24` Refund = `$571`**.

### Example 5: Single Age 65+ with Older Qualifying Children Only (9% Phaseout Rate)
- **Inputs:** `Single`, age `66` (`age_65_plus_count = 1`), `FAGI = $45,000`, `earned = $15,000`, `dependent_count = 2` (`0` children `< 18`, `2` older children), `mn_withholding = $1,000`.
- **Calculation:**
  - `M1 l4` = `$15,300 + $2,000 = $17,300`; `M1 l5` = `2 * $5,300 = $10,600`; `M1 l9` = `$45,000 - $27,900 = $17,100`
  - `M1 l10`: Tax Table `[17,100, 17,200)`, midpoint `$17,150`: `round($17,150 * 5.35%) = round($917.525) = $918`
  - `Schedule M1CWFC`:
    - `l4 = $388`, `l5` (`2` older children) = `$2,330`, `l6 = $2,718`, `l8 = $0`, `l9 = $2,718`
    - `l10 = $45,000`, `l11 = $32,680` -> `l12 = $12,320`; `l13 = 9%` (`l5 > 0` and `l8 == 0`) -> `l14 = round($12,320 * 0.09) = round($1,108.80) = $1,109`; `l15 = $2,718 - $1,109 = $1,609`
  - `M1 l19 = $918`; `M1 l20 = $1,000`, `M1 l22 = $1,609` -> `M1 l23 = $2,609` -> **`M1 l24` Refund = `$1,691`**.

### Example 6: MFJ Ultra-High Earner Above `$1,107,750` (Worksheet B 80% Cap)
- **Inputs:** `MFJ`, `FAGI = $1,200,000`, `dependent_count = 2`, `NIIT = $0`, `mn_withholding = $100,000`.
- **Calculation:**
  - `M1 l4` (Worksheet B, `FAGI > $1,107,750`): `step1 = $30,600`, `step2 = round($30,600 * 80%) = $24,480`, `step3 = $30,600 - $24,480 = $6,120`
  - `M1 l5`: `excess = $1,200,000 - $366,700 = $833,300 > $122,500` -> `$0`
  - `M1 l9` = `$1,200,000 - $6,120 = $1,193,880`
  - `M1 l10` (`> $337,930`): `round($23,789.82 + ($1,193,880 - $337,930) * 9.85%) = round($23,789.82 + $84,311.075) = round($108,100.895) = $108,101`
  - **`M1 l26` Amount Owed = `$108,101 - $100,000 = $8,101`**.

---

## 7. TY2025 -> TY2026 Deltas

| Parameter / Rule | TY2025 | TY2026 | Source |
| --- | --- | --- | --- |
| **Brackets: Single** | `$32,570 / $106,990 / $198,630` | **`$33,310 / $109,430 / $203,150`** | `mn-dor.inflation-adj.2026` |
| **Brackets: MFJ / QSS** | `$47,620 / $189,180 / $330,410` | **`$48,700 / $193,480 / $337,930`** | `mn-dor.inflation-adj.2026` |
| **Brackets: MFS** | `$23,810 / $94,590 / $165,205` | **`$24,350 / $96,740 / $168,965`** | `mn-dor.inflation-adj.2026` |
| **Brackets: HoH** | `$40,100 / $161,130 / $264,050` | **`$41,010 / $164,800 / $270,060`** | `mn-dor.inflation-adj.2026` |
| **Tax Table Cutoff** | `< $86,800` | **`< $90,000`** | `mn-dor.it-alg.2026` |
| **Standard Deduction (Base)** | `MFJ/QSS $29,900`, `HoH $22,500`, `S/MFS $14,950` | **`MFJ/QSS $30,600`, `HoH $23,000`, `S/MFS $15,300`** | `mn-dor.inflation-adj.2026` |
| **Aged / Blind Std Ded Add-on** | `$1,600` (Married/QSS) / `$2,000` (Single/HoH) | **`$1,600` / `$2,000`** *(unchanged)* | `mn-dor.inflation-adj.2026` |
| **Dependent Std Ded Min / Add** | `$1,300` / `earned + $350` | **`$1,300` / `earned + $350`** *(unchanged)* | `mn-dor.inflation-adj.2026; mn-dor.m1-inst.2026, p. 13` |
| **Std Ded Limitation Thresholds** | `$238,950–$330,300` (`step1_cap $91,350`; MFS `$119,475–$165,150`, cap `$45,675`); 80% cap `$1,083,150` | **`$244,400–$337,800`** (`step1_cap $93,400`; MFS `$122,200–$168,900`, cap `$46,700`); 80% cap **`$1,107,750`** | `mn-dor.inflation-adj.2026; mn-dor.m1-inst.2026, p. 14` |
| **Dependent Exemption** | `$5,200`; phaseouts `$358,600 / $298,850 / $239,100 / $179,300` | **`$5,300`**; phaseouts **`$366,700 / $305,600 / $244,500 / $183,350`** | `mn-dor.inflation-adj.2026` |
| **SS Subtraction (Simplified)** | `$108,320` (MFJ/QSS) / `$84,490` (S/HoH) / `$54,160` (MFS) | **`$110,780` (MFJ/QSS) / `$86,410` (S/HoH) / `$55,390` (MFS)** | `mn-dor.inflation-adj.2026` |
| **SS Subtraction (Alternate)** | Max `$5,840/$4,560/$2,920`; threshold `$88,630/$69,250/$44,315` | *Unindexed — unchanged* | `mn-dor.inflation-adj.2026` |
| **Child Tax Credit (`M1CWFC l8`)** | `$1,750` per child `< 18` | **`$1,800`** per child `< 18` | `mn-dor.inflation-adj.2026` |
| **WFC Earned Income Cap (`l3`/`l4`)** | `4%` of `$9,480` (max `$379`) | `4%` of **`$9,690`** (max **`$388`**) | `mn-dor.inflation-adj.2026; mn-dor.m1cwfc.2026, p. 3` |
| **WFC Older Child Tiers (`l5`)** | `$1,000 / $2,270 / $2,710` | **`$1,020 / $2,330 / $2,770`** | `mn-dor.inflation-adj.2026; mn-dor.m1cwfc.2026, p. 1` |
| **CTC & WFC Phaseout (`l11`)** | `$37,910` (MFJ) / `$31,950` (Other) | **`$38,770` (MFJ) / `$32,680` (Other)** | `mn-dor.inflation-adj.2026; mn-dor.m1cwfc.2026, p. 1` |
| **M1CWFC Investment Limit** | `$11,950` | **`$12,200`** | `mn-dor.m1cwfc.2026, p. 3` |
| **Schedule M1M Line Numbers** | Additions total `l10`; SS `l12`; U.S. bonds `l14`; Subtractions total `l40` | Additions total **`l12`** (`l7`–`l9` new, `l11` M1NC); Charity **`l13`** (1% floor); SS **`l14`**; U.S. bonds **`l16`**; Subtractions total **`l43`** | `mn-dor.m1m.2026, pp. 1–2; mn-dor.form-changes.2026, pp. 7–8` |
| **MN NIIT (`Schedule NIIT`)** | `1%` over `$1,000,000` | `1%` over `$1,000,000` *(unchanged)* | `mn-dor.niit.2026, p. 1` |

---

## 8. Open Questions / Form Draft Notes

1. **`Schedule M1NC` Draft Instruction Leftover (`p. 7`):** `m1nc-26.pdf` (FINAL DRAFT `11/20/26`) still labels its Social Security worksheet `"Worksheet for Line 12 of Schedule M1M"` and references RRB on `"line 17 of Schedule M1M"` from TY2025, whereas `Schedule M1M` (`11/20/26`) and `Form M1` (`10/1/26`) moved Social Security to `M1M line 14` and RRB to `M1M line 19` `[mn-dor.m1m.2026, p. 1; mn-dor.m1nc.2026, p. 7]`.
2. **`Form M1 Instructions` MFS Schedule Typo (`p. 39`):** Page 39 prints `96,470` in the `"of the amount over—"` column for MFS `96,740–168,965`; `it-algorithm-26.pdf` p. 2 confirms the true offset is `$96,740` `[mn-dor.it-alg.2026, p. 2; mn-dor.m1-inst.2026, p. 39]`.
3. **Final non-draft PDFs:** All 2026 schedules listed in `mn-2026.toml` are the official MN-DOR `FINAL DRAFT` (`10/1/26` or `11/20/26`) and official instruction booklet `m1-inst-26_2.pdf` published as of `2026-11-26`; check for minor non-draft cleanups before release if MN-DOR republishes unwatermarked finals.

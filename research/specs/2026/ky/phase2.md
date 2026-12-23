# Kentucky Tier 2: Form 740-NP (Nonresident / Part-Year Resident), Form 740-NP-R (7-State Reciprocity) & Schedule ITC Worksheet A (Other-State Tax Credit) — TY2026

| | |
|---|---|
| Form | `ky.f740np` (`Form 740-NP` Nonresident or Part-Year Resident), `ky.f740npr` (`Form 740-NP-R` Reciprocal State Nonresident Return), `ky.sch_itc` (`Schedule ITC` Section A Line 6 `Credit for Taxes Paid to Other State` / `Worksheet A`) |
| Sources | **2026 Primary:** `ky-dor.std-deduction.2026` (`$3,360`), `ky-leg.krs141-020.2026` (`3.5%` rate), `ky-leg.hb757.2026`, `ky-leg.krs141-081.2026`<br>**Baseline Structural Reference (pending 2026 Form 740-NP release):** `ky-dor.f740.2025`, `ky-dor.f740-instructions.2025`, `ky-dor.sch-itc.2025`, `ky-dor.f740-np-instructions.2025`, `ky-dor.f740-np-r.2025` |
| Author | Antigravity, 2026-11-30 |
| Verifier | verified (independent review, 2026-11-30) |
| Scope | Tier 2 expansion of [`research/specs/2026/ky/resident.md`](resident.md): **Form 740-NP** (`Part-Year Resident` & `Nonresident` computation with full unprorated `$3,360` standard deduction, prorated personal tax credits Section B by `KY AGI / Fed AGI`, 3.5% TY2026 flat rate, and 7-state wage reciprocity with `IL, IN, MI, OH, VA, WI, WV`), plus **Schedule ITC Worksheet A** (`Credit for Taxes Paid to Other State` computed via incremental tax savings, available to Full-Year Residents and Part-Year Residents only; blocked for Nonresidents and reciprocal-state employee wages). Preserves Tier 1 gates (`ky.family_size_credit`, `ky.itemized_deductions`, `ky.local_tax`, `ky.status2_combined`, `ky.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ky.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ky-dor.f740-np-instructions.2025` p. 7 |
| `ky.nr.domicile_state` | Text | Two-letter USPS code of nonresident's domicile state (`IL, IN, MI, OH, VA, WI, WV` trigger wage reciprocity; nonresidents living `> 183` days in KY are treated as non-reciprocal statutory residents per `740-NP` p. 7) | `ky-dor.f740-np-instructions.2025` p. 7; `ky-dor.f740-np-r.2025` p. 1 |
| `ky.nr.more_than_183_days` | Bool | True if nonresident was physically present in KY `> 183` days (renders reciprocal wage exemption inapplicable per `740-NP` p. 7) | `ky-dor.f740-np-instructions.2025` p. 7 |
| `ky.f740np.ky_wages` | Money | Override for Kentucky-sourced W-2 wages (`Form 740-NP Section B Line 1 Col B`). Defaults to `$0` if `nonresident` from a reciprocal state (`IL, IN, MI, OH, VA, WI, WV`) unless `> 183` days or override supplied; else `sum_state_w2_wages("KY")` (or `us.f1040.l1z` for PY when no W-2 state codes present). | `ky-dor.f740-np-instructions.2025` pp. 7, 9 |
| `ky.f740np.ky_other_income` | Money | Override for Kentucky-sourced non-wage income net of KY-sourced federal/KY adjustments and Section B modifications (`Form 740-NP Section B Lines 2–31 Col B`; defaults `$0` for NR, reflects PY KY-period + NR KY-source net income for PY) | `ky-dor.f740-np-instructions.2025` pp. 9–12 |
| `ky.other_state_credit_claimed` | Bool | Claiming Schedule ITC Section A Line 6 Credit for Taxes Paid to Other State | `ky-dor.f740-instructions.2025` pp. 20–21; `ky-dor.f740-np-instructions.2025` pp. 16–17 |
| `ky.ostc.other_state` | Text | Other U.S. state/D.C./U.S. territory USPS code (`KRS 141.070(3)`; `IL, IN, MI, OH, VA, WI, WV` wage income barred under reciprocity) | `ky-dor.f740-np-instructions.2025` pp. 7, 16 |
| `ky.ostc.qualifying_income` | Money | Income reported to the other state and included in Kentucky taxable income (`Worksheet A Line 4`, capped at KY taxable income `Line 1`) | `ky-dor.f740-instructions.2025` p. 21 Worksheet A; `ky-dor.f740-np-instructions.2025` p. 17 |
| `ky.ostc.tax_paid` | Money | Tax paid to the other state on income claimed on Kentucky return (`Worksheet A Line 11`) | `ky-dor.f740-instructions.2025` p. 21 Worksheet A; `ky-dor.f740-np-instructions.2025` p. 17 |
| `ky.ostc.non_wage_income` | Bool | True if KY resident's income from a reciprocal state (`IL, IN, MI, OH, VA, WI, WV`) is non-wage income (business/rental/gambling) eligible for Schedule ITC Worksheet A despite wage reciprocity | `ky-dor.f740-np-instructions.2025` p. 7 |

## Lines

### 1. Nonresident / Part-Year Calculation (`Form 740-NP`) & Reciprocity

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ky.f740np.ky_agi` | Kentucky Adjusted Gross Income (`Form 740-NP Line 9`) | For PY/NR: `round_dollars(effective_ky_wages + ky.f740np.ky_other_income)` where reciprocal nonresidents (`IL/IN/MI/OH/VA/WI/WV` and `!ky.nr.more_than_183_days`) automatically have `sum_state_w2_wages("KY")` excluded (`$0`). For FY: `ky.f740.l9`. | dollars | `ky-dor.f740-np-instructions.2025` pp. 7, 11 |
| `ky.f740np.pct` | Percentage of KY AGI to Federal AGI (`Form 740-NP Line 7` / `Sec B Line 34`) | For PY/NR: `0.0000` if `ky.f740np.ky_agi <= 0`, `1.0000` if `ky.f740np.ky_agi >= us_agi` (including `us_agi <= 0 < ky.f740np.ky_agi`), else `round_4(ky.f740np.ky_agi / us_agi)` (`1.0000` for FY). | 4 dec (`0.0000`–`1.0000`) | `ky-dor.f740-np-instructions.2025` p. 11 Line 7 |
| `ky.f740.l9` | Kentucky Adjusted Gross Income | Full-year: everywhere FAGI + Sch M additions - Sch M subtractions. PY/NR: `ky.f740np.ky_agi`. | dollars | `ky-dor.f740.2025` Line 9; `ky-dor.f740-np-instructions.2025` p. 11 Line 9 |
| `ky.f740.l10` | Standard deduction (`Form 740 Line 10` / `Form 740-NP Line 10`) | `$3,360` (**never prorated** for Part-Year Residents or Nonresidents per `740-NP` instructions: *"you may elect to take a standard deduction of [$3,360] and it does not have to be prorated"*) | dollars | `ky-dor.std-deduction.2026`; `ky-dor.f740-np-instructions.2025` p. 11 Line 10, p. 21 |
| `ky.f740.l11` | Kentucky Taxable Income (`Form 740 L11` / `740-NP L13`) | `max(0, ky.f740.l9 - ky.f740.l10)` | dollars | `ky-dor.f740.2025` Line 11; `ky-dor.f740-np-instructions.2025` p. 11 Line 13 |
| `ky.f740.l12` | Income tax (`3.5%`) | `round_dollars(ky.f740.l11 * 3.5%)` | dollars | `ky-leg.krs141-020.2026`; `ky-dor.f740-np-instructions.2025` p. 11 Line 14 |
| `ky.f740.l17` | Personal tax credits (`Schedule ITC Sec B` after `Line 7` %) | Resident: `base_ptc`. PY/NR: `round_dollars(base_ptc * ky.f740np.pct)` (`$40` age 65+ / `$40` blind / `$20` KY National Guard). | dollars | `ky-dor.f740-np-instructions.2025` p. 12 Line 17–18 |

### 2. Credit for Taxes Paid to Other State (`Schedule ITC Worksheet A`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ky.ostc.ws.l1` | KY taxable income (`Worksheet A Line 1`) | `ky.f740.l11` | dollars | `ky-dor.f740-instructions.2025` p. 21 Line 1 |
| `ky.ostc.ws.l4` | Qualifying income taxed by other state (`Worksheet A Line 4`) | Eligible `min(max(0, ky.ostc.qualifying_income), ky.ostc.ws.l1)` (`$0` if NR, no-tax state, or reciprocal state without `non_wage_income`) | dollars | `ky-dor.f740-instructions.2025` p. 21 Line 4 |
| `ky.ostc.ws.l7` | KY taxable income if other state's income is ignored (`Worksheet A Line 7`) | `max(0, ky.ostc.ws.l1 - ky.ostc.ws.l4)` | dollars | `ky-dor.f740-instructions.2025` p. 21 Lines 5–7 |
| `ky.ostc.ws.l8` | KY tax without other state's income (`Worksheet A Line 8`) | `round_dollars(ky.ostc.ws.l7 * 3.5%)` | dollars | `ky-dor.f740-instructions.2025` p. 21 Line 8 |
| `ky.ostc.ws.l9` | KY tax with other state's income (`Worksheet A Line 9`) | `ky.f740.l12` | dollars | `ky-dor.f740-instructions.2025` p. 21 Line 9 |
| `ky.ostc.ws.l10` | KY tax savings (`Worksheet A Line 10`) | `max(0, ky.ostc.ws.l9 - ky.ostc.ws.l8)` | dollars | `ky-dor.f740-instructions.2025` p. 21 Line 10 |
| `ky.ostc.ws.l12` | Credit for taxes paid to other state (`Worksheet A Line 12`) | `min(ky.ostc.ws.l10, max(0, ky.ostc.tax_paid))` (`$0` for Nonresidents) | dollars | `ky-dor.f740-instructions.2025` p. 21 Line 12 |
| `ky.f740.l15` | Nonrefundable Schedule ITC Section A credits | `ky.ostc.ws.l12` (reduces `ky.f740.l16 = max(0, l12 - l15)` -> `l18` -> `l26` -> `ky.summary.total_tax`) | dollars | `ky-dor.f740.2025` Lines 15–16; `ky-dor.f740-np-instructions.2025` p. 11 Line 15 |

## Conditions and edge cases

1. **Unprorated Standard Deduction on Form 740-NP (`ky-dor.f740-np-instructions.2025` pp. 11, 21):**
   - Unlike itemized deductions (which are multiplied by `Line 7`) and Section B Personal Tax Credits (`Line 18 = Line 17 * Line 7`), Kentucky Form 740-NP expressly grants nonresidents and part-year residents the **full `$3,360` standard deduction** without proration (`$3,270` in 2025 -> `$3,360` in 2026 per `ky-dor.std-deduction.2026`).
2. **7-State Wage Reciprocity (`ky-dor.f740-np-r.2025` pp. 1–2; `ky-dor.f740-np-instructions.2025` p. 7):**
   - Kentucky has reciprocal agreements with **7 states**: `IL`, `IN`, `MI`, `OH`, `VA`, `WI`, and `WV`. (Statutory conditions on `740-NP` p. 7 / `740-NP-R` p. 2: VA requires daily commuting; OH excludes wages paid by an S corporation to a 20%+ direct/indirect shareholder-employee — supply `ky.f740np.ky_wages` override when those exceptions apply.)
   - Full-year nonresidents domiciled in one of those 7 states (and present in KY `<= 183` days) are **exempt from Kentucky income tax on KY wages** (`ky.f740np.ky_agi` excludes KY W-2 wages so tax = `$0` and withholding is refunded on `Form 740-NP-R`).
   - Reciprocity **bars** KY residents/part-year residents from claiming `Schedule ITC Worksheet A` OSTC on wages earned in `IL, IN, MI, OH, VA, WI, WV` (`Error` diagnostic + `$0` credit unless `ky.ostc.non_wage_income = true`). Under `KRS 141.070(3)`, qualifying jurisdictions include other U.S. states, D.C., Puerto Rico, and U.S. territories/possessions (excluding foreign countries and local/city occupational taxes).
3. **Nonresident OSTC Exclusion (`ky-dor.f740-np-instructions.2025` p. 17):**
   - *"Worksheet A: Kentucky residents/part-year residents only."* Nonresidents claiming `ky.other_state_credit_claimed = true` receive an `Error` diagnostic and `$0` credit.
4. **Preserved Tier 1 Scope Gates:** `ky.family_size_credit` (`<= $45,000` MGI check), `ky.itemized_deductions`, `ky.local_tax`, `ky.status2_combined`, and `ky.unsupported.*` remain active.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `3.5%` flat rate and `$3,360` standard deduction):

| Scenario | Inputs | Expected |
|---|---|---|
| **KY Nonresident (zero KY source)** | Single, `ky.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ky.f740.l9 = 0`, `ky.f740np.pct = 0.0000`, `ky.f740.l11 = 0`, `ky.f740.l12 = 0`, `ky.summary.total_tax = 0` |
| **KY Nonresident (`OH` Reciprocity Exemption)** | Single, `ky.residency = "nonresident"`, `ky.nr.domicile_state = "OH"`, KY W-2 `$60,000` (`box15="KY"`, `$2,400` WH) | `ky.f740np.ky_agi = 0`, `ky.f740.l12 = 0`, `ky.summary.total_tax = 0`, `ky.summary.refund_or_owed = 2400` |
| **KY Part-Year Resident (`$40k` KY + `$60k` out-of-state)** | Single, `ky.residency = "part_year_resident"`, KY W-2 `$40,000` + TN W-2 `$60,000` | `ky.f740.l9 = 40000`, `ky.f740np.pct = 0.4000`, `ky.f740.l10 = 3360`, `ky.f740.l11 = 36640`, `ky.f740.l12 = 1282`, `ky.summary.total_tax = 1282` |
| **KY Resident Schedule ITC Worksheet A (`NY` `$40k`, `$3k` paid)** | Single, `ky.residency = "full_year_resident"`, KY W-2 `$60,000` + NY W-2 `$40,000`, `ky.other_state_credit_claimed = true`, `ky.ostc.other_state = "NY"`, `ky.ostc.qualifying_income = 40000`, `ky.ostc.tax_paid = 3000` | `ky.f740.l11 = 96640`, `ky.f740.l12 = 3382`, `ky.ostc.ws.l7 = 56640`, `ky.ostc.ws.l8 = 1982`, `ky.ostc.ws.l10 = 1400`, `ky.f740.l15 = 1400`, `ky.summary.total_tax = 1982` |

## Verification log

- **2026-11-30 (Independent two-person review):**
  - Cross-checked cached PDFs directly via `pymupdf`: `ky-dor.f740-np-instructions.2025.pdf` (printed pp. 7, 11–13, 16–17, 21 [PDF pp. 9, 13–15, 18–19, 23]: 183-day statutory residency, 7-state reciprocity & VA/OH rules, Line 7/9/10/13/14/15/17–18, unprorated standard deduction, Worksheet A), `ky-dor.f740-np-r.2025.pdf` (pp. 1–2), `ky-dor.f740-instructions.2025.pdf` (printed pp. 20–21 [PDF pp. 22–23]: Line 6 OSTC, KRS 141.070(3) territory inclusion, Worksheet A), and `ky-dor.f740.2025.pdf` (p. 1 Lines 5–19).
  - Corrected printed page citations across `ky/phase2.md` (distinguishing printed booklet pages from PDF page offsets), aligned `ky.mfs_combined` -> `ky.status2_combined` to match `crates/t4a-states-2026/src/ky.rs`, clarified `ky.f740np.pct` handling when `us_agi <= 0 < ky_agi`, and added VA daily-commute / OH 20% S-corp shareholder notes.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`, TY2026 `3.5%` rate & `$3,360` std deduction): NR zero KY `total_tax = $0`; NR OH reciprocity `total_tax = $0`, `refund_or_owed = $2,400`; PY `$40k/$100k` (`pct = 0.4000`, `l10 = $3,360`, `l11 = $36,640`, `l12 = $1,282`); FY Sch ITC Worksheet A `$40k` NY (`l11 = $96,640`, `l12 = $3,382`, `ws.l7 = $56,640`, `ws.l8 = $1,982`, `ws.l10 = $1,400`, `l15 = $1,400`, `total_tax = $1,982`). Exact match.

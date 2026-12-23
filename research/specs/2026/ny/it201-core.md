# New York Form IT-201 Core Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `it201` (core NYS resident return, NYC resident tax/school credits, and Yonkers resident surcharge; `StateSummaryConfig` keys: `ny.summary.total_tax`, `ny.summary.refund_or_owed`, `ny.summary.agi`; primary form ID `ny.it201`) |
| Sources | **2026 Primary:** `nys.it2105i.2026`, `nys.nys50-nys.2026`, `nys.nys50-nyc.2026`, `nys.nys50-y.2026`<br>**Structural / Unchanged-Baseline Forms (2025 NYS-DTF forms/instructions & statutory Tax Law pending final 2026 IT-201 releases):** `nys.it201i.2025`, `nys.blank.it201.2025`, `NY Tax Law §§ 606(b), 612, 614, 616`<br>**Federal Cross-References:** `research/specs/2026/us/f1040-core.md` |
| Author | Antigravity (Subagent), 2026-11-23 |
| Verifier | verified (independent review, 2026-11-23) |
| Scope | Full-year New York State resident Form IT-201 monetary core (`ny.residency = "full_year_resident"`) using standard deduction, including NYS 2026 statutory rate schedules and Tax Computation Worksheets 1–16 (`nys.it2105i.2026`), statutory NYS Household Credit, full-year NYC resident tax and NYC School Tax Credits (fixed & rate-reduction), and full-year Yonkers resident surcharge (`16.75%`). Explicitly `Unsupported` boundaries listed below. Identity, bank, and signature fields are outside computation. |

---

## Release & Pre-Filing Readiness Note (Tax Year 2026)

1. **Primary TY2026 Authority Coverage:** All TY2026 NYS standard deductions, `$1,000` dependent exemptions, **2026 NYS personal income tax rate schedules** (reflecting Chapter 59 of the Laws of 2025, Part A rate reductions confirmed in `nys.nys50-nys.2026`, p. 3), **2026 Tax Computation Worksheets 1–16** (`NYAGI > $107,650`), NYC resident tax rate schedules, NYC School Tax Credits (`$63/$125` fixed and rate-reduction), Yonkers resident surcharge (`16.75%`), and 2026 MCTMT `$150,000` zone thresholds are verified directly from cached TY2026 NYS-DTF documents (`nys.it2105i.2026`, `nys.nys50-nys.2026`, `nys.nys50-nyc.2026`, `nys.nys50-y.2026`).
2. **Pre-Release NYS Form Handling:** Final 2026 `Form IT-201`, `IT-201-I` (including the printed `< $65,000` NYS/NYC `$50`-band Tax Tables and Household Credit Tables 1–6), and 2026 blank fillable PDFs are not yet published in `research/cache/`. Accordingly:
   - **Taxable Income `< $65,000` (`ny.it201.l39` & `ny.it201.l47a`):** Computed directly from the exact published **2026 NYS Tax Rate Schedules** and **2026 NYC Tax Rate Schedules** (`nys.it2105i.2026`, p. 10), emitting a **non-blocking `Info` diagnostic** whenever `$0 < taxable_income < $65,000` (and `NYAGI <= $107,650` for NYS) noting that final printed `$50`-interval Tax Table cells in `IT-201-I (2026)` may differ by ~$1–$2.
   - **NYS/NYC Household Credit (`ny.it201.l40`, `ny.it201.l48`):** `nys.it2105i.2026` (p. 8) references both credits as active for 2026 without printing the statutory tables. Unindexed statutory `Tax Law § 606(b)` / `IT-201-I (2025)` tables are used with a **non-blocking `Info` diagnostic** whenever `l40 > $0` or `l48 > $0`, pending `IT-201-I (2026)` confirmation.
   - **Paper PDF Export:** Gated off (`Unsupported` for NY PDF generation) until final 2026 NYS blank PDFs ship.
3. **Whole-Dollar Arithmetic & Rounding:** Computations use `t4a_money::Money` / `Rate` / exact `Decimal` (`clippy::float_arithmetic` denied). Dollar amounts at form line boundaries round to whole dollars (`ROUND_HALF_UP`); worksheet division by `$50,000` rounds to **4 decimal places** (`ROUND_HALF_UP`) per `nys.it2105i.2026` pp. 3–6.

---

## Inputs

All facts are evaluated as of `tax_year = 2026` (`year_end = 2026-12-31`):

### Residency, Filing Status, Household & Locality Facts
- `ny.residency`: `"full_year_resident"` (`"part_year_resident"` / `"nonresident"` -> `Unsupported`, Form IT-203).
- `ny.filing_status` (defaults to `us.filing_status`): `"single" | "mfj" | "mfs" | "hoh" | "qss"`.
- `ny.item_a_joint_exception`: `"none"` (any exception -> `Unsupported`).
- `us.taxpayer.can_be_claimed_as_dependent`: Boolean (Item C; controls `$3,100` dependent single standard deduction and `$0` household/school credits).
- `ny.it201.item_h.count` (from `us.dependents.count`): Integer (`$1,000` per dependent).
- `ny.deduction_choice`: `"standard"` (`"itemized"` / Form IT-196 -> `Unsupported`).
- `ny.county`, `ny.school_district.name`, `ny.school_district.code`: Strings.
- **NYC & Yonkers Locality Facts:**
  - `ny.nyc_resident` / `ny.nyc.full_year_resident`, `ny.nyc.months_lived_taxpayer`, `ny.nyc.months_lived_spouse`, `ny.nyc.living_quarters`, `ny.nyc.days_spent` (`"part_year"` or mixed-spouse residency -> `Unsupported`).
  - `ny.yonkers.full_year_resident`, `ny.yonkers.months_lived_taxpayer`, `ny.yonkers.months_lived_spouse`, `ny.yonkers.living_quarters`, `ny.yonkers.worked_in_yonkers` (part-year Yonkers or Form Y-203 nonresident -> `Unsupported`).
- `ny.mfs_spouse_federal_agi`, `ny.mfs_spouse_dependents_count`: For MFS Household Credit (Tables 3 & 6).

### Federal Facts & Source Documents Consumed
- `us.f1040.{l1z,l2b,l3b,l4b,l5b,l6b,l7a}`, `us.sch1.{l1,l2a,l3,l4,l5,l6,l7,l9,l26}`, `us.f1040.l11b`: Form IT-201 Lines 1–19 (`ny.it201.l19 = us.f1040.l11b`).
- **Federal Below-AGI Deductions Ignored (`§ 170(p)`, Schedule 1-A, `§ 199A` QBID):** Because Form IT-201 Line 19 starts at federal AGI (`us.f1040.l11b`; `nys.it2105i.2026`, p. 2 Line 1), `us.f1040.charity_non_itemizer`, `us.sch1a.l38`, and `us.f1040.l13a` do **not** reduce NYAGI or NYS taxable income.
- **Withholding (`ny.it201.l72`, `l73`, `l74`):**
  - `l72` (NYS): Sums `"NY"` (case-insensitive) across `us.w2.*.box17` (`box15`), `us.1099-r.*.box14` (`box15`), `us.1099-g.*.box11` (`box10a`), `us.w2g.*.box15` (`box13`), plus `ny.withholding.{taxpayer,spouse}`. Missing state code with non-zero withholding emits `Unsupported`.
  - `l73` (NYC): Sums `"NYC"` / `"NEW YORK CITY"` local withholding across `us.w2.*.box19` (`box20`), `us.1099-r.*.box17` (`box18`), `us.1099-g.*.box12` (`box13`), `us.w2g.*.box17` (`box18`).
  - `l74` (Yonkers): Sums `"YONKERS"` / `"YNK"` local withholding across the same local boxes.
- `us.w2.*.box14*` (`414(h)` identifier) / `ny.public_employee_414h`: Public employee 414(h) contributions (`-> ny.it201.l21`).
- `us.1099-int.*.box3` / `ny.us_obligation_interest`: U.S. government bond interest (`-> ny.it201.l28`).

### New York Modification, Tax & Payment Inputs
- `ny.bond_interest_non_ny`, `ny.nys_529_nonqualified_withdrawal`, `ny.529_total_contributions`, `ny.529_prior_subtractions`, `ny.529_prior_additions`.
- `ny.state_local_tax_refund_in_fed_agi`, `ny.pension_nys_govt`, `ny.pension_exclusion_taxpayer`, `ny.pension_exclusion_spouse`, `ny.beneficiary_pension_exclusion`, `ny.nys_529_contributions`, `ny.529_qualified_earnings_in_fed_agi`.
- `ny.sales_use_tax` (mandatory `>= $0`), `ny.estimated_payments_made`, `ny.prior_year_overpayment_applied`, `ny.extension_payment_it370`, `ny.refund.apply_to_2026_estimated_tax`.

---

## Lines

### 1. TY2026 NYS Parameters, Rate Schedules & Recapture Worksheets

#### 1A. Standard Deduction (`nys.it2105i.2026`, p. 2) & Dependent Exemption (pp. 3, 9)
| Filing Status | Condition | Standard Deduction (`ny.it201.l34`) |
| :--- | :--- | :--- |
| `single` | Dependent on another return (`Item C = Yes`) | **`$3,100`** |
| `single` | Not a dependent (`Item C = No`) | **`$8,000`** |
| `mfj` / `qss` | Any | **`$16,050`** |
| `mfs` | Any | **`$8,000`** |
| `hoh` | With qualifying person | **`$11,200`** |

- **Dependent Exemption (`ny.it201.l36`):** **`$1,000`** $\times$ `ny.it201.item_h.count` (`nys.it2105i.2026`, p. 3, p. 9 Line 4). No personal exemption for taxpayer or spouse.

#### 1B. 2026 NYS Tax Rate Schedules (`nys.it2105i.2026`, p. 10; Chapter 59 of the Laws of 2025, `nys.nys50-nys.2026`, p. 3)
Notice the TY2026 statutory rate reductions on the first five brackets (`4.00% -> 3.90%`, `4.50% -> 4.40%`, `5.25% -> 5.15%`, `5.50% -> 5.40%`, `6.00% -> 5.90%`). Each printed base tax equals the prior bracket's base plus width $\times$ rate rounded step-by-step to whole dollars:

**Married Filing Jointly & Qualifying Surviving Spouse (`mfj`, `qss`):**
| Over | But Not Over | Base Tax | Marginal Rate |
| :--- | :--- | :--- | :--- |
| `$0` | `$17,150` | `$0` | `3.90%` |
| `$17,150` | `$23,600` | `$669` | `4.40%` |
| `$23,600` | `$27,900` | `$953` | `5.15%` |
| `$27,900` | `$161,550` | `$1,174` | `5.40%` |
| `$161,550` | `$323,200` | `$8,391` | `5.90%` |
| `$323,200` | `$2,155,350` | `$17,928` | `6.85%` |
| `$2,155,350` | `$5,000,000` | `$143,430` | `9.65%` |
| `$5,000,000` | `$25,000,000` | `$417,939` | `10.30%` |
| `$25,000,000` | `& over` | `$2,477,939` | `10.90%` |

**Single & Married Filing Separately (`single`, `mfs`):**
| Over | But Not Over | Base Tax | Marginal Rate |
| :--- | :--- | :--- | :--- |
| `$0` | `$8,500` | `$0` | `3.90%` |
| `$8,500` | `$11,700` | `$332` | `4.40%` |
| `$11,700` | `$13,900` | `$473` | `5.15%` |
| `$13,900` | `$80,650` | `$586` | `5.40%` |
| `$80,650` | `$215,400` | `$4,191` | `5.90%` |
| `$215,400` | `$1,077,550` | `$12,141` | `6.85%` |
| `$1,077,550` | `$5,000,000` | `$71,198` | `9.65%` |
| `$5,000,000` | `$25,000,000` | `$449,714` | `10.30%` |
| `$25,000,000` | `& over` | `$2,509,714` | `10.90%` |

**Head of Household (`hoh`):**
| Over | But Not Over | Base Tax | Marginal Rate |
| :--- | :--- | :--- | :--- |
| `$0` | `$12,800` | `$0` | `3.90%` |
| `$12,800` | `$17,650` | `$499` | `4.40%` |
| `$17,650` | `$20,900` | `$712` | `5.15%` |
| `$20,900` | `$107,650` | `$879` | `5.40%` |
| `$107,650` | `$269,300` | `$5,564` | `5.90%` |
| `$269,300` | `$1,616,450` | `$15,101` | `6.85%` |
| `$1,616,450` | `$5,000,000` | `$107,381` | `9.65%` |
| `$5,000,000` | `$25,000,000` | `$433,894` | `10.30%` |
| `$25,000,000` | `& over` | `$2,493,894` | `10.90%` |

*(Note: `nys.nys50-nys.2026` pp. 17, 19, 22 are employer payroll withholding schedules with baked-in recapture cushions and Method III rates `10.45%–11.70%`; `nys.it2105i.2026` p. 10 publishes the statutory personal income tax rate schedules above.)*

#### 1C. 2026 NYS Tax Computation Worksheets 1–16 (`NYAGI > $107,650`; `nys.it2105i.2026`, pp. 3–7)
When `NYAGI <= $107,650`, apply the Rate Schedule above directly (emitting `Info` if `0 < l38 < $65,000`). When `NYAGI > $107,650`, apply the 2026 recapture worksheet matching `(status, NYAGI, TI)`:
- **Flat-top worksheets (`NYAGI > $25,000,000`, WS 6, 11, 16):** `round(TI * 10.9%)`.
- **Entry recapture worksheets (`NYAGI > $107,650` and `TI <= tier_cap`, WS 1, 7, 12):**
  - `WS 1 (MFJ/QSS, TI <= $161,550)`: `flat_rate = 5.40%` (stop at `NYAGI >= $157,650`).
  - `WS 7 (Single/MFS, TI <= $215,400)`: `flat_rate = 5.90%` (stop at `NYAGI >= $157,650`).
  - `WS 12 (HOH, TI <= $269,300)`: `flat_rate = 5.90%` (stop at `NYAGI >= $157,650`).
  - Formula: `l3 = TI * flat_rate`; if `NYAGI >= $157,650`, `round(l3)`; else `l4 = schedule_tax(TI)`, `ratio = round4((NYAGI - $107,650) / $50,000)`, `round(l4 + (l3 - l4) * ratio)`.
- **Upper recapture worksheets (WS 2–5, 8–10, 13–15):** `ratio = round4(min(NYAGI - phase_in_base, $50,000) / $50,000)`, `Tax = round(schedule_tax(TI) + recapture_base + incremental_benefit * ratio)`:

| Worksheet | Status | NYAGI Range | TI Range | Phase-In Base | Recapture Base | Incremental Benefit | Source |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **WS 2** | MFJ/QSS | `($161,550, $25M]` | `($161,550, $323,200]` | `$161,550` | **`$333`** | **`$807`** | `nys.it2105i.2026`, p. 3 |
| **WS 3** | MFJ/QSS | `($323,200, $25M]` | `($323,200, $2,155,350]` | `$323,200` | **`$1,140`** | **`$3,071`** | `nys.it2105i.2026`, p. 3 |
| **WS 4** | MFJ/QSS | `($2,155,350, $25M]` | `($2,155,350, $5,000,000]` | `$2,155,350` | **`$4,211`** | **`$60,350`** | `nys.it2105i.2026`, p. 3 |
| **WS 5** | MFJ/QSS | `($5,000,000, $25M]` | `> $5,000,000` | `$5,000,000` | **`$64,561`** | **`$32,500`** | `nys.it2105i.2026`, p. 4 |
| **WS 8** | Single/MFS | `($215,400, $25M]` | `($215,400, $1,077,550]` | `$215,400` | **`$567`** | **`$2,047`** | `nys.it2105i.2026`, p. 4 |
| **WS 9** | Single/MFS | `($1,077,550, $25M]` | `($1,077,550, $5,000,000]` | `$1,077,550` | **`$2,614`** | **`$30,172`** | `nys.it2105i.2026`, p. 5 |
| **WS 10** | Single/MFS | `($5,000,000, $25M]` | `> $5,000,000` | `$5,000,000` | **`$32,786`** | **`$32,500`** | `nys.it2105i.2026`, p. 5 |
| **WS 13** | HOH | `($269,300, $25M]` | `($269,300, $1,616,450]` | `$269,300` | **`$787`** | **`$2,559`** | `nys.it2105i.2026`, p. 6 |
| **WS 14** | HOH | `($1,616,450, $25M]` | `($1,616,450, $5,000,000]` | `$1,616,450` | **`$3,346`** | **`$45,260`** | `nys.it2105i.2026`, p. 6 |
| **WS 15** | HOH | `($5,000,000, $25M]` | `> $5,000,000` | `$5,000,000` | **`$48,606`** | **`$32,500`** | `nys.it2105i.2026`, p. 6 |

*(Note: When `NYAGI > threshold_next` but `TI <= threshold_this`, NY uses the worksheet matching `TI`'s bracket, e.g., `NYAGI = $185,000` and `TI = $150,000` MFJ uses WS 1 at stop rate `5.40%`.)*

#### 1D. NYS Household Credit (`ny.it201.l40`, `NY Tax Law § 606(b)`, `nys.it2105i.2026`, p. 8)
Zero if `Item C = Yes`. Otherwise lookup by federal AGI (`ny.it201.l19`; combined spouse FAGI for MFS) using statutory `Tax Law § 606(b)` tables (`IT-201-I (2025) pp. 12–13`), emitting a non-blocking `Info` note when `l40 > $0` pending `IT-201-I (2026)`:
- **Table 1 (`single`):** `<= $5k: $75`; `<= $6k: $60`; `<= $7k: $50`; `<= $20k: $45`; `<= $25k: $40`; `<= $28k: $20`; `> $28k: $0`.
- **Table 2 (`mfj`, `hoh`, `qss`, 1..7+ indiv, `indiv = deps + 1 [+1 if mfj]`):** `<= $5k: $90 + $15*(k-1)`; `<= $6k: $75 + $15*(k-1)`; `<= $7k: $65 + $15*(k-1)`; `<= $20k: $60 + $15*(k-1)`; `<= $22k: $60 + $10*(k-1)`; `<= $25k: $50 + $10*(k-1)`; `<= $28k: $40 + $5*(k-1)`; `<= $32k: $20 + $5*(k-1)`; `> $32k: $0`.
- **Table 3 (`mfs`):** Half of Table 2 amounts rounded up to whole dollars (`$45/$53/$60.. +$8` at `<= $5k`, etc., on combined FAGI and combined individuals `<= $32k`).

#### 1E. NYC Resident Tax, NYC School Tax Credits & Yonkers Resident Surcharge (`nys.it2105i.2026`, pp. 8, 10; `nys.nys50-y.2026`)
- **NYC Resident Tax (`ny.it201.l47a`, `nys.it2105i.2026`, p. 10; unchanged from 2025):** On `ny.it201.l47 = ny.it201.l38` (emitting `Info` if `0 < l47 < $65,000` pending printed NYC Tax Table):
  - **Single/MFS:** `3.078%` to `$12,000`; `$369 + 3.762%` over `$12,000` to `$25,000`; `$858 + 3.819%` over `$25,000` to `$50,000`; `$1,813 + 3.876%` over `$50,000`.
  - **MFJ/QSS:** `3.078%` to `$21,600`; `$665 + 3.762%` over `$21,600` to `$45,000`; `$1,545 + 3.819%` over `$45,000` to `$90,000`; `$3,264 + 3.876%` over `$90,000`.
  - **HOH:** `3.078%` to `$14,400`; `$443 + 3.762%` over `$14,400` to `$30,000`; `$1,030 + 3.819%` over `$30,000` to `$60,000`; `$2,176 + 3.876%` over `$60,000`.
  *(Note: `nys.nys50-nyc.2026` uses higher employer withholding tables `2.05%–4.25%` without credits; `nys.it2105i.2026` p. 10 gives the statutory personal income tax rate schedules.)*
- **NYC Household Credit (`ny.it201.l48`):** Zero if `Item C = Yes`; otherwise statutory `IT-201-I (2025) p. 14` Tables 4–6 (`<= $12,500` Single `$15/$10`; `<= $22,500` MFJ/HOH/QSS `$30/$25/$15/$10` per indiv), with `Info` note if `> $0`.
- **NYC School Tax Credit — Fixed (`ny.it201.l69`, `nys.it2105i.2026`, p. 8):** Full-year NYC resident, `Item C = No`, and `ny.it201.l19 - ny.it201.l9 <= $250,000`: **`$63`** (Single/MFS/HOH) or **`$125`** (MFJ/QSS); else `$0`.
- **NYC School Tax Credit — Rate Reduction (`ny.it201.l69a`, `nys.it2105i.2026`, p. 8):** Full-year NYC resident, `Item C = No`, and income `<= $500,000` (`ny.it201.l19 - ny.it201.l9 <= $500,000` per `IT-201-I (2025)`):
  - Single/MFS: `0.171% * l47` (`<= $12,000`); `$21 + 0.228% * (l47 - $12,000)` (`$12,000 < l47 <= $500,000`).
  - MFJ/QSS: `0.171% * l47` (`<= $21,600`); `$37 + 0.228% * (l47 - $21,600)` (`$21,600 < l47 <= $500,000`).
  - HOH: `0.171% * l47` (`<= $14,400`); `$25 + 0.228% * (l47 - $14,400)` (`$14,400 < l47 <= $500,000`).
- **Yonkers Resident Surcharge (`ny.it201.l55`, `nys.it2105i.2026`, p. 8 Line 22a; `nys.nys50-y.2026`):** For full-year Yonkers residents (`months_lived_taxpayer == 12`, and `spouse == 12` if MFJ), **`16.75%` (`0.1675`)** of `max(0, ny.it201.l46 - l63 - l64 - l65 - l66 - l67 - l68 - l69 - l69a - l71)` (rounded to whole dollars).

---

### 2. Form IT-201 Core Line Flow (`ny.it201.*` & `ny.summary.*`)

| Line ID | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- |
| `ny.it201.l1` .. `l18` | Transfers from `us.f1040` / `us.sch1` (`l1 = us.f1040.l1z`, ..., `l15 = us.f1040.l6b`, `l17 = sum(l1..l11, l13..l16)`, `l18 = us.sch1.l26`) | whole dollars | `IT-201-I (2025)`, p. 7 |
| `ny.it201.l19` | Federal AGI = `us.f1040.l11b` (or `l17 - l18`) | whole dollars | `nys.it2105i.2026`, p. 2 |
| `ny.it201.l20` .. `l24` | Additions: `l20 = ny.bond_interest_non_ny`; `l21 = 414(h)`; `l22 = NY 529 nonqual`; `l23` IT-225 (`> $0` -> `Unsupported`); `l24 = l19 + sum(l20..l23)` | whole dollars | `IT-201-I (2025)`, pp. 7–8 |
| `ny.it201.l25` .. `l33` | Subtractions: `l25 = l4 + state_local_tax_refund_in_fed_agi`; `l26 = pension_nys_govt`; **`l27 = l15`** (`§ 612(c)(3-c)` SS); `l28 = US govt bond interest`; **`l29 = min(l9 + l10 - l26, min(tp, $20k) + min(sp, $20k) + min(ben, $20k))`** (`§ 612(c)(3-a)`); `l30 = min(529_contrib, $5k/$10k MFJ) + 529_qual_earn`; `l31` IT-225 (`> $0` -> `Unsupported`); `l32 = sum(l25..l31)`; **`l33 = l24 - l32` (NYAGI)** | whole dollars | `IT-201-I (2025)`, pp. 8–10; `NY Tax Law § 612` |
| `ny.it201.l34` .. `l38` | `l34 = std_ded` (`$3,100/$8,000/$16,050/$11,200`); `l35 = max(0, l33 - l34)`; `l36 = item_h.count * $1,000`; `l37 = l38 = max(0, l35 - l36)` | whole dollars | `nys.it2105i.2026`, pp. 2–3, 9 |
| `ny.it201.l39` .. `l46` | `l39 = nys_tax(status, l33, l38)`; `l40 = nys_household_credit`; `l41, l42` (`Unsupported` if non-zero); `l43 = l40 + l41 + l42`; `l44 = max(0, l39 - l43)`; `l45` (`Unsupported` if non-zero); `l46 = l44 + l45` | whole dollars | `nys.it2105i.2026`, pp. 3–10 |
| `ny.it201.l47` .. `l58` | NYC (`l47 = l38`, `l47a`, `l48`, `l49 = max(0, l47a - l48)`, `l52 = l49`, `l54 = l52`); Yonkers resident (`l55 = round(0.1675 * max(0, l46 - l69 - l69a))`); `l50, l51, l53, l54a..e, l56, l57` (`Unsupported` if active/non-zero); `l58 = l54 + l54e + l55 + l56 + l57` | whole dollars | `nys.it2105i.2026`, pp. 8, 10 |
| `ny.it201.l59` .. `l62` | `l59 = ny.sales_use_tax` (`>= 0`); `l60 = $0` (`Unsupported` if `> 0`); `l61 = l62 = l46 + l58 + l59 + l60` | whole dollars | `IT-201-I (2025)`, pp. 18–19 |
| `ny.it201.l63` .. `l76` | `l63..l68, l70, l70a, l71` (`Unsupported` if non-zero); `l69, l69a` NYC school tax credits; `l72` NYS withholding (`"NY"`); `l73` NYC withholding (`"NYC"`); `l74` Yonkers withholding (`"YONKERS"`); `l75` est/ext payments; `l76 = sum(l63..l75)` | whole dollars | `nys.it2105i.2026`, p. 8; `IT-201-I (2025)`, pp. 21–22 |
| `ny.it201.l77` .. `l82` | `l77 = max(0, l76 - l62)`; `l79 <= l77`; `l78 = l78b = max(0, l77 - l79)`; `l80 = max(0, l62 - l76)`; `l78a, l81, l82` (`Unsupported` if non-zero) | whole dollars | `IT-201-I (2025)`, pp. 22–24 |
| `ny.summary.*` | `ny.summary.agi = ny.it201.l33`; `ny.summary.total_tax = ny.it201.l61`; `ny.summary.refund_or_owed = ny.it201.l78b - ny.it201.l80` | whole dollars | `crates/t4a-ny-2025/src/rules.rs` |

---

## Conditions and Edge Cases (Explicit `Unsupported` Boundaries)

Returns triggering any of the following MUST emit an `Unsupported` diagnostic:
1. **Itemized Deductions (`Form IT-196`, Line 34):** `ny.deduction_choice == "itemized"` (2026 IT-196 instructions/itemized limitation schedules not published in cached 2026 sources, even though TY2026 federal Schedule A is specified in [`phase2-forms.md`](../us/phase2-forms.md)).
2. **Credits & Modifications Requiring Separate Unpublished 2026 Forms:** Form IT-213 (Empire State Child Credit, `l63`), Form IT-214 (Real Property Tax Credit, `l67`), Form IT-215 / IT-209 (NYS/NYC EIC, `l65`, `l66`, `l70`), Form IT-216 (Child & Dependent Care, `l64`), Form IT-272 (College Tuition, `l68`), Form IT-270 (NYC Elimination Credit, `l70a`), Form IT-225 (`l23`, `l31`), Form IT-112-R/C (`l41`), Form IT-201-ATT (`l42`, `l45`, `l51`, `l53`, `l71`), Form IT-227 (`l60`), Form IT-195 (`l78a`).
3. **Part-Year / Nonresident & Specialty Taxes:** Form IT-203 (`part_year_resident` / `nonresident`), Form IT-360.1 (`l50`, `l57`), Form Y-203 Yonkers nonresident (`l56`), MCTMT (`l54a–l54e`, noting the 2026 threshold increased from `$50,000` to **`$150,000`** per `nys.it2105i.2026`, p. 1), Item A joint exceptions, Item G special condition codes, Form IT-2105.9 underpayment penalty (`l81`), late penalties/interest (`l82`), and **NY paper PDF export** (pending 2026 blank PDFs).

---

## Worked Examples (Become Tests)

All numbers below are verified with exact Python `Decimal` (`ROUND_HALF_UP`).

### Example 1: Single Non-Dependent Outside NYC/Yonkers (`NYAGI <= $107,650`, 2026 Rate Reduction, Treasury Interest, NY 529)
- **Facts:** Single, not dependent (`Item C = No`), no dependents, full-year NYS resident outside NYC/Yonkers, standard deduction. W-2 `$62,000` (`"NY"` box 17 `$3,000`), 1099-INT `$1,200` (includes `$500` U.S. Treasury box 3), NY 529 contribution `$3,000`, `sales_use_tax = $0`.
- **Lines:** `l19 (FAGI) = $63,200`. Subtractions: `l28 = $500`, `l30 = $3,000` -> `l32 = $3,500`. **`l33 (NYAGI) = $59,700`**. `l34 = $8,000`, `l35 = l37 = l38 = $51,700` (`< $65k` -> `Info` note). Single 2026 Rate Schedule (`$13,900–$80,650`, `5.40%`): `$586 + 0.0540 * ($51,700 - $13,900) = $2,627.20` -> **`l39 = $2,627`** (`l46 = l61 = l62 = $2,627`). `l72 = l76 = $3,000`, **`l78b (Refund) = $373`**.

### Example 2: MFJ Retirees + Social Security (`l27`) + `$20,000` Pension Exclusion (`l29`) + 2026 Worksheet 2 Recapture (`NYAGI > $161,550`)
- **Facts:** MFJ, 1 dependent (`l36 = $1,000`), outside NYC/Yonkers. Taxpayer (age 62) W-2 `$175,000` (`"NY"` `$9,000`) + private pension `$30,000`; Spouse (age 61) IRA distribution `$15,000`; taxable Social Security (`us.f1040.l6b`) `$25,500`.
- **Lines:** `l19 (FAGI) = $245,500`. Subtractions: `l27 = $25,500`; `l29 = min($30,000, $20,000) + min($15,000, $20,000) = $35,000` -> `l32 = $60,500`. **`l33 (NYAGI) = $185,000`**. `l34 = $16,050`, `l35 = $168,950`, `l36 = $1,000`, **`l38 = $167,950`**. **Worksheet 2** (`$161,550 < NYAGI, TI <= $323,200`): `l3 = $8,391 + 0.0590 * ($167,950 - $161,550) = $8,768.60`; `l4 = $333`; `l5 = $807`; `l8 = round4(($185,000 - $161,550) / $50,000) = 0.4690`; `l9 = $807 * 0.4690 = $378.483`; `l10 = $8,768.60 + $333 + $378.483 = $9,480.083` -> **`l39 = $9,480`**. `l62 = $9,480`, `l72 = $9,000`, **`l80 (Owed) = $480`**.

### Example 3: Low-Income Single + Non-NY Muni Bond Addition (`l20`) + Statutory NYS Household Credit (`l40`)
- **Facts:** Single, not dependent, outside NYC/Yonkers. W-2 `$24,000` (`"NY"` `$500`), `ny.bond_interest_non_ny = $1,000`.
- **Lines:** `l19 = $24,000`, `l20 = $1,000`, **`l33 (NYAGI) = $25,000`**. `l34 = $8,000`, `l38 = $17,000`. Single 2026 Rate Schedule (`5.40%`): `$586 + 0.0540 * ($17,000 - $13,900) = $753.40` -> **`l39 = $753`** (`Info` note). Household Credit (Table 1, FAGI `$24,000` in `($20k, $25k]`): **`l40 = $40`** (`Info` note). `l44 = l46 = l62 = $713`, `l72 = $500`, **`l80 (Owed) = $213`**.

### Example 4: Full-Year NYC Resident (MFJ, 1 Dependent) + 2026 Worksheet 1 + NYC Tax (`l47a`) + NYC School Tax Credits (`l69`, `l69a`)
- **Facts:** MFJ, full-year NYC resident (12 mos both), 1 dependent. W-2 `$135,000` (`"NY"` `$6,200`, `"NYC"` `$4,300`), IRA distribution `$10,000` (age 50, no `l29` exclusion), W-2 box 14 `414(h)` `$4,000`.
- **Lines:** `l19 = $145,000`, `l21 = $4,000`, **`l33 (NYAGI) = $149,000`**. `l34 = $16,050`, `l36 = $1,000`, **`l38 = l47 = $131,950`**. **Worksheet 1** (`NYAGI $149k` in `($107,650, $157,650)`, `TI <= $161,550`): `l3 = $131,950 * 0.0540 = $7,125.30`; `l4 = $1,174 + 0.0540 * ($131,950 - $27,900) = $6,792.70`; `l5 = $332.60`; `l7 = round4(($149,000 - $107,650) / $50,000) = 0.8270`; `l8 = $332.60 * 0.8270 = $275.0602` -> **`l39 = l46 = $7,068`**. NYC resident tax (`l47a`, MFJ `> $90,000`): `$3,264 + 0.03876 * ($131,950 - $90,000) = $4,889.982` -> **`l47a = $4,890`** (`l58 = $4,890`). **`l61 = l62 = $11,958`**. NYC School Tax Credits (`FAGI - IRA = $135,000 <= $250k`): **`l69 = $125`**; **`l69a = round($37 + 0.00228 * ($131,950 - $21,600)) = $289`**. `l72 = $6,200`, `l73 = $4,300`, `l76 = $10,914`. **`l80 (Owed) = $1,044`**.

### Example 5: Full-Year Yonkers Resident (Single, OBBBA Overtime Ignored, 16.75% Surcharge, Sales/Use Tax)
- **Facts:** Single, non-dependent, full-year Yonkers resident (12 mos), W-2 `$95,000` (`"NY"` `$4,200`, `"YONKERS"` `$750`), federal Schedule 1-A overtime `$5,000` (ignored in NY), `ny.sales_use_tax = $25`.
- **Lines:** `l19 = l33 = $95,000`, `l34 = $8,000`, **`l38 = $87,000`**. Single 2026 Rate Schedule (`$80,650–$215,400`, `5.90%`): `$4,191 + 0.0590 * ($87,000 - $80,650) = $4,565.65` -> **`l39 = l46 = $4,566`**. Yonkers resident surcharge (`l55`): `round($4,566 * 0.1675) = $764.805` -> **`l55 = l58 = $765`**. `l59 = $25`, **`l61 = l62 = $5,356`**. `l72 = $4,200`, `l74 = $750`, `l76 = $4,950`. **`l80 (Owed) = $406`**.

---

## Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| NYS Bottom 5 Tax Rates | `4.00%, 4.50%, 5.25%, 5.50%, 6.00%` | **`3.90%, 4.40%, 5.15%, 5.40%, 5.90%`** (Ch. 59, Laws of 2025) | `nys.it2105i.2026`, p. 10; `nys.nys50-nys.2026`, p. 3 |
| Recapture Worksheets 1–16 | 2025 `5.5%/6.0%` & bases | **Updated 2026 `5.4%/5.9%` & bases** (`WS 2: $333/$807`; `WS 8: $567/$2,047`, etc.) | `nys.it2105i.2026`, pp. 3–7 |
| Standard Deduction & Dep Exemp | `$3.1k/$8k/$16,050/$11,200`; `$1,000` | **Unchanged** (`$3,100/$8,000/$16,050/$11,200`; `$1,000`) | `nys.it2105i.2026`, pp. 2–3, 9 |
| NYC Tax & School Credits | `3.078%–3.876%`; `$63/$125` + RR | **Unchanged** | `nys.it2105i.2026`, pp. 8, 10 |
| Yonkers Surcharge | `16.75%` resident (`0.50%` Y-203) | **Unchanged** (`16.75%` resident) | `nys.it2105i.2026`, p. 8; `nys.nys50-y.2026` |
| MCTMT Threshold (Unsupported) | `> $50,000` | **`> $150,000`** (`0.60%` Zone 1 / `0.34%` Zone 2) | `nys.it2105i.2026`, p. 1 |

---

## Open Questions

1. **Pending Final 2026 NYS Artifacts:** `Form IT-201 (2026)`, `IT-201-I (2026)` (printed `< $65,000` NYS/NYC Tax Tables, Household Credit Tables 1–6 confirmation, line numbering/modifications), `Form IT-196 (2026)`, `Form IT-213/214/215/216/272 (2026)`, `Form IT-2105.9 (2026)`, and 2026 blank fillable PDFs.
2. **NYC School Tax Credit Rate Reduction (`l69a`) Income Base:** `nys.it2105i.2026` (p. 8) states *"If your income is over $500,000, you do not qualify for this credit"* immediately after defining *"income"* for the fixed `$63/$125` credit as `FAGI - IRA distributions`; confirm in `IT-201-I (2026)` p. 20–21 that no statutory change alters that income test.

---

## Verification log

- **Independent Reviewer & Date:** Second-person independent verification (`2026-11-23`) per [`docs/CONVENTIONS.md#specs`](../../docs/CONVENTIONS.md#specs).
- **Source Registry & Cache Audit:** Verified all 6 cited source IDs exist in `research/sources/*.toml` (`ny-2026.toml`, `ny-2025.toml`) and read cached 2026 primaries directly (`nys.it2105i.2026.pdf`, `nys.nys50-nys.2026.pdf`, `nys.nys50-nyc.2026.pdf`, `nys.nys50-y.2026.pdf`).
- **Primary Source Verification:**
  - Confirmed all 2026 NYS standard deductions (`$3,100 / $8,000 / $16,050 / $8,000 / $11,200`), `$1,000` dependent exemption, Chapter 59 (Laws of 2025) bottom-5 rate reductions (`3.90%, 4.40%, 5.15%, 5.40%, 5.90%`), all 3 NYS tax rate schedules (`MFJ/QSS`, `Single/MFS`, `HOH`) thresholds and base taxes, and all 16 Tax Computation Worksheets (`WS 1–16` recapture bases, incremental benefits, stop rates, and `4`-decimal ratio rounding) against `nys.it2105i.2026.pdf` pp. 2–10 and `nys.nys50-nys.2026.pdf` p. 3.
  - Confirmed NYC resident tax schedules (`3.078%–3.876%`), NYC School Tax Credits (`$63 / $125` fixed `<= $250k`; `0.171% / 0.228%` rate-reduction `<= $500k`), Yonkers resident surcharge (`16.75%`), and 2026 MCTMT `$150,000` Zone 1/2 thresholds against `nys.it2105i.2026.pdf` pp. 1, 8, 10–11 and `nys.nys50-{nyc,y}.2026.pdf`.
- **Canonical Node ID Cross-Check:** Verified all `ny.*` IDs against `crates/t4a-ny-2025/src/{rules.rs,nyc.rs,yonkers_mctmt.rs,lib.rs,modifications.rs}` (including Yonkers Worksheet A `l55` base and `l69`/`l69a` ceiling checks).
- **Exact Computational Audit:** Recomputed in Python `Decimal` (`ROUND_HALF_UP`) all NYS/NYC bracket base taxes, all Worksheet 1–16 recapture constants, and all 5 Worked Examples (`Ex1 l78b=$373`, `Ex2 l80=$480`, `Ex3 l80=$213`, `Ex4 l80=$1,044`, `Ex5 l80=$406`) — zero numeric discrepancy.
- **Discrepancies Found & Fixed:**
  1. Updated Boundary #1 (`Form IT-196`) to remove the stale `"and federal Schedule A is Unsupported"` rationale and cross-reference [`phase2-forms.md`](../us/phase2-forms.md) while keeping `Form IT-196` `Unsupported`.

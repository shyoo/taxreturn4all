# P09: Dependent Care Monthly Earned-Income & Benefit Allocation, TY2025

This is an independent derivation for the synthetic fixture
`fixtures/parity/2025/parity-2025-p09-dependent-care.toml`, using registered primary
sources before checking engine totals. It verifies the monthly earned-income and
student/disabled deemed income rules on Form 2441 lines 4/5 and Part III lines 18/19,
the employer dependent care benefit exclusion and expense limits (Part III lines 12–31),
the Child and Dependent Care Credit on Form 2441 Part II, Schedule 3 Line 2, and Form 1040 Line 20,
and the California Child and Dependent Care Expenses Credit on FTB 3506 and Form 540 Line 40.

## Evidence and assumptions

The cached primary sources match the SHA-256 values in `research/sources/` for:
- `irs.f2441.2025` (`research/cache/irs.f2441.2025.pdf`): Form 2441 (2025), *Child and Dependent Care Expenses*
- `irs.i2441.2025` (`research/cache/irs.i2441.2025.pdf`): Instructions for Form 2441 (2025)
- `irs.p503.2025` (`research/cache/irs.p503.2025.pdf`): IRS Publication 503 (2025), *Child and Dependent Care Expenses*
- `irs.f1040.2025` (`research/cache/irs.f1040.2025.pdf`): Form 1040 (2025), *U.S. Individual Income Tax Return*
- `irs.i1040gi.2025` (`research/cache/irs.i1040gi.2025.pdf`): 2025 Instructions for Form 1040
- `irs.f1040s3.2025` (`research/cache/irs.f1040s3.2025.pdf`): 2025 Schedule 3 (Form 1040), *Additional Credits and Payments*
- `irs.f1040s8.2025` (`research/cache/irs.f1040s8.2025.pdf`): 2025 Schedule 8812 (Form 1040), *Credits for Qualifying Children and Other Dependents*
- `ftb.f540.2025` (`research/cache/ftb.f540.2025.pdf`): California 2025 Form 540, *California Resident Personal Income Tax Return*
- `ftb.p540.2025` (`research/cache/ftb.p540.2025.pdf`): California 2025 540 Personal Income Tax Booklet
- `ftb.f3506.2025` (`research/cache/ftb.f3506.2025.pdf`): California 2025 Form FTB 3506, *Child and Dependent Care Expenses Credit*
- `ftb.i3506.2025` (`research/cache/ftb.i3506.2025.html`): California 2025 Instructions for Form FTB 3506

### Synthetic Household Facts

- **Filing Status:** Married Filing Jointly (`us.filing_status = "mfj"`, `ca.filing_status = "mfj"`). Both spouses lived together all year in California and are full-year California residents.
- **Taxpayer:**
  - W-2 wages (Box 1): `$76,800.00`. Federal income tax withholding (Box 2): `$3,500.00`.
  - Dependent care benefits in W-2 Box 10: `$3,000.00`. Benefits included in Box 1: `$0.00`.
  - California wages (Box 16): `$76,800.00`. California tax withheld (Box 17): `$1,500.00`.
  - No student or disabled months.
- **Spouse:**
  - W-2 wages (Box 1): `$3,200.00`. Federal withholding (Box 2): `$100.00`.
  - California wages (Box 16): `$3,200.00`. California withholding (Box 17): `$50.00`.
  - Months 1 through 4 (January–April): Employed, actual earned income `$800.00/month` (`$3,200.00` total), not a student or disabled (`student_or_disabled = false`).
  - Months 5 through 12 (May–December): Full-time undergraduate student (`student_or_disabled = true`), `$0.00` actual earnings.
- **Qualifying Persons (2 Children):**
  - Child 1: Born `2021-04-10` (age 4 at end of 2025). Lived with taxpayers 365 days. U.S. citizen with valid SSN. Qualifying child for CTC and Form 2441 qualifying person.
  - Child 2: Born `2023-08-15` (age 2 at end of 2025). Lived with taxpayers 365 days. U.S. citizen with valid SSN. Qualifying child for CTC and Form 2441 qualifying person.
  - Qualifying persons count: `2` (`us.f2441.qualifying_persons_count = 2`, `ca.ftb3506.qualifying_persons_count = 2`).
- **Care Provider & Expenses:**
  - Provider: Sunshine Daycare Center, EIN `12-3456789` <!-- pii-ok: synthetic test fixture fake ein -->, address `123 Sunny St, San Jose, CA 95112`. Not a household employee (`household_employee = false`).
  - Total qualified care expenses incurred in 2025: `$7,000.00`.
  - Total qualified care expenses paid in 2025 to Sunshine Daycare Center: `$4,000.00`.

---

## Federal Derivation (Form 2441 & Form 1040)

### 1. Earned Income & Student Deemed Income

Per [i2441 (2025)](https://www.irs.gov/pub/irs-prior/i2441--2025.pdf) pp. 4–5 (*If You or Your Spouse Was a Student or Disabled*):
- If the taxpayer or spouse was a full-time student or disabled during any month, they are treated as having earned income of at least:
  - `$250.00/month` if 1 qualifying person, or
  - `$500.00/month` if 2 or more qualifying persons.
- For this household, `qualifying_persons_count = 2`, so the deemed floor is `$500.00/month`.
- **Taxpayer Earned Income:**
  - Full-year W-2 Box 1 wages: `$76,800.00`.
  - No student or disabled status.
  - Lines 4 and 18: `$76,800.00`.
- **Spouse Earned Income:**
  - Months 1–4: Actual earnings `$800.00/month` × 4 = `$3,200.00`.
  - Months 5–12 (8 months): Full-time student with `$0.00` earnings. Treated as having at least `$500.00/month` deemed income: 8 × `$500.00` = `$4,000.00`.
  - Total spouse earned income for 2025: `$3,200.00 + $4,000.00 = $7,200.00`.
  - Lines 5 and 19: `$7,200.00`.
- **Box B:** Checked (`true`) because deemed income was used for the spouse.

### 2. Form 2441 Part III (Dependent Care Benefits)

Per [Form 2441 (2025)](https://www.irs.gov/pub/irs-prior/f2441--2025.pdf) p. 2 and [i2441 (2025)](https://www.irs.gov/pub/irs-prior/i2441--2025.pdf) pp. 5–7:

| Line | Description | Formula / Source | Amount |
|---|---|---|---|
| Line 12 | Employer dependent care benefits | W-2 Box 10 | `$3,000.00` |
| Line 13 | Carryover from prior year | None | `$0.00` |
| Line 14 | Forfeited / carryforward | None | `$0.00` |
| Line 15 | Total benefits available | Line 12 + Line 13 - Line 14 | `$3,000.00` |
| Line 16 | Expenses incurred in 2025 | Actual incurred | `$7,000.00` |
| Line 17 | Smaller of lines 15 and 16 | min(`$3,000`, `$7,000`) | `$3,000.00` |
| Line 18 | Taxpayer earned income | Excluding Line 26 benefits | `$76,800.00` |
| Line 19 | Spouse earned income | Excluding Line 26 benefits | `$7,200.00` |
| Line 20 | Smallest of lines 17, 18, and 19 | min(`$3,000`, `$76,800`, `$7,200`) | `$3,000.00` |
| Line 21 | Statutory plan exclusion limit | MFJ limit | `$5,000.00` |
| Line 22 | Self-employed benefits in Line 12 | None | `$0.00` |
| Line 24 | Deductible benefits (self-employed) | min(Line 20, Line 21, Line 22) | `$0.00` |
| Line 25 | Excluded benefits (employees) | min(Line 20, Line 21) = min(`$3,000`, `$5,000`) | **`$3,000.00`** |
| Line 26 | Taxable benefits | max(0, Line 24 - Line 25) = `$3,000 - $3,000` | **`$0.00`** |
| Line 27 | Expense dollar limit | 2 qualifying persons: `$6,000.00` | `$6,000.00` |
| Line 28 | Benefits excluded | Line 25 | `$3,000.00` |
| Line 29 | Remaining expense limit | max(0, Line 27 - Line 28) = `$6,000 - $3,000` | `$3,000.00` |
| Line 30 | Expenses paid in 2025 | Qualified expenses paid | `$4,000.00` |
| Line 31 | Allowable expenses for Part II | min(Line 29, Line 30) = min(`$3,000`, `$4,000`) | **`$3,000.00`** |

### 3. Form 2441 Part II (Credit for Child and Dependent Care Expenses)

| Line | Description | Formula / Source | Amount |
|---|---|---|---|
| Line 3 | Qualified expenses | From Line 31 | `$3,000.00` |
| Line 4 | Taxpayer earned income | `$76,800 + $0` Line 26 | `$76,800.00` |
| Line 5 | Spouse earned income | `$7,200 + $0` Line 26 | `$7,200.00` |
| Line 6 | Smallest of lines 3, 4, 5 | min(`$3,000`, `$76,800`, `$7,200`) | `$3,000.00` |
| Line 7 | Adjusted Gross Income (AGI) | Form 1040 Line 11 | `$80,000.00` |
| Line 8 | Decimal percentage | Table for AGI over `$43,000` is 20% (`0.20`) | `0.20` |
| Line 9a | Preliminary credit | Line 6 × Line 8 = `$3,000` × `0.20` | `$600.00` |
| Line 9c | Total preliminary credit | Line 9a + Line 9b (`$0`) | `$600.00` |
| Line 10 | Credit Limit Worksheet | Tax liability limitation | `$5,346.00` |
| Line 11 | Credit for child & dependent care | min(Line 9c, Line 10) = min(`$600`, `$5,346`) | **`$600.00`** |

### 4. Form 1040 Income, Tax, and Refund

- **AGI:**
  - Form 1040 Line 1a / 1z: `$76,800.00 + $3,200.00 = $80,000.00`.
  - Form 1040 Lines 9, 11a, 11b: `$80,000.00`.
- **Taxable Income & Tax:**
  - Standard deduction (MFJ, 2025, Rev. Proc. 2024-40): `$31,500.00` (Form 1040 Line 12e).
  - Taxable income (Line 15): `$80,000.00 - $31,500.00 = $48,500.00`.
  - Regular tax (Line 16 / 18): From 2025 Tax Table (`i1040gi` p. 74, `$48,500` to `$48,550`, Married filing jointly): **`$5,346.00`**.
- **Credits:**
  - Schedule 3 Line 2 & Form 1040 Line 20 (Form 2441 Credit): **`$600.00`**.
  - Schedule 8812 Line 13 tax available for CTC: `$5,346.00 - $600.00 = $4,746.00`.
  - Child Tax Credit (2 qualifying children): 2 × `$2,200` = `$4,400.00`.
  - Schedule 8812 Line 14 & Form 1040 Line 19 (Nonrefundable CTC): min(`$4,400`, `$4,746`) = **`$4,400.00`**.
  - Total nonrefundable credits (Line 21): `$4,400.00 + $600.00 = $5,000.00`.
  - Net tax after credits (Lines 22 / 24): `$5,346.00 - $5,000.00 =` **`$346.00`**.
- **Payments & Refund:**
  - Federal withholding (Lines 25a, 25d, 33): `$3,500.00 + $100.00 = $3,600.00`.
  - Refund (Lines 34 / 35a): `$3,600.00 - $346.00 =` **`$3,254.00`**.

---

## California Derivation (FTB 3506 & Form 540)

### 1. Form FTB 3506 Part IV (Benefits Allocation)

Per [FTB 3506 Instructions (2025)](https://www.ftb.ca.gov/forms/2025/2025-3506-instructions.html):
- Line 13: Employer dependent care benefits = `$3,000.00`.
- Line 16: Available benefits = `$3,000.00`.
- Line 17: Qualified California care expenses incurred = `$7,000.00`.
- Line 18: Smaller of lines 16 and 17 = min(`$3,000`, `$7,000`) = `$3,000.00`.
- Line 19: Taxpayer earned income = `$76,800.00`.
- Line 20: Spouse earned income = `$7,200.00`.
- Line 21: Smallest of lines 18, 19, 20 = min(`$3,000`, `$76,800`, `$7,200`) = `$3,000.00`.
- Line 22: Statutory plan limit = `$5,000.00`.
- Line 24: Total benefits = `$3,000.00`.
- Line 26: Excluded benefits = min(Line 21, Line 22) = min(`$3,000`, `$5,000`) = `$3,000.00`.
- Line 27: Taxable benefits = max(0, Line 24 - Line 26) = `$0.00`.
- Line 28: 2 qualifying persons limit = `$6,000.00`.
- Line 29: Line 26 excluded benefits = `$3,000.00`.
- Line 30: max(0, Line 28 - Line 29) = `$6,000 - $3,000 = $3,000.00`.
- Line 31: Qualified care expenses paid = `$7,000.00`.
- Line 32: Federal Form 2441 Line 31 amount = `$3,000.00`.
- Line 33: Smallest of lines 30, 31, 32 = min(`$3,000`, `$7,000`, `$3,000`) = **`$3,000.00`**.

### 2. Form FTB 3506 Side 1 (Credit Calculation)

- Line 3: From Line 33 = `$3,000.00`.
- Line 4: Taxpayer earned income = `$76,800.00`.
- Line 5: Spouse earned income = `$7,200.00`.
- Line 6: Smallest of lines 3, 4, 5 = min(`$3,000`, `$76,800`, `$7,200`) = `$3,000.00`.
- Line 7: California AGI (Form 540 Line 13) = `$80,000.00`.
- Line 8: Decimal percentage for AGI over `$43,000` is 20%: `$3,000.00` × `0.20` = `$600.00`.
- Line 9: California percentage table (`ftb.i3506.2025`): For AGI `$80,000` (range `$70,000` to `$100,000`), rate is **34%** (`0.34`).
- Line 10 / Line 12: Credit amount = Line 8 × Line 9 rate = `$600.00` × `0.34` = **`$204.00`**.

### 3. California Form 540 Tax and Refund

- Line 13: California AGI = `$80,000.00`.
- Line 18: Standard deduction (MFJ, 2025) = `$11,412.00`.
- Line 19: Taxable income = `$80,000.00 - $11,412.00 = $68,588.00`.
- Line 31: Tax from California Tax Table / Rate Schedule = **`$1,472.00`**.
- Line 32: Exemption credits:
  - Personal exemption (MFJ): `$306.00`.
  - Dependent exemptions (2 children): 2 × `$475.00` = `$950.00`.
  - Total exemption credits: `$306.00 + $950.00 = $1,256.00`.
- Line 35: Net tax before credits = `$1,472.00 - $1,256.00 = $216.00`.
- Line 40: Nonrefundable Child and Dependent Care Expenses Credit from FTB 3506 Line 12:
  - min(`$204.00`, Line 35 `$216.00`) = **`$204.00`**.
- Line 48 / Line 64: Total tax liability = `$216.00 - $204.00 =` **`$12.00`**.
- Line 71 / Line 75: California withholding = `$1,500.00 + $50.00 = $1,550.00`.
- Line 99 / Line 115: Overpaid tax and refund = `$1,550.00 - $12.00 =` **`$1,538.00`**.

Both Form 2441 and FTB 3506 have strictly positive credits (`$600` and `$204`), and both forms are attached and exported in their respective PDF packages.

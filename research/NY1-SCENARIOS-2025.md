# NY1: New York State Resident Return Scenarios, Tax Year 2025

## Independence Statement

These four scenarios are independent, hand-derived answer keys for Form IT-201 (New York State Resident Income Tax Return) for tax year 2025. They were derived **solely and directly** from official New York State Department of Taxation and Finance sources registered in `research/sources/ny-2025.toml`. **No tax engine output was used** in creating or verifying these scenarios (the New York tax engine does not yet exist).

Every amount and formula is cited to the primary instructions (`IT-201-I (2025)`) and official tax tables (`nys.taxtables-it201.2025`). All monetary figures follow the New York State whole-dollar rounding rule (IT-201-I p. 2). All taxpayer names, addresses, identification numbers, and employers are entirely synthetic.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources registered in `research/sources/ny-2025.toml`:
- **`nys.it201i.2025`**: *Instructions for Form IT-201, Full-Year Resident Income Tax Return (2025), including IT-195 and IT-201-ATT* (NYS Department of Taxation and Finance, 41 pages).
- **`nys.taxtables-it201.2025`**: *2025 New York State and New York City tax tables for Form IT-201* (NYS Department of Taxation and Finance HTML tax tables).
- **`nys.blank.it201.2025`**: *2025 official fill-in Form IT-201, Resident Income Tax Return* (NYS Department of Taxation and Finance, 4 pages).

---

## Scenario N1: Single, Single W-2 (~$48,000 Wages), Taxable Interest, Tax Table Lookup

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York State (permanent home in Albany County; school district "Albany City School District", code "011", entered as synthetic user strings, not an engine table lookup since no school-district table source is registered). No foreign financial accounts (`Item D1 = No`) and no living quarters in Yonkers (`Item D2 = No`). Nonresident of New York City (`Items E, F = blank`).
- **Federal Dependency:** Cannot be claimed as a dependent on another taxpayer's return (`Item C = No`).
- **Federal Itemization:** Took the federal standard deduction; did not itemize (`Item B = No`).
- **Special Conditions / Dependents:** None (`Item G = blank`, `Item H = blank`).

#### Source Documents
1. **Form W-2 (Employer: Synthetic Empire Services LLC):**
   - Box 1 (Wages, tips, other compensation): `$48,250`
   - Box 2 (Federal income tax withheld): `$4,200`
   - Box 14 (414(h) contributions): `$0` (no public employee 414(h) contributions)
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$48,250`
   - Box 17 (State income tax withheld): `$2,100`
2. **Form 1099-INT (Payer: Synthetic Hudson Bank):**
   - Box 1 (Interest income): `$150`

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$48,250` (feeds IT-201 Line 1)
- Federal Form 1040 Line 2b (Taxable interest): `$150` (feeds IT-201 Line 2)
- Federal Form 1040 Line 9 (Total income): `$48,400` (`$48,250 + $150`)
- Federal Form 1040 Line 10 (Total federal adjustments to income): `$0`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$48,400` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (N1)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another's return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts (federal Schedule B Part III not Yes) | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Neither filer maintained living quarters in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Line 1** | Wages, salaries, tips, etc. | `$48,250` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 2** | Taxable interest income | `$150` | From federal Form 1040 line 2b (1099-INT Box 1) | `IT-201-I (2025) p. 7, Line 2` |
| **Line 17** | Total federal income | `$48,400` | Add lines 1 through 11 and 13 through 16: `$48,250 + $150` | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$48,400` | Line 17 minus Line 18 (`$48,400 - $0`); equals federal AGI | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$48,400` | Lines 19 (`$48,400`) + lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total New York subtractions | `$0` | Add lines 25 through 31 (no subtractions claimed) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$48,400` | Line 24 minus Line 32 (`$48,400 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Standard deduction table for Single, Item C = No | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$40,400` | Subtract line 34 from line 33 (`$48,400 - $8,000`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$40,400` | Subtract line 36 from line 35 (`$40,400 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$40,400` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$2,059` | 2025 NYS Tax Table lookup (NYAGI $\le \$107,650$ and taxable income $< \$65,000$): row `$40,400` to `$40,450`, Single column | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$0` (blank) | Federal AGI `$48,400 > \$28,000` ceiling; no credit allowed | `IT-201-I (2025) p. 12, Household credit table 1` |
| **Line 43** | Total nonrefundable credits | `$0` | Add lines 40, 41, and 42 (`$0 + $0 + $0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$2,059` | Subtract line 43 from line 39 (`$2,059 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$2,059` | Add lines 44 and 45 (`$2,059 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Outside NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | No purchases subject to unpaid sales/use tax; must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$2,059` | Add lines 46, 58, 59, and 60 (`$2,059 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$2,059` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 72** | Total NYS tax withheld | `$2,100` | W-2 Box 17 state income tax withheld | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments | `$2,100` | Add lines 63 through 75 (withholding only) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$41` | Line 76 minus Line 62 (`$2,100 - $2,059`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$41` | Line 77 minus Line 79 (`$41 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (N1)

#### NYS Tax Table Lookup (Line 39)
- **Method Selection Rule (`IT-201-I (2025) p. 12`):**
  - Line 33 (NYAGI) is `$48,400 \le \$107,650`.
  - Line 38 (Taxable income) is `$40,400 < \$65,000`.
  - Therefore, the 2025 New York State Tax Table (`nys.taxtables-it201.2025`) applies.
- **Table Lookup:**
  - Locate taxable income bracket in the NYS Tax Table:
    - **At least:** `$40,400`
    - **But less than:** `$40,450`
  - Read tax under the **Single or Married filing separately** column:
    - NYS Tax = **`$2,059`**

#### Household Credit Threshold Check (Line 40)
- **Rule (`IT-201-I (2025) p. 12`):**
  - Single filer with Item C = No uses **New York State household credit table 1**.
  - Qualification is determined by **federal adjusted gross income** (Form IT-201 Line 19 = `$48,400`).
  - Table 1 sets the maximum income ceiling at `$28,000`.
  - "If your federal adjusted gross income is over $28,000: No credit is allowed; do not make an entry on Form IT-201, line 40."
  - Result: Line 40 is left blank (`$0`).

---

### 4. Assumptions and Excluded Paths (N1)
- Resident outside NYC, Yonkers, and MCTMT district; lines 47–58 are omitted.
- No NY additions (lines 20–23) or subtractions (lines 25–31).
- No itemized deductions (Form IT-196) claimed; NY standard deduction of `$8,000` applies.
- No dependent exemptions claimed (`Item H = blank`, Line 36 = `$0`).
- No nonrefundable credits (lines 41–42) or refundable credits (lines 63–71).
- No voluntary contributions (Form IT-227); line 60 = blank.
- Full overpayment of `$41` requested as refund on line 78 (zero applied to 2026 estimated tax on line 79).

---

## Scenario N2: Married Filing Jointly, Two W-2s, Two Dependents, Out-of-State Muni Addition & US Treasury Subtraction, Rate Schedule

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married filing jointly (`Item A = 2`). Both spouses lived together in New York all year.
- **Residency:** Full-year residents of New York State (permanent home in Monroe County; school district "Rochester City School District", code "556", entered as synthetic user strings, not an engine table lookup since no school-district table source is registered). No foreign financial accounts (`Item D1 = No`) and no living quarters in Yonkers (`Item D2 = No`). Nonresidents of New York City (`Items E, F = blank`).
- **Federal Dependency:** Neither spouse can be claimed as a dependent (`Item C = No`).
- **Federal Itemization:** Took federal standard deduction; did not itemize (`Item B = No`).
- **Dependents (Item H):** Two qualifying children:
  1. Child 1: "Child1 Dependent", Relationship: Son, SSN: `000-00-1111` <!-- pii-ok: synthetic test fixture fake ssn -->, DOB: `2015-06-12`
  2. Child 2: "Child2 Dependent", Relationship: Daughter, SSN: `000-00-2222` <!-- pii-ok: synthetic test fixture fake ssn -->, DOB: `2018-09-20`
- **Special Conditions:** None (`Item G = blank`).

#### Source Documents
1. **Form W-2 #1 (Taxpayer, Employer: Synthetic Rochester Optics Inc.):**
   - Box 1 (Wages): `$52,000`
   - Box 2 (Federal income tax withheld): `$4,500`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$52,000`
   - Box 17 (State income tax withheld): `$2,200`
2. **Form W-2 #2 (Spouse, Employer: Synthetic Genesee Health Services):**
   - Box 1 (Wages): `$37,700`
   - Box 2 (Federal income tax withheld): `$2,800`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$37,700`
   - Box 17 (State income tax withheld): `$1,500`
3. **Form 1099-INT #1 (Payer: U.S. Department of the Treasury):**
   - Box 3 (Interest on U.S. Savings Bonds and Treasury obligations): `$400`
   - Note: This interest is subject to federal income tax, reported on federal Form 1040 line 2b, and included in federal AGI.
4. **Form 1099-INT #2 (Payer: State of Ohio Municipal Authority):**
   - Box 8 (Tax-exempt interest): `$300`
   - Note: This interest is federally tax-exempt, reported on federal Form 1040 line 2a, and is **not** included in federal Form 1040 line 2b or federal AGI line 11.

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$89,700` (`$52,000 + $37,700`)
- Federal Form 1040 Line 2a (Tax-exempt interest): `$300` (information only; not in federal gross income or line 19)
- Federal Form 1040 Line 2b (Taxable interest): `$400` (feeds IT-201 Line 2)
- Federal Form 1040 Line 9 (Total income): `$90,100` (`$89,700 + $400`)
- Federal Form 1040 Line 10 (Total adjustments): `$0`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$90,100` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (N2)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | MFJ (box 2) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Neither spouse can be claimed | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts (federal Schedule B Part III not Yes) | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Neither filer maintained living quarters in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item H** | Dependents information | 2 children | 2 qualifying children listed | `IT-201-I (2025) p. 6, Item H` |
| **Line 1** | Wages, salaries, tips, etc. | `$89,700` | Federal Form 1040 line 1z (`$52,000 + $37,700`) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 2** | Taxable interest income | `$400` | Federal Form 1040 line 2b (U.S. Treasury interest) | `IT-201-I (2025) p. 7, Line 2` |
| **Line 17** | Total federal income | `$90,100` | Add lines 1 through 11 and 13 through 16: `$89,700 + $400` | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$90,100` | Line 17 minus Line 18 (`$90,100 - $0`); equals federal AGI | `IT-201-I (2025) p. 7, Line 19` |
| **Line 20** | State/local bond interest (non-NY) | `$300` | Ohio municipal bond interest, not in federal AGI | `IT-201-I (2025) p. 7, Line 20` |
| **Line 24** | Add lines 19 through 23 | `$90,400` | Line 19 (`$90,100`) + Line 20 (`$300`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 28** | U.S. government bond interest | `$400` | Subtraction for Treasury interest included in line 2 | `IT-201-I (2025) p. 9, Line 28` |
| **Line 32** | Total New York subtractions | `$400` | Add lines 25 through 31 (Line 28 only) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$90,000` | Line 24 minus Line 32 (`$90,400 - $400`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$16,050` | Standard deduction table for Married Filing Jointly | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$73,950` | Subtract line 34 from line 33 (`$90,000 - $16,050`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$2,000` | 2 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$71,950` | Subtract line 36 from line 35 (`$73,950 - $2,000`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$71,950` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$3,625` | NYS Tax Rate Schedule (MFJ): taxable income $\ge \$65,000$ and NYAGI $\le \$107,650$. `$1,202 + 5.5\% \times (\$71,950 - \$27,900) = \$3,624.75`, rounded to `$3,625` | `IT-201-I (2025) p. 12, Line 39; p. 33 Rate Schedule; p. 2 Rounding` |
| **Line 40** | NYS household credit | `$0` (blank) | Federal AGI `$90,100 > \$32,000` ceiling; no credit allowed | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$0` | Add lines 40, 41, and 42 | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$3,625` | Subtract line 43 from line 39 (`$3,625 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$3,625` | Add lines 44 and 45 (`$3,625 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Outside NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | No purchases subject to unpaid sales/use tax; must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$3,625` | Add lines 46, 58, 59, and 60 (`$3,625 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$3,625` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 72** | Total NYS tax withheld | `$3,700` | W-2 Box 17 withholding: `$2,200 + $1,500` | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments | `$3,700` | Add lines 63 through 75 | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$75` | Line 76 minus Line 62 (`$3,700 - $3,625`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$75` | Line 77 minus Line 79 (`$75 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (N2)

#### Method Selection Rule (`IT-201-I (2025) p. 12`)
- Line 33 (NYAGI) is `$90,000 \le \$107,650`.
- Line 38 (Taxable income) is `$71,950 \ge \$65,000`.
- Per IT-201-I page 12 (line 39):
  - If NYS adjusted gross income is `$107,650` or less (line 33) AND NYS taxable income is `$65,000` or more (line 38), use the **NYS tax rate schedule**.

#### NYS Tax Rate Schedule Calculation (`IT-201-I (2025) p. 33`)
- **Schedule:** Married filing jointly and qualifying surviving spouse (filing status 2 and 5).
- **Bracket:** Line 38 is `$71,950`, which falls in the bracket **over `$27,900` but not over `$161,550`**.
- **Formula:** `$1,202 plus 5.5% (0.055) of the excess over $27,900`.
- **Step 1 — Calculate excess over bracket base:**
  $$\text{Excess} = \$71,950 - \$27,900 = \$44,050$$
- **Step 2 — Calculate marginal tax:**
  $$\text{Marginal tax} = \$44,050 \times 0.055 = \$2,422.75$$
- **Step 3 — Add base tax:**
  $$\text{Total tentative tax} = \$1,202 + \$2,422.75 = \$3,624.75$$
- **Step 4 — Round to nearest whole dollar (`IT-201-I (2025) p. 2`):**
  - Cents are 75, which is $\ge 50$ cents.
  - Round up to the next dollar: **`$3,625`**.
  - Enter `$3,625` on Form IT-201, line 39.

#### Household Credit Threshold Check (Line 40)
- Joint filers use **New York State household credit table 2** (`IT-201-I (2025) p. 12`).
- Threshold is based on federal adjusted gross income (`Line 19 = $90,100`).
- Table 2 cuts off completely at `$32,000`:
  - "If your federal adjusted gross income is over $32,000: No credit is allowed; do not make an entry on Form IT-201, line 40."
  - Result: Line 40 is left blank (`$0`).

---

### 4. Assumptions and Excluded Paths (N2)
- Resident outside NYC, Yonkers, and MCTMT district; lines 47–58 are omitted.
- No modifications other than Line 20 (non-NY municipal interest addition) and Line 28 (U.S. Treasury interest subtraction). Form IT-225 is not required.
- No itemized deductions (Form IT-196) claimed; NY standard deduction of `$16,050` applies.
- Two dependent children claimed in Item H generate `$2,000` in dependent exemptions on Line 36.
- No Empire State child credit (Form IT-213) claimed in NY-1 pilot scope; line 63 is omitted.
- No sales/use tax owed; line 59 = `$0`.

---

## Scenario N3: Single, W-2 Wages NYAGI > $107,650, Tax Computation Worksheet 7 (Phase-In / Recapture)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York State (permanent home in Erie County; school district "Buffalo City School District", code "073", entered as synthetic user strings, not an engine table lookup since no school-district table source is registered). No foreign financial accounts (`Item D1 = No`) and no living quarters in Yonkers (`Item D2 = No`). Nonresident of New York City (`Items E, F = blank`).
- **Federal Dependency:** Cannot be claimed as a dependent (`Item C = No`).
- **Federal Itemization:** Took federal standard deduction; did not itemize (`Item B = No`).
- **Special Conditions / Dependents:** None (`Item G = blank`, `Item H = blank`).

#### Source Documents
1. **Form W-2 (Employer: Synthetic Niagara Advanced Systems Corp.):**
   - Box 1 (Wages, tips, other compensation): `$130,000`
   - Box 2 (Federal income tax withheld): `$19,500`
   - Box 14 (414(h) contributions): `$0`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$130,000`
   - Box 17 (State income tax withheld): `$6,850`

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$130,000` (feeds IT-201 Line 1)
- Federal Form 1040 Line 9 (Total income): `$130,000`
- Federal Form 1040 Line 10 (Total adjustments): `$0`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$130,000` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (N3)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another's return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts (federal Schedule B Part III not Yes) | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Neither filer maintained living quarters in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Line 1** | Wages, salaries, tips, etc. | `$130,000` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$130,000` | Add lines 1 through 11 and 13 through 16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$130,000` | Line 17 minus Line 18 (`$130,000 - $0`); equals federal AGI | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$130,000` | Lines 19 (`$130,000`) + lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total New York subtractions | `$0` | Add lines 25 through 31 (no subtractions) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$130,000` | Line 24 minus Line 32 (`$130,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Standard deduction table for Single, Item C = No | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$122,000` | Subtract line 34 from line 33 (`$130,000 - $8,000`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$122,000` | Subtract line 36 from line 35 (`$122,000 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$122,000` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$7,006` | Tax computation worksheet 7 (Single, NYAGI > $107,650 and taxable income $\le \$215,400$): exercises 6% recapture phase-in lines 4 through 8 | `IT-201-I (2025) p. 12, Line 39; p. 36 Worksheet 7; p. 33 Rate Schedule; p. 2 Rounding` |
| **Line 40** | NYS household credit | `$0` (blank) | Federal AGI `$130,000 > \$28,000` ceiling; no credit allowed | `IT-201-I (2025) p. 12, Household credit table 1` |
| **Line 43** | Total nonrefundable credits | `$0` | Add lines 40, 41, and 42 | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$7,006` | Subtract line 43 from line 39 (`$7,006 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$7,006` | Add lines 44 and 45 (`$7,006 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Outside NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | No purchases subject to unpaid sales/use tax; must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$7,006` | Add lines 46, 58, 59, and 60 (`$7,006 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$7,006` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 72** | Total NYS tax withheld | `$6,850` | W-2 Box 17 state income tax withheld | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments | `$6,850` | Add lines 63 through 75 (withholding only) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 80** | Amount you owe | `$156` | Line 62 minus Line 76 (`$7,006 - $6,850`) | `IT-201-I (2025) p. 22, Line 80` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (N3)

#### Tax Computation Worksheet 7 Selection (`IT-201-I (2025) p. 12, p. 34, p. 36`)
- Line 33 (NYAGI) is `$130,000`, which is **more than `$107,650`** (and not more than `$25,000,000`).
- Line 38 (Taxable income) is `$122,000`, which is **`$215,400` or less**.
- Filing status is Single.
- Per IT-201-I page 36, **Tax computation worksheet 7** must be used.

#### Step-by-Step Line Derivation for Worksheet 7 (`IT-201-I (2025) p. 36`)

| Worksheet 7 Line | Instruction / Description | Calculation | Result |
|---|---|---|---:|
| **Line 1** | Enter New York adjusted gross income from line 33 | From IT-201 Line 33 | `$130,000` |
| **Line 2** | Enter taxable income from line 38 | From IT-201 Line 38 | `$122,000` |
| **Line 3** | Multiply line 2 by 6% (0.06). *(Stop: If line 1 is $157,650 or more, skip lines 4–8 and enter line 3 on line 9)* | `$122,000 \times 0.06 = \$7,320.00`. Line 1 is `$130,000 < \$157,650`, so do **not** stop; proceed to lines 4 through 8. | `$7,320.00` |
| **Line 4** | Enter New York State tax on line 2 amount from NYS tax rate schedule | From Single schedule (p. 33) for `$122,000`: bracket over `$80,650` to `$215,400`. Base tax `$4,271` plus 6% of excess over `$80,650`: `\$4,271 + 0.06 \times (\$122,000 - \$80,650) = \$4,271 + 0.06 \times \$41,350 = \$4,271 + \$2,481.00` | `$6,752.00` |
| **Line 5** | Subtract line 4 from line 3 | `\$7,320.00 - \$6,752.00` *(represents the full benefit of lower brackets below 6% to be recaptured)* | `$568.00` |
| **Line 6** | Enter the excess of line 1 over $107,650 | `\$130,000 - \$107,650` | `$22,350` |
| **Line 7** | Divide line 6 by $50,000 and round result to fourth decimal place | `\$22,350 / \$50,000 = 0.4470` | `0.4470` |
| **Line 8** | Multiply line 5 by line 7 | `\$568.00 \times 0.4470 = \$253.896`. Round to nearest whole dollar per p. 2: `.896 \ge .50` | `$254` |
| **Line 9** | Add lines 4 and 8. Enter here and on Form IT-201, line 39 | `\$6,752 + \$254 = \$7,006` | **`$7,006`** |

#### Household Credit Threshold Check (Line 40)
- Single filer uses Household credit table 1 (`IT-201-I (2025) p. 12`).
- Federal AGI is Line 19 = `$130,000`, which greatly exceeds the `$28,000` table ceiling.
- No credit is allowed; Line 40 is left blank (`$0`).

---

### 4. Assumptions and Excluded Paths (N3)
- NYAGI of `$130,000` is chosen specifically within the phase-in window (`$107,651` to `$157,649`), ensuring that the recapture mechanism (lines 4–8 of Worksheet 7) is fully exercised rather than skipped at the flat 6% top threshold (`$157,650`).
- Resident outside NYC, Yonkers, and MCTMT district; lines 47–58 are omitted.
- No NY additions or subtractions; Line 24 = `$130,000` and Line 32 = `$0`.
- No itemized deductions claimed; NY standard deduction of `$8,000` applies.
- No dependents claimed; Line 36 = `$0`.
- Line 59 sales/use tax = `$0`.
- NYS withholding of `$6,850` results in a net balance due of `$156` on Line 80, demonstrating the amount owed computation.

---

## Scenario N4: Married Filing Jointly Retirees (Both Age 66), NYS Government Pension, Private Pension / IRA Exclusion (Line 29), Taxable Social Security, Household Credit

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married filing jointly (`Item A = 2`).
- **Ages:** Both spouses are age 66 as of December 31, 2025 (Taxpayer DOB: `1959-04-10`, Spouse DOB: `1959-07-22`). Both are older than 59½ for the entire tax year.
- **Residency:** Full-year residents of New York State (permanent home in Onondaga County; school district "Syracuse City School District", code "541", entered as synthetic user strings, not an engine table lookup since no school-district table source is registered). No foreign financial accounts (`Item D1 = No`) and no living quarters in Yonkers (`Item D2 = No`). Nonresidents of New York City (`Items E, F = blank`).
- **Federal Dependency:** Neither spouse can be claimed as a dependent (`Item C = No`).
- **Federal Itemization:** Took federal standard deduction; did not itemize (`Item B = No`).
- **Dependents:** None (`Item H = blank`).
- **Special Conditions:** None (`Item G = blank`).

#### Source Documents
1. **Form 1099-R #1 (Taxpayer, NYS Public Pension):**
   - Payer: New York State and Local Retirement System (NYSLRS)
   - Box 1 (Gross distribution): `$4,000`
   - Box 2a (Taxable amount): `$4,000`
   - Box 7 (Distribution code): `7` (normal distribution)
   - Box 14 (State tax withheld): `$100`
   - Note: Distribution from a NYS local government retirement system; fully taxable federally (included in Form 1040 line 5b), and fully exempt from New York State tax as a Line 26 subtraction.
2. **Form 1099-R #2 (Taxpayer, Traditional IRA Distribution):**
   - Payer: Synthetic Vanguard Fiduciary Trust
   - Box 1 (Gross distribution): `$3,000`
   - Box 2a (Taxable amount): `$3,000`
   - Box 7 (Distribution code): `7`
   - Box 14 (State tax withheld): `$50`
   - Note: Taxpayer is age 66 (> 59½); distribution is included in Form 1040 line 4b, and qualifies for the New York pension and annuity exclusion on Line 29 up to `$20,000`.
3. **Form 1099-R #3 (Spouse, Private Corporate Pension):**
   - Payer: Synthetic General Electric Pension Trust
   - Box 1 (Gross distribution): `$2,000`
   - Box 2a (Taxable amount): `$2,000`
   - Box 7 (Distribution code): `7`
   - Box 14 (State tax withheld): `$0`
   - Note: Spouse is age 66 (> 59½); distribution is included in Form 1040 line 5b, and qualifies for the spouse's separate Line 29 exclusion up to `$20,000`.
4. **Form SSA-1099 (Social Security Administration):**
   - Box 3 (Benefits paid): `$16,000` combined
   - Federal taxable amount per federal Social Security benefits worksheet: `$2,000` (reported on federal Form 1040 line 6b)
   - Note: New York does not tax Social Security benefits; the taxable amount of `$2,000` is fully subtracted on IT-201 Line 27.
5. **Form 1099-INT (Taxpayer & Spouse, Bank Interest):**
   - Box 1 (Interest income): `$20,000` (from bank deposits; taxable federally and in New York)

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 2b (Taxable interest): `$20,000` (feeds IT-201 Line 2)
- Federal Form 1040 Line 4b (Taxable IRA distributions): `$3,000` (feeds IT-201 Line 9)
- Federal Form 1040 Line 5b (Taxable pensions and annuities): `$6,000` (`$4,000` NYS pension + `$2,000` private pension; feeds IT-201 Line 10)
- Federal Form 1040 Line 6b (Taxable Social Security benefits): `$2,000` (feeds IT-201 Line 15)
- Federal Form 1040 Line 9 (Total income): `$31,000` (`$20,000 + $3,000 + $6,000 + $2,000`)
- Federal Form 1040 Line 10 (Total adjustments): `$0`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$31,000` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (N4)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | MFJ (box 2) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Neither spouse can be claimed | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts (federal Schedule B Part III not Yes) | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Neither filer maintained living quarters in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Line 2** | Taxable interest income | `$20,000` | Federal Form 1040 line 2b | `IT-201-I (2025) p. 7, Line 2` |
| **Line 9** | Taxable IRA distributions | `$3,000` | Federal Form 1040 line 4b | `IT-201-I (2025) p. 7, Line 9` |
| **Line 10** | Taxable pensions and annuities | `$6,000` | Federal Form 1040 line 5b (`$4,000` NYS + `$2,000` private) | `IT-201-I (2025) p. 7, Line 10` |
| **Line 15** | Taxable Social Security benefits | `$2,000` | Federal Form 1040 line 6b (also enter on line 27) | `IT-201-I (2025) p. 7, Line 15` |
| **Line 17** | Total federal income | `$31,000` | Add lines 1 through 11 and 13 through 16: `$20,000 + $3,000 + $6,000 + $2,000` | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$31,000` | Line 17 minus Line 18 (`$31,000 - $0`); equals federal AGI | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$31,000` | Line 19 (`$31,000`) + lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 26** | NYS/local government pensions | `$4,000` | Subtraction for NYSLRS pension included in line 10 | `IT-201-I (2025) p. 9, Line 26` |
| **Line 27** | Taxable Social Security benefits | `$2,000` | Subtraction for Social Security benefits from line 15 | `IT-201-I (2025) p. 9, Line 27` |
| **Line 29** | Pension/annuity income exclusion | `$5,000` | Taxpayer IRA (`$3,000` $\le \$20,000$) + Spouse private pension (`$2,000` $\le \$20,000$); both age 66 | `IT-201-I (2025) pp. 9–10, Line 29` |
| **Line 32** | Total New York subtractions | `$11,000` | Add lines 25 through 31: `$4,000 + $2,000 + $5,000` | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$20,000` | Line 24 minus Line 32 (`$31,000 - $11,000`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$16,050` | Standard deduction table for Married Filing Jointly | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$3,950` | Subtract line 34 from line 33 (`$20,000 - $16,050`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$3,950` | Subtract line 36 from line 35 (`$3,950 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$3,950` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$159` | 2025 NYS Tax Table lookup (NYAGI $\le \$107,650$ and taxable income $< \$65,000$): row `$3,950` to `$4,000`, Married filing jointly column | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$25` | Federal AGI `$31,000` falls in bracket over `$28,000` but not over `$32,000`. Table 2, 2 persons (0 dependents + 2 spouses): credit is `$25` | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$25` | Add lines 40, 41, and 42 (`$25 + $0 + $0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$134` | Subtract line 43 from line 39 (`$159 - $25`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$134` | Add lines 44 and 45 (`$134 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Outside NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | No purchases subject to unpaid sales/use tax; must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$134` | Add lines 46, 58, 59, and 60 (`$134 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$134` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 72** | Total NYS tax withheld | `$150` | 1099-R Box 14 withholding: `$100` (NYS pension) + `$50` (IRA) | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments | `$150` | Add lines 63 through 75 | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$16` | Line 76 minus Line 62 (`$150 - $134`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$16` | Line 77 minus Line 79 (`$16 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (N4)

#### Pension Subtractions and Exclusions
1. **NYS Government Pension (Line 26, `IT-201-I p. 9`):**
   - Taxpayer received `$4,000` from the New York State and Local Retirement System (NYSLRS), reported on Form 1099-R Box 1/2a and included in federal Form 1040 line 5b.
   - Per IT-201-I page 9 (line 26), distributions from NYS and local government retirement systems are 100% exempt from New York personal income tax.
   - Subtraction on Line 26 = **`$4,000`**.
2. **Taxable Social Security Benefits (Line 27, `IT-201-I p. 9`):**
   - Taxpayers reported `$2,000` of taxable Social Security benefits on federal Form 1040 line 6b (entered on IT-201 Line 15).
   - Per IT-201-I page 9 (line 27), taxable Social Security benefits included in federal AGI are subtracted.
   - Subtraction on Line 27 = **`$2,000`** (matches Line 15).
3. **Pension and Annuity Income Exclusion (Line 29, `IT-201-I pp. 9–10`):**
   - Both spouses are age 66 (older than 59½ for the entire year 2025).
   - Taxpayer received `$3,000` from a Traditional IRA (Form 1099-R Box 1/2a, included in federal Form 1040 line 4b).
   - Spouse received `$2,000` from a private corporate pension plan (Form 1099-R Box 1/2a, included in federal Form 1040 line 5b).
   - Per IT-201-I page 10:
     - Each qualifying spouse may exclude up to `$20,000` of their own qualifying pension and annuity income.
     - Unused exclusion cannot be transferred between spouses.
     - Taxpayer exclusion: `min($3,000, $20,000) = $3,000`.
     - Spouse exclusion: `min($2,000, $20,000) = $2,000`.
     - Total Line 29 exclusion: `\$3,000 + \$2,000 = \$5,000`.
     - Subtraction on Line 29 = **`$5,000`**.

#### NYS Tax Table Lookup (Line 39)
- **Method Selection Rule (`IT-201-I (2025) p. 12`):**
  - Line 33 (NYAGI) is `$20,000 \le \$107,650`.
  - Line 38 (Taxable income) is `$3,950 < \$65,000`.
  - Therefore, the 2025 New York State Tax Table (`nys.taxtables-it201.2025`) applies.
- **Table Lookup:**
  - Locate taxable income bracket in the NYS Tax Table:
    - **At least:** `$3,950`
    - **But less than:** `$4,000`
  - Read tax under the **Married filing jointly\*** column:
    - NYS Tax = **`$159`**

#### Household Credit Calculation and Analysis (Line 40)
- **Eligibility & Table Selection (`IT-201-I (2025) p. 12`):**
  - Filing status is Married filing jointly (`Item A = 2`) with Item C = No.
  - Per instructions, joint filers use **New York State household credit table 2**.
- **Federal AGI Bracket Lookup:**
  - Federal AGI is Line 19 = **`$31,000`**.
  - In Table 2, locate row: **Over `$28,000` but not over `$32,000`**.
- **Household Size Column Calculation:**
  - Table 2 instruction: "number of dependents listed on Form IT-201, item H, plus one for you (and one for your spouse if Married filing joint return)".
  - Dependents in Item H = 0.
  - Total count = $0 + 1 + 1 = \mathbf{2}$.
- **Credit Amount:**
  - Row `$28,000–$32,000`, column `2`:
    - Credit amount = **`$25`**.
- **Nonrefundable Credit Application (Line 44):**
  - Line 39 NYS tax is `$159`.
  - Line 43 total nonrefundable credits is `$25`.
  - Line 44: `\$159 - \$25 = \$134`.
  - The `$25` household credit actively reduces New York State tax from `$159` to `$134`.
- **Income Boundary Analysis:**
  - If the retirees' federal AGI had exceeded `$32,000`, Table 2 specifies: *"No credit is allowed; do not make an entry on Form IT-201, line 40."*
  - If the retirees' income had consisted solely of the pensions and Social Security without the `$20,000` interest, NYAGI would have been `$0`, resulting in `$0` taxable income and `$0` tax; in that case, while Table 2 would still compute a household credit, the nonrefundable credit limit on Line 44 would limit the credit benefit to `$0`. The inclusion of `$20,000` in taxable interest demonstrates both the positive Table 2 lookup and its actual dollar-for-dollar tax reduction.

---

### 4. Assumptions and Excluded Paths (N4)
- Both taxpayers are age 66 (older than 59½ for all of 2025), satisfying the age threshold for the Line 29 exclusion without proration.
- Resident outside NYC, Yonkers, and MCTMT district; lines 47–58 are omitted.
- No NY additions; Line 24 = `$31,000`.
- Standard deduction of `$16,050` claimed; no Form IT-196 itemized deductions.
- No dependent exemptions claimed (`Item H = blank`, Line 36 = `$0`).
- Line 59 sales/use tax = `$0`.
- No refundable credits claimed. State withholding from 1099-R forms (`$150`) covers the `$134` tax and yields a `$16` refund on Line 78.

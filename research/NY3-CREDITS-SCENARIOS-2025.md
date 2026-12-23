# NY3: New York State Resident Return Scenarios (Refundable Credits Increment) — Tax Year 2025

## Independence Statement

These five scenarios (`NC1`–`NC5`) are independent, hand-derived answer keys for Form IT-201 (New York State Resident Income Tax Return) and its accompanying refundable credit schedules for tax year 2025. They were derived **solely and directly** from official New York State Department of Taxation and Finance sources registered in `research/sources/ny-2025.toml`. **No tax engine output was used** in creating or verifying these scenarios.

Every amount, table lookup, and formula is cited to the primary instructions (`IT-201-I (2025)`, `IT-213-I (2025)`, `IT-214-I (2025)`, `IT-215-I (2025)`, `IT-216-I (2025)`, `IT-272-I (2025)`) and official tax tables (`nys.taxtables-it201.2025`). All monetary figures follow the New York State whole-dollar rounding rule (`IT-201-I p. 2`). All taxpayer names, addresses, identification numbers, employers, and care/educational institutions are entirely synthetic.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources registered in `research/sources/ny-2025.toml`:
- **`nys.it201i.2025`**: *Instructions for Form IT-201, Full-Year Resident Income Tax Return (2025)* (41 pages).
- **`nys.taxtables-it201.2025`**: *2025 New York State and New York City tax tables for Form IT-201* (HTML tax tables).
- **`nys.blank.it201.2025`**: *2025 official fill-in Form IT-201, Resident Income Tax Return* (4 pages).
- **`nys.blank.it213.2025` & `nys.it213i.2025`**: *Form IT-213 and Instructions (2025), Claim for Empire State Child Credit* (Tax Law § 606(c-1)).
- **`nys.blank.it214.2025` & `nys.it214i.2025`**: *Form IT-214 and Instructions (2025), Claim for Real Property Tax Credit for Homeowners and Renters* (Tax Law § 606(e)).
- **`nys.blank.it215.2025` & `nys.it215i.2025`**: *Form IT-215 and Instructions (2025), Claim for Earned Income Credit (New York State and New York City)* (Tax Law §§ 606(d), 1310(f)).
- **`nys.blank.it216.2025` & `nys.it216i.2025`**: *Form IT-216 and Instructions (2025), Claim for Child and Dependent Care Credit (New York State and New York City)* (Tax Law § 606(c)).
- **`nys.blank.it272.2025` & `nys.it272i.2025`**: *Form IT-272 and Instructions (2025), Claim for College Tuition Credit or Itemized Deduction* (Tax Law § 606(t)).
- **`irs.p596.2025` & `irs.rp-24-40.2024`**: *IRS Publication 596 (2025) and Rev. Proc. 2024-40 § 3.06* (Federal Earned Income Credit parameters and 2025 EIC Table).

---

## Scenario NC1: Head of Household with 1 Young Child Claiming Form IT-215 (NYS EIC) with Exact Household Credit Reduction and Form IT-213 (Empire State Child Credit)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Head of Household (`Item A = 4`).
- **Residency:** Full-year resident of New York State (Albany County; school district "Albany City School District", code "011"). Nonresident of NYC and Yonkers (`Items D2, E, F = blank/No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another return (`Item C = No`).
- **Federal Itemization:** Standard deduction taken (`Item B = No`).
- **Qualifying Child / Dependent:** `Leo Lin` (Son, SSN `000-00-1112`, DOB `06/20/2022`, age 3 on Dec 31, 2025). Qualifies for federal EIC, NYS dependent exemption, Form IT-215 (NYS EIC), and Form IT-213 (under age 4). <!-- pii-ok: synthetic test fixture -->
- **Source Documents:**
  - Form W-2: Employer "Capital Tech Services LLC", Box 1 wages `$24,000`, Box 2 federal withholding `$400`, Box 15 `NY`, Box 16 state wages `$24,000`, Box 17 NYS withholding `$600`.
- **Federal Form 1040 Lines (Inputs to Form IT-201 and Credit Forms):**
  - Line 1z (Wages): `$24,000`
  - Line 11 (Federal AGI): `$24,000`
  - Line 27a (Federal EIC): `$4,220` (from `irs.p596.2025 p. 32`, row `$24,000` to `$24,050`, 1 qualifying child; confirmed via `Rev. Proc. 2024-40 § 3.06`).

---

### 2. Form IT-201 Line-by-Line Table (NC1)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Head of household (box 4) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in foreign country | No | No foreign financial accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | No living quarters maintained in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item H** | Dependents | 1 | `Leo Lin`, Son, SSN `000-00-1112`, DOB `06/20/2022` | `IT-201-I (2025) p. 6, Item H` | <!-- pii-ok: synthetic test fixture -->
| **Line 1** | Wages, salaries, tips, etc. | `$24,000` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$24,000` | Sum of lines 1–11 and 13–16 (`$24,000 + $0`) | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$24,000` | Line 17 minus Line 18 (`$24,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY addition total | `$24,000` | Line 19 (`$24,000`) + additions lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | NY subtraction total | `$0` | Lines 25–31 (`$0`) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$24,000` | Line 24 minus Line 32 (`$24,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$11,200` | Head of household standard deduction table | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$12,800` | Line 33 minus Line 34 (`$24,000 - $11,200`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$1,000` | 1 dependent in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$11,800` | Line 35 minus Line 36 (`$12,800 - $1,000`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$11,800` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$473` | 2025 NYS Tax Table: `$11,800`–`$11,850`, Head of household column | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$60` | Table 2 (HOH), FAGI `$24,000` (`$22,000`–`$25,000`), 2 persons (1 dep + self), Col 2 | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$60` | Line 40 (`$60`) + lines 41–42 (`$0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$413` | Line 39 minus Line 43 (`$473 - $60`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$413` | Line 44 (`$413`) + Line 45 (`$0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Nonresident of NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | Mandatory zero entry | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$413` | Sum of lines 46, 58, 59, 60 (`$413 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$413` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 63** | Empire State child credit | `$1,000` | Form IT-213 Line 9 (1 qualifying child under age 4) | `nys.blank.it213.2025 p. 1, Line 9`; `nys.it213i.2025 p. 1` |
| **Line 65** | NYS earned income credit | `$1,206` | Form IT-215 Line 16 (Tentative `$1,266` minus household credit `$60`) | `nys.blank.it215.2025 p. 1, Line 16`; `nys.it215i.2025 p. 1` |
| **Line 72** | Total NYS tax withheld | `$600` | Form W-2 Box 17 state withholding | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments and credits | `$2,806` | Sum of lines 63–75 (`$1,000 + $1,206 + $600`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$2,393` | Line 76 minus Line 62 (`$2,806 - $413`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$2,393` | Line 77 minus Line 79 (`$2,393 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Credit Schedules Arithmetic and Derivations (NC1)

#### Form IT-215 (NYS Earned Income Credit)
1. **Eligibility Check (`nys.it215i.2025 p. 1`):**
   - Line 1: Claimed federal EIC on Form 1040 Line 27a = **Yes**.
   - Line 2: Investment income is `$0 \le \$11,950` = **No**.
   - Line 4: Qualifying child `Leo Lin` reported.
2. **Worksheet A & Earned Income:**
   - Line 6 (Wages from Worksheet A Line 3): `$24,000`.
   - Line 9 (Federal AGI): `$24,000`.
   - Line 10 (Federal EIC claimed): `$4,220`.
   - Line 11 (NYS EIC rate): `30% (.30)`.
   - Line 12 (Tentative NYS EIC): `$4,220 \times 0.30 = \$1,266.00`.
3. **Worksheet B (NYS Tax before household credit, `nys.blank.it215.2025 p. 2`):**
   - Line 1 (NYS tax from Form IT-201 Line 39): `$473`.
   - Line 2 (Resident credit): `$0`.
   - Line 3 (Accumulation distribution credit): `$0`.
   - Line 4: `$0`.
   - Line 5: `$473 - $0 = \$473`.
4. **Household Credit Reduction (`nys.blank.it215.2025 p. 1, Lines 13–16`):**
   - Line 13 (Worksheet B Line 5): `$473`.
   - Line 14 (NYS household credit from Form IT-201 Line 40): `$60`.
   - Line 15 (Smaller of Line 13 or Line 14): `min($473, $60) = $60`.
   - Line 16 (Allowable NYS EIC): `Line 12 - Line 15 = $1,266 - $60 = $1,206`.
   - **Conclusion:** Form IT-201 Line 65 receives **`$1,206`**.

#### Form IT-213 (Empire State Child Credit)
1. **Decoupled 2025 Formula (`nys.it213i.2025 p. 1`):**
   - Leo Lin is age 3 on December 31, 2025 (`age < 4`).
   - Line 1 (Qualifying children under age 4): `1`.
   - Line 2: `1 \times \$1,000 = \$1,000`.
   - Line 3 (Qualifying children age 4 to 16): `0`.
   - Line 4: `0 \times \$330 = \$0`.
   - Line 5: `$1,000 + \$0 = \$1,000`.
2. **Phaseout Check:**
   - Line 6 (Federal AGI rounded down to nearest `$1,000`): `$24,000`.
   - Line 7 (Excess over HOH threshold `$75,000`): `$24,000 < \$75,000 \implies \$0`.
   - Line 8: `\$0 \times 1.65% = \$0`.
   - Line 9 (Empire State Child Credit): `Line 5 - Line 8 = $1,000 - $0 = $1,000`.
   - **Conclusion:** Form IT-201 Line 63 receives **`$1,000`**.

---

## Scenario NC2: MFJ Parents Claiming Form IT-216 (Child and Dependent Care Credit) and Form IT-213 (Empire State Child Credit)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Full-year residents of New York State (Erie County, Buffalo; school district "Buffalo City School District", code "068"). Nonresident of NYC and Yonkers (`Items D2, E, F = blank/No`).
- **Federal Dependency:** Cannot be claimed as dependents (`Item C = No`).
- **Federal Itemization:** Standard deduction taken (`Item B = No`).
- **Qualifying Children / Dependents (Item H = 2):**
  - Child 1: `Emma Miller` (Daughter, SSN `000-00-2223`, DOB `04/10/2023`, age 2 on Dec 31, 2025). Qualifies for child care credit and Empire State child credit (under age 4). <!-- pii-ok: synthetic test fixture -->
  - Child 2: `Noah Miller` (Son, SSN `000-00-2224`, DOB `09/15/2019`, age 6 on Dec 31, 2025). Qualifies for child care credit (under age 13) and Empire State child credit (age 4 to 16). <!-- pii-ok: synthetic test fixture -->
- **Source Documents:**
  - Taxpayer W-2 (David): Box 1 `$32,000`, Box 2 `$1,200`, Box 15 `NY`, Box 16 `$32,000`, Box 17 `$1,100`.
  - Spouse W-2 (Sarah): Box 1 `$26,000`, Box 2 `$900`, Box 15 `NY`, Box 16 `$26,000`, Box 17 `$900`.
  - Child Care Provider: `Sunshine Early Learning Center LLC` (EIN `12-3456789`, 123 Elmwood Ave, Buffalo NY 14222). Total paid: `$6,400` (`$3,600` for Emma, `$2,800` for Noah). <!-- pii-ok: synthetic test fixture -->
- **Federal Form 1040 Lines:**
  - Line 1z (Wages): `$58,000` (`$32,000 + $26,000`)
  - Line 11 (Federal AGI): `$58,000`

---

### 2. Form IT-201 Line-by-Line Table (NC2)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Married filing joint (box 2) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in foreign country | No | No foreign financial accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | No living quarters maintained in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item H** | Dependents | 2 | `Emma Miller` (DOB `04/10/2023`), `Noah Miller` (DOB `09/15/2019`) | `IT-201-I (2025) p. 6, Item H` |
| **Line 1** | Wages, salaries, tips, etc. | `$58,000` | From federal Form 1040 line 1z (`$32,000 + $26,000`) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$58,000` | Sum of lines 1–11 and 13–16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$58,000` | Line 17 minus Line 18 (`$58,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY addition total | `$58,000` | Line 19 (`$58,000`) + additions lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | NY subtraction total | `$0` | Lines 25–31 (`$0`) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$58,000` | Line 24 minus Line 32 (`$58,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$16,050` | Married filing jointly standard deduction table | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$41,950` | Line 33 minus Line 34 (`$58,000 - $16,050`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$2,000` | 2 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$39,950` | Line 35 minus Line 36 (`$41,950 - $2,000`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$39,950` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$1,866` | 2025 NYS Tax Table: `$39,950`–`$40,000`, Married filing jointly column | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$0` (blank) | FAGI `$58,000 > \$32,000` ceiling; no credit allowed | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$0` | Line 40 (`$0`) + lines 41–42 (`$0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$1,866` | Line 39 minus Line 43 (`$1,866 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$1,866` | Line 44 (`$1,866`) + Line 45 (`$0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Nonresident of NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | Mandatory zero entry | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$1,866` | Sum of lines 46, 58, 59, 60 (`$1,866 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$1,866` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 63** | Empire State child credit | `$1,330` | Form IT-213 Line 9 (`1 × $1,000 + 1 × $330`) | `nys.blank.it213.2025 p. 1, Line 9`; `nys.it213i.2025 p. 1` |
| **Line 64** | NYS child and dependent care credit | `$884` | Form IT-216 Line 14 (`$1,200 \times 0.737`) | `nys.blank.it216.2025 p. 2, Line 14`; `nys.it216i.2025 p. 5` |
| **Line 72** | Total NYS tax withheld | `$2,000` | Form W-2 Box 17 state withholding (`$1,100 + $900`) | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments and credits | `$4,214` | Sum of lines 63–75 (`$1,330 + $884 + $2,000`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$2,348` | Line 76 minus Line 62 (`$4,214 - $1,866`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$2,348` | Line 77 minus Line 79 (`$2,348 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Credit Schedules Arithmetic and Derivations (NC2)

#### Form IT-216 (NYS Child and Dependent Care Credit)
1. **Expenses and Caps (`nys.blank.it216.2025 p. 1; nys.it216i.2025 pp. 3–5`):**
   - Line 3a (Total qualified expenses paid): `$3,600 + $2,800 = \$6,400`.
   - Line 5 (Statutory expense cap for 2 qualifying persons): `min($6,400, $6,000) = $6,000`.
   - Line 6 (Taxpayer earned income): `$32,000`.
   - Line 7 (Spouse earned income): `$26,000`.
   - Line 8 (Smallest of Line 5, 6, or 7): `min($6,000, min($32,000, $26,000)) = $6,000`.
2. **Federal Base (`nys.it216i.2025 p. 5`):**
   - Line 9 (Federal AGI): `$58,000`.
   - Line 10 (Table for line 10 decimal for FAGI `$58,000 > \$43,000`): `0.20`.
   - Line 11: `Line 8 \times Line 10 = $6,000 \times 0.20 = $1,200`.
   - Line 12: `$1,200`.
3. **NYS Limitation Table Lookup (`nys.it216i.2025 p. 7`):**
   - Line 13: NYAGI is `$58,000`.
   - Locate bracket: "Over 57,800 But not over 58,000" $\implies$ decimal is **`0.737`**.
   - Line 14: `Line 12 \times Line 13 = $1,200 \times 0.737 = $884.40 \implies \$884`.
   - Filers reside outside NYC $\implies$ Form IT-201 Line 64 receives **`$884`**.

#### Form IT-213 (Empire State Child Credit)
1. **Decoupled 2025 Formula (`nys.it213i.2025 p. 1`):**
   - Emma is age 2 (`age < 4`); Noah is age 6 (`4 \le age < 17`).
   - Line 1 (Qualifying children under age 4): `1`.
   - Line 2: `1 \times \$1,000 = \$1,000`.
   - Line 3 (Qualifying children age 4 to 16): `1`.
   - Line 4: `1 \times \$330 = \$330`.
   - Line 5: `$1,000 + \$330 = \$1,330`.
2. **Phaseout Check:**
   - Line 6 (Federal AGI rounded down to nearest `$1,000`): `$58,000`.
   - Line 7 (Excess over MFJ threshold `$110,000`): `$58,000 < \$110,000 \implies \$0`.
   - Line 8: `\$0 \times 1.65% = \$0`.
   - Line 9 (Empire State Child Credit): `Line 5 - Line 8 = $1,330 - $0 = $1,330`.
   - **Conclusion:** Form IT-201 Line 63 receives **`$1,330`**.

---

## Scenario NC3: Full-Year NYC Resident Claiming Form IT-215 NYS EIC (Line 65) and NYC EIC (Line 70, Worksheet C)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Head of Household (`Item A = 4`).
- **Residency:** Full-year resident of New York City (Kings County / Brooklyn; school district "New York City School District", code "300"). Full-year NYC resident (`ny.nyc.full_year_resident = true`; Item E left blank; Item F: months lived in NYC = 12).
- **Federal Dependency:** Cannot be claimed as a dependent (`Item C = No`).
- **Federal Itemization:** Standard deduction taken (`Item B = No`).
- **Qualifying Child / Dependent:** `Marcus Johnson` (Son, SSN `000-00-3332`, DOB `07/18/2017`, age 8 on Dec 31, 2025). Qualifies for federal EIC, NYS dependent exemption, Form IT-215 (NYS & NYC EIC), and Form IT-213 (age 4 to 16). <!-- pii-ok: synthetic test fixture -->
- **Source Documents:**
  - Form W-2: Employer "Brooklyn Community Health LLC", Box 1 wages `$21,000`, Box 2 federal withholding `$300`, Box 15 `NY`, Box 16 state wages `$21,000`, Box 17 NYS withholding `$500`, Box 18 local wages `$21,000`, Box 19 NYC withholding `$400`, Box 20 `NYC`.
- **Federal Form 1040 Lines:**
  - Line 1z (Wages): `$21,000`
  - Line 11 (Federal AGI): `$21,000`
  - Line 27a (Federal EIC): `$4,328` (from `irs.p596.2025 p. 32`, row `$21,000` to `$21,050`, 1 qualifying child; maximum federal credit for 1 child).

---

### 2. Form IT-201 Line-by-Line Table (NC3)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Head of household (box 4) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in foreign country | No | No foreign financial accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | No living quarters maintained in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item E** | NYC living quarters / days | *blank* | Full-year NYC residents leave Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item F** | NYC months | 12 | Taxpayer resided in NYC all 12 months | `IT-201-I (2025) p. 5, Item F` |
| **Item H** | Dependents | 1 | `Marcus Johnson`, Son, SSN `000-00-3332`, DOB `07/18/2017` | `IT-201-I (2025) p. 6, Item H` | <!-- pii-ok: synthetic test fixture -->
| **Line 1** | Wages, salaries, tips, etc. | `$21,000` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$21,000` | Sum of lines 1–11 and 13–16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$21,000` | Line 17 minus Line 18 (`$21,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY addition total | `$21,000` | Line 19 (`$21,000`) + additions lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | NY subtraction total | `$0` | Lines 25–31 (`$0`) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$21,000` | Line 24 minus Line 32 (`$21,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$11,200` | Head of household standard deduction table | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$9,800` | Line 33 minus Line 34 (`$21,000 - $11,200`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$1,000` | 1 dependent in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$8,800` | Line 35 minus Line 36 (`$9,800 - $1,000`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$8,800` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$353` | 2025 NYS Tax Table: `$8,800`–`$8,850`, Head of household column | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$70` | Table 2 (HOH), FAGI `$21,000` (`$20,000`–`$22,000`), 2 persons (1 dep + self), Col 2 | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$70` | Line 40 (`$70`) + lines 41–42 (`$0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$283` | Line 39 minus Line 43 (`$353 - $70`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$283` | Line 44 (`$283`) + Line 45 (`$0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 47** | NYC taxable income | `$8,800` | From line 38 | `IT-201-I (2025) p. 13, Line 47` |
| **Line 47a** | NYC resident tax | `$272` | 2025 NYC Tax Table: `$8,800`–`$8,850`, Head of household column | `IT-201-I (2025) p. 13, Line 47a`; `nys.taxtables-it201.2025` |
| **Line 48** | NYC household credit | `$20` | NYC Table 5 (HOH), FAGI `$21,000` (`$20,000`–`$22,500`), 2 persons, Col 2 | `IT-201-I (2025) p. 14, NYC Household credit table 5` |
| **Line 49** | NYC tax after household credit | `$252` | Line 47a minus Line 48 (`$272 - $20`) | `IT-201-I (2025) p. 14, Line 49` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$252` | Line 49 (`$252`) + lines 50–57 (`$0`) | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | Mandatory zero entry | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$535` | Line 46 (`$283`) + Line 58 (`$252`) + Line 59 (`$0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$535` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 63** | Empire State child credit | `$330` | Form IT-213 Line 9 (1 qualifying child age 8) | `nys.blank.it213.2025 p. 1, Line 9`; `nys.it213i.2025 p. 1` |
| **Line 65** | NYS earned income credit | `$1,228` | Form IT-215 Line 16 (Tentative `$1,298.40` minus household credit `$70`) | `nys.blank.it215.2025 p. 1, Line 16`; `nys.it215i.2025 p. 1` |
| **Line 69** | NYC school tax credit (fixed amount) | `$63` | Table 1 for HOH with income $\le \$250,000$ | `IT-201-I (2025) p. 20, Table 1` |
| **Line 69a** | NYC school tax credit (rate reduction) | `$15` | HOH rate reduction table (`$0`–`$14,400`): `$8,800 × 0.171% = $15.048 → $15` | `IT-201-I (2025) p. 21` |
| **Line 70** | NYC earned income credit | `$779` | Form IT-215 Line 27 (Worksheet C Line 3: `$4,328 \times 0.1800`) | `nys.blank.it215.2025 p. 2, Line 27`; `nys.it215i.2025 p. 3` |
| **Line 72** | Total NYS tax withheld | `$500` | Form W-2 Box 17 state withholding | `IT-201-I (2025) p. 21, Line 72` |
| **Line 73** | Total NYC tax withheld | `$400` | Form W-2 Box 19 local withholding | `IT-201-I (2025) p. 21, Line 73` |
| **Line 76** | Total payments and credits | `$3,315` | Sum of lines 63–75 (`$330 + $1,228 + $63 + $15 + $779 + $500 + $400`; or `$3,300` prior to NY-2 Line 69a) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$2,780` | Line 76 minus Line 62 (`$3,315 - $535`; or `$2,765` prior to NY-2 Line 69a) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$2,780` | Line 77 minus Line 79 (`$2,780 - $0`; or `$2,765` prior to NY-2 Line 69a) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Credit Schedules Arithmetic and Derivations (NC3)

#### Form IT-215 (NYS & NYC Earned Income Credit)
1. **NYS EIC Calculation (`nys.it215i.2025 p. 1`):**
   - Line 10 (Federal EIC claimed): `$4,328`.
   - Line 11 (NYS EIC rate): `30% (.30)`.
   - Line 12 (Tentative NYS EIC): `$4,328 \times 0.30 = \$1,298.40`.
   - Worksheet B Line 5: NYS tax (IT-201 Line 39) = `$353`.
   - Line 13 (Worksheet B Line 5): `$353`.
   - Line 14 (NYS household credit from Form IT-201 Line 40): `$70`.
   - Line 15 (Smaller of Line 13 or Line 14): `min($353, $70) = $70`.
   - Line 16 (Allowable NYS EIC): `Line 12 - Line 15 = $1,298.40 - $70 = $1,228.40 \implies \$1,228`.
   - Form IT-201 Line 65 receives **`$1,228`**.
2. **NYC EIC Rate Worksheet (`nys.it215i.2025 p. 2`):**
   - Line 1 (NYAGI from Form IT-201 Line 33): `$21,000`.
   - In the NYC EIC Rate Table (`nys.it215i.2025 p. 3`), NYAGI `$21,000` falls in the bracket:
     - Equal to or over `$20,000` but under `$22,500`:
       - Line 2 subtrahend amount: `$19,999`
       - Line 5 base decimal amount: `0.20`
   - Line 3: `Line 1 - Line 2 = $21,000 - $19,999 = $1,001`.
   - Line 4: `Line 3 \times 0.00002 = $1,001 \times 0.00002 = 0.02002 \implies 0.0200` (rounded to 4 decimal places).
   - Line 5: `0.20`.
   - Line 6 (NYC EIC rate): `Line 5 - Line 4 = 0.20 - 0.0200 = 0.1800` (`18.00%`).
3. **Worksheet C (New York City Earned Income Credit, `nys.it215i.2025 p. 3`):**
   - Line 1 (Form IT-215 Line 10 federal EIC): `$4,328`.
   - Line 2 (Decimal from NYC Rate Worksheet Line 6): `0.1800`.
   - Line 3 (Allowable NYC EIC): `Line 1 \times Line 2 = $4,328 \times 0.1800 = $779.04 \implies \$779`.
   - Form IT-215 Line 27 receives `$779`.
   - Form IT-201 Line 70 receives **`$779`**.

#### Form IT-213 (Empire State Child Credit)
1. **Decoupled 2025 Formula (`nys.it213i.2025 p. 1`):**
   - Marcus is age 8 on December 31, 2025 (`4 \le age < 17`).
   - Line 1 (Qualifying children under age 4): `0`.
   - Line 2: `0 \times \$1,000 = \$0`.
   - Line 3 (Qualifying children age 4 to 16): `1`.
   - Line 4: `1 \times \$330 = \$330`.
   - Line 5: `\$0 + \$330 = \$330`.
   - Line 6: Federal AGI `$21,000` rounded down to nearest `$1,000` = `$21,000`.
   - Line 7: Less than HOH threshold (`$75,000`) $\implies \$0$.
   - Line 8: `\$0 \times 1.65% = \$0`.
   - Line 9 (Empire State Child Credit): `Line 5 - Line 8 = $330 - $0 = $330`.
   - Form IT-201 Line 63 receives **`$330`**.

---

## Scenario NC4: Low-Income Senior Renter Claiming Form IT-214 (Real Property Tax Credit, Line 67)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York State (Monroe County, Rochester; school district "Rochester City School District", code "556"). Occupied the same apartment residence for all 12 months of 2025 (`Line 2 = Yes`). Nonresident of NYC and Yonkers (`Items D2, E, F = blank/No`).
- **Age / Senior Status:** `Arthur Pendelton` (SSN `000-00-4441`, DOB `09/14/1958`, age 67 on Dec 31, 2025; age 65 or older on January 1, 2026). Qualifies to enter identifying information on Form IT-214 Line 7, triggering computation under Table A (taxpayers age 65 or older). <!-- pii-ok: synthetic test fixture -->
- **Federal Dependency:** Cannot be claimed as a dependent on another return (`Item C = No`; Form IT-214 Line 4 = No).
- **Rental Facts:**
  - Total rent paid during 2025: `$4,800` (`$400`/month for 12 months).
  - Utility/furnishing inclusion: Rent does *not* include charges for heat, gas, electricity, furnishings, or board (`100%` factor on Form IT-214 Line 12).
  - Average monthly adjusted rent: `$4,800 / 12 = $400` (meets the statutory `≤ $450` limit on Line 13).
  - Real property owned: `$0` (meets the statutory `≤ $85,000` market value limit on Line 3).
  - Not public/tax-exempt housing (`Line 5 = No`); not in a nursing home (`Line 6 = No`).
- **Source Documents:**
  - Form W-2: Part-time employment "Rochester Community Arts Corp", Box 1 wages `$12,000`, Box 2 federal withholding `$0`, Box 15 `NY`, Box 16 state wages `$12,000`, Box 17 NYS withholding `$150`.
- **Federal Form 1040 Lines:**
  - Line 1z (Wages): `$12,000`
  - Line 11 (Federal AGI): `$12,000` (`≤ $18,000` statutory limit for Form IT-214).

---

### 2. Form IT-201 Line-by-Line Table (NC4)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in foreign country | No | No foreign financial accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | No living quarters maintained in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item H** | Dependents | 0 | No dependents | `IT-201-I (2025) p. 6, Item H` |
| **Line 1** | Wages, salaries, tips, etc. | `$12,000` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$12,000` | Sum of lines 1–11 and 13–16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$12,000` | Line 17 minus Line 18 (`$12,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY addition total | `$12,000` | Line 19 (`$12,000`) + additions lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | NY subtraction total | `$0` | Lines 25–31 (`$0`) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$12,000` | Line 24 minus Line 32 (`$12,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Single standard deduction table | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$4,000` | Line 33 minus Line 34 (`$12,000 - $8,000`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$4,000` | Line 35 minus Line 36 (`$4,000 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$4,000` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$161` | 2025 NYS Tax Table: `$4,000`–`$4,050`, Single column | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$45` | Table 1 (Single), FAGI `$12,000` (`$7,000`–`$20,000`) | `IT-201-I (2025) p. 12, Household credit table 1` |
| **Line 43** | Total nonrefundable credits | `$45` | Line 40 (`$45`) + lines 41–42 (`$0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$116` | Line 39 minus Line 43 (`$161 - $45`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$116` | Line 44 (`$116`) + Line 45 (`$0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Nonresident of NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | Mandatory zero entry | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$116` | Sum of lines 46, 58, 59, 60 (`$116 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$116` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 67** | Real property tax credit | `$200` | Form IT-214 Line 20 (Senior renter, Table A) | `nys.blank.it214.2025 p. 2, Line 20; p. 3, Table A`; `nys.it201i.2025 p. 19` |
| **Line 72** | Total NYS tax withheld | `$150` | Form W-2 Box 17 state withholding | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments and credits | `$350` | Sum of lines 63–75 (`$200 + $150`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$234` | Line 76 minus Line 62 (`$350 - $116`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$234` | Line 77 minus Line 79 (`$234 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Credit Schedule Arithmetic and Derivations (NC4)

#### Form IT-214 (Real Property Tax Credit for Homeowners and Renters)
1. **Eligibility Questions (`nys.blank.it214.2025 p. 1, Lines 1–6; nys.it214i.2025 pp. 1–2`):**
   - Line 1: NYS resident for all of 2025? **Yes**.
   - Line 2: Occupied the same residence for at least 6 months? **Yes** (12 months).
   - Line 3: Own real property value $> \$85,000$? **No** (renter, `$0`).
   - Line 4: Claimed as dependent on another's return? **No**.
   - Line 5: Public / tax-exempt housing? **No**.
   - Line 6: Nursing home? **No**.
2. **Senior Identification (`nys.blank.it214.2025 p. 1, Line 7`):**
   - Line 7: Taxpayer `Arthur Pendelton`, SSN `000-00-4441`, DOB `09/14/1958`. <!-- pii-ok: synthetic test fixture -->
   - Age on January 1, 2026 is 67 (`\ge 65`). Triggers Table A.
3. **Excess Federal Adjusted Gross Income (`nys.blank.it214.2025 p. 1, Lines 8–10`):**
   - Line 8: Federal AGI = `$12,000` (`\le \$18,000` statutory limit).
   - Line 9 (Table 1 rate lookup): For FAGI `$12,000` (bracket `$11,001` to `$14,000`), rate is **`0.060`** (`nys.blank.it214.2025 p. 3, Table 1`).
   - Line 10: `Line 8 \times Line 9 = $12,000 \times 0.060 = \$720`.
4. **Compute Real Property Tax — Renters (`nys.blank.it214.2025 p. 2, Lines 11–14`):**
   - Line 11 (Total rent paid): `$4,800`.
   - Line 12 (Adjusted rent): Rent includes none of the specified utilities/furnishings (`100%` factor) $\implies `1.00 \times \$4,800 = \$4,800`$.
   - Line 13 (Average monthly adjusted rent): `Line 12 / 12 months = $4,800 / 12 = \$400`. Meets condition `\$400 \le \$450`.
   - Line 14 (Real property tax equivalent): `Line 12 \times 25% = $4,800 \times 0.25 = \$1,200`.
5. **Credit Amount Determination (`nys.blank.it214.2025 p. 2, Lines 18–20; p. 3, Table A`):**
   - Line 18: Amount from Line 14 = **`$1,200`** (`> \$0`).
   - Line 19: Amount from Line 10 = **`$720`**.
   - Threshold condition check: Line 19 (`$720`) is less than Line 18 (`$1,200`) $\implies$ credit is allowed!
   - Line 20 (Credit amount): Because an entry was made on Line 7 (taxpayer age 65+), Table A applies. In Table A, for Line 8 amount `$12,000` (bracket `$11,001` to `$14,000`), credit is **`$200`**.
   - Form IT-201 Line 67 receives **`$200`**.

---

## Scenario NC5: Resident Family Paying Undergraduate College Tuition Claiming Form IT-272 (College Tuition Credit, Line 68)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Full-year residents of New York State (Albany County, Delmar; school district "Bethlehem Central School District", code "047"). Nonresident of NYC and Yonkers (`Items D2, E, F = blank/No`).
- **Federal Dependency:** Cannot be claimed as dependents (`Item C = No`).
- **Federal Itemization:** Standard deduction taken (`Item B = No`).
- **Dependent / College Student (Item H = 1):**
  - `Jessica Hayes` (Daughter, SSN `000-00-5553`, DOB `10/14/2005`, age 20 on Dec 31, 2025). Full-time undergraduate student at University at Albany, State University of New York (SUNY). Claimed as a dependent on parents' federal and NY returns. <!-- pii-ok: synthetic test fixture -->
- **Tuition Expenses Facts:**
  - Educational institution: `University at Albany, SUNY` (EIN `14-6013200`, 1400 Washington Ave, Albany NY 12222). <!-- pii-ok: synthetic test fixture -->
  - Degree level: Undergraduate course of study (`Box G = Yes`).
  - Gross qualified undergraduate college tuition paid in 2025: `$8,500`.
  - Scholarships / financial aid received: `$2,500` (NYS Excelsior Scholarship).
  - Net qualified college tuition expenses paid (Form IT-272 Line H): `$8,500 - $2,500 = \$6,000`.
- **Source Documents:**
  - Taxpayer W-2 (Robert): Box 1 wages `$50,000`, Box 2 federal withholding `$4,500`, Box 15 `NY`, Box 16 `$50,000`, Box 17 NYS withholding `$2,400`.
  - Spouse W-2 (Linda): Box 1 wages `$35,000`, Box 2 federal withholding `$2,800`, Box 15 `NY`, Box 16 `$35,000`, Box 17 NYS withholding `$1,400`.
  - Total wages / Federal AGI: `$85,000`. Total NY withholding: `$3,800`.

---

### 2. Form IT-201 Line-by-Line Table (NC5)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Married filing joint (box 2) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in foreign country | No | No foreign financial accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | No living quarters maintained in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item H** | Dependents | 1 | `Jessica Hayes`, Daughter, SSN `000-00-5553`, DOB `10/14/2005` | `IT-201-I (2025) p. 6, Item H` | <!-- pii-ok: synthetic test fixture -->
| **Line 1** | Wages, salaries, tips, etc. | `$85,000` | From federal Form 1040 line 1z (`$50,000 + $35,000`) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$85,000` | Sum of lines 1–11 and 13–16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 19** | Federal adjusted gross income | `$85,000` | Line 17 minus Line 18 (`$85,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY addition total | `$85,000` | Line 19 (`$85,000`) + additions lines 20–23 (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | NY subtraction total | `$0` | Lines 25–31 (`$0`) | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$85,000` | Line 24 minus Line 32 (`$85,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$16,050` | Married filing jointly standard deduction table | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$68,950` | Line 33 minus Line 34 (`$85,000 - $16,050`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$1,000` | 1 dependent in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$67,950` | Line 35 minus Line 36 (`$68,950 - $1,000`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$67,950` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$3,405` | 2025 NYS Tax Rate Schedule for MFJ: `$1,202 + 5.5% \times ($67,950 - $27,900) = $3,404.75 \implies \$3,405` | `IT-201-I (2025) p. 12, Line 39; p. 33, Schedule II` |
| **Line 40** | NYS household credit | `$0` (blank) | FAGI `$85,000 > \$32,000` ceiling; no credit allowed | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$0` | Line 40 (`$0`) + lines 41–42 (`$0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$3,405` | Line 39 minus Line 43 (`$3,405 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$3,405` | Line 44 (`$3,405`) + Line 45 (`$0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC/Yonkers/MCTMT taxes | `$0` (blank) | Nonresident of NYC and Yonkers, no MCTMT | `IT-201-I (2025) pp. 13–18, Lines 47–58` |
| **Line 59** | Sales or use tax | `$0` | Mandatory zero entry | `IT-201-I (2025) p. 19, Line 59` |
| **Line 61** | Total NYS, NYC, Yonkers, sales tax | `$3,405` | Sum of lines 46, 58, 59, 60 (`$3,405 + $0 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$3,405` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 68** | College tuition credit | `$240` | Form IT-272 Part 3 Line 7 (`$6,000 \times 4%`) | `nys.blank.it272.2025 p. 2, Line 7`; `nys.it272i.2025 p. 1`; `nys.it201i.2025 p. 20` |
| **Line 72** | Total NYS tax withheld | `$3,800` | Form W-2 Box 17 state withholding (`$2,400 + $1,400`) | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments and credits | `$4,040` | Sum of lines 63–75 (`$240 + $3,800`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$635` | Line 76 minus Line 62 (`$4,040 - $3,405`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$635` | Line 77 minus Line 79 (`$635 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Credit Schedule Arithmetic and Derivations (NC5)

#### Form IT-272 (Claim for College Tuition Credit or Itemized Deduction)
1. **Eligibility Questions (`nys.blank.it272.2025 p. 1, Lines 1–2; nys.it272i.2025 p. 1`):**
   - Line 1: Claimed as a dependent on another taxpayer's NYS return? **No**.
   - Line 2: Were you (and spouse if MFJ) a New York State resident for all of 2025? **Yes**.
2. **Part 1: Student Information (`nys.blank.it272.2025 p. 1; nys.it272i.2025 pp. 1–2`):**
   - Box A: `Jessica Hayes`, SSN `000-00-5553`, DOB `10/14/2005`. <!-- pii-ok: synthetic test fixture -->
   - Box D: Student claimed as a dependent on NYS return? **Yes**.
   - Box E: EIN `14-6013200`. <!-- pii-ok: synthetic test fixture -->
   - Box F: Name of institution: `University at Albany, SUNY`.
   - Box G: Were expenses for undergraduate tuition? **Yes**.
   - Line H (Qualified college tuition expenses paid): Gross tuition `$8,500` minus Excelsior scholarship `$2,500` = **`$6,000`**.
   - Line I: Lesser of Line H (`$6,000`) or `$10,000` = **`$6,000`**.
3. **Total Qualified Tuition (`nys.blank.it272.2025 p. 1, Line 3`):**
   - Line 3: Total of Line I amounts across all eligible students = **`$6,000`**.
4. **Part Selection Rule (`nys.blank.it272.2025 p. 2`):**
   - Because Line 3 (`$6,000`) is $\ge \$5,000$, skip Part 2 and complete Part 3.
5. **Part 3: Credit Calculation (`nys.blank.it272.2025 p. 2, Lines 6–7`):**
   - Line 6: Enter amount from Line 3 = **`$6,000`**.
   - Line 7: Multiply Line 6 by `4% (0.04)`:
     $$\text{Line 7} = \$6,000 \times 0.04 = \$240.00$$
   - Taxpayers took the standard deduction on Form IT-201 Line 34 and do not elect the itemized deduction in Part 4.
   - Form IT-201 Line 68 receives **`$240`**.

---

## Verification Log

- **Date:** 2026-11-14
- **Verifier:** Antigravity (independent second agent per `docs/CONVENTIONS.md#form-specs` two-person rule)
- **Scenarios Recomputed and Verified:** `NC1`, `NC2`, `NC3`, `NC4`, `NC5`
- **Result:** 100% verified against primary cached sources in `research/cache/` (`nys.blank.it213.2025`, `nys.it213i.2025`, `nys.blank.it214.2025`, `nys.it214i.2025`, `nys.blank.it215.2025`, `nys.it215i.2025`, `nys.blank.it216.2025`, `nys.it216i.2025`, `nys.blank.it272.2025`, `nys.it272i.2025`, `nys.it201i.2025`, `nys.taxtables-it201.2025`, `irs.p596.2025`). Zero arithmetic errors, zero table lookup discrepancies, and zero formula errors found.

### Recomputation Findings by Scenario:
1. **Scenario NC1 (HOH, Albany NY, Leo Lin <!-- pii-ok: synthetic test fixture -->, age 3):**
   - Federal AGI / NYAGI: `$24,000`. Standard deduction: `$11,200`. Dependent exemption: `$1,000`. Taxable income: `$11,800`.
   - Form IT-201 Line 39 NYS tax from 2025 NYS Tax Table row `$11,800`–`$11,850` HOH column: `$473`.
   - Form IT-201 Line 40 NYS household credit from Table 2 FAGI `$24,000` 2 persons: `$60`. Net NYS tax Line 44/62: `$413`.
   - Form IT-213: 1 child under 4 yields `$1,000`. FAGI `$24,000 < $75,000` HOH threshold $\implies$ phaseout `$0`. Line 63 = `$1,000`.
   - Form IT-215: Federal EIC from `irs.p596.2025 p. 32` row `$24,000`–`$24,050` = `$4,220`. Tentative NYS EIC: `$4,220 \times 0.30 = $1,266.00`. Worksheet B Line 5 = `$473`. Household credit reduction: `min($473, $60) = $60`. Allowable NYS EIC Line 16 / Line 65 = `$1,266 - $60 = $1,206`.
   - Payments & Credits Line 76: `$1,000 + $1,206 + $600 = $2,806`.
   - Overpayment / Refund Line 77/78: `$2,806 - $413 = $2,393`. Exactly matches.
2. **Scenario NC2 (MFJ, Buffalo NY, Emma <!-- pii-ok: synthetic test fixture --> age 2 & Noah <!-- pii-ok: synthetic test fixture --> age 6):**
   - Federal AGI / NYAGI: `$58,000`. Standard deduction: `$16,050`. Dependent exemptions (2): `$2,000`. Taxable income: `$39,950`.
   - Form IT-201 Line 39 NYS tax from 2025 NYS Tax Table row `$39,950`–`$40,000` MFJ column: `$1,866`.
   - Form IT-201 Line 40 NYS household credit: `$0` (FAGI `$58,000 > $32,000` ceiling). Total tax Line 62: `$1,866`.
   - Form IT-213: 1 child under 4 (`$1,000`) + 1 child age 6 (`$330`) = `$1,330`. FAGI `$58,000 < $110,000` MFJ threshold $\implies$ Line 63 = `$1,330`.
   - Form IT-216: Childcare paid `$6,400`, statutory cap for 2 persons is `$6,000`. Taxpayer wages `$32,000`, spouse wages `$26,000` $\implies$ Line 8 = `$6,000`. FAGI `$58,000 > $43,000` $\implies$ Table for line 10 decimal = `0.20`. Line 11/12 base = `$6,000 \times 0.20 = $1,200`. NYAGI `$58,000` in bracket "57,800 - 58,000" of NYS Limitation Table $\implies$ decimal = `0.737`. Line 14 / Line 64 = `round_dollars($1,200 \times 0.737) = $884`.
   - Payments & Credits Line 76: `$1,330 + $884 + $2,000 = $4,214`.
   - Overpayment / Refund Line 77/78: `$4,214 - $1,866 = $2,348`. Exactly matches.
3. **Scenario NC3 (HOH full-year NYC resident, Brooklyn NY, Marcus <!-- pii-ok: synthetic test fixture --> age 8):**
   - Federal AGI / NYAGI: `$21,000`. Standard deduction: `$11,200`. Dependent exemption: `$1,000`. Taxable income: `$8,800`.
   - Form IT-201 Line 39 NYS tax from 2025 NYS Tax Table row `$8,800`–`$8,850` HOH column: `$353`.
   - Form IT-201 Line 40 NYS household credit (Table 2 FAGI `$21,000` 2 persons): `$70`. Net NYS tax Line 44/46: `$283`.
   - Form IT-201 Line 47a NYC resident tax from NYC Tax Table row `$8,800`–`$8,850` HOH column: `$272`.
   - Form IT-201 Line 48 NYC household credit (Table 5 FAGI `$21,000` 2 persons): `$20`. Net NYC tax Line 49/58: `$252`.
   - Total tax Line 62: `$283 + $252 = $535`.
   - Form IT-213: 1 child age 8 (`$330`). FAGI `$21,000 < $75,000` threshold $\implies$ Line 63 = `$330`.
   - Form IT-215 NYS EIC: Federal EIC from `irs.p596.2025 p. 31` row `$21,000`–`$21,050` = `$4,328`. Tentative NYS EIC: `$4,328 \times 0.30 = $1,298.40`. Household credit reduction: `min($353, $70) = $70`. Line 16 / Line 65 = `round_dollars($1,298.40 - $70) = $1,228`.
   - Form IT-215 NYC EIC: NYAGI `$21,000` in bracket `$20,000`–`$22,500` (subtrahend `$19,999`, base `0.20`). NYC rate = `0.20 - round_4dp(($21,000 - $19,999) \times 0.00002) = 0.20 - 0.0200 = 0.1800` (`18.00%`). Worksheet C Line 3 / Line 70 = `round_dollars($4,328 \times 0.1800) = $779`.
   - Form IT-201 Line 69 NYC school tax credit: Table 1 HOH income $\le \$250,000 \implies \$63$; Line 69a rate reduction: $\$8,800 \times 0.171\% = \$15.048 \implies \$15$.
   - Payments & Credits Line 76: `$330 + $1,228 + $63 + $15 + $779 + $500 + $400 = $3,315` (`$3,300` excluding Line 69a).
   - Overpayment / Refund Line 77/78: `$3,315 - $535 = $2,780` (`$2,765` excluding Line 69a). Exactly matches.
4. **Scenario NC4 (Single senior renter age 67, Rochester NY, Arthur <!-- pii-ok: synthetic test fixture -->):**
   - Federal AGI / NYAGI: `$12,000`. Standard deduction: `$8,000`. Dependent exemptions: `$0`. Taxable income: `$4,000`.
   - Form IT-201 Line 39 NYS tax from 2025 NYS Tax Table row `$4,000`–`$4,050` Single column: `$161`.
   - Form IT-201 Line 40 NYS household credit (Table 1 FAGI `$12,000` Single): `$45`. Net NYS tax Line 44/62: `$116`.
   - Form IT-214: FAGI `$12,000 \le $18,000` ceiling. Line 9 Table 1 rate = `0.060`. Line 10 threshold amount = `$12,000 \times 0.060 = $720`. Rent paid `$4,800` (no utilities included, 100% factor). Monthly adjusted rent `$400 \le $450` ceiling. Line 14 real property tax equivalent = `$4,800 \times 0.25 = $1,200`. Since Line 18 (`$1,200`) > Line 19 (`$720`), credit is allowed. Taxpayer age 67 on Dec 31, 2025 ($\ge 65$ on Jan 1, 2026) entered on Line 7 $\implies$ Table A applies. Table A row `$11,001`–`$14,000` credit = `$200`. Form IT-201 Line 67 receives `$200`.
   - Payments & Credits Line 76: `$200 + $150 = $350`.
   - Overpayment / Refund Line 77/78: `$350 - $116 = $234`. Exactly matches.
5. **Scenario NC5 (MFJ, Delmar NY, undergraduate college student Jessica <!-- pii-ok: synthetic test fixture --> age 20):**
   - Federal AGI / NYAGI: `$85,000`. Standard deduction: `$16,050`. Dependent exemption (1): `$1,000`. Taxable income: `$67,950`.
   - Form IT-201 Line 39 NYS tax from 2025 NYS Tax Rate Schedule II (MFJ): `$1,202 + 5.5% \times ($67,950 - $27,900) = $1,202 + $2,202.75 = $3,404.75 \implies \$3,405`.
   - Form IT-201 Line 40 NYS household credit: `$0` (FAGI `$85,000 > $32,000` ceiling). Total tax Line 62: `$3,405`.
   - Form IT-272: Gross undergraduate tuition `$8,500` minus Excelsior scholarship `$2,500` = net qualified tuition `$6,000` ($\le \$10,000$ cap). Line 3 = `$6,000 \ge $5,000` $\implies$ Part 3 applies. Line 7 college tuition credit = `$6,000 \times 4% = $240`. Form IT-201 Line 68 receives `$240`.
   - Payments & Credits Line 76: `$240 + $3,800 = $4,040`.
   - Overpayment / Refund Line 77/78: `$4,040 - $3,405 = $635`. Exactly matches.


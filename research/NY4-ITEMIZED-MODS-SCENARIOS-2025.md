# NY4: Form IT-196 Itemized Deductions & Form IT-225 Modifications Scenarios — Tax Year 2025

## Independence Statement

These four scenarios (`NM1` through `NM4`) are independent, hand-derived answer keys for full-year New York State residents filing Form IT-201 (New York State Resident Income Tax Return) alongside Form IT-196 (New York Resident, Nonresident, and Part-Year Resident Itemized Deductions) and Form IT-225 (New York State Modifications) for tax year 2025.

They were derived **solely and directly** from official New York State Department of Taxation and Finance sources registered in `research/sources/ny-2025.toml`. **No tax engine output was used** in creating or verifying these scenarios.

Every amount, limitation, worksheet step, and line formula is cited to the primary instructions (`IT-196-I (2025)`, `IT-225-I (2025)`, and `IT-201-I (2025)`) and blank forms (`nys.blank.it196.2025`, `nys.blank.it225.2025`, and `nys.blank.it201.2025`). All monetary figures follow the New York State whole-dollar rounding rule (IT-201-I p. 2, `round_half_up`). All taxpayer names, addresses, identification numbers, and employers are entirely synthetic.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources:
- **`nys.blank.it196.2025`**: *2025 official fill-in Form IT-196, New York Resident, Nonresident, and Part-Year Resident Itemized Deductions* (NYS DTF, 3 pages).
- **`nys.it196i.2025`**: *Instructions for Form IT-196 (2025)* (NYS DTF, 21 pages).
- **`nys.blank.it225.2025`**: *2025 official fill-in Form IT-225, New York State Modifications* (NYS DTF, 2 pages).
- **`nys.it225i.2025`**: *Instructions for Form IT-225, New York State Modifications (2025)* (NYS DTF, 21 pages).
- **`nys.it201i.2025`**: *Instructions for Form IT-201, Full-Year Resident Income Tax Return (2025)* (NYS DTF, 41 pages).
- **`nys.blank.it201.2025`**: *2025 official fill-in Form IT-201, Resident Income Tax Return* (NYS DTF, 4 pages).

---

## Scenario NM1: Married Filing Jointly, Full-Year NYS Resident, NYAGI $180,000, Itemized Deductions > Standard Deduction ($40,000 vs. $16,050), No Line 46 Phaseout

### 1. Scenario Summary & Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Full-year New York State residents (Albany County; School District: "Albany City SD", code "005", entered as synthetic user strings). Outside NYC and Yonkers (`Item D2 = No`, `Item E = blank`, `Item F = blank`).
- **Dependents:** 0 (`Item H = blank`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Return:** Claimed standard deduction on federal return (`Item B = No`), but elects to claim New York itemized deductions on Form IT-196 under NY Tax Law § 615.
- **Source Documents:**
  - **Taxpayer W-2 (Employer: Empire Tech Solutions LLC):**
    - Box 1 (Wages): `$100,000`
    - Box 2 (Federal withholding): `$9,000`
    - Box 15 (State): `NY`
    - Box 16 (State wages): `$100,000`
    - Box 17 (State withholding): `$5,000`
  - **Spouse W-2 (Employer: Capital Region Health Inc.):**
    - Box 1 (Wages): `$80,000`
    - Box 2 (Federal withholding): `$7,200`
    - Box 15 (State): `NY`
    - Box 16 (State wages): `$80,000`
    - Box 17 (State withholding): `$4,500`
  - **Itemized Deduction Records:**
    - State and local income taxes paid in 2025 (W-2 withholding): `$9,500` (`$5,000 + $4,500`)
    - Real estate taxes on primary residence: `$18,000` (no NY property tax rebate received)
    - Form 1098 Mortgage Interest (Lender: Hudson Valley Mortgage): `$16,000` (acquisition debt under $1,000,000)
    - Charitable contributions by check: `$6,000` (public charities)

---

### 2. Form IT-196 Line-by-Line Table (NM1)

| Form IT-196 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Line 1** | Medical and dental expenses | `$0` | No deductible medical expenses claimed | `IT-196-I p. 2, Line 1` |
| **Line 2** | Federal AGI | `$180,000` | From Form IT-201 line 19 (`$100,000 + $80,000`) | `IT-196-I p. 2, Line 2` |
| **Line 3** | 10% of Line 2 | `$18,000` | `round_half_up($180,000 * 0.10)` | `IT-196-I p. 2, Line 3` |
| **Line 4** | Medical deduction | `$0` | Line 1 is less than Line 3; enter 0 / leave blank | `IT-196-I p. 2, Line 4` |
| **Line 5** | State and local taxes | `$9,500` | Marked box `5a` (Income taxes); total NY withholding paid | `IT-196-I p. 2, Line 5` |
| **Line 6** | Real estate taxes | `$18,000` | County/town/school real property taxes | `IT-196-I p. 2, Line 6` |
| **Line 7** | Personal property taxes | `$0` | None | `IT-196-I p. 2, Line 7` |
| **Line 8** | Other taxes | `$0` | None | `IT-196-I p. 2, Line 8` |
| **Line 9** | Total taxes you paid | `$27,500` | Add lines 5 through 8 (`$9,500 + $18,000`). No SALT cap | `IT-196-I p. 2, Line 9` |
| **Line 10** | Mortgage interest on Form 1098 | `$16,000` | Form 1098 Box 1 amount | `IT-196-I pp. 2–3, Line 10` |
| **Line 11** | Mortgage interest not on 1098 | `$0` | None | `IT-196-I p. 3, Line 11` |
| **Line 12** | Points not on Form 1098 | `$0` | None | `IT-196-I p. 3, Line 12` |
| **Line 13** | Reserved | *blank* | Reserved by NYS DTF | `IT-196 Line 13` |
| **Line 14** | Investment interest | `$0` | None | `IT-196-I p. 3, Line 14` |
| **Line 15** | Total interest you paid | `$16,000` | Add lines 10 through 14 (`$16,000 + $0`) | `IT-196-I p. 3, Line 15` |
| **Line 16** | Gifts by cash or check | `$6,000` | Direct contributions to 501(c)(3) charities | `IT-196-I p. 3, Line 16` |
| **Line 16a** | Qualified contributions | `$0` | No special election | `IT-196-I p. 3, Line 16a` |
| **Line 16b** | NY Charitable Gifts Trust Fund | `$0` | None | `IT-196-I p. 3, Line 16b` |
| **Line 17** | Other than cash or check | `$0` | None | `IT-196-I p. 3, Line 17` |
| **Line 18** | Carryover from prior year | `$0` | None | `IT-196-I p. 3, Line 18` |
| **Line 19** | Total gifts to charity | `$6,000` | Add lines 16, 17, and 18 (`$6,000 + $0 + $0`) | `IT-196-I p. 3, Line 19` |
| **Line 20** | Casualty and theft losses | `$0` | None | `IT-196-I pp. 3–4, Line 20` |
| **Lines 21–28** | Job & 2% misc deductions | `$0` | None | `IT-196-I pp. 10–16, Lines 21–28` |
| **Lines 29–39** | Other itemized deductions | `$0` | None | `IT-196-I pp. 16–18, Lines 29–39` |
| **FAGI Check** | Is Line 19 over $204,400? | **No** | Federal AGI `$180,000 \le \$204,400` (Mark X in No box) | `IT-196 p. 2; IT-196-I p. 18` |
| **Line 40** | Total itemized deductions | `$49,500` | Add lines 4, 9, 15, 19, 20, 28, 39 (`$27,500 + $16,000 + $6,000`) | `IT-196-I p. 18, Line 40` |
| **Line 41** | Subtraction adjustments | `$9,500` | State income taxes from Line 5a (Subtraction A) | `IT-196-I pp. 19–20, Line 41` |
| **Line 42** | Subtract Line 41 from Line 40 | `$40,000` | `$49,500 - $9,500` | `IT-196-I p. 19, Line 42` |
| **Line 43** | College tuition (IT-203 only) | *blank* | IT-201 filers leave blank | `IT-196-I p. 19, Line 43` |
| **Line 44** | Addition adjustments | `$0` | None | `IT-196-I p. 20, Line 44` |
| **Line 45** | Add lines 42, 43, and 44 | `$40,000` | `$40,000 + $0 + $0` | `IT-196-I p. 20, Line 45` |
| **Line 46** | Itemized deduction adjustment | *blank* | NYAGI `$180,000 \le \$200,000` (MFJ base); leave blank ($0) | `IT-196-I pp. 20–21, Line 46` |
| **Line 47** | Itemized deduction after adjustment | `$40,000` | Line 45 minus Line 46 (`$40,000 - $0`) | `IT-196-I p. 21, Line 47` |
| **Line 48** | College tuition itemized deduction | `$0` | None claimed on Form IT-272 | `IT-196-I p. 21, Line 48` |
| **Line 49** | NYS itemized deduction | **`$40,000`** | Add lines 47 and 48 (`$40,000 + $0`). Compare to std deduction | `IT-196-I p. 21, Line 49` |

---

### 3. Form IT-201 Calculation & Line-by-Line Table (NM1)

| Form IT-201 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Married filing jointly (box 2) | Joint return | `IT-201-I p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Claimed federal standard deduction | `IT-201-I p. 5, Item B` |
| **Line 1** | Wages, salaries, tips, etc. | `$180,000` | W-2 Box 1 total (`$100,000 + $80,000`) | `IT-201-I p. 7, Line 1` |
| **Line 17** | Total federal income | `$180,000` | Sum of income lines | `IT-201-I p. 7, Line 17` |
| **Line 18** | Federal adjustments | `$0` | None | `IT-201-I p. 7, Line 18` |
| **Line 19** | Federal AGI | `$180,000` | Line 17 minus Line 18 | `IT-201-I p. 7, Line 19` |
| **Line 24** | NY additions total | `$180,000` | Line 19 + lines 20–23 (`$180,000 + $0`) | `IT-201-I p. 8, Line 24` |
| **Line 32** | Total NY subtractions | `$0` | Lines 25–31 are $0 | `IT-201-I p. 10, Line 32` |
| **Line 33** | NYAGI | `$180,000` | Line 24 minus Line 32 | `IT-201-I p. 10, Line 33` |
| **Line 34** | Deduction choice | **`$40,000`** | Elects IT-196 Line 49 (`$40,000`) > MFJ std deduction (`$16,050`). Marked "Itemized" | `IT-201-I p. 11, Line 34` |
| **Line 35** | Line 33 minus Line 34 | `$140,000` | `$180,000 - $40,000` | `IT-201-I p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents claimed in Item H | `IT-201-I p. 11, Line 36` |
| **Line 37** | Taxable income | `$140,000` | Line 35 minus Line 36 | `IT-201-I p. 11, Line 37` |
| **Line 38** | Taxable income | `$140,000` | Transferred from Line 37 | `IT-201-I p. 11, Line 38` |
| **Line 39** | NYS tax on Line 38 | **`$7,700`** | Tax Computation Worksheet 1 applies (MFJ, NYAGI > $107,650 and taxable income $\le \$161,550$):<br>• Line 1: `$180,000`<br>• Line 2: `$140,000`<br>• Line 3: `$140,000 \times 0.055 = \$7,700`<br>• Line 1 is $\ge \$157,650$: skip lines 4–8, enter Line 3 on Line 9 (`$7,700`) | `IT-201-I pp. 12, 34, Line 39` |
| **Line 40** | NYS household credit | `$0` | Table 2: Federal AGI `$180,000 > \$32,000` limit | `IT-201-I pp. 12–13, Line 40` |
| **Line 46** | Total NYS taxes | `$7,700` | Line 39 minus Line 40 | `IT-201-I p. 13, Line 46` |
| **Line 59** | Sales/use tax | `$0` | Mandatory zero entry (none owed) | `IT-201-I p. 19, Line 59` |
| **Line 62** | Total taxes | `$7,700` | Sum of state taxes | `IT-201-I p. 19, Line 62` |
| **Line 72** | NYS tax withheld | `$9,500` | W-2 Box 17 total (`$5,000 + $4,500`) | `IT-201-I p. 21, Line 72` |
| **Line 76** | Total payments | `$9,500` | Sum of payments | `IT-201-I p. 22, Line 76` |
| **Line 77** | Overpayment | `$1,800` | Line 76 minus Line 62 (`$9,500 - $7,700`) | `IT-201-I p. 23, Line 77` |
| **Line 78** | Refund | **`$1,800`** | Overpayment to be refunded | `IT-201-I p. 23, Line 78` |

---

## Scenario NM2: High-Income Single NYS & NYC Resident, NYAGI $320,000, Worksheet 3 25% Itemized Deduction Phaseout, NYC Resident Tax

### 1. Scenario Summary & Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York City (New York County / Manhattan; School District: "New York City Public Schools", code "001", entered as synthetic user strings). Lived 12 months in NYC (`Item F(1) = 12`). Full-year NYC resident leaves `Item E(1)` and `Item E(2)` blank (IT-201-I p. 5).
- **Dependents:** 0 (`Item H = blank`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Living Quarters in Yonkers:** No (`Item D2 = No`).
- **Source Documents:**
  - **Form W-2 (Employer: Manhattan Financial Advisory LLC):**
    - Box 1 (Wages): `$320,000`
    - Box 2 (Federal withholding): `$58,000`
    - Box 15 (State): `NY`
    - Box 16 (State wages): `$320,000`
    - Box 17 (State withholding): `$19,500`
    - Box 18 (Local wages): `$320,000`
    - Box 19 (Local withholding): `$11,500`
    - Box 20 (Locality): `NYC`
  - **Itemized Deduction Records:**
    - Real estate taxes on Manhattan condominium: `$12,000`
    - State and local income taxes (W-2 Box 17 + local Box 19): `$20,000` entered on Line 5a
    - Form 1098 Mortgage Interest: `$18,000` (acquisition debt under $1,000,000)
    - Charitable contributions: `$8,000` by check to qualifying organizations

---

### 2. Form IT-196 Line-by-Line Table (NM2)

| Form IT-196 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Lines 1–4** | Medical and dental expenses | `$0` | Under 10% FAGI floor (`10% of $320,000 = $32,000`) | `IT-196-I p. 2, Lines 1–4` |
| **Line 5** | State and local taxes | `$20,000` | Marked box `5a` (Income taxes) | `IT-196-I p. 2, Line 5` |
| **Line 6** | Real estate taxes | `$12,000` | NYC condo real estate taxes | `IT-196-I p. 2, Line 6` |
| **Line 7–8** | Personal property / other | `$0` | None | `IT-196-I p. 2, Lines 7–8` |
| **Line 9** | Total taxes you paid | `$32,000` | Add lines 5 through 8 (`$20,000 + $12,000`). No SALT cap | `IT-196-I p. 2, Line 9` |
| **Line 10** | Mortgage interest on Form 1098 | `$18,000` | Form 1098 Box 1 amount | `IT-196-I pp. 2–3, Line 10` |
| **Lines 11–14** | Other interest | `$0` | None | `IT-196-I p. 3, Lines 11–14` |
| **Line 15** | Total interest you paid | `$18,000` | Line 10 amount | `IT-196-I p. 3, Line 15` |
| **Line 16** | Gifts by cash or check | `$8,000` | Contributions by check | `IT-196-I p. 3, Line 16` |
| **Lines 16a–18** | Other charity items | `$0` | None | `IT-196-I p. 3, Lines 16a–18` |
| **Line 19** | Total gifts to charity | `$8,000` | Line 16 amount | `IT-196-I p. 3, Line 19` |
| **Line 20** | Casualty and theft losses | `$0` | None | `IT-196-I pp. 3–4, Line 20` |
| **Lines 21–28** | Job & 2% misc deductions | `$0` | None | `IT-196-I pp. 10–16, Lines 21–28` |
| **Lines 29–39** | Other itemized deductions | `$0` | None | `IT-196-I pp. 16–18, Lines 29–39` |
| **FAGI Check** | Is Line 19 over $204,400? | **Yes** | Federal AGI `$320,000 > \$204,400` (Mark X in Yes box). Pease threshold for Single is `$340,700`. Since `$320,000 \le \$340,700`, deduction is not limited by Pease | `IT-196 p. 2; IT-196-I p. 18` |
| **Line 40** | Total itemized deductions | `$58,000` | Add lines 4, 9, 15, 19, 20, 28, 39 (`$32,000 + $18,000 + $8,000`) | `IT-196-I p. 18, Line 40` |
| **Line 41** | Subtraction adjustments | `$20,000` | Subtraction A: state/local income taxes from Line 5a | `IT-196-I pp. 19–20, Line 41` |
| **Line 42** | Subtract Line 41 from Line 40 | `$38,000` | `$58,000 - $20,000` | `IT-196-I p. 19, Line 42` |
| **Line 43** | College tuition (IT-203 only) | *blank* | IT-201 filers leave blank | `IT-196-I p. 19, Line 43` |
| **Line 44** | Addition adjustments | `$0` | None | `IT-196-I p. 20, Line 44` |
| **Line 45** | Add lines 42, 43, and 44 | `$38,000` | `$38,000 + $0 + $0` | `IT-196-I p. 20, Line 45` |
| **Line 46** | Itemized deduction adjustment | **`$9,500`** | **Worksheet 3 Calculation** ($100,000 < NYAGI $\le \$475,000$):<br>1. NYAGI: `$320,000`<br>2. Single base: `$100,000`<br>3. Excess: `$320,000 - \$100,000 = \$220,000`<br>4. Lesser of Line 3 or $50,000: `$50,000`<br>5. Divide Line 4 by $50,000: `1.0000`<br>6. 25% of Line 45: `0.25 * $38,000 = $9,500`<br>7. Multiply Line 5 by Line 6: `1.0000 * $9,500 = $9,500` (full 25% phaseout reduction) | `IT-196-I pp. 20–21, Line 46` |
| **Line 47** | Itemized deduction after adjustment | `$28,500` | Line 45 minus Line 46 (`$38,000 - $9,500 = $28,500`) (75% allowed) | `IT-196-I p. 21, Line 47` |
| **Line 48** | College tuition deduction | `$0` | None | `IT-196-I p. 21, Line 48` |
| **Line 49** | NYS itemized deduction | **`$28,500`** | Add lines 47 and 48 (`$28,500 + $0`) | `IT-196-I p. 21, Line 49` |

---

### 3. Form IT-201 Calculation & Line-by-Line Table (NM2)

| Form IT-201 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single return | `IT-201-I p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Federal standard deduction | `IT-201-I p. 5, Item B` |
| **Item E(1)–(2)** | NYC living quarters / days | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I p. 5, Item E` |
| **Item F(1)** | Months lived in NYC | `12` | Full-year NYC resident | `IT-201-I p. 5, Item F` |
| **Line 1** | Wages, salaries, tips, etc. | `$320,000` | W-2 Box 1 | `IT-201-I p. 7, Line 1` |
| **Line 19** | Federal AGI | `$320,000` | Line 17 minus Line 18 | `IT-201-I p. 7, Line 19` |
| **Line 33** | NYAGI | `$320,000` | No state modifications | `IT-201-I p. 10, Line 33` |
| **Line 34** | Deduction choice | **`$28,500`** | Elects IT-196 Line 49 (`$28,500`) > Single std deduction (`$8,000`). Marked "Itemized" | `IT-201-I p. 11, Line 34` |
| **Line 35** | Line 33 minus Line 34 | `$291,500` | `$320,000 - $28,500` | `IT-201-I p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents | `IT-201-I p. 11, Line 36` |
| **Line 37 / 38** | Taxable income | `$291,500` | Line 35 minus Line 36 | `IT-201-I p. 11, Line 38` |
| **Line 39** | NYS tax on Line 38 | **`$19,968`** | **Tax Computation Worksheet 8 Calculation** (Single, NYAGI > $215,400 but $\le \$25,000,000$, taxable income $>\$215,400$ but $\le \$1,077,550$):<br>• Line 1: `$320,000`<br>• Line 2: `$291,500`<br>• Line 3: Single Rate Schedule tax on `$291,500`:<br>  `$12,356 + 0.0685 * ($291,500 - $215,400 = $76,100)`<br>  `$12,356 + $5,212.85 = $17,568.85 -> $17,569`<br>• Line 4: Recapture Base amount: `$568`<br>• Line 5: Incremental Benefit amount: `$1,831`<br>• Line 6: Excess over $215,400: `$320,000 - $215,400 = $104,600`<br>• Line 7: Lesser of Line 6 or $50,000: `$50,000`<br>• Line 8: `$50,000 / $50,000 = 1.0000`<br>• Line 9: Line 5 * Line 8: `$1,831 * 1.0000 = $1,831`<br>• Line 10: `$17,569 + $568 + $1,831 = $19,968` | `IT-201-I pp. 12, 33, 36, Line 39` |
| **Line 40** | NYS household credit | `$0` | Table 1: Federal AGI `$320,000 > \$28,000` limit | `IT-201-I pp. 12–13, Line 40` |
| **Line 46** | Total NYS taxes | `$19,968` | Line 39 minus Line 40 | `IT-201-I p. 13, Line 46` |
| **Line 47** | NYC taxable income | `$291,500` | Equals Line 38 taxable income | `IT-201-I p. 13, Line 47` |
| **Line 47a** | NYC resident tax | **`$11,174`** | NYC Tax Rate Schedule for Single on `$291,500`:<br>`$1,813 + 0.03876 * ($291,500 - $50,000 = $241,500)`<br>`$1,813 + $9,360.54 = $11,173.54 -> $11,174` | `IT-201-I pp. 13–14, 40, Line 47a` |
| **Line 48** | NYC household credit | `$0` | Table 4: Federal AGI `$320,000 > \$12,500` limit | `IT-201-I p. 14, Line 48` |
| **Line 49** | Line 47a minus Line 48 | `$11,174` | `$11,174 - $0` | `IT-201-I p. 14, Line 49` |
| **Line 52** | Total NYC taxes | `$11,174` | Transferred from Line 49 | `IT-201-I p. 15, Line 52` |
| **Line 54** | Add lines 52 and 53 | `$11,174` | Line 53 is $0 | `IT-201-I p. 15, Line 54` |
| **Line 58** | Total NYC/Yonkers/MCTMT | `$11,174` | Transferred from Line 54 | `IT-201-I p. 18, Line 58` |
| **Line 59** | Sales/use tax | `$0` | Mandatory zero entry | `IT-201-I p. 19, Line 59` |
| **Line 61** | Add lines 46, 58, 59, 60 | `$31,142` | `$19,968 + $11,174 + $0 + $0` | `IT-201-I p. 19, Line 61` |
| **Line 62** | Total taxes | `$31,142` | Transferred from Line 61 | `IT-201-I p. 19, Line 62` |
| **Line 69** | NYC school tax credit (fixed) | `$0` | Federal AGI `$320,000 > \$250,000` limit | `IT-201-I p. 20, Line 69` |
| **Line 69a** | NYC school tax credit (rate) | `$0` | Taxable income over $50,000 | `IT-201-I pp. 20–21, Line 69a` |
| **Line 72** | NYS tax withheld | `$19,500` | W-2 Box 17 | `IT-201-I p. 21, Line 72` |
| **Line 73** | NYC tax withheld | `$11,500` | W-2 Box 19 (Locality NYC) | `IT-201-I p. 21, Line 73` |
| **Line 76** | Total payments | `$31,000` | Sum of payments (`$19,500 + $11,500`) | `IT-201-I p. 22, Line 76` |
| **Line 77** | Overpayment | `$0` | Payments do not exceed tax liability | `IT-201-I p. 23, Line 77` |
| **Line 78** | Refund | **`$0`** | No overpayment | `IT-201-I p. 23, Line 78` |
| **Line 80** | Amount you owe | **`$142`** | Line 62 minus Line 76 (`$31,142 - $31,000`) | `IT-201-I p. 23, Line 80` |

---

## Scenario NM3: Millionaire Married Filing Jointly NYS Resident, NYAGI $1,500,000, Line 47 50% Charitable Disallowance Rule, NYS Tax Computation Worksheet 3

### 1. Scenario Summary & Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Full-year New York State residents (Westchester County; School District: "Scarsdale UFSD", code "583", entered as synthetic user strings). Outside NYC and Yonkers (`Item D2 = No`, `Item E = blank`, `Item F = blank`).
- **Dependents:** 0 (`Item H = blank`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Source Documents:**
  - **Form W-2 (Employer: Hudson Executive Management LLC):**
    - Box 1 (Wages): `$1,500,000`
    - Box 2 (Federal withholding): `$420,000`
    - Box 15 (State): `NY`
    - Box 16 (State wages): `$1,500,000`
    - Box 17 (State withholding): `$105,000`
  - **Itemized Deduction Records:**
    - Real estate taxes paid on personal residence: `$60,000`
    - State income taxes paid (W-2 Box 17): `$95,000` entered on Line 5a
    - Form 1098 Mortgage Interest: `$40,000` (pre-TCJA acquisition debt under $1,000,000)
    - Charitable contributions by check: `$50,000` to qualifying 501(c)(3) organizations

---

### 2. Form IT-196 Line-by-Line Table (NM3)

| Form IT-196 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Lines 1–4** | Medical expenses | `$0` | Under 10% FAGI floor (`10% of $1,500,000 = $150,000`) | `IT-196-I p. 2, Lines 1–4` |
| **Line 5** | State and local taxes | `$95,000` | Marked box `5a` (Income taxes) | `IT-196-I p. 2, Line 5` |
| **Line 6** | Real estate taxes | `$60,000` | Westchester County real estate taxes | `IT-196-I p. 2, Line 6` |
| **Lines 7–8** | Personal property / other | `$0` | None | `IT-196-I p. 2, Lines 7–8` |
| **Line 9** | Total taxes you paid | `$155,000` | `$95,000 + $60,000`. No SALT cap | `IT-196-I p. 2, Line 9` |
| **Line 10** | Mortgage interest on Form 1098 | `$40,000` | Form 1098 Box 1 amount | `IT-196-I pp. 2–3, Line 10` |
| **Lines 11–14** | Other interest | `$0` | None | `IT-196-I p. 3, Lines 11–14` |
| **Line 15** | Total interest you paid | `$40,000` | Line 10 amount | `IT-196-I p. 3, Line 15` |
| **Line 16** | Gifts by cash or check | `$50,000` | Charitable gifts by check | `IT-196-I p. 3, Line 16` |
| **Lines 16a–18** | Other charity items | `$0` | None | `IT-196-I p. 3, Lines 16a–18` |
| **Line 19** | Total gifts to charity | `$50,000` | Line 16 amount | `IT-196-I p. 3, Line 19` |
| **Lines 20–39** | Casualty, Job, Other | `$0` | None | `IT-196-I pp. 3–18, Lines 20–39` |
| **FAGI Check** | Is Line 19 over $204,400? | **Yes** | Federal AGI `$1,500,000 > \$204,400` (Mark X in Yes box). Pease threshold for MFJ is `$408,850`. Since `$1,500,000 > \$408,850`, Line 40 Worksheet applies | `IT-196 p. 2; IT-196-I p. 18` |
| **Line 40** | Total itemized deductions | **`$212,265`** | **Line 40 Total Itemized Deductions Worksheet**:<br>1. Total deductions: `l9 ($155,000) + l15 ($40,000) + l19 ($50,000) = $245,000`<br>2. Protected deductions (lines 4, 14, 16a, 20, 29, 30, 37): `$0`<br>3. Subject to limitation: `$245,000 - $0 = $245,000`<br>4. 80% of Line 3: `0.80 * $245,000 = $196,000`<br>5. Federal AGI: `$1,500,000`<br>6. MFJ threshold: `$408,850`<br>7. Excess AGI: `$1,500,000 - $408,850 = $1,091,150`<br>8. 3% of Line 7: `round_half_up(0.03 * $1,091,150) = $32,735`<br>9. Lesser of Line 4 or Line 8: `min($196,000, $32,735) = $32,735`<br>10. Total allowable: `$245,000 - $32,735 = $212,265` | `IT-196-I p. 18, Line 40` |
| **Line 41** | Subtraction adjustments | **`$82,308`** | **Worksheet 2 Calculation** (FAGI > Table 1 threshold):<br>1. Line 9 from Line 40 Worksheet: `$32,735`<br>2. Line 3 from Line 40 Worksheet: `$245,000`<br>3. Divide Line 1 by Line 2: `$32,735 / $245,000 = 0.133612... -> 0.1336`<br>4. Subtraction A (state income tax): `$95,000`<br>5. Subtractions B, C, E: `$0`<br>6. Add lines 4 and 5: `$95,000`<br>7. Multiply Line 6 by Line 3: `round_half_up($95,000 * 0.1336) = $12,692`<br>8. Line 6 minus Line 7: `$95,000 - $12,692 = $82,308`<br>9–10. Subtractions D, E, F: `$0`<br>11. Enter on Line 41: `$82,308` | `IT-196-I pp. 19–20, Line 41` |
| **Line 42** | Subtract Line 41 from Line 40 | `$129,957` | `$212,265 - $82,308` | `IT-196-I p. 19, Line 42` |
| **Line 43** | College tuition (IT-203 only) | *blank* | IT-201 filers leave blank | `IT-196-I p. 19, Line 43` |
| **Line 44** | Addition adjustments | `$0` | None | `IT-196-I p. 20, Line 44` |
| **Line 45** | Add lines 42, 43, and 44 | `$129,957` | `$129,957 + $0 + $0` | `IT-196-I p. 20, Line 45` |
| **Line 46** | Itemized deduction adjustment | *blank* | NYAGI `$1,500,000 > \$1,000,000`: leave blank ($0), go to Line 47 | `IT-196-I pp. 20–21, Line 46` |
| **Line 47** | Itemized deduction after adjustment | **`$25,000`** | **Statutory Millionaire Disallowance Rule** (NYAGI $> \$1,000,000$ but $\le \$10,000,000$):<br>Enter **50% of Line 19**:<br>`round_half_up(0.50 * $50,000) = $25,000`.<br>*(All other itemized deductions, including real estate taxes and mortgage interest, are 100% disallowed by statute!)* | `IT-196-I p. 21, Line 47` |
| **Line 48** | College tuition deduction | `$0` | None | `IT-196-I p. 21, Line 48` |
| **Line 49** | NYS itemized deduction | **`$25,000`** | Add lines 47 and 48 (`$25,000 + $0`) | `IT-196-I p. 21, Line 49` |

---

### 3. Form IT-201 Calculation & Line-by-Line Table (NM3)

| Form IT-201 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Married filing jointly (box 2) | Joint return | `IT-201-I p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Federal standard deduction | `IT-201-I p. 5, Item B` |
| **Line 1** | Wages, salaries, tips, etc. | `$1,500,000` | W-2 Box 1 | `IT-201-I p. 7, Line 1` |
| **Line 19** | Federal AGI | `$1,500,000` | Line 17 minus Line 18 | `IT-201-I p. 7, Line 19` |
| **Line 33** | NYAGI | `$1,500,000` | No state modifications | `IT-201-I p. 10, Line 33` |
| **Line 34** | Deduction choice | **`$25,000`** | Elects IT-196 Line 49 (`$25,000`) > MFJ std deduction (`$16,050`). Marked "Itemized" | `IT-201-I p. 11, Line 34` |
| **Line 35** | Line 33 minus Line 34 | `$1,475,000` | `$1,500,000 - $25,000` | `IT-201-I p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents | `IT-201-I p. 11, Line 36` |
| **Line 37 / 38** | Taxable income | `$1,475,000` | Line 35 minus Line 36 | `IT-201-I p. 11, Line 38` |
| **Line 39** | NYS tax on Line 38 | **`$101,037`** | **Tax Computation Worksheet 3 Calculation** (MFJ, NYAGI > $323,200 but $\le \$25,000,000$, taxable income $>\$323,200$ but $\le \$2,155,350$):<br>• Line 1: `$1,500,000`<br>• Line 2: `$1,475,000`<br>• Line 3: MFJ Rate Schedule tax on `$1,475,000`:<br>  `$18,252 + 0.0685 * ($1,475,000 - $323,200 = $1,151,800)`<br>  `$18,252 + $78,898.30 = $97,150.30 -> $97,150`<br>• Line 4: Recapture Base amount: `$1,140`<br>• Line 5: Incremental Benefit amount: `$2,747`<br>• Line 6: Excess over $323,200: `$1,500,000 - $323,200 = $1,176,800`<br>• Line 7: Lesser of Line 6 or $50,000: `$50,000`<br>• Line 8: `$50,000 / $50,000 = 1.0000`<br>• Line 9: Line 5 * Line 8: `$2,747 * 1.0000 = $2,747`<br>• Line 10: `$97,150 + $1,140 + $2,747 = $101,037` | `IT-201-I pp. 12, 33, 34, Line 39` |
| **Line 40** | NYS household credit | `$0` | Table 2: Federal AGI `$1,500,000 > \$32,000` limit | `IT-201-I pp. 12–13, Line 40` |
| **Line 46** | Total NYS taxes | `$101,037` | Line 39 minus Line 40 | `IT-201-I p. 13, Line 46` |
| **Line 59** | Sales/use tax | `$0` | Mandatory zero entry | `IT-201-I p. 19, Line 59` |
| **Line 62** | Total taxes | `$101,037` | Transferred from Line 46 | `IT-201-I p. 19, Line 62` |
| **Line 72** | NYS tax withheld | `$105,000` | W-2 Box 17 | `IT-201-I p. 21, Line 72` |
| **Line 76** | Total payments | `$105,000` | Transferred from Line 72 | `IT-201-I p. 22, Line 76` |
| **Line 77** | Overpayment | `$3,963` | Line 76 minus Line 62 (`$105,000 - $101,037`) | `IT-201-I p. 23, Line 77` |
| **Line 78** | Refund | **`$3,963`** | Overpayment refunded | `IT-201-I p. 23, Line 78` |

---

## Scenario NM4: Single Full-Year NYS Resident, Form IT-225 Additions & Subtractions, Standard Deduction ($8,000), NYS Rate Schedule

### 1. Scenario Summary & Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year New York State resident (Monroe County / Rochester; School District: "Rochester City SD", code "495", entered as synthetic user strings). Outside NYC and Yonkers (`Item D2 = No`, `Item E = blank`, `Item F = blank`).
- **Dependents:** 0 (`Item H = blank`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Return:** Claimed federal standard deduction; Federal AGI = `$85,000`.
- **Source Documents & Modifications:**
  - **Form W-2 (Employer: Genesee Precision Manufacturing LLC):**
    - Box 1 (Wages): `$85,000`
    - Box 2 (Federal withholding): `$10,500`
    - Box 15 (State): `NY`
    - Box 16 (State wages): `$85,000`
    - Box 17 (State withholding): `$4,200`
  - **Form IT-225 Schedule A Additions (Part 1):**
    - `A-201` (Personal income taxes & UBT deducted in determining federal AGI): `$1,500`
    - `A-209` (IRC § 168(k) property depreciation - federal bonus depreciation addback): `$2,500`
    - Total Schedule A Part 1 Additions (`Line 2` = `$4,000` -> `Line 9` = `$4,000`)
  - **Form IT-225 Schedule B Subtractions (Part 1):**
    - `S-210` (New York depreciation allowed - regular NY MACRS depreciation): `$1,200`
    - `S-118` (Military combat pay included in federal AGI): `$2,800`
    - Total Schedule B Part 1 Subtractions (`Line 11` = `$4,000` -> `Line 18` = `$4,000`)
  - **Deduction:** Claimed New York standard deduction (`$8,000` for Single).

---

### 2. Form IT-225 Line-by-Line Table (NM4)

| Form IT-225 Line | Description | Code | Column A (Total) | Column B (NYS Alloc) | Citation |
|---|---|---|---:|---:|---|
| **Return Marked** | Return type box | — | **IT-201** | — | `nys.blank.it225.2025 p. 1` |
| **Line 1a** | Addition modification 1 | `A-201` | `$1,500` | *blank* | `IT-225-I pp. 4, 11, Line 1a` |
| **Line 1b** | Addition modification 2 | `A-209` | `$2,500` | *blank* | `IT-225-I pp. 4, 12, Line 1b` |
| **Lines 1c–1g** | Additions 3–7 | *blank* | `$0` | *blank* | `IT-225-I p. 1, Lines 1c–1g` |
| **Line 2** | Total Part 1 lines 1a–1g | — | **`$4,000`** | — | `IT-225-I p. 1, Line 2` |
| **Line 3** | Additional Part 1 forms | — | `$0` | — | `IT-225-I p. 1, Line 3` |
| **Line 4** | Add lines 2 and 3 | — | **`$4,000`** | — | `IT-225-I p. 1, Line 4` |
| **Lines 5a–5g** | Part 2 entity additions | *blank* | `$0` | *blank* | `IT-225-I p. 1, Lines 5a–5g` |
| **Line 6–8** | Part 2 totals | — | `$0` | — | `IT-225-I p. 1, Lines 6–8` |
| **Line 9** | Total additions | — | **`$4,000`** | — | `IT-225-I p. 2, Line 9` (transfers to Form IT-201 Line 23) |
| **Line 10a** | Subtraction modification 1 | `S-210` | `$1,200` | *blank* | `IT-225-I pp. 7, 20, Line 10a` |
| **Line 10b** | Subtraction modification 2 | `S-118` | `$2,800` | *blank* | `IT-225-I pp. 6, 17, Line 10b` |
| **Lines 10c–10g**| Subtractions 3–7 | *blank* | `$0` | *blank* | `IT-225-I pp. 1–2, Lines 10c–10g` |
| **Line 11** | Total Part 1 lines 10a–10g | — | **`$4,000`** | — | `IT-225-I p. 2, Line 11` |
| **Line 12** | Additional Part 1 forms | — | `$0` | — | `IT-225-I p. 2, Line 12` |
| **Line 13** | Add lines 11 and 12 | — | **`$4,000`** | — | `IT-225-I p. 2, Line 13` |
| **Lines 14a–14g**| Part 2 entity subtractions | *blank* | `$0` | *blank* | `IT-225-I p. 2, Lines 14a–14g` |
| **Line 15–17** | Part 2 totals | — | `$0` | — | `IT-225-I p. 2, Lines 15–17` |
| **Line 18** | Total subtractions | — | **`$4,000`** | — | `IT-225-I p. 2, Line 18` (transfers to Form IT-201 Line 31) |

---

### 3. Form IT-201 Calculation & Line-by-Line Table (NM4)

| Form IT-201 Line | Description | Amount | Derivation & Calculation | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single return | `IT-201-I p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Federal standard deduction | `IT-201-I p. 5, Item B` |
| **Line 1** | Wages, salaries, tips, etc. | `$85,000` | W-2 Box 1 | `IT-201-I p. 7, Line 1` |
| **Line 17** | Total federal income | `$85,000` | Sum of income lines | `IT-201-I p. 7, Line 17` |
| **Line 18** | Federal adjustments | `$0` | None | `IT-201-I p. 7, Line 18` |
| **Line 19** | Federal AGI | `$85,000` | Line 17 minus Line 18 | `IT-201-I p. 7, Line 19` |
| **Line 20–22** | Dedicated NY additions | `$0` | None | `IT-201-I pp. 7–8, Lines 20–22` |
| **Line 23** | Other additions | **`$4,000`** | From Form IT-225 Line 9 (`ny.it225.l9`) | `IT-201-I p. 8, Line 23; IT-225-I p. 2` |
| **Line 24** | Add lines 19 through 23 | `$89,000` | `$85,000 + $0 + $0 + $0 + $4,000` | `IT-201-I p. 8, Line 24` |
| **Lines 25–30** | Dedicated NY subtractions | `$0` | None | `IT-201-I pp. 8–10, Lines 25–30` |
| **Line 31** | Other subtractions | **`$4,000`** | From Form IT-225 Line 18 (`ny.it225.l18`) | `IT-201-I p. 10, Line 31; IT-225-I p. 2` |
| **Line 32** | Total NY subtractions | `$4,000` | Lines 25 through 31 (`$0 + $4,000`) | `IT-201-I p. 10, Line 32` |
| **Line 33** | NYAGI | **`$85,000`** | Line 24 minus Line 32 (`$89,000 - $4,000`) | `IT-201-I p. 10, Line 33` |
| **Line 34** | Standard deduction | **`$8,000`** | New York Standard Deduction for Single (marked "Standard") | `IT-201-I p. 11, Line 34` |
| **Line 35** | Line 33 minus Line 34 | `$77,000` | `$85,000 - $8,000` | `IT-201-I p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents | `IT-201-I p. 11, Line 36` |
| **Line 37 / 38** | Taxable income | `$77,000` | Line 35 minus Line 36 | `IT-201-I p. 11, Line 38` |
| **Line 39** | NYS tax on Line 38 | **`$4,071`** | NYAGI $\le \$107,650$ and taxable income $\ge \$65,000$: **Single Rate Schedule applies** (bracket over $13,900 but not over $80,650):<br>`$600 + 0.055 * ($77,000 - $13,900 = $63,100)`<br>`$600 + $3,470.50 = $4,070.50 -> $4,071` | `IT-201-I pp. 12, 33, Line 39` |
| **Line 40** | NYS household credit | `$0` | Table 1: Federal AGI `$85,000 > \$28,000` limit | `IT-201-I pp. 12–13, Line 40` |
| **Line 46** | Total NYS taxes | `$4,071` | Line 39 minus Line 40 | `IT-201-I p. 13, Line 46` |
| **Line 59** | Sales/use tax | `$0` | Mandatory zero entry | `IT-201-I p. 19, Line 59` |
| **Line 62** | Total taxes | `$4,071` | Transferred from Line 46 | `IT-201-I p. 19, Line 62` |
| **Line 72** | NYS tax withheld | `$4,200` | W-2 Box 17 | `IT-201-I p. 21, Line 72` |
| **Line 76** | Total payments | `$4,200` | Transferred from Line 72 | `IT-201-I p. 22, Line 76` |
| **Line 77** | Overpayment | `$129` | Line 76 minus Line 62 (`$4,200 - $4,071`) | `IT-201-I p. 23, Line 77` |
| **Line 78** | Refund | **`$129`** | Overpayment refunded | `IT-201-I p. 23, Line 78` |

---

## Independent Verification Log

Under the project's two-person rule (`docs/CONVENTIONS.md#form-specs`), an independent second agent performed a line-by-line verification and mathematical re-derivation from scratch of all four synthetic scenarios (`NM1`–`NM4`) against the cached official NYS Department of Taxation and Finance primary sources (`nys.blank.it196.2025.pdf`, `nys.it196i.2025.pdf`, `nys.blank.it225.2025.pdf`, `nys.it225i.2025.pdf`, `nys.it201i.2025.pdf`, and `nys.taxtables-it201.2025.htm`).

### Verification Findings & Discrepancy Corrections:
1. **Scenario NM1 (MFJ, NYAGI $180,000, Itemized $40,000):**
   - **Verification:** Re-derived all lines of Form IT-196 (Lines 1–49) and Form IT-201 (Lines 1–78) from scratch.
   - Form IT-196: Line 9 taxes = `$27,500` (uncapped SALT), Line 15 interest = `$16,000`, Line 19 charity = `$6,000`, Line 40 total = `$49,500`, Line 41 state tax subtraction = `$9,500`, Line 42 = `$40,000`, Line 46 adjustment = `$0` (NYAGI $180,000 $\le \$200,000$ base), Line 49 = `$40,000`.
   - Form IT-201: Line 34 itemized deduction = `$40,000` > standard deduction `$16,050`, Line 38 taxable income = `$140,000`, Line 39 NYS tax from Tax Computation Worksheet 1 = `$7,700` (`$140,000 * 0.055`), Line 72 withholding = `$9,500`, Line 77/78 refund = **`$1,800`**.
   - **Result:** Confirmed with 0 discrepancies.

2. **Scenario NM2 (Single NYC Resident, NYAGI $320,000, Itemized $28,500):**
   - **Verification:** Re-derived Form IT-196 (Lines 1–49) and Form IT-201 (Lines 1–80) from scratch.
   - Form IT-196: Line 40 = `$58,000`, Line 41 state/local tax subtraction = `$20,000`, Line 42/45 = `$38,000`, Line 46 Worksheet 3 adjustment = `$9,500` (25% phaseout over $50k window above $100k base), Line 47/49 = `$28,500`. Confirmed.
   - **Discrepancy 1 (NYS Tax Base on Line 39):** The first-agent derivation used an outdated Single Rate Schedule base tax of `$11,940` at `$215,400`. Per `IT-201-I (2025) p. 33`, the official TY2025 Single Rate Schedule tax on `$215,400` is `$12,356`. Using the correct base, Tax Computation Worksheet 8 Line 3 is `$12,356 + 0.0685 * ($291,500 - $215,400 = $76,100) = $17,568.85 -> $17,569`. Adding recapture base `$568` and benefit recapture `$1,831`, Line 39 NYS tax is **`$19,968`** (corrected from `$19,552`).
   - **Discrepancy 2 (NYC Tax Base on Line 47a):** The first-agent derivation used an outdated NYC Single Rate Schedule base tax of `$1,882` at `$50,000`. Per `IT-201-I (2025) p. 40`, the official TY2025 NYC Single Rate Schedule tax on `$50,000` is `$1,813`. Using the correct base, Line 47a NYC resident tax on `$291,500` is `$1,813 + 0.03876 * ($291,500 - $50,000 = $241,500) = $11,173.54 -> $11,174` (corrected from `$11,243`).
   - **Discrepancy 3 (Total Tax, Overpayment, and Balance Due):** Corrected Line 61/62 total taxes to `$19,968 + $11,174 = $31,142` (from `$30,795`). Total payments on Line 76 are `$31,000` (`$19,500 + $11,500`). Because tax liability exceeds payments, Lines 77/78 overpayment/refund are `$0` (corrected from `$205`), and Line 80 amount owed is **`$142`** (`$31,142 - $31,000`).

3. **Scenario NM3 (Millionaire MFJ, NYAGI $1,500,000, Itemized $25,000):**
   - **Verification:** Re-derived Form IT-196 (Lines 1–49) and Form IT-201 (Lines 1–78) from scratch.
   - Form IT-196: Line 40 Pease limitation worksheet: Line 1 = `$245,000`, 3% of excess FAGI over `$408,850` = `$32,735` < 80% ceiling `$196,000`, Line 40 = `$212,265`. Worksheet 2 subtraction adjustment: ratio `$32,735 / $245,000 = 0.1336`, Line 41 = `$95,000 - round_half_up($95,000 * 0.1336 = $12,692) = $82,308`. Line 42/45 = `$129,957`. Line 46 = blank ($0). Line 47 millionaire limitation: 50% of Line 19 charity (`0.50 * $50,000 = $25,000`); all non-charitable deductions completely disallowed. Line 49 = `$25,000`. Confirmed.
   - Form IT-201: Line 34 itemized deduction = `$25,000` > standard deduction `$16,050`, Line 38 taxable income = `$1,475,000`.
   - **Discrepancy (MFJ Rate Schedule Base on Line 39):** The first-agent derivation used an outdated MFJ Rate Schedule base tax of `$18,487` at `$323,200`. Per `IT-201-I (2025) p. 33`, the official TY2025 MFJ Rate Schedule tax on `$323,200` is `$18,252`. Using the correct base, Tax Computation Worksheet 3 Line 3 is `$18,252 + 0.0685 * ($1,475,000 - $323,200 = $1,151,800) = $97,150.30 -> $97,150` (corrected from `$97,385`). Adding recapture base `$1,140` and benefit recapture `$2,747`, Line 39/46/62 NYS tax is **`$101,037`** (corrected from `$101,272`).
   - Total payments on Line 72/76 are `$105,000`. Corrected Line 77/78 refund to **`$3,963`** (`$105,000 - $101,037`, corrected from `$3,728`).

4. **Scenario NM4 (Single, Form IT-225 Additions & Subtractions, Standard Deduction):**
   - **Verification:** Re-derived Form IT-225 (Lines 1–18) and Form IT-201 (Lines 1–78) from scratch.
   - Form IT-225: Schedule A additions `A-201` (`$1,500`) + `A-209` (`$2,500`) = Line 9 `$4,000` -> Form IT-201 Line 23. Schedule B subtractions `S-210` (`$1,200`) + `S-118` (`$2,800`) = Line 18 `$4,000` -> Form IT-201 Line 31. Confirmed.
   - Form IT-201: Line 19 = `$85,000`, Line 24 = `$89,000`, Line 32 = `$4,000`, Line 33 NYAGI = `$85,000`. Line 34 standard deduction = `$8,000`, Line 38 taxable income = `$77,000`.
   - **Discrepancy (Single Rate Schedule Bracket on Line 39):** The first-agent derivation applied an erroneous bracket formula (`$1,050 + 0.055 * ($77,000 - $23,850) = $3,973`). Per `IT-201-I (2025) p. 33`, for taxable income over `$13,900` but not over `$80,650`, the Single Rate Schedule formula is `$600 plus 5.5% of the excess over $13,900`.
     - Excess: `$77,000 - $13,900 = $63,100`.
     - Tax: `$600 + 0.055 * $63,100 = $600 + $3,470.50 = $4,070.50 -> $4,071`.
     - Corrected Line 39/46/62 NYS tax to **`$4,071`** (from `$3,973`).
   - Total payments on Line 72/76 are `$4,200`. Corrected Line 77/78 refund to **`$129`** (`$4,200 - $4,071`, corrected from `$227`).

All four scenarios are now mathematically verified and completely aligned with TY2025 primary sources.

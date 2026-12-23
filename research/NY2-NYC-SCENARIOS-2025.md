# NY2: New York City Full-Year Resident Return Scenarios, Tax Year 2025

## Independence Statement

These four scenarios (`NYC1` through `NYC4`) are independent, hand-derived answer keys for full-year New York City residents filing Form IT-201 (New York State Resident Income Tax Return) for tax year 2025. They were derived **solely and directly** from official New York State Department of Taxation and Finance sources registered in `research/sources/ny-2025.toml`. **No tax engine output was used** in creating or verifying these scenarios.

Every amount and formula is cited to the primary instructions (`IT-201-I (2025)`), official tax tables (`nys.taxtables-it201.2025`), and blank form layouts (`nys.blank.it201.2025`). All monetary figures follow the New York State whole-dollar rounding rule (IT-201-I p. 2, `ROUND_HALF_UP`). All taxpayer names, addresses, identification numbers, and employers are entirely synthetic.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources:
- **`nys.it201i.2025`**: *Instructions for Form IT-201, Full-Year Resident Income Tax Return (2025), including IT-195 and IT-201-ATT* (NYS Department of Taxation and Finance, 41 pages).
- **`nys.taxtables-it201.2025`**: *2025 New York State and New York City tax tables for Form IT-201* (NYS Department of Taxation and Finance HTML tax tables, `#nyc` section).
- **`nys.blank.it201.2025`**: *2025 official fill-in Form IT-201, Resident Income Tax Return* (NYS Department of Taxation and Finance, 4 pages).

---

## Scenario NYC1: Single, Full-Year NYC Resident, W-2 ($48,000) + Interest ($250), NYC Tax Table Lookup, School Tax Credit

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York City (permanent home in New York County / Manhattan; school district "New York City Public Schools", code "001", entered as synthetic user strings). Lived 12 months in NYC (`Item F(1) = 12`). Full-year NYC resident leaves `Item E(1)` and `Item E(2)` blank per statutory instructions (IT-201-I p. 5).
- **Living Quarters in Yonkers:** No (`Item D2 = No`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another taxpayer's return (`Item C = No`).
- **Federal Itemization:** Took the federal standard deduction; did not itemize (`Item B = No`).
- **Special Conditions / Dependents:** None (`Item G = blank`, `Item H = blank`).

#### Source Documents
1. **Form W-2 (Employer: Synthetic Gotham Consulting LLC):**
   - Box 1 (Wages, tips, other compensation): `$48,000`
   - Box 2 (Federal income tax withheld): `$4,200`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$48,000`
   - Box 17 (State income tax withheld): `$2,100`
   - Box 18 (Local wages): `$48,000`
   - Box 19 (Local income tax withheld): `$1,400`
   - Box 20 (Locality name): `NYC`
2. **Form 1099-INT (Payer: Synthetic Manhattan Bank):**
   - Box 1 (Interest income): `$250`

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$48,000` (feeds IT-201 Line 1)
- Federal Form 1040 Line 2b (Taxable interest): `$250` (feeds IT-201 Line 2)
- Federal Form 1040 Line 9 (Total income): `$48,250` (`$48,000 + $250`)
- Federal Form 1040 Line 10 (Total federal adjustments to income): `$0`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$48,250` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (NYC1)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another's return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Did not live or maintain living quarters in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item E(1)** | Living quarters in NYC | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item E(2)** | Days spent in NYC | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item F(1)** | Months lived in NYC (taxpayer) | `12` | Full-year NYC resident lived 12 months in NYC | `IT-201-I (2025) p. 5, Item F` |
| **Item F(2)** | Months lived in NYC (spouse) | *blank* | Single filer | `IT-201-I (2025) p. 5, Item F` |
| **Line 1** | Wages, salaries, tips, etc. | `$48,000` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 2** | Taxable interest income | `$250` | From federal Form 1040 line 2b (1099-INT Box 1) | `IT-201-I (2025) p. 7, Line 2` |
| **Line 17** | Total federal income | `$48,250` | Add lines 1 through 11 and 13 through 16 (`$48,000 + $250`) | `IT-201-I (2025) p. 7, Line 17` |
| **Line 18** | Total federal adjustments to income | `$0` | Line 10 from federal return | `IT-201-I (2025) p. 7, Line 18` |
| **Line 19** | Federal adjusted gross income | `$48,250` | Line 17 minus Line 18 (`$48,250 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$48,250` | Line 19 (`$48,250`) + additions (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total New York subtractions | `$0` | Lines 25 through 31 | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$48,250` | Line 24 minus Line 32 (`$48,250 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Standard deduction table for Single, Item C = No | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$40,250` | Subtract line 34 from line 33 (`$48,250 - $8,000`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$40,250` | Subtract line 36 from line 35 (`$40,250 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$40,250` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$2,051` | 2025 NYS Tax Table lookup (NYAGI $\le \$107,650$, Taxable Income $< \$65,000$): bracket `$40,250` to `$40,300`, Single | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$0` | Table 1: Federal AGI `$48,250 > \$28,000` ceiling | `IT-201-I (2025) p. 12, Household credit table 1` |
| **Line 43** | Total nonrefundable credits | `$0` | Add lines 40, 41, 42 (`$0 + $0 + $0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$2,051` | Subtract line 43 from line 39 (`$2,051 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$2,051` | Add lines 44 and 45 (`$2,051 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 47** | NYC taxable income | `$40,250` | NYC full-year resident: equals line 38 (`$40,250`) | `IT-201-I (2025) p. 13, Line 47` |
| **Line 47a** | NYC resident tax on line 47 amount | `$1,441` | 2025 NYC Tax Table lookup (Line 47 $< \$65,000$): bracket `$40,250` to `$40,300`, Single column | `IT-201-I (2025) pp. 13, 40, Line 47a`; `nys.taxtables-it201.2025` |
| **Line 48** | NYC household credit | `$0` | NYC Table 4: Federal AGI `$48,250 > \$12,500` ceiling | `IT-201-I (2025) p. 14, NYC household credit table 4` |
| **Line 49** | Subtract line 48 from line 47a | `$1,441` | Line 47a minus Line 48 (`$1,441 - $0`) | `IT-201-I (2025) p. 14, Line 49` |
| **Line 50** | Part-year NYC resident tax | `$0` | Full-year resident | `IT-201-I (2025) p. 14, Line 50` |
| **Line 51** | Other NYC taxes | `$0` | No Form IT-201-ATT Part 3 line 34 taxes | `IT-201-I (2025) p. 14, Line 51` |
| **Line 52** | Add lines 49, 50, and 51 | `$1,441` | Sum of lines 49, 50, 51 (`$1,441 + $0 + $0`) | `IT-201-I (2025) p. 14, Line 52` |
| **Line 53** | NYC nonrefundable credits | `$0` | No NYC UBT credit or other nonrefundable credits | `IT-201-I (2025) p. 15, Line 53` |
| **Line 54** | Subtract line 53 from line 52 | `$1,441` | Line 52 minus Line 53 (`$1,441 - $0`) | `IT-201-I (2025) p. 15, Line 54` |
| **Line 58** | Total NYC, Yonkers, MCTMT taxes | `$1,441` | Sum of lines 54 and 54e through 57 (`$1,441 + $0 + $0 + $0 + $0`) | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | No purchases subject to unpaid sales/use tax; must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 60** | Voluntary contributions | `$0` | No voluntary contributions | `IT-201-I (2025) p. 19, Line 60` |
| **Line 61** | Total NYS, NYC, sales tax | `$3,492` | Add lines 46, 58, 59, 60 (`$2,051 + $1,441 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$3,492` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 69** | NYC school tax credit (fixed amount) | `$63` | Table 1: Full-year NYC resident, Single, income $\le \$250,000$, Item C = No | `IT-201-I (2025) p. 20, Line 69 Table 1` |
| **Line 69a** | NYC school tax credit (rate reduction) | `$85` | Single, income $\le \$500,000$: $\$21 + 0.228\% \times (\$40,250 - \$12,000) = \$85.41 \to \$85$ | `IT-201-I (2025) pp. 20–21, Line 69a` |
| **Line 72** | Total NYS tax withheld | `$2,100` | W-2 Box 17 state income tax withheld | `IT-201-I (2025) p. 21, Line 72` |
| **Line 73** | Total NYC tax withheld | `$1,400` | W-2 Box 19 local income tax withheld (locality `NYC`) | `IT-201-I (2025) p. 21, Line 73` |
| **Line 76** | Total payments | `$3,648` | Add lines 63 through 75 (`$63 + \$85 + \$2,100 + \$1,400`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$156` | Line 76 minus Line 62 (`$3,648 - \$3,492`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$156` | Line 77 minus Line 79 (`$156 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (NYC1)

#### NYC Tax Table Lookup (Line 47a)
- **Method Selection Rule (`IT-201-I (2025) p. 13, 40`):**
  - Line 47 (NYC taxable income) is `$40,250 < \$65,000`.
  - Therefore, the 2025 New York City Tax Table (`nys.taxtables-it201.2025.htm`) applies.
- **Table Lookup:**
  - Locate taxable income bracket in the NYC Tax Table:
    - **At least:** `$40,250`
    - **But less than:** `$40,300`
  - Read tax under the **Single or Married filing separately** column:
    - NYC Resident Tax = **`$1,441`**
- **Interval-Midpoint Verification:**
  - Bracket interval $[\$40,250, \$40,300)$, midpoint = $\$40,275.00$.
  - Single rate formula on excess over $\$25,000$:
    $$\text{Tax} = \$858 + (\$40,275 - \$25,000) \times 3.819\% = \$858 + \$15,275 \times 0.03819 = \$858 + \$583.35225 = \$1,441.35225 \to \mathbf{\$1,441}$$

#### NYC School Tax Credit Fixed Amount (Line 69)
- Income definition (`IT-201-I p. 20`): Line 19 (`$48,250`) minus Line 9 (`$0`) = `$48,250`.
- Ceiling test: `$48,250 \le \$250,000` (Eligible).
- Dependent test: Item C is No (Eligible).
- Residency: Full-year NYC resident (12 months in Item F).
- Table 1 lookup for Single: Fixed Credit = **`$63`**.

#### NYC School Tax Credit Rate Reduction Amount (Line 69a)
- Income definition: Line 19 (`$48,250`) minus Line 9 (`$0`) = `$48,250 \le \$500,000` (Eligible).
- Dependent test: Item C is No (Eligible).
- Base amount: City taxable income (Line 47) = `$40,250`.
- Table lookup for Single (`IT-201-I p. 21`):
  - Bracket: Over `$12,000` but not over `$500,000`.
  - Formula: `$$21 \text{ plus } 0.228\% \text{ of the excess over } \$12,000`
  - Excess over `$12,000`: $\$40,250 - \$12,000 = \$28,250$.
  - Rate reduction amount:
    $$\$21 + (\$28,250 \times 0.00228) = \$21 + \$64.410 = \$85.410 \to \mathbf{\$85}$$

---

## Scenario NYC2: Single, Full-Year NYC Resident, W-2 ($11,500), NYS Household Credit Table 1 ($45) + NYC Household Credit Table 4 ($10), School Tax Credit

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York City (permanent home in Kings County / Brooklyn; school district "New York City Public Schools", code "001", entered as synthetic user strings). Lived 12 months in NYC (`Item F(1) = 12`). `Item E(1)` and `Item E(2)` left blank.
- **Living Quarters in Yonkers:** No (`Item D2 = No`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another taxpayer's return (`Item C = No`).
- **Federal Itemization:** Took the federal standard deduction; did not itemize (`Item B = No`).
- **Special Conditions / Dependents:** None (`Item G = blank`, `Item H = blank`).

#### Source Documents
1. **Form W-2 (Employer: Synthetic Brooklyn Retail LLC):**
   - Box 1 (Wages, tips, other compensation): `$11,500`
   - Box 2 (Federal income tax withheld): `$350`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$11,500`
   - Box 17 (State income tax withheld): `$100`
   - Box 18 (Local wages): `$11,500`
   - Box 19 (Local income tax withheld): `$120`
   - Box 20 (Locality name): `NYC`

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$11,500` (feeds IT-201 Line 1)
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$11,500` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (NYC2)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another's return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Did not live in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item E(1)** | Living quarters in NYC | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item E(2)** | Days spent in NYC | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item F(1)** | Months lived in NYC (taxpayer) | `12` | Full-year NYC resident lived 12 months in NYC | `IT-201-I (2025) p. 5, Item F` |
| **Item F(2)** | Months lived in NYC (spouse) | *blank* | Single filer | `IT-201-I (2025) p. 5, Item F` |
| **Line 1** | Wages, salaries, tips, etc. | `$11,500` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$11,500` | Add lines 1 through 11 and 13 through 16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 18** | Total federal adjustments to income | `$0` | Line 10 from federal return | `IT-201-I (2025) p. 7, Line 18` |
| **Line 19** | Federal adjusted gross income | `$11,500` | Line 17 minus Line 18 (`$11,500 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$11,500` | Line 19 (`$11,500`) + additions (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total New York subtractions | `$0` | Lines 25 through 31 | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$11,500` | Line 24 minus Line 32 (`$11,500 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Standard deduction table for Single, Item C = No | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$3,500` | Subtract line 34 from line 33 (`$11,500 - $8,000`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$3,500` | Subtract line 36 from line 35 (`$3,500 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$3,500` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$141` | 2025 NYS Tax Table lookup (bracket `$3,500` to `$3,550`, Single) | `IT-201-I (2025) p. 12, Line 39`; `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$45` | NYS Table 1: Single, Federal AGI `$11,500` in bracket `$7,000` to `$20,000` | `IT-201-I (2025) p. 12, Household credit table 1` |
| **Line 43** | Total nonrefundable credits | `$45` | Add lines 40, 41, 42 (`$45 + $0 + $0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$96` | Subtract line 43 from line 39 (`$141 - $45`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$96` | Add lines 44 and 45 (`$96 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 47** | NYC taxable income | `$3,500` | NYC full-year resident: equals line 38 (`$3,500`) | `IT-201-I (2025) p. 13, Line 47` |
| **Line 47a** | NYC resident tax on line 47 amount | `$108` | 2025 NYC Tax Table lookup (Line 47 $< \$65,000$): bracket `$3,500` to `$3,550`, Single column | `IT-201-I (2025) pp. 13, 40, Line 47a`; `nys.taxtables-it201.2025` |
| **Line 48** | NYC household credit | `$10` | NYC Table 4: Single, Federal AGI `$11,500` in bracket `$10,000` to `$12,500` | `IT-201-I (2025) p. 14, NYC household credit table 4` |
| **Line 49** | Subtract line 48 from line 47a | `$98` | Line 47a minus Line 48 (`$108 - $10`) | `IT-201-I (2025) p. 14, Line 49` |
| **Line 50** | Part-year NYC resident tax | `$0` | Full-year resident | `IT-201-I (2025) p. 14, Line 50` |
| **Line 51** | Other NYC taxes | `$0` | No other taxes | `IT-201-I (2025) p. 14, Line 51` |
| **Line 52** | Add lines 49, 50, and 51 | `$98` | Sum of lines 49, 50, 51 (`$98 + $0 + $0`) | `IT-201-I (2025) p. 14, Line 52` |
| **Line 53** | NYC nonrefundable credits | `$0` | No nonrefundable credits | `IT-201-I (2025) p. 15, Line 53` |
| **Line 54** | Subtract line 53 from line 52 | `$98` | Line 52 minus Line 53 (`$98 - $0`) | `IT-201-I (2025) p. 15, Line 54` |
| **Line 58** | Total NYC, Yonkers, MCTMT taxes | `$98` | Sum of lines 54 and 54e through 57 (`$98 + $0 + $0 + $0 + $0`) | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | Must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 60** | Voluntary contributions | `$0` | No voluntary contributions | `IT-201-I (2025) p. 19, Line 60` |
| **Line 61** | Total NYS, NYC, sales tax | `$194` | Add lines 46, 58, 59, 60 (`$96 + $98 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$194` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 69** | NYC school tax credit (fixed amount) | `$63` | Table 1: Full-year NYC resident, Single, income $\le \$250,000$, Item C = No | `IT-201-I (2025) p. 20, Line 69 Table 1` |
| **Line 69a** | NYC school tax credit (rate reduction) | `$6` | Single, income $\le \$500,000$, taxable income $\le \$12,000$: $0.171\% \times \$3,500 = \$5.985 \to \$6$ | `IT-201-I (2025) pp. 20–21, Line 69a` |
| **Line 72** | Total NYS tax withheld | `$100` | W-2 Box 17 state income tax withheld | `IT-201-I (2025) p. 21, Line 72` |
| **Line 73** | Total NYC tax withheld | `$120` | W-2 Box 19 local income tax withheld (locality `NYC`) | `IT-201-I (2025) p. 21, Line 73` |
| **Line 76** | Total payments | `$289` | Add lines 63 through 75 (`$63 + \$6 + \$100 + \$120`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$95` | Line 76 minus Line 62 (`$289 - \$194`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$95` | Line 77 minus Line 79 (`$95 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (NYC2)

#### NYS Household Credit Table 1 Lookup (Line 40)
- Filing Status: Single (1), Item C = No.
- Federal AGI (Line 19) = `$11,500`.
- NYS Table 1 bracket: Over `$7,000` but not over `$20,000`.
- Household credit amount = **`$45`** (`IT-201-I p. 12`).

#### NYC Household Credit Table 4 Lookup (Line 48)
- Filing Status: Single (1), Item C = No.
- Federal AGI (Line 19) = `$11,500`.
- NYC Table 4 bracket (`IT-201-I p. 14`): Over `$10,000` but not over `$12,500`.
- NYC household credit amount = **`$10`**.

#### NYC Tax Table Lookup (Line 47a)
- Line 47 (NYC taxable income) = `$3,500 < \$65,000`.
- NYC Tax Table bracket: At least `$3,500`, but less than `$3,550`.
- Single column: NYC Resident Tax = **`$108`**.
- Midpoint formula verification:
  $$\text{midpoint} = \$3,525.00$$
  $$\text{Tax} = \$3,525 \times 3.078\% = \$108.4995 \to \mathbf{\$108}$$

#### NYC School Tax Credit Rate Reduction Amount (Line 69a)
- Income = Line 19 (`$11,500`) minus Line 9 (`$0`) = `$11,500 \le \$500,000`.
- Base amount: City taxable income (Line 47) = `$3,500`.
- Table lookup for Single (`IT-201-I p. 21`):
  - Bracket: Over `$0` but not over `$12,000`.
  - Formula: `0.171% of taxable income`.
  - Rate reduction amount:
    $$\$3,500 \times 0.00171 = \$5.985 \to \mathbf{\$6}$$

---

## Scenario NYC3: MFJ, Full-Year NYC Residents, 2 Dependents, W-2 ($102,000), Taxable Income $\ge \$65,000$ (NYC Rate Schedule), MFJ School Tax Credit

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Both spouses are full-year residents of New York City (permanent home in Queens County; school district "New York City Public Schools", code "001", entered as synthetic user strings). Both spouses lived 12 months in NYC (`Item F(1) = 12`, `Item F(2) = 12`). `Item E(1)` and `Item E(2)` left blank.
- **Living Quarters in Yonkers:** No (`Item D2 = No`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Dependency:** Neither spouse can be claimed as a dependent on another taxpayer's return (`Item C = No`).
- **Federal Itemization:** Took the federal standard deduction; did not itemize (`Item B = No`).
- **Dependents (Item H):** 2 qualifying dependent children.

#### Source Documents
1. **Form W-2 (Spouse 1, Employer: Synthetic Queens Logistics Inc):**
   - Box 1 (Wages, tips, other compensation): `$62,000`
   - Box 2 (Federal income tax withheld): `$5,100`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$62,000`
   - Box 17 (State income tax withheld): `$2,600`
   - Box 18 (Local wages): `$62,000`
   - Box 19 (Local income tax withheld): `$1,900`
   - Box 20 (Locality name): `NYC`
2. **Form W-2 (Spouse 2, Employer: Synthetic Flushing Health LLC):**
   - Box 1 (Wages, tips, other compensation): `$40,000`
   - Box 2 (Federal income tax withheld): `$3,200`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$40,000`
   - Box 17 (State income tax withheld): `$1,700`
   - Box 18 (Local wages): `$40,000`
   - Box 19 (Local income tax withheld): `$1,200`
   - Box 20 (Locality name): `NYC`

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$102,000` (`$62,000 + $40,000`)
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$102,000` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (NYC3)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Married filing jointly (box 2) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Neither spouse can be claimed on another's return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Neither spouse lived in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item E(1)** | Living quarters in NYC | *blank* | Full-year NYC residents leave Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item E(2)** | Days spent in NYC | *blank* | Full-year NYC residents leave Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item F(1)** | Months lived in NYC (taxpayer) | `12` | Full-year NYC resident lived 12 months in NYC | `IT-201-I (2025) p. 5, Item F` |
| **Item F(2)** | Months lived in NYC (spouse) | `12` | Full-year NYC resident spouse lived 12 months in NYC | `IT-201-I (2025) p. 5, Item F` |
| **Item H** | Number of qualifying dependents | `2` | 2 qualifying dependent children listed | `IT-201-I (2025) p. 6, Item H` |
| **Line 1** | Wages, salaries, tips, etc. | `$102,000` | Sum of W-2 Box 1 amounts (`$62,000 + $40,000`) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$102,000` | Add lines 1 through 11 and 13 through 16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 18** | Total federal adjustments to income | `$0` | Line 10 from federal return | `IT-201-I (2025) p. 7, Line 18` |
| **Line 19** | Federal adjusted gross income | `$102,000` | Line 17 minus Line 18 (`$102,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$102,000` | Line 19 (`$102,000`) + additions (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total New York subtractions | `$0` | Lines 25 through 31 | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$102,000` | Line 24 minus Line 32 (`$102,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$16,050` | Standard deduction table for MFJ | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$85,950` | Subtract line 34 from line 33 (`$102,000 - $16,050`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$2,000` | 2 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$83,950` | Subtract line 36 from line 35 (`$85,950 - $2,000`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$83,950` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$4,285` | 2025 NYS Tax Rate Schedule (NYAGI $\le \$107,650$, Taxable Income $\ge \$65,000$): MFJ schedule p.33: $\$1,202 + 5.50\% \times (\$83,950 - \$27,900) = \$4,284.75 \to \$4,285$ | `IT-201-I (2025) pp. 12, 33, Line 39` |
| **Line 40** | NYS household credit | `$0` | Table 2: MFJ, Federal AGI `$102,000 > \$32,000` ceiling | `IT-201-I (2025) p. 12, Household credit table 2` |
| **Line 43** | Total nonrefundable credits | `$0` | Add lines 40, 41, 42 (`$0 + $0 + $0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$4,285` | Subtract line 43 from line 39 (`$4,285 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$4,285` | Add lines 44 and 45 (`$4,285 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 47** | NYC taxable income | `$83,950` | NYC full-year residents: equals line 38 (`$83,950`) | `IT-201-I (2025) p. 13, Line 47` |
| **Line 47a** | NYC resident tax on line 47 amount | `$3,033` | 2025 NYC Tax Rate Schedule (Line 47 $\ge \$65,000$): MFJ schedule p.40: $\$1,545 + 3.819\% \times (\$83,950 - \$45,000) = \$3,032.50 \to \$3,033$ | `IT-201-I (2025) pp. 13, 40, Line 47a` |
| **Line 48** | NYC household credit | `$0` | NYC Table 5: MFJ, Federal AGI `$102,000 > \$22,500` ceiling | `IT-201-I (2025) p. 14, NYC household credit table 5` |
| **Line 49** | Subtract line 48 from line 47a | `$3,033` | Line 47a minus Line 48 (`$3,033 - $0`) | `IT-201-I (2025) p. 14, Line 49` |
| **Line 50** | Part-year NYC resident tax | `$0` | Full-year resident | `IT-201-I (2025) p. 14, Line 50` |
| **Line 51** | Other NYC taxes | `$0` | No other taxes | `IT-201-I (2025) p. 14, Line 51` |
| **Line 52** | Add lines 49, 50, and 51 | `$3,033` | Sum of lines 49, 50, 51 (`$3,033 + $0 + $0`) | `IT-201-I (2025) p. 14, Line 52` |
| **Line 53** | NYC nonrefundable credits | `$0` | No nonrefundable credits | `IT-201-I (2025) p. 15, Line 53` |
| **Line 54** | Subtract line 53 from line 52 | `$3,033` | Line 52 minus Line 53 (`$3,033 - $0`) | `IT-201-I (2025) p. 15, Line 54` |
| **Line 58** | Total NYC, Yonkers, MCTMT taxes | `$3,033` | Sum of lines 54 and 54e through 57 (`$3,033 + $0 + $0 + $0 + $0`) | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | Must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 60** | Voluntary contributions | `$0` | No voluntary contributions | `IT-201-I (2025) p. 19, Line 60` |
| **Line 61** | Total NYS, NYC, sales tax | `$7,318` | Add lines 46, 58, 59, 60 (`$4,285 + $3,033 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$7,318` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 69** | NYC school tax credit (fixed amount) | `$125` | Table 1: Full-year NYC residents, MFJ, income $\le \$250,000$, Item C = No | `IT-201-I (2025) p. 20, Line 69 Table 1` |
| **Line 69a** | NYC school tax credit (rate reduction) | `$179` | MFJ, income $\le \$500,000$: $\$37 + 0.228\% \times (\$83,950 - \$21,600) = \$179.16 \to \$179$ | `IT-201-I (2025) pp. 20–21, Line 69a` |
| **Line 72** | Total NYS tax withheld | `$4,300` | Sum of W-2 Box 17 amounts (`$2,600 + $1,700`) | `IT-201-I (2025) p. 21, Line 72` |
| **Line 73** | Total NYC tax withheld | `$3,100` | Sum of W-2 Box 19 amounts (`$1,900 + $1,200`) with locality `NYC` | `IT-201-I (2025) p. 21, Line 73` |
| **Line 76** | Total payments | `$7,704` | Add lines 63 through 75 (`$125 + \$179 + \$4,300 + \$3,100`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$386` | Line 76 minus Line 62 (`$7,704 - \$7,318`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$386` | Line 77 minus Line 79 (`$386 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (NYC3)

#### NYS Tax Rate Schedule Computation (Line 39)
- NYAGI (Line 33) = `$102,000 \le \$107,650`.
- Taxable Income (Line 38) = `$83,950 \ge \$65,000`.
- Use NYS Tax Rate Schedule for Married Filing Jointly (`IT-201-I p. 33`):
  - Bracket: Over `$27,900` but not over `$161,550`.
  - Base tax = `$1,202`.
  - Marginal rate = `5.50%` of excess over `$27,900`.
  - Excess = $\$83,950 - \$27,900 = \$56,050$.
  - Tax calculation:
    $$\$1,202 + (\$56,050 \times 0.055) = \$1,202 + \$3,082.75 = \$4,284.75 \to \mathbf{\$4,285}$$

#### NYC Tax Rate Schedule Computation (Line 47a)
- Line 47 (NYC taxable income) = `$83,950 \ge \$65,000`.
- Use 2025 NYC Tax Rate Schedule for Married Filing Jointly (`IT-201-I p. 40`):
  - Bracket: Over `$45,000` but not over `$90,000`.
  - Base tax = `$1,545`.
  - Marginal rate = `3.819%` of excess over `$45,000`.
  - Excess over `$45,000` = $\$83,950 - \$45,000 = \$38,950$.
  - Tax calculation:
    $$\$1,545 + (\$38,950 \times 0.03819) = \$1,545 + \$1,487.5005 = \$3,032.5005 \to \mathbf{\$3,033}$$

#### NYC School Tax Credit Fixed Amount (Line 69)
- Combined income: Line 19 (`$102,000`) minus Line 9 (`$0`) = `$102,000 \le \$250,000`.
- Item C is No.
- Both spouses full-year NYC residents (12 months in Item F).
- Table 1 lookup for MFJ: Fixed Credit = **`$125`**.

#### NYC School Tax Credit Rate Reduction Amount (Line 69a)
- Combined income: Line 19 (`$102,000`) minus Line 9 (`$0`) = `$102,000 \le \$500,000`.
- Item C is No.
- Base amount: Combined city taxable income (Line 47) = `$83,950`.
- Table lookup for MFJ (`IT-201-I p. 21`):
  - Bracket: Over `$21,600` but not over `$500,000`.
  - Formula: `$$37 \text{ plus } 0.228\% \text{ of the excess over } \$21,600`
  - Excess over `$21,600`: $\$83,950 - \$21,600 = \$62,350$.
  - Rate reduction amount:
    $$\$37 + (\$62,350 \times 0.00228) = \$37 + \$142.158 = \$179.158 \to \mathbf{\$179}$$

---

## Scenario NYC4: Single, Full-Year NYC Resident, W-2 ($300,000), Taxable Income $292,000, NYS Worksheet 8, Ineligible for Line 69 ($0), Eligible for Line 69a ($659)

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year resident of New York City (permanent home in New York County / Manhattan; school district "New York City Public Schools", code "001", entered as synthetic user strings). Lived 12 months in NYC (`Item F(1) = 12`). `Item E(1)` and `Item E(2)` left blank.
- **Living Quarters in Yonkers:** No (`Item D2 = No`).
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another taxpayer's return (`Item C = No`).
- **Federal Itemization:** Took the federal standard deduction; did not itemize (`Item B = No`).
- **Special Conditions / Dependents:** None (`Item G = blank`, `Item H = blank`).

#### Source Documents
1. **Form W-2 (Employer: Synthetic Wall Street Financial Services LLC):**
   - Box 1 (Wages, tips, other compensation): `$300,000`
   - Box 2 (Federal income tax withheld): `$68,000`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$300,000`
   - Box 17 (State income tax withheld): `$20,500`
   - Box 18 (Local wages): `$300,000`
   - Box 19 (Local income tax withheld): `$11,500`
   - Box 20 (Locality name): `NYC`

#### Federal Form 1040 Lines Relied Upon (Inputs to Form IT-201)
- Federal Form 1040 Line 1z (Wages, salaries, tips): `$300,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$300,000` (feeds IT-201 Line 19)

---

### 2. Form IT-201 Line-by-Line Table (NYC4)

| IT-201 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Matches federal filing status | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Took federal standard deduction | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed on another's return | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Financial account in a foreign country | No | No foreign accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item D2** | Living quarters in Yonkers | No | Did not live in Yonkers | `IT-201-I (2025) p. 5, Item D2` |
| **Item E(1)** | Living quarters in NYC | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item E(2)** | Days spent in NYC | *blank* | Full-year NYC resident leaves Item E blank | `IT-201-I (2025) p. 5, Item E` |
| **Item F(1)** | Months lived in NYC (taxpayer) | `12` | Full-year NYC resident lived 12 months in NYC | `IT-201-I (2025) p. 5, Item F` |
| **Item F(2)** | Months lived in NYC (spouse) | *blank* | Single filer | `IT-201-I (2025) p. 5, Item F` |
| **Line 1** | Wages, salaries, tips, etc. | `$300,000` | From federal Form 1040 line 1z (W-2 Box 1) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$300,000` | Add lines 1 through 11 and 13 through 16 | `IT-201-I (2025) p. 7, Line 17` |
| **Line 18** | Total federal adjustments to income | `$0` | Line 10 from federal return | `IT-201-I (2025) p. 7, Line 18` |
| **Line 19** | Federal adjusted gross income | `$300,000` | Line 17 minus Line 18 (`$300,000 - $0`) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | Add lines 19 through 23 | `$300,000` | Line 19 (`$300,000`) + additions (`$0`) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total New York subtractions | `$0` | Lines 25 through 31 | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$300,000` | Line 24 minus Line 32 (`$300,000 - $0`) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Standard deduction table for Single, Item C = No | `IT-201-I (2025) p. 11, Standard deduction table` |
| **Line 35** | NYAGI minus deduction | `$292,000` | Subtract line 34 from line 33 (`$300,000 - $8,000`) | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemption amount | `$0` | 0 dependents in Item H × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$292,000` | Subtract line 36 from line 35 (`$292,000 - $0`) | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$292,000` | From line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 amount | `$20,002` | NYAGI $> \$107,650$: Tax Computation Worksheet 8 (Single, NYAGI `$300,000`, Taxable Income `$292,000`): $\$17,603.10 + \$568 + \$1,831 = \$20,002.10 \to \$20,002$ | `IT-201-I (2025) pp. 12, 36, Worksheet 8` |
| **Line 40** | NYS household credit | `$0` | Table 1: Single, Federal AGI `$300,000 > \$28,000` ceiling | `IT-201-I (2025) p. 12, Household credit table 1` |
| **Line 43** | Total nonrefundable credits | `$0` | Add lines 40, 41, 42 (`$0 + $0 + $0`) | `IT-201-I (2025) p. 13, Line 43` |
| **Line 44** | NYS tax after credits | `$20,002` | Subtract line 43 from line 39 (`$20,002 - $0`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$20,002` | Add lines 44 and 45 (`$20,002 + $0`) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 47** | NYC taxable income | `$292,000` | NYC full-year resident: equals line 38 (`$292,000`) | `IT-201-I (2025) p. 13, Line 47` |
| **Line 47a** | NYC resident tax on line 47 amount | `$11,193` | 2025 NYC Tax Rate Schedule (Line 47 $\ge \$65,000$): Single schedule p.40: $\$1,813 + 3.876\% \times (\$292,000 - \$50,000) = \$11,192.92 \to \$11,193$ | `IT-201-I (2025) pp. 13, 40, Line 47a` |
| **Line 48** | NYC household credit | `$0` | NYC Table 4: Single, Federal AGI `$300,000 > \$12,500` ceiling | `IT-201-I (2025) p. 14, NYC household credit table 4` |
| **Line 49** | Subtract line 48 from line 47a | `$11,193` | Line 47a minus Line 48 (`$11,193 - $0`) | `IT-201-I (2025) p. 14, Line 49` |
| **Line 50** | Part-year NYC resident tax | `$0` | Full-year resident | `IT-201-I (2025) p. 14, Line 50` |
| **Line 51** | Other NYC taxes | `$0` | No other taxes | `IT-201-I (2025) p. 14, Line 51` |
| **Line 52** | Add lines 49, 50, and 51 | `$11,193` | Sum of lines 49, 50, 51 (`$11,193 + $0 + $0`) | `IT-201-I (2025) p. 14, Line 52` |
| **Line 53** | NYC nonrefundable credits | `$0` | No nonrefundable credits | `IT-201-I (2025) p. 15, Line 53` |
| **Line 54** | Subtract line 53 from line 52 | `$11,193` | Line 52 minus Line 53 (`$11,193 - $0`) | `IT-201-I (2025) p. 15, Line 54` |
| **Line 58** | Total NYC, Yonkers, MCTMT taxes | `$11,193` | Sum of lines 54 and 54e through 57 (`$11,193 + $0 + $0 + $0 + $0`) | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | Must enter 0 | `IT-201-I (2025) p. 19, Line 59` |
| **Line 60** | Voluntary contributions | `$0` | No voluntary contributions | `IT-201-I (2025) p. 19, Line 60` |
| **Line 61** | Total NYS, NYC, sales tax | `$31,195` | Add lines 46, 58, 59, 60 (`$20,002 + $11,193 + $0 + $0`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Total taxes | `$31,195` | From line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 69** | NYC school tax credit (fixed amount) | `$0` | Income `$300,000 > \$250,000` ceiling: **ineligible** | `IT-201-I (2025) p. 20, Line 69` |
| **Line 69a** | NYC school tax credit (rate reduction) | `$659` | Single, income `$300,000 \le \$500,000` (eligible): $\$21 + 0.228\% \times (\$292,000 - \$12,000) = \$659.40 \to \$659$ | `IT-201-I (2025) pp. 20–21, Line 69a` |
| **Line 72** | Total NYS tax withheld | `$20,500` | W-2 Box 17 state income tax withheld | `IT-201-I (2025) p. 21, Line 72` |
| **Line 73** | Total NYC tax withheld | `$11,500` | W-2 Box 19 local income tax withheld (locality `NYC`) | `IT-201-I (2025) p. 21, Line 73` |
| **Line 76** | Total payments | `$32,659` | Add lines 63 through 75 (`$0 + \$659 + \$20,500 + \$11,500`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | `$1,464` | Line 76 minus Line 62 (`$32,659 - \$31,195`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | `$1,464` | Line 77 minus Line 79 (`$1,464 - $0`) | `IT-201-I (2025) p. 22, Line 78` |

---

### 3. Detailed Worksheet Arithmetic and Derivations (NYC4)

#### NYS Tax Computation Worksheet 8 (Line 39)
- Selection (`IT-201-I p. 34`):
  - Filing Status: Single (1).
  - NYAGI (Line 33) = `$300,000` (exceeds `$215,400` and $\le \$25,000,000$).
  - Taxable Income (Line 38) = `$292,000` (exceeds `$215,400` and $\le \$1,077,550$).
  - $\rightarrow$ Use **Tax Computation Worksheet 8** (`IT-201-I p. 36`).
- Step-by-Step Worksheet 8 Calculation:
  1. Line 1 (NYAGI): `$300,000`
  2. Line 2 (Taxable Income): `$292,000`
  3. Line 3 (Rate schedule tax on Line 2):
     Using Single Rate Schedule (`p. 33`) for bracket `$215,400` to `$1,077,550`:
     $$\text{Tax} = \$12,356 + 6.85\% \times (\$292,000 - \$215,400) = \$12,356 + (\$76,600 \times 0.0685) = \$12,356 + \$5,247.10 = \$17,603.10$$
  4. Line 4 (Recapture Base): **`$568`**
  5. Line 5 (Incremental Benefit): **`$1,831`**
  6. Line 6 (Excess of Line 1 over `$215,400`): $\$300,000 - \$215,400 = \$84,600$.
  7. Line 7 (Lesser of Line 6 or `$50,000`): **`$50,000`**.
  8. Line 8 (Line 7 divided by `$50,000`): $\$50,000 / \$50,000 = \mathbf{1.0000}$.
  9. Line 9 (Line 5 multiplied by Line 8): $\$1,831 \times 1.0000 = \mathbf{\$1,831.00}$.
  10. Line 10 (Line 3 + Line 4 + Line 9):
      $$\$17,603.10 + \$568.00 + \$1,831.00 = \$20,002.10 \to \mathbf{\$20,002}$$
  - Transfer Line 10 amount to Form IT-201 line 39: **`$20,002`**.

#### NYC Tax Rate Schedule Computation (Line 47a)
- Line 47 (NYC taxable income) = `$292,000 \ge \$65,000`.
- Use 2025 NYC Tax Rate Schedule for Single (`IT-201-I p. 40`):
  - Bracket: Over `$50,000`.
  - Base tax = `$1,813`.
  - Marginal rate = `3.876%` of excess over `$50,000`.
  - Excess over `$50,000` = $\$292,000 - \$50,000 = \$242,000$.
  - Tax calculation:
    $$\$1,813 + (\$242,000 \times 0.03876) = \$1,813 + \$9,379.92 = \$11,192.92 \to \mathbf{\$11,193}$$

#### NYC School Tax Credit Fixed Amount Test (Line 69)
- Income definition (`IT-201-I p. 20`): Line 19 (`$300,000`) minus Line 9 (`$0`) = `$300,000`.
- Ceiling test: Statutory ceiling for Line 69 fixed amount is **`$250,000`**.
- Because `$300,000 > \$250,000`, the taxpayer is **ineligible** for the fixed credit.
- Entry on Form IT-201 line 69 = **`$0`**.

#### NYC School Tax Credit Rate Reduction Amount (Line 69a)
- Income definition: Line 19 (`$300,000`) minus Line 9 (`$0`) = `$300,000`.
- Ceiling test: Statutory ceiling for Line 69a rate reduction credit is **`$500,000`**.
- Because `$300,000 \le \$500,000`, the taxpayer **qualifies** for the rate reduction credit!
- Base amount: City taxable income (Line 47) = `$292,000`.
- Table lookup for Single (`IT-201-I p. 21`):
  - Bracket: Over `$12,000` but not over `$500,000`.
  - Formula: `$$21 \text{ plus } 0.228\% \text{ of the excess over } \$12,000`
  - Excess over `$12,000`: $\$292,000 - \$12,000 = \$280,000$.
  - Rate reduction amount:
    $$\$21 + (\$280,000 \times 0.00228) = \$21 + \$638.40 = \$659.40 \to \mathbf{\$659}$$

---

## Verification Log

| Date | Verifier | Scope / Status | Result |
|---|---|---|---|
| 2026-11-14 | Antigravity (Second-Agent Verifier) | Independent Second-Agent Verification of Scenarios `NYC1`–`NYC4` per `docs/CONVENTIONS.md#form-specs` | **VERIFIED & CONFIRMED 100% ACCURATE** |

### Verification Methodology & Detailed Check Results

Every line, table lookup, formula, and intermediate rounding in Scenarios `NYC1` through `NYC4` was independently computed from the primary sources (`nys.it201i.2025.pdf`, `nys.taxtables-it201.2025.htm`, and `nys.blank.it201.2025.pdf`) without reliance on existing engine outputs.

1. **Scenario NYC1 Verification:**
   - **Federal & State Base:** FAGI `$48,250` (W-2 `$48,000` + 1099-INT `$250`), standard deduction `$8,000`, NY taxable income `$40,250`. NYS tax table bracket `$40,250`–`$40,300` Single = `$2,051`.
   - **NYC Tax Table (Line 47a):** Bracket `$40,250`–`$40,300` Single column = **`$1,441`**. Midpoint derivation: $\$40,275.00 \to \$858 + \$15,275 \times 3.819\% = \$1,441.35 \to \$1,441$.
   - **NYC Household Credit (Line 48):** Table 4 ceiling is `$12,500`; FAGI `$48,250` yields **`$0`**.
   - **NYC School Tax Credit Fixed (Line 69):** Income `$48,250 \le \$250,000`, Item C = No, Table 1 Single = **`$63`**.
   - **NYC School Tax Credit Rate Reduction (Line 69a):** Income $\le \$500,000$, bracket `$12,000`–`$500,000$: $\$21 + 0.228\% \times (\$40,250 - \$12,000) = \$85.41 \to \mathbf{\$85}$.
   - **Totals & Refund:** Total tax Line 62 = `$3,492` (`$2,051 + $1,441`). Total payments Line 76 = `$3,648` (`$63 + $85 + $2,100 + $1,400`). Overpayment refund Line 77/78 = **`$156`**.

2. **Scenario NYC2 Verification:**
   - **Federal & State Base:** FAGI `$11,500` (W-2 `$11,500`), standard deduction `$8,000`, NY taxable income `$3,500`. NYS tax table bracket `$3,500`–`$3,550` Single = `$141`. NYS Household Credit Table 1 (`$7,000`–`$20,000`) = `$45`. Net NYS tax Line 46 = `$96`.
   - **NYC Tax Table (Line 47a):** Bracket `$3,500`–`$3,550` Single column = **`$108`**. Midpoint derivation: $\$3,525.00 \times 3.078\% = \$108.50 \to \$108$.
   - **NYC Household Credit (Line 48):** Table 4 bracket `$10,000`–`$12,500` Single = **`$10`**. Line 49 net NYC tax = `$98` (`$108 - $10`).
   - **NYC School Tax Credit Fixed (Line 69):** Income `$11,500 \le \$250,000`, Table 1 Single = **`$63`**.
   - **NYC School Tax Credit Rate Reduction (Line 69a):** Bracket `$0`–`$12,000`: $0.171\% \times \$3,500 = \$5.985 \to \mathbf{\$6}$.
   - **Totals & Refund:** Total tax Line 62 = `$194` (`$96 + $98`). Total payments Line 76 = `$289` (`$63 + $6 + $100 + $120`). Overpayment refund Line 77/78 = **`$95`**.

3. **Scenario NYC3 Verification:**
   - **Federal & State Base:** FAGI `$102,000` (W-2 `$62,000 + $40,000`), MFJ standard deduction `$16,050`, 2 dependent exemptions `$2,000`, NY taxable income `$83,950`. NYS MFJ Rate Schedule p.33 = `$1,202 + 5.50\% \times (\$83,950 - \$27,900) = \$4,284.75 \to \$4,285`.
   - **NYC Tax Rate Schedule (Line 47a):** Taxable income `$83,950 \ge \$65,000`. 2025 NYC MFJ Rate Schedule p.40 (`$45,000`–`$90,000`): $\$1,545 + 3.819\% \times (\$83,950 - \$45,000) = \$3,032.50 \to \mathbf{\$3,033}$.
   - **NYC Household Credit (Line 48):** Table 5 ceiling is `$22,500`; FAGI `$102,000` yields **`$0`**.
   - **NYC School Tax Credit Fixed (Line 69):** Combined income `$102,000 \le \$250,000`, Item C = No, Table 1 MFJ = **`$125`**.
   - **NYC School Tax Credit Rate Reduction (Line 69a):** Bracket `$21,600`–`$500,000`: $\$37 + 0.228\% \times (\$83,950 - \$21,600) = \$179.16 \to \mathbf{\$179}$.
   - **Totals & Refund:** Total tax Line 62 = `$7,318` (`$4,285 + $3,033`). Total payments Line 76 = `$7,704` (`$125 + $179 + $4,300 + $3,100`). Overpayment refund Line 77/78 = **`$386`**.

4. **Scenario NYC4 Verification:**
   - **Federal & State Base:** FAGI `$300,000` (W-2 `$300,000`), standard deduction `$8,000`, NY taxable income `$292,000`. Single NYAGI $> \$107,650$ triggers Tax Computation Worksheet 8: Rate tax $\$17,603.10 + \$568 \text{ recapture} + \$1,831 \text{ benefit} = \$20,002.10 \to \$20,002$.
   - **NYC Tax Rate Schedule (Line 47a):** Taxable income `$292,000 \ge \$65,000`. 2025 NYC Single Rate Schedule p.40 (over `$50,000`): $\$1,813 + 3.876\% \times (\$292,000 - \$50,000) = \$11,192.92 \to \mathbf{\$11,193}$.
   - **NYC Household Credit (Line 48):** Table 4 ceiling is `$12,500`; FAGI `$300,000` yields **`$0`**.
   - **NYC School Tax Credit Fixed (Line 69):** Income `$300,000 > \$250,000` statutory ceiling $\to$ **`$0`** (disqualified).
   - **NYC School Tax Credit Rate Reduction (Line 69a):** Income `$300,000 \le \$500,000` ceiling (eligible!). Bracket over `$12,000`: $\$21 + 0.228\% \times (\$292,000 - \$12,000) = \$659.40 \to \mathbf{\$659}$.
   - **Totals & Refund:** Total tax Line 62 = `$31,195` (`$20,002 + $11,193`). Total payments Line 76 = `$32,659` (`$0 + $659 + $20,500 + $11,500`). Overpayment refund Line 77/78 = **`$1,464`**.

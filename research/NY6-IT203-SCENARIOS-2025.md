# NY6: Nonresident and Part-Year Resident Scenarios (Form IT-203, IT-203-B, IT-203-ATT, Y-203), Tax Year 2025

## Independence Statement

These four scenarios (`NY6-1` through `NY6-4`) are independent, hand-derived answer keys for New York State nonresident and part-year resident taxpayers filing Form IT-203 (Nonresident and Part-Year Resident Income Tax Return), Form IT-203-B (Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction Worksheet), Form IT-203-ATT (Other Tax Credits and Taxes), and Form Y-203 (Yonkers Nonresident Earnings Tax Return) for tax year 2025. They were derived **solely and directly** from official New York State Department of Taxation and Finance sources registered in `research/sources/ny-2025.toml`. **No commercial tax engine output was used** in creating or verifying these scenarios.

Every amount, allocation ratio, and line formula is cited to official NYS primary instructions (`nys.it203i.2025`, `nys.y203i.2025`), official tax tables (`nys.taxtables-it201.2025`), and blank form layouts (`nys.blank.it203.2025`, `nys.blank.it203b.2025`, `nys.blank.it203att.2025`, `nys.blank.y203.2025`). All monetary figures follow the New York State whole-dollar rounding rule (IT-203-I p. 9, `ROUND_HALF_UP`). Allocation percentages and income percentages are carried to 4 decimal places with standard half-up rounding (IT-203-I p. 21, p. 43). All taxpayer names, addresses, identification numbers, and employers are entirely synthetic.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources:
- **`nys.it203i.2025`**: *Instructions for Form IT-203, Nonresident and Part-Year Resident Income Tax Return, and Form IT-203-ATT and Form IT-203-B (2025)* (NYS Department of Taxation and Finance, 47 pages).
- **`nys.blank.it203.2025`**: *2025 official fill-in Form IT-203, Nonresident and Part-Year Resident Income Tax Return* (NYS Department of Taxation and Finance, 4 pages, scanlines `203001250094` through `203004250094`).
- **`nys.blank.it203b.2025`**: *2025 official fill-in Form IT-203-B, Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction Worksheet* (NYS Department of Taxation and Finance, 3 pages, scanlines `234001250094` through `234003250094`).
- **`nys.blank.it203att.2025`**: *2025 official fill-in Form IT-203-ATT, Other Tax Credits and Taxes* (NYS Department of Taxation and Finance, 2 pages, scanlines `243001250094` through `243002250094`).
- **`nys.taxtables-it201.2025`**: *2025 New York State and New York City tax tables for Form IT-201 and Form IT-203* (NYS Department of Taxation and Finance HTML tax tables, `#nys` section).
- **`nys.blank.y203.2025`**: *2025 official fill-in Form Y-203, Yonkers Nonresident Earnings Tax Return* (NYS Department of Taxation and Finance, 2 pages).
- **`nys.y203i.2025`**: *Instructions for Form Y-203, Yonkers Nonresident Earnings Tax Return (2025)* (NYS Department of Taxation and Finance, 4 pages).

---

## Scenario Summary Matrix

| Scenario | Filing Status | NY Residency | Income Elements | Key Features Tested | Form IT-203 Line 44 (Base Tax) | Line 45 (Income Pct) | Line 46 (Allocated NY Tax) | Final Result |
|---|---|---|---|---|---:|---:|---:|---|
| **NY6-1** | Single | Full-year Nonresident (NJ commuter) | W-2 Wages ($80k), Bank Interest ($1.2k) | IT-203-B Schedule A wage allocation (180/240 days = 75.00%), out-of-state interest excluded from NY column, rate schedule tax, income pct calculation | $3,862 | 0.7389 | $2,854 | Refund $146 |
| **NY6-2** | MFJ | Part-year Resident (Moved CT -> NY July 1, 2025) | W-2 Wages ($100k), Bank Interest ($2k) | Part-year move date (Item G: 07012025), IT-203-B Schedule B living quarters, 1 dependent exemption, 50% residency split of income, standard deduction $16,050 | $4,340 | 0.5000 | $2,170 | Refund $230 |
| **NY6-3** | Single | Full-year Nonresident (NJ commuter) | W-2 Wages ($130k), Capital Gain ($10k) | High income (Fed NYAGI $140k > $107,650), Tax Computation Worksheet 7 on Line 38 before applying Line 45 income percentage | $7,719 | 0.4643 | $3,584 | Refund $916 |
| **NY6-4** | Single | Full-year Nonresident (CT commuter to Yonkers) | W-2 Wages ($60k) | 100% NY days, Form Y-203 Yonkers nonresident earnings tax (0.50% on $60k = $300), Tax Table lookup ($52k taxable income = $2,697), transferred to IT-203 Line 53 | $2,697 | 1.0000 | $2,697 | Refund $103 |

---

## Scenario NY6-1: Full-Year Nonresident (Single NJ Commuter), Wage Allocation via Form IT-203-B Schedule A, Bank Interest, Income Percentage, Allocated NYS Tax

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year nonresident of New York State and full-year resident of New Jersey (permanent home: 45 Hudson St, Apt 4B, Jersey City, NJ 07302; county: Hudson).
- **Federal Itemization:** Claimed federal standard deduction; did not itemize (`Item B = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another taxpayer's return (`Item C = No`).
- **Foreign Accounts:** No financial interest in foreign accounts (`Item D1 = No`).
- **Yonkers Living Quarters & Employment:** Did not maintain living quarters in Yonkers (`Item D2(1) = No`, `Item D2(2) = 0`, `Item D2(3) = 0`); did not work in Yonkers (`Item D2(4) = No`).
- **Living Quarters in NYC:** Did not maintain living quarters in NYC (`Item E(1) = No`, `Item E(2) = 0`).
- **Special Conditions (Item F):** None (left blank).
- **Part-Year Residency Dates (Item G):** Left blank (full-year nonresident of NYS).
- **Living Quarters in NYS (Item H):** Did not maintain living quarters in NYS (`Item H(1) = No`, `Item H(2) = 0` days in NYS).
- **Dependents (Item I):** 0 dependents.

#### Source Documents
1. **Form W-2 (Primary Taxpayer: Ethan Walker, SSN: 000-00-6101; Employer: Synthetic Manhattan Financial LLC, EIN: 00-1106101, 200 Park Ave, New York, NY 10166):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Wages, tips, other compensation): `$80,000`
   - Box 2 (Federal income tax withheld): `$9,200`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$80,000`
   - Box 17 (State income tax withheld): `$3,000`
2. **Form 1099-INT (Synthetic Jersey First Bank, EIN: 00-2206101):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Interest income): `$1,200`

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$80,000`
- Federal Form 1040 Line 2b (Taxable interest): `$1,200`
- Federal Form 1040 Line 9 (Total income): `$81,200`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$81,200`

---

### 2. Form IT-203-B Schedule A (Wage Allocation) Table (NY6-1)

Ethan Walker commuted from Jersey City to Manhattan for work during 2025. Of 240 actual working days, 180 days were worked physically at the employer's office in New York, and 60 days were worked visiting clients in New Jersey. Under Tax Law § 631(c) and 20 NYCRR § 132.18, wage allocation is computed on Form IT-203-B, Schedule A:

| IT-203-B Line | Description | Value | How Derived | Citation |
|---|---|---:|---|---|
| **Header** | Name and SSN | Ethan Walker / 000-00-6101 | Matches Form IT-203 | `IT-203-B (2025) p. 1` | <!-- pii-ok: synthetic test fixture -->
| **Schedule A** | Job 1: Employer name | Synthetic Manhattan Financial LLC | Form W-2 Box c | `IT-203-I (2025) p. 33, Schedule A` |
| **Line 1a** | Total days in year | `365` | Calendar year 2025 (non-leap year) | `IT-203-I (2025) p. 33, Line 1a` |
| **Line 1b** | Saturdays and Sundays | `104` | 52 weeks × 2 days | `IT-203-I (2025) p. 33, Line 1b` |
| **Line 1c** | Holidays | `10` | 10 company holidays | `IT-203-I (2025) p. 33, Line 1c` |
| **Line 1d** | Sick leave | `5` | 5 days sick leave taken | `IT-203-I (2025) p. 33, Line 1d` |
| **Line 1e** | Vacation | `6` | 6 days paid vacation taken | `IT-203-I (2025) p. 33, Line 1e` |
| **Line 1f** | Other nonworking days | `0` | None | `IT-203-I (2025) p. 33, Line 1f` |
| **Line 1g** | Total nonworking days | `125` | Sum of lines 1b through 1f (`104 + 10 + 5 + 6 + 0`) | `IT-203-I (2025) p. 33, Line 1g` |
| **Line 1h** | Total days worked in year | `240` | Line 1a minus Line 1g (`365 - 125`) | `IT-203-I (2025) p. 33, Line 1h` |
| **Line 1i** | Days worked outside NYS | `60` | Client visits in New Jersey | `IT-203-I (2025) p. 33, Line 1i` |
| **Line 1j** | Days worked at home (telecommuting) | `0` | 0 days telecommuting | `IT-203-I (2025) p. 33, Line 1j` |
| **Line 1k** | Days worked outside NYS other than home | `60` | Line 1i minus Line 1j (`60 - 0`) | `IT-203-I (2025) p. 34, Line 1k` |
| **Line 1l** | Days worked in NYS | `180` | Line 1h minus Line 1k (`240 - 60`) | `IT-203-I (2025) p. 34, Line 1l` |
| **Line 1m** | Enter number of days from line 1h above | `240` | Line 1h total days worked | `IT-203-I (2025) p. 34, Line 1m` |
| **Line 1n** | Allocation ratio | `0.7500` | Line 1l divided by Line 1m (`180 / 240 = 0.7500`, 4 decimal places) | `IT-203-I (2025) p. 34, Line 1n` |
| **Line 1o** | Total wages to allocate | `$80,000` | Form W-2 Box 1 wages | `IT-203-I (2025) p. 34, Line 1o` |
| **Line 1p** | NYS allocated wages | `$60,000` | Line 1n × Line 1o (`0.7500 × $80,000`); transferred to Form IT-203, Line 1 NYS column | `IT-203-I (2025) p. 34, Line 1p` |

---

### 3. Form IT-203 Line-by-Line Table (NY6-1)

| IT-203 Line | Description | Federal Amount | NYS Amount | How Derived | Citation |
|---|---|---:|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single (box 1) | Matches federal filing status | `IT-203-I (2025) p. 6, Item A` |
| **Item B** | Federal itemized deduction | No | No | Claimed federal standard deduction | `IT-203-I (2025) p. 6, Item B` |
| **Item C** | Claimed as dependent | No | No | Cannot be claimed by another | `IT-203-I (2025) p. 6, Item C` |
| **Item D1** | Foreign financial accounts | No | No | No foreign financial accounts | `IT-203-I (2025) p. 6, Item D1` |
| **Item D2** | Yonkers living quarters / work | No (0 mos / 0 mos / No) | No (0 mos / 0 mos / No) | Did not live or work in Yonkers (`D2(1)=No, D2(2)=0, D2(3)=0, D2(4)=No`) | `IT-203-I (2025) p. 6, Item D2` |
| **Item E** | Living quarters in NYC | No (0 mos) | No (0 mos) | Did not maintain quarters in NYC (`E(1)=No, E(2)=0`) | `IT-203-I (2025) p. 6, Item E` |
| **Item F** | Special conditions | *blank* | *blank* | No special conditions | `IT-203-I (2025) p. 7, Item F` |
| **Item G** | Part-year NYS resident dates | *blank* | *blank* | Full-year nonresident leaves blank | `IT-203-I (2025) p. 7, Item G` |
| **Item H** | Living quarters in NYS | No (0 days) | No (0 days) | Did not maintain quarters; 0 days in NYS other than commuting (`H(1)=No, H(2)=0`) | `IT-203-I (2025) p. 8, Item H` |
| **Item I** | Dependents | 0 | 0 | 0 dependents | `IT-203-I (2025) p. 8, Item I` |
| **Line 1** | Wages, salaries, tips, etc. | `$80,000` | `$60,000` | Federal 1040 line 1z; NYS from IT-203-B Line 1p | `IT-203-I (2025) p. 10, Line 1` |
| **Line 2** | Taxable interest income | `$1,200` | `$0` | Federal 1040 line 2b; nonresident intangible interest not NY source | `Tax Law § 631(b)(2); IT-203-I (2025) p. 11, Line 2` |
| **Line 17** | Total federal income | `$81,200` | `$60,000` | Sum of lines 1 through 16 | `IT-203-I (2025) p. 15, Line 17` |
| **Line 18** | Total federal adjustments | `$0` | `$0` | Federal Schedule 1 line 26 | `IT-203-I (2025) p. 15, Line 18` |
| **Line 19** | Federal adjusted gross income | `$81,200` | `$60,000` | Line 17 minus Line 18 | `IT-203-I (2025) p. 15, Line 19` |
| **Line 23** | Add lines 19 through 22 | `$81,200` | `$60,000` | `$81,200 + $0` / `$60,000 + $0` (no additions on lines 20–22) | `IT-203-I (2025) p. 16, Line 23` |
| **Line 24** | Taxable state/local refunds (from line 4) | `$0` | `$0` | Line 4 amount | `IT-203-I (2025) p. 16, Line 24` |
| **Line 30** | Add lines 24 through 29 | `$0` | `$0` | No subtractions on lines 25–29 | `IT-203-I (2025) p. 19, Line 30` |
| **Line 31** | New York adjusted gross income | `$81,200` | `$60,000` | Subtract line 30 from line 23 | `IT-203-I (2025) p. 19, Line 31` |
| **Line 32** | Federal NYAGI | `$81,200` | — | Transferred from Line 31 Federal amount column | `IT-203-I (2025) p. 19, Line 32` |
| **Line 33** | Standard deduction | `$8,000` | — | Single standard deduction table | `IT-203-I (2025) p. 19, Line 33` |
| **Line 34** | Subtract line 33 from line 32 | `$73,200` | — | `$81,200 - $8,000` | `IT-203-I (2025) p. 19, Line 34` |
| **Line 35** | Dependent exemptions | `$0` | — | 0 dependents in Item I × $1,000 | `IT-203-I (2025) p. 19, Line 35` |
| **Line 36** | Subtract line 35 from line 34 | `$73,200` | — | `$73,200 - $0` | `IT-203-I (2025) p. 19, Line 36` |
| **Line 37** | New York State taxable income | `$73,200` | — | Line 36 amount | `IT-203-I (2025) p. 19, Line 37` |
| **Line 38** | NYS tax on line 37 amount | `$3,862` | — | NYS Tax Rate Schedule for Single: `$600 + 5.50% × ($73,200 - $13,900) = $3,861.50` -> rounds to `$3,862` | `IT-203-I (2025) p. 20, Line 38; p. 40, Schedule X` |
| **Line 39** | NYS household credit | `$0` | — | Household Credit Table 1: Federal NYAGI `$81,200` > `$28,000` limit | `IT-203-I (2025) p. 20, Table 1` |
| **Line 40** | Subtract line 39 from line 38 | `$3,862` | — | `$3,862 - $0` | `IT-203-I (2025) p. 21, Line 40` |
| **Line 44** | Base tax | `$3,862` | — | Line 40 amount (no lines 41–43 credits) | `IT-203-I (2025) p. 21, Line 44` |
| **Line 45** | Income percentage | `0.7389` | — | Line 31 NYS column (`$60,000`) ÷ Line 31 Federal column (`$81,200`) = `0.738916...` rounded to 4 decimals: `0.7389` | `IT-203-I (2025) p. 21, Line 45` |
| **Line 46** | Allocated New York State tax | `$2,854` | — | Line 44 × Line 45: `$3,862 × 0.7389 = $2,853.6318` -> rounds to `$2,854` | `IT-203-I (2025) p. 21, Line 46` |
| **Line 47** | Form IT-203-ATT Line 8 nonrefundable credits | `$0` | — | No nonrefundable credits | `IT-203-I (2025) p. 21, Line 47` |
| **Line 48** | Subtract line 47 from line 46 | `$2,854` | — | `$2,854 - $0` | `IT-203-I (2025) p. 21, Line 48` |
| **Line 49** | Form IT-203-ATT Line 33 net other NYS taxes | `$0` | — | No other taxes | `IT-203-I (2025) p. 21, Line 49` |
| **Line 50** | Total New York State taxes | `$2,854` | — | Line 48 + Line 49 (`$2,854 + $0`) | `IT-203-I (2025) p. 21, Line 50` |
| **Line 51** | Part-year NYC resident tax | `$0` | — | Full-year nonresident of NYC | `IT-203-I (2025) p. 21, Line 51` |
| **Line 52f**| Total MCTMT | `$0` | — | Line 52d + Line 52e ($0 + $0); no net earnings from self-employment | `IT-203-I (2025) p. 22, Line 52f` |
| **Line 53** | Yonkers nonresident earnings tax | `$0` | — | Did not work in Yonkers | `IT-203-I (2025) p. 24, Line 53` |
| **Line 54** | Part-year Yonkers resident surcharge | `$0` | — | Full-year nonresident of Yonkers | `IT-203-I (2025) p. 24, Line 54` |
| **Line 55** | Total local taxes | `$0` | — | Sum of lines 51, 52f, 53, 54 | `IT-203-I (2025) p. 25, Line 55` |
| **Line 58** | Total taxes | `$2,854` | — | Line 50 + Line 55 (`$2,854 + $0`) | `IT-203-I (2025) p. 25, Line 58` |
| **Line 59** | Enter amount from line 58 | `$2,854` | — | Line 58 amount transferred to payments page | `IT-203-I (2025) p. 25, Line 59` |
| **Line 62** | New York State tax withheld | `$3,000` | — | Form W-2 Box 17 | `IT-203-I (2025) p. 26, Line 62` |
| **Line 66** | Total payments | `$3,000` | — | Sum of lines 60 through 65 | `IT-203-I (2025) p. 27, Line 66` |
| **Line 67** | Amount overpaid | `$146` | — | Line 66 minus Line 59 (`$3,000 - $2,854`) | `IT-203-I (2025) p. 27, Line 67` |
| **Line 68** | Amount of line 67 available for refund | `$146` | — | Full overpayment available for refund | `IT-203-I (2025) p. 27, Line 68` |
| **Line 68b**| Total refund after 529 deposit | `$146` | — | Line 68 minus line 68a ($146 - $0) | `IT-203-I (2025) p. 27, Line 68b` |
| **Line 69** | Amount of line 67 applied to 2026 estimated tax | `$0` | — | $0 applied to estimated tax | `IT-203-I (2025) p. 27, Line 69` |

---

## Scenario NY6-2: Part-Year NYS Resident (MFJ Couple Moved In July 1, 2025), Split Wages and Interest, Item G Move Dates, Living Quarters (Form IT-203-B Schedule B), Dependent Exemption

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Part-year residents of New York State.
  - Nonresident period: January 1, 2025 through June 30, 2025 (lived in Stamford, CT).
  - Resident period: July 1, 2025 through December 31, 2025 (moved to 50 Main St, Apt 8C, White Plains, NY 10601; Westchester County).
  - Both spouses moved into NYS on `07012025` (`Item G Taxpayer: Date moved into NYS 07012025, Box 1 (lived in NYS) 6 months, Box 2 (lived outside NYS) 6 months; Spouse: Date moved into NYS 07012025, Box 1 (lived in NYS) 6 months, Box 2 (lived outside NYS) 6 months`).
- **Living Quarters in NYS (Item H):** Maintained living quarters in NYS (`Item H(1) = Yes`, `Item H(2) = 0` days spent in NYS while nonresident). Triggered Form IT-203-B Schedule B requirement.
- **Yonkers Living Quarters & Employment (Item D2):** Did not live or work in Yonkers (`Item D2(1) = No`, `Item D2(2) = 0`, `Item D2(3) = 0`, `Item D2(4) = No`).
- **Living Quarters in NYC (Item E):** Did not maintain living quarters in NYC (`Item E(1) = No`, `Item E(2) = 0`).
- **Federal Dependency (Item C):** Cannot be claimed as dependents on another return (`Item C = No`).
- **Federal Itemization (Item B):** Claimed federal standard deduction (`Item B = No`).
- **Foreign Accounts (Item D1):** No foreign financial accounts (`Item D1 = No`).
- **Special Conditions (Item F):** None (left blank).
- **Dependents (Item I):** 1 qualifying child: Lucas Vance, SSN: 000-00-6203, Relationship: Son, DOB: 2018-04-12. <!-- pii-ok: synthetic test fixture -->

#### Source Documents
1. **Form W-2 (Primary Taxpayer: Marcus Vance, SSN: 000-00-6201; Employer: Synthetic Stamford Tech Solutions LLC, EIN: 00-1106201, 100 Tresser Blvd, Stamford, CT 06901):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Wages, tips, other compensation): `$100,000`
   - Box 2 (Federal income tax withheld): `$11,500`
   - Nonresident period earnings (Jan 1 – Jun 30, services in CT): `$50,000` (not NY source).
   - Resident period earnings (Jul 1 – Dec 31, while NY resident): `$50,000` (all income received while a NY resident is sourced to NY: Tax Law § 638; IT-203-I p. 10).
   - Box 15: `NY`, Box 16: `$50,000`, Box 17 (NYS withholding): `$2,400`.
2. **Form 1099-INT (Joint: Marcus & Elena Vance, Spouse SSN: 000-00-6202; Payer: Synthetic National Bank, EIN: 00-2206201):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Interest income): `$2,000`
   - Received while nonresident (Jan 1 – Jun 30): `$1,000` (not NY source: Tax Law § 631(b)(2)).
   - Received while NY resident (Jul 1 – Dec 31): `$1,000` (sourced to NY because received while resident: Tax Law § 638).

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$100,000`
- Federal Form 1040 Line 2b (Taxable interest): `$2,000`
- Federal Form 1040 Line 9 (Total income): `$102,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$102,000`

---

### 2. Form IT-203-B Schedule B (Living Quarters) Table (NY6-2)

Because Item H(1) is "Yes", taxpayers must complete Form IT-203-B, Schedule B detailing their New York State living quarters:

| IT-203-B Schedule B Field | Value | Citation |
|---|---|---|
| **Taxpayer Name and SSN** | Marcus Vance / 000-00-6201 | `IT-203-B (2025) p. 2` | <!-- pii-ok: synthetic test fixture -->
| **Spouse Name and SSN** | Elena Vance / 000-00-6202 | `IT-203-B (2025) p. 2` | <!-- pii-ok: synthetic test fixture -->
| **Living Quarters in NYS Checkbox** | Yes (maintained during tax year) | `IT-203-B (2025) p. 2, Schedule B` |
| **Entire Year Checkbox** | No (maintained part of year) | `IT-203-B (2025) p. 2, Schedule B` |
| **Column A: Street Address** | 50 Main St, Apt 8C | `IT-203-B (2025) p. 2, Schedule B` |
| **Column B: City, Village, PO** | White Plains | `IT-203-B (2025) p. 2, Schedule B` |
| **Column C: State** | NY | `IT-203-B (2025) p. 2, Schedule B` |
| **Column D: ZIP Code** | 10601 | `IT-203-B (2025) p. 2, Schedule B` |
| **Column E: Quarters Still Maintained?** | Yes | `IT-203-B (2025) p. 2, Schedule B` |
| **Number of Days Spent in NYS** | `184` (July 1, 2025 through December 31, 2025) | `IT-203-I (2025) p. 34, Schedule B` |

---

### 3. Form IT-203 Line-by-Line Table (NY6-2)

| IT-203 Line | Description | Federal Amount | NYS Amount | How Derived | Citation |
|---|---|---:|---:|---|---|
| **Item A** | Filing status | Married filing jointly (box 2) | Married filing jointly (box 2) | Matches federal filing status | `IT-203-I (2025) p. 6, Item A` |
| **Item B** | Federal itemized deduction | No | No | Claimed federal standard deduction | `IT-203-I (2025) p. 6, Item B` |
| **Item C** | Claimed as dependent | No | No | Cannot be claimed by another | `IT-203-I (2025) p. 6, Item C` |
| **Item D1** | Foreign financial accounts | No | No | No foreign financial accounts | `IT-203-I (2025) p. 6, Item D1` |
| **Item D2** | Yonkers living quarters / work | No (0 mos / 0 mos / No) | No (0 mos / 0 mos / No) | Did not live or work in Yonkers (`D2(1)=No, D2(2)=0, D2(3)=0, D2(4)=No`) | `IT-203-I (2025) p. 6, Item D2` |
| **Item E** | Living quarters in NYC | No (0 mos) | No (0 mos) | Did not maintain quarters in NYC (`E(1)=No, E(2)=0`) | `IT-203-I (2025) p. 6, Item E` |
| **Item F** | Special conditions | *blank* | *blank* | No special conditions | `IT-203-I (2025) p. 7, Item F` |
| **Item G** | Part-year NYS resident dates | Taxpayer: Date `07012025`, 6 mos res, 6 mos nonres; Spouse: Date `07012025`, 6 mos res, 6 mos nonres | — | Moved from Connecticut into NY on July 1, 2025 | `IT-203-I (2025) p. 7, Item G` |
| **Item H** | Living quarters in NYS | Yes, 0 days in NYS while nonres | — | Leased apartment in White Plains July 1–Dec 31 (completes IT-203-B Sched B) | `IT-203-I (2025) p. 8, Item H` |
| **Item I** | Dependents | 1 | — | Lucas Vance (son, DOB: 2018-04-12, SSN: 000-00-6203) | `IT-203-I (2025) p. 8, Item I` | <!-- pii-ok: synthetic test fixture -->
| **Line 1** | Wages, salaries, tips, etc. | `$100,000` | `$50,000` | Fed 1040 line 1z; NYS column: earnings while NY resident (Tax Law § 638) | `IT-203-I (2025) p. 10, Line 1` |
| **Line 2** | Taxable interest income | `$2,000` | `$1,000` | Fed 1040 line 2b; NYS column: interest received while NY resident | `IT-203-I (2025) p. 11, Line 2` |
| **Line 17** | Total federal income | `$102,000` | `$51,000` | Sum of lines 1 through 16 | `IT-203-I (2025) p. 15, Line 17` |
| **Line 18** | Total federal adjustments | `$0` | `$0` | Line 10 from federal return | `IT-203-I (2025) p. 15, Line 18` |
| **Line 19** | Federal adjusted gross income | `$102,000` | `$51,000` | Line 17 minus Line 18 | `IT-203-I (2025) p. 15, Line 19` |
| **Line 23** | Add lines 19 through 22 | `$102,000` | `$51,000` | `$102,000 + $0` / `$51,000 + $0` (no additions on lines 20–22) | `IT-203-I (2025) p. 16, Line 23` |
| **Line 24** | Taxable state/local refunds (from line 4) | `$0` | `$0` | Line 4 amount | `IT-203-I (2025) p. 16, Line 24` |
| **Line 30** | Add lines 24 through 29 | `$0` | `$0` | No subtractions on lines 25–29 | `IT-203-I (2025) p. 19, Line 30` |
| **Line 31** | New York adjusted gross income | `$102,000` | `$51,000` | Subtract line 30 from line 23 | `IT-203-I (2025) p. 19, Line 31` |
| **Line 32** | Federal NYAGI | `$102,000` | — | Transferred from Line 31 Federal amount column | `IT-203-I (2025) p. 19, Line 32` |
| **Line 33** | Standard deduction | `$16,050` | — | Married filing jointly standard deduction table | `IT-203-I (2025) p. 19, Line 33` |
| **Line 34** | Subtract line 33 from line 32 | `$85,950` | — | `$102,000 - $16,050` | `IT-203-I (2025) p. 19, Line 34` |
| **Line 35** | Dependent exemptions | `$1,000` | — | 1 dependent claimed in Item I × $1,000 | `IT-203-I (2025) p. 19, Line 35` |
| **Line 36** | Subtract line 35 from line 34 | `$84,950` | — | `$85,950 - $1,000` | `IT-203-I (2025) p. 19, Line 36` |
| **Line 37** | New York State taxable income | `$84,950` | — | Line 36 amount | `IT-203-I (2025) p. 19, Line 37` |
| **Line 38** | NYS tax on line 37 amount | `$4,340` | — | NYS Tax Rate Schedule for MFJ: `$1,202 + 5.50% × ($84,950 - $27,900) = $4,339.75` -> rounds to `$4,340` | `IT-203-I (2025) p. 20, Line 38; p. 40, Schedule Y` |
| **Line 39** | NYS household credit | `$0` | — | Household Credit Table 2: Federal NYAGI `$102,000` > `$32,000` limit | `IT-203-I (2025) p. 20, Table 2` |
| **Line 40** | Subtract line 39 from line 38 | `$4,340` | — | `$4,340 - $0` | `IT-203-I (2025) p. 21, Line 40` |
| **Line 44** | Base tax | `$4,340` | — | Line 40 amount | `IT-203-I (2025) p. 21, Line 44` |
| **Line 45** | Income percentage | `0.5000` | — | Line 31 NYS column (`$51,000`) ÷ Line 31 Federal column (`$102,000`) = `0.5000` (4 decimal places) | `IT-203-I (2025) p. 21, Line 45` |
| **Line 46** | Allocated New York State tax | `$2,170` | — | Line 44 × Line 45: `$4,340 × 0.5000 = $2,170.00` | `IT-203-I (2025) p. 21, Line 46` |
| **Line 47** | Form IT-203-ATT Line 8 nonrefundable credits | `$0` | — | No nonrefundable credits | `IT-203-I (2025) p. 21, Line 47` |
| **Line 48** | Subtract line 47 from line 46 | `$2,170` | — | `$2,170 - $0` | `IT-203-I (2025) p. 21, Line 48` |
| **Line 49** | Form IT-203-ATT Line 33 net other NYS taxes | `$0` | — | No other taxes | `IT-203-I (2025) p. 21, Line 49` |
| **Line 50** | Total New York State taxes | `$2,170` | — | Line 48 + Line 49 (`$2,170 + $0`) | `IT-203-I (2025) p. 21, Line 50` |
| **Line 51** | Part-year NYC resident tax | `$0` | — | Nonresident of NYC (lived in White Plains) | `IT-203-I (2025) p. 21, Line 51` |
| **Line 52f**| Total MCTMT | `$0` | — | Line 52d + Line 52e ($0 + $0); no self-employment earnings | `IT-203-I (2025) p. 22, Line 52f` |
| **Line 53** | Yonkers nonresident earnings tax | `$0` | — | Did not work in Yonkers | `IT-203-I (2025) p. 24, Line 53` |
| **Line 54** | Part-year Yonkers resident surcharge | `$0` | — | Nonresident of Yonkers | `IT-203-I (2025) p. 24, Line 54` |
| **Line 55** | Total local taxes | `$0` | — | Sum of lines 51, 52f, 53, 54 | `IT-203-I (2025) p. 25, Line 55` |
| **Line 58** | Total taxes | `$2,170` | — | Line 50 + Line 55 (`$2,170 + $0`) | `IT-203-I (2025) p. 25, Line 58` |
| **Line 59** | Enter amount from line 58 | `$2,170` | — | Line 58 amount transferred to payments page | `IT-203-I (2025) p. 25, Line 59` |
| **Line 62** | New York State tax withheld | `$2,400` | — | Form W-2 Box 17 | `IT-203-I (2025) p. 26, Line 62` |
| **Line 66** | Total payments | `$2,400` | — | Sum of lines 60 through 65 | `IT-203-I (2025) p. 27, Line 66` |
| **Line 67** | Amount overpaid | `$230` | — | Line 66 minus Line 59 (`$2,400 - $2,170`) | `IT-203-I (2025) p. 27, Line 67` |
| **Line 68** | Amount of line 67 available for refund | `$230` | — | Full overpayment available for refund | `IT-203-I (2025) p. 27, Line 68` |
| **Line 68b**| Total refund after 529 deposit | `$230` | — | Line 68 minus line 68a ($230 - $0) | `IT-203-I (2025) p. 27, Line 68b` |
| **Line 69** | Amount of line 67 applied to 2026 estimated tax | `$0` | — | $0 applied to estimated tax | `IT-203-I (2025) p. 27, Line 69` |

---

## Scenario NY6-3: High-Income Nonresident (Federal NYAGI > $107,650), Tax Computation Worksheet 7 Recapture, Income Percentage, Allocated NYS Tax

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year nonresident of New York State (permanent home: 100 Grand St, Apt 12A, Hoboken, NJ 07030; Hudson County).
- **Federal Itemization:** Claimed federal standard deduction (`Item B = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another return (`Item C = No`).
- **Foreign Accounts:** No foreign financial accounts (`Item D1 = No`).
- **Yonkers Living Quarters & Employment:** Did not live or work in Yonkers (`Item D2(1) = No`, `Item D2(2) = 0`, `Item D2(3) = 0`, `Item D2(4) = No`).
- **Living Quarters in NYC:** Did not maintain living quarters in NYC (`Item E(1) = No`, `Item E(2) = 0`).
- **Special Conditions (Item F):** None (left blank).
- **Part-Year Residency Dates (Item G):** Left blank (full-year nonresident).
- **Living Quarters in NYS (Item H):** Did not maintain living quarters in NYS (`Item H(1) = No`, `Item H(2) = 0` days in NYS).
- **Dependents (Item I):** 0 dependents.

#### Source Documents
1. **Form W-2 (Primary Taxpayer: Chloe Bennett, SSN: 000-00-6301; Employer: Synthetic Wall Street Advisory Corp, EIN: 00-1106301, 1 Liberty St, New York, NY 10006):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Wages, tips, other compensation): `$130,000`
   - Box 2 (Federal income tax withheld): `$18,500`
   - Box 15: `NY`, Box 16: `$130,000`, Box 17 (NYS withholding): `$4,500`.
2. **Form 1099-B (Consolidated Brokerage Statement, Synthetic Jersey Investments LLC, EIN: 00-2206301):** <!-- pii-ok: synthetic test fixture -->
   - Long-term capital gains from sale of corporate stocks: `$10,000`
   - Intangible personal property gain not employed in a NY business; not NY source income: Tax Law § 631(b)(2); IT-203-I p. 12.

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$130,000`
- Federal Form 1040 Line 7 (Capital gain from Schedule D): `$10,000`
- Federal Form 1040 Line 9 (Total income): `$140,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$140,000`

---

### 2. Form IT-203-B Schedule A (Wage Allocation) Table (NY6-3)

Chloe Bennett worked 230 actual working days in 2025. She spent 115 days physically working in Manhattan and 115 days working in New Jersey (traveling to NJ corporate clients).

| IT-203-B Line | Description | Value | How Derived | Citation |
|---|---|---:|---|---|
| **Header** | Name and SSN | Chloe Bennett / 000-00-6301 | Matches Form IT-203 | `IT-203-B (2025) p. 1` | <!-- pii-ok: synthetic test fixture -->
| **Schedule A** | Job 1: Employer name | Synthetic Wall Street Advisory Corp | Form W-2 Box c | `IT-203-I (2025) p. 33, Schedule A` |
| **Line 1a** | Total days in year | `365` | Calendar year 2025 | `IT-203-I (2025) p. 33, Line 1a` |
| **Line 1b** | Saturdays and Sundays | `104` | 52 weekends | `IT-203-I (2025) p. 33, Line 1b` |
| **Line 1c** | Holidays | `11` | 11 recognized holidays | `IT-203-I (2025) p. 33, Line 1c` |
| **Line 1d** | Sick leave | `5` | 5 sick days | `IT-203-I (2025) p. 33, Line 1d` |
| **Line 1e** | Vacation | `15` | 15 vacation days | `IT-203-I (2025) p. 33, Line 1e` |
| **Line 1f** | Other nonworking days | `0` | None | `IT-203-I (2025) p. 33, Line 1f` |
| **Line 1g** | Total nonworking days | `135` | Sum of lines 1b through 1f (`104 + 11 + 5 + 15 + 0`) | `IT-203-I (2025) p. 33, Line 1g` |
| **Line 1h** | Total days worked in year | `230` | Line 1a minus Line 1g (`365 - 135`) | `IT-203-I (2025) p. 33, Line 1h` |
| **Line 1i** | Days worked outside NYS | `115` | Client service days in New Jersey | `IT-203-I (2025) p. 33, Line 1i` |
| **Line 1j** | Days worked at home | `0` | 0 days telecommuting | `IT-203-I (2025) p. 33, Line 1j` |
| **Line 1k** | Days worked outside NYS other than home | `115` | Line 1i minus Line 1j (`115 - 0`) | `IT-203-I (2025) p. 34, Line 1k` |
| **Line 1l** | Days worked in NYS | `115` | Line 1h minus Line 1k (`230 - 115`) | `IT-203-I (2025) p. 34, Line 1l` |
| **Line 1m** | Enter number of days from line 1h above | `230` | Line 1h total days worked | `IT-203-I (2025) p. 34, Line 1m` |
| **Line 1n** | Allocation ratio | `0.5000` | Line 1l ÷ Line 1m (`115 / 230 = 0.5000`) | `IT-203-I (2025) p. 34, Line 1n` |
| **Line 1o** | Total wages to allocate | `$130,000` | Form W-2 Box 1 wages | `IT-203-I (2025) p. 34, Line 1o` |
| **Line 1p** | NYS allocated wages | `$65,000` | Line 1n × Line 1o (`0.5000 × $130,000`); transferred to Form IT-203, Line 1 NYS column | `IT-203-I (2025) p. 34, Line 1p` |

---

### 3. Tax Computation Worksheet 7 Table (NY6-3)

Because Federal NYAGI (`$140,000`) exceeds `$107,650`, the taxpayer cannot use the NYS Tax Table or standard Tax Rate Schedule alone. For Single taxpayers with NYAGI between `$107,650` and `$157,650` and Taxable Income $\le \$215,400$, **Tax Computation Worksheet 7** phases in the benefit of the lower tax brackets (IT-203-I p. 20, referencing IT-203-I p. 43):

| Worksheet 7 Line | Description | Amount / Calculation | Citation |
|---|---|---:|---|
| **Line 1** | Enter NYAGI from Form IT-203, line 32 | `$140,000` | `IT-203-I (2025) p. 43, Line 1` |
| **Line 2** | Enter taxable income from Form IT-203, line 37 | `$132,000` | `IT-203-I (2025) p. 43, Line 2` |
| **Line 3** | Multiply line 2 by 6.00% (.06) | `$7,920.00` (`$132,000 × 0.06`) | `IT-203-I (2025) p. 43, Line 3` |
| **Line 4** | NYS tax on line 2 from Single Tax Rate Schedule | `$7,352.00` (`$4,271 + 6.00% × ($132,000 - $80,650)`) | `IT-203-I (2025) p. 40, Schedule X; p. 43, Line 4` |
| **Line 5** | Subtract line 4 from line 3 (tax benefit of lower brackets) | `$568.00` (`$7,920.00 - $7,352.00`) | `IT-203-I (2025) p. 43, Line 5` |
| **Line 6** | Enter the excess of line 1 over $107,650 (subtract $107,650 from line 1) | `$32,350` (`$140,000 - $107,650`) | `IT-203-I (2025) p. 43, Line 6` |
| **Line 7** | Divide line 6 by $50,000 (round to 4 decimal places) | `0.6470` (`$32,350 / $50,000`) | `IT-203-I (2025) p. 43, Line 7` |
| **Line 8** | Multiply line 5 by line 7 (benefit recaptured) | `$367.50` (`$568.00 × 0.6470 = $367.496`) | `IT-203-I (2025) p. 43, Line 8` |
| **Line 9** | Add lines 4 and 8; round to nearest whole dollar | `$7,719` (`$7,352.00 + $367.496 = $7,719.496`) | `IT-203-I (2025) p. 43, Line 9` |

Enter `$7,719` on Form IT-203, Line 38.

---

### 4. Form IT-203 Line-by-Line Table (NY6-3)

| IT-203 Line | Description | Federal Amount | NYS Amount | How Derived | Citation |
|---|---|---:|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single (box 1) | Matches federal filing status | `IT-203-I (2025) p. 6, Item A` |
| **Item B** | Federal itemized deduction | No | No | Claimed federal standard deduction | `IT-203-I (2025) p. 6, Item B` |
| **Item C** | Claimed as dependent | No | No | Cannot be claimed by another | `IT-203-I (2025) p. 6, Item C` |
| **Item D1** | Foreign financial accounts | No | No | No foreign financial accounts | `IT-203-I (2025) p. 6, Item D1` |
| **Item D2** | Yonkers living quarters / work | No (0 mos / 0 mos / No) | No (0 mos / 0 mos / No) | Did not live or work in Yonkers (`D2(1)=No, D2(2)=0, D2(3)=0, D2(4)=No`) | `IT-203-I (2025) p. 6, Item D2` |
| **Item E** | Living quarters in NYC | No (0 mos) | No (0 mos) | Did not maintain quarters in NYC (`E(1)=No, E(2)=0`) | `IT-203-I (2025) p. 6, Item E` |
| **Item F** | Special conditions | *blank* | *blank* | No special conditions | `IT-203-I (2025) p. 7, Item F` |
| **Item G** | Part-year NYS resident dates | *blank* | *blank* | Full-year nonresident leaves blank | `IT-203-I (2025) p. 7, Item G` |
| **Item H** | Living quarters in NYS | No (0 days) | No (0 days) | Did not maintain quarters; 0 days in NYS (`H(1)=No, H(2)=0`) | `IT-203-I (2025) p. 8, Item H` |
| **Item I** | Dependents | 0 | 0 | 0 dependents | `IT-203-I (2025) p. 8, Item I` |
| **Line 1** | Wages, salaries, tips, etc. | `$130,000` | `$65,000` | Fed 1040 line 1z; NYS from IT-203-B Line 1p | `IT-203-I (2025) p. 10, Line 1` |
| **Line 7** | Capital gain or loss | `$10,000` | `$0` | Fed 1040 line 7; nonresident capital gain on stocks not NY source | `Tax Law § 631(b)(2); IT-203-I (2025) p. 12, Line 7` |
| **Line 17** | Total federal income | `$140,000` | `$65,000` | Sum of lines 1 through 16 | `IT-203-I (2025) p. 15, Line 17` |
| **Line 18** | Total federal adjustments | `$0` | `$0` | Line 10 from federal return | `IT-203-I (2025) p. 15, Line 18` |
| **Line 19** | Federal adjusted gross income | `$140,000` | `$65,000` | Line 17 minus Line 18 | `IT-203-I (2025) p. 15, Line 19` |
| **Line 23** | Add lines 19 through 22 | `$140,000` | `$65,000` | `$140,000 + $0` / `$65,000 + $0` (no additions on lines 20–22) | `IT-203-I (2025) p. 16, Line 23` |
| **Line 24** | Taxable state/local refunds (from line 4) | `$0` | `$0` | Line 4 amount | `IT-203-I (2025) p. 16, Line 24` |
| **Line 30** | Add lines 24 through 29 | `$0` | `$0` | No subtractions on lines 25–29 | `IT-203-I (2025) p. 19, Line 30` |
| **Line 31** | New York adjusted gross income | `$140,000` | `$65,000` | Subtract line 30 from line 23 | `IT-203-I (2025) p. 19, Line 31` |
| **Line 32** | Federal NYAGI | `$140,000` | — | Transferred from Line 31 Federal amount column | `IT-203-I (2025) p. 19, Line 32` |
| **Line 33** | Standard deduction | `$8,000` | — | Single standard deduction table | `IT-203-I (2025) p. 19, Line 33` |
| **Line 34** | Subtract line 33 from line 32 | `$132,000` | — | `$140,000 - $8,000` | `IT-203-I (2025) p. 19, Line 34` |
| **Line 35** | Dependent exemptions | `$0` | — | 0 dependents in Item I × $1,000 | `IT-203-I (2025) p. 19, Line 35` |
| **Line 36** | Subtract line 35 from line 34 | `$132,000` | — | `$132,000 - $0` | `IT-203-I (2025) p. 19, Line 36` |
| **Line 37** | New York State taxable income | `$132,000` | — | Line 36 amount | `IT-203-I (2025) p. 19, Line 37` |
| **Line 38** | NYS tax on line 37 amount | `$7,719` | — | Computed via Tax Computation Worksheet 7 (see table above) | `IT-203-I (2025) p. 20, Line 38; p. 43, Worksheet 7` |
| **Line 39** | NYS household credit | `$0` | — | Household Credit Table 1: Federal NYAGI `$140,000` > `$28,000` limit | `IT-203-I (2025) p. 20, Table 1` |
| **Line 40** | Subtract line 39 from line 38 | `$7,719` | — | `$7,719 - $0` | `IT-203-I (2025) p. 21, Line 40` |
| **Line 44** | Base tax | `$7,719` | — | Line 40 amount | `IT-203-I (2025) p. 21, Line 44` |
| **Line 45** | Income percentage | `0.4643` | — | Line 31 NYS column (`$65,000`) ÷ Line 31 Federal column (`$140,000`) = `0.4642857...` rounded to 4 decimals: `0.4643` | `IT-203-I (2025) p. 21, Line 45` |
| **Line 46** | Allocated New York State tax | `$3,584` | — | Line 44 × Line 45: `$7,719 × 0.4643 = $3,583.9317` -> rounds to `$3,584` | `IT-203-I (2025) p. 21, Line 46` |
| **Line 47** | Form IT-203-ATT Line 8 nonrefundable credits | `$0` | — | No nonrefundable credits | `IT-203-I (2025) p. 21, Line 47` |
| **Line 48** | Subtract line 47 from line 46 | `$3,584` | — | `$3,584 - $0` | `IT-203-I (2025) p. 21, Line 48` |
| **Line 49** | Form IT-203-ATT Line 33 net other NYS taxes | `$0` | — | No other taxes | `IT-203-I (2025) p. 21, Line 49` |
| **Line 50** | Total New York State taxes | `$3,584` | — | Line 48 + Line 49 (`$3,584 + $0`) | `IT-203-I (2025) p. 21, Line 50` |
| **Line 51** | Part-year NYC resident tax | `$0` | — | Nonresident of NYC | `IT-203-I (2025) p. 21, Line 51` |
| **Line 52f**| Total MCTMT | `$0` | — | Line 52d + Line 52e ($0 + $0); no self-employment earnings | `IT-203-I (2025) p. 22, Line 52f` |
| **Line 53** | Yonkers nonresident earnings tax | `$0` | — | Did not work in Yonkers | `IT-203-I (2025) p. 24, Line 53` |
| **Line 54** | Part-year Yonkers resident surcharge | `$0` | — | Nonresident of Yonkers | `IT-203-I (2025) p. 24, Line 54` |
| **Line 55** | Total local taxes | `$0` | — | Sum of lines 51, 52f, 53, 54 | `IT-203-I (2025) p. 25, Line 55` |
| **Line 58** | Total taxes | `$3,584` | — | Line 50 + Line 55 (`$3,584 + $0`) | `IT-203-I (2025) p. 25, Line 58` |
| **Line 59** | Enter amount from line 58 | `$3,584` | — | Line 58 amount transferred to payments page | `IT-203-I (2025) p. 25, Line 59` |
| **Line 62** | New York State tax withheld | `$4,500` | — | Form W-2 Box 17 | `IT-203-I (2025) p. 26, Line 62` |
| **Line 66** | Total payments | `$4,500` | — | Sum of lines 60 through 65 | `IT-203-I (2025) p. 27, Line 66` |
| **Line 67** | Amount overpaid | `$916` | — | Line 66 minus Line 59 (`$4,500 - $3,584`) | `IT-203-I (2025) p. 27, Line 67` |
| **Line 68** | Amount of line 67 available for refund | `$916` | — | Full overpayment available for refund | `IT-203-I (2025) p. 27, Line 68` |
| **Line 68b**| Total refund after 529 deposit | `$916` | — | Line 68 minus line 68a ($916 - $0) | `IT-203-I (2025) p. 27, Line 68b` |
| **Line 69** | Amount of line 67 applied to 2026 estimated tax | `$0` | — | $0 applied to estimated tax | `IT-203-I (2025) p. 27, Line 69` |

---

## Scenario NY6-4: Full-Year Nonresident Working in Yonkers, Allocated NYS Wages, Form Y-203 Yonkers Nonresident Earnings Tax, NYS Tax Table Lookup

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year nonresident of New York State and full-year resident of Connecticut (permanent home: 12 Maple St, Greenwich, CT 06830; Fairfield County).
- **Employment in Yonkers:** Employed as a plant supervisor physically at a manufacturing facility located entirely within the City of Yonkers, Westchester County, New York (500 Nepperhan Ave, Yonkers, NY 10701).
- **Federal Itemization:** Claimed federal standard deduction (`Item B = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another return (`Item C = No`).
- **Foreign Accounts:** No foreign financial accounts (`Item D1 = No`).
- **Yonkers Living Quarters & Employment:** Did not maintain living quarters in Yonkers (`Item D2(1) = No`, `Item D2(2) = 0`, `Item D2(3) = 0`). Worked in Yonkers while nonresident (`Item D2(4) = Yes`).
- **Living Quarters in NYC:** Did not maintain living quarters in NYC (`Item E(1) = No`, `Item E(2) = 0`).
- **Special Conditions (Item F):** None (left blank).
- **Part-Year Residency Dates (Item G):** Left blank (full-year nonresident).
- **Living Quarters in NYS (Item H):** Did not maintain living quarters in NYS (`Item H(1) = No`, `Item H(2) = 0` days in NYS other than commuting).
- **Dependents (Item I):** 0 dependents.

#### Source Documents
1. **Form W-2 (Primary Taxpayer: Dominic Rossi, SSN: 000-00-6401; Employer: Synthetic Yonkers Manufacturing Corp, EIN: 00-1106401, 500 Nepperhan Ave, Yonkers, NY 10701):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Wages, tips, other compensation): `$60,000`
   - Box 2 (Federal income tax withheld): `$6,400`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$60,000`
   - Box 17 (State income tax withheld): `$2,800`
   - Box 18 (Local wages): `$60,000`
   - Box 19 (Local income tax withheld): `$300`
   - Box 20 (Locality name): `YONKERS`

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$60,000`
- Federal Form 1040 Line 9 (Total income): `$60,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$60,000`

---

### 2. Form IT-203-B Schedule A (Wage Allocation) Table (NY6-4)

Dominic Rossi performed 100% of his services physically within the City of Yonkers, NY:

| IT-203-B Line | Description | Value | How Derived | Citation |
|---|---|---:|---|---|
| **Header** | Name and SSN | Dominic Rossi / 000-00-6401 | Matches Form IT-203 | `IT-203-B (2025) p. 1` | <!-- pii-ok: synthetic test fixture -->
| **Schedule A** | Job 1: Employer name | Synthetic Yonkers Manufacturing Corp | Form W-2 Box c | `IT-203-I (2025) p. 33, Schedule A` |
| **Line 1a** | Total days in year | `365` | Calendar year 2025 | `IT-203-I (2025) p. 33, Line 1a` |
| **Line 1g** | Total nonworking days | `130` | 104 weekend days + 11 holidays + 5 sick + 10 vacation | `IT-203-I (2025) p. 33, Line 1g` |
| **Line 1h** | Total days worked in year | `235` | Line 1a minus Line 1g (`365 - 130`) | `IT-203-I (2025) p. 33, Line 1h` |
| **Line 1i** | Days worked outside NYS | `0` | 0 days outside NYS | `IT-203-I (2025) p. 33, Line 1i` |
| **Line 1j** | Days worked at home | `0` | 0 days telecommuting | `IT-203-I (2025) p. 33, Line 1j` |
| **Line 1k** | Days worked outside NYS other than home | `0` | `0 - 0` | `IT-203-I (2025) p. 34, Line 1k` |
| **Line 1l** | Days worked in NYS | `235` | Line 1h minus Line 1k (`235 - 0`) | `IT-203-I (2025) p. 34, Line 1l` |
| **Line 1m** | Enter number of days from line 1h above | `235` | Line 1h total days worked | `IT-203-I (2025) p. 34, Line 1m` |
| **Line 1n** | Allocation ratio | `1.0000` | Line 1l ÷ Line 1m (`235 / 235 = 1.0000`) | `IT-203-I (2025) p. 34, Line 1n` |
| **Line 1o** | Total wages to allocate | `$60,000` | Form W-2 Box 1 wages | `IT-203-I (2025) p. 34, Line 1o` |
| **Line 1p** | NYS allocated wages | `$60,000` | Line 1n × Line 1o (`1.0000 × $60,000`); transferred to Form IT-203, Line 1 NYS column | `IT-203-I (2025) p. 34, Line 1p` |

---

### 3. Form Y-203 (Yonkers Nonresident Earnings Tax Return) Table (NY6-4)

Because Dominic Rossi earned wages for services performed in the City of Yonkers while a nonresident of Yonkers, he must file Form Y-203 (Tax Law Article 30-B; `nys.y203i.2025` p. 1):

| Form Y-203 Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Header** | Taxpayer name, SSN, and address | Dominic Rossi / 000-00-6401 / 12 Maple St, Greenwich, CT 06830 | Nonresident of Yonkers | `Y-203 (2025) p. 1` | <!-- pii-ok: synthetic test fixture -->
| **Item A** | Allocation formula used | Allocation not needed (100% Yonkers services) | All wages earned in Yonkers | `Y-203-I (2025) p. 1, Item A` |
| **Item B** | Months worked in Yonkers | `12` | Worked entire year in Yonkers | `Y-203-I (2025) p. 1, Item B` |
| **Line 1** | Gross wages from W-2 earned in Yonkers | `$60,000` | Form W-2 Box 1 / Box 18 | `Y-203-I (2025) p. 2, Line 1` |
| **Line 2** | Net earnings from self-employment | `$0` | No self-employment earnings | `Y-203-I (2025) p. 2, Line 2` |
| **Line 3** | Total earnings subject to tax | `$60,000` | Line 1 + Line 2 (`$60,000 + $0`) | `Y-203-I (2025) p. 2, Line 3` |
| **Line 4** | Allowable exclusion | `$0` | Exclusion table: earnings over `$30,000` receive `$0` exclusion | `Y-203-I (2025) p. 2, Exclusion Table` |
| **Line 5** | Taxable earnings | `$60,000` | Line 3 minus Line 4 (`$60,000 - $0`) | `Y-203-I (2025) p. 2, Line 5` |
| **Line 6** | Yonkers nonresident earnings tax | `$300` | Line 5 × 0.50% (0.005): `$60,000 × 0.005 = $300.00` | `Y-203-I (2025) p. 2, Line 6` |

**Transfer Note**: Form Y-203 Line 6 (`$300`) transfers directly to **Form IT-203, Line 53** (*Yonkers nonresident earnings tax*; PDF field `53 dollars`). *(Note: On Form IT-201, this appears on Line 56; on Form IT-203, Line 53 is the official line for Form Y-203 tax, while Line 54 is reserved for the Part-year Yonkers resident surcharge from Form IT-360.1).*

---

### 4. Form IT-203 Line-by-Line Table (NY6-4)

| IT-203 Line | Description | Federal Amount | NYS Amount | How Derived | Citation |
|---|---|---:|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single (box 1) | Matches federal filing status | `IT-203-I (2025) p. 6, Item A` |
| **Item B** | Federal itemized deduction | No | No | Claimed federal standard deduction | `IT-203-I (2025) p. 6, Item B` |
| **Item C** | Claimed as dependent | No | No | Cannot be claimed by another | `IT-203-I (2025) p. 6, Item C` |
| **Item D1** | Foreign financial accounts | No | No | No foreign financial accounts | `IT-203-I (2025) p. 6, Item D1` |
| **Item D2** | Yonkers living quarters / work | Yes (0 mos / 0 mos / Yes) | Yes (0 mos / 0 mos / Yes) | Did not maintain quarters (`D2(1)=No, D2(2)=0, D2(3)=0`); worked in Yonkers (`D2(4)=Yes`) | `IT-203-I (2025) p. 6, Item D2` |
| **Item E** | Living quarters in NYC | No (0 mos) | No (0 mos) | Did not maintain quarters in NYC (`E(1)=No, E(2)=0`) | `IT-203-I (2025) p. 6, Item E` |
| **Item F** | Special conditions | *blank* | *blank* | No special conditions | `IT-203-I (2025) p. 7, Item F` |
| **Item G** | Part-year NYS resident dates | *blank* | *blank* | Full-year nonresident leaves blank | `IT-203-I (2025) p. 7, Item G` |
| **Item H** | Living quarters in NYS | No (0 days) | No (0 days) | Did not maintain quarters; 0 days other than commuting (`H(1)=No, H(2)=0`) | `IT-203-I (2025) p. 8, Item H` |
| **Item I** | Dependents | 0 | 0 | 0 dependents | `IT-203-I (2025) p. 8, Item I` |
| **Line 1** | Wages, salaries, tips, etc. | `$60,000` | `$60,000` | Fed 1040 line 1z; NYS from IT-203-B Line 1p (100% NY) | `IT-203-I (2025) p. 10, Line 1` |
| **Line 17** | Total federal income | `$60,000` | `$60,000` | Sum of lines 1 through 16 | `IT-203-I (2025) p. 15, Line 17` |
| **Line 18** | Total federal adjustments | `$0` | `$0` | Line 10 from federal return | `IT-203-I (2025) p. 15, Line 18` |
| **Line 19** | Federal adjusted gross income | `$60,000` | `$60,000` | Line 17 minus Line 18 | `IT-203-I (2025) p. 15, Line 19` |
| **Line 23** | Add lines 19 through 22 | `$60,000` | `$60,000` | `$60,000 + $0` / `$60,000 + $0` (no additions on lines 20–22) | `IT-203-I (2025) p. 16, Line 23` |
| **Line 24** | Taxable state/local refunds (from line 4) | `$0` | `$0` | Line 4 amount | `IT-203-I (2025) p. 16, Line 24` |
| **Line 30** | Add lines 24 through 29 | `$0` | `$0` | No subtractions on lines 25–29 | `IT-203-I (2025) p. 19, Line 30` |
| **Line 31** | New York adjusted gross income | `$60,000` | `$60,000` | Subtract line 30 from line 23 | `IT-203-I (2025) p. 19, Line 31` |
| **Line 32** | Federal NYAGI | `$60,000` | — | Transferred from Line 31 Federal amount column | `IT-203-I (2025) p. 19, Line 32` |
| **Line 33** | Standard deduction | `$8,000` | — | Single standard deduction table | `IT-203-I (2025) p. 19, Line 33` |
| **Line 34** | Subtract line 33 from line 32 | `$52,000` | — | `$60,000 - $8,000` | `IT-203-I (2025) p. 19, Line 34` |
| **Line 35** | Dependent exemptions | `$0` | — | 0 dependents in Item I × $1,000 | `IT-203-I (2025) p. 19, Line 35` |
| **Line 36** | Subtract line 35 from line 34 | `$52,000` | — | `$52,000 - $0` | `IT-203-I (2025) p. 19, Line 36` |
| **Line 37** | New York State taxable income | `$52,000` | — | Line 36 amount | `IT-203-I (2025) p. 19, Line 37` |
| **Line 38** | NYS tax on line 37 amount | `$2,697` | — | NYS Tax Table lookup (`nys.taxtables-it201.2025`) for Single, interval `$52,000` to `$52,050` | `nys.taxtables-it201.2025`; `IT-203-I (2025) p. 20, Line 38` |
| **Line 39** | NYS household credit | `$0` | — | Household Credit Table 1: Federal NYAGI `$60,000` > `$28,000` limit | `IT-203-I (2025) p. 20, Table 1` |
| **Line 40** | Subtract line 39 from line 38 | `$2,697` | — | `$2,697 - $0` | `IT-203-I (2025) p. 21, Line 40` |
| **Line 44** | Base tax | `$2,697` | — | Line 40 amount | `IT-203-I (2025) p. 21, Line 44` |
| **Line 45** | Income percentage | `1.0000` | — | Line 31 NYS column (`$60,000`) ÷ Line 31 Federal column (`$60,000`) = `1.0000` (100.00%) | `IT-203-I (2025) p. 21, Line 45` |
| **Line 46** | Allocated New York State tax | `$2,697` | — | Line 44 × Line 45: `$2,697 × 1.0000 = $2,697.00` | `IT-203-I (2025) p. 21, Line 46` |
| **Line 47** | Form IT-203-ATT Line 8 nonrefundable credits | `$0` | — | No nonrefundable credits | `IT-203-I (2025) p. 21, Line 47` |
| **Line 48** | Subtract line 47 from line 46 | `$2,697` | — | `$2,697 - $0` | `IT-203-I (2025) p. 21, Line 48` |
| **Line 49** | Form IT-203-ATT Line 33 net other NYS taxes | `$0` | — | No other taxes | `IT-203-I (2025) p. 21, Line 49` |
| **Line 50** | Total New York State taxes | `$2,697` | — | Line 48 + Line 49 (`$2,697 + $0`) | `IT-203-I (2025) p. 21, Line 50` |
| **Line 51** | Part-year NYC resident tax | `$0` | — | Nonresident of NYC | `IT-203-I (2025) p. 21, Line 51` |
| **Line 52f**| Total MCTMT | `$0` | — | Line 52d + Line 52e ($0 + $0); no self-employment earnings | `IT-203-I (2025) p. 22, Line 52f` |
| **Line 53** | Yonkers nonresident earnings tax | `$300` | — | Transferred from Form Y-203, Line 6 | `IT-203-I (2025) p. 24, Line 53; Y-203-I p. 2` |
| **Line 54** | Part-year Yonkers resident surcharge | `$0` | — | Nonresident of Yonkers | `IT-203-I (2025) p. 24, Line 54` |
| **Line 55** | Total local taxes | `$300` | — | Sum of lines 51, 52f, 53, 54 (`$0 + $0 + $300 + $0`) | `IT-203-I (2025) p. 25, Line 55` |
| **Line 58** | Total taxes | `$2,997` | — | Line 50 + Line 55 (`$2,697 + $300`) | `IT-203-I (2025) p. 25, Line 58` |
| **Line 59** | Enter amount from line 58 | `$2,997` | — | Line 58 amount transferred to payments page | `IT-203-I (2025) p. 25, Line 59` |
| **Line 62** | New York State tax withheld | `$2,800` | — | Form W-2 Box 17 | `IT-203-I (2025) p. 26, Line 62` |
| **Line 64** | Yonkers tax withheld | `$300` | — | Form W-2 Box 19 | `IT-203-I (2025) p. 26, Line 64` |
| **Line 66** | Total payments | `$3,100` | — | Sum of lines 60 through 65 (`$2,800 + $300`) | `IT-203-I (2025) p. 27, Line 66` |
| **Line 67** | Amount overpaid | `$103` | — | Line 66 minus Line 59 (`$3,100 - $2,997`) | `IT-203-I (2025) p. 27, Line 67` |
| **Line 68** | Amount of line 67 available for refund | `$103` | — | Full overpayment available for refund | `IT-203-I (2025) p. 27, Line 68` |
| **Line 68b**| Total refund after 529 deposit | `$103` | — | Line 68 minus line 68a ($103 - $0) | `IT-203-I (2025) p. 27, Line 68b` |
| **Line 69** | Amount of line 67 applied to 2026 estimated tax | `$0` | — | $0 applied to estimated tax | `IT-203-I (2025) p. 27, Line 69` |

---

## Wave 2 Independent Verification Log (NY-6A)

- **Verifier:** Antigravity (Wave 2 Independent Second-Agent Verification)
- **Date:** 2026-11-15
- **Verification Protocol & Governance:**
  - Conducted strictly under the project's two-person rule (`docs/CONVENTIONS.md#citations`) and clean-room policy (`docs/CLEANROOM.md`).
  - All sources inspected are official primary tax materials downloaded and cached in `research/cache/`, registered in `research/sources/ny-2025.toml`.
  - Zero commercial tax software engine output, reverse engineering, or external calculation tools were used. All math re-derived from scratch.

### 1. Primary Source Form & Instructions Inspection
1. **Form IT-203 (`nys.blank.it203.2025.pdf`, `nys.it203i.2025.pdf`):**
   - Verified all 4 pages and scanlines `203001250094`, `203002250094`, `203003250094`, `203004250094`.
   - Verified all 246 AcroForm widgets via `cargo xtask pdf-fields`. Confirmed field names, widget types, text lengths, checkbox on_values (`Yes`), and coordinates.
   - Verified Item designations on Page 1: Item A (filing status 1–5), Item B (federal itemized deduction), Item C (dependent on another return), Item D1 (foreign financial accounts), Item D2 (Yonkers living quarters/work: D2(1) quarters Yes/No, D2(2) months lived, D2(3) months spouse, D2(4) worked Yes/No), Item E (NYC living quarters: E(1) Yes/No, E(2) months), Item F (special conditions), Item G (part-year residency move date and status), Item H (NYS living quarters: H(1) Yes/No, H(2) days), Item I (dependents).
   - Verified Line formulas and mappings on Pages 2–4: Lines 1–19 (Federal vs NYS amounts), Line 23 (Add lines 19 through 22), Line 24 (Taxable state/local refunds), Line 30 (Add lines 24 through 29), Line 31 (NYAGI: Line 23 minus Line 30), Line 32 (Federal NYAGI from Line 31 Federal column), Line 33 (Standard deduction table: Single $8,000, MFJ $16,050), Line 35 (Dependent exemptions: $1,000 per dependent), Line 38 (Tax table, rate schedules, or worksheets 1–16), Line 39 (Household credit tables 1–3), Line 44 (Base tax), Line 45 (Income percentage: 4 decimals, half-up rounding, zero rule, >100% rule), Line 46 (Allocated NYS tax: Line 44 × Line 45, half-up rounding), Line 52f (Total MCTMT), Line 53 (Yonkers nonresident earnings tax from Form Y-203), Line 55 (Total local taxes), Line 58 (Total taxes), Line 59 (Enter amount from line 58), Line 62 (NYS tax withheld), Line 64 (Yonkers tax withheld), Line 66 (Total payments), Line 67 (Amount overpaid), Line 68 (Amount available for refund), Line 68b (Total refund after 529 deposit), Line 69 (Applied to estimated tax).
2. **Form IT-203-B (`nys.blank.it203b.2025.pdf`, `nys.it203i.2025.pdf` pp. 33–34):**
   - Verified all 3 pages and scanlines `234001250094`, `234002250094`, `234003250094`.
   - Verified all 116 widgets via `cargo xtask pdf-fields`.
   - Verified Schedule A structure: Line 1a (total days 365), Lines 1b–1f (nonworking days), Line 1g (total nonworking days), Line 1h (days worked: 1a - 1g), Line 1i (days outside NYS), Line 1j (days at home), Line 1k (days outside NYS other than home: 1i - 1j), Line 1l (days worked in NYS: 1h - 1k), Line 1m (days from Line 1h), Line 1n (allocation ratio: Line 1l ÷ Line 1m, 4 decimals), Line 1o (total wages), Line 1p (NYS allocated wages: Line 1n × Line 1o).
   - Verified Schedule B (NYS living quarters) fields and requirements.
3. **Form IT-203-ATT (`nys.blank.it203att.2025.pdf`):**
   - Verified all 2 pages and scanlines `243001250094`, `243002250094`. Verified all 121 widgets via `cargo xtask pdf-fields`.
4. **Form Y-203 (`nys.blank.y203.2025.pdf`, `nys.y203i.2025.pdf`):**
   - Verified Form Y-203 Page 1 Items A & B, Lines 1–6, and 0.50% rate. Verified that Line 6 transfers directly to Form IT-203 Line 53.
5. **NYS Tax Tables (`nys.taxtables-it201.2025.htm`):**
   - Verified HTML tax tables `#nys` section for Single taxable income $52,000–$52,050: exactly $2,697 tax.

### 2. Discrepancies Caught and Corrections Applied
1. **Form IT-203-B Schedule A Line Shifting:**
   - In Wave 1 draft, Line 1m ("Enter number of days from line 1h above") was omitted, which shifted Line 1n (ratio) into 1m, Line 1o (wages) into 1n, and Line 1p (allocated wages) into 1o and 1p. Corrected all 3 scenarios (NY6-1, NY6-3, NY6-4) to include lines 1m, 1n, 1o, 1p matching official Form IT-203-B.
   - Updated Schedule A citations from incorrect page 43 to official `IT-203-I (2025) pp. 33–34, Schedule A`.
2. **Form IT-203 Page 1 Item Designations:**
   - Corrected item labeling across all scenarios: Item D1 (foreign accounts), Item D2 (Yonkers living quarters/work), Item E (NYC living quarters), Item F (special conditions), Item G (part-year residency move date and status), Item H (NYS living quarters), Item I (dependents).
   - In NY6-4, working in Yonkers was corrected from "Item E(3) = 12" to `Item D2(4) = Yes` (`BoxD4`).
3. **Form IT-203 Page 2 Additions/Subtractions Line Definitions:**
   - Corrected Line 23 label to "Add lines 19 through 22" (was "Total NY additions"), Line 24 to "Taxable state/local refunds (from line 4)" (was "Add lines 19 and 23"), Line 30 to "Add lines 24 through 29" (was "Total NY subtractions"), and Line 31 to "New York adjusted gross income (subtract line 30 from line 23)".
4. **Tax Computation Worksheet 7 Layout (NY6-3):**
   - Reformatted Worksheet 7 in NY6-3 from an 11-line worksheet citing IT-201-I p. 36 into the official 9-line structure defined in `IT-203-I (2025) p. 43, Tax computation worksheet 7`. Line amounts and final tax ($7,719) match 100%.
5. **MCTMT Line Designation:**
   - Corrected MCTMT total line from Line 52e (Zone 2 MCTMT) to **Line 52f** (`Line 52d + Line 52e`).
6. **Form IT-203 Page 4 Line 59:**
   - Added explicit Line 59 ("Enter amount from line 58") across all scenarios to ensure exact page 3 to page 4 transfer auditability.
7. **Refund Lines Structure:**
   - Updated refund lines to reflect Form IT-203 Page 4: Line 67 (overpayment), Line 68 (amount available for refund), Line 68b (total refund after 529 deposit), Line 69 (applied to estimated tax = $0).
8. **Instructions Page Number Alignments:**
   - Aligned all citations across all 4 scenarios to official, verified `nys.it203i.2025` page numbers (standard deduction on p. 19; household credit on p. 20; income percentage on p. 21; payments on pp. 26–27; refund on p. 27; rate schedules on p. 40; worksheets on pp. 41–46).

### 3. Mathematical Re-derivation and Verification Results
- **Scenario NY6-1 (Single, NJ commuter):**
  - Days worked: 240; NY days: 180; Ratio: 180 / 240 = 0.7500.
  - NY wages: $80,000 × 0.7500 = $60,000. Interest: $1,200 Fed, $0 NY.
  - NYAGI: $81,200 Fed, $60,000 NY. Taxable income: $81,200 - $8,000 = $73,200.
  - Schedule X tax: $600 + 5.50% × ($73,200 - $13,900) = $3,861.50 -> $3,862.
  - Income percentage: $60,000 / $81,200 = 0.738916 -> 0.7389.
  - Allocated NY tax: $3,862 × 0.7389 = $2,853.6318 -> $2,854.
  - Overpayment / Refund: $3,000 - $2,854 = **$146**. Exact match.
- **Scenario NY6-2 (MFJ, Part-year resident moved CT to NY):**
  - Income split: Jan 1–Jun 30 (CT) $50k wages, $1k int; Jul 1–Dec 31 (NY) $50k wages, $1k int.
  - NYAGI: $102,000 Fed, $51,000 NY.
  - Standard deduction: $16,050; Dependent exemption: $1,000 (1 child).
  - Taxable income: $102,000 - $16,050 - $1,000 = $84,950.
  - Schedule Y tax: $1,202 + 5.50% × ($84,950 - $27,900) = $4,339.75 -> $4,340.
  - Income percentage: $51,000 / $102,000 = 0.5000.
  - Allocated NY tax: $4,340 × 0.5000 = $2,170.
  - Overpayment / Refund: $2,400 - $2,170 = **$230**. Exact match.
- **Scenario NY6-3 (Single, High-income NJ commuter):**
  - Days worked: 230; NY days: 115; Ratio: 115 / 230 = 0.5000.
  - NY wages: $130,000 × 0.5000 = $65,000. Capital gain: $10,000 Fed, $0 NY.
  - NYAGI: $140,000 Fed, $65,000 NY. Taxable income: $140,000 - $8,000 = $132,000.
  - Worksheet 7: Line 1 $140,000, Line 2 $132,000, Line 3 $7,920.00, Line 4 $7,352.00, Line 5 $568.00, Line 6 $32,350, Line 7 0.6470, Line 8 $367.50, Line 9 $7,719.
  - Income percentage: $65,000 / $140,000 = 0.4642857 -> 0.4643.
  - Allocated NY tax: $7,719 × 0.4643 = $3,583.9317 -> $3,584.
  - Overpayment / Refund: $4,500 - $3,584 = **$916**. Exact match.
- **Scenario NY6-4 (Single, Yonkers commuter):**
  - Days worked: 235; NY days: 235; Ratio: 1.0000. NY wages: $60,000.
  - NYAGI: $60,000 Fed, $60,000 NY. Taxable income: $60,000 - $8,000 = $52,000.
  - Tax Table lookup ($52,000–$52,050 Single): $2,697.
  - Income percentage: $60,000 / $60,000 = 1.0000. Allocated NY tax: $2,697.
  - Form Y-203 Line 6: $60,000 × 0.50% = $300 transferred to Form IT-203 Line 53.
  - Total taxes: $2,697 + $300 = $2,997.
  - Payments: NY withholding $2,800 + Yonkers withholding $300 = $3,100.
  - Overpayment / Refund: $3,100 - $2,997 = **$103**. Exact match.

### 4. Conclusion & Certification
All calculations across Scenarios `NY6-1`, `NY6-2`, `NY6-3`, and `NY6-4` have been independently re-derived and verified from primary sources. With the structural and labeling updates applied above, both `research/specs/2025/ny/it203.md` and `research/NY6-IT203-SCENARIOS-2025.md` are 100% verified and fully meet all Wave 2 criteria under the two-person rule.

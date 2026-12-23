# NY7: Estimated Tax Penalty (IT-2105.9), Noncustodial Parent EIC (IT-209), and Voluntary Contributions (IT-227) Scenarios, Tax Year 2025

| | |
|---|---|
| Form Family | `it2105_9` (Form IT-2105.9), `it209` (Form IT-209), `it227` (Form IT-227) on `it201` & `it203` |
| Scenarios | `NY7-1`, `NY7-2`, `NY7-3`, `NY7-4` |
| Author | Antigravity, 2026-11-15 |
| Verifier | `t1338.6-wave2-ny7` (Antigravity, 2026-11-15; Wave 2 independent verification and line-by-line recomputation against cached primary sources in `research/cache/`) |
| Status | Verified Primary-Source Answer Keys (Wave 2 Independent Verification Complete) |

## Independence Statement

These four scenarios (`NY7-1` through `NY7-4`) are independent, hand-derived answer keys for taxpayers filing New York State returns (Form IT-201 and Form IT-203) for tax year 2025. They were derived **solely and directly** from official New York State Department of Taxation and Finance sources registered in `research/sources/ny-2025.toml`. **No tax engine output was used** in creating or verifying these scenarios.

Every amount, lookup, and formula is cited to the primary instructions (`nys.it201i.2025`, `nys.it203i.2025`, `nys.it2105-9i.2025`, `nys.it209i.2025`), official tax tables and schedules (`nys.taxtables-it201.2025`), and official blank forms (`nys.blank.it201.2025`, `nys.blank.it203.2025`, `nys.blank.it2105-9.2025`, `nys.blank.it209.2025`, `nys.blank.it227.2025`). All monetary figures follow the New York State whole-dollar rounding rule (IT-201-I p. 2, `ROUND_HALF_UP`). All taxpayer names, addresses, identification numbers, and employers are entirely synthetic.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources:
- **`nys.blank.it2105-9.2025`**: *2025 official fill-in Form IT-2105.9, Underpayment of Estimated Income Tax by Individuals and Fiduciaries* (NYS Department of Taxation and Finance, 2 pages).
- **`nys.it2105-9i.2025`**: *Instructions for Form IT-2105.9, Underpayment of Estimated Income Tax by Individuals and Fiduciaries (2025)* (NYS Department of Taxation and Finance, 8 pages).
- **`nys.blank.it209.2025`**: *2025 official fill-in Form IT-209, Claim for Noncustodial Parent New York State Earned Income Credit* (NYS Department of Taxation and Finance, 4 pages).
- **`nys.it209i.2025`**: *Instructions for Form IT-209, Claim for Noncustodial Parent New York State Earned Income Credit (2025)* (NYS Department of Taxation and Finance, 10 pages).
- **`nys.blank.it227.2025`**: *2025 official fill-in Form IT-227, New York State Voluntary Contributions* (NYS Department of Taxation and Finance, 2 pages).
- **`nys.it201i.2025`**: *Instructions for Form IT-201, Full-Year Resident Income Tax Return (2025)* (NYS Department of Taxation and Finance, 41 pages).
- **`nys.it203i.2025`**: *Instructions for Form IT-203, Nonresident and Part-Year Resident Income Tax Return (2025)* (NYS Department of Taxation and Finance, 47 pages).
- **`nys.taxtables-it201.2025`**: *2025 New York State and New York City tax tables for Form IT-201* (NYS Department of Taxation and Finance).
- **`nys.blank.it201.2025`**: *2025 official fill-in Form IT-201, Resident Income Tax Return* (NYS Department of Taxation and Finance, 4 pages).
- **`nys.blank.it203.2025`**: *2025 official fill-in Form IT-203, Nonresident and Part-Year Resident Income Tax Return* (NYS Department of Taxation and Finance, 4 pages).

---

## Scenario NY7-1: Form IT-201 Single, Full-Year Resident, Form IT-2105.9 Safe Harbor vs. Short Method Penalty

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year New York State resident living in Albany, NY (Albany County; permanent home at 124 State St, Albany, NY 12207; school district "Albany City SD", code "012", entered as synthetic user strings). Nonresident of NYC and Yonkers.
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Dependency:** Cannot be claimed as a dependent on another return (`Item C = No`).
- **Federal Itemization:** Claimed federal standard deduction; did not itemize (`Item B = No`).
- **Dependents (Item H):** 0 dependents.

#### Source Documents
1. **Form W-2 (Primary Taxpayer: Marcus Vance; Employer: Synthetic Empire Logistics LLC):**
   - Box 1 (Wages): `$90,000`
   - Box 2 (Federal withholding): `$10,500`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$90,000`
   - Box 17 (State income tax withheld): `$2,000`
2. **Form 1099-INT (Payer: Synthetic Hudson River Bank):**
   - Box 1 (Taxable interest): `$2,000`

#### Prior-Year (2024) Facts for Form IT-2105.9 Line 16
- Filer filed a New York State resident return for a full 12-month period in 2024.
- 2024 New York adjusted gross income: `$70,000` (does not exceed $150,000; qualifies for 100% prior-year safe harbor).
- 2024 Net New York State tax liability (Form IT-201 Lines 46 + 58 minus refundable credits): `$3,000`.

---

### 2. Form IT-201 Line-by-Line Table (NY7-1)

| Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single filer | `IT-201-I (2025) p. 4, Item A` |
| **Item B** | Itemized on federal return | No | Standard deduction claimed federally | `IT-201-I (2025) p. 5, Item B` |
| **Item C** | Can be claimed as dependent | No | Cannot be claimed | `IT-201-I (2025) p. 5, Item C` |
| **Item D1** | Foreign financial accounts | No | No foreign accounts | `IT-201-I (2025) p. 5, Item D1` |
| **Item H** | Dependents count | `0` | No dependents claimed | `IT-201-I (2025) p. 6, Item H` |
| **Line 1** | Wages, salaries, tips | `$90,000` | Federal Form 1040 Line 1z | `IT-201-I (2025) p. 7, Line 1` |
| **Line 2** | Taxable interest income | `$2,000` | Federal Form 1040 Line 2b | `IT-201-I (2025) p. 7, Line 2` |
| **Line 17** | Total federal income | `$92,000` | Line 1 + Line 2 (`$90,000 + $2,000`) | `IT-201-I (2025) p. 7, Line 17` |
| **Line 18** | Federal adjustments | `$0` | Line 10 from federal return | `IT-201-I (2025) p. 7, Line 18` |
| **Line 19** | Federal adjusted gross income | `$92,000` | Line 17 minus Line 18 | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY additions | `$92,000` | Line 19 + Line 23 ($0) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total NY subtractions | `$0` | No subtractions | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York adjusted gross income | `$92,000` | Line 24 minus Line 32 | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | NY standard deduction table for Single | `IT-201-I (2025) p. 11, Line 34` |
| **Line 35** | Line 33 minus line 34 | `$84,000` | `$92,000 - $8,000` | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents × $1,000 | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$84,000` | Line 35 minus Line 36 | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$84,000` | Enter Line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 | `$4,472` | NYS Rate Schedule for Single on `$84,000` (NYAGI `$92,000 <= $107,650`, TI `$84,000 >= $65,000`): `$4,271 + 6.0% * ($84,000 - $80,650) = $4,271 + $201 = $4,472` | `IT-201-I (2025) p. 33, Rate Schedule` |
| **Line 40** | NYS household credit | `$0` | Table 1 (Single): AGI `$92,000` > `$28,000` | `IT-201-I (2025) p. 12, Table 1` |
| **Line 44** | Tax after nonrefundable credits | `$4,472` | Line 39 minus Line 43 ($0) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$4,472` | Line 44 + Line 45 ($0) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC, Yonkers, MCTMT | `$0` | Nonresident of NYC/Yonkers, no MCTMT | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | User entry | `IT-201-I (2025) p. 18, Line 59` |
| **Line 60** | Voluntary contributions | `$0` | Form IT-227 not filed | `IT-201-I (2025) p. 19, Line 60` |
| **Line 61** | Total taxes and contributions | `$4,472` | Line 46 + Line 58 + Line 59 + Line 60 | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Amount from line 61 | `$4,472` | Transfer from Line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Lines 63–71** | Refundable credits | `$0` | No refundable credits claimed | `IT-201-I (2025) pp. 19–21` |
| **Line 72** | Total NY State tax withheld | `$2,000` | Form W-2 Box 17 state withholding | `IT-201-I (2025) p. 21, Line 72` |
| **Line 75** | Total estimated tax payments | `$0` | No estimated payments made | `IT-201-I (2025) p. 22, Line 75` |
| **Line 76** | Total payments | `$2,000` | Line 72 + Line 75 | `IT-201-I (2025) p. 22, Line 76` |
| **Line 81** | Estimated tax penalty | **`$63`** | From **Form IT-2105.9 Line 24** (see derivation below) | `IT-201-I (2025) p. 23, Line 81` |
| **Line 80** | Amount you owe | **`$2,535`** | Line 62 (`$4,472`) minus Line 76 (`$2,000`) = `$2,472` tax owed, plus Line 81 penalty (`$63`) | `IT-201-I (2025) p. 23, Line 80` |

---

### 3. Form IT-2105.9 Derivation (NY7-1)

#### Part 1 — Required Annual Payment
- **Line 1 (Total Tax):** `$4,472` (Line 1 Worksheet: Line 61 `$4,472` minus Line 59 `$0` minus Line 60 `$0`).
- **Lines 2–10 (Refundable Credits):** `$0`.
- **Line 11:** `$0`.
- **Line 12 (Current-Year Tax):** `$4,472 - $0 = $4,472`.
- **Line 13 (90% Current-Year Safe Harbor):**
  $$\text{Line 13} = \text{round}(\$4,472 \times 0.90) = \text{round}(\$4,024.80) = \$4,025$$
- **Line 14 (Withholding):** `$2,000` (from Form IT-201 Line 72).
- **Line 15 (Difference):**
  $$\text{Line 15} = \text{Line 12} - \text{Line 14} = \$4,472 - \$2,000 = \$2,472$$
  Since `$2,472 \ge \$300` de minimis threshold, taxpayer must continue to Line 16.
- **Line 16 (Prior-Year Safe Harbor):**
  - Prior-year (2024) net tax liability was `$3,000`.
  - Prior-year NYAGI was `$70,000 \le \$150,000`, so standard 100% safe harbor applies.
  - Taxpayer filed a full 12-month return in 2024.
  - Line 16 = `$3,000`.
  *(Note: If prior-year NYAGI had exceeded $150,000, Line 16 would be $3,000 × 110% = $3,300).*
- **Line 17 (Required Annual Payment):**
  $$\text{Line 17} = \min(\text{Line 13}, \text{Line 16}) = \min(\$4,025, \$3,000) = \$3,000$$
  Since withholding Line 14 (`$2,000`) is less than Line 17 (`$3,000`), an underpayment penalty is due.

#### Part 2 — Short Method for Computing the Penalty
- **Eligibility:** Taxpayer paid all withholding and made no estimated tax payments. Eligible for Part 2 Short Method.
- **Line 18:** Amount from Line 14 = `$2,000`.
- **Line 19:** Total estimated tax payments = `$0`.
- **Line 20:** Add Lines 18 and 19 = `$2,000`.
- **Line 21 (Total Underpayment for Year):**
  $$\text{Line 21} = \text{Line 17} - \text{Line 20} = \$3,000 - \$2,000 = \$1,000$$
- **Line 22 (Statutory Multiplier):**
  $$\text{Line 22} = \text{round}(\$1,000 \times 0.06313) = \text{round}(\$63.13) = \$63$$
- **Line 23 (Early Payment Reduction):** Paid on April 15, 2026 (0 days early) = `$0`.
- **Line 24 (Penalty):**
  $$\text{Line 24} = \text{Line 22} - \text{Line 23} = \$63 - \$0 = \$63$$
  Transfers directly to **Form IT-201 Line 81**.

---

## Scenario NY7-2: Form IT-203 Nonresident, Form IT-2105.9 Early Payment Reduction & Form IT-227 Voluntary Contributions

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year nonresident of New York State living in Jersey City, NJ (permanent home at 45 Montgomery St, Jersey City, NJ 07302). Nonresident of NYC and Yonkers.
- **Federal Form 1040:**
  - Line 1z (Wages): `$100,000` (Form W-2 Box 1)
  - Line 11 (Federal AGI): `$100,000`
  - Item B: Standard deduction claimed (did not itemize)
  - Item C: Cannot be claimed as dependent (No)
  - Item H: 0 dependents
- **Sourcing & NYS Allocation (Form IT-203-B Schedule A):**
  - Total days worked in year: 220.
  - Days worked within New York State: 110.
  - Allocation percentage: `110 / 220 = 50.00%` (`0.5000`).
  - Allocated New York State wages (Form W-2 Box 16): `$50,000`.
  - New York State withholding (Form W-2 Box 17): `$1,000`.
- **Voluntary Contributions (Form IT-227):**
  - Line 1 (Return a Gift to Wildlife): `$25`
  - Line 3 (Breast Cancer Research): `$25`
  - Total Part 2 Line 1: `$50` flowing to Form IT-203 Line 57.
  - Note: Nonresident filers are barred from contributing to Line 27 (Campaign Finance Fund).
- **Payment Date for Form IT-2105.9 Line 23:** Paid 10 days early on April 5, 2026.
- **Prior-Year (2024) Facts:** 2024 NY net tax liability = `$2,500`; 2024 NYAGI = `$55,000`. Full 12-month return filed.

---

### 2. Form IT-203 Line-by-Line Table (NY7-2)

| Line | Description | Federal Amount | NYS Amount | How Derived | Citation |
|---|---|---:|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single | Single filer | `IT-203-I (2025) p. 6, Item A` |
| **Line 1** | Wages, salaries, tips | `$100,000` | `$50,000` | 50.00% allocated NYS wages via IT-203-B | `IT-203-I (2025) p. 10, Line 1` |
| **Line 19** | Federal AGI | `$100,000` | `$50,000` | Line 17 minus Line 18 ($0) | `IT-203-I (2025) p. 15, Line 19` |
| **Line 31** | New York AGI | `$100,000` | `$50,000` | Total federal vs. NY-source income | `IT-203-I (2025) p. 19, Line 31` |
| **Line 32** | Enter line 31 amount | `$100,000` | — | Federal amount from Line 31 | `IT-203-I (2025) p. 19, Line 32` |
| **Line 33** | Standard deduction | `$8,000` | — | Standard deduction table for Single | `IT-203-I (2025) p. 19, Line 33` |
| **Line 34** | Line 32 minus line 33 | `$92,000` | — | `$100,000 - $8,000` | `IT-203-I (2025) p. 19, Line 34` |
| **Line 35** | Dependent exemptions | `$0` | — | 0 dependents | `IT-203-I (2025) p. 19, Line 35` |
| **Line 36** | Taxable income | `$92,000` | — | Line 34 minus Line 35 | `IT-203-I (2025) p. 19, Line 36` |
| **Line 37** | Taxable income | `$92,000` | — | Enter Line 36 | `IT-203-I (2025) p. 19, Line 37` |
| **Line 38** | NYS base tax on line 37 | `$4,952` | — | NYS Rate Schedule for Single on `$92,000` (NYAGI `$100,000 <= $107,650`, TI `$92,000 >= $65,000`): `$4,271 + 6.0% * ($92,000 - $80,650) = $4,271 + $681 = $4,952` | `IT-203-I (2025) p. 40, Rate Schedule` |
| **Line 39** | NYS household credit | `$0` | — | Table 1 (Single): FAGI `$100,000` > `$28,000` | `IT-203-I (2025) p. 20, Table 1` |
| **Line 44** | Base tax after credits | `$4,952` | — | Line 38 minus Line 43 ($0) | `IT-203-I (2025) p. 21, Line 44` |
| **Line 45** | Income percentage | **`0.5000`** | — | `Line 31 NYS ($50,000) / Line 31 Fed ($100,000) = 0.5000` (50.00%) | `IT-203-I (2025) p. 21, Line 45` |
| **Line 46** | Allocated NYS tax | `$2,476` | — | `round($4,952 * 0.5000) = $2,476` | `IT-203-I (2025) p. 21, Line 46` |
| **Line 50** | Total NYS tax | `$2,476` | — | Line 46 + Line 49 ($0) | `IT-203-I (2025) p. 21, Line 50` |
| **Line 55** | Other city/local taxes | `$0` | — | No NYC/Yonkers taxes or MCTMT | `IT-203-I (2025) p. 24, Line 55` |
| **Line 56** | Sales or use tax | `$0` | — | User entry | `IT-203-I (2025) p. 24, Line 56` |
| **Line 57** | Voluntary contributions | **`$50`** | — | From **Form IT-227 Part 2 Line 1** (`$25` wildlife + `$25` breast cancer) | `IT-203-I (2025) p. 25, Line 57` |
| **Line 58** | Total taxes and contributions | `$2,526` | — | Line 50 (`$2,476`) + Line 57 (`$50`) | `IT-203-I (2025) p. 25, Line 58` |
| **Line 59** | Enter amount from line 58 | `$2,526` | — | Transfer from Line 58 | `IT-203-I (2025) p. 25, Line 59` |
| **Lines 60–61** | Refundable credits | `$0` | — | No refundable credits | `IT-203-I (2025) pp. 25–26` |
| **Line 62** | NYS tax withheld | `$1,000` | — | Form W-2 Box 17 state withholding | `IT-203-I (2025) p. 26, Line 62` |
| **Line 65** | Total estimated tax payments | `$0` | — | No estimated tax payments | `IT-203-I (2025) p. 26, Line 65` |
| **Line 66** | Total payments | `$1,000` | — | Sum of Lines 60 through 65 (`$1,000`) | `IT-203-I (2025) p. 27, Line 66` |
| **Line 71** | Estimated tax penalty | **`$75`** | — | From **Form IT-2105.9 Line 24** (see derivation below) | `IT-203-I (2025) p. 28, Line 71` |
| **Line 70** | Amount you owe | **`$1,601`** | — | Line 59 (`$2,526`) minus Line 66 (`$1,000`) = `$1,526` tax/contributions owed, plus Line 71 penalty (`$75`) | `IT-203-I (2025) p. 28, Line 70` |

---

### 3. Form IT-2105.9 Derivation (NY7-2)

#### Part 1 — Required Annual Payment
- **Line 1 (Total Tax):** `$2,476` (Line 1 Worksheet: Form IT-203 Line 58 `$2,526` minus Line 56 `$0` minus Line 57 `$50`, which equals `Line 50 + Line 55`).
- **Lines 2–10 (Refundable Credits):** `$0`.
- **Line 11:** `$0`.
- **Line 12 (Current-Year Tax):** `$2,476 - $0 = $2,476`.
- **Line 13 (90% Current-Year Safe Harbor):**
  $$\text{Line 13} = \text{round}(\$2,476 \times 0.90) = \text{round}(\$2,228.40) = \$2,228$$
- **Line 14 (Withholding):** `$1,000` (Form IT-203 Line 62).
- **Line 15 (Difference):**
  $$\text{Line 15} = \text{Line 12} - \text{Line 14} = \$2,476 - \$1,000 = \$1,476$$
  Since `$1,476 \ge \$300`, taxpayer must continue to Line 16.
- **Line 16 (Prior-Year Safe Harbor):**
  - Prior-year (2024) net tax liability was `$2,500`.
  - Prior-year NYAGI was `$55,000 \le \$150,000` (100% safe harbor).
  - Full 12-month return filed in 2024.
  - Line 16 = `$2,500`.
- **Line 17 (Required Annual Payment):**
  $$\text{Line 17} = \min(\text{Line 13}, \text{Line 16}) = \min(\$2,228, \$2,500) = \$2,228$$
  Since withholding Line 14 (`$1,000`) < Line 17 (`$2,228`), an underpayment penalty is owed.

#### Part 2 — Short Method for Computing the Penalty
- **Line 18:** Amount from Line 14 = `$1,000`.
- **Line 19:** Total estimated payments = `$0`.
- **Line 20:** Add Lines 18 and 19 = `$1,000`.
- **Line 21 (Total Underpayment for Year):**
  $$\text{Line 21} = \text{Line 17} - \text{Line 20} = \$2,228 - \$1,000 = \$1,228$$
- **Line 22 (Statutory Multiplier):**
  $$\text{Line 22} = \text{round}(\$1,228 \times 0.06313) = \text{round}(\$77.52364) = \$78$$
- **Line 23 (Early Payment Reduction):**
  - Payment of underpayment made on April 5, 2026 (10 days before April 15, 2026).
  $$\text{Line 23} = \text{round}(\$1,228 \times 10 \times 0.00026) = \text{round}(\$3.1928) = \$3$$
- **Line 24 (Penalty):**
  $$\text{Line 24} = \text{Line 22} - \text{Line 23} = \$78 - \$3 = \$75$$
  Transfers directly to **Form IT-203 Line 71**.

---

## Scenario NY7-3: Form IT-201 Single, Form IT-209 Noncustodial Parent EIC vs. Regular NYS EIC Comparison

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Single (`Item A = 1`).
- **Residency:** Full-year New York State resident living in Syracuse, NY (Onondaga County; permanent home at 200 Salina St, Syracuse, NY 13202; school district "Syracuse City SD", code "608"). Nonresident of NYC and Yonkers.
- **Taxpayer Age:** 32 on December 31, 2025 (DOB: 1993-05-10).
- **Noncustodial Child Eligibility (Form IT-209 Part 1):**
  - Noncustodial minor child: Lucas Miller, DOB: 2019-08-14 (age 6 on 12/31/2025; SSN valid for employment). Child did not reside with taxpayer during 2025.
  - Court child support order in effect through Onondaga County Support Collection Unit (NYS SCU) for all 12 months of 2025 (>= 6 months).
  - Taxpayer paid all required court-ordered child support payments on time ($6,000 total paid in 2025).
  - Taxpayer has a valid SSN for employment.
  - Investment income: `$0` ($\le \$11,950$).
  - Did not file federal Form 2555.
- **Federal Form 1040 Inputs:**
  - Form W-2 Box 1 (Wages): `$18,000`
  - Form W-2 Box 2 (Federal withholding): `$500`
  - Form W-2 Box 15: `NY`, Box 16: `$18,000`, Box 17 (NYS withholding): `$200`
  - Federal AGI (Line 11): `$18,000` (< $50,434 limit).
  - Federal EIC claimed on Form 1040 Line 27a: `$83` (childless EIC table lookup for Single earner on $18,000 earned income).

---

### 2. Form IT-209 Derivation (NY7-3)

#### Part 1 — Eligibility Criteria (Lines 1–10)
- Line 1 (Full-year NYS resident): **Yes**
- Line 2 (Age 18 or older): **Yes** (age 32)
- Line 3 (Minor child not residing with taxpayer): **Yes** (Lucas Miller, age 6)
- Line 4 (NYS SCU support order in effect >= 6 months): **Yes** (12 months)
- Line 5 (Paid required child support): **Yes**
- Line 6 (Federal AGI < $50,434): **Yes** ($18,000 < $50,434)
- Line 7 (Valid SSN for employment): **Yes**
- Line 8 (MFS unmarried rule): N/A (Single filer)
- Line 9 (Form 2555 filed): **No**
- Line 10 (Investment income > $11,950): **No** ($0)

#### Part 3 — Earned Income (Lines 13–17)
- Line 13 (Wages from Worksheet A): `$18,000`.
- Line 14 (Medicaid waiver exclusions): `$0`.
- Line 15 (Business income from Worksheet B): `$0`.
- Line 16 (Total Earned Income): `$18,000`.
- Line 17 (Federal AGI): `$18,000`.

#### Part 4 — Credit Calculation (Lines 18–32)
- **Branch 1: 20% of Federal 1-Child EIC (Lines 18–24):**
  - Line 18: Look up `$18,000` in 2025 EIC Table Column a (1 child, no joint phaseout):
    - Table interval `$18,000` to `$18,050`, Column a amount = **`$4,328`** (`nys.it209i.2025 p. 5`).
  - Line 19: Are Lines 16 and 17 the same? **Yes** ($18,000 == $18,000). Skip lines 20 and 21.
  - Line 22: Enter Line 18 amount = `$4,328`.
  - Line 23: Statutory rate = `20%` (`0.20`).
  - Line 24: Branch 1 Noncustodial EIC:
    $$\text{Line 24} = \text{round}(\$4,328 \times 0.20) = \text{round}(\$865.60) = \$866$$
- **Branch 2: 2.5 Times Federal Childless EIC (Lines 25–31):**
  - Line 25: Look up `$18,000` in 2025 EIC Table Column b (0 children, Single):
    - Table interval `$18,000` to `$18,050`, Column b amount = **`$83`** (`nys.it209i.2025 p. 5`).
  - Line 26: Are Lines 16 and 17 the same? **Yes**. Skip lines 27 and 28.
  - Line 29: Enter Line 25 amount = `$83`.
  - Line 30: Statutory factor = `2.50`.
  - Line 31: Branch 2 Noncustodial EIC:
    $$\text{Line 31} = \text{round}(\$83 \times 2.50) = \text{round}(\$207.50) = \$208$$
- **Line 32 Noncustodial EIC:**
  $$\text{Line 32} = \max(\text{Line 24}, \text{Line 31}) = \max(\$866, \$208) = \$866$$

#### Schedule B — Regular NYS EIC Comparison (Lines 33–43)
- Line 33: Did you claim federal EIC? **Yes** ($83).
- Line 34: Claimed qualifying children on federal Schedule EIC? **No**.
- Line 35: Federal EIC claimed (`us.f1040.l27a`) = `$83`.
- Line 36: NYS EIC statutory rate = `30%` (`0.30`).
- Line 37: Tentative regular NYS EIC = `round($83 * 0.30) = $24.90` -> `$25`.
- Net NYS Tax Base on Form IT-201:
  - Form IT-201 Line 33 (NYAGI): `$18,000`.
  - Line 34 (Standard deduction, Single): `$8,000`.
  - Line 37/38 (Taxable income): `$10,000`.
  - Line 39 (NYS Tax): Tax Table (`nys.taxtables-it201.2025`) for Single on `$10,000` (interval `$10,000` to `$10,050`, midpoint `$10,025`) is **`$409`**.
  - Line 40 (Household credit): Table 1 (`IT-201-I p. 12`), Single, FAGI over `$7,000` but not over `$20,000` (`$18,000`) yields **`$45`**.
  - Line 44: `$409 - $45 = $364`.
- Line 38: Line 38e net tax (`Line 38a $409 - Line 38d $0`) = `$409`.
- Line 39: `$409`.
- Line 40: Household credit = `$45`.
- Line 41: `min(Line 39, Line 40) = min($409, $45) = $45`.
- Line 42 (Allowable regular NYS EIC):
  $$\text{Line 42} = \max(0, \text{Line 37} - \text{Line 41}) = \max(0, \$25 - \$45) = \$0$$
- Line 43 (Noncustodial EIC from Line 32): `$866`.
- **Credit Selection on Page 4:**
  $$\text{Line 43 } (\$866) > \text{Line 42 } (\$0)$$
  The noncustodial EIC is substantially more beneficial than the regular NYS EIC.
  Enter **`$866`** on **Form IT-201 Line 66**.
  Enter **`$0`** on **Form IT-201 Line 65**.
  Form IT-215 is **not** filed (mutual exclusion).

---

### 3. Form IT-201 Line-by-Line Table (NY7-3)

| Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Single (box 1) | Single filer | `IT-201-I (2025) p. 4, Item A` |
| **Line 1** | Wages, salaries, tips | `$18,000` | Federal Form 1040 Line 1z | `IT-201-I (2025) p. 7, Line 1` |
| **Line 19** | Federal AGI | `$18,000` | Line 17 minus Line 18 ($0) | `IT-201-I (2025) p. 7, Line 19` |
| **Line 33** | New York AGI | `$18,000` | Line 24 ($18,000) minus Line 32 ($0) | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$8,000` | Standard deduction table for Single | `IT-201-I (2025) p. 11, Line 34` |
| **Line 35** | Line 33 minus line 34 | `$10,000` | `$18,000 - $8,000` | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$10,000` | Line 35 minus Line 36 | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$10,000` | Enter Line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 | `$409` | NYS Tax Table for Single on taxable income `$10,000` (`[10,000, 10,050)`) | `nys.taxtables-it201.2025` |
| **Line 40** | NYS household credit | `$45` | Table 1 (Single): FAGI `$18,000` (over `$7,000` but not over `$20,000`) | `IT-201-I (2025) p. 12, Table 1` |
| **Line 44** | Tax after household credit | `$364` | Line 39 (`$409`) minus Line 40 (`$45`) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total NYS tax | `$364` | Line 44 + Line 45 ($0) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC, Yonkers, MCTMT | `$0` | Nonresident of NYC/Yonkers | `IT-201-I (2025) p. 18, Line 58` |
| **Line 61** | Total taxes | `$364` | Line 46 + Line 58 + Line 59 ($0) + Line 60 ($0) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Amount from line 61 | `$364` | Enter Line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Line 65** | NY State earned income credit | `$0` | Replaced by noncustodial EIC | `IT-201-I (2025) p. 19, Line 65` |
| **Line 66** | NY State noncustodial parent EIC | **`$866`** | From **Form IT-209 Line 43** | `IT-201-I (2025) p. 19, Line 66` |
| **Line 72** | NY State tax withheld | `$200` | Form W-2 Box 17 state withholding | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments | **`$1,066`** | Line 66 (`$866`) + Line 72 (`$200`) | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | **`$702`** | Line 76 (`$1,066`) minus Line 62 (`$364`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | **`$702`** | Line 77 minus Line 79 ($0) | `IT-201-I (2025) p. 23, Line 78` |
| **Line 78b** | Total refund | **`$702`** | Full refund to taxpayer | `IT-201-I (2025) p. 23, Line 78b` |

---

## Scenario NY7-4: Form IT-201 MFJ, Multi-Fund Voluntary Contributions on Form IT-227

### 1. Scenario Summary and Synthetic Inputs
- **Filing Status:** Married Filing Jointly (`Item A = 2`).
- **Residency:** Full-year New York State residents living in Rochester, NY (Monroe County; permanent home at 500 East Ave, Rochester, NY 14607; school district "Rochester City SD", code "557"). Nonresident of NYC and Yonkers.
- **Foreign Accounts:** No (`Item D1 = No`).
- **Federal Dependency:** Cannot be claimed as dependents on another return (`Item C = No`).
- **Federal Itemization:** Claimed federal standard deduction; did not itemize (`Item B = No`).
- **Dependents (Item H):** 0 dependents.

#### Source Documents
1. **Form W-2 (Primary Taxpayer: Robert Chen; Employer: Synthetic Rochester Imaging Inc):**
   - Box 1 (Wages): `$70,000`
   - Box 2 (Federal withholding): `$6,800`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$70,000`
   - Box 17 (State income tax withheld): `$3,800`
2. **Form W-2 (Spouse: Grace Chen; Employer: Synthetic Genesee Software LLC):**
   - Box 1 (Wages): `$50,000`
   - Box 2 (Federal withholding): `$4,200`
   - Box 15 (State): `NY`
   - Box 16 (State wages): `$50,000`
   - Box 17 (State income tax withheld): `$2,700`

#### Voluntary Contributions (Form IT-227 Part 1)
Both spouses elect to make voluntary contributions across 13 authorized charitable funds:
- Line 1 (Return a Gift to Wildlife): `$100`
- Line 2 (Missing and Exploited Children): `$50`
- Line 3 (Breast Cancer Research): `$75`
- Line 4 (Alzheimer’s Fund): `$50`
- Line 5 (Olympic Fund): Robert contributes $2, Grace contributes $2 -> **`$4`** (statutory limit for MFJ).
- Line 7 (9/11 Memorial): `$100`
- Line 8 (Volunteer Firefighting): `$50`
- Line 11 (Homeless Veterans): `$100`
- Line 16 (Love Your Library Fund): `$25`
- Line 23 (Gifts to Food Banks): `$150`
- Line 25 (Gift to The Arts): `$50`
- Line 27 (NYS Campaign Finance Fund): Robert contributes $40, Grace contributes $40 -> **`$80`** (statutory limit for MFJ). Both spouses are full-year NYS residents.
- Line 36 (Childhood Cancer Research): `$100`

---

### 2. Form IT-227 Derivation (NY7-4)

$$\begin{aligned}
\text{Part 2 Line 1 Total} &= \$100 + \$50 + \$75 + \$50 + \$4 + \$100 + \$50 + \$100 + \$25 + \$150 + \$50 + \$80 + \$100 \\
&= \$934
\end{aligned}$$

The entire `$934` transfers directly to **Form IT-201 Line 60**.

---

### 3. Form IT-201 Line-by-Line Table (NY7-4)

| Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Item A** | Filing status | Married filing jointly (box 2) | Joint return | `IT-201-I (2025) p. 4, Item A` |
| **Line 1** | Wages, salaries, tips | `$120,000` | Sum of W-2 Box 1 (`$70,000 + $50,000`) | `IT-201-I (2025) p. 7, Line 1` |
| **Line 17** | Total federal income | `$120,000` | Line 1 amount | `IT-201-I (2025) p. 7, Line 17` |
| **Line 18** | Federal adjustments | `$0` | Line 10 from federal return | `IT-201-I (2025) p. 7, Line 18` |
| **Line 19** | Federal AGI | `$120,000` | Line 17 minus Line 18 | `IT-201-I (2025) p. 7, Line 19` |
| **Line 24** | NY additions | `$120,000` | Line 19 + Line 23 ($0) | `IT-201-I (2025) p. 8, Line 24` |
| **Line 32** | Total NY subtractions | `$0` | No subtractions | `IT-201-I (2025) p. 10, Line 32` |
| **Line 33** | New York AGI | `$120,000` | Line 24 minus Line 32 | `IT-201-I (2025) p. 10, Line 33` |
| **Line 34** | Standard deduction | `$16,050` | NY standard deduction table for MFJ | `IT-201-I (2025) p. 11, Line 34` |
| **Line 35** | Line 33 minus line 34 | `$103,950` | `$120,000 - $16,050` | `IT-201-I (2025) p. 11, Line 35` |
| **Line 36** | Dependent exemptions | `$0` | 0 dependents | `IT-201-I (2025) p. 11, Line 36` |
| **Line 37** | Taxable income | `$103,950` | Line 35 minus Line 36 | `IT-201-I (2025) p. 11, Line 37` |
| **Line 38** | Taxable income | `$103,950` | Enter Line 37 | `IT-201-I (2025) p. 11, Line 38` |
| **Line 39** | NYS tax on line 38 | `$5,467` | **Tax Computation Worksheet 1** (`IT-201-I p. 34`, required since NYAGI `$120,000 > $107,650` and TI `$103,950 <= $161,550`): L1=`$120,000`, L2=`$103,950`, L3=`$103,950 * 5.5% = $5,717.25`, L4 (MFJ Rate Schedule on `$103,950`: `$1,202 + 5.5% * ($103,950 - $27,900)`) = `$5,384.75`, L5=`$332.50`, L6=`$12,350`, L7=`12,350 / 50,000 = 0.2470`, L8=`$332.50 * 0.2470 = $82.1275`, L9=`round($5,384.75 + $82.1275) = $5,467` | `IT-201-I (2025) pp. 33–34, Rate Schedule & Worksheet 1` |
| **Line 40** | NYS household credit | `$0` | Table 2 (MFJ): AGI `$120,000` > `$32,000` | `IT-201-I (2025) p. 12, Table 2` |
| **Line 44** | Tax after nonrefundable credits | `$5,467` | Line 39 minus Line 43 ($0) | `IT-201-I (2025) p. 13, Line 44` |
| **Line 46** | Total New York State taxes | `$5,467` | Line 44 + Line 45 ($0) | `IT-201-I (2025) p. 13, Line 46` |
| **Line 58** | Total NYC, Yonkers, MCTMT | `$0` | Nonresident of NYC/Yonkers | `IT-201-I (2025) p. 18, Line 58` |
| **Line 59** | Sales or use tax | `$0` | User entry | `IT-201-I (2025) p. 18, Line 59` |
| **Line 60** | Voluntary contributions | **`$934`** | From **Form IT-227 Part 2 Line 1** | `IT-201-I (2025) p. 19, Line 60` |
| **Line 61** | Total taxes and contributions | **`$6,401`** | Line 46 (`$5,467`) + Line 60 (`$934`) | `IT-201-I (2025) p. 19, Line 61` |
| **Line 62** | Amount from line 61 | `$6,401` | Enter Line 61 | `IT-201-I (2025) p. 19, Line 62` |
| **Lines 63–71** | Refundable credits | `$0` | No refundable credits | `IT-201-I (2025) pp. 19–21` |
| **Line 72** | NY State tax withheld | `$6,500` | Robert (`$3,800`) + Grace (`$2,700`) from W-2 Box 17 | `IT-201-I (2025) p. 21, Line 72` |
| **Line 76** | Total payments | `$6,500` | Line 72 amount | `IT-201-I (2025) p. 22, Line 76` |
| **Line 77** | Amount overpaid | **`$99`** | Line 76 (`$6,500`) minus Line 62 (`$6,401`) | `IT-201-I (2025) p. 22, Line 77` |
| **Line 78** | Amount available for refund | **`$99`** | Line 77 minus Line 79 ($0) | `IT-201-I (2025) p. 23, Line 78` |
| **Line 78b** | Total refund | **`$99`** | Refund sent to taxpayers | `IT-201-I (2025) p. 23, Line 78b` |

*(Note: Without voluntary contributions, the taxpayers' refund would have been `$6,500 - $5,467 = $1,033`. The voluntary contributions of `$934` reduce the refund dollar-for-dollar to `$99`).*

---

## Wave 2 Independent Verification Log (`t1338.6-wave2-ny7`, 2026-11-15)

- **Verifier:** `t1338.6-wave2-ny7` (Antigravity, independent second-agent verification per `docs/PLAN.md §4.3`).
- **Primary Sources Audited:**
  - `research/cache/nys.blank.it2105-9.2025.pdf` (2 pages) & `research/cache/nys.it2105-9i.2025.pdf` (8 pages)
  - `research/cache/nys.blank.it209.2025.pdf` (4 pages) & `research/cache/nys.it209i.2025.pdf` (10 pages)
  - `research/cache/nys.blank.it227.2025.pdf` (2 pages)
  - `research/cache/nys.blank.it201.2025.pdf` (4 pages) & `research/cache/nys.it201i.2025.pdf` (41 pages)
  - `research/cache/nys.blank.it203.2025.pdf` (4 pages) & `research/cache/nys.it203i.2025.pdf` (47 pages)
  - `research/cache/nys.taxtables-it201.2025.htm`
- **Independent Recomputation Findings & Discrepancies Fixed:**
  1. **Scenario `NY7-1` — Corrected 2025 NYS Rate Schedule Bracket for Single on `$84,000` (`IT-201-I p. 33`):**
     - The original scenario used a non-existent bracket (`$4,098 + 5.5% * ($84,000 - $80,650) = $4,282`). Under `IT-201-I (2025) p. 33`, the 2025 Single bracket for taxable income over `$80,650` up to `$215,400` is **`$4,271` plus `6.0%` of the excess over `$80,650`**.
     - Corrected Form IT-201 Line 39 (and Lines 44, 46, 61, 62) from `$4,282` to **`$4,472`** (`$4,271 + 0.06 * ($84,000 - $80,650) = $4,271 + $201 = $4,472`).
     - Recomputed Form IT-2105.9: Line 1 = **`$4,472`**, Line 12 = **`$4,472`**, Line 13 (90%) = **`$4,025`** (`round($4,472 * 0.90)`), Line 15 = **`$2,472`**. Because the 100% prior-year safe harbor on Line 16 (`$3,000`) is still smaller than Line 13 (`$4,025`), Line 17 remains `$3,000`, Line 21 underpayment remains `$1,000`, and Line 24 / Form IT-201 Line 81 penalty remains **`$63`**.
     - Corrected Form IT-201 Line 80 (Amount you owe) from `$2,345` to **`$2,535`** (`($4,472 - $2,000) + $63`).
  2. **Scenario `NY7-2` — Corrected 2025 NYS Rate Schedule Bracket for Single on `$92,000` (`IT-203-I p. 40`), Form IT-203 Line Numbers (`Lines 59, 66`), and `IT-203-I` Page Citations:**
     - The original scenario used `$4,098 + 5.5% * ($92,000 - $80,650) = $4,722`. Under `IT-203-I (2025) p. 40`, for Single on `$92,000` (`$80,650` to `$215,400` bracket), base tax on Line 38 (and Line 44) is **`$4,952`** (`$4,271 + 0.06 * ($92,000 - $80,650) = $4,271 + $681 = $4,952`).
     - With 50.00% (`0.5000`) income percentage on Line 45, allocated NYS tax on Line 46 / Line 50 is **`$2,476`** (`round($4,952 * 0.5000)`), and Line 58 / Line 59 (including `$50` from Form IT-227 Part 2 Line 1 on Line 57) is **`$2,526`**.
     - Corrected Form IT-203 line labels to match `nys.blank.it203.2025.pdf` Page 4: **Line 59** is `Enter amount from line 58` (`$2,526`), **Lines 60–61** are refundable credits (`$0`), and **Line 66** is `Total payments` (`$1,000`, previously mislabeled as Line 69 with a `2035` year typo). Also updated all `IT-203-I (2025)` page citations and the source header page count (`47 pages`).
     - Recomputed Form IT-2105.9: Line 1 = **`$2,476`**, Line 12 = **`$2,476`**, Line 13 (90%) = **`$2,228`** (`round($2,476 * 0.90)`), Line 15 = **`$1,476`**, Line 17 (`min($2,228, $2,500)`) = **`$2,228`**, Line 21 underpayment = **`$1,228`** (`$2,228 - $1,000`), Line 22 = **`$78`** (`round($1,228 * 0.06313) = round($77.52364)`), Line 23 (10 days early) = **`$3`** (`round($1,228 * 10 * 0.00026) = round($3.1928)`), and Line 24 / Form IT-203 Line 71 penalty = **`$75`** (`$78 - $3`).
     - Corrected Form IT-203 Line 70 (Amount you owe) from `$1,479` to **`$1,601`** (`$2,526 - $1,000 + $75`).
  3. **Scenario `NY7-3` — Corrected 2025 NYS Tax Table Lookup on `$10,000` (`nys.taxtables-it201.2025.htm`) and Household Credit Table 1 Lookup on `$18,000` (`IT-201-I p. 12`):**
     - For Single with NYAGI `$18,000 <= $107,650` and taxable income `$10,000 < $65,000`, the 2025 NYS Tax Table (`nys.taxtables-it201.2025.htm`) applies: for interval `[10,000, 10,050)` (midpoint `$10,025`), Single tax on Form IT-201 Line 39 is **`$409`** (not `$408`).
     - Under `IT-201-I (2025) p. 12` Household Credit Table 1 (Single), for FAGI over `$7,000` but not over `$20,000` (`$18,000`), the credit on Form IT-201 Line 40 is **`$45`** (not `$65`).
     - Corrected Form IT-201 Lines 44, 46, 61, 62 from `$343` to **`$364`** (`$409 - $45`), updated Form IT-209 Schedule B Lines 38–41 (`Line 38/39 = $409`, `Line 40/41 = $45`, `Line 42 = max(0, $25 - $45) = $0`, `Line 43 = $866` -> Form IT-201 Line 66 = **`$866`**), and corrected Form IT-201 Lines 77, 78, 78b (Overpayment & Refund) from `$723` to **`$702`** (`$1,066 - $364`).
  4. **Scenario `NY7-4` — Applied Mandatory Tax Computation Worksheet 1 (`IT-201-I p. 34`) for NYAGI `$120,000 > $107,650` and Corrected MFJ Rate Schedule Bracket:**
     - Because NYAGI on Form IT-201 Line 33 is `$120,000 > $107,650` and MFJ taxable income on Line 38 is `$103,950 <= $161,550`, `IT-201-I (2025) p. 12 & p. 34` requires **Tax Computation Worksheet 1** (and the MFJ rate schedule bracket on `$27,900` to `$161,550` is `$1,202 + 5.5%` over `$27,900`, not `$1,780 + 5.5%` over `$43,000`).
     - Recomputed Tax Computation Worksheet 1: Line 3 (`$103,950 * 5.5%`) = `$5,717.25`; Line 4 (`$1,202 + 0.055 * ($103,950 - $27,900)`) = `$5,384.75`; Line 5 = `$332.50`; Line 6 (`$120,000 - $107,650`) = `$12,350`; Line 7 (`12,350 / 50,000`) = `0.2470`; Line 8 (`$332.50 * 0.2470`) = `$82.1275`; Line 9 (`round($5,384.75 + $82.1275)`) = **`$5,467`**.
     - Corrected Form IT-201 Line 39 / 44 / 46 to **`$5,467`**, Line 61 / 62 (with `$934` from Form IT-227 Part 2 Line 1 on Line 60) to **`$6,401`**, and Lines 77, 78, 78b (Overpayment & Refund) from `$434` to **`$99`** (`$6,500 - $6,401`).

# CA-540NR Scenarios: California Nonresident and Part-Year Resident Returns (Form 540NR, Schedule CA 540NR), Tax Year 2025

| | |
|---|---|
| Form | `f540nr`, `schcanr` |
| Scenarios | `CA-NR1`, `CA-NR2`, `CA-NR3`, `CA-NR4` |
| Sources | `ftb.f540nr.2025`, `ftb.b540nr.2025`, `ftb.schcanr.2025`, `ftb.ischcanr.2025` |
| Author | Antigravity, 2026-11-15 |
| Verifier | `t1338.6-wave2-ca540nr` (2026-11-15) |

## Independence Statement

These four scenarios (`CA-NR1` through `CA-NR4`) are independent, hand-derived answer keys for California nonresident and part-year resident taxpayers filing Form 540NR (California Nonresident or Part-Year Resident Income Tax Return) and Schedule CA (540NR) (California Adjustments — Nonresidents or Part-Year Residents) for tax year 2025. They were derived **solely and directly** from official State of California Franchise Tax Board primary sources registered in `research/sources/ca-2025.toml`. **No commercial tax engine output was used** in creating or verifying these scenarios.

Every amount, allocation ratio, and line formula is cited to official FTB primary instructions (`ftb.b540nr.2025`, `ftb.ischcanr.2025`), official tax tables and rate schedules (`ftb.b540nr.2025 pp.70–75`), and blank form layouts (`ftb.f540nr.2025`, `ftb.schcanr.2025`). All monetary figures follow the California whole-dollar rounding rule (`ROUND_HALF_UP`, Booklet p. 11). Proration percentages, tax rates, and allocation ratios are carried to 4 decimal places with standard half-up rounding (`ROUND_HALF_UP`, Booklet p. 14, p. 38; Schedule CA Instructions Part IV Line 3). All taxpayer names, addresses, identification numbers, and employers are entirely synthetic test fixtures.

---

## Registered Primary Sources

The derivations in this document rely exclusively on the following cached, verified sources:
- **`ftb.f540nr.2025`**: *2025 California Nonresident or Part-Year Resident Income Tax Return (Form 540NR)* (Franchise Tax Board, 6 sides).
- **`ftb.b540nr.2025`**: *2025 Nonresident or Part-Year Resident Booklet (California Form 540NR and Instructions)* (Franchise Tax Board, 80 pages).
- **`ftb.schcanr.2025`**: *2025 Schedule CA (540NR), California Adjustments — Nonresidents or Part-Year Residents* (Franchise Tax Board, 5 sides).
- **`ftb.ischcanr.2025`**: *2025 Instructions for Schedule CA (540NR), California Adjustments — Nonresidents or Part-Year Residents* (Franchise Tax Board, HTML edition).

---

## Scenario Summary Matrix

| Scenario | Filing Status | Residency Status | Federal AGI | CA AGI (Sch CA IV L1) | CA Taxable Income (L35) | Total Taxable Income (L19) | Base Tax (L31) | CA Tax Rate (L36) | CA Tax Pre-Credits (L37) | Exemption Ratio (L38) | Prorated Exemption (L39) | Behavioral Health Tax (L72) | Total CA Tax (L74) | Total Payments | Final Result |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **CA-NR1** | Single | Full-year Nonresident (NV resident, CA commuter) | $94,000 | $60,000 | $56,358 | $88,294 | $4,651 | 0.0527 | $2,970 | 0.6383 | $98 | $0 | $2,872 | $3,000 | Refund $128 |
| **CA-NR2** | MFJ | Part-year Resident (Moved CA $\rightarrow$ TX July 1, 2025) | $202,000 | $101,000 | $95,294 | $190,588 | $10,602 | 0.0556 | $5,298 | 0.5000 | $153 | $0 | $5,145 | $5,800 | Refund $655 |
| **CA-NR3** | Single | Full-year Nonresident (WA resident, CA rental + itemized) | $155,000 | $12,000 | $10,065 | $130,000 | $8,529 | 0.0656 | $660 | 0.0774 | $12 | $0 | $648 | $800 | Refund $152 |
| **CA-NR4** | Single | Part-year Resident (Moved NY $\rightarrow$ CA April 1, 2025; high earner) | $2,020,000 | $1,815,000 | $1,809,873 | $2,014,294 | $228,595 | 0.1135 | $205,421 | 0.8985 | $0 | $8,099 | $213,520 | $225,000 | Refund $11,480 |

---

## Scenario CA-NR1: Nonresident Single (Nevada Resident, California Commuter Wages, Out-of-State Investments, Standard Deduction)

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer:** Jordan Taylor (SSN: 000-00-5401, DOB: 1990-06-15) <!-- pii-ok: synthetic test fixture -->
- **Filing Status:** Single (`Form 540NR Line 1`).
- **Residency:** Full-year nonresident of California; full-year resident of Nevada (Address: 1200 S Virginia St, Reno, NV 89502).
- **California Work:** Commuted / worked in California 120 days during 2025 for a California employer.
- **Federal Itemization:** Claimed federal standard deduction ($15,750); did not itemize deductions.
- **Dependents:** 0 dependents claimed; cannot be claimed as a dependent on another taxpayer's return.
- **Health Coverage:** Full-year qualifying health care coverage maintained for all of 2025.

#### Source Documents
1. **Form W-2 (Employer: Synthetic Tahoe Tech Inc., EIN: 00-1105401, 100 California St, San Francisco, CA 94111):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Wages, tips, other compensation): `$90,000`
   - Box 2 (Federal income tax withheld): `$10,500`
   - Box 15 (State): `CA`
   - Box 16 (State wages): `$60,000` (wages for services physically performed in California)
   - Box 17 (State income tax withheld): `$3,000`
2. **Form 1099-INT (Synthetic Nevada First Bank, EIN: 00-2205401):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Interest income): `$2,500` (intangible income of nonresident, non-CA source under R&TC § 17952)
3. **Form 1099-DIV (Synthetic Vanguard Brokerage, EIN: 00-3305401):** <!-- pii-ok: synthetic test fixture -->
   - Box 1a (Total ordinary dividends): `$1,500` (intangible income of nonresident, non-CA source under R&TC § 17952)

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$90,000`
- Federal Form 1040 Line 2b (Taxable interest): `$2,500`
- Federal Form 1040 Line 3b (Ordinary dividends): `$1,500`
- Federal Form 1040 Line 9 (Total income): `$94,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$94,000`

---

### 2. Schedule CA (540NR) Part I: Residency Information (CA-NR1)

| Line | Field Description | Value | How Derived | Citation |
|---|---|---|---|---|
| **1a** | Taxpayer residency status | `Nonresident` | Nonresident of California for all of 2025 | `ftb.ischcanr.2025 Part I Line 1` |
| **2a** | State of domicile | `NV` | Permanent home and domicile in Nevada | `ftb.ischcanr.2025 Part I Line 2` |
| **2b** | Military stationed state | *(blank)* | Not in active military service | `ftb.ischcanr.2025 Part I Line 2` |
| **3** | Became CA resident | *(blank)* | Did not become a California resident in 2025 | `ftb.ischcanr.2025 Part I Line 3` |
| **4** | Became CA nonresident | *(blank)* | Did not move out of California in 2025 | `ftb.ischcanr.2025 Part I Line 4` |
| **5** | Nonresident entire year | `NV` | Resided in Nevada for the entire taxable year | `ftb.ischcanr.2025 Part I Line 5` |
| **6** | Days spent in California | `120` | 120 working/business days physically in California | `ftb.ischcanr.2025 Part I Line 6` |
| **7** | Owned home/property in CA | `N` | Did not own real property in California | `ftb.ischcanr.2025 Part I Line 7` |
| **8** | Prior CA residency period | *(blank)* | Never a California resident prior to 2025 | `ftb.ischcanr.2025 Part I Line 8` |

---

### 3. Schedule CA (540NR) Part II: Income Adjustment Schedule (CA-NR1)

| Line | Description | Col A (Federal) | Col B (Subtractions) | Col C (Additions) | Col D (Total CA Law) | Col E (CA Amounts) | How Derived & Source Citation |
|---|---|---:|---:|---:|---:|---:|---|
| **1z** | Total wages | `$90,000` | `$0` | `$0` | `$90,000` | `$60,000` | Col A: Form 1040 L1z. Col D: Col A. Col E: W-2 Box 16 CA wages physically worked in CA. `ftb.ischcanr.2025 Part II Line 1z` |
| **2b** | Taxable interest | `$2,500` | `$0` | `$0` | `$2,500` | `$0` | Col A: Form 1040 L2b. Col D: Col A. Col E: Nonresident intangible interest has non-CA situs under R&TC § 17952. `ftb.ischcanr.2025 Line 2` |
| **3b** | Ordinary dividends | `$1,500` | `$0` | `$0` | `$1,500` | `$0` | Col A: Form 1040 L3b. Col D: Col A. Col E: Nonresident stock dividends have non-CA situs under R&TC § 17952. `ftb.ischcanr.2025 Line 3` |
| **10** | Total income | `$94,000` | `$0` | `$0` | `$94,000` | `$60,000` | Sum of Lines 1z, 2b, 3b in each column. `ftb.ischcanr.2025 Part II Line 10` |
| **26** | Total adjustments | `$0` | `$0` | `$0` | `$0` | `$0` | No above-the-line adjustments claimed. `ftb.ischcanr.2025 Part II Line 26` |
| **27** | Total AGI | `$94,000` | `$0` | `$0` | `$94,000` | `$60,000` | Line 10 minus Line 26 in each column. Col B $\rightarrow$ 540NR L14; Col C $\rightarrow$ 540NR L16; Col D $\rightarrow$ 540NR L17; Col E $\rightarrow$ Part IV L1. `ftb.ischcanr.2025 Line 27` |

---

### 4. Schedule CA (540NR) Parts III and IV (CA-NR1)

#### Part III: Deductions
- **Line 30 (Allowable Deduction):** Taxpayer claimed the standard deduction. For Single filing status, California standard deduction is **`$5,706`** (`ftb.b540nr.2025 p.13`). Transferred to Form 540NR Line 18 and Part IV Line 2.

#### Part IV: California Taxable Income
- **Line 1 (California AGI):** `$60,000` (transferred from Part II Line 27 Column E).
- **Line 2 (Deductions):** `$5,706` (from Line 30).
- **Line 3 (Deduction Percentage):** $\text{Part II Line 27 Col E} / \text{Part II Line 27 Col D} = \$60,000 / \$94,000 = 0.638297... \rightarrow \mathbf{0.6383}$ (4 decimal places per `ftb.ischcanr.2025 Part IV Line 3`).
- **Line 4 (California Itemized/Standard Deduction):** $\text{Line 2} \times \text{Line 3} = \$5,706 \times 0.6383 = \$3,642.1398 \rightarrow \mathbf{\$3,642}$ (`ftb.ischcanr.2025 Part IV Line 4`).
- **Line 5 (California Taxable Income):** $\max(0, \text{Line 1} - \text{Line 4}) = \$60,000 - \$3,642 = \mathbf{\$56,358}$. Transferred to Form 540NR Line 35 (`ftb.ischcanr.2025 Part IV Line 5`).

---

### 5. Form 540NR Line-by-Line Table (CA-NR1)

| Form 540NR Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Line 1** | Filing status: Single | `Checked` | Taxpayer is unmarried with no dependents | `ftb.b540nr.2025 p.11 Line 1` |
| **Line 6** | Dependent of another | `Unchecked` | Cannot be claimed as a dependent | `ftb.b540nr.2025 p.12 Line 6` |
| **Line 7** | Personal exemption | `$153` | 1 personal exemption $\times \$153$ | `ftb.b540nr.2025 p.12 Line 7` |
| **Line 11** | Total exemption amount | `$153` | Sum of Lines 7 through 10 | `ftb.b540nr.2025 p.12 Line 11` |
| **Line 12** | Total California wages | `$60,000` | W-2 Box 16 California state wages | `ftb.b540nr.2025 p.12 Line 12` |
| **Line 13** | Federal adjusted gross income | `$94,000` | Federal Form 1040 Line 11b | `ftb.b540nr.2025 p.12 Line 13` |
| **Line 14** | California adjustments – subtractions | `$0` | Schedule CA (540NR) Part II Line 27 Column B | `ftb.b540nr.2025 p.13 Line 14` |
| **Line 15** | Subtotal | `$94,000` | Line 13 minus Line 14 (`$94,000 - $0`) | `ftb.b540nr.2025 p.13 Line 15` |
| **Line 16** | California adjustments – additions | `$0` | Schedule CA (540NR) Part II Line 27 Column C | `ftb.b540nr.2025 p.13 Line 16` |
| **Line 17** | Adjusted gross income from all sources | `$94,000` | Combine Line 15 and Line 16 (`$94,000 + $0`) | `ftb.b540nr.2025 p.13 Line 17` |
| **Line 18** | California standard deduction | `$5,706` | California standard deduction for Single | `ftb.b540nr.2025 p.13 Line 18` |
| **Line 19** | **Total taxable income** | **`$88,294`** | Line 17 minus Line 18 (`$94,000 - $5,706`) | `ftb.b540nr.2025 p.13 Line 19` |
| **Line 31** | **Tax on Total Taxable Income** | **`$4,651`** | Tax Table lookup on Line 19 ($88,294) for Single (range $88,251 to $88,350) | `ftb.b540nr.2025 p.14 Line 31, p.75` |
| **Line 32** | CA adjusted gross income | `$60,000` | Schedule CA (540NR) Part IV Line 1 | `ftb.b540nr.2025 p.14 Line 32` |
| **Line 35** | **CA Taxable Income** | **`$56,358`** | Schedule CA (540NR) Part IV Line 5 | `ftb.b540nr.2025 p.14 Line 35` |
| **Line 36** | **CA Tax Rate** | **`0.0527`** | Line 31 / Line 19 (`$4,651 / $88,294 = 0.052676... \rightarrow 0.0527`, 4 decimals) | `ftb.b540nr.2025 p.14 Line 36` |
| **Line 37** | **CA Tax Before Exemption Credits** | **`$2,970`** | Line 35 $\times$ Line 36 (`$56,358 \times 0.0527 = $2,970.0666 \rightarrow $2,970`) | `ftb.b540nr.2025 p.14 Line 37` |
| **Line 38** | **CA Exemption Credit Percentage** | **`0.6383`** | Line 35 / Line 19 (`$56,358 / $88,294 = 0.638299... \rightarrow 0.6383`, 4 decimals, $\le 1.0000$) | `ftb.b540nr.2025 p.14 Line 38` |
| **Line 39** | **CA Prorated Exemption Credits** | **`$98`** | Line 11 $\times$ Line 38 (`$153 \times 0.6383 = $97.6599 \rightarrow $98`). Fed AGI $\le \$252,203$ | `ftb.b540nr.2025 p.14 Line 39` |
| **Line 40** | **CA Regular Tax Before Credits** | **`$2,872`** | Line 37 minus Line 39 (`$2,970 - $98 = $2,872`) | `ftb.b540nr.2025 p.14 Line 40` |
| **Line 42** | Add line 40 and line 41 | `$2,872` | Line 40 + Line 41 (`$2,872 + $0`) | `ftb.b540nr.2025 p.14 Line 42` |
| **Line 62** | Total credits | `$0` | No nonrefundable special credits claimed | `ftb.b540nr.2025 p.16 Line 62` |
| **Line 63** | Subtract line 62 from line 42 | `$2,872` | $\max(0, \$2,872 - \$0)$ | `ftb.b540nr.2025 p.16 Line 63` |
| **Line 71** | Alternative Minimum Tax | `$0` | No AMT preference items | `ftb.b540nr.2025 p.16 Line 71` |
| **Line 72** | Behavioral Health Services Tax | `$0` | Line 35 CA taxable income ($56,358) does not exceed $1,000,000 threshold | `ftb.b540nr.2025 p.16 Line 72` |
| **Line 74** | **Total tax** | **`$2,872`** | Line 63 + Line 71 + Line 72 + Line 73 (`$2,872 + $0 + $0 + $0`) | `ftb.b540nr.2025 p.17 Line 74` |
| **Line 81** | California income tax withheld | `$3,000` | W-2 Box 17 state income tax withheld | `ftb.b540nr.2025 p.17 Line 81` |
| **Line 88** | Total payments | `$3,000` | Sum of Lines 81 through 87 | `ftb.b540nr.2025 p.18 Line 88` |
| **Line 91** | Full-year health coverage | `Checked / $0` | Full-year minimum essential health coverage confirmed | `ftb.b540nr.2025 p.18 Line 91` |
| **Line 92** | Payments after ISR penalty | `$3,000` | Line 88 minus Line 91 (`$3,000 - $0`) | `ftb.b540nr.2025 p.18 Line 92` |
| **Line 101** | Overpaid tax | `$128` | Line 92 minus Line 74 (`$3,000 - $2,872 = $128`) | `ftb.b540nr.2025 p.18 Line 101` |
| **Line 102** | Applied to 2026 estimated tax | `$0` | No amount elected to be applied to 2026 | `ftb.b540nr.2025 p.18 Line 102` |
| **Line 103** | Overpaid tax available this year | `$128` | Line 101 minus Line 102 (`$128 - $0`) | `ftb.b540nr.2025 p.18 Line 103` |
| **Line 120** | Total voluntary contributions | `$0` | No voluntary contributions elected | `ftb.b540nr.2025 p.19 Line 120` |
| **Line 125** | **REFUND OR NO AMOUNT DUE** | **`$128`** | Line 103 minus Line 120 (`$128 - $0 = $128`) | `ftb.b540nr.2025 p.20 Line 125` |

---

## Scenario CA-NR2: Part-Year Resident MFJ (Mid-Year Move California to Texas, 50% Income Split, Schedule Y Tax Rate Schedule)

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayers:** Alex Bailey (Primary, SSN: 000-00-5402, DOB: 1985-04-12) and Morgan Bailey (Spouse, SSN: 000-00-5403, DOB: 1987-09-20) <!-- pii-ok: synthetic test fixture -->
- **Filing Status:** Married/RDP filing jointly (`Form 540NR Line 2`).
- **Residency:** Part-year California residents. Moved from San Jose, California to Austin, Texas on July 1, 2025.
  - California residents: January 1, 2025 – June 30, 2025 (181 days).
  - Texas residents: July 1, 2025 – December 31, 2025 (184 days).
  - Domicile at year-end: Texas (`TX`).
  - Home in California: Owned primary residence in California during residency period.
- **Federal Itemization:** Claimed federal standard deduction ($31,500); did not itemize.
- **Dependents:** 0 dependents claimed; neither spouse can be claimed as a dependent on another return.
- **Health Coverage:** Full-year qualifying health care coverage maintained for both spouses for all of 2025.

#### Source Documents
1. **Form W-2 (Primary: Alex Bailey; Employer: Synthetic Silicon Valley Software LLC, EIN: 00-1105402):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Total wages): `$120,000` ($60,000 earned while CA resident; $60,000 earned while TX resident)
   - Box 2 (Federal withholding): `$14,000`
   - Box 15 (State): `CA`
   - Box 16 (State wages): `$60,000`
   - Box 17 (CA state tax withheld): `$3,600`
2. **Form W-2 (Spouse: Morgan Bailey; Employer: Synthetic Austin Biotech Corp, EIN: 00-2205402):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Total wages): `$80,000` ($40,000 earned while CA resident; $40,000 earned while TX resident)
   - Box 2 (Federal withholding): `$8,000`
   - Box 15 (State): `CA`
   - Box 16 (State wages): `$40,000`
   - Box 17 (CA state tax withheld): `$2,200`
3. **Form 1099-INT (Synthetic Joint Chase Account, EIN: 00-3305402):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Taxable interest): `$2,000` ($1,000 received Jan–Jun while CA resident; $1,000 received Jul–Dec while TX resident)

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$200,000` (`$120,000 + $80,000`)
- Federal Form 1040 Line 2b (Taxable interest): `$2,000`
- Federal Form 1040 Line 9 (Total income): `$202,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$202,000`

---

### 2. Schedule CA (540NR) Part I: Residency Information (CA-NR2)

| Line | Description | Yourself (Alex) | Spouse (Morgan) | How Derived & Citation |
|---|---|---|---|---|
| **1a/b** | CA Residency | `Part-Year Resident` | `Part-Year Resident` | Moved from CA to TX on 07/01/2025. `ftb.ischcanr.2025 Part I Line 1` |
| **2a** | Domicile state | `TX` | `TX` | Domiciled in Texas at close of taxable year. `ftb.ischcanr.2025 Line 2` |
| **2b** | Military stationed state | *(blank)* | *(blank)* | Not active military. `ftb.ischcanr.2025 Line 2` |
| **3** | Became CA resident | *(blank)* | *(blank)* | Resident prior to 2025; did not move to CA in 2025. `ftb.ischcanr.2025 Line 3` |
| **4** | Became CA nonresident | `TX` / `07/01/2025` | `TX` / `07/01/2025` | Moved to Texas on July 1, 2025. `ftb.ischcanr.2025 Line 4` |
| **5** | Nonresident entire year | *(blank)* | *(blank)* | Part-year resident (lived in CA for 181 days). `ftb.ischcanr.2025 Line 5` |
| **6** | Days spent in CA | `181` | `181` | 181 days resident in California before departure. `ftb.ischcanr.2025 Line 6` |
| **7** | Owned property in CA | `Y` | `Y` | Owned residential home in California. `ftb.ischcanr.2025 Line 7` |
| **8** | Prior CA residency period | `01/01/2015 – 12/31/2024` | `01/01/2015 – 12/31/2024` | Continuous CA residents before 2025. `ftb.ischcanr.2025 Line 8` |

---

### 3. Schedule CA (540NR) Part II: Income Adjustment Schedule (CA-NR2)

| Line | Description | Col A (Federal) | Col B (Subtractions) | Col C (Additions) | Col D (Total CA Law) | Col E (CA Amounts) | How Derived & Source Citation |
|---|---|---:|---:|---:|---:|---:|---|
| **1z** | Total wages | `$200,000` | `$0` | `$0` | `$200,000` | `$100,000` | Col A: Form 1040 L1z. Col D: Col A. Col E: Alex resident wages ($60,000) + Morgan resident wages ($40,000) earned Jan–Jun. `ftb.ischcanr.2025 Line 1z` |
| **2b** | Taxable interest | `$2,000` | `$0` | `$0` | `$2,000` | `$1,000` | Col A: Form 1040 L2b. Col D: Col A. Col E: Interest received Jan–Jun while CA resident ($1,000). Post-move interest ($1,000) non-CA source. `ftb.ischcanr.2025 Line 2` |
| **10** | Total income | `$202,000` | `$0` | `$0` | `$202,000` | `$101,000` | Sum of Lines 1z and 2b in each column. `ftb.ischcanr.2025 Line 10` |
| **26** | Total adjustments | `$0` | `$0` | `$0` | `$0` | `$0` | No above-the-line adjustments. `ftb.ischcanr.2025 Line 26` |
| **27** | Total AGI | `$202,000` | `$0` | `$0` | `$202,000` | `$101,000` | Line 10 minus Line 26. Col B $\rightarrow$ 540NR L14; Col C $\rightarrow$ 540NR L16; Col D $\rightarrow$ 540NR L17; Col E $\rightarrow$ Part IV L1. `ftb.ischcanr.2025 Line 27` |

---

### 4. Schedule CA (540NR) Parts III and IV (CA-NR2)

#### Part III: Deductions
- **Line 30 (Allowable Deduction):** Taxpayers claimed the standard deduction. For Married Filing Jointly, California standard deduction is **`$11,412`** (`ftb.b540nr.2025 p.13`). Transferred to Form 540NR Line 18 and Part IV Line 2.

#### Part IV: California Taxable Income
- **Line 1 (California AGI):** `$101,000` (transferred from Part II Line 27 Column E).
- **Line 2 (Deductions):** `$11,412` (from Line 30).
- **Line 3 (Deduction Percentage):** $\text{Part II Line 27 Col E} / \text{Part II Line 27 Col D} = \$101,000 / \$202,000 = \mathbf{0.5000}$ (exactly 50.00% per `ftb.ischcanr.2025 Part IV Line 3`).
- **Line 4 (California Standard Deduction):** $\text{Line 2} \times \text{Line 3} = \$11,412 \times 0.5000 = \mathbf{\$5,706}$ (`ftb.ischcanr.2025 Part IV Line 4`).
- **Line 5 (California Taxable Income):** $\max(0, \text{Line 1} - \text{Line 4}) = \$101,000 - \$5,706 = \mathbf{\$95,294}$. Transferred to Form 540NR Line 35 (`ftb.ischcanr.2025 Part IV Line 5`).

---

### 5. Form 540NR Line-by-Line Table (CA-NR2)

| Form 540NR Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Line 2** | Filing status: MFJ | `Checked` | Married filing jointly status | `ftb.b540nr.2025 p.11 Line 2` |
| **Line 6** | Dependent of another | `Unchecked` | Neither spouse can be claimed as a dependent | `ftb.b540nr.2025 p.12 Line 6` |
| **Line 7** | Personal exemption | `$306` | 2 personal exemptions (MFJ) $\times \$153 = \$306$ | `ftb.b540nr.2025 p.12 Line 7` |
| **Line 11** | Total exemption amount | `$306` | Sum of Lines 7 through 10 | `ftb.b540nr.2025 p.12 Line 11` |
| **Line 12** | Total California wages | `$100,000` | Sum of W-2 Box 16 CA wages (`$60,000 + $40,000`) | `ftb.b540nr.2025 p.12 Line 12` |
| **Line 13** | Federal adjusted gross income | `$202,000` | Federal Form 1040 Line 11b | `ftb.b540nr.2025 p.12 Line 13` |
| **Line 14** | California adjustments – subtractions | `$0` | Schedule CA (540NR) Part II Line 27 Column B | `ftb.b540nr.2025 p.13 Line 14` |
| **Line 15** | Subtotal | `$202,000` | Line 13 minus Line 14 (`$202,000 - $0`) | `ftb.b540nr.2025 p.13 Line 15` |
| **Line 16** | California adjustments – additions | `$0` | Schedule CA (540NR) Part II Line 27 Column C | `ftb.b540nr.2025 p.13 Line 16` |
| **Line 17** | Adjusted gross income from all sources | `$202,000` | Combine Line 15 and Line 16 (`$202,000 + $0`) | `ftb.b540nr.2025 p.13 Line 17` |
| **Line 18** | California standard deduction | `$11,412` | California standard deduction for MFJ | `ftb.b540nr.2025 p.13 Line 18` |
| **Line 19** | **Total taxable income** | **`$190,588`** | Line 17 minus Line 18 (`$202,000 - $11,412`) | `ftb.b540nr.2025 p.13 Line 19` |
| **Line 31** | **Tax on Total Taxable Income** | **`$10,602`** | Schedule Y (MFJ, over $100,000): bracket $145,448 to $742,958: base tax $6,403.94 + 9.3% of ($190,588 - $145,448 = $45,140) = $6,403.94 + $4,198.02 = $10,601.96 $\rightarrow$ $10,602 | `ftb.b540nr.2025 p.14 Line 31, p.70` |
| **Line 32** | CA adjusted gross income | `$101,000` | Schedule CA (540NR) Part IV Line 1 | `ftb.b540nr.2025 p.14 Line 32` |
| **Line 35** | **CA Taxable Income** | **`$95,294`** | Schedule CA (540NR) Part IV Line 5 | `ftb.b540nr.2025 p.14 Line 35` |
| **Line 36** | **CA Tax Rate** | **`0.0556`** | Line 31 / Line 19 (`$10,602 / $190,588 = 0.055627... \rightarrow 0.0556`, 4 decimals) | `ftb.b540nr.2025 p.14 Line 36` |
| **Line 37** | **CA Tax Before Exemption Credits** | **`$5,298`** | Line 35 $\times$ Line 36 (`$95,294 \times 0.0556 = $5,298.3464 \rightarrow $5,298`) | `ftb.b540nr.2025 p.14 Line 37` |
| **Line 38** | **CA Exemption Credit Percentage** | **`0.5000`** | Line 35 / Line 19 (`$95,294 / $190,588 = 0.500000... \rightarrow 0.5000`, 4 decimals, $\le 1.0000$) | `ftb.b540nr.2025 p.14 Line 38` |
| **Line 39** | **CA Prorated Exemption Credits** | **`$153`** | Line 11 $\times$ Line 38 (`$306 \times 0.5000 = $153.00 \rightarrow $153`). Fed AGI $\le \$504,411$ | `ftb.b540nr.2025 p.14 Line 39` |
| **Line 40** | **CA Regular Tax Before Credits** | **`$5,145`** | Line 37 minus Line 39 (`$5,298 - $153 = $5,145`) | `ftb.b540nr.2025 p.14 Line 40` |
| **Line 42** | Add line 40 and line 41 | `$5,145` | Line 40 + Line 41 (`$5,145 + $0`) | `ftb.b540nr.2025 p.14 Line 42` |
| **Line 62** | Total credits | `$0` | No nonrefundable special credits | `ftb.b540nr.2025 p.16 Line 62` |
| **Line 63** | Subtract line 62 from line 42 | `$5,145` | $\max(0, \$5,145 - \$0)$ | `ftb.b540nr.2025 p.16 Line 63` |
| **Line 71** | Alternative Minimum Tax | `$0` | No AMT | `ftb.b540nr.2025 p.16 Line 71` |
| **Line 72** | Behavioral Health Services Tax | `$0` | Line 35 ($95,294) does not exceed $1,000,000 threshold | `ftb.b540nr.2025 p.16 Line 72` |
| **Line 74** | **Total tax** | **`$5,145`** | Line 63 + Line 71 + Line 72 + Line 73 | `ftb.b540nr.2025 p.17 Line 74` |
| **Line 81** | California income tax withheld | `$5,800` | Sum of W-2 Box 17 withholding (`$3,600 + $2,200`) | `ftb.b540nr.2025 p.17 Line 81` |
| **Line 88** | Total payments | `$5,800` | Sum of Lines 81 through 87 | `ftb.b540nr.2025 p.18 Line 88` |
| **Line 91** | Full-year health coverage | `Checked / $0` | Full-year minimum essential health coverage confirmed | `ftb.b540nr.2025 p.18 Line 91` |
| **Line 92** | Payments after ISR penalty | `$5,800` | Line 88 minus Line 91 (`$5,800 - $0`) | `ftb.b540nr.2025 p.18 Line 92` |
| **Line 101** | Overpaid tax | `$655` | Line 92 minus Line 74 (`$5,800 - $5,145 = $655`) | `ftb.b540nr.2025 p.18 Line 101` |
| **Line 103** | Overpaid tax available this year | `$655` | Line 101 minus Line 102 (`$655 - $0`) | `ftb.b540nr.2025 p.18 Line 103` |
| **Line 125** | **REFUND OR NO AMOUNT DUE** | **`$655`** | Line 103 minus Line 120 (`$655 - $0 = $655`) | `ftb.b540nr.2025 p.20 Line 125` |

---

## Scenario CA-NR3: Nonresident Single (Washington Resident, California Schedule E Rental Real Estate, Itemized Deductions, Schedule X Rate Schedule)

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer:** Casey Morgan (SSN: 000-00-5404, DOB: 1982-11-04) <!-- pii-ok: synthetic test fixture -->
- **Filing Status:** Single (`Form 540NR Line 1`).
- **Residency:** Full-year nonresident of California; full-year resident of Washington state (Address: 400 Pine St, Seattle, WA 98101).
- **California Rental Property:** Owns residential rental real estate in Los Angeles, California (3400 Sunset Blvd, Los Angeles, CA 90026).
- **Federal Itemization:** Itemized deductions on federal Schedule A ($27,000 total). Itemizes for California on Schedule CA Part III ($25,000 allowable after disallowing $2,000 state sales tax).
- **Health Coverage:** Full-year qualifying health care coverage maintained for all of 2025.

#### Source Documents
1. **Form W-2 (Employer: Synthetic Puget Sound Aerospace Inc., Seattle, WA; EIN: 00-1105404):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Wages): `$140,000` (earned in Washington, non-CA source)
   - Box 2 (Federal withholding): `$18,000`
   - Box 15–17 (State): None (`$0` CA wages, `$0` CA withholding)
2. **Federal Schedule E (Rental Real Estate, Los Angeles residential rental):**
   - Line 3 (Gross rents): `$36,000`
   - Lines 5–20 (Rental expenses):
     - Cleaning & maintenance: `$2,000`
     - Insurance: `$2,500`
     - Property management fees: `$3,000`
     - Mortgage interest: `$6,500`
     - Repairs: `$1,500`
     - Local real property taxes: `$3,500`
     - MACRS 27.5-year straight-line depreciation: `$5,000`
     - Total rental expenses: `$24,000`
   - Line 21 / Line 26 (Net rental income): `$36,000 - $24,000 = $12,000` (California-source under R&TC § 17951)
3. **Form 1099-INT (Synthetic Seattle Credit Union, EIN: 00-2205404):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Taxable interest): `$3,000` (Washington bank, non-CA source under R&TC § 17952)
4. **Estimated Tax Payments (Form 540-ES):**
   - California quarterly estimated tax payments paid in 2025: `$800`

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$140,000`
- Federal Form 1040 Line 2b (Taxable interest): `$3,000`
- Federal Schedule 1 Line 5 (Net rental real estate): `$12,000`
- Federal Form 1040 Line 9 (Total income): `$155,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$155,000`

---

### 2. Schedule CA (540NR) Part I: Residency Information (CA-NR3)

| Line | Field Description | Value | How Derived | Citation |
|---|---|---|---|---|
| **1a** | Taxpayer residency status | `Nonresident` | Nonresident of California for all of 2025 | `ftb.ischcanr.2025 Part I Line 1` |
| **2a** | State of domicile | `WA` | Domiciled in Washington state | `ftb.ischcanr.2025 Part I Line 2` |
| **5** | Nonresident entire year | `WA` | Resided in Washington state the entire year | `ftb.ischcanr.2025 Part I Line 5` |
| **6** | Days spent in California | `14` | 14 days spent in CA inspecting property and vacation | `ftb.ischcanr.2025 Part I Line 6` |
| **7** | Owned home/property in CA | `Y` | Owns residential rental real property in Los Angeles | `ftb.ischcanr.2025 Part I Line 7` |
| **8** | Prior CA residency period | *(blank)* | Never a California resident prior to 2025 | `ftb.ischcanr.2025 Part I Line 8` |

---

### 3. Schedule CA (540NR) Part II: Income Adjustment Schedule (CA-NR3)

| Line | Description | Col A (Federal) | Col B (Subtractions) | Col C (Additions) | Col D (Total CA Law) | Col E (CA Amounts) | How Derived & Source Citation |
|---|---|---:|---:|---:|---:|---:|---|
| **1z** | Total wages | `$140,000` | `$0` | `$0` | `$140,000` | `$0` | Col A: Form 1040 L1z. Col D: Col A. Col E: Washington wages have non-CA source. `ftb.ischcanr.2025 Line 1z` |
| **2b** | Taxable interest | `$3,000` | `$0` | `$0` | `$3,000` | `$0` | Col A: Form 1040 L2b. Col D: Col A. Col E: Nonresident intangible income non-CA source. `ftb.ischcanr.2025 Line 2` |
| **Sec B L5** | Rental real estate | `$12,000` | `$0` | `$0` | `$12,000` | `$12,000` | Col A: Schedule 1 L5. Col D: Col A (CA conforms to 27.5-yr GDS depreciation). Col E: Rental income from real property located in California. `ftb.ischcanr.2025 Line 5` |
| **10** | Total income | `$155,000` | `$0` | `$0` | `$155,000` | `$12,000` | Sum of Lines 1z, 2b, and Sec B Line 5 in each column. `ftb.ischcanr.2025 Line 10` |
| **26** | Total adjustments | `$0` | `$0` | `$0` | `$0` | `$0` | No above-the-line adjustments. `ftb.ischcanr.2025 Line 26` |
| **27** | Total AGI | `$155,000` | `$0` | `$0` | `$155,000` | `$12,000` | Line 10 minus Line 26. Col B $\rightarrow$ 540NR L14; Col C $\rightarrow$ 540NR L16; Col D $\rightarrow$ 540NR L17; Col E $\rightarrow$ Part IV L1. `ftb.ischcanr.2025 Line 27` |

---

### 4. Schedule CA (540NR) Parts III and IV (CA-NR3)

#### Part III: Adjustments to Federal Itemized Deductions
- **Line 5a (State and local general sales tax paid in WA):** Col A = `$2,000`. Col B = **`$2,000`** (disallowed under R&TC § 17220).
- **Line 5b (Real estate taxes on WA personal residence):** Col A = `$6,000`.
- **Line 5e (Taxes paid):** Col A = `$8,000`, Col B = `$2,000`, Col C = `$0`. Line 7 = `$6,000`.
- **Line 8e / 10 (Home mortgage interest on WA home):** Col A = `$14,000`. Line 10 = `$14,000`.
- **Line 14 (Gifts to charity):** Col A = `$5,000`. Line 14 = `$5,000`.
- **Line 17 (Total adjustments):** Col A = `$27,000`, Col B = `$2,000`, Col C = `$0`.
- **Line 18 (Adjustments balance):** $\text{Col A} - \text{Col B} + \text{Col C} = \$27,000 - \$2,000 + \$0 = \mathbf{\$25,000}$.
- **Line 26 / 28 (Total itemized deductions):** `$25,000`.
- **Line 29 (AGI Limitation):** Federal AGI ($155,000) $\le \$252,203$ Single threshold $\rightarrow$ **`$25,000`**.
- **Line 30 (Allowable Deduction):** Larger of Line 29 ($25,000) or Single standard deduction ($5,706) = **`$25,000`**. Transferred to Form 540NR Line 18 and Part IV Line 2.

#### Part IV: California Taxable Income
- **Line 1 (California AGI):** `$12,000` (from Part II Line 27 Column E).
- **Line 2 (Deductions):** `$25,000` (from Line 30).
- **Line 3 (Deduction Percentage):** $\text{Part II Line 27 Col E} / \text{Part II Line 27 Col D} = \$12,000 / \$155,000 = 0.077419... \rightarrow \mathbf{0.0774}$ (4 decimal places per `ftb.ischcanr.2025 Part IV Line 3`).
- **Line 4 (California Itemized Deductions):** $\text{Line 2} \times \text{Line 3} = \$25,000 \times 0.0774 = \mathbf{\$1,935}$ (`ftb.ischcanr.2025 Part IV Line 4`).
- **Line 5 (California Taxable Income):** $\max(0, \text{Line 1} - \text{Line 4}) = \$12,000 - \$1,935 = \mathbf{\$10,065}$. Transferred to Form 540NR Line 35 (`ftb.ischcanr.2025 Part IV Line 5`).

---

### 5. Form 540NR Line-by-Line Table (CA-NR3)

| Form 540NR Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Line 1** | Filing status: Single | `Checked` | Single filing status | `ftb.b540nr.2025 p.11 Line 1` |
| **Line 6** | Dependent of another | `Unchecked` | Cannot be claimed as a dependent | `ftb.b540nr.2025 p.12 Line 6` |
| **Line 7** | Personal exemption | `$153` | 1 personal exemption $\times \$153$ | `ftb.b540nr.2025 p.12 Line 7` |
| **Line 11** | Total exemption amount | `$153` | Sum of Lines 7 through 10 | `ftb.b540nr.2025 p.12 Line 11` |
| **Line 12** | Total California wages | `$0` | No California W-2 wages | `ftb.b540nr.2025 p.12 Line 12` |
| **Line 13** | Federal adjusted gross income | `$155,000` | Federal Form 1040 Line 11b | `ftb.b540nr.2025 p.12 Line 13` |
| **Line 14** | California adjustments – subtractions | `$0` | Schedule CA (540NR) Part II Line 27 Column B | `ftb.b540nr.2025 p.13 Line 14` |
| **Line 15** | Subtotal | `$155,000` | Line 13 minus Line 14 (`$155,000 - $0`) | `ftb.b540nr.2025 p.13 Line 15` |
| **Line 16** | California adjustments – additions | `$0` | Schedule CA (540NR) Part II Line 27 Column C | `ftb.b540nr.2025 p.13 Line 16` |
| **Line 17** | Adjusted gross income from all sources | `$155,000` | Combine Line 15 and Line 16 (`$155,000 + $0`) | `ftb.b540nr.2025 p.13 Line 17` |
| **Line 18** | California itemized deductions | `$25,000` | Schedule CA (540NR) Part III Line 30 | `ftb.b540nr.2025 p.13 Line 18` |
| **Line 19** | **Total taxable income** | **`$130,000`** | Line 17 minus Line 18 (`$155,000 - $25,000`) | `ftb.b540nr.2025 p.13 Line 19` |
| **Line 31** | **Tax on Total Taxable Income** | **`$8,529`** | Schedule X (Single, over $100,000): bracket $72,724 to $371,479: base tax $3,201.97 + 9.3% of ($130,000 - $72,724 = $57,276) = $3,201.97 + $5,326.668 = $8,528.638 $\rightarrow$ $8,529 | `ftb.b540nr.2025 p.14 Line 31, p.70` |
| **Line 32** | CA adjusted gross income | `$12,000` | Schedule CA (540NR) Part IV Line 1 | `ftb.b540nr.2025 p.14 Line 32` |
| **Line 35** | **CA Taxable Income** | **`$10,065`** | Schedule CA (540NR) Part IV Line 5 | `ftb.b540nr.2025 p.14 Line 35` |
| **Line 36** | **CA Tax Rate** | **`0.0656`** | Line 31 / Line 19 (`$8,529 / $130,000 = 0.065607... \rightarrow 0.0656`, 4 decimals) | `ftb.b540nr.2025 p.14 Line 36` |
| **Line 37** | **CA Tax Before Exemption Credits** | **`$660`** | Line 35 $\times$ Line 36 (`$10,065 \times 0.0656 = $660.264 \rightarrow $660`) | `ftb.b540nr.2025 p.14 Line 37` |
| **Line 38** | **CA Exemption Credit Percentage** | **`0.0774`** | Line 35 / Line 19 (`$10,065 / $130,000 = 0.077423... \rightarrow 0.0774`, 4 decimals, $\le 1.0000$) | `ftb.b540nr.2025 p.14 Line 38` |
| **Line 39** | **CA Prorated Exemption Credits** | **`$12`** | Line 11 $\times$ Line 38 (`$153 \times 0.0774 = $11.8422 \rightarrow $12`). Fed AGI $\le \$252,203$ | `ftb.b540nr.2025 p.14 Line 39` |
| **Line 40** | **CA Regular Tax Before Credits** | **`$648`** | Line 37 minus Line 39 (`$660 - $12 = $648`) | `ftb.b540nr.2025 p.14 Line 40` |
| **Line 42** | Add line 40 and line 41 | `$648` | Line 40 + Line 41 (`$648 + $0`) | `ftb.b540nr.2025 p.14 Line 42` |
| **Line 62** | Total credits | `$0` | No nonrefundable special credits | `ftb.b540nr.2025 p.16 Line 62` |
| **Line 63** | Subtract line 62 from line 42 | `$648` | $\max(0, \$648 - \$0)$ | `ftb.b540nr.2025 p.16 Line 63` |
| **Line 71** | Alternative Minimum Tax | `$0` | No AMT | `ftb.b540nr.2025 p.16 Line 71` |
| **Line 72** | Behavioral Health Services Tax | `$0` | Line 35 ($10,065) does not exceed $1,000,000 threshold | `ftb.b540nr.2025 p.16 Line 72` |
| **Line 74** | **Total tax** | **`$648`** | Line 63 + Line 71 + Line 72 + Line 73 | `ftb.b540nr.2025 p.17 Line 74` |
| **Line 82** | 2025 CA estimated tax payments | `$800` | Total 2025 Form 540-ES payments made | `ftb.b540nr.2025 p.17 Line 82` |
| **Line 88** | Total payments | `$800` | Line 82 payments | `ftb.b540nr.2025 p.18 Line 88` |
| **Line 91** | Full-year health coverage | `Checked / $0` | Full-year minimum essential health coverage confirmed | `ftb.b540nr.2025 p.18 Line 91` |
| **Line 92** | Payments after ISR penalty | `$800` | Line 88 minus Line 91 (`$800 - $0`) | `ftb.b540nr.2025 p.18 Line 92` |
| **Line 101** | Overpaid tax | `$152` | Line 92 minus Line 74 (`$800 - $648 = $152`) | `ftb.b540nr.2025 p.18 Line 101` |
| **Line 103** | Overpaid tax available this year | `$152` | Line 101 minus Line 102 (`$152 - $0`) | `ftb.b540nr.2025 p.18 Line 103` |
| **Line 125** | **REFUND OR NO AMOUNT DUE** | **`$152`** | Line 103 minus Line 120 (`$152 - $0 = $152`) | `ftb.b540nr.2025 p.20 Line 125` |

---

## Scenario CA-NR4: Part-Year Resident High Earner (New York to California Move, Stock Sale Realized While Resident, Exemption Phase-Out, Line 72 Behavioral Health Services Tax)

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer:** Riley Vance (SSN: 000-00-5405, DOB: 1978-08-25) <!-- pii-ok: synthetic test fixture -->
- **Filing Status:** Single (`Form 540NR Line 1`).
- **Residency:** Part-year California resident. Moved from New York City to San Francisco, California on April 1, 2025.
  - New York resident: January 1, 2025 – March 31, 2025 (90 days).
  - California resident: April 1, 2025 – December 31, 2025 (275 days).
  - Domicile at year-end: California (`CA`).
  - Home in California: Owned primary residence in California during residency period.
- **Federal Itemization:** Claimed standard deduction ($15,750).
- **Health Coverage:** Full-year qualifying health care coverage maintained for all of 2025.

#### Source Documents
1. **Form W-2 (Employer: Synthetic Global Tech Enterprises LLC, EIN: 00-1105405):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Total wages): `$800,000` ($200,000 earned Jan–Mar in NY; $600,000 earned Apr–Dec in CA)
   - Box 2 (Federal withholding): `$240,000`
   - Box 15 (State): `CA`
   - Box 16 (State wages): `$600,000`
   - Box 17 (CA state tax withheld): `$65,000`
2. **Form 1099-B (Synthetic Morgan Stanley Wealth Management, EIN: 00-2205405):** <!-- pii-ok: synthetic test fixture -->
   - Net long-term capital gain on sale of corporate equity stock: `$1,200,000` (disposed July 15, 2025 while a California resident $\rightarrow$ 100% California-source income under R&TC § 17041 and FTB Pub 1031)
3. **Form 1099-INT (Synthetic Citibank N.A., EIN: 00-3305405):** <!-- pii-ok: synthetic test fixture -->
   - Box 1 (Taxable interest): `$20,000` ($5,000 received Jan–Mar while NY resident; $15,000 received Apr–Dec while CA resident)
4. **Estimated Tax Payments (Form 540-ES):**
   - California quarterly estimated tax payments paid in 2025: `$160,000`

#### Federal Form 1040 Summary Amounts
- Federal Form 1040 Line 1z (Wages): `$800,000`
- Federal Form 1040 Line 2b (Taxable interest): `$20,000`
- Federal Form 1040 Line 7a (Net capital gain): `$1,200,000`
- Federal Form 1040 Line 9 (Total income): `$2,020,000`
- Federal Form 1040 Line 11 (Federal adjusted gross income): `$2,020,000`

---

### 2. Schedule CA (540NR) Part I: Residency Information (CA-NR4)

| Line | Field Description | Value | How Derived | Citation |
|---|---|---|---|---|
| **1a** | Taxpayer residency status | `Part-Year Resident` | Moved from NY to CA on 04/01/2025 | `ftb.ischcanr.2025 Part I Line 1` |
| **2a** | State of domicile | `CA` | Domiciled in California at close of taxable year | `ftb.ischcanr.2025 Line 2` |
| **3** | Became CA resident | `NY` / `04/01/2025` | Prior state New York; moved to California April 1, 2025 | `ftb.ischcanr.2025 Line 3` |
| **4** | Became CA nonresident | *(blank)* | Did not move out of California in 2025 | `ftb.ischcanr.2025 Line 4` |
| **5** | Nonresident entire year | *(blank)* | Part-year resident (lived in CA for 275 days) | `ftb.ischcanr.2025 Line 5` |
| **6** | Days spent in California | `275` | 275 days resident in California during 2025 | `ftb.ischcanr.2025 Line 6` |
| **7** | Owned home/property in CA | `Y` | Purchased and owned primary home in San Francisco | `ftb.ischcanr.2025 Line 7` |
| **8** | Prior CA residency period | *(blank)* | Never a California resident prior to 2025 | `ftb.ischcanr.2025 Line 8` |

---

### 3. Schedule CA (540NR) Part II: Income Adjustment Schedule (CA-NR4)

| Line | Description | Col A (Federal) | Col B (Subtractions) | Col C (Additions) | Col D (Total CA Law) | Col E (CA Amounts) | How Derived & Source Citation |
|---|---|---:|---:|---:|---:|---:|---|
| **1z** | Total wages | `$800,000` | `$0` | `$0` | `$800,000` | `$600,000` | Col A: Form 1040 L1z. Col D: Col A. Col E: Wages earned while CA resident ($600,000). NY wages ($200,000) non-CA source. `ftb.ischcanr.2025 Line 1z` |
| **2b** | Taxable interest | `$20,000` | `$0` | `$0` | `$20,000` | `$15,000` | Col A: Form 1040 L2b. Col D: Col A. Col E: Interest received Apr–Dec while CA resident ($15,000). Pre-move interest ($5,000) non-CA source. `ftb.ischcanr.2025 Line 2` |
| **7a** | Capital gain | `$1,200,000` | `$0` | `$0` | `$1,200,000` | `$1,200,000` | Col A: Form 1040 L7a. Col D: Col A. Col E: Stock sold July 15, 2025 while CA resident $\rightarrow$ 100% CA source under R&TC § 17041. `ftb.ischcanr.2025 Line 7a` |
| **10** | Total income | `$2,020,000` | `$0` | `$0` | `$2,020,000` | `$1,815,000` | Sum of Lines 1z, 2b, 7a in each column. `ftb.ischcanr.2025 Line 10` |
| **26** | Total adjustments | `$0` | `$0` | `$0` | `$0` | `$0` | No adjustments. `ftb.ischcanr.2025 Line 26` |
| **27** | Total AGI | `$2,020,000` | `$0` | `$0` | `$2,020,000` | `$1,815,000` | Line 10 minus Line 26. Col B $\rightarrow$ 540NR L14; Col C $\rightarrow$ 540NR L16; Col D $\rightarrow$ 540NR L17; Col E $\rightarrow$ Part IV L1. `ftb.ischcanr.2025 Line 27` |

---

### 4. Schedule CA (540NR) Parts III and IV (CA-NR4)

#### Part III: Deductions
- **Line 30 (Allowable Deduction):** Taxpayer claimed the standard deduction. For Single, California standard deduction is **`$5,706`** (`ftb.b540nr.2025 p.13`). Transferred to Form 540NR Line 18 and Part IV Line 2.

#### Part IV: California Taxable Income
- **Line 1 (California AGI):** `$1,815,000` (transferred from Part II Line 27 Column E).
- **Line 2 (Deductions):** `$5,706` (from Line 30).
- **Line 3 (Deduction Percentage):** $\text{Part II Line 27 Col E} / \text{Part II Line 27 Col D} = \$1,815,000 / \$2,020,000 = 0.8985148... \rightarrow \mathbf{0.8985}$ (4 decimal places per `ftb.ischcanr.2025 Part IV Line 3`).
- **Line 4 (California Standard Deduction):** $\text{Line 2} \times \text{Line 3} = \$5,706 \times 0.8985 = \$5,126.841 \rightarrow \mathbf{\$5,127}$ (`ftb.ischcanr.2025 Part IV Line 4`).
- **Line 5 (California Taxable Income):** $\max(0, \text{Line 1} - \text{Line 4}) = \$1,815,000 - \$5,127 = \mathbf{\$1,809,873}$. Transferred to Form 540NR Line 35 (`ftb.ischcanr.2025 Part IV Line 5`).

---

### 5. Exemption Credit AGI Limitation Worksheet (CA-NR4)

Taxpayer's federal AGI on Form 540NR Line 13 is `$2,020,000`, which exceeds the Single threshold of `$252,203` (`ftb.b540nr.2025 p.14`):
1. **Line a:** Form 540NR Line 13 = `$2,020,000`.
2. **Line b:** Single threshold = `$252,203`.
3. **Line c:** Line a minus Line b = `$2,020,000 - $252,203 = $1,767,797`.
4. **Line d:** Line c divided by $2,500 = `$1,767,797 / $2,500 = 707.1188` $\rightarrow$ rounded up to next higher whole number = `708`.
5. **Line e:** Line d $\times \$6 = 708 \times \$6 = \$4,248$.
6. **Line f:** Number of personal exemptions (Line 7) = `1`.
7. **Line g:** Line e $\times$ Line f = `$4,248 \times 1 = \$4,248`.
8. **Line h:** Dollar amount from Line 7 = `$153`.
9. **Line i:** Line h minus Line g = $\max(0, \$153 - \$4,248) = \mathbf{\$0}$.
10. **Line j–m:** Dependent exemptions = `$0`.
11. **Line n:** Line i + Line m = `$0 + $0 = \mathbf{\$0}$`.
12. **Line o / Form 540NR Line 39:** $\text{Line n} \times \text{Line 38 Ratio} = \$0 \times 0.8985 = \mathbf{\$0}$.
*Result:* Personal exemption credit is **100% phased out**.

---

### 6. Form 540NR Line-by-Line Table (CA-NR4)

| Form 540NR Line | Description | Amount | How Derived | Citation |
|---|---|---:|---|---|
| **Line 1** | Filing status: Single | `Checked` | Single filing status | `ftb.b540nr.2025 p.11 Line 1` |
| **Line 6** | Dependent of another | `Unchecked` | Cannot be claimed as a dependent | `ftb.b540nr.2025 p.12 Line 6` |
| **Line 7** | Personal exemption | `$153` | 1 personal exemption $\times \$153$ | `ftb.b540nr.2025 p.12 Line 7` |
| **Line 11** | Total exemption amount | `$153` | Line 7 total | `ftb.b540nr.2025 p.12 Line 11` |
| **Line 12** | Total California wages | `$600,000` | W-2 Box 16 CA state wages | `ftb.b540nr.2025 p.12 Line 12` |
| **Line 13** | Federal adjusted gross income | `$2,020,000` | Federal Form 1040 Line 11b | `ftb.b540nr.2025 p.12 Line 13` |
| **Line 14** | California adjustments – subtractions | `$0` | Schedule CA (540NR) Part II Line 27 Column B | `ftb.b540nr.2025 p.13 Line 14` |
| **Line 15** | Subtotal | `$2,020,000` | Line 13 minus Line 14 (`$2,020,000 - $0`) | `ftb.b540nr.2025 p.13 Line 15` |
| **Line 16** | California adjustments – additions | `$0` | Schedule CA (540NR) Part II Line 27 Column C | `ftb.b540nr.2025 p.13 Line 16` |
| **Line 17** | Adjusted gross income from all sources | `$2,020,000` | Combine Line 15 and Line 16 (`$2,020,000 + $0`) | `ftb.b540nr.2025 p.13 Line 17` |
| **Line 18** | California standard deduction | `$5,706` | California standard deduction for Single | `ftb.b540nr.2025 p.13 Line 18` |
| **Line 19** | **Total taxable income** | **`$2,014,294`** | Line 17 minus Line 18 (`$2,020,000 - $5,706`) | `ftb.b540nr.2025 p.13 Line 19` |
| **Line 31** | **Tax on Total Taxable Income** | **`$228,595`** | Schedule X (Single, over $100,000): top bracket over $742,953: base tax $72,219.84 + 12.3% of ($2,014,294 - $742,953 = $1,271,341) = $72,219.84 + $156,374.943 = $228,594.783 $\rightarrow$ $228,595 | `ftb.b540nr.2025 p.14 Line 31, p.70` |
| **Line 32** | CA adjusted gross income | `$1,815,000` | Schedule CA (540NR) Part IV Line 1 | `ftb.b540nr.2025 p.14 Line 32` |
| **Line 35** | **CA Taxable Income** | **`$1,809,873`** | Schedule CA (540NR) Part IV Line 5 | `ftb.b540nr.2025 p.14 Line 35` |
| **Line 36** | **CA Tax Rate** | **`0.1135`** | Line 31 / Line 19 (`$228,595 / $2,014,294 = 0.1134864... \rightarrow 0.1135`, 4 decimals) | `ftb.b540nr.2025 p.14 Line 36` |
| **Line 37** | **CA Tax Before Exemption Credits** | **`$205,421`** | Line 35 $\times$ Line 36 (`$1,809,873 \times 0.1135 = $205,420.5855 \rightarrow $205,421`) | `ftb.b540nr.2025 p.14 Line 37` |
| **Line 38** | **CA Exemption Credit Percentage** | **`0.8985`** | Line 35 / Line 19 (`$1,809,873 / $2,014,294 = 0.8985148... \rightarrow 0.8985`, 4 decimals, $\le 1.0000$) | `ftb.b540nr.2025 p.14 Line 38` |
| **Line 39** | **CA Prorated Exemption Credits** | **`$0`** | Allowable exemption credits reduced to $0 on AGI Limitation Worksheet | `ftb.b540nr.2025 p.14 Line 39` |
| **Line 40** | **CA Regular Tax Before Credits** | **`$205,421`** | Line 37 minus Line 39 (`$205,421 - $0 = $205,421`) | `ftb.b540nr.2025 p.14 Line 40` |
| **Line 42** | Add line 40 and line 41 | `$205,421` | Line 40 + Line 41 (`$205,421 + $0`) | `ftb.b540nr.2025 p.14 Line 42` |
| **Line 62** | Total credits | `$0` | No nonrefundable special credits | `ftb.b540nr.2025 p.16 Line 62` |
| **Line 63** | Subtract line 62 from line 42 | `$205,421` | $\max(0, \$205,421 - \$0)$ | `ftb.b540nr.2025 p.16 Line 63` |
| **Line 71** | Alternative Minimum Tax | `$0` | No AMT | `ftb.b540nr.2025 p.16 Line 71` |
| **Line 72** | **Behavioral Health Services Tax** | **`$8,099`** | **1% of California Taxable Income (Line 35) over $1,000,000**: $(\$1,809,873 - \$1,000,000) \times 0.01 = \$809,873 \times 0.01 = \$8,098.73 \rightarrow \mathbf{\$8,099}$. *(Note: Corresponds to Form 540 Resident Line 62).* | `ftb.b540nr.2025 p.16 Line 72` |
| **Line 74** | **Total tax** | **`$213,520`** | Line 63 + Line 71 + Line 72 + Line 73 (`$205,421 + $0 + $8,099 + $0`) | `ftb.b540nr.2025 p.17 Line 74` |
| **Line 81** | California income tax withheld | `$65,000` | W-2 Box 17 CA state income tax withheld | `ftb.b540nr.2025 p.17 Line 81` |
| **Line 82** | 2025 CA estimated tax payments | `$160,000` | Total 2025 Form 540-ES payments made | `ftb.b540nr.2025 p.17 Line 82` |
| **Line 88** | Total payments | `$225,000` | Sum of Lines 81 through 87 (`$65,000 + $160,000`) | `ftb.b540nr.2025 p.18 Line 88` |
| **Line 91** | Full-year health coverage | `Checked / $0` | Full-year minimum essential health coverage confirmed | `ftb.b540nr.2025 p.18 Line 91` |
| **Line 92** | Payments after ISR penalty | `$225,000` | Line 88 minus Line 91 (`$225,000 - $0`) | `ftb.b540nr.2025 p.18 Line 92` |
| **Line 101** | Overpaid tax | `$11,480` | Line 92 minus Line 74 (`$225,000 - $213,520 = $11,480`) | `ftb.b540nr.2025 p.18 Line 101` |
| **Line 103** | Overpaid tax available this year | `$11,480` | Line 101 minus Line 102 (`$11,480 - $0`) | `ftb.b540nr.2025 p.18 Line 103` |
| **Line 125** | **REFUND OR NO AMOUNT DUE** | **`$11,480`** | Line 103 minus Line 120 (`$11,480 - $0 = $11,480`) | `ftb.b540nr.2025 p.20 Line 125` |

---

## Wave 2 Independent Verification Log (`t1338.6-wave2-ca540nr`)

- **Verifier:** `t1338.6-wave2-ca540nr`
- **Verification Date:** 2026-11-15
- **Verification Rule:** `docs/PLAN.md` §4.3 Two-Person Verification Rule (independent second-agent recomputation from synthetic inputs and cached primary sources)
- **Primary Sources Checked:**
  - `research/cache/ftb.f540nr.2025.pdf` (6 sides)
  - `research/cache/ftb.b540nr.2025.pdf` (80 pages, including Form 540NR instructions `pp.11–20`, Schedule CA (540NR) instructions `pp.51–69`, Tax Rate Schedules X/Y/Z `p.70`, and 2025 California Tax Table `pp.71–75`)
  - `research/cache/ftb.schcanr.2025.pdf` (5 sides)
  - `research/cache/ftb.ischcanr.2025.html` (HTML instructions)
  - `crates/t4a-ca-2025/params.toml` and `crates/t4a-ca-2025/src/rules.rs`

### Independent Recomputation Audit Table (`CA-NR1` through `CA-NR4`)

All intermediate and final line values across all four scenarios were independently recomputed from scratch by `t1338.6-wave2-ca540nr` and matched the scenario tables with **zero arithmetic discrepancies**:

| Line / Metric | CA-NR1 (Single, Nonresident) | CA-NR2 (MFJ, Part-Year Resident) | CA-NR3 (Single, Nonresident + Itemized) | CA-NR4 (Single, Part-Year High Earner) | Verification Status |
|---|---:|---:|---:|---:|---|
| **Sch CA Part II L27 Col A / 540NR L13 (Fed AGI)** | `$90,000 + $2,500 + $1,500 = $94,000` | `$120,000 + $80,000 + $2,000 = $202,000` | `$140,000 + $3,000 + $12,000 = $155,000` | `$800,000 + $20,000 + $1,200,000 = $2,020,000` | Verified (`ftb.b540nr.2025 p.12`) |
| **Sch CA Part II L27 Col D / 540NR L17 (Total AGI)** | `$94,000` (`Col B = $0, Col C = $0`) | `$202,000` (`Col B = $0, Col C = $0`) | `$155,000` (`Col B = $0, Col C = $0`) | `$2,020,000` (`Col B = $0, Col C = $0`) | Verified (`ftb.b540nr.2025 p.13`) |
| **Sch CA Part II L27 Col E / Part IV L1 / 540NR L32 (CA AGI)** | `$60,000` (CA W-2 wages; NV intangibles excluded per R&TC § 17952) | `$101,000` (`$60k + $40k` CA wages + `$1k` resident interest) | `$12,000` (LA net rental income per R&TC § 17951) | `$1,815,000` (`$600k` CA wages + `$15k` resident interest + `$1.2M` resident LTCG) | Verified (`ftb.ischcanr.2025 Col E`) |
| **Sch CA Part III L30 / Part IV L2 / 540NR L18 (Deduction)** | `$5,706` (Single std ded) | `$11,412` (MFJ std ded) | `$25,000` (`$27k` Fed Sch A `- $2k` WA sales tax on L5a Col B; Fed AGI $\le \$252,203$) | `$5,706` (Single std ded) | Verified (`ftb.b540nr.2025 p.13`; `ftb.schcanr.2025 Side 5`) |
| **Sch CA Part IV L3 (Deduction Percentage, 4 decimals)** | `60,000 / 94,000 = 0.63829787... -> 0.6383` | `101,000 / 202,000 = 0.50000000 -> 0.5000` | `12,000 / 155,000 = 0.07741935... -> 0.0774` | `1,815,000 / 2,020,000 = 0.89851485... -> 0.8985` | Verified (`ftb.ischcanr.2025 Part IV L3`) |
| **Sch CA Part IV L4 (CA Prorated Deduction)** | `$5,706 * 0.6383 = $3,642.1398 -> $3,642` | `$11,412 * 0.5000 = $5,706.00 -> $5,706` | `$25,000 * 0.0774 = $1,935.00 -> $1,935` | `$5,706 * 0.8985 = $5,126.8410 -> $5,127` | Verified (`ftb.ischcanr.2025 Part IV L4`) |
| **Sch CA Part IV L5 / 540NR L35 (CA Taxable Income)** | `$60,000 - $3,642 = $56,358` | `$101,000 - $5,706 = $95,294` | `$12,000 - $1,935 = $10,065` | `$1,815,000 - $5,127 = $1,809,873` | Verified (`ftb.ischcanr.2025 Part IV L5`) |
| **540NR L19 (Total Taxable Income)** | `$94,000 - $5,706 = $88,294` | `$202,000 - $11,412 = $190,588` | `$155,000 - $25,000 = $130,000` | `$2,020,000 - $5,706 = $2,014,294` | Verified (`ftb.b540nr.2025 p.13 L19`) |
| **540NR L31 (Tax on Total Taxable Income)** | **`$4,651`** (Tax Table `p.75`, bracket `88,251–88,350`, Single) | **`$10,602`** (Sch Y `p.70`: `$6,403.94 + 9.3% * ($190,588 - $145,448) = $10,601.96`) | **`$8,529`** (Sch X `p.70`: `$3,201.97 + 9.3% * ($130,000 - $72,724) = $8,528.638`) | **`$228,595`** (Sch X `p.70`: `$72,219.84 + 12.3% * ($2,014,294 - $742,953) = $228,594.783`) | Verified (`ftb.b540nr.2025 p.70, p.75`) |
| **540NR L36 (CA Tax Rate, 4 decimals)** | `4,651 / 88,294 = 0.05267628... -> 0.0527` | `10,602 / 190,588 = 0.05562784... -> 0.0556` | `8,529 / 130,000 = 0.06560769... -> 0.0656` | `228,595 / 2,014,294 = 0.11348641... -> 0.1135` | Verified (`ftb.b540nr.2025 p.14 L36`) |
| **540NR L37 (CA Tax Before Exemption Credits)** | `$56,358 * 0.0527 = $2,970.0666 -> $2,970` | `$95,294 * 0.0556 = $5,298.3464 -> $5,298` | `$10,065 * 0.0656 = $660.2640 -> $660` | `$1,809,873 * 0.1135 = $205,420.5855 -> $205,421` | Verified (`ftb.b540nr.2025 p.14 L37`) |
| **540NR L38 (CA Exemption Credit %, 4 decimals, max `1.0000`)** | `56,358 / 88,294 = 0.63829931... -> 0.6383` | `95,294 / 190,588 = 0.50000000 -> 0.5000` | `10,065 / 130,000 = 0.07742307... -> 0.0774` | `1,809,873 / 2,014,294 = 0.89851481... -> 0.8985` | Verified (`ftb.b540nr.2025 p.14 L38`) |
| **540NR L11 & L39 (Exemption Credit & Prorated L39)** | `L11 = $153`; `L39 = $153 * 0.6383 = $97.6599 -> $98` | `L11 = $306`; `L39 = $306 * 0.5000 = $153.00 -> $153` | `L11 = $153`; `L39 = $153 * 0.0774 = $11.8422 -> $12` | `L11 = $153`; AGI limit `ceil((2,020,000 - 252,203)/2,500) = 708`, `708 * $6 = $4,248 >= $153 -> L39 = $0` | Verified (`ftb.b540nr.2025 p.12, p.14`) |
| **540NR L40 / L42 / L63 (CA Regular Tax After Credits)** | `$2,970 - $98 = $2,872` | `$5,298 - $153 = $5,145` | `$660 - $12 = $648` | `$205,421 - $0 = $205,421` | Verified (`ftb.b540nr.2025 p.14–16`) |
| **540NR L72 (Behavioral Health Services Tax, 1% > $1M L35)** | `$0` (`$56,358 <= $1,000,000`) | `$0` (`$95,294 <= $1,000,000`) | `$0` (`$10,065 <= $1,000,000`) | `($1,809,873 - $1,000,000) * 0.01 = $8,098.73 -> $8,099` | Verified (`ftb.b540nr.2025 p.16 L72`) |
| **540NR L74 (Total Tax)** | `$2,872` | `$5,145` | `$648` | `$205,421 + $8,099 = $213,520` | Verified (`ftb.b540nr.2025 p.17 L74`) |
| **540NR L81 / L82 / L88 / L92 (Total Payments)** | `L81 = $3,000` (`L88/L92 = $3,000`) | `L81 = $3,600 + $2,200 = $5,800` (`L88/L92 = $5,800`) | `L82 = $800` (`L88/L92 = $800`) | `L81 = $65,000, L82 = $160,000` (`L88/L92 = $225,000`) | Verified (`ftb.b540nr.2025 p.17–18`) |
| **540NR L101 / L103 / L125 (Overpaid Tax / Refund)** | `$3,000 - $2,872 = $128` | `$5,800 - $5,145 = $655` | `$800 - $648 = $152` | `$225,000 - $213,520 = $11,480` | Verified (`ftb.b540nr.2025 p.18, p.20`) |

### Minor Citation Refinements Applied During Verification
- Updated `ftb.b540nr.2025` Tax Table page range reference in the Independence Statement from `pp.70–79` to `pp.70–75` (`p.70` is Tax Rate Schedules X/Y/Z and `pp.71–75` is the 2025 California Tax Table).
- Updated `ftb.b540nr.2025` page citations for Form 540NR `Lines 6, 7, and 11` in the scenario tables from `p.11` to `p.12` (where Exemption instructions appear in the 2025 Booklet).


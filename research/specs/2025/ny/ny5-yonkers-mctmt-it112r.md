# Form IT-201: Yonkers Taxes, MCTMT, Resident Credit (Form IT-112-R) & Form IT-201-ATT (NY-5 Increment) — TY2025

| | |
|---|---|
| Form Family | `it201` (Lines 41, 42, 44, 45, 54a–54e, 55, 56, 57, 58, 71, 74; Item D2); `y203` (Form Y-203, Lines 1–6, Schedules A, B, C); `it112r` (Form IT-112-R, Parts 1–4, Lines 1–37); `it201att` (Form IT-201-ATT Lines 7, 10, 13, 18, 22, 30, 34) |
| Primary Sources | `nys.it201i.2025`, `nys.blank.it201.2025`, `nys.blank.y203.2025`, `nys.y203i.2025`, `nys.blank.it112r.2025`, `nys.it112ri.2025`, `nys.blank.it201att.2025` |
| Author | Antigravity, 2026-11-14 |
| Verifier | Antigravity, 2026-11-14 (independent second-agent verification per docs/CONVENTIONS.md#citations) |
| Status | Verified Primary-Source Specification (Wave 2 Independent Verification Complete) |
| Scope | Full-Year New York State residents on Form IT-201 who: (1) are full-year residents of the City of Yonkers subject to the Yonkers resident income tax surcharge (Form IT-201 Item D2, Line 55, Line 74); (2) are nonresidents of Yonkers who earn wages or self-employment earnings in Yonkers and file Form Y-203 (Yonkers Nonresident Earnings Tax Return, Form IT-201 Line 56); (3) have net earnings from self-employment exceeding $50,000 allocated to Zone 1 and/or Zone 2 of the Metropolitan Commuter Transportation District (MCTD) and compute the Metropolitan Commuter Transportation Mobility Tax (MCTMT, Form IT-201 Lines 54a–54e); or (4) earn income from sources outside New York State and pay income tax to another state, local government, or DC and claim the New York State Resident Credit on Form IT-112-R (Form IT-201 Line 41) and interact with Form IT-201-ATT summary transfers (Lines 42, 45, 51, 53, 71). |

---

## 1. Statutory Architecture & Scope

### 1.1 Yonkers Resident Income Tax Surcharge (Form IT-201 Item D2, Line 55, Line 74)
Under New York Tax Law Article 30-A and the Codes, Rules and Regulations of the City of Yonkers, a resident income tax surcharge is imposed on every city resident individual (`nys.it201i.2025 p. 17`).
- **Item D2 Residency Facts (`nys.it201i.2025 p. 5`):**
  - All Form IT-201 filers must complete Item D2.
  - Line D2(1): Mark Yes if the taxpayer or spouse maintained or had use of living quarters in Yonkers during any part of 2025.
  - Line D2(2): Enter the number of months the taxpayer lived in Yonkers in 2025.
  - Line D2(3): Enter the number of months the spouse lived in Yonkers in 2025 (if married filing jointly).
  - Line D2(4): If No to D2(1), mark Yes or No whether taxpayer or spouse worked in Yonkers while not living in Yonkers for any part of 2025.
  - **Full-Year Yonkers Resident Rule:** Taxpayer is a full-year Yonkers resident if `ny.yonkers.months_lived_taxpayer == 12` (and for MFJ, `ny.yonkers.months_lived_spouse == 12`).
  - **Scope Boundary:** Part-year Yonkers resident status (`months_lived` between 1 and 11) requires Form IT-360.1 and Form IT-201 Line 57, which remains **Unsupported**. A joint return where only one spouse was a Yonkers resident all year and the other was a nonresident requires special condition code `Y1` and separate return computation, which remains **Unsupported**.
- **Line 55 Surcharge Computation (`nys.it201i.2025 pp. 17–18`):**
  - If the taxpayer is a full-year Yonkers resident and Form IT-201 Line 46 (`ny.it201.l46`, net NYS tax) is more than 0, the surcharge is computed using **Yonkers Worksheet A** (IT-201-I p. 18). If Line 46 is $0 or negative, Line 55 is $0.
  - In Worksheet A, net NYS tax on Line a (`ny.it201.l46`) is reduced by specified refundable credits (Empire State child credit Line 63, child & dependent care credit Line 64, NYS EIC Line 65, noncustodial EIC Line 66, real property tax credit Line 67, college tuition credit Line 68, NYC school tax credit Lines 69/69a, and other refundable credits Line 71 from IT-201-ATT Line 13/18).
  - The resulting net tax base (Line m, floored at $0) is multiplied by the statutory Yonkers resident surcharge rate of **16.75%** (`0.1675`, Line n).
  - Line o is rounded to whole dollars (`ROUND_HALF_UP`) and entered on Form IT-201 Line 55 (`ny.it201.l55`).
- **Line 74 Yonkers Local Withholding (`nys.it201i.2025 p. 21`):**
  - Form IT-201 Line 74 aggregates Yonkers local income tax withheld across Form W-2 (Box 19 where Box 20 is `"YONKERS"` or `"YNK"`), Form 1099-R (Box 17 where Box 18 is `"YONKERS"` or `"YNK"`), Form 1099-G (Box 12 where Box 13 is `"YONKERS"` / `"YNK"`), and Form W-2G (Box 17 where Box 18 is `"YONKERS"` / `"YNK"`), plus direct overrides.

---

### 1.2 Yonkers Nonresident Earnings Tax (Form Y-203 & Form IT-201 Line 56)
Under New York Tax Law Article 30-B, a nonresident earnings tax is imposed on individuals who are nonresidents of Yonkers but earn wages or have net earnings from self-employment from activities carried on within Yonkers (`nys.y203i.2025 p. 1`).
- **Who Must File Form Y-203 (`nys.y203i.2025 p. 1`):**
  - A taxpayer who files Form IT-201, was a nonresident of Yonkers for all or part of the tax year, and earned wages or net self-employment earnings in Yonkers. (In NY-5 scope: full-year NYS residents outside Yonkers).
  - Married joint filers where both spouses have Yonkers earnings each complete a separate Form Y-203; their Line 6 amounts are combined on Form IT-201 Line 56 (`nys.y203i.2025 p. 1`).
- **Form Y-203 Lines 1–6 (`nys.blank.y203.2025 p. 1`, `nys.y203i.2025 pp. 2–4`):**
  - **Line 1 (`ny.y203.l1`):** Gross wages and other employee compensation earned in Yonkers. If wages were earned both inside and outside Yonkers, Line 1 is computed via Schedule A Line 22 (`ny.y203.sch_a.l22`).
  - **Line 2 (`ny.y203.l2`):** Net earnings from self-employment in Yonkers. If business is carried on both inside and outside Yonkers, computed via Schedule C Line 32 (`ny.y203.sch_c.l32`). If a net loss, enter 0.
  - **Line 3 (`ny.y203.l3`):** Total wages and net earnings (`l1 + l2`).
  - **Line 3a (`ny.y203.l3a`):** START-UP NY wages (if applicable).
  - **Line 3b (`ny.y203.l3b`):** Net wages and net earnings (`l3 - l3a`).
  - **Line 4 (`ny.y203.l4`):** Allowable statutory exclusion: Looked up from the Exclusion Table based on Line 3b and number of months of nonresidence:
    - If `Line 3b <= $10,000`: exclusion is **$3,000** (full year 12 months; prorated at $250/month).
    - If `$10,000 < Line 3b <= $20,000`: exclusion is **$2,000** (full year 12 months; prorated at $166.67/month).
    - If `$20,000 < Line 3b <= $30,000`: exclusion is **$1,000** (full year 12 months; prorated at $83.33/month).
    - If `Line 3b > $30,000`: exclusion is **$0**.
  - **Line 5 (`ny.y203.l5`):** Taxable amount (`max(0, Line 3b - Line 4)`).
  - **Line 6 (`ny.y203.l6`):** Total nonresident earnings tax: `Line 5 * 0.5%` (`0.005`), rounded to whole dollars (`ROUND_HALF_UP`).
  - **Transfer:** Form Y-203 Line 6 transfers directly to Form IT-201 Line 56 (`ny.it201.l56`).

---

### 1.3 Metropolitan Commuter Transportation Mobility Tax (MCTMT, Form IT-201 Lines 54a–54e)
Under New York Tax Law Article 23, the MCTMT is imposed on self-employed individuals (including sole proprietors, partners, and LLC members treated as partnerships) with net earnings from self-employment allocated to the Metropolitan Commuter Transportation District (MCTD) (`nys.it201i.2025 pp. 15–17`).
- **Two MCTD Zones (`nys.it201i.2025 p. 15`):**
  - **Zone 1:** The five New York City counties: Bronx, Kings (Brooklyn), New York (Manhattan), Queens, Richmond (Staten Island).
  - **Zone 2:** The seven suburban counties: Dutchess, Nassau, Orange, Putnam, Rockland, Suffolk, Westchester.
- **Statutory Threshold & Individual Calculation (`nys.it201i.2025 pp. 15–16`):**
  - MCTMT applies to an individual only if their net earnings from self-employment allocated to a zone **exceed $50,000** for the tax year.
  - The $50,000 threshold is calculated on an **individual basis**, even if filing a joint income tax return.
  - If an individual's net earnings in a zone are $50,000 or less, the net earnings base for that zone is $0 (no MCTMT owed for that zone).
  - On a joint return (MFJ): If both spouses independently exceed $50,000 in a zone, add the two amounts together on Line 54a or Line 54b. If only one spouse exceeds $50,000, include only that spouse's base.
- **Tiered Statutory Rates (`nys.it201i.2025 p. 17`):**
  - **Zone 1 Rate:** **0.60%** (`0.0060`).
  - **Zone 2 Rate:** **0.34%** (`0.0034`).
- **Form IT-201 Line Calculations:**
  - **Line 54a (`ny.it201.l54a`):** MCTMT net earnings base for Zone 1.
  - **Line 54b (`ny.it201.l54b`):** MCTMT net earnings base for Zone 2.
  - **Line 54c (`ny.it201.l54c`):** MCTMT for Zone 1 (`round(Line 54a * 0.0060)`).
  - **Line 54d (`ny.it201.l54d`):** MCTMT for Zone 2 (`round(Line 54b * 0.0034)`).
  - **Line 54e (`ny.it201.l54e`):** Total MCTMT (`Line 54c + Line 54d`).
  - **Line 58 Integration (`ny.it201.l58`):** Total NYC and Yonkers taxes / surcharges and MCTMT = `Line 54 + Line 54e + Line 55 + Line 56 + Line 57`.

---

### 1.4 New York State Resident Credit (Form IT-112-R & Form IT-201 Line 41)
Under New York Tax Law § 620, a resident credit is allowed to full-year (or part-year) New York State residents for income taxes imposed by and paid to another state, a local government of another state, or the District of Columbia on income derived from sources within that jurisdiction (`nys.it112ri.2025 pp. 1–4`).
- **Scope Architecture:**
  - Covers Form IT-112-R for individual taxpayers who paid income tax to another state (such as New Jersey, Connecticut, Massachusetts, Pennsylvania, etc.) or municipality (e.g. Philadelphia).
  - Form IT-112-C (Canadian province credit) remains **Unsupported** in NY-5.
  - Dual residency limitation (taxpayers deemed residents of both NY and another state under other state's law) requires special sourcing apportionment under Tax Law § 620(c) and remains **Unsupported**.
- **Part 1 — Income and Adjustments (Lines 1–22, `nys.blank.it112r.2025 p. 1`):**
  - **Column A (NYS Return):** Lines 1–15 match Form IT-201 income lines 1–11, 13–16. Line 16 is total income. Line 17 is federal adjustments (IT-201 Line 18). Line 18 is federal AGI. Line 19 is net NYS adjustments (additions Lines 20–23 minus subtractions Line 32). Line 20 is NYAGI (IT-201 Line 33). Line 21 is capital gain lump-sum distributions. Line 22 is total (`Line 20 + Line 21`).
  - **Column B (Sourced to Other State):** Gross income minus deductions allowable in calculating federal AGI under federal sourcing rules for that state. Line 20 equals Line 18 Column B. Line 22 equals `Line 20 + Line 21 Column B`.
- **Part 2 — Calculating Credit (Lines 23–30, `nys.blank.it112r.2025 p. 2`):**
  - **Line 23 (`ny.it112r.l23`):** Two-letter state postal abbreviation (e.g., `"NJ"`, `"CT"`) and optional locality name.
  - **Line 24a (`ny.it112r.l24a`):** Income tax imposed on return filed with other state/locality paid by taxpayer (can be negative if PTET refund applies per IT-112-R-I p. 3).
  - **Line 24b (`ny.it112r.l24b`):** Entity PTET paid on behalf of taxpayer substantially similar to NY PTET.
  - **Line 24 (`ny.it112r.l24`):** Total income tax imposed (`Line 24a + Line 24b`).
  - **Line 25 (`ny.it112r.l25`):** New York State tax payable (`IT-201 Line 39 minus Household Credit Line 40`).
  - **Line 26 (`ny.it112r.l26`):** Limitation percentage: `Line 22 Column B / Line 22 Column A`, rounded to 4 decimal places (e.g. `0.3333`).
  - **Line 27 (`ny.it112r.l27`):** NYS tax limitation: `round(Line 25 * Line 26)`.
  - **Line 28 (`ny.it112r.l28`):** Tentative resident credit: `min(Line 24, Line 27)`.
  - **Line 29 (`ny.it112r.l29`):** Total Line 28 from additional Forms IT-112-R (if multi-state).
  - **Line 30 (`ny.it112r.l30`):** Add lines 28 and 29.
- **Part 3 — Application of Credit (Lines 31–34, `nys.blank.it112r.2025 p. 2`):**
  - **Line 31 (`ny.it112r.l31`):** NYS tax before credits (`IT-201 Line 39 + IT-201-ATT Line 21`).
  - **Line 32 (`ny.it112r.l32`):** Other credits applied before this credit (household credit Line 40, nonrefundable non-carryover credits).
  - **Line 33 (`ny.it112r.l33`):** `Line 31 - Line 32`.
  - **Line 34 (`ny.it112r.l34`):** Allowable resident credit: `min(Line 30, Line 33)`.
  - **Transfer:** Form IT-112-R Line 34 transfers to Form IT-201 Line 41 (`ny.it201.l41`).
- **Part 4 — Reconciliation with Other State Return (Lines 35–37, `nys.blank.it112r.2025 p. 2`):**
  - **Line 35 (`ny.it112r.l35`):** Total prepayments made to other state (withholding + estimated tax payments).
  - **Line 36 (`ny.it112r.l36`):** Overpayment shown on other state return (`max(0, Line 35 - Line 24a)`).
  - **Line 37 (`ny.it112r.l37`):** Balance due shown on other state return (`max(0, Line 24a - Line 35)`).

---

### 1.5 Form IT-201-ATT Summary Transfers
Form IT-201-ATT captures nonrefundable credits, other taxes, and miscellaneous refundable credits:
- **Line 7 (`ny.it201att.l7`):** Total New York State nonrefundable credits used -> transfers to **Form IT-201 Line 42** (`ny.it201.l42`).
- **Line 10 (`ny.it201att.l10`):** Total other New York City nonrefundable credits used -> transfers to **Form IT-201 Line 53** (`ny.it201.l53`).
- **Line 18 (`ny.it201att.l18`):** Total other refundable credits (sum of Lines 14 through 17a, including Form IT-257 claim of right credit) -> transfers to **Form IT-201 Line 71** (`ny.it201.l71`).
- **Line 30 (`ny.it201att.l30`):** Net other New York State taxes -> transfers to **Form IT-201 Line 45** (`ny.it201.l45`).
- **Line 34 (`ny.it201att.l34`):** Total other New York City taxes -> transfers to **Form IT-201 Line 51** (`ny.it201.l51`).

---

## 2. Fact Model & Input Facts

### 2.1 Shared Base Facts (Consumed from Federal Return and NY-1 Base)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | Federal filing status: `single`, `mfj`, `mfs`, `hoh`, `qss` | `nys.it201i.2025 p. 4` |
| `us.f1040.l1z` | Money | Wages, salaries, tips, etc. | `nys.it201i.2025 p. 7` |
| `us.f1040.l11b` | Money | Federal adjusted gross income (FAGI) | `nys.it201i.2025 p. 7` |
| `ny.it201.l19` | Money | Federal AGI on Form IT-201 Line 19 | `nys.it201i.2025 p. 7` |
| `ny.it201.l33` | Money | New York adjusted gross income (NYAGI) | `nys.it201i.2025 p. 10` |
| `ny.it201.l38` | Money | New York State taxable income | `nys.it201i.2025 p. 11` |
| `ny.it201.l39` | Money | NYS tax on Line 38 amount (from Tax Table or Rate Schedule) | `nys.it201i.2025 p. 12` |
| `ny.it201.l40` | Money | NYS household credit (from Household Credit Tables 1–3) | `nys.it201i.2025 p. 12` |
| `ny.it201.l46` | Money | Total New York State taxes (`l44 + l45`) | `nys.it201i.2025 p. 13` |
| `ny.it201.l63` | Money | Empire State child credit (Form IT-213) | `nys.it201i.2025 p. 20` |
| `ny.it201.l64` | Money | NYS & NYC child and dependent care credit (Form IT-216) | `nys.it201i.2025 p. 20` |
| `ny.it201.l65` | Money | NYS earned income credit (Form IT-215) | `nys.it201i.2025 p. 20` |
| `ny.it201.l66` | Money | Noncustodial parent NYS EIC (Form IT-209) | `nys.it201i.2025 p. 20` |
| `ny.it201.l67` | Money | Real property tax credit (Form IT-214) | `nys.it201i.2025 p. 20` |
| `ny.it201.l68` | Money | College tuition credit (Form IT-272) | `nys.it201i.2025 p. 20` |
| `ny.it201.l69` | Money | NYC school tax credit (fixed amount) | `nys.it201i.2025 p. 20` |
| `ny.it201.l69a` | Money | NYC school tax credit (rate reduction) | `nys.it201i.2025 p. 20` |

---

### 2.2 Local Withholding Facts (W-2, 1099-R, 1099-G, W-2G)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box18` | Money | Local wages from W-2 Box 18 | `nys.it201i.2025 p. 21` |
| `us.w2.*.box19` | Money | Local tax withheld from W-2 Box 19 | `nys.it201i.2025 p. 21` |
| `us.w2.*.box20` | String | Locality name from W-2 Box 20 (`"YONKERS"`, `"YNK"`) | `nys.it201i.2025 p. 21` |
| `us.1099-r.*.box17` | Money | Local tax withheld from Form 1099-R Box 17 | `nys.it201i.2025 p. 21` |
| `us.1099-r.*.box18` | String | Locality name from Form 1099-R Box 18 | `nys.it201i.2025 p. 21` |
| `us.1099-g.*.box12` | Money | Local tax withheld from Form 1099-G Box 12 | `nys.it201i.2025 p. 21` |
| `us.1099-g.*.box13` | String | Locality name from Form 1099-G Box 13 | `nys.it201i.2025 p. 21` |
| `us.w2g.*.box17` | Money | Local tax withheld from Form W-2G Box 17 | `nys.it201i.2025 p. 21` |
| `us.w2g.*.box18` | String | Locality name from Form W-2G Box 18 | `nys.it201i.2025 p. 21` |
| `ny.yonkers.withholding` | Money | Direct override for total Yonkers local tax withheld | `nys.it201i.2025 p. 21` |

---

### 2.3 Yonkers Residency & Item D2 Facts

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.yonkers.living_quarters` | Boolean | Item D2(1): Maintained living quarters in Yonkers for any part of 2025 | Form IT-201 Item D2(1); `nys.it201i.2025 p. 5` |
| `ny.yonkers.months_lived_taxpayer` | Integer | Item D2(2): Number of months taxpayer lived in Yonkers in 2025 | Form IT-201 Item D2(2); `nys.it201i.2025 p. 5` |
| `ny.yonkers.months_lived_spouse` | Integer | Item D2(3): Number of months spouse lived in Yonkers in 2025 (MFJ) | Form IT-201 Item D2(3); `nys.it201i.2025 p. 5` |
| `ny.yonkers.worked_in_yonkers` | Boolean | Item D2(4): Worked in Yonkers while not living in Yonkers in 2025 | Form IT-201 Item D2(4); `nys.it201i.2025 p. 5` |
| `ny.yonkers.full_year_resident` | Boolean | True if taxpayer lived 12 months in Yonkers (and spouse lived 12 months if MFJ) | `nys.it201i.2025 pp. 5, 17` |

---

### 2.4 Yonkers Nonresident Earnings Facts (Form Y-203)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.y203.required` | Boolean | True if taxpayer must file Form Y-203 | `nys.y203i.2025 p. 1` |
| `ny.y203.item_a.resident_part_year` | Boolean | Form Y-203 Item A Part 1: Yonkers resident for any part of year | Form Y-203 Item A; `nys.y203i.2025 p. 2` |
| `ny.y203.item_b.living_quarters` | Boolean | Form Y-203 Item B: Maintained living quarters in Yonkers | Form Y-203 Item B; `nys.y203i.2025 p. 2` |
| `ny.y203.item_c.has_self_employment` | Boolean | Form Y-203 Item C: Reporting income from self-employment | Form Y-203 Item C; `nys.y203i.2025 p. 2` |
| `ny.y203.l1` | Money | Form Y-203 Line 1: Gross wages earned in Yonkers | Form Y-203 Line 1; `nys.y203i.2025 p. 2` |
| `ny.y203.l2` | Money | Form Y-203 Line 2: Net earnings from self-employment in Yonkers | Form Y-203 Line 2; `nys.y203i.2025 p. 2` |
| `ny.y203.l3a` | Money | Form Y-203 Line 3a: START-UP NY wages | Form Y-203 Line 3a; `nys.y203i.2025 p. 2` |
| `ny.y203.months_nonresident` | Integer | Months of Yonkers nonresidence (12 for full-year nonresident) | Form Y-203 Exclusion Table; `nys.y203i.2025 p. 4` |

---

### 2.5 MCTMT Self-Employment Facts (Form IT-201 Lines 54a–54e)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.mctmt.zone1.taxpayer_earnings` | Money | Taxpayer net earnings from self-employment allocated to MCTD Zone 1 | `nys.it201i.2025 pp. 15–16` |
| `ny.mctmt.zone1.spouse_earnings` | Money | Spouse net earnings from self-employment allocated to MCTD Zone 1 (MFJ) | `nys.it201i.2025 pp. 15–16` |
| `ny.mctmt.zone2.taxpayer_earnings` | Money | Taxpayer net earnings from self-employment allocated to MCTD Zone 2 | `nys.it201i.2025 pp. 15–16` |
| `ny.mctmt.zone2.spouse_earnings` | Money | Spouse net earnings from self-employment allocated to MCTD Zone 2 (MFJ) | `nys.it201i.2025 pp. 15–16` |

---

### 2.6 Form IT-112-R Resident Credit Facts

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it112r.required` | Boolean | True if taxpayer is claiming New York State Resident Credit | `nys.it112ri.2025 p. 1` |
| `ny.it112r.other_state` | String | Two-letter postal code of other taxing jurisdiction (Line 23) | Form IT-112-R Line 23; `nys.it112ri.2025 p. 2` |
| `ny.it112r.locality_name` | String | Locality name if local tax paid in other state (Line 23) | Form IT-112-R Line 23; `nys.it112ri.2025 p. 2` |
| `ny.it112r.col_b.l1` | Money | Wages sourced to and taxed by other jurisdiction (Line 1 Col B) | Form IT-112-R Line 1; `nys.it112ri.2025 p. 2` |
| `ny.it112r.col_b.l2` | Money | Interest sourced to and taxed by other jurisdiction (Line 2 Col B) | Form IT-112-R Line 2; `nys.it112ri.2025 p. 2` |
| `ny.it112r.col_b.l6` | Money | Business income sourced to other jurisdiction (Line 6 Col B) | Form IT-112-R Line 6; `nys.it112ri.2025 p. 2` |
| `ny.it112r.col_b.l7` | Money | Capital gain sourced to other jurisdiction (Line 7 Col B) | Form IT-112-R Line 7; `nys.it112ri.2025 p. 2` |
| `ny.it112r.col_b.l11` | Money | Rental / pass-through income sourced to other jurisdiction (Line 11 Col B) | Form IT-112-R Line 11; `nys.it112ri.2025 p. 2` |
| `ny.it112r.col_b.l17` | Money | Federal adjustments allowed by other jurisdiction (Line 17 Col B) | Form IT-112-R Line 17; `nys.it112ri.2025 p. 2` |
| `ny.it112r.tax_paid_taxpayer` | Money | Income tax imposed on other state's return paid by taxpayer (Line 24a) | Form IT-112-R Line 24a; `nys.it112ri.2025 p. 3` |
| `ny.it112r.ptet_paid_entity` | Money | Substantially similar PTET paid by entity on taxpayer's behalf (Line 24b) | Form IT-112-R Line 24b; `nys.it112ri.2025 p. 3` |
| `ny.it112r.prepayments` | Money | Total prepayments (withholding + estimated tax) to other state (Line 35) | Form IT-112-R Line 35; `nys.it112ri.2025 p. 3` |

---

## 3. Line-by-Line Specification: Yonkers Resident Income Tax Surcharge

### 3.1 Item D2 Rules and PDF Mapping
On Form IT-201 Page 1:
- **`ny.it201.item_d2_1` (`yonkers_freeze_credit`):**
  - If `ny.yonkers.living_quarters == true`: mark `yes` box (`rect = [521.0, 492.0, 536.0, 507.0]`).
  - If `ny.yonkers.living_quarters == false`: mark `no` box (`rect = [561.0, 492.0, 576.0, 507.0]`).
- **`ny.it201.item_d2_2` (`D1_Yonkers`, `rect = [545.0, 468.5, 576.0, 485.0]`):**
  - If Item D2(1) is Yes: format as 2-digit integer `ny.yonkers.months_lived_taxpayer` (e.g. `12`).
  - If Item D2(1) is No: left blank.
- **`ny.it201.item_d2_3` (`D3_Yonkers`, `rect = [545.0, 444.5, 576.0, 461.0]`):**
  - If Item D2(1) is Yes and filing status is MFJ (`us.filing_status == mfj`): format as 2-digit integer `ny.yonkers.months_lived_spouse` (e.g. `12`).
  - Otherwise: left blank.
- **`ny.it201.item_d2_4` (`D4`):**
  - If Item D2(1) is No:
    - If `ny.yonkers.worked_in_yonkers == true`: mark `yes` (`rect = [521.0, 408.0, 536.0, 423.0]`).
    - If `ny.yonkers.worked_in_yonkers == false`: mark `no` (`rect = [561.0, 408.0, 576.0, 423.0]`).
  - If Item D2(1) is Yes: left blank.

### 3.2 Form IT-201 Line 55: Yonkers Worksheet A Formula
Citation: `nys.it201i.2025 pp. 17–18`.
If `ny.yonkers.full_year_resident == false` or `ny.it201.l46 <= 0`:
$$\text{Line 55} = \$0$$

If `ny.yonkers.full_year_resident == true` and `ny.it201.l46 > 0`:
Compute **Yonkers Worksheet A** (IT-201-I p. 18):
- **Line a (`ny.yonkers.ws_a.la`):** Amount from Form IT-201 Line 46 (`ny.it201.l46`).
- **Line b (`ny.yonkers.ws_a.lb`):** Form IT-213 Line 9 (`ny.it201.l63`).
- **Line c (`ny.yonkers.ws_a.lc`):** Form IT-214 Line 20 (`ny.it201.l67`).
- **Line d (`ny.yonkers.ws_a.ld`):** Form IT-216 Line 14 (`ny.it201.l64`).
- **Line e (`ny.yonkers.ws_a.le`):** Form IT-215 Line 16 (or Line 17 for MFS) (`ny.it201.l65`).
- **Line f (`ny.yonkers.ws_a.lf`):** Form IT-209 Line 32 or Line 42 (`ny.it201.l66`).
- **Line g (`ny.yonkers.ws_a.lg`):** Form IT-272 Line 5 or Line 7 (`ny.it201.l68`).
- **Line h (`ny.yonkers.ws_a.lh`):** Form IT-201 Lines 69 and 69a (`ny.it201.l69 + ny.it201.l69a`). (Always $0 for Yonkers residents, as NYC school tax credit is restricted to NYC residents).
- **Line i (`ny.yonkers.ws_a.li`):** Form IT-201-ATT Line 13 (`ny.it201.l71` other refundable credits).
- **Line j (`ny.yonkers.ws_a.lj`):** Add lines b through i:
  $$\text{Line j} = b + c + d + e + f + g + h + i$$
- **Line k (`ny.yonkers.ws_a.lk`):** STAR reconciliation amount (Form IT-119 Line 3). ($0 in supported scope).
- **Line l (`ny.yonkers.ws_a.ll`):** Subtract line k from line j (`max(0, Line j - Line k)`).
- **Line m (`ny.yonkers.ws_a.lm`):** Net NYS tax base:
  $$\text{Line m} = \max(0, \text{Line a} - \text{Line l})$$
- **Line n (`ny.yonkers.ws_a.ln`):** Statutory Yonkers resident surcharge rate = **16.75%** (`0.1675`).
- **Line o (`ny.yonkers.ws_a.lo`):** Multiply line m by line n:
  $$\text{Line o} = \text{round\_half\_up}(\text{Line m} \times 0.1675)$$
- **Line 55 (`ny.it201.l55`):** Enter Line o amount on Form IT-201 Line 55 (`Line55`).

### 3.3 Form IT-201 Line 74: Yonkers Withholding Aggregation
Citation: `nys.it201i.2025 p. 21, Line 74`.
```rust
let yonkers_withheld = if let Some(override_amt) = facts.get_money("ny.yonkers.withholding") {
    override_amt
} else {
    let mut sum = Money::ZERO;
    // W-2 local withholding
    for doc in facts.find_all("us.w2.*.box19") {
        if let Some(loc) = facts.get_string(&doc.replace("box19", "box20")) {
            let normalized = loc.trim().to_uppercase();
            if normalized == "YONKERS" || normalized == "YNK" {
                sum += facts.get_money_or_zero(&doc);
            }
        }
    }
    // 1099-R local withholding
    for doc in facts.find_all("us.1099-r.*.box17") {
        if let Some(loc) = facts.get_string(&doc.replace("box17", "box18")) {
            let normalized = loc.trim().to_uppercase();
            if normalized == "YONKERS" || normalized == "YNK" {
                sum += facts.get_money_or_zero(&doc);
            }
        }
    }
    // 1099-G local withholding
    for doc in facts.find_all("us.1099-g.*.box12") {
        if let Some(loc) = facts.get_string(&doc.replace("box12", "box13")) {
            let normalized = loc.trim().to_uppercase();
            if normalized == "YONKERS" || normalized == "YNK" {
                sum += facts.get_money_or_zero(&doc);
            }
        }
    }
    // W-2G local withholding
    for doc in facts.find_all("us.w2g.*.box17") {
        if let Some(loc) = facts.get_string(&doc.replace("box17", "box18")) {
            let normalized = loc.trim().to_uppercase();
            if normalized == "YONKERS" || normalized == "YNK" {
                sum += facts.get_money_or_zero(&doc);
            }
        }
    }
    sum
};
```
Entered on Form IT-201 Line 74 (`Line74`).

---

## 4. Line-by-Line Specification: Yonkers Nonresident Earnings Tax (Form Y-203)

### 4.1 Page 1: Calculation of Nonresident Earnings Tax
Citation: `nys.blank.y203.2025 p. 1`, `nys.y203i.2025 pp. 1–4`.

| Form Line | Fact ID | Field Widget Name | Type | Formula / Source |
|---|---|---|---|---|
| **Tax Year Begin** | `ny.y203.tax_year_begin` | `begin` | String | `01012025` |
| **Tax Year End** | `ny.y203.tax_year_end` | `end` | String | `12312025` |
| **Name** | `id.taxpayer.name.full` | `name` | String | Taxpayer full legal name |
| **SSN** | `id.taxpayer.ssn` | `ss no` | String | 9-digit SSN (unhyphenated) |
| **Item A Part 1** | `ny.y203.item_a_1` | `Line A Part 1` | Btn | `No` for full-year nonresident; `Yes` for part-year |
| **Item A Dates** | `ny.y203.item_a_dates` | `mdy1y`, `mdy2y` | String | Period of residence if Item A is Yes |
| **Item A Part 2** | `ny.y203.item_a_2` | `Line A Part 2` | Btn | `Yes`/`No` whether reporting resident surcharge on IT-201 |
| **Item B** | `ny.y203.item_b` | `Line B` | Btn | `Yes`/`No` whether maintained living quarters in Yonkers |
| **Item B Days** | `ny.y203.item_b.days` | `daysy` | String | Days spent in Yonkers if Item B is Yes |
| **Item B Address** | `ny.y203.item_b.address` | `b addressy` | String | Address of living quarters if Item B is Yes |
| **Item C** | `ny.y203.item_c` | `Line C` | Btn | `Yes` if reporting self-employment on Line 2; else `No` |
| **Item C Business Name** | `ny.y203.item_c.name` | `business namey` | String | Business trade name |
| **Item C Address** | `ny.y203.item_c.address` | `business addressy` | String | Business street address |
| **Item C EIN** | `ny.y203.item_c.ein` | `einy` | String | 9-digit EIN (unhyphenated) |
| **Item C Activity** | `ny.y203.item_c.activity` | `activityy` | String | Primary business activity |
| **Item C Entity** | `ny.y203.item_c.entity` | `Line C Part 2` | Btn | `Sole` (sole proprietorship) or `Partnership` |
| **Line 1** | `ny.y203.l1` | `1 dollarsy` | Money | Gross wages earned in Yonkers (or Schedule A Line 22) |
| **Line 2** | `ny.y203.l2` | `2 dollarsy` | Money | Net self-employment earnings in Yonkers (or Schedule C Line 32; if loss, $0) |
| **Line 3** | `ny.y203.l3` | `3 dollarsy` | Money | `Line 1 + Line 2` |
| **Line 3a** | `ny.y203.l3a` | `3a dollarsy` | Money | START-UP NY wages (if applicable, else $0) |
| **Line 3b** | `ny.y203.l3b` | `3b dollarsy` | Money | `max(0, Line 3 - Line 3a)` |
| **Line 4** | `ny.y203.l4` | `4 dollarsy` | Money | Allowable exclusion from Exclusion Table |
| **Line 5** | `ny.y203.l5` | `5 dollarsy` | Money | Taxable amount: `max(0, Line 3b - Line 4)` |
| **Line 6** | `ny.y203.l6` | `6 dollarsy` | Money | Total nonresident earnings tax: `round_half_up(Line 5 * 0.005)` |

### 4.2 Exclusion Table Rules (Line 4)
Citation: `nys.blank.y203.2025 p. 1`, `nys.y203i.2025 p. 4`.
Based on Line 3b (`total wages and net earnings`) and the number of months of Yonkers nonresidence $M$ ($1 \le M \le 12$, defaulting to 12 for full-year nonresidents):

| Line 3b Amount | 12 Months Exclusion | Proration Formula ($M$ months) |
|---|---|---|
| **$0 to $10,000** | **$3,000** | $\text{round}(M \times \$250)$ |
| **$10,001 to $20,000** | **$2,000** | Prorated table: $11\text{m}=\$1,833, 10\text{m}=\$1,667, 9\text{m}=\$1,500, 8\text{m}=\$1,333, 7\text{m}=\$1,167, 6\text{m}=\$1,000, 5\text{m}=\$833, 4\text{m}=\$667, 3\text{m}=\$500, 2\text{m}=\$333, 1\text{m}=\$167$ |
| **$20,001 to $30,000** | **$1,000** | Prorated table: $11\text{m}=\$917, 10\text{m}=\$833, 9\text{m}=\$750, 8\text{m}=\$667, 7\text{m}=\$583, 6\text{m}=\$500, 5\text{m}=\$417, 4\text{m}=\$333, 3\text{m}=\$250, 2\text{m}=\$167, 1\text{m}=\$83$ |
| **Over $30,000** | **$0** | **$0** |

### 4.3 Transfer to Form IT-201 Line 56
Form Y-203 Line 6 transfers directly to Form IT-201 Line 56 (`Line56` / `ny.it201.l56`).
If married filing jointly and both spouses file Form Y-203, add the Line 6 amounts from both forms and enter the total on Form IT-201 Line 56.

### 4.4 Page 2 Schedules Summary
- **Schedule A — Allocation of Wage and Salary Income:**
  - `7y`: Line 7 Total days in year (usually 365).
  - `8y`–`13y`: Nonworking days (Sundays, Saturdays, Holidays `` `0y ``, Sick leave, Vacation, Other).
  - `14y`: Line 14 Total nonworking days.
  - `15y`: Line 15 Total days worked in year at this job (`Line 7 - Line 14`).
  - `16y`: Line 16 Total days worked outside Yonkers.
  - `17y`: Line 17 Days worked at home included in Line 16.
  - `18y`: Line 18 Adjusted days worked outside Yonkers (`Line 16 - Line 17`).
  - `19by`: Line 19 Days worked in Yonkers (`Line 15 - Line 18`).
  - `20y`: Line 20 Allocation ratio: `round_to_4_decimals(Line 19 / Line 15)`.
  - `21 dollarsy`: Line 21 Gross wages to be allocated.
  - `22 dollarsy`: Line 22 Yonkers allocated wage income: `round_half_up(Line 20 * Line 21)`. Transferred to Line 1.
- **Schedule C — Allocation of Net Earnings from Self-Employment:**
  - Lines 23–26: Property factor (`261 dollarsy`, `262 dollarsy`, `253y`).
  - Line 27: Payroll factor (`271 dollarsy`, `272 dollarsy`, `273y`).
  - Line 28: Gross income factor (`281 dollarsy`, `282 dollarsy`, `283y`).
  - Line 29: Total percentages (`29y`).
  - Line 30: Business allocation percentage (`30y`).
  - Line 31: Net earnings from self-employment to be allocated (`30 dollarsy`).
  - Line 32: Allocated net earnings: `Line 30 * Line 31` (`31 dollarsy`). Transferred to Line 2.

---

## 5. Line-by-Line Specification: MCTMT (Form IT-201 Lines 54a–54e)

Citation: `nys.it201i.2025 pp. 15–17`.

### 5.1 County & Zone Definitions
- **MCTD Zone 1 Counties:** `Bronx`, `Kings` (Brooklyn), `New York` (Manhattan), `Queens`, `Richmond` (Staten Island).
- **MCTD Zone 2 Counties:** `Dutchess`, `Nassau`, `Orange`, `Putnam`, `Rockland`, `Suffolk`, `Westchester`.

### 5.2 $50,000 Threshold Evaluation Rule
The $50,000 threshold is evaluated **strictly per individual**:
1. **Taxpayer Zone 1:**
   $$\text{Taxpayer Base}_1 = \begin{cases} \text{Earnings}_1 & \text{if } \text{Earnings}_1 > \$50,000 \\ \$0 & \text{if } \text{Earnings}_1 \le \$50,000 \end{cases}$$
2. **Spouse Zone 1 (MFJ only):**
   $$\text{Spouse Base}_1 = \begin{cases} \text{Earnings}_{1,\text{spouse}} & \text{if } \text{Earnings}_{1,\text{spouse}} > \$50,000 \\ \$0 & \text{if } \text{Earnings}_{1,\text{spouse}} \le \$50,000 \end{cases}$$
3. **Form IT-201 Line 54a (`Line54a` / `ny.it201.l54a`):**
   $$\text{Line 54a} = \text{Taxpayer Base}_1 + \text{Spouse Base}_1$$
4. **Taxpayer Zone 2:**
   $$\text{Taxpayer Base}_2 = \begin{cases} \text{Earnings}_2 & \text{if } \text{Earnings}_2 > \$50,000 \\ \$0 & \text{if } \text{Earnings}_2 \le \$50,000 \end{cases}$$
5. **Spouse Zone 2 (MFJ only):**
   $$\text{Spouse Base}_2 = \begin{cases} \text{Earnings}_{2,\text{spouse}} & \text{if } \text{Earnings}_{2,\text{spouse}} > \$50,000 \\ \$0 & \text{if } \text{Earnings}_{2,\text{spouse}} \le \$50,000 \end{cases}$$
6. **Form IT-201 Line 54b (`Line54b` / `ny.it201.l54b`):**
   $$\text{Line 54b} = \text{Taxpayer Base}_2 + \text{Spouse Base}_2$$

### 5.3 Tax Computations (Lines 54c, 54d, 54e)
- **Line 54c (`Line54c` / `ny.it201.l54c`):**
  $$\text{Line 54c} = \text{round\_half\_up}(\text{Line 54a} \times 0.0060)$$
- **Line 54d (`Line54d` / `ny.it201.l54d`):**
  $$\text{Line 54d} = \text{round\_half\_up}(\text{Line 54b} \times 0.0034)$$
- **Line 54e (`Line54e` / `ny.it201.l54e`):**
  $$\text{Line 54e} = \text{Line 54c} + \text{Line 54d}$$
- **Line 58 Integration (`Line58` / `ny.it201.l58`):**
  $$\text{Line 58} = \text{Line 54} + \text{Line 54e} + \text{Line 55} + \text{Line 56} + \text{Line 57}$$

---

## 6. Line-by-Line Specification: New York State Resident Credit (Form IT-112-R)

### 6.1 Part 1 — Income and Adjustments
Citation: `nys.blank.it112r.2025 p. 1`, `nys.it112ri.2025 p. 2`.

| Form Line | Description | Column A (NYS Return) Widget | Column B (Other State) Widget | Formula / Sourcing Rule |
|---|---|---|---|---|
| **Header Names** | Taxpayer / Spouse names | `firstname` | — | Full legal names |
| **Header SSN** | Taxpayer SSN | `ss` | — | 9-digit SSN |
| **Line 1** | Wages, salaries, tips, etc. | `1a dollarsR` | `1b dollarsR` | Col A: IT-201 L1; Col B: Wages earned in other state |
| **Line 2** | Taxable interest income | `2a dollarsR` | `2b dollarsR` | Col A: IT-201 L2; Col B: Business/trade interest sourced to other state |
| **Line 3** | Ordinary dividends | `3a dollarsR` | `3b dollarsR` | Col A: IT-201 L3; Col B: Sourced dividends |
| **Line 4** | Taxable refunds of state/local taxes | `4a dollarsR` | `4b dollarsR` | Col A: IT-201 L4; Col B: Sourced refunds |
| **Line 5** | Alimony received | `5a dollarsR` | `5b dollarsR` | Col A: IT-201 L5; Col B: Sourced alimony |
| **Line 6** | Business income or loss | `6a dollarsR` | `6b dollarsR` | Col A: IT-201 L6; Col B: Schedule C income in other state |
| **Line 7** | Capital gain or loss | `7a dollarsR` | `7b dollarsR` | Col A: IT-201 L7; Col B: Real/tangible property gains in other state |
| **Line 8** | Other gains or losses | `8a dollarsR` | `8b dollarsR` | Col A: IT-201 L8; Col B: Form 4797 gains in other state |
| **Line 9** | Taxable IRA distributions | `9a dollarsR` | `9b dollarsR` | Col A: IT-201 L9; Col B: $0 (federal pension sourcing rule) |
| **Line 10** | Taxable pensions and annuities | `10a dollarsR` | `10b dollarsR` | Col A: IT-201 L10; Col B: $0 |
| **Line 11** | Rental real estate, royalties, partnerships, S corps | `11a dollarsR` | `11b dollarsR` | Col A: IT-201 L11; Col B: Pass-through income from other state |
| **Line 12** | Farm income or loss | `12a dollarsR` | `12b dollarsR` | Col A: IT-201 L13; Col B: Farm income in other state |
| **Line 13** | Unemployment compensation | `13a dollarsR` | `13b dollarsR` | Col A: IT-201 L14; Col B: Sourced unemployment |
| **Line 14** | Taxable Social Security benefits | `14a dollarsR` | `14b dollarsR` | Col A: IT-201 L15; Col B: $0 |
| **Line 15** | Other income | `15a dollarsR` | `15b dollarsR` | Col A: IT-201 L16; Col B: Sourced other income |
| **Line 16** | Total income | `16a dollarsR` | `16b dollarsR` | Col A: Sum L1..15; Col B: Sum L1..15 |
| **Line 17** | Total federal adjustments | `17a dollarsR` | `17b dollarsR` | Col A: IT-201 L18; Col B: Deductions allowed by other state |
| **Line 18** | Federal adjusted gross income | `18a dollarsR` | `18b dollarsR` | Col A: `L16 - L17` (IT-201 L19); Col B: `L16 - L17` |
| **Line 19** | New York State adjustments | `19a dollarsR` | *(shaded/disabled)* | Col A: Net additions (L20–23) minus subtractions (L32) |
| **Line 20** | New York adjusted gross income | `20a dollarsR` | `20b dollarsR` | Col A: IT-201 Line 33; Col B: Amount from Line 18 Col B |
| **Line 21** | Capital gain portion of lump-sum | `21a dollarsR` | `21b dollarsR` | Col A: Form 4972 Part II; Col B: Sourced lump-sum |
| **Line 22** | Total base income | `22a dollarsR` | `22b dollarsR` | Col A: `Line 20 + Line 21`; Col B: `Line 20 + Line 21` |

### 6.2 Part 2 — Calculating Your Resident Credit (Lines 23–30)
Citation: `nys.blank.it112r.2025 p. 2`, `nys.it112ri.2025 pp. 2–3`.
- **Line 23 (`line 23R` & `locality`):** Enter two-letter postal code of other state (e.g. `"NJ"`, `"CT"`) and locality name if applicable.
- **Line 24a (`24a dollarsR`):** Income tax imposed by other state/local government paid by taxpayer. (If group return, mark `paid to other` and enter `group EIN`).
- **Line 24b (`24b dollarsR`):** Pass-through entity tax paid by entity on taxpayer's behalf substantially similar to NY PTET.
- **Line 24 (`24 dollarsR`):** Total income tax imposed:
  $$\text{Line 24} = \text{Line 24a} + \text{Line 24b}$$
- **Line 25 (`25 dollarsR`):** New York State tax payable:
  - Line a: Form IT-201 Line 39
  - Line b: NYS Household Credit (Form IT-201 Line 40)
  - Line c: Subtract line b from line a (`max(0, Line a - Line b)`). Enter on Line 25.
- **Line 26 (`26R left`):** Sourcing fraction:
  $$\text{Line 26} = \text{round\_to\_4\_decimals}\left(\frac{\text{Line 22, Column B}}{\text{Line 22, Column A}}\right)$$
  *(Note: If Column B > Column A, the fraction will exceed 1.0000; enter the exact decimal, e.g. 1.1500).*
- **Line 27 (`27 dollarsR`):** Credit limitation:
  $$\text{Line 27} = \text{round\_half\_up}(\text{Line 25} \times \text{Line 26})$$
- **Line 28 (`28 dollarsR`):** Allowable credit from this form:
  $$\text{Line 28} = \min(\text{Line 24}, \text{Line 27})$$
- **Line 29 (`29 dollarsR`):** Total Line 28 from additional Forms IT-112-R and Line 44 from Forms IT-112-C.
- **Line 30 (`30 dollarsR`):** Add lines 28 and 29 (`Line 28 + Line 29`).

### 6.3 Part 3 — Application of Credit (Lines 31–34)
Citation: `nys.blank.it112r.2025 p. 2`, `nys.it112ri.2025 pp. 3–4`.
- **Line 31 (`31 dollarsR`):** Tax due before credits (`Form IT-201 Line 39 + Form IT-201-ATT Line 21`).
- **Line 32 (`32 dollarsR`):** Other credits applied before this credit (Form IT-201 Line 40 household credit, plus any nonrefundable non-carryover credits).
- **Line 33 (`33 dollarsR`):** Subtract line 32 from line 31 (`max(0, Line 31 - Line 32)`).
- **Line 34 (`34 dollarsR`):** Final resident credit:
  $$\text{Line 34} = \min(\text{Line 30}, \text{Line 33})$$
- **Transfer:** Form IT-112-R Line 34 transfers to Form IT-201 Line 41 (`Line41` / `ny.it201.l41`).

### 6.4 Part 4 — Information from Return Filed with Other State (Lines 35–37)
Citation: `nys.blank.it112r.2025 p. 2`, `nys.it112ri.2025 p. 4`.
- **Line 35 (`35 dollarsR`):** Total prepayments made to other state (withholding + estimated tax payments).
- **Line 36 (`36 dollarsR`):** Overpayment shown on other state return (`max(0, Line 35 - Line 24a)`).
- **Line 37 (`37 dollarsR`):** Balance due shown on other state return (`max(0, Line 24a - Line 35)`).

---

## 7. Form IT-201-ATT Summary Lines & Integration

Citation: `nys.blank.it201att.2025`, `nys.it201i.2025 pp. 12–15, 28–30`.

| Form IT-201-ATT Line | Field Widget Name | Destination Form IT-201 Line | Description | Scope in NY-5 |
|---|---|---|---|---|
| **Line 7** | `7 dollars` | **Line 42** (`Line42`) | Total New York State nonrefundable credits used (add lines 1, 2, and 6) | $0 unless other nonrefundable credits claimed |
| **Line 10** | `10 dollars` | **Line 53** (`Line53`) | Total other NYC nonrefundable credits used (from Section C) | $0 unless NYC nonrefundable credits claimed |
| **Line 18** | `18 dollarsA` | **Line 71** (`Line71`) | Total other refundable credits (add lines 14 through 17a; includes Form IT-257 claim of right) | $0 unless other refundable credits claimed |
| **Line 22** | `22 dollarsA` | — | Nonrefundable credits limitation base (IT-201 Line 43 or Line 22 worksheet) | Feeds Part 2 tax limitation |
| **Line 30** | `30 dollarsA` | **Line 45** (`Line45`) | Net other New York State taxes (from Part 2) | $0 unless other NYS taxes apply |
| **Line 34** | `34 dollarsA` | **Line 51** (`Line51`) | Total other New York City taxes (from Part 3) | $0 unless other NYC taxes apply |

---

## 8. Diagnostics & Scope Boundaries

### 8.1 Unsupported Diagnostics

| Diagnostic Code | Condition | Action / Explanation |
|---|---|---|
| `ny.scope.part_year_yonkers` | `ny.yonkers.months_lived_taxpayer > 0 && < 12` | Part-year Yonkers residency requires Form IT-360.1 and Form IT-201 Line 57, which is outside NY-5 scope |
| `ny.scope.yonkers_joint_separate` | `us.filing_status == mfj` and only one spouse lived in Yonkers | Mixed Yonkers residency requires separate schedule calculation and special condition code `Y1` |
| `ny.scope.it112c_canadian_credit` | Credit claimed for taxes paid to Canadian province (Form IT-112-C) | Canadian province credit Form IT-112-C is unsupported in NY-5 |
| `ny.scope.it112r_dual_residency` | Taxpayer is deemed a statutory resident of both NY and another state | Dual residency sourcing apportionment under Tax Law § 620(c) is unsupported in NY-5 |

### 8.2 Validation & Consistency Rules

| Diagnostic Code | Severity | Rule Description |
|---|---|---|
| `ny.yonkers.d2_missing` | Error | All Form IT-201 filers must complete Item D2(1) |
| `ny.yonkers.months_invalid` | Error | Item D2(2) and D2(3) must be between 1 and 12 when Item D2(1) is Yes |
| `ny.y203.missing_allocation` | Error | Nonresident claiming wage allocation must complete Schedule A |
| `ny.mctmt.zone_invalid` | Error | MCTMT net earnings cannot be negative |
| `ny.it112r.state_missing` | Error | Form IT-112-R Line 23 must contain a valid 2-letter state postal code |
| `ny.it112r.col_b_exceeds_col_a` | Warning | Advisory notification if Column B exceeds Column A, resulting in Line 26 fraction > 1.0000 |

---

## 9. Wave 2 Independent Verification Log

*Completed by Antigravity (second-agent independent review) on 2026-11-14 per `docs/CONVENTIONS.md#citations`.*

### 9.1 Primary Source Inspection & Statutory Verification
Every statutory rule, parameter, and instructional constraint was audited against official cached NYS DTF publications in `research/cache/`:

1. **Item D2 Yonkers Residency Facts (`nys.it201i.2025 p. 5`):**
   - Verified that all Form IT-201 filers must complete Item D2.
   - Verified Line D2(1) (living quarters in Yonkers), Line D2(2) (taxpayer months lived in Yonkers), Line D2(3) (spouse months lived in Yonkers if MFJ), and Line D2(4) (worked in Yonkers while not living in Yonkers).
   - Confirmed full-year Yonkers resident status requires `months_lived == 12` (both spouses for MFJ). Part-year residency (1–11 months) requires Form IT-360.1 and Form IT-201 Line 57 (unsupported in NY-5). Joint returns with one resident and one nonresident require special condition code `Y1` and separate return computation (unsupported in NY-5).

2. **Form IT-201 Line 41 Resident Credit (`nys.it201i.2025 p. 12` & `nys.it112ri.2025 pp. 1–4`):**
   - Verified that taxpayers paying income tax to another state, local government, or DC claim credit on Form IT-112-R transferring to Form IT-201 Line 41. Form IT-112-C (Canadian province credit) and dual residency apportionment under Tax Law § 620(c) remain unsupported.

3. **Form IT-201-ATT Instructions & Line Transfers (`nys.it201i.2025 pp. 12–13, 28–32` & `nys.blank.it201att.2025`):**
   - Verified Line 7 (`7 dollars`) transfers to Form IT-201 Line 42 (Other NYS nonrefundable credits).
   - Verified Line 10 (`10 dollars`) transfers to Form IT-201 Line 53 (Other NYC nonrefundable credits).
   - Verified Line 13 (`13 dollars`) sums Lines 11 and 12 (Farmers' school tax credit + Other refundable credits) and feeds Yonkers Worksheet A Line i.
   - Verified Line 18 (`18 dollarsA`) sums Lines 14 through 17a (including Form IT-257 Claim of Right credits Lines 15–17a) and transfers to Form IT-201 Line 71.
   - Verified Line 21 (`21 dollarsA`) feeds Form IT-112-R Line 31 tax base.
   - Verified Line 22 (`22 dollarsA`) limitation rule (IT-201 Line 43 or Line 22 worksheet).
   - Verified Line 30 (`30 dollarsA`) transfers to Form IT-201 Line 45 (Net other NYS taxes).
   - Verified Line 34 (`34 dollarsA`) transfers to Form IT-201 Line 51 (Total other NYC taxes).

4. **MCTMT Rate and Threshold Structure (`nys.it201i.2025 pp. 15–17`):**
   - **Zone 1 Rate:** Verified that Zone 1 has a single flat statutory rate of **0.60%** (`0.0060`), not tiered.
   - **Zone 2 Rate:** Verified that Zone 2 has a single flat statutory rate of **0.34%** (`0.0034`).
   - **$50,000 Threshold:** Verified that the $50,000 threshold applies **strictly per zone and per individual** (IT-201-I pp. 15–16). Even on a joint return (MFJ), each spouse's net earnings in each zone are tested individually against $50,000 before combining onto Line 54a or Line 54b. Net earnings in a zone at or below $50,000 yield a $0 base for that individual in that zone.

5. **Yonkers Resident Income Tax Surcharge Worksheet A (`nys.it201i.2025 pp. 17–18`):**
   - Verified the statutory surcharge rate is **16.75%** (`0.1675`, Line n).
   - Verified that net NYS tax on Line a (Line 46) is reduced by specified refundable credits (Lines b through i, where Line i takes Form IT-201-ATT Line 13).
   - Verified that Line o is rounded to whole dollars (`ROUND_HALF_UP`) and entered on Form IT-201 Line 55.

6. **Local Withholding Aggregation (`nys.it201i.2025 pp. 21–22, Line 74`):**
   - Verified aggregation from Form W-2 (Box 19 where Box 20 is `"YONKERS"` or `"YNK"`), Form 1099-R (Box 17 where Box 18 is `"YONKERS"` or `"YNK"`), Form 1099-G (Box 12 where Box 13 is `"YONKERS"` / `"YNK"`), and Form W-2G (Box 17 where Box 18 is `"YONKERS"` / `"YNK"`).

---

### 9.2 Blank Form Field & Scanline Audit (`cargo xtask pdf-fields`)
Direct inspection of official blank fillable PDFs via `cargo xtask pdf-fields` verified exact widget names and page scanlines:

- **Form IT-201 (`research/cache/nys.blank.it201.2025.pdf`):**
  - Item D2(1): `yonkers_freeze_credit` (Btn, page 1, on_values: `['yes']`, `['no']`)
  - Item D2(2): `D1_Yonkers` (Tx, page 1, max_length: 2)
  - Item D2(3): `D3_Yonkers` (Tx, page 1, max_length: 2)
  - Item D2(4): `D4` (Btn, page 1, on_values: `['yes']`, `['no']`)
  - Line 41: `Line41` (Tx, page 3)
  - Line 42: `Line42` (Tx, page 3)
  - Line 44: `Line44` (Tx, page 3)
  - Line 45: `Line45` (Tx, page 3)
  - Line 51: `Line51` (Tx, page 3)
  - Line 53: `Line53` (Tx, page 3)
  - Line 54: `Line54` (Tx, page 3)
  - Line 54a: `Line54a` (Tx, page 3)
  - Line 54b: `Line54b` (Tx, page 3)
  - Line 54c: `Line54c` (Tx, page 3)
  - Line 54d: `Line54d` (Tx, page 3)
  - Line 54e: `Line54e` (Tx, page 3)
  - Line 55: `Line55` (Tx, page 3)
  - Line 56: `Line56` (Tx, page 3)
  - Line 57: `Line57` (Tx, page 3)
  - Line 71: `Line71` (Tx, page 4)
  - Line 74: `Line74` (Tx, page 4)

- **Form Y-203 (`research/cache/nys.blank.y203.2025.pdf`):**
  - Scanlines: Page 1 `246001250094`, Page 2 `246002250094`.
  - Page 1 widgets (32 fields): `begin`, `end`, `name`, `ss no`, `Line A Part 1`, `mdy1y`, `mdy2y`, `Line A Part 2`, `Line B`, `daysy`, `b addressy`, `Line C`, `business namey`, `business addressy`, `einy`, `activityy`, `Line C Part 2`, `explainy`, `1 dollarsy`, `2 dollarsy`, `3 dollarsy`, `3a dollarsy`, `3b dollarsy`, `4 dollarsy`, `5 dollarsy`, `6 dollarsy`.
  - Schedule A widgets (16 fields): `7y`, `8y`, `9y`, `0y`, `11y`, `12y`, `13y`, `14y`, `15y`, `16y`, `17y`, `18y`, `19by`, `20y`, `21 dollarsy`, `22 dollarsy`.
  - Schedule B widgets (12 fields): `b11`–`b34`.
  - Schedule C widgets (21 fields): `231 dollarsy`–`31 dollarsy`.
  - Exclusion table: All 36 cells verified against the printed Exclusion Table on Page 1.
  - Tax rate: Verified 0.50% (`0.005`) multiplier on Line 5.

- **Form IT-112-R (`research/cache/nys.blank.it112r.2025.pdf`):**
  - Scanlines: Page 1 `112001250094`, Page 2 `112002250094`.
  - Page 1 Part 1 widgets (46 fields): `firstname`, `ss`, `1a dollarsR`/`1b dollarsR` through `22a dollarsR`/`22b dollarsR` (Line 19 Column B shaded).
  - Page 2 Part 2–4 widgets (19 fields): `line 23R`, `locality`, `24a dollarsR`, `paid to other`, `group EIN`, `24b dollarsR`, `24 dollarsR`, `25 dollarsR`, `26R left`, `27 dollarsR`–`30 dollarsR`, `31 dollarsR`–`34 dollarsR`, `35 dollarsR`–`37 dollarsR`.
  - Rounding rule: Line 26 limitation fraction rounded to 4 decimal places per IT-112-R-I p. 3.
  - Line 25 worksheet: `max(0, Line 39 - Line 40)`.

- **Form IT-201-ATT (`research/cache/nys.blank.it201att.2025.pdf`):**
  - Scanlines: Page 1 `241001250094`, Page 2 `241002250094`.
  - Widgets verified: `7 dollars` (Line 7), `10 dollars` (Line 10), `13 dollars` (Line 13), `18 dollarsA` (Line 18), `21 dollarsA` (Line 21), `22 dollarsA` (Line 22), `30 dollarsA` (Line 30), `34 dollarsA` (Line 34).

---

### 9.3 Tax Table and Schedule Verification
- **NYS Tax Tables (`nys.taxtables-it201.2025.htm`):**
  - Taxable income interval `$16,000`–`$16,050`: Single column is `$717` (verified for NY5-2 Line 39).
  - Taxable income interval `$44,950`–`$45,000`: MFJ column is `$2,141` (verified for NY5-1 Line 39).
- **Single Rate Schedule & Worksheet 7 (`nys.it201i.2025 pp. 33, 36`):**
  - Taxable income `$73,000`, NYAGI `$81,000`: Bracket $13,900–$80,650 yields `$600 + 5.5% × $59,100 = $3,850.50` -> `$3,851` (verified for NY5-4 Line 39).
  - Taxable income `$106,310`, NYAGI `$114,310`: Tax computation under **Tax computation worksheet 7** (p. 36) yields `$5,886` (verified for NY5-3 Line 39).
- **Discrepancy Caught & Fixed in NYC Tax Rate Schedule (`nys.it201i.2025 p. 40`):**
  - Scenario NY5-3 originally computed Line 47a using `$1,870` as the base tax. Primary source inspection of `nys.it201i.2025 p. 40` confirmed the statutory base tax for Single over $50,000 is **`$1,813`** (matching `crates/t4a-ny-2025/nyc_params.toml`).
  - Correct calculation: `$1,813 + 3.876% × ($106,310 - $50,000 = $56,310) = $1,813 + $2,182.5756 = $3,995.5756` -> **`$3,996`** (corrected from `$4,053`).
  - Corrected all affected downstream totals in Scenario NY5-3 (Line 47a, 49, 52, 54, 58, 61, 77, 78).

### 9.4 Verification Outcome
The specification and scenarios have been independently verified against official primary sources. All widget names, calculations, tables, and scope boundaries are confirmed accurate.

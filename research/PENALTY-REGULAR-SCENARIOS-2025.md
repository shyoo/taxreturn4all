# Regular-Method Underpayment Penalty Scenarios (IT-2105.9 Part 3 & Form 2210 Part III) — Tax Year 2025

| | |
|---|---|
| Form Families | `it2105_9` (Part 3 Regular Method on `it201` & `it203`); `f2210` (Part III Regular Method Section A & Section B on `f1040`) |
| Scenarios | `PR1`, `PR2`, `PR3`, `PR4` (including boundary checks `PR4-B1`–`PR4-B3`) |
| Author | Track B Spec Author, 2026-11-20 |
| Verifier | Track B Spec Verifier (Wave 2, 2026-11-19) |
| Status | Verified Primary-Source Answer Keys (Wave 2 Independent Verification Complete) |

## Independence Statement

These four scenarios (`PR1` through `PR4`) are independent, hand-derived answer keys for New York State (Form IT-2105.9 Part 3) and Federal (Form 2210 Part III) Regular Method underpayment penalty calculations for tax year 2025. They were derived **solely and directly** from official NYS Department of Taxation and Finance and IRS primary sources cached in `research/cache/`, using exact integer/rational arithmetic (zero floats) and the rounding/truncation rules stated in [`it2105_9-regular.md`](specs/2025/ny/it2105_9-regular.md) and [`f2210-regular.md`](specs/2025/us/f2210-regular.md). **No tax engine output was used** in creating these scenarios. All taxpayer names, addresses, identification numbers, and employers are entirely synthetic.

---

## Registered Primary Sources

- **`nys.blank.it2105-9.2025`**: *2025 Form IT-2105.9, Underpayment of Estimated Income Tax by Individuals and Fiduciaries* (2 pages).
- **`nys.it2105-9i.2025`**: *Instructions for Form IT-2105.9 (2025)* (8 pages).
- **`nys.blank.it201.2025`** & **`nys.it201i.2025`**: *2025 Form IT-201 and Instructions*.
- **`nys.blank.it203.2025`** & **`nys.it203i.2025`**: *2025 Form IT-203 and Instructions*.
- **`irs.blank.f2210.2025`**, **`irs.f2210.2025`**, & **`irs.i2210.2025`**: *2025 Form 2210 and Instructions* (11 pages).
- **`irs.i1040gi.2025`**: *2025 Instructions for Form 1040*.

---

## Scenario PR1: NY Form IT-2105.9 Part 3 (Form IT-201 Resident) — Uneven/Late Payments & Overpayment Carryforward

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer & Residency:** Synthetic filer (`Jordan Mercer`), Single (`Item A = 1`), full-year NYS resident living in Albany, NY (nonresident of NYC and Yonkers, no MCTMT), standard deduction `$8,000`, `0` dependents.
- **Income & Base NYS Tax (`Form IT-201`):**
  - Form W-2 (`Synthetic Hudson Valley Corp`): Box 1 Wages = **`$40,000`**; Box 15 `NY`; Box 17 NYS tax withheld = **`$1,200`** (`$300` per quarter under default equal-quarter allocation).
  - Form 1099-INT (`Synthetic Mohawk Bank`): Box 1 Taxable interest = **`$60,000`**.
  - Federal / NYS AGI (`IT-201 Line 19 / Line 33`): `$40,000 + $60,000 = $100,000` (`<= $107,650`, so NYS Tax Rate Schedule applies directly without Tax Computation Worksheet 7 recapture).
  - NYS Standard Deduction (`IT-201 Line 34`): `$8,000`.
  - NYS Taxable Income (`IT-201 Line 37 / Line 38`): `$100,000 - $8,000 = $92,000` (`>= $65,000`).
  - NYS Tax (`IT-201 Line 39 / Line 46`): Rate Schedule for Single (`over $80,650`, base `$4,271` + `6.00%`):
    $$\$4,271 + 0.06 \times (\$92,000 - \$80,650) = \$4,271 + \$681 = \$4,952 \quad (\text{IT-201-I p. 33})$$
  - Household Credit (`Line 40`) = `$0` (`$100,000 > $28,000`); NYC/Yonkers/MCTMT (`Line 58`) = `$0`; Sales/Use Tax (`Line 59`) = `$0`; Voluntary Contributions (`Line 60`) = `$0`; Total Taxes (`Line 61 / Line 62`) = **`$4,952`**; Refundable Credits (`Lines 63–71`) = `$0`.
- **Prior-Year (2024) Facts (`IT-2105.9 Line 16`):**
  - Full 12-month 2024 NYS resident return filed; 2024 NYAGI = `$85,000` (`<= $150,000` → `100%` safe harbor); 2024 net NYS tax = **`$4,000`**.
- **2025 Estimated Tax Payments & Return Filing:**
  - `2025-04-15`: **`$200`** (Period A)
  - `2025-05-06`: **`$1,500`** (Period B — 21 days after `4/15/25`)
  - Period C (`6/16/25–9/15/25`): **`$0`** estimated payment
  - `2025-11-10`: **`$250`** (Period D — 56 days after `9/15/25`)
  - `2026-01-10`: **`$500`** (Period D — crosses `12/31/25` into 2026)
  - Total estimated payments = `$200 + $1,500 + $250 + $500 = $2,450` (`IT-201 Line 75`).
  - Total payments (`IT-201 Line 76`) = `$1,200 + $2,450 = $3,650`.
  - Return filed and remaining tax balance (`$4,952 - $3,650 = $1,302`) paid on **`2026-04-15`**.
  - Short Method (`Part 2`) is **ineligible** because estimated payments were unequal and late (`nys.it2105-9i.2025` p. 2); Part 3 Regular Method is required.

### 2. Form IT-2105.9 Part 1 & Part 3 Line-by-Line Derivation

#### Part 1 — Required Annual Payment
| Line | Description | Amount | Derivation | Citation |
|---|---|---:|---|---|
| `ny.it2105_9.l1` | Total 2025 tax | `$4,952` | `Line 61 ($4,952) - Line 59 ($0) - Line 60 ($0)` | `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.l11` | Refundable credits | `$0` | Lines 2–10 all `$0` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l12` | Current year tax | `$4,952` | `$4,952 - $0` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l13` | 90% current year | `$4,457` | `round($4,952 × 0.90) = round($4,456.80)` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l14` | Taxes withheld | `$1,200` | `IT-201 Line 72` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l15` | Tax less withholding | `$3,752` | `$4,952 - $1,200 >= $300` (continue) | `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.l16` | 2024 tax (100%) | `$4,000` | `2024 NYAGI $85,000 <= $150,000` → `100% × $4,000` | `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.l17` | Required annual payment | `$4,000` | `min($4,457, $4,000)` (`l14 $1,200 < l17`) | `nys.blank.it2105-9.2025` p. 1 |

#### Part 3, Schedule A — Computing Your Underpayment (Lines 25–29)
| Line | A (`4/15/25`) | B (`6/15/25`) | C (`9/15/25`) | D (`1/15/26`) | Derivation |
|---|---:|---:|---:|---:|---|
| `l25` Required installment | `$1,000` | `$1,000` | `$1,000` | `$1,000` | `$4,000 ÷ 4` (`nys.it2105-9i.2025` p. 3) |
| `l26` ES paid + WH (`$300`/qtr) | `$500` | `$1,800` | `$300` | `$1,050` | A: `300+200`; B: `300+1500`; C: `300+0`; D: `300+250+500` |
| `l27` Prior period over/(under) | — | `($500)` | `+$300` | `($400)` | Carried from prior column `l29` |
| `l28` Net available (`l26 ± l27`) | `$500` | `$1,300` | `$600` | `$650` | A: `500`; B: `1800-500`; C: `300+300`; D: `1050-400` |
| `l29` Underpayment | **`$500`** | `$0` | **`$400`** | **`$350`** | `max(0, l25 - l28)` |
| `l29` Overpayment | `$0` | **`$300`** | `$0` | `$0` | `max(0, l28 - l25)` (`+$300` carried to Col C `l27`) |

#### Part 3, Schedule B — Computing the Penalty (Lines 30–39)
Payments in Tables 1–4 (`nys.it2105-9i.2025` p. 3):
- **Table 1 (`4/16/25–6/15/25`):** `05/06/25` `$1,500` ES; `06/15/25` `$300` WH.
- **Table 2 (`6/16/25–9/15/25`):** `09/15/25` `$300` WH.
- **Table 3 (`9/16/25–1/15/26`):** `11/10/25` `$250` ES; `01/10/26` `$500` ES; `01/15/26` `$300` WH.
- **Table 4 (`1/16/26–4/15/26`):** `04/15/26` `$1,302` return balance due.

Period-by-period exact computation (`9.5%`, two-step 4-dec / 5-dec truncation per `IT-2105.9-I p. 3` Note):
1. **Period 1 (`4/15/25–6/15/25`), `l30.a = $500`:**
   - Paid in full on `05/06/25` (`21` days from `4/15/25`; `$500` of `$1,500` applied).
   - `21 ÷ 365 = .0575` (4-dec trunc) `× 9.5% = .00546` (5-dec trunc) (`Rate::new(546, 100_000)`).
   - `l31 = .00546`; `$500 × .00546 = $2.73` → **`l32 = $3`**.
2. **Period 2 (`6/15/25–9/15/25`), `l30.b = $0`:**
   - **`l34 = $0`**.
3. **Period 3 (`9/15/25–1/15/26`), `l30.c = $400`:**
   - **Slice 1 (`$250` paid `11/10/25`):** `15 (Sep) + 31 (Oct) + 10 (Nov) = 56` days from `9/15/25`.
     - `56 ÷ 365 = .1534` `× 9.5% = .01457` (`Rate::new(1457, 100_000)`).
     - `$250 × .01457 = $3.6425 → $3.64`.
   - **Slice 2 (`$150` remaining paid `01/10/26`):** crosses `12/31/25` per `l35` split (`nys.blank.it2105-9.2025` p. 2):
     - `9/15/25–12/31/25`: `107` days → `107 ÷ 365 = .2931` `× 9.5% = .02784`.
     - `1/1/26–1/10/26`: `10` days → `10 ÷ 365 = .0273` `× 9.5% = .00259`.
     - Combined factor `l35` slice 2 = `.02784 + .00259 = .03043` (`Rate::new(3043, 100_000)`).
     - `$150 × .03043 = $4.5645 → $4.56`.
   - Sum = `$3.64 + $4.56 = $8.20` → **`l36 = $8`**.
4. **Period 4 (`1/15/26–4/15/26`), `l30.d = $350`:**
   - Paid on `04/15/26` (full `90` days).
   - `90 ÷ 365 = .2465` `× 9.5% = .02341` (`Rate::new(2341, 100_000)`, printed `l37 = .02341`).
   - `$350 × .02341 = $8.1935 → $8.19` → **`l38 = $8`**.
5. **Total Penalty (`ny.it2105_9.l39`):** `$3 + $0 + $8 + $8 =` **`$19`**.
   - Transfers to **`ny.it201.l81 = $19`** (`IT-201 Line 80` total amount owed = `$1,302 + $19 = $1,321`).

---

## Scenario PR2: NY Form IT-2105.9 Part 3 on Form IT-203 Nonresident — Actual-Date Withholding Election & Full Payment Before Apr 15, 2026

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer & Residency:** Synthetic filer (`Elena Rostova`), Single (`Item A = 1`), full-year nonresident of NYS living in Hoboken, NJ (nonresident of NYC and Yonkers, no MCTMT), standard deduction `$8,000`, `0` dependents.
- **Income & Base NYS Tax (`Form IT-203`):**
  - Form W-2 (`Synthetic Tri-State Consulting Inc`): Box 1 Federal wages = **`$100,000`**; Box 15 `NY`; Box 16 NYS wages = **`$75,000`** (`75%` NY source); Box 17 NYS tax withheld = **`$2,400`**.
  - `IT-203 Line 31` Federal column = `$100,000`; NYS column = `$75,000`.
  - Standard deduction (`IT-203 Line 33`) = `$8,000`; `Line 34` = `$92,000`; NYS Taxable income (`Line 36 / Line 37`) = `$92,000`.
  - Base NYS tax (`Line 38`) = `$4,271 + 6.00% × ($92,000 - $80,650) = $4,952` (`IT-203-I` Rate Schedule).
  - Household credit (`Line 39`) = `$0`; Line 44 = `$4,952`.
  - Income percentage (`Line 45`) = `$75,000 ÷ $100,000 =` **`0.7500`**.
  - Allocated NYS tax (`Line 46 / Line 50 / Line 58`) = `round($4,952 × 0.7500) =` **`$3,714`**.
- **Prior-Year (2024) Facts (`IT-2105.9 Line 16`):**
  - Full 12-month 2024 NYS Form IT-203 nonresident return with NY source income; 2024 NYAGI = `$80,000` (`<= $150,000` → `100%`); 2024 net NYS tax = **`$3,200`**.
- **Actual-Date Withholding Election (`ny.it2105_9.actual_withholding_dates = true`):**
  - Taxpayer proves via payroll records that the `$2,400` NYS withholding occurred unevenly (`IT-2105.9-I p. 1`):
    - `2025-03-31`: **`$1,000`** (Period A)
    - `2025-05-20`: **`$600`** (Period B)
    - `2025-08-15`: **`$400`** (Period C)
    - `2025-12-01`: **`$400`** (Period D)
    - Sum = `$2,400 == ny.it2105_9.l14` (`IT-203 Line 62`).
- **Estimated Payments & Early Return Payment (`2026-03-16`):**
  - Estimated payments = `$0` (`IT-203 Line 65 = $0`).
  - Taxpayer files Form IT-203 and pays the full balance due (`$3,714 - $2,400 = $1,314`, plus penalty) on **`2026-03-16`** (30 days before April 15, 2026!).

### 2. Form IT-2105.9 Part 1 & Part 3 Line-by-Line Derivation

#### Part 1 — Required Annual Payment
| Line | Description | Amount | Derivation | Citation |
|---|---|---:|---|---|
| `ny.it2105_9.l1` | Total 2025 tax | `$3,714` | `IT-203 Line 58 ($3,714) - Line 56 ($0) - Line 57 ($0)` | `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.l12` | Current year tax | `$3,714` | `$3,714 - $0` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l13` | 90% current year | `$3,343` | `round($3,714 × 0.90) = round($3,342.60)` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l14` | Taxes withheld | `$2,400` | `IT-203 Line 62` | `nys.blank.it2105-9.2025` p. 1 |
| `ny.it2105_9.l15` | Tax less withholding | `$1,314` | `$3,714 - $2,400 >= $300` (continue) | `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.l16` | 2024 tax (100%) | `$3,200` | `100% × $3,200` | `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.l17` | Required annual payment | `$3,200` | `min($3,343, $3,200)` (`l14 $2,400 < l17`) | `nys.blank.it2105-9.2025` p. 1 |

#### Part 3, Schedule A — Computing Your Underpayment (Actual-Date Withholding)
| Line | A (`4/15/25`) | B (`6/15/25`) | C (`9/15/25`) | D (`1/15/26`) | Derivation |
|---|---:|---:|---:|---:|---|
| `l25` Required installment | `$800` | `$800` | `$800` | `$800` | `$3,200 ÷ 4` |
| `l26` Actual-date WH | `$1,000` | `$600` | `$400` | `$400` | Actual withholding dates (`3/31`, `5/20`, `8/15`, `12/1`) |
| `l27` Prior period over/(under) | — | `+$200` | `$0` | `($400)` | Carried from prior column `l29` |
| `l28` Net available (`l26 ± l27`) | `$1,000` | `$800` | `$400` | `$0` | A: `1000`; B: `600+200`; C: `400+0`; D: `400-400` |
| `l29` Underpayment | `$0` | `$0` | **`$400`** | **`$800`** | `max(0, l25 - l28)` |
| `l29` Overpayment | **`$200`** | `$0` | `$0` | `$0` | `max(0, l28 - l25)` |

*(Note: Under default equal-quarter withholding of `$600`/quarter, the taxpayer would have had underpayments in all four columns: `$200`, `$400`, `$600`, `$800`. Proving actual withholding dates eliminates Q1 and Q2 penalties.)*

#### Part 3, Schedule B — Computing the Penalty (Lines 30–39)
Tables 1–4 (`nys.it2105-9i.2025` p. 3):
- **Table 1 (`4/16/25–6/15/25`):** `05/20/25` `$600` WH (`l30.a = $0` → skipped).
- **Table 2 (`6/16/25–9/15/25`):** `08/15/25` `$400` WH (`l30.b = $0` → skipped).
- **Table 3 (`9/16/25–1/15/26`):** `12/01/25` `$400` WH (`l30.c = $400`).
- **Table 4 (`1/16/26–4/15/26`):** `03/16/26` `$1,314` return balance paid (`l30.d = $800`).

1. **Periods 1 & 2:** `l30.a = $0`, `l30.b = $0` → **`l32 = $0`**, **`l34 = $0`**.
2. **Period 3 (`9/15/25–1/15/26`), `l30.c = $400`:**
   - Satisfied on `2025-12-01` by `$400` actual-date withholding in Table 3 (`15 (Sep) + 31 (Oct) + 30 (Nov) + 1 (Dec) = 77` days from `9/15/25`).
   - `77 ÷ 365 = .2109` (4-dec trunc) `× 9.5% = .02003` (5-dec trunc) (`Rate::new(2003, 100_000)`).
   - `l35 = .02003`; `$400 × .02003 = $8.012 → $8.01` → **`l36 = $8`**.
3. **Period 4 (`1/15/26–4/15/26`), `l30.d = $800`:**
   - Satisfied in full on **`2026-03-16`** when Form IT-203 was filed and `$1,314` tax balance paid (`16 (Jan) + 28 (Feb) + 16 (Mar) = 60` days from `1/15/26`, Table 4 Rule 2).
   - `60 ÷ 365 = .1643` (4-dec trunc) `× 9.5% = .01560` (5-dec trunc) (`Rate::new(1560, 100_000)`).
   - `l37 = .01560`; `$800 × .01560 = $12.48` → **`l38 = $12`**.
4. **Total Penalty (`ny.it2105_9.l39`):** `$0 + $0 + $8 + $12 =` **`$20`**.
   - Transfers to **`ny.it203.l71 = $20`** (`IT-203 Line 70` total amount owed = `$1,314 + $20 = $1,334`).

---

## Scenario PR3: Federal Form 2210 Part III Regular Method — Uneven Quarterly Estimated Payments & Multi-Rate-Period Day Counts

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer & Filing Status:** Synthetic filer (`Taylor Brooks`), Single, standard deduction `$15,750`, under age 65, not blind, no dependents.
- **Income & Base Form 1040 Tax:**
  - Schedule C net profit (`us.schc.0.l31`): **`$160,000`** (`$0` W-2 wages, `$0` federal withholding).
  - Schedule SE (`f1040sse`):
    - Net earnings from SE = `round($160,000 × 92.35%) = $147,760` (`<= $176,100` SS wage base; `<= $200,000` Additional Medicare threshold).
    - SS tax = `round($147,760 × 12.4%) = round($18,322.24) = $18,322`; Medicare tax = `round($147,760 × 2.9%) = round($4,285.04) = $4,285`.
    - Total SE tax (`Schedule 2 Line 4` / `us.f2210.l2`) = **`$22,607`**.
    - Deductible 1/2 SE tax (`Schedule 1 Line 15`) = `round($22,607 ÷ 2) = round($11,303.50) = $11,304`.
  - Form 1040 AGI (`Line 11b`): `$160,000 - $11,304 = $148,696`.
  - Standard deduction (`Line 12e`): `$15,750` → Taxable income before QBI = `$132,946`.
  - QBI deduction (`Form 8995` / `Line 13a`): `min(20% × $148,696, 20% × $132,946) = round($26,589.20) = $26,589`.
  - Form 1040 Taxable Income (`Line 15`): `$132,946 - $26,589 = $106,357` (`>= $100,000`, Tax Computation Worksheet applies).
  - Regular Income Tax (`Line 16` / `Line 22` / `us.f2210.l1`):
    - `10% × $11,925 ($1,192.50) + 12% × $36,550 ($4,386.00) + 22% × $54,875 ($12,072.50) + 24% × ($106,357 - $103,350 = $3,007) ($721.68) = $18,372.68 →` **`$18,373`**.
  - Total Tax (`Form 1040 Line 24`): `$18,373 + $22,607 =` **`$40,980`**.
- **Prior-Year (2024) Facts (`f2210 Line 8`):**
  - Full 12-month 2024 return filed as Single; 2024 AGI = `$120,000` (`<= $150,000` → `100%` safe harbor); 2024 total tax = **`$16,000`**.
- **Uneven 2025 Estimated Payments & Return Payment (`us.f2210.compute_regular_penalty = true`):**
  - `2025-04-15`: **`$1,000`**
  - `2025-06-13`: **`$2,000`** (`59` days after `4/15/25`, timely for Col `(b)`)
  - `2025-10-10`: **`$5,000`** (late for Col `(c)`, falls in Col `(d)` window)
  - `2026-01-15`: **`$4,000`** (Col `(d)` window)
  - Total estimated payments (`Form 1040 Line 26 / Line 33`) = **`$12,000`**.
  - Return filed and balance due (`$40,980 - $12,000 = $28,980` tax + penalty) paid on **`2026-04-15`**. No Part II boxes apply.

### 2. Form 2210 Part I & Part III Line-by-Line Derivation

#### Part I — Required Annual Payment
| Line | Description | Amount | Derivation | Citation |
|---|---|---:|---|---|
| `us.f2210.l1` | 2025 tax after credits | `$18,373` | `Form 1040 Line 22` | `irs.f2210.2025` p. 1, Line 1 |
| `us.f2210.l2` | Other taxes (SE tax) | `$22,607` | `Schedule 2 Line 4` | `irs.i2210.2025` p. 2, Line 2 |
| `us.f2210.l3` | Refundable credits | `$0` | None | `irs.i2210.2025` p. 3, Line 3 |
| `us.f2210.l4` | Current year tax | `$40,980` | `$18,373 + $22,607` (`>= $1,000`) | `irs.f2210.2025` p. 1, Line 4 |
| `us.f2210.l5` | 90% current year | `$36,882` | `$40,980 × 0.90` | `irs.f2210.2025` p. 1, Line 5 |
| `us.f2210.l6` | Withholding taxes | `$0` | `Form 1040 Line 25d` | `irs.f2210.2025` p. 1, Line 6 |
| `us.f2210.l7` | Tax less withholding | `$40,980` | `$40,980 - $0 >= $1,000` | `irs.f2210.2025` p. 1, Line 7 |
| `us.f2210.l8` | Prior year (100%) | `$16,000` | `2024 AGI $120,000 <= $150,000` → `100% × $16,000` | `irs.i2210.2025` p. 3, Line 8 |
| `us.f2210.l9` | Required annual payment | `$16,000` | `min($36,882, $16,000)` (`l9 > l6`) | `irs.f2210.2025` p. 1, Line 9 |

#### Part III, Section A — Figure Your Underpayment (Lines 10–18)
| Line | `(a) 4/15/25` | `(b) 6/15/25` | `(c) 9/15/25` | `(d) 1/15/26` | Derivation |
|---|---:|---:|---:|---:|---|
| `l10` Required installment | `$4,000` | `$4,000` | `$4,000` | `$4,000` | `$16,000 ÷ 4` |
| `l11` ES paid & WH | `$1,000` | `$2,000` | `$0` | `$9,000` | `(a) 4/15`; `(b) 6/13`; `(c) 0`; `(d) 10/10 $5,000 + 1/15 $4,000` |
| `l12` Prev col `l18` | — | `$0` | `$0` | `$0` | Prior column overpayment |
| `l13` Add `l11 + l12` | — | `$2,000` | `$0` | `$9,000` | — |
| `l14` Prev col `l16 + l17` | — | `$3,000` | `$5,000` | `$9,000` | `(b) 0+3000`; `(c) 1000+4000`; `(d) 5000+4000` |
| `l15` `max(0, l13 - l14)` | `$1,000` | `$0` | `$0` | `$0` | `(a) = l11.a`; `(b)–(d) = 0` |
| `l16` If `l15=0`, `l14-l13` | — | `$1,000` | `$5,000` | `$0` | Unabsorbed prior shortfall |
| `l17` Underpayment | **`$3,000`** | **`$4,000`** | **`$4,000`** | **`$4,000`** | `max(0, l10 - l15)` |
| `l18` Overpayment | `$0` | `$0` | `$0` | `$0` | — |

#### Part III, Section B — Penalty Worksheet (`irs.i2210.2025` pp. 5–7)
FIFO Payment Application (`Line 1a` & `Line 1b`):
- **Column `(a)` (`l17.a = $3,000`, due `04/15/25`):**
  - Slice `a1`: `06/13/25` **`$2,000`** (`59` days late: `04/15/25` to `06/13/25`, all in RP1).
  - Slice `a2`: `10/10/25` **`$1,000`** (first `$1,000` of `$5,000` payment; `178` days: `76` RP1 + `92` RP2 + `10` RP3).
- **Column `(b)` (`l17.b = $4,000`, due `06/15/25`):**
  - Excess `$4,000` of `10/10/25` `$5,000` payment (`06/15/25` to `10/10/25` = `117` days: `15` RP1 + `92` RP2 + `10` RP3).
- **Column `(c)` (`l17.c = $4,000`, due `09/15/25`):**
  - `01/15/26` **`$4,000`** (`09/15/25` to `01/15/26` = `122` days: `15` RP2 + `92` RP3 + `15` RP4).
- **Column `(d)` (`l17.d = $4,000`, due `01/15/26`):**
  - `04/15/26` **`$4,000`** (from `$28,980` balance due paid with return; `01/15/26` to `04/15/26` = `90` days in RP4).

Rate-Period Calculations (all 4 rate periods at `7%`, exact `Rate::new(days * 7, 36500)`, rounded to cents per slice):

| Rate Period (`7%`) | Col `(a)` (`$2,000` + `$1,000`) | Col `(b)` (`$4,000`) | Col `(c)` (`$4,000`) | Col `(d)` (`$4,000`) |
|---|---|---|---|---|
| **RP1 (`04/16–06/30/25`)** | `a1`: `59d` → `$2,000 × 59×7/36500 = $22.63`<br>`a2`: `76d` → `$1,000 × 76×7/36500 = $14.58`<br>**`l4.a = $37.21`** | `15d` → `$4,000 × 15×7/36500 = $11.51`<br>**`l4.b = $11.51`** | — | — |
| **RP2 (`07/01–09/30/25`)** | `a2`: `92d` → `$1,000 × 92×7/36500 = $17.64`<br>**`l7.a = $17.64`** | `92d` → `$4,000 × 92×7/36500 = $70.58`<br>**`l7.b = $70.58`** | `15d` → `$4,000 × 15×7/36500 = $11.51`<br>**`l7.c = $11.51`** | — |
| **RP3 (`10/01–12/31/25`)** | `a2`: `10d` → `$1,000 × 10×7/36500 = $1.92`<br>**`l10.a = $1.92`** | `10d` → `$4,000 × 10×7/36500 = $7.67`<br>**`l10.b = $7.67`** | `92d` → `$4,000 × 92×7/36500 = $70.58`<br>**`l10.c = $70.58`** | — |
| **RP4 (`01/01–04/15/26`)** | — | — | `15d` → `$4,000 × 15×7/36500 = $11.51`<br>**`l13.c = $11.51`** | `90d` → `$4,000 × 90×7/36500 = $69.04`<br>**`l13.d = $69.04`** |

- **Worksheet Line 14 (`us.f2210.ws.b.l14`):**
  $$(\$37.21 + \$17.64 + \$1.92) + (\$11.51 + \$70.58 + \$7.67) + (\$11.51 + \$70.58 + \$11.51) + \$69.04 = \$56.77 + \$89.76 + \$93.60 + \$69.04 = \$309.17$$
- **Form 2210 Line 19 (`us.f2210.l19`):** `round_dollars($309.17) =` **`$309`**.
- **Form 1040 Line 38 (`us.f1040.l38`):** **`$309`** (`Form 1040 Line 37` total amount owed = `$28,980 + $309 = $29,289` per `irs.i1040gi.2025` p. 65).

---

## Scenario PR4: Federal Form 2210 Part III — Q2 Overpayment Curing Q1 Underpayment & Unsupported Boundaries

### 1. Scenario Summary and Synthetic Inputs
- **Taxpayer & Filing Status:** Synthetic filer (`Morgan Quinn`), Single, standard deduction `$15,750`, under age 65, not blind, no dependents.
- **Income & Base Form 1040 Tax:**
  - Form W-2 (`Synthetic Metro Tech LLC`): Box 1 Wages = **`$100,000`**; Box 2 Federal income tax withheld = **`$4,000`** (`$1,000` per quarter under default equal-quarter allocation).
  - Form 1099-INT (`Synthetic Atlantic Savings`): Box 1 Taxable interest = **`$20,000`**.
  - Form 1040 AGI (`Line 11b`): `$120,000`; Standard Deduction (`Line 12e`): `$15,750`; Taxable Income (`Line 15`): `$104,250` (`>= $100,000`, Tax Computation Worksheet).
  - Regular Income Tax (`Line 16` / `Line 22` / `us.f2210.l1`):
    - `$1,192.50 + $4,386.00 + $12,072.50 + 0.24 × ($104,250 - $103,350 = $900) ($216.00) =` **`$17,867`**.
  - Total Tax (`Form 1040 Line 24`): **`$17,867`**.
- **Prior-Year (2024) Facts (`f2210 Line 8`):**
  - Full 12-month 2024 return filed as Single; 2024 AGI = `$100,000` (`<= $150,000` → `100%`); 2024 total tax = **`$12,000`**.
- **2025 Estimated Payments (`us.f2210.compute_regular_penalty = true`):**
  - Q1 (`<= 4/15/25`): **`$0`** estimated payment (only `$1,000` Q1 withholding).
  - Q2 (`2025-05-20`): **`$5,000`** estimated payment (`35` days after `4/15/25`, cures Q1 underpayment and creates a Q2 overpayment!).
  - Q3 (`2025-09-15`): **`$1,000`** estimated payment.
  - Q4 (`2026-01-15`): **`$2,000`** estimated payment.
  - Total estimated payments (`Form 1040 Line 26`) = `$8,000`; Total payments (`Line 33`) = `$4,000 + $8,000 = $12,000`.
  - Balance due (`$17,867 - $12,000 = $5,867` + penalty) paid on `2026-04-15`.

### 2. Form 2210 Part I & Part III Line-by-Line Derivation

#### Part I — Required Annual Payment
- `us.f2210.l1 = $17,867`, `l2 = $0`, `l3 = $0`, `l4 = $17,867`.
- `us.f2210.l5 = round($17,867 × 0.90) = round($16,080.30) = $16,080`.
- `us.f2210.l6 = $4,000` (`$1,000`/quarter equal-quarters withholding).
- `us.f2210.l7 = $13,867` (`>= $1,000`).
- `us.f2210.l8 = $12,000` (`100%` of 2024 tax).
- `us.f2210.l9 = min($16,080, $12,000) =` **`$12,000`**.

#### Part III, Section A — Figure Your Underpayment (Lines 10–18)
| Line | `(a) 4/15/25` | `(b) 6/15/25` | `(c) 9/15/25` | `(d) 1/15/26` | Derivation |
|---|---:|---:|---:|---:|---|
| `l10` Required installment | `$3,000` | `$3,000` | `$3,000` | `$3,000` | `$12,000 ÷ 4` |
| `l11` ES paid & WH (`$1,000`/qtr) | `$1,000` | `$6,000` | `$2,000` | `$3,000` | `(a) 1000+0`; `(b) 1000+5000`; `(c) 1000+1000`; `(d) 1000+2000` |
| `l12` Prev col `l18` | — | `$0` | **`$1,000`** | `$0` | Q2 overpayment carried to Q3 `l12.c` |
| `l13` Add `l11 + l12` | — | `$6,000` | `$3,000` | `$3,000` | — |
| `l14` Prev col `l16 + l17` | — | `$2,000` | `$0` | `$0` | `(b)` absorbs Q1 underpayment `$2,000` |
| `l15` `max(0, l13 - l14)` | `$1,000` | `$4,000` | `$3,000` | `$3,000` | — |
| `l16` Unabsorbed shortfall | — | `$0` | `$0` | `$0` | — |
| `l17` Underpayment | **`$2,000`** | `$0` | `$0` | `$0` | Only Col `(a)` has an underpayment |
| `l18` Overpayment | `$0` | **`$1,000`** | `$0` | `$0` | Q2 `$4,000 - $3,000 = $1,000` overpayment |

#### Part III, Section B — Penalty Worksheet
- **Line 1a:** `(a) $2,000`; `(b)–(d) $0`.
- **Line 1b (Col `(a)`):** `05/20 $2,000` (the first `$2,000` of the `05/20/25` `$5,000` payment cures Q1 completely; the remaining `$3,000` satisfies Q2 in `l11.b` and generates `l18.b = $1,000`).
- **Rate Period 1 (`04/16/25–06/30/25`, `7%`):**
  - `l3.a`: `15 (Apr) + 20 (May) =` **`35` days** (`04/15/25` to `05/20/25`).
  - `l4.a`: `$2,000 × Rate::new(35 × 7, 36500) = $2,000 × 245 / 36500 = $13.4246... →` **`$13.42`**.
  - All other rate periods and columns = `$0.00`.
- **Worksheet Line 14 (`us.f2210.ws.b.l14`):** **`$13.42`**.
- **Form 2210 Line 19 (`us.f2210.l19`):** `round_dollars($13.42) =` **`$13`**.
- **Form 1040 Line 38 (`us.f1040.l38`):** **`$13`** (`Form 1040 Line 37` total amount owed = `$5,867 + $13 = $5,880`).

### 3. Boundary Checks (`PR4-B1` through `PR4-B3`) Confirming `Unsupported` Scope
- **`PR4-B1` (Federal `Schedule AI`, `Box C`):** Using the `PR4` base inputs with `us.f2210.boxC = true` (or `us.f2210.uneven_income = true`) **must emit `unsupported.f2210.annualized`** (`irs.f2210.2025` Part II Box C & Page 3 Schedule AI).
- **`PR4-B2` (Federal Waiver Codes, `Box A` / `Box B`):** Using the `PR4` base inputs with `us.f2210.boxA = true` (`request_full_waiver = true`) or `us.f2210.boxB = true` **must emit `unsupported.f2210.full_waiver` / `unsupported.f2210.partial_waiver`** (`irs.f2210.2025` Part II Boxes A–B; `irs.i2210.2025` p. 2).
- **`PR4-B3` (NY Annualized Income Installment Method — `Worksheets 1–4c`, incl. `Worksheet 2` NYC):** Using the `PR1` base inputs with `ny.it2105_9.annualized = true` (electing NY Annualized Income Installment `Worksheet 1` / `Worksheet 2` NYC) **must emit an `Unsupported` diagnostic** (`ny.it2105_9.annualized` targeting `ny.it2105_9.l25` / `ny.it2105_9.l39`, citing `nys.it2105-9i.2025` pp. 2, 4–8).

---

## Verification Log

- **Verifier:** Track B Spec Verifier (Wave 2, 2026-11-19) using exact rational integer arithmetic (`fractions.Fraction`) directly against cached official PDFs (`nys.blank.it2105-9.2025.pdf` pp. 1–2, `nys.it2105-9i.2025.pdf` pp. 1–8, `nys.blank.it201.2025.pdf` pp. 3–4, `nys.it201i.2025.pdf` pp. 23, 33, `nys.blank.it203.2025.pdf` pp. 3–4, `nys.it203i.2025.pdf` p. 28, `irs.f1040.2025.pdf` p. 2, `irs.i1040gi.2025.pdf` pp. 65, 80, `irs.f2210.2025.pdf` pp. 1–3, `irs.i2210.2025.pdf` pp. 1–10).
- **Scenario Checks Passed (Zero Discrepancies in Dollar Results):**
  - **`PR1` (NY IT-2105.9 Part 3 on IT-201):** Verified base NYS tax `$4,952` (`IT-201-I` p. 33), `l13 = $4,457`, `l17 = $4,000`, Schedule A `l29` underpayments/overpayment (`A: -$500`, `B: +$300`, `C: -$400`, `D: -$350`), Schedule B two-step truncated factors (`.00546` for `21d`, `.01457` for `56d`, `.02784 + .00259 = .03043` for `107d + 10d`, `.02341` for `90d`), line penalties (`l32 = $3`, `l34 = $0`, `l36 = $8`, `l38 = $8`), and `ny.it2105_9.l39 = ny.it201.l81 = $19` (`IT-201 Line 80 = $1,321`).
  - **`PR2` (NY IT-2105.9 Part 3 on IT-203 with Actual-Date Withholding):** Verified base NYS tax `$4,952`, allocated tax `$3,714` (`75%`), `l13 = $3,343`, `l17 = $3,200`, Schedule A (`A: +$200`, `B: $0`, `C: -$400`, `D: -$800`), Schedule B factors (`.02003` for `77d`, `.01560` for `60d`), line penalties (`l36 = $8`, `l38 = $12`), and `ny.it2105_9.l39 = ny.it203.l71 = $20` (`IT-203 Line 70 = $1,334`).
  - **`PR3` (US Form 2210 Part III Regular Method, Uneven ES Payments):** Verified SE tax `$22,607`, 1/2 SE deduction `$11,304`, AGI `$148,696`, QBI deduction `$26,589`, taxable income `$106,357`, regular tax `$18,373` (`i1040gi` p. 80), total tax `$40,980`, `l9 = $16,000`, Section A `l17` (`$3,000 / $4,000 / $4,000 / $4,000`), Section B FIFO slices across all 4 `7%` rate periods (`$22.63 + $14.58 + $11.51 + $17.64 + $70.58 + $11.51 + $1.92 + $7.67 + $70.58 + $11.51 + $69.04 = $309.17`), `us.f2210.l19 = us.f1040.l38 = $309`, and `Form 1040 Line 37 = $29,289`.
  - **`PR4` & `PR4-B1`–`PR4-B3`:** Verified regular tax `$17,867`, `l9 = $12,000`, Section A (`l17.a = $2,000`, `l18.b = $1,000`), Section B (`35d` in RP1 = `$13.42`), `us.f2210.l19 = us.f1040.l38 = $13` (`Line 37 = $5,880`), and all three `Unsupported` boundary cases (`Box C` / `Schedule AI`, `Box A`/`Box B` waivers, NY `Worksheets 1–4c`).
- **Corrections Applied:**
  - Corrected `PR2` Form IT-203 line citations from IT-201 numbering (`Line 34` standard deduction, `Line 37` taxable income) to exact Form IT-203 numbering (`Line 33` standard deduction, `Line 34 = $92,000`, `Line 36 / Line 37` NYS taxable income `= $92,000`, verified against `nys.blank.it203.2025.pdf` p. 3).
  - Updated `PR3` and `PR4` Form 1040 line references to 2025 Form 1040 numbering (`Line 11b` AGI, `Line 12e` standard deduction, verified against `irs.f1040.2025.pdf` p. 2).

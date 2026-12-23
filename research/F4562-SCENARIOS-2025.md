# Form 4562 Hand-Derived Scenarios (D1–D4) — TY2025

| | |
|---|---|
| Document | `F4562-SCENARIOS-2025` (`D1`–`D4`) |
| Sources | `irs.f4562.2025`, `irs.i4562.2025`, `irs.p946.2025`, `irs.p527.2025`, `irs.f1040se.2025`, `irs.i1040se.2025`, `irs.f1040sc.2025`, `irs.i1040sc.2025`, `ftb.f3885a.2025`, `ftb.i3885a.2025`, `congress.pl119-21.2025` |
| Author | Antigravity specification agent, 2026-11-15 |
| Verifier | `t1338.6-wave2-f4562` (2026-11-15 — Track 2 Wave 2 independent second-agent verification against cached `irs.f4562.2025.pdf`, `irs.i4562.2025.pdf`, `irs.p946.2025.pdf`, `irs.p527.2025.pdf`, `ftb.f3885a.2025.pdf`, `ftb.i3885a.2025.html`, P.L. 119-21 § 70301, and `crates/t4a-fed-2025/src/rules/{schc,sche}.rs`) |

Hand-derived strictly from cached IRS and FTB primary sources (`irs.f4562.2025`, `irs.i4562.2025`, `irs.p946.2025`, `irs.p527.2025`, `irs.f1040se.2025`, `irs.i1040se.2025`, `irs.f1040sc.2025`, `irs.i1040sc.2025`, `ftb.f3885a.2025`, `ftb.i3885a.2025`, and P.L. 119-21 § 70301). All taxpayer names, addresses, and dollar amounts are purely synthetic. No engine execution was used.

---

## Scenario D1: Domestic 27.5-Year Rental Real Estate + Prior-Year MACRS

### 1. Profile and Facts
- **Taxpayer:** Single filer, age 42, domestic rental real estate owner.
- **Form Association:** Schedule E (Form 1040) rental real estate activity (`us.f4562.sche.0.*`).
- **Property A (Placed in service in 2025):**
  - Address: 123 Maple Street, Reno, NV 89501.
  - Property Type: Residential rental real estate (single-family detached home, 100% rental use).
  - Placed in service date: **August 15, 2025** (Month 8).
  - Building cost basis (excluding land): **$275,000.00** (`us.f4562.sche.0.gds.l19i.basis`).
  - Land cost (non-depreciable): $60,000.00.
  - Recovery period: **27.5 years**.
  - Convention: **Mid-month (MM)**.
  - Method: **Straight Line (S/L)**.
  - Line reporting:
    - Official TY2025 Form 4562: **Line 19i** (`Cat. No. 12906N Created 10/9/25`).
    - *Legacy / Prior-Year Numbering:* **Line 19h** on TY2024 and earlier Form 4562.
- **Property B (Placed in service before 2025):**
  - Address: 456 Oak Ave, Reno, NV 89502.
  - Placed in service in 2023 (domestic residential rental condo).
  - 2025 MACRS depreciation deduction: **$5,000.00** (`us.f4562.sche.0.l17.prior_year_macrs`).

---

### 2. Hand Computation

#### A. Current-Year Placed-in-Service Depreciation (Property A)
- Under IRC § 168(b)(3)(B), residential rental property is depreciated using the straight-line method.
- Under IRC § 168(c), the recovery period is 27.5 years.
- Under IRC § 168(d)(2)(A), the mid-month convention applies. Property placed in service in Month 8 (August) is treated as in service for $12 - 8 + 0.5 = 4.5$ months.
- **Pub 946 (2025) Table A-6 Lookup:**
  - For Year 1 and Month 8, the published Table A-6 rate is **1.364%** (`0.01364`).
  - *(Formula: $\frac{1}{27.5} \times \frac{4.5}{12} = \frac{4.5}{330} \approx 0.01363636...$, rounded in Table A-6 to $1.364\%$).*
- **Depreciation Deduction:**
  $$\text{Line 19i(g) [or legacy 19h(g)]} = \$275,000.00 \times 1.364\% = \mathbf{\$3,751.00}$$
  *(Citation: f4562 line 19i; i4562 p.11, p.22 Table C; Pub 946 (2025) p.73 Table A-6; Pub 527 (2025) p.16 Table 2-2d).*
  - *Non-Table Rational Formula Cross-Check (`sche.rs` / `Pub 946 (2025) pp.40–41`):* Computing without the optional percentage table using exact half-months gives $\$275,000.00 \times \frac{2(12 - 8) + 1}{660} = \$275,000.00 \times \frac{9}{660} = \mathbf{\$3,750.00}$ (a $1.00 difference due to Table A-6 rounding $\frac{9}{660} = 1.363636...\%$ to $1.364\%$).

#### B. Prior-Year Assets MACRS (Property B)
- Reported on Part III Section A Line 17:
  $$\text{Line 17} = \mathbf{\$5,000.00}$$
  *(Citation: f4562 line 17; i4562 p.8).*

#### C. Form 4562 Part-by-Part Completion
- **Part I (Section 179):** Lines 1–13 = **$0.00**. (Section 179 is not allowable on residential rental real estate; IRC § 179(d)(1)).
- **Part II (Special Allowance):** Lines 14–16 = **$0.00**. (Residential rental real estate does not qualify for bonus depreciation; IRC § 168(k)(2)).
- **Part III (MACRS Depreciation):**
  - Line 17: **$5,000.00**.
  - Line 19i [legacy 19h]: col (b) = `08/2025`, col (c) = `$275,000`, col (d) = `27.5 yrs.`, col (e) = `MM`, col (f) = `S/L`, col (g) = **$3,751.00**.
- **Part IV (Summary):**
  - Line 21 (Listed property from line 28): **$0.00**.
  - Line 22 (Total):
    $$\text{Line 22} = \text{Line 17 } (\$5,000.00) + \text{Line 19i } (\$3,751.00) = \mathbf{\$8,751.00}$$
    *(Citation: f4562 line 22; i4562 p.13).*

#### D. Return Transfers & Filing Triggers
- **Filing Trigger:** Form 4562 is **mandatory** because Property A was placed in service during the 2025 tax year (`i4562 (2025) p.2, Who Must File`).
- **Transfer to Schedule E (Form 1040):**
  - Property A Line 18 (Depreciation expense): **$3,751.00**.
  - Property B Line 18 (Depreciation expense): **$5,000.00**.
  - Total Schedule E Line 23d (Total depreciation): **$8,751.00** (`i1040se (2025) p.8`).

---

## Scenario D2: Foreign 30-Year ADS Rental + California FTB 3885A

### 1. Profile and Facts
- **Taxpayers:** Married Filing Jointly (MFJ), California full-year residents.
- **Foreign Rental Property:**
  - Location: Residential rental apartment building in London, United Kingdom.
  - Rented 365 fair rental days at market rate; 0 personal use days.
  - Placed in service date: **May 12, 2025** (Month 5).
  - Building cost basis in USD: **$360,000.00** (`us.f4562.sche.0.ads.l20c.basis`).
  - Mandatory Alternative Depreciation System (ADS) under IRC § 168(g)(1)(A).
  - Recovery period: **30 years** under IRC § 168(g)(2)(C) (as amended by TCJA / Pub 946 p.33).
  - Convention: **Mid-month (MM)**; Method: **Straight Line (S/L)**.
  - Reported on Form 4562 Section C **Line 20c** (30-year ADS property).
- **Domestic Rental Appliance Improvement (Reported on Same Schedule E / Form 4562):**
  - Commercial washer/dryer appliance installed in a domestic U.S. residential rental unit owned by the taxpayers (note: tangible personal property used predominantly outside the U.S. in the London unit would be mandatory 9-year ADS straight-line under IRC § 168(g)(1)(A) and `Pub 527 p.14 Table 2-1` and ineligible for the special depreciation allowance under IRC § 168(k)(2)(D)(i), `i4562 p.7, p.12`; placing the appliance in a domestic U.S. rental unit tests the 40% pre-Jan 20 bonus allowance alongside 5-year GDS and FTB 3885A non-conformity).
  - Placed in service: **April 10, 2025**.
  - Acquired: January 15, 2025 (acquired before January 20, 2025).
  - Cost basis: **$10,000.00**.
  - Federal treatment: Claimed 40% special depreciation allowance under IRC § 168(k) on Line 14; remaining $6,000 basis depreciated under 5-year GDS half-year Table A-1 (20.00%).
  - California treatment: California disallows federal bonus depreciation (R&TC § 17250(a)); requires 100% basis ($10,000) depreciated under 5-year MACRS (20.00%).

---

### 2. Hand Computation

#### A. Federal Form 4562 Hand Calculation

##### 1. Foreign 30-Year ADS Building (Line 20c):
- Under IRC § 168(g)(1)(A), tangible property used predominantly outside the United States must use ADS.
- Under IRC § 168(g)(2)(C), residential rental property placed in service after 2017 has an ADS recovery period of 30 years.
- Placed in service Month 5 (May).
- **Pub 946 (2025) Table A-13 Lookup:**
  - For Year 1 and Month 5, the Table A-13 rate is **2.093%** (`0.02093`) (`Pub 946 p.85 Table A-13`).
  - Depreciation deduction using Table A-13:
    $$\text{Line 20c(g)} = \$360,000.00 \times 2.093\% = \mathbf{\$7,534.80} \rightarrow \mathbf{\$7,535.00}$$
  - *Non-Table Rational Helper (`foreign_residential_ads_2025`):*
    $$h = 25 - 2 \times 5 = 15 \text{ half-months}$$
    $$\text{Rate} = \frac{15}{720} = \frac{1}{48}$$
    $$\text{Depreciation} = \$360,000.00 \times \frac{1}{48} = \mathbf{\$7,500.00}$$
  - Using published IRS Table A-13 yields **$7,535.00**.

##### 2. Rental Appliance (Line 14 & Line 19b):
- Special Depreciation Allowance (Line 14):
  - Acquired before Jan 20, 2025; placed in service in 2025: 40% bonus rate (`i4562 p.6`).
  $$\text{Line 14} = \$10,000.00 \times 40\% = \mathbf{\$4,000.00}$$
- Remaining Depreciable Basis:
  $$\$10,000.00 - \$4,000.00 = \$6,000.00$$
- MACRS 5-Year GDS Deduction (Line 19b):
  - Table A-1 Year 1 Half-Year rate: **20.00%** (`Pub 946 (2025) p.71 Table A-1; i4562 (2025) p.21 Table A`).
  $$\text{Line 19b(g)} = \$6,000.00 \times 20.00\% = \mathbf{\$1,200.00}$$
- Total Federal Appliance Depreciation:
  $$\$4,000.00 + \$1,200.00 = \mathbf{\$5,200.00}$$

##### 3. Federal Form 4562 Summary (Part IV):
- Line 14: **$4,000.00**
- Line 19b: **$1,200.00**
- Line 20c: **$7,535.00**
- Line 22 (Total Federal Depreciation):
  $$\text{Line 22} = \$4,000.00 + \$1,200.00 + \$7,535.00 = \mathbf{\$12,735.00}$$
  *(Citation: f4562 line 22; i4562 p.13).*
- Transferred to Schedule E (Form 1040) Line 18: **$12,735.00**.

---

#### B. California FTB 3885A Hand Calculation

##### 1. Conformity and Differences:
- **Foreign 30-Year ADS Building:** California conforms to IRC § 168(g) 30-year ADS for post-2017 residential rental property (R&TC § 17250(a)).
  - California depreciation for building = **$7,535.00**.
  - Difference = **$0.00**.
- **Appliance Bonus Disallowance:** California does not conform to the special depreciation allowance (bonus depreciation) under IRC § 168(k) (R&TC § 17250(a); `ftb.i3885a.2025.html` § B).
  - California depreciable basis = **$10,000.00** (no $4,000 bonus reduction).
  - California MACRS 5-year deduction (Table A-1, 20.00%):
    $$\text{California Appliance Depreciation} = \$10,000.00 \times 20.00\% = \mathbf{\$2,000.00}$$

##### 2. Total California Depreciation:
$$\text{Total California Depreciation} = \$7,535.00 \text{ (Building)} + \$2,000.00 \text{ (Appliance)} = \mathbf{\$9,535.00}$$

##### 3. FTB 3885A Line 8 Adjustment:
- Federal depreciation: **$12,735.00**.
- California depreciation: **$9,535.00**.
- Federal depreciation exceeds California depreciation:
  $$\$12,735.00 - \$9,535.00 = \mathbf{\$3,200.00}$$
- **FTB 3885A Line 8b:** **$3,200.00** (`ftb.i3885a.2025.html` Line 8b).
- **Schedule CA (540) Transfer:**
  - Entered on Schedule CA (540) Part I Section B Line 5 Column C as an **Addition** to income of **$3,200.00** (or entered on FTB 3801 Side 2 California Passive Activity Worksheet column (e) if passive loss limitation applies).

---

## Scenario D3: Schedule C 5-Yr / 7-Yr GDS Equipment + Section 179 Expensing

### 1. Profile and Facts
- **Taxpayer:** Single filer, sole proprietor operating a graphic design and digital media business.
- **Form Association:** Schedule C (Form 1040) business activity (`us.f4562.schc.0.*`).
- **Schedule C Operating Income:**
  - Gross receipts (Line 1): **$250,000.00**.
  - Business expenses before depreciation (Lines 8–27, excluding 13): **$70,000.00**.
  - Net business income before depreciation and Section 179:
    $$\$250,000.00 - \$70,000.00 = \mathbf{\$180,000.00}$$
    *(Enters Section 179 business income limitation on Line 11; `i4562 p.5`).*
- **Equipment Placed in Service in 2025:**
  1. **Office Furniture & Commercial Fixtures (7-Year Property):**
     - Placed in service: March 10, 2025.
     - Cost: **$40,000.00**. Business use: 100%.
     - Section 179 Election: Elect to expense **$30,000.00** under Section 179 on Line 6 (`us.f4562.schc.0.sec179.item.0.elected_cost`).
     - Remaining basis for MACRS: $\$40,000.00 - \$30,000.00 = \mathbf{\$10,000.00}$.
     - Opted out of bonus depreciation for the 7-year class under IRC § 168(k)(7).
     - GDS 7-year, 200% DB, Half-Year convention (Line 19c).
  2. **High-Performance Computer Server & Network (5-Year Property):**
     - Placed in service: June 15, 2025.
     - Cost: **$20,000.00**. Business use: 100%.
     - Section 179 Election: $0.00.
     - Opted out of bonus depreciation for the 5-year class under IRC § 168(k)(7).
     - GDS 5-year, 200% DB, Half-Year convention (Line 19b).

---

### 2. Hand Computation

#### A. Form 4562 Part I: Section 179 Expense Deduction
- **Line 1 (Maximum amount):** **$2,500,000.00** (`i4562 p.4; P.L. 119-21 § 70301`).
- **Line 2 (Total cost of section 179 property placed in service):**
  $$\text{Line 2} = \$40,000.00 + \$20,000.00 = \mathbf{\$60,000.00}$$
- **Line 3 (Threshold cost before reduction in limitation):** **$4,000,000.00** (`P.L. 119-21 § 70301`).
- **Line 4 (Reduction in limitation):**
  $$\max(0, \$60,000.00 - \$4,000,000.00) = \mathbf{\$0.00}$$
- **Line 5 (Dollar limitation for tax year):**
  $$\max(0, \$2,500,000.00 - \$0.00) = \mathbf{\$2,500,000.00}$$
- **Line 6 (Elected property):**
  - Col (a) Description: `Office Furniture & Fixtures`
  - Col (b) Cost: `$40,000.00`
  - Col (c) Elected cost: **$30,000.00**
- **Line 7 (Listed property from line 29):** **$0.00**.
- **Line 8 (Total elected cost):** Line 6(c) + Line 7 = **$30,000.00**.
- **Line 9 (Tentative deduction):**
  $$\min(\text{Line 5 } (\$2,500,000.00), \text{Line 8 } (\$30,000.00)) = \mathbf{\$30,000.00}$$
- **Line 10 (Carryover of disallowed deduction from 2024):** **$0.00**.
- **Line 11 (Business income limitation):**
  $$\min(\text{Line 5 } (\$2,500,000.00), \text{Business Taxable Income } (\$180,000.00)) = \mathbf{\$180,000.00}$$
- **Line 12 (Section 179 expense deduction):**
  $$\min(\text{Line 9 } (\$30,000.00) + \text{Line 10 } (\$0.00), \text{Line 11 } (\$180,000.00)) = \mathbf{\$30,000.00}$$
  *(Citation: f4562 line 12; i4562 p.5).*
- **Line 13 (Carryover to 2026):**
  $$(\text{Line 9 } (\$30,000.00) + \text{Line 10 } (\$0.00)) - \text{Line 12 } (\$30,000.00) = \mathbf{\$0.00}$$

#### B. Form 4562 Part III: MACRS GDS Depreciation
- **Line 19b (5-Year Property):**
  - Basis for depreciation (col c): **$20,000.00**.
  - Recovery period (col d): `5 yrs.`.
  - Convention (col e): `HY`.
  - Method (col f): `200 DB`.
  - Table A-1 Year 1 rate: **20.00%** (`Pub 946 (2025) p.71 Table A-1; i4562 (2025) p.21 Table A`).
  - Deduction (col g):
    $$\text{Line 19b(g)} = \$20,000.00 \times 20.00\% = \mathbf{\$4,000.00}$$
- **Line 19c (7-Year Property):**
  - Basis for depreciation (col c): $\$40,000.00 - \$30,000.00 \text{ (Sec 179)} = \mathbf{\$10,000.00}$.
  - Recovery period (col d): `7 yrs.`.
  - Convention (col e): `HY`.
  - Method (col f): `200 DB`.
  - Table A-1 Year 1 rate: **14.29%** (`Pub 946 (2025) p.71 Table A-1; i4562 (2025) p.21 Table A`).
  - Deduction (col g):
    $$\text{Line 19c(g)} = \$10,000.00 \times 14.29\% = \mathbf{\$1,429.00}$$

#### C. Form 4562 Part IV Summary
- Line 12 (Section 179 deduction): **$30,000.00**
- Line 19b (5-year GDS): **$4,000.00**
- Line 19c (7-year GDS): **$1,429.00**
- Line 21 (Listed property): **$0.00**
- **Line 22 (Total Depreciation and Section 179):**
  $$\text{Line 22} = \$30,000.00 + \$4,000.00 + \$1,429.00 = \mathbf{\$35,429.00}$$
  *(Citation: f4562 line 22; i4562 p.13).*

#### D. Schedule C (Form 1040) Return Integration
- **Schedule C Line 13 (Depreciation and section 179):** **$35,429.00** (`i1040sc p.7`).
- **Schedule C Line 28 (Total expenses):**
  $$\$70,000.00 + \$35,429.00 = \mathbf{\$105,429.00}$$
- **Schedule C Line 31 (Net profit):**
  $$\text{Line 7 } (\$250,000.00) - \text{Line 28 } (\$105,429.00) = \mathbf{\$144,571.00}$$
- **Transfers:**
  - Schedule 1 (Form 1040) Line 3 (Business income): **$144,571.00**.
  - Schedule SE (Form 1040) Line 2 (Net farm/nonfarm profit): **$144,571.00**.

---

## Scenario D4: Multi-Property 39-Year Nonresidential Real Estate + Part VI Amortization

### 1. Profile and Facts
- **Taxpayers:** Married Filing Jointly (MFJ), commercial real estate investors.
- **Form Association:** Commercial real estate and business management activity (`us.f4562.sche.0.*` / `us.f4562.schc.0.*`).
- **Commercial Property 1 (Retail Strip Plaza):**
  - Address: 450 Commerce Blvd, Austin, TX 78701.
  - Placed in service: **March 20, 2025** (Month 3).
  - Depreciable building basis (excluding land): **$780,000.00**.
  - Recovery period: **39 years** (Nonresidential real property under IRC § 168(c)).
  - Convention: **Mid-month (MM)**; Method: **Straight Line (S/L)**.
  - Line reporting: Line 19j on official TY2025 Form 4562 (legacy Line 19i).
- **Commercial Property 2 (Medical Office Building):**
  - Address: 800 Health Parkway, Dallas, TX 75201.
  - Placed in service: **September 5, 2025** (Month 9).
  - Depreciable building basis (excluding land): **$1,170,000.00**.
  - Recovery period: **39 years**; Convention: **Mid-month (MM)**; Method: **Straight Line (S/L)**.
- **Part VI Amortizable Costs:**
  1. **Acquired Section 197 Intangibles (Commercial Franchise Agreement & Tenant Lease Contracts):**
     - Acquired and began amortization: **May 1, 2025** (Month 5).
     - Amortizable amount: **$90,000.00**.
     - Code section: **197**.
     - Amortization period: **15 years (180 months)** under IRC § 197(a).
     - Number of months amortized in 2025: **8 months** (May 1 to December 31).
  2. **Prior-Year Business Startup Costs (IRC § 195):**
     - Costs that began amortization in 2023 over 180 months.
     - 2025 amortization deduction: **$1,500.00**.

---

### 2. Hand Computation

#### A. 39-Year Nonresidential Real Property Depreciation (Line 19j)

##### 1. Property 1 (Retail Strip Plaza, Placed in Service Month 3):
- Placed in service Month 3 (March). In service for $12 - 3 + 0.5 = 9.5$ months.
- **Pub 946 (2025) Table A-7a Lookup:**
  - For Year 1 and Month 3, the Table A-7a rate is **2.033%** (`0.02033`) (`Pub 946 p.74 Table A-7a`).
  - *(Formula: $\frac{1}{39} \times \frac{9.5}{12} = \frac{9.5}{468} \approx 0.020299...$, published rate is $2.033\%$).*
  - Depreciation deduction:
    $$\text{Property 1 Depreciation} = \$780,000.00 \times 2.033\% = \mathbf{\$15,857.40} \rightarrow \mathbf{\$15,857.00}$$

##### 2. Property 2 (Medical Office Building, Placed in Service Month 9):
- Placed in service Month 9 (September). In service for $12 - 9 + 0.5 = 3.5$ months.
- **Pub 946 (2025) Table A-7a Lookup:**
  - For Year 1 and Month 9, the Table A-7a rate is **0.749%** (`0.00749`) (`Pub 946 p.74 Table A-7a`).
  - *(Formula: $\frac{1}{39} \times \frac{3.5}{12} = \frac{3.5}{468} \approx 0.0074786...$, published rate is $0.749\%$).*
  - Depreciation deduction:
    $$\text{Property 2 Depreciation} = \$1,170,000.00 \times 0.749\% = \mathbf{\$8,763.30} \rightarrow \mathbf{\$8,763.00}$$

##### 3. Combined Line 19j Entry (or Two Printed Rows on Line 19j):
- Official TY2025 Form 4562 prints two rows for Line 19j (`f4562 (2025) p.1`), allowing Property 1 (`col (b) = 03/2025`, `col (c) = $780,000`, `col (g) = $15,857`) and Property 2 (`col (b) = 09/2025`, `col (c) = $1,170,000`, `col (g) = $8,763`) to be entered on separate rows of Line 19j (or on an attached statement per `i4562 (2025) p.11`).
- Combined Depreciable Basis:
  $$\$780,000.00 + \$1,170,000.00 = \mathbf{\$1,950,000.00}$$
- Total Line 19j Depreciation:
  $$\text{Line 19j(g)} = \$15,857.00 + \$8,763.00 = \mathbf{\$24,620.00}$$
  *(Citation: f4562 line 19j; i4562 p.11, p.22 Table E; Pub 946 (2025) p.74 Table A-7a).*

---

#### B. Form 4562 Part VI: Amortization

##### 1. Current-Year Amortization (Line 42):
- Item 1: Acquired Section 197 Intangibles.
  - Col (a) Description: `Section 197 franchise and tenant contracts`
  - Col (b) Date amortization begins: `05/01/2025`
  - Col (c) Amortizable amount: **$90,000.00**
  - Col (d) Code section: `197`
  - Col (e) Period: `180 mos.` (15 years)
  - Col (f) Amortization for this year:
    $$\text{Line 42(f)} = \left(\frac{\$90,000.00}{180 \text{ months}}\right) \times 8 \text{ months} = \$500.00 \times 8 = \mathbf{\$4,000.00}$$
    *(Citation: f4562 line 42; i4562 p.19; IRC § 197(a)).*

##### 2. Prior-Year Amortization (Line 43):
- Item 2: Prior-year startup costs under IRC § 195.
  $$\text{Line 43} = \mathbf{\$1,500.00}$$
  *(Citation: f4562 line 43; i4562 p.19).*

##### 3. Total Amortization (Line 44):
$$\text{Line 44} = \text{Line 42 } (\$4,000.00) + \text{Line 43 } (\$1,500.00) = \mathbf{\$5,500.00}$$
*(Citation: f4562 line 44; i4562 p.19).*

---

#### C. Form 4562 Part IV Summary & Return Integration
- **Part IV Summary Line 22 (Total Depreciation):**
  $$\text{Line 22} = \text{Line 19j } (\$24,620.00) = \mathbf{\$24,620.00}$$
  - Transferred to Schedule E (Form 1040) Line 18 (`us.sche.l18` / `us.rental.property.0.l18`): **$24,620.00**.
- **Part VI Line 44 (Total Amortization):**
  - Transferred to Schedule E (Form 1040) Line 19 ("Other expenses") or Schedule C Part V Line 48: **$5,500.00** (`i4562 p.19`).
- **Total Combined Deductions from Form 4562:**
  $$\$24,620.00 \text{ (Depreciation)} + \$5,500.00 \text{ (Amortization)} = \mathbf{\$30,120.00}$$

---

## 3. Comparison Summary Table

| Metric | D1: Domestic Residential Rental | D2: Foreign ADS Rental + CA FTB 3885A | D3: Schedule C Equipment + Sec 179 | D4: Multi-Property Nonresidential + Amortization |
|---|---|---|---|---|
| **Form Association** | Schedule E (Residential) | Schedule E (Foreign Residential) | Schedule C (Sole Proprietorship) | Schedule E / Commercial Activity |
| **Section 179 Deduction (Line 12)** | $0.00 | $0.00 | **$30,000.00** | $0.00 |
| **Special Allowance (Line 14)** | $0.00 | **$4,000.00** (Appliance) | $0.00 (Opted out) | $0.00 |
| **Prior-Year MACRS (Line 17)** | **$5,000.00** | $0.00 | $0.00 | $0.00 |
| **Current-Year GDS (Line 19)** | **$3,751.00** (27.5-yr Line 19i/19h) | **$1,200.00** (5-yr Line 19b) | **$5,429.00** ($4,000 5-yr + $1,429 7-yr) | **$24,620.00** (39-yr Line 19j) |
| **Current-Year ADS (Line 20)** | $0.00 | **$7,535.00** (30-yr Line 20c) | $0.00 | $0.00 |
| **Total Depreciation (Line 22)** | **$8,751.00** | **$12,735.00** | **$35,429.00** | **$24,620.00** |
| **Amortization (Line 44)** | $0.00 | $0.00 | $0.00 | **$5,500.00** ($4,000 L42 + $1,500 L43) |
| **State Adjustment (FTB 3885A)** | N/A (conforms) | **$3,200.00** addition (Line 8b) | N/A (federal focus) | N/A (federal focus) |
| **Return Feeding Destination** | Schedule E Line 18 ($8,751) | Schedule E Line 18 ($12,735) + Sch CA L5 Col C ($3,200) | Schedule C Line 13 ($35,429) | Schedule E Line 18 ($24,620) & Line 19 ($5,500) |

---

## 4. Wave 2 Verification Log (`t1338.6-wave2-f4562`)

- **Verifier:** `t1338.6-wave2-f4562` (2026-11-15)
- **Primary Sources Used:**
  - `research/cache/irs.f4562.2025.pdf` (`Cat. No. 12906N Form 4562 (2025) Created 10/9/25`)
  - `research/cache/irs.i4562.2025.pdf` (`Catalog Number 12907Y Mar 30, 2026`)
  - `research/cache/irs.p946.2025.pdf` (`Catalog Number 13081F Mar 13, 2026`)
  - `research/cache/irs.p527.2025.pdf` (`Catalog Number 15052W Jan 8, 2026`)
  - `research/cache/ftb.f3885a.2025.pdf` and `research/cache/ftb.i3885a.2025.html`
  - `crates/t4a-fed-2025/src/rules/schc.rs`, `crates/t4a-fed-2025/src/rules/sche.rs`, and `crates/t4a-fed-2025/src/rental_depreciation.rs`
- **Independent Recomputation of Scenarios `D1`–`D4`:**
  1. **Scenario D1 (Domestic 27.5-Year Rental Real Estate + Prior-Year MACRS):**
     - Verified Property A (27.5-year GDS residential rental, MM, S/L, placed in service August 15, 2025 = Month 8, basis `$275,000.00`):
       - `Pub 946 (2025) p.73 Table A-6` / `i4562 (2025) p.22 Table C` / `Pub 527 (2025) p.16 Table 2-2d` Year 1 Month 8 rate = **1.364%**.
       - Table computation: $\$275,000.00 \times 0.01364 = \mathbf{\$3,751.00}$ on **Line 19i(g)** (official TY2025 Form 4562 line; legacy Line 19h).
       - Non-table exact rational computation (`sche.rs` / `Pub 946 pp.40–41`): $\$275,000.00 \times \frac{2(12-8)+1}{660} = \$275,000.00 \times \frac{9}{660} = \mathbf{\$3,750.00}$ (documented $1.00 Table A-6 rounding difference).
     - Verified Property B (prior-year MACRS) = **$5,000.00** on **Line 17**.
     - Verified Part IV **Line 22** = $\$5,000.00 + \$3,751.00 = \mathbf{\$8,751.00}$, feeding Schedule E Line 18 / Line 23d.
  2. **Scenario D2 (Foreign 30-Year ADS Rental + Domestic Rental Appliance + California FTB 3885A):**
     - Verified Foreign Residential Building (30-year ADS under IRC §§ 168(g)(1)(A) and 168(g)(2)(C), MM, S/L, placed in service May 12, 2025 = Month 5, basis `$360,000.00`):
       - `Pub 946 (2025) p.85 Table A-13` Year 1 Month 5 rate = **2.093%**.
       - Table computation: $\$360,000.00 \times 0.02093 = \$7,534.80 \rightarrow \mathbf{\$7,535.00}$ on **Line 20c(g)**.
       - Non-table rational helper (`foreign_residential_ads_2025`): $\$360,000.00 \times \frac{25 - 2(5)}{720} = \$360,000.00 \times \frac{15}{720} = \mathbf{\$7,500.00}$.
     - **Tax Law Correction Applied to Scenario D2 Appliance:** Clarified that the `$10,000.00` commercial washer/dryer appliance (acquired Jan 15, 2025, placed in service Apr 10, 2025) is installed in a **domestic U.S. rental unit** on the same Schedule E / Form 4562, because tangible property used predominantly outside the U.S. is mandatory ADS under IRC § 168(g)(1)(A) (9-year ADS S/L per `Pub 527 p.14 Table 2-1`) and is statutorily barred from the special depreciation allowance under IRC § 168(k)(2)(D)(i) (`i4562 p.7, p.12; Pub 946 pp.24–25, p.29`). With the domestic U.S. rental unit placement:
       - Federal **Line 14** (40% pre-Jan 20 bonus): $\$10,000.00 \times 40\% = \mathbf{\$4,000.00}$.
       - Remaining basis: $\$10,000.00 - \$4,000.00 = \$6,000.00$.
       - Federal **Line 19b(g)** (5-yr GDS, 200% DB, HY Table A-1 = 20.00%): $\$6,000.00 \times 20.00\% = \mathbf{\$1,200.00}$.
       - Federal **Line 22**: $\$4,000.00 + \$1,200.00 + \$7,535.00 = \mathbf{\$12,735.00}$.
       - California FTB 3885A: Building conforms (`$7,535.00`); appliance bonus disallowed under R&TC § 17250(a), so CA 5-year MACRS = $\$10,000.00 \times 20.00\% = \mathbf{\$2,000.00}$; total CA depreciation = $\$7,535.00 + \$2,000.00 = \mathbf{\$9,535.00}$; **FTB 3885A Line 8b** addition = $\$12,735.00 - \$9,535.00 = \mathbf{\$3,200.00}$ (to Schedule CA Part I Section B Line 5 Col C).
  3. **Scenario D3 (Schedule C 5-Yr / 7-Yr GDS Equipment + Section 179 Expensing):**
     - Verified Part I under P.L. 119-21 § 70301:
       - **Line 1** = `$2,500,000.00`, **Line 2** = $\$40,000.00 + \$20,000.00 = \mathbf{\$60,000.00}$, **Line 3** = `$4,000,000.00`, **Line 4** = `$0.00`, **Line 5** = `$2,500,000.00`.
       - **Line 6(c)** = `$30,000.00`, **Line 7** = `$0.00`, **Line 8** = `$30,000.00`, **Line 9** = $\min(\$2,500,000, \$30,000) = \mathbf{\$30,000.00}$, **Line 10** = `$0.00`.
       - **Line 11** = $\min(\$2,500,000, \$250,000 - \$70,000) = \mathbf{\$180,000.00}$.
       - **Line 12** = $\min(\$30,000, \$180,000) = \mathbf{\$30,000.00}$, **Line 13** = `$0.00`.
     - Verified Part III Section B (with IRC § 168(k)(7) election out of bonus):
       - **Line 19b(g)** (5-yr GDS HY Table A-1 = 20.00% on `$20,000.00` basis): $\$20,000.00 \times 20.00\% = \mathbf{\$4,000.00}$.
       - **Line 19c(g)** (7-yr GDS HY Table A-1 = 14.29% on $\$40,000.00 - \$30,000.00 = \$10,000.00$ remaining basis): $\$10,000.00 \times 14.29\% = \mathbf{\$1,429.00}$.
     - Verified Part IV **Line 22** = $\$30,000.00 + \$4,000.00 + \$1,429.00 = \mathbf{\$35,429.00}$ $\rightarrow$ Schedule C **Line 13** = `$35,429.00`, **Line 28** = $\$70,000.00 + \$35,429.00 = \mathbf{\$105,429.00}$, **Line 31** = $\$250,000.00 - \$105,429.00 = \mathbf{\$144,571.00}$.
  4. **Scenario D4 (Multi-Property 39-Year Nonresidential Real Estate + Part VI Amortization):**
     - Verified Property 1 (39-yr GDS nonresidential real, MM, S/L, placed in service March 20, 2025 = Month 3, basis `$780,000.00`):
       - `Pub 946 (2025) p.74 Table A-7a` / `i4562 (2025) p.22 Table E` Year 1 Month 3 rate = **2.033%**.
       - Deduction: $\$780,000.00 \times 0.02033 = \$15,857.40 \rightarrow \mathbf{\$15,857.00}$.
     - Verified Property 2 (39-yr GDS nonresidential real, MM, S/L, placed in service September 5, 2025 = Month 9, basis `$1,170,000.00`):
       - `Pub 946 (2025) p.74 Table A-7a` / `i4562 (2025) p.22 Table E` Year 1 Month 9 rate = **0.749%**.
       - Deduction: $\$1,170,000.00 \times 0.00749 = \$8,763.30 \rightarrow \mathbf{\$8,763.00}$.
     - Verified **Line 19j(g)** total = $\$15,857.00 + \$8,763.00 = \mathbf{\$24,620.00}$ and **Line 22** = **$24,620.00** (feeding Schedule E Line 18).
     - Verified Part VI Amortization:
       - **Line 42(f)** (IRC § 197 intangibles, `$90,000.00` over 180 months, beginning May 1, 2025 = 8 months in 2025): $(\$90,000.00 / 180) \times 8 = \$500.00 \times 8 = \mathbf{\$4,000.00}$.
       - **Line 43** (prior-year IRC § 195 startup costs) = **$1,500.00**.
       - **Line 44** (Total amortization) = $\$4,000.00 + \$1,500.00 = \mathbf{\$5,500.00}$ (feeding Schedule E Line 19 or Schedule C Part V Line 48).


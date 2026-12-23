# Maryland Form 502: Resident Income Tax Return — TY2025

| | |
|---|---|
| Form | `f502` (with `f502b`, `f502r`, `f502su`, `f502cg`) |
| Sources | `md-comptroller.f502.2025`, `md-comptroller.resident_booklet.2025`, `md-comptroller.f502b.2025`, `md-comptroller.f502su.2025`, `md-comptroller.f502cr.2025`, `md-comptroller.f502r.2025`, `md-comptroller.f502cg.2025`, `md-comptroller.f505.2025`, `md-comptroller.tax_alert_brfa.2025`, `md-comptroller.tb58.2025` |
| Author | Worker W3a-A2, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached MD Comptroller PDFs (`md-comptroller.f502.2025`, `md-comptroller.resident_booklet.2025`, `md-comptroller.f502b.2025`, `md-comptroller.f502su.2025`, `md-comptroller.f502cr.2025`, `md-comptroller.f502r.2025`, `md-comptroller.f502cg.2025`, `md-comptroller.f505.2025`, `md-comptroller.tax_alert_brfa.2025`, `md-comptroller.tb58.2025`), `crates/t4a-states-2025/params/md.toml`, Z3 `[tax_brackets]` + `[local_tax_anne_arundel]` + `[local_tax_frederick]`, conformance readiness (`Checks 3, 5, 6, 8`), and all 6 `md` fixtures. |
| Scope | Partially supported (Tier 1 full-year resident): Form 502 full-year resident return reflecting **BRFA 2025 (Chapter 604, Acts of 2025)** updates: flat standard deduction (`$3,350`/`$6,700`), `$3,200` personal/dependent exemptions with FAGI phase-down & Worksheet 13C U.S.-obligation adjustment, `$1,000` age 65+/blind exemptions, Pension Exclusion (`Worksheet 13A`, `$41,200` max minus total SS/RR), 100% Social Security subtraction, U.S. obligation subtraction (`Form 502SU Line ab`), Two-Income Married Couple Subtraction (`$1,200` max), 2025 MD Tax Table (`<$100k`) & Schedules I/II (`>= $100k` including **6.25%** and **6.50%** brackets), **2% Capital Gains Surtax (`Form 502CG`, FAGI > `$350,000`)**, State/Local EIC & Poverty Level Credit, and all **24 MD county/Baltimore City local tax rates** (including Dorchester `3.30%`, Anne Arundel progressive brackets, and Frederick tiered rates). **Unsupported (emits `Diagnostic::unsupported`)**: Part-year resident proration (`md.part_year_resident`), Form 505 nonresident (`md.form505`), Form 502CR credits (`md.form502cr_osc`, `md.form502cr`), Maryland itemized deductions (`md.itemized_deductions`), unrecognized `md.county` or disallowed local tax on a full-year resident with positive taxable income (`md.local_tax`; unset `md.county` yields `$0` local tax with at most `Severity::Warning`, never `Error`/`Unsupported`), and unverified additions/subtractions (`md.unsupported.*`). |

## Inputs

Facts this jurisdiction reads:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `md.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`register_tier1_resident_interview`) |
| `md.county` | Enum | Maryland county or Baltimore City of residence on Dec. 31, 2025 (`allegany`, `anne_arundel`, `baltimore_city`, `baltimore_county`, `calvert`, `caroline`, `carroll`, `cecil`, `charles`, `dorchester`, `frederick`, `garrett`, `harford`, `howard`, `kent`, `montgomery`, `prince_georges`, `queen_annes`, `st_marys`, `somerset`, `talbot`, `washington`, `wicomico`, `worcester`) | Form 502 Header; `resident_booklet (2025)` p. ii, 3, 17 |
| `md.local_tax_applicable` | Bool | Whether local/county income tax applies (true for full-year MD residents) | Interview (`register_tier1_resident_interview`) |
| `md.estimated_payments` | Money | 2025 MD estimated payments, 2024 applied overpayment, and extension payments (`Form 502` Line 43) | Form 502 Line 43; `resident_booklet (2025)` p. 18 |
| `md.other_state_credit_claimed` | Bool | Claiming Credit for Income Taxes Paid to Other States (`Form 502CR Part A`) | Interview; Form 502 Line 24 |
| `md.use_standard_deduction` | Bool (optional) | Allows electing MD standard deduction even when itemizing on federal return (`Instruction 16`) | `resident_booklet (2025)` p. 13 |
| `md.adj.non_md_muni_interest` | Money (optional) | Tax-exempt interest on non-Maryland state/local obligations (`Form 502 Line 2`) | Form 502 Line 2; `resident_booklet (2025)` p. 5 |
| `md.sub.us_gov_dividend_income` | Money (optional) | Qualifying U.S. government mutual-fund dividends/gains not already in 1099-INT/OID box 3/8 | Form 502SU Line `ab`; `resident_booklet (2025)` p. 11 |
| `md.pension_exclusion.taxpayer_qualifying_pension` | Money (optional) | Override for taxpayer IRC 401(a)/403/457(b) pension eligible for Worksheet 13A (if omitted, uses non-IRA, non-Roth 1099-R Box 2a) | `resident_booklet (2025)` p. 6, 8 |
| `md.pension_exclusion.spouse_qualifying_pension` | Money (optional) | Override for spouse IRC 401(a)/403/457(b) pension eligible for Worksheet 13A | `resident_booklet (2025)` p. 6, 8 |
| `md.taxpayer.is_totally_disabled` / `md.spouse.is_totally_disabled` | Bool (optional) | Total disability status for Pension Exclusion if under age 65 | `resident_booklet (2025)` p. 8 |
| `md.f502cg.exempt_gains` | Money (optional) | Sum of Form 502CG Lines 2–7 exempt capital gains (primary residence `<$1.5M`, retirement plan assets, qualifying farming/easement/§179/nonprofit housing) | Form 502CG Lines 2–8; `tb58 (2025)` p. 1–2 |
| `md.f502cg.net_capital_gain` | Money (optional) | Override for Form 502CG Line 1 net capital gain (defaults to `max(0, us.f1040.l7a)`) | Form 502CG Line 1; `tb58 (2025)` p. 1 |
| `md.spouse_net_income` | Money (optional) | Override for spouse MD net income on Two-Income Worksheet `13D` | `resident_booklet (2025)` p. 10, 13 |
| `md.dependents.count` | Count (optional) | Number of qualifying dependents on Form 502B (defaults to federal dependent count) | Form 502B; `resident_booklet (2025)` p. 5 |
| `md.taxpayer.is_blind` / `md.spouse.is_blind` | Bool (optional) | Blindness override if not using federal `us.f1040.l12d.*.blind` | Form 502 Exemptions Box B |
| `md.unsupported.*` | Any | Escape-hatch marker for out-of-scope Maryland items | Engine boundary convention |
| `us.filing_status` | Enum | Federal filing status (`single` \| `mfj` \| `mfs` \| `hoh` \| `qss`) | `t4a-fed-2025` |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (MD age 65+ on Dec. 31, 2025: born `<= 1960-12-31`) | `resident_booklet (2025)` p. 5, 8 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Dependent taxpayer (Form 502 Filing Status 6; `$0` Exemption Box A) | Form 502 p. 1; `resident_booklet (2025)` p. 4 |
| `us.f1040.l11a` / `us.f1040.l11b` | Money | Federal Adjusted Gross Income | `t4a-fed-2025` |
| `us.f1040.l6b` | Money | Federally taxable Social Security / Railroad Retirement benefits | `t4a-fed-2025` |
| `us.f1040.l7a` | Money | Federal capital gain or (loss) (Form 502 Line 1c) | Form 502 Line 1c; `t4a-fed-2025` |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | `t4a-fed-2025` |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in FAGI | `t4a-fed-2025` |
| `us.ssa-1099.*.box5` / `us.rrb-1099.*.box5` | Money | Total Social Security / Railroad Retirement benefits received (used in Pension Exclusion `13A` Line 3) | `resident_booklet (2025)` p. 6 |
| `us.1099-int.*.box3` / `us.1099-oid.*.box8` | Money | U.S. Savings Bonds & Treasury interest / Treasury OID | `t4a-fed-2025` |
| `us.1099-int.*.box8` | Money | Tax-exempt interest (requires `md.adj.non_md_muni_interest` or explicit classification if non-zero) | `t4a-fed-2025` |
| `us.w2.*` / `us.1099-*.*` / `us.w2g.*` | Docs | Maryland state and local withholding (`"MD"`, case-insensitive) | `t4a-states-common::withholding` |

## Lines

### Form 502: Income, Additions, Subtractions, Deductions, and Exemptions

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `md.f502.filing_status` | Maryland Form 502 filing status | `6` (Dependent taxpayer) if `us.taxpayer.can_be_claimed_as_dependent == true`; else `1` (`single`), `2` (`mfj`), `3` (`mfs`), `4` (`hoh`), `5` (`qss`) | enum | `f502 (2025)` p. 1; `resident_booklet (2025)` p. 4 |
| `md.f502.l1` | Federal adjusted gross income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `f502 (2025)` Line 1 |
| `md.f502.l2` | Tax-exempt non-MD state/local bond interest | `md.adj.non_md_muni_interest` (default `$0`) | dollars | `f502 (2025)` Line 2; `resident_booklet (2025)` p. 5 |
| `md.f502.l6` | Total additions | `l2 + l3 + l4 + l5` (Tier 1: `md.f502.l2`) | dollars | `f502 (2025)` Line 6 |
| `md.f502.l7` | Total federal income + MD additions | `md.f502.l1 + md.f502.l6` | dollars | `f502 (2025)` Line 7 |
| `md.f502.l8` | Taxable state/local tax refunds | `us.sch1.l1` | dollars | `f502 (2025)` Line 8 |
| `md.f502.l10a` | Pension exclusion (`Worksheet 13A`) | For each spouse age `65+` (`dob <= 1960-12-31`) or totally disabled (or spouse totally disabled): `min(qualifying_pension_401a_403_457b, max(0, $41,200 - total_ss_rr_received))`. Sum both columns. | dollars | `f502 (2025)` Line 10a; `resident_booklet (2025)` p. 6, 8 |
| `md.f502.l11` | Taxable Social Security & RR benefits | `us.f1040.l6b` | dollars | `f502 (2025)` Line 11; `resident_booklet (2025)` p. 8 |
| `md.f502su.ab` | Income from U.S. Government obligations | `sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) + md.sub.us_gov_dividend_income` | dollars | `f502su (2025)` Line `ab`; `resident_booklet (2025)` p. 11 |
| `md.f502.l13` | Subtractions from Form 502SU | `md.f502su.ab` (Tier 1) | dollars | `f502 (2025)` Line 13 |
| `md.f502.l14` | Two-income subtraction (`Worksheet 13D`) | MFJ only: `min($1,200, max(0, min(net_you, net_spouse)))` where `net_i = FAGI_i + add_i - sub_8_to_13_i` | dollars | `f502 (2025)` Line 14; `resident_booklet (2025)` p. 10, 13 |
| `md.f502.l15` | Total subtractions | `l8 + l9 + l10a + l10b + l11 + l12 + l13 + l14` | dollars | `f502 (2025)` Line 15 |
| `md.f502.l16` | Maryland adjusted gross income (MAGI) | `md.f502.l7 - md.f502.l15` | dollars | `f502 (2025)` Line 16 |
| `md.f502.l17` | Deduction amount (Standard Deduction) | Flat BRFA 2025 standard deduction: `$3,350` (`single`, `mfs`, `dependent`) or `$6,700` (`mfj`, `hoh`, `qss`). (If itemizing, `Unsupported` `md.itemized_deductions` in Tier 1.) | dollars | `f502 (2025)` Line 17; `resident_booklet (2025)` p. 13; `tax_alert_brfa (2025)` p. 3 |
| `md.f502.l18` | Net income | `md.f502.l16 - md.f502.l17` | dollars | `f502 (2025)` Line 18 |
| `md.f502.l19.box_a` | Personal exemptions (Box A) | `$0` if FS 6; else `(1 + (1 if FS 2)) * chart_10a(adj_fagi)` where `adj_fagi = FAGI - md.f502su.ab` (`Worksheet 13C`) | dollars | `f502 (2025)` p. 2; `resident_booklet (2025)` p. 4, 10 |
| `md.f502.l19.box_b` | Age 65+ and blind exemptions (Box B) | `(taxpayer_65_plus + spouse_65_plus + taxpayer_blind + spouse_blind) * $1,000` (not phased out) | dollars | `f502 (2025)` p. 2; `resident_booklet (2025)` p. 4–5 |
| `md.f502.l19.box_c` | Dependent exemptions (Box C) | `(dependents + dependents_age_65_plus) * chart_10a(adj_fagi)` (`Form 502B` Boxes 4 & 5) | dollars | `f502 (2025)` p. 2; `f502b (2025)`; `resident_booklet (2025)` p. 4–5 |
| `md.f502.l19` | Total exemptions | `box_a + box_b + box_c` | dollars | `f502 (2025)` Line 19 |
| `md.f502.l20` | Taxable net income | `max(0, md.f502.l18 - md.f502.l19)` | dollars | `f502 (2025)` Line 20 |

### Form 502 & Form 502CG: State Tax, 2% Surtax, Credits, Local Tax, and Refund/Owed

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `md.f502.l20a` | Net capital gain subject to 2% surtax | If `md.f502.l1 > $350,000` and `us.f1040.l7a > $0`: `max(0, net_cap_gain - md.f502cg.exempt_gains)`; else `$0` | dollars | `f502 (2025)` Line 20a; `f502cg (2025)` Lines 1–9; `tax_alert_brfa (2025)` p. 2 |
| `md.f502.l21` | Maryland tax | If `l20 < $100,000`: 2025 MD Tax Table (`$0` if `<$50`; `$1` for `$50–$75`; `$2` for `$75–$100`; `$50` midpoint brackets for `$100–$100,000`). If `l20 >= $100,000`: Tax Computation Worksheet Schedule I (`single`/`mfs`/`dependent`) or II (`mfj`/`hoh`/`qss`) rounded to dollars. | dollars | `f502 (2025)` Line 21; `resident_booklet (2025)` p. 1, 14, 26–33; `tax_alert_brfa (2025)` p. 2 |
| `md.f502.l21b` | Additional 2% tax on net capital gain | `round_dollars(md.f502.l20a * 2%)` | dollars | `f502 (2025)` Line 21b; `f502cg (2025)` |
| `md.f502.l22` | State Earned Income Credit (nonrefundable) | If qualifying child or married (`Worksheet 18A`): `round_dollars(us.f1040.l27a * 50%)`. If unmarried without child (`Worksheet 18A.1`): `us.f1040.l27a`. (`$0` if investment income `> $11,950` per Line 1e.) | dollars | `f502 (2025)` Line 1e, 22; `resident_booklet (2025)` p. 5, 14 |
| `md.f502.l23` | State Poverty Level Credit | If not FS 6 and `max(l7, earned_income) < poverty_guideline(household_size)` and `l21 + l21a + l21b > l22`: `round_dollars(earned_income * 5%)` | dollars | `f502 (2025)` Line 23; `resident_booklet (2025)` p. 15 (`Worksheet 18B`) |
| `md.f502.l26` | Total nonrefundable state credits | `l22 + l23 + l24 + l25` | dollars | `f502 (2025)` Line 26 |
| `md.f502.l27` | Maryland tax after credits | `max(0, l21 + l21a + l21b - l26)` | dollars | `f502 (2025)` Line 27 |
| `md.f502.l28` | Local income tax | If `md.county` is unset or `md.f502.l20 == $0`: `$0`. Else `eval_local_tax(md.county, md.f502.l20, filing_status).round_dollars()` (flat rate for 22 subdivisions incl. Dorchester `3.30%`; Anne Arundel Tax Table `<$100k` / Worksheet `19D` `>=$100k`; Frederick bracket-rate Worksheet `19A`) | dollars | `f502 (2025)` Line 28; `resident_booklet (2025)` p. ii, 17, 34–44; `tax_alert_brfa (2025)` p. 1–2 |
| `md.f502.l29` | Local earned income credit | `round_dollars(us.f1040.l27a * 10 * local_rate)` (Anne Arundel uses `.0270` -> `27%` of federal EIC; Frederick uses `Worksheet 19A` rate, `2.25%` when `l20 <= $25k`; `$0` if `md.county` unset) | dollars | `f502 (2025)` Line 29; `resident_booklet (2025)` p. 18 (`Worksheet 19B`) |
| `md.f502.l30` | Local poverty level credit | If eligible for State Poverty Level Credit (`Worksheet 18B` eligible): `round_dollars(earned_income * local_rate)` (Anne Arundel uses `.0270`; Frederick uses `Worksheet 19A` rate; `$0` if `md.county` unset) | dollars | `f502 (2025)` Line 30; `resident_booklet (2025)` p. 18 (`Worksheet 19C`) |
| `md.f502.l32` | Total local credits | `l29 + l30 + l31` | dollars | `f502 (2025)` Line 32 |
| `md.f502.l33` | Local tax after credits | `max(0, l28 - l32)` | dollars | `f502 (2025)` Line 33 |
| `md.f502.l34` | Total Maryland and local tax | `l27 + l33` | dollars | `f502 (2025)` Line 34 |
| `md.f502.l40` | Total MD tax, local tax, and contributions | `l34 + sum(l35..l39)` | dollars | `f502 (2025)` Line 40 |
| `md.f502.l41` | Total MD and local tax withheld | `sum_state_w2_withholding("MD") + sum_state_1099_withholding("MD")` | dollars | `f502 (2025)` Line 41; `resident_booklet (2025)` p. 18 |
| `md.f502.l43` | Estimated & extension payments | `md.estimated_payments` | dollars | `f502 (2025)` Line 43 |
| `md.f502.l44` | Refundable earned income credit | If qualifying child or married (`Worksheet 21A`): `max(0, round_dollars(us.f1040.l27a * 45%) - (l21 + l21a + l21b))`. If unmarried without child (`Worksheet 18A.1`): `max(0, us.f1040.l27a - (l21 + l21a + l21b))`. | dollars | `f502 (2025)` Line 44; `resident_booklet (2025)` p. 14, 18–19 |
| `md.f502.l46` | Total payments and credits | `l41 + l42 + l43 + l44 + l45` | dollars | `f502 (2025)` Line 46 |
| `md.f502.l47` / `l52` | Balance due / Total amount due | `max(0, l40 - l46)` | dollars | `f502 (2025)` Lines 47, 52 |
| `md.f502.l48` / `l50` | Overpayment / Refund | `max(0, l46 - l40)` | dollars | `f502 (2025)` Lines 48, 50 |
| `md.summary.agi` | Maryland Adjusted Gross Income (summary) | `md.f502.l16` | dollars | `StateSummaryConfig` |
| `md.summary.total_tax` | Total Maryland + local tax (summary) | `md.f502.l34` | dollars | `StateSummaryConfig` |
| `md.summary.refund_or_owed` | Maryland refund (+) or owed (-) | `md.f502.l46 - md.f502.l40` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **BRFA 2025 (Chapter 604, Acts of 2025) TY2025 Enactments (`tax_alert_brfa (2025)`, `resident_booklet (2025)`):**
   - **New Upper Brackets (`p. 14, 33`):** Added `6.25%` (`$500,001–$1,000,000` Schedule I / `$600,001–$1,200,000` Schedule II) and `6.50%` (`>$1,000,000` Schedule I / `>$1,200,000` Schedule II). Note: `Booklet p. 33` Schedule I Row 5 prints a typographical label `"At least $250,001 but not over $1,000,000"`, while Column (b) subtracts `$500,000.00` and `p. 14` & `Tax Alert p. 2` confirm the bracket starts at `$500,001`.
   - **2% Capital Gains Surtax (`Form 502CG`, `tb58 (2025)`):** Applies when `FAGI > $350,000` (all filing statuses, no marriage penalty adjustment) and `us.f1040.l7a > 0`, taxing non-exempt net capital gains at an additional `2%`. Exemptions on `Form 502CG` Lines 2–7 (primary residence sold for `<$1,500,000`, retirement savings plan assets, qualifying farming livestock if `>50%` gross income from farming/ranching, conservation easements, IRC § 179 property, nonprofit affordable housing) are entered via `md.f502cg.exempt_gains`.
   - **Flat Standard Deduction (`p. 13`, `Tax Alert p. 3`):** Replaced the prior 15% income-based standard deduction range with flat amounts: **`$3,350`** (`single`, `mfs`, `dependent`) and **`$6,700`** (`mfj`, `hoh`, `qss`).
   - **Itemized Deduction Phase-out (`Worksheet 14A`, `p. 12–13`):** Itemized deductions (federal Schedule A minus state/local income taxes) are reduced by `7.5%` of FAGI exceeding `$200,000` (`$100,000` MFS). Unlike Virginia, Maryland allows electing the Standard Deduction even if itemizing federally (`Instruction 16`). If itemizing on MD (`us.f1040.itemizes == true` and `md.use_standard_deduction != true`), Tier 1 emits `Diagnostic::unsupported` (`md.itemized_deductions`).
   - **Local Rate Cap Raised to `3.30%`:** Dorchester County retroactively increased its TY2025 local rate to **`3.30%`**. Allegany (`3.03%`) and Kent (`3.20%`) did not rise until TY2026 (`Tax Alert p. 2`).
2. **Exemptions & Worksheet `13C` (`p. 4–5, 10`):**
   - Chart `10A` phase-down on `$3,200` personal/dependent exemptions:
     - Single/MFS: `<= $100k` -> `$3,200`; `($100k, $125k]` -> `$1,600`; `($125k, $150k]` -> `$800`; `>$150k` -> `$0`.
     - MFJ/HOH/QSS: `<= $150k` -> `$3,200`; `($150k, $175k]` -> `$1,600`; `($175k, $200k]` -> `$800`; `>$200k` -> `$0`.
     - Dependent taxpayer (`FS 6`): `$0` personal exemption (Box A).
   - **Worksheet `13C` (`p. 10`):** Taxpayers with U.S. government obligations (`Form 502SU Line ab`) recompute Chart `10A` using `FAGI - md.f502su.ab`, allowing any resulting exemption increase.
   - Age 65+ (born `<= 1960-12-31`) and blind `$1,000` exemptions (Box B) are **never** phased out by income (`Chart 10A`).
3. **Pension Exclusion (`Worksheet 13A`, `p. 6, 8`):**
   - TY2025 max exclusion is **`$41,200`** per eligible spouse (age `65+` on Dec. 31, 2025, or totally disabled, or spouse totally disabled), reduced dollar-for-dollar by that spouse's **total** Social Security / Railroad Retirement benefits (`us.ssa-1099.*.box5` / `us.rrb-1099.*.box5`), and capped at qualifying IRC § 401(a)/403/457(b) pension income (IRAs/Roth IRAs/SEPs do **not** qualify).
4. **Two-Income Married Couple Subtraction (`Worksheet 13D`, `p. 10, 13`):**
   - MFJ only; requires separate attribution of FAGI, additions, and Lines 8–13 subtractions between spouses (derived from `owner` boxes or `md.spouse_net_income`). Taxable Social Security/RR (`us.f1040.l6b`) is attributed proportionally to each spouse's `ssa-1099.*.box5` / `rrb-1099.*.box5` so `md.f502.l11` cancels it identically to `$0` net on `Worksheet 13D`. Emits `Diagnostic::unsupported` (`md.spouse_net_income_ambiguous`) on MFJ returns with unattributed non-wage income unless `md.spouse_net_income` is provided.
5. **County / Local Income Tax & Conformance (`Instruction 19`, `p. ii, 17, 34–44`; `t4a-testkit` Checks 3, 5, 6, 8):**
   - **22 flat-rate subdivisions** (including Baltimore City `3.20%` and Dorchester `3.30%`): `round_dollars(Line 20 * rate)`.
   - **Anne Arundel County**: Progressive marginal schedule (`2.70%` / `2.94%` / `3.20%`) using the Anne Arundel County Tax Table (`<$100k`: `$0` at `Line 20 == $0`, `$1` for `$1–$50`, `$2` for `$50–$100`, `$50` midpoint brackets for `$100–$100,000`) or Worksheet `19D` (`>=$100k`).
   - **Frederick County**: Tiered rate lookup (`2.25%` / `2.75%` / `2.96%` / `3.20%`) applied to total `Line 20` on `Local Tax Worksheet 19A`.
   - **Unset `md.county` Conformance Rule (`Checks 3, 5, 6, 8`):** `t4a-testkit` Checks 3, 5, 6, and 8 populate only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob`, `us.eic.opt_out`, and `md.residency = "full_year_resident"` without setting `md.county`. Therefore:
     - When `md.county` is **unset** (`Absent` / empty) and taxable net income `md.f502.l20 == $0`: `md.f502.l28 = $0`, and **no** `Severity::Error` or `Severity::Unsupported` diagnostic is emitted (Check 3 `$0`-income baseline and Check 8 baseline pass cleanly).
     - When `md.county` is **unset** (`Absent` / empty) and `md.f502.l20 > $0` (e.g., Check 5 withholding linearity and Check 6 `$0..$1M` monotonicity sweeps when `md.county` is not populated): `md.f502.l28` evaluates to `$0` and emits only `Severity::Warning` (`md.county`) — **never** `Severity::Error` or `Severity::Unsupported` and never silently guessing a county rate.
     - When `md.county` is set to an **unrecognized / invalid** non-empty string (or `md.local_tax_applicable == false` on a `full_year_resident` with `md.f502.l20 > $0`), `md.scope` emits `Diagnostic::unsupported` (`md.local_tax`).
     - When `md.residency != "full_year_resident"`, `md.scope` must NOT emit `md.local_tax` for unset `md.county` or `md.local_tax_applicable = false`, ensuring boundary fixtures such as `md-nonresident-505-boundary.toml` emit strictly `["md.form505"]`.
6. **Tax-Exempt Interest Ambiguity Guard:**
   - If `sum(us.1099-int.*.box8) > 0` and `md.adj.non_md_muni_interest` is absent, emit `Diagnostic::unsupported` (`md.non_md_muni_interest`).
7. **Out-of-Scope Boundaries (`md.scope`, `Diagnostic::unsupported`, Check 8):**
   - `md.residency == "part_year_resident"` -> `md.part_year_resident`
   - `md.residency == "nonresident"` -> `md.form505`
   - `md.other_state_credit_claimed == true` -> `md.form502cr_osc`
   - `us.f1040.itemizes == true && !md.use_standard_deduction` -> `md.itemized_deductions`
   - `md.unsupported.*` -> `md.unsupported` (including `md.unsupported.test` for `t4a-testkit` Check 8 export refusal)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/md/md-single-w2-montgomery.toml` | Single MD resident (Montgomery `3.20%`), W-2 `$85,000` (`$6,000` MD withheld) | `md.f502.l16 = 85000`, `md.f502.l17 = 3350`, `md.f502.l19 = 3200`, `md.f502.l20 = 78450`, `md.f502.l21 = 3675`, `md.f502.l28 = 2510`, `md.f502.l34 = 6185`, `md.summary.refund_or_owed = -185` |
| `fixtures/states/2025/md/md-mfj-dependents-dorchester-two-income.toml` | MFJ (Dorchester `3.30%`), 2 dependents, W-2s `$110,000` + `$55,000` (`$9,000` MD withheld) | `md.f502.l14 = 1200`, `md.f502.l16 = 163800`, `md.f502.l17 = 6700`, `md.f502.l19 = 6400`, `md.f502.l20 = 150700`, `md.f502.l21 = 7108`, `md.f502.l28 = 4973`, `md.f502.l34 = 12081`, `md.summary.refund_or_owed = -3081` |
| `fixtures/states/2025/md/md-senior-ss-pension-exclusion.toml` | MFJ both 65+ (Howard `3.20%`), `$40,000` SS (`$24k`+`$16k`), `$42,000` 401(a) pension, `$8,000` interest | `us.f1040.l6b = 28100`, `md.f502.l10a = 17200`, `md.f502.l11 = 28100`, `md.f502.l16 = 32800`, `md.f502.l19 = 8400`, `md.f502.l20 = 17700`, `md.f502.l21 = 789`, `md.f502.l28 = 566`, `md.f502.l34 = 1355` |
| `fixtures/states/2025/md/md-investor-cg-surtax-treasury.toml` | Single (Montgomery `3.20%`), W-2 `$420,000`, `$5,000` bank int, `$20,000` Treasury int, `$200,000` LTCG (`$45,000` withheld) | `md.f502.l13 = 20000`, `md.f502.l16 = 625000`, `md.f502.l20 = 621650`, `md.f502.l21 = 34738`, `md.f502.l20a = 200000`, `md.f502.l21b = 4000`, `md.f502.l28 = 19893`, `md.f502.l34 = 58631`, `md.summary.refund_or_owed = -13631` |
| `fixtures/states/2025/md/md-anne-arundel-progressive-local.toml` | Single (Anne Arundel progressive `2.70%`/`2.94%`), W-2 `$120,000` (`$8,000` MD withheld) | `md.f502.l19 = 1600`, `md.f502.l20 = 115050`, `md.f502.l21 = 5450`, `md.f502.l28 = 3262`, `md.f502.l34 = 8712`, `md.summary.refund_or_owed = -712` |
| `fixtures/states/2025/md/md-nonresident-505-boundary.toml` | Nonresident (`md.residency = "nonresident"`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["md.form505"]`) |

## Changes from prior year

- **BRFA 2025 (Chapter 604, Acts of 2025) State Brackets (`tax_alert_brfa (2025)` p. 2):** Added `6.25%` (`$500,001–$1,000,000` Sch. I / `$600,001–$1,200,000` Sch. II) and `6.50%` (`>$1,000,000` Sch. I / `>$1,200,000` Sch. II) top marginal brackets.
- **2% Capital Gains Surtax (`f502cg (2025)`, `tb58 (2025)`):** New `2%` surtax on non-exempt net capital gains when FAGI exceeds `$350,000`.
- **Flat Standard Deduction (`tax_alert_brfa (2025)` p. 3):** Replaced the prior 15% phase-in standard deduction with flat `$3,350` (Single/MFS/Dependent) and `$6,700` (MFJ/HOH/QSS).
- **Itemized Deduction Phase-out (`Worksheet 14A`):** New `7.5%` reduction of itemized deductions for FAGI above `$200,000` (`$100,000` MFS).
- **Local Rate Updates (`tax_alert_brfa (2025)` p. 1–2):** Local rate cap increased from `3.20%` to `3.30%` (Dorchester retroactively increased to `3.30%` for TY2025; Anne Arundel middle bracket increased to `2.94%`; Cecil `2.74%`, Calvert & St. Mary's `3.20%`).
- **Pension Exclusion (`Worksheet 13A`, `p. 6`):** TY2025 maximum exclusion is `$41,200`.

## Open questions

- **Tax Rate Schedule I Typo in Booklet (`resident_booklet (2025)` p. 33):** Schedule I Row 5 prints `"At least $250,001 but not over $1,000,000"`, whereas Column (b) subtracts `$500,000.00` and Booklet p. 14 and `tax_alert_brfa (2025)` p. 2 state `$500,001 - $1,000,000`. Implementation uses `$500,000` as the `over` threshold (`6.25%`).
- **Frederick County Local Tax Cliff (`resident_booklet (2025)` p. ii, 17):** Unlike Anne Arundel County (which specifies cumulative base + marginal excess on Worksheet `19D`), `Instruction 19` directs Frederick County taxpayers to look up a single rate (`2.25%`/`2.75%`/`2.96%`/`3.20%`) and multiply total `Line 20` on `Worksheet 19A`. Tier 1 implements `Worksheet 19A` literally for Frederick County.

## Verification Log

- **Source & Hash Verification**: Verified all 10 sources in `research/sources/md-2025.toml` via `cargo xtask fetch-sources --filter md-2025.toml` against `$T4A_CACHE_DIR`.
- **Primary PDF Audit (`pymupdf`)**: Independently verified from cached primary sources:
  - **BRFA 2025 State Brackets, Surtax & Deductions**: Verified Schedule I (`6.25%` `$500,001–$1M`, `6.50%` `>$1M`) and Schedule II (`6.25%` `$600,001–$1.2M`, `6.50%` `>$1.2M`) on `resident_booklet (2025)` p. 14, 33 and `tax_alert_brfa (2025)` p. 2; 2025 MD Tax Table (`<$100k`, `$50` midpoint brackets, verified `$17,700 -> $789` on p. 27 and `$78,450 -> $3,675` on p. 31, fixing fixture citation in `md-single-w2-montgomery.toml`); 2% Capital Gains Surtax (`Form 502CG`, FAGI `> $350,000`); flat standard deduction (`$3,350`/`$6,700`, `p. 13`, `tax_alert_brfa` p. 3); and `7.5%` itemized deduction phaseout above `$200k`/`$100k` (`p. 12–13`).
  - **Exemptions, Pension Exclusion & Credits**: Verified Chart `10A` (`$3,200` -> `$1,600` -> `$800` -> `$0`, `p. 4`), Worksheet `13C` U.S.-obligation exemption adjustment (`p. 10`), `$1,000` age `65+` (born `<= 1960-12-31`)/blind exemptions (`p. 5`), `Form 502B` dependent age `65+` additional `$3,200` exemption (`p. 5`), Pension Exclusion `Worksheet 13A` (`$41,200` max minus total SS/RR, `p. 6, 8`), Two-Income Subtraction `Worksheet 13D` (`$1,200` max, `p. 10`), State/Local/Refundable EIC (`50%`/`45%`/`100%`, `Form 502 Line 1e` `$11,950` investment income cap), and Poverty Level Credit (`5%`, `$15,650..$54,150`, `+$5,500`, `p. 15, 18–19`).
  - **All 24 Local Tax Subdivisions**: Independently verified every county and Baltimore City rate in `params/md.toml` against `resident_booklet (2025)` p. ii, 17, 34–44 and `tax_alert_brfa (2025)` pp. 1–2, including Dorchester `3.30%`, Allegany `3.03%`, Kent `3.20%`, Cecil `2.74%`, Anne Arundel (`2.70%`/`2.94%`/`3.20%` Tax Table & Worksheet `19D`), and Frederick (`2.25%`/`2.75%`/`2.96%`/`3.20%` Worksheet `19A`).
  - **Conformance Readiness (`t4a-testkit` Checks 3, 5, 6, 8)**: Updated `md.county` handling so unset `md.county` returns `$0` local tax with at most `Severity::Warning` (never `Error`/`Unsupported`), ensuring Check 3 `$0`-income baseline, Check 5 withholding linearity, Check 6 `$0..$1M` monotonicity, and Check 8 `export_refuses_unsupported` pass cleanly.
- **Z3 Formal & Fixture Verification**: Verified `params/md.toml` and all 6 `md` fixtures parse via `tomllib`; `python formal/z3/verify_brackets.py` passed (`0` failures); federal-only `t4a check` passed on all 6 `md` fixtures (`0` unread facts, exact federal matches); hand-verified all 5 numeric MD fixtures and `md-nonresident-505-boundary.toml` (`expected_unsupported = ["md.form505"]`).

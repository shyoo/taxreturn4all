# Federal Phase-4 Forms & Rules Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `phase4-forms`: `f8829` (Expenses for Business Use of Your Home — Parts I–IV & Schedule C Line 30 Simplified Method), `schh` (Schedule H Household Employment Taxes — Parts I–IV -> `us.sch2.l17a`), `f5695` (Form 5695 Carryforward of Residential Energy Credit & P.L. 119-21 `§§ 25C/25D` Termination), and `f2210` `Schedule AI` (Annualized Income Installment Method — Part I Lines 1–27 & Part II Lines 28–36), plus `schc` / `sch2` / `sch3` / `sch8812` / `scha` Phase-4 integration |
| Sources | **2026 Primary & Draft:** `irs.f8829.2026` (final 2026), `irs.dft.i8829.2026`, `irs.f1040sc.2026` (final 2026), `irs.dft.i1040sc.2026`, `irs.dft.f1040sh.2026`, `irs.dft.i1040sh.2026`, `irs.p926.2026` (final 2026), `irs.p15.2026` (final 2026), `irs.dft.f5695.2026`, `irs.dft.i5695.2026`, `irs.dft.f2210.2026`, `irs.p505.2026` (final 2026), `irs.dft.i1040gi.2026`, `irs.dft.f1040.2026`, `irs.dft.f1040s1a.2026`, `irs.dft.f1040sa.2026`, `irs.dft.f1040s2.2026`, `irs.dft.f1040s3.2026`, `irs.dft.f6251.2026`, `irs.rp-25-32.2025`, `congress.pl119-21.2025`, `congress.usc26.2026`<br>**Continuous-Use / Structural Baseline References:** `irs.rp-13-13.2013` (Rev. Proc. 2013-13 safe harbor), `irs.i2210.2025` (structural Schedule AI instructions; live `i2210--dft.pdf` still serves 2025) |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | **verified** (independent two-person verification completed 2026-11-26) |
| Scope | partially supported (Phase-4 Federal TY2026 rules verified against pinned 2026 final/draft forms, Pub 15/926/505, `Rev. Proc. 2013-13`, and `P.L. 119-21`; explicit `Unsupported` boundaries documented below) |

## Verified

- **Status:** **Verified** (2026-11-26, independent two-person verification).
- **Primary Sources Cross-Checked (from `research/cache/`):** `irs.f8829.2026`, `irs.dft.i8829.2026`, `irs.f1040sc.2026`, `irs.dft.i1040sc.2026`, `irs.rp-13-13.2013`, `irs.dft.f1040sh.2026`, `irs.dft.i1040sh.2026`, `irs.p926.2026`, `irs.p15.2026`, `irs.dft.f1040s2.2026`, `irs.dft.f5695.2026`, `irs.dft.i5695.2026`, `irs.dft.f1040s3.2026`, `irs.i1040s8.2025`, `irs.dft.f2210.2026`, `irs.p505.2026`, `irs.i2210.2025`, `irs.dft.f1040.2026`, `irs.dft.f1040s1a.2026`, `irs.dft.f1040sa.2026`, `irs.dft.f6251.2026`, `irs.dft.i1040gi.2026`, `irs.rp-25-32.2025`, `congress.pl119-21.2025`, and `congress.usc26.2026`.
- **Verified Key Parameters & Routing:**
  - **Form 8829 / Sch C `l30`:** `$40,400` (`$20,200` MFS) SALT cap phased down `30%` over `$505,000` (`$252,500` MFS) to `$10,000` (`$5,000` MFS) (`P.L. 119-21 § 70120`, `i8829` Line 11 WS + Iteration Instructions); MIP (`§ 70108`, Lines 10/16); MACRS 39-yr `2.564%` (pre-2026) and `[2.461%..0.107%]` (2026 Jan–Dec); simplified `$5/sq ft` up to `300 sq ft` (`$1,500` max, `Rev. Proc. 2013-13`).
  - **Schedule H -> `us.sch2.l17a`:** `$3,000` cash wage threshold (`Line A`); `$184,500` SS cap (`12.4%`); `2.9%` Medicare (no cap); `0.9%` Add'l Medicare WH (`> $200,000`); `$1,000` quarterly / `$7,000` (`6.0% - 5.4% = 0.6%`) FUTA; `$340/mo` transit/parking; draft `CA 0.015` credit reduction (`Unsupported`); routed to `us.sch2.l17a` (confirming `sch2.rs` / `f2210.rs` already use `l17a`, not `l9`).
  - **Form 5695 -> `us.sch3.l5a`:** `§ 25C` terminated (`placed in service > 2025-12-31`, `P.L. 119-21 § 70505`, Sch 3 `l5b` reserved); `§ 25D` new expenditures terminated (`made > 2025-12-31`, `§ 70506`), `§ 25D(c)` 2025 carryforward preserved on 2026 Form 5695 Lines 1–4 -> `us.sch3.l5a`; `sch8812.l13` must exclude `sch3.l5a` and gate/implement `Worksheet B` when `ctc_count > 0` (`Sch 8812 l4 > 0`).
  - **Schedule AI (Form 2210) -> `us.f2210.l10.<a..d>`:** Factors `4 / 2.4 / 1.5 / 1`, applicable `%` `22.5% / 45% / 67.5% / 90%`, SS caps `$46,125 / $76,875 / $123,000 / $184,500`, SE rates `0.496 / 0.2976 / 0.186 / 0.124` & `0.116 / 0.0696 / 0.0435 / 0.029`, QDCGT `0%` `$49,450 / $98,900 / $66,200` & `15%` `$545,500 / $613,700 / $306,850 / $579,600`, and `§ 170(p)` / `§ 68` `Unsupported` gates pending final `i2210 (2026)`.
- **Independent Python `Decimal` (`ROUND_HALF_UP`) Audit & Corrections Applied:** Corrected Example 1 carryover `l36` (`$2,750 -> $3,000`), Example 4 `l9a` QBI taxable-income ceiling (`20% * (l3 - l8)`) and resulting `l13/l14/l17/l21/l27.<a..d>` values, clarified Example 3 `ctc_count == 0` / `Worksheet B` trigger on `sch8812.l13`, and documented `sch1a.l37/l38` vs draft `l43/l44` numbering in `t4a-fed-2026`.

---

## Pre-Release, Numbering & Rounding Conventions

1. **Primary Authority Coverage:**
   - **Form 8829 & Schedule C Line 30:** Official final **`irs.f8829.2026`** (Created 4/15/26) and **`irs.f1040sc.2026`** (Created 5/15/26) are published alongside draft **`irs.dft.i8829.2026`** (Jul 24, 2026) and **`irs.dft.i1040sc.2026`**. Form 8829 incorporates `P.L. 119-21` **mortgage insurance premiums** (`§ 70108`, Lines 10/16) and the **`$40,400` (`$20,200` MFS) SALT cap** (`§ 70120`, Line 11 Worksheet + Iteration Instructions). The simplified method (`$5/sq ft` up to `300 sq ft` = `$1,500`) remains governed by **`irs.rp-13-13.2013`** (`Rev. Proc. 2013-13`) and **`irs.dft.i1040sc.2026`** (pp. 11–13).
   - **Schedule H:** Draft **`irs.dft.f1040sh.2026`** (Created 5/8/26), draft **`irs.dft.i1040sh.2026`** (Nov 16, 2026), final **`irs.p926.2026`**, and final **`irs.p15.2026`** establish the TY2026 per-employee cash wage threshold of **`$3,000`**, **`$184,500`** Social Security wage base (`6.2% + 6.2%`), unlimited Medicare (`1.45% + 1.45%`), `0.9%` Additional Medicare Tax withholding above **`$200,000`**, **`$7,000`** FUTA base (`6.0% - 5.4% = 0.6%`), and **`us.sch2.l17a`** routing (shifted from `l9` in TY2025 per `irs.dft.f1040s2.2026`). Credit-reduction states (`CA` `0.015` in draft `i1040sh` Worksheet 2) and Section B multi-state/late SUTA remain explicit `Unsupported` boundaries pending final `i1040sh (2026)` certification.
   - **Form 5695:** Draft **`irs.dft.f5695.2026`** (Created 4/1/26) and draft **`irs.dft.i5695.2026`** (Aug 27, 2026) rename the form **"Carryforward of Residential Energy Credit"** with only **Lines 1–4**: `P.L. 119-21 § 70505` terminates `§ 25C` after Dec 31, 2025 (`placed in service`, Schedule 3 Line 5b reserved), and `§ 70506` terminates `§ 25D` for new `expenditures made` after Dec 31, 2025, while preserving **`§ 25D(c)` carryforwards** from 2025 Form 5695 Line 16 -> 2026 Line 1 -> Schedule 3 Line 5a (`us.sch3.l5a`).
   - **Schedule AI (Form 2210):** Draft **`irs.dft.f2210.2026`** (Created 4/16/26, p. 3) and final **`irs.p505.2026`** (Worksheets 2-2 through 2-11) provide TY2026 Schedule AI Part I (`l1..l27`) and Part II (`l28..l36`, prorated SS caps **`$46,125 / $76,875 / $123,000 / $184,500`**), including **Line 9b** (`Additional deductions` from Schedule 1-A). Because live `i2210--dft.pdf` still serves TY2025, `irs.i2210.2025` (pp. 8–10) is used for unchanged structural rules, and the `§ 170(p)` non-itemizer charity interaction (Worksheet 2-9 Line 7 vs Form 2210 Line 7) is gated as an explicit `Unsupported` boundary until final `i2210 (2026)` publishes.
2. **Whole-Dollar & Rational Arithmetic:** All computations use exact `t4a_money::Money` / `Rate` (`Decimal`, `ROUND_HALF_UP`, `$0.50` rounds up; `clippy::float_arithmetic` denied). Intermediate percentage/ratio multipliers remain exact rationals until the form line boundary (`Money::round_dollars()`), except where a worksheet explicitly specifies decimal precision (e.g., Form 8829 `l6` decimal, Schedule C SMW `l3c` to 2 decimal places).

---

## 1. Form 8829 & Schedule C Line 30 — Business Use of Home (`f8829`, `schc`)

### 1A. Method Election, Shared/Multi-Home Rules & Simplified Method (`Rev. Proc. 2013-13`)

Per `irs.rp-13-13.2013` (`Rev. Proc. 2013-13`), `irs.f1040sc.2026` (Line 30), and `irs.dft.i1040sc.2026` (pp. 11–13):

1. **Annual Irrevocable Election (`Rev. Proc. 2013-13 § 4.03`):**
   - Taxpayer selects `us.schc.<n>.home.method` in `{none, simplified, form8829}` per business/home. Election of the simplified method on a timely original return is **irrevocable** for that year, but may change year-to-year without IRS consent (`§ 4.03`).
   - **Multi-Business Same Home (`§ 4.08(6)`):** If a taxpayer operates `> 1` business in the same home and elects `simplified`, the simplified method applies to **all** such businesses in that home, sharing a combined **`300` sq ft** maximum (`i1040sc` p. 11).
   - **Multi-Home Same Year (`§ 4.08(7)`):** Taxpayer may elect `simplified` for **at most one home** in 2026; any second home used for business in 2026 requires Form 8829 (`i1040sc` p. 11).
2. **Simplified Method Inputs & Worksheet (`us.schc.<n>.ws.sm.*`, `irs.dft.i1040sc.2026`, pp. 11–13):**
   - **Inputs:** `us.schc.<n>.home.method` (`none | simplified | form8829`), `us.schc.<n>.home.total_sqft` (Integer, `l30.a`), `us.schc.<n>.home.area_sqft` (Integer, full-year shortcut) or `us.schc.<n>.home.monthly_sqft[1..12]` (Integers; `0` if `< 15` days business use in that month), `us.schc.<n>.home.all_income_from_home` (Bool, default `true`), `us.schc.<n>.home.daycare_nonexclusive` (Bool), `us.schc.<n>.home.prior_operating_carryover` (Money, `2025 Form 8829 l43`), `us.schc.<n>.home.prior_depreciation_carryover` (Money, `2025 Form 8829 l44`).

| Line / Fact ID | Label (abbreviated) | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.schc.<n>.l29` | Tentative profit or (loss) | `us.schc.<n>.l7 - us.schc.<n>.l28` (where `l28` excludes `exp.home_office` when `home.method != none`) | dollars | `irs.f1040sc.2026`, Line 29 |
| `us.schc.<n>.l30.a` | Simplified: total sq ft of home | `home.total_sqft` when `home.method == simplified` | integer | `irs.f1040sc.2026`, Line 30 |
| `us.schc.<n>.l30.b` | Simplified: sq ft used for business | `us.schc.<n>.ws.sm.l2` when `home.method == simplified` | integer | `irs.f1040sc.2026`, Line 30 |
| `us.schc.<n>.ws.sm.l1` | SMW 1 Gross income limitation | `l29` (when `all_income_from_home == true`; plus home-use `Form 8949/4797` gains minus non-home `Form 8949/4797` losses -> `Unsupported` if non-zero) | dollars | `irs.dft.i1040sc.2026`, p. 12 |
| `us.schc.<n>.ws.sm.l2` | SMW 2 Allowable square footage | If full year unchanged: `min(300, area_sqft)`. If part-year / area change: exact average `sum_{m=1..12} min(monthly_sqft[m], 300) / 12` (`0` if `< 15` days in month) | rational (`floor` / exact through `l4`) | `irs.rp-13-13.2013 § 4.08(4)`, pp. 8–9; `irs.dft.i1040sc.2026`, pp. 11–13 |
| `us.schc.<n>.ws.sm.l3a` | SMW 3a Prescribed rate | `$5.00` (`us.param.home_office_simplified.rate_per_sqft`) | dollars | `irs.rp-13-13.2013 § 4.01(3)`; `irs.dft.i1040sc.2026`, p. 13 |
| `us.schc.<n>.ws.sm.l3b` | SMW 3b Daycare decimal | `1.0` (`daycare_nonexclusive == true` -> `Unsupported` unless Daycare Worksheet supplied) | decimal | `irs.dft.i1040sc.2026`, p. 13 |
| `us.schc.<n>.ws.sm.l3c` | SMW 3c Adjusted rate | `round_2_dec(l3a * l3b)` (`$5.00` when `l3b == 1.0`) | cents | `irs.dft.i1040sc.2026`, p. 13 |
| `us.schc.<n>.ws.sm.l4` | SMW 4 Tentative simplified amount | `l2 * l3c` | cents | `irs.dft.i1040sc.2026`, p. 13 |
| `us.schc.<n>.ws.sm.l5` | SMW 5 Allowable simplified deduction | `max(0, min(l1, round_dollars(l4)))`. Excess `max(0, l4 - l1)` is **permanently disallowed** (no carryover) | dollars | `irs.rp-13-13.2013 § 4.08(2)`, p. 8; `irs.dft.i1040sc.2026`, p. 13 |
| `us.schc.<n>.ws.sm.l6a`, `l6b` | SMW 6a/6b Prior Form 8829 carryovers | Informational only: `prior_operating_carryover`, `prior_depreciation_carryover` remain suspended and carry forward until next Form 8829 year | dollars | `irs.rp-13-13.2013 § 4.08(3)`, p. 8; `irs.dft.i1040sc.2026`, pp. 11–13 |
| `us.schc.<n>.l30` | Business use of home deduction | `ws.sm.l5` if `simplified`; `sum(f8829.*.l36 allocated to schc.<n>)` if `form8829`; `exp.home_office` if `none` (legacy direct input). `l31 = l29 - l30` | dollars | `irs.f1040sc.2026`, Lines 30–31 |

- **Simplified Method Interaction Rules (`Rev. Proc. 2013-13 §§ 4.04–4.07`):**
  - Itemizers deduct 100% of otherwise-allowable home mortgage interest, MIP, real estate taxes, and casualty losses on Schedule A (`§ 4.04`).
  - Home depreciation is deemed **$0** (`§ 4.06`); if switching to Form 8829 in a later year, the taxpayer must use the Pub 946 optional MACRS depreciation table (`§ 4.07`; `irs.dft.i8829.2026`, p. 6 Example).

### 1B. Regular Method — Form 8829 (`irs.f8829.2026`, `irs.dft.i8829.2026`)

One Form 8829 instance per home (`us.f8829.<h>.*`, `h = 0, 1, ...`) linked to Schedule C business `schc_idx` (or allocated across multiple Schedule C businesses per `i8829` p. 6).

#### Inputs (`us.f8829.<h>.*`)
- `schc_idx` (Integer, target Schedule C instance), `business_sqft`, `total_sqft`, `is_daycare_nonexclusive` (Bool), `daycare_days`, `daycare_hours_per_day`, `daycare_days_available` (Integer, default `365`).
- Direct `(a)` and Indirect `(b)` expenses: `casualty_loss_{a,b}`, `mortgage_interest_home_total`, `mip_home_total`, `mip_is_qualified_post2006` (Bool), `mip_is_acquisition_debt` (Bool), `real_estate_taxes_home_total`, `insurance_{a,b}`, `rent_{a,b}`, `repairs_{a,b}`, `utilities_{a,b}`, `other_{a,b}`, `prior_operating_carryover` (`l25`), `prior_depreciation_carryover` (`l31`), `non_home_alloc_gain` / `non_home_alloc_loss`.
- Part III Depreciation inputs: `home_adjusted_basis`, `home_fmv_at_first_use`, `land_value_at_first_use`, `first_business_use_date` (`YYYY-MM-DD`), `has_post_start_improvements` (Bool), `is_qpp_sec168n` (Bool), `prior_table_depreciation_rate` (optional Rate).

#### Form 8829 Lines (`us.f8829.<h>.*`, `irs.f8829.2026`, p. 1)

| Line ID | Part & Label | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f8829.<h>.l1`, `l2`, `l3` | Part I: Area & base % | `l1 = business_sqft`, `l2 = total_sqft`, `l3 = l1 / l2` (exact rational; `l2 <= 0` -> Error) | exact % | `irs.f8829.2026`, Lines 1–3; `irs.dft.i8829.2026`, p. 2 |
| `us.f8829.<h>.l4..l6` | Part I: Daycare hours ratio | If `!is_daycare_nonexclusive`: blank. Else `l4 = daycare_days * daycare_hours_per_day`, `l5 = 8760` (or `24 * daycare_days_available`), `l6 = l4 / l5` | decimal | `irs.f8829.2026`, Lines 4–6; `irs.dft.i8829.2026`, p. 2 |
| `us.f8829.<h>.l7` | Part I: Business percentage | If `is_daycare_nonexclusive`: `l3 * l6`; else `l3` | exact % | `irs.f8829.2026`, Line 7; `irs.dft.i8829.2026`, p. 2 |
| `us.f8829.<h>.l8` | Part II: Gross income limit | `us.schc.<schc_idx>.l29 + non_home_alloc_gain - non_home_alloc_loss` | dollars | `irs.f8829.2026`, Line 8; `irs.dft.i8829.2026`, pp. 2–3 |
| `us.f8829.<h>.l9.{a,b}` | Part II: Casualty losses (Tier 1) | Direct `(a)` / Indirect `(b)` personal-limit-allowed casualty loss (`Unsupported` if `> $0`) | dollars | `irs.f8829.2026`, Line 9; `irs.dft.i8829.2026`, p. 3 |
| `us.f8829.<h>.l10.b` | **UPDATED 2026 (`§ 70108`):** Deductible mortgage interest + MIP | If `!us.f1040.itemizes`: **`$0`** (full `mortgage_interest_home_total + mip_home_total` goes to `l16.b`). If `us.f1040.itemizes`: Step 1 allowable Schedule A mortgage interest attributable to this home + Step 1 allowable Schedule A MIP (`$100k/$50k` MFS AGI phaseout excluding home-office income/deductions). `(a)` is always `$0` (`i8829` p. 3). Personal `(1 - l7)` portion feeds Schedule A `l8a`/`l8d` | dollars | `irs.f8829.2026`, Line 10; `irs.dft.i8829.2026`, pp. 1, 3–4; `P.L. 119-21 § 70108` |
| `us.f8829.<h>.l11.{a,b}` | **UPDATED 2026 (`§ 70120`):** Real estate taxes | If `!us.f1040.itemizes`: **`$0`** (`real_estate_taxes_home_total` goes to `l17.b`). If `us.f1040.itemizes`: if total personal + home SALT `ws.l5 <= $10,000` (`$5,000` MFS), put `real_estate_taxes_home_total` in `l11.b` (`l11.a = $0`, `l17 = $0`). Else run **Line 11 Worksheet**: `ws.l6 = round(home_re_tax * l7)`; `ws.l7a = ws.l5 - ws.l6`; determine SALT cap `ws.l8` (`$40,400 / $20,200` MFS, reduced by `30%` over `$505k / $252.5k` SALT MAGI down to `$10k / $5k` via **Iteration Instructions** when phased); `ws.l9 = max(0, ws.l8 - ws.l7a)`; **`l11.a = min(ws.l6, ws.l9)`** (`ws.l10`); excess `ws.l11 = ws.l6 - l11.a` -> **`l17.a`**. Exclude `ws.l6` from Schedule A `l5b` | dollars | `irs.f8829.2026`, Line 11; `irs.dft.i8829.2026`, pp. 1, 4–5; `P.L. 119-21 § 70120` |
| `us.f8829.<h>.l12.{a,b}` | Tier 1 subtotals | `l12.a = l9.a + l11.a`; `l12.b = l9.b + l10.b + l11.b` | dollars | `irs.f8829.2026`, Line 12 |
| `us.f8829.<h>.l13`, `l14` | Allowable Tier 1 total | `l13 = round(l12.b * l7)`; `l14 = l12.a + l13` | dollars | `irs.f8829.2026`, Lines 13–14 |
| `us.f8829.<h>.l15` | Remaining limit after Tier 1 | `max(0, l8 - l14)` | dollars | `irs.f8829.2026`, Line 15 |
| `us.f8829.<h>.l16.{a,b}` | **UPDATED 2026:** Excess mortgage interest & MIP | If `!us.f1040.itemizes`: `l16.b = acquisition_mortgage_interest + qualified_mip`. If itemizes: `l16.b = max(0, acquisition_mortgage_interest - l10_mort) + max(0, qualified_mip - l10_mip)` | dollars | `irs.f8829.2026`, Line 16; `irs.dft.i8829.2026`, pp. 1, 5 |
| `us.f8829.<h>.l17.{a,b}` | **UPDATED 2026:** Excess real estate taxes | If `!us.f1040.itemizes`: `l17.b = real_estate_taxes_home_total`. If itemizes & Line 11 Worksheet used: `l17.a = ws.l11` (`ws.l6 - l11.a`), `l17.b = $0` | dollars | `irs.f8829.2026`, Line 17; `irs.dft.i8829.2026`, p. 5 |
| `us.f8829.<h>.l18..l22` | Operating expenses `(a)/(b)` | `l18` Insurance, `l19` Rent, `l20` Repairs & maintenance, `l21` Utilities, `l22` Other operating expenses | dollars | `irs.f8829.2026`, Lines 18–22 |
| `us.f8829.<h>.l23..l27` | Allowable operating expenses | `l23.{a,b} = sum(l16..l22.{a,b})`; `l24 = round(l23.b * l7)`; `l25 = prior_operating_carryover`; `l26 = l23.a + l24 + l25`; **`l27 = min(l15, l26)`** | dollars | `irs.f8829.2026`, Lines 23–27 |
| `us.f8829.<h>.l28` | Limit on casualty & depreciation | `l15 - l27` | dollars | `irs.f8829.2026`, Line 28 |
| `us.f8829.<h>.l29..l33` | Tier 3 casualty & depreciation | `l29 = excess_casualty_loss * l7`; `l30 = l42`; `l31 = prior_depreciation_carryover`; `l32 = l29 + l30 + l31`; **`l33 = min(l28, l32)`** | dollars | `irs.f8829.2026`, Lines 29–33 |
| `us.f8829.<h>.l34..l36` | Allowable home office deduction | `l34 = l14 + l27 + l33`; `l35 = casualty_portion(l14, l33)` (`Unsupported` if `> 0`); **`l36 = l34 - l35`** -> **`us.schc.<schc_idx>.l30`** | dollars | `irs.f8829.2026`, Lines 34–36; `irs.dft.i8829.2026`, p. 6 |
| `us.f8829.<h>.l37..l40` | Part III: Home depreciable basis | `l37 = min(home_adjusted_basis, home_fmv_at_first_use)`; `l38 = land_value_at_first_use`; `l39 = max(0, l37 - l38)`; `l40 = round(l39 * l7)` | dollars | `irs.f8829.2026`, Lines 37–40; `irs.dft.i8829.2026`, p. 6 |
| `us.f8829.<h>.l41`, `l42` | Part III: Depreciation % & amount | If `first_business_use_date` in `1993-05-13..=2025-12-31` (and active at year-end): **`2.564%`**. If in `2026` (39-yr MACRS mid-month): **`[2.461%, 2.247%, 2.033%, 1.819%, 1.605%, 1.391%, 1.177%, 0.963%, 0.749%, 0.535%, 0.321%, 0.107%]`** (Jan–Dec). **`l42 = round(l40 * l41)`** -> `l30` | dollars | `irs.f8829.2026`, Lines 41–42; `irs.dft.i8829.2026`, pp. 6–7 |
| `us.f8829.<h>.l43`, `l44` | Part IV: Carryover to 2027 | **`l43 = max(0, l26 - l27)`** (operating); **`l44 = max(0, l32 - l33)`** (excess casualty & depreciation) | dollars | `irs.f8829.2026`, Lines 43–44; `irs.dft.i8829.2026`, p. 7 |

- **Line 11 Worksheet Iteration Instructions (`irs.dft.i8829.2026`, pp. 4–5):** When itemizing and `ws.l5 > $10,000` (`$5,000` MFS), `ws.l7a < $40,400` (`$20,200` MFS), and SALT MAGI may exceed `$505,000` (`$252,500` MFS) depending on the Schedule C deduction itself: initialize `ws.l8 = $10,000` (`$5,000` MFS), evaluate `Form 8829 -> Sch C l31 -> Sch SE / Sch 1 / AGI -> Schedule A SALT cap`, update `ws.l8`, and iterate fixed-point updates until `|SALT_MAGI_k - SALT_MAGI_{k-1}| <= $1` (`i8829` p. 5 Step 4).
- **Schedule C Wiring Note (`crates/t4a-fed-2026/src/rules/schc.rs`):** Currently `schc.rs` adds `exp.home_office` into `us.schc.{idx}.l28` and computes `l31 = l7 - l28`. Phase-4 implementation must introduce `l29 = l7 - l28_before_home`, `l30` (from Simplified Method Worksheet or Form 8829 `l36`), and `l31 = l29 - l30`, preserving backward compatibility when `home.method` is unset and `exp.home_office` is directly entered.

### 1C. Form 8829 & Simplified Method `Unsupported` Boundaries

1. **Form 8829 `l9 > $0`, `l29 > $0`, or `l35 > $0`** (Casualty losses / Form 4684 personal & business coordination).
2. **Mixed Exclusive + Non-Exclusive Daycare** (`Special Computation for Certain Daycare Facilities`, `i8829` p. 2) and simplified-method non-exclusive daycare without pre-computed `Daycare Facility Worksheet` hours (`i1040sc` p. 13).
3. **`§ 168(n)` Qualified Production Property (`is_qpp_sec168n == true`, `Notice 2026-16`)**, pre-May 13, 1993 home business start, mid-year business-use termination before Dec 31, 2026, post-start home additions/improvements (`has_post_start_improvements == true`), and `Form 4562` Line 19j auto-population when first used in 2026 (`i8829` pp. 6–7).
4. **Partial Gross Income from Home** (`all_income_from_home == false`) or home-related `Form 8949 / 4797` gain/loss without explicit `l8` / `SMW l1` allocation; **Multi-home simplified election (`> 1` simplified home)**; **Tax-exempt housing / parsonage allowance** (`i8829` p. 2); **Partnership / Schedule F home office** (`Pub 587` worksheet, `i8829` p. 1).

---

## 2. Schedule H (Form 1040) — Household Employment Taxes (`schh`)

### 2A. Filing Gates, Employee Coverage & TY2026 Parameters

Per `irs.dft.f1040sh.2026`, `irs.dft.i1040sh.2026`, `irs.p926.2026`, `irs.p15.2026`, and `irs.dft.f1040s2.2026`:

| Parameter | TY2026 Value | Scope / Rule | Primary Citation |
| :--- | :--- | :--- | :--- |
| **Per-Employee Cash Wage Threshold (`Line A`)** | **`$3,000`** | If paid `>= $3,000` in 2026 to any one non-exempt household employee, **all** cash wages (incl. first `$3,000`) are subject to SS & Medicare | `irs.dft.f1040sh.2026`, Line A; `irs.dft.i1040sh.2026`, pp. 1, 4–5; `irs.p926.2026`, pp. 1, 5–6; `irs.p15.2026`, p. 2 |
| **Social Security Rate & Wage Cap (`Lines 1–2`)** | **`12.4%`** (`6.2% + 6.2%`) up to **`$184,500`** per employee | Applies per non-exempt employee meeting `$3,000` test | `irs.dft.f1040sh.2026`, Lines 1–2; `irs.dft.i1040sh.2026`, pp. 1, 5; `irs.p15.2026`, p. 2 |
| **Medicare Rate (`Lines 3–4`)** | **`2.9%`** (`1.45% + 1.45%`), **no cap** | Applies to all cash wages of each non-exempt employee meeting `$3,000` test | `irs.dft.f1040sh.2026`, Lines 3–4; `irs.dft.i1040sh.2026`, pp. 1, 5; `irs.p926.2026`, pp. 1, 5 |
| **Additional Medicare Tax Withholding (`Lines 5–6`)** | **`0.9%`** over **`$200,000`** per employee | Employee-only tax (`0%` employer share); employer must withhold `0.9%` on cash wages `> $200,000` paid to an employee | `irs.dft.f1040sh.2026`, Lines 5–6; `irs.dft.i1040sh.2026`, p. 5; `irs.p926.2026`, p. 5 |
| **FUTA Quarterly Threshold (`Lines C, 9`)** | **`$1,000`** in any calendar quarter (`2025` or `2026`) | Aggregate cash wages across all FUTA-eligible household employees | `irs.dft.f1040sh.2026`, Lines C, 9; `irs.dft.i1040sh.2026`, pp. 5–6; `irs.p926.2026`, p. 5 |
| **FUTA Wage Cap & Rate (`Lines 15–16, 20–24`)** | **`$7,000`** per employee; **`6.0%`** gross, max **`5.4%`** credit = **`0.6%`** net | Applies to first `$7,000` per non-exempt employee (even if paid `< $3,000` or `< $1,000`!) | `irs.dft.f1040sh.2026`, Lines 15–24; `irs.dft.i1040sh.2026`, p. 6; `irs.p926.2026`, p. 9 |
| **Transit / Parking Exclusion** | **`$340 / month`** each | Excluded from cash wages for SS, Medicare, and FUTA | `irs.dft.i1040sh.2026`, pp. 1, 5; `irs.p926.2026`, p. 2 |
| **2026 Credit Reduction State (`Worksheet 2`)** | **`CA`: `0.015`** (`1.5%`); all others `0.000` | Draft `i1040sh` lists California as the sole 2026 credit reduction state (`Unsupported` boundary — see § 2C) | `irs.dft.i1040sh.2026`, pp. 1, 10 |

- **Exemptions (`irs.dft.i1040sh.2026`, pp. 4, 6; `irs.p926.2026`, pp. 5–6):**
  - **SS & Medicare (`Line A / Lines 1, 3, 5`):** Exclude wages paid to (1) spouse, (2) child under age 21, (3) parent *(unless both child-care & divorced/widowed/disabled-spouse exception applies)*, and (4) employee under age 18 at any time in 2026 *(unless household work is their principal occupation, not a student)*.
  - **FUTA (`Lines C, 9, 15, 20`):** Exclude wages paid to (1) spouse, (2) child under age 21, and (3) **all** parents *(no parent exception and no under-18 student exclusion for FUTA)*.
  - **Noncash Wages & Employer-Paid Employee FICA:** Noncash wages (food, lodging) are excluded from SS/Medicare/FUTA (`Lines 1, 3, 5, 15`), though taxable on Form W-2 Box 1. If the employer pays the employee's `7.65%` FICA without withholding it, that payment is Form W-2 Box 1 income but is **not** counted in SS/Medicare/FUTA wages (`i1040sh` p. 7; `p926` p. 7).

### 2B. Schedule H Lines & Schedule 2 Line 17a Integration

Evaluated per employer (`us.schh.<owner>.*` where `<owner> in {taxpayer, spouse}`, max 2 per joint Form 1040 per `i1040sh` p. 4) from per-employee records `us.schh.<owner>.employees.<e>.*`:

| Line ID | Part & Label | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.schh.<o>.line_a` | Header Question A | `true` iff any non-SS/Med-exempt employee has `cash_wages >= $3,000` | bool | `irs.dft.f1040sh.2026`, Line A |
| `us.schh.<o>.line_b` | Header Question B | `true` iff `sum(fit_withheld) > $0` | bool | `irs.dft.f1040sh.2026`, Line B |
| `us.schh.<o>.line_c` | Header Question C | `true` iff any 2025 or 2026 calendar quarter total FUTA-eligible cash wages `>= $1,000` (if `A`, `B`, `C` all `false`: stop, don't file) | bool | `irs.dft.f1040sh.2026`, Line C |
| `us.schh.<o>.l1` | Part I Line 1 (SS wages) | `sum_e min(cash_wages_e, $184,500)` over non-exempt employees with `cash_wages_e >= $3,000` | cents/dollars | `irs.dft.f1040sh.2026`, Line 1; `irs.dft.i1040sh.2026`, p. 5 |
| `us.schh.<o>.l2` | Part I Line 2 (SS tax) | `round(0.124 * l1)` | cents/dollars | `irs.dft.f1040sh.2026`, Line 2 |
| `us.schh.<o>.l3` | Part I Line 3 (Medicare wages) | `sum_e cash_wages_e` over non-exempt employees with `cash_wages_e >= $3,000` | cents/dollars | `irs.dft.f1040sh.2026`, Line 3 |
| `us.schh.<o>.l4` | Part I Line 4 (Medicare tax) | `round(0.029 * l3)` | cents/dollars | `irs.dft.f1040sh.2026`, Line 4 |
| `us.schh.<o>.l5` | Part I Line 5 (Add'l Med wages) | `sum_e max(0, cash_wages_e - $200,000)` over all employees (subject to Medicare tax) | cents/dollars | `irs.dft.f1040sh.2026`, Line 5; `irs.dft.i1040sh.2026`, p. 5 |
| `us.schh.<o>.l6` | Part I Line 6 (Add'l Med WH) | `round(0.009 * l5)` | cents/dollars | `irs.dft.f1040sh.2026`, Line 6 |
| `us.schh.<o>.l7` | Part I Line 7 (FIT withheld) | `sum_e fit_withheld_e` | cents/dollars | `irs.dft.f1040sh.2026`, Line 7 |
| `us.schh.<o>.l8` | Part I Line 8 (Total SS/Med/FIT) | `l2 + l4 + l6 + l7` (state disability withholding offset `Unsupported`) | dollars | `irs.dft.f1040sh.2026`, Line 8 |
| `us.schh.<o>.l9` | Part I Line 9 (FUTA gate) | Same as `line_c`. If `false`: stop, **`total = l8`** -> **`us.sch2.l17a`** | bool | `irs.dft.f1040sh.2026`, Line 9 |
| `us.schh.<o>.l10..l12` | Part II Lines 10–12 (Sec A vs B) | `l10`: one state & not credit-reduction state; `l11`: all 2026 SUTA paid by `2027-04-15`; `l12`: all FUTA wages taxable for SUTA. If all `true` -> Section A (`l13..l16`); else Section B (`Unsupported`) | bool | `irs.dft.f1040sh.2026`, Lines 10–12; `irs.dft.i1040sh.2026`, p. 6 |
| `us.schh.<o>.l13`, `l14` | Sec A Lines 13–14 (State & SUTA) | `l13` = 2-letter state code; `l14` = SUTA paid by `2027-04-15` | text / dollars | `irs.dft.f1040sh.2026`, Lines 13–14 |
| `us.schh.<o>.l15`, `l16` | Sec A Lines 15–16 (FUTA) | `l15 = sum_e min(cash_wages_e, $7,000)` over non-FUTA-exempt employees; **`l16 = round(0.006 * l15)`** | dollars | `irs.dft.f1040sh.2026`, Lines 15–16 |
| `us.schh.<o>.l17..l24` | Sec B (Complex FUTA) | Multi-state, late SUTA (Worksheet 1: `90%` credit), or credit reduction (Worksheet 2: `CA 0.015`) -> **explicit `Unsupported`** | dollars | `irs.dft.f1040sh.2026`, Lines 17–24; `irs.dft.i1040sh.2026`, pp. 6–10 |
| `us.schh.<o>.l25`, `l26` | Part III Total Household Tax | `l25 = $0` if `line_c && !line_a && !line_b` else `l8`. **`l26 = l25 + (l16 or l24)`** | dollars | `irs.dft.f1040sh.2026`, Lines 25–26 |
| `us.sch2.l17a` | **Schedule 2 Line 17a (`-> l17d -> l20 -> l21 -> f1040.l23`)** | `sum_{o in taxpayer, spouse} (schh.<o>.l26 if l9 else schh.<o>.l8)` *(shifted from Line 9 in 2025 to **Line 17a** in TY2026 `irs.dft.f1040s2.2026`)* | dollars | `irs.dft.f1040sh.2026`, Lines 9, 27; `irs.dft.f1040s2.2026`, Line 17a; `irs.dft.i1040gi.2026`, p. 116 |

- **Form 2210 Line 2 Household Exception (`irs.i2210.2025`, p. 2; `irs.p505.2026`, p. 27; `irs.dft.i1040sh.2026`, p. 8):** Schedule H tax on `us.sch2.l17a` is **included** in `us.f2210.l2` **unless** BOTH hold: (1) taxpayer had `$0` federal income tax withheld from wages, pensions, annuities, etc. (`us.f1040.l25d == $0`), AND (2) taxpayer would not be required to make estimated tax payments without Schedule H (`f2210.l4 - sch2.l17a < $1,000`, or prior-year safe harbor met without `l17a`). *(Note: `f2210.rs` currently adds `us.sch2.l17a` unconditionally into `us.f2210.l2`; Phase-4 implementation should apply this household exception check.)*

### 2C. Schedule H `Unsupported` Boundaries

1. **Credit-Reduction States (`irs.dft.i1040sh.2026`, pp. 1, 7, 10):** Any employer paying SUTA in a credit-reduction state (draft `i1040sh` lists **`CA`** at `0.015`, pending final DOL/IRS certification in final `i1040sh (2026)`) or checking the `Line 23` checkbox **MUST emit an `Unsupported` diagnostic** (`l10 == false`).
2. **Section B Complex FUTA (`l10 == false || l11 == false || l12 == false`):** Multi-state household employers (`> 1` state), late SUTA paid after `2027-04-15` (`Worksheet 1`), and FUTA/SUTA taxable-wage mismatches (`l12 == false`) emit `Unsupported`.
3. **Specialty Cases:** State disability plan withholding offsets (`i1040sh` p. 9), standalone Schedule H Part IV without Form 1040/1040-SR (`l27 == false`), `Form 1040-SS` / `Form 1041` / Puerto Rico (`W-2PR`), and household employers reporting via business Forms `941 / 943 / 944 / 940` (`i1040sh` p. 9).

---

## 3. Form 5695 — Carryforward of Residential Energy Credit (`f5695`)

### 3A. P.L. 119-21 Termination & Statutory Carryforward Rules

Per `congress.pl119-21.2025` §§ 70505–70506 (139 Stat. 251), `congress.usc26.2026` §§ 25C & 25D, `irs.dft.f5695.2026`, `irs.dft.i5695.2026`, `irs.dft.f1040s3.2026`, and `irs.dft.i1040gi.2026` (pp. 6, 119):

1. **`IRC § 25C` Energy Efficient Home Improvement Credit — Fully Terminated (`P.L. 119-21 § 70505`):**
   - `§ 25C(h)` amended to disallow any credit for property **placed in service after December 31, 2025**.
   - `§ 25C` has **no statutory carryforward** (`irs.dft.i5695.2026`, p. 1).
   - **Schedule 3 Line 5b** is **"Reserved for future use"** (`irs.dft.f1040s3.2026`; `irs.dft.i1040gi.2026`, p. 119). Any non-zero `us.f5695.energy_efficient_home` or `us.sch3.l5b_input` remains **`Unsupported`** (`$0` credit).
2. **`IRC § 25D` Residential Clean Energy Credit — New Expenditures Terminated, `§ 25D(c)` Carryforward Allowed (`P.L. 119-21 § 70506`):**
   - `§ 25D(h)` amended to terminate the credit *"with respect to any expenditures made after December 31, 2025."* Any new TY2026 expenditures (`us.f5695.residential_clean_energy`, `us.f5695.sec25d_expenditures_2026`, or `us.sch3.l5a_input`) emit **`Unsupported`** (`$0` allowed for new 2026 outlays).
   - **`§ 25D(c)` Carryforward Preserved:** `P.L. 119-21 § 70506` did **not** repeal `IRC § 25D(c)`. Accordingly, **2026 Form 5695** is reduced exclusively to **Lines 1–4** (*Carryforward of Residential Energy Credit*) to claim any unused credit from **2025 Form 5695, Line 16**, and carry any remaining excess forward to **2027** (`irs.dft.f5695.2026`; `irs.dft.i5695.2026`, p. 1).

### 3B. 2026 Form 5695 Lines 1–4 & Credit Limit Worksheet (`irs.dft.f5695.2026`, `irs.dft.i5695.2026`)

| Line ID | Label (as printed, abbreviated) | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f5695.l1` | 1 Credit carryforward from 2025 | `us.f5695.carryforward_2025` (from `2025 Form 5695, line 16`; `>= 0`) | dollars | `irs.dft.f5695.2026`, Line 1; `irs.dft.i5695.2026`, p. 1 |
| `us.f5695.ws.limit.l1` | Limit WS 1 Tax before credits | `us.f1040.l18` (`f1040.l16 + sch2.l3`) | dollars | `irs.dft.i5695.2026`, p. 1 Limit WS Line 1 |
| `us.f5695.ws.limit.l2` | Limit WS 2 Prior nonrefundable credits | Sum of: `us.sch3.l6l + us.sch3.l1 + us.sch3.l2 + us.sch3.l6d + us.sch3.l3 + us.sch3.l4 + us.sch3.l6m + us.sch3.l6f + us.f1040.l19` *(or `Schedule 8812 Credit Limit Worksheet B, line 14` when directed)* `+ us.sch3.l6g + us.sch3.l6c + us.sch3.l6h` | dollars | `irs.dft.i5695.2026`, p. 1 Limit WS Line 2 |
| `us.f5695.ws.limit.l3` | Limit WS 3 Tax liability limit | `max(0, ws.limit.l1 - ws.limit.l2)` | dollars | `irs.dft.i5695.2026`, p. 1 Limit WS Line 3 |
| `us.f5695.l2` | 2 Limitation based on tax liability | `us.f5695.ws.limit.l3` | dollars | `irs.dft.f5695.2026`, Line 2 |
| `us.f5695.l3` | 3 Residential clean energy credit | `min(l1, l2)` -> **`us.sch3.l5a`** -> `us.sch3.l8` -> `us.f1040.l20` | dollars | `irs.dft.f5695.2026`, Line 3; `irs.dft.f1040s3.2026`, Lines 5a, 8 |
| `us.f5695.l4` | 4 Credit carryforward to 2027 | `max(0, l1 - l3)` (file Form 5695 even if `l3 == $0`) | dollars | `irs.dft.f5695.2026`, Line 4; `irs.dft.i5695.2026`, p. 1 |

- **Critical Ordering / Anti-Cycle Rule (`sch8812.rs` vs `f5695`):** In `crates/t4a-fed-2026/src/rules/f8812.rs` (line 118), `us.sch8812.l13` (`Credit Limit Worksheet A`) currently computes `f1040.l18 - sch3.l8`. Because `us.sch3.l8` will include `us.sch3.l5a` (`f5695.l3`), while `f5695.ws.limit.l2` subtracts `us.f1040.l19` (`sch8812.l14`), **subtracting `sch3.l8` inside `sch8812.l13` would create a graph cycle!** Per `irs.dft.i5695.2026` (p. 1, Limit WS footnote `*`) and `irs.i1040s8.2025` (p. 4, Credit Limit Worksheet A), `sch8812` Credit Limit Worksheet A line 2 excludes `sch3.l5a` (and `l6c/l6g/l6h`), OR routes through **Schedule 8812 Credit Limit Worksheet B** whenever `f5695.l1 > $0` and `Schedule 8812 line 4 > 0` (`us.dependents.ctc_count > 0`, not filing Form 2555). Phase-4 implementation must exclude `us.sch3.l5a` from `us.sch8812.l13` (and emit `Unsupported` if `f5695.l1 > $0` AND `us.dependents.ctc_count > 0` triggers `Worksheet B` under `i1040s8` p. 4, or implement `Worksheet B` directly).

### 3C. Form 5695 `Unsupported` Boundaries

1. **Terminated New 2026 Expenditures:** Any non-zero `us.f5695.residential_clean_energy`, `us.f5695.energy_efficient_home`, `us.sch3.l5a_input`, or `us.sch3.l5b_input` (`P.L. 119-21 §§ 70505–70506`).
2. **Schedule 8812 Credit Limit Worksheet B Interaction:** When `us.f5695.l1 > $0` AND `us.sch8812.l12 > us.sch8812.l14` (or `us.dependents.ctc_count > 0` with `Worksheet B` required under `i1040s8` / `i5695` p. 1 `*`).
3. **Pre-2025 Unverified / Non-2025 Carryforward:** Carryforward entered without `us.f5695.carryforward_2025` (or Form 8396 / 8839 / 8859 / 8936 binding-contract credits active simultaneously on `ws.limit.l2`, which remain `Unsupported`).

---

## 4. Schedule AI (Form 2210) — Annualized Income Installment Method (`f2210`)

### 4A. Periods, Mandatory All-Period Election & Part II Annualized SE Tax

Per `irs.dft.f2210.2026` (p. 3), `irs.p505.2026` (pp. 27, 30, 33–43), and `irs.i2210.2025` (pp. 8–10):

- **Activation (`Box C`):** When `us.f2210.boxC == true || us.f2210.uneven_income == true || us.f2210.annualized_income == true`, Schedule AI computes `us.f2210.sch_ai.l27.<a..d>` and supplies **`us.f2210.l10.<a..d>`** (requiring Form 2210 Parts I–III and Schedule AI to be filed; must be used for **all** four due dates if used for any, `i2210` p. 8).
- **Cumulative Periods (`c in {a, b, c, d}`):**
  - `(a)` `2026-01-01..=2026-03-31` (`factor = 4`, `applicable_pct = 22.5%`)
  - `(b)` `2026-01-01..=2026-05-31` (`factor = 2.4 = 12/5`, `applicable_pct = 45%`)
  - `(c)` `2026-01-01..=2026-08-31` (`factor = 1.5 = 12/8`, `applicable_pct = 67.5%`)
  - `(d)` `2026-01-01..=2026-12-31` (`factor = 1`, `applicable_pct = 90%`)

#### Part II — Annualized Self-Employment Tax (`us.f2210.sch_ai.<person>.l28..l36.<c>`, `irs.dft.f2210.2026`, p. 3)

Evaluated **before** Part I Line 1 for each `person in {taxpayer, spouse}` with cumulative period SE net profit `period_se_net_profit.<c>` and cumulative period SS-taxable W-2/RRTA wages `period_ss_wages.<c>`:

| Line ID | Label | Formula `(a) / (b) / (c) / (d)` | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `l28.<c>` | Net earnings from SE | `round(0.9235 * period_se_net_profit.<c>)` (`$0` if `< $400` in applicable period) | dollars | `irs.dft.f2210.2026`, Line 28; `irs.i2210.2025`, p. 10 |
| `l29.<c>` | Prorated SS tax limit | **`$46,125`** / **`$76,875`** / **`$123,000`** / **`$184,500`** (`$184,500 / factor`) | dollars | `irs.dft.f2210.2026`, Line 29; `irs.p505.2026`, p. 41 |
| `l30.<c>` | Actual period SS wages | `period_ss_wages.<c>` (plus Form 4137 / 8919 -> `Unsupported` if non-zero) | dollars | `irs.dft.f2210.2026`, Line 30 |
| `l31.<c>` | Remaining SS cap | `max(0, l29.<c> - l30.<c>)` | dollars | `irs.dft.f2210.2026`, Line 31 |
| `l32.<c>` | Annualized SS rate | **`0.496`** / **`0.2976`** / **`0.186`** / **`0.124`** (`factor * 0.124`) | exact | `irs.dft.f2210.2026`, Line 32 |
| `l33.<c>` | Annualized SS tax | `round(min(l28.<c>, l31.<c>) * l32.<c>)` | dollars | `irs.dft.f2210.2026`, Line 33 |
| `l34.<c>` | Annualized Medicare rate | **`0.116`** / **`0.0696`** / **`0.0435`** / **`0.029`** (`factor * 0.029`) | exact | `irs.dft.f2210.2026`, Line 34 |
| `l35.<c>` | Annualized Medicare tax | `round(l28.<c> * l34.<c>)` | dollars | `irs.dft.f2210.2026`, Line 35 |
| `l36.<c>` | Total annualized SE tax | `l33.<c> + l35.<c>`. Period SE tax deduction reducing Part I `l1.<c>` = `round(l36.<c> / (2 * factor))` (`div by 8 / 4.8 / 3 / 2` per `p505` p. 41 Lines 42–43). Sum `taxpayer.l36 + spouse.l36` -> `l15.<c>` | dollars | `irs.dft.f2210.2026`, Line 36; `irs.p505.2026`, p. 41 |

### 4B. Part I — Annualized Income Installments (`us.f2210.sch_ai.l1..l27.<c>`)

| Line ID | Label (abbreviated) | TY2026 Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `l1.<c>` | Period AGI | Cumulative gross income received in period `<c>` (incl. period taxable SS benefits via `p505` Worksheet 2-2) minus period adjustments paid (incl. `l36.<c> / (2 * factor)` SE deduction) | dollars | `irs.dft.f2210.2026`, Line 1; `irs.p505.2026`, pp. 27, 33, 40–41 |
| `l2.<c>` | Annualization amounts | `4` / `2.4` / `1.5` / `1` | exact | `irs.dft.f2210.2026`, Line 2 |
| `l3.<c>` | Annualized income | `round(l1.<c> * l2.<c>)` | dollars | `irs.dft.f2210.2026`, Line 3 |
| `l4.<c>`..`l6.<c>` | Annualized itemized deductions | If `!us.f1040.itemizes`: `l4 = l6 = $0`. Else `l4.<c>` = period itemized deductions paid (applying `0.5% * l3.<c>` charity floor [`p505` p. 27 & WS 2-5], `$40,400/$20,200` SALT cap [`l3.<c>` MAGI], and `§ 68` `2/37` cap [`5.4%` in WS 2-6] where applicable); `l5.<c> = l2.<c>`; `l6.<c> = round(l4.<c> * l5.<c>)` | dollars | `irs.dft.f2210.2026`, Lines 4–6; `irs.p505.2026`, pp. 27, 36–37, 40 |
| `l7.<c>` | Standard deduction | `us.std_deduction.total` (`$16,100 / $32,200 / $24,150` + age/blind). *(If non-itemizer `§ 170(p)` cash charity `> $0`: see § 4C `Unsupported` gate)* | dollars | `irs.dft.f2210.2026`, Line 7; `irs.p505.2026`, pp. 35, 40 |
| `l8.<c>` | Larger of `l6` or `l7` | `max(l6.<c>, l7.<c>)` | dollars | `irs.dft.f2210.2026`, Line 8 |
| `l9a.<c>` | QBI deduction (`§ 199A`) | Period QBI annualized by `l2.<c>` (using TY2026 `$400` min / `$150k/$75k` phase-in and `l3.<c> - l8.<c>` taxable income ceiling) | dollars | `irs.dft.f2210.2026`, Line 9a; `irs.p505.2026`, p. 40 |
| `l9b.<c>` | **NEW 2026:** Additional deductions (`Sch 1-A`) | Annualized Schedule 1-A deductions (`us.sch1a.l38` / draft `l44`): tips, overtime, car loan interest (annualized period outlays by `l2.<c>`), and senior deduction (`$6,000/$12,000` phased out over `$75k/$150k` against annualized `l3.<c>` MAGI) | dollars | `irs.dft.f2210.2026`, Line 9b; `irs.p505.2026`, p. 40; `irs.dft.f1040s1a.2026`, Line 44 |
| `l10.<c>`, `l11.<c>` | Total deductions & taxable income | `l10.<c> = l8.<c> + l9a.<c> + l9b.<c>`; `l11.<c> = max(0, l3.<c> - l10.<c>)` | dollars | `irs.dft.f2210.2026`, Lines 10–11 |
| `l12.<c>`, `l13.<c>` | Exemption & net taxable income | `l12.<c> = $0` (`f1040`/`1040-SR`/`1040-NR`); `l13.<c> = l11.<c>` | dollars | `irs.dft.f2210.2026`, Lines 12–13 |
| `l14.<c>` | Tax on `l13.<c>` | TY2026 Rate Schedules (`Rev. Proc. 2025-32 § 4.01`), QDCGT Worksheet (`p505` WS 2-10: `0%` `$49,450 / $98,900 / $66,200`; `15%` `$545,500 / $613,700 / $306,850 / $579,600`), or Schedule D Tax Worksheet using period QDCG `* l2.<c>` | dollars | `irs.dft.f2210.2026`, Line 14; `irs.p505.2026`, pp. 42–43; `irs.rp-25-32.2025` |
| `l15.<c>` | Annualized SE tax | `us.f2210.sch_ai.taxpayer.l36.<c> + us.f2210.sch_ai.spouse.l36.<c>` | dollars | `irs.dft.f2210.2026`, Line 15 |
| `l16.<c>` | Other annualized taxes | Same taxes as Form 2210 Part I Line 2 (excl. SE tax), plus **AMT** (`Form 6251` on `l2.<c> * period_amti` before exemption, adding back `l9b` senior deduction per `irs.dft.f6251.2026 l1a`), **NIIT** (`3.8%` on annualized NII / MAGI excess), and **Add'l Medicare** (`0.9%` on annualized Medicare wages + SE `> $200k/$250k/$125k`) | dollars | `irs.dft.f2210.2026`, Line 16; `irs.i2210.2025`, p. 10; `irs.p505.2026`, pp. 27, 40 |
| `l17.<c>` | Total annualized tax | `l14.<c> + l15.<c> + l16.<c>` | dollars | `irs.dft.f2210.2026`, Line 17 |
| `l18.<c>` | Annualized credits | Credits allowed on Part I Lines 1 & 3 (`f1040.l19`, `sch3.l8`, refundable credits `l3`) recomputed using annualized period income/AGI (`l3.<c>`) and deductions | dollars | `irs.dft.f2210.2026`, Line 18; `irs.i2210.2025`, p. 10; `irs.p505.2026`, p. 27 |
| `l19.<c>` | Net annualized tax | `max(0, l17.<c> - l18.<c>)` | dollars | `irs.dft.f2210.2026`, Line 19 |
| `l20.<c>`, `l21.<c>` | Applicable % & cumulative target | `l20 = 22.5% / 45% / 67.5% / 90%`; `l21.<c> = round(l19.<c> * l20.<c>)` | dollars | `irs.dft.f2210.2026`, Lines 20–21 |
| `l22.<c>`, `l23.<c>` | Prior installments & incremental AI | `l22.a = $0`; `l22.<c> = sum_{p < c} l27.<p>`; `l23.<c> = max(0, l21.<c> - l22.<c>)` | dollars | `irs.dft.f2210.2026`, Lines 22–23 |
| `l24.<c>`..`l26.<c>` | Regular cap & carryover | `l24.<c> = round(0.25 * us.f2210.l9)`; `l25.a = $0`, `l25.<c> = l26.<prev> - l27.<prev>`; `l26.<c> = l24.<c> + l25.<c>` | dollars | `irs.dft.f2210.2026`, Lines 24–26 |
| `l27.<c>` | **Required installment** | **`min(l23.<c>, l26.<c>)`** -> feeds **`us.f2210.l10.<c>`** (when `Box C` active) | dollars | `irs.dft.f2210.2026`, Line 27 |

### 4C. Schedule AI `Unsupported` Boundaries

1. **Pending `i2210 (2026)` Instructions (`§ 170(p)` Non-Itemizer Charity Coordination):** Live `irs.gov/pub/irs-dft/i2210--dft.pdf` still serves TY2025. While `irs.p505.2026` (Worksheet 2-9 Line 7, p. 40) adds `§ 170(p)` non-itemizer cash charity (`up to $1,000 / $2,000 MFJ`) onto Line 7, `irs.dft.f2210.2026` Line 7 still says `"standard deduction from Form 1040"` without mentioning `§ 170(p)`. Until final `i2210 (2026)` confirms Line 7 vs Line 9b placement, **emit `Unsupported`** if `Box C` is active AND `us.charity.non_itemizer_cash > $0`.
2. **Itemized Deduction `§ 68` vs `Schedule AI` (`l4..l6`) Interaction:** `irs.p505.2026` (p. 27 & Worksheet 2-6 p. 37) reduces itemized deductions using `5.4%` (`2/37`) over `$768,700 / $640,600 / $384,350`, whereas `i2210 (2026)` is unpublished. If `Box C` is active, itemizing, AND any period `l3.<c> - l10.<c> > threshold`, emit `Unsupported` until `i2210 (2026)` confirms whether `§ 68` applies before or after `l6` (`l4 * l5`).
3. **Out-of-Scope Return / Tax Types:** Form 1041 (`estates/trusts` periods `2/28, 4/30, 7/31, 11/30`), Form 1040-NR non-wage filers, `Form 8615` Kiddie Tax, `Form 2555` Foreign Earned Income Tax Worksheet (`p505` WS 2-11), `Schedule J`, `IRC § 1062(a)` (`Notice 2026-3`), `Form 4972`, `Form 8814`, `Form 8621`, `§ 965`, `Form 4137 / 8919`, and church/CRP Schedule SE overrides (`i2210 (2025)` p. 10).

---

## 5. Worked Examples (Verified with Python `Decimal`, `ROUND_HALF_UP`)

### Example 1: Form 8829 Regular Method (`SALT > $10,000` Line 11 WS + Part III) & Simplified Sub-Check
- **Main Case (Regular Form 8829):** Single, `AGI = $120,000`, Schedule C `l29 = $30,000`, itemizer. Home `2,000` sq ft, `250` sq ft exclusive office all year -> `l3 = l7 = 12.5%`. State income tax `= $8,000`, home real estate tax `= $6,000` (`ws.l5 = $14,000 > $10,000`). Acquisition mortgage (`$400k <= $750k`) interest `= $16,000`. Operating: direct painting `$500 (a)`, utilities `$3,200 (b)`, insurance `$1,600 (b)`. Home adjusted basis `$320,000`, land `$80,000`, placed in business service before 2026 (`2.564%`).
  - **Line 11 Worksheet:** `ws.l6 = $750`, `ws.l7a = $13,250`, `ws.l8 = $40,400`, `ws.l9 = $27,150`, `ws.l10 = $750` -> **`f8829.l11.a = $750`**, `l17 = $0` (`Sch A l5b = $5,250`).
  - **Part II:** `l10.b = $16,000` (`Sch A l8a = $14,000`), `l12.a = $750`, `l12.b = $16,000`, `l13 = $2,000`, **`l14 = $2,750`**, `l15 = $27,250`. `l23.a = $500`, `l23.b = $4,800`, `l24 = $600`, **`l27 = $1,100`**, `l28 = $26,150`.
  - **Part III:** `l39 = $240,000`, `l40 = $30,000`, `l41 = 2.564%`, **`l42 = round($30,000 * 0.02564) = $769`** -> `l30 = l33 = $769`.
  - **Summary:** `l34 = $2,750 + $1,100 + $769 = $4,619` -> **`f8829.l36 = $4,619` -> `us.schc.0.l30 = $4,619`**, **`us.schc.0.l31 = $25,381`**, `l43 = $0`, `l44 = $0`.
- **Carryover Sub-Check:** Same expenses with `l8 = $3,000` -> `l14 = $2,750`, `l15 = $250`, `l27 = $250`, **`l43 = $850`**, `l28 = $0`, `l33 = $0`, **`l44 = $769`**, **`l36 = $3,000`** (`l14 + l27 + l33`).
- **Simplified Method Sub-Check (`i1040sc` Riley pattern, 2026):** Starts April 20 using `100` sq ft (Apr `< 15` days -> `0`; May–Jul = `3 * 100`), expands Aug 5 to `350` sq ft (Aug–Dec = `5 * 300`). `ws.sm.l2 = (300 + 1,500) / 12 = 150` sq ft -> `ws.sm.l4 = $750`. With `l1 = $10,200` -> **`us.schc.0.l30 = $750`**.

### Example 2: Schedule H (TY2026 `$3,000` Threshold + FUTA `0.6%`) -> `us.sch2.l17a`
- **Facts:** Taxpayer (`TX`, single state, SUTA paid timely by `2027-04-15`, all FUTA wages SUTA-taxable) employs Nanny (`$40,000` cash wages, `$500` FIT withheld) and Adult Part-Time Babysitter (`$2,500` cash wages, `< $3,000`). Both worked in Q1–Q4 (`>= $1,000` per quarter).
- **Part I:** `line_a = true`, `line_b = true`, `line_c = true`. Nanny `>= $3,000`; Babysitter `< $3,000` excluded from Part I. `l1 = $40,000`, **`l2 = $4,960`** (`12.4%`); `l3 = $40,000`, **`l4 = $1,160`** (`2.9%`); `l5 = $0`, `l6 = $0`, `l7 = $500` -> **`l8 = $6,620`**.
- **Part II (Sec A):** `l9 = true`, `l10..l12 = true`, `l13 = "TX"`. FUTA applies to both up to `$7,000` each (`$7,000 + $2,500 = $9,500`): `l15 = $9,500`, **`l16 = round($9,500 * 0.006) = $57`**.
- **Part III:** `l25 = $6,620`, **`l26 = $6,677` -> `us.sch2.l17a = $6,677`**.

### Example 3: Form 5695 (`§ 25D(c)` 2025 Carryforward Only) -> `us.sch3.l5a`
- **Facts:** Taxpayer has `2025 Form 5695, line 16 = $4,500` (`f5695.l1 = $4,500`), `us.f1040.l18 = $6,000`, prior credits `us.sch3.l1 = $400`, `us.sch3.l3 = $2,000`, `us.f1040.l19 = $1,500` (e.g., ODC only with `us.dependents.ctc_count == 0`, so `Schedule 8812 line 4 == 0` and no `Worksheet B` / ACTC).
- **Result:** `ws.limit.l2 = $3,900`, `ws.limit.l3 = $2,100` -> **`f5695.l2 = $2,100`**, **`f5695.l3 = min($4,500, $2,100) = $2,100` -> `us.sch3.l5a = $2,100`**, **`f5695.l4 = $2,400`** carryforward to 2027. *(Any 2026 `§ 25C` or new 2026 `§ 25D` outlay -> `Unsupported`, `$0`.)*

### Example 4: Form 2210 Schedule AI (TY2026 Seasonal SE + Sub-Checks for `$46,125` SS Cap & Sch 1-A Senior)
- **Main Case (Seasonal SE, Single, under 65, `$0` W-2, `std_ded = $16,100`):** Cumulative SE net profit `(a) $10,000`, `(b) $15,000`, `(c) $24,000`, `(d) $100,000` (QBI-eligible):
  - **Period `(a)` (`factor = 4`, `22.5%`):** `l28 = $9,235`, `l33 = $4,581`, `l35 = $1,071`, `l36 = $5,652` (`SE ded = $707`), `l1 = $9,293`, `l3 = $37,172`, `l8 = $16,100`, `l9a = min($7,434, 20% * ($37,172 - $16,100)) = $4,214`, `l13 = $16,858`, `l14 = $1,775`, `l15 = $5,652`, `l17 = $7,427`, **`l21 = $1,671`**.
  - **Period `(b)` (`factor = 2.4`, `45%`):** `l28 = $13,853`, `l33 = $4,123`, `l35 = $964`, `l36 = $5,087` (`SE ded = $1,060`), `l1 = $13,940`, `l3 = $33,456`, `l9a = min($6,691, 20% * ($33,456 - $16,100)) = $3,471`, `l13 = $13,885`, `l14 = $1,418`, `l15 = $5,087`, `l17 = $6,505`, **`l21 = $2,927`**.
  - **Period `(c)` (`factor = 1.5`, `67.5%`):** `l28 = $22,164`, `l33 = $4,123`, `l35 = $964`, `l36 = $5,087` (`SE ded = $1,696`), `l1 = $22,304`, `l3 = $33,456`, `l9a = $3,471`, `l13 = $13,885`, `l14 = $1,418`, `l15 = $5,087`, `l17 = $6,505`, **`l21 = $4,391`**.
  - **Period `(d)` (`factor = 1`, `90%`):** `l28 = $92,350`, `l33 = $11,451`, `l35 = $2,678`, `l36 = $14,129` (`SE ded = $7,065`), `l1 = $92,935`, `l3 = $92,935`, `l9a = min($18,587, 20% * ($92,935 - $16,100)) = $15,367`, `l13 = $61,468`, `l14 = $8,235`, `l15 = $14,129`, `l17 = $22,364`, **`l21 = $20,128`**.
  - **Required Installments (`l9 = $20,128`, `l24 = round(0.25 * $20,128) = $5,032`):** **`l27.a = $1,671`**, **`l27.b = $1,256`**, **`l27.c = $1,464`**, **`l27.d = $15,737`** (sum `= $20,128`).
- **Sub-Checks (Period `(a)`):**
  - **SS Cap (`$46,125`):** W-2 SS wages `$30,000` + SE profit `$30,000` -> `l28 = $27,705`, `l31 = $46,125 - $30,000 = $16,125`, `l33 = $7,998`, `l35 = $3,214`, **`l36 = $11,212`**.
  - **Schedule 1-A Senior (`l9b`):** Single, `dob = 1960-05-01` (valid SSN), W-2 `$10,000` + SE `$15,000` -> `l36 = $8,478` (`SE ded = $1,060`), `l1 = $23,940`, `l3 = $95,760` (`$20,760` above `$75,000` @ `6%` = `$1,246`) -> **`l9b.a = $6,000 - $1,246 = $4,754`**.

---

## 6. Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| **Form 8829** | `$10,000` SALT cap; no MIP deduction | **SALT cap increased to `$40,400` (`$20,200` MFS)** with **Line 11 Worksheet + Iteration Instructions**; **Mortgage Insurance Premiums** permanent on Lines 10 & 16; `§ 168(n)` QPP 100% allowance (`Notice 2026-16`) | `irs.f8829.2026`; `irs.dft.i8829.2026`; `P.L. 119-21 §§ 70108, 70120` |
| **Schedule H** | `$2,800` cash threshold; `$176,100` SS cap; Sch 2 `l9` | **`$3,000` cash threshold**; **`$184,500` SS cap**; **routed to Schedule 2 Line 17a (`us.sch2.l17a`)**; draft `CA` `0.015` credit reduction; `$340/mo` parking/transit | `irs.dft.f1040sh.2026`; `irs.dft.i1040sh.2026`; `irs.p926.2026`; `irs.p15.2026`; `irs.dft.f1040s2.2026` |
| **Form 5695** | Full `§ 25D` & `§ 25C` current-year credits | **Renamed "Carryforward of Residential Energy Credit" (Lines 1–4 only)**: `§ 25C` terminated (`placed in service` > `2025-12-31`, Sch 3 `l5b` reserved); `§ 25D` new expenditures terminated (> `2025-12-31`), **`§ 25D(c)` 2025 carryforward allowed** -> `us.sch3.l5a` | `irs.dft.f5695.2026`; `irs.dft.i5695.2026`; `P.L. 119-21 §§ 70505–70506`; `irs.dft.f1040s3.2026` |
| **Schedule AI (Form 2210)** | `$176,100` SS base (`$44,025 / $73,375 / $117,400`); 2025 Sch 1-A | **`$184,500` SS base (`$46,125 / $76,875 / $123,000 / $184,500`)**; **Line 9b** (`Schedule 1-A` additional deductions); TY2026 QDCGT (`p505` WS 2-10), `0.5%` charity floor, & `§ 68` `2/37` (`5.4%`) cap | `irs.dft.f2210.2026`; `irs.p505.2026`; `irs.rp-25-32.2025`; `irs.dft.f6251.2026` |

---

## 7. Open Questions & Phase-4 Implementation Notes

1. **Pending Final 2026 Forms & Instructions:** Final `i8829 (2026)`, `i1040sc (2026)`, `f1040sh (2026)`, `i1040sh (2026)` (confirming DOL's final Nov 2026 credit-reduction states), `f5695 (2026)`, `i5695 (2026)`, `f2210 (2026)`, and `i2210 (2026)` *(live `i2210--dft.pdf` still serves TY2025)*.
2. **Schedule AI `§ 170(p)` & `§ 68` Clarification:** Confirm in final `i2210 (2026)` whether `§ 170(p)` non-itemizer cash charity (`p505` WS 2-9 Line 7) appears on Schedule AI Line 7 or Line 9b, and whether `§ 68` applies to `l4` or `l6` (`l4 * l5`). Both remain gated `Unsupported` until `i2210 (2026)` publishes.
3. **Codebase Wiring Checklist (for Phase-4 Implementation):**
   - `schc.rs`: Add `l29`, `l30` (`l30.a`/`l30.b` + `ws.sm.*` + `f8829`), and `l31 = l29 - l30`.
   - `sch2.rs` & `f2210.rs`: Wire `us.sch2.l17a` (currently a `$0` placeholder in `sch2.rs`, already read by `f2210.rs`) to Schedule H (`schh`), and apply the `i2210` p. 2 / `p505` p. 27 household exception on `us.f2210.l2`.
   - `f8812.rs` & `sch3.rs`: Exclude `us.sch3.l5a` from `us.sch8812.l13` to prevent a graph dependency cycle with `us.f5695.ws.limit.l2`; allow `us.f5695.carryforward_2025` -> `us.sch3.l5a` while keeping new 2026 `§ 25D`/`§ 25C` outlays `Unsupported`.
   - `f2210.rs` & `boundaries.rs`: Un-gate `Box C` / `us.f2210.annualized_income` once Schedule AI `l1..l36` is implemented, preserving the `§ 170(p)` and `§ 68` `Unsupported` sub-gates. Note that `t4a-fed-2026` currently maps Schedule 1-A using 2025 line IDs (`us.sch1a.l37` senior, `us.sch1a.l38` total -> `us.f1040.l13b`, QBI on `us.f1040.l13a`), whereas 2026 draft forms (`irs.dft.f1040.2026`, `irs.dft.f1040s1a.2026`, `irs.dft.f6251.2026`) place Schedule 1-A senior on `l43`, total on `l44 -> f1040.l13a`, and QBI on `f1040.l13b`.

# Federal Phase-2 Forms & Rules Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `phase2-forms`: Split-Year Standard Mileage (`schc`, `scha`), `scha` (Schedule A), `f2441` (Form 2441), `f8863` (Form 8863), `sche` (Schedule E Part I), `f8582` (Form 8582), `f4562` (Form 4562), plus `f1040` / `f6251` / `sch3` Phase-2 integration |
| Sources | **2026 Primary & Draft:** `irs.n-26-10.2026`, `irs.irb-26-29.2026`, `irs.dft.f1040.2026`, `irs.dft.f1040s1.2026`, `irs.dft.f1040s1a.2026`, `irs.dft.f1040sa.2026`, `irs.dft.f2441.2026`, `irs.dft.i2441.2026`, `irs.dft.f8863.2026`, `irs.dft.i8863.2026`, `irs.dft.f4562.2026`, `irs.dft.f1040se.2026`, `irs.dft.f8582.2026`, `irs.dft.f6251.2026`, `irs.rp-25-32.2025`, `irs.p505.2026`, `congress.pl119-21.2025`, `congress.usc26.2026`<br>**2025 Structural / Unchanged-Baseline References:** `irs.i1040sca.2025`, `irs.p526.2025`, `irs.p936.2025`, `irs.i1040sc.2025`, `irs.p503.2025`, `irs.p970.2025`, `irs.i1040se.2025`, `irs.i8582.2025`, `irs.p527.2025`, `irs.p925.2025`, `irs.i4562.2025`, `irs.p946.2025`, `irs.i6251.2025`, `irs.f8283.2025` (boundary only) |
| Author | Antigravity (Subagent), 2026-11-23 |
| Verifier | verified (independent review, 2026-11-23) |
| Scope | partially supported (Phase-2 Federal TY2026 rules from cached primary notices, drafts, Pub 505, Rev. Proc. 2025-32, and P.L. 119-21; explicit `Unsupported` boundaries documented below) |

---

## Pre-Release & Rounding Conventions

1. **Draft vs. Final IRS Artifacts:** All TY2026 line layouts in this specification are verified against the cached IRS early-release 2026 drafts (`irs.dft.*`), IRS guidance (`irs.n-26-10.2026`, `irs.irb-26-29.2026`, `irs.rp-25-32.2025`, `irs.p505.2026`), and enacted statutory text (`congress.pl119-21.2025`, `congress.usc26.2026`). Items requiring unissued 2026 publications or tables—specifically **Form 8283** noncash `> $500`, **2026 `§ 280F` passenger automobile dollar caps**, **`§ 168(n)` qualified production property** elections, **Form 4684** casualties, and **Form 3903** moving expenses—remain explicit `Unsupported` boundaries.
2. **Whole-Dollar Arithmetic:** All computations use exact `t4a_money::Money` / `Rate` (`Decimal` `ROUND_HALF_UP`, `$0.50` rounds up; `docs/CONVENTIONS.md#money`). Intermediate sums remain exact in cents/rationals unless a form or worksheet specifies rounding (e.g., 3-decimal ratios on Form 8863 `l6` and Schedule A mortgage worksheet `l14`), with final form lines rounded to whole dollars.
3. **Compatibility with `t4a-fed-2026` Core:** Core return nodes (`us.f1040.*`, `us.f6251.*`, `us.sch1.*`, `us.sch3.*`, `us.schc.*`) follow [`f1040-core.md`](f1040-core.md) and `crates/t4a-fed-2026`. Draft 2026 Form 1040 / Schedule 1-A / Schedule A line renumberings (`f1040.l12f`, `sch1a.l43/l44`, `scha.l13..l19`) are explicitly cross-mapped below.

---

## 1. 2026 Split-Year Standard Mileage (`schc`, `scha`)

### 1A. Authoritative Split-Year Rates

Per **`irs.n-26-10.2026`** (Notice 2026-10, 2026-4 I.R.B. 378) and **`irs.irb-26-29.2026`** (Announcement 2026-11, 2026-29 I.R.B. 49, modifying Notice 2026-10):

| Purpose | H1 (`2026-01-01`..=`2026-06-30`) | H2 (`2026-07-01`..=`2026-12-31`) | Citation |
| :--- | :--- | :--- | :--- |
| **Business** (`§ 162`, Sch C `l9`) | **`$0.725`** (`72.5¢`/mi) | **`$0.76`** (`76¢`/mi) | `irs.n-26-10.2026 § 3`, p. 3; `irs.irb-26-29.2026`, Ann. 2026-11, p. 49 |
| **Medical** (`§ 213`, Sch A `l1`) | **`$0.205`** (`20.5¢`/mi) | **`$0.235`** (`23.5¢`/mi) | `irs.n-26-10.2026 § 3`, p. 4; `irs.irb-26-29.2026`, Ann. 2026-11, p. 49 |
| **Moving** (`§ 217(g)`, Armed Forces & `§ 217(k)(2)` IC) | **`$0.205`** (`20.5¢`/mi) | **`$0.235`** (`23.5¢`/mi) | `irs.n-26-10.2026 § 3`, p. 4; `congress.pl119-21.2025 § 70113(b)`, p. 95; `irs.irb-26-29.2026`, p. 49 |
| **Charitable** (`§ 170(i)`, Sch A `l11`) | **`$0.14`** (`14¢`/mi) | **`$0.14`** (`14¢`/mi) | `congress.usc26.2026 § 170(i)`; `irs.n-26-10.2026 § 3`, p. 4; `irs.irb-26-29.2026`, p. 49 |
| **Business Basis Reduction (Depreciation)** | **`$0.35`** (`35¢`/mi) | **`$0.35`** (`35¢`/mi) | `irs.n-26-10.2026 § 4`, p. 4; `irs.irb-26-29.2026`, p. 49 ("All other provisions remain in effect") |
| **FAVR / Employer Auto Max FMV** | **`$61,700`** | **`$61,700`** | `irs.n-26-10.2026 §§ 5–6`, p. 5 |

- **Effective Date Rule (`irs.irb-26-29.2026`, Ann. 2026-11, p. 49):** H2 rates apply to deductible transportation expenses **paid or incurred on or after July 1, 2026** (and to employee mileage allowances both paid on/after July 1, 2026 and for travel on/after July 1, 2026). H1 rates apply before July 1, 2026.

### 1B. Inputs & Derived Rules

| Fact / Line ID | Type | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.schc.*.vehicle.*.miles_h1` | Integer | Business miles driven `2026-01-01..=2026-06-30` | integer | `irs.n-26-10.2026 § 3`, p. 3 |
| `us.schc.*.vehicle.*.miles_h2` | Integer | Business miles driven `2026-07-01..=2026-12-31` | integer | `irs.irb-26-29.2026`, Ann. 2026-11, p. 49 |
| `us.schc.*.vehicle.*.parking_tolls` | Money | Business parking fees and tolls | dollars | `irs.i1040sc.2025`, Line 9 |
| `us.schc.*.vehicle.*.used_actual_first_year` | Bool | Must be `false` to claim standard mileage (`Unsupported` if `true`) | bool | `irs.n-26-10.2026 § 2`; `irs.i1040sc.2025` |
| `us.schc.{n}.l9` | Money | If direct `us.schc.{n}.exp.car_and_truck` (`exp.l9`) > `0`, use direct actual expenses; else `round(sum_v(0.725 * miles_h1_v + 0.76 * miles_h2_v)) + sum_v(parking_tolls_v)`. Feeds `us.schc.{n}.l28` / `l31` | dollars | `irs.n-26-10.2026 § 3`; `irs.irb-26-29.2026` |
| `us.scha.medical_miles_h1` | Integer | Medical care miles driven `2026-01-01..=2026-06-30` | integer | `irs.n-26-10.2026 § 3`, p. 4 |
| `us.scha.medical_miles_h2` | Integer | Medical care miles driven `2026-07-01..=2026-12-31` | integer | `irs.irb-26-29.2026`, Ann. 2026-11, p. 49 |
| `us.scha.charity_miles` | Integer | Volunteer charitable service miles driven in 2026 (`$0.14`/mi, full year) | integer | `congress.usc26.2026 § 170(i)` |

### 1C. Split-Year `Unsupported` Boundaries

- **Undated Single-Total Mileage Prohibited:** If any of `us.schc.*.business_miles > 0`, `us.schc.*.vehicle.*.business_miles > 0`, `us.schc.*.vehicle.*.miles_business > 0`, `us.schc.*.exp.car_and_truck_standard_miles > 0`, `us.schc.*.car_and_truck_standard_miles > 0`, `us.scha.medical_miles > 0`, or `us.medical_miles > 0` is non-zero, the engine **MUST emit an `Unsupported` diagnostic** explaining that TY2026 standard mileage requires splitting miles into H1 (`2026-01-01..=2026-06-30`: `72.5¢` business / `20.5¢` medical) and H2 (`2026-07-01..=2026-12-31`: `76¢` business / `23.5¢` medical) (`irs.n-26-10.2026`; `irs.irb-26-29.2026`).
- **Moving Mileage (`§ 217(g)` / Form 3903):** Form 3903 remains `Unsupported` (`f1040-core.md`).
- **Educator Mileage (`§ 67(b)(13)`):** Unreimbursed employee travel mileage on Schedule A `l17k` is not auto-derived from vehicle miles; if entered as dollars in `us.scha.educator_expenses`, subject to `Unsupported` check if mileage substantiation is unsplit.

---

## 2. Schedule A — Itemized Deductions (`scha`)

### 2A. Inputs (Canonical IDs matching `t4a-fed-2025` `scha.rs` + `t4a-import` `prior_year.rs` + TY2026 additions)

| Fact id | Type | Meaning | Source |
| :--- | :--- | :--- | :--- |
| `us.itemizes_deductions`, `us.scha.itemize_election` | Bool | Taxpayer elects Schedule A itemization | `irs.dft.f1040sa.2026`, Line 19 |
| `us.scha.medical.*.paid`, `*.is_eligible` | Money, Bool | Eligible unreimbursed medical & dental expenses | `irs.dft.f1040sa.2026`, Line 1 |
| `us.scha.medical_miles_h1`, `us.scha.medical_miles_h2` | Integer | H1 / H2 medical miles (`$0.205` / `$0.235` per mile) | `irs.n-26-10.2026`; `irs.irb-26-29.2026` |
| `us.scha.sales_tax_election` | Bool | Elect general sales taxes on `l5a` instead of income taxes | `irs.dft.f1040sa.2026`, Line 5a |
| `us.scha.taxes.{income,sales,real_estate,personal_property,foreign_income}` | Money | Non-W-2 state/local income, sales, property, and elected foreign taxes | `irs.dft.f1040sa.2026`, Lines 5a–6 |
| `us.scha.salt_exclusions.{3a,3b,3c,3d}` | Money | Foreign excluded income addbacks for SALT MAGI (`§ 164(b)(7)(B)(iv)`) | `congress.pl119-21.2025 § 70120(b)`; `irs.dft.f1040sa.2026`, Line 5e |
| `us.1098.*.box1`, `box5`, `box6` | Money | Mortgage interest (`box1`), mortgage insurance premiums (`box5` / direct), points (`box6`) | `irs.dft.f1040sa.2026`, Lines 8a–8d |
| `us.scha.mortgage.*` | Mixed | `grandfathered_average`, `older_acquisition_average`, `newer_acquisition_average`, `interest_not_reported`, `points.*`, `is_eligible`, `has_nonacquisition_proceeds`, `mip_paid`, `mip_contract_post_2006`, `mip_is_acquisition_debt` | `irs.dft.f1040sa.2026`, Lines 8a–8d; `congress.usc26.2026 § 163(h)(3)(E),(F)` |
| `us.scha.investment_interest.{paid,has_other_expenses,has_carryover}` | Money, Bool | Investment interest (no-Form-4952 exception check) | `irs.dft.f1040sa.2026`, Line 9; `irs.i1040sca.2025`, p. 9 |
| `us.scha.charity.<cat>.*.amount`, `*.benefits`, `*.is_eligible`, `*.has_acknowledgment`, `*.is_noncash` | Mixed | `<cat>` in `{cash_first, ordinary_first, ordinary_other, capital_gain_first, capital_gain_other}` | `irs.dft.f1040sa.2026`, Lines 11–13; `irs.p526.2025` |
| `us.scha.charity.carryover.<n>.{amount,year,category}` (`n in 0..10`) | Mixed | Prior-year charitable carryovers from `2021..=2025` (auto-populated by `t4a-import` `prior_year.rs`; also accepts `us.scha.charity_carryover.<cat>.<year>`) | `crates/t4a-import/src/prior_year.rs`; `congress.usc26.2026 § 170(d)(1)` |
| `us.scha.casualty_loss` | Money | Federal/state-declared disaster casualty loss (Form 4684 `l18` -> `Unsupported`) | `irs.dft.f1040sa.2026`, Line 16; `P.L. 119-21 § 70109` |
| `us.scha.gambling_losses`, `us.scha.gambling_winnings` | Money | Gross wagering losses & gains (`90%` cap limited to winnings) | `irs.dft.f1040sa.2026`, Line 17a; `P.L. 119-21 § 70114`; `irs.p505.2026`, p. 2 |
| `us.scha.educator_expenses.{taxpayer,spouse}` / `us.scha.educator_expenses` | Money | Unreimbursed `§ 67(b)(13)` educator expenses above `Schedule 1` `$350` cap (incl. interscholastic coaches & nonathletic supplies) | `irs.dft.f1040sa.2026`, Line 17k; `P.L. 119-21 § 70110(b)`; `irs.p505.2026`, p. 2 |
| `us.scha.other.{17b..17j}` | Money | Remaining Line 17 items (`17b`–`17j`, `Unsupported` if non-zero except explicit supported items) | `irs.dft.f1040sa.2026`, Lines 17b–17j |

### 2B. Schedule A Lines & Worksheets (`irs.dft.f1040sa.2026`, pp. 2–3)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.scha.l1` | Medical and dental expenses | `sum(eligible us.scha.medical.*.paid) + round(0.205 * medical_miles_h1 + 0.235 * medical_miles_h2)` | dollars | `irs.dft.f1040sa.2026`, Line 1; `irs.n-26-10.2026 § 3`; `irs.irb-26-29.2026` |
| `us.scha.l2` | AGI | `us.f1040.l11b` | dollars | `irs.dft.f1040sa.2026`, Line 2 |
| `us.scha.l3` | `7.5%` AGI floor | `round(0.075 * max(0, l2))` | dollars | `irs.dft.f1040sa.2026`, Line 3; `congress.usc26.2026 § 213(a)` |
| `us.scha.l4` | Net medical deduction | `max(0, l1 - l3)` | dollars | `irs.dft.f1040sa.2026`, Line 4 |
| `us.scha.l5a` | State/local income or sales tax | If `sales_tax_election`: `taxes.sales`; else `taxes.income + sum(w2.*.box17) + sum(w2.*.box19) + sum(w2.*.box14 mandatory CA SDI/PFL) + sum(1099-b.*.box16)` (California `VPDI` is nondeductible under `Rev. Rul. 81-194` / `§ 262` = `$0`) | dollars | `irs.dft.f1040sa.2026`, Line 5a; `irs.i1040sca.2025`, pp. 3, 6; `Rev. Rul. 81-194` |
| `us.scha.l5b`, `l5c` | Real estate / personal property taxes | `us.scha.taxes.real_estate`, `us.scha.taxes.personal_property` | dollars | `irs.dft.f1040sa.2026`, Lines 5b–5c |
| `us.scha.l5d` | Total SALT paid | `l5a + l5b + l5c` | dollars | `irs.dft.f1040sa.2026`, Line 5d |
| `us.scha.ws.salt.l1..l10` | **TY2026 SALT Worksheet** | `salt_magi = l2 + sum(salt_exclusions.3a..3d)` (add back `§§ 911, 931, 933`). `cap_base = $40,400`, `threshold = $505,000`, `floor = $10,000` (`$20,200 / $252,500 / $5,000` if `MFS`, or `halved` at final step per `scha.rs` worksheet). `red = round(0.30 * max(0, salt_magi - $505,000))`; `limit = max($10,000, $40,400 - red)` (halved if `MFS`); `l10 = min(l5d, mfs_adjusted_limit)` | dollars | `congress.pl119-21.2025 § 70120`, pp. 99–100; `irs.p505.2026`, pp. 3, 27; `irs.dft.f1040sa.2026`, Line 5e |
| `us.scha.l5e` | Allowed SALT | `us.scha.ws.salt.l10` | dollars | `irs.dft.f1040sa.2026`, Line 5e |
| `us.scha.l6` | Other taxes | `us.scha.taxes.foreign_income` (error if also claiming FTC without 1116) | dollars | `irs.dft.f1040sa.2026`, Line 6 |
| `us.scha.l7` | Total taxes paid | `l5e + l6` (also feeds `us.f6251.l2a` when itemizing!) | dollars | `irs.dft.f1040sa.2026`, Line 7; `irs.dft.f6251.2026`, Line 2a |
| `us.scha.l8a..l8c` | Home mortgage interest & points | Pub 936 Table 1 acquisition debt limit (`$750,000` post-2017-12-15 / `$1,000,000` older; `$375,000 / $500,000` MFS); ratio rounded to 3 decimal places (`us.scha.ws.mortgage.l14`) | dollars | `irs.dft.f1040sa.2026`, Lines 8a–8c; `congress.usc26.2026 § 163(h)(3)(F)`; `irs.p936.2025`, pp. 14–16 |
| `us.scha.l8d` | **NEW 2026:** Mortgage insurance premiums | **Permanent via `§ 70108`:** If `mip_contract_post_2006 && mip_is_acquisition_debt`: `raw = sum(us.1098.*.box5) + us.scha.mortgage.mip_paid`. Phased out under `§ 163(h)(3)(E)(ii)` by `10%` per `$1,000` (`$500` MFS) or fraction thereof (`ceil`) over `$100,000` (`$50,000` MFS) AGI: `steps = ceil(max(0, AGI - thresh) / step)`; `l8d = max(0, raw - round(raw * min(1, 0.10 * steps)))` | dollars | `congress.pl119-21.2025 § 70108(a)(1)(D)`, p. 93; `congress.usc26.2026 § 163(h)(3)(E),(F)(i)(III)`; `irs.dft.f1040sa.2026`, Line 8d; `irs.p505.2026`, p. 2 |
| `us.scha.l8e` | Total home mortgage interest & MIP | `l8a + l8b + l8c + l8d` | dollars | `irs.dft.f1040sa.2026`, Line 8e |
| `us.scha.l9` | Investment interest | `us.scha.investment_interest.paid` if no-Form-4952 exception holds (else `Unsupported`) | dollars | `irs.dft.f1040sa.2026`, Line 9 |
| `us.scha.l10` | Total interest paid | `l8e + l9` | dollars | `irs.dft.f1040sa.2026`, Line 10 |
| `us.scha.l11` | Gifts by cash or check (gross) | `cash_first + ordinary_other (where is_noncash == false) + round(0.14 * charity_miles)` (out-of-pocket service expenses at `$0.14`/mi per `i1040sca` p. 10 & `§ 170(i)`) | dollars | `irs.dft.f1040sa.2026`, Line 11; `irs.p526.2025`, pp. 7–8, 33 |
| `us.scha.l12` | Other than by cash or check (gross) | `ordinary_first + capital_gain_first + capital_gain_other` (`Unsupported` if total noncash `> $500` requiring Form 8283) | dollars | `irs.dft.f1040sa.2026`, Line 12 |
| `us.scha.ws.charity.floor` | **NEW 2026:** `0.5%` AGI Floor (`§ 170(b)(1)(I)`) | `floor = round(0.005 * max(0, AGI))`. Applied to current-year contributions otherwise allowable under percentage limits in strict statutory bucket order: **(1) `capital_gain_other` (`§ 170(b)(1)(D)`, `20%`) -> (2) `capital_gain_first` (`(C)`, `30%`) -> (3) `ordinary_other` (`(B)`, `30%`) -> (4) qualified conservation (`(E)`, `50%/100%`, `Unsupported`) -> (5) `ordinary_first` (`(A)`, `50%`) -> (6) `cash_first` (`(G)`, `60%`)**. See § 2C below for percentage caps & carryforward interaction (`§ 170(d)(1)(C)`) | dollars | `congress.pl119-21.2025 § 70425(a)`, pp. 165–167; `congress.usc26.2026 §§ 170(b)(1)(I), 170(d)(1)(C)`; `irs.p505.2026`, Worksheet 2-5, p. 36 |
| `us.scha.l13` | Allowable current-year charity (after `0.5%` floor) | Output from Charitable Contribution Limitation Worksheet (`l11 + l12` after `60%/50%/30%/20%` percentage limits and `0.5%` AGI floor reduction) | dollars | `irs.dft.f1040sa.2026`, Line 13; `irs.p505.2026`, Worksheet 2-5, p. 36 |
| `us.scha.l14` | Carryover from prior year | 5-year FIFO absorption across `2021..=2025` carryover rows (`us.scha.charity.carryover.<n>.*`) within remaining category AGI capacity; `2021` unused amounts expire after TY2026 (`us.scha.ws.charity_carryover.2021.expired`) | dollars | `irs.dft.f1040sa.2026`, Line 14; `congress.usc26.2026 § 170(d)(1)`; `crates/t4a-import/src/prior_year.rs` |
| `us.scha.l15` | Total charitable deduction | `l13 + l14` | dollars | `irs.dft.f1040sa.2026`, Line 15 |
| `us.scha.l16` | Casualty and theft losses | Federally or state-declared disaster (`§ 165(h)(5)` as amended by `§ 70109`); `Unsupported` if `> $0` | dollars | `irs.dft.f1040sa.2026`, Line 16; `congress.pl119-21.2025 § 70109`, pp. 93–94 |
| `us.scha.l17a` | **UPDATED 2026:** Gambling losses | `min(round(0.90 * us.scha.gambling_losses), us.scha.gambling_winnings)` (`90%` of losses, limited to gambling winnings) | dollars | `congress.pl119-21.2025 § 70114`, p. 96; `congress.usc26.2026 § 165(d)(1)`; `irs.p505.2026`, p. 2; `irs.dft.f1040sa.2026`, Line 17a |
| `us.scha.l17b..17j` | Other itemized deductions | Net qualified disaster loss (`17b`), IRD estate tax (`17e`), amortizable bond premium (`17f`), impairment-related work expenses (`17j`), etc. (`Unsupported` if `> $0` unless explicitly scoped) | dollars | `irs.dft.f1040sa.2026`, Lines 17b–17j |
| `us.scha.l17k` | **NEW 2026:** Excess educator expenses | For each eligible educator (`§ 62(d)(1)(A)` as expanded by `§ 67(g)(2)` to interscholastic sports administrators/coaches, and `§ 67(g)(1)(B),(C)` to nonathletic health/PE instructional-activity supplies): qualifying educator expenses not claimed on `Schedule 1` Line 11 (e.g., `max(0, educator_expenses - $350)` for `§ 62(a)(2)(D)` educators, or full eligible `§ 67(g)` expenses when ineligible for `Schedule 1` Line 11; not subject to `2%` floor per `§ 67(b)(13)`) | dollars | `congress.pl119-21.2025 § 70110(b)`, p. 94; `congress.usc26.2026 § 67(b)(13),(g)`; `irs.dft.f1040sa.2026`, Line 17k; `irs.p505.2026`, p. 2 |
| `us.scha.l17z` | Total other itemized deductions | `sum(l17a..l17k)` | dollars | `irs.dft.f1040sa.2026`, Line 17z |
| `us.scha.ws.pre_sec68_total` | Itemized total before `§ 68` | `l4 + l7 + l10 + l15 + l16 + l17z` | dollars | `congress.usc26.2026 § 68(b)` |
| `us.scha.ws.sec68.reduction` | **NEW 2026:** `2/37` Overall Cap (`§ 68`) | Let `thresh = $768,700` (`mfj`/`qss`), `$640,600` (`single`/`hoh`), `$384,350` (`mfs`). Let `ti_plus_item = max(0, us.f1040.l11b - us.f1040.l13a - us.f1040.l13b)` (`AGI` less `Schedule 1-A` & `QBID`; note Form `l18` screens against `$384,350` lowest floor first). If `ti_plus_item <= thresh`: `$0`; else `round((2 / 37) * min(pre_sec68_total, ti_plus_item - thresh))` | dollars | `congress.pl119-21.2025 § 70111`, pp. 94–95; `congress.usc26.2026 § 68(a),(b)`; `irs.dft.f1040sa.2026`, Line 18; `irs.p505.2026`, Worksheet 2-6, p. 37 |
| `us.scha.l18` | **Total itemized deductions** | `max(0, us.scha.ws.pre_sec68_total - us.scha.ws.sec68.reduction)` (shifted from `l17` in 2025 to `l18` in 2026) | dollars | `irs.dft.f1040sa.2026`, Line 18 |
| `us.scha.l19` | Elect itemizing despite lower total | `us.scha.itemize_election` (shifted from `l18` in 2025 to `l19` in 2026) | bool | `irs.dft.f1040sa.2026`, Line 19 |

### 2C. Charitable `0.5%` Floor Ordering, Carryover (`§ 170(d)(1)(C)`), and `§ 68` / Form 1040 / Form 6251 Integration

1. **Bucket Percentage Caps & `0.5%` Floor (`§ 170(b)(1)(I)`, `§ 170(d)(1)(C)`):**
   - Current-year contributions are first tested against the standard Pub 526 percentage limits (`60%` `cash_first` `§ 170(b)(1)(G)`, `50%` `ordinary_first` `(A)`, `30%` `ordinary_other` `(B)`, `30%` `capital_gain_first` `(C)`, `20%` `capital_gain_other` `(D)`, with `60%` cash reducing `50%` and `30%` buckets per `§ 170(b)(1)(B),(G)` as amended by `P.L. 119-21 § 70425(b)`).
   - The `0.5%` AGI floor (`floor = round(0.005 * AGI)`) reduces otherwise-allowable current-year deductions in statutory order `(D) -> (C) -> (B) -> (E) -> (A) -> (G)`. Specifically, for each bucket `b` in that order with tentative allowable current-year amount `allow_b`, `absorbed_floor_b = min(allow_b, remaining_floor)` and `l13_b = allow_b - absorbed_floor_b`.
   - **Carryforward Rule (`§ 170(d)(1)(C)`):** Disallowed `0.5%`-floor amounts are **permanently nondeductible** *unless* an excess carryforward arises from a percentage limit in 2026 (`§ 170(d)(1)(C)(i),(iii)`), in which case `absorbed_floor_b` is added to that bucket's 5-year carryforward (`2027..=2031`) *(see § 9 Open Question #3 regarding single-bucket vs. cross-bucket excess trigger pending `i1040sca (2026)`)*.
   - **Prior-Year Carryover (`2021..=2025` -> `scha.l14`):** Prior-year carryovers absorbed in FIFO order (`2021` oldest first) against remaining category AGI capacity are **NOT** subject to a second `0.5%` AGI floor in 2026 (`§ 170(b)(1)(I)` applies to current-year contributions; `irs.dft.f1040sa.2026` places `Charitable Contribution Limitation Worksheet` on `l13` and `Carryover from prior year` on `l14`). Emit carryforwards to TY2027 under `us.scha.ws.charity_carryover.<cat>.carryforward_2027.<2022..=2026>` and mark `us.scha.ws.charity_carryover.2021.expired`.
2. **Form 1040 & QBID Integration:**
   - `us.f1040.itemizes = us.itemizes_deductions || us.scha.itemize_election || (MFS && us.spouse.itemizes_separate) || (us.scha.l18 > us.std_deduction.total)`.
   - When `us.f1040.itemizes == true`: `us.f1040.l12e = us.scha.l18`, and **`us.f1040.charity_non_itemizer = $0`** (`§ 170(p)` applies only to non-itemizers).
   - **QBID (`§ 199A(e)(1)` via `P.L. 119-21 § 70111(b)`):** Taxable income before QBID (`TI_pre_QBI` on Form 8995) MUST be computed **without regard to `§ 68`** — i.e., subtracting `us.scha.ws.pre_sec68_total` rather than `us.scha.l18` when determining `TI_pre_QBI` and the `20% * (TI_pre_QBI - net_cap_gain)` cap!
3. **Form 6251 (AMT) Integration (`irs.dft.f6251.2026`, `congress.usc26.2026 § 56(b)(1)`):**
   - `us.f6251.l1a = us.f1040.l14 - us.sch1a.l37` *(note: draft `f6251.2026` references `Schedule 1-A, line 43` senior deduction; `t4a-fed-2026` currently names that node `us.sch1a.l37`)*.
   - **`us.f6251.l2a`:** When `us.f1040.itemizes == true`, **`us.f6251.l2a = us.scha.l7`** (`scha.l5e + scha.l6`, adding back deducted state/local and foreign taxes per `irs.dft.f6251.2026` Line 2a and `§ 56(b)(1)(A)(ii)`); otherwise `us.f6251.l2a = us.f1040.l12e` (`§ 63(c)` standard deduction only, excluding `charity_non_itemizer`).
   - **`us.f6251.l3` (or `us.amt.other_adjustments`):** Under `IRC § 56(b)(1)(E)` (`"Section 68 shall not apply"`), when itemizing and `us.scha.ws.sec68.reduction > $0`, subtract `us.scha.ws.sec68.reduction` (`-us.scha.ws.sec68.reduction`) on Form 6251 Line 3 so the `2/37` regular-tax reduction is restored for AMTI. *(Note: `§ 56(b)(1)(B)` investment interest / `§ 56(b)(1)(A)(i)` miscellaneous itemized adjustments are already handled via `l2c` or disallowed for regular tax).*

---

## 3. Form 2441 — Child and Dependent Care Expenses (`f2441`)

### 3A. Inputs (Canonical `us.dcare.*` / `us.{taxpayer,spouse}.dcare.*` matching `t4a-fed-2025` `f2441.rs`)

| Fact id | Type | Meaning | Source |
| :--- | :--- | :--- | :--- |
| `us.dcare.qualifying_persons_count` | Integer | Number of qualifying persons (`< 13` dependent, disabled spouse, or disabled dependent/would-be dependent with gross income `< $5,300`) | `irs.dft.i2441.2026`, pp. 2–3 |
| `us.dcare.qp.<0..2>.expenses_paid_2026`, `*.over12_disabled` | Money, Bool | Per-QP expenses incurred & paid in 2026 (net of excluded/deducted benefits; 3 form rows `<0..2>`) | `irs.dft.f2441.2026`, Line 2 |
| `us.dcare.expenses_paid_2026` | Money | Aggregate 2026 qualifying care expenses paid (net of `l28` benefits) | `irs.dft.f2441.2026`, Line 30 |
| `us.dcare.expenses_incurred_2026` | Money | Aggregate 2026 qualifying care expenses incurred (for Part III `l16`) | `irs.dft.f2441.2026`, Line 16 |
| `us.dcare.provider_count`, `us.dcare.provider.<0..2>.{amount_paid,household_employee}` | Int, Money, Bool | Care provider amounts & household employee flag (`Schedule H` warning if `true`; 3 form columns `<0..2>`) | `irs.dft.f2441.2026`, Lines 1a–1e |
| `us.dcare.{grace_period_used,forfeited_or_carried,self_employed_benefits,plan_max}` | Money | 2025 grace-period benefits used (`l13`), forfeited/carried to 2027 (`l14`), SE benefits (`l22`), employer plan max (`l21`) | `irs.dft.f2441.2026`, Lines 13–22 |
| `us.{taxpayer,spouse}.dcare.{benefits_in_box1,earned_income,taxable_benefits,student_disabled_months}` | Money, Int | W-2 box 10 already in box 1, MFS spouse earned income, taxable benefit split, student/disabled months | `irs.dft.i2441.2026`, pp. 3–6 |
| `us.{taxpayer,spouse}.dcare.month.<1..12>.{earned_income,student_or_disabled}` | Money, Bool | Monthly earned income & student/disabled flags (`$250` 1 QP / `$500` 2+ QPs deemed monthly income; one spouse only if both S/D in same month) | `irs.dft.i2441.2026`, p. 4 |
| `us.mfs.{lived_apart_last_6_months,home_of_qp_over_half_year,paid_over_half_home_cost}` | Bool | MFS "considered unmarried" Box A criteria | `irs.dft.i2441.2026`, p. 3 |
| `us.dcare.{qualifying_persons_confirmed,providers_eligible_confirmed,work_related_confirmed}` | Bool | Required eligibility confirmations | `irs.dft.i2441.2026`, pp. 2–4 |
| `us.f2441.prior_year_expenses_paid_2026` | Money | 2025 care expenses paid in 2026 (Worksheet A -> `Unsupported` if `> $0`) | `irs.dft.f2441.2026`, Line 9b |

*(Implementation note: `t4a-fed-2025` `f2441.rs` uses `_2025` suffixes on `us.dcare.expenses_paid_2025`, `expenses_incurred_2025`, `qp.<0..2>.expenses_paid_2025`, and `us.f2441.prior_year_expenses_paid_2025`; `t4a-fed-2026` uses `_2026` suffixes.)*

### 3B. Form 2441 Lines & Exact 2026 Two-Tier Percentage Schedule (`irs.dft.f2441.2026`, pp. 1–2; `irs.dft.i2441.2026`, pp. 5–6)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f2441.box_a` | MFS considered unmarried | `MFS && lived_apart_last_6_months && home_of_qp_over_half_year && paid_over_half_home_cost` | bool | `irs.dft.f2441.2026`, Line A; `irs.dft.i2441.2026`, p. 3 |
| `us.f2441.box_b` | Student/disabled deemed income | `true` if `student_disabled_months > 0` or any month `student_or_disabled == true` | bool | `irs.dft.f2441.2026`, Line B |
| `us.f2441.l12` | Dependent care benefits received | `sum(w2.*.box10) - benefits_in_box1 + self_employed_benefits` | dollars | `irs.dft.f2441.2026`, Line 12 |
| `us.f2441.l13..l15` | Net benefits | `l15 = max(0, l12 + l13 - l14)` | dollars | `irs.dft.f2441.2026`, Lines 13–15 |
| `us.f2441.l16`, `l17` | Incurred expenses & cap | `l16 = us.dcare.expenses_incurred_2026`; `l17 = min(l15, l16)` | dollars | `irs.dft.f2441.2026`, Lines 16–17 |
| `us.f2441.l18`, `l19` | Earned income (excl. `l12`) | Taxpayer (`l18`) and spouse (`l19`, or `l18` if not MFJ/non-Box-A MFS), with `$250/$500` monthly student/disabled floor | dollars | `irs.dft.f2441.2026`, Lines 18–19; `irs.dft.i2441.2026`, pp. 4–5 |
| `us.f2441.l20` | Tentative exclusion | `max(0, min(l17, l18, l19))` | dollars | `irs.dft.f2441.2026`, Line 20 |
| `us.f2441.l21` | **UPDATED 2026:** Statutory plan limit (`§ 129`) | **`$7,500`** (`$3,750` if `MFS && !box_a`), capped at `us.dcare.plan_max` if provided | dollars | `congress.pl119-21.2025 § 70404`, p. 144; `congress.usc26.2026 § 129(a)(2)(A)`; `irs.dft.f2441.2026`, Line 21 |
| `us.f2441.l22..l25` | Excluded / deductible benefits | `l22 = self_employed_benefits` (`Unsupported` if `> 0`); `l23 = max(0, l15 - l22)`; `l24 = min(l20, l21, l22)`; `l25 = max(0, min(l20, l21) - l24)` | dollars | `irs.dft.f2441.2026`, Lines 22–25 |
| `us.f2441.l26` | Taxable dependent care benefits | `max(0, l23 - l25)` -> **`us.f1040.l1e`** | dollars | `irs.dft.f2441.2026`, Line 26; `irs.dft.f1040.2026`, Line 1e |
| `us.f2441.l27..l31` | Credit dollar limit after benefits | `l27 = $3,000` (1 QP) or `$6,000` (2+ QPs); `l28 = l24 + l25`; `l29 = max(0, l27 - l28)`; `l30 = us.dcare.expenses_paid_2026`; `l31 = 0` if `l27 <= l28` else `min(l29, l30)` | dollars | `irs.dft.f2441.2026`, Lines 27–31 |
| `us.f2441.l3` | Allowable qualifying expenses | `l31` if Part III completed (`l12 > 0 || l13 > 0`), else `min(l30, l27)` | dollars | `irs.dft.f2441.2026`, Line 3 |
| `us.f2441.l4..l6` | Earned income limit (incl. `l26`) | `l6 = 0` if `MFS && !box_a`, else `max(0, min(l3, l4, l5))` | dollars | `irs.dft.f2441.2026`, Lines 4–6 |
| `us.f2441.l7` | AGI | `us.f1040.l11a` | dollars | `irs.dft.f2441.2026`, Line 7 |
| `us.f2441.l8` | **NEW 2026:** Two-tier credit percentage (`§ 21(a)(2)`) | Look up `l7` in exact 2026 schedule below (`0.50` down to `0.20`): Tier 1 (`0.50 -> 0.35`) above `$15,000` by `$2,000` steps (`$15k..$43k`); Tier 2 (`0.35 -> 0.20`) above **`$150,000` by `$4,000` steps (`MFJ`, floor `0.20` above `$206,000`)** or above **`$75,000` by `$2,000` steps (all other statuses, floor `0.20` above `$103,000`)** | rate (2 dec) | `congress.pl119-21.2025 § 70405`, pp. 144–145; `irs.dft.i2441.2026`, pp. 2, 6 |
| `us.f2441.l9a..l9c` | Tentative credit | `l9a = round(l6 * l8)`; `l9b = prior_year_expenses_paid_2026` (`Unsupported` if `> 0`); `l9c = l9a + l9b` | dollars | `irs.dft.f2441.2026`, Lines 9a–9c |
| `us.f2441.l10` | Tax liability limit | Credit Limit Worksheet: `max(0, us.f1040.l18 - us.sch3.l1 - us.sch3.l6l)` | dollars | `irs.dft.i2441.2026`, p. 5 |
| `us.f2441.l11` | **Child & dependent care credit** | `min(l9c, l10)` -> **`us.sch3.l2`** | dollars | `irs.dft.f2441.2026`, Line 11 |

#### Exact TY2026 Form 2441 Line 8 Rate Table (`irs.dft.i2441.2026`, p. 6; `P.L. 119-21 § 70405`)

- **Tier 1 (All Eligible Filing Statuses, `AGI $0`–`$43,000`):**
  - `$0 – $15,000`: **`0.50`**; then `-0.01` per `$2,000` bracket: `$15,000–$17,000` (`0.49`), `$17,000–$19,000` (`0.48`), `$19,000–$21,000` (`0.47`), `$21,000–$23,000` (`0.46`), `$23,000–$25,000` (`0.45`), `$25,000–$27,000` (`0.44`), `$27,000–$29,000` (`0.43`), `$29,000–$31,000` (`0.42`), `$31,000–$33,000` (`0.41`), `$33,000–$35,000` (`0.40`), `$35,000–$37,000` (`0.39`), `$37,000–$39,000` (`0.38`), `$39,000–$41,000` (`0.37`), `$41,000–$43,000` (`0.36`).
- **Plateau & Tier 2 (`MFJ` vs. All Other Filing Statuses):**
  - **MFJ:** `$43,000 – $150,000`: **`0.35`**; then `-0.01` per **`$4,000`** bracket: `$150k–$154k` (`0.34`), `$154k–$158k` (`0.33`), `$158k–$162k` (`0.32`), `$162k–$166k` (`0.31`), `$166k–$170k` (`0.30`), `$170k–$174k` (`0.29`), `$174k–$178k` (`0.28`), `$178k–$182k` (`0.27`), `$182k–$186k` (`0.26`), `$186k–$190k` (`0.25`), `$190k–$194k` (`0.24`), `$194k–$198k` (`0.23`), `$198k–$202k` (`0.22`), `$202k–$206k` (`0.21`), **`> $206,000`**: **`0.20`**.
  - **Single, HOH, QSS, MFS (Box A):** `$43,000 – $75,000`: **`0.35`**; then `-0.01` per **`$2,000`** bracket: `$75k–$77k` (`0.34`), `$77k–$79k` (`0.33`), `$79k–$81k` (`0.32`), `$81k–$83k` (`0.31`), `$83k–$85k` (`0.30`), `$85k–$87k` (`0.29`), `$87k–$89k` (`0.28`), `$89k–$91k` (`0.27`), `$91k–$93k` (`0.26`), `$93k–$95k` (`0.25`), `$95k–$97k` (`0.24`), `$97k–$99k` (`0.23`), `$99k–$101k` (`0.22`), `$101k–$103k` (`0.21`), **`> $103,000`**: **`0.20`**.
  - *(Note: Boundary is `"Over: lo — But not over: hi"`, i.e., `lo < AGI <= hi`, matching `t4a-fed-2025` `rate_for` lookup `agi <= agi_up_to`.)*

---

## 4. Form 8863 — Education Credits (`f8863`)

### 4A. Inputs (`us.edu.*` canonical repeat-group schema matching `t4a-fed-2025` `f8863.rs`)

| Fact id | Type | Meaning | Source |
| :--- | :--- | :--- | :--- |
| `us.edu.filer_not_claimed_confirmed`, `us.edu.residency_confirmed` | Bool | Not claimed as dependent; not nonresident alien without election | `irs.dft.i8863.2026`, p. 4 |
| `us.edu.filer_tin_confirmed` | Bool | **UPDATED 2026 (`§ 70606`):** Valid work-authorized SSN (`§ 24(h)(7)`) issued by return due date (incl. extensions) for taxpayer (or **at least one spouse on MFJ**); applies to **both AOTC and LLC** | `congress.pl119-21.2025 § 70606`, p. 219; `irs.dft.f8863.2026`, p. 1; `irs.dft.i8863.2026`, pp. 2–3 |
| `us.taxpayer.ssn_valid_for_employment`, `us.spouse.ssn_valid_for_employment` | Bool | Work-authorized SSN flags (used to enforce `§ 25A(g)(1)(A),(C)` automatically when available) | `congress.pl119-21.2025 § 70606`; `irs.dft.i8863.2026`, p. 2 |
| `us.edu.student.<0..4>.is_dependent`, `*.person_index` | Bool, Int | Whether student is a dependent (not taxpayer/spouse); if dependent, **student MUST also have a valid work-authorized SSN** (`§ 25A(g)(1)(A)(ii),(C)`) | `irs.dft.i8863.2026`, pp. 2–3 |
| `us.edu.student.<0..4>.{qee_paid_2026,tax_free_assistance_2026}` | Money | Student-level QEE paid in 2026 & tax-free assistance (when period breakdown absent) | `irs.dft.i8863.2026`, pp. 5–6, 10 |
| `us.edu.student.<0..4>.period.<0..2>.{qee_paid_2026,tax_free_assistance_2026}` | Money | Academic-period QEE & tax-free assistance (each period floored at `$0` before summing; handles excess scholarship per period) | `irs.dft.i8863.2026`, pp. 5–6, 10 |
| `us.edu.student.<0..4>.{aotc_prior_years,half_time_degree,completed_4_years_before_2026,felony_drug,credit_choice}` | Int, Bool, Enum | Lines 23–26 eligibility answers & `"aotc" | "llc"` choice | `irs.dft.f8863.2026`, Lines 23–26 |
| `us.edu.student.<0..4>.{eligible_person_confirmed,tin_by_due_date_confirmed,institution_eligible_confirmed,form_1098t_requirement_confirmed,aotc_ein_confirmed}` | Bool | Student valid SSN (`tin_by_due_date_confirmed`), institution eligibility, Form 1098-T / exception confirmation, and **statutory AOTC institutional EIN (`§ 25A(g)(1)(B)`)** confirmation | `irs.dft.i8863.2026`, pp. 2–5, 8–9 |
| `us.edu.student.<0..4>.institution.<0..1>.{received_1098t_2026,received_1098t_2025_box7,ein}` | Bool, Text | Lines `22a(2)–(4)` & `22b(2)–(4)` Form 1098-T & institution EIN | `irs.dft.f8863.2026`, Line 22 |
| `us.f8863.{has_recapture,form_8862_required}` | Bool | Credit recapture / Form 8862 required -> `Unsupported` if `true` | `irs.dft.i8863.2026`, pp. 2, 7 |

*(Implementation note: `t4a-fed-2026` uses `2026` / `2025_box7` suffixes on `us.edu.student.*` facts; accept legacy `_2025` aliases only if migrated via `t4a-import`, never mixing tax-year labels. Note that `crates/t4a-fed-2025/src/rules/f8863.rs` and `app/src/lib/engine/mock-groups.ts` currently use `qee_paid_2025` / `completed_4_years_before_2025` for TY2025 and require year-aware field routing when TY2026 Phase-2 UI ships.)*

### 4B. Form 8863 Lines (`irs.dft.f8863.2026`, pp. 2–3; `irs.dft.i8863.2026`, pp. 3–10)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f8863.{s}.aqee` | Student `s` AQEE (`s in 0..=4`) | If period inputs present: `sum_p(max(0, qee_p - asst_p))`; else `max(0, qee - asst)` | dollars | `irs.dft.i8863.2026`, p. 10 |
| `us.f8863.{s}.aotc_eligible` | Student `s` AOTC eligible | `aqee > 0 && credit_choice != "llc" && aotc_prior_years < 4 && half_time_degree && !completed_4_years_before_2026 && !felony_drug` | bool | `irs.dft.f8863.2026`, Lines 23–26 |
| `us.f8863.{s}.l27..l30` | Student `s` tentative AOTC | If `aotc_eligible`: `l27 = min(aqee, $4,000)`, `l28 = max(0, l27 - $2,000)`, `l29 = round(0.25 * l28)`, `l30 = l27` if `l28 == 0` else `$2,000 + l29` (max `$2,500`/student) | dollars | `irs.dft.f8863.2026`, Lines 27–30 |
| `us.f8863.{s}.l31` | Student `s` LLC QEE | `aqee` if `!aotc_eligible || credit_choice == "llc"`, else `$0` | dollars | `irs.dft.f8863.2026`, Line 31 |
| `us.f8863.l1` | Total tentative AOTC | `sum(us.f8863.{0..4}.l30)` | dollars | `irs.dft.f8863.2026`, Line 1 |
| `us.f8863.l2..l6` | AOTC MAGI phaseout | `l2 = $180,000` (`mfj`) / `$90,000` (`single/hoh/qss`) / `$0` (`mfs` ineligible); `l3 = us.f1040.l11a` (+ excluded PR/2555/4563 income -> `Unsupported`); `l4 = max(0, l2 - l3)`; `l5 = $20,000` (`mfj`) / `$10,000` (other); `l6 = 0` if `l4 == 0`, `1.000` if `l4 >= l5`, else `round_3_dec(l4 / l5)` (`$80k–$90k` / `$160k–$180k` phaseout) | ratio (3 dec) | `irs.dft.f8863.2026`, Lines 2–6; `congress.usc26.2026 § 25A(d)` |
| `us.f8863.l7` | Allowable AOTC | `round(l1 * l6)` | dollars | `irs.dft.f8863.2026`, Line 7 |
| `us.f8863.under_24_restricted` | Under-24 refundable restriction | `true` if `!MFJ && age_at_end_2026 < 24 && (age < 18 || (age == 18 && earned < half_support) || (18 < age < 24 && full_time_student && earned < half_support)) && parent_alive` | bool | `irs.dft.i8863.2026`, p. 8 |
| `us.f8863.l8` | **Refundable AOTC** | `$0` if `!eligibility_confirmed || under_24_restricted`; else `round(0.40 * l7)` -> **`us.f1040.l29`** | dollars | `irs.dft.f8863.2026`, Line 8; `irs.dft.f1040.2026`, Line 29 |
| `us.f8863.l9` | Nonrefundable AOTC | `max(0, l7 - l8)` | dollars | `irs.dft.f8863.2026`, Line 9 |
| `us.f8863.l10..l18` | LLC & MAGI phaseout | `l10 = sum(us.f8863.{0..4}.l31)`; `l11 = min(l10, $10,000)`; `l12 = round(0.20 * l11)` (max `$2,000`/return); `l13..l17` mirror `l2..l6`; `l18 = round(l12 * l17)` | dollars | `irs.dft.f8863.2026`, Lines 10–18 |
| `us.f8863.l19` | **Nonrefundable education credits** | `$0` if `!eligibility_confirmed`; else Credit Limit Worksheet: `min(l18 + l9, max(0, us.f1040.l18 - (us.sch3.l1 + us.sch3.l2 + us.sch3.l6d + us.sch3.l6l)))` -> **`us.sch3.l3`** | dollars | `irs.dft.f8863.2026`, Line 19; `irs.dft.i8863.2026`, p. 9 |

- **New 2026 SSN & EIN Gates (`P.L. 119-21 § 70606`, `IRC § 25A(g)(1)`):**
  - If filing `MFJ`, **only one spouse** is required to have a valid work-authorized SSN (even if the other spouse without an SSN is the student, enter that spouse's ITIN on line 21; `irs.dft.i8863.2026`, p. 3 Tip & p. 9).
  - If the student is a **dependent**, both the filer (or >= 1 MFJ spouse) **and** the dependent student must have valid work-authorized SSNs issued before the return due date (incl. extensions).
  - For **AOTC**, the institution's **EIN** must be entered on line `22a(4)` / `22b(4)` (`aotc_ein_confirmed`).

---

## 5. Schedule E Part I, Form 8582, & Form 4562 (`sche`, `f8582`, `f4562`)

### 5A. Schedule E Part I & Form 8582 Inputs & Carryover IDs (`t4a-import` `prior_year.rs`)

| Fact id | Type | Meaning | Source |
| :--- | :--- | :--- | :--- |
| `us.rental.property.<0..2>.address.{street,city,state,zip}`, `property_type` (`1..8`), `fair_rental_days`, `personal_use_days`, `qjv` | Mixed | Up to 3 rental properties (`max: 3`); supported scope requires `personal_use_days == 0`, residential (`1` or `2`), not disposed (`disposed_of_in_tax_year == false`) | `irs.dft.f1040se.2026`, Lines 1–2; `t4a-fed-2025` `sche.rs` |
| `us.rental.property.<0..2>.active_participation` | Bool | Active participation (`§ 469(i)(6)`) for `$25,000` special allowance | `irs.dft.f8582.2026`, Part II |
| `us.rental.property.<0..2>.prior_unallowed_loss` | Money | Prior-year Form 8582 Part VII unallowed passive loss carryforward (auto-populated by `t4a-import` `prior_year.rs` from prior `us.rental.property.<p>.unallowed_loss_carryforward`) | `crates/t4a-import/src/prior_year.rs`, ll. 266–304; `irs.dft.f8582.2026`, Line 1c |
| `us.rental.property.<0..2>.{building_basis,prior_depreciation,placed_in_service_year,placed_in_service_month,is_foreign,l18_user,depreciation_override}` | Mixed | Building roll-forward & depreciation inputs (auto-populated by `t4a-import` `prior_year.rs`: `prior_depreciation` = prior + current) | `crates/t4a-import/src/prior_year.rs`, ll. 379–447 |
| `us.rental.property.<0..2>.l3`, `l5..l17`, `l13a`, `l13b`, `l19_user`, `other_expenses` | Money | Gross rents (`l3`), expenses (`l5..l12`, **`l13a` vehicle loan + `l13b` other interest** on 2026 draft Schedule E, `l14..l17`, `l19`) | `irs.dft.f1040se.2026`, Lines 3–19 |
| `us.mfs_lived_apart_all_year` / `us.mfs.lived_apart_all_year` | Bool | MFS taxpayer lived apart from spouse at all times during 2026 (`§ 469(i)(5)`) | `irs.dft.f8582.2026`, p. 1 Caution |
| `us.rental.real_estate_professional`, `us.f8582.must_file`, `us.f8582.other_passive_activities` | Bool, Money | `§ 469(c)(7)` RE professional (`Unsupported`), forced filing flag, other passive activities (`Unsupported` if `!= 0`) | `irs.dft.f1040se.2026`, Line 43; `irs.dft.f8582.2026` |

### 5B. Schedule E Part I & Form 8582 Rules (`irs.dft.f1040se.2026`; `irs.dft.f8582.2026`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.rental.property.{p}.l13` | Interest (non-mortgage) | `l13a (vehicle loan) + l13b (other)` (or direct `l13`) | dollars | `irs.dft.f1040se.2026`, Lines 13a–13b |
| `us.rental.property.{p}.l18` | Depreciation expense | `depreciation_override`, else `us.f4562.sche.{p}.l22 + l18_user`, else if `building_basis > 0`: domestic `27.5`-yr GDS (`2/55 * basis` full year if `1998..2025`, `(2*(12 - m) + 1)/660 * basis` mid-month if `2026`) or foreign `30`-yr ADS (`§ 168(g)`) | dollars | `irs.dft.f1040se.2026`, Line 18; `irs.p527.2025`, p. 14 |
| `us.rental.property.{p}.l19` | Other expenses | `l19_user + other_expenses + us.f4562.sche.{p}.l44` | dollars | `irs.dft.f1040se.2026`, Line 19 |
| `us.rental.property.{p}.l20`, `l21` | Total expenses & net income/(loss) | `l20 = sum(l5..l19)`; `l21 = l3 - l20` | dollars | `irs.dft.f1040se.2026`, Lines 20–21 |
| `us.f8582.l1a..l1d`, `l3` | Passive activity loss summary | `l1a = sum(max(0, property.{p}.l21))`; `l1b = sum(max(0, -property.{p}.l21))`; `l1c = sum(prior_unallowed_loss)`; `l1d = l1a - l1b - l1c`; `l3 = l1d` | dollars | `irs.dft.f8582.2026`, Lines 1a–3 |
| `us.f8582.l4..l9` | **`$25,000` Special Allowance** | `l4 = abs(min(0, l3))`. `l5 = $150,000` (`$75,000` if `MFS && lived_apart_all_year`; `$0` if `MFS && !lived_apart_all_year`). `l6 = max(0, MAGI_before_passive_loss)` (AGI computed without passive loss, IRA deduction, taxable SS, SLI, etc. per `i8582`). `l7 = max(0, l5 - l6)`. `max_allow = $25,000` (`$12,500` MFS apart; `$0` MFS together). `l8 = min(max_allow, round(0.50 * l7))`. `l9 = min(l4, l8)` | dollars | `congress.usc26.2026 § 469(i)`; `irs.dft.f8582.2026`, Lines 4–9 |
| `us.f8582.l10`, `l11` | Total losses allowed | `l10 = l1a`; `l11 = l9 + l10` | dollars | `irs.dft.f8582.2026`, Lines 10–11 |
| `us.f8582.pt7.{p}.col_c`, `pt8.{p}.col_c` | Per-property unallowed / allowed loss | Proportional allocation via Form 8582 Parts IV, VI, VII, VIII among properties with overall losses; `us.rental.property.{p}.l22 = -l21` if `!f8582.required` else `pt8.{p}.col_c`; `us.rental.property.{p}.unallowed_loss_carryforward = pt7.{p}.col_c` (0 if `!f8582.required`) | dollars | `irs.dft.f8582.2026`, Parts IV–VIII; `irs.dft.f1040se.2026`, Line 22 |
| `us.sche.l24..l26`, `l41` | Schedule E summary | `l24 = sum(max(0, l21))`; `l25 = sum(l22)`; `l26 = l24 - l25`; `l41 = l26` -> **`us.sch1.l5`** | dollars | `irs.dft.f1040se.2026`, Lines 24–26, 41; `irs.dft.f1040s1.2026`, Line 5 |

### 5C. Form 4562 — Depreciation & Amortization (`f4562`, `irs.dft.f4562.2026`, `irs.rp-25-32.2025 § 4.24`, `P.L. 119-21 §§ 70301, 70306`)

Per-activity instances (`us.f4562.schc.<0..2>`, `us.f4562.sche.<0..2>`, `us.f4562.direct`) and return-level aggregation (`us.f4562.l1..l44`), matching `t4a-fed-2025` `f4562.rs` and `t4a-import` `prior_year.rs`:

| Line / Parameter | TY2026 Value / Rule | Citation |
| :--- | :--- | :--- |
| `us.f4562.*.l1` (`§ 179` dollar cap) | **`$2,560,000`** (indexed for TY2026 under `§ 179(b)(1)` / `§ 70306`; SUV `§ 179(b)(5)(A)` cap **`$32,000`**; MFS default `50%` allocation) | `irs.rp-25-32.2025 § 4.24`, p. 21; `congress.pl119-21.2025 § 70306`, p. 127 |
| `us.f4562.*.l3` (`§ 179` phaseout threshold) | **`$4,090,000`** (`l4 = max(0, l2 - $4,090,000)`, `l5 = max(0, l1 - l4)`) | `irs.rp-25-32.2025 § 4.24`, p. 21 |
| `us.f4562.*.l11..l13` (`§ 179` income limit & carryover) | `l10` carryover from 2025 Form 4562 `l13`; `l11 = min(max(0, active_trade_business_income), l5)`; `l12 = min(l9 + l10, l11)`; `l13 = max(0, l9 + l10 - l12)` (carryover to 2027) | `irs.dft.f4562.2026`, Lines 10–13 |
| `us.f4562.*.l14a` (`§ 168(k)` bonus depreciation) | **`100%` permanent** special depreciation allowance for qualified property (MACRS recovery `<= 20 yrs`) placed in service in 2026 (`§ 168(k)(1),(2)` as made permanent by `P.L. 119-21 § 70301`), unless taxpayer elects out by class (`§ 168(k)(7)`, `bonus.opt_out_all` / `l14.elect_out`) | `congress.pl119-21.2025 § 70301`, p. 118; `congress.usc26.2026 § 168(k)`; `irs.dft.f4562.2026`, Line 14a |
| `us.f4562.*.l14b..l14d`, `l19k` | `l14b` (`§ 168(k)(5)` specified plants), `l14c` (`§ 168(m)` reuse/recycle), `l14d` & `l19k` (`§ 168(n)` **Qualified Production Property** — new on 2026 draft Form 4562): emit **`Unsupported`** if non-zero pending `i4562 (2026)` | `irs.dft.f4562.2026`, Lines 14b–14d, 19k; `congress.usc26.2026 § 168(n)` |
| `us.f4562.*.l17` (prior-year MACRS) | Aggregate MACRS deductions for assets placed in service before 2026 (`l17.prior_year_macrs` / `l17_user`) | `irs.dft.f4562.2026`, Line 17 |
| `us.f4562.*.l19a..l19j` (MACRS GDS Year 1) | `l19a` 3-yr (`33.33%` HY), `l19b` 5-yr (`20%` HY), `l19c` 7-yr (`14.29%` HY), `l19d` 10-yr (`10%` HY), `l19e` 15-yr (`5%` HY), `l19f` 20-yr (`3.75%` HY), `l19g` 25-yr (`2%` HY), `l19h` 50-yr MM, `l19i` Residential rental **`27.5 yrs` MM S/L** (`3.485%..0.152%`), `l19j` Nonresidential real **`39 yrs` MM S/L** (`2.461%..0.107%`); MQ convention supported via Pub 946 Table A-2..A-5 | `irs.dft.f4562.2026`, Lines 19a–19j; `irs.p946.2025`, Tables A-1..A-18 |
| `us.f4562.*.l20a..l20e` (MACRS ADS) | `l20c` 30-yr residential (`3.204%..0.139%` MM S/L), `l20d` 40-yr nonresidential MM S/L, etc. | `irs.dft.f4562.2026`, Lines 20a–20e; `irs.p946.2025` |
| `us.f4562.*.l21`, `l22` (Summary) | `l21 = l28` (listed property); `l22 = l12 + l14a + l16 + l17 + sum(l19a..l20e.g) + l21` -> feeds `us.schc.{n}.l13` / `us.rental.property.{p}.l18` | `irs.dft.f4562.2026`, Lines 21–22 |
| `us.f4562.*.l24..l36` (Part V Listed Property) | `l33` total miles (`l30 + l31 + l32`). **2026 `§ 280F` passenger automobile dollar limits:** emit **`Unsupported`** for passenger autos (`is_passenger_auto == true`) placed in service in 2026 pending the 2026 IRS `§ 280F` Revenue Procedure (no 2026 `§ 280F` Rev. Proc. cached) | `irs.dft.f4562.2026`, Lines 24–36; `congress.usc26.2026 § 280F` |
| `us.f4562.*.l42..l44` (Amortization) | `amort.{0..3}` / `l42.{0..1}.{a,b,c,e,f}` -> `l44` feeds `us.schc.{n}.l48` / `us.rental.property.{p}.l19` | `irs.dft.f4562.2026`, Page 1/Part VI (unchanged) |

- **Exact `t4a-import` Asset Roll-Forward IDs (`crates/t4a-import/src/prior_year.rs`):**
  - Rental buildings: `us.rental.property.{0..2}.{building_basis,prior_depreciation,placed_in_service_year,placed_in_service_month,is_foreign}`.
  - Form 4562 assets: `us.f4562.{schc.<0..2>,sche.<0..2>,direct}.{sec179.<0..3>,l14.*,gds.l19<a..j>.<0..3>,ads.l20<a..e>.<0..3>,listed.<0..1>,amort.<0..1>,l17}` and `us.f4562.l13` (`sec179_carryover` -> `agg.sec179.carryover_from_2025`).

---

## 6. Explicit `Unsupported` Boundaries (Phase-2 Scope)

1. **Undated Single-Total Mileage:** Any non-zero `us.schc.*.business_miles`, `us.schc.*.vehicle.*.business_miles`, `us.schc.*.vehicle.*.miles_business`, `us.schc.*.exp.car_and_truck_standard_miles`, `us.scha.medical_miles`, or `us.medical_miles` emits `Unsupported` requiring H1 (`2026-01-01..=2026-06-30`) vs. H2 (`2026-07-01..=2026-12-31`) split.
2. **Form 8283 / Noncash Charity `> $500`:** Any `us.f8283.*` or noncash `us.scha.l12 > $500` emits `Unsupported` pending final 2026 Form 8283 (`irs.dft.f1040sa.2026`, Line 12).
3. **Form 4684 Casualties (`scha.l16`, `l17b`), Form 4952 Investment Interest (`scha.l9` when exception fails), & `scha.l17c..l17j`:** Emit `Unsupported` if non-zero.
4. **Form 2441 Worksheet A (`l9b`, prior-year 2025 expenses paid in 2026) & `l22` SE dependent care benefits (`> $0`):** Emit `Unsupported`.
5. **Form 8863 Recapture / Form 8862 / Foreign Exclusions (`Form 2555`, `Form 4563`, Puerto Rico):** Emit `Unsupported`.
6. **Form 4562 `§ 280F` 2026 Passenger Autos, `§ 168(n)` Qualified Production Property (`l14d`, `l19k`), `§ 168(f)(1)` (`l15`), & Short Tax Years:** Emit `Unsupported` pending 2026 `§ 280F` Rev. Proc. and final `i4562 (2026)`.
7. **Schedule E / Form 8582 Exclusions:** `personal_use_days > 0`, commercial/short-term/royalty/K-1/estate/REMIC/farm rental (`Parts II–V`), `disposed_of_in_tax_year == true`, `real_estate_professional == true` (`§ 469(c)(7)`), and non-rental `other_passive_activities != 0` emit `Unsupported`.

---

## 7. Worked Examples (Become Tests)

All arithmetic below is verified using Python `Decimal` (`ROUND_HALF_UP`).

### Example 1: Split-Year Standard Mileage Schedule C + SE Tax + Form 8995 QBID
- **Inputs:** Single, under 65, valid SSN, non-itemizer. Schedule C (`us.schc.0`): `gross_receipts = $110,000`, `vehicle.0.miles_h1 = 6,125` (`2026-01-01..=2026-06-30`), `vehicle.0.miles_h2 = 8,333` (`2026-07-01..=2026-12-31`), `vehicle.0.parking_tolls = $245`, `exp.supplies + exp.insurance = $5,200`, `materially_participated = true`, `is_sstb = false`.
- **Expected:**
  - Mileage deduction: `6,125 * $0.725 + 8,333 * $0.76 = $4,440.625 + $6,333.08 = $10,773.705` -> `$10,774`; **`us.schc.0.l9 = $10,774 + $245 = $11,019`**.
  - **`us.schc.0.l31 = $110,000 - $11,019 - $5,200 = $93,781`**.
  - `us.schse.taxpayer.l4a = round($93,781 * 0.9235) = $86,607`; SS `= round($86,607 * 0.124) = $10,739`; Med `= round($86,607 * 0.029) = $2,512`; **`us.schse.l12 = $13,251`** (`-> sch2.l4`); `us.schse.l13 = round(0.5 * $13,251) = $6,626` (`-> sch1.l15`).
  - **`us.f1040.l11b (AGI) = $93,781 - $6,626 = $87,155`**.
  - `us.f1040.l12e = $16,100`; `TI_pre_QBI = $71,055`; `QBI = $93,781 - $6,626 = $87,155`; **`us.f8995.l15 = min(round(0.20 * $87,155), round(0.20 * $71,055)) = $14,211`**.
  - **`us.f1040.l15 = $56,844`** (`< $100,000` -> `Info` note); `us.f1040.l16 = round($5,800 + 0.22 * ($56,844 - $50,400)) = $7,218`; **`us.f1040.l24 (Total Tax) = $7,218 + $13,251 = $20,469`**.

### Example 2A: High-Income Single Schedule A (`$10,000` SALT Floor + `0.5%` Charity Floor + `90%` Gambling Cap + `2/37` Overall Cap + Form 6251)
- **Inputs:** Single, under 65, valid SSN, itemizes. W-2 wages `$720,000` (SS maxed), taxable interest `$15,000`, gambling winnings `$10,000` -> **`us.f1040.l11b (AGI) = $745,000`**. Schedule A: medical paid `$12,000`; SALT paid `$62,000` (state income tax `$48,000` + real estate tax `$14,000`); qualified mortgage interest (`$600,000` acquisition loan `<= $750,000`) `$22,000`; cash gifts to `§ 170(b)(1)(A)` public charities `$18,000` (no carryover); gambling losses `$10,000`.
- **Expected:**
  - `us.scha.l4 = max(0, $12,000 - round(0.075 * $745,000)) = max(0, $12,000 - $55,875) = $0`.
  - SALT: `red = round(0.30 * ($745,000 - $505,000)) = $72,000`; `cap = max($10,000, $40,400 - $72,000) = $10,000` -> **`us.scha.l5e = $10,000`**, **`us.scha.l7 = $10,000`**.
  - **`us.scha.l10 = $22,000`**.
  - Charity `0.5%` floor: `floor = round(0.005 * $745,000) = $3,725`; **`us.scha.l13 = $18,000 - $3,725 = $14,275`**, **`us.scha.l15 = $14,275`**.
  - Gambling (`§ 165(d)(1)`): **`us.scha.l17a = min(round(0.90 * $10,000), $10,000) = $9,000`**, `us.scha.l17z = $9,000`.
  - Pre-`§ 68` total = `$0 + $10,000 + $22,000 + $14,275 + $9,000 = $55,275`.
  - `§ 68` `2/37` cap: `ti_plus_item = $745,000 > $640,600` (`excess = $104,400`); `cap_base = min($55,275, $104,400) = $55,275`; `sec68_reduction = round((2/37) * $55,275) = $2,988` *(note: Pub 505 `0.054` yields `$2,985`)*. **`us.scha.l18 = $55,275 - $2,988 = $52,287`** (`-> us.f1040.l12e`; `charity_non_itemizer = $0`).
  - **`us.f1040.l15 = $745,000 - $52,287 = $692,713`**; `us.f1040.l16 = round($192,979.25 + 0.37 * ($692,713 - $640,600)) = $212,261`.
  - Form 6251: `l1b = $692,713`; **`l2a = $10,000` (`us.scha.l7`)**; **`l3 = -$2,988` (`§ 56(b)(1)(E)`)**; `AMTI = $699,725`; exemption `$0` (`>= $680,200`); `TMT = round(0.28 * $699,725 - $4,890) = $191,033 <= $212,261` -> `AMT = $0`.
  - `f8959.l18 = round(0.009 * ($720,000 - $200,000)) = $4,680` (`-> sch2.l11`); `f8960.l17 = round(0.038 * $15,000) = $570` (`-> sch2.l12`, `§ 1411` NIIT on `$15,000` taxable interest since MAGI `$745,000 - $200,000 > $15,000`); **`us.f1040.l24 (Total Tax) = $212,261 + $4,680 + $570 = $217,511`**.

### Example 2B: Intermediate SALT Phasedown + FIFO Charity Carryover + Excess Educator Expenses (and Medical Mileage / MIP Sub-Check)
- **Inputs:** Single, under 65, eligible educator, itemizes. W-2 wages `$550,350`, taxable interest `$10,000`, educator expenses `$950` (`$350` on `Schedule 1` Line 11, `$600` excess eligible on `Schedule A` Line 17k) -> **`us.f1040.l11b (AGI) = $560,000`**. Schedule A: SALT paid `$45,000`; 2026 cash charity `$12,000` + 2022 `cash_first` carryover `$3,000`.
- **Expected:**
  - SALT phasedown (`$560,000 > $505,000`): `cap = max($10,000, $40,400 - round(0.30 * $55,000)) = $40,400 - $16,500 = $23,900` -> **`us.scha.l5e = $23,900`**.
  - Charity: `0.5%` floor `= round(0.005 * $560,000) = $2,800`; **`us.scha.l13 = $12,000 - $2,800 = $9,200`**; 2022 FIFO carryover **`us.scha.l14 = $3,000`**; **`us.scha.l15 = $12,200`**.
  - Educator excess: **`us.scha.l17k = $950 - $350 = $600`**.
  - `ti_plus_item = $560,000 <= $640,600` -> `§ 68` reduction `= $0`; **`us.scha.l18 = $23,900 + $12,200 + $600 = $36,700`**.
  - **`us.f1040.l15 = $523,300`**; **`us.f1040.l16 = round($58,448 + 0.35 * ($523,300 - $256,225)) = $151,924`**.
- **Medical Mileage & MIP Sub-Check (`AGI = $104,000`):** With `medical_miles_h1 = 1,200`, `medical_miles_h2 = 1,600`, other medical `$9,000`, and qualified MIP `$2,400`: medical mileage `= round(1,200 * $0.205 + 1,600 * $0.235) = $246 + $376 = $622`; `l1 = $9,622`, `l3 = $7,800`, **`l4 = $1,822`**. MIP phaseout (`$104,000 - $100,000 = $4,000` -> `4` steps * `10%` = `40%` disallowed): **`us.scha.l8d = $2,400 - $960 = $1,440`**.

### Example 3: MFJ Family — Form 2441 (`§ 129` + Two-Tier `31%` Rate) + Form 8863 (AOTC Partial Phaseout) + Schedule 8812
- **Inputs:** MFJ, both valid work-authorized SSNs, non-itemizers. Taxpayer W-2 box 1 `$104,000`; Spouse W-2 box 1 `$60,000`, box 10 dependent care FSA `$4,500` (`benefits_in_box1 = $0`, plan max `$7,500`) -> **`us.f1040.l11b (AGI) = $164,000`**. Dependents (all valid SSNs): 2 children under age 13 (ages 4 & 7, in daycare; total care incurred & paid `$9,000`, i.e., `$4,500` net of excluded benefits) + 1 full-time college freshman (age 19, qualifying child dependent, 0 prior AOTC years, `< 4` yrs completed, no felony drug, Form 1098-T & institution EIN provided, `AQEE = $5,200`).
- **Expected:**
  - **Form 2441 Part III:** `l12 = l15 = $4,500`, `l16 = $9,000`, `l17 = $4,500`, `l18 = $104,000`, `l19 = $60,000`, `l20 = $4,500`, `l21 = $7,500`, **`l25 = $4,500` excluded**, **`l26 = $0` taxable (`f1040.l1e = $0`)**. `l27 = $6,000`, `l28 = $4,500`, `l29 = $1,500`, `l30 = $4,500`, `l31 = $1,500`.
  - **Form 2441 Part II:** `l3 = $1,500`, `l6 = $1,500`, `l7 = $164,000`; MFJ Tier-2 bracket (`$162,000–$166,000`) -> **`l8 = 0.31` (`31%`)**; `l9a = round($1,500 * 0.31) = $465` -> **`us.f2441.l11 = $465` (`-> us.sch3.l2`)**.
  - **Form 8863:** Student 0 `l27 = $4,000`, `l28 = $2,000`, `l29 = $500`, `l30 = $2,500` -> `l1 = $2,500`. MFJ MAGI phaseout (`$160k–$180k`): `l2 = $180,000`, `l3 = $164,000`, `l4 = $16,000`, `l5 = $20,000`, **`l6 = 0.800`**, `l7 = round($2,500 * 0.800) = $2,000`. **`us.f8863.l8 (Refundable AOTC) = round(0.40 * $2,000) = $800` (`-> us.f1040.l29`)**; `l9 = $1,200` -> **`us.f8863.l19 = $1,200` (`-> us.sch3.l3`)**.
  - **Form 1040 Bottom Line:** `l15 = $164,000 - $32,200 = $131,800`; `l16 = round($11,600 + 0.22 * ($131,800 - $100,800)) = $18,420`. `sch3.l8 = $465 + $1,200 = $1,665`; `sch8812.l14 = (2 * $2,200) + $500 = $4,900` (`<= $18,420 - $1,665 = $16,755`); `l21 = $6,565`; **`l22 = l24 = $11,855`**, **`l29 = $800`**, net tax after refundable AOTC `= $11,055`.

### Example 4: Schedule E Rental + Form 4562 (`27.5`-yr GDS + `100%` `§ 168(k)` Bonus) + Form 8582 Passive Loss Phaseout
- **Inputs:** Single, under 65, non-itemizer. W-2 wages `$135,000` (`MAGI_before_passive_loss = $135,000`). Residential rental Property 0 (`active_participation = true`, `personal_use_days = 0`, `prior_unallowed_loss = $4,000`): placed in service June 2022 with `building_basis = $275,000` (`27.5`-yr GDS full year = `2/55 * $275,000 = $10,000` on `f4562.sche.0.l17`); plus new 2026 appliance (`5`-yr GDS, cost `$3,000`, `100%` `§ 168(k)` bonus on `f4562.sche.0.l14a = $3,000`). Rents received (`l3`) `$24,000`; non-depreciation expenses (`l9 + l12 + l14 + l16`) `$30,000`.
- **Expected:**
  - `us.f4562.sche.0.l22 = $10,000 + $3,000 = $13,000` -> **`us.rental.property.0.l18 = $13,000`**.
  - `us.rental.property.0.l20 = $43,000`; **`us.rental.property.0.l21 = -$19,000`**.
  - Form 8582: `l1b = $19,000`, `l1c = $4,000`, `l1d = l3 = -$23,000`, `l4 = $23,000`. `l5 = $150,000`, `l6 = $135,000`, `l7 = $15,000`, **`l8 = min($25,000, round(0.50 * $15,000)) = $7,500`**, **`l9 = $7,500`**.
  - **`us.rental.property.0.l22 = $7,500`**, **`us.rental.property.0.unallowed_loss_carryforward = $15,500`**, **`us.sche.l26 = -$7,500` (`-> us.sch1.l5`)**.
  - **`us.f1040.l11b (AGI) = $135,000 - $7,500 = $127,500`**, `us.f1040.l15 = $111,400`, **`us.f1040.l16 = round($17,966 + 0.24 * ($111,400 - $105,700)) = $19,334`**.

### Example 5: Form 4562 `§ 179` Phaseout (`$2,560,000` Cap / `$4,090,000` Threshold)
- **Inputs:** Schedule C business (`us.f4562.schc.0`) with `$4,200,000` total qualifying `§ 179` equipment placed in service in 2026 (`l2`), elected `§ 179` cost `$2,560,000` (`l8`), active trade/business income `$3,000,000`.
- **Expected:** `l1 = $2,560,000`, `l3 = $4,090,000`, **`l4 = $4,200,000 - $4,090,000 = $110,000`**, **`l5 = $2,560,000 - $110,000 = $2,450,000`**, `l9 = $2,450,000`, `l11 = $2,450,000`, **`l12 = $2,450,000`**, `l13 = $0` (`$110,000` over `$2,450,000` dollar cap is ineligible for `§ 179` and ineligible for carryover; remaining `$1,750,000` equipment basis qualifies for `100%` `§ 168(k)` bonus on `l14a`).

---

## 8. Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| Standard Mileage | `$0.70` bus / `$0.21` med / `$0.14` char (`Notice 2025-5`) | **Split-year:** H1 **`$0.725 / $0.205 / $0.14`**; H2 **`$0.76 / $0.235 / $0.14`**; basis reduction `$0.35` | `irs.n-26-10.2026`; `irs.irb-26-29.2026`, Ann. 2026-11 |
| SALT Cap | `$40,000` (`$20k` MFS), `>$500k` (`$250k`) -> `$10k` (`$5k`) | **`$40,400` (`$20,200` MFS)**, `>$505,000` (`$252,500`) -> `$10,000` (`$5,000`) | `congress.pl119-21.2025 § 70120`; `irs.dft.f1040sa.2026` |
| Mortgage Insurance Premiums | Expired after 2021 | **Permanent (`scha.l8d`)**, subject to `§ 163(h)(3)(E)(ii)` `$100k` (`$50k` MFS) phaseout | `congress.pl119-21.2025 § 70108`; `irs.dft.f1040sa.2026` |
| Charity (Itemized) | No AGI floor; `l13` carryover, `l14` total | **`0.5%` AGI floor** (`§ 170(b)(1)(I)`, new `l13` worksheet, `l14` carryover, `l15` total) | `congress.pl119-21.2025 § 70425`; `irs.dft.f1040sa.2026` |
| Gambling / Educator / Casualties | `100%` losses to winnings; no Sch A educator; federal disasters | **`90%` wagering cap** (`l17a`); **excess educator `> $350`** (`l17k`); **state-declared disasters** (`l16`) | `congress.pl119-21.2025 §§ 70109, 70110, 70114` |
| Overall Itemized Cap | Suspended (2018–2025) | **NEW `2/37` cap** (`§ 68`) above 37% bracket floor (`l18`), after other limits; excluded from QBID & AMT | `congress.pl119-21.2025 § 70111`; `irs.p505.2026`, Ws 2-6 |
| Form 2441 & `§ 129` | `$5,000` (`$2,500` MFS); `35% -> 20%` (`$15k–$43k`) | **`$7,500` (`$3,750` MFS)** `§ 129`; **`50% -> 35% -> 20%`** (`>$150k` MFJ / `>$75k` Other) | `congress.pl119-21.2025 §§ 70404–70405`; `irs.dft.i2441.2026` |
| Form 8863 | TIN sufficient; EIN required on Form 8863 | **Valid work-authorized SSN** (`§ 24(h)(7)`) for filer (or 1 MFJ spouse) & dependent student; AOTC EIN statutory | `congress.pl119-21.2025 § 70606`; `irs.dft.i8863.2026` |
| Form 4562 & Schedule E | `§ 179` `$2.5M / $4.0M / $31.3k` SUV; post-Jan-19 `100%` bonus | **`§ 179` `$2,560,000 / $4,090,000 / $32,000` SUV**; permanent `100%` `§ 168(k)`; new `l14d/l19k` (`§ 168(n)`); Sch E `l13a/l13b` split | `irs.rp-25-32.2025 § 4.24`; `P.L. 119-21 §§ 70301, 70306`; `irs.dft.{f4562,f1040se}.2026` |

---

## 9. Open Questions

1. **`§ 68` Exact `2/37` vs. `Pub 505` `5.4%` (`0.054`):** `congress.pl119-21.2025 § 70111(a)` (`IRC § 68(a)`) specifies exact `2/37` (`0.054054...`), whereas `irs.p505.2026` Worksheet 2-6 Line 12 prints `5.4% (0.054)` for estimated tax. This spec uses exact statutory `2/37` (`Rate::new(2, 37)`) and flags final `i1040sca (2026)` Itemized Deductions Worksheet confirmation.
2. **Draft Form 1040 / Schedule 1-A Line Number Alignment:** `irs.dft.f1040.2026` places `§ 170(p)` non-itemizer charity on `l12f`, `Schedule 1-A` (`l44`) on `l13a`, and `QBID` on `l13b`, whereas `t4a-fed-2026` core currently uses `us.f1040.charity_non_itemizer`, `l13a = f8995.l15`, and `l13b = sch1a.l38`. Align line IDs when final 2026 Form 1040 and Schedule 1-A ship.
3. **Pending 2026 Instructions & Tables:** Final `i1040sca (2026)` (Charitable Contribution Limitation Worksheet exact line-by-line steps for `l13`, and whether `§ 170(d)(1)(C)` triggers `0.5%`-floor carryforward per-bucket or across any bucket when an excess carryover occurs), `i4562 (2026)`, 2026 `§ 280F` passenger automobile Rev. Proc., and `Form 8283 (2026)`.

---

## Verification log

- **Independent Reviewer & Date:** Second-person independent verification (`2026-11-23`) per [`docs/CONVENTIONS.md#specs`](../../docs/CONVENTIONS.md#specs).
- **Source Registry & Cache Audit:** Verified all 32 cited source IDs are registered in `research/sources/*.toml` (`us-2026-params.toml`, `fed-core-2025.toml`, `fed-rental-2025.toml`, `fed-se-credits-2025.toml`, `forms-2025.toml`, etc.) and read cached primaries directly in `research/cache/`: `irs.n-26-10.2026.pdf`, `irs.irb-26-29.2026.html` (Announcement 2026-11), `irs.dft.{f1040,f1040s1,f1040s1a,f1040sa,f2441,i2441,f8863,i8863,f4562,f1040se,f8582,f6251}.2026.pdf`, `irs.rp-25-32.2025.pdf`, `irs.p505.2026.pdf`, `congress.pl119-21.2025.pdf`, and `congress.usc26.2026.zip`.
- **Specific Technical Checks:**
  - Verified split-year mileage H1 (`$0.725 / $0.205 / $0.14`, `2026-01-01..=2026-06-30`) vs H2 (`$0.76 / $0.235 / $0.14`, `2026-07-01..=2026-12-31`), `$0.35` basis reduction, and `$61,700` FAVR/FMV cap against `irs.n-26-10.2026` and `irs.irb-26-29.2026`.
  - Verified `§ 68` `2/37` cap (`$768,700 / $640,600 / $384,350`), `Pub 505` Worksheet 2-6 `5.4% (0.054)` note, `§ 199A(e)(1)` exclusion, `irs.dft.f1040sa.2026` Line 18, and `irs.dft.f6251.2026` Lines 1a, 2a (`us.scha.l7` SALT addback), and 3 (`§ 56(b)(1)(E)` `-us.scha.ws.sec68.reduction`).
  - Verified Form 2441 `50% -> 35% -> 20%` two-tier schedule (`irs.dft.i2441.2026` p. 6), `$7,500 / $3,750` `§ 129` exclusion, and `f1040.l1e` / `sch3.l2` wiring.
  - Verified Form 8863 `§ 70606` work-authorized SSN (one MFJ spouse sufficient; dependent student SSN required) and AOTC EIN rules (`irs.dft.f8863.2026`, `irs.dft.i8863.2026`), and cross-checked `us.edu.student.*` IDs against `t4a-fed-2025` `f8863.rs` and `app/src/lib/engine/mock-groups.ts`.
  - Verified Schedule A `0.5%` AGI floor (`§ 170(b)(1)(I)`) order `(D)->(C)->(B)->(E)->(A)->(G)`, `§ 170(d)(1)(C)` carryforward rule, FIFO carryovers (`us.scha.charity.carryover.*`), `us.rental.property.*.prior_unallowed_loss`, and Form 4562 roll-forward IDs against `crates/t4a-import/src/prior_year.rs`, `scha.rs`, `sche.rs`, and `f4562.rs`.
- **Exact Computational Audit:** Recomputed all Worked Examples (`Ex 1`, `Ex 2A`, `Ex 2B` + Medical/MIP Sub-Check, `Ex 3`, `Ex 4`, `Ex 5`) in Python `Decimal` (`ROUND_HALF_UP`) — all values verified exact.
- **Discrepancies Found & Fixed:**
  1. Clarified `us.scha.l11` `ordinary_other` cash filter (`is_noncash == false` per `scha.rs`) and `us.scha.l17k` `§ 67(b)(13),(g)` educator expense scope (covering coaches/athletic-supply items ineligible for `Schedule 1` Line 11).
  2. Flagged `§ 170(d)(1)(C)(i),(iii)` statutory subtlety (single-bucket vs. cross-bucket excess carryforward trigger) in `§ 2C` and `§ 9` Open Question #3.
  3. Fixed Form 2441 row/column bounds `<0..3>` -> `<0..2>` (matching 3 form rows/columns and `f2441.rs` `0..3`) and documented `_2025` vs `_2026` `us.dcare.*` suffix convention.
  4. Documented `app/src/lib/engine/mock-groups.ts` `qee_paid_2025` compatibility and normalized Form 8863 `s in 0..=4` and Form 4562 `us.f4562.schc.<0..2>` (matching `f4562.rs` & `prior_year.rs`).

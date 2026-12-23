# Federal Phase-7 Forms & Rules Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `phase7-forms`: `f8995a` (Qualified Business Income Deduction — High Income / W-2 Wage & UBIA Limitations), `f8615` (Tax for Certain Children Who Have Unearned Income), and `f2555` (Foreign Earned Income Exclusion, Housing Exclusion/Deduction & FEITW) |
| Sources | `irs.dft.f8995a.2026`, `irs.dft.i8995a.2026`, `irs.dft.f8615.2026`, `irs.dft.i8615.2026`, `irs.dft.f2555.2026`, `irs.dft.i2555.2026`, `irs.dft.i1040gi.2026`, `irs.dft.f1040.2026`, `irs.dft.f1040s1.2026`, `irs.rp-25-32.2025`, `congress.pl119-21.2025`, `congress.usc26.2026` |
| Author | Antigravity, 2026-11-27 |
| Verifier | Antigravity (Independent Verifier, `5e9c73ea`), 2026-11-27 |
| Status | **Status**: verified (independent review, 2026-11-27) |
| Scope | partially supported (TY2026 rules grounded in 2026 IRS drafts, `Rev. Proc. 2025-32`, `P.L. 119-21`, and `IRC`; explicit `Unsupported` boundaries documented per form) |

---

## General Arithmetic & Rounding Conventions

- **No floats:** All currency amounts use exact integer-cent `t4a_money::Money` and all ratios/rates use exact rational `t4a_money::Rate` (`clippy::float_arithmetic` denied).
- **Whole-dollar rounding:** Line outputs round half-away-from-zero (`Money::round_dollars()`) to whole dollars per Form 1040 instructions unless specified as decimal ratios.
- **Decimal ratios (`Form 8995-A Line 24 / Sch A`, `Form 8615 Line 12b`, `Form 2555 Lines 35, 39`):** Rounded half-away-from-zero to **4 decimal places** (`0.0001` units) and clamped to `[0, 1]`.

---

## 1. Form 8995-A — Qualified Business Income Deduction (`IRC § 199A`; `P.L. 119-21 § 70105`)

### 1.1 TY2026 Parameters (`params-phase7.toml`)

| Parameter | Value | Primary Citation |
| :--- | :--- | :--- |
| `f8995a.threshold_mfj` | `$403,500` | `irs.rp-25-32.2025 § 4.26`; `irs.dft.f8995a.2026` Lines 3, 21; `irs.dft.i8995a.2026` p. 2 |
| `f8995a.threshold_mfs` | `$201,775` | `irs.rp-25-32.2025 § 4.26`; `irs.dft.f8995a.2026` Lines 3, 21 |
| `f8995a.threshold_other` | `$201,750` | `irs.rp-25-32.2025 § 4.26`; `irs.dft.f8995a.2026` Lines 3, 21 |
| `f8995a.phasein_range_mfj` | `$150,000` | `congress.pl119-21.2025 § 70105`; `irs.dft.f8995a.2026` Line 23 (`$553,500` ceiling) |
| `f8995a.phasein_range_other` | `$75,000` | `congress.pl119-21.2025 § 70105`; `irs.dft.f8995a.2026` Line 23 (`$276,775` MFS / `$276,750` Other) |
| `f8995a.qbi_rate` | `0.20` | `IRC § 199A(a), (b)(2)(A)`; `irs.dft.f8995a.2026` Lines 3, 31, 36 |
| `f8995a.w2_only_rate` | `0.50` | `IRC § 199A(b)(2)(B)(i)`; `irs.dft.f8995a.2026` Line 5 |
| `f8995a.w2_mixed_rate` | `0.25` | `IRC § 199A(b)(2)(B)(ii)(I)`; `irs.dft.f8995a.2026` Line 6 |
| `f8995a.ubia_rate` | `0.025` | `IRC § 199A(b)(2)(B)(ii)(II)`; `irs.dft.f8995a.2026` Line 8 |
| `f8995a.active_qbi_min_threshold` | `$1,000` | `IRC § 199A(i)`; `irs.dft.i8995a.2026` Line 40 |
| `f8995a.active_qbi_min_deduction` | `$400` | `IRC § 199A(i)`; `irs.dft.i8995a.2026` Line 40 |

### 1.2 Scope, Schedules & Calculation (`irs.dft.f8995a.2026`, `irs.dft.i8995a.2026`)

- **Activation:** Whenever `us.f8995.l11 > threshold(status)` OR any `us.f8995a.biz.{i}.*` / `us.f8995a.*` specialized input is supplied (`uses_aggregation`, `coop_reduction`, `is_sstb`, `w2_wages`, `ubia`, `qbi_input`), `us.f8995.l15` delegates to `us.f8995a.l41` (and emits no blanket `Form 8995-A` unsupported error).
- **Explicit sub-boundaries (`Unsupported`):**
  - `us.f8995a.uses_aggregation = true` -> emits `Unsupported` (`Schedule B (Form 8995-A)` multi-entity aggregation outside TY2026 core scope).
  - `us.f8995a.coop_reduction > $0` or `us.f8995a.dpad_199a_g > $0` -> emits `Unsupported` (`Schedule D (Form 8995-A)` § 199A(g) cooperative patron rules outside TY2026 core scope).
- **Inputs per business `i in 0..=4` (up to 5 slots, `us.f8995a.biz.{i}.*`):**
  - `qbi_input` (optional Money override; defaults to `us.f8995.l1.{i}.c`), `is_sstb` (`Bool`), `w2_wages` (`Money`), `ubia` (`Money`), `is_active` (`Bool`; ORs with `us.schc.{i}.materially_participated`, `us.schc.{i}.active`, `us.f8995.l1.{i}.is_active`).
  - Global inputs: `us.f8995a.prior_loss` (defaults to `us.f8995.l3`), `us.f8995a.reit_ptp` (defaults to `us.qbi.reit_ptp`), `us.f8995a.reit_prior_loss` (defaults to `us.f8995.l8`), `us.f8995a.uses_aggregation` (`Bool`), `us.f8995a.coop_reduction` (`Money`), `us.f8995a.dpad_199a_g` (`Money`).
- **Step 1 — Schedule A (SSTB Applicable Percentage, `i8995a` PDF p. 7):**
  - Let `ti = us.f8995.l11`, `thresh = threshold(status)`, `span = phasein_range(status)`.
  - If `!biz.is_sstb || ti <= thresh`: `app_pct = 1.0000`.
  - Else if `ti >= thresh + span`: `app_pct = 0.0000` (SSTB excluded; QBI, W-2 wages, UBIA for that business all become `$0`).
  - Else (`thresh < ti < thresh + span`): `phase_pct = round_4((ti - thresh) / span)`, `app_pct = 1 - phase_pct`, and effective QBI, W-2 wages, and UBIA for that SSTB are scaled by `app_pct` and rounded to whole dollars (`mul_rate_dollars`).
- **Step 2 — Schedule C (Loss Netting and Carryforward, `i8995a` PDF pp. 7–8):**
  - Total loss pool `loss_pool = sum(-qbi_i for qbi_i < 0) + prior_loss.abs()`.
  - Let `total_pos = sum(qbi_i for qbi_i > 0)`.
  - If `loss_pool >= total_pos`: every business's adjusted QBI (`line 2`) is `$0` (and its `line 4` W-2 wages and `line 7` UBIA must be `$0` per `i8995a` PDF p. 7), and **`us.f8995a.schc_l6_carryforward`** = `loss_pool - total_pos`.
  - Else (`0 < loss_pool < total_pos`): apportion `loss_pool` across positive-QBI businesses in proportion to `qbi_i / total_pos`, subtracting `round_dollars(loss_pool * (qbi_i / total_pos))` (nonnegative) to obtain `biz.{i}.l2`. If for any business `biz.{i}.l2 == $0`, its W-2 wages and UBIA become `$0` (`i8995a` PDF p. 7). `schc_l6_carryforward = $0`.
- **Step 3 — Parts II & III (`l2..l26`, per business `i in 0..=4`):**
  - `l2` = adjusted QBI after Schedule A & Schedule C.
  - `l3` = `round_dollars(l2 * 0.20)`.
  - `l4` = `0` if `l2 == 0` else effective W-2 wages; `l5 = round_dollars(l4 * 0.50)`; `l6 = round_dollars(l4 * 0.25)`.
  - `l7` = `0` if `l2 == 0` else effective UBIA; `l8 = round_dollars(l7 * 0.025)`; `l9 = l6 + l8`.
  - `l10` = `max(l5, l9)`; `l11` = `min(l3, l10)`.
  - Part III (only when `thresh < ti < thresh + span` AND `l10 < l3`, otherwise `l12 = $0`):
    - `phasein_pct` (`l24`) = `round_4((ti - thresh) / span).clamp_unit()`.
    - `l25` = `round_dollars((l3 - l10) * l24)`.
    - `l26` (`l12`) = `max(0, l3 - l25)`.
  - `l13` = `max(l11, l12)` (since `l12 = 0` when skipped and `l11 < l12` inside phase-in); `l14` = `$0` (coop unsupported); `l15 = l13`.
  - **`us.f8995a.l16`** = `sum_{i=0..=4} biz.{i}.l15`.
- **Step 4 — Part IV (`l27..l42`, `f8995a--dft.pdf` PDF p. 3):**
  - `l27` = `l16`.
  - `l28` = `reit_ptp`; `l29` = `-reit_prior_loss.abs()`; `l30` = `max(0, l28 + l29)`; `l31` = `round_dollars(l30 * 0.20)`.
  - `l32` = `l27 + l31`.
  - `l33` = `us.f8995.l11`; `l34` = `us.f8995.l12`; `l35` = `us.f8995.l13`; `l36` = `us.f8995.l14`.
  - `l37` = `min(l32, l36)`; `l38` = `$0`; `l39` = `l37`.
  - **`l40`** = `$400` if `sum(biz.{i}.l2 for active biz i)` >= `$1,000` else `$0` (`IRC § 199A(i)` — post-Schedule A SSTB exclusion/scaling & Schedule C loss netting so active QBI *"taken into account for purposes of this form"* excludes disallowed SSTB income).
  - **`us.f8995a.l41`** (`deduction`) = `max(l39, l40)`.
  - **`us.f8995a.l42`** = `(-(l28 + l29)).non_negative()` -> `max(0, -(l28 + l29))` (REIT/PTP loss carryforward to next year).
- **Acyclicity:** `us.f8995.l15` reads `us.f8995a.l41`; `f8995a` reads `us.f8995.l1.{0..4}.c` and `us.f8995.l11..l14` (never `us.f8995.l15`).

### 1.3 Worked Example (`Form 8995-A`)
- MFJ (`threshold = $403,500`, `span = $150,000`), `us.f8995.l11 = $463,500` (`phase-in = $60,000 / $150,000 = 0.4000`), non-SSTB business with QBI = `$100,000`, W-2 wages = `$20,000`, UBIA = `$0`:
  - `l3 = $20,000`, `l5 = $10,000`, `l9 = $5,000` -> `l10 = $10,000`, `l11 = $10,000`.
  - Part III: `l19 = $20,000 - $10,000 = $10,000`, `l24 = 0.4000`, `l25 = $4,000`, `l26 = $20,000 - $4,000 = $16,000`.
  - `l13 = $16,000`, `l16 = l27 = l32 = $16,000`; `l36 = 20% * $463,500 = $92,700` -> **`l41 = $16,000`** (`us.f8995.l15 = $16,000`).

---

## 2. Form 8615 — Tax for Certain Children Who Have Unearned Income (`IRC § 1(g)`)

### 2.1 TY2026 Parameters (`params-phase7.toml`)

| Parameter | Value | Primary Citation |
| :--- | :--- | :--- |
| `f8615.unearned_threshold` | `$2,700` | `irs.rp-25-32.2025 § 4.02`; `irs.dft.f8615.2026` Line 2; `irs.dft.i8615.2026` p. 1 (PDF p. 2) |
| `f8615.dep_min_std_deduction` | `$1,350` | `irs.rp-25-32.2025 § 4.02`; `irs.dft.i8615.2026` Line 2 (`$1,350 + directly connected itemized`) |

### 2.2 Applicability & Line-by-Line Formulas (`irs.dft.f8615.2026`, `irs.dft.i8615.2026`)

- **Applicability (`us.f8615.required`):**
  - Derived from taxpayer profile (`us.taxpayer.dob`, `us.taxpayer.date_of_death`, `us.taxpayer.is_full_time_student`, `us.taxpayer.is_student_5_months`, `us.taxpayer.earned_income_under_half_support`, `us.f8615.total_support`, `us.f1040.l9`, `us.f1040.l1z`, `us.schc.total_net_profit`, `us.sch1.l18`, `us.filing_status`, `us.f8615.both_parents_deceased`, `us.f8615.force_apply`, `us.f8615.unearned_input`):
  - Compute `earned = us.f1040.l1z + max(0, us.schc.total_net_profit)`, `unearned = us.f8615.unearned_input` (if provided) else `max(0, us.f1040.l9 + us.f2555.excluded_income - earned - us.sch1.l18)` (`i8615` PDF p. 5).
  - Age / support test (`IRC § 1(g)(2)(A)`, `i8615` PDF p. 2): `age < 18` qualifies; for `age == 18` or `(student && age < 24)`, checks `us.taxpayer.earned_income_under_half_support` (or `earned * 2 <= us.f8615.total_support`) when supplied, falling back conservatively to `earned <= unearned` when support is omitted.
  - Required when `(unearned > $2,700 && age_support_qualifies && status != MFJ && !both_parents_deceased)` OR `force_apply == true`.
- **Lines `1..18` (`us.f8615.l1..l18`):**
  - `l1` = `unearned` (nonnegative).
  - `l2`: if child itemizes (`us.scha.itemized_used`), `max($2,700, $1,350 + us.f8615.directly_connected_itemized.non_negative())`; else `$2,700`.
  - `l3` = `max(0, l1 - l2)`.
  - `l4` = `us.f1040.l15` (nonnegative).
  - `l5` = `min(l3, l4)`.
  - **Parent info & QDCG/Form 2555 boundaries:**
    - If `required && l5 > $0 && (us.f8615.parent_taxable_income absent || us.f8615.parent_filing_status absent)`: emit `Unsupported` (`Form 8615 requires parent taxable income and filing status`).
    - If `required && l5 > $0 && (us.f8615.parent_qdcg > $0 || us.f1040.l3a > $0 || us.f1040.l7a > $0 || us.f2555.filed)`: emit `Unsupported` (`Form 8615 with QDCG / Schedule D / Form 2555 rate-group computation is outside TY2026 core scope`).
  - Part II (`l6..l13`):
    - `l6` = `us.f8615.parent_taxable_income.non_negative()`.
    - `l7` = `us.f8615.sibling_line5_total.non_negative()`.
    - `l8` = `l5 + l6 + l7`.
    - `l9` = `regular_tax(parent_status, l8)`.
    - `l10` = `us.f8615.parent_regular_tax_override` if set else `regular_tax(parent_status, l6)`.
    - `l11` = `max(0, l9 - l10)`.
    - `l12a` = `l5 + l7`.
    - `l12b` = `1.0000` if `l7 == $0` else `round_4(l5 / l12a).clamp_unit()`.
    - `l13` = `l11` if `l7 == $0` else `round_dollars(l11 * l12b)`.
  - Part III (`l14..l18`):
    - `l14` = `max(0, l4 - l5)`.
    - `l15` = `regular_tax(child_status, l14)`.
    - `l16` = `l13 + l15`.
    - `l17` = `regular_tax(child_status, l4)`.
    - **`us.f8615.l18`** = `max(l16, l17)` -> **`us.f1040.l16`** (when `required && l5 > $0` and no boundary block; otherwise Form 1040 line 16 keeps standard computation, and if `l3 == 0 || l5 == 0`, Form 8615 outputs `$0` while keeping standard tax on `1040.l16`).
- **Acyclicity:** `f8615` depends on `us.f1040.l9`, `us.f1040.l1z`, `us.schc.total_net_profit`, `us.f1040.l15`, `us.scha.itemized_used`, and parent/child inputs; `us.f1040.l16` consumes `us.f8615.required` and `us.f8615.l18`.

### 2.3 Worked Example (`Form 8615`)
- Single dependent child under age 18, `$10,000` taxable interest (`$0` earned income), non-itemizer: child standard deduction `$1,350` -> `1040 l15 = $8,650`. Parent MFJ with `parent_taxable_income = $100,000`:
  - `l1 = $10,000`, `l2 = $2,700`, `l3 = $7,300`, `l4 = $8,650`, `l5 = $7,300`.
  - `l6 = $100,000`, `l7 = $0`, `l8 = $107,300`.
  - `l9 = regular_tax(Mfj, $107,300)`, `l10 = regular_tax(Mfj, $100,000)`, `l11 = l13 = l9 - l10`.
  - `l14 = $1,350`, `l15 = regular_tax(Single, $1,350) = $135`, `l16 = l13 + $135`, `l17 = regular_tax(Single, $8,650) = $865`, **`l18 = max(l16, l17)`** (`-> 1040 l16`).

---

## 3. Form 2555 — Foreign Earned Income (`IRC § 911`; `Rev. Proc. 2025-32 § 4.39`)

### 3.1 TY2026 Parameters (`params-phase7.toml`)

| Parameter | Value | Primary Citation |
| :--- | :--- | :--- |
| `f2555.max_exclusion` | `$132,900` | `irs.rp-25-32.2025 § 4.39`; `irs.dft.f2555.2026` Line 37 |
| `f2555.tax_year_days` | `365` | `irs.dft.f2555.2026` Lines 32, 39; `irs.dft.i2555.2026` p. 6 |
| `f2555.housing_base_daily` | `$58.26` | `irs.dft.f2555.2026` Line 32 (`16% × $132,900 / 365`, full-year `$21,264`) |
| `f2555.housing_base_annual` | `$21,264` | `irs.dft.f2555.2026` Line 32 (`16% × $132,900`) |
| `f2555.housing_limit_daily` | `$109.23` | `irs.dft.i2555.2026` p. 6 (`Notice 2026-25` non-listed general limit) |
| `f2555.housing_limit_annual` | `$39,870` | `irs.dft.i2555.2026` p. 6 (`30% × $132,900`) |

### 3.2 Parts IV–IX & Form 1040 / Schedule 1 Integration (`irs.dft.f2555.2026`, `irs.dft.i2555.2026`, `irs.dft.i1040gi.2026`)

- **Inputs (`us.f2555.*`):**
  - Eligibility: `elected` (`Bool`), `qualifies_test` (`Bool`, default `true` when Part IV income or `qualifying_days > 0` supplied unless `false`), `qualifying_days` (`Integer` in `0..=365`; defaults to `365` when active and omitted).
  - Foreign earned income (Part IV): `l19` (wages/salaries), `l20a` (business/farm personal service share), `l20b` (partnership), `l21a..l21d` (noncash lodging/meals/car/other), `l22g_input` (allowances sum), `l23` (other), `l25` (excludable § 119 meals & lodging).
  - Housing (Part VI / IX): `claiming_housing` (`Bool`, or `l28 > $0`), `l28` (qualified housing expenses), `l29b_override` (optional Notice 2026-25 high-cost city full-year/prorated limit), `l34` (employer-provided amounts; defaults to `l19 + l21* + l22*` if omitted when `l28 > 0`), `l44` (deductions allocable to excluded income), `l49_prior_carryover` (prior-year unabsorbed Part IX housing carryover, capped by `max(0, l47 - l48)` per 2026 Instructions p. 7 Worksheet).
  - FEITW adjustment: `feitw_disallowed_itemized` (`Money`, FEITW Line 2b).
- **Computed Lines:**
  - `l24 = l19 + l20a + l20b + l21a..d + l22g_input + l23`; `l26 = l27 = max(0, l24 - l25)`.
  - Part VI (when `claiming_housing`):
    - `l29b` = `l29b_override` if provided else (`$39,870` if `days == 365` else `($109.23 * days).round_cents_to_cents()` — exact dollars & cents per `i2555` p. 6 Example `$109.23 * 276 = $30,147.48`).
    - `l30 = min(l28, l29b)`; `l31 = qualifying_days`; `l32 = $21,264 if days == 365 else ($58.26 * days)` rounded to dollars (`round_dollars`); `l33 = max(0, l30 - l32)`.
    - `l35 = min(1.0000, round_4(l34 / l27))` (`0` if `l27 == 0`).
    - `l36 = min(l34, round_dollars(l33 * l35))`.
  - Part VII:
    - `l37 = $132,900`; `l38 = qualifying_days`; `l39 = 1.0000 if days == 365 else round_4(days / 365).clamp_unit()`; `l40 = round_dollars($132,900 * l39)`; `l41 = max(0, l27 - l36)`; `l42 = min(l40, l41)`.
  - Part VIII:
    - `l43 = l36 + l42`; `l45 = max(0, l43 - l44)` -> **`us.sch1.l8d = -us.f2555.l45`** (`-> us.sch1.l10 -> us.f1040.l8`).
  - Part IX (`l33 > l36 && l27 > l43`):
    - `l46 = max(0, l33 - l36)`; `l47 = max(0, l27 - l43)`; `l48 = min(l46, l47)`.
    - `l49 = min(l49_prior_carryover, max(0, l47 - l48))`.
    - `l50 = l48 + l49` -> **`us.sch1.l24j = us.f2555.l50`** (`-> us.sch1.l26 -> us.f1040.l10`).
  - Derived compatibility flags:
    - **`us.f2555.filed`** = `l45 > $0 || l50 > $0 || us.f2555.elected`.
    - **`us.f2555.excluded_income`** = `l45 + l50`.
- **Foreign Earned Income Tax Worksheet (`us.f2555.feiw_tax`, `i1040gi` p. 41):**
  - Note: Foreign earned income excluded on `sch1.l8d` must also be reported on `1040.l1a/l1h/sch1.l3` per Form 2555 rules (`l45` subtracts only from `sch1.l8d`, while `1040.l15` is computed after that subtraction).
  - If `!us.f2555.filed || us.f1040.l15 <= $0`: `feiw_tax = $0`.
  - If `us.f2555.filed && (us.tax_calc.needs_schd_ws || us.tax_calc.eligible_qdcgt || us.f8615.required)`: emit `Unsupported` (`Foreign Earned Income Tax Worksheet combined with preferential capital gains / Form 8615 is outside TY2026 core scope`). Also if `us.f2555.filed && us.f6251.l4 > $0`, emit `Unsupported` for Form 6251 Line 7 FEITW adjustment in `f6251.rs`.
  - Otherwise: `line_2a = l45 + l50`, `line_2c = max(0, line_2a - feitw_disallowed_itemized)`, `line_3 = us.f1040.l15 + line_2c`, `line_4 = regular_tax(status, line_3)`, `line_5 = regular_tax(status, line_2c)`, `feiw_tax = max(0, line_4 - line_5)` -> **`us.f1040.l16`**.
- **Existing EIC, ACTC, Form 1116, & Form 8863 Rules (`i2555` p. 3 / PDF p. 4):**
  - `eic.rs` already disqualifies EIC when `us.f2555.filed == true` (`IRC § 32(c)(1)(D)`).
  - `sch8812.rs` disallows the Additional Child Tax Credit (`IRC § 24(d)(1)(B)(ii)`) when `us.f2555.filed == true`.
  - `f1116.rs` emits `Unsupported` when `us.f2555.filed == true` (disallowed foreign tax scale-down, `IRC § 911(d)(6)`).
  - `f8863.rs` preserves MAGI/exclusion guard when `us.f2555.excluded_income > $0`.
- **Acyclicity:** `f2555.l24..l50` depend strictly on `us.f2555.*` inputs (never `sch1` or `f1040.l15`); `us.sch1.l8d` / `l24j` flow into `1040.l15`; `us.f2555.feiw_tax` reads `1040.l15` and `f2555.l45/l50` and flows into `us.f1040.l16`. `us.sch1.l21` adds `us.f2555.excluded_income` to MAGI (`IRC § 221(b)(2)(C)(ii)`) without creating a cycle.

### 3.3 Worked Example (`Form 2555`)
- Single filer physically present abroad all 365 days (`qualifying_days = 365`), `$160,000` foreign employer wages (`us.f1040.wages_direct = $160,000`, `us.f2555.l19 = $160,000`), `$30,000` qualified housing (`us.f2555.l28 = $30,000`), `us.f2555.l34 = $160,000`:
  - `l27 = $160,000`, `l29b = $39,870`, `l30 = $30,000`, `l32 = $21,264`, `l33 = $8,736`, `l35 = 1.0000`, `l36 = $8,736`.
  - `l40 = $132,900`, `l41 = $151,264`, `l42 = $132,900`.
  - `l43 = l45 = $141,636` -> `us.sch1.l8d = -$141,636`; `l50 = $0`.
  - `1040 l9 = $18,364`, `std ded = $16,100` -> `1040 l15 = $2,264`.
  - FEITW: `line_2c = $141,636`, `line_3 = $143,900`, **`1040 l16 = regular_tax(Single, $143,900) - regular_tax(Single, $141,636)`**.

# Utah Resident Individual Income Tax (Form TC-40) — TY2025

| | |
|---|---|
| Form | `tc40` (supported by `tc40a` Supplemental Schedule and `tc40w` Withholding Tax Schedule) |
| Sources | `ut-stc.tc40inst.2025`, `ut-stc.tc40.2025`, `ut-stc.tc40a.2025`, `ut-stc.tc40w.2025`, `ut-leg.hb106.2025` |
| Author | Worker W2c-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W2c-Stage-B) |
| Scope | Tier 1 full-year resident monetary core: Federal AGI starting point (`TC-40` Line 4), core `TC-40A` additions/subtractions (state tax refund Line 7, U.S. government obligation interest subtraction Code `71`, non-Utah municipal bond interest Code `57`), TY2025 **`4.5%`** flat tax (`Line 10`, enacted by `H.B. 106` retrospective to Jan. 1, 2025), Taxpayer Tax Credit (`Lines 11–20`: `$2,111` per qualifying dependent + federal std/itemized deduction minus Schedule A state income tax, `6%` initial credit phased out at `1.3%` above `$18,213`/`$27,320`/`$36,426`), Qualified Exempt Taxpayer check (`Line 21`, including federal Schedule 1-A senior enhanced deduction), core nonrefundable credits (`Code AH` Social Security Benefits Credit, `Code 18` Age-1952 Retirement Credit, `Code AJ` Military Retirement Credit, `Code AT` Utah Child Tax Credit under age 6, `Code AM` 20% Utah EITC), Utah withholding (`Line 33` / `TC-40W`), and summary nodes (`ut.summary.*`). Unsupported / explicit `Unsupported` boundaries: part-year/nonresident (`TC-40B`), credit for income tax paid to another state (`TC-40S` / Code `AP`), pass-through/trust/equitable adjustments, adoption/529/health-benefit/gold-coin/construction credits, and `ut.unsupported.*`. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ut.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `tc40` (2025) p.1 |
| `ut.estimated_payments` | Money | 2025 Utah prepayments (`TC-546`) and prior-year refund applied | `register_tier1_resident_interview`; `tc40inst` (2025) p.13, Line 34 |
| `ut.other_state_credit_claimed` | Bool | Whether claiming `TC-40S` credit for income tax paid to another state | `register_tier1_resident_interview`; `tc40inst` (2025) p.11, Line 26 |
| `us.f1040.l11a`, `us.f1040.l11b` | Money | Federal Adjusted Gross Income | `tc40` (2025) p.1, Line 4; `tc40inst` (2025) p.9 |
| `us.f1040.l12e` | Money | Federal standard or itemized deductions (excluding Schedule 1-A deductions on Line 13b) | `tc40` (2025) p.1, Line 12; `tc40inst` (2025) p.10 |
| `us.sch1a.l37` | Money | Federal enhanced deduction for seniors (for TC-40 Line 21 Qualified Exempt Taxpayer Worksheet) | `tc40inst` (2025) p.11, Line 21 Worksheet |
| `us.scha.l5e`, `l5b`, `l5c` | Money | Federal Schedule A state/local taxes (used to compute Line 14 state income tax subtraction from Taxpayer Tax Credit base) | `tc40` (2025) p.1, Line 14; `tc40inst` (2025) p.10 |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `tc40` (2025) p.1, Line 1 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (for Retirement Credit Code `18`: born on/before `1952-12-31`) | `tc40inst` (2025) p.21 |
| `us.person.*.dob`, `us.dependents.ctc_count`, `us.dependents.odc_count` | Date / Integer | Qualifying dependents for `TC-40` Lines 2a–2d (under 17, other dependents, born in 2025 doubled!) and Child Tax Credit `Code AT` (under age 6) | `tc40` (2025) p.1, Line 2; `tc40inst` (2025) pp.9, 24 |
| `us.sch1.l1` | Money | State tax refund included on Federal Form 1040 Schedule 1, Line 1 | `tc40` (2025) p.1, Line 7; `tc40inst` (2025) p.10 |
| `us.1099-int.*.box3` | Money | Interest from U.S. Government obligations (Treasury bills/notes/bonds, savings bonds) | `tc40inst` (2025) p.19, `TC-40A` Part 2 Code `71` |
| `us.f1040.l2a`, `l6b`, `l27a` | Money | Federal tax-exempt interest (`l2a`, for MAGI in `AH`/`18`/`AT`), taxable Social Security (`l6b`), Federal EITC (`l27a`) | `tc40inst` (2025) pp.21, 23–24 |
| `ut.muni_interest_non_ut` | Money | Non-Utah municipal bond interest (`TC-40A` Part 1 Code `57`; default `$0`) | `tc40inst` (2025) pp.10, 18 |
| `ut.military_retirement_pay` | Money | Taxable military retirement pay included in FAGI (`TC-40A` Part 3 Code `AJ`; default `$0`) | `tc40inst` (2025) pp.23–24 |
| `us.w2.*.box15`, `.box16`, `.box17` | Text / Money | Utah state code (`"UT"`), Utah wages (`box16`), Utah withholding (`box17`) | `tc40w` (2025); `tc40inst` (2025) pp.13, 24, 29 |
| `us.1099-*.state` / withholding | Money | Utah withholding on Forms 1099 / W-2G matching `"UT"` | `tc40w` (2025); `tc40inst` (2025) p.13 |
| `ut.use_tax` | Money | Utah Use Tax (`TC-40` Line 31; default `$0`) | `tc40inst` (2025) p.12, Line 31 |
| `ut.unsupported.*` | Any | Escape-hatch marker for out-of-scope Utah items | Engine boundary convention |

## Lines

All dollar amounts are rounded to the nearest whole dollar (`< $0.50` round down, `>= $0.50` round up; `tc40inst` p.5).

### Page 1 — Taxable Income, Tax, and Taxpayer Tax Credit (`TC-40` Lines 2a–22)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ut.tc40.l2a` | Qualifying dependents age 16 and under | Count of `IRC § 24` qualifying dependents age `<= 16` on Dec. 31, 2025 | integer | `tc40` (2025) p.1, Line 2a; `tc40inst` (2025) p.9 |
| `ut.tc40.l2b` | Other dependents | `us.dependents.odc_count` (or qualifying other dependents not in `l2a`) | integer | `tc40` (2025) p.1, Line 2b; `tc40inst` (2025) p.9 |
| `ut.tc40.l2c` | Dependents born in 2025 | Count of `l2a` dependents born in calendar year 2025 (doubles exemption in year of birth!) | integer | `tc40` (2025) p.1, Line 2c; `tc40inst` (2025) p.9 |
| `ut.tc40.l2d` | Total qualifying dependents | `l2a + l2b + l2c` | integer | `tc40` (2025) p.1, Line 2d; `tc40inst` (2025) p.9 |
| `ut.tc40.l4` | Federal adjusted gross income | `us.f1040.l11a` (or `l11b`) | dollars | `tc40` (2025) p.1, Line 4; `tc40inst` (2025) p.9 |
| `ut.tc40.l5` | Additions to income (`TC-40A` Part 1) | `ut.muni_interest_non_ut` (Code `57`; other Codes `51–69` trigger `Unsupported`) | dollars | `tc40` (2025) p.1, Line 5; `tc40inst` (2025) p.10 |
| `ut.tc40.l6` | Total income | `ut.tc40.l4 + ut.tc40.l5` | dollars | `tc40` (2025) p.1, Line 6 |
| `ut.tc40.l7` | State tax refund included on federal return | `us.sch1.l1` | dollars | `tc40` (2025) p.1, Line 7; `tc40inst` (2025) p.10 |
| `ut.tc40.l8` | Subtractions from income (`TC-40A` Part 2) | $\sum \text{us.1099-int.*.box3}$ (`Code 71` U.S. government obligations interest; other Codes `77–90` trigger `Unsupported`) | dollars | `tc40` (2025) p.1, Line 8; `tc40inst` (2025) pp.10, 19 |
| `ut.tc40.l9` | Utah taxable income/loss | `ut.tc40.l6 - (ut.tc40.l7 + ut.tc40.l8)` | dollars | `tc40` (2025) p.1, Line 9 |
| `ut.tc40.l10` | Utah tax (`4.5%`) | `max(0, ut.tc40.l9) * 4.5%` (`0.045`) | dollars | `tc40` (2025) p.1, Line 10; `tc40inst` (2025) p.10; `H.B. 106` § 4 |
| `ut.tc40.l11` | Utah personal exemption | `ut.tc40.l2d * $2,111` | dollars | `tc40` (2025) p.1, Line 11; `tc40inst` (2025) p.10 |
| `ut.tc40.l12` | Federal standard or itemized deductions | `us.f1040.l12e` | dollars | `tc40` (2025) p.1, Line 12; `tc40inst` (2025) p.10 |
| `ut.tc40.l13` | Total exemptions and deductions | `ut.tc40.l11 + ut.tc40.l12` | dollars | `tc40` (2025) p.1, Line 13 |
| `ut.tc40.l14` | State income tax included in federal Schedule A | If federal itemized, `max(0, us.scha.l5e - us.scha.l5b - us.scha.l5c)` (excludes property taxes and sales tax); else `$0` | dollars | `tc40` (2025) p.1, Line 14; `tc40inst` (2025) p.10 |
| `ut.tc40.l15` | Net exemptions and federal deductions | `ut.tc40.l13 - ut.tc40.l14` | dollars | `tc40` (2025) p.1, Line 15 |
| `ut.tc40.l16` | Initial credit before phase-out | `ut.tc40.l15 * 6%` (`0.06`) | dollars | `tc40` (2025) p.1, Line 16; `tc40inst` (2025) p.10 |
| `ut.tc40.l17` | Base phase-out amount | `$18,213` (`single`/`mfs`), `$27,320` (`hoh`), `$36,426` (`mfj`/`qss`) | dollars | `tc40` (2025) p.1, Line 17; `tc40inst` (2025) p.10 |
| `ut.tc40.l18` | Income subject to phase-out | `max(0, ut.tc40.l9 - ut.tc40.l17)` | dollars | `tc40` (2025) p.1, Line 18 |
| `ut.tc40.l19` | Phase-out amount | `ut.tc40.l18 * 1.3%` (`0.013`) | dollars | `tc40` (2025) p.1, Line 19; `tc40inst` (2025) p.10 |
| `ut.tc40.l20` | Taxpayer tax credit | `max(0, ut.tc40.l16 - ut.tc40.l19)` | dollars | `tc40` (2025) p.1, Line 20; `tc40inst` (2025) p.10 |
| `ut.tc40.l21` | Qualified exempt taxpayer | `true` if `us.f1040.l11a <= (fed_base_std_ded + us.sch1a.l37)` (where `fed_base_std_ded` excludes age/blind extra amounts: `$15,750` single/mfs-no-itemize, `$23,625` hoh, `$31,500` mfj/qss, `$0` mfs-spouse-itemizes, or limited federal std ded if claimed as a dependent) | boolean | `tc40` (2025) p.1, Line 21; `tc40inst` (2025) printed p.9 [PDF p.11] |
| `ut.tc40.l22` | Utah income tax | If `ut.tc40.l21` is `true`, `$0`; else `max(0, ut.tc40.l10 - ut.tc40.l20)` | dollars | `tc40` (2025) p.1, Line 22; `tc40inst` (2025) p.11 |

### Page 2 — Credits, Payments, and Refund/Tax Due (`TC-40` Lines 23–42)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ut.tc40.l23` | Tax from Page 1 | `ut.tc40.l22` | dollars | `tc40inst` (2025) p.11, Line 23 |
| `ut.tc40a.ah` | Social Security Benefits Credit (`Code AH`) | `max(0, us.f1040.l6b * 4.5% - max(0, (l9 - code57 + us.f1040.l2a) - ss_thresh) * 2.5%)` where `ss_thresh` = `$45,000` (`mfs`), `$54,000` (`single`), `$90,000` (`mfj`/`hoh`/`qss`). Mutually exclusive with `Code 18`. | dollars | `tc40inst` (2025) p.23, Code `AH` Worksheet |
| `ut.tc40a.c18` | Retirement Credit (`Code 18`) | Eligible if born on/before `1952-12-31`: `max(0, ($450 * qual_spouses) - max(0, (l6 - code57 + us.f1040.l2a) - ret_thresh) * 2.5%)` where `ret_thresh` = `$16,000` (`mfs`), `$25,000` (`single`), `$32,000` (`mfj`/`hoh`/`qss`). Mutually exclusive with `AH`/`AJ`; pick optimal (`max(c18, ah + aj)`). | dollars | `tc40inst` (2025) p.21, Code `18` Worksheet |
| `ut.tc40a.aj` | Military Retirement Credit (`Code AJ`) | `ut.military_retirement_pay * 4.5%` (mutually exclusive with `Code 18`) | dollars | `tc40inst` (2025) pp.23–24, Code `AJ` Worksheet |
| `ut.tc40a.at` | Utah Child Tax Credit (`Code AT`) | `max(0, count(children age < 6) * $1,000 - max(0, (l6 - code57 + us.f1040.l2a) - ctc_thresh) * 10%)` where `ctc_thresh` = `$27,000` (`mfs`), `$43,000` (`single`/`hoh`), `$54,000` (`mfj`/`qss`) | dollars | `tc40inst` (2025) p.24, Code `AT` Worksheet; `H.B. 106` § 6 |
| `ut.tc40a.am` | Utah Earned Income Tax Credit (`Code AM`) | `min(us.f1040.l27a * 20%, sum_state_w2_wages("UT"))` (if `us.f1040.l27a > 0` and UT W-2 wages > 0) | dollars | `tc40inst` (2025) p.24, Code `AM` Worksheet |
| `ut.tc40.l24` | Apportionable nonrefundable credits (`TC-40A` Part 3) | `max(c18, ah + aj) + at + am` | dollars | `tc40inst` (2025) p.11, Line 24 |
| `ut.tc40.l25` | Tax after apportionable credits | `max(0, ut.tc40.l23 - ut.tc40.l24)` | dollars | `tc40inst` (2025) p.11, Line 25 |
| `ut.tc40.l26` | Nonapportionable nonrefundable credits (`TC-40A` Part 4) | `$0` in Tier 1 (if `ut.other_state_credit_claimed`, emit `Unsupported` ID `ut.other_state_credit`) | dollars | `tc40inst` (2025) p.11, Line 26 |
| `ut.tc40.l27` | Tax after nonapportionable credits | `max(0, ut.tc40.l25 - ut.tc40.l26)` | dollars | `tc40inst` (2025) p.11, Line 27 |
| `ut.tc40.l31` | Utah use tax | `ut.use_tax` (default `$0`) | dollars | `tc40inst` (2025) p.12, Line 31 |
| `ut.tc40.l32` | Total tax, use tax and additions to tax | `l27 + l28 + l29 + l30 + l31` | dollars | `tc40inst` (2025) p.13, Line 32 |
| `ut.tc40.l33` | Total withholding (`TC-40W`) | `sum_state_w2_withholding("UT") + sum_state_1099_withholding("UT")` | dollars | `tc40inst` (2025) p.13, Line 33 |
| `ut.tc40.l38` | Total withholding and refundable credits | `l33 + l34 + l35 + l36 + l37` (`l34 = ut.estimated_payments`) | dollars | `tc40inst` (2025) p.13, Line 38 |
| `ut.tc40.l39` | Tax due | `max(0, ut.tc40.l32 - ut.tc40.l38)` | dollars | `tc40inst` (2025) p.13, Line 39 |
| `ut.tc40.l42` | Refund | `max(0, ut.tc40.l38 - ut.tc40.l32)` | dollars | `tc40inst` (2025) p.13, Line 42 |
| `ut.summary.agi` | Summary AGI | `ut.tc40.l4` | dollars | `tc40` (2025) p.1, Line 4 |
| `ut.summary.total_tax` | Summary total tax | `ut.tc40.l32` | dollars | `tc40inst` (2025) p.13, Line 32 |
| `ut.summary.refund_or_owed` | Summary refund (+) or owed (-) | `ut.tc40.l38 - ut.tc40.l32` | dollars | `tc40inst` (2025) p.13, Lines 39, 42 |
| `ut.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year (`TC-40B`), `ut.other_state_credit_claimed`, `ut.unsupported.*`, and unmodeled `TC-40A` codes | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **TY2025 Rate Reduction (`H.B. 106` §§ 4, 8–9; `tc40inst` p.4, p.10):**
   - The 2025 Utah Legislature enacted **H.B. 106** lowering the individual income tax rate from `4.55%` to **`4.5%`**, effective May 7, 2025 with **retrospective operation** for taxable years beginning on or after January 1, 2025.
2. **Taxpayer Tax Credit (`TC-40` Lines 11–20; `tc40inst` p.10):**
   - Utah grants **no** personal exemption for the taxpayer or spouse; it grants **`$2,111`** per qualifying dependent (`Line 2d`, with children born in 2025 counted on both `2a` and `2c`, doubling their exemption to `$4,222` in the year of birth).
   - Federal standard or itemized deductions (`us.f1040.l12e`, including federal age-65+/blind additions, **minus** state income tax deducted on Schedule A `l5e - l5b - l5c`) are added to `Line 11`, multiplied by `6%`, and phased out at `1.3%` of `ut.tc40.l9` above `$18,213` (Single/MFS), `$27,320` (HOH), or `$36,426` (MFJ/QSS).
   - Note: Federal Schedule 1-A deductions (`Line 13b`, e.g., senior enhanced deduction) are **not** included in `Line 12` (`us.f1040.l12e`), though the senior enhanced deduction (`Schedule 1-A Line 37`) IS included in the **Qualified Exempt Taxpayer** threshold on `Line 21` (`tc40inst` p.11)!
3. **Senior / Retirement Credit Mutual Exclusivity (`tc40inst` pp.21, 23–24):**
   - Taxpayers born on or before December 31, 1952 may claim either the Retirement Credit (`Code 18`, up to `$450`/`$900`) **or** the Social Security Benefits Credit (`Code AH`, `4.5%` of taxable SS) + Military Retirement Credit (`Code AJ`, `4.5%` of military retirement), never both. The calculator selects `max(c18, ah + aj)`.
4. **Expanded Child Tax Credit (`H.B. 106` § 6; `tc40inst` p.24):**
   - Expanded from ages 1–4 to all qualifying children **under age 6** on Dec. 31, 2025 (includes infants born in 2025 and 5-year-olds!): `$1,000` per child, reduced by `10%` of MAGI over `$27,000` (MFS), `$43,000` (Single/HOH), `$54,000` (MFJ/QSS).
5. **Out-of-Scope `Unsupported` Boundaries:**
   - Part-year / nonresident (`TC-40B`), credit for tax paid to another state (`TC-40S` / `ut.other_state_credit_claimed` -> `ut.other_state_credit`), `my529`, adoption, health benefit, gold/silver coin, and pass-through entity credits.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/ut/ut-single-w2.toml` | Single UT resident, W-2 `$60,000`, UT withheld `$2,400` | `ut.tc40.l9 = 60000`, `l10 = 2700`, `l20 = 402`, `l22 = 2298`, `refund_or_owed = 102` |
| `fixtures/states/2025/ut/ut-mfj-dependents.toml` | MFJ UT residents, W-2 `$60,000` (UT wh `$600`), 2 children (ages 9 and 3), `us.eic.opt_out = true` | `ut.tc40.l2d = 2`, `l11 = 4222`, `l10 = 2700`, `l20 = 1837`, `l22 = 863`, `ut.tc40a.at = 400`, `l32 = 463`, `refund_or_owed = 137` |
| `fixtures/states/2025/ut/ut-senior-social-security.toml` | Single UT resident age 68 (born 1957), W-2 `$10,000` (UT wh `$300`), 1099-R `$24,000` (UT wh `$400`), SSA-1099 `$20,000` | `us.f1040.l6b = 13000`, `us.f1040.l12e = 17750`, `ut.tc40.l10 = 2115`, `l20 = 691`, `ut.tc40a.ah = 585`, `l32 = 839`, `refund_or_owed = -139` |
| `fixtures/states/2025/ut/ut-investor-treasury.toml` | Single UT resident, W-2 `$65,000` (UT wh `$2,500`), 1099-INT box1 `$1,000` + box3 `$5,000`, 1099-DIV `$2,000`, LTCG `$12,000` | `ut.tc40.l4 = 85000`, `l8 = 5000`, `l9 = 80000`, `l10 = 3600`, `l20 = 142`, `l32 = 3458`, `refund_or_owed = -958` |
| `fixtures/states/2025/ut/ut-high-earner-unsupported.toml` | Single UT resident, W-2 `$380,000`, `ut.other_state_credit_claimed = true` | `ut.summary.agi = 380000`, `expected_unsupported = ["ut.other_state_credit"]` |

## Changes from prior year

- **Tax Rate (`H.B. 106` § 4; `tc40inst` p.4):** Lowered from **`4.55%`** (TY2024) to **`4.5%`** (TY2025), retrospective to Jan. 1, 2025.
- **Dependent Exemption & Phaseout Base (`tc40` p.1; `tc40inst` p.10):** Dependent personal exemption increased from `$2,046` (TY2024) to **`$2,111`** (TY2025); Taxpayer Tax Credit phase-out thresholds increased to **`$18,213`** (Single/MFS), **`$27,320`** (HOH), and **`$36,426`** (MFJ/QSS).
- **Child Tax Credit Expansion (`H.B. 106` § 6; `tc40inst` pp.4, 24):** Expanded eligibility from children ages 1–4 to all qualifying children **under age 6** (ages 0–5).
- **Line 21 Senior Enhanced Deduction (`tc40inst` p.11):** Added federal `Schedule 1-A, Line 37` senior enhanced deduction to the Qualified Exempt Taxpayer Worksheet.

## Open questions

- None for Tier 1 full-year resident scope (`tc40inst` printed pp.7–22 [PDF pp.9–24]).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `ut.residency = "full_year_resident"` defaults all optional Utah facts (`ut.estimated_payments`, `ut.other_state_credit_claimed`, `ut.muni_interest_non_ut`, `ut.military_retirement_pay`, `ut.use_tax`) cleanly, triggers `ut.tc40.l21 = true` (`$0 <= fed_base_std_ded`), and produces `ut.summary.total_tax = $0` with zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** Gross tax `y * 4.5%` increases at slope `+4.5%`, while the Taxpayer Tax Credit phases out at `-1.3%` above `$18,213` (Single) / `$36,426` (MFJ) until reaching `$0`, yielding non-decreasing net tax across `$0..$1,000,000` (and Z3 `[flat_tax]` proofs pass in `formal/z3/verify_brackets.py`).
- **Check 8 (`ut.scope` export refusal readiness):** `ut.scope` reads `ut.residency` (non-`full_year_resident`), `ut.other_state_credit_claimed`, `ut.unsupported.*`, and unmodeled `TC-40A` codes, emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W2c-Stage-B against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter ut-2025.toml`: 5/5 UT sources SHA-256 verified (`ut-stc.tc40inst.2025`, `ut-stc.tc40.2025`, `ut-stc.tc40a.2025`, `ut-stc.tc40w.2025`, `ut-leg.hb106.2025`).
- `ut-leg.hb106.2025.pdf` §§ 4, 6, 8–9, `ut-stc.tc40.2025.pdf` p.1 & `ut-stc.tc40inst.2025.pdf` printed pp.2–22 [PDF pp.4–24]: confirmed TY2025 **`4.5%`** flat rate (retrospective to Jan. 1, 2025), `$2,111` dependent exemption (doubled for born-in-2025 on `Line 2c`), Taxpayer Tax Credit (`6%` initial, `1.3%` phaseout above `$18,213`/`$27,320`/`$36,426`), `Line 21` Qualified Exempt Taxpayer Worksheet (including federal `Schedule 1-A Line 37` senior enhanced deduction and dependent-limited standard deduction note), `Code 18` Retirement Credit (`born <= 1952-12-31`, mutually exclusive with `AH`/`AJ`), `Code AH` Social Security Credit, `Code AJ` Military Retirement Credit, `Code AT` Child Tax Credit (expanded to children under age 6 by `H.B. 106` § 6), and `Code AM` 20% Utah EITC; clarified printed vs PDF page numbers in `params/ut.toml` and spec.
- `fixtures/states/2025/ut/ut-high-earner-unsupported.toml`: caught and fixed `"us.f1040.l12e"` expectation (`"15750"` -> `"17000"`) via federal-only `t4a check` because W-2 box 17 (`$17,000` UT tax withheld) exceeds the `$15,750` federal standard deduction under OBBBA `$40k` SALT cap. All 5 UT fixtures pass federal-only `t4a check` with 0 unread facts.

# Utah Resident Individual Income Tax (Form TC-40) — TY2026

| | |
|---|---|
| Form | `ut.tc40` (`tc40`, supported by `TC-40_A` Supplemental Schedule, `TC-150` Credits/Recaptures/Use Tax Worksheets, and `TC-40_W` Withholding Tax Schedule) |
| Sources | **2026 Primary:** `ut-stc.tc40.2026` (FINAL 11/24/26), `ut-stc.tc40inst.2026` (DRAFT 11/17/26), `ut-stc.tc150.2026` (FINAL 11/24/26), `ut-stc.pub14.2026`, `ut-leg.sb60.2026`, `ut-leg.hb290.2026`, `ut-leg.hb60.2025` |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Tier 1 full-year resident monetary core on redesigned 2026 `TC-40`: Federal AGI starting point (`TC-40` Line 2), core 7-character `TC-40_A` adjustments (non-UT municipal bond interest `AD007PT`, state tax refund `TC-40` Line 5, U.S. government obligation interest `SU001PT`), **TY2026 `4.45%` flat tax** (Line 8, `S.B. 60`), Taxpayer Tax Credit (Lines 9–18: **`$2,167`** per qualifying dependent + federal std/itemized deduction minus Schedule A state income tax, `6%` initial credit phased out at `1.3%` above **`$18,696` / `$28,045` / `$37,392`**), redesigned **Line 19 Qualified Exempt Taxpayer** check (`H.B. 60` (2025): compares **Utah taxable income Line 7** to federal base standard deduction + `us.sch1a.l37`), `TC-150` / `TC-40_A` Part 1 apportionable nonrefundable credits (`AN005PT` Social Security Benefits Credit, `AN003PT` Retirement Credit born on/before `1952-12-31`, `AN004PT` Military Retirement Credit, `AN002PT` Utah Child Tax Credit with **raised `$30,500`/`$49,000`/`$61,000` thresholds** per `H.B. 290`, `AN001PT` 20% Utah EITC capped at UT W-2 wages), Utah withholding (Line 30a / `TC-40_W` Part 1), and `ut.summary.*`. Explicit `Unsupported` boundaries: part-year/nonresident (`TC-40_B`), credit for income tax paid to another state (`TC-40_S` / Code `AP`), Special Instructions married-couple split (`TC-40` Filing Status), my529/MSA/trust/equitable adjustments, pass-through withholding (`Line 30b`), other `TC-40_A` 7-char codes, and `ut.unsupported.*`. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ut.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `ut-stc.tc40.2026` p. 1 |
| `ut.estimated_payments` | Money | 2026 Utah prepayments (`TC-546`) and 2025 refund applied | `ut-stc.tc40.2026` p. 3, Line 31 |
| `ut.other_state_credit_claimed` | Bool | Claiming `TC-40_S` credit for income tax paid to another state | `register_tier1_resident_interview`; `ut-stc.tc40inst.2026` p. 12 |
| `us.f1040.l11a` / `us.f1040.l11b` | Money | Federal Adjusted Gross Income (`l11a` per `TC-40` inst, fallback `l11b`) | `ut-stc.tc40.2026` p. 2, Line 2; `ut-stc.tc40inst.2026` p. 8 |
| `us.f1040.l12e` | Money | Federal standard or itemized deductions (excluding Line 13b Schedule 1-A deductions) | `ut-stc.tc40.2026` p. 2, Line 10; `ut-stc.tc40inst.2026` p. 9 |
| `us.sch1a.l37` | Money | Federal enhanced deduction for seniors (for `TC-40` Line 19 Worksheet Line 3) | `ut-stc.tc40inst.2026` p. 9, Line 19 Worksheet |
| `us.scha.l5e`, `l5b`, `l5c` | Money | Federal Schedule A state/local taxes (excluding phased-out SALT and property/sales tax) | `ut-stc.tc40.2026` p. 2, Line 12; `ut-stc.tc40inst.2026` p. 9 |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `ut-stc.tc40.2026` p. 1 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (reported on `TC-40` p. 1; Retirement Credit `AN003PT` requires born `<= 1952-12-31`) | `ut-stc.tc40.2026` pp. 1, 5 |
| `us.person.*.dob`, `us.dependents.ctc_count`, `us.dependents.odc_count` | Date / Integer | Qualifying dependents for `TC-40` Lines 1a–1c (age 16 and under, other dependents, born in 2026 doubled) and `AN002PT` Child Tax Credit (age <= 5 on Dec. 31, 2026) | `ut-stc.tc40.2026` Line 1; `ut-stc.tc40inst.2026` p. 8; `ut-stc.tc150.2026` p. 1 |
| `us.sch1.l1` | Money | State tax refund included on Federal Form 1040 Schedule 1, Line 1 | `ut-stc.tc40.2026` p. 2, Line 5; `ut-stc.tc40inst.2026` p. 8 |
| `us.1099-int.*.box3` | Money | Interest from U.S. Government obligations (excl. FNMA/GNMA & IRS interest) | `ut-stc.tc40inst.2026` p. 24 (`SU001PT`) |
| `us.f1040.l2a`, `l6b`, `l27a` | Money | Federal tax-exempt interest (`l2a` for MAGI in `AN002PT`/`AN003PT`/`AN005PT`), taxable SS (`l6b`), Federal EITC (`l27a`) | `ut-stc.tc150.2026` pp. 1–3 |
| `ut.muni_interest_non_ut` | Money | Non-Utah municipal bond interest (`TC-40_A` Part 5, code `AD007PT`; default `$0`) | `ut-stc.tc40inst.2026` p. 23 (`AD007PT`) |
| `ut.military_retirement_pay` | Money | Taxable military retirement pay included in FAGI (`TC-150` `AN004PT`; default `$0`) | `ut-stc.tc150.2026` p. 2 (`AN004PT`) |
| `us.w2.*.box15`, `.box16`, `.box17` | Text / Money | Utah state code (`"UT"`), Utah wages (`box16`), Utah withholding (`box17`) | `ut-stc.tc40inst.2026` p. 27 (`TC-40_W`); `ut-stc.tc150.2026` p. 1 (`AN001PT`) |
| `us.1099-*.state` / withholding | Money | Utah withholding on Forms 1099 / W-2G matching `"UT"` | `ut-stc.tc40inst.2026` p. 27 (`TC-40_W`) |
| `ut.use_tax` | Money | Utah use tax (`TC-40` Line 28; default `$0`) | `ut-stc.tc40.2026` p. 3, Line 28 |
| `ut.unsupported.*` | Any | Escape-hatch marker for out-of-scope Utah items | Engine boundary convention |

## Lines

Form `TC-40` underwent major line renumbering for 2026 (`ut-stc.tc40.2026`). All dollar amounts are rounded to whole dollars (`ROUND_HALF_UP`, `$0.50` rounds up).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ut.tc40.l1a` | Qualifying dependents age 16 and under | Count of `IRC § 24` qualifying dependents age `<= 16` on Dec. 31, 2026 | integer | `ut-stc.tc40.2026` Line 1a; `ut-stc.tc40inst.2026` p. 8 |
| `ut.tc40.l1b` | Other dependents | `us.dependents.odc_count` (excluding taxpayer/spouse) | integer | `ut-stc.tc40.2026` Line 1b; `ut-stc.tc40inst.2026` p. 8 |
| `ut.tc40.l1c` | Dependents born in 2026 | Count of `l1a` dependents born in 2026 (doubles exemption in year of birth) | integer | `ut-stc.tc40.2026` Line 1c; `ut-stc.tc40inst.2026` p. 8 |
| `ut.tc40.l1` | Total qualifying dependents | `l1a + l1b + l1c` | integer | `ut-stc.tc40.2026` Line 1 |
| `ut.tc40.l2` | Federal adjusted gross income | `us.f1040.l11a` (fallback `us.f1040.l11b`) | dollars | `ut-stc.tc40.2026` Line 2; `ut-stc.tc40inst.2026` p. 8 |
| `ut.tc40.l3` | Additions to income (`TC-40_A` Part 5) | `ut.muni_interest_non_ut` (code `AD007PT`; other Part 5 codes trigger `Unsupported`) | dollars | `ut-stc.tc40.2026` Line 3; `ut-stc.tc40inst.2026` pp. 8, 23 |
| `ut.tc40.l4` | Total income | `ut.tc40.l2 + ut.tc40.l3` | dollars | `ut-stc.tc40.2026` Line 4 |
| `ut.tc40.l5` | State tax refund included on federal return | `us.sch1.l1` | dollars | `ut-stc.tc40.2026` Line 5; `ut-stc.tc40inst.2026` p. 8 |
| `ut.tc40.l6` | Subtractions from income (`TC-40_A` Part 6) | $\sum \text{us.1099-int.*.box3}$ (`SU001PT`; other Part 6 codes trigger `Unsupported`) | dollars | `ut-stc.tc40.2026` Line 6; `ut-stc.tc40inst.2026` p. 24 |
| `ut.tc40.l7` | Utah taxable income/loss | `ut.tc40.l4 - (ut.tc40.l5 + ut.tc40.l6)` | dollars | `ut-stc.tc40.2026` Line 7 |
| `ut.tc40.l8` | Utah tax (`4.45%`) | `round_dollars(max(0, ut.tc40.l7) * 4.45%)` (`0.0445`) | dollars | `ut-stc.tc40.2026` Line 8; `ut-leg.sb60.2026`; `ut-stc.pub14.2026` |
| `ut.tc40.l9` | Utah personal exemption | `ut.tc40.l1 * $2,167` | dollars | `ut-stc.tc40.2026` Line 9 |
| `ut.tc40.l10` | Federal standard or itemized deductions | `us.f1040.l12e` | dollars | `ut-stc.tc40.2026` Line 10; `ut-stc.tc40inst.2026` p. 9 |
| `ut.tc40.l11` | Total exemptions and std/itemized deductions | `ut.tc40.l9 + ut.tc40.l10` | dollars | `ut-stc.tc40.2026` Line 11 |
| `ut.tc40.l12` | State income tax in federal Schedule A | If federal itemized, `max(0, us.scha.l5e - us.scha.l5b - us.scha.l5c)` (excludes phased-out SALT and property/sales tax); else `$0` | dollars | `ut-stc.tc40.2026` Line 12; `ut-stc.tc40inst.2026` p. 9 |
| `ut.tc40.l13` | Total exemptions and federal deductions | `ut.tc40.l11 - ut.tc40.l12` | dollars | `ut-stc.tc40.2026` Line 13 |
| `ut.tc40.l14` | Initial credit before phase-out | `round_dollars(ut.tc40.l13 * 6%)` (`0.06`) | dollars | `ut-stc.tc40.2026` Line 14 |
| `ut.tc40.l15` | Base phase-out amount | **`$18,696`** (`single`/`mfs`), **`$28,045`** (`hoh`), **`$37,392`** (`mfj`/`qss`) | dollars | `ut-stc.tc40.2026` Line 15; `ut-stc.tc40inst.2026` p. 9 |
| `ut.tc40.l16` | Income subject to phase-out | `max(0, ut.tc40.l7 - ut.tc40.l15)` | dollars | `ut-stc.tc40.2026` Line 16 |
| `ut.tc40.l17` | Phase-out amount | `round_dollars(ut.tc40.l16 * 1.3%)` (`0.013`) | dollars | `ut-stc.tc40.2026` Line 17 |
| `ut.tc40.l18` | Taxpayer tax credit | `max(0, ut.tc40.l14 - ut.tc40.l17)` | dollars | `ut-stc.tc40.2026` Line 18 |
| `ut.tc40.l19` | Qualified exempt taxpayer | `true` if **`ut.tc40.l7 <= (fed_base_std_ded + us.sch1a.l37)`**, where 2026 `fed_base_std_ded` is `$16,100` (`single`/`mfs` spouse not itemizing), `$24,150` (`hoh`), `$32,200` (`mfj`/`qss`), `$0` (`mfs` spouse itemizing), or dependent-limited std ded | boolean | `ut-stc.tc40.2026` Line 19; `ut-stc.tc40inst.2026` p. 9; `ut-leg.hb60.2025` (`UCA § 59-10-104.1`) |
| `ut.tc40.l20` | Utah income tax | If `ut.tc40.l19` is `true`, `$0`; else `max(0, ut.tc40.l8 - ut.tc40.l18)` | dollars | `ut-stc.tc40.2026` Line 20; `ut-stc.tc40inst.2026` p. 9 |
| `ut.tc40a.an005` | Social Security Benefits Credit (`AN005PT`) | `max(0, round_dollars(us.f1040.l6b * 4.45%) - round_dollars(max(0, (l4 - AD007PT + us.f1040.l2a) - ss_thresh) * 2.5%))`, `ss_thresh` = `$45,000` (`mfs`), `$54,000` (`single`), `$90,000` (`mfj`/`hoh`/`qss`). Mutually exclusive with `AN003PT`. | dollars | `ut-stc.tc150.2026` p. 3 (`AN005PT`); `ut-leg.sb60.2026` |
| `ut.tc40a.an003` | Retirement Credit (`AN003PT`) | Eligible if born `<= 1952-12-31`: `max(0, ($450 * qual_spouses) - round_dollars(max(0, (l4 - AD007PT + us.f1040.l2a) - ret_thresh) * 2.5%))`, `ret_thresh` = `$16,000` (`mfs`), `$25,000` (`single`), `$32,000` (`mfj`/`hoh`/`qss`). Pick optimal `max(an003, an005 + an004)`. | dollars | `ut-stc.tc150.2026` p. 2 (`AN003PT`) |
| `ut.tc40a.an004` | Military Retirement Credit (`AN004PT`) | `round_dollars(ut.military_retirement_pay * 4.45%)` (mutually exclusive with `AN003PT`) | dollars | `ut-stc.tc150.2026` p. 2 (`AN004PT`) |
| `ut.tc40a.an002` | Utah Child Tax Credit (`AN002PT`) | `max(0, count(children age <= 5 on 2026-12-31) * $1,000 - round_dollars(max(0, (l4 - AD007PT + us.f1040.l2a) - ctc_thresh) * 10%))` where **`ctc_thresh` = `$30,500` (`mfs`), `$49,000` (`single`/`hoh`), `$61,000` (`mfj`/`qss`)** | dollars | `ut-stc.tc150.2026` p. 1 (`AN002PT`); `ut-leg.hb290.2026` |
| `ut.tc40a.an001` | Utah Earned Income Tax Credit (`AN001PT`) | `min(round_dollars(us.f1040.l27a * 20%), sum_state_w2_wages("UT"))` (if `us.f1040.l27a > 0`) | dollars | `ut-stc.tc150.2026` p. 1 (`AN001PT`) |
| `ut.tc40.l21` | Apportionable nonrefundable credits (`TC-40_A` Part 1) | `max(an003, an005 + an004) + an002 + an001` | dollars | `ut-stc.tc40.2026` Line 21 |
| `ut.tc40.l22` | Tax after apportionable credits (full-year) | `max(0, ut.tc40.l20 - ut.tc40.l21)` | dollars | `ut-stc.tc40.2026` Line 22 |
| `ut.tc40.l23` | Nonapportionable nonrefundable credits (`TC-40_A` Part 3) | `$0` in Tier 1 (`Unsupported` `ut.other_state_credit` if `ut.other_state_credit_claimed`) | dollars | `ut-stc.tc40.2026` Line 23; `ut-stc.tc40inst.2026` p. 12 |
| `ut.tc40.l24` | Tax after nonapportionable credits | `max(0, ut.tc40.l22 - ut.tc40.l23)` | dollars | `ut-stc.tc40.2026` Line 24 |
| `ut.tc40.l28` | Utah use tax | `ut.use_tax` (default `$0`) | dollars | `ut-stc.tc40.2026` Line 28 |
| `ut.tc40.l29` | Total tax, use tax, and additions to tax | `l24 + l25 + l26 + l27 + l28` (`l25 = l26 = l27 = $0` in Tier 1) | dollars | `ut-stc.tc40.2026` Line 29 |
| `ut.tc40.l30a` | Utah income tax withheld (`TC-40_W` Part 1) | $\sum$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"UT"`) | dollars | `ut-stc.tc40.2026` Line 30a; `ut-stc.tc40inst.2026` p. 27 |
| `ut.tc40.l35` | Total withholding and refundable credits | `l30 + l31 + l32 + l33 + l34` (`l30 = l30a`, `l31 = ut.estimated_payments`) | dollars | `ut-stc.tc40.2026` Line 35 |
| `ut.tc40.l36` / `l38` | Tax due / Total due | `max(0, ut.tc40.l29 - ut.tc40.l35)` | dollars | `ut-stc.tc40.2026` Lines 36, 38 |
| `ut.tc40.l39` | Refund | `max(0, ut.tc40.l35 - ut.tc40.l29)` | dollars | `ut-stc.tc40.2026` Line 39 |
| `ut.summary.agi` | Summary AGI | `ut.tc40.l2` | dollars | `ut-stc.tc40.2026` Line 2 |
| `ut.summary.total_tax` | Summary total tax | `ut.tc40.l29` | dollars | `ut-stc.tc40.2026` Line 29 |
| `ut.summary.refund_or_owed` | Summary refund (+) or owed (-) | `ut.tc40.l35 - ut.tc40.l29` | dollars | `ut-stc.tc40.2026` Lines 36, 39 |
| `ut.scope` | Scope guard | Emits `Unsupported` for `ut.nonresident`, `ut.other_state_credit`, unmodeled 7-char `TC-40_A` codes, `l30b` PTE withholding, and `ut.unsupported.*` | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **Taxpayer Tax Credit vs. Schedule 1-A / `§ 170(p)` Deductions:**
   - `TC-40` Line 10 uses **`us.f1040.l12e`** (federal standard or itemized deduction). Federal Schedule 1-A (`us.f1040.l13b`) and `IRC § 170(p)` non-itemizer charity are NOT part of Line 10; only `us.sch1a.l37` (enhanced deduction for seniors) enters **Line 19** Qualified Exempt Taxpayer Worksheet Line 3.
2. **Line 19 Qualified Exempt Taxpayer Change (`ut-leg.hb60.2025`, `ut-stc.tc40inst.2026` p. 9):**
   - Effective Jan. 1, 2026 under `H.B. 60` (2025), Line 19 compares **Utah taxable income (`TC-40` Line 7)**—instead of Federal AGI—against the federal base standard deduction (`$16,100`/`$24,150`/`$32,200`) plus `us.sch1a.l37`. Thus, taxpayers whose FAGI exceeds the threshold solely due to U.S. government obligation interest (`SU001PT`) or state tax refunds (Line 5) can qualify for full exemption in TY2026.
3. **2026 TC-40 Redesign & 7-Character Codes:**
   - Every form line shifted from TY2025 (e.g., FAGI `l4 -> l2`, Utah taxable income `l9 -> l7`, Utah tax `l10 -> l8`, Taxpayer Tax Credit `l20 -> l18`, Qualified Exempt `l21 -> l19`, Total Tax `l32 -> l29`, Refund `l42 -> l39`), and `TC-40_A` uses 7-character codes (`AD007PT`, `SU001PT`, `AN001PT`..`AN005PT`). Also note `TC-150` `AN005PT` / `AN003PT` / `AN002PT` MAGI starts from `TC-40` Line 4 (`Total income` = `FAGI + AD007PT`) minus `AD007PT` plus `us.f1040.l2a`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`ut-single-w2`) | Single UT resident, W-2 `$60,000`, fed std ded `$16,100`, UT withheld `$2,400` | `ut.tc40.l7 = 60000`, `l8 = 2670` (`60000 * 0.0445`), `l14 = 966`, `l17 = 537`, `l18 = 429`, `l20 = 2241`, `ut.summary.refund_or_owed = 159` |
| Synthetic TY2026 MFJ Dependents + CTC (`ut-mfj-dependents`) | MFJ UT residents, W-2 `$65,000` (UT wh `$600`), 2 children (ages 9 and 3, `us.eic.opt_out = true`), fed std ded `$32,200` | `ut.tc40.l1 = 2`, `l9 = 4334` (`2 * 2167`), `l8 = 2893` (`65000 * 0.0445 = 2892.50`), `l14 = 2192` (`36534 * 0.06 = 2192.04`), `l17 = 359`, `l18 = 1833`, `l20 = 1060`, `ut.tc40a.an002 = 600` (`1000 - (65000 - 61000) * 10%`), `l22 = 460`, `ut.summary.refund_or_owed = 140` |
| Synthetic TY2026 Senior SS (`ut-senior-social-security`) | Single UT resident age 68 (born `1958-04-10`), W-2 `$10,000` (UT wh `$300`), 1099-R `$24,000` (UT wh `$400`), SSA-1099 `$20,000` (`l6b = 13000`), fed std ded `$18,150` | `ut.tc40.l7 = 47000`, `l8 = 2092` (`47000 * 0.0445 = 2091.50`), `l14 = 1089`, `l17 = 368`, `l18 = 721`, `l20 = 1371`, `ut.tc40a.an005 = 579` (`13000 * 0.0445 = 578.50`), `l22 = 792`, `ut.summary.refund_or_owed = -92` |
| Synthetic TY2026 HB 60 Exempt (`ut-exempt-treasury`) | Single UT resident, W-2 `$15,000` (UT wh `$500`), U.S. Treasury 1099-INT box3 `$3,000` (`SU001PT`) | `ut.tc40.l2 = 18000`, `l6 = 3000`, `l7 = 15000` (`<= 16100`), `l19 = true`, `l20 = 0`, `ut.summary.refund_or_owed = 500` |
| Synthetic TY2026 Investor (`ut-investor-treasury`) | Single UT resident, W-2 `$65,000` (UT wh `$2,500`), 1099-INT box1 `$1,000` + box3 `$5,000`, div `$2,000`, LTCG `$12,000` | `ut.tc40.l2 = 85000`, `l6 = 5000`, `l7 = 80000`, `l8 = 3560`, `l17 = 797`, `l18 = 169`, `l20 = 3391`, `ut.summary.refund_or_owed = -891` |
| Synthetic TY2026 Boundary (`ut-other-state-unsupported`) | Single UT resident, W-2 `$380,000`, `ut.other_state_credit_claimed = true` | `ut.summary.agi = 380000`, `expected_unsupported = ["ut.other_state_credit"]` |

## Changes from prior year

- **Tax Rate (`ut-leg.sb60.2026`, `ut-stc.tc40.2026` Line 8):** Individual income tax flat rate reduced from **`4.5%`** (TY2025) to **`4.45%`** (TY2026). Applies across `TC-40` Line 8 and `TC-150` credits `AN004PT` (Military Retirement) and `AN005PT` (Social Security Credit).
- **Indexed Taxpayer Tax Credit Parameters (`ut-stc.tc40.2026` Lines 9, 15):** Personal exemption increased from `$2,111` to **`$2,167`** (`+2.65%`), and phase-out base thresholds increased from `$18,213`/`$27,320`/`$36,426` to **`$18,696` / `$28,045` / `$37,392`**.
- **Child Tax Credit Phase-Out (`ut-leg.hb290.2026`, `ut-stc.tc150.2026` `AN002PT`):** MAGI phase-out thresholds raised from `$27,000`/`$43,000`/`$54,000` to **`$30,500` (MFS) / `$49,000` (Single/HOH) / `$61,000` (MFJ/QSS)**.
- **Qualified Exempt Taxpayer (`ut-leg.hb60.2025`, `ut-stc.tc40inst.2026` Line 19):** Base changed from Federal AGI to **Utah taxable income (`TC-40` Line 7)** compared against 2026 federal base standard deduction (`$16,100`/`$24,150`/`$32,200`) + `us.sch1a.l37`.
- **Form Layout & Codes (`ut-stc.tc40.2026`, `ut-stc.tc150.2026`):** Entire `TC-40` renumbered (Part 2 Lines 1–41), worksheets split into new `TC-150`, and 2-character `TC-40A` codes replaced by 7-character codes (`AD007PT`, `SU001PT`, `AN001PT`..`AN005PT`).

## Open questions

- **Final `TC-40` Instructions Publication:** `ut-stc.tc40inst.2026` is currently marked `DRAFT 11/17/26` (whereas `TC-40` and `TC-150` are marked `FINAL 11/24/26`); verify final `tc-40inst.pdf` release once published for any text clarifications.

## Verification log

- **2026-11-26 (Independent Stage B review):**
  - `cargo xtask fetch-sources --filter ut-2026`: verified 7/7 pinned sources (`ut-stc.tc40.2026`, `ut-stc.tc40inst.2026`, `ut-stc.tc150.2026`, `ut-stc.pub14.2026`, `ut-leg.sb60.2026`, `ut-leg.hb290.2026`, `ut-leg.hb60.2025`) and valid publisher codes (`UT-STC`, `UT-Legislature`); `cargo xtask pii-scan` clean.
  - Audited cached primary sources directly: confirmed **`4.45%`** flat rate (`S.B. 60` § 3, `TC-40` Line 8, `Pub. 14`, `TC-150`), redesigned 2026 `TC-40` line numbers (`l1`–`l39`) and 7-char `TC-40_A` codes (`AD007PT`, `SU001PT`, `AN001PT`–`AN005PT`), **`$2,167`** exemption (`Line 9`), **`$18,696`/`$28,045`/`$37,392`** Taxpayer Tax Credit phase-outs (`Line 15`), `Line 19` Qualified Exempt Taxpayer Worksheet (`H.B. 60 (2025)` / `TC-40` Instructions p. 9 comparing `Line 7` to `$16,100`/`$24,150`/`$32,200` + `us.sch1a.l37`), and `H.B. 290` / `TC-150` Child Tax Credit **`$30,500`/`$49,000`/`$61,000`** thresholds (`AN002PT`) plus `AN001PT`/`AN003PT`/`AN004PT`/`AN005PT`.
  - Recomputed all 5 numeric worked examples (`ut-single-w2`, `ut-mfj-dependents`, `ut-senior-social-security`, `ut-exempt-treasury`, `ut-investor-treasury`) independently in Python `Decimal` (`ROUND_HALF_UP`): exact match.

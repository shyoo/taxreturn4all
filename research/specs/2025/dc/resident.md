# District of Columbia Resident Individual Income Tax (Form D-40) — TY2025

| | |
|---|---|
| Form | `d40` (with `schs` Schedule S, `schi` Schedule I, and `schu` / `schelc` / `schh` / `schhsr` / `d40b` boundaries) |
| Sources | `dc-otr.d40-book.2025`, `dc-otr.d40.2025`, `dc-otr.schs.2025`, `dc-otr.schi.2025`, `dc-otr.schu.2025`, `dc-otr.schelc.2025`, `dc-otr.schh.2025`, `dc-otr.schhsr.2025`, `dc-otr.d40b.2025`, `dc-leg.dc47-1801-04.2025`, `dc-leg.dc47-1803-02.2025`, `dc-leg.dc47-1803-03.2025`, `dc-leg.dc47-1806-02.2025`, `dc-leg.dc47-1806-03.2025`, `dc-leg.dc47-1806-04.2025` |
| Author | Worker W3c-Stage-A (2026-11-21) |
| Verifier | Verified (2026-11-21) — Independent Stage B verification against cached DC-OTR `D-40` Booklet/Forms/Schedules and `D.C. Code Title 47 Ch. 18` |
| Scope | Tier 1 full-year resident monetary core: Federal AGI starting point (`D-40` Line 4; excludes Federal Schedule 1-A OBBBA deductions), Schedule I Calculation A & B core adjustments (non-DC municipal bond interest addback effective TY2025; 100% U.S. Treasury/obligation interest subtraction), Form D-40 subtractions (`Line 9` state/local income tax refund, `Line 10` 100% Social Security & Tier 1 RR benefits, `Line 13` unemployment insurance benefits), DC decoupled Standard Deduction (`$15,000` Single/MFS/Dependent, `$22,500` HOH, `$30,000` MFJ/QSS + Schedule S `Calculation G-1` `$2,000`/`$1,600` age 65+/blind additions) or DC Itemized Deductions (`Calculation F` disallowing state/local income taxes, allowing uncapped real estate taxes, and applying 5% reduction over `$200,000`/`$100,000` MFS), `$0` personal exemptions (repealed under `D.C. Code § 47-1806.02`), 7-bracket progressive tax (`4%` / `6%` / `6.5%` / `8.5%` / `9.25%` / `9.75%` / `10.75%`), `Line 21` Child & Dependent Care Credit (`32%` of Form 2441 Line 9c), `Lines 27a–27e` refundable DC EITC (`100%` of federal EIC with qualifying children; Childless Worker EITC Worksheet max `$649` up to `$30,941`), DC withholding (`Line 31`), estimated/extension payments (`Lines 32–33`), summary nodes (`dc.summary.*`), and `dc.scope`. Explicit `Unsupported` boundaries: part-year/nonresident (`dc.residency != full_year_resident`, `D-40B`), `dc.other_state_credit_claimed` (`Schedule U` Calc K), `Schedule H` property tax credit, `Schedule ELC` Keep Child Care Affordable credit, `Schedule HSR` / SRP health coverage penalty (`Line 25` when lacking full-year coverage), `Schedule N`, `Schedule U` other credits/contributions, MFS on same return (`Calculation J`), DC 529 deduction, and D-20/D-30 franchise tax/QOF/QSBS/bonus depreciation adjustments. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `dc.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `d40-book` (2025) pp.7, 18 |
| `dc.estimated_payments` | Money | 2025 DC estimated tax payments and 2024 applied refund (`Line 32`) | `register_tier1_resident_interview`; `d40-book` (2025) p.22 |
| `dc.other_state_credit_claimed` | Bool | Whether claiming `Schedule U` Part 1a / Calculation K credit for taxes paid to another state | `register_tier1_resident_interview`; `d40-book` (2025) pp.16–17 |
| `dc.extension_payment` | Money | Tax paid with Form FR-127 extension of time to file (`Line 33`) | `d40-book` (2025) p.22, Line 33 |
| `dc.muni_interest_non_dc` | Money | Interest on obligations of other states/subdivisions added back on Schedule I Calc A Line 7 (effective TY2025; DC/U.S. territory/WMATA/DCHFA/DC Water remain exempt) | `d40-book` (2025) pp.4, 65, Calc A Line 7 |
| `dc.has_full_year_health_coverage` | Bool (optional) | Whether all household members had qualifying health coverage or exemption all year (`D-40` Line 3 / `Schedule HSR`; **optional** fact that MUST default cleanly to `true` when `Value::Unset` on `t4a-testkit` `$0`-income baseline / W-2 sweeps, emitting `Unsupported` for `Schedule HSR` **only** when explicitly `Value::Bool(false)`) | `d40` (2025) p.1, Line 3; `d40-book` (2025) pp.5, 21 |
| `dc.apply_to_estimated_tax` | Money | Overpayment applied to 2026 DC estimated tax (`Line 39`) | `d40-book` (2025) p.22, Line 39 |
| `dc.unsupported.*` | Any | Escape-hatch marker for out-of-scope schedules/credits (`Schedule H`, `Schedule ELC`, `Schedule N`, `Schedule U`, `Schedule HSR`, `Calculation J`, D-30, § 1202 QSBS, bonus depreciation) | Engine boundary convention |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `d40` (2025) p.1; `d40-book` (2025) pp.11–13 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (age 65+ if born `< 1961-01-02`; childless EITC age `25..64` if born `> 1960-12-31` and `< 2001-01-02`) | `d40-book` (2025) pp.4, 24; `schs` (2025) p.2 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Blindness indicator for Schedule S `Calculation G-1` additional standard deduction | `d40-book` (2025) pp.4, 13; `schs` (2025) p.2 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Dependent claimed by someone else (`$15,000` DC basic std ded; ineligible for DC EITC) | `d40-book` (2025) pp.4, 12–13 |
| `us.spouse.itemizes_separate`, `us.spouse.mfs_no_income_not_dependent` | Bool | MFS spouse itemizing and zero-income spouse check | `d40-book` (2025) pp.4, 13; `D.C. Code § 47-1803.04(b)` |
| `us.f1040.l11b`, `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`Line 4`) | `d40-book` (2025) p.19, Line 4 |
| `us.f1040.l1z`, `us.eic.earned_income`, `us.eic.investment_income` | Money | Federal earned income and investment income for DC EITC | `d40-book` (2025) pp.21–26 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`Line 10`) | `d40-book` (2025) p.20, Line 10 |
| `us.sch1.l1` | Money | Taxable refunds of state and local income taxes (`Line 9`) | `d40-book` (2025) p.20, Line 9 |
| `us.sch1.l7` | Money | Unemployment compensation included in federal AGI (`Line 13`) | `d40-book` (2025) pp.5, 19, Line 13 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Treasury bonds and obligations (`Schedule I Calc B Line 1`) | `d40-book` (2025) p.66, Calc B Line 1 |
| `us.f1040.itemizes`, `us.scha.l4`, `l5b`, `l6`, `l7`, `l9`, `l15`, `l17` | Bool / Money | Federal Schedule A items for `Calculation F` DC itemized deductions | `d40-book` (2025) p.20, Calculation F |
| `us.f2441.l9c` | Money | Federal Form 2441 Line 9c tentative child & dependent care credit (`Line 21`) | `d40-book` (2025) pp.20–21, Line 21 |
| `us.f1040.l27a` (or `us.eic.credit`), `us.eic.n_children`, `us.eic.opt_out` | Money / Int / Bool | Federal EITC and qualifying children count (`Lines 27a–27d`) | `d40-book` (2025) pp.13, 21–22 |
| `us.w2.*.box15`, `.box17`, `us.1099-*.state` / withholding | Text / Money | DC income tax withheld (`"DC"`, `Line 31`) | `d40-book` (2025) p.22, Line 31 |

## Lines

All dollar amounts are rounded to the nearest whole dollar (`< $0.50` down, `>= $0.50` up).

### Schedule I & Schedule S Calculation G-1

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `dc.schi.calc_a.l7` | Other additions (non-DC muni interest) | `round_dollars(dc.muni_interest_non_dc)` (non-tier-1 addbacks like § 1202 QSBS or § 168(k) bonus depreciation trigger `Unsupported`) | dollars | `d40-book` (2025) pp.4, 65; `schi` (2025) p.1 |
| `dc.schi.calc_a.l9` | Total additions to federal AGI | `sum(calc_a.l1..l7)` | dollars | `schi` (2025) p.1, Calc A Line 9 |
| `dc.schi.calc_b.l1` | U.S. Treasury & obligation interest | `round_dollars(sum(us.1099-int.*.box3))` | dollars | `d40-book` (2025) p.66, Calc B Line 1 |
| `dc.schi.calc_b.l16` | Total subtractions from federal AGI | `sum(calc_b.l1..l15)` (Tier 1: `l1`; non-zero `l2..l15` trigger `Unsupported`) | dollars | `schi` (2025) p.1, Calc B Line 16 |
| `dc.schs.g1.a` | Basic standard deduction | If `us.taxpayer.can_be_claimed_as_dependent`: `$15,000`; else `$15,000` (`single`/`mfs`), `$22,500` (`hoh`), `$30,000` (`mfj`/`qss`). `$0` if `mfs` & spouse itemizes | dollars | `d40-book` (2025) pp.4, 13; `schs` (2025) p.2 |
| `dc.schs.g1.f` | Count of age 65+ and blind conditions | Count of `(tp_65+, tp_blind)` plus `(sp_65+, sp_blind)` if `mfj` or (`mfs` with zero-income non-dependent spouse) | integer | `schs` (2025) p.2, Calc G-1 Lines b–f |
| `dc.schs.g1.g` | Additional standard deduction | `g1.f * ($2,000 if single/hoh/unmarried-dependent else $1,600)` (or `$0` if MFS spouse itemizes) | dollars | `d40-book` (2025) pp.4, 13; `schs` (2025) p.2 |
| `dc.schs.g1.h` | Total DC standard deduction | `g1.a + g1.g` | dollars | `schs` (2025) p.2, Calc G-1 Line h |

### Form D-40 Computation (`Lines 4–43`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `dc.d40.l4` | Federal adjusted gross income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `d40-book` (2025) p.19, Line 4 |
| `dc.d40.l5` | Franchise tax deducted on federal forms | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `d40-book` (2025) p.19, Line 5 |
| `dc.d40.l6` | Other additions from DC Schedule I | `dc.schi.calc_a.l9` | dollars | `d40-book` (2025) p.19, Line 6 |
| `dc.d40.l7` | Add Lines 4, 5, and 6 | `l4 + l5 + l6` | dollars | `d40-book` (2025) p.19, Line 7 |
| `dc.d40.l8` | Income during period of nonresidence | `$0` (`Unsupported` if `dc.residency != full_year_resident`) | dollars | `d40-book` (2025) p.19, Line 8 |
| `dc.d40.l9` | Taxable refunds of state/local income tax | `round_dollars(us.sch1.l1)` | dollars | `d40-book` (2025) p.20, Line 9 |
| `dc.d40.l10` | Taxable Social Security & Tier 1 RR benefits | `round_dollars(us.f1040.l6b)` | dollars | `d40-book` (2025) p.20, Line 10; `D.C. Code § 47-1803.02(a)(2)(L)` |
| `dc.d40.l11` | Income taxed on DC franchise/fiduciary return | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `d40-book` (2025) p.20, Line 11 |
| `dc.d40.l12` | DC and federal govt survivor benefits (62+) | `$0` in Tier 1 (`Unsupported` if non-zero; note general `$3,000` pension exclusion expired after 2014) | dollars | `d40-book` (2025) p.20, Line 12; `D.C. Code § 47-1803.02(a)(2)(N)` |
| `dc.d40.l13` | Unemployment insurance benefits | `round_dollars(us.sch1.l7)` | dollars | `d40-book` (2025) pp.5, 19, Line 13 |
| `dc.d40.l14` | Other subtractions from DC Schedule I | `dc.schi.calc_b.l16` | dollars | `d40-book` (2025) p.20, Line 14 |
| `dc.d40.l15` | Total subtractions from DC income | `l8 + l9 + l10 + l11 + l12 + l13 + l14` | dollars | `d40-book` (2025) p.20, Line 15 |
| `dc.d40.l16` | DC adjusted gross income | `l7 - l15` | dollars | `d40-book` (2025) p.20, Line 16 |
| `dc.d40.l17` | Deduction type | `"itemized"` if `us.f1040.itemizes` (or MFS spouse itemizes) else `"standard"` | enum | `d40-book` (2025) pp.13, 20, Line 17 |
| `dc.d40.l18` | DC deduction amount | If `l17 == "standard"`: `dc.schs.g1.h`. If `l17 == "itemized"` (Calculation F): `base = (us.scha.l17 - us.scha.l7) + us.scha.l5b + us.scha.l6` (or full uncapped real estate taxes); if `l16 > $200,000` (`$100,000` MFS), `exempt = us.scha.l4 + us.scha.l9 + us.scha.l15`, `limited = max(0, (base - exempt) - round_dollars((l16 - thresh) * 5%))`, total = `exempt + limited` | dollars | `d40-book` (2025) pp.4, 20 (Calc F); `D.C. Code § 47-1803.03(b-4)` |
| `dc.d40.l19` | DC taxable income | `max(0, l16 - l18)` (return-level loss preserved if `< 0`, tax is `$0`) | dollars | `d40-book` (2025) p.20, Line 19 |
| `dc.d40.l20` | DC income tax | 7-bracket progressive schedule (`4%`, `6%`, `6.5%`, `8.5%`, `9.25%`, `9.75%`, `10.75%` over `$0 / $10k / $40k / $60k / $250k / $500k / $1M`); Tax Table `<= $100k`, `Calculation I` `> $100k` | dollars | `d40-book` (2025) pp.5, 20, 93–102; `D.C. Code § 47-1806.03(a)(11)` |
| `dc.d40.l21` | Credit for child & dependent care expenses | If `us.filing_status != "mfs"`: `round_dollars(us.f2441.l9c * 32%)`; else `$0` | dollars | `d40-book` (2025) pp.20–21, Line 21 |
| `dc.d40.l22` | Non-refundable credits from Schedule U | `$0` in Tier 1 (`Unsupported` if `dc.other_state_credit_claimed` or Schedule U Part 1a claimed) | dollars | `d40-book` (2025) p.21, Line 22 |
| `dc.d40.l23` | Total non-refundable credits | `l21 + l22` | dollars | `d40-book` (2025) p.21, Line 23 |
| `dc.d40.l24` | Tax after non-refundable credits | `max(0, l20 - l23)` | dollars | `d40-book` (2025) p.21, Line 24 |
| `dc.d40.l25` | DC Health Care Shared Responsibility (`Sch HSR`) | `$0` when `dc.has_full_year_health_coverage` is `true` or `Value::Unset` (optional default `true`); `Unsupported` only when explicitly `Value::Bool(false)` | dollars | `d40-book` (2025) p.21, Line 25 |
| `dc.d40.l26` | Total tax and DC Health Care Shared Resp. | `l24 + l25` | dollars | `d40-book` (2025) p.21, Line 26 |
| `dc.d40.l27d` | DC EITC (with qualifying children) | If `!us.eic.opt_out` and `!us.taxpayer.can_be_claimed_as_dependent` and `us.eic.n_children > 0` and `us.filing_status != "mfs"`: `round_dollars(us.f1040.l27a * 100%)`; else `$0` | dollars | `d40-book` (2025) pp.4, 13, 21–22; `D.C. Code § 47-1806.04(f)` |
| `dc.d40.l27e` | DC EITC (without qualifying children) | If `!us.eic.opt_out` and `!us.taxpayer.can_be_claimed_as_dependent` and `us.eic.n_children == 0` and `us.filing_status != "mfs"` and age `25..64` (tp or sp if MFJ) and `inv_inc <= $11,950` and `max(earned, agi) <= $30,941`: `max(0, min($649, round_dollars(earned * 7.65%)) - round_dollars(max(0, max(earned, agi) - $23,288) * 8.48%))` | dollars | `d40-book` (2025) pp.4, 22, 24–26 |
| `dc.d40.l30` | Total refundable credits | `l27d + l27e + l28 + l29` (`l28` Sch H & `l29` Sch U Part 1b `$0` in Tier 1; `Unsupported` if claimed) | dollars | `d40-book` (2025) p.22, Line 30 |
| `dc.d40.l31` | DC income tax withheld | `round_dollars(sum_state_w2_withholding("DC") + sum_state_1099_withholding("DC"))` | dollars | `d40-book` (2025) p.22, Line 31 |
| `dc.d40.l32` | 2025 Estimated tax payments & 2024 carryover | `round_dollars(dc.estimated_payments)` | dollars | `d40-book` (2025) p.22, Line 32 |
| `dc.d40.l33` | Tax paid with extension (`FR-127`) | `round_dollars(dc.extension_payment)` | dollars | `d40-book` (2025) p.22, Line 33 |
| `dc.d40.l36` | Total payments and refundable credits | `l30 + l31 + l32 + l33 + l34` | dollars | `d40-book` (2025) p.22, Line 36 |
| `dc.d40.l37` | Tax due | `max(0, l26 - l36)` | dollars | `d40-book` (2025) p.22, Line 37 |
| `dc.d40.l38` | Amount overpaid | `max(0, l36 - l26)` | dollars | `d40-book` (2025) p.22, Line 38 |
| `dc.d40.l39` | Applied to 2026 estimated tax | `min(l38, round_dollars(dc.apply_to_estimated_tax))` | dollars | `d40-book` (2025) p.22, Line 39 |
| `dc.d40.l42` | Total amount due | `l37 + l40 + l41` (`l40`, `l41` `$0` in Tier 1) | dollars | `d40-book` (2025) p.22, Line 42 |
| `dc.d40.l43` | Net refund | `max(0, l38 - l39 - l40 - l41)` | dollars | `d40-book` (2025) p.22, Line 43 |
| `dc.summary.agi` | Summary AGI | `dc.d40.l16` | dollars | `d40-book` (2025) p.20, Line 16 |
| `dc.summary.total_tax` | Summary total tax | `dc.d40.l26` | dollars | `d40-book` (2025) p.21, Line 26 |
| `dc.summary.refund_or_owed` | Summary refund (+) or owed (-) | `dc.d40.l36 - dc.d40.l26` | dollars | `d40-book` (2025) p.22, Lines 36–38 |
| `dc.scope` | Scope guard | Declares deps on `dc.residency`, `dc.other_state_credit_claimed`, `dc.has_full_year_health_coverage`, `dc.unsupported.*`, and unmodeled boundary inputs; emits `Unsupported` for `dc.residency != full_year_resident` (`D-40B` / part-year), `dc.other_state_credit_claimed == true` (`Schedule U` Calc K), `dc.has_full_year_health_coverage == false` (`Value::Bool(false)` only; `Value::Unset` defaults to `true`), `dc.unsupported.*`, and unmodeled schedules (`Schedule H`, `Schedule ELC`, `Schedule N`, `Schedule U`, `Calculation J`, D-30, § 1202 QSBS, bonus depreciation) | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **TY2025 OBBBA Decoupling (`d40-book` pp.2, 4, 7, 13, 65):**
   - In November/December 2025, the D.C. Council decoupled from key federal `P.L. 119-21` (OBBBA) provisions:
     - **DC Standard Deduction (`d40-book` pp.4, 13):** Fixed at **`$15,000`** (`single`/`mfs`/dependent), **`$22,500`** (`hoh`), and **`$30,000`** (`mfj`/`qss`), rather than the federal `$15,750 / $23,625 / $31,500` OBBBA amounts. Additional age 65+/blind standard deduction on `Schedule S Calculation G-1` is `$2,000` (unmarried) or `$1,600` (married/QSS).
     - **Federal Schedule 1-A Deductions:** Not allowed in DC; because `D-40 Line 4` starts from Federal AGI (`us.f1040.l11b`), Federal Schedule 1-A deductions (`l13b`, e.g. `$6,000` senior deduction, tips, overtime, car loan interest) automatically do not reduce DC taxable income.
     - **Out-of-State Municipal Bonds (`d40-book` pp.2, 4, 65):** Effective TY2025, interest on municipal bonds issued by other states/subdivisions is **taxable** in DC and added back on `Schedule I Calculation A Line 7` (`dc.muni_interest_non_dc`). Interest from DC, U.S. territories, DC Water, WMATA, and DCHFA bonds remains exempt.
     - **SALT Itemized Deductions (`Calculation F`, `d40-book` pp.4, 19–21):** State and local income taxes are disallowed, while state and local **real estate taxes (`us.scha.l5b`)** are 100% deductible (the federal `$40,000` SALT cap does not apply in DC). Note: `2025_D40_Book_082026_v1.pdf` pp.19–21 enforces the 5% itemized deduction phaseout over `$200,000` (`$100,000` MFS) citing `§ 47-1803.03(b-4)` (though the 2026 codification HTML marks `(b-4)` `[Repealed]`). If total state/local taxes on a return were capped on federal `Schedule A Line 7`, `us.scha.l5b` must reflect the uncapped real estate taxes for DC `Calculation F` (if `us.scha.l5d > $40,000` / `$20,000` MFS, verify uncapped real estate taxes).
     - **DC Child Tax Credit:** Repealed for TY2025 (`d40-book` p.2).
2. **Personal Exemptions Eliminated (`D.C. Code § 47-1806.02`):**
   - DC personal exemptions are **`$0`** (repealed post-TCJA).
3. **`$3,000` Government Pension Exclusion Repealed (`D.C. Code § 47-1803.02(a)(2)(N)(i)`):**
   - The former `$3,000` DC/federal government pension/annuity/military retired pay exclusion applied *only* to taxable years beginning before January 1, 2015, and is **not active in TY2025**. Only qualifying survivor benefits received by an annuitant's survivor age 62+ (`D-40 Line 12`, `§ 47-1803.02(a)(2)(N)(ii)`) are excludable (out-of-scope / `Unsupported` if non-zero in Tier 1).
4. **Social Security & U.S. Treasury Interest (`d40-book` pp.20, 66):**
   - 100% of federally taxable Social Security / Tier 1 Railroad Retirement benefits (`D-40 Line 10`), unemployment insurance benefits (`Line 13`), and U.S. government/Treasury obligation interest (`Schedule I Calc B Line 1`) are subtracted.
5. **DC EITC `100%` for TY2025 (`d40-book` pp.4, 13–14, 21–26; `D.C. Code § 47-1806.04(f)`):**
   - Increased from `70%` / `85%` (prior years) to **`100%`** of the federal EIC for TY2025.
   - Taxpayers with qualifying children claim `100% * us.f1040.l27a` on `Line 27d` (refundable).
   - Childless workers age `25–64` with investment income `<= $11,950` and earned income/AGI `<= $30,941` claim up to **`$649`** on `Line 27e` per the DC Childless Worker EITC Worksheet (`7.65%` phase-in up to `$8,484`; `8.48%` phase-out starting at `$23,288` down to `$0` at `$30,941`).
6. **DC Tax Table (`<= $100,000`) vs Calculation I (`> $100,000`) (`d40-book` pp.20, 93–102):**
   - Statutory rates (`D.C. Code § 47-1806.03(a)(11)`) and `Calculation I` (`> $100,000`) use the exact continuous 7-bracket piecewise schedule (`4%`, `6%`, `6.5%`, `8.5%`, `9.25%`, `9.75%`, `10.75%`).
   - Note on DC printed Tax Tables (`d40-book` pp.93–102): for `$50–$59,999`, every `$50` row matches `round_dollars(eval_brackets(lo + $25))`; for `$0–$49` it prints `$0`; and for `$60,000–$99,999` OTR's published table prints `round_dollars(eval_brackets(lo + $25)) - $1` (e.g. `$60,000–$60,049` prints `$3,501`).
7. **Explicit `Unsupported` Boundaries:**
   - `dc.residency != "full_year_resident"` (part-year proration or nonresident `Form D-40B`).
   - `dc.other_state_credit_claimed == true` (`Schedule U` Part 1a / `Calculation K`).
   - `!dc.has_full_year_health_coverage` (`Schedule HSR` Shared Responsibility Payment).
   - `Schedule H` property tax credit, `Schedule ELC` Keep Child Care Affordable credit, `Schedule N` Non-Custodial Parent EITC, `Schedule U` credits/contributions, `Calculation J` (MFS on same return), `D-30` unincorporated business > `$12,000` gross receipts, DC 529 deduction, § 1202 QSBS addback, and § 168(k) bonus depreciation adjustments.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/dc/dc-single-w2.toml` | Single DC resident, W-2 `$70,025` (DC wh `$3,800`) | `dc.d40.l4 = 70025`, `l16 = 70025`, `l18 = 15000`, `l19 = 55025`, `l20 = 3177`, `refund = 623` |
| `fixtures/states/2025/dc/dc-mfj-dependents-eitc.toml` | MFJ DC residents, W-2 `$28,000` (DC wh `$600`), 2 qualifying children | `dc.d40.l16 = 28000`, `l18 = 30000`, `l19 = 0`, `l20 = 0`, `l27d = 7152`, `l43 = 7752` |
| `fixtures/states/2025/dc/dc-senior-retirement.toml` | Single DC senior age 68, 1099-R `$40,025` (DC wh `$1,500`), SSA-1099 `$24,000` | `dc.d40.l4 = 59846`, `l10 = 19821`, `l16 = 40025`, `l18 = 17000`, `l19 = 23025`, `l20 = 1182`, `refund = 318` |
| `fixtures/states/2025/dc/dc-investor-treasury.toml` | Single DC resident, W-2 `$55,025`, INT box1 `$1,500` + box3 `$3,500`, DIV `$2,000`, LTCG `$10,000`, `dc.muni_interest_non_dc = 1200` | `dc.d40.l4 = 72025`, `l6 = 1200`, `l14 = 3500`, `l16 = 69725`, `l18 = 15000`, `l19 = 54725`, `l20 = 3157`, `tax_due = 657` |
| `fixtures/states/2025/dc/dc-high-earner-brackets.toml` | MFJ DC residents, W-2 `$350,000` (DC wh `$26,000`) | `dc.d40.l16 = 350000`, `l18 = 30000`, `l19 = 320000`, `l20 = 26125`, `tax_due = 125` |
| `fixtures/states/2025/dc/dc-other-state-unsupported.toml` | Single DC resident, W-2 `$180,000`, `dc.other_state_credit_claimed = true` | `dc.summary.agi = 180000`, `expected_unsupported = ["dc.other_state_credit_claimed"]` |

## Changes from prior year

- **Decoupled TY2025 Standard Deduction (`d40-book` pp.4, 13):** DC established standalone basic standard deductions of **`$15,000` / `$22,500` / `$30,000`** (decoupling from OBBBA `$15,750 / $23,625 / $31,500`).
- **DC EITC Increased to 100% (`d40-book` pp.4, 13):** Increased from `85%` (TY2024) to **`100%`** of federal EIC for TY2025; childless worker max increased from `$632` to **`$649`** (`$30,941` limit; `$11,950` investment income limit).
- **Out-of-State Municipal Bond Interest (`d40-book` pp.2, 4, 65):** Now **taxable** in DC (`Schedule I Calc A Line 7`) starting TY2025.
- **DC Child Tax Credit (`d40-book` p.2):** Repealed for TY2025.
- **Uncapped Real Estate Taxes (`d40-book` pp.4, 20):** Federal `$40,000` SALT cap does not apply to real estate taxes on DC `Calculation F`.

## Open questions

- **Stage B Tax Table (`<= $100,000`) vs Continuous Brackets (`Calculation I`):** Because `D.C. Code § 47-1806.03(b)` authorizes the Mayor's tax table (which has `$50` intervals and a `-$1` offset in the `$60,000–$99,999` band vs exact `lo + $25` midpoint evaluation), Stage B should either look up the `$50` table or evaluate `eval_brackets` cleanly (all Stage A fixtures `< $100,000` sit below `$60,000` on exact `$50` interval midpoints so both agree).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness — CRITICAL):** `t4a-testkit::conformance::apply_baseline_resident_facts` does **not** set `dc.has_full_year_health_coverage`; it sets only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `dc.residency = "full_year_resident"`. Therefore `dc.has_full_year_health_coverage` **must be optional** and default cleanly to `true` when `Value::Unset` (i.e., Stage B must check `matches!(c.get("dc.has_full_year_health_coverage"), Value::Bool(false))` rather than `!c.get_bool(...)`, since `Context::get_bool` returns `false` on `Value::Unset`), emitting `Unsupported` **only** when explicitly set to `false`. All other optional DC facts (`dc.estimated_payments`, `dc.other_state_credit_claimed`, `dc.extension_payment`, `dc.muni_interest_non_dc`, `dc.apply_to_estimated_tax`) default to `$0` / `false`, producing `dc.summary.total_tax = $0` and zero `Error`/`Unsupported` diagnostics on Check 3 (`$0`-income baseline) and Check 6 (20-point W-2 sweeps).
- **Check 6 (`$0..$1M` monotonicity readiness):** The 7-bracket progressive schedule (`4%..10.75%`) is monotonically non-decreasing across `$0..$1,000,000` (Z3-verified in `formal/z3/verify_brackets.py`).
- **Check 8 (`dc.scope` export refusal readiness):** `dc.scope` declares explicit dependencies on `dc.residency`, `dc.other_state_credit_claimed`, `dc.has_full_year_health_coverage`, `dc.unsupported.*`, and unmodeled boundary inputs (`D-40`/`Schedule I`/`Schedule U`/`Schedule H`/`Schedule ELC`), emitting `Diagnostic::unsupported` matching all `expected_unsupported` fixture boundaries (`dc.other_state_credit_claimed` in `dc-other-state-unsupported.toml`) and refusing `export_pdf` on unsupported returns.

## Verification Log

- **2026-11-21 (Independent Stage B Verifier):**
  - Verified all `15/15` SHA-256-pinned primary sources in `research/sources/dc-2025.toml` via `cargo xtask fetch-sources --filter dc-2025.toml`.
  - Audited cached PDFs/HTMLs (`2025_D40_Book_082026_v1.pdf`, `D-40`, `Schedule S`, `Schedule I`, `Schedule U`, `Schedule ELC`, `Schedule H`, `Schedule HSR`, `D-40B`, and `D.C. Code §§ 47-1801.04`, `47-1803.02`, `47-1803.03`, `47-1806.02`, `47-1806.03`, `47-1806.04`):
    - Confirmed TY2025 OBBBA decoupling (`$15,000 / $22,500 / $30,000` basic standard deduction under `§ 47-1801.04(3A)(A)(i)`, `Schedule S Calc G-1` `$2,000`/`$1,600` additional standard deduction, Schedule 1-A exclusion, taxable out-of-state muni bond interest on `Schedule I Calc A Line 7`, uncapped real estate taxes on `Calculation F`, and DC Child Tax Credit repeal).
    - Confirmed `4%..10.75%` 7-bracket schedule (`$0/$10k/$40k/$60k/$250k/$500k/$1M`), `100%` DC EITC (`§ 47-1806.04(f)` for TY2025) + Childless Worker Worksheet max `$649` (`7.65%` up to `$8,484`, `8.48%` phaseout `$23,288..$30,941`, `$11,950` investment income cap), `32%` Child & Dependent Care Credit (`Form 2441 Line 9c`), repealed `$3,000` general pension exclusion (`§ 47-1803.02(a)(2)(N)(i)` pre-2015 only), and DC Tax Table `<= $100,000` vs `Calculation I` `> $100,000` (`-$1` offset in printed `$60,000–$99,999` band confirmed across `800` rows).
    - **Bugs caught & fixed:** Corrected `D.C. Code § 47-1806.03(a)(10)` -> **`D.C. Code § 47-1806.03(a)(11)`** in both `crates/t4a-states-2025/params/dc.toml` and this spec (`(a)(10)` was the prior 2016–2021 6-bracket schedule); corrected `us.f1040.l27` -> **`us.f1040.l27a`**; added `§ 47-1803.03(b-4)` codification note; and explicitly documented Check 3/6/8 readiness requiring `dc.has_full_year_health_coverage` to be optional and default to `true` when `Value::Unset` (triggering `Unsupported` only on `Value::Bool(false)`).
  - Verified all 6 `dc` fixtures (`fixtures/states/2025/dc/*.toml`) for federal-only `t4a check` parity (`6/6` passed with `0` mismatches) and hand-verified every DC line calculation.
  - Confirmed `crates/t4a-states-2025/params/dc.toml` passes `tomllib` parse and `formal/z3/verify_brackets.py` (`0` failures).

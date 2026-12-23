# Form 1040ME: Maine Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f1040me` (supported by `sch1a` Schedule 1A, `sch1s` Schedule 1S, `sch2` Schedule 2, and `scha` Schedule A) |
| Sources | `memrs.f1040me.2025`, `memrs.i1040me.2025`, `memrs.sch1a.2025`, `memrs.sch1s.2025`, `memrs.sch2.2025`, `memrs.scha.2025`, `memrs.ratesched.2025`, `memrs.taxtables.2025`, `memrs.std_ded_phaseout.2025`, `memrs.pers_exempt_phaseout.2025`, `memrs.dep_tax_cr.2025`, `memrs.eitc.2025`, `me-leg.mrs36-5111.2025`, `me-leg.mrs36-5122.2025`, `me-leg.mrs36-5124c.2025`, `me-leg.mrs36-5126a.2025`, `me-leg.mrs36-5219s.2025`, `me-leg.mrs36-5219ss.2025` |
| Author | Antigravity (W4b-Stage-A-ME-MT-NE-Spec-Author), 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (W4b-Stage-B-ME-MT-NE-Verifier) against cached Maine Revenue Services 2025 forms, instructions, worksheets, and 36 M.R.S. statutes |
| Scope | Full-year Maine resident monetary core on Form 1040ME (Tier 1): federal AGI starting point (`us.f1040.l11a`), Schedule 1A addition modifications (non-Maine municipal bond interest), Schedule 1S subtraction modifications (U.S. government bond interest, state income tax refund, 100% taxable Social Security and railroad retirement benefits, and the TY2025 `$48,216` Pension Income Deduction Worksheet with Social Security offset and FAGI phaseout), Maine standard deduction (`$15,000` / `$30,000` / `$22,500` + age 65+/blind `$2,000`/`$1,600`) or Schedule 2 itemized deductions (`$36,300` non-medical cap + uncapped medical) with Maine AGI phaseout, `$5,150` personal exemption with Maine AGI phaseout, TY2025 `5.8% / 6.75% / 7.15%` progressive tax brackets (`Line 20`), refundable Dependent Exemption Tax Credit (`$305` age 6+, `$610` under age 6, phased out `$20` per `$500` over threshold), refundable Maine Earned Income Tax Credit (`25%` with qualifying child, `50%` without qualifying child), Maine W-2/1099/1099ME withholding (`Line 25a`), estimated payments (`Line 25b`), use tax (`Line 30`, default `$0`), and refund / balance due (`Lines 28–35`). Explicitly unsupported (must emit `Unsupported` diagnostic): part-year, nonresident, or safe harbor resident (`Schedule NR` / `Schedule NRH`), credit for income tax paid to other jurisdictions (`Schedule A, Line 14`), complex Schedule 1A/1S modifications (MainePERS pick-up/contributions, bonus depreciation/§ 179 addback or recapture, OBBBA domestic R&E addback, NOL adjustments, enrolled tribal member `Schedule ETM`, 529 deduction, cannabis 280E, timberlands, pass-through financial institution), Schedule A Child Care / Adult Dependent Care / Student Loan / Historic / Dirigo / business credits (`Lines 2–3, 5–8, 10–20`), Property Tax Fairness Credit / Sales Tax Fairness Credit (`Schedule PTFC/STFC`, `Lines 25d–25e`), real estate withholding (`Form REW-1-1040`), Form 2210ME underpayment penalty (`Line 32`), and Schedule CP contributions (`Line 31`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `me.taxpayer.name.first` | String | Taxpayer first name | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.name.middle_initial` | String | Taxpayer middle initial | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.name.last` | String | Taxpayer last name | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.ssn` | String | Taxpayer SSN | `memrs.f1040me.2025` p.1 |
| `me.spouse.name.first` | String | Spouse first name (if joint/separate) | `memrs.f1040me.2025` p.1 |
| `me.spouse.name.last` | String | Spouse last name | `memrs.f1040me.2025` p.1 |
| `me.spouse.ssn` | String | Spouse SSN | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.street` | String | Mailing street address | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.city` | String | City or town | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.state` | String | State | `memrs.f1040me.2025` p.1 |
| `me.taxpayer.zip` | String | ZIP code | `memrs.f1040me.2025` p.1 |
| `me.refund.direct_deposit.*` | String / Enum | Bank routing (`Line 34c`), account (`Line 34d`), account type (`Line 34e`) | `memrs.f1040me.2025` p.3 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (Maine filing status matches federal) | `memrs.i1040me.2025` p.3, Lines 3–7 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 65+ if born before `1961-01-02`) | `memrs.f1040me.2025` p.1 Line 12a |
| `us.spouse.dob` | Date | Spouse date of birth (age 65+ if born before `1961-01-02`) | `memrs.f1040me.2025` p.1 Line 12c |
| `us.taxpayer.is_blind` | Boolean | Taxpayer legally blind (`Line 12b`) | `memrs.f1040me.2025` p.1 Line 12b |
| `us.spouse.is_blind` | Boolean | Spouse legally blind (`Line 12d`) | `memrs.f1040me.2025` p.1 Line 12d |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Taxpayer can be claimed as a dependent on another's return | `memrs.i1040me.2025` p.4 Line 13 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Spouse can be claimed as a dependent on another's return | `memrs.i1040me.2025` p.4 Line 13 |
| `us.taxpayer.is_dual_status` | Boolean | Dual-status / nonresident alien filer (triggers federal `Unsupported` and mandatory Maine itemizing if applicable; NRA Boxes 11/11a are outside Tier 1) | `memrs.i1040me.2025` p.4 Line 17 |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes deductions | `memrs.sch2.2025` p.2 Line 7 |
| `us.spouse.mfs_no_income_not_dependent` | Boolean | MFS spouse had no gross income and cannot be claimed as dependent (allows spouse exemption / age-blind boxes) | `memrs.i1040me.2025` p.4 Lines 12c–12d, 13 |
| `us.dependents.ctc_count` | Integer | Qualifying children under age 17 (subset of `13a`) | `memrs.dep_tax_cr.2025` p.2 |
| `us.dependents.odc_count` | Integer | Other dependents eligible for federal credit for other dependents (`IRC § 24`) | `memrs.dep_tax_cr.2025` p.2 |
| `us.person.<n>.dob` | Date | Dependent birth date (used to determine `< 6` vs `>= 6` at year-end for `$610` vs `$305` credit) | `memrs.dep_tax_cr.2025` p.1 Lines 1–4 |
| `us.f1040.l4b` | Money | Taxable IRA distributions (combined with `l5b` for eligible non-military pension income) | `memrs.sch1s.2025` p.2 Line P1 |
| `us.f1040.l5b` | Money | Taxable pensions and annuities | `memrs.sch1s.2025` p.2 Line P1 |
| `us.f1040.l6a` | Money | Total Social Security benefits received (taxable or not; offsets `$48,216` pension cap) | `memrs.sch1s.2025` p.2 Line P3 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits included in federal AGI | `memrs.sch1s.2025` p.1 Line 3 |
| `us.f1040.l11a` / `us.f1040.l11b` | Money | Federal Adjusted Gross Income | `memrs.i1040me.2025` p.4 Line 14 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (`EIC`) | `memrs.eitc.2025` p.1 Line 1 |
| `us.eic.n_children` | Integer | Number of qualifying children for federal EIC (`> 0` -> 25%, `0` -> 50%) | `memrs.eitc.2025` p.1 Lines 2–3 |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemized on federal Schedule A (`Line 17a`) | `memrs.f1040me.2025` p.1 Line 17a |
| `us.scha.l4` | Money | Federal Schedule A Line 4 medical and dental expenses | `memrs.sch2.2025` p.1 Line 2d |
| `us.scha.l5b` | Money | Federal Schedule A Line 5b state/local real estate taxes | `memrs.sch2.2025` p.1 Line 3b |
| `us.scha.l5c` | Money | Federal Schedule A Line 5c personal property taxes | `memrs.sch2.2025` p.1 Line 3c |
| `us.scha.l5e` | Money | Federal Schedule A Line 5e SALT deduction | `memrs.sch2.2025` p.1 Line 2a |
| `us.scha.l17` | Money | Federal Schedule A Line 17 total itemized deductions | `memrs.sch2.2025` p.1 Line 1 |
| `us.sch1.l1` | Money | Taxable state/local income tax refund included in federal AGI | `memrs.sch1s.2025` p.1 Line 2 |

### Source Document Facts (W-2, 1099, and SSA-1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `.box17` | String / Money | State postal code (`"ME"`) and Maine income tax withheld | `memrs.f1040me.2025` p.2 Line 25a |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `memrs.sch1s.2025` p.1 Line 1 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `memrs.sch1s.2025` p.1 Line 1 |
| `us.1099-r.*` | Money / String | Retirement distributions (`box2a`, `box7` distribution code, `box15` == `"ME"`, `box14` ME withholding) | `memrs.sch1s.2025` p.2; `memrs.i1040me.2025` p.7 |
| `us.1099-*` / `us.w2g.*` | String / Money | Maine withholding (`STATE_1099_WITHHOLDING_DEPS`: `1099-int` `box17`/`box15`, `1099-div` `box16`/`box14`, `1099-misc` `box16`/`box17`, `1099-nec` `box5`/`box6`, `1099-oid` `box14`/`box12`, `1099-k` `box8`/`box6`, `w2g` `box15`/`box13`) where state == `"ME"` | `memrs.f1040me.2025` p.2 Line 25a |
| `us.ssa-1099.*.box5` / `us.rrb-1099.*.box5` | Money | Gross Social Security & Tier 1 RRB benefits received (`us.ssa1099.benefits` + `us.rrb-1099.*.box5`, feeding `us.f1040.l6a`/`l6b`) | `memrs.sch1s.2025` p.2 Line P3 |

### Maine State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `me.residency` | Choice | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `memrs.i1040me.2025` p.3 |
| `me.estimated_payments` | Money | 2025 Maine estimated payments, 2024 credit carried forward, extension payments (`Line 25b`; default `$0`) | `register_tier1_resident_interview`; `memrs.f1040me.2025` p.2 Line 25b |
| `me.other_state_credit_claimed` | Boolean | Claiming credit for tax paid to another jurisdiction (`Schedule A, Line 14`) | `register_tier1_resident_interview`; `memrs.scha.2025` p.1 Line 14 |
| `me.muni_interest_non_me` | Money | Interest from non-Maine state and municipal bonds (`Schedule 1A, Line 1`; default `$0`) | `memrs.sch1a.2025` p.1 Line 1 |
| `me.pension_deduction.spouse_eligible_pension` | Money | Spouse's separately earned eligible non-military pension (for MFJ Spouse column on `Schedule 1S` Worksheet) | `memrs.sch1s.2025` p.2 |
| `me.pension_deduction.military_retirement` | Money | Eligible U.S. military retirement pay included in FAGI (`Line P9`; 100% exempt; triggers `Unsupported` if non-zero unless modeled) | `memrs.sch1s.2025` p.2 Line P9 |
| `me.use_tax` | Money | Maine sales/use tax due (`Line 30`; default `$0`) | `memrs.f1040me.2025` p.2 Line 30 |
| `me.refund.apply_to_estimated_tax` | Money | Overpayment applied to 2026 estimated tax (`Line 34a`; default `$0`) | `memrs.f1040me.2025` p.2 Line 34a |
| `me.unsupported.*` | Any | Escape-hatch marker for out-of-scope Maine modifications/credits/PTFC/Schedule NR | Engine boundary convention |

## Lines

All dollar amounts on Form 1040ME and its schedules are rounded to the nearest whole dollar (`< $0.50` down, `>= $0.50` up; `memrs.i1040me.2025` p.3).

### Form 1040ME Schedule 1A & Schedule 1S: Income Modifications

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `me.sch1a.l1` | Non-Maine municipal & state bond interest | `me.muni_interest_non_me` (default `$0`) | whole dollars | `memrs.sch1a.2025` p.1 Line 1; `36 M.R.S. § 5122(1)(A)` |
| `me.sch1a.l11` | Total Additions | `me.sch1a.l1` (`Lines 2–10` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `memrs.sch1a.2025` p.1 Line 11 |
| `me.sch1s.l1` | U.S. Government Bond interest | $\sum \text{us.1099-int.*.box3} + \sum \text{us.1099-oid.*.box8}$ | whole dollars | `memrs.sch1s.2025` p.1 Line 1; `36 M.R.S. § 5122(2)(A)` |
| `me.sch1s.l2` | State income tax refund | `us.sch1.l1` | whole dollars | `memrs.sch1s.2025` p.1 Line 2; `36 M.R.S. § 5122(2)(F)` |
| `me.sch1s.l3` | Social Security & RRB included in FAGI | `us.f1040.l6b` | whole dollars | `memrs.sch1s.2025` p.1 Line 3; `36 M.R.S. § 5122(2)(C)` |
| `me.sch1s.ws.pension.p1` | Eligible non-military pension income | Eligible 1099-R/IRA/pension income included in `us.f1040.l4b + l5b` (excludes early distributions before age 55 not part of substantially equal periodic payments, Form 4972 lump sums, Roth conversions; per-spouse on MFJ) | whole dollars | `memrs.sch1s.2025` p.2 Line P1; `memrs.i1040me.2025` p.7 |
| `me.sch1s.ws.pension.p2` | Maximum allowable deduction | `$48,216` per eligible spouse | whole dollars | `memrs.sch1s.2025` p.2 Line P2; `36 M.R.S. § 5122(2)(M-2)` |
| `me.sch1s.ws.pension.p3` | Total SS & RRB received (taxable or not) | `us.f1040.l6a` (per spouse if split; total on single/primary if unsplit) | whole dollars | `memrs.sch1s.2025` p.2 Line P3 |
| `me.sch1s.ws.pension.p4` | Remaining cap after SS offset | `max(0, p2 - p3)` | whole dollars | `memrs.sch1s.2025` p.2 Line P4 |
| `me.sch1s.ws.pension.p5` | Pre-phaseout non-military deduction | `min(p1, p4)` | whole dollars | `memrs.sch1s.2025` p.2 Line P5 |
| `me.sch1s.ws.pension.p6` | Pension phaseout ratio | `0` if `me.f1040me.l14 <= thresh`; else `min(1, round_4_decimals((l14 - thresh) / range))`, where `thresh = $125k/$187.5k/$250k` (`single|mfs`/`hoh`/`mfj|qss`) and `range = $100k` (`$50k` MFS) | 4 decimals | `memrs.sch1s.2025` p.2 Phaseout Worksheet; `memrs.i1040me.2025` p.2 |
| `me.sch1s.ws.pension.p8` | Phased-out non-military deduction | `p5 - round_dollars(p5 * p6)` | whole dollars | `memrs.sch1s.2025` p.2 Lines P7–P8 |
| `me.sch1s.ws.pension.p9` | Eligible military retirement pay | `me.pension_deduction.military_retirement` (default `$0`) | whole dollars | `memrs.sch1s.2025` p.2 Line P9 |
| `me.sch1s.l4` | Pension income deduction | `p8.taxpayer + p8.spouse + p9` | whole dollars | `memrs.sch1s.2025` p.1 Line 4, p.2 Line P10 |
| `me.sch1s.l27` | Total Subtractions | `l1 + l2 + l3 + l4` (`Lines 5–26` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `memrs.sch1s.2025` p.2 Line 27 |

### Form 1040ME Schedule 2 & Schedule A: Itemized Deductions and Credits

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `me.sch2.l1` | Federal Schedule A total | `us.scha.l17` if federal Schedule A used, else `$0` | whole dollars | `memrs.sch2.2025` p.1 Line 1 |
| `me.sch2.l2f` | Total itemized subtractions | `us.scha.l5e` (`2a`) + `us.scha.l4` (`2d`) (Tier 1 assumes `2b=2c=2e=$0`) | whole dollars | `memrs.sch2.2025` p.1 Lines 2a–2f |
| `me.sch2.l3e` | Total itemized additions | `us.scha.l5b` (`3b`) + `us.scha.l5c` (`3c`) (Tier 1 assumes `3a=3d=$0`) | whole dollars | `memrs.sch2.2025` p.1 Lines 3a–3e |
| `me.sch2.l4` | Non-medical Maine itemized deductions | `max(0, l1 - l2f + l3e)` | whole dollars | `memrs.sch2.2025` p.1 Line 4 |
| `me.sch2.l6` | Capped non-medical itemized deductions | `min(l4, $36,300)` | whole dollars | `memrs.sch2.2025` p.1 Lines 5–6 |
| `me.sch2.l7` | Total Maine itemized deductions (pre-phaseout) | `l6 + us.scha.l4` | whole dollars | `memrs.sch2.2025` p.1 Line 7 |
| `me.scha.l1` | Refundable Dependent Exemption Tax Credit | `max(0, (n_6_plus * $305 + n_under_6 * $610) - ceil_500_steps(me.f1040me.l16, thresh) * $20)` where `thresh = $100k/$125k/$150k/$75k` (`single`/`hoh`/`mfj|qss`/`mfs`) and `step = $500` | whole dollars | `memrs.dep_tax_cr.2025` pp.1–2; `memrs.scha.2025` p.1 Line 1; `36 M.R.S. § 5219-SS` |
| `me.scha.l4` | Refundable Earned Income Tax Credit | `round_dollars(us.f1040.l27a * (25% if us.eic.n_children > 0 else 50%))` | whole dollars | `memrs.eitc.2025` p.1; `memrs.scha.2025` p.1 Line 4; `36 M.R.S. § 5219-S` |
| `me.scha.l9` | Total Refundable Credits | `me.scha.l1 + me.scha.l4` (`Lines 2–3, 5–8` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `memrs.scha.2025` p.1 Line 9 |
| `me.scha.l23` | Allowable Nonrefundable Credits | `$0` in Tier 1 (`Unsupported` if `me.other_state_credit_claimed` or `Lines 10–20 > 0`) | whole dollars | `memrs.scha.2025` p.2 Lines 21–23 |

### Form 1040ME: Main Return (`Lines 12–35`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `me.f1040me.l12a` | Taxpayer 65 or over | `us.taxpayer.dob < 1961-01-02` | boolean | `memrs.f1040me.2025` p.1 Line 12a |
| `me.f1040me.l12b` | Taxpayer blind | `us.taxpayer.is_blind` | boolean | `memrs.f1040me.2025` p.1 Line 12b |
| `me.f1040me.l12c` | Spouse 65 or over | `us.filing_status == mfj` and `us.spouse.dob < 1961-01-02` (or MFS with spouse exemption) | boolean | `memrs.f1040me.2025` p.1 Line 12c |
| `me.f1040me.l12d` | Spouse blind | `us.filing_status == mfj` and `us.spouse.is_blind` (or MFS with spouse exemption) | boolean | `memrs.f1040me.2025` p.1 Line 12d |
| `me.f1040me.l13` | Total number of exemptions | `1` (`single`/`hoh`/`qss`/`mfs`) if not claimed as dependent else `0` (MFS `2` if claiming spouse exemption); `mfj`: `(0 if tp_dep else 1) + (0 if sp_dep else 1)` | integer | `memrs.i1040me.2025` p.4 Line 13 |
| `me.f1040me.l13a` | Qualifying children and dependents | `us.dependents.ctc_count + us.dependents.odc_count` | integer | `memrs.i1040me.2025` p.4 Line 13a |
| `me.f1040me.l14` | Federal adjusted gross income | `us.f1040.l11a` (equals `us.f1040.l11b`) | whole dollars | `memrs.f1040me.2025` p.1 Line 14; `memrs.i1040me.2025` p.4 |
| `me.f1040me.l15a` | Income addition modifications | `me.sch1a.l11` | whole dollars | `memrs.f1040me.2025` p.1 Line 15a |
| `me.f1040me.l15b` | Income subtraction modifications | `me.sch1s.l27` | whole dollars | `memrs.f1040me.2025` p.1 Line 15b |
| `me.f1040me.l16` | Maine adjusted gross income (MAGI) | `me.f1040me.l14 + me.f1040me.l15a - me.f1040me.l15b` | whole dollars | `memrs.f1040me.2025` p.1 Line 16 |
| `me.f1040me.l17` | Deduction (Standard or Itemized, post-phaseout) | `pre = me.sch2.l7` if (`us.f1040.itemizes` and `me.sch2.l7 >= std_chart`) or `us.taxpayer.is_dual_status` else `std_chart`; apply Worksheet for Standard/Itemized Deductions phaseout if `l16 > $100k/$150k/$200,050` (`single|mfs`/`hoh`/`mfj|qss`) over range `$75k/$112.5k/$150k` (`4`-decimal ratio) | whole dollars | `memrs.f1040me.2025` p.1 Line 17; `memrs.i1040me.2025` p.4; `36 M.R.S. §§ 5124-C, 5125` |
| `me.f1040me.l18` | Exemption (post-phaseout) | `pre = l13 * $5,150`; apply Personal Exemption Phaseout Worksheet if `l16 > $333,450/$366,750/$400,100/$200,050` (`single`/`hoh`/`mfj|qss`/`mfs`) over range `$125k` (`$62.5k` MFS) (`4`-decimal ratio) | whole dollars | `memrs.f1040me.2025` p.2 Line 18; `memrs.i1040me.2025` p.5; `36 M.R.S. § 5126-A` |
| `me.f1040me.l19` | Maine taxable income | `max(0, me.f1040me.l16 - me.f1040me.l17 - me.f1040me.l18)` | whole dollars | `memrs.f1040me.2025` p.2 Line 19 |
| `me.f1040me.l20` | Maine income tax | `round_dollars(eval_brackets(me.f1040me.l19, tax_brackets[us.filing_status]))` (`5.8% / 6.75% / 7.15%`; see Edge Case 3 for Tax Table vs Rate Schedule) | whole dollars | `memrs.f1040me.2025` p.2 Line 20; `memrs.ratesched.2025` p.1; `36 M.R.S. § 5111` |
| `me.f1040me.l20a` | Tax credit recapture amounts | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `memrs.f1040me.2025` p.2 Line 20a |
| `me.f1040me.l21` | Nonresident credit | `$0` for full-year residents (`Schedule NR` / `NRH` out of Tier 1 scope) | whole dollars | `memrs.f1040me.2025` p.2 Line 21 |
| `me.f1040me.l22` | Total tax | `l20 + l20a - l21` | whole dollars | `memrs.f1040me.2025` p.2 Line 22 |
| `me.f1040me.l23` | Nonrefundable tax credits | `me.scha.l23` | whole dollars | `memrs.f1040me.2025` p.2 Line 23 |
| `me.f1040me.l24` | Net tax | `max(0, l22 - l23)` (`l22 - l23` floored at 0 for residents per Line 29 note) | whole dollars | `memrs.f1040me.2025` p.2 Line 24 |
| `me.f1040me.l25a` | Maine income tax withheld | $\sum \text{W-2 Box 17} + \sum \text{1099/W-2G state withholding}$ where state == `"ME"` | whole dollars | `memrs.f1040me.2025` p.2 Line 25a |
| `me.f1040me.l25b` | 2025 estimated payments & extensions | `me.estimated_payments` (default `$0`) | whole dollars | `memrs.f1040me.2025` p.2 Line 25b |
| `me.f1040me.l25c` | Refundable tax credits | `me.scha.l9` | whole dollars | `memrs.f1040me.2025` p.2 Line 25c |
| `me.f1040me.l25d` | Property Tax Fairness Credit | `$0` in Tier 1 (`Unsupported` if Schedule PTFC claimed) | whole dollars | `memrs.f1040me.2025` p.2 Line 25d |
| `me.f1040me.l25e` | Sales Tax Fairness Credit | `$0` in Tier 1 (`Unsupported` if Schedule STFC claimed) | whole dollars | `memrs.f1040me.2025` p.2 Line 25e |
| `me.f1040me.l25f` | Total payments | `l25a + l25b + l25c + l25d + l25e` | whole dollars | `memrs.f1040me.2025` p.2 Line 25f |
| `me.f1040me.l27` | Net payments (after amended Line 26) | `l25f` (`l26 = $0` on original return) | whole dollars | `memrs.f1040me.2025` p.2 Line 27 |
| `me.f1040me.l28` | Income tax overpaid | `max(0, l27 - l24)` | whole dollars | `memrs.f1040me.2025` p.2 Line 28 |
| `me.f1040me.l29` | Income tax underpaid | `max(0, l24 - l27)` | whole dollars | `memrs.f1040me.2025` p.2 Line 29 |
| `me.f1040me.l30` | Use tax (sales tax) | `me.use_tax` (default `$0`) | whole dollars | `memrs.f1040me.2025` p.2 Line 30 |
| `me.f1040me.l33` | Net overpayment | `max(0, l28 - (l30 + l30a + l31 + l32))` | whole dollars | `memrs.f1040me.2025` p.2 Line 33 |
| `me.f1040me.l34a` | Credited to 2026 estimated tax | `min(l33, max(0, me.refund.apply_to_estimated_tax))` | whole dollars | `memrs.f1040me.2025` p.2 Line 34a |
| `me.f1040me.l34b` | Refund | `max(0, l33 - l34a)` (refunds `< $1` not issued) | whole dollars | `memrs.f1040me.2025` p.2 Line 34b; `memrs.i1040me.2025` p.5 |
| `me.f1040me.l35` | Total amount due | `l29 + max(0, (l30 + l30a + l31 + l32) - l28)` (balance `< $1` need not be paid) | whole dollars | `memrs.f1040me.2025` p.3 Line 35; `memrs.i1040me.2025` p.5 |
| `me.summary.agi` | Summary AGI | `me.f1040me.l16` | whole dollars | `memrs.f1040me.2025` p.1 Line 16 |
| `me.summary.total_tax` | Summary total tax | `me.f1040me.l24 + me.f1040me.l30` | whole dollars | `memrs.f1040me.2025` p.2 Lines 24, 30 |
| `me.summary.refund_or_owed` | Summary refund (+) or owed (-) | `me.f1040me.l27 - (me.f1040me.l24 + me.f1040me.l30)` | whole dollars | `memrs.f1040me.2025` pp.2–3 Lines 28–35 |
| `me.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year (`me.residency`), `me.other_state_credit_claimed`, `me.unsupported.*`, and out-of-scope Schedule 1A/1S/A/PTFC items | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **Residency gate (`me.residency`)**: Form 1040ME resident path applies ONLY when `me.residency == "full_year_resident"`. If `"part_year_resident"`, `"nonresident"`, or missing/unrecognized, emit `Unsupported` on `["me.residency"]` (`memrs.i1040me.2025` p.3).
2. **Other-state tax credit (`me.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["me.other_state_credit_claimed"]` (`memrs.scha.2025` p.1 Line 14).
3. **Tax Rate Schedule vs. Tax Table (`memrs.i1040me.2025` p.13; `memrs.ratesched.2025` p.1; `memrs.taxtables.2025` pp.1–5)**:
   - Form 1040ME Line 20 instructs taxpayers to find tax in the Tax Table (which evaluates `$100` intervals at the interval midpoint using the printed cumulative base amounts `$1,554` / `$4,028` / `$2,332` / `$6,041` / `$3,109` / `$8,057`) OR compute tax using the Tax Rate Schedules.
   - To guarantee strict monotonicity and zero discontinuities across `$0..$1B` in Z3 (`formal/z3/verify_brackets.py`), `crates/t4a-states-2025/params/me.toml` defines `[tax_brackets]` using exact marginal brackets `{ over = "...", rate = "..." }` (`5.8% / 6.75% / 7.15%`), evaluated by `t4a_states_common::tax::eval_brackets` and rounded to whole dollars (`Money::round_dollars`).
4. **Maine Standard Deduction & Age/Blind Chart (`memrs.i1040me.2025` p.4; `memrs.ratesched.2025` p.1)**:
   - Base amounts: `$15,000` (Single/MFS), `$22,500` (HoH), `$30,000` (MFJ/QSS).
   - Additional per checked box on Lines 12a–12d: `$2,000` (Single/HoH) or `$1,600` (MFJ/MFS/QSS). (Note: unlike federal Form 1040, Maine does NOT apply the federal dependent standard deduction limitation; Line 17 uses the full chart amount subject to MAGI phaseout.)
   - **MFS itemizing parity (`memrs.sch2.2025` p.2 Line 7)**: If MFS and spouse itemizes (`us.spouse.itemizes_separate`), taxpayer must itemize (cannot take standard deduction).
   - **MAGI Phaseout (`memrs.i1040me.2025` p.4)**: Above `$100,000` (Single/MFS), `$150,000` (HoH), or `$200,050` (MFJ/QSS), deduction is reduced linearly over `$75,000` / `$112,500` / `$150,000` using a 4-decimal ratio (`round_4_decimals(excess / range)`, capped at `1.0000`).
5. **Maine Personal Exemption & Phaseout (`memrs.i1040me.2025` pp.4–5; `memrs.ratesched.2025` p.1)**:
   - `$5,150` per allowable personal exemption on Line 13 (zero if taxpayer can be claimed as a dependent on another's return).
   - Phased out linearly above `$333,450` (Single), `$366,750` (HoH), `$400,100` (MFJ/QSS), or `$200,050` (MFS) over `$125,000` (`$62,500` MFS) using a 4-decimal ratio.
6. **TY2025 Maine Pension Income Deduction (`memrs.i1040me.2025` pp.2, 7; `memrs.sch1s.2025` p.2)**:
   - Maximum non-military pension deduction for TY2025 is **`$48,216`** per eligible spouse (increased from `$45,864` in TY2024), reduced dollar-for-dollar by total Social Security and Railroad Retirement benefits received (`whether taxable or not`, `us.f1040.l6a`).
   - New for TY2025 (`L.D. 210, P.L. 2025, c. 388, Pt. H`): non-military pension deduction is phased out above **Federal AGI (`Line 14`)** of `$125,000` (Single/MFS), `$187,500` (HoH), or `$250,000` (MFJ/QSS) over `$100,000` (`$50,000` MFS).
   - Also new for TY2025 (`L.D. 68`): distributions from an employee retirement plan received **before age 55** that are not part of a series of substantially equal periodic payments are **excluded** from eligible pension income (regardless of whether subject to the 10% federal penalty).
   - U.S. military retirement pay (`Line P9`) is 100% exempt (not subject to the `$48,216` cap or phaseout).
7. **TY2025 Dependent Exemption Tax Credit (`memrs.dep_tax_cr.2025` pp.1–2; `36 M.R.S. § 5219-SS`)**:
   - Refundable for full-year Maine residents (`Schedule A, Line 1` -> `Line 25c`).
   - **`$305`** per qualifying child/dependent age 6 or older at any time during 2025; **`$610`** per qualifying child/dependent under age 6 at the end of 2025 (`us.person.<n>.dob` >= `2020-01-02` for under age 6, or < 6 on Dec 31, 2025).
   - Reduced by `$20` per `$500` (or fraction thereof, rounded up) of MAGI (`Line 16`) exceeding `$100,000` (Single), `$125,000` (HoH), `$150,000` (MFJ/QSS), or `$75,000` (MFS).
8. **Maine EITC (`memrs.eitc.2025` p.1; `36 M.R.S. § 5219-S`)**:
   - Refundable for full-year Maine residents (`Schedule A, Line 4` -> `Line 25c`): **`25%`** of federal EIC (`us.f1040.l27a`) if taxpayer had at least 1 qualifying child for federal EIC (`us.eic.n_children > 0`), or **`50%`** if taxpayer had no qualifying child.
   - Maine's age 18–24 childless / ITIN pro forma EIC extension (when `us.f1040.l27a == $0` due solely to age < 25 or ITIN) emits `Unsupported` if claimed without federal EIC in Tier 1.
9. **OBBBA Federal Nonconformity (`memrs.i1040me.2025` pp.1, 6)**:
   - Maine conforms to the IRC as of December 31, 2024 (with specific Governor directives). Federal Schedule 1-A deductions (`us.f1040.l13b`: senior enhanced deduction, tips, overtime, car loan interest) and QBI (`us.f1040.l13a`) are below Federal AGI (`Line 11a`), so they automatically do not enter Form 1040ME Line 14. Any taxpayer claiming OBBBA domestic R&E addback on `Schedule 1A, Line 10` triggers `Unsupported`.

## Worked examples (become tests)

All 6 Tier 1 scenarios in `fixtures/states/2025/me/` are hand-derived from the rules above and cross-checked on federal-only copies with `t4a check`:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `me-single-w2.toml` | Single W-2 | Single, W-2 `$60,000`, ME wh `$2,500` | `l14 = 60000`, `l17 = 15000`, `l18 = 5150`, `l19 = 39850`, `l20 = 2435`, `l25a = 2500`, `l28 = 65`, `l34b = 65` |
| `me-mfj-dependents.toml` | MFJ + 2 dependents (ages 10 & 4) | MFJ, W-2s `$70,000` + `$40,000`, ME wh `$4,000`, 1 child >= 6 (`$305`), 1 child < 6 (`$610`) | `l14 = 110000`, `l17 = 30000`, `l18 = 10300`, `l19 = 69700`, `l20 = 4196`, `scha.l1 = 915`, `l25c = 915`, `l25f = 4915`, `l28 = 719`, `l34b = 719` |
| `me-senior-pension-ss.toml` | Single senior + pension + SS | Age 67, 1099-R `$55,000` (ME wh `$800`), int `$2,000`, SSA `$18,000` (taxable `$15,300`) | `l14 = 72300`, `sch1s.l3 = 15300`, `sch1s.l4 = 30216` (`48216 - 18000`), `l16 = 26784`, `l17 = 17000`, `l18 = 5150`, `l19 = 4634`, `l20 = 269`, `l28 = 531`, `l34b = 531` |
| `me-investor-treasury-cg.toml` | Single investor + Treasury + LTCG | W-2 `$50,000` (ME wh `$2,200`), bank int `$1,000`, US Treasury int `$4,000`, LTCG `$15,000` | `l14 = 70000`, `sch1s.l1 = 4000`, `l16 = 66000`, `l17 = 15000`, `l18 = 5150`, `l19 = 45850`, `l20 = 2840`, `l29 = 640`, `l35 = 640` |
| `me-high-earner-phaseout.toml` | High earner std ded phaseout | Single, W-2 `$160,000`, ME wh `$9,000` | `l16 = 160000`, `l17 = 3000` (`80%` phaseout of `$15,000`), `l18 = 5150`, `l19 = 151850`, `l20 = 10349`, `l29 = 1349`, `l35 = 1349` |
| `me-part-year-unsupported.toml` | Part-year boundary | `me.residency = "part_year_resident"` | Emits `Unsupported` on `me.residency` (`Schedule NR` out of Tier 1 scope) |

## Changes from prior year

- **TY2025 Pension Income Deduction (`memrs.i1040me.2025` pp.2, 7; `memrs.sch1s.2025` p.2)**: Maximum non-military pension deduction indexed to **`$48,216`** (up from `$45,864` in TY2024), newly subject to FAGI phaseout above `$125,000` / `$187,500` / `$250,000` (`L.D. 210`), and pre-age-55 non-periodic retirement distributions excluded (`L.D. 68`).
- **TY2025 Dependent Exemption Tax Credit (`memrs.dep_tax_cr.2025` p.1; `memrs.i1040me.2025` p.2)**: Indexed to **`$305`** (age 6+) and doubled to **`$610`** for qualifying dependents under age 6 (`L.D. 210`), with phaseout tightened to `$20` per `$500` above `$100,000` / `$125,000` / `$150,000` / `$75,000`.
- **TY2025 Indexed Brackets, Exemptions, & Standard Deduction (`memrs.ratesched.2025` p.1; `memrs.i1040me.2025` pp.4–5)**: Brackets indexed to `$26,800 / $63,450` (Single/MFS), `$40,200 / $95,150` (HoH), `$53,600 / $126,900` (MFJ/QSS); personal exemption indexed to **`$5,150`**; base standard deduction `$15,000` / `$22,500` / `$30,000`.

## Open questions

- None for Tier 1 full-year resident scope (`memrs.f1040me.2025`, `memrs.i1040me.2025`, `memrs.sch1s.2025`, `memrs.dep_tax_cr.2025`, `memrs.eitc.2025`).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness)**: Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `me.residency = "full_year_resident"` defaults all optional Maine facts (`me.estimated_payments`, `me.other_state_credit_claimed`, `me.muni_interest_non_me`, `me.pension_deduction.*`, `me.use_tax`, `me.refund.apply_to_estimated_tax`) to `$0` / `false`, producing `me.summary.total_tax = $0` and zero `Error` or `Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness)**: Exact piecewise evaluation of `5.8% / 6.75% / 7.15%` brackets in `crates/t4a-states-2025/params/me.toml` is formally verified monotonically non-decreasing across `$0..$1B` by `formal/z3/verify_brackets.py`. Note: standard deduction and personal exemption linear phaseouts (`4`-decimal ratio) gradually reduce deductions as MAGI rises, which only reinforces tax monotonicity with respect to income.
- **Check 8 (`me.scope` export refusal readiness)**: `me.scope` reads `me.residency` (non-`full_year_resident`), `me.other_state_credit_claimed`, `me.unsupported.*`, and out-of-scope Schedule 1A/1S/A/PTFC claims, emitting `Severity::Unsupported` so `export_pdf` cleanly refuses unsupported returns.

## Verification Log

- **Stage B Verifier (2026-11-21):** Independently verified all 18 `research/sources/me-2025.toml` sources via `cargo xtask fetch-sources --filter me-2025.toml` against cached primary PDFs/HTMLs in `T4A_CACHE_DIR`.
- **Primary Source Cross-Check:** Verified TY2025 `5.8% / 6.75% / 7.15%` indexed brackets (`memrs.ratesched.2025`, `memrs.i1040me.2025` p.13), `$15,000 / $22,500 / $30,000` standard deduction + `$2,000 / $1,600` age/blind additions (`memrs.i1040me.2025` p.4), Schedule 2 `$36,300` non-medical cap + uncapped medical (`memrs.sch2.2025` p.1), standard/itemized deduction MAGI phaseout (`memrs.std_ded_phaseout.2025`), `$5,150` personal exemption and MAGI phaseout (`memrs.pers_exempt_phaseout.2025`), `$48,216` pension deduction with SS/RRB offset and FAGI phaseout (`memrs.sch1s.2025` p.2, `memrs.i1040me.2025` pp.2, 7–8), `$305 / $610` Dependent Exemption Tax Credit (`memrs.dep_tax_cr.2025` pp.1–2), and `25% / 50%` Maine EITC (`memrs.eitc.2025` p.1).
- **Engine Node & Fixture Parity:** Aligned `us.taxpayer.is_nonresident_alien` -> `us.taxpayer.is_dual_status`, added `us.spouse.mfs_no_income_not_dependent`, and clarified `STATE_1099_WITHHOLDING_DEPS` / `us.rrb-1099.*.box5` references against `crates/t4a-fed-2025/src/rules/`. Verified all 6 `fixtures/states/2025/me/*.toml` fixtures have quoted `[expected]` strings, pass federal-only `t4a check` (`6/6`), pass Python `Decimal` arithmetic cross-checks, and `crates/t4a-states-2025/params/me.toml` passes `formal/z3/verify_brackets.py`.

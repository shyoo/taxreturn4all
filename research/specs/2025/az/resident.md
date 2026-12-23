# Arizona Form 140: Resident Personal Income Tax Return — TY2025

| | |
|---|---|
| Form | `f140` (and `f140.charitable`, `f140.scha`) |
| Sources | `azdor.b140.2025`, `azdor.f140.2025`, `azdor.i140.2025`, `azleg.ars43_1011.2025`, `azleg.ars43_1041.2025`, `azleg.ars43_1022.2025` |
| Author | Worker W2a-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Worker W2a-B1 |
| Scope | Partially supported (Tier 1 full-year resident core): Federal AGI starting point, flat 2.5% tax rate, non-AZ municipal interest addition, 25% post-2011 net long-term capital gain subtraction, U.S. government obligation interest subtraction, federal/AZ public pension exclusion ($2,500/spouse) and uniformed services retirement subtraction, Social Security / Railroad Retirement subtraction, 529/ABLE subtractions, Age 65+ ($2,100) and Blind ($1,500) exemptions, Standard Deduction ($15,750 / $31,500 / $23,625) + 34% charitable standard deduction increase, Dependent Tax Credit ($100 / $25 with phaseout), Family Income Tax Credit, Increased Excise Tax Credit, AZ withholding and estimated/extension payments, and overpayment/tax due/refund. Unsupported (must emit `Unsupported` diagnostic): part-year resident (`Form 140PY`) and nonresident (`Form 140NR`), Small Business Income election (`Form 140-SBI`), AZ itemized deduction medical/credit adjustments (`Form 140 Schedule A`), non-tier-1 additions/subtractions (Lines 16–18, 25–27, 31–33, 36), Other Exemptions (Line 40) and Qualifying Parents/Grandparents (Line 41), Form 301 nonrefundable credits/recapture including Form 309 other-state credit (Lines 47, 51), Property Tax Credit (`Form 140PTC`, Line 57), refundable business credits (Line 58), MFS community property splitting, and Form 221 penalty (Line 76). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `az.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `azdor.i140.2025` pp.1, 5 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `azdor.i140.2025` pp.5–6 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 65+ if born before 1961-01-02) | `azdor.i140.2025` p.6 |
| `us.spouse.dob` | Date | Spouse date of birth (age 65+ if born before 1961-01-02) | `azdor.i140.2025` p.6 |
| `us.taxpayer.is_blind` | Boolean | Taxpayer visually impaired (`<= 20/200` or `<= 20°`) | `azdor.i140.2025` p.6 |
| `us.spouse.is_blind` | Boolean | Spouse visually impaired | `azdor.i140.2025` p.6 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Taxpayer claimed as dependent by another | `azdor.i140.2025` pp.6, 25 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Spouse claimed as dependent by another | `azdor.i140.2025` p.6 |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes deductions | `azdor.i140.2025` p.5; `azdor.b140.2025` p.46 |
| `us.person.*.dob` | Date | Dependent date of birth (determines under 17 vs 17+ at year-end) | `azdor.i140.2025` pp.7, 21 |
| `us.1099-int.*.box3` | Money | U.S. Savings Bonds and Treasury obligation interest | `azdor.i140.2025` p.14, Line 28 |
| `us.w2.*.box15` / `box17` | String / Money | State code `"AZ"` and Arizona income tax withheld | `azdor.i140.2025` p.25, Line 53 |
| `us.1099-*` state boxes | String / Money | State code `"AZ"` and Arizona income tax withheld on 1099-R/INT/DIV/MISC/NEC/OID/K/W-2G | `azdor.i140.2025` p.25, Line 53 |
| `az.estimated_payments` | Money | 2025 AZ estimated tax payments + 2024 applied refund (Box 54a) | `azdor.i140.2025` p.25, Box 54a |
| `az.extension_payment` | Money | 2025 AZ Form 204 extension payment (Line 55) | `azdor.i140.2025` p.25, Line 55 |
| `az.other_state_credit_claimed` | Boolean | Claiming Form 309 credit for taxes paid to another state | `azdor.i140.2025` p.24, Line 51 |
| `az.f140.l15.non_az_muni_interest` | Money | Non-Arizona municipal bond interest excluded federally | `azdor.i140.2025` p.8, Line 15 |
| `az.f140.l23.post2011_net_ltcg` | Money | Net long-term capital gain from assets acquired after 2011-12-31 | `azdor.i140.2025` pp.13, 32 |
| `az.f140.l29a.taxpayer_public_pension` | Money | Taxpayer qualifying federal/AZ public pension in federal AGI | `azdor.i140.2025` pp.14–15, Line 29a |
| `az.f140.l29a.spouse_public_pension` | Money | Spouse qualifying federal/AZ public pension in federal AGI | `azdor.i140.2025` pp.14–15, Line 29a |
| `az.f140.l29b.military_retirement` | Money | Uniformed services retired/retainer pay in federal AGI | `azdor.i140.2025` p.15, Line 29b |
| `az.f140.l34a.529_contributions` | Money | Eligible 529 college savings contributions (capped per beneficiary) | `azdor.i140.2025` p.16, Box 34a |
| `az.f140.l34b.able_contributions` | Money | Eligible 529A (ABLE) contributions (capped per beneficiary) | `azdor.i140.2025` p.16, Box 34b |
| `az.f140.charitable_cash` | Money | 2025 gifts by cash or check (Line 1C) for charitable std deduction bump | `azdor.f140.2025` p.3, Line 1C |
| `az.f140.charitable_noncash` | Money | 2025 other than cash or check (Line 2C) | `azdor.f140.2025` p.3, Line 2C |
| `az.f140.charitable_carryover` | Money | Prior-year charitable carryover (Line 3C) | `azdor.f140.2025` p.3, Line 3C |
| `az.f140.charitable_credit_claimed` | Money | Charitable contributions claimed for AZ tax credits (Line 5C) | `azdor.f140.2025` p.3, Line 5C |
| `az.f140.apply_to_estimated_tax` | Money | Overpayment applied to 2026 estimated tax (Line 62) | `azdor.i140.2025` p.27, Line 62 |

## Lines

### Filing Status & Exemptions Header (Page 1)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `az.f140.box4` | Married filing joint return | `us.filing_status == "mfj"` | boolean | `azdor.f140.2025` p.1; `azdor.i140.2025` p.5 |
| `az.f140.box5` | Head of household | `us.filing_status in ["hoh", "qss"]` | boolean | `azdor.f140.2025` p.1; `azdor.i140.2025` p.5 |
| `az.f140.box6` | Married filing separate return | `us.filing_status == "mfs"` | boolean | `azdor.f140.2025` p.1; `azdor.i140.2025` p.5 |
| `az.f140.box7` | Single | `us.filing_status == "single"` | boolean | `azdor.f140.2025` p.1; `azdor.i140.2025` p.6 |
| `az.f140.box8` | Age 65 or over (count) | Count of taxpayer (and spouse if MFJ) born `< 1961-01-02` and not claimed as dependent by another | integer | `azdor.i140.2025` p.6, Box 8 |
| `az.f140.box9` | Blind (count) | Count of taxpayer (and spouse if MFJ, or MFS if no AZ AGI & not dependent) blind | integer | `azdor.i140.2025` p.6, Box 9 |
| `az.f140.box10a` | Dependents: Under age of 17 | Count of qualifying dependents under age 17 at end of 2025 | integer | `azdor.i140.2025` pp.7, 21, Box 10a |
| `az.f140.box10b` | Dependents: Age 17 and over | Count of qualifying dependents age 17+ at end of 2025 (excluding Box 11a / Line 40) | integer | `azdor.i140.2025` pp.7, 21, Box 10b |
| `az.f140.box11a` | Qualifying parents and grandparents | Count of qualifying parents/grandparents (`0` in Tier 1; non-zero is `Unsupported`) | integer | `azdor.i140.2025` pp.6–7, Box 11a |

### Income, Additions, Subtractions, and Exemptions (Pages 1–2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `az.f140.l12` | Federal adjusted gross income | `us.f1040.l11b` (fallback `us.f1040.l11a`) | dollars | `azdor.i140.2025` p.8, Line 12 |
| `az.f140.l13` | Small Business Income (Form 140-SBI) | `$0` in Tier 1 (`Unsupported` if `140-SBI` elected) | dollars | `azdor.i140.2025` p.8, Line 13 |
| `az.f140.l14` | Modified federal adjusted gross income | `l12 - l13` | dollars | `azdor.i140.2025` p.8, Line 14 |
| `az.f140.l15` | Non-Arizona municipal interest | `round_dollars(az.f140.l15.non_az_muni_interest)` | dollars | `azdor.i140.2025` p.8, Line 15 |
| `az.f140.l16` | Partnership Income adjustment (addition) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.8, Line 16 |
| `az.f140.l17` | Total federal depreciation | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.f140.2025` p.1, Line 17 |
| `az.f140.l18` | Other Additions to Income | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` pp.8–12, Line 18 |
| `az.f140.l19` | Subtotal | `l14 + l15 + l16 + l17 + l18` | dollars | `azdor.i140.2025` p.12, Line 19 |
| `az.f140.l20` | Total net capital gain or (loss) | `us.f1040.l7a` (informational; required if `l23 > 0`) | dollars | `azdor.i140.2025` p.13, Line 20 |
| `az.f140.l21` | Total net short-term capital gain or (loss) | `us.schd.l7` (informational) | dollars | `azdor.i140.2025` p.13, Line 21 |
| `az.f140.l22` | Total net long-term capital gain or (loss) | `us.schd.l15` or capital gain distributions on 1099-DIV box 2a | dollars | `azdor.i140.2025` p.13, Line 22 |
| `az.f140.l23` | Net LTCG from assets acquired after 2011-12-31 | `max(0, round_dollars(az.f140.l23.post2011_net_ltcg))` | dollars | `azdor.i140.2025` pp.13, 32, Line 23 |
| `az.f140.l24` | Multiply line 23 by 25% | `round_dollars(l23 * 25%)` | dollars | `azdor.i140.2025` p.13, Line 24; `azleg.ars43_1022.2025` |
| `az.f140.l25` | Qualified small business net capital gain | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` pp.13–14, Line 25 |
| `az.f140.l26` | Recalculated Arizona depreciation | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.14, Line 26 |
| `az.f140.l27` | Partnership Income adjustment (subtraction) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.14, Line 27 |
| `az.f140.l28` | Interest on U.S. obligations | `round_dollars(Σ us.1099-int.*.box3)` (less related expenses if any) | dollars | `azdor.i140.2025` p.14, Line 28 |
| `az.f140.l29a` | Exclusion for fed/AZ/local govt pensions | `min(taxpayer_public_pension, 2500) + (min(spouse_public_pension, 2500) if MFJ else 0)` | dollars | `azdor.i140.2025` pp.14–15, Line 29a; `azleg.ars43_1022.2025` |
| `az.f140.l29b` | Uniformed services retired/retainer pay | `round_dollars(az.f140.l29b.military_retirement)` (100% exclusion) | dollars | `azdor.i140.2025` p.15, Line 29b |
| `az.f140.l30` | Taxable U.S. Social Security / RR benefits | `us.f1040.l6b` (plus RR benefits if any) | dollars | `azdor.i140.2025` p.15, Line 30 |
| `az.f140.l31` | Certain wages of American Indians | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.15, Line 31 |
| `az.f140.l32` | Active service pay (Reserves/NG/Armed Forces) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.15, Line 32 |
| `az.f140.l33` | Net operating loss adjustment | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` pp.15–16, Line 33 |
| `az.f140.l34a` | Contributions to 529 College Savings Plans | `min(az.f140.l34a.529_contributions, per_beneficiary_cap)` ($2,000 single/HOH; $4,000 MFJ/MFS combined) | dollars | `azdor.i140.2025` p.16, Box 34a |
| `az.f140.l34b` | Contributions to 529A (ABLE accounts) | `min(az.f140.l34b.able_contributions, per_beneficiary_cap)` ($2,000 single/HOH; $4,000 MFJ/MFS combined) | dollars | `azdor.i140.2025` p.16, Box 34b |
| `az.f140.l34c` | Total 529 / 529A contributions subtraction | `l34a + l34b` | dollars | `azdor.i140.2025` p.16, Line 34c |
| `az.f140.l35` | Subtotal after subtractions | `l19 - (l24 + l25 + l26 + l27 + l28 + l29a + l29b + l30 + l31 + l32 + l33 + l34c)` | dollars | `azdor.i140.2025` p.16, Line 35 |
| `az.f140.l36` | Other Subtractions from Income (Page 6) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` pp.16–20, Line 36 |
| `az.f140.l37` | Subtotal before exemptions | `l35 - l36` | dollars | `azdor.i140.2025` p.20, Line 37 |
| `az.f140.l38` | Age 65 or over exemption | `box8 * 2100` | dollars | `azdor.i140.2025` p.20, Line 38 |
| `az.f140.l39` | Blind exemption | `box9 * 1500` | dollars | `azdor.i140.2025` p.20, Line 39 |
| `az.f140.l40` | Other Exemptions (`box 40E * $2,300`) | `$0` in Tier 1 (`Unsupported` if `box40E > 0`) | dollars | `azdor.i140.2025` p.20, Line 40 |
| `az.f140.l41` | Qualifying parents and grandparents | `box11a * 10000` (`$0` in Tier 1) | dollars | `azdor.i140.2025` pp.20–21, Line 41 |
| `az.f140.l42` | Arizona adjusted gross income | `max(0, l37 - (l38 + l39 + l40 + l41))` | dollars | `azdor.i140.2025` p.21, Line 42 |

### Deductions, Taxable Income, Tax, and Credits (Pages 2–3)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `az.f140.l43` | Standard or itemized deduction | Larger of Standard Deduction (`$15,750` single/mfs; `$31,500` mfj; `$23,625` hoh/qss; `$0` if MFS spouse itemizes) or AZ Itemized Deductions (Federal Sch A if no medical/credit adjustments; else `Unsupported`) | dollars | `azdor.i140.2025` p.21, Line 43; `azleg.ars43_1041.2025` |
| `az.f140.l44` | Increased std deduction for charitable gifts | If Standard Deduction (`43S`) and charitable gifts > 0: `round_dollars(max(0, (1C + 2C + 3C) - 5C) * 34%)`; else `0` | dollars | `azdor.f140.2025` p.3; `azdor.i140.2025` p.21, Line 44; `azleg.ars43_1041.2025` § I(1) |
| `az.f140.l45` | Arizona taxable income | `max(0, l42 - l43 - l44)` | dollars | `azdor.i140.2025` p.21, Line 45 |
| `az.f140.l46` | Tax (2.5% flat rate) | `round_dollars(l45 * 2.5%)` | dollars | `azdor.i140.2025` p.21, Line 46; `azleg.ars43_1011.2025` |
| `az.f140.l47` | Tax from recapture of credits (Form 301) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.21, Line 47 |
| `az.f140.l48` | Subtotal of tax | `l46 + l47` | dollars | `azdor.i140.2025` p.21, Line 48 |
| `az.f140.l49` | Dependent Tax Credit | `(box10a * 100 + box10b * 25) * phaseout_factor(l12, filing_status)` (Table V; threshold `$200,000` single/hoh/mfs, `$400,000` mfj; zero if excess > `$19,000`) | dollars | `azdor.i140.2025` pp.21–22, Line 49 |
| `az.f140.l50` | Family income tax credit | `min(40 * (spouse_count + dep_count), max_cap)` ($240 MFJ/HOH, $120 Single/MFS) if `l42 + l38 + l39 + l40 + l41 + l13 <= table_max_income`; else `0` | dollars | `azdor.i140.2025` pp.22–23, Line 50 |
| `az.f140.l51` | Nonrefundable Credits (Form 301) | `$0` in Tier 1 (`Unsupported` if claimed, e.g., Form 309) | dollars | `azdor.i140.2025` pp.23–25, Line 51 |
| `az.f140.l52` | Balance of tax | `max(0, l48 - (l49 + l50 + l51))` | dollars | `azdor.i140.2025` p.25, Line 52 |

### Payments, Refundable Credits, Tax Due, and Refund (Page 2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `az.f140.l53` | 2025 AZ income tax withheld | `round_dollars(sum_state_w2_withholding("AZ") + sum_state_1099_withholding("AZ"))` | dollars | `azdor.i140.2025` p.25, Line 53 |
| `az.f140.l54a` | 2025 AZ estimated tax payments | `round_dollars(az.estimated_payments)` | dollars | `azdor.i140.2025` p.25, Box 54a |
| `az.f140.l54b` | Claim of Right | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.25, Box 54b |
| `az.f140.l54c` | Total estimated & Claim of Right | `l54a + l54b` | dollars | `azdor.i140.2025` p.25, Line 54c |
| `az.f140.l55` | 2025 AZ extension payment (Form 204) | `round_dollars(az.extension_payment)` | dollars | `azdor.i140.2025` p.25, Line 55 |
| `az.f140.l56` | Increased Excise Tax Credit | `min(100, 25 * (spouse_count + az_res_dependents))` if eligible (valid employment SSN, not claimed as dependent, not incarcerated >= 60 days, and `l12 <= 25000` MFJ/HOH or `<= 12500` Single/MFS); else `0` | dollars | `azdor.i140.2025` pp.25–26, Line 56 |
| `az.f140.l57` | Property Tax Credit (Form 140PTC) | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `azdor.i140.2025` p.26, Line 57 |
| `az.f140.l58` | Other refundable credits (308-I/334/349) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` pp.26–27, Line 58 |
| `az.f140.l59` | Total payments and refundable credits | `l53 + l54c + l55 + l56 + l57 + l58` | dollars | `azdor.i140.2025` p.27, Line 59 |
| `az.f140.l60` | TAX DUE | `max(0, l52 - l59)` | dollars | `azdor.i140.2025` p.27, Line 60 |
| `az.f140.l61` | OVERPAYMENT | `max(0, l59 - l52)` | dollars | `azdor.i140.2025` p.27, Line 61 |
| `az.f140.l62` | Applied to 2026 estimated tax | `min(l61, round_dollars(az.f140.apply_to_estimated_tax))` | dollars | `azdor.i140.2025` p.27, Line 62 |
| `az.f140.l63` | Balance of overpayment | `l61 - l62` | dollars | `azdor.i140.2025` p.27, Line 63 |
| `az.f140.l76` | Estimated payment penalty (Form 221) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `azdor.i140.2025` p.28, Line 76 |
| `az.f140.l78` | Total voluntary gifts + penalty | `sum(l64..=l74) + l76` (`0` in Tier 1 if no gifts) | dollars | `azdor.i140.2025` p.28, Line 78 |
| `az.f140.l79` | REFUND | `max(0, l63 - l78)` | dollars | `azdor.i140.2025` p.28, Line 79 |
| `az.f140.l80` | AMOUNT OWED | If `l60 > 0`: `l60 + l78`; else `max(0, l78 - l63)` | dollars | `azdor.i140.2025` p.29, Line 80 |

## Conditions and edge cases

1. **Rounding (`azdor.i140.2025` p.4)**: "You must round dollar amounts to the nearest whole dollar. If 50 cents or more, round up to the next dollar. If less than 50 cents, round down."
2. **Qualifying Surviving Spouse (`qss`)**: Arizona Form 140 has no separate QSS box; `azdor.i140.2025` p.5 specifies Box 5 (Head of Household) applies if the taxpayer qualifies as a qualifying widow/widower on the federal return (standard deduction `$23,625`, unless spouse died in 2025 and joint filing applies per p.21).
3. **Standard vs. Itemized Deduction & Charitable Increase**:
   - Arizona allows itemizing on Form 140 even when taking the federal standard deduction (`azdor.i140.2025` p.21).
   - However, if MFS and one spouse itemizes, the other spouse's standard deduction is `$0` (`azdor.i140.2025` p.5; `azdor.b140.2025` p.46).
   - Line 44 (`44C`) allows 34% of eligible charitable contributions on top of the standard deduction (`43S`) only when taking the standard deduction and checking Box `44C` (`azdor.f140.2025` p.3; `azleg.ars43_1041.2025` § I(1)).
   - For Tier 1, if the taxpayer itemizes and has medical expenses or AZ credit charity adjustments on Form 140 Schedule A (`azdor.b140.2025` pp.54–55), emit `Unsupported`.
4. **Dependent Tax Credit Phase-Out (`azdor.i140.2025` pp.21–22)**:
   - Excess = `max(0, Line 12 - threshold)` where threshold is `$200,000` (Single/HOH/MFS) or `$400,000` (MFJ).
   - If Excess = `0`, factor = `1.00`.
   - For Excess `$1..$19,000`, factor decreases by `0.05` per `$1,000` step (`0.95` for `$1–$1,000`, ..., `0.05` for `$18,001–$19,000`).
   - For Excess `> $19,000`, factor = `0.00` (credit is `$0`).
   - Result on Line 49 is rounded to whole dollars (`Table III/IV line 6: Enter whole dollar amount`).
5. **IRC Conformity Notice (`azdor.b140.2025` p.3)**: At publication time, Arizona had not yet conformed to federal IRC changes enacted after January 1, 2025; the 2025 Form 140 assumes conformity (Method 2), which aligns with using `us.f1040.l11b` as Line 12.
6. **Explicit `Unsupported` Boundaries**:
   - `az.residency != "full_year_resident"` (requires Form 140PY or 140NR).
   - `az.other_state_credit_claimed == true` (requires Form 309 + Form 301).
   - Form 140-SBI election, Form 140PTC, Form 221, Form 301 credits/recapture, Line 40/41 special exemptions, MFS community property allocation, or non-tier-1 additions/subtractions.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `azdor.i140.2025` p.16, Line 34a example | MFJ (`Jorge and Kate`), 2 children, `$5,000` contributed to 529 plan for Child 1 and `$5,000` for Child 2 (`$10,000` total) | `az.f140.l34a` = `$8,000` (`$4,000` per beneficiary cap for MFJ) |
| `azdor.i140.2025` p.22, Table V example | MFJ, 1 child under 17 (`$100`), Federal AGI = `$401,500` (excess = `$1,500` -> Table V factor `.90`) | `az.f140.l49` = `$90` |
| Synthetic Tier 1 single (`fixtures/states/2025/az/az-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, AZ withheld `$2,000` | `l12` = `$75,000`, `l42` = `$75,000`, `l43` = `$15,750`, `l45` = `$59,250`, `l46` = `$1,481`, `l79` = `$519` |

## Changes from prior year

- **Standard deduction amounts increased (`azdor.i140.2025` p.21; `azleg.ars43_1041.2025`)**: Single/MFS increased to `$15,750` (from `$14,600`), HOH increased to `$23,625` (from `$21,900`), MFJ increased to `$31,500` (from `$29,200`), matching federal P.L. 119-21 § 70102 amounts.
- **Charitable standard deduction increase percentage (`azdor.i140.2025` p.21; `azdor.f140.2025` p.3)**: Adjusted to `34%` (`.34`) for TY2025 under A.R.S. § 43-1041(I)(1) (up from `33%` in 2024).
- **Flat tax rate (`azleg.ars43_1011.2025`; `azdor.i140.2025` p.21)**: Remains `2.5%` (`.025`) across all taxable income.

## Open questions

- **Arizona `azleg.ars43_1011.2025.htm` text vs Form 140**: Note that the online `azleg.gov/ars/43/01011.htm` page text stops printing after earlier historical paragraphs/subsections E on that HTML view, whereas `azdor.i140.2025` p.21 and `azdor.f140.2025` p.2 line 46 explicitly state `2.5% (.025)` for TY2025 (enacted by Laws 2021, Ch. 412 / SB 1828 & accelerated under A.R.S. § 43-1011). Resolved by relying directly on the official TY2025 Form 140 and Form 140 Instructions (`azdor.f140.2025`, `azdor.i140.2025`).
- **Capital gain subtraction default (`az.f140.l23`)**: Per `azdor.i140.2025` pp.13, 32, if acquisition date after Dec 31, 2011 cannot be determined, the asset is treated as acquired before Jan 1, 2012 (`l23 = 0`). Tier 1 therefore requires an explicit `az.f140.l23.post2011_net_ltcg` input when claiming the 25% subtraction (or defaults to `0` if none provided).

## Verification Log

- **Source & Hash Verification**: Verified all 6 sources in `research/sources/az-2025.toml` (`azdor.b140.2025`, `azdor.f140.2025`, `azdor.i140.2025`, `azleg.ars43_1011.2025`, `azleg.ars43_1041.2025`, `azleg.ars43_1022.2025`) via `cargo xtask fetch-sources --filter az-2025.toml`.
- **Primary PDF Audit (`pymupdf`)**: Independently verified from `azdor.i140.2025.pdf`, `azdor.f140.2025.pdf`, `azdor.b140.2025.pdf`, and `azleg.*.htm`:
  - Flat `2.5% (.025)` rate (`f140` p.2 Line 46; `i140` p.21).
  - Standard deduction (`$15,750` Single/MFS, `$23,625` HOH/QSS under Box 5, `$31,500` MFJ; `i140` pp.5, 21; `azleg.ars43_1041.2025`) and `34%` charitable standard deduction increase (`f140` p.3 Lines 1C–7C; `i140` p.21 Line 44).
  - Age 65+ (`$2,100`, born `1/1/1961` or earlier per `i140` p.6 Box 8) and Blind (`$1,500`, `i140` pp.6, 20) exemptions; `$2,300` Other Exemptions (Line 40) and `$10,000` Qualifying Parents/Grandparents (Line 41) boundaries.
  - Subtractions: `25%` post-2011 net LTCG (`i140` pp.13, 32 Line 23–24), U.S. government obligations interest (`i140` p.14 Line 28), `$2,500`/spouse public pension exclusion (`i140` pp.14–15 Line 29a), 100% uniformed services retired pay (`i140` p.15 Line 29b), taxable Social Security/RR benefits (`i140` p.15 Line 30), `$2,000`/`$4,000` per-beneficiary 529 and 529A ABLE caps (`i140` p.16 Lines 34a–34b, including the Jorge & Kate `$8,000` example).
  - Credits: Dependent Tax Credit (`$100` under 17 / `$25` age 17+; `$200,000`/`$400,000` thresholds; Table V `5%` phaseout steps per `$1,000` up to `$19,000`, `i140` pp.21–22 including the `$401,500` -> `.90` -> `$90` example), Family Income Tax Credit tables/worksheets (`$40`/person, `$120`/`$240` cap, Tables I–III, `i140` pp.22–23), and Increased Excise Tax Credit (`$25`/person, `$100` max, `$12,500`/`$25,000` Federal AGI limits, `i140` pp.25–26).
  - Note on minor ADOR internal form-vs-instructions cross-reference: `f140` p.2 prints Form 301 Part 2 line 30 on Line 47 and line 60 on Line 51, while `i140` pp.21, 25 cite lines 31 and 62 (both lines are `Unsupported` in Tier 1).
- **Z3 Formal Schema & Param Check**: Added `[flat_tax]` (`rate = "2.5"`, `over = "0"`) to `crates/t4a-states-2025/params/az.toml` and verified `python formal/z3/verify_brackets.py` passes (`[PASS]` for all 5 filing statuses).
- **Scenario & Fact Check**: Verified all 6 AZ fixtures (`az-single-w2`, `az-mfj-dependents`, `az-investor-treasury`, `az-senior-retirement`, `az-high-earner-phaseout`, `az-high-earner-other-state-unsupported`) against `t4a check` on federal rules (all 6 passed with 0 unread facts) and independently verified all AZ `[expected]` values, `Money::round_dollars` rounding (`$2,712.50 -> $2,713`; `$9,337.50 -> $9,338`), and `expected_unsupported` boundaries.

# Form NJ-1040: New Jersey Resident Income Tax Return — TY2025

| | |
|---|---|
| Form | `nj1040` |
| Sources | `nj-dot.nj1040.2025`, `nj-dot.nj1040i.2025`, `nj-dot.schedulenjcoj.2025`, `nj-dot.nj1040nr.2025`, `nj-dot.nj1040nri.2025` |
| Author | Worker W3a-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W3a-Stage-B) |
| Scope | Partially supported (Tier 1): Full-year New Jersey residents (`nj.residency == "full_year_resident"`) on Form NJ-1040 with W-2 wages, taxable/exempt interest (including US Treasury exemption), dividends, Schedule NJ-DOP capital gains (with no depreciation/S-corp basis overrides), taxable pensions/IRAs with Lines 28a/28b Pension & Other Retirement Income Exclusions, personal/senior/blind/veteran/dependent exemptions, Worksheet F medical deduction (>2% NJ Gross Income), Worksheet H Property Tax Deduction ($15,000 max) / refundable Property Tax Credit ($50 / $25 MFS), NJ withholding, and NJ estimated payments. Explicit `Unsupported` boundaries: part-year/nonresident returns (Form NJ-1040NR, `nj.nonresident_part_year`), Schedule NJ-COJ credit (`nj.other_state_credit`), NJ Earned Income Tax Credit (`nj.eitc`), NJ Child Tax Credit (`nj.child_tax_credit`), NJ Child & Dependent Care Credit (`nj.child_dependent_care_credit`), business/pass-through income or losses (Schedule NJ-BUS-1/2), Use Tax (`nj.use_tax`), Shared Responsibility Payment (`nj.shared_responsibility_payment`), and excess UI/DI/FLI (Form NJ-2450). |

## Inputs

### Federal Facts and Source Documents Consumed

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single` (1), `mfj` (2), `mfs` (3), `hoh` (4), `qss` (5) | Form NJ-1040 p.1; NJ-1040I p.6 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth to determine age 65+ (born 1960 or earlier) and age 62+ (born 1963 or earlier) on 12/31/2025 | Form NJ-1040 p.1, Line 7; NJ-1040I pp.6, 20 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Bool | Blind/disabled exemption eligibility | Form NJ-1040 p.1, Line 8; NJ-1040I p.6 |
| `us.dependents.count` | Int | Total federal qualifying dependents (if `nj.dependents.*` overrides are absent) | NJ-1040I p.7, Lines 10–11 |
| `us.person.N.dob` | Date | Dependent birth date (used to detect NJ Child Tax Credit age <= 5 boundary on 12/31/2025) | NJ-1040I p.44, Line 65 |
| `us.w2.*.box1` / `box15` / `box16` / `box17` | Money / Text | W-2 federal wages, state code (`NJ`), state wages (Box 16), state tax withheld (Box 17) | NJ-1040I pp.9, 41 |
| `us.1099-int.*.box1` / `box3` / `box8` / `box15` / `box17` | Money / Text | Interest (`box1` bank/corporate; `box3` U.S. Savings Bonds & Treasury obligations, exempt in NJ; `box8` tax-exempt bond interest) | NJ-1040I pp.8, 10–11 |
| `us.1099-oid.*.box1` / `box12` / `box14` | Money / Text | OID taxable interest and NJ withholding | NJ-1040I pp.10, 41 |
| `us.1099-div.*.box1a` / `box2a` / `box14` / `box16` | Money / Text | Ordinary dividends (`box1a`), capital gain distributions (`box2a`, reported on Sch NJ-DOP Line 2), and withholding | NJ-1040I pp.11–12 |
| `us.1099-r.*.box1` / `box2a` / `box7` / `box14` / `box15` | Money / Text | Pension, annuity, and IRA distributions (`owner` tracks taxpayer vs. spouse for Line 28a age 62+ check) and NJ withholding | NJ-1040I pp.13–15, 20, 41 |
| `us.schd.l7` / `us.schd.l15` | Money | Federal net ST/LT capital gain or loss (used for Schedule NJ-DOP when no basis override; net losses floored at `$0` per NJ rule — no loss carryover) | NJ-1040I pp.7, 12 |
| `us.f1040.l27a` | Money | Federal EIC (triggers `nj.eitc` boundary check if > 0) | NJ-1040I p.42, Line 58 |
| `us.scha.l1` | Money | Unreimbursed medical/dental expenses (or `nj.medical_expenses`) | NJ-1040I p.23, Worksheet F |

### New Jersey State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nj.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | NJ-1040I pp.3, 5 |
| `nj.estimated_payments` | Money | 2025 NJ estimated tax payments / extension / 2024 credit applied | NJ-1040I pp.41–42, Line 57 |
| `nj.other_state_credit_claimed` | Bool | Claiming Schedule NJ-COJ credit for taxes paid to another jurisdiction | NJ-1040I p.31, Line 44 |
| `nj.taxpayer.is_veteran` / `nj.spouse.is_veteran` | Bool | Honorably discharged U.S. military veteran (`$6,000` each) | NJ-1040I p.6, Line 9 |
| `nj.taxpayer.is_disabled` / `nj.spouse.is_disabled` | Bool | Permanently and totally disabled on 12/31/2025 (`$1,000` exemption; also qualifies for Line 28a) | NJ-1040I pp.6, 20 |
| `nj.dependents.college_count` | Int | Number of qualifying dependents under age 22 attending college full-time (`$1,000` each) | NJ-1040I p.7, Line 12 |
| `nj.interest.non_nj_muni` | Money | Interest from non-NJ state/municipal bonds (taxable in NJ on Line 16a) | NJ-1040I p.8 |
| `nj.interest.nj_exempt` | Money | NJ municipal bond / qualified investment fund interest (Line 16b, exempt) | NJ-1040I pp.8, 11 |
| `nj.retirement.military_pension` | Money | U.S. military pension / survivor benefits included on 1099-R (exempt in NJ) | NJ-1040I pp.8, 13 |
| `nj.medical_expenses` | Money | NJ-allowable unreimbursed medical expenses (defaults to `us.scha.l1` if absent) | NJ-1040I p.23, Line 31 |
| `nj.property_tax.residency_type` | Enum | `none` \| `homeowner` \| `tenant` \| `both` | Form NJ-1040 p.2, Line 40b |
| `nj.property_tax.taxes_paid` | Money | 2025 NJ property taxes paid on principal residence | NJ-1040I pp.25–28, Line 40a |
| `nj.property_tax.rent_paid` | Money | 2025 NJ rent paid on principal residence (18% qualifies) | NJ-1040I pp.25–28, Line 40a |
| `nj.property_tax.mfs_same_home` | Bool | MFS spouses maintaining the same NJ main home (halves `$15,000` cap to `$7,500` and `$50` credit to `$25`) | NJ-1040I pp.26, 29–30 |
| `nj.health_coverage.uninsured` | Bool (optional, default `false`) | Any tax household member without health coverage (`true` triggers `nj.shared_responsibility_payment` Unsupported boundary; missing defaults cleanly to `false`) | Form NJ-1040 p.3, Line 53a–53c |
| `nj.unsupported.*` | Any | Escape-hatch / boundary flags for unimplemented credits/schedules | Engine boundary convention |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nj.nj1040.l6` | Regular exemption | `$1,000` (`single`/`mfs`/`hoh`/`qss`) or `$2,000` (`mfj`) | dollars | NJ-1040I p.6, Line 6 |
| `nj.nj1040.l7` | Senior 65+ exemption | `count(taxpayer/spouse age >= 65 on 12/31/2025) * $1,000` | dollars | NJ-1040I p.6, Line 7 |
| `nj.nj1040.l8` | Blind/Disabled exemption | `count(taxpayer/spouse blind or disabled) * $1,000` | dollars | NJ-1040I p.6, Line 8 |
| `nj.nj1040.l9` | Veteran exemption | `count(taxpayer/spouse veteran) * $6,000` | dollars | NJ-1040I p.6, Line 9 |
| `nj.nj1040.l10` | Qualified dependent children | `dependent_children * $1,500` | dollars | NJ-1040I p.7, Line 10 |
| `nj.nj1040.l11` | Other dependents | `other_dependents * $1,500` | dollars | NJ-1040I p.7, Line 11 |
| `nj.nj1040.l12` | Dependents attending college | `nj.dependents.college_count * $1,000` | dollars | NJ-1040I p.7, Line 12 |
| `nj.nj1040.l13` | Total Exemption Amount | `l6 + l7 + l8 + l9 + l10 + l11 + l12` | dollars | NJ-1040I p.7, Line 13 |
| `nj.nj1040.l15` | Wages, salaries, tips, etc. | `Σ W-2 Box 16` (if `box15 == "NJ"`, else fallback to `box1` when W-2 box 16 is absent for out-of-state/federal W-2 of NJ resident) | dollars | NJ-1040I p.9, Line 15 |
| `nj.nj1040.l16a` | Taxable interest income | `Σ 1099-INT.box1 + Σ 1099-OID.box1 + nj.interest.non_nj_muni` (excludes `1099-INT.box3` U.S. Treasury/Savings Bonds and NJ muni interest) | dollars | NJ-1040I pp.8, 10–11, Line 16a |
| `nj.nj1040.l16b` | Tax-exempt interest income | `Σ 1099-INT.box3 + nj.interest.nj_exempt` (info only; not added to Line 27) | dollars | NJ-1040I pp.8, 11, Line 16b |
| `nj.nj1040.l17` | Dividends | `Σ 1099-DIV.box1a - Σ 1099-DIV.box2a` (ordinary dividends excluding capital gain distributions, which go to Line 19 / Sch NJ-DOP Line 2) | dollars | NJ-1040I p.11, Line 17 |
| `nj.nj1040.l19` | Net gains from disposition of property | `max(0, us.schd.l7 + us.schd.l15)` when Schedule D is filed (`us.schd.l15` already includes `1099-DIV.box2a`), or `max(0, Σ 1099-DIV.box2a)` if no Schedule D; floored at `$0` — no net loss or carryover | dollars | NJ-1040I p.12, Sch NJ-DOP |
| `nj.nj1040.l20a` | Taxable pension, annuity, IRA | `Σ 1099-R.box2a - nj.retirement.military_pension` (if `box2a` absent, `box1`) | dollars | NJ-1040I pp.13–15, Line 20a |
| `nj.nj1040.l27` | Total Income | `l15 + l16a + l17 + l18 + l19 + l20a + l21 + l22 + l23 + l24 + l25 + l26` | dollars | NJ-1040I p.19, Line 27 |
| `nj.nj1040.l28a` | Pension/Retirement Exclusion | If `l27 <= $150,000` and at least one spouse is age >= 62 or disabled: `min(eligible_l20a, cap_or_pct(status, l27))`; else `0` (cliff at `$150,000`) | dollars | NJ-1040I p.20, Line 28a |
| `nj.nj1040.l28b` | Other Retirement Income Exclusion | Worksheet D: if `l27 <= $150,000`, age >= 62, and `(l15 + l18 + l21 + l22) <= $3,000`: `max(0, max_excl(status, l27) - l28a)`; plus Special Exclusion (`$6,000`/`$3,000`) if eligible | dollars | NJ-1040I pp.20–21, Worksheet D |
| `nj.nj1040.l28c` | Total Exclusion Amount | `l28a + l28b` | dollars | NJ-1040I p.20, Line 28c |
| `nj.nj1040.l29` | New Jersey Gross Income | `max(0, l27 - l28c)` | dollars | NJ-1040I p.20, Line 29 |
| `nj.nj1040.l30` | Exemption Amount | `l13` (full-year resident) | dollars | NJ-1040I p.23, Line 30 |
| `nj.nj1040.l31` | Medical Expenses | `max(0, medical_expenses - 0.02 * l29) + archer_msa + se_health_ins` | dollars | NJ-1040I p.23, Worksheet F |
| `nj.nj1040.l38` | Total Exemptions and Deductions | `l30 + l31 + l32 + l33 + l34 + l35 + l36 + l37a + l37b + l37c` | dollars | NJ-1040I p.25, Line 38 |
| `nj.nj1040.l39` | Taxable Income | `max(0, l29 - l38)` | dollars | NJ-1040I p.25, Line 39 |
| `nj.nj1040.l40a` | Total Property Taxes (18% of Rent) Paid | `taxes_paid + 0.18 * rent_paid` (halved if `mfs_same_home`) if `l29 > filing_threshold` | dollars | NJ-1040I pp.25–28, Line 40a |
| `nj.nj1040.l41` | Property Tax Deduction | From Worksheet H: `ded = min(l40a, $15,000)` (`$7,500` MFS same home) if `tax(l39) - tax(max(0, l39 - ded)) >= $50` (`$25` MFS same home); else `0` | dollars | NJ-1040I pp.28–30, Worksheet H |
| `nj.nj1040.l42` | New Jersey Taxable Income | `max(0, l39 - l41)` | dollars | NJ-1040I p.31, Line 42 |
| `nj.nj1040.l43` | Tax on amount on line 42 | If `l42 < $100,000`: Tax Table (`round_dollars(eval_brackets(floor(l42/50)*50 + 25))`, `$0` if `< $50`); if `l42 >= $100,000`: `round_dollars(eval_brackets(l42))` | dollars | NJ-1040I pp.31, 54, 63 |
| `nj.nj1040.l45` | Balance of Tax | `l43 - l44` (`l44 = 0` in Tier 1) | dollars | NJ-1040I p.35, Line 45 |
| `nj.nj1040.l50` | Balance of Tax After Credits | `max(0, l45 - l49)` | dollars | NJ-1040I p.35, Line 50 |
| `nj.nj1040.l54` | Total Tax Due | `l50 + l51 + l52 + l53c` (`l51=l52=l53c=0` in Tier 1) | dollars | NJ-1040I p.41, Line 54 |
| `nj.nj1040.l55` | Total NJ Income Tax Withheld | `sum_state_w2_withholding("NJ") + sum_state_1099_withholding("NJ")` | dollars | NJ-1040I p.41, Line 55 |
| `nj.nj1040.l56` | Property Tax Credit | `$50` (`$25` if MFS same home) when eligible for property tax benefit and Line 41 is not taken; else `0` | dollars | NJ-1040I pp.29–30, 41, Line 56 |
| `nj.nj1040.l57` | NJ Estimated Payments / Credit | `nj.estimated_payments` | dollars | NJ-1040I pp.41–42, Line 57 |
| `nj.nj1040.l66` | Total Withholdings, Credits, and Payments | `l55 + l56 + l57 + l58 + ... + l65` | dollars | NJ-1040I p.44, Line 66 |
| `nj.nj1040.l67` | Tax You Owe | `max(0, l54 - l66)` | dollars | NJ-1040I p.44, Line 67 |
| `nj.nj1040.l68` | Overpayment | `max(0, l66 - l54)` | dollars | NJ-1040I p.44, Line 68 |
| `nj.summary.agi` | New Jersey Gross Income | `nj.nj1040.l29` | dollars | NJ-1040I p.20, Line 29 |
| `nj.summary.total_tax` | New Jersey total tax | `nj.nj1040.l54` | dollars | NJ-1040I p.41, Line 54 |
| `nj.summary.refund_or_owed` | New Jersey refund or amount owed | `nj.nj1040.l66 - nj.nj1040.l54` (positive = refund, negative = owed) | dollars | NJ-1040I p.44, Lines 67–68 |

## Conditions and edge cases

1. **No General Standard Deduction; Gross Income Tax Structure:**
   - New Jersey does not have a general standard deduction; taxpayers reduce NJ Gross Income (Line 29) only by personal/dependent/senior/blind/veteran exemptions (Lines 6–13) and specific statutory deductions (Lines 31–37c, Line 41).
2. **Social Security & U.S. Treasury Interest:**
   - Federal Social Security benefits (`ssa-1099`) are 100% exempt and omitted from NJ-1040.
   - Interest on U.S. Savings Bonds and Treasury obligations (`1099-INT` Box 3) is exempt from NJ Gross Income Tax (`NJ-1040I` p.8) and reported on Line 16b (not Line 16a).
   - Interest on municipal bonds of states other than New Jersey is taxable on Line 16a (`NJ-1040I` p.8).
3. **Pension & Other Retirement Income Exclusions (`$150,000` Cliff, Lines 28a–28b):**
   - **Line 28a** requires age 62+ or Social Security disability on 12/31/2025 AND Line 27 Total Income `<= $150,000`. If Line 27 is `$150,001` or more, the exclusion drops to `$0` immediately (`NJ-1040I` p.20).
   - Joint filers: if only one spouse is 62+/disabled, only that spouse's `1099-R` income qualifies for Line 28a (`NJ-1040I` p.20).
   - **Line 28b (Worksheet D)** allows age 62+ filers with earned/business income (`Line 15 + Line 18 + Line 21 + Line 22`) `<= $3,000` and Line 27 `<= $150,000` to claim any unused portion of the chart maximum against other income (`NJ-1040I` p.21).
4. **Property Tax Deduction vs. `$50` Refundable Credit (Worksheet H):**
   - Eligible full-year homeowners/tenants with Line 29 `> $20,000` (`mfj`/`hoh`/`qss`) or `> $10,000` (`single`/`mfs`) compare the tax savings from deducting `min(l40a, $15,000)` (`$7,500` MFS same home) against the `$50` (`$25` MFS same home) refundable credit on Line 56, automatically choosing whichever yields a larger benefit (`NJ-1040I` pp.29–30).
   - Seniors (65+) or blind/disabled filers with Line 29 `<= $20,000` (`$10,000` Single/MFS) who are not required to file still qualify for the `$50` (`$25`) Property Tax Credit on Line 56 (`NJ-1040I` p.25).
5. **Explicit `Unsupported` Tier 1 Boundaries (must emit `Diagnostic::unsupported`, never silent wrong `$0`):**
   - `nj.nonresident_part_year`: `nj.residency != "full_year_resident"` (Form NJ-1040NR / part-year proration).
   - `nj.other_state_credit`: `nj.other_state_credit_claimed == true` (Schedule NJ-COJ / Worksheet I).
   - `nj.eitc`: `us.f1040.l27a > $0` or `nj.unsupported.eitc == true` (NJ EITC at 40% of federal EIC or `$260` childless age 18+ / 65+ expansion, Line 58).
   - `nj.child_tax_credit`: Filing status is not `mfs`, `l42 <= $80,000`, and at least one qualifying dependent is age 5 or younger on 12/31/2025 (born 2020 or later), or `nj.unsupported.child_tax_credit == true` (Line 65, `$200–$1,000` per young child).
   - `nj.child_dependent_care_credit`: Federal Form 2441 credit > `$0` and `l42 <= $150,000` (Line 64, Worksheet J).
   - `nj.business_income`: Non-zero Schedule C/E/F/K-1 income or loss (Schedule NJ-BUS-1/2).
   - `nj.use_tax` / `nj.shared_responsibility_payment` / `nj.excess_ui_di_fli`: If flagged via `nj.unsupported.*` or `nj.health_coverage.uninsured == true`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/nj/nj-single-w2-renter.toml` | Single full-year resident (1988), NJ W-2 `$65,000`, NJ withholding `$2,500`, rent `$24,000` (`18% = $4,320`) | `l29 = 65000`, `l30 = 1000`, `l39 = 64000`, `l40a = 4320`, `l41 = 4320`, `l42 = 59680`, Tax Table `$59,650–$59,700` = `1805` (`l43`/`l54`), `l68 = 695` |
| `fixtures/states/2025/nj/nj-mfj-dependents-homeowner.toml` | MFJ full-year residents, W-2 `$120,000`, 2 children (ages 9 & 11, outside CTC age <=5), NJ withholding `$4,000`, property taxes `$12,000` | `l13 = 5000` (`2*1000 + 2*1500`), `l29 = 120000`, `l39 = 115000`, `l41 = 12000`, `l42 = 103000`, Table B tax = `2916` (`l54`), `l68 = 1084` |
| `fixtures/states/2025/nj/nj-senior-pension-exclusion-ss.toml` | Single age 67 (1958), pension `$60,000`, U.S. Treasury interest `$2,000`, bank interest `$5,000`, Social Security `$24,000`, medical `$4,000`, NJ property taxes `$6,000` | `l16a = 5000`, `l16b = 2000`, `l20a = 60000`, `l27 = 65000`, `l28a = 60000`, `l28b = 15000` (Worksheet D unclaimed exclusion), `l28c = 75000`, `l29 = 0`, `l54 = 0`, `l56 = 50` (senior homeowner) |
| `fixtures/states/2025/nj/nj-high-earner-pension-cliff-capgains.toml` | MFJ both age 66 (1959), W-2 `$90,000`, pension `$60,000`, bank interest `$2,000`, Treasury `$5,000`, LTCG `$10,000` (`l27 = 162,000 > $150,000` cliff!), property tax `$18,000` (capped `$15,000`) | `l28c = 0` (`$150k` cliff!), `l29 = 162000`, `l13 = 4000`, `l39 = 158000`, `l41 = 15000`, `l42 = 143000`, Table B tax = `5126` |
| `fixtures/states/2025/nj/nj-child-tax-credit-boundary.toml` | MFJ with 1 child age 3 (born 2022), W-2 `$55,000` (`l42 <= $80,000`) | Emits `expected_unsupported = ["nj.child_tax_credit"]` |

## Changes from prior year

- Tax brackets (`Table A` and `Table B`), `$1,000`/`$1,500`/`$6,000` exemptions, `$15,000` Property Tax Deduction / `$50` credit, and `$150,000` Pension Exclusion cliff remain structurally aligned with TY2024 (`NJ-1040I (2025)` pp.6–7, 20–30, 63).
- `NJ-2450` 2025 employee maximums: UI/WF/SWF `$184.02`, DI `$380.42`, FLI `$545.82` (`NJ-1040I (2025)` p.42).

## Open questions

- **Table B `$70,000–$80,000` subtraction constant (`NJ-1040I (2025)` p.63):** The printed instructions list `-$1,154.50` for the `$70,000–$80,000` bracket on Table B (`0.035 * TI - 1154.50`), whereas exact cumulative bracket continuity (`N.J.S.A. 54A:2-1a`) gives `-$1,155.00` (`70,000 * 0.035 - 1,295 = 1,155.00`), and the 2025 NJ Tax Table (`NJ-1040I` p.61) at `$79,950–$80,000` prints `$1,644` (`79,975 * 0.035 - 1,155.00 = 1,644.125 -> 1,644`, whereas `-1,154.50` would give `1,644.625 -> 1,645`). `params/nj.toml` uses exact incremental marginal brackets (`{ over, rate }`) matching the statute and Tax Table.

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `nj.residency = "full_year_resident"` defaults all optional NJ facts (`nj.property_tax.residency_type = "none"`, `nj.property_tax.taxes_paid = $0`, `nj.property_tax.rent_paid = $0`, `nj.health_coverage.uninsured = false`, `nj.other_state_credit_claimed = false`, `nj.estimated_payments = $0`, etc.) cleanly, producing `nj.nj1040.l29 = $0`, `nj.nj1040.l54 = $0`, `nj.summary.total_tax = $0`, and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** Pure W-2 wage sweeps across `$0..$1M` have `$0` `1099-R` pension income (`l20a = $0`, `l28a = $0`) and (for non-senior baseline filers or wages `> $3,000`) `l28b = $0`, so the `$150,000` pension exclusion cliff never triggers on W-2 wage sweeps. Both the `$50`-bin Tax Table (`l42 < $100,000`) and the incremental Rate Schedules (`l42 >= $100,000`) are strictly non-decreasing across the `$100,000` transition (`$4,242 -> $4,244` Single/MFS; `$2,749 -> $2,750` MFJ/HOH/QSS) and across `$0..$1B` (Z3-proven).
- **Check 8 (`nj.scope` export refusal readiness):** `nj.scope` reads `nj.residency` (non-`full_year_resident`), `nj.other_state_credit_claimed`, `nj.health_coverage.uninsured`, `nj.unsupported.*`, plus computed triggers (`us.f1040.l27a > $0`, dependent age `<= 5` with `l42 <= $80,000` and not `mfs`, Form 2441 credit `> $0` with `l42 <= $150,000`, Schedule C/E/F/K-1 income/loss), emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W3a-Stage-B against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter nj-2025.toml`: 5/5 NJ sources SHA-256 verified (`nj-dot.nj1040.2025`, `nj-dot.nj1040i.2025`, `nj-dot.schedulenjcoj.2025`, `nj-dot.nj1040nr.2025`, `nj-dot.nj1040nri.2025`).
- `nj-dot.nj1040.2025.pdf` (pp.1–4) & `nj-dot.nj1040i.2025.pdf` (pp.3, 6–15, 20–21, 23, 25–31, 41–44, 54, 59–63): confirmed all Table A & Table B brackets (`1.4%–10.75%`), `$50`-bin Tax Table `< $100,000` (including `$59,650–$59,700 = $1,805`, `$64,000–$64,050 = $2,045`, `$79,950–$80,000 = $1,644`, `$99,950–$100,000 = $4,242 / $2,749`), `$10,000/$20,000` filing thresholds, `$1,000/$1,500/$6,000` exemptions, `>2%` Worksheet F medical floor, `18%` rent / `$15,000` (`$7,500` MFS same home) Property Tax Deduction vs `$50` (`$25`) credit on Worksheet H, Lines 28a/28b Pension & Other Retirement Income Exclusions (`$0–$100k / $100,001–$125k / $125,001–$150k` cliffs), NJEITC (`40%` / `$260`), NJ Child Tax Credit (`<= $80,000`, age `<= 5`, `$200–$1,000`), and `NJ-2450` 2025 caps (`$184.02` UI / `$380.42` DI / `$545.82` FLI).
- `crates/t4a-states-2025/params/nj.toml` & `fixtures/states/2025/nj/*.toml`: verified Python `tomllib` parse across all TOML files, Z3 `[tax_brackets]` proofs (0 failures), federal-only `t4a check` across all 6 NJ fixtures (0 unread facts, 100% exact `us.*` matches), and hand-verified all NJ line calculations and `expected_unsupported` boundaries.

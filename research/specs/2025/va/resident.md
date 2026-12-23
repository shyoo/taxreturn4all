# Virginia Form 760: Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f760` (with `sch_adj` — Schedule ADJ) |
| Sources | `va-tax.f760.2025`, `va-tax.i760.2025`, `va-tax.sch_adj.2025`, `va-tax.sch_a.2025`, `va-tax.i_sch_a.2025`, `va-tax.tax_table.2025`, `va-tax.sch_cr.2025`, `va-tax.i_sch_cr.2025`, `va-tax.sch_osc.2025`, `va-tax.f760py.2025`, `va-tax.f763.2025`, `va-leg.vacode-58-1-320.2025`, `va-leg.vacode-58-1-322-03.2025`, `va-leg.vacode-58-1-322-02.2025`, `va-leg.vacode-58-1-339-8.2025` |
| Author | Worker W3a-A2, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached VA Department of Taxation PDFs (`va-tax.f760.2025`, `va-tax.i760.2025`, `va-tax.sch_adj.2025`, `va-tax.sch_a.2025`, `va-tax.i_sch_a.2025`, `va-tax.tax_table.2025`, `va-tax.sch_cr.2025`, `va-tax.i_sch_cr.2025`, `va-tax.sch_osc.2025`, `va-tax.f760py.2025`, `va-tax.f763.2025`) and Code of Virginia HTMLs (`va-leg.vacode-58-1-320.2025`, `va-leg.vacode-58-1-322-03.2025`, `va-leg.vacode-58-1-322-02.2025`, `va-leg.vacode-58-1-339-8.2025`), `crates/t4a-states-2025/params/va.toml`, Z3 `[tax_brackets]`, conformance readiness, and all 6 `va` fixtures. |
| Scope | Partially supported (Tier 1 full-year resident): Form 760 full-year resident return, standard deduction (`$8,750`/`$17,500`), personal/dependent/65+/blind exemptions (`$930`/`$800`), Age 65+ Deduction (`$12,000` with `$50k`/`$75k` AFAGI phase-out), 100% Social Security & state tax refund subtractions, U.S. obligation interest subtraction, Spouse Tax Adjustment (up to `$259`), progressive 2%/3%/5%/5.75% brackets, filing-threshold `$0` tax guard (`$11,950`/`$23,900`), Low-Income Individuals Credit / 20% Refundable VA EIC, withholding/estimated payments. **Unsupported (emits `Diagnostic::unsupported`)**: Form 760PY (`va.form760py`), Form 763 (`va.form763`), Schedule OSC (`va.schedule_osc`), Virginia Schedule A itemized deductions (`va.schedule_a`), Schedule CR (`va.schedule_cr`), Schedule VAC/760C/760F/use tax, and unverified conformity/other Schedule ADJ codes (`va.unsupported.*`). |

## Inputs

Facts this jurisdiction reads:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `va.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`register_tier1_resident_interview`) |
| `va.estimated_payments` | Money | 2025 estimated payments (`Form 760ES`), 2024 applied overpayment, and extension payments (`Form 760IP`) | Form 760 Lines 20–22; `i760 (2025)` p. 11 |
| `va.other_state_credit_claimed` | Bool | Claiming Credit for Tax Paid to Another State (`Schedule OSC`) | Interview; Form 760 Line 24 |
| `va.schedule_cr_claimed` | Bool (optional) | Claiming nonrefundable/refundable credits on Virginia Schedule CR | Form 760 Line 25; Schedule CR |
| `va.adj.out_of_state_muni_interest` | Money (optional) | Interest on obligations of states other than Virginia (Schedule ADJ Line 1) | Schedule ADJ Line 1; `i760 (2025)` p. 17 |
| `va.adj.us_gov_dividend_income` | Money (optional) | Qualifying U.S. government mutual-fund dividends/gains not already in 1099-INT/OID box 3/8 | Schedule ADJ Line 4; `i760 (2025)` p. 19 |
| `va.spouse_vagi` | Money (optional) | Explicit spouse separate VAGI for Spouse Tax Adjustment (`Line 17`) when joint non-wage income exists | `i760 (2025)` p. 12 |
| `va.spouse_afagi` | Money (optional) | Explicit spouse AFAGI when `mfs` taxpayer is age 65+ (age 65–85) and claiming income-based Age Deduction | `i760 (2025)` p. 9–11 |
| `va.taxpayer.is_blind` | Bool (optional) | Overrides/supplements `us.f1040.l12d.taxpayer.blind` if needed | Form 760 Exemptions Section B; `i760 (2025)` p. 9 |
| `va.spouse.is_blind` | Bool (optional) | Overrides/supplements `us.f1040.l12d.spouse.blind` if needed | Form 760 Exemptions Section B; `i760 (2025)` p. 9 |
| `va.dependents.count` | Count (optional) | Number of qualifying dependents (defaults to federal dependent count from `us.person.*`) | Form 760 Exemptions Section A; `i760 (2025)` p. 9 |
| `va.unsupported.*` | Any | Escape-hatch marker for out-of-scope Virginia additions/subtractions/credits | Engine boundary convention |
| `us.filing_status` | Enum | Federal filing status (`single` \| `mfj` \| `mfs` \| `hoh` \| `qss`) | `t4a-fed-2025` |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (age 65+ on or before Jan. 1, 2026: born `<= 1961-01-01`; unconditional Age Deduction: born `<= 1939-01-01`) | `i760 (2025)` p. 9–10 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Dependent on another's federal return (limits VA standard deduction to earned income; disqualifies Low-Income/VA EIC) | `i760 (2025)` p. 11, 13, 24 |
| `us.f1040.itemizes` | Bool | Whether taxpayer itemized on federal return (forces Virginia Schedule A under tie-in rule) | `i760 (2025)` p. 11; `i_sch_a (2025)` p. 1 |
| `us.f1040.l11a` / `us.f1040.l11b` | Money | Federal Adjusted Gross Income | `t4a-fed-2025` |
| `us.f1040.l6b` | Money | Federally taxable Social Security / Tier 1 Railroad Retirement benefits | `t4a-fed-2025` |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | `t4a-fed-2025` |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in FAGI | `t4a-fed-2025` |
| `us.1099-int.*.box3` / `us.1099-oid.*.box8` | Money | U.S. Savings Bonds & Treasury interest / Treasury OID | `t4a-fed-2025` |
| `us.1099-int.*.box8` | Money | Tax-exempt interest (requires `va.adj.out_of_state_muni_interest` or explicit classification if non-zero) | `t4a-fed-2025` |
| `us.w2.*` / `us.1099-*.*` / `us.w2g.*` | Docs | Virginia state wages (W-2 Box 16) and Virginia state withholding (`"VA"`, case-insensitive) | `t4a-states-common::withholding` |

## Lines

### Form 760: VAGI, Deductions, Exemptions, and Tax

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `va.f760.filing_status` | Virginia Form 760 filing status | `1` (Single) if `single`, `hoh` (with HOH box checked), or `qss`; `2` (Joint) if `mfj`; `3` (MFS) if `mfs` | enum | `f760 (2025)` p. 1; `i760 (2025)` p. 9 |
| `va.f760.l1` | Federal Adjusted Gross Income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `f760 (2025)` Line 1; `i760 (2025)` p. 8 |
| `va.sch_adj.l1` | Out-of-state municipal bond interest | `va.adj.out_of_state_muni_interest` (default `$0`) | dollars | `sch_adj (2025)` Line 1; `i760 (2025)` p. 17 |
| `va.sch_adj.l3` | Total Additions | `va.sch_adj.l1` (Tier 1; conformity/other additions `2a`–`2c` unsupported if non-zero) | dollars | `sch_adj (2025)` Line 3 |
| `va.f760.l2` | Additions from Schedule ADJ | `va.sch_adj.l3` | dollars | `f760 (2025)` Line 2; `i760 (2025)` p. 8 |
| `va.f760.l3` | Line 1 plus Line 2 | `va.f760.l1 + va.f760.l2` | dollars | `f760 (2025)` Line 3 |
| `va.f760.l4` | Age Deduction | Per eligible spouse born `<= 1961-01-01`: `$12,000` if born `<= 1939-01-01`; else `$12,000` reduced `$1` per `$1` of `AFAGI` over `$50,000` (Single/HOH) or `$75,000` (all married, combined AFAGI). Zero if Low-Income/VA EIC or disability subtraction claimed. | dollars | `f760 (2025)` Line 4; `i760 (2025)` p. 9–11; `Va. Code § 58.1-322.03(5)` |
| `va.f760.l5` | Social Security & Tier 1 RR benefits | `us.f1040.l6b` | dollars | `f760 (2025)` Line 5; `i760 (2025)` p. 11; `Va. Code § 58.1-322.02` |
| `va.f760.l6` | State income tax refund | `us.sch1.l1` | dollars | `f760 (2025)` Line 6; `i760 (2025)` p. 11 |
| `va.sch_adj.l4` | U.S. obligations interest/dividends | `sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) + va.adj.us_gov_dividend_income` | dollars | `sch_adj (2025)` Line 4; `i760 (2025)` p. 19 |
| `va.sch_adj.l7` | Total Subtractions | `va.sch_adj.l4` (Tier 1) | dollars | `sch_adj (2025)` Line 7 |
| `va.f760.l7` | Subtractions from Schedule ADJ | `va.sch_adj.l7` | dollars | `f760 (2025)` Line 7; `i760 (2025)` p. 11 |
| `va.f760.l8` | Total subtractions from FAGI | `va.f760.l4 + va.f760.l5 + va.f760.l6 + va.f760.l7` | dollars | `f760 (2025)` Line 8; `i760 (2025)` p. 11 |
| `va.f760.l9` | Virginia Adjusted Gross Income (VAGI) | `va.f760.l3 - va.f760.l8` | dollars | `f760 (2025)` Line 9; `i760 (2025)` p. 11 |
| `va.f760.l10` | Virginia itemized deductions | `$0` in Tier 1 (if `us.f1040.itemizes == true`, emits `Diagnostic::unsupported` `va.schedule_a`) | dollars | `f760 (2025)` Line 10; `i760 (2025)` p. 11 |
| `va.f760.l11` | Virginia Standard Deduction | `$8,750` (FS 1 or 3), `$17,500` (FS 2); if dependent on another's return, `min(earned_income, $8,750)`. `$0` if itemizing. | dollars | `f760 (2025)` Line 11; `i760 (2025)` p. 1, 11, 13; `Va. Code § 58.1-322.03(1)(b)(v)` |
| `va.f760.l12.sec_a` | Personal and dependent exemptions | `(1 + (1 if FS 2) + dependents) * $930` | dollars | `f760 (2025)` p. 1; `i760 (2025)` p. 9; `Va. Code § 58.1-322.03(2)(a)` |
| `va.f760.l12.sec_b` | Age 65+ and blind exemptions | `(taxpayer_65_plus + spouse_65_plus + taxpayer_blind + spouse_blind) * $800`; `$0` if Low-Income Credit or VA EIC claimed on Line 23 | dollars | `f760 (2025)` p. 1; `i760 (2025)` p. 9, 24; `Va. Code § 58.1-322.03(2)(b)`, `§ 58.1-339.8(D)(4)` |
| `va.f760.l12` | Total Exemptions | `va.f760.l12.sec_a + va.f760.l12.sec_b` | dollars | `f760 (2025)` Line 12; `i760 (2025)` p. 9, 13 |
| `va.f760.l13` | Deductions from Schedule ADJ, Line 9 | `$0` in Tier 1 | dollars | `f760 (2025)` Line 13; `i760 (2025)` p. 13 |
| `va.f760.l14` | Total deductions and exemptions | `va.f760.l10 + va.f760.l11 + va.f760.l12 + va.f760.l13` | dollars | `f760 (2025)` Line 14; `i760 (2025)` p. 13 |
| `va.f760.l15` | Virginia Taxable Income | `max(0, va.f760.l9 - va.f760.l14)` | dollars | `f760 (2025)` Line 15; `i760 (2025)` p. 13 |
| `va.f760.l16` | Amount of Tax | If `va.f760.l9 < threshold` (`$11,950` FS 1/3; `$23,900` FS 2): `$0`. Else `eval_brackets(va.f760.l15, [0@2%, 3000@3%, 5000@5%, 17000@5.75%]).round_dollars()` | dollars | `f760 (2025)` Line 16; `i760 (2025)` p. 3, 11, 35; `Va. Code § 58.1-320` |
| `va.f760.l17` | Spouse Tax Adjustment (STA) | FS 2 only when `l15 > $3,000` and both spouses have `separate_VAGI - separate_personal_ex > 0`: `min($259, max(0, l16 - (tax(min(sep_ti_small, l15/2)) + tax(max(l15 - sep_ti_small, l15/2)))))` | dollars | `f760 (2025)` Line 17; `i760 (2025)` p. 12–13 |
| `va.f760.l18` | Net Amount of Tax | `max(0, va.f760.l16 - va.f760.l17)` | dollars | `f760 (2025)` Line 18; `i760 (2025)` p. 13 |

### Form 760 & Schedule ADJ: Credits, Payments, and Summary

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `va.sch_adj.l13` | Nonrefundable Low-Income Individuals Credit | If `family_VAGI <= poverty_guideline(household_size)` (1=`$15,650`, ..., 8=`$54,150`, `+$5,500` each) and not dependent filer: `exemptions_sec_a * $300`; else `$0` | dollars | `sch_adj (2025)` Line 13; `i760 (2025)` p. 24–25; `Va. Code § 58.1-339.8(B)(1)` |
| `va.sch_adj.l16b` | Refundable Virginia Earned Income Credit | `round_dollars(us.f1040.l27a * 20%)` (`0` if dependent filer, or MFS without proportional split, or no federal EIC) | dollars | `sch_adj (2025)` Line 16b; `i760 (2025)` p. 1, 24–25; `Va. Code § 58.1-339.8(B)(3)(b)` |
| `va.sch_adj.l17` | Low-Income / VA EIC Credit elected | Larger net benefit of `min(va.sch_adj.l13, va.f760.l18)` or `va.sch_adj.l16b` (provided no Line 4 Age Deduction, Section B `$800` 65+/blind exemption, or dependent-filer status is claimed; otherwise `$0` or forego both Age Deduction and Section B exemptions if Line 17 yields greater net benefit) | dollars | `sch_adj (2025)` Line 17; `i760 (2025)` p. 9–10, 24–25; `Va. Code § 58.1-339.8(D)` |
| `va.f760.l19a` | Your Virginia withholding | `sum_state_w2_withholding("VA", owner="taxpayer") + sum_state_1099_withholding("VA", owner="taxpayer")` | dollars | `f760 (2025)` Line 19a; `i760 (2025)` p. 13 |
| `va.f760.l19b` | Spouse's Virginia withholding | `sum_state_w2_withholding("VA", owner="spouse") + sum_state_1099_withholding("VA", owner="spouse")` (FS 2 only) | dollars | `f760 (2025)` Line 19b; `i760 (2025)` p. 13 |
| `va.f760.l20` | Estimated tax payments | `va.estimated_payments` | dollars | `f760 (2025)` Line 20 |
| `va.f760.l23` | Credit for Low-Income or VA EIC | `va.sch_adj.l17` | dollars | `f760 (2025)` Line 23 |
| `va.f760.l24` | Credit for Tax Paid to Another State | `$0` (if `va.other_state_credit_claimed == true`, emits `Diagnostic::unsupported` `va.schedule_osc`) | dollars | `f760 (2025)` Line 24 |
| `va.f760.l25` | Credits from Schedule CR | `$0` (if `va.schedule_cr_claimed == true`, emits `Diagnostic::unsupported` `va.schedule_cr`) | dollars | `f760 (2025)` Line 25 |
| `va.f760.l26` | Total Payments and Credits | `l19a + l19b + l20 + l21 + l22 + l23 + l24 + l25` | dollars | `f760 (2025)` Line 26 |
| `va.f760.l27` | Tax You Owe | `max(0, l18 - l26)` | dollars | `f760 (2025)` Line 27 |
| `va.f760.l28` | Tax Overpayment | `max(0, l26 - l18)` | dollars | `f760 (2025)` Line 28 |
| `va.f760.l35` | Amount You Owe | `l27 + l34` (or `max(0, l34 - l28)`) | dollars | `f760 (2025)` Line 35 |
| `va.f760.l36` | Your Refund | `max(0, l28 - l34)` | dollars | `f760 (2025)` Line 36 |
| `va.summary.agi` | Virginia Adjusted Gross Income (summary) | `va.f760.l9` | dollars | `StateSummaryConfig` |
| `va.summary.total_tax` | Virginia net tax (summary) | `va.f760.l18` | dollars | `StateSummaryConfig` |
| `va.summary.refund_or_owed` | Virginia refund (+) or owed (-) | `va.f760.l26 - va.f760.l18 - va.f760.l34` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **Standard Deduction Federal Tie-In & TY2025 Increase (`i760` p. 1, 11; `Va. Code § 58.1-322.03(1)`):**
   - Legislation enacted in 2025 raised the Virginia standard deduction for TY2025 and TY2026 from `$8,500`/`$17,000` to **`$8,750`** (Single / HOH / MFS) and **`$17,500`** (MFJ).
   - If the taxpayer itemized on the federal return (`us.f1040.itemizes == true`), they **must** itemize on Virginia Schedule A (`i760` p. 11). Tier 1 emits `Diagnostic::unsupported` with ID `va.schedule_a` when `us.f1040.itemizes == true`.
   - Dependent taxpayers (`us.taxpayer.can_be_claimed_as_dependent == true`) have their standard deduction capped at earned income (`min(earned_income, $8,750)`), with no `$1,350` minimum (`i760` p. 11, 13).
2. **Age 65+ Deduction (`i760` p. 9–11; `Va. Code § 58.1-322.03(5)`):**
   - Born `<= 1939-01-01`: unconditional `$12,000` per eligible spouse.
   - Born `1939-01-02` through `1961-01-01`: `AFAGI = FAGI + conformity_additions - conformity_subtractions - us.f1040.l6b`.
     - Single (`FS 1`): `max(0, $12,000 - max(0, AFAGI - $50,000))`.
     - Married (`FS 2` or `FS 3`, using **combined** AFAGI of both spouses): `max(0, (eligible_count * $12,000) - max(0, combined_AFAGI - $75,000))`, split `1/2` each if both spouses are income-based eligible. If `mfs` (`FS 3`) and age-eligible (`1939-01-02..1961-01-01`) without `va.spouse_afagi`, emit `Diagnostic::unsupported` (`va.age_deduction_mfs`).
   - Cannot claim Age Deduction if claiming Low-Income Individuals Credit or Refundable/Nonrefundable VA EIC (`i760` p. 9, 24; `Va. Code § 58.1-339.8(D)(5)`). If eligible for both, Tier 1 evaluates the option yielding higher net benefit (comparing net tax minus credit with vs. without Age Deduction and Section B exemptions).
3. **Exemptions (`i760` p. 9; `Va. Code § 58.1-322.03(2)`):**
   - Section A: `$930` each for taxpayer, spouse (FS 2), and each federal dependent.
   - Section B: `$800` each for age 65+ (born `<= 1961-01-01`) and blind. Under `Va. Code § 58.1-339.8(D)(4)` and `i760 (2025)` p. 24, **both** the Credit for Low-Income Individuals **and** the 20% Refundable/Nonrefundable Virginia EIC are disallowed if the taxpayer, spouse, or any dependent claims Section B `$800` age 65+/blind exemptions (or the Line 4 Age Deduction, or is claimed as a dependent on another's return).
4. **Spouse Tax Adjustment (`i760` p. 12–13):**
   - Filing Status 2 only, `va.f760.l15 > $3,000`, and both spouses must have positive `separate_VAGI - separate_personal_exemption` (personal `$930` + spouse's own `$800` age/blind exemptions, excluding dependent exemptions per Worksheet Part 1 Line 2).
   - Separate VAGI is computed from `va.spouse_vagi` if provided, else derived from `owner`-attributed W-2/1099/SSA documents (emitting `Diagnostic::unsupported` `va.spouse_vagi_ambiguous` if joint/unattributed non-zero non-wage income exists without `va.spouse_vagi`).
   - Shortcut on Worksheet Line 5: if `min_sep_ti > $17,000` and `va.f760.l15 > $34,000`, STA equals the maximum **`$259`**.
5. **Filing Threshold Guard & Conformance (`t4a-testkit` Checks 3, 6, 8; `i760` p. 3, 11):**
   - If `va.f760.l9 < $11,950` (`FS 1` or `FS 3`) or `< $23,900` (`FS 2`), `va.f760.l16` and `va.f760.l18` are **`$0`** even if `l15 > 0`.
   - **Check 3 (`$0`-income baseline):** With only baseline resident facts (`us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob`, `us.eic.opt_out`, `va.residency = "full_year_resident"`), `va.f760.l9 = $0 < $11,950/$23,900` triggers the filing-threshold guard, yielding `va.summary.total_tax = $0` and zero `Error` or `Unsupported` diagnostics.
   - **Check 6 (`$0..$1M` monotonicity):** For Single and MFJ W-2 sweeps (`$0..$1,000,000`), below `$11,950`/`$23,900` tax is `$0`, and above the threshold taxable income increases dollar-for-dollar through the monotonically increasing `2% / 3% / 5% / 5.75%` brackets, so `total_tax` is non-negative and monotonically non-decreasing across all 20 points.
6. **Tax-Exempt Interest Ambiguity Guard:**
   - Federal Form 1099-INT Box 8 reports all municipal interest without distinguishing Virginia obligations (exempt) from non-Virginia obligations (taxable on Schedule ADJ Line 1). If `sum(us.1099-int.*.box8) > 0` and `va.adj.out_of_state_muni_interest` is absent, emit `Diagnostic::unsupported` (`va.out_of_state_muni_interest`).
7. **Out-of-Scope Boundaries (`va.scope`, `Diagnostic::unsupported`, Check 8):**
   - `va.residency == "part_year_resident"` -> `va.form760py`
   - `va.residency == "nonresident"` -> `va.form763`
   - `va.other_state_credit_claimed == true` -> `va.schedule_osc`
   - `us.f1040.itemizes == true` -> `va.schedule_a`
   - `va.schedule_cr_claimed == true` -> `va.schedule_cr`
   - `va.unsupported.*` -> `va.unsupported` (including `va.unsupported.test` for `t4a-testkit` Check 8 export refusal)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `i760 (2025)` p. 35 Tax Rate Schedule example | Virginia Taxable Income = `$90,000` | Tax = `$720 + 0.0575 * ($90,000 - $17,000) = $4,917.50 -> $4,918` |
| `fixtures/states/2025/va/va-single-w2.toml` | Single VA resident, W-2 `$85,000` (VA tax withheld `$4,500`) | `va.f760.l9 = 85000`, `va.f760.l11 = 8750`, `va.f760.l12 = 930`, `va.f760.l15 = 75320`, `va.f760.l16 = 4073`, `va.summary.refund_or_owed = 427` |
| `fixtures/states/2025/va/va-mfj-dependents-sta.toml` | MFJ VA residents, 2 dependents, W-2s `$90,000` + `$40,000` (`$4,200` + `$1,800` withheld) | `va.f760.l11 = 17500`, `va.f760.l12 = 3720`, `va.f760.l15 = 108780`, `va.f760.l16 = 5997`, `va.f760.l17 = 259`, `va.f760.l18 = 5738`, `va.summary.refund_or_owed = 262` |
| `fixtures/states/2025/va/va-senior-ss-retirement.toml` | MFJ both age 65+ (`1957`, `1958`), `$40,000` SS, `$42,000` pension, `$8,000` bank interest | `us.f1040.l6b = 28100`, `va.f760.l4 = 24000`, `va.f760.l5 = 28100`, `va.f760.l9 = 26000`, `va.f760.l15 = 5040`, `va.f760.l16 = 122`, `va.f760.l17 = 0` |
| `fixtures/states/2025/va/va-investor-cg-treasury.toml` | Single VA resident, W-2 `$110,000`, `$2,500` bank int, `$6,000` U.S. Treasury int, `$40,000` LTCG (`$6,000` withheld) | `va.f760.l7 = 6000`, `va.f760.l9 = 152500`, `va.f760.l15 = 142820`, `va.f760.l16 = 7955`, `va.summary.refund_or_owed = -1955` |
| `fixtures/states/2025/va/va-part-year-760py-boundary.toml` | Part-year VA resident (`va.residency = "part_year_resident"`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["va.form760py"]`) |
| `fixtures/states/2025/va/va-schedule-osc-boundary.toml` | Full-year VA resident claiming credit for taxes paid to another state | Emits `Diagnostic::unsupported` (`expected_unsupported = ["va.schedule_osc"]`) |

## Changes from prior year

- **Standard Deduction (`i760` p. 1, 11; `Va. Code § 58.1-322.03(1)(b)(v)`):** Increased for TY2025 and TY2026 from `$8,500` to **`$8,750`** (Single / MFS) and from `$17,000` to **`$17,500`** (MFJ).
- **Refundable Virginia EIC (`i760` p. 1, 24; `Va. Code § 58.1-339.8(B)(3)(b)`):** Increased for TY2025 and TY2026 from `15%` to **`20%`** of federal EIC (`Schedule ADJ Line 16b`; Lines 15 and 16a reserved).
- **Military Benefits Subtraction (`i760` p. 22):** Increased cap to `$40,000` for TY2025 and after (outside Tier 1 core scope; triggers `Unsupported` if claimed).
- **2025 Tax Rebate (`tax.virginia.gov`):** One-time `$200`/`$400` rebate issued in 2025 was based on **TY2024** liability, not computed on TY2025 Form 760 (subtracted on Line 6 only if included in federal AGI).
- **IRC Conformity (`i760` p. 1):** Fixed conformity date of Dec. 31, 2025 (conforming to most of P.L. 119-21 except specified business provisions).

## Open questions

- **Tax Table vs. Tax Rate Schedule (`i760` p. 11, 35; `va-tax.tax_table.2025`):** Form 760 Line 16 allows using either the Tax Table or the Tax Rate Schedule. The Virginia Tax Table partitions taxable income into exact `$1`–`$2` tax steps (for example, `$34.78` bands in the `5.75%` bracket) matching `round_dollars(eval_brackets(...))` within `$1`. Tier 1 uses the exact Tax Rate Schedule rounded to whole dollars as explicitly permitted by `i760` p. 11 and illustrated on `i760` p. 35.
- **Qualifying Surviving Spouse (`qss`) Mapping:** Form 760 only offers Filing Status `1` (Single), `2` (Joint), and `3` (MFS). Tier 1 maps federal `qss` to Filing Status `1` (`$8,750` standard deduction) unless a joint return is filed in the spouse's year of death.

## Verification Log

- **Source & Hash Verification**: Verified all 15 sources in `research/sources/va-2025.toml` via `cargo xtask fetch-sources --filter va-2025.toml` against `$T4A_CACHE_DIR`.
- **Primary PDF & Statutory Audit (`pymupdf` + LIS HTML)**: Independently verified from cached primary sources:
  - **Rates & Filing Thresholds**: Verified `2%` (`$0..$3,000`), `3%` (`$3,001..$5,000`), `5%` (`$5,001..$17,000`), `5.75%` (`>$17,000`) and `$90,000 -> $4,917.50 -> $4,918` worked example on `va-tax.i760.2025` p. 35 and `va-leg.vacode-58-1-320.2025`; verified `$11,950` (FS 1/3) and `$23,900` (FS 2) `$0`-tax filing thresholds on `i760` p. 3, 11 and Form 760 Line 9.
  - **Standard Deduction & Exemptions**: Verified TY2025/TY2026 standard deduction increase to `$8,750` (FS 1/3) / `$17,500` (FS 2) (`i760` p. 1, 11; `Va. Code § 58.1-322.03(1)(b)(v)`), dependent earned-income cap (`i760` p. 13), federal itemizing tie-in (`i760` p. 11; `i_sch_a` p. 1), and exemptions `$930` (Sec. A) / `$800` (Sec. B, born `<= 1961-01-01` or blind; `i760` p. 9; `Va. Code § 58.1-322.03(2)`).
  - **Age Deduction, STA & Low-Income / 20% VA EIC**: Verified Age 65+ Deduction worksheet (`$12,000`, born `<= 1939-01-01` unconditional, `$50k`/`$75k` AFAGI phase-out, `i760` p. 10; corrected statutory citation to `Va. Code § 58.1-322.03(5)`), STA Worksheet (`$3,000` min TI, `$259` max and Line 5 shortcut, `i760` p. 12–13), Poverty Guidelines (`$15,650..$54,150`, `+$5,500`), and `20%` Refundable VA EIC (`i760` p. 1, 24–25; `sch_adj` Lines 10–17). Caught & fixed spec/params error: `Va. Code § 58.1-339.8(D)(4)` and `i760` p. 24 disallow **both** the Low-Income Credit and 20% VA EIC when claiming Section B `$800` age 65+/blind exemptions, Age Deduction, or dependent-filer status.
- **Z3 Formal & Fixture Verification**: Verified `params/va.toml` and all 6 `va` fixtures parse via `tomllib`; `python formal/z3/verify_brackets.py` passed (`0` failures); federal-only `t4a check` passed on all 6 `va` fixtures (`0` unread facts, exact federal matches); hand-verified all 4 numeric VA fixtures and both `expected_unsupported` boundary fixtures (`va.form760py`, `va.schedule_osc`).

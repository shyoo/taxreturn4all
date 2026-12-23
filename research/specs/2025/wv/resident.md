# West Virginia Form IT-140: Personal Income Tax Return — TY2025

| | |
|---|---|
| Form | `f_it140` (with `sch_m` — Schedule M and `ftc1` — Schedule FTC-1) |
| Sources | `wv-tax.i_it140.2025`, `wv-tax.sch_m.2025`, `wv-tax.sch_a.2025`, `wv-tax.sch_e.2025`, `wv-tax.ftc1.2025`, `wv-tax.heptc1.2025`, `wv-tax.tax_rate_schedules.2025`, `wv-tax.tax_table.2025` |
| Author | Worker W4c-Stage-A, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached `wv-tax.i_it140.2025`, `wv-tax.sch_m.2025`, `wv-tax.sch_a.2025`, `wv-tax.sch_e.2025`, `wv-tax.ftc1.2025`, `wv-tax.heptc1.2025`, `wv-tax.tax_rate_schedules.2025`, and `wv-tax.tax_table.2025`, `crates/t4a-states-2025/params/wv.toml`, Z3 `[tax_brackets]`, Check 3/6/8 readiness, and all 7 `wv` fixtures (`t4a check` federal-only `7/7` pass). |
| Scope | Partially supported (Tier 1 full-year resident): Form IT-140 full-year resident return, Schedule M U.S./WV obligations interest subtraction (`Line 29`), federal/state retirement exclusions (`Lines 30–33`, `$2,000` TRS/PERS/Federal cap per spouse), TY2025 Social Security subtraction (`100%` up to `$50k`/`$100k` FAGI, `65%` above thresholds on `Line 34`), state tax refund subtraction (`Line 38`), Senior Citizen/Disability deduction (`Line 47`, up to `$8,000` per eligible spouse offset by `Lines 29–34`), out-of-state municipal bond interest addition (`Line 52`), Low-Income Earned Income Exclusion (`Line 5`), `$2,000` personal/dependent/surviving-spouse exemptions (`$500` if zero exemptions), Schedule FTC-1 Family Tax Credit (`Line 9` / `RECAP Line 2`), progressive `2.22% / 2.96% / 3.33% / 4.44% / 4.82%` TY2025 brackets (`Rate Schedule I` and `Rate Schedule II`), withholding and estimated payments. **Unsupported (emits `Diagnostic::unsupported`)**: Nonresident/part-year/special nonresident returns (`wv.schedule_a`), Credit for Income Tax Paid to Another State (`wv.schedule_e`), Senior Citizen Tax Credit (`wv.sctc`, Schedule SCTC-A), Homestead Excess Property Tax Credit (`wv.heptc1`, Schedule HEPTC-1), other Tax Credit Recap / refundable property-tax credits (`wv.recap_credits`), Use Tax (`wv.schedule_ut`, Schedule UT), unclassified tax-exempt municipal interest (`wv.non_wv_muni_interest`), and `wv.unsupported.*` escape hatches. |

## Inputs

Facts this jurisdiction reads:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wv.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`register_tier1_resident_interview`) |
| `wv.estimated_payments` | Money | 2025 estimated payments (`IT-140ES`), prior-year applied overpayment, and extension payments (`WV-4868`) | Form IT-140 Line 16; `i_it140 (2025)` p. 25 |
| `wv.other_state_credit_claimed` | Bool | Claiming Credit for Income Tax Paid to Another State (`Schedule E`) | Interview; Form IT-140 RECAP Line 1 |
| `wv.sctc_claimed` | Bool (optional) | Claiming Senior Citizen Tax Credit for property tax paid (`Schedule SCTC-A`) | Form IT-140 Line 18; `i_it140 (2025)` p. 25, 34 |
| `wv.heptc_claimed` | Bool (optional) | Claiming Homestead Excess Property Tax Credit (`Schedule HEPTC-1`) | Form IT-140 Line 19; `i_it140 (2025)` p. 25 |
| `wv.use_tax_applicable` | Bool (optional) | Reporting West Virginia purchaser's use tax (`Schedule UT`) | Form IT-140 Line 13; `i_it140 (2025)` p. 25 |
| `wv.other_recap_credits_claimed` | Bool (optional) | Claiming other RECAP credits (`Lines 3–20`, e.g., Child & Dependent Care `Line 18`) or Line 17/20/21 property-tax credits | Form IT-140 Lines 9, 17, 20, 21; `i_it140 (2025)` pp. 5, 25 |
| `wv.sch_m.non_wv_muni_interest` | Money (optional) | Interest/dividends on state and local bonds other than West Virginia (`Schedule M Line 52`) | `sch_m (2025)` Line 52; `i_it140 (2025)` p. 29 |
| `wv.sch_m.us_gov_dividends` | Money (optional) | Qualifying U.S. government RIC dividends / WV bond interest not in `1099-INT` Box 3 or `1099-OID` Box 8 (`Schedule M Line 29`) | `sch_m (2025)` Line 29; `i_it140 (2025)` p. 26 |
| `wv.sch_m.fed_law_enf_retirement.{taxpayer,spouse}` | Money (optional) | Taxable federal law enforcement / firefighter retirement benefits (`Schedule M Line 30`) | `sch_m (2025)` Line 30; `i_it140 (2025)` p. 26 |
| `wv.sch_m.wv_police_fire_retirement.{taxpayer,spouse}` | Money (optional) | Taxable WV state/local police, deputy sheriffs', or firemen's retirement (`Schedule M Line 31`, excluding PERS) | `sch_m (2025)` Line 31; `i_it140 (2025)` p. 26 |
| `wv.sch_m.military_retirement.{taxpayer,spouse}` | Money (optional) | Taxable military retirement income (`Schedule M Line 32`) | `sch_m (2025)` Line 32; `i_it140 (2025)` p. 26 |
| `wv.sch_m.wv_trs_pers_retirement.{taxpayer,spouse}` | Money (optional) | Taxable WV Teachers' Retirement (`TRS`) or Public Employees' Retirement (`PERS`) income (`Schedule M Line 33a`) | `sch_m (2025)` Line 33a; `i_it140 (2025)` p. 26 |
| `wv.sch_m.fed_retirement.{taxpayer,spouse}` | Money (optional) | Taxable Federal Retirement Systems (`4 U.S.C. § 111`) income not in Line 30 (`Schedule M Line 33b`) | `sch_m (2025)` Line 33b; `i_it140 (2025)` p. 26 |
| `wv.sch_m.railroad_retirement.{taxpayer,spouse}` | Money (optional) | Taxable U.S. Railroad Retirement Board income included in FAGI (`Schedule M Line 40`) | `sch_m (2025)` Line 40; `i_it140 (2025)` p. 27 |
| `wv.taxpayer.is_disabled` / `wv.spouse.is_disabled` | Bool (optional) | Physician-certified permanent and total disability (`Schedule H` / `Schedule M Line 47b`) | `sch_m (2025)` Line 47b; `i_it140 (2025)` pp. 13, 27 |
| `wv.dependents.count` | Count (optional) | Number of qualifying dependents (defaults to federal qualifying dependents from `us.person.*`) | Form IT-140 Box (c); `i_it140 (2025)` p. 24 |
| `wv.surviving_spouse_exemption` | Bool (optional) | Eligible for surviving spouse exemption within 2 years following spouse's death (`Box (d)`) and/or `Line 48` | Form IT-140 Box (d); `i_it140 (2025)` pp. 21, 24, 28 |
| `wv.unsupported.*` | Any | Escape-hatch marker for out-of-scope Schedule M lines (`35–37`, `39`, `41–46`, `51`, `53–58`), credits, or special statuses | Engine boundary convention |
| `us.filing_status` | Enum | Federal filing status (`single` \| `mfj` \| `mfs` \| `hoh` \| `qss`) | `t4a-fed-2025` |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (age 65+ before end of 2025: born `<= 1960-12-31` for `Schedule M Line 47`) | `i_it140 (2025)` pp. 21, 27 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Dependent on another's return (clears Box `(a)`, sets `Line 6 = $500` when Box `(e) = 0`) | `i_it140 (2025)` p. 24 |
| `us.f1040.l11a` / `us.f1040.l11b` | Money | Federal Adjusted Gross Income (`FAGI`) | `t4a-fed-2025` |
| `us.f1040.l6b` | Money | Federally taxable Social Security benefits | `t4a-fed-2025` |
| `us.f6251.l11` | Money | Federal Alternative Minimum Tax (disallows Schedule FTC-1 if `> $0`) | `t4a-fed-2025`; `ftc1 (2025)` |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in FAGI | `t4a-fed-2025` |
| `us.1099-int.*.box3` / `us.1099-oid.*.box8` | Money | U.S. Savings Bonds & Treasury interest / Treasury OID | `t4a-fed-2025` |
| `us.1099-int.*.box8` | Money | Tax-exempt interest (triggers `wv.non_wv_muni_interest` if `> $0` and `wv.sch_m.non_wv_muni_interest` absent) | `t4a-fed-2025` |
| `us.w2.*` / `us.1099-*.*` / `us.w2g.*` | Docs | WV state withholding (`"WV"`, case-insensitive) and earned income (`W-2 Box 1` + `Schedule C` net earnings) | `t4a-states-common::withholding` |

## Lines

### Form IT-140 & Schedule M: Modifications, Exclusions, Exemptions, and Tax

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wv.f_it140.filing_status` | Filing status | `1` Single, `2` HOH, `3` MFJ, `4` MFS, `5` Widow(er) with dependent child (`qss`) | enum | `i_it140 (2025)` pp. 1, 19, 24 |
| `wv.f_it140.l1` | Federal Adjusted Gross Income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `i_it140 (2025)` pp. 1, 24 |
| `wv.sch_m.l29` | Interest/dividends on U.S. or WV obligations | `sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) + wv.sch_m.us_gov_dividends` | dollars | `sch_m (2025)` Line 29; `i_it140 (2025)` p. 26 |
| `wv.sch_m.l30` | Federal law enforcement / firefighter retirement | `wv.sch_m.fed_law_enf_retirement.{taxpayer,spouse}` | dollars | `sch_m (2025)` Line 30; `i_it140 (2025)` p. 26 |
| `wv.sch_m.l31` | WV state/local police, deputy sheriffs', firemen's retirement | `wv.sch_m.wv_police_fire_retirement.{taxpayer,spouse}` | dollars | `sch_m (2025)` Line 31; `i_it140 (2025)` p. 26 |
| `wv.sch_m.l32` | Military retirement modification | `wv.sch_m.military_retirement.{taxpayer,spouse}` | dollars | `sch_m (2025)` Line 32; `i_it140 (2025)` p. 26 |
| `wv.sch_m.l33` | Other retirement (WV TRS/PERS & Federal Retirement) | Per spouse: `min($2,000, wv_trs_pers_retirement + fed_retirement)`; sum Col A + Col B | dollars | `sch_m (2025)` Line 33; `i_it140 (2025)` p. 26 |
| `wv.sch_m.l34` | Social Security benefits subtraction | If `l1 <= $50,000` (FS `1, 2, 4, 5`) or `l1 <= $100,000` (FS `3`): `us.f1040.l6b` (`100%`). Else: `round_dollars(us.f1040.l6b * 65%)`. | dollars | `sch_m (2025)` Line 34; `i_it140 (2025)` pp. 15, 26; `W. Va. Code § 11-21-12` |
| `wv.sch_m.l38` | Refunds of state and local income taxes | `us.sch1.l1` | dollars | `sch_m (2025)` Line 38; `i_it140 (2025)` p. 27 |
| `wv.sch_m.l40` | Railroad Retirement Board income | `wv.sch_m.railroad_retirement.{taxpayer,spouse}` | dollars | `sch_m (2025)` Line 40; `i_it140 (2025)` p. 27 |
| `wv.sch_m.l47` | Senior citizen or disability deduction | Per spouse born `<= 1960-12-31` or disabled: `max(0, min($8,000, spouse_income_not_in_35_to_46) - sum(spouse_lines_29_to_34))`; sum Col A + Col B | dollars | `sch_m (2025)` Line 47; `i_it140 (2025)` pp. 27–28; `W. Va. Code § 11-21-12` |
| `wv.sch_m.l48` | Surviving spouse deduction | If `wv.surviving_spouse_exemption == true` and qualifying decedent was 65+/disabled: `max(0, $8,000 - sum(lines_29_to_34_and_47))`; else `$0` | dollars | `sch_m (2025)` Line 48; `i_it140 (2025)` p. 28 |
| `wv.sch_m.l50` | Total Subtractions | `l29 + l30 + l31 + l32 + l33 + l34 + l38 + l40 + l47 + l48` | dollars | `sch_m (2025)` Line 50; `i_it140 (2025)` p. 28 |
| `wv.sch_m.l52` | Non-WV state and local bond interest | `wv.sch_m.non_wv_muni_interest` (default `$0`) | dollars | `sch_m (2025)` Line 52; `i_it140 (2025)` p. 29 |
| `wv.sch_m.l59` | Total Additions | `wv.sch_m.l52` (Tier 1; Lines `51, 53–58` unsupported if non-zero) | dollars | `sch_m (2025)` Line 59; `i_it140 (2025)` p. 29 |
| `wv.f_it140.l2` | Additions to income | `wv.sch_m.l59` | dollars | `i_it140 (2025)` pp. 1, 24 |
| `wv.f_it140.l3` | Subtractions from income | `wv.sch_m.l50` | dollars | `i_it140 (2025)` pp. 1, 24 |
| `wv.f_it140.l4` | West Virginia Adjusted Gross Income | `wv.f_it140.l1 + wv.f_it140.l2 - wv.f_it140.l3` | dollars | `i_it140 (2025)` pp. 1, 24 |
| `wv.f_it140.l5` | Low-Income Earned Income Exclusion | If `l1 <= $10,000` (FS `1, 2, 3, 5`) or `l1 <= $5,000` (FS `4`): `max(0, min(l1, earned_income, cap))` where `cap = $10,000` (`$5,000` MFS); else `$0` | dollars | `i_it140 (2025)` pp. 1, 24, 29 |
| `wv.f_it140.exemption_count` | Total Exemptions (`Box e`) | `box_a (1 if not dependent) + box_b (1 if MFJ & spouse not dependent) + box_c (dependents) + box_d (surviving spouse)` | count | `i_it140 (2025)` pp. 1, 24; `W. Va. Code § 11-21-16` |
| `wv.f_it140.l6` | Exemptions deduction | If `exemption_count == 0`: `$500`; else `exemption_count * $2,000` | dollars | `i_it140 (2025)` pp. 1, 24; `W. Va. Code § 11-21-16` |
| `wv.f_it140.l7` | West Virginia Taxable Income | `max(0, wv.f_it140.l4 - wv.f_it140.l5 - wv.f_it140.l6)` | dollars | `i_it140 (2025)` pp. 1, 24 |
| `wv.f_it140.l8` | West Virginia Income Tax | `eval_brackets(wv.f_it140.l7, rate_schedule(FS)).round_dollars()` (`2.22% / 2.96% / 3.33% / 4.44% / 4.82%`) | dollars | `tax_rate_schedules (2025)` p. 35; `i_it140 (2025)` pp. 24–25, 35; `W. Va. Code § 11-21-4h` |

### Form IT-140 & Schedule FTC-1: Credits, Payments, and Summary

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wv.ftc1.l4` | Modified FAGI for Family Tax Credit | `wv.f_it140.l1 + wv.f_it140.l2 + max(0, sum(us.1099-int.*.box8) - wv.sch_m.l52)` | dollars | `ftc1 (2025)` Lines 1–4 |
| `wv.ftc1.l5` | Family Size (`boxes a + b + c`) | `box_a + box_b + box_c` (capped at `8` for table lookup) | count | `ftc1 (2025)` Line 5 |
| `wv.ftc1.l8` | Family Tax Credit | `0` if `l5 == 0` or `us.f6251.l11 > 0`; else `round_dollars(wv.f_it140.l8 * table_pct(FS, min(8, l5), l4))` | dollars | `ftc1 (2025)` Lines 6–8; `i_it140 (2025)` p. 12; `W. Va. Code § 11-21-22` |
| `wv.f_it140.l9` | Credits from Tax Credit Recap Schedule | `wv.ftc1.l8` (Tier 1; Schedule E & other RECAP credits unsupported if claimed) | dollars | `i_it140 (2025)` pp. 2, 5, 25 |
| `wv.f_it140.l10` | Total Income Tax Due | `max(0, wv.f_it140.l8 - wv.f_it140.l9)` | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.f_it140.l14` | Total Amount Due | `wv.f_it140.l10` (Tier 1; penalty `l12` and use tax `l13` = `$0`) | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.f_it140.l15` | West Virginia Income Tax Withheld | `sum_state_withholding("WV")` across W-2, 1099, and W-2G documents | dollars | `i_it140 (2025)` pp. 2, 23, 25 |
| `wv.f_it140.l16` | Estimated Tax Payments | `wv.estimated_payments` (default `$0`) | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.f_it140.l23` | Payments and Refundable Credits | `wv.f_it140.l15 + wv.f_it140.l16` (Tier 1; Lines `17–21` unsupported if claimed) | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.f_it140.l24` | Balance Due | `max(0, wv.f_it140.l14 - wv.f_it140.l23)` | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.f_it140.l25` | Total Overpayment | `max(0, wv.f_it140.l23 - wv.f_it140.l14)` | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.f_it140.l28` | Refund due to you | `wv.f_it140.l25` | dollars | `i_it140 (2025)` pp. 2, 25 |
| `wv.summary.agi` | West Virginia Adjusted Gross Income (summary) | `wv.f_it140.l4` | dollars | `StateSummaryConfig` |
| `wv.summary.total_tax` | West Virginia net tax (summary) | `wv.f_it140.l10` | dollars | `StateSummaryConfig` |
| `wv.summary.refund_or_owed` | West Virginia refund (+) or owed (-) | `wv.f_it140.l23 - wv.f_it140.l14` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **TY2025 Social Security Benefits Phase-Out (`i_it140` pp. 15, 26; `sch_m` Line 34; HB 4880):**
   - If Federal AGI (`wv.f_it140.l1`) is `<= $50,000` (Single, Head of Household, Widow(er), or Married Filing Separately) or `<= $100,000` (Married Filing Jointly), **`100%`** of federally taxable Social Security benefits (`us.f1040.l6b`) is subtracted on Schedule M Line 34.
   - For TY2025, if Federal AGI **exceeds** `$50,000` (Single/HOH/QSS/MFS) or `$100,000` (MFJ), **`65%`** of federally taxable Social Security benefits is subtracted on Schedule M Line 34 (`round_dollars(us.f1040.l6b * 0.65)`). (For TY2026, this becomes `100%` for all FAGI levels.)
2. **Personal Exemptions & Dependent Filer Rule (`i_it140` pp. 1, 24; `W. Va. Code § 11-21-16`):**
   - Each exemption in Boxes `(a)–(d)` grants a `$2,000` deduction on Form IT-140 Line 6.
   - If a taxpayer can be claimed as a dependent on another's return (`us.taxpayer.can_be_claimed_as_dependent == true`), Box `(a)` is blank (`0`), Box `(c)` is `0`, and when Box `(e) == 0`, Form IT-140 Line 6 grants a **`$500`** exemption deduction.
3. **Senior Citizen / Disability Deduction (`sch_m` Line 47, `i_it140` pp. 27–28):**
   - Available per spouse who was age 65 before the end of 2025 (`dob <= 1960-12-31`) or certified permanently and totally disabled (`Schedule H`).
   - Limited to `$8,000` of that spouse's income not excluded on Lines 35–46, **reduced dollar-for-dollar by the sum of Schedule M Lines 29 through 34** for that spouse (including U.S. obligation interest, retirement exclusions, and the TY2025 `100%`/`65%` Social Security subtraction). Jointly owned income (such as joint bank/Treasury interest) is split 50/50 between spouses per `i_it140` p. 28.
4. **Low-Income Earned Income Exclusion (`i_it140` pp. 24, 29):**
   - Available even if claimed as a dependent on someone else's return (`i_it140` p. 29).
   - Eligibility requires `FAGI <= $10,000` (`$5,000` MFS). Exclusion equals `max(0, min(FAGI, earned_income, $10,000))` (`$5,000` cap for MFS), where earned income is wages, salaries, tips, and net self-employment income from Schedule C (excluding interest, dividends, pensions, and Social Security).
5. **Family Tax Credit (`ftc1 (2025)`, `i_it140` p. 12; `W. Va. Code § 11-21-22`):**
   - Requires `boxes (a)+(b)+(c) >= 1` and zero federal AMT (`us.f6251.l11 == $0`).
   - Modified FAGI = `FAGI + Line 2 Additions + tax-exempt interest on Form 1040 not already added on Line 2`.
   - Table 1 (Single/HOH/QSS/MFJ) starts at `100%` up to `base = $15,650 + (min(8, family_size) - 1) * $5,500`, stepping down `10%` for each `$300` band (`0%` above `base + $2,700`). Table 2 (MFS) uses exact half thresholds (`base = $7,825 + (min(8, family_size) - 1) * $2,750`, `$150` bands).
6. **Check 3 (`$0`-Income Readiness) & Check 8 (`wv.scope`):**
   - Check 3: Both `single` and `mfj` full-year residents with `$0` income produce `wv.f_it140.l4 = $0`, `wv.f_it140.l7 = $0`, `wv.f_it140.l10 = $0`, and zero `Error`/`Unsupported` diagnostics.
   - Check 8: `wv.scope` depends on `wv.residency`, `wv.other_state_credit_claimed`, `wv.sctc_claimed`, `wv.heptc_claimed`, `wv.use_tax_applicable`, `wv.other_recap_credits_claimed`, `wv.unsupported.*`, and `us.1099-int.*.box8` (if `> $0` without `wv.sch_m.non_wv_muni_interest`).
7. **Out-of-Scope Boundaries (`Diagnostic::unsupported`):**
   - `wv.residency != "full_year_resident"` -> `wv.schedule_a`
   - `wv.other_state_credit_claimed == true` -> `wv.schedule_e`
   - `wv.sctc_claimed == true` -> `wv.sctc`
   - `wv.heptc_claimed == true` -> `wv.heptc1`
   - `wv.use_tax_applicable == true` -> `wv.schedule_ut`
   - `wv.other_recap_credits_claimed == true` -> `wv.recap_credits`
   - `sum(us.1099-int.*.box8) > 0` without `wv.sch_m.non_wv_muni_interest` -> `wv.non_wv_muni_interest`
   - `wv.unsupported.*` -> `wv.unsupported`

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `tax_rate_schedules (2025)` p. 35 Schedule I example | Single/MFJ taxable income = `$117,635` | `$2,053.50 + 0.0482 * ($117,635 - $60,000) = $4,831.51 -> $4,832` |
| `tax_rate_schedules (2025)` p. 35 Schedule II example | MFS taxable income = `$118,460` | `$1,026.75 + 0.0482 * ($118,460 - $30,000) = $5,290.52 -> $5,291` |
| `fixtures/states/2025/wv/wv-single-w2.toml` | Single WV resident, `$85,000` W-2 (`$3,500` WV withheld) | `wv.f_it140.l4 = 85000`, `wv.f_it140.l6 = 2000`, `wv.f_it140.l7 = 83000`, `wv.f_it140.l8 = 3162`, `wv.summary.refund_or_owed = 338` |
| `fixtures/states/2025/wv/wv-mfj-dependents-ftc.toml` | MFJ WV residents, 2 dependents, `$18,000` + `$15,000` W-2s (`$350` withheld) | `wv.f_it140.l6 = 8000`, `wv.f_it140.l7 = 25000`, `wv.f_it140.l8 = 666`, `wv.ftc1.l8 = 466`, `wv.f_it140.l10 = 200`, `wv.summary.refund_or_owed = 150` |
| `fixtures/states/2025/wv/wv-senior-ss-retirement.toml` | MFJ both 65+, `$24,000` SS (`$20,400` taxable), `$72,000` TP pension (`$5,000` PERS -> `$2,000` Line 33), `$18,000` SP pension | `wv.sch_m.l33 = 2000`, `wv.sch_m.l34 = 13260` (65% of `$20,400`), `wv.sch_m.l47 = 8000` (SP only; TP offset), `wv.f_it140.l4 = 87140`, `wv.f_it140.l7 = 83140`, `wv.f_it140.l8 = 3169` |
| `fixtures/states/2025/wv/wv-investor-treasury.toml` | Single WV resident, `$95,000` W-2, `$2,500` bank int, `$6,000` U.S. Treasury int, `$20,000` LTCG (`$4,000` withheld) | `wv.sch_m.l29 = 6000`, `wv.f_it140.l4 = 117500`, `wv.f_it140.l7 = 115500`, `wv.f_it140.l8 = 4729`, `wv.summary.refund_or_owed = -729` |
| `fixtures/states/2025/wv/wv-low-income-dependent.toml` | Dependent student, Single, `$7,500` W-2 (`$150` WV withheld) | `wv.f_it140.l5 = 7500`, `wv.f_it140.l6 = 500`, `wv.f_it140.l7 = 0`, `wv.f_it140.l10 = 0`, `wv.summary.refund_or_owed = 150` |
| `fixtures/states/2025/wv/wv-part-year-schedule-a-boundary.toml` | Part-year WV resident (`wv.residency = "part_year_resident"`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["wv.schedule_a"]`) |
| `fixtures/states/2025/wv/wv-schedule-e-boundary.toml` | Full-year WV resident claiming Schedule E other-state credit | Emits `Diagnostic::unsupported` (`expected_unsupported = ["wv.schedule_e"]`) |

## Changes from prior year

- **Tax Rate Reduction (`tax_rate_schedules (2025)` p. 35; `W. Va. Code § 11-21-4h`):** Effective Jan. 1, 2025 (2024 2nd Special Session HB 203), rates decreased by 2% across all five brackets from `2.27%–4.92%` (2024) to **`2.22% / 2.96% / 3.33% / 4.44% / 4.82%`** for TY2025.
- **Social Security Phase-Out (`i_it140` pp. 15, 26; `sch_m` Line 34; HB 4880):** For taxpayers exceeding `$50,000` (Single/HOH/QSS/MFS) or `$100,000` (MFJ) FAGI, the decreasing modification increased from `35%` (TY2024) to **`65%`** for TY2025 (becoming `100%` in TY2026).
- **Family Tax Credit (`i_it140` p. 12):** Updated to 2025 federal poverty guideline thresholds (`$15,650` for 1 person, `+$5,500` per additional family member).

## Open questions

- **Tax Table vs. Tax Rate Schedule (`i_it140` pp. 24–25, 35–36; `wv-tax.tax_table.2025`):** Instructions direct non-MFS filers with taxable income under `$100,000` to look up tax in the `$100`-step Tax Table (midpoint-evaluated and rounded to whole dollars). Tier 1 computes exact `Rate Schedule I`/`II` (`eval_brackets(...).round_dollars()`), which matches the Tax Table within `$1–$2` across all `$100` bands (and matches identically at exact `$50` midpoints and above `$100,000`).
- **Form IT-140 vs. Schedule M Line Numbering Typo:** Printed Form IT-140 (Booklet p. 1) Lines 2 and 3 refer to Schedule M Lines "61" and "52", whereas the 2025 Schedule M form itself labels Total Subtractions as **Line 50** and Total Additions as **Line 59** (and Schedule M instructions p. 28 refer to Lines 49–51 and 53–60). The spec follows the actual Schedule M form lines (`Line 50` subtractions, `Line 59` additions).

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/wv-2025.toml`):** `cargo xtask fetch-sources --filter wv-2025.toml` verified all `8/8` primary `tax.wv.gov` PDFs against SHA-256-pinned cached files in `T4A_CACHE_DIR` (note: primary `tax.wv.gov` IT-140 / Schedule M / FTC-1 / Rate Schedules / Tax Table PDFs pin all TY2025 parameters directly without needing legislative site access).
  - **Primary PDFs & `crates/t4a-states-2025/params/wv.toml`:**
    - Verified Form IT-140 (`wv-tax.i_it140.2025` pp. 1–2, 12, 15, 19, 21, 24–29, 34–35) and `wv-tax.tax_rate_schedules.2025` p. 35: TY2025 `2.22% / 2.96% / 3.33% / 4.44% / 4.82%` brackets (`$0/$10k/$25k/$40k/$60k` Rate Schedule I; `$0/$5k/$12.5k/$20k/$30k` Rate Schedule II), cumulative bracket bases (`$222 / $666 / $1,165.50 / $2,053.50` and `$111 / $333 / $582.75 / $1,026.75`), and both official p. 35 worked examples (`$117,635 -> $4,831.51 -> $4,832`; MFS `$118,460 -> $5,290.52 -> $5,291`). Confirmed `wv-tax.tax_table.2025` midpoint rows (`$25,000–$25,060 -> $667` vs Schedule I `$666`; `$83,000–$83,050 -> $3,163` vs Schedule I `$3,162`) are within `$1` of Tier 1's exact Rate Schedule I/II calculation.
    - Verified exemptions (`$2,000` per box `(a)–(d)`, `$500` when Box `(e) == 0` dependent filer, p. 1, 24), TY2025 Social Security subtraction (`100%` up to `$50k`/`$100k` FAGI, `65%` above thresholds on `Schedule M Line 34`, pp. 15, 26), `$2,000` per-spouse WV TRS/PERS & federal retirement cap (`Schedule M Line 33`, p. 26), `$8,000` per-spouse Senior Citizen (`born <= 1960-12-31`, p. 21)/Disability deduction offset dollar-for-dollar by `Lines 29–34` (`Schedule M Line 47`, pp. 27–28, form Box `(c)` referencing `lines 35 to 46`), Low-Income Earned Income Exclusion (`<= $10,000` / `<= $5,000` MFS, p. 29), and all 8 family sizes × 11 bands of Schedule FTC-1 Family Tax Credit Tables 1 & 2 (`$15,650 + (sz-1)*$5,500`, `$300` bands; `$7,825 + (sz-1)*$2,750`, `$150` bands; p. 12).
    - Verified out-of-scope schedules (`wv-tax.sch_a.2025`, `wv-tax.sch_e.2025`, `wv-tax.heptc1.2025`, `RECAP` p. 5, `SCTC-A` p. 34, `UT` p. 43) match `wv.scope` boundaries (`wv.schedule_a`, `wv.schedule_e`, `wv.sctc`, `wv.heptc1`, `wv.schedule_ut`, `wv.recap_credits`, `wv.non_wv_muni_interest`, `wv.unsupported`).
  - **Formal, Monotonicity & Federal-Node Checks:**
    - `python formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and monotonicity for `wv.toml [tax_brackets]` across all 5 filing statuses (`0` failures).
    - Python W-2 monotonicity sweep (`$0..$300,000`, Single, MFJ `0`/`2` deps, MFS) confirmed `0` tax dips for Check 6 (`FTC-1` phases down as income rises, strictly non-decreasing net tax; W-2 has `$0` SS so the `$50k/$100k` SS phaseout does not affect Check 6).
    - Confirmed Check 3 `$0`-income readiness (`wv.f_it140.l4 = $0`, `l7 = $0`, `l10 = $0`) and verified all referenced `us.*` node IDs exist in `crates/t4a-fed-2025/src/rules/` and `crates/t4a-model/src/`.
  - **Fixtures & TOML Checks (`fixtures/states/2025/wv/*.toml`):**
    - Verified `tomllib` parse and quoted string `[expected]` values across `wv-2025.toml`, `params/wv.toml`, and all `7` WV fixtures.
    - Ran federal-only `t4a check` (`jurisdictions = ["us"]` + `us.*` facts/expected) on all `7` WV fixtures: `7/7` passed (`0` failures, `0` unread facts, `0` derived-node fact bugs); hand-verified all WV line expectations and boundary triggers.

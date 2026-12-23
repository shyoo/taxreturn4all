# Alabama Form 40: Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f40` (and `f40.part1`, `f40.part2`, `f40.part3`, `schrs`, `schb`, `schds`, `schhof`) |
| Sources | `aldor.f40.2025`, `aldor.f40bk.2025`, `aldor.f40taxtable.2025`, `aldor.fedinctaxded.2025`, `aldor.schrs.2025`, `aldor.stdded40.2025`, `aldor.schabdc.2025`, `aldor.schdshof.2025`, `aldor.schcr.2025`, `aldor.schw2.2025` |
| Author | Worker W4a-A, 2026-11-21 |
| Verifier | Antigravity (`subagent-W4a-Stage-B-AL-AR-DE-Verifier`), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `aldor.f40.2025`, `aldor.f40bk.2025`, `aldor.f40taxtable.2025` (1,001/1,001 rows verified), `aldor.fedinctaxded.2025`, `aldor.schrs.2025`, `aldor.stdded40.2025`, `aldor.schabdc.2025`, `aldor.schdshof.2025`, `aldor.schcr.2025`, `aldor.schw2.2025`, `crates/t4a-states-2025/params/al.toml`, Z3 `[tax_brackets]`, W-2 monotonicity (`$0..$1M`), conformance readiness (`Check 3` & `Check 8`), and all 6 `al` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Partially supported (Tier 1 full-year resident core): Alabama Gross Income starting point (`Form 40` Lines 5b–8, NOT Federal AGI), W-2 Alabama wages (`Schedule W-2`), taxable interest and dividends (`Schedule B` excluding U.S. obligations and Alabama municipal interest), Part I other income (`Schedule C`/`D`/`E`/`F` pass-throughs, alimony received, and `Schedule RS` retirement income with 100% Social Security / Railroad Retirement / Defined Benefit / military retirement exclusions and `$6,000` per-spouse age-65+ defined contribution retirement exclusion), Part II adjustments (IRA, Keogh/SEP, early withdrawal penalty, alimony paid, HSA, Alabama College Counts 529 up to `$5,000`/`$10,000` MFJ), Sliding-Scale Optional Standard Deduction (`$3,000`–`$2,500` Single, `$8,500`–`$5,000` MFJ, `$4,250`–`$2,500` MFS, `$5,200`–`$2,500` HOF based on Alabama AGI Line 10), **Federal Income Tax Deduction** (`Form 40` Line 12 via Federal Income Tax Deduction Worksheet), Personal Exemption (`$1,500` Single/MFS; `$3,000` MFJ/HOF), Sliding Dependent Exemption (`$1,000` / `$500` / `$300` per dependent by Alabama AGI Line 10), Tax Table (`< $100,000`) and Over-`$100,000` worksheet (`2% / 4% / 5%` statutory brackets), Alabama W-2/1099 withholding and estimated payments, and Amount You Owe / Overpaid / Refund (`Lines 30–35`). Unsupported (must emit `Unsupported` diagnostic): part-year resident (`Form 40` Part-Year) and nonresident (`Form 40NR`), `Schedule A` itemized deductions (`Line 11a`), `Schedule CR` credit for taxes paid to another state / `Schedule OC` credits (`Lines 18, 25`), `Form NOL-85A` (`Line 17`), `Schedule ATP` use tax / catastrophe savings tax / penalties (`Lines 19, 31`), `Schedule CP` composite/PTE payments (`Line 26`), `Schedule DC` donation check-offs (`Line 34`) / `Line 20` campaign fund if claimed, MFS with joint federal return (`Line 12` FAGI ratio allocation), AL-specific depreciation/depletion/passive-loss adjustments, and municipal/county occupational taxes (`al.local_tax_applicable`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `al.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `aldor.f40.2025` p.2 Part IV Line 1; `aldor.f40bk.2025` p.5 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (note: AL maps `qss` to Single Box 1) | `aldor.f40.2025` p.1 Lines 1–4; `aldor.f40bk.2025` p.6 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 65+ on Dec 31, 2025 for Schedule RS `$6,000` exclusion) | `aldor.schrs.2025` p.1 Part II Line 10 |
| `us.spouse.dob` | Date | Spouse date of birth (age 65+ on Dec 31, 2025 for Schedule RS `$6,000` exclusion) | `aldor.schrs.2025` p.2 Part III Line 10 |
| `us.dependents.count` | Integer | Number of qualifying dependents meeting Alabama 50% support and relationship tests (`Schedule DS`) | `aldor.f40.2025` p.2 Part III Line 1; `aldor.f40bk.2025` pp.8, 10 |
| `us.w2.*.box1` / `box15` / `box16` / `box17` | Money / String | Wages, state code `"AL"`, state wages (used if populated for `"AL"`), and AL income tax withheld | `aldor.f40.2025` p.1 Lines 5a–5b; `aldor.f40bk.2025` p.8; `aldor.schw2.2025` |
| `us.1099-int.*.box1` / `box3` | Money | Total interest income and U.S. savings bond/Treasury obligation interest (exempt) | `aldor.f40bk.2025` pp.7, 21–22 |
| `us.1099-int.*.box10` / `us.1099-div.*.box12` | Money | Tax-exempt interest / exempt-interest dividends (non-Alabama municipal interest is taxable) | `aldor.f40bk.2025` pp.7, 21–22 |
| `us.1099-div.*.box1a` | Money | Ordinary dividends | `aldor.f40bk.2025` pp.21–22 |
| `al.schb.non_al_muni_interest` | Money | Non-Alabama state/municipal bond interest and non-AL RIC exempt-interest dividends (default `$0`) | `aldor.f40bk.2025` pp.21–22 |
| `us.1099-r.*` | Document | Retirement distributions (Box 1 gross, Box 2a taxable, Box 7 code, state code `"AL"`, state withheld) | `aldor.schrs.2025`; `aldor.f40bk.2025` pp.13–15 |
| `al.schrs.taxpayer.db_exempt_amount` | Money | Taxpayer Defined Benefit (IRC § 414(j)) / AL TRS/ERS / CSRS / Military pension included in 1099-R Box 2a that is 100% exempt on Schedule RS Part I (default `$0`) | `aldor.f40bk.2025` pp.7, 14; `aldor.schrs.2025` Part I |
| `al.schrs.spouse.db_exempt_amount` | Money | Spouse Defined Benefit / exempt pension included in 1099-R Box 2a on Schedule RS Part I (default `$0`) | `aldor.f40bk.2025` pp.7, 14; `aldor.schrs.2025` Part I |
| `us.sch1.l2a`, `us.schc.l31`, `us.schd.l16`, `us.sch1.l5` (`us.sche.l26` / `us.sche.l41`), `us.schf.l34` | Derived federal nodes | Alimony received, business income, capital gain/loss (note AL allows full capital loss without `$3,000` federal cap), rental/pass-through income, farm income | `aldor.f40.2025` p.2 Part I; `aldor.f40bk.2025` pp.13–15, 23–24 |
| `us.sch1.l20`, `us.sch1.l16`, `us.sch1.l18`, `us.sch1.l19a`, `us.sch1.l13`, `us.sch1.l17` | Derived federal nodes | Traditional IRA deduction, Keogh/SEP, early withdrawal penalty, alimony paid, HSA deduction, SE health insurance | `aldor.f40.2025` p.2 Part II; `aldor.f40bk.2025` pp.15–16 |
| `al.part2.l8.college_counts_529` | Money | Contributions to Alabama College Counts 529 or PACT (capped at `$5,000` / `$10,000` MFJ; default `$0`) | `aldor.f40.2025` p.2 Part II Line 8; `aldor.f40bk.2025` p.16 |
| `us.f1040.l22`, `us.f8960.l17`, `us.f1040.l27a`, `us.f1040.l28`, `us.f1040.l29`, `us.f1040.l30`, `us.sch3.l13a` | Derived federal nodes | Inputs to the Alabama Federal Income Tax Deduction Worksheet (Form 40 Line 12) | `aldor.fedinctaxded.2025`; `aldor.f40bk.2025` p.31 |
| `al.mfs_joint_federal_return` | Boolean | Filing separate AL return while filing joint federal return (triggers FAGI ratio `Unsupported`; default `false`) | `aldor.f40bk.2025` p.8 |
| `al.itemizes_deductions` | Boolean | Elects Alabama Schedule A itemized deductions (independent of federal election; default `false`) | `aldor.f40.2025` p.1 Line 11; `aldor.f40bk.2025` p.8 |
| `al.estimated_payments` | Money | 2025 AL estimated tax payments and automatic extension payments (`Form 40V`; default `$0`) | `aldor.f40.2025` p.1 Line 23; `aldor.f40bk.2025` p.11 |
| `al.other_state_credit_claimed` | Boolean | Claiming `Schedule CR` credit for taxes paid to another state (default `false`) | `aldor.f40.2025` p.1 Line 18; `aldor.f40bk.2025` pp.10, 22 |
| `al.local_tax_applicable` | Boolean | Subject to separate Alabama city/county municipal occupational tax (default `false`) | `aldor.f40bk.2025` pp.8, 19 |
| `al.f40.l33.apply_to_estimated_tax` | Money | Overpayment credited to 2026 AL estimated tax (default `$0`) | `aldor.f40.2025` p.1 Line 33; `aldor.f40bk.2025` p.12 |

## Lines

### Form 40 Page 1 — Filing Status, Income, Deductions, Tax, Payments & Refund/Due

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `al.f40.l1..l4` | Filing Status & Personal Exemption Box | Maps `us.filing_status`: `single`/`qss` -> Box `1` (`$1,500`), `mfj` -> Box `2` (`$3,000`), `mfs` -> Box `3` (`$1,500`), `hoh` -> Box `4` (`$3,000`) | dollars | `aldor.f40.2025` p.1 Lines 1–4; `aldor.f40bk.2025` p.6 |
| `al.f40.l5a` | Alabama Income Tax Withheld (Sch. W-2, l18 col G) | `round_dollars(sum_state_w2_withholding("AL") + sum_state_1099_withholding("AL"))` (via `Schedule W-2` Line 18) | dollars | `aldor.f40.2025` p.1 Line 5a; `aldor.schw2.2025` |
| `al.f40.l5b` | Wages, salaries, tips, etc. (Sch. W-2, l18 col I+J) | `round_dollars(sum_al_w2_wages)` (uses `box16` where state `"AL"`, fallback `box1` for full-year AL residents with out-of-state W-2) | dollars | `aldor.f40.2025` p.1 Line 5b; `aldor.f40bk.2025` p.8 |
| `al.f40.l6` | Interest and dividend income (Sch. B if > $1,500) | `round_dollars(sum(1099-int.box1) + sum(1099-div.box1a) + al.schb.non_al_muni_interest)` (`1099-int.box3` U.S. obligations are exempt and excluded) | dollars | `aldor.f40.2025` p.1 Line 6; `aldor.f40bk.2025` pp.8, 21–22 |
| `al.f40.l7` | Other income (Page 2, Part I, Line 8) | `al.f40.part1.l8` | dollars | `aldor.f40.2025` p.1 Line 7 |
| `al.f40.l8` | Total income | `l5b + l6 + l7` | dollars | `aldor.f40.2025` p.1 Line 8 |
| `al.f40.l9` | Total adjustments to income (Page 2, Part II, Line 16) | `al.f40.part2.l16` | dollars | `aldor.f40.2025` p.1 Line 9 |
| `al.f40.l10` | Adjusted gross income (Alabama AGI) | `l8 - l9` | dollars | `aldor.f40.2025` p.1 Line 10; `aldor.f40bk.2025` p.8 |
| `al.f40.l11` | Standard Deduction (or Itemized Deductions) | If `al.itemizes_deductions`: `Unsupported` in Tier 1; else sliding-scale lookup by `l10` (`al.f40.l10`) from `aldor.stdded40.2025` (Box `b`) | dollars | `aldor.f40.2025` p.1 Line 11; `aldor.f40bk.2025` pp.8–9; `aldor.stdded40.2025` |
| `al.f40.l12` | Federal tax deduction | `al.f40.ws.fed_tax_ded.l6` (`max(0, (us.f1040.l22 + us.f8960.l17) - (EIC + ACTC + AOTC + Adopt + F2439))`); `Unsupported` if `mfs` filing joint federal return | dollars | `aldor.f40.2025` p.1 Line 12; `aldor.fedinctaxded.2025`; `aldor.f40bk.2025` pp.8, 31 |
| `al.f40.l13` | Personal exemption | `$1,500` (Box 1 Single / Box 3 MFS), `$3,000` (Box 2 MFJ / Box 4 HOF) | dollars | `aldor.f40.2025` p.1 Line 13; `aldor.f40bk.2025` pp.6, 8 |
| `al.f40.l14` | Dependent exemption (Page 2, Part III, Line 2) | `al.f40.part3.l2` (`us.dependents.count * tier(l10)`) | dollars | `aldor.f40.2025` p.1 Line 14; `aldor.f40bk.2025` p.10 |
| `al.f40.l15` | Total deductions | `l11 + l12 + l13 + l14` | dollars | `aldor.f40.2025` p.1 Line 15 |
| `al.f40.l16` | Taxable income | `max(0, l10 - l15)` (displayed floored at `0` for tax computation) | dollars | `aldor.f40.2025` p.1 Line 16 |
| `al.f40.l17` | Income Tax due | If `l16 < 100000`: Form 40 Tax Table midpoint lookup (`$0–$50 -> $0`, `$50–$100 -> $1`, `$100` buckets rounded to dollars); else `$4,958 + round_dollars((l16 - 100000) * 5%)` (`1/3/4`) or `$4,918 + round_dollars((l16 - 100000) * 5%)` (`2` MFJ) | dollars | `aldor.f40.2025` p.1 Line 17; `aldor.f40bk.2025` pp.10, 25–30; `aldor.f40taxtable.2025` |
| `al.f40.l18` | Net tax due Alabama | `l17` in Tier 1 (`Unsupported` if `Schedule OC` / `Schedule CR` credits claimed) | dollars | `aldor.f40.2025` p.1 Line 18; `aldor.f40bk.2025` p.10 |
| `al.f40.l19..l20b` | Additional taxes (ATP) & Election Campaign Fund | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `aldor.f40.2025` p.1 Lines 19–20b |
| `al.f40.l21` | Total tax liability and voluntary contribution | `l18 + l19 + l20a + l20b` | dollars | `aldor.f40.2025` p.1 Line 21 |
| `al.f40.l22` | Alabama income tax withheld | `l5a` | dollars | `aldor.f40.2025` p.1 Line 22 |
| `al.f40.l23` | 2025 estimated tax payments / extension | `round_dollars(al.estimated_payments)` | dollars | `aldor.f40.2025` p.1 Line 23 |
| `al.f40.l24..l26` | Amended payments, Refundable Credits (OC), PTE (CP) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `aldor.f40.2025` p.1 Lines 24–26 |
| `al.f40.l27` | Total payments | `l22 + l23 + l24 + l25 + l26` | dollars | `aldor.f40.2025` p.1 Line 27 |
| `al.f40.l28..l29` | Previous refund (amended) & Adjusted Total Payments | `l28 = 0`, `l29 = l27 - l28` | dollars | `aldor.f40.2025` p.1 Lines 28–29 |
| `al.f40.l30` | AMOUNT YOU OWE | `max(0, l21 - l29 + l31)` | dollars | `aldor.f40.2025` p.1 Line 30; `aldor.f40bk.2025` p.12 |
| `al.f40.l31` | Penalties (Schedule ATP Part II) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `aldor.f40.2025` p.1 Line 31 |
| `al.f40.l32` | AMOUNT OVERPAID | `max(0, l29 - l21)` | dollars | `aldor.f40.2025` p.1 Line 32; `aldor.f40bk.2025` p.12 |
| `al.f40.l33` | Applied to 2026 estimated tax | `min(l32, round_dollars(al.f40.l33.apply_to_estimated_tax))` | dollars | `aldor.f40.2025` p.1 Line 33 |
| `al.f40.l34` | Total Donation Check-offs (Schedule DC) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `aldor.f40.2025` p.1 Line 34 |
| `al.f40.l35` | REFUNDED TO YOU | `max(0, l32 - l31 - l33 - l34)` | dollars | `aldor.f40.2025` p.1 Line 35; `aldor.f40bk.2025` p.12 |

### Form 40 Page 2 — Parts I, II, III & Schedule RS

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `al.f40.part1.l1` | Alimony received | `round_dollars(us.sch1.l2a)` | dollars | `aldor.f40.2025` p.2 Part I Line 1 |
| `al.f40.part1.l2` | Business income or (loss) (Fed Sch. C) | `round_dollars(us.schc.l31)` | dollars | `aldor.f40.2025` p.2 Part I Line 2 |
| `al.f40.part1.l3` | Gain or (loss) from sale of stocks, bonds, etc. (Sch. D) | `round_dollars(us.schd.l16)` (entire gain taxable and entire loss deductible in year incurred; no `$3,000` federal limit) | dollars | `aldor.f40.2025` p.2 Part I Line 3; `aldor.f40bk.2025` p.23 |
| `al.f40.part1.l4` | Retirement Income (Schedule RS Part IV Line 3) | `al.schrs.part4.l3` (`max(0, primary_taxable - primary_excl_6000) + max(0, spouse_taxable - spouse_excl_6000)`) | dollars | `aldor.f40.2025` p.2 Part I Line 4; `aldor.schrs.2025` |
| `al.f40.part1.l5` | Rents, royalties, partnerships, estates, trusts (Sch. E) | `round_dollars(us.sch1.l5)` (`us.sche.l26` / `us.sche.l41`) | dollars | `aldor.f40.2025` p.2 Part I Line 5 |
| `al.f40.part1.l6` | Farm income or (loss) (Fed Sch. F) | `round_dollars(us.schf.l34)` | dollars | `aldor.f40.2025` p.2 Part I Line 6 |
| `al.f40.part1.l7` | Other income (excluding SS & unemployment) | Other taxable income (note: Social Security and unemployment compensation are 100% exempt) | dollars | `aldor.f40.2025` p.2 Part I Line 7; `aldor.f40bk.2025` pp.7, 15 |
| `al.f40.part1.l8` | Total other income | `sum(part1.l1..=l7)` -> flows to `al.f40.l7` | dollars | `aldor.f40.2025` p.2 Part I Line 8 |
| `al.f40.part2.l1a..l15` | Adjustments to Income | IRA (`us.sch1.l20` if AL AGI within limits), Keogh/SEP (`us.sch1.l16`), early withdrawal penalty (`us.sch1.l18`), alimony paid (`us.sch1.l19a`), SE health ins (`us.sch1.l17`), AL College Counts 529 (`min(al.part2.l8.college_counts_529, 5000 or 10000)`), HSA (`us.sch1.l13`) | dollars | `aldor.f40.2025` p.2 Part II; `aldor.f40bk.2025` pp.15–16 |
| `al.f40.part2.l16` | Total adjustments | `sum(part2.l1a..=l15)` -> flows to `al.f40.l9` | dollars | `aldor.f40.2025` p.2 Part II Line 16 |
| `al.f40.part3.l1` | Total number of dependents (Schedule DS Line 1b) | `us.dependents.count` | integer | `aldor.f40.2025` p.2 Part III Line 1 |
| `al.f40.part3.l2` | Dependent exemption allowed | `part3.l1 * ($1,000 if l10 <= 50000; $500 if 50001 <= l10 <= 100000; $300 if l10 > 100000)` | dollars | `aldor.f40.2025` p.2 Part III Line 2; `aldor.f40bk.2025` p.10 |
| `al.schrs.part2.l10` / `part3.l10` | Age 65+ DC Retirement Exclusion | For each spouse age >= 65 on Dec 31, 2025: `min(spouse_taxable_dc_retirement, $6,000)`; else `$0` | dollars | `aldor.schrs.2025` pp.1–2; Code of Ala. § 40-18-19(a)(13) |

## Conditions and edge cases

1. **Gross Income Starting Point — NOT Federal AGI (`aldor.f40.2025` p.1; `aldor.f40bk.2025` pp.7–8)**:
   - Alabama computes Form 40 Line 10 (Alabama AGI) from the ground up starting with Alabama-taxable wages, interest, dividends, and Part I other income less Part II adjustments.
   - **100% Exempt Income**: Federal Social Security benefits, Railroad Retirement benefits, unemployment compensation, state income tax refunds, interest on U.S. government obligations (`1099-int.box3`), interest on Alabama state/municipal obligations, military retirement pay, AL TRS/ERS/JRS pensions, federal CSRS/FERS pensions, and IRC § 414(j) Defined Benefit pension plans (`Schedule RS Part I`).
   - **Non-Alabama Municipal Bond Interest**: Interest on municipal bonds of states other than Alabama is **taxable** (`aldor.f40bk.2025` p.21).
   - **Capital Gains & Losses (`aldor.f40bk.2025` p.23)**: Entire capital gain is taxable (no preferential LTCG rate) and entire capital loss is deductible in the year incurred (no `$3,000` federal limitation and no federal capital loss carryover).
2. **Schedule RS `$6,000` Age-65+ DC Retirement Exclusion (`aldor.schrs.2025` pp.1–2; Code of Ala. § 40-18-19(a)(13))**:
   - Each spouse age 65 or older on December 31, 2025 (`year(dob) <= 1960`) receives up to `$6,000` exclusion against their own taxable defined contribution / IRA / non-exempt retirement distributions (`Schedule RS` Part II Line 10 and Part III Line 10). Up to `$12,000` total on a joint return if both spouses are 65+ and each has `>= $6,000` of taxable retirement income.
   - Note: Alabama's temporary hourly overtime pay exemption (`Act 2023-421` / `Act 2024-437`) expired June 30, 2025; exempt pre-July 2025 overtime is excluded from W-2 Box 16 by the employer.
3. **Sliding-Scale Optional Standard Deduction (`aldor.f40bk.2025` pp.8–9; `aldor.stdded40.2025`)**:
   - Based on Alabama AGI (`Form 40 Line 10`), NOT Federal AGI, using the 21-tier lookup table in `crates/t4a-states-2025/params/al.toml`:
     - Single: `$3,000` (`$0–$25,999`) stepping down `$25` per `$500` to `$2,500` (`$35,500+`).
     - MFJ: `$8,500` (`$0–$25,999`) stepping down `$175` per `$500` to `$5,000` (`$35,500+`).
     - MFS: `$4,250` (`$0–$12,999`) stepping down `$88` per `$250` (`$2,578` at `$17,500–$17,749`), floored at `$2,500` (`$17,750+`).
     - Head of Family: `$5,200` (`$0–$25,999`) stepping down `$135` per `$500` to `$2,500` (`$35,500+`).
   - Independent of the federal standard/itemized deduction election (`us.f1040.itemizes` does NOT force Alabama itemizing).
4. **Federal Income Tax Deduction (`aldor.fedinctaxded.2025`; `aldor.f40bk.2025` p.31)**:
   - Deductible on Form 40 Line 12: `(Form 1040 Line 22 + Form 8960 Line 17) - (EIC Line 27a + ACTC Line 28 + AOTC Line 29 + Refundable Adoption Credit Line 30 + Form 2439 Sch 3 Line 13a)`, floored at `$0`.
   - Note the form's bold warning: *"DO NOT ENTER THE FEDERAL TAX WITHHELD FROM YOUR FORM W-2(S)"* — the deduction is net federal tax liability, not withholding!
5. **Filing Status Mapping & `QSS` (`aldor.f40bk.2025` p.6)**:
   - Alabama Form 40 has only 4 filing statuses (`1 = Single`, `2 = MFJ`, `3 = MFS`, `4 = HOF`).
   - Page 6 explicitly states Head of Family applies only if the individual *"is not a surviving spouse"*. Accordingly, federal `qss` maps to `Box 1 (Single)` (`$1,500` personal exemption, Single standard deduction chart, and Single `2%/4%/5%` brackets).
6. **Tax Table (`< $100,000`) vs Over-`$100,000` Worksheet (`aldor.f40bk.2025` pp.25–30)**:
   - Statutory marginal rates (`Code of Ala. § 40-18-5`): `2%` first `$500` (`$1,000` MFJ), `4%` next `$2,500` (`$5,000` MFJ), `5%` over `$3,000` (`$6,000` MFJ).
   - For taxable income `< $100,000`: Form 40 Line 17 uses the Tax Table: `$0–$49` -> `$0`; `$50–$99` -> `$1`; `$100` intervals (`[k, k+100)`) evaluated at midpoint `k + $50` and rounded to whole dollars (e.g., `$99,900–$99,999` -> midpoint `$99,950` -> `$4,958` Single / `$4,918` MFJ).
   - For taxable income `>= $100,000` (Form 40 Booklet p.30 `"Over $100,000.00"` worksheet): `Single/MFS/HOF = $4,958 + round_dollars((TI - 100000) * 5%)`; `MFJ = $4,918 + round_dollars((TI - 100000) * 5%)`.
7. **Check 3 (`$0`-Income Readiness) & Check 8 (`al.scope` Boundaries)**:
   - All optional Tier 1 flags (`al.other_state_credit_claimed`, `al.local_tax_applicable`, `al.itemizes_deductions`) default to `false`, and optional money inputs default to `$0`, so a baseline full-year resident return with `$0` income computes `total_tax = $0` with zero `Error` or `Unsupported` diagnostics.
   - `al.scope` emits `Unsupported` when:
     - `al.residency != "full_year_resident"` (part-year or Form 40NR nonresident)
     - `al.itemizes_deductions == true` (Schedule A)
     - `al.other_state_credit_claimed == true` (Schedule CR / OC)
     - `al.local_tax_applicable == true` (municipal/county occupational tax)
     - `us.filing_status == "mfs"` and `al.mfs_joint_federal_return == true` (FAGI allocation)
     - Any non-tier-1 claim (`al.unsupported.*`, Schedule ATP, Schedule CP, Schedule OC, Form NOL-85A).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic single W-2 (`fixtures/states/2025/al/al-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, AL withheld `$3,000`, Fed Line 22 `$7,955` | `al.f40.l10` = `$75,000`, `al.f40.l11` = `$2,500`, `al.f40.l12` = `$7,955`, `al.f40.l13` = `$1,500`, `al.f40.l16` = `$63,045`, `al.f40.l17` = `$3,113`, `al.f40.l30` = `$113` |
| Synthetic MFJ + 2 dependents (`fixtures/states/2025/al/al-mfj-dependents.toml`) | MFJ, W-2 wages `$95,000`, 2 dependents, AL withheld `$3,500`, Fed Line 22 `$2,746` | `al.f40.l10` = `$95,000`, `al.f40.l11` = `$5,000`, `al.f40.l12` = `$2,746`, `al.f40.l13` = `$3,000`, `al.f40.l14` = `$1,000` (`2 * $500`), `al.f40.l16` = `$83,254`, `al.f40.l17` = `$4,083`, `al.f40.l30` = `$583` |
| Synthetic senior retirement + SS (`fixtures/states/2025/al/al-senior-retirement.toml`) | MFJ, both age 67, SS `$36,000` (exempt), 1099-R IRA `$20,000` (primary) + `$10,000` (spouse), AL withheld `$500` | `al.f40.part1.l4` = `$18,000` (`($20k-$6k) + ($10k-$6k)`), `al.f40.l10` = `$18,000`, `al.f40.l11` = `$8,500`, `al.f40.l13` = `$3,000`, `al.f40.l16` = `$6,500`, `al.f40.l17` = `$248`, `al.f40.l35` = `$252` |

## Changes from prior year

- **Overtime pay exemption expired (`Act 2023-421` / `Act 2024-437`)**: The temporary Alabama gross income exclusion for full-time hourly overtime pay expired June 30, 2025 (pre-July 2025 exempt overtime is already excluded from W-2 Box 16).
- **Sound Money Tax Neutrality Act (`aldor.f40bk.2025` p.2, Act 2024-0447)**: Effective Jan 1, 2025, net capital gains from exchanging precious metal bullion are excluded from Alabama gross income.
- **Qualified Vehicle Loan Interest (`aldor.f40bk.2025` p.2, Code of Ala. § 40-18-15)**: Added Schedule A Line 11a–c deduction for 2025–2028 (out of Tier 1 scope when itemizing).

## Open questions

- **Schedule RS Defined Benefit vs Defined Contribution Identification**: `Form 1099-R` does not carry a standardized box distinguishing IRC § 414(j) defined benefit plans from defined contribution plans. Tier 1 relies on `al.schrs.taxpayer.db_exempt_amount` / `al.schrs.spouse.db_exempt_amount` (defaulting to `$0`, i.e., treating 1099-R taxable distributions as eligible for the `$6,000` age-65+ exclusion unless marked as an exempt DB/public/military pension).
- **Municipal / County Occupational Taxes (`al.local_tax_applicable`)**: Cities such as Birmingham, Bessemer, Gadsden, and Macon County impose local occupational taxes withheld on W-2 Box 19 that are filed separately from Form 40 (`aldor.f40bk.2025` p.8). Tier 1 emits `Unsupported` when `al.local_tax_applicable == true`.

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W4a-Stage-B-AL-AR-DE-Verifier`):**
  - **Sources (`research/sources/al-2025.toml`):** `cargo xtask fetch-sources --filter al-2025.toml` verified `10/10` `aldor.*.2025` primary Alabama sources against SHA-256 hashes in `$T4A_CACHE_DIR`.
  - **Primary PDF & Parameter Audit (`crates/t4a-states-2025/params/al.toml`):** Independently checked cached `aldor.f40.2025.pdf` (pp.1–2), `aldor.f40bk.2025.pdf` (pp.5–16, 21–24, 30–31), `aldor.stdded40.2025.pdf`, `aldor.fedinctaxded.2025.pdf`, `aldor.schrs.2025.pdf`, and all `1,001/1,001` rows of `aldor.f40taxtable.2025.pdf` (`0` mismatches vs midpoint formula; `$0–$49 -> $0`, `$50–$99 -> $1`, `<$100k` midpoint, `>=$100k` `$4,958`/`$4,918 + 5%`). Verified gross income starting point (`Form 40` Lines 5b–10), sliding standard deduction (`$3,000–$2,500` / `$8,500–$5,000` / `$4,250–$2,500` / `$5,200–$2,500`), Federal Income Tax Deduction (`us.f1040.l22 + us.f8960.l17 - refundable credits`), `$1,500/$3,000` personal & `$1,000/$500/$300` dependent exemptions, and `100%` SS/DB/military + `$6,000` age-65+ DC retirement exclusions. Note: ADOR's printed standard deduction chart (`aldor.stdded40.2025.pdf` & `aldor.f40bk.2025` p.9) has a print typo `$25,500 – $26,999` on row 3 of the Single column; `al.toml` cleanly uses `up_to = "26999"` (`$26,500–$26,999`).
  - **Federal Node ID Alignment:** Cross-checked all `us.*` IDs against `crates/t4a-fed-2025/src/rules/` and fixed `us.schc.l31`, `us.schd.l16`, `us.sch1.l5` (`us.sche.l26`/`l41`), `us.schf.l34`, `us.sch1.l16` for Keogh/SEP (replacing `us.sch1.l15` which is deductible SE tax), and `al.mfs_joint_federal_return` (for the MFS-with-joint-federal-return FAGI allocation boundary).
  - **Formal, Monotonicity & Fixture Checks:** `python formal/z3/verify_brackets.py` passed `[tax_brackets]` across `$0..$10^9`; W-2 monotonicity (`$0..$1M`, 57 points, Single & MFJ including Federal Income Tax Deduction) passed with 0 dips; all 6 `fixtures/states/2025/al/*.toml` passed `tomllib` quoted-string checks, hand-recomputation, and federal-only `t4a check` (`6/6` pass); confirmed Check 3 `$0`-income defaults and Check 8 `al.scope` refusal gates.

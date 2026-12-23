# Schedule 1 (Form 1040): Additional Income and Adjustments to Income — TY2025

| | |
|---|---|
| Form | `sch1` |
| Sources | `irs.f1040s1.2025`, `irs.i1040gi.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Part I common income items (state tax refunds, business income from Schedule C, capital/other gains, rental/pass-through from Schedule E, unemployment compensation, gambling winnings, Alaska Permanent Fund dividends, jury duty pay, prizes/awards, hobby income, digital assets ordinary income, taxable scholarship, other income line 8z). Part II common adjustments (educator expenses, HSA deduction integration from Form 8889, deductible part of SE tax from Schedule SE, self-employed health insurance deduction, early withdrawal penalties, traditional IRA deduction, student loan interest deduction). Unsupported for Phase 1: Form 2555 foreign income exclusion/deduction, Form 8853 Archer MSA, Form 2106, Form 3903 moving expenses, farm income (Schedule F), Section 951/951A, Section 461(l), pre-2019 alimony, and complex other adjustments lines 24d-24k. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.sch1.1099k_error_amount` | Money | Form 1099-K amounts reported in error or personal items sold at loss | f1040s1 (2025) top |
| `us.1099g.*.box2` | Money | State or local income tax refunds, credits, or offsets | f 1099-G box 2 |
| `us.prior_year.itemized_deductions` | Boolean | True if taxpayer itemized deductions on Schedule A in 2024 | i1040gi (2025) p.88-89 |
| `us.schc.net_profit_loss` | Money | Net profit or loss from Schedule C | Schedule C line 31 |
| `us.sche.total_income_loss` | Money | Total income or loss from Schedule E | Schedule E line 26 / 41 |
| `us.1099g.*.box1` | Money | Unemployment compensation | f 1099-G box 1 |
| `us.unemployment_repaid_2025` | Money | Repayment of 2025 unemployment overpayment | i1040gi (2025) p.90 |
| `us.gambling.winnings` | Money | Gambling winnings (including Form W-2G box 1) | i1040gi (2025) p.90 |
| `us.cancellation_of_debt` | Money | Taxable cancellation of debt (Form 1099-C) | i1040gi (2025) p.90 |
| `us.f8889.income` | Money | Taxable HSA distributions and failure to remain eligible | Form 8889 line 16, 17b, 21 |
| `us.alaska_permanent_fund_dividends` | Money | Alaska Permanent Fund dividends | i1040gi (2025) p.91 |
| `us.jury_duty_pay` | Money | Jury duty pay received | i1040gi (2025) p.91 |
| `us.prizes_and_awards` | Money | Prizes, awards, contest winnings | i1040gi (2025) p.91 |
| `us.hobby_income` | Money | Activity not engaged in for profit income (gross) | i1040gi (2025) p.91 |
| `us.stock_options_ordinary_income` | Money | Stock options ordinary income not on Form W-2 | i1040gi (2025) p.91 |
| `us.personal_property_rental_income` | Money | Income from rental of personal property for profit | i1040gi (2025) p.91 |
| `us.taxable_scholarships_not_on_w2` | Money | Taxable scholarship and fellowship grants | i1040gi (2025) p.92 |
| `us.digital_assets.ordinary_income` | Money | Ordinary income from digital assets (mining, staking, airdrops) | i1040gi (2025) p.92 |
| `us.sch1.l8z.type` | String | Description of other income | i1040gi (2025) p.93 |
| `us.sch1.l8z.amount` | Money | Amount of other income | i1040gi (2025) p.93 |
| `us.taxpayer.is_eligible_educator` | Boolean | Taxpayer is K-12 teacher/instructor (>= 900 hours) | i1040gi (2025) p.93-94 |
| `us.taxpayer.educator_expenses` | Money | Qualified unreimbursed expenses paid by taxpayer | i1040gi (2025) p.94 |
| `us.spouse.is_eligible_educator` | Boolean | Spouse is eligible educator (MFJ) | i1040gi (2025) p.94 |
| `us.spouse.educator_expenses` | Money | Qualified unreimbursed expenses paid by spouse | i1040gi (2025) p.94 |
| `us.f8889.deduction` | Money | HSA deduction from Form 8889 line 13 | Form 8889 line 13 |
| `us.schse.deductible_part` | Money | Deductible part of self-employment tax (50%) | Schedule SE Part I line 13 |
| `us.self_employed_sep_simple_qualified` | Money | Contributions to SEP, SIMPLE, or qualified plans | i1040gi (2025) p.95-96 |
| `us.self_employed_health_insurance_premiums`| Money | Health insurance premiums paid by self-employed person | i1040gi (2025) p.96 |
| `us.1099int.*.box2` | Money | Early withdrawal penalty on savings | f 1099-INT box 2 |
| `us.ira_contributions.taxpayer` | Money | Traditional IRA contributions made for 2025 | i1040gi (2025) p.97-98 |
| `us.ira_contributions.spouse` | Money | Traditional IRA contributions made for spouse for 2025 | i1040gi (2025) p.97-98 |
| `us.taxpayer.covered_by_workplace_plan` | Boolean | Taxpayer covered by retirement plan at work (W-2 box 13) | i1040gi (2025) p.97 |
| `us.spouse.covered_by_workplace_plan` | Boolean | Spouse covered by retirement plan at work (W-2 box 13) | i1040gi (2025) p.97 |
| `us.1098e.*.box1` | Money | Student loan interest received by lender | f 1098-E box 1 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch1.l1` | Taxable refunds of state/local taxes | Taxable amount per State and Local Income Tax Refund Worksheet | dollars | i1040gi (2025) p.88-90, Line 1 |
| `us.sch1.l2a` | Alimony received | Pre-2019 divorce decree alimony | dollars | i1040gi (2025) p.90, Line 2a |
| `us.sch1.l3` | Business income or (loss) | `us.schc.net_profit_loss` | dollars | i1040gi (2025) p.90, Line 3 |
| `us.sch1.l4` | Other gains or (losses) | Form 4797 line 18b / Form 4684 line 38b | dollars | i1040gi (2025) p.90, Line 4 |
| `us.sch1.l5` | Rental real estate, royalties, S corps | `us.sche.total_income_loss` | dollars | i1040gi (2025) p.90, Line 5 |
| `us.sch1.l6` | Farm income or (loss) | Schedule F line 34 | dollars | i1040gi (2025) p.90, Line 6 |
| `us.sch1.l7` | Unemployment compensation | max(0, Σ `us.1099g.*.box1` - `us.unemployment_repaid_2025`) | dollars | i1040gi (2025) p.90, Line 7 |
| `us.sch1.l8a` | Net operating loss | NOL carryover deduction (entered as negative) | dollars | i1040gi (2025) p.90, Line 8a |
| `us.sch1.l8b` | Gambling winnings | `us.gambling.winnings` | dollars | i1040gi (2025) p.90, Line 8b |
| `us.sch1.l8c` | Cancellation of debt | `us.cancellation_of_debt` | dollars | i1040gi (2025) p.90, Line 8c |
| `us.sch1.l8d` | Foreign earned income exclusion | Form 2555 line 45 (entered as negative) | dollars | i1040gi (2025) p.91, Line 8d |
| `us.sch1.l8e` | Income from Form 8853 | Form 8853 Archer MSA taxable distributions | dollars | i1040gi (2025) p.91, Line 8e |
| `us.sch1.l8f` | Income from Form 8889 | `us.f8889.income` | dollars | i1040gi (2025) p.91, Line 8f |
| `us.sch1.l8g` | Alaska Permanent Fund dividends | `us.alaska_permanent_fund_dividends` | dollars | i1040gi (2025) p.91, Line 8g |
| `us.sch1.l8h` | Jury duty pay | `us.jury_duty_pay` | dollars | i1040gi (2025) p.91, Line 8h |
| `us.sch1.l8i` | Prizes and awards | `us.prizes_and_awards` | dollars | i1040gi (2025) p.91, Line 8i |
| `us.sch1.l8j` | Activity not engaged in for profit | `us.hobby_income` | dollars | i1040gi (2025) p.91, Line 8j |
| `us.sch1.l8k` | Stock options | `us.stock_options_ordinary_income` | dollars | i1040gi (2025) p.91, Line 8k |
| `us.sch1.l8l` | Personal property rental income | `us.personal_property_rental_income` | dollars | i1040gi (2025) p.91, Line 8l |
| `us.sch1.l8m` | Olympic/Paralympic medals & prizes | Value of medals/prizes (subject to AGI phaseout) | dollars | i1040gi (2025) p.91, Line 8m |
| `us.sch1.l8n` | Section 951(a) inclusion | Form 5471 / statement | dollars | i1040gi (2025) p.92, Line 8n |
| `us.sch1.l8o` | Section 951A(a) inclusion | Form 8992 GILTI inclusion | dollars | i1040gi (2025) p.92, Line 8o |
| `us.sch1.l8p` | Section 461(l) excess business loss | Form 461 line 16 | dollars | i1040gi (2025) p.92, Line 8p |
| `us.sch1.l8q` | ABLE account taxable distributions | Form 1099-QA taxable amount | dollars | i1040gi (2025) p.92, Line 8q |
| `us.sch1.l8r` | Scholarships/fellowships not on W-2 | `us.taxable_scholarships_not_on_w2` | dollars | i1040gi (2025) p.92, Line 8r |
| `us.sch1.l8s` | Nontaxable Medicaid waiver payments | Included on 1040 1a/1d excludable under Notice 2014-7 (negative) | dollars | i1040gi (2025) p.92, Line 8s |
| `us.sch1.l8t` | NQDC / 457 pension/annuity | Nonqualified deferred compensation taxable amounts | dollars | i1040gi (2025) p.92, Line 8t |
| `us.sch1.l8u` | Wages earned while incarcerated | Prison work wages not for EIC | dollars | i1040gi (2025) p.92, Line 8u |
| `us.sch1.l8v` | Digital assets ordinary income | `us.digital_assets.ordinary_income` | dollars | i1040gi (2025) p.92, Line 8v |
| `us.sch1.l8z` | Other income | `us.sch1.l8z.amount` | dollars | i1040gi (2025) p.93, Line 8z |
| `us.sch1.l9` | Total other income | Σ(`l8a`..`l8z`) | dollars | i1040gi (2025) p.93, Line 9 |
| `us.sch1.l10` | Additional income (total) | `l1` + `l2a` + `l3` + `l4` + `l5` + `l6` + `l7` + `l9` -> Form 1040 line 8 | dollars | i1040gi (2025) p.93, Line 10 |
| `us.sch1.l11` | Educator expenses | Taxpayer ($300 limit) + Spouse if MFJ ($300 limit); max $300 ($600 MFJ) | dollars | i1040gi (2025) p.93-94, Line 11 |
| `us.sch1.l12` | Reservists, performing artists exp | Form 2106 line 10 | dollars | i1040gi (2025) p.94, Line 12 |
| `us.sch1.l13` | Health savings account deduction | `us.f8889.deduction` | dollars | i1040gi (2025) p.94, Line 13 |
| `us.sch1.l14` | Moving expenses for Armed Forces | Form 3903 line 5 | dollars | i1040gi (2025) p.94, Line 14 |
| `us.sch1.l15` | Deductible part of self-employment tax | `us.schse.deductible_part` | dollars | i1040gi (2025) p.95, Line 15 |
| `us.sch1.l16` | Self-employed SEP, SIMPLE, plans | `us.self_employed_sep_simple_qualified` | dollars | i1040gi (2025) p.95-96, Line 16 |
| `us.sch1.l17` | Self-employed health insurance deduction| Per Self-Employed Health Insurance Deduction Worksheet | dollars | i1040gi (2025) p.96-97, Line 17 |
| `us.sch1.l18` | Penalty on early withdrawal of savings | Σ `us.1099int.*.box2` | dollars | i1040gi (2025) p.97, Line 18 |
| `us.sch1.l19a`| Alimony paid | Pre-2019 divorce agreement alimony paid | dollars | i1040gi (2025) p.97, Line 19a |
| `us.sch1.l20` | IRA deduction | Per IRA Deduction Worksheet (max $7,000, $8,000 age 50+) | dollars | i1040gi (2025) p.97-98, Line 20 |
| `us.sch1.l21` | Student loan interest deduction | Per Student Loan Interest Deduction Worksheet (max $2,500) | dollars | i1040gi (2025) p.98-99, Line 21 |
| `us.sch1.l22` | Reserved for future use | None | none | f1040s1 (2025) p.2 |
| `us.sch1.l23` | Archer MSA deduction | Form 8853 line 5 | dollars | i1040gi (2025) p.99, Line 23 |
| `us.sch1.l24a`| Jury duty pay given to employer | Amount of jury duty pay turned over to employer | dollars | i1040gi (2025) p.99, Line 24a |
| `us.sch1.l24b`| Personal property rental expenses | Deductible expenses related to line 8l rental | dollars | i1040gi (2025) p.99, Line 24b |
| `us.sch1.l24c`| Nontaxable Olympic/Paralympic medals | Exclusion corresponding to line 8m | dollars | i1040gi (2025) p.99, Line 24c |
| `us.sch1.l24z`| Other adjustments | List type and amount | dollars | i1040gi (2025) p.100, Line 24z |
| `us.sch1.l25` | Total other adjustments | Add lines 24a through 24z | dollars | i1040gi (2025) p.101, Line 25 |
| `us.sch1.l26` | Adjustments to income (total) | Add lines 11 through 23 and 25 -> Form 1040 line 10 | dollars | i1040gi (2025) p.101, Line 26 |

## Conditions and edge cases

### Educator Expenses Limit (IRC § 62(a)(2)(D))
- Limit is **$300** for single, HOH, MFS, or MFJ with one eligible educator.
- Limit is **$600** for MFJ where both spouses are eligible educators, but neither spouse may claim more than $300 of their own expenses.
- Must be a kindergarten through grade 12 teacher, instructor, counselor, principal, or aide working at least 900 hours during a school year.

### Student Loan Interest Deduction (IRC § 221)
- Maximum deduction is **$2,500**.
- Filing status cannot be Married Filing Separately (MFS).
- Taxpayer cannot be claimed as a dependent on another taxpayer's return.
- Phaseout begins at Modified AGI of **$85,000** ($170,000 MFJ) and completely phases out at **$100,000** ($200,000 MFJ) (Rev. Proc. 2024-40 § 3.42).

### Traditional IRA Deduction Phase-outs (IRC § 219)
- Maximum contribution: **$7,000** ($8,000 if age 50 or older).
- If covered by a retirement plan at work:
  - Single / HOH: MAGI phaseout range is **$79,000 – $89,000** (Rev. Proc. 2024-40 § 3.14).
  - MFJ: MAGI phaseout range is **$126,000 – $146,000** (Rev. Proc. 2024-40 § 3.14).
  - MFS: MAGI phaseout range is **$0 – $10,000**.
- If not covered, but spouse is covered (MFJ):
  - MAGI phaseout range is **$236,000 – $246,000** (Rev. Proc. 2024-40 § 3.14).

### State and Local Income Tax Refund Worksheet
- If the taxpayer took the standard deduction in 2024, state and local tax refunds received in 2025 are **100% tax-free** and line 1 is $0 (tax benefit rule, IRC § 111).
- If taxpayer itemized in 2024, refund is taxable up to the extent the 2024 deduction exceeded the 2024 standard deduction and provided a tax benefit.

### Parameters Needed
- `educator_expense.max_individual` ($300)
- `educator_expense.max_mfj_both` ($600)
- `student_loan_interest.max_deduction` ($2,500)
- `student_loan_interest.phaseout_single_start` ($85,000)
- `student_loan_interest.phaseout_single_end` ($100,000)
- `student_loan_interest.phaseout_mfj_start` ($170,000)
- `student_loan_interest.phaseout_mfj_end` ($200,000)
- `ira.max_contribution` ($7,000)
- `ira.catchup_50_plus` ($1,000)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| i1040gi (2025) p.94, Educator expense example | Single eligible educator spent $350 on classroom supplies | Line 11 = $300 (capped at $300 individual limit) |
| i1040gi (2025) p.94, Educator expense MFJ | MFJ, Spouse A spent $400, Spouse B spent $200 | Line 11 = $300 (Spouse A capped) + $200 (Spouse B) = $500 |
| i1040gi (2025) p.88, State tax refund non-itemizer | Taxpayer received $800 state tax refund in 2025; claimed standard deduction in 2024 | Line 1 = $0 (not taxable under tax benefit rule) |
| i1040gi (2025) p.98, Student loan interest | Single, MAGI = $80,000; paid $2,000 qualified student loan interest | Line 21 = $2,000 (MAGI below $85,000 phaseout threshold) |
| i1040gi (2025) p.98, Student loan interest | Single, MAGI = $92,500; paid $2,500 qualified student loan interest | Phaseout fraction: ($92,500 - $85,000) / $15,000 = 50%; Line 21 = $1,250 |

## Changes from prior year

- **Educator expense limit**: Remains $300 for single ($600 for MFJ if both spouses eligible) (Rev. Proc. 2024-40 § 3.19).
- **Student loan interest phase-out ranges increased**: Increased to $85,000–$100,000 for single/HOH and $170,000–$200,000 for MFJ (Rev. Proc. 2024-40 § 3.42).
- **Traditional IRA contribution limit**: Remains $7,000 ($8,000 for age 50+) with adjusted phase-out ranges (Rev. Proc. 2024-40 § 3.14).
- **Digital assets line 8v**: Dedicated line 8v for digital assets received as ordinary income (f1040s1 (2025) p.1; i1040gi (2025) p.92).

## Open questions

### Independent verification corrections (2026-10-21)

- Corrected HSA taxable income to Form 8889 lines 16 + 20; lines 17b and 21 are additional taxes, not income (i1040gi p.91, Line 8f).
- Canonical transfers are Schedule C line 31, Schedule E line 41, Schedule F line 34, Schedule SE line 13 and Form 8889 line 13. Unimplemented upstream inputs always emit unsupported diagnostics.
- Verified educator per-person caps (pp.93-94), the IRA worksheet including $10 upward rounding and $200 minimum (pp.97-98), and student-loan MAGI excluding its own deduction, with the phaseout decimal rounded to three places (p.99).
- State-refund tax-benefit worksheets for prior itemizers, complex self-employed plans/insurance, and specialized adjustments remain unsupported. Premium inputs to the simple insurance worksheet must already exclude ineligible months and amounts (pp.94-95).

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


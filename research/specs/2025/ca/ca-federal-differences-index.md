# California Federal Differences Index (Conformity Checklist) — TY2025

| | |
|---|---|
| Form | `ca-federal-differences-index` |
| Sources | `ftb.p1001.2025`, `ftb.p540.2025`, `ftb.blank.schca.2025`, `congress.pl119-21.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | Verified FTB conformity checklist with implementation boundaries: ordinary HSA/interest/refund/social-security/unemployment/educator/alimony adjustments; CA deduction differences. No Schedule1-A AGI addback. Special-form/basis/depreciation/retirement differences remain unsupported rather than inferred conforming. Statute crossreferences are background; operative rules use cached FTB instructions. |

## Overview of California Conformity Principles

California uses **fixed-date selective conformity**. Under R&TC §§17024.5 and 17041, California conforms to the Internal Revenue Code (IRC) as of a specified date, but **does not automatically adopt federal amendments** unless expressly enacted by the California Legislature. Crucially:
1. **Tax Cuts and Jobs Act (TCJA) of 2017**: California did NOT conform to many individual TCJA provisions (e.g. suspension of 2% miscellaneous itemized deductions, $40,000 SALT cap ($20,000 MFS, with federal phase-down), reduction of mortgage debt limit to $750k, suspension of moving expense deductions, and Section 199A QBI deduction).
2. **P.L. 119-21 (2025 Tax Legislation)**: California does NOT automatically conform to P.L. 119-21 provisions (including Schedule 1-A deductions for tips, overtime pay, senior deductions, and car loan interest).
3. **Health Savings Accounts (HSAs)**: California has never conformed to IRC §223.

## Conformity Checklist (Phase 1 Scope Items)

| Federal Item | Conforms? | Schedule CA (540) Line | Col | Nature of California Adjustment | Citation |
|---|---|---|---|---|---|
| **Schedule A: State & Local Income Taxes (SALT)** | **No** | Part II, Line 5a | **B** | State and local income taxes are **never deductible** in California. 100% of state income tax deducted federally is subtracted in Column B. | FTB 540 Booklet p.66; R&TC §17220 |
| **Schedule A: Real Estate & Property Taxes** | **Partial** | Part II, Line 5b–5e | **C** | California does **not** apply the federal SALT cap to otherwise deductible real estate and personal property taxes. If federal deduction was limited by the $40,000 SALT cap ($20,000 MFS, with federal phase-down), the excess property tax is added in Column C. | FTB 540 Booklet p.66; Pub 1001 p.24 |
| **Schedule A: Mortgage Interest & Points** | **Partial** | Part II, Line 8a | **C** | California conforms to pre-TCJA limits: up to **$1,000,000** acquisition debt ($500k MFS) PLUS **$100,000** home equity debt. If federally limited by the $750k cap or home equity rules, the additional deductible interest is added in Column C. | FTB 540 Booklet p.66; Pub 1001 p.24; R&TC §17201 |
| **Schedule A: Job & 2% Misc Deductions** | **No** | Part II, Lines 19–25 | **—** | California allows unreimbursed employee expenses (Form 2106), tax preparation fees, and investment expenses subject to a 2% AGI floor. Federal law suspended these under TCJA. | FTB 540 Booklet p.67; R&TC §17076 |
| **Schedule A: Casualty & Theft Losses** | **Partial** | Part II, Line 15 | **B/C** | California allows personal casualty and theft losses beyond federally declared disasters. Compute on California Form 4684; enter difference in Column B or C. | FTB 540 Booklet p.67; R&TC §17201 |
| **Schedule A: Choice of Standard vs Itemized** | **No** | Form 540, Line 18 | **—** | Taxpayer may itemize in California even if taking the standard deduction federally (or vice versa), provided MFS consistency is respected. | FTB 540 Booklet p.13, 23 |
| **Schedule B: US Treasury / Bond Interest** | **No** | Part I, Section A, Line 2b | **B** | Interest on U.S. obligations (Treasuries, savings bonds) is federally taxable but **exempt** from California tax. Subtracted in Column B. | FTB 540 Booklet p.59; Pub 1001 p.8; R&TC §17133 |
| **Schedule B: Municipal Bond Interest (Non-CA)** | **No** | Part I, Section A, Line 2a/2b | **C** | Interest on bonds issued by other states or their political subdivisions is federally tax-exempt but **taxable** in California. Added in Column C. | FTB 540 Booklet p.59; Pub 1001 p.8; R&TC §17133 |
| **Schedule B: HSA Interest & Dividend Earnings** | **No** | Part I, Section A, Lines 2b, 3b | **C** | Earnings inside an HSA are taxable annually in California. Added in Column C. | FTB 540 Booklet p.59–60; Pub 1001 p.9 |
| **Schedule C: Depreciation & Sec. 179** | **Partial** | Part I, Section B, Line 3 | **B/C** | California Section 179 limit is capped at **$25,000** (federal is $1,250,000+). California does not allow federal bonus depreciation (IRC §168(k)). Computed on FTB 3885A. | FTB 540 Booklet p.61; Pub 1001 p.13; R&TC §17255 |
| **Schedule D & Form 8949: Capital Gains** | **No** | Part I, Section A, Line 7a | **B/C** | California has **no preferential capital gains rate** (taxed as ordinary income up to 12.3%/13.3%). Differences in asset basis (depreciation, HSA) reported on CA Schedule D. | FTB 540 Booklet p.60; Pub 1001 p.11; R&TC §17041 |
| **Schedule SE: Self-Employment Tax** | **Partial** | Part I, Section C, Line 15 | **—** | California has **no self-employment tax**. However, California conforms to the federal deduction for one-half of federal SE tax (Line 15 Col A = Col D, no CA adjustment). | FTB 540 Booklet p.65; R&TC §17201 |
| **Form 8606: Nondeductible IRAs** | **Conforms** | Part I, Section A, Line 4b | **B/C** | California generally conforms to IRA rules, but basis differences exist if contributions occurred while nonresident or had SE income differences (FTB Pub 1005). | FTB 540 Booklet p.60; Pub 1001 p.9; Pub 1005 |
| **Form 8889: Health Savings Accounts (HSA)** | **No** | Part I, Lines 1h (wages), 13 (deduction), 8f (distributions) | **B/C** | California does not conform to IRC §223. Individual deduction disallowed (Col B); employer contribution added to wages (Col C); earnings taxed; federally included nonqualified distributions subtracted under Schedule CA p.62. | FTB 540 Booklet p.59, 62, 65; Pub 1001 p.9–10 |
| **Form 8995 / 8995-A: QBI Deduction (§199A)** | **No** | Form 540, Line 13 | **—** | California **does not conform** to the Section 199A 20% Qualified Business Income deduction. Federal AGI (before QBI) is used on Form 540 line 13. | FTB 540 Booklet p.12; R&TC §17077.5 |
| **Form 2441: Child & Dependent Care Credit** | **No** | Form 540, Line 40 | **—** | California does not use Form 2441 credit. Uses separate California **Form FTB 3506** (nonrefundable credit with California percentage tables; max AGI $100k). | Form 540 line 40; FTB Form 3506; R&TC §17052.6 |
| **Form 8812: Child Tax Credit (CTC/ACTC/ODC)** | **No** | Form 540, Lines 10, 76 | **—** | California does not conform to federal child tax credits. California provides a **$475 dependent exemption credit** (line 10) and a refundable **$1,189 Young Child Tax Credit** (YCTC, line 76). | FTB 540 Booklet p.11, 17; R&TC §§17052.1, 17054 |
| **Earned Income Credit (Federal EIC)** | **No** | Form 540, Line 75 | **—** | California has its own separate refundable credit: **CalEITC** (Form FTB 3514), with lower phaseout limit ($32,900), ITIN eligibility, and state-specific tables. | FTB 540 Booklet p.17; FTB 3514 Booklet; R&TC §17052 |
| **Schedule 1-A: P.L. 119-21 Federal Deductions** | **No** | Below federal AGI | **—** | California does not conform to P.L. 119-21 deductions (qualified tips, overtime pay, senior deduction, auto loan interest). No adjustment: these deductions are below federal AGI. | P.L. 119-21; FTB Conformity Statement; R&TC §17024.5 |
| **State Tax Refunds (Form 1040 Sch 1 Line 1)** | **No** | Part I, Section B, Line 1 | **B** | State and local tax refunds are **never taxable in California**. 100% of federal line 1 is subtracted in Column B. | FTB 540 Booklet p.61; Pub 1001 p.11; R&TC §17140 |

## Practical Processing Rules for Engine

1. **State Tax Refunds**: If federal Schedule 1 line 1 > 0, engine must automatically set `ca.schca.s1.l1.b = us.sch1.l1` (100% subtraction).
2. **SALT Subtraction**: If taxpayer itemizes on federal Schedule A, all state and local income taxes on Schedule A line 5a must be automatically subtracted on `ca.schca.s2.l5a.b = us.scha.l5a`.
3. **Treasury Interest**: Federal 1099-INT box 3 (U.S. Savings bonds and Treasury obligations) must be automatically subtracted on `ca.schca.l2b.b = us.1099int.*.box3`.
4. **HSA Employer Contributions**: W-2 box 12 code W must be automatically added to California wages on `ca.schca.l1h.c = us.w2.*.box12_w`.
5. **HSA Deduction Disallowance**: Federal Schedule 1 line 13 must be automatically subtracted on `ca.schca.s1.l13.b = us.sch1.l13`.
6. **No Section 199A Reduction**: The engine reads federal Form 1040 line 11b (federal AGI), ensuring QBI is not deducted on the California return.

## Worked examples (become tests)

### Example 1: Federal Return with SALT, Treasury Interest, and State Tax Refund
- **Federal Form 1040 line 11b (AGI)**: $120,000
- **Federal Schedule 1 line 1 (State tax refund)**: $1,200
- **Federal Schedule B / 1099-INT box 3 (Treasury interest)**: $800
- **Federal Schedule A line 5a (State income tax)**: $7,000
- **California Schedule CA Adjustments**:
  - `ca.schca.s1.l1.b` = $1,200 (subtraction of state tax refund).
  - `ca.schca.l2b.b` = $800 (subtraction of Treasury interest).
  - Total Part I Subtractions = $\$1,200 + \$800 = \$2,000$.
  - California AGI (Form 540 line 17) = $\$120,000 - \$2,000 = \mathbf{\$118,000}$.
  - On Schedule CA Part II: `ca.schca.s2.l5a.b` = $7,000 (removes state income tax from itemized deductions).

## Changes from prior year

- Added nonconformity entries for 2025 federal legislation (P.L. 119-21 Schedule 1-A provisions).

## Open questions

- Verification corrections and supported boundary: Verified against cached ftb.p1001.2025 and ftb.p540.2025 pp.58-68, including revised 2025 instructions. California has fixed-date selective conformity, not rolling conformity. The source states TY2025 federal SALT cap $40,000/$20,000; older $10,000 wording removed. Schedule 1-A deductions do not reduce federal AGI: no Schedule CA addback, because Form540 starts with AGI. Educator expenses are disallowed in column B. Current-year US Treasury interest is derived from 1099-int box3 with education-excluded interest requiring a named adjustment. Federal document IDs use hyphenated 1099-int; HSA codeW uses box12a.code/amount through box12d.code/amount. Unsupported basis/depreciation/IRA-basis and other special-form differences are explicit, not assumed conforming. R&TC crossreferences are background only, not independently statute-verified; operative implementation authority is the registered cached FTB instruction cited in each rule.

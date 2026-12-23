# Schedule 2 (Form 1040): Additional Taxes — TY2025

| | |
|---|---|
| Form | `sch2` |
| Sources | `irs.f1040s2.2025`, `irs.i1040gi.2025`, `irs.f6251.2025`, `irs.f8959.2025`, `irs.f8960.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Part I line 1a (excess APTC repayment integration), line 2 (Alternative Minimum Tax integration from Form 6251), line 3 (total Part I). Part II line 4 (Self-employment tax integration from Schedule SE), line 5 (tip tax from Form 4137), line 6 (uncollected FICA from Form 8919), line 7 (FICA total), line 8 (10% early distribution penalty without Form 5329 / Form 5329 integration), line 11 (Additional Medicare Tax from Form 8959), line 12 (NIIT from Form 8960), line 13 (uncollected FICA from W-2 box 12), line 17c/17d (HSA penalties from Form 8889), line 18, line 21 (total Part II). Unsupported for Phase 1: Clean vehicle credit recapture (lines 1b, 1c), Form 4255 EPE recapture (lines 1d-1f, 19), Schedule H household employment taxes (line 9), installment interest (lines 14, 15), low-income housing recapture (line 16), complex corporate/international taxes (lines 17e-17q, 20). |

## Inputs

| Fact id | Fact id | Type | Meaning | Source |
|---|---|---|---|---|
| `us.f8962.excess_aptc_repayment` | Money | Excess advance premium tax credit repayment | Form 8962 line 29 |
| `us.f6251.amt` | Money | Alternative minimum tax from Form 6251 line 11 | Form 6251 line 11 |
| `us.schse.tax` | Money | Self-employment tax from Schedule SE Part I line 12 | Schedule SE line 12 |
| `us.sch2.l4.exemption` | Enum | SE tax exemption: `none`, `form_4361`, `form_4029`, `eas`, `eci`, `en` | i1040gi (2025) p.112 |
| `us.f4137.tax` | Money | Social Security & Medicare tax on unreported tips | Form 4137 line 13 |
| `us.f8919.tax` | Money | Uncollected Social Security & Medicare tax on wages | Form 8919 line 13 |
| `us.early_distribution_10pct_penalty_without_5329`| Money | 10% penalty on early distribution (code 1, no exception) | i1040gi (2025) p.112 |
| `us.f5329.additional_tax` | Money | Additional tax on IRAs and tax-favored accounts | Form 5329 line 8, 16, 25, 33, 41, 49, 53, 55 |
| `us.f8959.tax` | Money | Additional Medicare Tax from Form 8959 line 18 | Form 8959 line 18 |
| `us.f8960.tax` | Money | Net investment income tax from Form 8960 line 17 | Form 8960 line 17 |
| `us.w2.*.box12_uncollected_fica` | Money | Uncollected FICA on tips or life insurance (W-2 box 12 codes A, B, M, N) | f W-2 box 12; i1040gi (2025) p.113 |
| `us.f8889.l17b_penalty` | Money | 20% additional tax on non-qualified HSA distributions | Form 8889 line 17b |
| `us.f8889.l21_penalty` | Money | 10% additional tax on HSA failure to remain eligible | Form 8889 line 21 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch2.l1a` | Excess advance premium tax credit repayment | `us.f8962.excess_aptc_repayment` | dollars | i1040gi (2025) p.111, Line 1a |
| `us.sch2.l1b` | Repayment of new clean vehicle credit | Schedule A (Form 8936) Part II line 4a | dollars | i1040gi (2025) p.111, Line 1b |
| `us.sch2.l1c` | Repayment of used clean vehicle credit | Schedule A (Form 8936) Part IV line 4a | dollars | i1040gi (2025) p.111, Line 1c |
| `us.sch2.l1d` | Recapture of net EPE | Form 4255 line 2a, column (l) | dollars | i1040gi (2025) p.111, Line 1d |
| `us.sch2.l1e` | Excessive payments on gross EPE | Form 4255 column (n)(1) | dollars | i1040gi (2025) p.111, Line 1e |
| `us.sch2.l1f` | 20% EP from Form 4255 | Form 4255 column (n)(3) | dollars | i1040gi (2025) p.111, Line 1f |
| `us.sch2.l1y` | Other additions to tax | ARPCR, Form 8933, etc. | dollars | i1040gi (2025) p.111, Line 1y |
| `us.sch2.l1z` | Add lines 1a through 1y | `l1a` + `l1b` + `l1c` + `l1d` + `l1e` + `l1f` + `l1y` | dollars | i1040gi (2025) p.111, Line 1z |
| `us.sch2.l2` | Alternative minimum tax (AMT) | `us.f6251.amt` | dollars | i1040gi (2025) p.111-112, Line 2 |
| `us.sch2.l3` | Add lines 1z and 2 | `l1z` + `l2` -> Form 1040 line 17 | dollars | i1040gi (2025) p.112, Line 3 |
| `us.sch2.l4` | Self-employment tax | `us.schse.tax` | dollars | i1040gi (2025) p.112, Line 4 |
| `us.sch2.l5` | FICA tax on unreported tip income | `us.f4137.tax` | dollars | i1040gi (2025) p.112, Line 5 |
| `us.sch2.l6` | Uncollected FICA on wages | `us.f8919.tax` | dollars | i1040gi (2025) p.112, Line 6 |
| `us.sch2.l7` | Total additional FICA | `l5` + `l6` | dollars | i1040gi (2025) p.112, Line 7 |
| `us.sch2.l8` | Additional tax on IRAs/tax-favored accts | If Form 5329 filed: `us.f5329.additional_tax`; Else if code 1 distribution: `us.early_distribution_10pct_penalty_without_5329` | dollars | i1040gi (2025) p.112-113, Line 8 |
| `us.sch2.l8.no_5329`| Form 5329 not required checkbox | Checkbox if 10% penalty computed directly without Form 5329 | none | i1040gi (2025) p.112, Line 8 |
| `us.sch2.l9` | Household employment taxes | Schedule H line 26 | dollars | i1040gi (2025) p.113, Line 9 |
| `us.sch2.l10` | Reserved for future use | None | none | f1040s2 (2025) p.1 |
| `us.sch2.l11` | Additional Medicare Tax | `us.f8959.tax` | dollars | i1040gi (2025) p.113, Line 11 |
| `us.sch2.l12` | Net investment income tax (NIIT) | `us.f8960.tax` | dollars | i1040gi (2025) p.113, Line 12 |
| `us.sch2.l13` | Uncollected FICA from W-2 box 12 | Σ `us.w2.*.box12_uncollected_fica` (codes A, B, M, N) | dollars | i1040gi (2025) p.113, Line 13 |
| `us.sch2.l14` | Interest on timeshare installment sales | Section 453(l)(3) interest | dollars | i1040gi (2025) p.113, Line 14 |
| `us.sch2.l15` | Interest on large installment sales | Section 453A(c) interest | dollars | i1040gi (2025) p.113, Line 15 |
| `us.sch2.l16` | Recapture of low-income housing credit | Form 8611 line 14 | dollars | i1040gi (2025) p.113, Line 16 |
| `us.sch2.l17a`| Recapture of other credits | Form 3468, 8844, 8886, etc. | dollars | i1040gi (2025) p.113, Line 17a |
| `us.sch2.l17b`| Recapture of federal mortgage subsidy | Form 8828 line 21 | dollars | i1040gi (2025) p.113, Line 17b |
| `us.sch2.l17c`| Additional tax on HSA distributions | `us.f8889.l17b_penalty` (20% penalty) | dollars | i1040gi (2025) p.113, Line 17c |
| `us.sch2.l17d`| Additional tax on HSA eligibility failure | `us.f8889.l21_penalty` (10% penalty) | dollars | i1040gi (2025) p.113, Line 17d |
| `us.sch2.l17e`| Additional tax on Archer MSA dist | Form 8853 line 9b | dollars | i1040gi (2025) p.114, Line 17e |
| `us.sch2.l17f`| Additional tax on Medicare Advantage MSA | Form 8853 line 13b | dollars | i1040gi (2025) p.114, Line 17f |
| `us.sch2.l17g`| Recapture of fractional interest gift | Section 170(o)(3) recapture | dollars | i1040gi (2025) p.114, Line 17g |
| `us.sch2.l17h`| Section 409A failure tax | Section 409A(a)(1)(B) 20% penalty | dollars | i1040gi (2025) p.114, Line 17h |
| `us.sch2.l17i`| Section 457A compensation tax | Section 457A(c)(2) 20% penalty | dollars | i1040gi (2025) p.114, Line 17i |
| `us.sch2.l17j`| Section 72(m)(5) excess benefits tax | 10% penalty on 5% owner excess benefits | dollars | i1040gi (2025) p.114, Line 17j |
| `us.sch2.l17k`| Golden parachute payments excise tax | 20% excise tax under section 4999 | dollars | i1040gi (2025) p.114, Line 17k |
| `us.sch2.l17l`| Tax on accumulation distribution of trusts | Form 4970 tax | dollars | i1040gi (2025) p.114, Line 17l |
| `us.sch2.l17m`| Excise tax on insider stock compensation | Section 4985 excise tax | dollars | i1040gi (2025) p.114, Line 17m |
| `us.sch2.l17n`| Look-back interest | Form 8697 / Form 8866 | dollars | i1040gi (2025) p.114, Line 17n |
| `us.sch2.l17o`| Tax on non-effectively connected income | Form 1040-NR Schedule NEC line 15 | dollars | i1040gi (2025) p.114, Line 17o |
| `us.sch2.l17p`| PFIC distribution interest | Form 8621 line 16f | dollars | i1040gi (2025) p.114, Line 17p |
| `us.sch2.l17q`| PFIC excess distribution interest | Form 8621 line 24 | dollars | i1040gi (2025) p.114, Line 17q |
| `us.sch2.l17z`| Any other taxes | List type and amount | dollars | i1040gi (2025) p.114, Line 17z |
| `us.sch2.l18` | Total additional taxes | Σ(`l17a`..`l17z`) | dollars | i1040gi (2025) p.114, Line 18 |
| `us.sch2.l19` | Recapture of net EPE | Form 4255 line 1d, col (l) | dollars | i1040gi (2025) p.114, Line 19 |
| `us.sch2.l20` | Section 965 net tax liability installment| Form 965-A line 4 (memo line) | dollars | i1040gi (2025) p.114, Line 20 |
| `us.sch2.l21` | Total other taxes | `l4` + `l7` + `l8` + `l9` + `l11` + `l12` + `l13` + `l14` + `l15` + `l16` + `l18` + `l19` -> Form 1040 line 23 | dollars | i1040gi (2025) p.115, Line 21 |

## Conditions and edge cases

### Exception to Filing Form 5329 for Early Distribution Penalty (Line 8)
- If the ONLY reason for filing Form 5329 is an early distribution from a retirement account (before age 59 1/2), and distribution code "1" is correctly shown in box 7 of all Forms 1099-R, and no exception applies:
  - Form 5329 is **not** required to be attached.
  - The taxpayer multiplies the taxable amount of the distribution (Form 1040 line 4b or 5b) by 10% (0.10) and enters the result on line 8.
  - Check the box on line 8 to indicate Form 5329 is not required.
- If code 1 is incorrectly shown, or if the taxpayer qualifies for an exception (medical expenses, higher education, first-time homebuyer, disability, etc.), Form 5329 MUST be filed.

### Parameters Needed
- `retirement.early_distribution_penalty_rate` (0.10)
- `hsa.nonqualified_distribution_penalty_rate` (0.20)
- `hsa.failure_to_remain_eligible_penalty_rate` (0.10)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| i1040gi (2025) p.112, Line 8 Exception | Form 1099-R with box 7 code 1; taxable amount on Form 1040 line 4b is $10,000; no exceptions | Line 8 = $1,000; Checkbox "If not required, check here" is checked; Form 5329 not filed |
| i1040gi (2025) p.111, Line 3 | Part I: Excess APTC `l1a` = $450; AMT `l2` = $0 | `us.sch2.l3` = $450 |
| i1040gi (2025) p.115, Line 21 | Part II: SE tax `l4` = $3,500; Form 8959 `l11` = $200; NIIT `l12` = $380; all others $0 | `us.sch2.l21` = $4,080 |

## Changes from prior year

- **AMT Exemption and phaseout amounts updated**: Reflected on Form 6251 and Schedule 2 line 2 (i1040gi (2025) p.111; Rev. Proc. 2024-40 § 3.11).
- **Clean vehicle credit repayments (lines 1b, 1c)**: Continued reporting for point-of-sale dealer transferred clean vehicle credit repayments (i1040gi (2025) p.111).

## Open questions

### Independent verification corrections (2026-10-21)

- Verified totals against cached Schedule 2 pp.1-2; line 21 excludes line 20 (a memo installment) and avoids double-counting lines 5 and 6 already included in line 7.
- Use actual upstream line ids: Form 8962 line 29, Schedule SE line 12, Form 4137/8919 line 13, Form 8959 line 18, Form 8960 line 17, Form 8889 lines 17b/21.
- The direct retirement-penalty path requires confirmation that code 1 is correct and no exception applies (i1040gi p.112). Other Form 5329 cases and specialized recaptures are unsupported boundaries.

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


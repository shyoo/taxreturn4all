# Schedule 3 (Form 1040): Additional Credits and Payments — TY2025

| | |
|---|---|
| Form | `sch3` |
| Sources | `irs.f1040s3.2025`, `irs.i1040gi.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Part I Nonrefundable credits: Form 1116 integration (line 1), Form 2441 dependent care credit (line 2), Form 8863 education credits (line 3), Form 8880 retirement savings credit (line 4), Form 5695 residential clean energy / home improvement (lines 5a, 5b), clean vehicle credit (lines 6f, 6m), total line 8. Part II Other payments and refundable credits: Form 8962 net PTC (line 9), extension payment (line 10), excess Social Security tax withheld calculation (line 11), total line 15. Unsupported for Phase 1: Form 3800 general business credit, Form 8801 prior year AMT credit, Form 8839 adoption credit nonrefundable part, Schedule R elderly credit, Form 8396, Form 8859, Form 8834, Form 8911, Form 8912, Form 4136 fuel tax credit, Form 2439, Section 1341 credit. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1116.credit` | Money | Foreign tax credit from Form 1116 line 35 | Form 1116 line 35 |
| `us.foreign_tax_credit_without_1116` | Money | Foreign tax paid directly creditable without Form 1116 (<= $300, $600 MFJ) | i1040gi (2025) p.115 |
| `us.f2441.credit` | Money | Credit for child and dependent care expenses | Form 2441 line 11 |
| `us.f8863.nonrefundable_credit` | Money | Education credits from Form 8863 line 19 | Form 8863 line 19 |
| `us.f8880.credit` | Money | Saver's credit from Form 8880 line 14 | Form 8880 line 14 |
| `us.f5695.l15` | Money | Residential clean energy credit | Form 5695 line 15 |
| `us.f5695.l32` | Money | Energy efficient home improvement credit | Form 5695 line 32 |
| `us.f8936.clean_vehicle_credit` | Money | Clean vehicle credit (new) from Form 8936 line 13 | Form 8936 line 13 |
| `us.f8936.previously_owned_credit` | Money | Clean vehicle credit (used) from Form 8936 line 18 | Form 8936 line 18 |
| `us.f8962.net_ptc` | Money | Net premium tax credit from Form 8962 line 26 | Form 8962 line 26 |
| `us.payment_with_extension` | Money | Amount paid with request for extension to file (Form 4868) | i1040gi (2025) p.120 |
| `us.w2.*.box4` | Money | Social security tax withheld | f W-2 box 4 |
| `us.w2.*.owner` | Enum | `taxpayer` or `spouse` | f W-2 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch3.l1` | Foreign tax credit | `us.f1116.credit` or `us.foreign_tax_credit_without_1116` | dollars | i1040gi (2025) p.115-116, Line 1 |
| `us.sch3.l2` | Child and dependent care credit | `us.f2441.credit` | dollars | i1040gi (2025) p.116, Line 2 |
| `us.sch3.l3` | Education credits | `us.f8863.nonrefundable_credit` | dollars | i1040gi (2025) p.116, Line 3 |
| `us.sch3.l4` | Retirement savings contributions credit | `us.f8880.credit` | dollars | i1040gi (2025) p.116, Line 4 |
| `us.sch3.l5a` | Residential clean energy credit | `us.f5695.l15` | dollars | i1040gi (2025) p.116, Line 5a |
| `us.sch3.l5b` | Energy efficient home improvement credit| `us.f5695.l32` | dollars | i1040gi (2025) p.116, Line 5b |
| `us.sch3.l6a` | General business credit | Form 3800 line 38 | dollars | i1040gi (2025) p.116, Line 6a |
| `us.sch3.l6b` | Credit for prior year minimum tax | Form 8801 line 25 | dollars | i1040gi (2025) p.117, Line 6b |
| `us.sch3.l6c` | Adoption credit | Form 8839 line 16 | dollars | i1040gi (2025) p.117, Line 6c |
| `us.sch3.l6d` | Credit for the elderly or disabled | Schedule R line 22 | dollars | i1040gi (2025) p.117, Line 6d |
| `us.sch3.l6e` | Reserved for future use | None | none | f1040s3 (2025) p.1 |
| `us.sch3.l6f` | Clean vehicle credit | `us.f8936.clean_vehicle_credit` | dollars | i1040gi (2025) p.117, Line 6f |
| `us.sch3.l6g` | Mortgage interest credit | Form 8396 line 9 | dollars | i1040gi (2025) p.117, Line 6g |
| `us.sch3.l6h` | DC first-time homebuyer credit | Form 8859 line 3 | dollars | i1040gi (2025) p.117, Line 6h |
| `us.sch3.l6i` | Qualified electric vehicle credit | Form 8834 line 7 | dollars | i1040gi (2025) p.117, Line 6i |
| `us.sch3.l6j` | Alternative fuel vehicle refueling credit| Form 8911 line 19 | dollars | i1040gi (2025) p.117, Line 6j |
| `us.sch3.l6k` | Credit to holders of tax credit bonds | Form 8912 line 12 | dollars | i1040gi (2025) p.117, Line 6k |
| `us.sch3.l6l` | Amount on Form 8978, line 14 | Form 8978 line 14 (if positive) | dollars | i1040gi (2025) p.117, Line 6l |
| `us.sch3.l6m` | Credit for previously owned clean vehicles| `us.f8936.previously_owned_credit` | dollars | i1040gi (2025) p.117, Line 6m |
| `us.sch3.l6z` | Other nonrefundable credits | List type and amount | dollars | i1040gi (2025) p.118, Line 6z |
| `us.sch3.l7` | Total other nonrefundable credits | Σ(`l6a`..`l6z`) | dollars | i1040gi (2025) p.118, Line 7 |
| `us.sch3.l8` | Total nonrefundable credits | `l1` + `l2` + `l3` + `l4` + `l5a` + `l5b` + `l7` -> Form 1040 line 20 | dollars | i1040gi (2025) p.118, Line 8 |
| `us.sch3.l9` | Net premium tax credit | `us.f8962.net_ptc` | dollars | i1040gi (2025) p.118-120, Line 9 |
| `us.sch3.l10` | Amount paid with extension to file | `us.payment_with_extension` | dollars | i1040gi (2025) p.120, Line 10 |
| `us.sch3.l11` | Excess social security / tier 1 RRTA tax| Excess SS tax withheld across multiple employers (per person) | dollars | i1040gi (2025) p.120-121, Line 11 |
| `us.sch3.l12` | Credit for federal tax on fuels | Form 4136 line 17 | dollars | i1040gi (2025) p.121, Line 12 |
| `us.sch3.l13a`| Form 2439 credit | Form 2439 box 2 | dollars | i1040gi (2025) p.121, Line 13a |
| `us.sch3.l13b`| Section 1341 credit | Claim of right repayment credit | dollars | i1040gi (2025) p.121, Line 13b |
| `us.sch3.l13c`| Net elective payment election amount | Form 3800 Part III line 6, col (j) | dollars | i1040gi (2025) p.121, Line 13c |
| `us.sch3.l13d`| Deferred amount of net 965 tax | Form 965-A line 3 | dollars | i1040gi (2025) p.121, Line 13d |
| `us.sch3.l13z`| Other refundable credits | List type and amount | dollars | i1040gi (2025) p.121, Line 13z |
| `us.sch3.l14` | Total other refundable credits | Σ(`l13a`..`l13z`) | dollars | i1040gi (2025) p.121, Line 14 |
| `us.sch3.l15` | Total other payments & refundable credits| `l9` + `l10` + `l11` + `l12` + `l14` -> Form 1040 line 31 | dollars | i1040gi (2025) p.121, Line 15 |

## Conditions and edge cases

### Excess Social Security Tax Withheld Calculation (Line 11)
- The maximum Social Security tax for 2025 is **$10,918.20** ($176,100 maximum taxable wages * 6.2%).
- Excess tax occurs only if the taxpayer had **more than one employer** during 2025.
- If any single employer withheld more than $10,918.20, the taxpayer cannot claim the excess on line 11; the taxpayer must seek a refund directly from that employer.
- If filing a joint return, the $10,918.20 maximum and excess withholding calculation is figured **separately** for each spouse (spouses cannot combine their W-2 box 4 amounts).
- Formula for person:
  - If count of employers > 1 and total SS tax withheld (W-2 box 4) > $10,918.20:
    - Excess = (total SS tax withheld, capped at $10,918.20 per single employer) - $10,918.20.
  - Line 11 is the sum of taxpayer's excess plus spouse's excess (if MFJ).

### Parameters Needed
- `social_security.wage_base` ($176,100 for TY2025)
- `social_security.rate_employee` (0.062)
- `social_security.max_withholding` ($10,918.20 for TY2025)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| i1040gi (2025) p.120, Line 11 example | Single filer, Employer A withheld $7,000 SS tax; Employer B withheld $5,000 SS tax (total $12,000) | Total $12,000 - $10,918.20 = $1,081.80; Rounded to whole dollars: Line 11 = $1,082 |
| i1040gi (2025) p.120, Single employer error | Single filer, Employer A withheld $11,500 SS tax; no other employer | Line 11 = $0 (must seek refund from employer; cannot claim on return) |
| i1040gi (2025) p.118, Line 8 | Nonrefundable credits: `l2` (Form 2441) = $600; `l4` (Saver's) = $400; all others $0 | `us.sch3.l8` = $1,000 |

## Changes from prior year

- **Social Security wage base increased**: The Social Security maximum wage base increased to $176,100 for 2025 (up from $168,600 in 2024), making the maximum withholding $10,918.20 (up from $10,453.20) (i1040gi (2025) p.120).
- **Clean vehicle credits**: Reporting clean vehicle credits on lines 6f and 6m (i1040gi (2025) p.117).

## Open questions

### Independent verification corrections (2026-10-21)

- Corrected Schedule 3 instruction page references: the cached edition is pp.115-117, not pp.115-121. Social Security excess withholding is on p.117.
- Corrected line 6l: a NEGATIVE Form 8978 line 14 can produce a positive credit limited to Form 1040 line 18; a positive amount instead increases Form 1040 line 16 (i1040gi p.116, Negative Form 8978 Adjustment Worksheet). The extended negative-adjustment spillover remains unsupported.
- Social Security withholding is grouped by person and employer before capping each employer; two W-2 copies from one employer do not create an excess-withholding credit. Same-employer excess must be recovered from that employer (p.117). Employee rates also verified in cached IRC 3101(a),(b)(1).
- Credits whose supporting forms are unfinished remain explicit unsupported inputs; RRTA excess withholding is also unsupported. No foreign-tax-credit exemption election is inferred from a tax-paid amount alone.

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


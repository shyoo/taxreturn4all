# Social Security benefits worksheets — TY2025

| | |
|---|---|
| Form | `f1040` |
| Sources | `irs.i1040gi.2025`, `irs.p915.2025`, `irs.p590a.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex independent implementation pass, 2026-10-21: all i1040 worksheet lines/parameters checked against cached 2025 i1040 p.32; Pub 915 Worksheet A p.4, Worksheet 1 p.16, examples pp.5,7–10,15 and lump-sum example pp.11–14 checked. Pub 590-A coupled worksheets remain unsupported.; second review Claude, 2026-10-22: Pub 915 (2025) examples 1, 3 and 4 inputs and results re-checked against pp.7-10 |
| Scope | Partially supported: ordinary benefits including MFS; lump-sum election, repayment credit and coupled IRA paths unsupported. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.ssa-1099.*.box5` | Money signed | Net benefits for correct beneficiary; combine spouses only for joint return | irs.p915.2025 pp.3–4,15,20 |
| `us.rrb-1099.*.box5` | Money signed | Equivalent tier1 benefits; complex railroad items unsupported | irs.i1040gi.2025 p.31 |
| `us.married.lived_apart_all_year` | Boolean | MFS worksheet branch and 1040 line 6d checkbox | irs.i1040gi.2025 p.32 |
| `us.ssa-1099.*.box3.prior_year` | Money/year list | Prior-year lump sums trigger election review | irs.p915.2025 pp.11–14,21 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.ws.ssbenefits.l1` | Net benefits | Sum all beneficiary-owned SSA1099/RRB1099 box 5; to us.f1040.l6a | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 1 |
| `us.f1040.ws.ssbenefits.l2` | Half benefits | l1 ×50% | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 2 |
| `us.f1040.ws.ssbenefits.l3` | Other income | Combine us.f1040 l1z,l2b,l3b,l4b,l5b,l7a,l8 | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 3 |
| `us.f1040.ws.ssbenefits.l4` | Tax-exempt interest | us.f1040.l2a | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 4 |
| `us.f1040.ws.ssbenefits.l5` | Combined income | l2+l3+l4 | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 5 |
| `us.f1040.ws.ssbenefits.l6` | Adjustments | Sum us.sch1 l11 through l20 plus l23,l25 | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 6 |
| `us.f1040.ws.ssbenefits.l7` | Adjusted combined income | If l6>=l5 stop with taxable benefits0; else l5−l6 | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 7 |
| `us.f1040.ws.ssbenefits.l8` | Base amount | $32,000 MFJ; $25,000 single/HOH/QSS/MFS apart all year; MFS lived together skips l8–15 | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 8 |
| `us.f1040.ws.ssbenefits.l9` | Amount above base | If l8>=l7 stop taxable0; else l7−l8 | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 9 |
| `us.f1040.ws.ssbenefits.l10` | Second band width | $12,000 MFJ; $9,000 other permitted statuses | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 10 |
| `us.f1040.ws.ssbenefits.l11` | Excess above second threshold | max(0,l9−l10) | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 11 |
| `us.f1040.ws.ssbenefits.l12` | Lower band income | min(l9,l10) | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 12 |
| `us.f1040.ws.ssbenefits.l13` | Half lower band | l12 ×50% | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 13 |
| `us.f1040.ws.ssbenefits.l14` | Lower tier benefit amount | min(l2,l13) | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 14 |
| `us.f1040.ws.ssbenefits.l15` | Upper tier amount | l11 ×85% | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 15 |
| `us.f1040.ws.ssbenefits.l16` | Computed taxable benefits | l14+l15; MFS lived with spouse: l7 ×85% instead | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 16 |
| `us.f1040.ws.ssbenefits.l17` | Maximum taxable portion | l1 ×85% | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 17 |
| `us.f1040.ws.ssbenefits.l18` | Taxable benefits | min(l16,l17); to us.f1040.l6b | dollars | irs.i1040gi.2025 p.32, Social Security Benefits Worksheet line 18 |
| `us.f1040.ws.ssbenefitsp915.l1` | Net benefits | Same as ssbenefits l1 | dollars | irs.p915.2025 p.16, Worksheet 1 line 1 |
| `us.f1040.ws.ssbenefitsp915.l2` | Half benefits | l1×50% | dollars | irs.p915.2025 p.16, Worksheet 1 line 2 |
| `us.f1040.ws.ssbenefitsp915.l3` | Other income | 1040 l1z+l2b+l3b+l4b+l5b+l7a+l8; Form 8815 replaces l2b with SchB l2 | dollars | irs.p915.2025 p.16, Worksheet 1 line 3 |
| `us.f1040.ws.ssbenefitsp915.l4` | Tax-exempt interest | 1040 l2a | dollars | irs.p915.2025 p.16, Worksheet 1 line 4 |
| `us.f1040.ws.ssbenefitsp915.l5` | Exclusions/adjustments | Adoption, foreign income/housing, Samoa/Puerto Rico exclusions; unsupported if nonzero | dollars | irs.p915.2025 p.16, Worksheet 1 line 5 |
| `us.f1040.ws.ssbenefitsp915.l6` | Combined income | l2+l3+l4+l5 | dollars | irs.p915.2025 p.16, Worksheet 1 line 6 |
| `us.f1040.ws.ssbenefitsp915.l7` | Adjustments | Sch1 l11–20,l23,l25 | dollars | irs.p915.2025 p.16, Worksheet 1 line 7 |
| `us.f1040.ws.ssbenefitsp915.l8` | Adjusted combined income | l6−l7; stop with taxable0 if l7>=l6 | dollars | irs.p915.2025 p.16, Worksheet 1 line 8 |
| `us.f1040.ws.ssbenefitsp915.l9` | Base amount | $32,000 MFJ/$25,000 other; MFS lived together skips l9–16 | dollars | irs.p915.2025 p.16, Worksheet 1 line 9 |
| `us.f1040.ws.ssbenefitsp915.l10` | Excess above base | l8−l9; stop taxable0 if nonpositive | dollars | irs.p915.2025 p.16, Worksheet 1 line 10 |
| `us.f1040.ws.ssbenefitsp915.l11` | Band width | $12,000 MFJ/$9,000 other | dollars | irs.p915.2025 p.16, Worksheet 1 line 11 |
| `us.f1040.ws.ssbenefitsp915.l12` | Upper excess | max(0,l10−l11) | dollars | irs.p915.2025 p.16, Worksheet 1 line 12 |
| `us.f1040.ws.ssbenefitsp915.l13` | Lower band | min(l10,l11) | dollars | irs.p915.2025 p.16, Worksheet 1 line 13 |
| `us.f1040.ws.ssbenefitsp915.l14` | Half lower band | l13×50% | dollars | irs.p915.2025 p.16, Worksheet 1 line 14 |
| `us.f1040.ws.ssbenefitsp915.l15` | Lower taxable amount | min(l2,l14) | dollars | irs.p915.2025 p.16, Worksheet 1 line 15 |
| `us.f1040.ws.ssbenefitsp915.l16` | Upper taxable amount | l12×85% | dollars | irs.p915.2025 p.16, Worksheet 1 line 16 |
| `us.f1040.ws.ssbenefitsp915.l17` | Computed taxable | l15+l16; MFS lived together: l8×85% | dollars | irs.p915.2025 p.16, Worksheet 1 line 17 |
| `us.f1040.ws.ssbenefitsp915.l18` | Maximum taxable | l1×85% | dollars | irs.p915.2025 p.16, Worksheet 1 line 18 |
| `us.f1040.ws.ssbenefitsp915.l19` | Taxable benefits | min(l17,l18); us.f1040.l6b | dollars | irs.p915.2025 p.16, Worksheet 1 line 19 |
| `us.f1040.ws.ssquick.la` | Net benefits | Sum all box 5, including lump sums; stop if nonpositive | dollars | irs.p915.2025 p.4, WorksheetA lineA |
| `us.f1040.ws.ssquick.lb` | Half benefits | la×50% | dollars | irs.p915.2025 p.4, WorksheetA lineB |
| `us.f1040.ws.ssquick.lc` | Taxable other income | All otherwise-taxable income, without deductions/exclusions | dollars | irs.p915.2025 p.4, WorksheetA lineC |
| `us.f1040.ws.ssquick.ld` | Tax-exempt interest | Tax-exempt income | dollars | irs.p915.2025 p.4, WorksheetA lineD |
| `us.f1040.ws.ssquick.le` | Quick-check income | lb+lc+ld; compare with $25,000 single/HOH/QSS/MFS apart or $32,000 MFJ; MFS together base0; if above base use complete worksheet | dollars | irs.p915.2025 p.4, WorksheetA lineE |

## Conditions and edge cases

MFS apart all year uses single thresholds and checks us.f1040.l6d. MFS living with spouse at any time has the separate 85% branch. Never assume all Social Security is tax free because the taxpayer is retired (irs.i1040gi.2025 pp.31–32).

A dependent's benefits belong to that beneficiary, even if a parent receives payment. Medicare/withholding reductions do not reduce box 5 again (irs.p915.2025 pp.4,20–21).

For net negative combined box 5, none of the current benefits are taxable. Offset one spouse's negative box 5 against the other's positive box 5 on MFJ first. Repayment deductions/section1341 credits are unsupported and need prior-return computations. Lump-sum election (1040 l6c), nonresident treaties, terrorist disability exclusions, foreign/adoption/savings-bond exclusions and coupled deductible IRA/employer-plan coverage are unsupported; do not silently choose current-year taxation if the election could matter (irs.i1040gi.2025 p.31; irs.p915.2025 pp.11–15).

Social Security worksheet base amounts $25,000/$32,000, band widths $9,000/$12,000 and 50%/85% rates are registered in `Params.social_security` (irs.i1040gi.2025 p.32).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| irs.p915.2025 p.7, Example1 | Single; pension $18,600; wages $9,400; interest $990; benefits $5,980 | 1040 l6a=$5,980,l6b=$2,990 |
| irs.p915.2025 p.8, Example2 | MFJ; benefits $5,600; pension $15,500; wages $14,000; interest $250; deductible IRA contribution $1,000 | Other income $29,750; provisional $31,550 after IRA deduction; taxable benefits $0 |
| irs.p915.2025 p.9, Example3 | MFJ; railroad benefits $10,000; other income $40,500 including qualified savings-bond interest | Publication worksheet l8=$45,500,l10=$13,500,l12=$1,500,l15=$5,000,l16=$1,275,l19=$6,275; savings-bond exclusion path unsupported |
| irs.p915.2025 p.10, Example4 | MFS living together; wages $8,000; benefits $4,000 | 1040 l6a=$4,000,l6b=$3,400 |
| irs.p915.2025 p.15, negative-benefits example | MFJ box 5 values $3,000 and ($500) | Combined net benefits $2,500 |
| irs.p915.2025 p.4, quick-check example | Single over65; benefits $1,500; pension $17,000; interest $700 | WorksheetA provisional income $18,450; benefits not taxable. Publication labels $18,450 “taxable gross income” in filing discussion, but this includes half the benefits; independent review required |
| irs.p915.2025 p.5, repayment example | Benefits2025 $2,700; repay $500 of 2024 overpayment | SSA1099 box 3=$2,700,box 4=$500,box 5=$2,200 |

## Changes from prior year

2025 instructions separately identify 1040 line 6c lump-sum election and line 6d MFS apart-all-year; map both explicitly. No new exemption for benefits is present in the 2025 worksheet (irs.i1040gi.2025 pp.31–32).

## Open questions

Verification corrections: the publication really prints $18,450 as “taxable gross income” in the p.4 example, despite including half the nontaxable benefits; use that figure only for the Worksheet A provisional-income assertion, never Form 1040 taxable income. The engine's authoritative supported output is i1040 worksheet line 18, transferred through existing `us.f1040.ws.ssb.l20`; the historical l20 alias is not a printed worksheet line. Pub 915 has an extra excluded-income line 5, so its taxable output is line 19, not line 18. Negative joint box 5 amounts must offset positive spouse amounts before the nonnegative taxable-benefit calculation.

Implementation: `ss_benefits.rs` exposes all 18 i1040 worksheet lines, the 19-line Pub 915 equivalent for supported zero-addback cases, and Worksheet A. Tests cover Pub 915 examples 1–4, quick check, repayment and joint-negative examples, all five filing statuses at both band edges, the 85% cap, and lump-sum diagnostic. The savings-bond example's worksheet arithmetic is tested using gross interest; actual Form 8815 exclusion remains unsupported and is added back for provisional income when supplied.

Remaining unsupported situations: lump-sum worksheets 2–4/election (the pp.11–14 example produces current-year taxable $3,000 versus elected $2,500; test requires an unsupported diagnostic), net-negative repayment deduction/credit, treaty/nonresident/terrorist exclusions, adoption/foreign/Samoa/Puerto Rico addbacks, and covered-plan IRA Appendix B coupling. Explicit inputs `us.ss.has_lump_sum`, `.has_treaty_exclusion`, `.has_terrorist_disability_exclusion`, `.has_excluded_income`, `.has_coupled_ira` and `us.ssa-1099.*.has_prior_year_lump_sum` block those cases. MFS requires an explicit apart-all-year answer when benefits exist. Owner/beneficiary allocation precedes this worksheet. All source examples omit personal names.

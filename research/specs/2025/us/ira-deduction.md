# IRA deduction worksheets — TY2025

| | |
|---|---|
| Form | `sch1` |
| Sources | `irs.i1040gi.2025`, `irs.p590a.2025`, `irs.p590b.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Independent implementation agent, 2026-10-21: final i1040 pp.97-98, Pub 590-A worksheets/limits/examples; corrections and actual implementation boundaries below |
| Scope | Partially supported: ordinary traditional IRA deductions and spousal compensation; coupled Social Security/exclusion paths unsupported. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.taxpayer.covered_by_workplace_plan` | Boolean | Active retirement-plan participation; W-2 box 13 is evidence, not all possible coverage | irs.i1040gi.2025 pp.95–97 |
| `us.spouse.covered_by_workplace_plan` | Boolean | Spouse plan participation | irs.i1040gi.2025 pp.95–97 |
| `us.ira_contributions.taxpayer` | Money | Total permitted-year traditional contribution ledger, net of timely corrected principal; separate `us.ira.taxpayer.roth_contributions` and repeat for spouse | irs.p590a.2025 pp.8–9,18 |
| `us.taxpayer.dob` | Date | Age50 catch-up from end-year age; repeat for spouse | irs.i1040gi.2025 p.97 |
| `us.spouse.lived_apart_all_year` | Boolean | MFS treatment and Schedule 1 line 20 checkbox | irs.i1040gi.2025 p.97 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch1.ws.iradeduction.l1a` | Taxpayer covered | Retirement-plan coverage yes/no for taxpayer | none | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 1a |
| `us.sch1.ws.iradeduction.l1b` | Spouse covered | Retirement-plan coverage yes/no for spouse on MFJ | none | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 1b |
| `us.sch1.ws.iradeduction.l2a` | Taxpayer upper threshold | Applicable us.param.ira.covered_phaseout or spouse_covered_phaseout end; MFS apart all year treated as single | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 2a |
| `us.sch1.ws.iradeduction.l2b` | Spouse upper threshold | Same selection separately for spouse | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 2b |
| `us.sch1.ws.iradeduction.l3` | Total income | us.f1040.l9 | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 3 |
| `us.sch1.ws.iradeduction.l4` | Other adjustments | Sum us.sch1.l11 through l19a plus l23 and l25; complete write-in adjustment first | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 4 |
| `us.sch1.ws.iradeduction.l5a` | Income for taxpayer | l3−l4 | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 5a |
| `us.sch1.ws.iradeduction.l5b` | Income for spouse | l3−l4 on MFJ | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 5b |
| `us.sch1.ws.iradeduction.l6a` | Taxpayer headroom | If l5a >= l2a stop: no deduction; otherwise l2a−l5a | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 6a |
| `us.sch1.ws.iradeduction.l6b` | Spouse headroom | Same separately for spouse | dollars | irs.i1040gi.2025 p.97, IRA Deduction Worksheet line 6b |
| `us.sch1.ws.iradeduction.l7a` | Taxpayer phaseout cap | If neither covered, full age-based contribution limit. Otherwise if headroom >= phaseout width full limit; else multiply headroom by 35% (40% age 50+) for covered MFJ/QSS, otherwise70% (80% age 50+), round UP to next $10, minimum $200 | UP to $10, then dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 7a |
| `us.sch1.ws.iradeduction.l7b` | Spouse phaseout cap | Same separately for spouse | UP to $10, then dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 7b |
| `us.sch1.ws.iradeduction.l8` | Compensation | Wages/tips, eligible alimony and nontaxable combat pay; retirement-plan exceptions per line 20 instructions | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 8 |
| `us.sch1.ws.iradeduction.l9` | Self-employment compensation | max(0, eligible net earnings less us.sch1.l15 and l16) | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 9 |
| `us.sch1.ws.iradeduction.l10` | Total compensation | l8+l9; low combined MFJ compensation requires spousal allocation worksheet | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 10 |
| `us.sch1.ws.iradeduction.l11a` | Taxpayer contributions | Traditional contributions for 2025 by unextended due date | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 11a |
| `us.sch1.ws.iradeduction.l11b` | Spouse contributions | Same for spouse | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 11b |
| `us.sch1.ws.iradeduction.l12a` | Taxpayer deduction | min(l7a,l10,l11a), or elected smaller deduction | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 12a |
| `us.sch1.ws.iradeduction.l12b` | Spouse deduction | min(l7b,l10,l11b), or elected smaller; l12a+l12b to us.sch1.l20 | dollars | irs.i1040gi.2025 p.98, IRA Deduction Worksheet line 12b |
| `us.sch1.ws.iramagi.l1` | AGI without IRA deduction | us.f1040.l11a before us.sch1.l20 | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 1 |
| `us.sch1.ws.iramagi.l2` | Student loan interest | us.sch1.l21 | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 2 |
| `us.sch1.ws.iramagi.l3` | Foreign income/housing exclusion | Form 2555 l45; unsupported | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 3 |
| `us.sch1.ws.iramagi.l4` | Foreign housing deduction | Form 2555 l50; unsupported | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 4 |
| `us.sch1.ws.iramagi.l5` | Savings bond exclusion | Form 8815 l14; unsupported | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 5 |
| `us.sch1.ws.iramagi.l6` | Adoption benefits exclusion | Form 8839 l30; unsupported | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 6 |
| `us.sch1.ws.iramagi.l7` | Modified AGI | Sum l1 through l6 | dollars | irs.p590a.2025 p.16, Worksheet 1-1 line 7 |
| `us.sch1.ws.irareduced.l1` | Upper phaseout threshold | Applicable us.param.ira phaseout end | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 1 |
| `us.sch1.ws.irareduced.l2` | Modified AGI | Worksheet iramagi l7 | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 2 |
| `us.sch1.ws.irareduced.l3` | Headroom | l1−l2; >= width gives full deduction; l2>=l1 gives no deduction | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 3 |
| `us.sch1.ws.irareduced.l4` | Reduced cap | Covered MFJ/QSS: headroom ×35% (40% age 50+); others ×70% (80% age 50+); round UP to next $10, minimum $200 | UP to $10, then dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 4 |
| `us.sch1.ws.irareduced.l5` | Compensation | Eligible compensation less SE adjustments; lower-compensation spouse may use combined compensation less other spouse traditional/Roth contributions; never reduce by SE losses | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 5 |
| `us.sch1.ws.irareduced.l6` | Contributions | 2025 traditional contributions capped at us.param.ira.contribution_limit plus catch_up if eligible | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 6 |
| `us.sch1.ws.irareduced.l7` | Deduction | min(l4,l5,l6), or elected smaller; to us.sch1.l20 | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 7 |
| `us.sch1.ws.irareduced.l8` | Nondeductible contribution | min(l5,l6)−l7; to us.f8606.taxpayer.l1 | dollars | irs.p590a.2025 p.18, Worksheet 1-2 line 8 |

## Conditions and edge cases

Reuse `us.param.ira.contribution_limit` ($7,000), `.catch_up` ($1,000), `.covered_phaseout`, `.spouse_covered_phaseout`, and `.roth_phaseout` from params.toml. Contributions share a traditional/Roth annual limit per person; conversions and rollovers are not regular contributions (irs.p590a.2025 pp.8–9).

Worksheet columns are distinct spouses; contribution eligibility is separate from deductibility. A valid but nondeductible contribution goes to Form 8606; an ineligible excess goes to Form 5329. The IRA deduction may voluntarily be reduced (irs.i1040gi.2025 p.98, line 12).

If MFJ compensation is below $14,000 ($15,000 with one spouse age 50+, $16,000 both), use the publication's spousal compensation rule, not l10 twice. Allocate the higher-compensation spouse's traditional plus Roth contributions before determining the lower-compensation spouse's available compensation (irs.i1040gi.2025 p.98; irs.p590a.2025 pp.8–9,18).

Unsupported: Social Security with employer-plan coverage requiring AppendixB worksheets, foreign earned/housing exclusions, adoption/savings-bond exclusions, special repayment/difficulty-of-care contributions, recharacterizations, and missing retirement-plan coverage history. Current contribution plus taxable IRA distribution requires Pub 590-B Worksheet 1-1 and Form 8606 comparison described in f8606.md (irs.i1040gi.2025 pp.95–96; irs.p590a.2025 pp.14–16; irs.p590b.2025 pp.16–18).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| irs.p590a.2025 pp.17,19, Example1 | MFJ both39, salaries $66,000/$51,500; first spouse covered; MAGI $126,500; $7,000 contributed each | Publication prints covered deduction $6,825, nondeductible $175; uncovered deduction $7,000; total $13,825. Rounding inconsistency is unresolved below |
| irs.p590a.2025 pp.17,20, Example2 | MFJ both39; covered spouse earnings $45,500; other zero; MAGI $238,500; contribute $7,000 each | Covered deduction0; uncovered worksheet l1=$246,000,l2=$238,500,l3=$7,500,l4=$5,250,l5=$38,500,l6=$7,000,l7=$5,250,l8=$1,750 |
| irs.p590a.2025 p.16 | Single age 29; covered salary $72,000; MAGI $90,000; $7,000 contribution | Deduction0; nondeductible $7,000 |
| irs.p590a.2025 p.9, general limit example | Single age 34; compensation $24,000 | Maximum annual traditional contribution $7,000 |
| irs.p590a.2025 p.10, general limit continuation | Unmarried part-time student; compensation $3,500 | Maximum annual contribution $3,500 |
| irs.p590a.2025 p.10, spousal student example | MFJ both under50; student compensation0; other spouse compensation $30,000 and traditional contribution $7,000 | Available spousal compensation $23,000; contribution limit $7,000 each |
| irs.p590a.2025 p.10, age 53 example | Both53; earnings $3,800 and $48,000 | MFJ can contribute $8,000 each; separate filer with $3,800 earnings limited to $3,800 |
| irs.p590a.2025 p.10, missed contribution example | Age40; earnings $30,000;2025 contribution $3,000 against $7,000 limit | After April15,2026 cannot make up $4,000 for 2025 or add it to later limit |
| irs.p590a.2025 p.12, money-purchase coverage | Plan year July1–June30; employee left December31,2024; June30,2025 allocation paid February15,2026 | Covered for 2025 |
| irs.p590a.2025 p.12, discretionary profit-sharing coverage | Same plan dates; no June30 allocation/obligation; contribution decision December31,2025; paid February15,2026 | Active participant2026, not2025 |
| irs.p590a.2025 p.12, defined-benefit coverage | Plan year July1–June30; employee eligible for year ending June30,2025 but left December31,2024 | Covered for 2025 |

## Changes from prior year

Use the 2025 thresholds printed in the 2025 worksheet and existing parameter registry; no prior-year limits are imported (irs.i1040gi.2025 pp.97–98; irs.p590a.2025 p.2, What’s New).

## Open questions

IRS inconsistency: Pub 590-A p.19 Example1 prints $6,825, although line 4 instructs rounding upward to next $10, which yields $6,830 and $170 nondeductible. Preserve the published example as source transcription, not a passing algorithm assertion; resolve with an official correction or IRS clarification before treating this case as verified. The Form 1040 instructions p.98 explicitly require upward $10 rounding.

Verified existing parameters: catch-up age 50; reduced deduction minimum $200; $10 rounding unit; 35/40/70/80% worksheet factors are derived exactly from annual limit divided by phaseout width; source irs.i1040gi.2025 pp.97–98. AppendixB coupled Social Security examples/worksheets remain unsupported and need a dedicated complete spec.


Independent verification (2026-10-21): read the hash-verified cached final i1040gi pp.97-98 and Pub 590-A pp.9-10,16-20,40-44. Rechecked every formula/parameter row above against those worksheets, the phaseout endpoints, contribution compensation rules, and the worked numerical examples. Employer plan coverage examples on p.12 are factual classification examples: the engine asks for coverage evidence rather than deriving plan participation dates.

Corrections: the original table's single `Money/date list` contribution input was not an engine-supported type. The engine uses `us.ira_contributions.<person>` (Money) or Form 5498 box 1, a separate `us.ira.<person>.contributions_in_2026` nondeductible portion election, and `us.<person>.dob` (Date). Existing `us.<person>.covered_by_workplace_plan` is ORed with owner W-2 box 13. The MFS spouse-covered $0-$10,000 phaseout applies even when the taxpayer is not covered; lived-apart-all-year uses the single treatment. The implementation now includes this case.

The Pub 590-A Example 1 discrepancy is independently confirmed: p.19 prints $6,825, while worksheet line 4 and final i1040 p.98 require $6,830; engine/tests follow the printed rounding instruction and retain $170 nondeductible. Additional inconsistency found while checking the Roth coordination worksheet: p.40 prose says MAGI $150,000 and result $6,530; the actual p.44 illustration uses $151,000 and computes $6,540. Tests cover both the $150,000 full-limit endpoint and the actual $151,000/$6,540 worksheet.

Implementation: `retirement.rs` computes per-person contribution eligibility, reduced deduction with elected smaller deduction, nondeductible basis transfer, and a preliminary Pub 590-B Worksheet 1-1 taxable IRA amount before deduction MAGI. Schedule 1 line 20 sums the two per-person deductions. Low-compensation joint returns require explicit `us.ira.<person>.compensation` allocations; prior taxed excess may be absorbed when there are no concurrent distributions. The former blanket low-compensation rejection is replaced by the cited spousal rule. Age/cap/rounding/minimum parameters reuse the existing verified registry.

Unsupported diagnostics: covered-plan contributions coupled to Social Security (Appendix B); prior excess absorption with simultaneous distribution/conversion; inherited accounts, repayment/recharacterization/QCD/HSA-transfer histories via `has_unsupported_situation`; and missing per-spouse compensation at low joint earnings. Foreign/exclusion upstream forms retain existing unsupported boundaries. Contributions are entered net of timely returned principal; correction earnings must separately be reported in income and exception 21. Contribution timing and plan participation are evidence-backed interview inputs, not inferred from 5498 amounts.

Additional explicit unsupported boundaries: combined traditional/Roth contributions exceeding their shared contribution cap require allocation evidence (`us.ira.<person>.combined_excess_allocation`); a Pub 590-B Worksheet 1-1 override with both conversion and nonconversion distributions requires a complete mixed-allocation worksheet (`us.ira.<person>.mixed_worksheet_override`). Neither case is certified by the numerical preview.

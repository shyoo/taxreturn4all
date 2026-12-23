# Schedule CA (540): California Adjustments — Residents — TY2025

| | |
|---|---|
| Form | `schca` |
| Sources | `ftb.blank.schca.2025`, `ftb.p540.2025`, `ftb.p1001.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | Full-year resident ordinary-income adjustments: employer/personal HSA, HSA earnings/distributions, Treasury interest, other-state municipal interest, social security, unemployment, state refunds, educator expenses, specified alimony facts. CA medical/property tax/qualified mortgage/ordinary gifts/miscellaneous deductions and federal-AGI itemized limitation. Unsupported: special business/depreciation/basis/passive/capital differences, FTB3913/3526, noncash/carryover charitable and casualty/lottery/estate adjustments, arbitrary net adjustment inputs. No Schedule1-A AGI addback. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | Form 540 lines 1–5 |
| `ca.f540.l13` | Money | Federal AGI from federal Form 1040 line 11b | Form 540 line 13 |
| `us.f1040.*` | Various | Federal Form 1040 and Schedule 1 line items | Form 1040 / Sch 1 |
| `us.scha.*` | Various | Federal Schedule A line items | Schedule A |
| Named `ca.hsa.*`, `ca.interest.*`, `ca.alimony.*` inputs | Money | Specifically documented ordinary adjustments only; no arbitrary net adjustment input | FTB 540 Booklet pp.59–66 |

## Part I: Income Adjustment Schedule

Columns:
- **Column A**: Federal amount from Form 1040, Form 1040-SR, or Schedule 1.
- **Column B**: Subtractions from federal income (income exempt in CA, or federal additions).
- **Column C**: Additions to federal income (income taxable in CA but exempt federally, or disallowed federal deductions).

Line ids follow `forms/2025/schca.fields.toml`: Section A lines carry the Form 1040 line number without a section segment (`ca.schca.l2b.b`); Sections B and C carry the Schedule 1 line number under `s1` (`ca.schca.s1.l2a.c` is alimony received), and so do the totals on lines 10, 26 and 27. Column A repeats the federal return for every line the federal engine computes (Booklet p.58).

### Section A — Income from Federal Form 1040 / 1040-SR

| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.l1a.a` | Total amount from W-2 box 1 | Federal Form 1040 line 1a | Booklet p.58 |
| `ca.schca.l1h.a` | Other earned income | Federal Form 1040 line 1h | Booklet p.59 |
| `ca.schca.l1h.c` | Employer HSA contributions | W-2 box 12 code W $\rightarrow$ addition in Column C | Booklet p.59; Pub 1001 p.9 |
| `ca.schca.l1z.a` | Total wages (Federal) | Federal Form 1040 line 1z | Booklet p.59 |
| `ca.schca.l1z.b` | Total wages subtractions | Medicaid waiver payments if excluded | Booklet p.59 |
| `ca.schca.l1z.c` | Total wages additions | Add line 1a through line 1i, column C (engine: `ca.schca.l1h.c`) | Schedule CA (540) line 1z; Booklet p.59 |
| `ca.schca.l2a` | Tax-exempt interest (Federal) | Federal Form 1040 line 2a; the form prints one amount beside "2 Taxable interest. a" and no columns | Booklet p.58, Column A |
| `ca.schca.l2b.c` | Non-CA municipal bond interest | Interest from bonds of other states/localities, identified on federal Form 1040 line 2a $\rightarrow$ line 2, Column C (line 2a has no columns) | Booklet p.59; Pub 1001 p.8 |
| `ca.schca.l2b.a` | Taxable interest (Federal) | Federal Form 1040 line 2b | Booklet p.59 |
| `ca.schca.l2b.b` | U.S. obligation interest | Interest on U.S. savings bonds & Treasuries (1099-INT box 3) $\rightarrow$ Column B | Booklet p.59; Pub 1001 p.8 |
| `ca.schca.l2b.c` | HSA interest earnings | Interest earned inside HSA $\rightarrow$ Column C | Booklet p.59; Pub 1001 p.9 |
| `ca.schca.l3a` | Qualified dividends (Federal) | Federal Form 1040 line 3a (single amount, like `l2a`; also `l4a`, `l5a`, `l6a` from Form 1040 lines 4a-6a) | Booklet p.58, Column A |
| `ca.schca.l3b.a` | Ordinary dividends (Federal) | Federal Form 1040 line 3b | Booklet p.60 |
| `ca.schca.l3b.b` | Dividend subtractions | Subtractions for exempt mutual fund distributions | Booklet p.60 |
| `ca.schca.l3b.c` | HSA dividend earnings | Dividends earned inside HSA $\rightarrow$ Column C | Booklet p.60; Pub 1001 p.9 |
| `ca.schca.l4b.a` | IRA distributions (Federal) | Federal Form 1040 line 4b | Booklet p.60 |
| `ca.schca.l4b.b` | IRA basis subtraction | Distributions from previously taxed CA basis $\rightarrow$ Column B | Booklet p.60; Pub 1005 |
| `ca.schca.l5b.a` | Pensions & annuities (Federal) | Federal Form 1040 line 5b | Booklet p.60 |
| `ca.schca.l5b.b` | Pension subtractions | Tier 1/2 Railroad retirement benefits $\rightarrow$ Column B | Booklet p.60; Pub 1001 p.9 |
| `ca.schca.l6b.a` | Social security benefits (Federal) | Federal Form 1040 line 6b | Booklet p.60 |
| `ca.schca.l6b.b` | Social security California exclusion| **100% of federal line 6b** $\rightarrow$ Column B (CA never taxes social security!) | Booklet p.60; Pub 1001 p.10 |
| `ca.schca.l7a.a` | Capital gain or (loss) (Federal) | Federal Form 1040 line 7a | Booklet p.58, Column A |
| `ca.schca.l7a.b` | Capital loss adjustment | Difference between CA and federal capital gain/loss (Schedule D) | Booklet p.60; Pub 1001 p.11 |
| `ca.schca.l7a.c` | Capital gain adjustment | CA additions / HSA capital gains (Schedule D) | Booklet p.60; Pub 1001 p.9 |

### Section B — Additional Income from Federal Schedule 1 (Form 1040)

| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.s1.l1.a` | Taxable refunds of state/local tax | Federal Schedule 1 line 1 | Booklet p.61 |
| `ca.schca.s1.l1.b` | State tax refund subtraction | **100% of federal line 1** $\rightarrow$ Column B (CA never taxes state refunds!) | Booklet p.61; Pub 1001 p.11 |
| `ca.schca.s1.l2a.a`| Alimony received (Federal) | Federal Schedule 1 line 2a | Booklet p.61 |
| `ca.schca.s1.l3.a` | Business income or loss (Federal) | Federal Schedule 1 line 3 | Booklet p.61 |
| `ca.schca.s1.l3.b/c`| Business adjustments | Differences in Sec. 179 ($25k cap), bonus depreciation, NOLs | Booklet p.61; Pub 1001 p.13 |
| `ca.schca.s1.l4.a` | Other gains or losses (Federal) | Federal Schedule 1 line 4 | Booklet p.61 |
| `ca.schca.s1.l5.a` | Rental real estate, royalties, partnerships| Federal Schedule 1 line 5 | Booklet p.61 |
| `ca.schca.s1.l6.a` | Farm income or loss (Federal) | Federal Schedule 1 line 6 | Booklet p.61 |
| `ca.schca.s1.l7.a` | Unemployment compensation (Federal) | Federal Schedule 1 line 7 | Booklet p.61 |
| `ca.schca.s1.l7.b` | Unemployment exclusion | **100% of federal line 7** $\rightarrow$ Column B (CA never taxes unemployment!) | Booklet p.61; Pub 1001 p.12 |
| `ca.schca.s1.l8e.c`| Archer MSA to HSA rollover | Taxable rollover income only; separate 12.5% FTB3805P tax (unsupported) $\rightarrow$ Column C | Booklet p.62; Pub 1001 p.10 |
| `ca.schca.s1.l8f.a`| Nonqualified HSA distribution | Federal Schedule 1 line 8f | Booklet p.62 |
| `ca.schca.s1.l8f.b`| Nonqualified HSA distribution subtraction | Federally taxable nonqualified HSA distribution subtracted under Schedule CA p.62 $\rightarrow$ Column B | Booklet p.62; Pub 1001 p.10 |
| `ca.schca.s1.l8z.a`| Other income (Federal) | Federal Schedule 1 line 8z | Booklet p.62 |
| `ca.schca.s1.l9a.a`| Total other income (Federal) | Federal Schedule 1 line 9 | Booklet p.58, Column A |
| `ca.schca.s1.l9a.b`| Total other income subtractions | Add line 8a through line 8z, column B | Schedule CA (540) line 9a |
| `ca.schca.s1.l9a.c`| Total other income additions | Add line 8a through line 8z, column C (no engine rule yet produces one) | Schedule CA (540) line 9a |
| `ca.schca.s1.l10.a`| Total income (Federal) | Section A line 1z through line 7a + Section B line 1 through line 7 + line 9a | Schedule CA (540) line 10; Booklet p.58 |
| `ca.schca.s1.l10.b`| Total income subtractions | Section A line 1z through line 7a + Section B line 1 through line 7, line 9a and lines 9b1-9b3, column B. Line 10 is one total over Sections A and B; the form has no separate Section A total | Schedule CA (540) line 10; Booklet p.64 |
| `ca.schca.s1.l10.c`| Total income additions | Section A line 1z through line 7a + Section B line 1 through line 7 and line 9a, column C | Schedule CA (540) line 10; Booklet p.64 |

### Section C — Adjustments to Income (Above-the-Line)

| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.s1.l11.a`| Educator expenses (Federal) | Federal Schedule 1 line 11 (disallowed in column B) | Booklet p.64 |
| `ca.schca.s1.l13.a`| HSA deduction (Federal) | Federal Schedule 1 line 13 | Booklet p.65 |
| `ca.schca.s1.l13.b`| HSA deduction disallowance | **100% of federal line 13** $\rightarrow$ Column B (CA disallows HSA deduction!) | Booklet p.65; Pub 1001 p.9 |
| `ca.schca.s1.l14.a`| Moving expenses (Federal) | Federal Schedule 1 line 14 | Booklet p.65 |
| `ca.schca.s1.l14.c`| CA moving expenses (FTB 3913) | CA allows moving expense deductions for all qualified taxpayers $\rightarrow$ Col C | Booklet p.65; Pub 1001 p.16 |
| `ca.schca.s1.l15.a`| Deductible 1/2 of SE tax (Federal) | Federal Schedule 1 line 15 (CA conforms, no adjustment) | Booklet p.65 |
| `ca.schca.s1.l16.a`| Self-employed retirement plans | Federal Schedule 1 line 16 | Booklet p.65 |
| `ca.schca.s1.l17.a`| Self-employed health insurance | Federal Schedule 1 line 17 | Booklet p.65 |
| `ca.schca.s1.l18.a`| Early savings withdrawal penalty | Federal Schedule 1 line 18 (CA conforms) | Booklet p.65 |
| `ca.schca.s1.l19a.a`| Alimony paid (Federal) | Federal Schedule 1 line 19a | Booklet p.65 |
| `ca.schca.s1.l20.a`| IRA deduction (Federal) | Federal Schedule 1 line 20 | Booklet p.65 |
| `ca.schca.s1.l21.a`| Student loan interest (Federal) | Federal Schedule 1 line 21 (CA conforms) | Booklet p.65 |
| `ca.schca.s1.l24.a`| Other adjustments (Federal) | Federal Schedule 1 line 24 (Schedule 1-A is separate, below AGI) | Booklet p.65 |
| `ca.schca.s1.l26.a`| Total adjustments (Federal) | Add line 11 through line 23 and line 25 | Schedule CA (540) line 26; Booklet p.58 |
| `ca.schca.s1.l26.b`| Total adjustments subtractions | Add line 11 through line 23 and line 25, column B | Schedule CA (540) line 26; Booklet p.66 |
| `ca.schca.s1.l26.c`| Total adjustments additions | Add line 11 through line 23 and line 25, column C | Schedule CA (540) line 26; Booklet p.66 |
| `ca.schca.s1.l27.a`| Total (Federal) | `ca.schca.s1.l10.a` - `ca.schca.s1.l26.a`; should equal federal Form 1040 line 11b | Schedule CA (540) line 27; Booklet p.58 |
| `ca.schca.s1.l27.b`| **Net B (positive to 54014; negative to 54016)**| `ca.schca.s1.l10.b` - `ca.schca.s1.l26.b` | Form 540 line 14; Booklet p.66 |
| `ca.schca.s1.l27.c`| **Net C (positive to 54016; negative to 54014)** | `ca.schca.s1.l10.c` - `ca.schca.s1.l26.c` | Form 540 line 16; Booklet p.66 |

---

## Part II: Adjustments to Federal Itemized Deductions

### Lines 1 through 18: Itemized Deduction Adjustments
| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.s2.l1.a` | Medical & dental (Federal) | Federal Schedule A line 1 | Booklet p.65 |
| `ca.schca.s2.l4.c` | Additional California medical deduction | Additional allowable medical deduction after federal-AGI floor $\rightarrow$ Column C | Booklet p.65; Pub 1001 p.23 |
| `ca.schca.s2.l4` | CA medical deduction | $\max(0, \text{Line 1 CA} - 7.5\% \times \text{federal AGI})$ | Booklet p.65 |
| `ca.schca.s2.l5a.a`| State & local income tax (Federal)| Federal Schedule A line 5a | Booklet p.66 |
| `ca.schca.s2.l5a.b`| Disallowance of state income tax | **100% of federal line 5a** $\rightarrow$ Column B (CA disallows state income tax!) | Booklet p.66; R&TC §17220 |
| `ca.schca.s2.l5e.c`| Uncapped real estate taxes | Excess of real estate/personal property tax over $40,000 SALT cap ($20,000 MFS, with federal phase-down) $\rightarrow$ Col C | Booklet p.66; Pub 1001 p.24 |
| `ca.schca.s2.l7` | Total taxes for California | Line 5e Col A - Col B + Col C + Line 6 | Booklet p.66 |
| `ca.schca.s2.l8a.c`| Mortgage interest over $750k cap | Additional interest deductible under CA $1M / $100k limit $\rightarrow$ Col C | Booklet p.66; Pub 1001 p.24 |
| `ca.schca.s2.l10` | Total interest for California | Line 8e Col A - Col B + Col C + Line 9 | Booklet p.66 |
| `ca.schca.s2.l14` | Gifts to charity for California | Line 11 + Line 12 + Line 13 (with 30% / 5-yr carryover adjustments) | Booklet p.67 |
| `ca.schca.s2.l15` | Casualty and theft losses | Computed on California Form 4684 $\rightarrow$ Col B or C | Booklet p.67 |
| `ca.schca.s2.l16.b`| Gambling / estate tax adjustments | Subtract CA lottery losses or federal estate tax on IRD $\rightarrow$ Col B | Booklet p.67 |
| `ca.schca.s2.l17` | Total adjustments | Sum of lines 4, 7, 10, 14, 15, 16 in Columns A, B, C | Booklet p.67 |
| `ca.schca.s2.l18` | Total adjustments balance | Line 17 Col A - Line 17 Col B + Line 17 Col C | Booklet p.67 |

### Lines 19 through 25: Job Expenses & 2% Miscellaneous Deductions (CA Specific)
| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.s2.l19` | Unreimbursed employee expenses | Form 2106 expenses (travel, union dues, uniforms) | Booklet p.67; R&TC §17076 |
| `ca.schca.s2.l20` | Tax preparation fees | Fees paid for tax advice, return preparation, software | Booklet p.67 |
| `ca.schca.s2.l21` | Other investment/safe deposit box | Investment advisory fees, safe deposit box rental | Booklet p.67 |
| `ca.schca.s2.l22` | Add lines 19, 20, 21 | `l19` + `l20` + `l21` | Booklet p.67 |
| `ca.schca.s2.l23` | Federal AGI | Form 540 line 13 | Booklet p.67 |
| `ca.schca.s2.l24` | 2% of federal AGI | `l23` $\times 2\%$ (0.02) | Booklet p.67 |
| `ca.schca.s2.l25` | Allowable 2% miscellaneous | $\max(0, \text{l22} - \text{l24})$ | Booklet p.67 |

### Lines 26 through 30: Total Itemized Deductions and Limitation
| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.s2.l26` | Total itemized deductions | Line 18 + Line 25 | Booklet p.67 |
| `ca.schca.s2.l27` | Other adjustments | Adoption cost credit adjustment, nontaxable income expenses | Booklet p.68 |
| `ca.schca.s2.l28` | Combine lines 26 and 27 | `l26` + `l27` | Booklet p.68 |
| `ca.schca.s2.l29` | Itemized deduction limitation | If federal AGI $\le$ threshold ($252,203 Single/MFS, $378,310 HOH, $504,411 MFJ/QSS): `l28`; Else: from Itemized Deductions Worksheet | Booklet p.68 |
| `ca.schca.s2.l30` | Allowable deduction (Form 540 line 18)| $\max(\text{Line 29}, \text{CA Standard Deduction})$ (unless MFS spouse itemizes $\rightarrow$ Line 29 mandatory) | Form 540 line 18; Booklet p.68 |

### Itemized Deductions Worksheet (Booklet p.68)
For taxpayers whose federal AGI on Form 540 line 13 exceeds the threshold ($252,203 Single/MFS, $378,310 HOH, $504,411 MFJ/QSS):
1. Line 1: Schedule CA Part II line 28.
2. Line 2: Sum of Schedule A line 4 (medical), line 9 (investment interest), line 15 (casualty/theft), and gambling losses on line 16.
3. Line 3: Line 1 minus Line 2. (If zero, stop; enter Line 1 on Line 29).
4. Line 4: Line 3 $\times 80\%$ (0.80).
5. Line 5: Form 540 line 13 (Federal AGI).
6. Line 6: Filing status threshold ($252,203 / $378,310 / $504,411).
7. Line 7: Line 5 minus Line 6. (If $\le 0$, stop; enter Line 1 on Line 29).
8. Line 8: Line 7 $\times 6\%$ (0.06).
9. Line 9: Smaller of Line 4 or Line 8.
10. Line 10: Total itemized deductions = Line 1 minus Line 9 $\rightarrow$ enter on Schedule CA Part II line 29.

## Worked examples (become tests)

### Example 1: Full Schedule CA Flow (Standard Single Professional)
- **Federal Form 1040 line 1z (W-2 Wages)**: $110,000
- **W-2 Box 12 Code W (Employer HSA contribution)**: $3,500
- **Federal Form 1040 line 2b (Taxable interest)**: $1,200 (includes $400 Treasury interest)
- **Federal Form 1040 line 6b (Social security)**: $0
- **Federal Schedule 1 line 1 (State tax refund)**: $800
- **Federal Schedule 1 line 13 (HSA deduction)**: $0
- **Federal AGI (Form 540 line 13)**: $112,000 ($110,000 + $1,200 + $800)
- **Schedule CA Part I Adjustments**:
  - `l1h.c` = $3,500 (W-2 box 12 code W added)
  - `l2b.b` = $400 (Treasury interest subtracted)
  - `s1.l1.b` = $800 (State tax refund subtracted)
  - Total Subtractions (`s1.l27.b`): $\$400 + \$800 = \mathbf{\$1,200} \rightarrow$ Form 540 line 14.
  - Total Additions (`s1.l27.c`): $\mathbf{\$3,500} \rightarrow$ Form 540 line 16.
  - California AGI (Form 540 line 17) = $\$112,000 - \$1,200 + \$3,500 = \mathbf{\$114,300}$.
- **Itemized Deductions vs Standard Deduction**:
  - Taxpayer took standard deduction federally ($15,750).
  - California standard deduction: $5,706.
  - California itemized: Property taxes $4,000 + Charitable gifts $3,000 + Tax prep fee $400 - 2% floor ($2,240) = $7,000 total.
  - Line 30 takes larger of $7,000 (itemized) or $5,706 (standard) $\rightarrow$ **$7,000** entered on Form 540 line 18!

## Changes from prior year

- Itemized deduction limitation thresholds indexed by 3.0% (Single/MFS $252,203, HOH $378,310, MFJ/QSS $504,411).
- Nonconformity added for P.L. 119-21 Schedule 1-A federal deductions.

## Open questions

- Verification corrections and supported boundary: Verified against cached ftb.p540.2025 Schedule CA instructions pp.58-68 and ftb.blank.schca.2025. Corrected educator expenses: federal Schedule 1 line 11 is disallowed (column B). Removed fictitious Schedule 1-A line 24 adjustment: tips/overtime/senior/car-loan deductions are below federal AGI and therefore never enter Form 540 line 13. Corrected federal SALT cap discussion to $40,000/$20,000 for TY2025; CA excludes state income and general sales taxes but permits uncapped qualifying property taxes. Medical expenses use FEDERAL AGI and HSA adjustment is line 4 column C. Net negative line 27 columns transfer as positive amounts to the opposite Form 540 adjustment line. Capital gain is line 7a. Synthetic example corrected federal AGI: $110,000+$1,200+$800=$112,000; CA AGI=$114,300. Source describes federal AGI itemized limitation and protected federal Schedule A deductions. Unsupported: basis/depreciation/business/passive differences, FTB3913 moving costs, FTB3526 investment-interest differences, special charitable/casualty/lottery/estate adjustments, other adjustments. Named CA mortgage facts require eligibility confirmation. No generic net adjustment bypass is supported.

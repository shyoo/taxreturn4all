# California Health Savings Account (HSA) Nonconformity — TY2025

| | |
|---|---|
| Form | `ca-hsa-nonconformity` |
| Sources | `ftb.p1001.2025`, `ftb.p540.2025`, `ftb.blank.schca.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | HSA employer code W, personal federal deduction disallowance, interest/dividend earnings, federally taxable nonqualified distribution subtraction, and medical itemized adjustment. Unsupported: cumulative basis ledger, HSA capital gains/losses (Schedule D), Archer MSA rollover and FTB3805P tax. Medical adjustment follows federal AGI floor, PartII4 C. |

## Background and Statutory Framework

Federal law allows eligible individuals enrolled in high-deductible health plans (HDHPs) to establish Health Savings Accounts (HSAs) under IRC §223. Federally:
1. Individual contributions are deductible above-the-line (Schedule 1 line 13).
2. Employer contributions (including pre-tax employee salary reductions under Section 125 cafeteria plans) are excluded from gross wages (W-2 box 12, code W).
3. Earnings (interest, dividends, capital gains) inside an HSA grow tax-free.
4. Distributions used for qualified medical expenses are tax-free.
5. Distributions not used for qualified medical expenses are subject to income tax and a 20% federal penalty (Form 8889).

**California Law Does Not Conform**:
California Revenue and Taxation Code (R&TC) has never conformed to IRC §223. For California tax purposes, an HSA is treated as a standard taxable brokerage or bank account. As a result:
- Contributions receive no tax deduction and employer contributions are taxable wages.
- Earnings are taxable in California in the year earned.
- The taxpayer maintains a **California basis** in the HSA equal to all contributions and previously taxed earnings.
- Distributions are tax-free to the extent of California basis.
- Medical expenses paid with HSA funds may be claimed as itemized deductions in California (since the funds were already taxed).

## Schedule CA (540) Adjustments

### 1. Contributions (Individual and Employer)
| Item | Federal Treatment | California Treatment | Schedule CA (540) Line | Citation |
|---|---|---|---|---|
| **Individual HSA Deduction** | Deducted on federal Schedule 1 line 13 | Not allowed in CA. The federal deduction is subtracted from adjustments, effectively increasing California income. | **Part I, Section C, Line 13, Column B** (Subtractions) | FTB Pub 1001 (2025) p.9; FTB 540 Booklet p.65 |
| **Employer HSA Contributions** | Excluded from federal W-2 box 1 wages (reported in W-2 box 12, code W) | Taxable wages in California. Must be added to California wages. | **Part I, Section A, Line 1h, Column C** (Additions) | FTB Pub 1001 (2025) p.9; FTB 540 Booklet p.59 |

### 2. Earnings Inside the HSA
| Item | Federal Treatment | California Treatment | Schedule CA (540) Line | Citation |
|---|---|---|---|---|
| **Interest Income** | Tax-deferred / exempt | Taxable in the year earned. | **Part I, Section A, Line 2b, Column C** (Additions) | FTB Pub 1001 (2025) p.9; FTB 540 Booklet p.59 |
| **Dividend Income** | Tax-deferred / exempt | Taxable in the year earned. | **Part I, Section A, Line 3b, Column C** (Additions) | FTB Pub 1001 (2025) p.9; FTB 540 Booklet p.60 |
| **Capital Gains / Losses** | Tax-deferred / exempt | Taxable upon realization under California rules. Report on CA Schedule D. | **Part I, Section A, Line 7a, Column C (gain) or Column B (loss)** | FTB Pub 1001 (2025) p.9; FTB 540 Booklet p.60 |

### 3. California Basis and Distributions
1. **California Basis Calculation**:
   $$\text{CA Basis} = \sum (\text{Individual Contributions} + \text{Employer Contributions} + \text{Previously Taxed Earnings}) - \sum \text{Prior Distributions}$$
2. **Qualified Distributions**:
   - Federally: Excluded from income.
   - California: Excluded from income (return of already-taxed basis). No adjustment on Schedule CA.
3. **Nonqualified Distributions (Not Used for Medical Expenses)**:
   - Federally: Included in gross income on Form 1040 Schedule 1 line 8f, plus 20% federal penalty.
   - California: Because California previously taxed the contributions and earnings, nonqualified distributions are **non-taxable for California** as directed by Schedule CA line 8f instructions; cross-year basis tracking is outside the implementation.
   - Adjustment: Enter the amount of the federally taxable distribution (the amount federally included) on **Schedule CA (540) Part I, Section B, Line 8f, Column B** (Subtractions) (FTB Pub 1001 p.10; FTB 540 Booklet p.62).
   - California does not impose the 20% federal penalty on distributions from basis.
4. **Rollover from Archer MSA to HSA**:
   - Under federal law, tax-free rollover.
   - Under California law, California does not recognize HSAs. A rollover from an Archer MSA to an HSA is treated as a nonqualified distribution from the Archer MSA, taxable in California and subject to the **12.5% penalty** under R&TC §17215.
   - Adjustment: Enter the rollover amount (less any previously taxed earnings) on **Schedule CA (540) Part I, Section B, Line 8e, Column C** (Additions) (FTB Pub 1001 p.10; FTB 540 Booklet p.62).

### 4. Itemized Medical Expenses Paid from HSA
- **Federal Law (IRC §223(f)(6))**: Taxpayers cannot deduct medical expenses on Schedule A if paid using funds distributed from an HSA.
- **California Law**: California does not conform to IRC §223(f)(6). Because HSA funds are after-tax dollars in California, medical expenses paid with HSA distributions may be deductible after the federal-AGI floor on California Schedule CA (540) Part II!
- **Adjustment**: Enter the medical expenses paid from the HSA (subject to the 7.5% federal AGI floor) on **Schedule CA (540) Part II, Line 4, Column C** (Additions) (FTB Pub 1001 p.23).

## Lines Summary

| Line id | Description | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.schca.l1h.c` | Employer HSA contributions | W-2 box 12 code W amount $\rightarrow$ enter in Column C | dollars | FTB Pub 1001 p.9; Booklet p.59 |
| `ca.schca.l2b.c` | HSA interest earnings | Current year interest inside HSA $\rightarrow$ enter in Column C | dollars | FTB Pub 1001 p.9; Booklet p.59 |
| `ca.schca.l3b.c` | HSA dividend earnings | Current year ordinary dividends inside HSA $\rightarrow$ enter in Column C | dollars | FTB Pub 1001 p.9; Booklet p.60 |
| `ca.schca.l7a.c` | HSA net capital gains | Current year net capital gains realized inside HSA $\rightarrow$ enter in Column C | dollars | FTB Pub 1001 p.9; Booklet p.60 |
| `ca.schca.s1.l8f.b` | Nonqualified HSA distribution | Federally taxable HSA distribution under Schedule CA p.62 $\rightarrow$ enter in Column B | dollars | FTB Pub 1001 p.10; Booklet p.62 |
| `ca.schca.s1.l13.b` | Federal HSA deduction | Federal Form 1040 Schedule 1 line 13 $\rightarrow$ enter in Column B | dollars | FTB Pub 1001 p.9; Booklet p.65 |
| `ca.schca.s2.l4.c` | Medical expenses paid from HSA | Qualified medical expenses paid from HSA funds $\rightarrow$ enter in Column C | dollars | FTB Pub 1001 p.23 |

## Conditions and edge cases

1. **No California Form 8889**: California has no equivalent to IRS Form 8889. All HSA adjustments flow through Schedule CA (540).
2. **Double Nonconformity on Salary Reductions**: If an employee contributes to an HSA through pre-tax payroll deductions (cafeteria plan), the employer reports this in W-2 box 12 code W and excludes it from box 1 wages. In California, this must be added back on Schedule CA line 1h Column C. If the employee also made direct post-tax contributions and claimed an above-the-line deduction on Schedule 1 line 13, that deduction is subtracted on Schedule CA line 13 Column B. Both adjustments correctly make all HSA contributions taxable in California.
3. **Tracking Cumulative Basis**: Taxpayers must maintain a cumulative record of California HSA basis across tax years to determine future distribution taxability.

## Worked examples (become tests)

### Example 1: Standard Employee with W-2 Box 12 Code W and HSA Interest
- **W-2 Box 1 Federal Wages**: $90,000
- **W-2 Box 12 Code W (Employer + Cafeteria HSA contribution)**: $4,150
- **Direct personal HSA contribution**: $0 (no federal Sch 1 line 13)
- **HSA Interest earned in 2025**: $120
- **HSA Qualified medical distributions**: $800
- **California Adjustments**:
  - `ca.schca.l1h.c` = **$4,150** (adds $4,150 to California wages).
  - `ca.schca.l2b.c` = **$120** (adds $120 to California interest).
  - Qualified distributions: $0 adjustment (tax-free).
  - California basis increases by $\$4,150 + \$120 - \$800 = \$3,470$.

### Example 2: Nonqualified Distribution Excluded up to CA Basis
- **Taxpayer took nonqualified distribution of $1,500 in 2025**
- **Federal treatment**: Reported on Schedule 1 line 8f as $1,500 taxable income + 20% federal penalty ($300).
- **California basis before distribution**: $5,000.
- **California adjustment**:
  - Because CA basis ($5,000) $\ge$ distribution ($1,500), the entire $1,500 is tax-free in California.
  - `ca.schca.s1.l8f.b` = **$1,500** (subtracted in Column B from federal income).
  - California basis reduces to $\$5,000 - \$1,500 = \$3,500$.
  - No California 20% penalty.

## Changes from prior year

- None. California continues its longstanding nonconformity with IRC §223.

## Open questions

- Verification corrections and supported boundary: Verified cached ftb.p1001.2025 pp.9-10,23 and ftb.p540.2025 pp.59,62,65-66. Corrected medical adjustment to Part II line 4 column C after 7.5% FEDERAL AGI floor, not line 1 column C. Corrected income distribution rule: Schedule CA p.62 directs the federally included nonqualified distribution to column B; the spec invented a min(distribution,basis) computational cap absent from that instruction. Basis records remain taxpayer records; automated cross-year basis maintenance is unsupported. Archer MSA rollover additional 12.5% tax is a separate FTB3805P tax, never included in the income addition itself; rollover and HSA capital gains/losses stay unsupported. Employer code W, HSA interest/dividends, federal deduction disallowance and federally taxable distribution subtraction are implemented. Examples are synthetic, not attributed FTB examples.

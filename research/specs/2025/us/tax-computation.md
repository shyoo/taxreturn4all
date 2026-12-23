# Tax Computation: Tax Table, Tax Computation Worksheet, and QDCGT Worksheet — TY2025

| | |
|---|---|
| Form | `tax-computation` |
| Sources | `irs.i1040gi.2025`, `irs.f1040.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Tax Table computation for taxable income < $100,000 (computed via midpoint formula pursuant to IRC § 3), Tax Computation Worksheet for taxable income >= $100,000, and the complete 25-line Qualified Dividends and Capital Gain Tax Worksheet (QDCGT). Trigger rules for when the Schedule D Tax Worksheet is required instead. Unsupported for Phase 1: Form 8615 (Kiddie Tax), Schedule J (farm income averaging), Foreign Earned Income Tax Worksheet (Form 2555), Schedule D Tax Worksheet computation (referenced as external delegate). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l15` | Money | Taxable income from Form 1040 line 15 | Form 1040 line 15 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | i1040gi (2025) p.13-16 |
| `us.f1040.l3a` | Money | Qualified dividends | Form 1040 line 3a |
| `us.f1040.l7a` | Money | Capital gain or loss | Form 1040 line 7a |
| `us.schd.filed` | Boolean | True if Schedule D is required to be filed | i1040gi (2025) p.33, 36 |
| `us.schd.l15` | Money | Net long-term capital gain or loss from Schedule D line 15 | Schedule D line 15 |
| `us.schd.l16` | Money | Net capital gain or loss from Schedule D line 16 | Schedule D line 16 |
| `us.schd.l18` | Money | 28% rate gain from Schedule D line 18 | Schedule D line 18 |
| `us.schd.l19` | Money | Unrecaptured section 1250 gain from Schedule D line 19 | Schedule D line 19 |
| `us.f4952.l4g` | Money | Amount from Form 4952 line 4g (investment interest) | Form 4952 line 4g; i1040gi p.36 |

## Lines

### 1. Determination of Computation Method
| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.tax_calc.needs_schd_ws` | Schedule D Tax Worksheet required | (`us.schd.filed` and `us.schd.l15 > 0` and `us.schd.l16 > 0` and (`us.schd.l18 > 0` or `us.schd.l19 > 0`)) or (`us.f4952.l4g > 0`) | none | i1040gi (2025) p.36 |
| `us.tax_calc.eligible_qdcgt` | QDCGT Worksheet eligible | `!us.tax_calc.needs_schd_ws` and (`us.f1040.l3a > 0` or (`!us.schd.filed` and `us.f1040.l7a > 0`) or (`us.schd.filed` and `us.schd.l15 > 0` and `us.schd.l16 > 0`)) | none | i1040gi (2025) p.36 |
| `us.tax_calc.method` | Selected computation method | If `needs_schd_ws`: `schd_tax_ws`; Else if `eligible_qdcgt`: `qdcgt_ws`; Else if `l15 < $100,000`: `tax_table`; Else: `tax_computation_ws` | none | i1040gi (2025) p.36 |

### 2. Qualified Dividends and Capital Gain Tax Worksheet (i1040gi p.38)
| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.ws.qdcgt.l1` | Taxable income | `us.f1040.l15` | dollars | i1040gi (2025) p.38, Line 1 |
| `us.f1040.ws.qdcgt.l2` | Qualified dividends | `us.f1040.l3a` | dollars | i1040gi (2025) p.38, Line 2 |
| `us.f1040.ws.qdcgt.l3` | Net capital gain | If `us.schd.filed`: max(0, min(`us.schd.l15`, `us.schd.l16`)); Else: `us.f1040.l7a` | dollars | i1040gi (2025) p.38, Line 3 |
| `us.f1040.ws.qdcgt.l4` | Add lines 2 and 3 | `l2` + `l3` | dollars | i1040gi (2025) p.38, Line 4 |
| `us.f1040.ws.qdcgt.l5` | Ordinary income | max(0, `l1` - `l4`) | dollars | i1040gi (2025) p.38, Line 5 |
| `us.f1040.ws.qdcgt.l6` | 0% capital gains threshold | Single/MFS: $48,350; MFJ/QSS: $96,700; HOH: $64,750 | dollars | i1040gi (2025) p.38, Line 6; Rev. Proc. 2024-40 § 3.03 |
| `us.f1040.ws.qdcgt.l7` | Smaller of line 1 or line 6 | min(`l1`, `l6`) | dollars | i1040gi (2025) p.38, Line 7 |
| `us.f1040.ws.qdcgt.l8` | Smaller of line 5 or line 7 | min(`l5`, `l7`) | dollars | i1040gi (2025) p.38, Line 8 |
| `us.f1040.ws.qdcgt.l9` | Amount taxed at 0% | `l7` - `l8` | dollars | i1040gi (2025) p.38, Line 9 |
| `us.f1040.ws.qdcgt.l10`| Smaller of line 1 or line 4 | min(`l1`, `l4`) | dollars | i1040gi (2025) p.38, Line 10 |
| `us.f1040.ws.qdcgt.l11`| Amount from line 9 | `us.f1040.ws.qdcgt.l9` | dollars | i1040gi (2025) p.38, Line 11 |
| `us.f1040.ws.qdcgt.l12`| Subtract line 11 from line 10 | `l10` - `l11` | dollars | i1040gi (2025) p.38, Line 12 |
| `us.f1040.ws.qdcgt.l13`| 15% capital gains threshold | Single: $533,400; MFS: $300,000; MFJ/QSS: $600,050; HOH: $566,700 | dollars | i1040gi (2025) p.38, Line 13; Rev. Proc. 2024-40 § 3.03 |
| `us.f1040.ws.qdcgt.l14`| Smaller of line 1 or line 13 | min(`l1`, `l13`) | dollars | i1040gi (2025) p.38, Line 14 |
| `us.f1040.ws.qdcgt.l15`| Add lines 5 and 9 | `l5` + `l9` | dollars | i1040gi (2025) p.38, Line 15 |
| `us.f1040.ws.qdcgt.l16`| Subtract line 15 from line 14 | max(0, `l14` - `l15`) | dollars | i1040gi (2025) p.38, Line 16 |
| `us.f1040.ws.qdcgt.l17`| Smaller of line 12 or line 16 | min(`l12`, `l16`) | dollars | i1040gi (2025) p.38, Line 17 |
| `us.f1040.ws.qdcgt.l18`| Multiply line 17 by 15% | `l17` * 0.15 | dollars | i1040gi (2025) p.38, Line 18 |
| `us.f1040.ws.qdcgt.l19`| Add lines 9 and 17 | `l9` + `l17` | dollars | i1040gi (2025) p.38, Line 19 |
| `us.f1040.ws.qdcgt.l20`| Subtract line 19 from line 10 | `l10` - `l19` | dollars | i1040gi (2025) p.38, Line 20 |
| `us.f1040.ws.qdcgt.l21`| Multiply line 20 by 20% | `l20` * 0.20 | dollars | i1040gi (2025) p.38, Line 21 |
| `us.f1040.ws.qdcgt.l22`| Tax on line 5 | Tax on `l5` using Tax Table or Tax Comp Worksheet | dollars | i1040gi (2025) p.38, Line 22 |
| `us.f1040.ws.qdcgt.l23`| Add lines 18, 21, and 22 | `l18` + `l21` + `l22` | dollars | i1040gi (2025) p.38, Line 23 |
| `us.f1040.ws.qdcgt.l24`| Tax on line 1 | Tax on `l1` using Tax Table or Tax Comp Worksheet | dollars | i1040gi (2025) p.38, Line 24 |
| `us.f1040.ws.qdcgt.l25`| Tax on all taxable income | min(`l23`, `l24`) -> Form 1040 line 16 | dollars | i1040gi (2025) p.38, Line 25 |

### 3. Tax Computation Worksheet (Taxable Income >= $100,000) (i1040gi p.80)
For taxable income $T \ge \$100,000$:

| Filing Status | Taxable Income Range | Multiplication Rate (b) | Subtraction Amount (d) | Formula `T * b - d` |
|---|---|---|---|---|
| **Single** | $100,000 – $103,350 | 22% (0.22) | $5,086.00 | `T * 0.22 - 5086.00` |
| Single | $103,350 – $197,300 | 24% (0.24) | $7,153.00 | `T * 0.24 - 7153.00` |
| Single | $197,300 – $250,525 | 32% (0.32) | $22,937.00 | `T * 0.32 - 22937.00` |
| Single | $250,525 – $626,350 | 35% (0.35) | $30,452.75 | `T * 0.35 - 30452.75` |
| Single | Over $626,350 | 37% (0.37) | $42,979.75 | `T * 0.37 - 42979.75` |
| **MFJ / QSS** | $100,000 – $206,700 | 22% (0.22) | $10,172.00 | `T * 0.22 - 10172.00` |
| MFJ / QSS | $206,700 – $394,600 | 24% (0.24) | $14,306.00 | `T * 0.24 - 14306.00` |
| MFJ / QSS | $394,600 – $501,050 | 32% (0.32) | $45,874.00 | `T * 0.32 - 45874.00` |
| MFJ / QSS | $501,050 – $751,600 | 35% (0.35) | $60,905.50 | `T * 0.35 - 60905.50` |
| MFJ / QSS | Over $751,600 | 37% (0.37) | $75,937.50 | `T * 0.37 - 75937.50` |
| **MFS** | $100,000 – $103,350 | 22% (0.22) | $5,086.00 | `T * 0.22 - 5086.00` |
| MFS | $103,350 – $197,300 | 24% (0.24) | $7,153.00 | `T * 0.24 - 7153.00` |
| MFS | $197,300 – $250,525 | 32% (0.32) | $22,937.00 | `T * 0.32 - 22937.00` |
| MFS | $250,525 – $375,800 | 35% (0.35) | $30,452.75 | `T * 0.35 - 30452.75` |
| MFS | Over $375,800 | 37% (0.37) | $37,968.75 | `T * 0.37 - 37968.75` |
| **HOH** | $100,000 – $103,350 | 22% (0.22) | $6,825.00 | `T * 0.22 - 6825.00` |
| HOH | $103,350 – $197,300 | 24% (0.24) | $8,892.00 | `T * 0.24 - 8892.00` |
| HOH | $197,300 – $250,500 | 32% (0.32) | $24,676.00 | `T * 0.32 - 24676.00` |
| HOH | $250,500 – $626,350 | 35% (0.35) | $32,191.00 | `T * 0.35 - 32191.00` |
| HOH | Over $626,350 | 37% (0.37) | $44,718.00 | `T * 0.37 - 44718.00` |

### 4. Mathematical Derivation of the Tax Table ($50 and $25 Rows)
Pursuant to **IRC § 3(a)**:
"The Secretary shall prescribe tables for determining the tax... The amounts of tax so shown in such tables shall be computed on the basis of the taxable income of the individual and shall take into account the rates of tax under section 1."

The table rows are derived deterministically from the statutory tax rate schedules (IRC § 1(j)(2); Rev. Proc. 2024-40 § 3.01) as follows:
1. **Bracket Boundaries**:
   - For taxable income $T < \$3,000$:
     - For $0 \le T < \$5$: Tax = $0.
     - For $5 \le T < \$15$: Midpoint $M = \$10$.
     - For $15 \le T < \$25$: Midpoint $M = \$20$.
     - For $T \ge \$25$ and $T < \$3,000$: Brackets are of width $W = \$25$ ($[\$25, \$50), [\$50, \$75), \dots, [\$2,975, \$3,000)$). Midpoint is $M = L + \$12.50$, where $L$ is the lower boundary.
   - For taxable income $\$3,000 \le T < \$100,000$:
     - Brackets are of width $W = \$50$ ($[\$3,000, \$3,050), [\$3,050, \$3,100), \dots, [\$99,950, \$100,000)$).
     - Midpoint is $M = L + \$25.00$, where $L$ is the lower boundary.
2. **Rate Schedule Application at Midpoint**:
   - The statutory marginal rates (10%, 12%, 22%, 24%) are evaluated at the exact bracket midpoint $M$.
   - **TY2025 Rate Brackets (Rev. Proc. 2024-40 § 3.01)**:
     - **Single**:
       - 10%: $0 to $11,925
       - 12%: $11,925 to $48,475
       - 22%: $48,475 to $103,350
     - **Married Filing Jointly / QSS**:
       - 10%: $0 to $23,850
       - 12%: $23,850 to $96,950
       - 22%: $96,950 to $206,700
     - **Married Filing Separately**:
       - 10%: $0 to $11,925
       - 12%: $11,925 to $48,475
       - 22%: $48,475 to $103,350
     - **Head of Household**:
       - 10%: $0 to $17,000
       - 12%: $17,000 to $64,850
       - 22%: $64,850 to $103,350
3. **Rounding**:
   - The exact tax computed on $M$ is rounded to the nearest whole dollar using standard IRS rounding (`round_dollars`): $0.50 and above rounds up, under $0.50 rounds down.
   - This exact formula matches every single entry in the IRS 2025 Tax Table (i1040gi p.68-79).

## Conditions and edge cases

### Trigger for Schedule D Tax Worksheet (i1040gi p.36)
The Schedule D Tax Worksheet MUST be used instead of the QDCGT worksheet if:
1. Schedule D is filed; and
2. Line 15 and line 16 of Schedule D are both greater than zero (net long-term capital gain and net capital gain); and
3. Schedule D line 18 (28% rate gain from collectibles / section 1202) is greater than zero, OR line 19 (unrecaptured section 1250 gain) is greater than zero; OR
4. Form 4952 (Investment Interest Expense Deduction) has an entry on line 4g.

### Parameters Needed
- `brackets.single.rate_10_limit` ($11,925)
- `brackets.single.rate_12_limit` ($48,475)
- `brackets.single.rate_22_limit` ($103,350)
- `brackets.mfj.rate_10_limit` ($23,850)
- `brackets.mfj.rate_12_limit` ($96,950)
- `brackets.mfj.rate_22_limit` ($206,700)
- `brackets.hoh.rate_10_limit` ($17,000)
- `brackets.hoh.rate_12_limit` ($64,850)
- `brackets.hoh.rate_22_limit` ($103,350)
- `qdcgt.threshold_0_single` ($48,350)
- `qdcgt.threshold_0_mfj` ($96,700)
- `qdcgt.threshold_0_hoh` ($64,750)
- `qdcgt.threshold_15_single` ($533,400)
- `qdcgt.threshold_15_mfs` ($300,000)
- `qdcgt.threshold_15_mfj` ($600,050)
- `qdcgt.threshold_15_hoh` ($566,700)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| i1040gi (2025) p.68, Tax Table Example | MFJ, Taxable income = $25,300 (Bracket: $25,300–$25,350; Midpoint = $25,325) | Tax = 10% * $23,850 + 12% * ($25,325 - $23,850) = $2,385 + $177 = $2,562 |
| i1040gi (2025) p.68, Tax Table Low Income | Single, Taxable income = $2,530 (Bracket: $2,525–$2,550; Midpoint = $2,537.50) | Tax = 10% * $2,537.50 = $253.75 -> $254 |
| i1040gi (2025) p.80, Tax Comp Worksheet MFJ | MFJ, Taxable income = $150,000 (Section B, row 1) | Tax = $150,000 * 0.22 - $10,172 = $33,000 - $10,172 = $22,828 |
| i1040gi (2025) p.80, Tax Comp Worksheet Single | Single, Taxable income = $120,000 (Section A, row 2: $103,350–$197,300) | Tax = $120,000 * 0.24 - $7,153 = $28,800 - $7,153 = $21,647 |
| i1040gi (2025) p.38, QDCGT Worksheet | Single, Taxable income = $60,000; Qualified dividends = $10,000; Capital gain = $0 | Line 5 = $50,000; Line 6 = $48,350; Line 9 (0% rate) = $0; Line 17 (15% rate) = $10,000; Line 18 = $1,500; Line 22 (Tax on $50,000 ordinary) = $5,920; Line 23 = $7,420; Line 24 (Tax on $60,000) = $8,120; Line 25 = $7,420 |

## Changes from prior year

- **Rate bracket thresholds adjusted for inflation**: Statutory rate brackets shifted upward by ~2.8% for TY2025 per Rev. Proc. 2024-40 § 3.01.
- **QDCGT thresholds adjusted for inflation**: 0% maximum threshold shifted to $48,350 (Single/MFS), $96,700 (MFJ/QSS), $64,750 (HOH); 15% maximum threshold shifted to $533,400 (Single), $600,050 (MFJ/QSS), $566,700 (HOH), $300,000 (MFS) per Rev. Proc. 2024-40 § 3.03.
- **Tax Computation Worksheet subtraction amounts updated**: Shifted according to the new bracket thresholds (i1040gi (2025) p.80).

## Open questions

### Independent verification corrections (2026-10-21)

- The complete published Tax Table is now extracted from the hash-pinned i1040gi PDF pp.68-79 into a 2,062-row public-domain fixture. Every row is checked at both interval edges for Single/MFJ/MFS/HOH and QSS (MFJ column). The irregular first three intervals and $25 intervals below $3,000 are included.
- Corrected the QDCGT worked result: regular tax on $50,000 is the table value $5,920, not $5,920; regular tax on $60,000 is $8,120, not $8,120. Thus $10,000 qualified dividends plus $50,000 ordinary taxable income gives min($5,920+$1,500,$8,120) = $7,420 (i1040gi p.38 lines 22-25 and pp.68-79).
- Tax Computation Worksheet bracket/rate/subtraction amounts were checked against p.80. Thresholds in this document are ordinary-income thresholds, not capital-gain thresholds; several old Rev. Proc. references used section 3 where the cached document uses section 2.
- Schedule D Tax Worksheet, Form 4952 elections, Form 8615, Schedule J and foreign-earned-income methods remain external unsupported boundaries.

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


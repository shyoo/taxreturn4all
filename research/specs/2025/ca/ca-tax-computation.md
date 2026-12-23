# California Tax Computation: Tax Table and Tax Rate Schedules — TY2025

| | |
|---|---|
| Form | `ca-tax-computation` |
| Sources | `ftb.p540.2025`, `ftb.blank.f540.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex, 2026-10-22; independent second-agent verification against hash-pinned ftb.p540.2025 pp.13,69-73,75; exhaustive published table corpus |
| Scope | Supported: Tax Table computation for taxable income <= $100,000 (every published cell verified against FTB 540 Booklet pp.69-73; interval representative computation is exhaustively equivalent), and Tax Rate Schedules X, Y, and Z for taxable income > $100,000 (FTB 540 Booklet p.75). Unsupported for Phase 1: FTB 3800 (Tax Computation for Children with Unearned Income), FTB 3803 (Parents' Election to Report Child's Interest and Dividends), Schedule G-1 (tax on lump-sum distributions), and Form FTB 5870A (tax on accumulation distribution of trusts). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.f540.l19` | Money | Taxable income from Form 540 line 19 | Form 540 line 19; FTB 540 Booklet p.13 |
| `ca.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | Form 540 lines 1–5; FTB 540 Booklet p.4–5 |

## Method Determination and Tax Rate Schedules

### 1. Determination of Computation Method
- If taxable income on Form 540 line 19 is **$100,000 or less**, the tax is determined using the **California Tax Table** (FTB 540 Booklet p.13, 69–74).
- If taxable income on Form 540 line 19 is **greater than $100,000**, the tax is determined using the **California Tax Rate Schedules** (Schedule X, Y, or Z; FTB 540 Booklet p.13, 75).

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.tax_calc.method` | Tax computation method | If `ca.f540.l19 <= $100,000`: `tax_table`; Else: `tax_rate_schedule` | none | FTB 540 Booklet (2025) p.13, Line 31 |
| `ca.tax_calc.schedule_name` | Applicable schedule | If `single` or `mfs`: `Schedule X`; Else if `mfj` or `qss`: `Schedule Y`; Else if `hoh`: `Schedule Z` | none | FTB 540 Booklet (2025) p.75 |

### 2. Tax Table Derivation (Taxable Income <= $100,000)
The published FTB table, not a reconstructed legal formula, is the authority.
`research/extract_ca_tax_table_2025.py` reads only the registry hash-pinned PDF,
extracts all 1,001 rows and all three filing-status columns, and checks contiguity.
It writes `crates/t4a-ca-2025/tests/data/tax-table-2025.csv`.

The implementation uses $25 for the $1-$50 interval, the central multiple of $100
for each full interval ($51-$150 maps to $100), and $99,975 for the final
$99,951-$100,000 interval. Applying the printed rate schedule to those representatives
and rounding produces every published cell. This equivalence is verified by testing
every whole-dollar taxable income from $1 through $100,000 for all five statuses.
Zero or negative taxable income produces zero. Line 19 is first rounded to dollars.

Printed pp.69-73 contain the table; p.74 is intentionally blank. Rate schedules use
the **printed base tax** plus the marginal tax, with intermediate cents rounding as
specified on p.75. Summing independently rounded lower brackets can differ from the
printed base by a cent at the upper joint brackets.

### 3. Tax Rate Schedules (Taxable Income > $100,000) (FTB 540 Booklet p.75)

#### Schedule X — Single or Married/RDP Filing Separately
| Bracket floor (`over`) | Bracket ceiling (`but not over`) | Base tax | Marginal rate | Formula |
|---|---|---|---|---|
| $0 | $11,079 | $0.00 | 1.00% | $0.00 + 1.00% \times (T - 0)$ |
| $11,079 | $26,264 | $110.79 | 2.00% | $110.79 + 2.00% \times (T - 11,079)$ |
| $26,264 | $41,452 | $414.49 | 4.00% | $414.49 + 4.00% \times (T - 26,264)$ |
| $41,452 | $57,542 | $1,022.01 | 6.00% | $1,022.01 + 6.00% \times (T - 41,452)$ |
| $57,542 | $72,724 | $1,987.41 | 8.00% | $1,987.41 + 8.00% \times (T - 57,542)$ |
| $72,724 | $371,479 | $3,201.97 | 9.30% | $3,201.97 + 9.30% \times (T - 72,724)$ |
| $371,479 | $445,771 | $30,986.19 | 10.30% | $30,986.19 + 10.30% \times (T - 371,479)$ |
| $445,771 | $742,953 | $38,638.27 | 11.30% | $38,638.27 + 11.30% \times (T - 445,771)$ |
| $742,953 | and over | $72,219.84 | 12.30% | $72,219.84 + 12.30% \times (T - 742,953)$ |

#### Schedule Y — Married/RDP Filing Jointly or Qualifying Surviving Spouse/RDP
| Bracket floor (`over`) | Bracket ceiling (`but not over`) | Base tax | Marginal rate | Formula |
|---|---|---|---|---|
| $0 | $22,158 | $0.00 | 1.00% | $0.00 + 1.00% \times (T - 0)$ |
| $22,158 | $52,528 | $221.58 | 2.00% | $221.58 + 2.00% \times (T - 22,158)$ |
| $52,528 | $82,904 | $828.98 | 4.00% | $828.98 + 4.00% \times (T - 52,528)$ |
| $82,904 | $115,084 | $2,044.02 | 6.00% | $2,044.02 + 6.00% \times (T - 82,904)$ |
| $115,084 | $145,448 | $3,974.82 | 8.00% | $3,974.82 + 8.00% \times (T - 115,084)$ |
| $145,448 | $742,958 | $6,403.94 | 9.30% | $6,403.94 + 9.30% \times (T - 145,448)$ |
| $742,958 | $891,542 | $61,972.37 | 10.30% | $61,972.37 + 10.30% \times (T - 742,958)$ |
| $891,542 | $1,485,906 | $77,276.52 | 11.30% | $77,276.52 + 11.30% \times (T - 891,542)$ |
| $1,485,906 | and over | $144,439.65 | 12.30% | $144,439.65 + 12.30% \times (T - 1,485,906)$ |

#### Schedule Z — Head of Household
| Bracket floor (`over`) | Bracket ceiling (`but not over`) | Base tax | Marginal rate | Formula |
|---|---|---|---|---|
| $0 | $22,173 | $0.00 | 1.00% | $0.00 + 1.00% \times (T - 0)$ |
| $22,173 | $52,530 | $221.73 | 2.00% | $221.73 + 2.00% \times (T - 22,173)$ |
| $52,530 | $67,716 | $828.87 | 4.00% | $828.87 + 4.00% \times (T - 52,530)$ |
| $67,716 | $83,805 | $1,436.31 | 6.00% | $1,436.31 + 6.00% \times (T - 67,716)$ |
| $83,805 | $98,990 | $2,401.65 | 8.00% | $2,401.65 + 8.00% \times (T - 83,805)$ |
| $98,990 | $505,208 | $3,616.45 | 9.30% | $3,616.45 + 9.30% \times (T - 98,990)$ |
| $505,208 | $606,251 | $41,394.72 | 10.30% | $41,394.72 + 10.30% \times (T - 505,208)$ |
| $606,251 | $1,010,417 | $51,802.15 | 11.30% | $51,802.15 + 11.30% \times (T - 606,251)$ |
| $1,010,417 | and over | $97,472.91 | 12.30% | $97,472.91 + 12.30% \times (T - 1,010,417)$ |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.f540.l31` | Tax | If `ca.tax_calc.method == tax_table`: lookup in Tax Table; Else: `round(bracket_tax(schedule, ca.f540.l19))` | whole dollars | FTB 540 Booklet (2025) p.13, 69–75 |

## Conditions and edge cases

1. **Tax Table Rounding**: The table rows specify exact whole dollars. If $ca.f540.l19 \le \$100,000$, the table value is used.
2. **Mental Health / Behavioral Health Services Tax**: Does NOT appear on line 31. It is a separate tax computed on line 62 for taxable income exceeding $1,000,000 (see `ca-mental-health-tax.md`).
3. **No Special Capital Gains Rate**: Unlike federal law (which has 0%, 15%, 20% preferential capital gains rates via the QDCGT worksheet), California taxes capital gains as ordinary income through the Tax Table or Rate Schedules.

## Worked examples (become tests)

### Example 1: FTB 540 Booklet Page 75 Example
*Source: FTB 540 Booklet (2025) p.75, "How to Figure Tax Using the 2025 California Tax Rate Schedules"*
- **Filing status**: Married/RDP filing jointly (`mfj`)
- **Taxable income (`ca.f540.l19`)**: $125,000
- **Computation**:
  - Income exceeds $100,000 $\rightarrow$ use Tax Rate Schedule Y.
  - Range: over $115,084, but not over $145,448.
  - Step 1: Base tax = $3,974.82, Rate = 8.00% (0.08).
  - Step 2: Excess over floor = $\$125,000 - \$115,084 = \$9,916$.
  - Step 3: Tax on excess = $\$9,916 \times 0.08 = \$793.28$.
  - Step 4: Total tax before rounding = $\$3,974.82 + \$793.28 = \$4,768.10$.
  - Rounded to whole dollars: **$4,768**.
- **Expected line 31**: $4,768.

### Example 2: Tax Table Lookup (Single, $35,000)
*Source: FTB 540 Booklet (2025) p.70*
- **Filing status**: Single (`single`)
- **Taxable income (`ca.f540.l19`)**: $35,000
- **Range in Tax Table**: $34,951 to $35,050.
- **Midpoint**: $35,000.
- **Computation via Schedule X**:
  - $0 to $11,079 at 1%: $110.79
  - $11,079 to $26,264 at 2%: $303.70
  - $26,264 to $35,000 ($8,736) at 4%: $349.44
  - Total = $\$110.79 + \$303.70 + \$349.44 = \$763.93 \rightarrow \$764$.
- **Expected line 31**: $764 (verified against Tax Table p.70, line "34,951 35,050: 764").

## Changes from prior year

- Tax brackets indexed upward by California Consumer Price Index (CCPI) factor of 3.0% (June 2024 to June 2025 CCPI increase).

## Open questions

- Corrected the draft midpoint arithmetic (lower + 49.50 would give $100.50, not $100),
  final interval, page range, and unsupported attribution to R&TC §17041. Statute text
  was not used as a computation authority; the registered FTB booklet is the verified source.
- Added printed base taxes to parameters so high bracket cent rounding follows p.75.
- The p.75 joint $125,000 example yields $4,768. The $35,000 single lookup is an
  independent table check, not a narrative FTB worked example.
- FTB 3800/3803, G-1 and 5870A remain unsupported. Supply specialized amounts through
  the explicit unsupported facts; they do not silently become ordinary-tax calculations.
- Schedule P is implemented only for standard-deduction returns without specialized
  preferences, business exclusions, NOLs or child exemption restrictions. Its separately
  pinned sources are ftb.schp.2025 and ftb.ischp.2025. Itemizers whose AGI exceeds the basic
  AMT exemption, and potentially restricted child itemizers, receive unsupported. No general AMT certification is claimed.

- Direct Legislature statute retrieval returned HTTP 403 on 2026-10-22. No unverified
  statute text supplies a formula or parameter; operative citations are to the cached FTB sources.

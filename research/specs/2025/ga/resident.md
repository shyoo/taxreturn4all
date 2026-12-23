# Georgia Form 500: Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f500` (and `f500.sch1`) |
| Sources | `gador.it511.2025`, `gador.f500.2025` |
| Author | Worker W2a-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Worker W2a-B1 |
| Scope | Partially supported (Tier 1 full-year resident core): Federal AGI starting point (`us.f1040.l11b`), Schedule 1 non-GA municipal bond interest addition (Line 1), Retirement Income Exclusion (Schedule 1 Lines 7a/7d & Page 2 worksheet: up to `$35,000` age 62–64 / disabled, `$65,000` age 65+, `$5,000` earned cap), Social Security subtraction (Line 8), Path2College 529 subtraction (Line 9, up to `$4,000` / `$8,000` per beneficiary), U.S. government obligations interest subtraction (Line 10), Standard Deduction (`$12,000` Single/MFS/HOH/QSS; `$24,000` MFJ — tied to federal standard deduction election), Dependent Exemption (`$4,000` per dependent including unborn dependents), 5.19% flat tax (HB 111), GA withholding and estimated payments (Lines 24–26), and Balance Due / Overpayment / Refund (Lines 29–46). Unsupported (must emit `Unsupported` diagnostic): part-year/nonresident (`Schedule 3`), federal itemizers on Georgia return (Line 12 & Line 19 Eligible Itemizer Tax Credit), Georgia NOL (`Schedule 4`, Line 15b), Low Income Credit (Line 17, when AGI `< $20,000`), Other State(s) Tax Credit (Line 18), `IND-CR` Series 200 credits (Line 20), `Schedule 2` / `Schedule 2B` Series 100 credits (Lines 21, 27), Military Retirement Exclusion under age 62 (`Schedule 1` Lines 7b/7e & Page 3), non-tier-1 Schedule 1 additions/subtractions, G2-A/FL/LP/RP withholding (Line 25), and Form 500 UET / late penalties (Lines 42–44). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ga.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `gador.it511.2025` p.15, Line 4 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `gador.it511.2025` p.15, Line 5 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 62–64 vs 65+ at Dec 31, 2025 for Retirement Exclusion) | `gador.it511.2025` pp.21, 24 |
| `us.spouse.dob` | Date | Spouse date of birth (for MFJ Retirement Exclusion) | `gador.it511.2025` pp.21, 24 |
| `us.dependents.count` | Integer | Number of qualified dependents (Form 500 Line 7a) | `gador.it511.2025` p.16, Line 7a |
| `ga.f500.l7b.unborn_dependents` | Integer | Number of unborn dependents (Form 500 Line 7b) | `gador.it511.2025` p.16, Line 7b |
| `us.f1040.l11b` | Money | Federal AGI (Form 500 Line 8) | `gador.it511.2025` p.16, Line 8 |
| `us.f1040.itemizes` | Boolean (derived federal node) | Whether taxpayer itemizes deductions on federal return (driven by `us.itemizes_deductions`, `us.scha.itemize_election`, `us.spouse.itemizes_separate`, or `us.scha.l17 > us.std_deduction.total`; requires GA itemizing) | `gador.it511.2025` pp.16–17 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `gador.it511.2025` p.22 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits from federal return | `gador.it511.2025` p.22 |
| `us.w2.*.box15` / `box17` | String / Money | State code `"GA"` and Georgia income tax withheld | `gador.it511.2025` p.18, Line 24 |
| `us.1099-*` state boxes | String / Money | State code `"GA"` and Georgia income tax withheld | `gador.it511.2025` p.18, Line 24 |
| `ga.estimated_payments` | Money | 2025 GA estimated payments + prior-year credit + IT-560 (Line 26) | `gador.it511.2025` p.18, Line 26 |
| `ga.other_state_credit_claimed` | Boolean | Claiming Line 18 Other State(s) Tax Credit | `gador.it511.2025` p.18, Line 18 |
| `ga.sch1.l1.non_ga_muni_interest` | Money | Non-Georgia municipal/state bond interest | `gador.it511.2025` p.20 |
| `ga.sch1.l9.path2college_529` | Money | Deductible Path2College 529 contributions (capped `$4,000` / `$8,000` MFJ per beneficiary) | `gador.it511.2025` p.23 |
| `ga.f500.l31.apply_to_estimated_tax` | Money | Overpayment credited to 2026 estimated tax | `gador.it511.2025` p.19, Line 31 |

## Lines

### Form 500 Header, Dependents, Income & Tax (Pages 1–4)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ga.f500.l4` | Residency Status | `1` (Full-year), `2` (Part-year), `3` (Nonresident); Tier 1 supports `1` only | enum | `gador.it511.2025` p.15, Line 4 |
| `ga.f500.l5` | Filing Status | `A` (`single`), `B` (`mfj`), `C` (`mfs`), `D` (`hoh`/`qss`) | enum | `gador.it511.2025` p.15, Line 5 |
| `ga.f500.l6` | Reserved | Blank / reserved (personal exemptions repealed) | none | `gador.it511.2025` p.16, Line 6 |
| `ga.f500.l7a` | Number of Qualified Dependents | `us.dependents.count` | integer | `gador.it511.2025` p.16, Line 7a |
| `ga.f500.l7b` | Number of Unborn Dependents | `ga.f500.l7b.unborn_dependents` (default `0`) | integer | `gador.it511.2025` p.16, Line 7b |
| `ga.f500.l7c` | Total Number of Dependents | `l7a + l7b` | integer | `gador.it511.2025` p.16, Line 7c |
| `ga.f500.l8` | Federal adjusted gross income | `us.f1040.l11b` (fallback `us.f1040.l11a`; signed) | dollars | `gador.it511.2025` p.16, Line 8 |
| `ga.f500.l9` | Adjustments from Schedule 1 | `ga.sch1.l14` (`Total Additions - Total Subtractions`, signed) | dollars | `gador.it511.2025` p.16, Line 9 |
| `ga.f500.l10` | Georgia adjusted gross income | `l8 + l9` | dollars | `gador.it511.2025` p.16, Line 10 |
| `ga.f500.l11` | Standard Deduction | If `!us.f1040.itemizes`: `$24,000` (MFJ `B`), `$12,000` (`A`/`C`/`D`); else `$0` | dollars | `gador.it511.2025` p.16, Line 11; `gador.f500.2025` p.2 |
| `ga.f500.l12a..l12c` | Itemized Deductions | If `us.f1040.itemizes`: `Unsupported` in Tier 1 (requires Federal Sch A + non-GA tax adjustment + Line 19 evaluation); else `$0` | dollars | `gador.it511.2025` pp.16–17, Lines 12a–c |
| `ga.f500.l13` | Balance after deduction | `l10 - (l11 if !itemizes else l12c)` | dollars | `gador.it511.2025` p.17, Line 13 |
| `ga.f500.l14` | Dependent Exemption | `l7c * 4000` | dollars | `gador.it511.2025` p.17, Line 14 |
| `ga.f500.l15a` | Income before GA NOL | `l13 - l14` | dollars | `gador.it511.2025` p.17, Line 15a |
| `ga.f500.l15b` | Georgia NOL utilized | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `gador.it511.2025` p.17, Line 15b |
| `ga.f500.l15c` | Georgia Taxable Income | `l15a - l15b` | dollars | `gador.it511.2025` p.17, Line 15c |
| `ga.f500.l16` | Tax (5.19% flat rate) | `round_dollars(max(0, l15c) * 5.19%)` | dollars | `gador.it511.2025` pp.9, 17, Line 16; `gador.f500.2025` p.3 |
| `ga.f500.l17..l21` | Nonrefundable Credits | `$0` in Tier 1 (`Unsupported` if claimed or Low Income Credit eligible with `l8 < 20000` and not dependent) | dollars | `gador.it511.2025` pp.17–18 |
| `ga.f500.l22` | Total Credits Used | `min(l16, l17c + l18 + l19 + l20 + l21)` | dollars | `gador.it511.2025` p.18, Line 22 |
| `ga.f500.l23` | Balance (tax after credits) | `max(0, l16 - l22)` | dollars | `gador.it511.2025` p.18, Line 23 |
| `ga.f500.l24` | GA Income Tax Withheld (W-2 & 1099) | `round_dollars(sum_state_w2_withholding("GA") + sum_state_1099_withholding("GA"))` | dollars | `gador.it511.2025` p.18, Line 24 |
| `ga.f500.l25` | Other GA Income Tax Withheld (G2-A/FL/LP/RP) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `gador.it511.2025` p.18, Line 25 |
| `ga.f500.l26` | Estimated Tax paid + Form IT-560 | `round_dollars(ga.estimated_payments)` | dollars | `gador.it511.2025` p.18, Line 26 |
| `ga.f500.l27` | Schedule 2B Refundable Tax Credits | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `gador.it511.2025` p.18, Line 27 |
| `ga.f500.l28` | Total payments | `l24 + l25 + l26 + l27` | dollars | `gador.it511.2025` p.18, Line 28 |
| `ga.f500.l29` | Balance Due | `max(0, l23 - l28)` | dollars | `gador.it511.2025` p.19, Line 29 |
| `ga.f500.l30` | Overpayment | `max(0, l28 - l23)` | dollars | `gador.it511.2025` p.19, Line 30 |
| `ga.f500.l31` | Credited to 2026 Estimated Tax | `min(l30, round_dollars(ga.f500.l31.apply_to_estimated_tax))` | dollars | `gador.it511.2025` p.19, Line 31 |
| `ga.f500.l32..l41` | Voluntary contributions | `$0` in Tier 1 (if no donations) | dollars | `gador.it511.2025` p.19 |
| `ga.f500.l42..l44` | Form 500 UET, late penalty, interest | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `gador.it511.2025` p.19 |
| `ga.f500.l45` | Total Amount Due | If `l29 > 0`: `l29 + sum(l32..=l44)`; else `max(0, sum(l32..=l44) - (l30 - l31))` | dollars | `gador.it511.2025` p.19, Line 45 |
| `ga.f500.l46` | Refund | `max(0, l30 - l31 - sum(l32..=l44))` | dollars | `gador.it511.2025` p.19, Line 46 |

### Schedule 1: Adjustments to Income (Form 500 Schedule 1 Pages 1–2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ga.sch1.l1` | Non-Georgia Municipal/State Bond Interest | `round_dollars(ga.sch1.l1.non_ga_muni_interest)` | dollars | `gador.it511.2025` p.20, Add #1 |
| `ga.sch1.l2..l5` | Other Additions (4972, 81-86 Depr, Fed NOL, Other) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `gador.it511.2025` pp.20–21 |
| `ga.sch1.l6` | Total Additions | `sum(ga.sch1.l1..=l5)` | dollars | `gador.f500.2025` p.6, Line 6 |
| `ga.sch1.l7a` | Taxpayer Retirement Income Exclusion | From Schedule 1 Page 2 (`min(earned_capped_5000 + unearned, max_excl)` where `max_excl` is `$35,000` age 62–64 or `$65,000` age 65+) | dollars | `gador.it511.2025` pp.21, 24; `gador.f500.2025` pp.6–7 |
| `ga.sch1.l7b` | Taxpayer Military Retirement (< age 62) | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `gador.it511.2025` pp.21–22; `gador.f500.2025` p.8 |
| `ga.sch1.l7d` | Spouse Retirement Income Exclusion (MFJ) | From Schedule 1 Page 2 (same per-spouse `$35,000` / `$65,000` limits) | dollars | `gador.it511.2025` pp.21, 24; `gador.f500.2025` pp.6–7 |
| `ga.sch1.l7e` | Spouse Military Retirement (< age 62) | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `gador.it511.2025` pp.21–22; `gador.f500.2025` p.8 |
| `ga.sch1.l7` | Total Retirement Income Exclusion | `l7a + l7b + l7d + l7e` | dollars | `gador.f500.2025` p.6, Line 7 |
| `ga.sch1.l8` | Social Security Benefits (taxable portion) | `us.f1040.l6b` (plus Tier 1/2 RR benefits if any) | dollars | `gador.it511.2025` p.22, Sub #5 |
| `ga.sch1.l9` | Path2College 529 Plan | `min(ga.sch1.l9.path2college_529, cap)` (`$4,000` single/mfs/hoh/qss; `$8,000` mfj per beneficiary) | dollars | `gador.it511.2025` p.23, Sub #15 |
| `ga.sch1.l10` | Interest on U.S. Obligations | `round_dollars(Σ us.1099-int.*.box3)` | dollars | `gador.it511.2025` p.22, Sub #4 |
| `ga.sch1.l11..l12` | 81–86 Depreciation & Other Subtractions | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `gador.it511.2025` pp.22–25 |
| `ga.sch1.l13` | Total Subtractions | `l7 + l8 + l9 + l10 + l11 + l12` | dollars | `gador.f500.2025` p.6, Line 13 |
| `ga.sch1.l14` | Net Adjustments | `l6 - l13` (signed; flows to `ga.f500.l9`) | dollars | `gador.it511.2025` p.20; `gador.f500.2025` p.6 |

## Conditions and edge cases

1. **Flat Rate 5.19% (`gador.it511.2025` pp.9, 17)**: HB 111 reduced Georgia's individual income tax rate from `5.39%` to `5.19%`, retroactive to January 1, 2025. Tax is `round_dollars(max(0, Line 15c) * 5.19%)`.
2. **Rounding (`gador.it511.2025` p.8)**: "Amounts are rounded to the nearest dollar." "Do not include cents on your return. Round to the nearest dollar."
3. **Standard Deduction Tied to Federal Return (`gador.it511.2025` pp.16–17)**:
   - Unlike Arizona or California, Georgia does **not** permit an independent standard/itemized deduction election: if you use the standard deduction on Form 1040, you MUST use the Georgia standard deduction (`$24,000` MFJ; `$12,000` Single/MFS/HOH/QSS).
   - If you itemize on Form 1040 (or MFS spouse itemizes), you MUST itemize on Form 500 (Lines 12a–c, plus evaluate Line 19 Georgia Eligible Itemizer Tax Credit up to `$300` per taxpayer) — marked `Unsupported` in Tier 1.
4. **No Personal Exemptions (`gador.it511.2025` p.16; `gador.f500.2025` p.1)**:
   - Personal exemptions for taxpayer and spouse (and age/blind additional deductions) were eliminated; Line 6 is `Reserved`. Only the `$4,000` Dependent Exemption (Line 14 = `Line 7c * $4,000`) remains.
5. **Retirement Income Exclusion (`gador.it511.2025` pp.21, 24; `gador.f500.2025` p.7)**:
   - Each spouse qualifies independently by age (`62–64` or permanently disabled: `$35,000` cap; `65+`: `$65,000` cap).
   - Earned income (wages + other earned income) eligible for the exclusion is capped at `$5,000` (`Schedule 1 Page 2, Line 4`).
   - Unearned income includes interest (excluding U.S. government interest already subtracted on Schedule 1 Line 10), dividends, alimony, capital gains, taxable IRA distributions, taxable pensions, and rental/royalty/S-corp/partnership passive income (excluding Social Security already subtracted on Line 8).
   - Jointly owned investment income on a joint return is allocated `50%` to each spouse (`gador.it511.2025` pp.21, 24).
   - When an individual owns U.S. Treasury interest (`1099-int.*.box3`), it is excluded from Retirement Income Exclusion Line 6 (`gador.it511.2025` p.24: *"Social Security and Railroad Retirement..., exempt interest, or other income that is not taxable to Georgia should not be included in the retirement income exclusion calculation"*) so it is not double-subtracted!
6. **Explicit `Unsupported` Boundaries**:
   - `ga.residency != "full_year_resident"` (requires Schedule 3).
   - `us.f1040.itemizes == true` or `us.spouse.itemizes_separate == true` (Line 12 & Line 19).
   - `ga.other_state_credit_claimed == true` (Line 18), `IND-CR` (Line 20), `Schedule 2`/`2B` (Lines 21, 27), Low Income Credit eligibility (`us.f1040.l11b < 20000` and not dependent, Line 17), Military Retirement < 62 (`7b`/`7e`), or non-tier-1 Schedule 1 adjustments.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic Tier 1 single (`fixtures/states/2025/ga/ga-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, GA withheld `$3,000` | `l8` = `$75,000`, `l10` = `$75,000`, `l11` = `$12,000`, `l15c` = `$63,000`, `l16` = `$3,270` (`63000 * 5.19% = 3269.70 -> 3270`), `l29` = `$270` |
| Synthetic Tier 1 MFJ + 2 dependents (`fixtures/states/2025/ga/ga-mfj-dependents.toml`) | MFJ, W-2 `$120,000`, 2 dependents, GA withheld `$4,500` | `l10` = `$120,000`, `l11` = `$24,000`, `l14` = `$8,000`, `l15c` = `$88,000`, `l16` = `$4,567` (`88000 * 5.19% = 4567.20 -> 4567`), `l29` = `$67` |

## Changes from prior year

- **Flat tax rate reduced to 5.19% (`gador.it511.2025` p.9)**: Under HB 111 (2025), Georgia lowered its flat individual income tax rate from `5.39%` (2024) to `5.19%` effective January 1, 2025.
- **Form 500-EZ discontinued (`gador.it511.2025` p.9)**: Form 500-EZ is no longer accepted for TY2025+; all individuals must file Form 500.
- **Georgia Eligible Itemizer Tax Credit added (`gador.it511.2025` pp.9, 18)**: New Form 500 Line 19 credit of up to `$300` per taxpayer for residents who itemize.

## Open questions

- **Low Income Credit Worksheet (`gador.it511.2025` p.35)**: The table/thresholds for the Low Income Credit on `IT-511 p.35` did not extract as plain text in the cached PDF (some numeric fields appear as vector glyphs/omitted text). Until those exact table amounts are visually verified or transcribed into a source-verified test, Tier 1 emits `Unsupported` whenever a taxpayer has Federal AGI `< $20,000` and is not a dependent (`gador.it511.2025` p.17).
- **Georgia Eligible Itemizer Tax Credit (`gador.it511.2025` pp.9, 18)**: `IT-511 p.18` describes `"up to $300 per taxpayer"` on Line 19 without a line-by-line worksheet. Tier 1 emits `Unsupported` when `us.f1040.itemizes == true`.

## Verification Log

- **Source & Hash Verification**: Verified both sources in `research/sources/ga-2025.toml` (`gador.it511.2025`, `gador.f500.2025`) via `cargo xtask fetch-sources --filter ga-2025.toml`.
- **Primary PDF Audit (`pymupdf`)**: Independently verified from `gador.it511.2025.pdf` and `gador.f500.2025.pdf`:
  - `5.19%` flat rate effective Jan 1, 2025 (`IT-511` pp.9, 17; `Form 500` p.3 Line 16), whole-dollar rounding (`IT-511` pp.8, 17).
  - Standard deduction tied to federal standard/itemized election (`$24,000` MFJ `B`; `$12,000` Single `A`, MFS `C`, HOH/QSS `D`, `IT-511` pp.15–16; `Form 500` p.2 Line 11).
  - Personal exemptions repealed (Line 6 `Reserved`); Dependent Exemption `$4,000` per qualified or unborn dependent (`Form 500` p.1 Lines 6–7c, p.3 Line 14; `IT-511` pp.16–17).
  - Schedule 1 adjustments: non-GA municipal/state bond interest addition (Line 1, `IT-511` p.20), Retirement Income Exclusion (`$35,000` age 62–64 or permanently disabled, `$65,000` age 65+, `$5,000` earned cap, 50% joint allocation, excluding SS and U.S. obligation interest, `IT-511` pp.21, 24; `Form 500` Sch 1 pp.1–2), taxable Social Security subtraction (Line 8, `IT-511` p.22), Path2College 529 deduction (`$4,000` / `$8,000` MFJ per beneficiary, Line 9, `IT-511` p.23), and U.S. government obligations interest (Line 10, `IT-511` p.22).
  - Scope boundaries confirmed: itemizing + Georgia Eligible Itemizer Tax Credit up to `$300`/taxpayer (`IT-511` pp.9, 17–18), Low Income Credit for Federal AGI `< $20,000` and not dependent (`IT-511` pp.17, 35 — confirmed numeric table fields on p.35 do not extract as plain text), Other State(s) Tax Credit (Line 18, `IT-511` pp.18, 34), and Military Retirement < 62 (`$17,500` + `$17,500`, `IT-511` pp.21–22; `Form 500` Sch 1 p.3).
- **Z3 Formal Schema & Param Check**: Added `[flat_tax]` (`rate = "5.19"`, `over = "0"`) to `crates/t4a-states-2025/params/ga.toml` and verified `python formal/z3/verify_brackets.py` passes (`[PASS]` for all 5 filing statuses).
- **Scenario & Fact Check**: Verified all 6 GA fixtures (`ga-single-w2`, `ga-mfj-dependents`, `ga-investor-treasury`, `ga-senior-retirement`, `ga-high-earner-adjustments`, `ga-high-earner-other-state-unsupported`) against `t4a check` on federal rules (all 6 passed with 0 unread facts) and independently verified all GA `[expected]` values, `Money::round_dollars` rounding (`$3,269.70 -> $3,270`; `$4,567.20 -> $4,567`; `$3,176.28 -> $3,176`; `$207.60 -> $208`), and `expected_unsupported` boundaries.

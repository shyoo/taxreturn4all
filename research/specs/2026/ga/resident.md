# Georgia Form 500: Individual Income Tax Return — TY2026

| | |
|---|---|
| Form | `ga.f500` (`f500` and `ga.f500.sch1` / `f500.sch1`) |
| Sources | **2026 Primary:** `ga-leg.hb463.2026`, `ga-dor.emp-guide.2026`, `ga-dor.f500es.2026`, `ga-dor.tax-updates.2026`, `gador.f500.2026`, `gador.it511.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26; updated 2026-12-28 for published 2026 Form 500 / IND-CR 215 — verified by independent TY2026 Spec Verifier, 2026-12-28) |
| Scope | Tier 1 full-year resident core under **HB 463 (Georgia Economic Growth and Tax Relief Act of 2026)**: Federal AGI starting point (`us.f1040.l11b`, fallback `l11a`), Schedule 1 non-GA municipal bond interest addition (Line 1), Retirement Income Exclusion (`$35,000` age 62–64 / disabled, `$65,000` age 65+, `$5,000` earned cap), Social Security subtraction, Path2College 529 subtraction (`$4,000` / `$8,000` MFJ), U.S. government obligations interest subtraction, **TY2026 Standard Deduction (`$15,000` Single/MFS/HOH/QSS; `$30,000` MFJ)**, **TY2026 Dependent Exemption (`$5,000` per dependent)**, **TY2026 `4.99%` flat tax**, GA withholding and estimated payments, and Balance Due / Overpayment / Refund. Explicit `Unsupported` boundaries: part-year/nonresident (`Schedule 3`), federal itemizers (`us.f1040.itemizes == true`), **new TY2026 overtime/cash tips exclusions** (`ga.overtime_tips_exclusion`, up to `$1,750` each under `O.C.G.A. § 48-7-27(a)(16)–(17)`), Farmer Bridge / Specialty Crop exclusions (`ga-dor.tax-updates.2026`), Georgia NOL, Low Income Credit (`l8 < $20,000 && l16 > $0 && !dependent`), Other State(s) Tax Credit, `IND-CR` / `Schedule 2` / `2B` credits, Military Retirement `< 62`, and paper PDF export pending 2026 AcroForm field-map verification. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ga.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `gador.it511.2025` baseline |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `ga-leg.hb463.2026` § 2-3 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (`age >= 65` on `2026-12-31`: `dob < 1962-01-01` / `dob <= 1961-12-31`; `age 62–64`: `1962-01-01..1964-12-31`, i.e. `dob < 1965-01-01`) | `O.C.G.A. § 48-7-27(a)(5)(A)(xiii)` (`ga-leg.hb463.2026` § 2-3); `gador.it511.2025` |
| `us.dependents.count` | Integer | Number of qualified dependents (`Form 500 Line 7a`) | `O.C.G.A. § 48-7-26(b)` (`ga-leg.hb463.2026` § 2-2) |
| `ga.f500.l7b.unborn_dependents` | Integer | Number of unborn dependents (`Form 500 Line 7b`, default `0`) | `O.C.G.A. § 48-7-26(b)` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal AGI (prefer `l11b`, fallback `l11a`) | `O.C.G.A. § 48-7-27(a)` |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemizes on Form 1040 (requires GA itemizing -> `Unsupported`) | `O.C.G.A. § 48-7-27(a)(1)(A)` |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `gador.it511.2025` p. 22 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits from federal return | `gador.it511.2025` p. 22 |
| `us.w2.*.box15` / `box17` / `box12.*` | Text / Money | State `"GA"`, GA withheld, and Box 12 codes `TP` (qualified tips) / `TT` (qualified overtime) | `ga-dor.emp-guide.2026`; `research/specs/2026/us/f1040-core.md` |
| `us.sch1a.l13` / `us.sch1a.l21` | Money | Federal Schedule 1-A qualified tips / overtime (triggers `ga.overtime_tips_exclusion` boundary if `> $0`) | `ga-leg.hb463.2026` § 2-4; `ga-dor.tax-updates.2026` |
| `ga.estimated_payments` | Money | 2026 GA Form 500-ES estimated payments + prior-year credit | `ga-dor.f500es.2026` |
| `ga.other_state_credit_claimed` | Boolean | Claiming Other State(s) Tax Credit | `gador.it511.2025` baseline |
| `ga.sch1.l1.non_ga_muni_interest` | Money | Non-Georgia municipal/state bond interest | `gador.it511.2025` p. 20 |
| `ga.sch1.l9.path2college_529` | Money | Deductible Path2College 529 contributions (`$4,000` / `$8,000` MFJ per beneficiary) | `gador.it511.2025` p. 23 |
| `ga.f500.l31.apply_to_estimated_tax` | Money | Overpayment credited to 2027 estimated tax | `gador.it511.2025` p. 19 |
| `ga.unsupported.*` | Any | Escape-hatch marker for out-of-scope GA items | Engine boundary convention |

## Lines

All dollar amounts round to the nearest whole dollar (`ROUND_HALF_UP`).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ga.f500.l4` | Residency Status | `1` (Full-year) supported; `2`/`3` emit `Unsupported` | enum | `gador.it511.2025` baseline |
| `ga.f500.l5` | Filing Status | `A` (`single`), `B` (`mfj`), `C` (`mfs`), `D` (`hoh`/`qss`) | enum | `ga-leg.hb463.2026` § 2-3 |
| `ga.f500.l7a` / `l7b` / `l7c` | Dependents (qualified + unborn) | `l7a = us.dependents.count`, `l7b = ga.f500.l7b.unborn_dependents`, `l7c = l7a + l7b` | integer | `O.C.G.A. § 48-7-26(b)` |
| `ga.f500.l8` | Federal adjusted gross income | `us.f1040.l11b` (fallback `us.f1040.l11a`) | dollars | `O.C.G.A. § 48-7-27(a)` |
| `ga.sch1.l1` | Non-GA municipal bond interest | `round_dollars(ga.sch1.l1.non_ga_muni_interest)` | dollars | `gador.it511.2025` p. 20 |
| `ga.sch1.l7a` / `l7d` | Retirement Income Exclusion | Per spouse: `min(earned_capped_5000 + unearned_ex_ss_us, max_excl)` where `max_excl = $35,000` (age 62–64 / disabled) or `$65,000` (age 65+); joint unearned split 50/50 | dollars | `O.C.G.A. § 48-7-27(a)(5)(A)(xiii)` (`ga-leg.hb463.2026` § 2-3) |
| `ga.sch1.l8` | Social Security benefits | `us.f1040.l6b` | dollars | `gador.it511.2025` p. 22 |
| `ga.sch1.l9` | Path2College 529 Plan | `min(ga.sch1.l9.path2college_529, $4,000 / $8,000 MFJ)` | dollars | `gador.it511.2025` p. 23 |
| `ga.sch1.l10` | Interest on U.S. Obligations | `round_dollars(Σ us.1099-int.*.box3)` | dollars | `gador.it511.2025` p. 22 |
| `ga.f500.l9` | Net Schedule 1 Adjustments | `ga.sch1.l6 (additions) - ga.sch1.l13 (subtractions)` | dollars | `gador.f500.2025` baseline |
| `ga.f500.l10` | Georgia adjusted gross income | `l8 + l9` | dollars | `gador.f500.2025` baseline |
| `ga.f500.l11` | Standard Deduction | If `!us.f1040.itemizes`: **`$30,000`** (`mfj` `B`), **`$15,000`** (`A`/`C`/`D`); else `$0` | dollars | `O.C.G.A. § 48-7-27(a)(1)(B)` (`ga-leg.hb463.2026` § 2-3); `ga-dor.emp-guide.2026` p. 3 |
| `ga.f500.l12a..l12c` | Itemized Deductions | If `us.f1040.itemizes`: `Unsupported` (`ga.itemized_deductions`); else `$0` | dollars | `O.C.G.A. § 48-7-27(a)(1)(A)` |
| `ga.f500.l13` | Balance after deduction | `l10 - l11` | dollars | `gador.f500.2025` baseline |
| `ga.f500.l14` | Dependent Exemption | `l7c * $5,000` | dollars | `O.C.G.A. § 48-7-26(b)` (`ga-leg.hb463.2026` § 2-2); `ga-dor.emp-guide.2026` p. 3 |
| `ga.f500.l15c` | Georgia Taxable Income | `l13 - l14` (GA NOL `l15b = $0`, `Unsupported` if non-zero) | dollars | `gador.f500.2025` baseline |
| `ga.f500.l16` | Tax (**4.99%** flat rate) | `round_dollars(max(0, l15c) * 4.99%)` | dollars | `O.C.G.A. § 48-7-20(a.1)(1)` (`ga-leg.hb463.2026` § 2-1); `ga-dor.emp-guide.2026` p. 3; `ga-dor.tax-updates.2026` |
| `ga.f500.l17..l23` | Credits & Tax After Credits | `ga.ind_cr_215.credit` (`$250`/child under age 6 on Dec 31, 2026, born `>= 2021-01-01`, prorated by `ga.sch3.l9` for PY/NR) on Line 20 (`IND-CR Summary Worksheet`), capped at remaining tax; other `IND-CR` / `Schedule 2` & Low Income Credit guarded `Unsupported` | dollars | `gador.f500.2026`; `gador.it511.2026` pp. 9, 18, 69–70; `O.C.G.A. § 48-7-29.27` |
| `ga.f500.l24` / `l26` / `l28` | Withholding, Estimated & Total Payments | `l24 = Σ GA withholding`, `l26 = ga.estimated_payments`, `l28 = l24 + l26` | dollars | `ga-dor.f500es.2026`; `gador.it511.2025` baseline |
| `ga.f500.l29` / `l30` / `l45` / `l46` | Balance Due / Overpayment / Refund | `l29 = max(0, l23 - l28)`, `l30 = max(0, l28 - l23)` | dollars | `gador.it511.2025` baseline |
| `ga.summary.agi` | Summary AGI | `ga.f500.l10` | dollars | `StateSummaryConfig` |
| `ga.summary.total_tax` | Summary total tax | `ga.f500.l23` | dollars | `StateSummaryConfig` |
| `ga.summary.refund_or_owed` | Summary refund (+) or owed (-) | `ga.f500.l28 - ga.f500.l23` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **Enacted HB 463 (2026) Core Parameter Changes (`ga-leg.hb463.2026`, `ga-dor.emp-guide.2026` p. 3, `ga-dor.tax-updates.2026`):**
   - Flat rate reduced from `5.19%` to **`4.99%`** effective Jan. 1, 2026 (`O.C.G.A. § 48-7-20(a.1)(1)`).
   - Standard deduction increased from `$12,000`/`$24,000` to **`$15,000`** (Single, HOH, MFS, QSS) and **`$30,000`** (MFJ) (`O.C.G.A. § 48-7-27(a)(1)(B)`). Tied to federal standard/itemized election (`us.f1040.itemizes == true` -> `Unsupported`).
   - Dependent exemption increased from `$4,000` to **`$5,000`** per dependent (`O.C.G.A. § 48-7-26(b)`).
   - Retirement Income Exclusion remains **`$35,000`** (62–64 / disabled) and **`$65,000`** (65+) for TY2026 (`$70,000` for 65+ takes effect Jan. 1, 2027; `ga-leg.hb463.2026` § 2-3).
2. **New TY2026 Overtime & Cash Tips Exclusions (`O.C.G.A. § 48-7-27(a)(16)–(17)`, `ga-leg.hb463.2026` § 2-4, `ga-dor.tax-updates.2026`):**
   - Effective Jan. 1, 2026, Georgia exempts up to **`$1,750`** of qualified overtime compensation (`IRC § 225`) received by a full-time employee paid by an hourly wage, and up to **`$1,750`** of cash tips.
   - Because Form W-2 (`TT`/`TP`) does not distinguish hourly full-time status and 2026 Form 500 Schedule 1 line placement is pending, Tier 1 MUST emit `Diagnostic::unsupported` (`ga.overtime_tips_exclusion`) whenever `W-2 box12` has code `TT` or `TP`, `W-2 box7_qualified_tips > $0`, `us.sch1a.l13 > $0`, or `us.sch1a.l21 > $0`.
3. **Other Explicit `Unsupported` Boundaries:** Part-year/nonresident (`Schedule 3`), `us.f1040.itemizes == true`, `ga.other_state_credit_claimed`, `Low Income Credit` (`l8 < $20,000 && l16 > $0 && !dependent`), `Military Retirement < 62`, Farmer Bridge Assistance / Specialty Crop payments (`ga.unsupported.*`), and paper PDF export (`ga.pdf_2026_unavailable`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`ga-single-w2`) | Single age 35, W-2 `$75,000`, GA withheld `$3,000` | `l8 = 75000`, `l10 = 75000`, `l11 = 15000`, `l15c = 60000`, `l16 = 2994` (`60000 * 4.99%`), `refund_or_owed = 6` |
| Synthetic TY2026 MFJ Dependents (`ga-mfj-dependents`) | MFJ, W-2 `$120,000`, 2 dependents (ages 8 and 5 on `2026-12-31`), GA withheld `$4,000` | `l10 = 120000`, `l11 = 30000`, `l14 = 10000` (`2 * 5000`), `l15c = 80000`, `l16 = 3992` (`80000 * 4.99%`), `ind_cr_215.credit = 250` (`l20 = 250`), `l23 = 3742`, `refund_or_owed = 258` |
| Synthetic TY2026 Senior Retirement (`ga-senior-retirement`) | Single age 67 (`1959-04-10`), pension `$50,000`, bank int `$8,000`, U.S. Treasury int `$4,000`, taxable SS `$18,000` | `l8 = 80000`, `sch1.l7a = 58000`, `sch1.l8 = 18000`, `sch1.l10 = 4000`, `l10 = 0`, `l16 = 0` |
| Synthetic TY2026 Overtime Boundary (`ga-overtime-unsupported`) | Single, W-2 `$60,000`, `box12` code `"TT"` = `$2,000` | Emits `Diagnostic::unsupported` (`expected_unsupported = ["ga.overtime_tips_exclusion"]`) |

## Changes from prior year

- **Flat Tax Rate (`ga-leg.hb463.2026` § 2-1):** Reduced from `5.19%` (TY2025) to **`4.99%`** (TY2026).
- **Standard Deduction (`ga-leg.hb463.2026` § 2-3):** Increased from `$12,000`/`$24,000` to **`$15,000`** (Single/HOH/MFS) and **`$30,000`** (MFJ).
- **Dependent Exemption (`ga-leg.hb463.2026` § 2-2):** Increased from `$4,000` to **`$5,000`** per dependent.
- **Overtime & Cash Tips Exclusions (`ga-leg.hb463.2026` § 2-4; `ga-dor.tax-updates.2026`):** Added up to `$1,750` exclusions for qualified overtime (full-time hourly employees) and cash tips, plus Farmer Bridge / Specialty Crop exclusions.

## Open questions

- **2026 Form 500 / IT-511 Schedule 1 Line Numbers:** Exact 2026 Schedule 1 line placement for HB 463 overtime (`$1,750`), cash tips (`$1,750`), and Farmer Bridge Assistance awaits publication of 2026 `Form 500` / `IT-511`.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter ga-2026`: verified 4/4 pinned sources (`ga-dor.emp-guide.2026`, `ga-dor.f500es.2026`, `ga-dor.tax-updates.2026`, `ga-leg.hb463.2026`).
  - Audited `ga-leg.hb463.2026` §§ 2-1..2-4 and `ga-dor.tax-updates.2026`: confirmed **`4.99%`** flat rate (`O.C.G.A. § 48-7-20(a.1)(1)`), **`$15,000` / `$30,000`** standard deduction (`§ 48-7-27(a)(1)(B)`), **`$5,000`** dependent exemption (`§ 48-7-26(b)`), `$35,000` (62–64/disabled) & `$65,000` (65+) TY2026 retirement income exclusion (`§ 48-7-27(a)(5)(A)(xiii)`, `$70,000` deferred to 2027), and up to `$1,750` each overtime/cash tips exclusions (`§ 48-7-27(a)(16)–(17)`) guarded by `ga.overtime_tips_exclusion`.
  - Cross-checked `crates/t4a-states-2025/src/ga.rs` & `params/ga.toml` and `us/f1040-core.md`: clarified `ga.f500` primary form ID, explicit `ga.summary.{agi,total_tax,refund_or_owed}` rows, `[flat_tax]` (`over = "0"`, `rate = "4.99"`), `us.sch1a.{l13,l21}` / `box12` `TP`/`TT` wiring, and `age_65_born_before = "1962-01-01"` (`d < cutoff65`, i.e., `dob <= 1961-12-31`, shifted +1 year from `"1961-01-01"` in TY2025).
  - Recomputed all 3 numeric worked examples (`ga-single-w2`, `ga-mfj-dependents`, `ga-senior-retirement`) in Python `Decimal` (`ROUND_HALF_UP`): exact match.

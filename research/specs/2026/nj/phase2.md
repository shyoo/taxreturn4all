# New Jersey Tier 2: NJ-1040NR, Part-Year Proration & Schedule NJ-COJ (+ Worksheet I) — TY2026

| | |
|---|---|
| Form | `nj.nj1040nr` (`Form NJ-1040NR`), Part-Year `Form NJ-1040`, and `nj.coj` (`Schedule NJ-COJ` + `Worksheet I`) |
| Sources | **2026 Primary:** `nj-dot.nj1040.2026`, `nj-dot.nj1040i.2026`, `nj-dot.nj1040nr.2026`, `nj-dot.nj1040nri.2026`, `nj-dot.njit35.2026`, `nj-dot.njwt.2026`<br>**Baseline Structural Reference:** `nj-dot.schedulenjcoj.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28; updated 2026-12-28 for published 2026 NJ-1040NR / NJ-1040I — verified by independent TY2026 Spec Verifier, 2026-12-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/nj/resident.md`](resident.md): **Form NJ-1040NR** (Column A everywhere / Column B NJ-source, Line 41 **4-decimal uncapped** Income Percentage allowing `> 100%`, Line 42 `round_dollars(l40 * l41)`, PA reciprocity on NJ wages), **Part-Year NJ-1040** (`months_resident / 12` exemption & property-tax credit proration; property-tax deduction uses NJ-resident-period taxes paid up to `$15,000` / `$7,500`; dual-status NJ-source nonresident-period income guarded `Unsupported`), and **Schedule NJ-COJ + Worksheet I** (`Line 3` **6-decimal** ratio capped at `1.000000`, Column A Property Tax Deduction vs Column B `$50`/`$25` Property Tax Credit comparison on Worksheet I, PA state wage tax disallowance with Philadelphia Wage Tax exception). Existing boundaries (`nj.pension_exclusion`, `nj.eitc`, `nj.child_tax_credit`, `nj.child_dependent_care_credit`, `nj.business_income`, `nj.shared_responsibility_payment`, `nj.excess_ui_di_fli`, `nj.unsupported.*`) remain guarded `Unsupported`. |

## Inputs

All dollar entries round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nj.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `nj-dot.nj1040i.2025` p. 7; `nj-dot.nj1040nri.2025` |
| `nj.nr.domicile_state` | Text | Nonresident domicile USPS code (`"PA"` exempts NJ W-2 wages under PA/NJ reciprocity) | `nj-dot.nj1040i.2025` p. 31 |
| `nj.nr.nj_wages` | Money | Optional override for `NJ-1040NR Line 15 Col B`; defaults to `$0` if `domicile == "PA"`, else `sum_state_w2_wages("NJ")` | `nj-dot.nj1040nri.2025` |
| `nj.nr.nj_other_income` | Money | NJ-source non-wage income (`NJ-1040NR Col B Lines 16–26`; defaults `$0`) | `nj-dot.nj1040nr.2025` p. 1 |
| `nj.nj1040nr.l29a_override` | Money | Optional override for `NJ-1040NR Line 29 Col A` everywhere Gross Income (defaults to `nj.nj1040.l29`) | `nj-dot.nj1040nr.2025` Line 29 Col A |
| `nj.py.months_resident` | Int | Months of NJ residence (`1..=12`, 15+ days = 1 month; defaults `12` when omitted) | `nj-dot.nj1040i.2025` p. 7 |
| `nj.py.resident_gross_income` | Money | Optional override for part-year NJ Gross Income earned while a NJ resident (defaults to `sum_state_w2_wages("NJ")` + NJ int/div/cap gains when non-NJ W-2 present, or full income when all NJ) | `nj-dot.nj1040i.2025` p. 7 |
| `nj.py.has_nonresident_nj_income` | Bool | True if taxpayer also had NJ-source income during nonresident period (requires dual-return `NJ-1040` + `NJ-1040NR` -> `Unsupported`) | `nj-dot.nj1040i.2025` p. 7 |
| `nj.other_state_credit_claimed` | Bool | Claiming Schedule NJ-COJ credit (`NJ-1040 Line 44`) | `nj-dot.schedulenjcoj.2025` |
| `nj.ostc.other_state` | Text | Taxing jurisdiction USPS code (e.g. `"NY"`, `"PA"`) | `nj-dot.nj1040i.2025` pp. 31–33 |
| `nj.ostc.qualifying_income` | Money | Income properly taxed by both NJ and the other jurisdiction (`Schedule NJ-COJ Line 1`) | `nj-dot.schedulenjcoj.2025` Line 1 |
| `nj.ostc.tax_paid` | Money | Tax paid to other jurisdiction (`Schedule NJ-COJ Box 9a`) | `nj-dot.schedulenjcoj.2025` Box 9a |
| `nj.ostc.is_local_wage_tax` | Bool | True when PA tax is municipal/Philadelphia Wage Tax rather than PA state PIT | `nj-dot.nj1040i.2025` pp. 31, 33 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nj.nj1040nr.l29a` / `l29b` | NR Gross Income (Everywhere / NJ) | `l29a = nj.nj1040.l29` (everywhere NJ Gross Income); `l29b = nj_wages + nj_other_income` | dollars | `nj-dot.nj1040nr.2025` Line 29 |
| `nj.nj1040nr.l39` / `l40` | NR Taxable Income & Base Tax | `l39 = max(0, l29a - l38)` (`l38 = l30..l37c`, no resident property tax ded/credit); `l40 = Table A/B(l39)` (`$0` if `l29a <= threshold`) | dollars | `nj-dot.nj1040nri.2025` pp. 23, 25 |
| `nj.nj1040nr.l41` | NR Income Percentage | `l29b / l29a` rounded to **4 decimal places**, **uncapped** above `1.0000` (`0.0000` if `l29b <= 0` or `l29a <= 0`) | 4 dec | `nj-dot.nj1040nri.2025` p. 25 |
| `nj.nj1040nr.l42` | NR New Jersey Tax | `round_dollars(l40 * l41)` -> populates `nj.nj1040.l54` & `nj.summary.total_tax` for Nonresidents | dollars | `nj-dot.nj1040nri.2025` p. 25 |
| `nj.coj.l3` | COJ Maximum Credit Ratio | `clamp_unit(round_places(min(l1, l2) / l2, 6))` ("seven decimal places, rounding up if seventh is 5 or more" -> 6 decimals on decimal fraction, e.g. `0.666667`; `0.000000` if `l2 <= 0`) | 6 dec | `nj-dot.nj1040i.2025` p. 33 |
| `nj.coj.col_a.l9` / `col_b.l9` | COJ Credit Col A (Prop Ded) & Col B (No Ded) | `min(box_9a, round_dollars(tax(max(0, l39 - prop_ded)) * coj_l3), tax_A)` for Col A; `min(box_9a, round_dollars(tax(l39) * coj_l3), tax_B)` for Col B | dollars | `nj-dot.schedulenjcoj.2025` Lines 4–9 |
| `nj.worksheet_i.l4` | Worksheet I net savings of Prop Tax Ded | `(tax_B - coj_col_b) - (tax_A - coj_col_a)`. If `>= prorated_prop_credit` (`$50` / `$25` MFS * `months/12`), elect Deduction (`l41 = ded`, `l44 = col_a.l9`, `l56 = 0`); else elect Credit (`l41 = 0`, `l44 = col_b.l9`, `l56 = credit`) | dollars | `nj-dot.nj1040i.2025` p. 34 Worksheet I |
| `nj.nj1040.l44` / `l54` | COJ Credit & Total Tax Due | Populated from selected Worksheet I column (`$0` if `full_year_income <= filing_threshold` or nonresident) | dollars | `nj-dot.nj1040i.2025` pp. 31–34 |

## Conditions and edge cases

1. **Uncapped NJ-1040NR Line 41 (`> 100%`):** `nj-dot.nj1040nri.2025` p. 25 explicitly instructs that Line 41 is NOT capped at 100% when out-of-state losses reduce everywhere income below NJ-source income (`$50,000 NJ / $40,000 everywhere = 125%`). Only negative percentages are floored at `0`.
2. **Part-Year NJ-1040 Filing Threshold & Proration (`nj-dot.nj1040i.2025` p. 7):**
   - Filing threshold (`$10,000` / `$20,000`) is tested against **full-year everywhere income** (`nj.nj1040.l29_full_year`), not just NJ-period income.
   - Exemptions (`l13`) and the Property Tax Credit (`$50`/`$25` MFS same home, plus the Worksheet H Line 8 / Worksheet I Line 5 comparison threshold) are prorated by `months_resident / 12` (rounded to whole dollars). For the Property Tax Deduction (`Line 41`), part-year residents report only property taxes (or `18%` of rent) due and paid during the NJ-resident period (`Line 40a`), capped at the statutory `$15,000` (`$7,500` MFS same home) ceiling (not prorated by `months_resident / 12`, per `nj-dot.nj1040i.2025` pp. 28–30, 35, 41 and `nj-dot.njit35.2026`).
   - If `nj.py.has_nonresident_nj_income == true`, emit `Unsupported` (`nj.py_dual_return`).
3. **PA/NJ Reciprocity & Philadelphia Exception (`nj-dot.nj1040i.2025` pp. 31, 33):**
   - **PA nonresident in NJ:** NJ W-2 wages excluded (`$0`).
   - **NJ resident claiming PA tax credit:** Disallowed for PA state PIT (`Error`, `$0`) unless `nj.ostc.non_wage_income = true` or `nj.ostc.is_local_wage_tax = true` (Philadelphia Wage Tax is eligible for NJ-COJ per `nj1040i` p. 33!).
4. **Worksheet I Co-Optimization (`nj-dot.nj1040i.2025` p. 34):** Notice how taking the `$15,000` property tax deduction lowers `Line 43` NJ tax, which also shrinks the Schedule NJ-COJ cap (`Line 7 * Line 3`)! Worksheet I explicitly compares net balance `(Line 7 - Line 9)` under Col A vs Col B and picks the Deduction only when `Col B - Col A >= $50` (`$25` MFS; prorated for part-year).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Scenario | Inputs | Expected |
|---|---|---|
| **NJ-1040NR (TX W-2)** | Single, `nj.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `nj.nj1040nr.l29b = 0`, `l41 = 0`, `l42 = 0`, `nj.summary.total_tax = 0` |
| **NJ-1040NR (`$60k/$100k`)** | Single, `nj.residency = "nonresident"`, NJ W-2 `$60,000` (`box15="NJ"`), `1099-INT` `$40,000` | `l29a = 100000`, `l29b = 60000`, `l39 = 99000`, `l40 = 4180`, `l41 = 0.6000`, `l42 = 2508` |
| **NJ-1040NR `> 100%` (NJ-1040NR-I p.25)** | Single, `nj.residency = "nonresident"`, `us.schd.l15 = 40000` (net of `$50,000` NJ property gain and `-$10,000` FL property loss; or explicit `nj.nj1040nr.l29a_override = 40000`), `nj.nr.nj_other_income = 50000` | `l29a = 40000`, `l29b = 50000`, `l39 = 39000`, `l40 = 683`, `l41 = 1.2500`, `l42 = 854` |
| **NJ Part-Year (6 mos)** | Single, `nj.residency = "part_year_resident"`, `nj.py.months_resident = 6`, NJ W-2 `$60,000`, `nj.property_tax.residency_type = "homeowner"`, `nj.property_tax.taxes_paid = 6000` | Prorated exemption `= 500`, prop ded `= 6000` (resident-period taxes `<= 15000` cap; tax savings `332 >= 25` prorated credit), `l42 = 53500`, `l54 = 1463` |
| **NJ-COJ + Worksheet I (`NY`)** | Single resident, NJ W-2 `$40,000`, NY W-2 `$80,000`, `nj.property_tax.residency_type = "homeowner"`, `taxes_paid = 12000`, `nj.other_state_credit_claimed = true`, `nj.ostc.other_state = "NY"`, `nj.ostc.qualifying_income = 80000`, `nj.ostc.tax_paid = 4500` | `nj.coj.l3 = 0.666667`; Col A (`tax=4690`, `coj=3127`, `net=1563`) vs Col B (`tax=5454`, `coj=3636`, `net=1818`); `Wksht I L4 = 255 >= 50` -> `l41 = 12000`, `l44 = 3127`, `l56 = 0`, `l54 = 1563` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/nj-dot.nj1040nr.2025.pdf` (Lines 15–68), `research/cache/nj-dot.nj1040nri.2025.pdf` (pp. 3–4, 9–10, 22–26, 30, 33, 44), `research/cache/nj-dot.schedulenjcoj.2025.pdf` (Lines 1–9), `research/cache/nj-dot.nj1040i.2025.pdf` (pp. 5–6, 23–35, 41), and `research/cache/nj-dot.njit35.2026.html`.
  - Cross-checked against `crates/t4a-states-2026/params/nj.toml` (`Table A`/`Table B` brackets, `$10,000`/`$20,000` filing thresholds, `$1,000`/`$1,500`/`$6,000` exemptions, `$15,000`/`$7,500` property tax deduction, `$50`/`$25` credit) and `crates/t4a-states-2026/src/nj.rs` (`compute_nj_tax`, `property_tax_choice`, `nj.nj1040.l19` flooring).
  - Confirmed 4-decimal uncapped `NJ-1040NR Line 41` (`nj1040nri` p. 25), 6-decimal capped `Schedule NJ-COJ Line 3` (`nj1040i` p. 33: "seven decimal places, rounding up if the seventh place is 5 or more"), `PA / NJ` reciprocity + Philadelphia Wage Tax exception (`nj1040i` pp. 31, 33; `nj1040nri` p. 33), `Worksheet I` co-optimization (`nj1040i` p. 34), and `ROUND_HALF_UP` whole-dollar rounding (`nj1040nri` p. 3).
  - Corrections made:
    1. Corrected Part-Year Property Tax Deduction rule (Condition 2, Scope, Example 4): NJ prorates exemptions (`l13`) and the `$50`/`$25` Property Tax Credit by `months_resident / 12`, whereas the Property Tax Deduction uses resident-period taxes (`Line 40a`) subject to the unprorated `$15,000` (`$7,500` MFS same home) statutory cap (`nj1040i` pp. 28–30, 35, 41; `njit35`).
    2. Clarified `NJ-1040NR > 100%` worked example unambiguously using `us.schd.l15 = 40000` (net of `$50,000` NJ gain and `-$10,000` FL loss) + `nj.nr.nj_other_income = 50000` (with optional `nj.nj1040nr.l29a_override = 40000`), removing draft notes.
    3. Aligned `nj.nj1040nr.l39` deduction range (`l38 = l30..l37c`) and added zero-denominator / non-negative guards.
  - Recomputed all numeric worked examples with Python `Decimal` (`ROUND_HALF_UP`):
    - **NJ-1040NR (TX W-2):** `l29b = 0`, `l41 = 0`, `l42 = 0`, `total_tax = 0`.
    - **NJ-1040NR (`$60k/$100k`):** `l29a = 100000`, `l29b = 60000`, `l39 = 99000`, `l40 = 4180` (`4180.05`), `l41 = 0.6000`, `l42 = 2508`.
    - **NJ-1040NR `> 100%`:** `l29a = 40000`, `l29b = 50000`, `l39 = 39000`, `l40 = 683` (`682.50`), `l41 = 1.2500`, `l42 = 854` (`683 * 1.2500 = 853.75`).
    - **NJ Part-Year (6 mos):** `ex = 500`, `prop_ded = 6000`, `l42 = 53500`, `l54 = 1463` (`1463.375`).
    - **NJ-COJ + Worksheet I (`NY`):** `coj_l3 = 0.666667`, Col A (`tax=4690` from `4689.65`, `coj=3127` from `3126.66823`, `net=1563`), Col B (`tax=5454` from `5454.05`, `coj=3636` from `3636.001818`, `net=1818`), `Wksht I L4 = 255 >= 50` -> `l41 = 12000`, `l44 = 3127`, `l56 = 0`, `l54 = 1563`.

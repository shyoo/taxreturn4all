# Kansas Tier 2: Schedule S Part B (Nonresident / Part-Year Allocation) & Form K-40 Line 13 (Credit for Taxes Paid to Other States) — TY2026

| | |
|---|---|
| Form | `ks.schs` Part B (`Schedule S, Part B` Income Allocation for Nonresidents and Part-Year Residents) and `ks.k40` Lines `9–13` (`Nonresident tax` and `Credit for taxes paid to other states`) on `Form K-40` |
| Sources | **2026 Primary:** `ksdor.k40es.2026`, `ksdor.notice26_06.2026`, `ksdor.notice26_11.2026`, `ksleg.ksa79_32_110.2026`, `ksleg.ksa79_32_110c.2026`, `ksleg.ksa79_32_117.2026`, `ksleg.ksa79_32_119.2026`, `ksleg.ksa79_32_121.2026`, `ksleg.ksa79_32_205.2026`<br>**Baseline Structural Reference (pending 2026 Form K-40 / Schedule S release):** `ksdor.k40.2025`, `ksdor.schs.2025`, `ksdor.ip25.2025` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Tier 2 expansion of [`research/specs/2026/ks/resident.md`](resident.md): **Schedule S Part B & Form K-40 Lines 9–12** (`Part-Year Resident` & `Nonresident` apportioned Kansas tax using `ROUND_HALF_UP` 4-decimal-percent = 6-decimal-ratio `Line B23 / Line 9` capped at `100.0000%`, full unprorated Kansas standard deduction and personal exemptions, `5.20%`/`5.58%` Tax Table / Tax Computation Worksheet, and resident-only restriction on `Line 14` Child & Dependent Care Credit and `Lines 17/22` 17% Kansas EITC), plus **Form K-40 Line 13** (`Credit for taxes paid to other states` via the `Worksheet for Residents` for Full-Year Residents and `Worksheet for Part-Year Residents filing as Nonresidents` for Part-Year Residents, allowing out-of-state local political subdivision and net-of-federal-FTC foreign income taxes while blocking true nonresidents and no-income-tax states). Preserves Tier 1 gates (`ks.local_tax_applicable`, `ks.k40.l4` Schedule A itemizing, `ks.schs.a9` / `a26` out-of-scope Schedule S items, `ks.k40.l11` resident lump-sum tax, `ks.k40.l15` Schedule K / Notice 26-06 Gun Storage credit, `ks.nr.joint_mixed_residency`, `ks.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`; Form K-40 instructs *"ENTER AMOUNTS IN WHOLE DOLLARS ONLY"*).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ks.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` (part-year residents file as nonresidents completing Schedule S Part B per `IP-25` pp. 3, 6, 13) | `ksdor.k40.2025` p. 1; `ksdor.ip25.2025` pp. 3, 6 |
| `ks.schs.ks_wages` | Money | Override for Kansas-source W-2 wages (`Schedule S Line B1` Col B). Defaults to `sum_state_w2_wages("KS")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("KS")` (fallback `us.f1040.l1z` if no W-2 state codes present). Kansas has **no** wage reciprocity agreements. | `ksdor.schs.2025` Line B1; `ksdor.ip25.2025` p. 13 |
| `ks.schs.ks_other_income` | Money | Override for Kansas-source non-wage income (`Schedule S Lines B2–B11` Col B; defaults `$0` for NR; for PY includes all income received while a KS resident plus NR KS-source non-wage income; excludes nonresident intangibles & pensions per `IP-25` p. 13) | `ksdor.schs.2025` Lines B2–B11; `ksdor.ip25.2025` p. 13 |
| `ks.schs.ks_adjustments` | Money | Override for Kansas-source federal adjustments (`Schedule S Lines B13–B17 -> B18`; defaults `$0`) | `ksdor.schs.2025` Lines B13–B18; `ksdor.ip25.2025` pp. 13–14 |
| `ks.schs.ks_modifications` | Money | Override for Schedule S Part A net modifications applicable to Kansas-source income (`Schedule S Line B20`, signed; defaults `$0`) | `ksdor.schs.2025` Line B20; `ksdor.ip25.2025` p. 14 |
| `ks.nr.joint_mixed_residency` | Bool | True when filing MFJ with one Kansas resident spouse and one nonresident spouse requiring combined resident-period + KS-source Part B allocation; emits `Unsupported` if true (see `IP-25` p. 3 rule requiring joint nonresident filing) | `ksdor.ip25.2025` p. 3 |
| `ks.other_state_credit_claimed` | Bool | Claiming Credit for Taxes Paid to Other States (`Form K-40 Line 13`) | `ksdor.k40.2025` Line 13; `ksdor.ip25.2025` pp. 7–8 |
| `ks.ostc.other_state` | Text | Other U.S. state / D.C. / U.S. territory USPS code (or foreign/local label when `is_foreign` / `is_local_tax` is true; KS has no wage reciprocity agreements) | `ksdor.ip25.2025` p. 7 |
| `ks.ostc.qualifying_income` | Money | Income derived from the other state and included in KAGI (`Worksheet for Residents Line 3`, or `Worksheet for Part-Year Residents Line 5` earned while a KS resident and included in `B21`) | `ksdor.ip25.2025` pp. 7–8 |
| `ks.ostc.other_state_total_income` | Money | Other state's adjusted source income (`Part-Year Worksheet Line 3`; defaults to `ks.ostc.qualifying_income` if omitted) | `ksdor.ip25.2025` p. 8 Line 3 |
| `ks.ostc.tax_paid` | Money | Income tax actually paid to the other state (including local political subdivisions thereof) as shown on the other state's return, NOT withholding (`Worksheet Line 1`) | `ksdor.ip25.2025` pp. 7–8 Line 1 |
| `ks.ostc.is_local_tax` | Bool | True if tax paid to a local political subdivision of another state — **ALLOWED on `Form K-40 Line 13`** (`IP-25` p. 7) | `ksdor.ip25.2025` p. 7 |
| `ks.ostc.is_foreign` | Bool | True if tax paid to a foreign country or political subdivision thereof — **ALLOWED on `Form K-40 Line 13`** subject to `Worksheet for Foreign Tax Credit` | `ksdor.ip25.2025` p. 7 |
| `ks.ostc.fed_foreign_tax_credit` | Money | Federal Foreign Tax Credit allowed on federal return (`Worksheet for Foreign Tax Credit`, subtracted from `tax_paid`; defaults `$0`) | `ksdor.ip25.2025` p. 7 |
| `ks.ostc.foreign_tax_itemized_deduction` | Bool | True if foreign tax paid was claimed as a federal itemized deduction (`$0` KS credit allowed per `IP-25` p. 7) | `ksdor.ip25.2025` p. 7 |

## Lines

### 1. Nonresident / Part-Year Allocation (`Schedule S Part B` & `Form K-40 Lines 9–12`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ks.schs.b12` | Total income from Kansas sources (`Sch S Line B12`) | PY/NR: `round_dollars(effective_ks_wages + ks.schs.ks_other_income)`. FY: `$0`. | dollars | `ksdor.schs.2025` Lines B1–B12; `ksdor.ip25.2025` p. 13 |
| `ks.schs.b18` | Total federal adjustments to KS income (`Sch S Line B18`) | PY/NR: `round_dollars(max(0, ks.schs.ks_adjustments))`. FY: `$0`. | dollars | `ksdor.schs.2025` Lines B13–B18 |
| `ks.schs.b19` | KS source income after federal adjustments (`Sch S Line B19`) | PY/NR: `round_dollars(ks.schs.b12 - ks.schs.b18)` (signed). FY: `$0`. | dollars | `ksdor.schs.2025` Line B19 |
| `ks.schs.b20` | Net Part A modifications for KS income (`Sch S Line B20`) | PY/NR: `round_dollars(ks.schs.ks_modifications)` (signed). FY: `$0`. | dollars | `ksdor.schs.2025` Line B20 |
| `ks.schs.b21` | Modified Kansas source income (`Sch S Line B21`) | PY/NR: `ks.schs.b19 + ks.schs.b20` (signed). FY: `$0`. | dollars | `ksdor.schs.2025` Line B21; `ksdor.ip25.2025` p. 14 |
| `ks.schs.b22` | Kansas adjusted gross income (`Sch S Line B22`) | `ks.k40.l3` | dollars | `ksdor.schs.2025` Line B22 |
| `ks.schs.b23` | Nonresident allocation percentage (`Sch S Line B23`) | FY: `1.000000`. PY/NR: `0.000000` if `b21 <= 0`; `1.000000` if `b21 > 0 && b22 <= 0` or `b21 >= b22`; else `clamp_unit(round_6(b21 / b22))` (`100.0000` = `1.000000`, `40.0000` = `0.400000`). | 6 dec (`xxx.xxxx %`) | `ksdor.schs.2025` Line B23; `ksdor.ip25.2025` p. 14; `ksleg.ksa79_32_110.2026` (b) |
| `ks.k40.l9` | Nonresident percentage (`Form K-40 Line 9`) | `ks.schs.b23` (`1.000000` for FY if referenced) | 6 dec (`xxx.xxxx %`) | `ksdor.k40.2025` Line 9; `ksdor.ip25.2025` p. 7 |
| `ks.k40.l10` | Nonresident tax (`Form K-40 Line 10`) | PY/NR: `round_dollars(ks.k40.l8 * ks.k40.l9)`. FY: `$0`. | dollars | `ksdor.k40.2025` Line 10; `ksdor.ip25.2025` p. 7 |
| `ks.k40.l11` | Tax on lump-sum distributions (`Form K-40 Line 11`) | Residents only (`$0` in scope; NR/PY leave blank / `$0` per `IP-25` p. 7) | dollars | `ksdor.ip25.2025` p. 7 |
| `ks.k40.l12` | Total income tax (`Form K-40 Line 12`) | Full-year resident: `ks.k40.l8 + ks.k40.l11`. Part-year / Nonresident: `ks.k40.l10`. | dollars | `ksdor.k40.2025` Line 12; `ksdor.ip25.2025` p. 7 |

### 2. Credit for Taxes Paid to Other States (`Form K-40 Line 13` Worksheets)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ks.ostc.eligible_tax_paid` | Net other-state / foreign tax (`Worksheet Line 1`) | If ineligible (`!ks.other_state_credit_claimed`, `nonresident`, no-tax state without local/foreign, or `foreign_tax_itemized_deduction`): `$0`. If `is_foreign`: `max(0, tax_paid - fed_foreign_tax_credit)`. Else: `max(0, tax_paid)`. | dollars | `ksdor.ip25.2025` pp. 7–8 |
| `ks.ostc.double_taxed_income` | Double-taxed income in KAGI (`FY Line 3` / `PY Line 5`) | If `!ks.other_state_credit_claimed` or ineligible (`nonresident`, no-tax state without local/foreign, or `foreign_tax_itemized_deduction`): `$0`. FY: `min(max(0, ks.ostc.qualifying_income), max(0, ks.k40.l3))`. PY: `min(max(0, ks.ostc.qualifying_income), max(0, ks.ostc.other_state_total_income), max(0, ks.schs.b21))`. | dollars | `ksdor.ip25.2025` pp. 7–8 |
| `ks.ostc.other_state_ratio` | Part-year other-state share (`PY Worksheet Line 6`) | FY: `1.000000`. PY: `clamp_unit(round_6(ks.ostc.double_taxed_income / other_state_total_income))` (`0.000000` if `<= 0`). NR: `0.000000`. | 6 dec (`xxx.xxxx %`) | `ksdor.ip25.2025` p. 8 Line 6 |
| `ks.ostc.attributable_other_tax` | Other-state tax on KS income (`FY Line 1` / `PY Line 7`) | `round_dollars(ks.ostc.eligible_tax_paid * ks.ostc.other_state_ratio)` | dollars | `ksdor.ip25.2025` pp. 7–8 Line 7 |
| `ks.ostc.ks_ratio` | Kansas income share (`FY Line 5` / `PY Line 8`) | FY: `clamp_unit(round_6(ks.ostc.double_taxed_income / max(0, ks.k40.l3)))`. PY: `clamp_unit(round_6(ks.ostc.double_taxed_income / max(0, ks.schs.b21)))`. NR: `0.000000`. | 6 dec (`xxx.xxxx %`) | `ksdor.ip25.2025` pp. 7–8 Lines 5, 8 |
| `ks.ostc.max_credit` | Maximum KS credit allowable (`FY Line 6` / `PY Line 9`) | `round_dollars(ks.k40.l12 * ks.ostc.ks_ratio)` | dollars | `ksdor.ip25.2025` pp. 7–8 Lines 6, 9 |
| `ks.k40.l13` | Credit for taxes paid to other states (`Form K-40 Line 13`) | FY (`Worksheet Line 7`) & PY (`Worksheet Line 10`): `min(ks.ostc.attributable_other_tax, ks.ostc.max_credit)`. NR: `$0`. Reduces `ks.k40.l16 = max(0, l12 - l13 - l14 - l15)` -> `l18` -> `ks.summary.total_tax`. | dollars | `ksdor.k40.2025` Lines 13, 16, 18; `ksdor.ip25.2025` pp. 7–8 |

## Conditions and edge cases

1. **Schedule S Line B23 / Form K-40 Line 9 Precision & Unprorated Deductions (`ksdor.schs.2025` Line B23; `ksdor.k40.2025` Line 9; `ksleg.ksa79_32_110.2026` (b)):**
   - Schedule S Line B23 instructs: *"Divide line B21 by line B22. Round the result to the fourth decimal place; not to exceed 100.0000."* Form K-40 Line 9 prints: *"if 100%, enter 100.0000"*. Expressing percentages to 4 decimal places (`100.0000%` / `40.0000%`) equals **`6` decimal places** on the fractional `Rate` (`1.000000` / `0.400000`, `ROUND_HALF_UP`), clamped to `[0.000000, 1.000000]`.
   - Under `K.S.A. § 79-32,110(b)`, Kansas computes `Line 8` tax *"as if the nonresident were a resident"*—using **full unprorated** Kansas standard deduction (`Line 4`) and personal exemptions (`Line 5`)—and then multiplies `Line 8 * Line 9` (`Line 10`).
   - Note: `IP-25` pp. 7–8 prints `________ %` on `Worksheet for Residents Line 5` and `Worksheet for Part-Year Residents Lines 6, 8` without specifying decimal count; this spec aligns those percentages to the same `6`-decimal fractional `Rate` (`xxx.xxxx %`) used on `Form K-40 Line 9` / `Schedule S Line B23`.
2. **No Kansas Wage Reciprocity (`ksdor.ip25.2025` pp. 3, 7–8, 13):**
   - Kansas has **no** interstate wage reciprocity agreements with Missouri or any other state (`is_wage_reciprocal("ks", _) == false`).
   - Nonresidents working in Kansas are taxed on Kansas-source wages on Schedule S Part B; Kansas residents working in Missouri (or any other taxing state/local political subdivision) claim the `Form K-40 Line 13` credit.
3. **Line 13 OSTC Eligibility, Local/Foreign Taxes & PY vs. NR (`ksdor.ip25.2025` pp. 7–8):**
   - **Full-Year Residents** use `Worksheet for Residents` (`IP-25` p. 7). **Part-Year Residents** filing as nonresidents use `Worksheet for Part-Year Residents filing as Nonresidents` (`IP-25` p. 8) for income earned in another state **while a Kansas resident** and included in `KAGI` / `B21`.
   - **True Nonresidents** are ineligible for `Line 13`; claiming `ks.other_state_credit_claimed = true` as `"nonresident"` emits an `Error` diagnostic and computes `$0`.
   - **Local political subdivisions** of another state and **foreign countries/territories** (D.C., Puerto Rico, U.S. territories, foreign countries) are **eligible** on `Line 13` (`IP-25` p. 7), except foreign taxes are limited to `max(0, foreign_tax_paid - federal_FTC)` and disallowed (`$0`) if claimed as a federal itemized deduction. Claiming a no-income-tax state (`AK, FL, NV, NH, SD, TN, TX, WA, WY` without `is_local_tax` / `is_foreign`) emits `Error` and `$0`.
4. **Resident-Only Credits (`Line 14`, `Line 17`, `Line 22`) & Preserved Tier 1 Scope Gates:**
   - Per `IP-25` p. 8 and `crates/t4a-states-2026/src/ks.rs` (`has_resident_credit_ssns`), **nonresidents and part-year residents are ineligible** for `Form K-40 Line 14` (Child & Dependent Care Credit) and `Lines 17 / 22` (17% Kansas EITC); both evaluate to `$0` when `ks.residency != "full_year_resident"`.
   - `ks.local_tax_applicable`, `ks.k40.l4` (Schedule A / MFS spouse itemizing), `ks.schs.a9` (`ks.other_additions`), `ks.schs.a26` (`ks.other_subtractions`), `ks.k40.l11` (resident Form 4972 lump-sum tax), `ks.k40.l15` (Schedule K credits incl. `Notice 26-06` Gun & Ammunition Storage credit), `ks.nr.joint_mixed_residency`, and `ks.unsupported.*` remain active `Unsupported` boundaries.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 Kansas Single std ded `$3,605`, personal exemption `$9,160`, `<= $100,000` Tax Table `$50`-band midpoint verified against `ksdor.ip25.2025.pdf` p. 33, and `> $100,000` `5.20% / 5.58%` brackets). Note: `Rate` nodes (`ks.schs.b23`, `ks.k40.l9`, `ks.ostc.other_state_ratio`, `ks.ostc.ks_ratio`) are verified in Python and asserted in Rust unit tests rather than TOML `[expected]` fixtures.

| Scenario | Inputs | Expected |
|---|---|---|
| **KS Nonresident (zero KS source)** | Single, `ks.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ks.k40.l3 = 100000`, `ks.k40.l7 = 87235`, `ks.k40.l8 = 4780`, `ks.schs.b21 = 0`, `ks.schs.b23 = 0.000000`, `ks.k40.l10 = 0`, `ks.k40.l12 = 0`, `ks.summary.total_tax = 0` |
| **KS Nonresident (mixed MO + KS W-2s, no reciprocity)** | Single, `ks.residency = "nonresident"`, MO W-2 `$60,000` (`box15="MO"`), KS W-2 `$40,000` (`box15="KS"`, `$1,500` withheld) | `ks.k40.l7 = 87235`, `ks.k40.l8 = 4780`, `ks.schs.b21 = 40000`, `ks.schs.b23 = 0.400000`, `ks.k40.l10 = 1912`, `ks.k40.l12 = 1912`, `ks.summary.total_tax = 1912`, `ks.summary.refund_or_owed = -412` |
| **KS Part-Year Resident + Line 13 (`MO`)** | Single, `ks.residency = "part_year_resident"`, KS W-2 `$40,000` + MO W-2 `$60,000` (`$20,000` earned while KS resident, `$40,000` while MO resident; `ks.schs.ks_wages = 60000`), `ks.other_state_credit_claimed = true`, `ks.ostc.other_state = "MO"`, `ks.ostc.qualifying_income = 20000`, `ks.ostc.other_state_total_income = 60000`, `ks.ostc.tax_paid = 2400` | `ks.k40.l8 = 4780`, `ks.schs.b21 = 60000`, `ks.schs.b23 = 0.600000`, `ks.k40.l10 = 2868`, `ks.k40.l12 = 2868`, `ks.ostc.other_state_ratio = 0.333333`, `ks.ostc.attributable_other_tax = 800`, `ks.ostc.ks_ratio = 0.333333`, `ks.ostc.max_credit = 956`, `ks.k40.l13 = 800`, `ks.k40.l16 = 2068`, `ks.summary.total_tax = 2068` |
| **KS Full-Year Resident Line 13 (`MO`)** | Single, `ks.residency = "full_year_resident"`, KS W-2 `$60,000` + MO W-2 `$40,000` (`KAGI = $100,000`), `ks.other_state_credit_claimed = true`, `ks.ostc.other_state = "MO"`, `ks.ostc.qualifying_income = 40000`, `ks.ostc.tax_paid = 1900` | `ks.k40.l7 = 87235`, `ks.k40.l8 = 4780`, `ks.k40.l12 = 4780`, `ks.ostc.ks_ratio = 0.400000`, `ks.ostc.max_credit = 1912`, `ks.k40.l13 = 1900`, `ks.k40.l16 = 2880`, `ks.summary.total_tax = 2880` |
| **KS Nonresident `> $100k` Brackets (`$120k` KAGI)** | Single, `ks.residency = "nonresident"`, TX W-2 `$80,000` + KS W-2 `$40,000` (`KAGI = $120,000`) | `ks.k40.l7 = 107235`, `ks.k40.l8 = 5896` (statutory `K.S.A. § 79-32,110(a)` `$1,196 + 5.58% * ($107,235 - $23,000) = 5896.313`; note paper `IP-25` p. 34 Tax Computation Worksheet rounds `$87.40` subtraction to `$87` -> `$5,897`), `ks.schs.b23 = 0.333333`, `ks.k40.l10 = 1965` (`5896 * 0.333333 = 1965.331368`), `ks.summary.total_tax = 1965` |

## Verification log

- **2026-12-02 (author self-check):**
  - Inspected cached primary documents directly via `pymupdf`: `ksdor.k40.2025.pdf` (pp. 1–2 Lines 1–27), `ksdor.schs.2025.pdf` (Part A & Part B Lines B1–B23), `ksdor.ip25.2025.pdf` (pp. 3, 6–8, 13–14, 20, 22, 33 Tax Table row `$87,201–$87,250 = $4,780`), `ksdor.k40es.2026.pdf` (p. 2), and `ksleg.ksa79_32_110.2026.html` (`K.S.A. § 79-32,110(b)`).
  - Cross-checked existing node IDs and `ks.scope` gates in `crates/t4a-states-2026/src/ks.rs` (`has_resident_credit_ssns`, `ks.k40.l1..l43`, `ks.schs.a1..a27`) and `params/ks.toml`.
  - Recomputed all 5 worked examples in Python `Decimal` (`ROUND_HALF_UP`): NR zero (`0`), NR mixed MO+KS (`1912`, `-412`), PY + MO OSTC (`2868` before OSTC, `800` credit, `2068` total tax), FY MO OSTC (`4780` before OSTC, `1900` credit, `2880` total tax), and NR `>$100k` Worksheet (`5896` full-year tax, `1965` apportioned tax).
- **2026-12-02 (independent two-person audit):**
  - Independently opened and verified `ksdor.k40.2025.pdf` (pp. 1–2 Lines 1–43), `ksdor.schs.2025.pdf` (Part A & Part B Lines B1–B23), `ksdor.ip25.2025.pdf` (pp. 3, 6–8, 13–14, 33 Tax Table row `$87,201–$87,250 = $4,780`, p. 34 Tax Computation Worksheet), and `ksleg.ksa79_32_110.2026.html` (`K.S.A. § 79-32,110(a)–(b)`).
  - Resolved a DAG node-ID collision/self-cycle by renaming the derived double-taxed income line from `ks.ostc.qualifying_income` to `ks.ostc.double_taxed_income` (distinct from the `ks.ostc.qualifying_income` input fact) and updating `ks.ostc.other_state_ratio` / `ks.ostc.ks_ratio` references; added explicit `!ks.other_state_credit_claimed` `$0` gate on `ks.ostc.eligible_tax_paid` and `ks.ostc.double_taxed_income`, and `FY: $0` gates on `ks.schs.b18..b21`.
  - Confirmed `Schedule S Line B23` / `Form K-40 Line 9` 4-decimal-percent (`6`-decimal `Rate`, `ROUND_HALF_UP`) precision, full unprorated standard deduction & exemptions, local political subdivision & net-of-federal-FTC foreign OSTC allowance, absence of KS wage reciprocity, and `has_resident_credit_ssns` resident-only gates on `Line 14` and `Lines 17/22`.
  - Cross-checked Tier-1 nodes (`ks.k40.l1..l8`, `l11..l28`, `l32..l34`, `l43`, `ks.schs.a1..a2`, `a9..a14`, `a26..a27`, `ks.summary.*`, `ks.scope`) in `crates/t4a-states-2026/src/ks.rs` (`l9..l10` and `b12..b23` to be added in Tier 2) with zero broken references or DAG cycles, and independently recomputed all 5 worked examples in Python `Decimal` (`ROUND_HALF_UP`; clarifying statutory `$5,896` vs. `IP-25` p. 34 `$87`-rounded worksheet `$5,897` on `$107,235` taxable income).

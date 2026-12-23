# Indiana Tier 2: Form IT-40PNR (Part-Year / Nonresident) & Schedule 6 / Schedule G Line 5 (Credit for Taxes Paid to Other States) — TY2026

| | |
|---|---|
| Form | `in.it40pnr` (`Form IT-40PNR` + `Schedule A` + `Schedule D`), `in.sch6.l5` (`Schedule 6 Line 5` / `IT-40PNR Schedule G Line 5`) |
| Sources | **2026 Primary:** `in-dor.dn01.2026`, `in-dor.es40.2026`, `in-dor.ib128.2026`<br>**Baseline Structural Reference (pending 2026 IT-40PNR / Schedule 6):** `in-dor.it40pnr.2025`, `in-dor.it40pnr-booklet.2025`, `in-dor.it40pnr-scha.2025`, `in-dor.it40pnr-schf.2025`, `in-dor.it40rnr.2025`, `in-dor.it40-sch6.2025`, `in-dor.it40-booklet.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/in/resident.md`](resident.md): **Form IT-40PNR** (`Part-Year Resident` & `Nonresident` Schedule A `Line 21D` 3-decimal proration capped at `1.00`, Schedule D `Line 9` prorated exemptions, `KY/MI/OH/PA/WI` wage reciprocity exclusion for nonresidents, and `2.95%` flat state AGI tax) and **Credit for Taxes Paid to Other States** (`Group A` flat `2.95%` cap worksheet for Full-Year & Part-Year residents on `in.sch6.l5` / `IT-40PNR Schedule G Line 5`; `Group B` reciprocal states `KY/MI/OH/PA/WI` wage block; `Group C` reverse-credit states `AZ/OR/DC` blocked for IN residents/PY while qualifying for `AZ/OR/DC` nonresidents on `IT-40PNR Schedule G Line 5`; non-Group-C nonresidents and local-outside-IN county taxes against state tax excluded). Preserves Tier 1 gates (`in.county_tax` Schedule CT-40 / CT-40PNR when `in.county_tax_applicable = true`, `in.sch1a_deductions_2026`, `in.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `in.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `in-dor.it40pnr-booklet.2025` pp. 7–9 |
| `in.nr.domicile_state` | Text | Nonresident domicile USPS code (`"KY"`, `"MI"`, `"OH"`, `"PA"`, or `"WI"` trigger reciprocal nonresident wage exemption on `IT-40PNR Schedule A Line 1 Col B` / `IT-40RNR`) | `in-dor.it40pnr-booklet.2025` pp. 9, 45; `in-dor.it40rnr.2025` |
| `in.it40pnr.in_wages` | Money | Override for Indiana-taxed wages (`Schedule A Line 1 Col B`). For NR defaults to `$0` if `in.nr.domicile_state` in `{KY, MI, OH, PA, WI}`, else `sum_state_w2_wages("IN")`; for PY defaults to `sum_state_w2_wages("IN")` (fallback `us.f1040.l1z` if no W-2 state codes). | `in-dor.it40pnr-booklet.2025` pp. 9, 13 |
| `in.it40pnr.in_other_income` | Money | Net non-wage income allocated to IN on `Schedule A Col B` before adjustments (`Lines 3–20 Col B`, defaults `$0`) | `in-dor.it40pnr-scha.2025` |
| `in.it40pnr.in_fed_adjustments` | Money | Indiana-allocated federal adjustments on `Schedule A Section 2 Line 35 Col B` (defaults `$0`) | `in-dor.it40pnr-scha.2025` p. 2 |
| `in.it40pnr.in_deductions` | Money | Override for Indiana `Schedule C` deductions (for PY/NR, defaults to qualifying `Schedule 2` IN deductions allocated to IN, e.g., U.S. interest on IN Col B, renter/property tax paid on IN principal residence while IN resident) | `in-dor.it40pnr-booklet.2025` pp. 21–28 |
| `in.other_state_credit_claimed` | Bool | Claiming Credit for Taxes Paid to Other States (`Schedule 6 Line 5` / `Schedule G Line 5`) | `in-dor.it40-sch6.2025` Line 5 |
| `in.ostc.other_state` | Text | Other jurisdiction USPS code (`"KY"/"MI"/"OH"/"PA"/"WI"` Group B; `"AZ"/"OR"/"DC"` Group C; `"WA"` capital gains only) | `in-dor.it40-booklet.2025` p. 38; `in-dor.it40pnr-booklet.2025` pp. 44–45 |
| `in.ostc.qualifying_income` | Money | Income from the other state taxed while an IN resident and also subject to Indiana AGI tax (`Group A Worksheet Line B` input) | `in-dor.it40pnr-booklet.2025` p. 45 |
| `in.ostc.tax_paid` | Money | Actual net income tax paid on the other state's return (`Group A Worksheet Line A`) | `in-dor.it40pnr-booklet.2025` p. 45 |
| `in.ostc.non_wage_income` | Bool | True if income from a `Group B` reciprocal state (`KY/MI/OH/PA/WI`) is non-wage income eligible for Group A credit, or if `"DC"` tax is `D-30` Unincorporated Business Franchise Tax (`Group A`), or `"WA"` is capital gains tax | `in-dor.it40pnr-booklet.2025` pp. 44–45 |
| `in.ostc.is_local_tax` | Bool | True if tax paid to a city/county outside IN (applies only against County Tax on `Schedule 6 Line 1`, which is gated behind `in.county_tax`; emits `Unsupported`/`Error` against state AGI tax) | `in-dor.it40-booklet.2025` pp. 36–37 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `in.it40pnr.scha.l21_a` | Federal total income (`Sch A Line 21A`) | `us.f1040.l9` (gross total income before Schedule 1 Part II adjustments; `us.f1040.l11b + fed_adjustments`) | dollars | `in-dor.it40pnr-scha.2025` p. 1 Line 21A |
| `in.it40pnr.scha.l21_b` | Indiana total income (`Sch A Line 21B`) | `in.it40pnr.in_wages + in.it40pnr.in_other_income` | dollars | `in-dor.it40pnr-scha.2025` p. 1 Line 21B |
| `in.it40pnr.scha.l21d` | Proration percentage (`Sch A Box 21D`) | If `l21_b <= 0`, `0.000`. If `l21_b > 0 && l21_a <= 0`, `1.000`. Else `clamp_unit(round_3(l21_b / l21_a))`. (`"round your answer to a decimal followed by three numbers"`, max `1.00`) | 3 dec (`0.000`) | `in-dor.it40pnr-scha.2025` p. 2 Box 21D; `in-dor.it40pnr-booklet.2025` p. 15 |
| `in.it40pnr.scha.l36_b` / `in.it40pnr.l1` | Indiana Income (`Sch A Line 36B`) | `in.it40pnr.scha.l21_b - in.it40pnr.in_fed_adjustments` | dollars | `in-dor.it40pnr-scha.2025` Line 36B; `in-dor.it40pnr.2025` Line 1 |
| `in.it40pnr.schd.l9` / `in.it40pnr.l6` | Prorated Indiana Exemptions (`Sch D Line 9`) | `round_dollars(in.sch3.l7 * in.it40pnr.scha.l21d)` (all `Schedule 3 / Schedule D` personal/dependent/senior exemptions multiplied by `Box 21D`) | dollars | `in-dor.it40pnr-booklet.2025` pp. 30–34; `in-dor.it40pnr.2025` Line 6 |
| `in.it40.l7` | Indiana Taxable AGI (`IT-40 / IT-40PNR Line 7`) | Full-year: `(in.it40.l1 + in.it40.l2 - in.it40.l4 - in.it40.l6).non_negative()`. PY/NR: `(in.it40pnr.l1 + in.it40.l2 - in.it40pnr.in_deductions_resolved - in.it40pnr.l6).non_negative()`, where `in.it40.l2` is `Schedule B` add-backs (`in.sch1.l7`) and `in_deductions_resolved` is `in.it40pnr.in_deductions` (or qualifying `in.sch2.l12`). | dollars | `in-dor.it40pnr.2025` Lines 1–7 |
| `in.it40.l8` | State AGI Tax (`IT-40 / IT-40PNR Line 8`) | `eval_flat_tax(max(0, in.it40.l7), 2.95%).round_dollars()` | dollars | `in-dor.dn01.2026`; `in-dor.es40.2026`; `in-dor.it40pnr.2025` Line 8 |
| `in.sch6.l5.limit_a` | Other state tax paid (`Group A Line A`) | `max(0, in.ostc.tax_paid)` (`$0` if ineligible) | dollars | `in-dor.it40pnr-booklet.2025` p. 45 |
| `in.sch6.l5.limit_b` | Indiana tax on double-taxed income (`Group A Line B`) | `round_dollars(min(in.ostc.qualifying_income, max(0, in.it40.l7)).non_negative() * 2.95%)` | dollars | `in-dor.it40pnr-booklet.2025` p. 45; `in-dor.dn01.2026` |
| `in.sch6.l5.limit_c` | Indiana State AGI Tax (`Group A Line C`) | `in.it40.l8` | dollars | `in-dor.it40pnr-booklet.2025` p. 45 |
| `in.sch6.l5` | Credit for Taxes Paid to Other States | `min(limit_a, limit_b, limit_c)` for Full-Year & Part-Year Residents (`$0` for Group B wages, Group C reverse-credit states claimed by IN residents, and non-Group-C nonresidents; Group C `AZ/OR/DC` nonresidents qualify on `IT-40PNR Schedule G Line 5` per `it40pnr-booklet` p. 45). Feeds into `in.it40.l13` -> `in.it40.l14` (`+`), reducing `in.summary.total_tax` = `max(0, in.it40.l8 + in.it40.l9 + in.it40.l10 - in.it40.l13)`. | dollars | `in-dor.it40-sch6.2025` Line 5; `in-dor.it40-booklet.2025` p. 38; `in-dor.it40pnr-booklet.2025` pp. 44–45 |

## Conditions and edge cases

1. **Schedule A Box 21D Precision & Edge Cases (`in-dor.it40pnr-booklet.2025` p. 15):**
   - Ratio is `Line 21B / Line 21A`, rounded `ROUND_HALF_UP` to **3 decimal places** (`0.3875 -> 0.388`), capped at `1.000`.
   - If `Line 21B <= 0`: `0.000`. If `Line 21A <= 0` and `Line 21B > 0`: `1.000`.
2. **Flat-Rate OSTC Cap Using TY2026 `2.95%` Rate (`eval_flat_rate_ostc`):**
   - Unlike proportional-ratio states, Indiana's `Group A Worksheet` computes `Line B = other_state_qualifying_income * 2.95%` (updated from 2025 `3.0%` to verified TY2026 statutory rate `2.95%`), capped at `min(tax_paid, limit_b, in.it40.l8)`.
   - Applies to Full-Year (`IT-40 Schedule 6 Line 5`) and Part-Year Residents (`IT-40PNR Schedule G Line 5`) on income taxed by another state *while an Indiana resident*; **nonresidents** are ineligible (`Error` & `$0`) **unless** domiciled in a Group C reverse-credit state (`AZ, OR, DC` per `in-dor.it40pnr-booklet.2025` p. 45).
3. **Group B Wage Reciprocity (`KY, MI, OH, PA, WI`) & Group C Reverse Credit (`AZ, OR, DC`):**
   - **Group B (`KY, MI, OH, PA, WI`):**
     - Nonresident from `KY/MI/OH/PA/WI` earning IN wages: exclude IN wages from `Schedule A Line 1 Col B` (`in.it40pnr.in_wages = $0`). (If county tax applies, `in.county_tax` still guards separately if county tax is applicable.)
     - Resident / Part-Year claiming `Schedule 6 Line 5` on `KY/MI/OH/PA/WI` wages (`!in.ostc.non_wage_income`): emit `Error` & `$0`. Non-wage income from Group B states qualifies under `Group A`.
   - **Group C (`AZ, OR, DC`):**
     - Indiana residents earning income in **Arizona (`AZ`)**, **Oregon (`OR`)**, or **District of Columbia (`DC`)** (`Form D-40`) **must claim the reverse credit on that nonresident return**, NOT on Indiana `Schedule 6 Line 5` (`Error` & `$0`, unless `in.ostc.non_wage_income == true` for `DC` `Form D-30` UBFT). Conversely, nonresidents domiciled in a Group C state (`AZ`, `OR`, `DC`) with IN-source income may claim the reverse credit on `IT-40PNR Schedule G Line 5` (`in-dor.it40pnr-booklet.2025` p. 45). Similarly `"WA"` only qualifies for capital gains (`!in.ostc.non_wage_income` -> `$0` / `Error`), and Group D (`AK, FL, NV, NH, SD, TN, TX, WY`) has no income tax (`$0` / `Error`).
4. **Preserved Tier 1 `in.county_tax` & `in.sch1a_deductions_2026` Gates:**
   - Do not weaken `in.county_tax` (`Unsupported` when `in.county_tax_applicable = true`, noting that in Tier 2 conformance tests `in.county_tax_applicable` is unset/`false`). Note `assert_tier2_pynr_and_ostc_invariants_for_year` sets `in.residency` and `in.ostc.*` without setting county tax, so all conformance checks pass cleanly.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `2.95%` rate, `$1,000` personal exemption):

| Scenario | Inputs | Expected |
|---|---|---|
| **IN Nonresident (zero IN source)** | Single, `in.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `in.it40pnr.scha.l21_b = 0`, `l21d = 0.000`, `in.it40.l7 = 0`, `in.it40.l8 = 0`, `in.summary.total_tax = 0` |
| **IN Nonresident (mixed TX + IN W-2s)** | Single, `in.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), IN W-2 `$40,000` (`box15="IN"`, `$1,000` withheld) | `in.it40pnr.scha.l21_a = 100000`, `l21_b = 40000`, `l21d = 0.400`, `in.it40pnr.schd.l9 = 400`, `in.it40.l7 = 39600`, `in.it40.l8 = 1168`, `in.summary.total_tax = 1168`, `in.summary.refund_or_owed = -168` |
| **IN Nonresident Reciprocity (`OH`)** | Single, `in.residency = "nonresident"`, `in.nr.domicile_state = "OH"`, IN W-2 `$50,000` (`box15="IN"`, `$1,400` withheld), OH W-2 `$30,000` (`box15="OH"`) | `in.it40pnr.scha.l21_b = 0`, `l21d = 0.000`, `in.it40.l8 = 0`, `in.summary.total_tax = 0`, `in.summary.refund_or_owed = 1400` |
| **IN Resident Schedule 6 Line 5 (`NY`)** | Single, `in.residency = "full_year_resident"`, IN W-2 `$60,000` + NY W-2 `$40,000` (`FAGI = $100,000`), `in.other_state_credit_claimed = true`, `in.ostc.other_state = "NY"`, `in.ostc.qualifying_income = 40000`, `in.ostc.tax_paid = 2500` | `in.it40.l7 = 99000`, `in.it40.l8 = 2921`, `in.sch6.l5.limit_b = 1180` (`40000 * 2.95%`), `in.sch6.l5 = 1180`, `in.summary.total_tax = 1741` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly in `research/cache/`: `in-dor.it40pnr.2025.pdf`, `in-dor.it40pnr-scha.2025.pdf`, `in-dor.it40pnr-schf.2025.pdf`, `in-dor.it40pnr-booklet.2025.pdf` (pp. 8–9, 13, 15, 21–26, 30–32, 43–45, 54), `in-dor.it40-sch6.2025.pdf`, `in-dor.it40-booklet.2025.pdf` (pp. 36–38), `in-dor.it40rnr.2025.pdf`, and `in-dor.dn01.2026.pdf` (2.95% state rate); cross-checked `crates/t4a-states-2026/{params/in.toml,src/in.rs}` node IDs.
  - **Corrections made:**
    1. Fixed `in.sch6.l5` -> `in.it40.l13` flow wording: `in.sch6.l5` feeds into/increases `in.it40.l13` (`Schedule 6` / `Schedule G` offset credits) -> `in.it40.l14`, reducing `in.summary.total_tax = max(0, in.it40.l8 + in.it40.l9 + in.it40.l10 - in.it40.l13)`.
    2. Added `IT-40PNR Booklet` p. 45 Group C nonresident reverse-credit rule: nonresidents domiciled in `AZ`, `OR`, or `DC` qualify on `IT-40PNR Schedule G Line 5` (whereas non-Group-C nonresidents remain excluded), and simplified the `DC` `D-30` UBFT condition (`in.ostc.non_wage_income == true`) and `in.it40pnr` Line 2/4 mapping in `in.it40.l7`.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): all outputs (`0`, `0.400`/`400`/`39600`/`1168`/`-168`, `0`/`1400`, `99000`/`2921`/`1180`/`1741`) exact match.

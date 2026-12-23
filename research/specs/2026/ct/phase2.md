# Connecticut Tier 2: Form CT-1040NR/PY (Nonresident / Part-Year Resident) & Schedule 2 (Credit for Income Taxes Paid to Qualifying Jurisdictions) — TY2026

| | |
|---|---|
| Form | `ct.nrpy` (`Form CT-1040NR/PY`), `ct.ctsi` (`Schedule CT-SI`), `ct.sch2` (`Schedule 2` on `Form CT-1040` / `Form CT-1040NR/PY`) |
| Sources | **2026 Primary:** `ctdrs.nrpy.2026`, `ctdrs.i1040nrpy.2026`, `ctdrs.ctsi.2026`, `ctdrs.f1040.2026`, `ctdrs.i1040.2026`, `ctdrs.tcs.2026`, `ctdrs.tables.2026`<br>**Statutory Reference:** `ctleg.chap229.2025` (`Conn. Gen. Stat. §§ 12-700, 12-704`) |
| Author | Antigravity, 2026-11-30 |
| Verifier | verified (independent review, 2026-11-30) |
| Scope | Tier 2 expansion of [`research/specs/2026/ct/resident.md`](resident.md): **Form CT-1040NR/PY + Schedule CT-SI** (`Part-Year Resident` & `Nonresident` Connecticut tax calculation evaluating full TCS on `max(CT AGI, CT-source AGI)` and multiplying by 4-decimal ratio `CT-source AGI / Total CT AGI` capped at `1.0000`) and **Schedule 2** (`Credit for Income Taxes Paid to Qualifying Jurisdictions`: Residents on `Form CT-1040 Line 7` after Property Tax Credit subtraction from Line 6; Part-Year Residents on `Form CT-1040NR/PY Line 11` for qualifying income taxed during the CT residency period; Nonresidents disallowed). Preserves Tier 1 gates (`ct.f1040.l9` CT AMT, `ct.f1040.l13` CT-IT Credit, `ct.f1040.l20b`..`l20g`, `ct.nr.mixed_spousal_residency`, `ct.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ct.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ctdrs.nrpy.2026` p. 1; `ctdrs.f1040.2026` p. 1 |
| `ct.ctsi.ct_wages` | Money | Override for Connecticut-sourced wages (`Schedule CT-SI Line 1`). Defaults to `sum_state_w2_wages("CT")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("CT")` (or `us.f1040.l1z` if no W-2 state codes present). | `ctdrs.i1040nrpy.2026` pp. 12–13; `ctdrs.ctsi.2026` Line 1 |
| `ct.ctsi.ct_other_income` | Money | Override for CT-sourced non-wage income net of CT-sourced federal adjustments (`Schedule CT-SI` Lines 2–14 + mods minus Part 2 adjustments; defaults `$0` for NR; for PY reflects CT-resident-period + NR CT-source net income/adjustments). | `ctdrs.i1040nrpy.2026` pp. 13–17; `ctdrs.ctsi.2026` Lines 2–30 |
| `ct.other_state_credit_claimed` | Bool | Claiming Schedule 2 Credit for Income Taxes Paid to Qualifying Jurisdictions | `ctdrs.f1040.2026` Line 7; `ctdrs.nrpy.2026` Line 11 |
| `ct.ostc.other_state` | Text | Qualifying jurisdiction USPS code (`"NY"`, `"MA"`, `"NJ"`, `"DC"`, etc.; CT has no wage reciprocity agreements) | `ctdrs.i1040.2026` pp. 11–12; `ctdrs.i1040nrpy.2026` pp. 10–11 |
| `ct.ostc.qualifying_income` | Money | Income earned in qualifying jurisdiction (during CT residency if PY) and included in CT AGI (`Schedule 2 Line 53` resident / `Line 55` PY) | `ctdrs.f1040.2026` Line 53; `ctdrs.nrpy.2026` Line 55 |
| `ct.ostc.tax_paid` | Money | Qualifying jurisdiction income tax paid (prorated to residency period if PY; `Line 57` resident / `Line 59` PY) | `ctdrs.i1040.2026` pp. 13–14; `ctdrs.i1040nrpy.2026` p. 12 |
| `ct.ostc.residency_period_ct_agi` | Money | Part-Year Residents only: CT AGI earned during the Connecticut residency portion (`Form CT-1040NR/PY Schedule 2 Line 53`; defaults to `max(0, ct.nrpy.l6)` if unset, capped `[0, ct.nrpy.l6]` when computing `Line 57` apportionment) | `ctdrs.nrpy.2026` Line 53; `ctdrs.i1040nrpy.2026` p. 11 |
| `ct.ostc.is_foreign` | Bool | True if tax was paid to a foreign country or province (e.g., Canada) or other non-qualifying jurisdiction outside U.S. states/D.C. (`Error` & `$0` since foreign/non-state/non-D.C. jurisdictions do not qualify; local governments within U.S. states *are* qualifying jurisdictions in CT) | `ctdrs.i1040.2026` pp. 11–12; `ctdrs.i1040nrpy.2026` pp. 10–11 |
| `ct.nr.mixed_spousal_residency` | Bool | True if MFJ spouses have differing CT residency periods/statuses not opting for full-year joint resident treatment (`Unsupported`) | `ctdrs.i1040nrpy.2026` p. 1 |

## Lines

### 1. Nonresident / Part-Year Return (`Form CT-1040NR/PY` & `Schedule CT-SI`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.ctsi.l30` | Income from Connecticut sources (`Schedule CT-SI Line 30`) | `round_dollars(ct.ctsi.ct_wages + ct.ctsi.ct_other_income)` (for FY: `ct.f1040.l5`) | dollars | `ctdrs.ctsi.2026` Line 30; `ctdrs.nrpy.2026` Line 6 |
| `ct.nrpy.l6` | Income from Connecticut sources | `ct.ctsi.l30` | dollars | `ctdrs.nrpy.2026` Line 6 |
| `ct.nrpy.l7` | Tax computation AGI base | For PY/NR: `max(ct.f1040.l5, ct.nrpy.l6)` if `> 0`, else `$0`. (`0` for FY.) | dollars | `ctdrs.nrpy.2026` Line 7; `ctdrs.i1040nrpy.2026` p. 2 |
| `ct.nrpy.l8` | Full-year CT income tax on `Line 7` | Full TCS calculation (`Table A -> B -> C -> D -> E`) evaluated on `ct.nrpy.l7` (`$0` when `l7 <= Table A max exemption` or when FY) | dollars | `ctdrs.nrpy.2026` Line 8; `ctdrs.i1040nrpy.2026` p. 2, pp. 21–24 |
| `ct.nrpy.l9` | Connecticut apportionment decimal | For PY/NR: `0.0000` if `ct.nrpy.l6 <= 0`, `1.0000` if `ct.nrpy.l6 >= ct.f1040.l5` (including `l5 <= 0 < l6`), else `round_4(ct.nrpy.l6 / ct.f1040.l5)`. For FY: `1.0000`. | 4 dec (`0.0000`–`1.0000`) | `ctdrs.nrpy.2026` Line 9; `ctdrs.i1040nrpy.2026` p. 2 |
| `ct.nrpy.l10` | Allocated Connecticut income tax | `round_dollars(ct.nrpy.l8 * ct.nrpy.l9)` for PY/NR (`$0` for FY) | dollars | `ctdrs.nrpy.2026` Line 10 |

### 2. Schedule 2 Credit (`Form CT-1040` Resident & `Form CT-1040NR/PY` Part-Year)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.sch2.income_base` | Schedule 2 denominator (`Line 51` res / `Line 53` PY) | Resident: `max(0, ct.f1040.l5 + max(0, qualified_loss_addback))` (`ct.f1040.l5` unless loss add-back applies). Part-Year: `max(0, ct.ostc.residency_period_ct_agi)` (defaults to `max(0, ct.nrpy.l6)` when unset). | dollars | `ctdrs.f1040.2026` Line 51; `ctdrs.nrpy.2026` Line 53 |
| `ct.sch2.qualifying_income` | Non-Connecticut income (`Line 53` res / `Line 55` PY) | Eligible `ct.ostc.qualifying_income` (`>= $0`); `$0` if nonresident or foreign/no-tax state. | dollars | `ctdrs.f1040.2026` Line 53; `ctdrs.nrpy.2026` Line 55 |
| `ct.sch2.ratio` | Jurisdiction allocation ratio (`Line 54` res / `Line 56` PY) | `clamp_unit(round_4(ct.sch2.qualifying_income / ct.sch2.income_base))` (`0.0000` if denominator or numerator `<= 0`) | 4 dec (`0.0000`–`1.0000`) | `ctdrs.i1040.2026` p. 13 Line 54; `ctdrs.i1040nrpy.2026` p. 11 Line 56 |
| `ct.sch2.apportioned_tax` | CT tax base for Schedule 2 (`Line 55` res / `Line 57` PY) | Resident: `max(0, ct.f1040.l6 - min(ct.f1040.l6, raw_property_tax_credit))` where `raw_property_tax_credit = max(0, ct.sch3.l65 - ct.sch3.l67)` (algebraically identical to `max(0, l6 - ct.sch3.l68)` with zero DAG cycle). Part-Year: `round_dollars(ct.nrpy.l10 * clamp_unit(round_4(residency_period_col_b / ct.nrpy.l6)))` where `residency_period_col_b = Schedule CT-1040AW Col B` (`ct.sch2.income_base` before any qualifying-jurisdiction net loss add-back). | dollars | `ctdrs.i1040.2026` p. 13 Line 55; `ctdrs.i1040nrpy.2026` p. 11 Line 57 |
| `ct.sch2.limit` | Calculated CT tax limit (`Line 56` res / `Line 58` PY) | `round_dollars(ct.sch2.apportioned_tax * ct.sch2.ratio)` | dollars | `ctdrs.f1040.2026` Line 56; `ctdrs.nrpy.2026` Line 58 |
| `ct.sch2.allowable_credit` | Total Schedule 2 Credit (`Line 59` res / `Line 61` PY) | `min(ct.sch2.limit, max(0, ct.ostc.tax_paid))` for Resident & Part-Year; `$0` for Nonresident. | dollars | `ctdrs.f1040.2026` Line 59; `ctdrs.nrpy.2026` Line 61 |
| `ct.f1040.l6` | Income tax before Schedule 2 | Resident: TCS on `ct.f1040.l5`. PY/NR: `ct.nrpy.l10`. | dollars | `ctdrs.f1040.2026` Line 6; `ctdrs.nrpy.2026` Line 10 |
| `ct.f1040.l7` | Credit for income taxes paid to qualifying jurisdictions | `ct.sch2.allowable_credit` (flows into `l8 = max(0, l6 - l7)` -> `l12` [after Property Tax Credit for FY residents; Property Tax Credit is `$0` for PY/NR since `CT-1040NR/PY` has no Property Tax Credit] -> `l14` -> `ct.summary.total_tax`) | dollars | `ctdrs.f1040.2026` Lines 7–8; `ctdrs.nrpy.2026` Lines 11–12 |

## Conditions and edge cases

1. **Property Tax Credit (`Schedule 3`) on `CT-1040` vs `CT-1040NR/PY`:**
   - Only Full-Year Residents claim the `Schedule 3` Property Tax Credit (`Conn. Gen. Stat. § 12-704c`; on `Form CT-1040NR/PY`, Schedule 3 is Individual Use Tax Line `62` and Property Tax Credit is omitted). Therefore `ct.sch3.l68` computes `$0` for `part_year_resident` and `nonresident` returns (while internal Schedule 1 / Use Tax nodes continue mapping through `ct.sch1.*` and `ct.f1040.l15`).
   - CT EITC (`Schedule CT-EITC` p. 1) also applies to **full-year residents** only (nonresidents/part-year residents do not qualify; `CT-1040NR/PY` has no CT-EITC line). Enforce `$0` CT-EITC for PY/NR returns (`ct.cteitc.l16 = 0` when PY/NR).
2. **Schedule 2 DAG Ordering (`ctdrs.i1040.2026` p. 13):**
   - On `Form CT-1040`, Schedule 2 Line 55 subtracts Property Tax Credit (`l6 - l11`), while Property Tax Credit `l11` (`ct.sch3.l68`) is capped at `l10 = max(0, l6 - l7) + l9`. Computing `tentative_ptc = min(l6, max(0, l65 - l67))` avoids a dependency cycle while preserving exact equality (`max(0, l6 - tentative_ptc) == max(0, l6 - l68)` for all `l9 >= 0`).
3. **Qualifying Jurisdictions & Nonresident Bar (`ctdrs.i1040.2026` pp. 11–12; `ctdrs.i1040nrpy.2026` pp. 10–11):**
   - CT has no wage reciprocity agreements (`is_wage_reciprocal("ct", _) == false`).
   - Qualifying jurisdictions include other U.S. states, D.C., and **political subdivisions (local/city/county taxes within another U.S. state)**, e.g., NYC / Yonkers / Philadelphia local tax. Unlike other states, local income taxes within another U.S. state ARE eligible (`ct.ostc.is_foreign` flags foreign countries/provinces and non-state/non-D.C. jurisdictions).
   - Nonresidents claiming `ct.other_state_credit_claimed = true` receive an `Error` diagnostic and `$0` credit.
4. **Preserved Tier 1 Scope Gates:** `ct.f1040.l9` (CT AMT Form CT-6251), `ct.f1040.l13` (`Schedule CT-IT Credit`), `ct.f1040.l20b`..`l20g`, `ct.nr.mixed_spousal_residency`, and `ct.unsupported.*` remain active.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 CT TCS Tables A–E: at `$100,000` Single CT AGI, Table A exemption `$0`, Table B initial tax `$4,750`, Table C addback `$225` [9 × `$25` steps above `$56,500`], Table D recapture `$0`, Table E credit `$0` -> `$4,975`):

| Scenario | Inputs | Expected |
|---|---|---|
| **CT Nonresident (zero CT source)** | Single, `ct.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ct.f1040.l5 = 100000`, `ct.nrpy.l6 = 0`, `ct.nrpy.l9 = 0.0000`, `ct.nrpy.l10 = 0`, `ct.summary.total_tax = 0` |
| **CT Nonresident (`$40k` CT + `$60k` TX)** | Single, `ct.residency = "nonresident"`, CT W-2 `$40,000` (`box15="CT"`, `$2,100` WH) + TX W-2 `$60,000` | `ct.f1040.l5 = 100000`, `ct.nrpy.l6 = 40000`, `ct.nrpy.l7 = 100000`, `ct.nrpy.l8 = 4975`, `ct.nrpy.l9 = 0.4000`, `ct.nrpy.l10 = 1990`, `ct.f1040.l6 = 1990`, `ct.summary.total_tax = 1990`, `ct.summary.refund_or_owed = 110` |
| **CT Part-Year (`$60k` CT residency, `$20k` taxed by NY)** | Single, `ct.residency = "part_year_resident"`, `ct.ctsi.ct_wages = 60000`, non-CT W-2 `$40,000`, `ct.other_state_credit_claimed = true`, `ct.ostc.other_state = "NY"`, `ct.ostc.qualifying_income = 20000`, `ct.ostc.tax_paid = 1000`, `ct.ostc.residency_period_ct_agi = 60000` | `ct.nrpy.l9 = 0.6000`, `ct.nrpy.l10 = 2985`, `ct.sch2.ratio = 0.3333`, `ct.sch2.limit = 995`, `ct.f1040.l7 = 995`, `ct.f1040.l8 = 1990`, `ct.summary.total_tax = 1990` |
| **CT Full-Year Resident Schedule 2 (`NY` `$40k`, `$3k` paid)** | Single, `ct.residency = "full_year_resident"`, CT W-2 `$60,000` + NY W-2 `$40,000`, `ct.other_state_credit_claimed = true`, `ct.ostc.other_state = "NY"`, `ct.ostc.qualifying_income = 40000`, `ct.ostc.tax_paid = 3000` | `ct.f1040.l5 = 100000`, `ct.f1040.l6 = 4975`, `ct.sch2.ratio = 0.4000`, `ct.sch2.limit = 1990`, `ct.f1040.l7 = 1990`, `ct.f1040.l14 = 2985`, `ct.summary.total_tax = 2985` |

## Verification log

- **2026-11-30 (Independent two-person review):**
  - Cross-checked cached 2026 DRS PDFs directly via `pymupdf`: `ctdrs.nrpy.2026.pdf` (pp. 1–4, Lines 1–32, Schedule 1 Lines 33–52, Schedule 2 Lines 53–61, Schedule 3 Use Tax Line 62), `ctdrs.ctsi.2026.pdf` (pp. 1–2, Lines 1–30), `ctdrs.i1040nrpy.2026.pdf` (pp. 1–2, 10–12, 21–24: mixed spousal residency, Line 7 `max(l5, l6)`, Line 9 4-decimal rounding & `[0, 1]` clamp, Schedule 2 Lines 53–61 incl. Line 57 `Col 1 / Line 6` apportionment), `ctdrs.f1040.2026.pdf` (p. 3 Schedule 2 Lines 51–59), `ctdrs.i1040.2026.pdf` (pp. 11–14: qualifying jurisdictions incl. political subdivisions within U.S. states, foreign exclusion, Schedule 2 Line 55 subtraction of Property Tax Credit), and `ctdrs.eitc.2026.pdf` (p. 1 full-year-resident stop gate).
  - Verified cycle-free `ct.sch2.apportioned_tax` (`tentative_ptc` equivalence) and existing node IDs in `crates/t4a-states-2026/src/ct.rs`; clarified `ctdrs.i1040.2026` pp. 11–14 citations, `ct.ostc.is_foreign` non-state/non-D.C. scope, and `ct.sch2.income_base` default alignment.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): Single `$100k` CT tax `$4,975`; NR zero CT `total_tax = $0`; NR `$40k/$100k` (`l9 = 0.4000`, `l10 = $1,990`, `refund_or_owed = $110`); PY `$60k/$100k` + `$20k` NY (`l9 = 0.6000`, `l10 = $2,985`, `sch2.ratio = 0.3333`, `sch2.limit = $995`, `l7 = $995`, `l8 = $1,990`); FY Sch 2 `$40k` NY (`ratio = 0.4000`, `limit = $1,990`, `l7 = $1,990`, `l14 = $2,985`). Exact match.

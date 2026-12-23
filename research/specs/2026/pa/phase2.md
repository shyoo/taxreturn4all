# Pennsylvania Tier 2: Part-Year / Nonresident PA-40 & Schedule G-L (Resident Credit) — TY2026

| | |
|---|---|
| Form | `pa.pa40` (`Part-Year` / `Nonresident` PA-40) and `pa.schgl` (`Schedule G-L`, PA-40 Line 22) |
| Sources | **2026 Primary:** `pa-dor.rev413i.2026`, `pa-dor.rev414i.2026`, `pa-dor.pit-guide-overview.2026`, `pa-dor.pit-guide-forgiveness.2026`, `pa-dor.wptc.2026`<br>**Baseline Structural Reference:** `pa-dor.pa40.2025`, `pa-dor.pa40in.2025`, `pa-dor.pa40-schsp.2025`, `pa-dor.pit-guide-deductions-credits.2025`, `pa-dor.pit-guide-overview-pdf.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/pa/resident.md`](resident.md): **Part-Year & Nonresident direct 8-class PA income allocation** (non-PA intangibles exempt for nonresidents and nonresident portion of part-year, `IN / MD / NJ / OH / VA / WV` wage reciprocity on W-2 compensation) and **PA Schedule G-L Resident Credit** (`PA-40 Line 22`: `min(other_tax, 3.07% * qualifying_other_income, l12)`, blocking reciprocal wage states, local subdivision taxes, and foreign taxes). Existing boundaries (`pa.wptc`, `Schedule UE`, `Schedule O`, `Schedule DC`, PY/NR `Schedule SP`, early 1099-R without basis, Form 4562 nonconformity, spousal capital-loss split, `pa.unsupported.*`) remain guarded `Unsupported`. Local Act 32 EIT (`pa.local_tax_applicable`) stays `Info` notice (separate local return). |

## Inputs

All dollar amounts round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `pa.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `pa-dor.pa40in.2025` p. 6; `pa-dor.pit-guide-overview-pdf.2025` pp. 8–9 |
| `pa.nr.domicile_state` | Text | Nonresident domicile USPS code (triggers `IN / MD / NJ / OH / VA / WV` wage reciprocity exemption on W-2 wages) | `pa-dor.pa40in.2025` p. 11 |
| `pa.pynr.wages` | Money | Override for PA-taxable W-2 compensation (`PA-40 Line 1a`) when PY or NR | `pa-dor.pit-guide-overview-pdf.2025` pp. 8–9 |
| `pa.pynr.business_net` / `pa.pynr.property_gain` / `pa.pynr.rents_royalties` / `pa.pynr.estate_trust` / `pa.pynr.gambling` | Money | Optional PA-source / PA-period overrides for non-wage PA classes (`Lines 4–8`) when PY or NR (defaults `$0` for NR; full-year class values if PY without non-PA split) | `pa-dor.pa40in.2025` p. 20; `pa-dor.pit-guide-overview-pdf.2025` pp. 8–9 |
| `pa.pynr.interest` / `pa.pynr.dividends` | Money | Optional PA-resident-period interest (`Line 2`) and dividends (`Line 3`) for part-year residents (always `$0` for nonresidents outside active PA business) | `pa-dor.pit-guide-overview-pdf.2025` pp. 8–9 |
| `pa.other_state_credit_claimed` | Bool | Claiming PA Schedule G-L Resident Credit (`PA-40 Line 22`) | `pa-dor.pa40in.2025` p. 22 |
| `pa.ostc.other_state` | Text | Other U.S. state / DC / territory USPS code (`IN / MD / NJ / OH / VA / WV` wage reciprocity check; `"FOREIGN"` disallowed) | `pa-dor.pit-guide-deductions-credits.2025` pp. 3–4 |
| `pa.ostc.qualifying_income` | Money | Non-PA income taxed by both PA (while resident) and the other state | `pa-dor.pit-guide-deductions-credits.2025` p. 3 |
| `pa.ostc.tax_paid` | Money | Actual state income/wage tax paid to the other state (excluding local/municipal taxes) | `pa-dor.pit-guide-deductions-credits.2025` pp. 3–4 |
| `pa.ostc.non_wage_income` | Bool | True if income in reciprocal state is non-wage (e.g., business/rental), allowing Schedule G-L credit | `pa-dor.pit-guide-deductions-credits.2025` p. 4 |
| `pa.ostc.is_foreign_or_local` | Bool | True if tax was paid to a foreign country or political subdivision of another state (disallowed on Schedule G-L) | `pa-dor.pit-guide-deductions-credits.2025` p. 4 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `pa.pa40.l1c` | Net PA compensation | Resident: full PA W-2 compensation (`Box 16` if `Box 15=="PA"` and `Box 16` present, else `Box 1 + Box 12 D/E/G deferrals`); Nonresident: `pa.pynr.wages` if present, else `$0` if reciprocal domicile, else PA W-2 compensation (`Box 16` if present, else `Box 1 + Box 12 D/E/G deferrals` for `Box 15=="PA"`); Part-Year: `pa.pynr.wages` if present, else PA W-2 compensation (`Box 15=="PA"`) | dollars | `pa-dor.pa40in.2025` pp. 10–11; `pa-dor.pit-guide-overview-pdf.2025` pp. 8–9 |
| `pa.pa40.l2`..`l8` | Other 7 PA income classes | Nonresident: `$0` for non-business intangible interest/dividends (`l2`, `l3`), PA-source `l4`–`l8` from `pa.pynr.*` (default `$0`); Part-Year: `pa.pynr.*` if set, else Tier 1 full-year class value | dollars | `pa-dor.pit-guide-overview-pdf.2025` pp. 8–9; `pa-dor.pa40in.2025` p. 43 |
| `pa.pa40.l9` | Total PA taxable income | Sum of positive amounts across Classes 1–8 (`Line 1c..=8`, strict class isolation) | dollars | `pa-dor.pit-guide-overview.2026` |
| `pa.pa40.l11` | Adjusted PA taxable income | `max(0, l9 - l10)` | dollars | `pa-dor.pa40.2025` Line 11 |
| `pa.pa40.l12` | PA tax | `round_dollars(l11 * 3.07%)` | dollars | `pa-dor.rev413i.2026` p. 1 |
| `pa.schgl.limit` | Schedule G-L PA rate limit | `round_dollars(max(0, pa.ostc.qualifying_income) * 3.07%)` | dollars | `pa-dor.pit-guide-deductions-credits.2025` p. 3 |
| `pa.pa40.l22` | Resident Credit (Schedule G-L) | Resident / Part-Year claiming valid credit: `min(pa.ostc.tax_paid, pa.schgl.limit, pa.pa40.l12)`. `$0` if Nonresident, reciprocal-state wages, foreign tax, or local political-subdivision tax | dollars | `pa-dor.pit-guide-deductions-credits.2025` pp. 3–4; `pa-dor.pa40in.2025` p. 22 |
| `pa.summary.total_tax` | Net PA tax | `max(0, l12 - l21 - l22 - l23) + l25` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **Interstate Wage Reciprocity (`IN, MD, NJ, OH, VA, WV` — `pa-dor.pa40in.2025` p. 11; `pa-dor.pit-guide-deductions-credits.2025` p. 4):**
   - **Nonresident working in PA:** Residents of `IN, MD, NJ, OH, VA, WV` do not owe PA tax on W-2 employee compensation earned in PA (`l1c = $0` unless overridden; any PA Box 17 withholding on `Line 13` produces a full refund).
   - **PA Resident working in `IN, MD, NJ, OH, VA, WV`:** Schedule G-L disallows any Resident Credit for state income/wage tax withheld/paid on compensation earned in those 6 states (`!pa.ostc.non_wage_income`, except Ohio 20%+ S-corp shareholder-employees per `pa-dor.pa40in.2025` p. 11 / `pa-dor.pit-guide-deductions-credits.2025` p. 4). Emit an `Error` diagnostic and set `l22 = $0`.
2. **Political Subdivisions & Foreign Taxes (`pa-dor.pit-guide-deductions-credits.2025` p. 4):** Schedule G-L allows **no credit** for taxes paid to political subdivisions of other states (city/county/municipal wage taxes) or foreign countries (repealed by Act 2013-52 effective Jan. 1, 2014). When `pa.ostc.is_foreign_or_local = true` or `pa.ostc.other_state` indicates foreign, emit `Error` and return `$0`.
3. **Schedule SP on PY/NR Returns:** In `resident.md`, Schedule SP is evaluated on full-year resident returns. If a `part_year_resident` or `nonresident` qualifies for Schedule SP (`l9 > 0` and computed `l15 > 0`), guard `pa.schedule_sp_pynr` `Unsupported` unless `pa.sp.worldwide_eligibility_confirmed = true`, because nonresident/part-year Schedule SP eligibility depends on worldwide income received both inside and outside PA (`pa-dor.pa40sp.2025`). (For `$0` PA taxable income nonresidents, `l12 == $0`, so `l16 == $0` cleanly with no `Unsupported`.)
4. **Local Act 32 EIT (`pa.local_tax_applicable`):** Local Earned Income Tax is filed separately with local tax collectors (`Berkheimer` / `Keystone` / `Jordan`), never on Form PA-40 (`pa-dor.pa40in.2025`). Preserves `Info` diagnostic.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Scenario | Inputs | Expected |
|---|---|---|
| **PA Nonresident (TX W-2)** | Single, `pa.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `pa.pa40.l1c = 0`, `l9 = 0`, `l12 = 0` |
| **PA Nonresident (PA W-2 + FL Int)** | Single, `pa.residency = "nonresident"`, PA W-2 `$50,000` (`box15="PA"`, wh `$1,535`), `1099-INT` `$10,000` | `l1c = 50000`, `l2 = 0` (nonresident intangible exempt), `l9 = 50000`, `l12 = 1535`, `l13 = 1535`, `l29 = 0` |
| **PA Nonresident Reciprocity (`NJ`)** | Single, `pa.residency = "nonresident"`, `pa.nr.domicile_state = "NJ"`, PA W-2 `$60,000` (`box15="PA"`, wh `$1,842`) | `l1c = 0`, `l12 = 0`, `l13 = 1842`, `l30 = 1842` (full refund of erroneous PA withholding) |
| **PA Resident Schedule G-L (NY)** | Single resident, PA W-2 `$40,000`, NY W-2 `$60,000`, `pa.other_state_credit_claimed = true`, `pa.ostc.other_state = "NY"`, `pa.ostc.qualifying_income = 60000`, `pa.ostc.tax_paid = 3500` | `l9 = 100000`, `l12 = 3070`, `pa.schgl.limit = 1842`, `pa.pa40.l22 = 1842`, `pa.summary.total_tax = 1228` |
| **PA G-L Reciprocity Block (`NJ`)** | Single resident claiming credit on NJ wages (`pa.ostc.other_state = "NJ"`) | Emits `Error` diagnostic for NJ wage reciprocity; `pa.pa40.l22 = 0` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/pa-dor.pa40in.2025.pdf` (pp. 4, 6, 10–11, 16–22, 36–39, 42–43), `research/cache/pa-dor.pit-guide-deductions-credits.2025.pdf` (pp. 3–4), `research/cache/pa-dor.pit-guide-overview-pdf.2025.pdf` (pp. 2, 8–9), and `research/cache/pa-dor.pa40.2025.pdf` (Lines 12–30).
  - Cross-checked against `crates/t4a-states-2026/params/pa.toml` (`3.07%` flat rate, 8-class non-offsetting isolation) and `crates/t4a-states-2026/src/pa.rs` (`l1a` Box 16 vs Box 1 + Box 12 D/E/G deferrals logic, `l9`..`l30`, `pa.summary.total_tax`).
  - Confirmed `IN / MD / NJ / OH / VA / WV` wage reciprocity (`pa40in` p. 11, `pit-guide-deductions-credits` p. 4), nonresident exemption for non-business intangible interest/dividends/stock gains (`pa40in` p. 43, `pit-guide-overview-pdf` p. 8), political-subdivision and foreign-tax disallowance on Schedule G-L (`pit-guide-deductions-credits` p. 4), PY/NR Schedule SP worldwide-income dependency (`pa40in` pp. 37–38), and `ROUND_HALF_UP` whole-dollar rounding (`pa40in` p. 4). Clarified `pa.pa40.l1c` Box 16 vs deferrals rule to match `src/pa.rs` without double-counting, `pa.pa40.l2..l8` PY defaults, and the Ohio 20%+ S-corp shareholder-employee note.
  - Recomputed all numeric worked examples with Python `Decimal` (`ROUND_HALF_UP`):
    - **PA Nonresident (TX W-2):** `l1c = 0`, `l9 = 0`, `l12 = 0`.
    - **PA Nonresident (PA W-2 + FL Int):** `l1c = 50000`, `l2 = 0`, `l9 = 50000`, `l12 = 1535` (`50000 * 0.0307 = 1535`), `l13 = 1535`, `l29 = 0`.
    - **PA Nonresident Reciprocity (`NJ`):** `l1c = 0`, `l12 = 0`, `l13 = 1842`, `l30 = 1842`.
    - **PA Resident Schedule G-L (`NY`):** `l9 = 100000`, `l12 = 3070`, `pa.schgl.limit = 1842` (`60000 * 0.0307 = 1842`), `pa.pa40.l22 = 1842`, `pa.summary.total_tax = 1228`.

# Ohio Tier 2: Form IT NRC (Part-Year / Nonresident) & Form IT RC (Resident Credit) — TY2026

| | |
|---|---|
| Form | `oh.itnrc` (`Form IT NRC`), `oh.itrc` (`Form IT RC`) on `Form IT 1040` / `Ohio Schedule of Credits` |
| Sources | **2026 Primary:** `oh-leg.orc-5747-02.2026`, `oh-leg.orc-5747-025.2026`, `oh-leg.orc-5747-05.2026`, `oh-leg.hb96-analysis.2026`<br>**Baseline Structural Reference (pending 2026 IT NRC / IT RC release):** `oh-tax.itnrc.2025`, `oh-tax.itrc.2025`, `oh-tax.it1040-booklet.2025`, `oh-tax.it1040-bundle.2025`, `oh-leg.orc-5747-01.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/oh/resident.md`](resident.md): **Form IT NRC** (`Part-Year Resident` & `Nonresident` credit calculation on `oh.schcr.l38` using 4-decimal **truncated** non-Ohio OAGI ratio, plus `IN / KY / MI / PA / WV` reciprocity wage deduction on `oh.schadj.l14`) and **Form IT RC** (Full-Year & Part-Year Resident credit for income tax paid to another state or DC on `oh.schcr.l39` using 4-decimal **truncated** ratio, blocking reciprocal-state wages and non-state/foreign/local taxes). Existing Tier 1 scope gates (`oh.local_tax` for SD 100 / RITA / CCA, `oh.business_income`, `oh.muni_interest`, `oh.lump_sum_credit`, and `oh.unsupported.*`) remain guarded `Unsupported`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `oh.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `oh-tax.itnrc.2025` p. 1 |
| `oh.nr.domicile_state` | Text | Nonresident domicile USPS code (triggers `IN`/`KY`/`MI`/`PA`/`WV` wage reciprocity on `oh.schadj.l14` when set) | `oh-tax.it1040-booklet.2025` p. 20 |
| `oh.nr.joint_resident_spouse` | Bool | True when filing MFJ with one full-year OH resident spouse (`oh.itnrc` joint special rule; emits `Unsupported` if true) | `oh-tax.itnrc.2025` p. 1 |
| `oh.schadj.l14_reciprocity_wages` | Money | Override for compensation earned in Ohio while resident of `IN`/`KY`/`MI`/`PA`/`WV` (`ORC § 5747.01(A)(33)`). For nonresidents with reciprocal domicile, defaults to `sum_state_w2_wages("OH")`. | `oh-tax.it1040-booklet.2025` p. 20 |
| `oh.itnrc.oh_wages` | Money | Override for Part A Line 1 Col B Ohio-sourced nonbusiness compensation (`IT NRC Line 1`). For NR defaults to `sum_state_w2_wages("OH")` if domicile is non-reciprocal (else `$0` since deducted on `schadj.l14`); for PY defaults to `sum_state_w2_wages("OH")` (fallback `(oh.it1040.l1 - oh.schadj.l14).non_negative()` when no W-2 state codes are present). | `oh-tax.itnrc.2025` Line 1; `oh-tax.it1040-booklet.2025` p. 35 |
| `oh.itnrc.oh_other_part_a` | Money | Net Part A Lines 2–4, 7–8 nonbusiness OH-sourced gains/rents/gaming + OH additions less OH deductions (`oh.itnrc.l9` excluding `l1`; defaults `$0`) | `oh-tax.itnrc.2025` Lines 2–9 |
| `oh.itnrc.oh_part_b_resident_income` | Money | Part B Lines 10–14 net resident-period nonbusiness interest/dividends, taxable pensions, unemployment, other income minus resident-period federal deductions (part-year only; `$0` for nonresidents) | `oh-tax.itnrc.2025` Lines 10–15 |
| `oh.other_state_credit_claimed` | Bool | Claiming Ohio Resident Credit (`Form IT RC` / `Schedule of Credits Line 39`) | `oh-tax.itrc.2025` p. 1 |
| `oh.ostc.other_state` | Text | Other state USPS code or `"DC"` (`IN`/`KY`/`MI`/`PA`/`WV` wage reciprocity check) | `oh-tax.itrc.2025` p. 1 |
| `oh.ostc.qualifying_income` | Money | Portion of Ohio AGI (`oh.it1040.l3`) taxed by the other state or DC while an Ohio resident (`IT RC Line 1`) | `oh-tax.itrc.2025` Line 1 |
| `oh.ostc.tax_paid` | Money | Net income tax paid to the other state or DC on that income (`IT RC Line 2`) | `oh-tax.itrc.2025` Line 2 |
| `oh.ostc.non_wage_income` | Bool | True if qualifying income in `IN`/`KY`/`MI`/`PA`/`WV` is non-wage income exempt from wage reciprocity | `oh-tax.it1040-booklet.2025` p. 40 |
| `oh.ostc.is_local_or_foreign` | Bool | True if tax was paid to a city, country, province, or U.S. territory (disallowed on `IT RC` -> emits `Error` & `$0`) | `oh-tax.it1040-booklet.2025` p. 40 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.schadj.l14` | Reciprocity wages deduction | `oh.schadj.l14_reciprocity_wages` if provided; else `sum_state_w2_wages("OH")` when `oh.residency == "nonresident"` and `oh.nr.domicile_state` is in `{IN, KY, MI, PA, WV}`; else `$0`. Included in `oh.schadj.l47`. | dollars | `oh-tax.it1040-booklet.2025` p. 20 (`ORC § 5747.01(A)(33)`) |
| `oh.itnrc.l1` | OH compensation (IT NRC Col B) | Nonresident: `oh.itnrc.oh_wages` (default `$0` if reciprocal domicile, else `sum_state_w2_wages("OH")`); Part-year: `oh.itnrc.oh_wages` (default `sum_state_w2_wages("OH")`, or `(oh.it1040.l1 - oh.schadj.l14).non_negative()` when no W-2 state codes are present); Full-year: `$0` | dollars | `oh-tax.itnrc.2025` Line 1 |
| `oh.itnrc.l9` | Part A OH total (Col B) | `oh.itnrc.l1 + oh.itnrc.oh_other_part_a` (signed) for PY/NR (`$0` for FY) | dollars | `oh-tax.itnrc.2025` Line 9 |
| `oh.itnrc.l15` | Part B resident nonbusiness total (Col B) | `oh.itnrc.oh_part_b_resident_income` (signed) for Part-Year (`$0` for Full-Year or Nonresident) | dollars | `oh-tax.itnrc.2025` Lines 10–15 |
| `oh.itnrc.l16` | Ohio Adjusted Gross Income | Copy `oh.it1040.l3` | dollars | `oh-tax.itnrc.2025` Line 16 |
| `oh.itnrc.l17` | Total Income Allocated/Apportioned to OH | `(oh.itnrc.l9 + oh.itnrc.l15).non_negative()` | dollars | `oh-tax.itnrc.2025` Line 17 |
| `oh.itnrc.l18` | Nonresident Portion of OAGI | `max(0, oh.itnrc.l16 - oh.itnrc.l17)` | dollars | `oh-tax.itnrc.2025` Line 18 |
| `oh.itnrc.l19` | Nonresident allocation decimal | `clamp_unit(trunc_4(oh.itnrc.l18 / oh.itnrc.l16))` (`0.0000` if `l18 <= 0` or `l16 <= 0`; **truncated to 4 digits without rounding**, max `1.0000`) | 4 dec (trunc) | `oh-tax.itnrc.2025` Line 19 |
| `oh.itnrc.l20` / `oh.schcr.l38` | Ohio Nonresident Credit | For PY/NR: `round_dollars(oh.schcr.l37 * oh.itnrc.l19)` (`$0` for full-year residents) | dollars | `oh-tax.itnrc.2025` Line 20; `oh-tax.it1040-bundle.2025` Sch CR Line 38 |
| `oh.schcr.l37` | Tax less additional credits (Sch CR L11 - L36) | `max(0, oh.schcr.l11 - oh.schcr.l36)` | dollars | `oh-tax.it1040-bundle.2025` Sch CR Line 37 |
| `oh.itrc.l1` | Resident Credit Column A total | Eligible `oh.ostc.qualifying_income` capped to `oh.itrc.l3` (`$0` if `tax_paid <= 0`, nonresident, or reciprocal wage state) | dollars | `oh-tax.itrc.2025` Line 1 |
| `oh.itrc.l2` | Tax paid to other state(s) | `max(0, oh.ostc.tax_paid)` (`$0` if ineligible) | dollars | `oh-tax.itrc.2025` Line 2 |
| `oh.itrc.l3` | Ohio Adjusted Gross Income | Copy `oh.it1040.l3` | dollars | `oh-tax.itrc.2025` Line 3 |
| `oh.itrc.l4` | Resident Credit decimal | `clamp_unit(trunc_4(oh.itrc.l1 / oh.itrc.l3))` (**truncated to 4 digits without rounding**, max `1.0000`) | 4 dec (trunc) | `oh-tax.itrc.2025` Line 4 |
| `oh.itrc.l5` | Tax after Sch CR Line 38 | `max(0, oh.schcr.l37 - oh.schcr.l38)` | dollars | `oh-tax.itrc.2025` Line 5 |
| `oh.itrc.l6` | Proportional Ohio Resident Credit limit | `round_dollars(oh.itrc.l5 * oh.itrc.l4)` | dollars | `oh-tax.itrc.2025` Line 6 |
| `oh.itrc.l7` / `oh.schcr.l39` | Ohio Resident Credit | `min(oh.itrc.l2, oh.itrc.l6, oh.itrc.l5)` (`$0` for nonresidents or reciprocal wage block) | dollars | `oh-tax.itrc.2025` Line 7; `oh-tax.it1040-bundle.2025` Sch CR Line 39 |
| `oh.schcr.l40` | Total nonrefundable credits | `min(oh.schcr.l1, oh.schcr.l10 + oh.schcr.l36 + oh.schcr.l38 + oh.schcr.l39)` -> `oh.it1040.l9` -> `oh.it1040.l10` -> `oh.it1040.l13` -> `oh.summary.total_tax` | dollars | `oh-tax.it1040-bundle.2025` Sch CR Line 40 |

## Conditions and edge cases

1. **Four-Decimal Truncation Without Rounding (`IT NRC Line 19` & `IT RC Line 4`):**
   - Both `IT NRC Line 19` and `IT RC Line 4` state: *"Carry to 4 digits without rounding. If greater than 1, enter 1."* For example, `$20,000 / $30,000 = 0.6666...` truncates to `0.6666` (NOT `0.6667`). Implemented via `compute_apportionment_ratio_truncated` / `eval_proportional_ostc_truncated` in `crates/t4a-states-common`.
2. **Ohio Wage Reciprocity (`IN, KY, MI, PA, WV` — `oh-tax.it1040-booklet.2025` pp. 20, 40; `oh-tax.itrc.2025` p. 1):**
   - **Nonresident working in Ohio:** Ohio W-2 compensation earned while domiciled in `IN`, `KY`, `MI`, `PA`, or `WV` is deducted on `oh.schadj.l14` and excluded from `oh.itnrc.l1` Col B (`oh-tax.it1040-booklet.2025` p. 35; 20%+ pass-through entity compensation is reclassified as business income per `R.C. 5733.40(A)(7)` and guarded via `oh.business_income`). Non-wage Ohio income (rental, capital gains, gaming) stays in `IT NRC` Col B.
   - **Resident / Part-Year working in `IN, KY, MI, PA, WV`:** `Form IT RC` explicitly prohibits claiming a resident credit for compensation earned in `IN`, `KY`, `MI`, `PA`, or `WV` while an Ohio resident. When `oh.other_state_credit_claimed = true` and `oh.ostc.other_state` is one of those five states with `!oh.ostc.non_wage_income`, emit an `Error` diagnostic and set `oh.itrc.l7 = $0`.
3. **Form IT RC Jurisdiction Scope (`oh-tax.itrc.2025` p. 1):**
   - Nonresidents are ineligible for `Form IT RC`: claiming `oh.other_state_credit_claimed = true` when `oh.residency == "nonresident"` emits an `Error` diagnostic and computes `$0`.
   - `Form IT RC` applies only to income taxes paid to another U.S. state (that imposes an individual income tax) or Washington, D.C. — NOT cities, countries, provinces, or territories (`oh-tax.it1040-booklet.2025` p. 40). If `oh.ostc.is_local_or_foreign = true` (or a no-income-tax jurisdiction is entered), emit `Error` and compute `$0`.
4. **Joint Mixed-Residency Guard:** Per `IT NRC` p. 1, if one spouse is a full-year Ohio resident and the other is a part-year/nonresident (`oh.nr.joint_resident_spouse = true`), all the full-year resident spouse's income must be included in Column B; emit `Unsupported` (`oh.nr.joint_resident_spouse`) until separate spouse-level allocation is modeled.
5. **Part-Year Exemption & Credit Continuity:** Unlike NJ or VA, Ohio does **not** prorate personal/dependent exemptions (`IT 1040 Line 4`) on `IT 1040`; all Tier 1 credits (`l2..l13`) reduce tax on `oh.schcr.l37` before `IT NRC` (`l38`) prorates the remaining tax to Ohio (`1 - l19`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP` for dollar tax/credit multiplication; truncation toward zero `ROUND_DOWN` at 4 decimal places for `IT NRC Line 19` and `IT RC Line 4`):

| Scenario | Inputs | Expected |
|---|---|---|
| **OH Nonresident (zero OH source)** | Single, `oh.residency = "nonresident"`, TX W-2 `$65,000` (`box15="TX"`) | `oh.it1040.l3 = 65000`, `oh.it1040.l4 = 2150`, `oh.it1040.l8c = 1344`, `oh.itnrc.l17 = 0`, `oh.itnrc.l19 = 1.0000`, `oh.schcr.l38 = 1344`, `oh.summary.total_tax = 0` |
| **OH Nonresident (mixed TX + OH W-2s)** | Single, `oh.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), OH W-2 `$40,000` (`box15="OH"`) | `oh.it1040.l3 = 100000`, `l4 = 1900`, `l7 = 98100`, `l8c = 2313`, `oh.itnrc.l17 = 40000`, `l18 = 60000`, `l19 = 0.6000`, `oh.schcr.l38 = 1388`, `oh.summary.total_tax = 925` (`2313 - 1388`) |
| **OH Nonresident Reciprocity (`MI`)** | Single, `oh.residency = "nonresident"`, `oh.nr.domicile_state = "MI"`, OH W-2 `$40,000` (`box15="OH"`), MI W-2 `$25,000` (`box15="MI"`) | `oh.schadj.l14 = 40000`, `oh.it1040.l3 = 25000`, `l7 = 22600 <= 26050 -> l8c = 0`, `oh.summary.total_tax = 0` |
| **OH Resident Form IT RC (`NY`) with 4-dec truncation** | Single, `oh.residency = "full_year_resident"`, OH W-2 `$35,000` + NY W-2 `$20,000` + 1099-INT `$5,000` (`FAGI = $60,000`), `oh.other_state_credit_claimed = true`, `oh.ostc.other_state = "NY"`, `oh.ostc.qualifying_income = 20000`, `oh.ostc.tax_paid = 900` | `oh.it1040.l3 = 60000`, `l4 = 2150`, `l7 = 57850`, `l8c = 1207` (`332 + (57850 - 26050)*0.0275 = 1206.50 -> 1207`), `oh.itrc.l4 = 0.3333` (`20000/60000` truncated), `oh.itrc.l6 = 402` (`1207 * 0.3333 = 402.2931 -> 402`), `oh.itrc.l7 = 402`, `oh.summary.total_tax = 805` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/oh-tax.itnrc.2025.pdf` (pp. 1–3), `research/cache/oh-tax.itrc.2025.pdf` (p. 1), `research/cache/oh-tax.it1040-booklet.2025.pdf` (pp. 20, 33–40), and `research/cache/oh-tax.it1040-bundle.2025.pdf` (IT 1040, Schedule of Adjustments, Schedule of Credits Lines 36–40). Cross-checked `crates/t4a-states-2026/{params/oh.toml,src/oh.rs}` and `crates/t4a-states-common/src/{apportionment.rs,ostc.rs}`.
  - Confirmed 4-decimal truncation without rounding (`ROUND_DOWN`) on `IT NRC Line 19` and `IT RC Line 4` (`20000 / 30000 -> 0.6666`, `20000 / 60000 -> 0.3333`), `IN / KY / MI / PA / WV` reciprocity (`it1040-booklet` pp. 20, 40), non-wage exception, non-state/foreign/local/no-tax exclusions on `IT RC`, `$500,000` MAGI cliff continuity, and `oh.schcr.l37 -> l38 -> itrc.l5 -> l39 -> l40` ordering.
  - **Corrections made:**
    1. Removed premature zero-flooring on `oh.itnrc.l9` and `oh.itnrc.l15` so they remain signed sums until `oh.itnrc.l17` (`(l9 + l15).non_negative()`, per `2025 IT NRC` p. 1 Lines 9, 15, 17).
    2. Aligned `oh.schadj.l14` auto-default to nonresidents only (`oh.residency == "nonresident"` with reciprocal domicile), added `oh.ostc.is_local_or_foreign` to `Inputs`, clarified `oh.itnrc.l1` PY fallback wording (`when no W-2 state codes are present`), and cleaned up draft text in Worked Example 4.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP` dollars, `ROUND_DOWN` 4-dec ratios): exact match (`0`, `925`, `0`, `805`).

# Hawaii Tier 2: Form N-15 (Nonresident / Part-Year Resident) & Schedule CR Part II Line 12 (Other State and Foreign Tax Credit) — TY2026

| | |
|---|---|
| Form | `hi.n15` (`Form N-15` Nonresident and Part-Year Resident), `hi.schcr` Part II Line 12 (`Schedule CR` / `Other State and Foreign Tax Credit Worksheet`) |
| Sources | **2026 Primary:** `hidotax.ann2026_06.2026`, `hileg.hrs235_2_4.2026` (`$8,000 / $12,000 / $16,000` std. deduction), `hileg.hrs235_51.2026`, `hileg.hrs235_54.2026`, `hileg.hrs235_7.2026`, `hileg.hrs235_2_3.2026`, `hileg.hb2329.2026`, `treasury.eo14368.2026`<br>**Baseline Structural Reference (pending 2026 Form N-15 / Schedule CR release):** `hidotax.n15.2025`, `hidotax.n15ins.2025`, `hidotax.n11.2025`, `hidotax.n11ins.2025`, `hidotax.schcr.2025`, `hidotax.schcrins.2025`, `hidotax.schx.2025` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Tier 2 expansion of [`research/specs/2026/hi/resident.md`](resident.md): **Form N-15** (`Part-Year Resident` & `Nonresident` computation using Column A Total AGI as if full-year resident, Column B Hawaii AGI, **Line 37** `ROUND_HALF_UP` 2-decimal AGI ratio capped at `1.00`, prorated TY2026 `HRS § 235-2.4(a)(2)(F)` standard deduction on **Line 40b**, prorated `HRS § 235-54` exemptions on **Line 42b**, and `HRS § 235-51` Tax Table / Tax Rate Schedules / `7.25%` Capital Gains Tax Worksheet on **Line 44**), plus **Schedule CR Part II Line 12** (`Other State and Foreign Tax Credit Worksheet` incremental tax savings for income-based taxes paid to another U.S. state, D.C., U.S. possession, or foreign country net of federal FTC, eligible for Full-Year Residents and Part-Year Residents on out-of-state income reported in Col B while a Hawaii resident; barred for Nonresidents). Preserves Tier 1 `hi.scope` gates (`us.spouse.itemizes_separate`, `hi.itemized_deductions`, `hi.n11.itemizes`, negative HI AGI / NOL, `hi.other_additions`, `hi.iha_deduction`, `hi.exceptional_trees_deduction`, `hi.other_subtractions`, `hi.refundable_credits_claimed`, `hi.nonrefundable_credits_claimed` other than OSTC, Act 35 SLH 2026 unmapped items `us.sch1a.l13` / `us.f1040.charity_non_itemizer` / `us.f1040.irc139k_scholarship`, and `hi.unsupported.*`), plus `hi.nr.joint_mixed_residency` and `hi.n15.nonresident_alien`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `hi.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `hidotax.n15ins.2025` p. 5 |
| `hi.n15.hi_wages` | Money | Override for Hawaii-sourced wages (`Form N-15 Line 7 Col B`). Defaults to `sum_state_w2_wages("HI")` (which sums W-2 `box16` for `"HI"`, already reflecting any `box16 - box1` difference; falls back to `box1` if `box16` is omitted on an `"HI"` W-2, or `us.f1040.l1z` for part-year residents when no W-2 state codes are present). | `hidotax.n15ins.2025` pp. 12–13 |
| `hi.n15.hi_other_income` | Money | Override for Hawaii-sourced non-wage income net of HI-sourced adjustments (`Form N-15 Lines 8–19 Col B` minus `Lines 21–34 Col B`, excl. wages/CG; defaults `$0` for NR/PY unless supplied, reflects residency-period non-wage income + nonresidency-period HI-source net income for PY) | `hidotax.n15ins.2025` pp. 12–21 |
| `hi.n15.hi_capital_gain` | Money | Hawaii-sourced net long-term capital gain for `7.25%` alternative tax (`Form N-15 Capital Gain/Loss Worksheet` / `Tax on Capital Gains Worksheet Line 2` on p. 41; defaults to `$0` for NR/PY unless supplied, and `hawaii_net_capital_gain` for FY) | `hidotax.n15ins.2025` pp. 38, 41 |
| `hi.n15.col_a_omitted` | Bool | True if nonresident elected to file `Form N-15` without reporting worldwide income in `Col A` (forces `Line 37 = 0.00` per `N-15 Ins` p. 22, disallowing prorated standard deduction & exemptions) | `hidotax.n15ins.2025` p. 22 |
| `hi.n15.nonresident_alien` | Bool | True if nonresident alien or dual-status alien (`Form N-15` header oval; barred from claiming standard deduction and required to itemize per `N-15 Ins` pp. 9, 22, 27 -> emits `Unsupported`) | `hidotax.n15ins.2025` pp. 9, 22, 27 |
| `hi.nr.joint_mixed_residency` | Bool | True when married filing jointly with mixed residency needing separate/dual sourcing beyond uniform `Col B` input (`N-15 Ins` p. 8 -> emits `Unsupported`) | `hidotax.n15ins.2025` p. 8; `hidotax.schcrins.2025` p. 3 |
| `hi.other_state_credit_claimed` | Bool | Claiming Credit for Income Taxes Paid to Other States and Countries (`Schedule CR Part II Line 12`) | `hidotax.schcr.2025` Line 12; `hidotax.schcrins.2025` pp. 3–4 |
| `hi.ostc.other_state` | Text | Other U.S. state, `"DC"`, U.S. territory/possession (`PR`/`GU`/`VI`/`AS`/`MP`), or `"FOREIGN"` / foreign country code (`HRS § 235-55`) | `hidotax.schcrins.2025` pp. 3–4 |
| `hi.ostc.qualifying_income` | Money | Out-of-state taxable income (incl. out-of-state CG, excl. HI-exempt income) taxed by both Hawaii and the other jurisdiction (`Other State and Foreign Tax Credit Worksheet Line 3`, reported while a HI resident) | `hidotax.n11ins.2025` p. 33; `hidotax.n15ins.2025` p. 41 Line 3 |
| `hi.ostc.qualifying_ltcg` | Money | Long-term capital gains from sources outside Hawaii included in `hi.ostc.qualifying_income` (`Worksheet Line 4`, default `$0`) | `hidotax.n15ins.2025` p. 41 Line 4 |
| `hi.ostc.tax_paid` | Money | Net income tax liability paid to the other state/D.C., or gross foreign/U.S.-possession income tax paid (`Worksheet Line 5` or `Line 6`) | `hidotax.n15ins.2025` p. 41 Lines 5–6; `hidotax.schcrins.2025` p. 4 |
| `hi.ostc.is_foreign_or_possession` | Bool | True if `hi.ostc.tax_paid` was paid to a foreign country or U.S. possession (`Worksheet Line 6`, reduced by federal FTC on `Line 7`) | `hidotax.n15ins.2025` p. 41 Lines 6–8 |
| `hi.ostc.federal_ftc_allowed` | Money | Federal Foreign Tax Credit allowed this year (excl. carryovers, `Worksheet Line 7`; subtracted from foreign/possession tax on `Line 8`) | `hidotax.n15ins.2025` p. 41 Line 7; `hidotax.schcrins.2025` p. 4 |
| `hi.ostc.is_local_tax` | Bool | True if tax paid to a city or local jurisdiction (`Error` & `$0` per `Schedule CR Ins` p. 4 condition (9)) | `hidotax.schcrins.2025` p. 4 |

## Lines

### 1. Nonresident / Part-Year Calculation (`Form N-15`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `hi.n15.l35_a` | Total AGI as if full-year HI resident (`Line 35 Col A`) | Same worldwide Hawaii AGI base as `hi.n11.l20` (`$0` if `hi.n15.col_a_omitted`) | dollars | `hidotax.n15ins.2025` pp. 12, 21 |
| `hi.n15.l35_b` | Hawaii AGI (`Line 35 Col B`) | `round_dollars(effective_hi_wages + hi.n15.hi_other_income)` (for PY/NR; `Unsupported` if `< 0` NOL). Full-year: `hi.n11.l20`. | dollars | `hidotax.n15.2025` p. 3 Line 35; `hidotax.n15ins.2025` pp. 12, 21 |
| `hi.n15.l37` | Ratio of Hawaii AGI to Total AGI (`Line 37`) | If FY: `1.00`. For PY/NR: `0.00` if `col_a_omitted` or `l35_b <= 0`; `1.00` if `l35_b > 0 && (l35_a <= 0 \|\| l35_b > l35_a)`; else `round_2(l35_b / l35_a)` (`ROUND_HALF_UP`, computed to 3 decimal places and rounded to 2 decimal places, e.g., `60,000 / 90,000 = 0.666 -> 0.67`). | 2 dec (`0.00`–`1.00`) | `hidotax.n15.2025` p. 3 Line 37; `hidotax.n15ins.2025` p. 22 |
| `hi.n15.l40a` | Full Standard Deduction (`Line 40a`) | TY2026 statutory amount under `HRS § 235-2.4(a)(2)(F)`: **`$8,000` (`single`/`mfs`), `$12,000` (`hoh`), `$16,000` (`mfj`/`qss`)**; if dependent (`us.taxpayer.can_be_claimed_as_dependent`): `min(status_std, max($500, earned_income))` | dollars | `hileg.hrs235_2_4.2026` (a)(2)(F), (a)(3); `hidotax.n15ins.2025` p. 27 |
| `hi.n15.l40b` | Prorated Standard Deduction (`Line 40b`) | `round_dollars(hi.n15.l40a * hi.n15.l37)` | dollars | `hidotax.n15.2025` p. 3 Line 40b; `hidotax.n15ins.2025` p. 27 |
| `hi.n15.l41` | Hawaii AGI minus deduction (`Line 41`) | `hi.n15.l35_b - hi.n15.l40b` (when not itemizing; may be negative on form) | dollars | `hidotax.n15.2025` p. 3 Line 41; `hidotax.n15ins.2025` p. 27 |
| `hi.n15.l42a` | Full Exemption(s) (`Line 42a`) | `hi.n11.l6e * $1,144` (or Form N-172 disability `$7,000 / $8,144 / $9,288 / $14,000`) | dollars | `hileg.hrs235_54.2026`; `hidotax.n15ins.2025` pp. 27–28 |
| `hi.n15.l42b` | Prorated Exemption(s) (`Line 42b`) | `round_dollars(hi.n15.l42a * hi.n15.l37)` | dollars | `hidotax.n15.2025` p. 3 Line 42b; `hidotax.n15ins.2025` p. 28 |
| `hi.n15.l43` | Hawaii Taxable Income (`Line 43`) | `max(0, hi.n15.l41 - hi.n15.l42b)` | dollars | `hidotax.n15.2025` p. 3 Line 43; `hidotax.n15ins.2025` p. 28 |
| `hi.n15.l44a`, `hi.n15.l44` | Alt CG & Hawaii Tax (`Line 44`) | `compute_hi_tax_and_cg(status, hi.n15.l43, effective_hi_cg)` (`$50`-band Tax Table `< $100,000`, Tax Rate Schedules `>= $100,000`, `7.25%` Capital Gains Tax Worksheet) | dollars | `hileg.hrs235_51.2026`; `hidotax.n15ins.2025` pp. 28, 41 |
| `hi.n15.l50`, `l51`, `l52`, `l53` | Credits & Balance (`Lines 50–53`) | `l50 = $0` (`Unsupported` if `hi.refundable_credits_claimed`; `Error` if nonresident claims Schedule X `l46`/`l47`); `l51 = l44 - l50`; `l52 = hi.schcr.l33`; `l53 = l51 - l52` (`>= $0` in Tier 2 since `l50 = $0` and `l52 <= max(0, l51)`) | dollars | `hidotax.n15.2025` pp. 3–4 Lines 45–53; `hidotax.n15ins.2025` pp. 28–29 |
| `hi.n15.l54`..`l58`, `l59`, `l64a`, `l65` | Payments, Overpayment, Refund & Owed (`Lines 54–65`) | `l54 = sum_state_w2_withholding("HI") + sum_state_1099_withholding("HI")`; `l55..l57 = hi.estimated_payments` / `hi.prior_year_overpayment_applied` / `hi.extension_payments`; `l58 = l54 + l55 + l56 + l57`; `l59 = max(0, l58 - l53)`; `l64a = max(0, l59 - l61 - l63)` (`>= $1`); `l65 = max(0, l53 - l58)` | dollars | `hidotax.n15.2025` p. 4 Lines 54–65; `hidotax.n15ins.2025` pp. 29–31 |
| `hi.summary.*` | Summary adapters (`agi`, `taxable_income`, `total_tax`, `refund_or_owed`) | FY: routes to `hi.n11.l20`, `hi.n11.l26`, `max(0, hi.n11.l36)`, `hi.n11.l41 - hi.n11.l36`; PY/NR: routes to `hi.n15.l35_b`, `hi.n15.l43`, `max(0, hi.n15.l53)`, `hi.n15.l58 - hi.n15.l53` | dollars | `hidotax.n11.2025`; `hidotax.n15.2025` |

### 2. Other State and Foreign Tax Credit (`Schedule CR Part II Line 12` & Worksheet)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `hi.ostc.ws.l1`, `l2` | Taxable income & 7.25% LTCG (`Worksheet Lines 1–2`) | FY: `hi.n11.l26`, `hi.n11.l27a`; PY: `hi.n15.l43`, `hi.n15.l44a` (`$0` if NR) | dollars | `hidotax.n11ins.2025` p. 33; `hidotax.n15ins.2025` p. 41 Lines 1–2 |
| `hi.ostc.ws.l3`, `l4` | Out-of-state income & LTCG (`Worksheet Lines 3–4`) | `l3 = min(max(0, hi.ostc.qualifying_income), l1)` (`$0` if ineligible); `l4 = min(max(0, hi.ostc.qualifying_ltcg), l2, l3)` | dollars | `hidotax.n15ins.2025` p. 41 Lines 3–4 |
| `hi.ostc.ws.l5`..`l9` | Eligible out-of-state / foreign tax (`Worksheet Lines 5–9`) | State/D.C.: `l5 = max(0, hi.ostc.tax_paid)`, `l6 = l7 = l8 = $0`; Foreign/possession: `l5 = $0`, `l6 = max(0, hi.ostc.tax_paid)`, `l7 = max(0, hi.ostc.federal_ftc_allowed)`, `l8 = max(0, l6 - l7)`; `l9 = l5 + l8` (`$0` if ineligible) | dollars | `hidotax.n15ins.2025` p. 41 Lines 5–9; `hidotax.schcrins.2025` p. 4 |
| `hi.ostc.ws.l10`..`l12` | Hawaii-source taxable income (`Worksheet Lines 10–12`) | `l10 = max(0, l1 - l3)`; `l11 = max(0, l2 - l4)`; `l12 = max(0, l10 - l11)` | dollars | `hidotax.n15ins.2025` p. 41 Lines 10–12 |
| `hi.ostc.ws.l13`..`l17` | Hawaii incremental tax savings (`Worksheet Lines 13–17`) | `l13 = hi.n11.l27` (or `hi.n15.l44`); `l14 = compute_hi_regular_tax(status, l12)`; `l15 = round_dollars(l11 * 7.25%)`; `l16 = l14 + l15`; `l17 = max(0, l13 - l16)` | dollars | `hidotax.n15ins.2025` p. 41 Lines 13–17 |
| `hi.ostc.ws.l18`..`l20` | Allowable credit (`Worksheet Lines 18–20`) | `l18 = min(l9, l17)`; `l19 = max(0, hi.n11.l34)` (or `hi.n15.l51`); `l20 = min(l18, l19)` (no carryover) | dollars | `hidotax.n15ins.2025` p. 41 Lines 18–20 |
| `hi.schcr.l12`, `l33` | Schedule CR Part II Line 12 & Total Nonrefundable Credits | `hi.schcr.l12 = hi.ostc.ws.l20` -> `hi.schcr.l33` -> `hi.n11.l35` (FY) or `hi.n15.l52` (PY/NR) -> `hi.summary.total_tax` | dollars | `hidotax.schcr.2025` pp. 1, 3 Lines 12, 33 |

## Conditions and edge cases

1. **Form N-15 Line 37 Ratio Precision & Boundary Rules (`hidotax.n15.2025` p. 3; `hidotax.n15ins.2025` p. 22):**
   - `Form N-15 Line 37` expressly instructs: *"Compute to 3 decimal places and round to 2 decimal places"*, illustrated in `N-15 Ins p. 22` by `$60,000 / $90,000 = 0.666` rounded to **`0.67`** (`ROUND_HALF_UP` to 2 decimal places, `0.00`–`1.00`, capped at `1.00`; note that truncating the exact quotient to 3 decimal places and then applying `ROUND_HALF_UP` to 2 decimals is mathematically identical to direct `ROUND_HALF_UP` to 2 decimal places without double-rounding).
   - Boundary cases from `N-15 Ins p. 22`: (1) `Line 35 Col B <= 0` -> `0.00`; (2) `Line 35 Col A <= 0` and `Col B > 0` -> `1.00`; (3) `Col B > Col A > 0` -> `1.00`; (4) `Col A` omitted -> `0.00`.
   - Both `Line 40a` (TY2026 `$8,000 / $12,000 / $16,000` standard deduction, or dependent limit) and `Line 42a` (`$1,144` exemptions or Form N-172 disability exemption) are multiplied by `Line 37` and rounded to whole dollars (`ROUND_HALF_UP`).
2. **Schedule CR Part II Line 12 OSTC Eligibility & Foreign Tax Netting (`hidotax.schcrins.2025` pp. 3–4; `hidotax.n15ins.2025` p. 41):**
   - Notice `Schedule CR` **Part I** (Lines 1–11) lists refundable credits, whereas the OSTC sits in **Part II** (Nonrefundable Tax Credits) on **Line 12**.
   - **Nonresidents barred:** *"This credit may not be claimed by nonresidents, unless they are married and filing a joint resident or joint part-year resident return."* (`schcrins.2025` p. 3; `n15ins.2025` p. 41). A nonresident claiming `hi.other_state_credit_claimed = true` emits an `Error` diagnostic and `$0` credit.
   - **Part-Year Residents:** Eligible only for taxes paid on out-of-state income reported in `Form N-15 Column B` **while a Hawaii resident** (`schcrins.2025` p. 4(1); `n15ins.2025` p. 41 Line 5).
   - **No reciprocity & local-tax exclusion:** Hawaii has **no** interstate wage reciprocity agreements (`hidotax.n15ins.2025` contains zero reciprocity exemptions). City/local income taxes (`hi.ostc.is_local_tax = true`) and no-income-tax states emit `Error` and `$0` (`schcrins.2025` p. 4(9)). Foreign country and U.S. possession income taxes **are** eligible on `Worksheet Line 6`, reduced by the federal Foreign Tax Credit allowed (`Worksheet Line 7`), and disallowed if the foreign income was excluded federally (e.g., IRC § 911). Excess OSTC cannot be carried forward (`Worksheet Line 20`).
3. **Refundable Credit Restrictions on Form N-15 (`hidotax.n15ins.2025` pp. 28–29, 33–34):**
   - Nonresidents are explicitly barred from claiming `Form N-15 Line 46` (Schedule X Part I Low-Income Household Renters) and `Line 47` (Schedule X Part II Child and Dependent Care Expenses); part-year residents may claim Schedule X Part II care expenses only for the period of Hawaii residency and must enter Hawaii residency dates (`p. 8`) for the renters credit. All refundable credits (`Lines 45–49`, including `Form N-311` and `Schedule CR Part I` / Hawaii EITC `Form N-356`) remain gated by `hi.refundable_credits_claimed` (`Unsupported`; `Error` if a nonresident claims Schedule X `l46`/`l47`).
4. **Preserved Tier 1 Scope Gates & Mixed-Residency / Alien Guards:** All Tier 1 `hi.scope` checks (including Act 35 SLH 2026 `§ 224` tips, `§ 170(p)` non-itemizer charity, `§ 139K` scholarship addback, itemized deductions, and negative HI AGI / NOL) remain active, together with `hi.nr.joint_mixed_residency` (`Unsupported`) and `hi.n15.nonresident_alien` (`Unsupported`, since nonresident/dual-status aliens must itemize per `N-15 Ins pp. 9, 27`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `HRS § 235-2.4(a)(2)(F)` standard deduction `$8,000 / $16,000`, `$1,144` exemption, and `$50`-band Tax Table):

| Scenario | Inputs | Expected |
|---|---|---|
| **HI Nonresident (zero HI source)** | Single, `hi.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `hi.n15.l35_a = 100000`, `hi.n15.l35_b = 0`, `hi.n15.l37 = 0.00`, `hi.n15.l40b = 0`, `hi.n15.l42b = 0`, `hi.n15.l43 = 0`, `hi.n15.l44 = 0`, `hi.summary.total_tax = 0` |
| **HI Nonresident (mixed CA + HI W-2s)** | Single, `hi.residency = "nonresident"`, CA W-2 `$60,000` (`box15="CA"`), HI W-2 `$40,000` (`box15="HI"`, `$2,000` withheld) | `hi.n15.l35_a = 100000`, `hi.n15.l35_b = 40000`, `hi.n15.l37 = 0.40`, `hi.n15.l40b = 3200`, `hi.n15.l41 = 36800`, `hi.n15.l42b = 458` (`1144 * 0.40`), `hi.n15.l43 = 36342`, `hi.n15.l44 = 1699` (`$36,325` midpoint), `hi.summary.total_tax = 1699`, `hi.summary.refund_or_owed = 301` |
| **HI Part-Year Resident (`0.67` Ratio, MFJ + 2 Dep.)** | MFJ, 2 dependents, `hi.residency = "part_year_resident"`, HI W-2 `$60,000` (`box15="HI"`, `$2,500` withheld), out-of-state non-resident-period W-2 `$30,000` (`box15="WA"`) | `hi.n15.l35_a = 90000`, `hi.n15.l35_b = 60000`, `hi.n15.l37 = 0.67` (`60000/90000 = 0.666 -> 0.67`), `hi.n15.l40a = 16000`, `hi.n15.l40b = 10720`, `hi.n15.l42a = 4576`, `hi.n15.l42b = 3066`, `hi.n15.l43 = 46214`, `hi.n15.l44 = 1605` (`$46,225` midpoint), `hi.summary.total_tax = 1605`, `hi.summary.refund_or_owed = 895` |
| **HI Resident Schedule CR Line 12 OSTC (`CA`)** | Single, `hi.residency = "full_year_resident"`, HI W-2 `$60,000` + CA W-2 `$40,000` (`FAGI = $100,000`), `hi.other_state_credit_claimed = true`, `hi.ostc.other_state = "CA"`, `hi.ostc.qualifying_income = 40000`, `hi.ostc.tax_paid = 3500` | `hi.n11.l26 = 90856`, `hi.n11.l27 = 5798` (`$90,875` mid), `hi.ostc.ws.l10 = 50856`, `hi.ostc.ws.l14 = 2758` (`$50,875` mid), `hi.ostc.ws.l17 = 3040`, `hi.schcr.l12 = 3040`, `hi.n11.l35 = 3040`, `hi.summary.total_tax = 2758` |

## Verification log

- **2026-12-02 (Independent two-person review):**
  - Audited against cached official PDFs (`hidotax.n15.2025.pdf` pp. 1–4, `hidotax.n15ins.2025.pdf` pp. 5, 8–10, 12–13, 21–22, 27–29, 33–34, 38, 41, `hidotax.n11ins.2025.pdf` p. 33, `hidotax.schcr.2025.pdf` pp. 1–3, `hidotax.schcrins.2025.pdf` pp. 1–4), `crates/t4a-states-2026/src/hi.rs`, and `crates/t4a-states-2026/params/hi.toml`.
  - Confirmed `Form N-15 Line 37` decimal-box precision (3 decimal places rounded to 2 decimal places, e.g., `0.666 -> 0.67`, plus 4 boundary cases on `N-15 Ins p. 22`), `Schedule CR Part II Line 12` & `Other State and Foreign Tax Credit Worksheet` Lines 1–20 (including `7.25%` LTCG split, federal FTC netting on Lines 6–8, nonresident bar, and local-tax exclusion), and `Schedule X` Line 46/47 nonresident bar.
  - Corrected `hi.n15.hi_wages` default wording so `box16 - box1` is not double-counted on top of `sum_state_w2_wages("HI")`, clarified PY defaults for `hi_other_income` / `hi_capital_gain`, added `hi.n15.l54`–`l65` and `hi.summary.*` routing rows, and cross-checked all Tier 1 `hi.rs` node IDs and `hi.scope` gates (zero broken references or cycles).
  - Re-computed all 4 worked examples in Python `decimal.Decimal` (`ROUND_HALF_UP`) and confirmed exact dollar agreement.

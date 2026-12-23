# Colorado Tier 2: Form DR 0104PN (Part-Year / Nonresident) & Form DR 0104CR Part II (Credit for Tax Paid to Another State) — TY2026

| | |
|---|---|
| Form | `co.dr0104pn` (`Form DR 0104PN`), `co.dr0104cr` Part II (`Credit for Tax Paid to Another State`) on `Form DR 0104` |
| Sources | **2026 Primary:** `codor.dr0104ep.2026`, `codor.dr0004.2026`<br>**Baseline Structural Reference (pending 2026 Book 104 / DR 0104PN / DR 0104CR):** `codor.dr0104pn.2025`, `codor.dr0104cr.2025`, `codor.dr0104.2025`, `codor.dr0104ad.2025`, `codor.book104.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/co/resident.md`](resident.md): **Form DR 0104PN** (`Part-Year Resident` & `Nonresident` apportioned Colorado tax on `co.dr0104.l13` using 4-decimal-percent = 6-decimal-ratio `ROUND_HALF_UP` **uncapped** Modified CO AGI / Modified Federal AGI ratio) and **Form DR 0104CR Part II** (Full-Year Resident credit for income tax paid to another state on `co.dr0104.l17` using `ROUND_HALF_UP` `xxx.xxxx %` ratio capped at `100%`, blocking nonresidents and no-income-tax / local / foreign jurisdictions; Part-Year credit gated `Unsupported` when `co.other_state_credit_claimed = true` per form instructions). Preserves Tier 1 gates (`co.deduction_addback_2026_pending`, `co.qbi_addback_2026_pending`, `co.charitable_subtraction_2026_pending`, `co.dr0104.l14` AMT, `co.tabor_2026_pending`, `co.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `co.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `codor.dr0104pn.2025` Lines 1–2 |
| `co.dr0104pn.co_wages` | Money | Override for CO-sourced wages (`DR 0104PN Line 5` Col B). Defaults to `sum_state_w2_wages("CO")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("CO")` (or `us.f1040.l1z` if all-CO / no W-2 state codes present). | `codor.dr0104pn.2025` Lines 4–5 |
| `co.dr0104pn.co_other_income` | Money | Override for CO-sourced non-wage income included in federal AGI (`DR 0104PN` Lines 7, 9, 11, 13, 15, 17, 19 Col B, net of CO-sourced `Line 23` federal adjustments; defaults `$0` for NR; for PY includes resident-period non-wage income + NR CO-source non-wage income). | `codor.dr0104pn.2025` Lines 7–25 |
| `co.dr0104pn.co_additions` | Money | CO-sourced additions on `DR 0104PN Line 27` Col B (sourced from `DR 0104` lines 5–7 and 9 excluding charitable contribution adjustments, e.g. non-CO state/local bond interest while a CO resident; defaults `$0` unless provided) | `codor.dr0104pn.2025` Lines 26–27 |
| `co.dr0104pn.co_subtractions` | Money | Override for CO-allocated subtractions (`DR 0104PN Line 31` Col B: state tax refund / U.S. interest / pension subtractions only to the extent included in CO Col B income) | `codor.dr0104pn.2025` Line 31 |
| `co.other_state_credit_claimed` | Bool | Claiming Credit for Tax Paid to Another State (`DR 0104CR Part II`) | `codor.dr0104cr.2025` Lines 27–34 |
| `co.ostc.other_state` | Text | Other U.S. state USPS code (`"DC"` allowed; CO has no wage reciprocity agreements) | `codor.dr0104cr.2025` Line 27 |
| `co.ostc.qualifying_income` | Money | Modified Colorado AGI from sources in the other state (`DR 0104CR Line 29`) | `codor.dr0104cr.2025` Line 29 |
| `co.ostc.tax_paid` | Money | Income tax liability to the other state (`DR 0104CR Line 33`) | `codor.dr0104cr.2025` Line 33 |
| `co.ostc.is_local_or_foreign` | Bool | True if tax paid to a city, county, foreign country, or U.S. territory (`Error` & `$0` since DR 0104CR Part II covers U.S. states only) | `codor.dr0104cr.2025` Line 27 |
| `co.nr.joint_mixed_residency` | Bool | True when filing jointly and only one spouse is a Colorado resident/part-year/nonresident needing separate Line 1/2 allocation; emits `Unsupported` if true | `codor.dr0104pn.2025` Lines 1–2 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `co.dr0104pn.l32_fed` | Modified Federal Adjusted Gross Income | `round_dollars(fed_agi + (co.dr0104.l5 + co.dr0104.l6 + co.dr0104.l7 + co.dr0104.l9_excl_charitable) - (co.dr0104.l11 - co.dr0104ad.l12))` where `fed_agi` is `us.f1040.l11b` (fallback `us.f1040.l11a`) (`DR 0104PN` Line 24 + Line 26 [DR 0104 lines 5–7 and 9 excl. charitable adjustments] - Line 30 [DR 0104 line 11 excl. qualifying charitable contributions]) | dollars | `codor.dr0104pn.2025` Lines 24–32 |
| `co.dr0104pn.l33_co` | Modified Colorado Adjusted Gross Income | `round_dollars(co.dr0104pn.co_wages + co.dr0104pn.co_other_income + co.dr0104pn.co_additions - co.dr0104pn.co_subtractions)` (may be negative or zero) | dollars | `codor.dr0104pn.2025` Lines 29–33 |
| `co.dr0104pn.l34` | Colorado apportionment percentage | For PY/NR: `round_6(max(0, l33_co) / l32_fed)` displayed as `xxx.xxxx %` (`decimal_places = 6`, `ROUND_HALF_UP`, **uncapped** when `l33_co > l32_fed > 0`; if `l33_co > 0 && l32_fed <= 0`, `1.000000` / `Unsupported` negative Modified FAGI guard; if `l33_co <= 0`, `0.000000`). Full-year: `1.000000`. | 6 dec (`xxx.xxxx %`) | `codor.dr0104pn.2025` Line 34; `codor.dr0104cr.2025` Line 6 |
| `co.dr0104pn.l35` | Full-year Colorado tax before apportionment | `eval_co_tax(co.dr0104.l12)` (baseline Tax Table midpoint `<= $50,000`; `4.4%` direct `> $50,000`) | dollars | `codor.dr0104pn.2025` Line 35; `codor.dr0104ep.2026` |
| `co.dr0104pn.l36` | Apportioned Colorado tax | `round_dollars(co.dr0104pn.l35 * co.dr0104pn.l34)` (`$0` for full-year residents) | dollars | `codor.dr0104pn.2025` Line 36 |
| `co.dr0104.l13` | Colorado Tax | Full-year resident: `eval_co_tax(co.dr0104.l12)`. Part-year / Nonresident: `co.dr0104pn.l36`. | dollars | `codor.dr0104.2025` Line 13; `codor.dr0104pn.2025` Line 36 |
| `co.dr0104cr.l28` | Tax base for Part II OSTC | `co.dr0104.l13 + co.dr0104.l14` | dollars | `codor.dr0104cr.2025` Line 28 |
| `co.dr0104cr.l29` | Modified CO AGI from other state | Eligible `co.ostc.qualifying_income` capped at `co.dr0104cr.l30` (`$0` if ineligible) | dollars | `codor.dr0104cr.2025` Line 29 |
| `co.dr0104cr.l30` | Total modified CO AGI | `co.dr0104pn.l32_fed.non_negative()` (FAGI + CO additions `l5..l7, l9` excl. charitable - non-charitable CO subtractions) | dollars | `codor.dr0104cr.2025` Line 30 |
| `co.dr0104cr.l31` | Other-state income percentage | `clamp_unit(round_6(co.dr0104cr.l29 / co.dr0104cr.l30))` (`xxx.xxxx %`, capped at `100%`) | 6 dec (`xxx.xxxx %`) | `codor.dr0104cr.2025` p.1, Line 31 |
| `co.dr0104cr.l32` | CO tax limit for other state | `round_dollars(co.dr0104cr.l28 * co.dr0104cr.l31)` | dollars | `codor.dr0104cr.2025` Line 32 |
| `co.dr0104cr.l33` | Other state tax liability | `max(0, co.ostc.tax_paid)` (`$0` if ineligible) | dollars | `codor.dr0104cr.2025` Line 33 |
| `co.dr0104cr.l34` | Allowable Credit for Tax Paid to Another State | `min(co.dr0104cr.l32, co.dr0104cr.l33)` for Full-Year Residents (`$0` otherwise). Flows to `DR 0104CR Line 65` -> `co.dr0104.l17` (capped at `co.dr0104.l16`) -> `co.dr0104.l21` (`Net Income Tax`) -> `co.dr0104.l23`. | dollars | `codor.dr0104cr.2025` Lines 34, 65; `codor.dr0104.2025` Lines 17, 21 |

## Conditions and edge cases

1. **DR 0104PN Line 34 Percentage Precision & Uncapped Rule (`codor.dr0104pn.2025` Line 34; `codor.dr0104cr.2025` Line 1, Line 6):**
   - `DR 0104PN Line 34` displays percentages to four decimal places (`xxx.xxxx %`), equal to `6` decimal places on the fractional `Rate` (`0.400000` = `40.0000%`, `0.333333` = `33.3333%`).
   - Unlike `DR 0104CR Line 6` (COEITC) and `DR 0347 Line 13` (which explicitly instruct *"If the percentage exceeds 100%, use 100%"*), `DR 0104PN Line 34` itself is **uncapped** (`cap_at_one = false`) so that a nonresident with out-of-state losses reducing Modified FAGI (`l32_fed`) below Modified CO AGI (`l33_co`) properly pays tax on their Colorado-source income (`> 100%` of the reduced base tax).
   - Note on `DR 0104PN Line 32`: Modified FAGI equals Federal AGI + Colorado additions - Colorado non-charitable subtractions (`DR 0104` subtractions exclude charitable contributions). When `co.dr0104pn.l33_co > 0` and `co.dr0104pn.l32_fed <= 0`, emit `Unsupported` (`co.dr0104pn.negative_modified_agi`) rather than guessing.
2. **No Colorado Reciprocity & Nonresident / Part-Year OSTC Eligibility (`codor.dr0104cr.2025` p. 4):**
   - Colorado has no interstate wage reciprocity agreements (`is_wage_reciprocal("co", _) == false`).
   - Per `DR 0104CR Part II`: *"Colorado nonresidents do not qualify for this credit. Part-year residents generally do not qualify for this credit."*
     - Claiming `co.other_state_credit_claimed = true` as a **nonresident** emits an `Error` diagnostic and computes `$0`.
     - Claiming `co.other_state_credit_claimed = true` as a **part-year resident** emits `Unsupported` (`co.ostc.part_year_requires_dual_resident_verification`) since part-year residents qualify only under statutory dual-residency overlap exceptions.
     - Entering `co.ostc.is_local_or_foreign = true` or a no-income-tax state emits `Error` and computes `$0`.
3. **Preserved Tier 1 Scope Gates:** `co.tabor_2026_pending` (`Info`), `co.deduction_addback_2026_pending` (`Unsupported` above `$300,000` FAGI), `co.qbi_addback_2026_pending`, `co.charitable_subtraction_2026_pending`, `co.dr0104.l14` AMT, and `co.nr.joint_mixed_residency` remain active.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `4.4%` rate and Single `$16,100` federal standard deduction):

| Scenario | Inputs | Expected |
|---|---|---|
| **CO Nonresident (zero CO source)** | Single, `co.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `us.f1040.l15 = 83900`, `co.dr0104pn.l33_co = 0`, `co.dr0104pn.l34 = 0.000000`, `co.dr0104.l13 = 0`, `co.summary.total_tax = 0` |
| **CO Nonresident (mixed TX + CO W-2s)** | Single, `co.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), CO W-2 `$40,000` (`box15="CO"`, `$1,500` withheld) | `co.dr0104.l12 = 83900`, `co.dr0104pn.l35 = 3692`, `co.dr0104pn.l34 = 0.400000`, `co.dr0104.l13 = 1477`, `co.summary.total_tax = 1477`, `co.summary.refund_or_owed = 23` |
| **CO Part-Year Uncapped `> 100%` Ratio** | Single, `co.residency = "part_year_resident"`, CO W-2 `$60,000` (`box15="CO"`, `co_wages = 60000`), out-of-state Schedule C/E business loss `-$10,000` (`FAGI = $50,000`, `co_other_income = 0`) | `us.f1040.l15 = 33900` (`<= $50,000` midpoint `$33,850`), `co.dr0104pn.l35 = 1489`, `l32_fed = 50000`, `l33_co = 60000`, `l34 = 1.200000`, `co.dr0104.l13 = 1787`, `co.summary.total_tax = 1787` |
| **CO Resident DR 0104CR Part II (`NY`)** | Single, `co.residency = "full_year_resident"`, CO W-2 `$60,000` + NY W-2 `$40,000` (`FAGI = $100,000`), `co.other_state_credit_claimed = true`, `co.ostc.other_state = "NY"`, `co.ostc.qualifying_income = 40000`, `co.ostc.tax_paid = 2500` | `co.dr0104.l13 = 3692`, `co.dr0104cr.l31 = 0.400000`, `co.dr0104cr.l32 = 1477`, `co.dr0104cr.l34 = 1477`, `co.dr0104.l17 = 1477`, `co.summary.total_tax = 2215` |

## Verification log

- **2026-11-28 (independent two-person review):** Checked `research/cache/codor.dr0104pn.2025.pdf`, `codor.dr0104cr.2025.pdf`, `codor.dr0104.2025.pdf`, `codor.book104.2025.pdf`, `codor.dr0104ep.2026.pdf`, and `crates/t4a-states-2026/src/co.rs` / `params/co.toml`; recomputed all worked examples in Python `Decimal` (`ROUND_HALF_UP`). Confirmed `4.4%` TY2026 rate (`dr0104ep.2026` p. 3), Book 104 p. 35 `$1,489` table row at `$33,900`, `DR 0104PN Line 34` 4-decimal-percent (6-decimal ratio) uncapped rule, `DR 0104CR Part II` no-reciprocity & NR/PY exclusions. Corrections made: (1) fixed `co.dr0104pn.l32_fed` & `co.dr0104cr.l30` to start from Federal AGI (`us.f1040.l11b`/`l11a`) + `DR 0104` lines 5–7 and 9 excl. charitable (`Line 26`), minus `co.dr0104.l11 - co.dr0104ad.l12` (`Line 30`), rather than `co.dr0104.l10` (which starts from FTI and includes `l2..l4`) and nonexistent `co.dr0104.l11.charitable_non_itemizer`; (2) corrected `DR 0104PN` Col B line numbers in Inputs (`Line 5` wages, `Lines 7–25` / `Line 23` other income/adjustments, `Line 27` additions); (3) corrected `co.dr0104.l17` target flow to `co.dr0104.l21` -> `co.dr0104.l23` (not `l20`); (4) clarified Worked Example 3 `-$10,000` out-of-state loss as Schedule C/E business loss rather than un-offset capital loss (which would cap at `-$3,000` federally).

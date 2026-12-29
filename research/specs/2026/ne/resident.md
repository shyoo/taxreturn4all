# Form 1040N: Nebraska Resident Individual Income Tax Return — TY2026

**Status**: verified (independent review, 2026-11-26)

| | |
|---|---|
| Form | `f1040n` (supported by `sch1` Schedule I, `sch2` Schedule II, `sch3` Schedule III) |
| Sources | **2026 Primary:** `nedor.f1040n.2026`, `nedor.booklet.2026`, `nedor.schs.2026`, `nedor.taxcalc.2026`, `nedor.f1040nes.2026`, `nedor.ciren.2026`, `ne-leg.nrs77-2715.2026`, `ne-leg.nrs77-2715-03.2026`, `ne-leg.nrs77-2715-07.2026`, `ne-leg.nrs77-2716.2026`, `ne-leg.nrs77-2716-01.2026` |
| Author | Antigravity (Wave 3B Sources & Specs Author), 2026-11-26 |
| Verifier | Independent Wave 3B Specs Verifier, 2026-11-26; updated 2026-12-28 for published 2026 Form 1040N booklet — verified by independent TY2026 Spec Verifier, 2026-12-28 |
| Scope | Full-year Nebraska resident monetary core on 2026 Form 1040N (Tier 1): federal AGI starting point (`us.f1040.l11a`), indexed TY2026 Nebraska standard deduction (**`$8,850` Single/MFS; `$12,950` HoH; `$17,700` MFJ/QSS + age 65+/blind `$2,050` single/HoH or `$1,700` married/QSS**, dependent cap `min(us.std_deduction.total, chart)`) vs. Nebraska itemized deductions (`us.scha.l18 - us.scha.l5a` state/local income tax, taking `max(std, ne_itemized)`), **renumbered 2026 Schedule I** adjustments increasing AGI (`Lines 1–3` non-NE state/local bond interest -> `Line 15`) and decreasing AGI (`Line 16` state tax refund, `Lines 17–19` U.S. government obligations, `Line 34` 100% Social Security exemption -> `Line 49`), **TY2026 LB 754 reduced progressive brackets (`2.46% / 3.51% / 4.55%` top rate**, `Line 15`), **indexed `$176` Nebraska personal exemption credit (`Line 18`)**, `Line 35` Federal Tax Liability Worksheet cap (when net AGI additions `< $5,000`), refundable Nebraska Earned Income Credit (`10%` of federal EIC, `Line 44`), Nebraska W-2/1099 withholding (`Lines 36–37`), estimated payments (`Line 40`), use tax (`Line 59`, default `$0`), and **shifted Lines 54–65** balance due / overpayment / carryforward to 2027 / refund (`Lines 60–64`). **Explicitly unsupported (must emit `Unsupported` diagnostic):** partial-year or nonresident (`Schedule III`), credit for tax paid to another state (`Schedule II`, `Line 19`), `Line 16` other tax (`29.6%` of Form 4972 / Form 5329), Nebraska Child/Dependent Care Credits (`Lines 23, 42` / `Form 2441N`), Community College Property Tax Credit (`Form PTC`, `Line 45`), Adoption Tax Credit (`Line 52`), OBBBA qualified property / research adjustments (`Schedule I Lines 13–14, 47–48`) and other Schedule I items (`Lines 4–14, 18, 20–33, 35–48`), non-Tier-1 Form 1040N credits (`Lines 20–22, 24–33, 41, 43, 46–52`), K-1N / PTET (`Lines 38–39`), and Form 2210N penalty (`Line 57`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (matches federal) | `nedor.f1040n.2026` p.1 Line 1 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Age `>= 65` at end of 2026 (`dob < 1962-01-02`, `Line 2a`) | `nedor.f1040nes.2026` p.5 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Boolean | Blind boxes on `Line 2a` | `nedor.f1040n.2026` p.1 Line 2a |
| `us.taxpayer.can_be_claimed_as_dependent`, `us.spouse.can_be_claimed_as_dependent` | Boolean | `Line 2b` (disallows `$176` exemption on `4a`/`4b`; caps std. ded.) | `nedor.f1040n.2026` p.1 Lines 2b, 4a–4b; `ne-leg.nrs77-2716-01.2026` |
| `us.spouse.mfs_no_income_not_dependent` | Boolean | MFS spouse had no gross income & not dependent (allows MFS spouse `Line 2a` boxes) | `nedor.f1040nes.2026` p.5; `nedor.booklet.2025` p.13 |
| `us.dependents.ctc_count`, `us.dependents.odc_count` | Integer | Dependents (`Line 4c`, `N.R.S. § 77-2716.01(1)(b)`) | `ne-leg.nrs77-2716-01.2026` (1)(b) |
| `us.f1040.l6b`, `l11a`, `l16`, `l27a`, `us.std_deduction.total`, `us.eic.n_children` | Money / Int | Taxable SS (`Sch I Line 34`), FAGI (`Line 5`), fed reg tax (`Line 35` cap), Fed EIC & children (`Line 44`), fed std ded (`Line 6` cap) | `nedor.f1040n.2026` pp.1–2; `nedor.schs.2026` p.2 |
| `us.f1040.itemizes`, `us.scha.l5a`, `us.scha.sales_tax_election`, `us.scha.l18` | Bool / Money | Federal Schedule A (`2026` `Line 18` per `nedor.f1040n.2026` Line 7) and SALT subtraction (`Line 8`) | `nedor.f1040n.2026` p.1 Lines 7–9 |
| `us.sch1.l1`, `us.sch2.l2`, `us.sch2.l8` | Money | State refund (`Sch I Line 16`), AMT/retirement tax (`Line 35` cap / `Line 16`) | `nedor.schs.2026` p.2; `ne-leg.nrs77-2715.2026` |
| `us.w2.*.box15`/`.box17`, `us.1099-int.*.box3`, `us.1099-oid.*.box8`, `us.1099-*` | String / Money | NE withholding (`"NE"` on `Lines 36–37`), U.S. obligations interest/OID (`Sch I Line 17`) | `nedor.f1040n.2026` p.2; `nedor.schs.2026` p.2 |
| `ne.residency`, `ne.estimated_payments`, `ne.other_state_credit_claimed`, `ne.muni_interest_non_ne`, `ne.use_tax`, `ne.refund.apply_to_estimated_tax`, `ne.f4972_claimed`, `ne.sch1.other_additions`, `ne.sch1.other_subtractions`, `ne.f2441n_claimed`, `ne.fptc_claimed`, `ne.other_credits`, `ne.k1n_ptet_withholding`, `ne.underpayment_penalty`, `ne.unsupported.*` | Choice / Money / Bool | Residency gate (`Line 3`), 2026 est/ext (`Line 40`), Sch II (`Line 19`), non-NE muni interest (`Sch I Line 3`), use tax (`Line 59`, state 5.5% + local), 2027 carryforward (`Line 62`), and `ne.scope` out-of-scope triggers | `nedor.f1040n.2026` pp.1–3; `nedor.schs.2026` pp.1–3 |

## Lines

All dollar amounts on Form 1040N round to whole dollars (`ROUND_HALF_UP`):

### 2026 Nebraska Schedule I (`nedor.schs.2026` pp. 1–2 — Renumbered for TY2026!)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ne.sch1.l3` | Taxable non-NE state/local bond interest | `ne.muni_interest_non_ne` (`l1 - l2`) | whole dollars | `nedor.schs.2026` p.1 Lines 1–3 |
| `ne.sch1.l15` | Total adjustments increasing FAGI | `ne.sch1.l3` (`Lines 4–14 = $0` in Tier 1; non-zero emits `Unsupported`, incl. new OBBBA `l13–l14`) | whole dollars | `nedor.schs.2026` p.1 Lines 4–15 |
| `ne.sch1.l16` | State income tax refund deduction | `us.sch1.l1` (was `Line 14` in TY2025) | whole dollars | `nedor.schs.2026` p.2 Line 16 |
| `ne.sch1.l17`, `l19` | U.S. government obligations | `l17 = sum(1099-int.*.box3) + sum(1099-oid.*.box8)`; `l19 = l17` (`l18` RIC dividends `$0` unless supplied -> `Unsupported`) | whole dollars | `nedor.schs.2026` p.2 Lines 17–19 |
| `ne.sch1.l34` | Social Security included in FAGI | `us.f1040.l6b` (100% exempt, was `Line 31` in TY2025) | whole dollars | `nedor.schs.2026` p.2 Line 34 |
| `ne.sch1.l49` | Total adjustments decreasing FAGI | `l16 + l19 + l34` (`Lines 20–33, 35–48 = $0` in Tier 1; non-zero emits `Unsupported`) | whole dollars | `nedor.schs.2026` p.2 Lines 20–49 |

### 2026 Form 1040N Main Return (`nedor.f1040n.2026` pp. 1–3)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ne.f1040n.l2a.boxes` | Age 65+ / blind boxes | Count of (`tp 65+`, `tp blind`, and if `mfj` or `mfs` w/ `mfs_no_income_not_dependent`: `sp 65+`, `sp blind`) | integer | `nedor.f1040n.2026` p.1 Line 2a; `nedor.f1040nes.2026` p.5 |
| `ne.f1040n.l4a`..`l4` | Nebraska personal exemptions | `l4a = 0` if tp_dep else `1`; `l4b = 1` if `mfj && !sp_dep` else `0`; `l4c = ctc_count + odc_count`; `l4 = l4a + l4b + l4c` | integer | `nedor.f1040n.2026` p.1 Lines 4a–4 |
| `ne.f1040n.l5` | Federal AGI | `us.f1040.l11a` | whole dollars | `nedor.f1040n.2026` p.1 Line 5 |
| `ne.f1040n.l6` | Nebraska standard deduction | **`$8,850` (`single`/`mfs`), `$12,950` (`hoh`), `$17,700` (`mfj`/`qss`) + `$2,050` (`single`/`hoh`) or `$1,700` (`mfj`/`mfs`/`qss`) per Line 2a box**; if `l2b` dependent: `min(us.std_deduction.total, chart)` | whole dollars | `nedor.f1040n.2026` p.1 Line 6; `nedor.f1040nes.2026` pp.4–5; `ne-leg.nrs77-2716-01.2026` (3) |
| `ne.f1040n.l7`..`l10` | Itemized deductions & larger deduction | `l7 = us.scha.l18` if itemizes else `$0`; `l8 = us.scha.l5a` if itemizes & not sales tax else `$0`; `l9 = max(0, l7 - l8)`; `l10 = max(l6, l9)` | whole dollars | `nedor.f1040n.2026` p.1 Lines 7–10; `ne-leg.nrs77-2716-01.2026` (4) |
| `ne.f1040n.l11`..`l14` | Income before adj., Sch I, NE Taxable Income | `l11 = l5 - l10`, `l12 = sch1.l15`, `l13 = sch1.l49`, `l14 = max(0, l11 + l12 - l13)` | whole dollars | `nedor.f1040n.2026` p.1 Lines 11–14 |
| `ne.f1040n.l15` | Nebraska income tax | `round_dollars(eval_brackets(l14, brackets_2026[us.filing_status]))` (**`2.46% / 3.51% / 4.55%`**) | whole dollars | `nedor.taxcalc.2026` p.1; `ne-leg.nrs77-2715-03.2026` (2)(b)(ii),(c)(v) |
| `ne.f1040n.l16`, `l17` | Other tax & Total tax before credit | `l16 = $0` (`Unsupported` if Form 4972 or `us.sch2.l8 > 0`); `l17 = l15 + l16` | whole dollars | `nedor.f1040n.2026` p.1 Lines 16–17 |
| `ne.f1040n.l18` | NE personal exemption credit | **`ne.f1040n.l4 * $176`** | whole dollars | `nedor.f1040n.2026` p.2 Line 18; `nedor.f1040nes.2026` p.6 |
| `ne.f1040n.l19`..`l34` | Other credits & Total nonrefundable | `l19 = $0` (`Unsupported` if `ne.other_state_credit_claimed`); `l20..l33 = $0` (`Unsupported` if > 0); `l34 = l18` | whole dollars | `nedor.f1040n.2026` p.2 Lines 19–34 |
| `ne.f1040n.l35` | NE tax after nonrefundable credits | `raw = max(0, l17 - l34)`; if `l12 - l13 < $5,000`: `min(raw, us.f1040.l16 + us.sch2.l2 + us.sch2.l8)` else `raw` | whole dollars | `nedor.f1040n.2026` p.2 Line 35; `ne-leg.nrs77-2715.2026` (1) |
| `ne.f1040n.l36`, `l37`, `l40` | W-2 wh, 1099/W-2G wh, Estimated | `l36 = sum("NE" W-2)`, `l37 = sum("NE" 1099/W-2G)`, `l40 = ne.estimated_payments` | whole dollars | `nedor.f1040n.2026` p.2 Lines 36–37, 40 |
| `ne.f1040n.l44` | Nebraska earned income credit | `round_dollars(us.f1040.l27a * 10%)` (`Unsupported` if NOL addback applies) | whole dollars | `nedor.f1040n.2026` p.2 Line 44; `ne-leg.nrs77-2715-07.2026` (2)(e) |
| `ne.f1040n.l54`, `l56` | Total payments & Actual tax paid | `l54 = l36 + l37 + l40 + l44` (`l38..l39, l41..l43, l45..l53 = $0`); `l56 = l54` (`l55 = $0`) | whole dollars | `nedor.f1040n.2026` pp.2–3 Lines 54–56 |
| `ne.f1040n.l58`..`l64` | Total tax, Use tax, Due / Overpayment / Refund | `l58 = l35` (`l57 = $0`), `l59 = ne.use_tax`, `l60 = max(0, l58 + l59 - l56)`, `l61 = max(0, l56 - (l58 + l59))`, `l62 = min(l61, apply_to_2027)`, `l64 = max(0, l61 - l62)` (`< $2` not refunded) | whole dollars | `nedor.f1040n.2026` p.3 Lines 57–64; `ne-leg.nrs77-2715.2026` (5) |

## Conditions and edge cases

1. **TY2026 LB 754 Rate Reduction (`nedor.taxcalc.2026` p. 1; `nedor.f1040nes.2026` p. 6; `ne-leg.nrs77-2715-03.2026`):**
   - For TY2026, both Rate 3 and Rate 4 drop to **`4.55%`** (down from `5.01%` / `5.20%` in TY2025):
     - **Single & MFS**: `2.46%` `$0–$4,130`; `3.51%` `$4,130–$24,760` (`$101.60 + 3.51%`); `4.55%` above `$24,760` (`$825.71 + 4.55%`, printed at `$39,900` split as `$1,514.58 + 4.55%`).
     - **MFJ & QSS**: `2.46%` `$0–$8,250`; `3.51%` `$8,250–$49,530` (`$202.95 + 3.51%`); `4.55%` above `$49,530` (`$1,651.88 + 4.55%`, printed at `$79,800` split as `$3,029.16 + 4.55%`).
     - **HoH**: `2.46%` `$0–$7,700`; `3.51%` `$7,700–$39,620` (`$189.42 + 3.51%`); `4.55%` above `$39,620` (`$1,309.81 + 4.55%`, printed at `$59,160` split as `$2,198.88 + 4.55%`).
2. **TY2026 Standard Deduction & Exemption Credit (`nedor.f1040n.2026` p. 1–2; `nedor.f1040nes.2026` pp. 4–6):** Basic standard deduction indexed to **`$8,850` / `$12,950` / `$17,700`**, plus **`$2,050`** (single/HoH) or **`$1,700`** (MFJ/MFS/QSS) per age 65+/blind box. Personal exemption credit indexed to **`$176`** (up from `$171`).
3. **2026 Form 1040N & Schedule I Renumbering (`nedor.f1040n.2026`, `nedor.schs.2026`):**
   - `Form 1040N Line 7` references **Federal Schedule A Line 18** (`us.scha.l18`).
   - `Schedule I` Part A adds Food Bank (`Line 12`) and OBBBA property/R&E decoupling (`Lines 13–14`), shifting Total Increasing to **`Line 15`** (was 13); Part B adds OBBBA NE property/R&E (`Lines 47–48`), shifting State Refund to **`Line 16`**, U.S. Obligations to **`Lines 17–19`**, Social Security to **`Line 34`**, and Total Decreasing to **`Line 49`** (was 44).
   - `Form 1040N Page 2–3` adds `Line 52` Adoption Tax Credit (`10%`), shifting Total Payments & Refundable Credits from `Line 53` to **`Line 54`** through Direct Deposit **`Line 65`**.
4. **OBBBA Below-the-Line Isolation & Non-Bracket Cliffs (`nedor.f1040n.2026` p. 1 Line 5):** Form 1040N starts from Federal AGI (`Line 11a`); federal Schedule 1-A deductions (`Line 13b`) and `§ 170(p)` non-itemizer charity do not reduce `ne.f1040n.l5`. (`Line 35` Federal Tax Liability cap note: `N.R.S. § 77-2715(1)` and `nedor.booklet.2025` p. 17 compare `ne.f1040n.l35` against `us.f1040.l16 + us.sch2.l2 + us.sch2.l8` when net AGI adjustments `l12 - l13 < $5,000`, which creates a statutory non-bracket cliff at `$5,000` whenever federal tax before credits is lower than Nebraska tax after nonrefundable credits. Printed `nedor.taxcalc.2026` cumulative bases match exact `eval_brackets` within `±$0.003` with zero bracket cliffs — no `formal/z3/known_cliffs.toml` entry needed.)
5. **`$0`-Income Readiness & `ne.scope`:** Setting `ne.residency = "full_year_resident"` at `$0` income leaves `ne.f1040n.l15 = $0`, `ne.f1040n.l35 = $0` with zero `Error`/`Unsupported` diagnostics. `ne.scope` emits `Unsupported` on `ne.residency != "full_year_resident"`, `ne.other_state_credit_claimed`, `us.sch2.l8 > 0 || ne.f4972_claimed` (`ne.f1040n.l16`), `!us.sch1.l8a.is_zero() && us.f1040.l27a > 0` (`ne.f1040n.l44`), `ne.sch1.other_additions` (incl. OBBBA `l13–l14`), `ne.sch1.other_subtractions` (incl. OBBBA `l47–l48`), `ne.f2441n_claimed`, `ne.fptc_claimed`, `ne.other_credits` (incl. Line `52` Adoption Tax Credit), `ne.k1n_ptet_withholding`, `ne.underpayment_penalty`, or any active `ne.unsupported.*`.

## Worked examples (become tests)

| Scenario | Key Inputs | Expected (Python `Decimal` verified) |
|---|---|---|
| Single W-2 | Single, W-2 `$60,000` (`NE`, wh `$2,000`) | `l5 = $60,000`, `l6 = $8,850`, `l14 = $51,150`, `l15 = $2,026` (`$825.71 + $1,200.3225`), `l18 = $176`, `l35 = $1,850`, `l36 = $2,000`, `l61 = $150`, `l64 = $150` |
| MFJ + 2 Dependents + 10% EITC | MFJ, W-2 `$36,000` (`NE`, wh `$500`), 2 kids, `us.f1040.l27a = $6,100` | `l4 = 4`, `l5 = $36,000`, `l6 = $17,700`, `l14 = $18,300`, `l15 = $556`, `l18 = $704`, `l35 = $0`, `l44 = $610`, `l54 = $1,110`, `l64 = $1,110` |
| Single Senior + 100% SS Exempt | Single age 67, pension `$35,000` (`NE`, wh `$800`), bank int `$3,000`, SS `$20,000` (`l6b = $16,400`) | `l5 = $54,400`, `l6 = $10,900` (`$8,850 + $2,050`), `sch1.l34 = $16,400`, `l13 = $16,400`, `l14 = $27,100`, `l15 = $932`, `l18 = $176`, `l35 = $756`, `l61 = $44`, `l64 = $44` |
| Single Investor + Treasury + LTCG | Single, W-2 `$50,000` (`NE`, wh `$2,000`), bank int `$1,000`, U.S. Treasury `$4,000`, LTCG `$12,000` | `l5 = $67,000`, `l6 = $8,850`, `sch1.l17 = $4,000`, `l13 = $4,000`, `l14 = $54,150`, `l15 = $2,163`, `l18 = $176`, `l35 = $1,987`, `l61 = $13`, `l64 = $13` |

## Changes from prior year

- **LB 754 TY2026 Rate Reduction (`nedor.taxcalc.2026`):** Rate 3 (`5.01%`) and Rate 4 (`5.20%`) both drop to **`4.55%`** (`2.46% / 3.51% / 4.55%`), with indexed bracket thresholds (`$4,130 / $24,760` Single/MFS; `$8,250 / $49,530` MFJ/QSS; `$7,700 / $39,620` HoH).
- **Indexed Standard Deduction & Exemption Credit (`nedor.f1040n.2026`, `nedor.f1040nes.2026`):** Standard deduction increased to **`$8,850 / $12,950 / $17,700`** (`+$2,050 / +$1,700` age/blind); personal exemption credit increased from `$171` to **`$176`**.
- **2026 Form Renumbering (`nedor.f1040n.2026`, `nedor.schs.2026`):** Schedule A `Line 18` reference (`Line 7`), renumbered Schedule I (`Part A Line 15`, `Part B Line 49`), and Page 2–3 `+1` shift (`Line 54..65`) due to `Line 52` Adoption Tax Credit.

## Open questions

- `NE-DOR` has not yet published the separate `2026 Individual Income Tax Booklet` or `2026 Tax Tables` PDF; exact electronic Tax Calculation Schedule (`2026_tax_calculation_schedule.pdf`), `2026 Form 1040N`, `2026 Schedules I–III`, and `2026 Form 1040N-ES` already provide all TY2026 parameters. Verify `2026 Booklet` Line 35 Federal Tax Liability Worksheet instructions upon release.

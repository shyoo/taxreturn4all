# Delaware Form PIT-RES: Individual Resident Income Tax Return — TY2026

**Status**: verified (independent review, 2026-11-26)

| | |
|---|---|
| Form | `pitres` (and `pitrss`) |
| Sources | **2026 Primary:** `dedor.pitest_inst.2026`, `dedor.pit_faqs.2026`, `deleg.title30_c11_sc01.2026`, `deleg.title30_c11_sc02.2026`, `deleg.hb255.2026`<br>**Baseline Structural Reference (pending 2026 Form PIT-RES release):** `dedor.pitres.2025`, `dedor.ipitres.2025`, `dedor.taxtable.2025`, `dedor.pitrss.2025` |
| Author | Antigravity (Wave 3B Sources & Specs Author), 2026-11-26 |
| Verifier | Independent Wave 3B Specs Verifier, 2026-11-26 |
| Scope | Full-year Delaware resident core on Form PIT-RES (Tier 1): statutory rates, deductions, exemptions, and credits are fixed in Title 30 without CPI indexing (`deleg.title30_c11_sc01.2026`, `deleg.title30_c11_sc02.2026`) and confirmed for TY2026 by `dedor.pitest_inst.2026` (`PIT-EST`, Rev. 11/10/25). Includes federal AGI starting point (`us.f1040.l11b`, fallback `l11a`, `Line 1`), Section A non-DE municipal bond interest addition (`Line 2`), Section B subtractions (U.S. obligations interest `Line 5`, Pension/Eligible Retirement Exclusion `Line 6` up to `$12,500` per spouse age 60+ or military under 60 and `$2,000` under 60, taxable Social Security/RRB `Line 8a`, DE 529 `$1,000`/`$2,000` if FAGI `<$100k`/`<$200k` and ABLE `$5,000`/`$10,000` `Line 8b`, and Persons 60+/Disabled low-income exclusion `$2,000`/`$4,000` `Line 11`), independent Delaware Standard Deduction (`$3,250` Single/MFS/HOH/QSS; `$6,500` MFJ `Line 20`) plus Additional Standard Deduction (`$2,500` per age 65+ or blind condition `Line 21`), Tax Table (`< $60,000` in `$50` midpoint buckets) and Tax Rate Schedule (`>= $60,000`: `$2,943.50 + 6.60%` over `$60,000`; statutory `0%/2.2%..6.6%` brackets `Line 24`), Personal Credits (`$110` per exemption + `$110` per spouse age 60+ `Lines 27a–27b`), Child Care Credit (`50%` of federal Form 2441 credit capped at `$3,000` `Line 31`), Delaware EITC (`DE Schedule II`: `4.5%` Refundable option or `20%` Nonrefundable option `Line 34`), DE W-2/1099-R withholding (`Line 35`) and estimated payments (`Line 36`), and Balance Due / Overpayment / Net Refund (`Lines 41–47`). **Explicitly unsupported (must emit `Unsupported` diagnostic):** part-year/nonresident (`Form PIT-NON`), Status 4 Married Filing Combined Separate (`de.combined_separate_elected`), Delaware Itemized Deductions (`Form PIT-RSA`, `de.itemizes_deductions`), Other State Tax Credit (`DE Schedule I`, `Line 28`), Volunteer Firefighter Credit (`Line 29`), `Form PIT-CRS` / business credits (`Lines 30, 38`), S-Corp / `REW-EST` payments (`Lines 37, 39`), Special Funds (`DE Schedule III`, `Line 43`), `Form PIT-UND` penalties (`Line 45`), fiduciary/oil depletion/DE NOL adjustments (`Lines 3, 7`), **H.B. 255 OBBBA business depreciation decoupling (`IRC §§ 168(k), 168(n)` for post-2025 sole-prop/S-corp/partnership assets)**, and City of Wilmington 1.25% Earned Income Tax (`de.local_tax_applicable`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `de.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `dedor.ipitres.2025` p.2 baseline |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (`qss` maps to DE Status `1` Single/Widow(er)) | `dedor.pitest_inst.2026` p.2; `dedor.ipitres.2025` p.5 |
| `de.combined_separate_elected` | Boolean | Elects Status 4 Married Filing Combined Separate (default `false`) | `dedor.pitest_inst.2026` p.1; `dedor.ipitres.2025` p.5 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Claimed as dependent on another return (disallows `$110` Line 27a credit) | `dedor.ipitres.2025` p.8 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Age `>= 60` on `2026-12-31` (`dob <= 1966-12-31`) for Line 6 `$12,500`, Line 11, Line 27b `$110`; age `>= 65` on `2026-12-31` (`dob <= 1961-12-31`) for Line 21 `$2,500` | `dedor.pitest_inst.2026` p.2; `deleg.title30_c11_sc02.2026` |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Boolean | Blind status for Line 21 `$2,500` additional standard deduction | `dedor.pitest_inst.2026` p.2; `deleg.title30_c11_sc02.2026` § 1108 |
| `us.dependents.count` | Integer | Number of federal dependents (`Line 27a`, `$110` each) | `dedor.pitest_inst.2026` p.2; `deleg.title30_c11_sc02.2026` § 1110 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal AGI (`Line 1`, prefer `l11b`) | `deleg.title30_c11_sc02.2026` § 1105; `dedor.pitest_inst.2026` p.2 |
| `de.pitres.l2.non_de_muni_interest` | Money | Interest on non-Delaware state/local obligations (default `$0`) | `deleg.title30_c11_sc02.2026` § 1106(a)(1) |
| `us.1099-int.*.box3`, `us.1099-r.*`, `us.f1040.l6b` | Money / Struct | U.S. obligation interest (`Line 5`), pension/IRA distributions (`Line 6`, excluding Box 7 Code `"1"`), taxable Social Security (`Line 8a`) | `dedor.pitest_inst.2026` p.2; `dedor.pit_faqs.2026`; `deleg.title30_c11_sc02.2026` § 1106(b) |
| `de.taxpayer.military_pension`, `de.spouse.military_pension` | Boolean | Under-60 U.S. military pension qualifies for `$12,500` cap (default `false`) | `dedor.pitest_inst.2026` p.2; `deleg.title30_c11_sc02.2026` § 1106(b)(3)b |
| `de.pitres.l8b.de_529`, `de.pitres.l8b.able` | Money | DE 529 (`$1k`/`$2k` cap if FAGI `<$100k`/`<$200k`) & ABLE (`$5k`/`$10k` cap); default `$0` | `deleg.title30_c11_sc02.2026` § 1106(b)(10)–(11) |
| `de.itemizes_deductions`, `de.other_state_credit_claimed`, `de.local_tax_applicable` | Boolean | Scope guards for `Form PIT-RSA`, `DE Schedule I`, and City of Wilmington 1.25% Earned Income Tax | `deleg.title30_c11_sc02.2026` §§ 1109, 1111; `dedor.pitres.2025` |
| `us.f2441.l11`, `us.f1040.l27a` | Money | Federal Child Care Credit (`Line 31`) and Federal EITC (`Line 34`) | `deleg.title30_c11_sc02.2026` §§ 1114, 1117 |
| `us.w2.*.box15`/`.box17`, `us.1099-*`, `de.estimated_payments`, `de.pitres.l44.apply_to_estimated_tax` | String / Money | DE withholding (`"DE"`, excludes city wage tax), 2026 DE estimated payments, 2027 carryforward | `dedor.pitres.2025` baseline; `dedor.ipitres.2025` p.10 |
| `de.unsupported.*` | Any | Escape-hatch triggers plus out-of-scope line inputs (`de.pitres.l3.input`, `de.pitres.l7.input`, `de.unsupported.hb255_depreciation`, lump-sum Form 4972 `de.pitres.l25.input`, `l29.input`–`l30.input`, `l37.input`–`l39.input`) | `deleg.hb255.2026`; Engine Tier 1 boundary |

## Lines

All lines follow the baseline `Form PIT-RES` (`dedor.pitres.2025`) layout and enacted Title 30 rules (`deleg.title30_c11_sc01.2026`, `deleg.title30_c11_sc02.2026`):

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `de.pitres.l1` | Federal AGI | `round_dollars(us.f1040.l11b)` (fallback `l11a`) | dollars | `deleg.title30_c11_sc02.2026` § 1105 |
| `de.pitres.l2` | Non-DE state & muni interest | `round_dollars(de.pitres.l2.non_de_muni_interest)` | dollars | `deleg.title30_c11_sc02.2026` § 1106(a)(1) |
| `de.pitres.l3` | Fiduciary / oil depletion / H.B. 255 depreciation addback | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `deleg.hb255.2026`; `dedor.pitres.2025` Line 3 |
| `de.pitres.l4` | Total | `l1 + l2 + l3` | dollars | `dedor.pitres.2025` Line 4 |
| `de.pitres.l5` | Interest on U.S. obligations | `round_dollars(sum(1099-int.*.box3))` | dollars | `deleg.title30_c11_sc02.2026` § 1106(b)(1); `dedor.pitest_inst.2026` p.2 |
| `de.pitres.l6` | Pension / Retirement Exclusions | Per-spouse cap (`$12,500` if age `>= 60` on `2026-12-31` or military pension; `$2,000` non-military `< 60`); age `60+` includes pension + eligible retirement income (excl. U.S. int, SS, early Code `1`), joint investment income split 50/50 | dollars | `deleg.title30_c11_sc02.2026` § 1106(b)(3); `dedor.pitest_inst.2026` p.2; `dedor.pit_faqs.2026` |
| `de.pitres.l7` | DE refund, fiduciary, H.B. 255 subtraction | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `deleg.hb255.2026`; `dedor.pitres.2025` Line 7 |
| `de.pitres.l8a` | Taxable Social Security / RRB | `round_dollars(us.f1040.l6b)` | dollars | `dedor.pit_faqs.2026`; `deleg.title30_c11_sc02.2026` § 1106(b)(4) |
| `de.pitres.l8b` | DE 529 / ABLE contributions | `min(de_529, $1k if FAGI < $100k or $2k MFJ if FAGI < $200k; else $0) + min(able, $5k/$10k MFJ)` | dollars | `deleg.title30_c11_sc02.2026` § 1106(b)(10)–(11) |
| `de.pitres.l9`, `l10` | Total subtractions & balance | `l9 = l5 + l6 + l7 + l8a + l8b`; `l10 = l4 - l9` | dollars | `dedor.pitres.2025` Lines 9–10 |
| `de.pitres.l11` | Exclusion for Persons 60+ or Disabled | If age `>= 60` (both if `mfj`) AND earned `< $2,500` (`< $5,000` MFJ) AND `l10 <= $10,000` (`<= $20,000` MFJ): `$2,000` (`$4,000` MFJ); else `$0` | dollars | `deleg.title30_c11_sc02.2026` § 1106(b)(5); `dedor.pitest_inst.2026` p.2 |
| `de.pitres.l12` | Delaware Adjusted Gross Income | `l10 - l11` | dollars | `dedor.pitres.2025` Line 12 |
| `de.pitres.l20`, `l21`, `l22` | Standard Deduction & Additional Age 65+/Blind | `l20 = $3,250` (`single`/`mfs`/`hoh`/`qss`), `$6,500` (`mfj`); `l21 = (boxes_checked_65_or_blind) * $2,500` (`$0` if itemizing); `l22 = l20 + l21` (`Unsupported` if `de.itemizes_deductions`) | dollars | `deleg.title30_c11_sc02.2026` § 1108; `dedor.pitest_inst.2026` p.2 |
| `de.pitres.l23` | Taxable Income | `max(0, l12 - l22)` | dollars | `dedor.pitres.2025` Line 23 |
| `de.pitres.l24` | Tax Liability | If `l23 < $60,000`: DE Tax Table (`$50` buckets at midpoint `k + $25` under `0%/2.2%..5.55%` rounded); else `$2,943.50 + (l23 - $60,000) * 6.60%` rounded | dollars | `deleg.title30_c11_sc01.2026` § 1102(a)(14); `dedor.taxtable.2025` baseline |
| `de.pitres.l25`, `l26` | Lump-sum tax & Total tax | `l25 = $0` (`Unsupported` if > 0); `l26 = l24 + l25` | dollars | `dedor.pitres.2025` Lines 25–26 |
| `de.pitres.l27a`, `l27b` | Personal Credits & Age 60+ Credits | `l27a = $0` if dependent else `(1 + (1 if mfj) + us.dependents.count) * $110`; `l27b = count_60_plus * $110` | dollars | `deleg.title30_c11_sc02.2026` § 1110; `dedor.pitest_inst.2026` p.2 |
| `de.pitres.l28`..`l30` | Other state / Vol. Firefighter / PIT-CRS | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `dedor.pitres.2025` Lines 28–30 |
| `de.pitres.l31` | Child Care Credit (`Form 2441`) | `min($3,000, round_dollars(us.f2441.l11 * 50%))` | dollars | `deleg.title30_c11_sc02.2026` § 1114 |
| `de.pitres.l32`, `l33` | Total Nonrefundable Credits & Balance | `l32 = min(l26, l27a + l27b + sum(l28..l31))`; `l33 = max(0, l26 - l32)` | dollars | `dedor.pitres.2025` Lines 32–33 |
| `de.pitres.l34` | Delaware EITC (`DE Schedule II`) | Let `ref = round_dollars(us.f1040.l27a * 4.5%)`, `nonref = round_dollars(us.f1040.l27a * 20%)`; if `ref >= l33`: `ref` (refundable); else `min(l33, nonref)` (nonrefundable) | dollars | `deleg.title30_c11_sc02.2026` § 1117; `dedor.pitrss.2025` baseline |
| `de.pitres.l35`..`l40` | Withholding, Estimated, Total Payments | `l35 = sum("DE" wh)`, `l36 = de.estimated_payments`, `l37..l39 = $0` (`Unsupported` if > 0), `l40 = l35 + l36` | dollars | `dedor.pitres.2025` Lines 35–40 |
| `de.pitres.l41`..`l47` | Balance Due / Overpayment / Net Refund | `l41 = max(0, l33 - (l34 + l40))`, `l42 = max(0, (l34 + l40) - l33)`, `l44 = min(l42, apply_to_estimated_tax)`, `l46 = l41`, `l47 = max(0, l42 - l44)` | dollars | `dedor.pitres.2025` Lines 41–47 |

## Conditions and edge cases

1. **No Statutory Inflation Indexing & Non-Bracket Cliffs (`deleg.title30_c11_sc01.2026`, `deleg.title30_c11_sc02.2026`, `dedor.pitest_inst.2026` p. 2):** All Delaware individual income tax brackets (`0% / 2.2% / 3.9% / 4.8% / 5.2% / 5.55% / 6.60%`), standard deductions (`$3,250/$6,500 + $2,500`), personal credits (`$110`), pension exclusions (`$2,000/$12,500`; note the `§ 1106(b)(3)c./f.4` 3-year/5-year domicile requirement takes effect Jan. 1, 2027 and does *not* apply in TY2026), and EITC percentages (`4.5%` refundable / `20%` nonrefundable) are fixed in Title 30 and unindexed. Note that `dedor.pitest_inst.2026` p. 2 prints `$2,943.00` (rounded worksheet base) for `>$60,000` estimated tax, whereas exact `30 Del. C. § 1102(a)(14)` bracket evaluation yields `$2,943.50` (`$66 + $195 + $480 + $260 + $1,942.50 = $2,943.50`, matching `dedor.taxtable.2025` p. 3); the `< $60,000` `$50`-bucket Tax Table -> `$60,000+` Tax Rate Schedule transition steps continuously `+$2` (`$2,942 -> $2,944` at `$59,999 -> $60,000`). Statutory `$0` cliffs exist on Line 11 Persons 60+/Disabled exclusion (`$2,000/$4,000` drops to `$0` if earned income `>= $2,500/$5,000` or `l10 > $10,000/$20,000`) and Line 8b DE 529 deduction (`FAGI < $100,000 / $200,000`), while `[tax_brackets]` itself has no cliff (no `formal/z3/known_cliffs.toml` entry needed).
2. **H.B. 255 OBBBA Decoupling (`deleg.hb255.2026`):** Effective Jan. 1, 2026, H.B. 255 decouples Delaware from federal OBBBA (`P.L. 119-21`) full expensing (`IRC § 168(k)`) and qualified production property depreciation (`IRC § 168(n)`) for individuals with sole-proprietorship, S-corporation, or partnership assets placed in service after Dec. 31, 2025 (`30 Del. C. § 1106(d)`). Tier 1 guards this via `de.pitres.l3.input`, `de.pitres.l7.input`, and `de.unsupported.hb255_depreciation` (emitting `Unsupported` on `de.pitres.l3`, `de.pitres.l7`, and `de.scope`). Meanwhile, federal below-the-line OBBBA deductions (`Schedule 1-A` `Line 13b` and `§ 170(p)` non-itemizer charity) are below FAGI (`Form 1040 Line 11b`) and do not affect Delaware AGI (`Line 1`); only `Form PIT-RSA` itemized charity (`§ 170`) would interact if itemizing (out of Tier 1 scope).
3. **`$0`-Income Readiness & `de.scope`:** Defaulting optional flags (`false`) and money (`$0`) produces `de.pitres.l26 = $0` at `$0` income with zero `Error`/`Unsupported` diagnostics. `de.scope` emits `Unsupported` on `de.residency != "full_year_resident"`, `de.combined_separate_elected == true`, `de.itemizes_deductions == true`, `de.other_state_credit_claimed == true`, `de.local_tax_applicable == true` (Wilmington 1.25% Earned Income Tax), non-zero `de.pitres.l3.input`/`l7.input`/`l25.input`/`l29.input`–`l30.input`/`l37.input`–`l39.input`, or any active `de.unsupported.*` trigger (including `de.unsupported.hb255_depreciation`).

## Worked examples (become tests)

| Scenario | Key Inputs | Expected (Python `Decimal` verified) |
|---|---|---|
| Single W-2 | Single age 35, W-2 `$75,000` (`DE`, wh `$3,000`) | `l1 = $75,000`, `l12 = $75,000`, `l20 = $3,250`, `l23 = $71,750`, `l24 = $3,719` (`$2,943.50 + 11750 * 0.066`), `l27a = $110`, `l33 = $3,609`, `l41 = $609` |
| MFJ + 2 Dependents | MFJ, W-2 `$120,000` (`DE`, wh `$5,500`), 2 dependents | `l12 = $120,000`, `l20 = $6,500`, `l23 = $113,500`, `l24 = $6,475` (`$2,943.50 + 53500 * 0.066 = $6,474.50 -> $6,475`), `l27a = $440`, `l33 = $6,035`, `l41 = $535` |
| MFJ Seniors (65+) + Pension Exclusion | MFJ both age 67, Primary pension `$40,000`, Spouse pension `$10,000`, joint bank interest `$4,000` (`$2,000` each) | Primary elig = `$42,000 -> $12,500`, Spouse elig = `$12,000 -> $12,000`, `l6 = $24,500`, `l12 = $29,500`, `l20 = $6,500`, `l21 = $5,000` (`2 * $2,500`), `l23 = $18,000`, `l24 = $646` (Tax Table `$18,000–$18,050` midpoint `$18,025`), `l27a = $220`, `l27b = $220`, `l33 = $206` |

## Changes from prior year

- **H.B. 255 OBBBA Depreciation Decoupling (`deleg.hb255.2026`):** Signed Nov. 19, 2025, effective Jan. 1, 2026; decouples Delaware PIT from OBBBA `§ 168(k)` and `§ 168(n)` accelerated business property deductions (guarded as `Unsupported` in Tier 1).
- All individual rates, brackets, standard deductions, credits, and EITC formulas remain unchanged for TY2026 (`dedor.pitest_inst.2026`, `deleg.title30_c11_sc01.2026`, `deleg.title30_c11_sc02.2026`).

## Open questions

- Final TY2026 `Form PIT-RES` / `PIT-RES Instructions` PDFs have not yet been posted by `DE-DOR`; update `de-2026.toml` if line numbering or `PIT-RSA` OBBBA itemized conformity adjustments change upon release.

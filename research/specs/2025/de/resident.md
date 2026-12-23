# Delaware Form PIT-RES: Individual Resident Income Tax Return — TY2025

| | |
|---|---|
| Form | `pitres` (and `pitrss`) |
| Sources | `dedor.pitres.2025`, `dedor.ipitres.2025`, `dedor.taxtable.2025`, `dedor.pitrss.2025`, `dedor.pitrsa.2025`, `dedor.pitcrs.2025`, `deleg.title30_c11_sc02.2025` |
| Author | Worker W4a-A, 2026-11-21 |
| Verifier | Antigravity (`subagent-W4a-Stage-B-AL-AR-DE-Verifier`), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `dedor.pitres.2025`, `dedor.ipitres.2025`, `dedor.taxtable.2025` (1,162/1,162 rows + `$60k+` schedule verified), `dedor.pitrss.2025`, `dedor.pitrsa.2025`, `dedor.pitcrs.2025`, `deleg.title30_c11_sc02.2025`, `crates/t4a-states-2025/params/de.toml`, Z3 `[tax_brackets]`, W-2 monotonicity (`$0..$1M`), conformance readiness (`Check 3` & `Check 8`), and all 6 `de` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Partially supported (Tier 1 full-year resident core): Federal AGI starting point (`us.f1040.l11b`, `Line 1`), Section A non-Delaware municipal bond interest addition (`Line 2`), Section B subtractions (U.S. obligations interest `Line 5`, Pension/Eligible Retirement Exclusion `Line 6` up to `$12,500` per spouse age 60+ or military under 60 and `$2,000` under 60, taxable Social Security / Railroad Retirement `Line 8a`, DE 529 up to `$1,000`/`$2,000` subject to `<$100k`/`<$200k` AGI cap and ABLE up to `$5,000`/`$10,000` `Line 8b`, and Persons 60+/Disabled low-income exclusion `$2,000`/`$4,000` `Line 11`), independent Delaware Standard Deduction (`$3,250` Single/MFS/HOH/QSS; `$6,500` MFJ `Line 20`) plus Additional Standard Deduction (`$2,500` per age 65+ or blind condition `Line 21`), Tax Table (`< $60,000` in `$50` buckets) and Tax Rate Schedule (`>= $60,000`: `$2,943.50 + 6.60%` over `$60,000`; `2.2%..6.6%` statutory brackets `Line 24`), Personal Credits (`$110` per exemption + `$110` per spouse age 60+ `Lines 27a–27b`), Child Care Credit (`50%` of federal Form 2441 credit capped at `$3,000` `Line 31`), Delaware EITC (`DE Schedule II`: `4.5%` Refundable option or `20%` Nonrefundable option `Line 34`), DE W-2/1099-R withholding (`Line 35`) and estimated payments (`Line 36`), and Balance Due / Overpayment / Net Refund (`Lines 41–47`). Unsupported (must emit `Unsupported` diagnostic): part-year/nonresident (`Form PIT-NON`), Filing Status 4 Married Filing Combined Separate (`Column A`/`B`), Delaware Itemized Deductions (`Form PIT-RSA`, `Lines 13–19`, `20b`), Other State Tax Credit (`DE Schedule I`, `Line 28`), Volunteer Firefighter Credit (`Line 29`), `Form PIT-CRS` / refundable business credits (`Lines 30, 38`), S-Corp / `REW-EST` payments (`Lines 37, 39`), Special Funds contributions (`DE Schedule III`, `Line 43`), `Form PIT-UND` penalties (`Line 45`), fiduciary/oil depletion/DE NOL adjustments (`Lines 3, 7`), and City of Wilmington 1.25% Earned Income Tax (`de.local_tax_applicable`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `de.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `dedor.pitres.2025` p.1; `dedor.ipitres.2025` p.2 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (note: `qss` maps to DE Status `1` Single/Widow(er)) | `dedor.pitres.2025` p.1; `dedor.ipitres.2025` p.5 |
| `de.combined_separate_elected` | Boolean | Elects Status 4 Married Filing Combined Separate on PIT-RES (default `false`) | `dedor.pitres.2025` p.1; `dedor.ipitres.2025` p.5 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Taxpayer claimed as a dependent on another return (disallows `$110` personal credit on `Line 27a`) | `dedor.pitres.2025` p.1; `dedor.ipitres.2025` p.8 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Date of birth (age 60+ on Dec 31, 2025 for Line 6 `$12,500`, Line 11, and Line 27b `$110`; age 65+ on Dec 31, 2025 for Line 21 `$2,500`) | `dedor.ipitres.2025` pp.6–9 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Boolean | Blind status for Line 21 `$2,500` additional standard deduction | `dedor.pitres.2025` p.2 Line 21; `dedor.ipitres.2025` p.8 |
| `us.dependents.count` | Integer | Number of dependents listed on federal return (`Line 27a`, `$110` each) | `dedor.ipitres.2025` p.8 Line 27a |
| `us.f1040.l11b` | Derived federal node | Federal Adjusted Gross Income (`Line 1`; fallback `us.f1040.l11a`) | `dedor.pitres.2025` p.1 Line 1; `dedor.ipitres.2025` p.5 |
| `de.pitres.l2.non_de_muni_interest` | Money | Interest on state/local obligations other than Delaware (default `$0`) | `dedor.pitres.2025` p.1 Line 2; `dedor.ipitres.2025` p.5 |
| `us.1099-int.*.box3` | Money | Interest on U.S. obligations exempt from Delaware tax (`Line 5`) | `dedor.pitres.2025` p.1 Line 5; `dedor.ipitres.2025` p.5 |
| `us.1099-r.*` | Document | Pension/IRA distributions (Box 2a, Box 7 early code `"1"` excluded, state `"DE"` withholding `Line 35`) | `dedor.ipitres.2025` p.6 Line 6 |
| `de.taxpayer.military_pension` / `de.spouse.military_pension` | Boolean | Under-60 U.S. military pension qualifies for `$12,500` cap instead of `$2,000` (default `false`) | `dedor.pitres.2025` p.1 Line 6; `dedor.ipitres.2025` p.6 |
| `us.f1040.l6b` | Derived federal node | Taxable Social Security benefits (`Line 8a`) | `dedor.pitres.2025` p.1 Line 8a; `dedor.ipitres.2025` p.7 |
| `de.pitres.l8b.de_529` / `de.pitres.l8b.able` | Money | Contributions to DE 529 (`$1k`/`$2k` cap if FAGI `< $100k`/`<$200k`) & ABLE (`$5k`/`$10k` cap); default `$0` | `dedor.ipitres.2025` p.7 Line 8b |
| `de.itemizes_deductions` | Boolean | Elects Delaware Itemized Deductions (`Form PIT-RSA`, independent of federal; default `false`) | `dedor.pitres.2025` p.2 Line 20b; `dedor.ipitres.2025` p.8 |
| `us.f2441.l11` / `us.f1040.l27a` | Derived federal nodes | Federal Child Care Credit (for `Line 31`: `50%` capped at `$3,000`) and Federal EITC (for `DE Schedule II` / `Line 34`) | `dedor.ipitres.2025` pp.9–10, 14 |
| `us.w2.*.box15` / `box17` | String / Money | State code `"DE"` and Delaware income tax withheld (`Line 35`; excludes city wage tax) | `dedor.ipitres.2025` p.10 Line 35 |
| `de.estimated_payments` | Money | 2025 DE estimated tax + extension (`Form PIT-EST`) payments (`Line 36`; default `$0`) | `dedor.ipitres.2025` p.10 Line 36 |
| `de.other_state_credit_claimed` | Boolean | Claiming `DE Schedule I` credit for income tax paid to another state (default `false`) | `dedor.ipitres.2025` p.9 Line 28 |
| `de.local_tax_applicable` | Boolean | Subject to City of Wilmington 1.25% Earned Income Tax (separate municipal return; default `false`) | `dedor.ipitres.2025` p.10 Line 35; Wilmington Code § 44-101 |

## Lines

### Form PIT-RES Page 1 — Additions, Subtractions & Delaware AGI (Column B)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `de.pitres.l1` | Federal AGI from Form 1040 | `round_dollars(us.f1040.l11b)` (fallback `us.f1040.l11a`) | dollars | `dedor.pitres.2025` p.1 Line 1; `dedor.ipitres.2025` p.5 |
| `de.pitres.l2` | Interest on state & local obligations other than DE | `round_dollars(de.pitres.l2.non_de_muni_interest)` | dollars | `dedor.pitres.2025` p.1 Line 2; `dedor.ipitres.2025` p.5 |
| `de.pitres.l3` | Fiduciary adjustment, oil depletion | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `dedor.pitres.2025` p.1 Line 3 |
| `de.pitres.l4` | Total | `l1 + l2 + l3` | dollars | `dedor.pitres.2025` p.1 Line 4 |
| `de.pitres.l5` | Interest received on U.S. obligations | `round_dollars(sum(1099-int.*.box3))` | dollars | `dedor.pitres.2025` p.1 Line 5; `dedor.ipitres.2025` p.5 |
| `de.pitres.l6` | Pension / Retirement Exclusions | Per-spouse cap (`$12,500` if age >= 60 on 12/31/2025 or military pension; `$2,000` non-military under 60). Age >= 60 includes pension + eligible retirement income (interest excl. U.S. obligations, dividends, net capital gains, net rental income, qualified IRA/401(k)/457 excluding early Code `1`); joint investment income split 50/50 | dollars | `dedor.pitres.2025` p.1 Line 6; `dedor.ipitres.2025` p.6 |
| `de.pitres.l7` | DE tax refund, fiduciary, WOTC, DE NOL | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `dedor.pitres.2025` p.1 Line 7; `dedor.ipitres.2025` pp.6–7 |
| `de.pitres.l8a` | Taxable Social Security / RR / Higher Ed / Lump Sum | `round_dollars(us.f1040.l6b)` | dollars | `dedor.pitres.2025` p.1 Line 8a; `dedor.ipitres.2025` p.7 |
| `de.pitres.l8b` | DE 529 / ABLE contributions | `min(de_529, $1k if FAGI < $100k or $2k MFJ if FAGI < $200k; else $0) + min(able, $5k/$10k MFJ)` | dollars | `dedor.pitres.2025` p.1 Line 8b; `dedor.ipitres.2025` p.7 |
| `de.pitres.l9` | Total Subtractions | `l5 + l6 + l7 + l8a + l8b` | dollars | `dedor.pitres.2025` p.1 Line 9 |
| `de.pitres.l10` | Balance | `l4 - l9` | dollars | `dedor.pitres.2025` p.1 Line 10 |
| `de.pitres.l11` | Exclusion for Persons 60+ or Disabled | If age >= 60 (both spouses if MFJ) AND earned income `< $2,500` (`< $5,000` MFJ) AND `l10 <= $10,000` (`<= $20,000` MFJ): `$2,000` (`$4,000` MFJ); else `$0` | dollars | `dedor.pitres.2025` p.1 Line 11; `dedor.ipitres.2025` p.7 |
| `de.pitres.l12` | DELAWARE ADJUSTED GROSS INCOME | `l10 - l11` | dollars | `dedor.pitres.2025` p.1 Line 12 |
| `de.pitres.l13..l19` | Section C Itemized Deductions (`PIT-RSA`) | `$0` when taking Standard Deduction (`Unsupported` if `de.itemizes_deductions == true`) | dollars | `dedor.pitres.2025` p.1 Lines 13–19; `dedor.ipitres.2025` pp.7–8 |

### Form PIT-RES Pages 2–3 — Deductions, Tax, Credits, Payments & Refund/Due

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `de.pitres.l20` | Standard Deduction (or Itemized) | `$3,250` (`single`, `mfs`, `hoh`, `qss`); `$6,500` (`mfj`) (`Line 20a`) | dollars | `dedor.pitres.2025` p.2 Line 20; `dedor.ipitres.2025` p.8 |
| `de.pitres.l21` | Additional Standard Deductions | `(boxes_checked) * $2,500`: taxpayer 65+ (1), taxpayer blind (1), plus spouse 65+ (1) and spouse blind (1) if `mfj` (`$0` if itemizing) | dollars | `dedor.pitres.2025` p.2 Line 21; `dedor.ipitres.2025` p.8 |
| `de.pitres.l22` | TOTAL DEDUCTIONS | `l20 + l21` | dollars | `dedor.pitres.2025` p.2 Line 22 |
| `de.pitres.l23` | TAXABLE INCOME | `max(0, l12 - l22)` | dollars | `dedor.pitres.2025` p.2 Line 23 |
| `de.pitres.l24` | TAX LIABILITY FROM TAX TABLE / SCHEDULE | If `l23 < 60000`: DE Tax Table (`$50` buckets evaluated at midpoint `k + $25` under `2.2%..5.55%` brackets, rounded to whole dollars); else `$2,943.50 + (l23 - 60000) * 6.60%` rounded to whole dollars | dollars | `dedor.pitres.2025` p.2 Line 24; `dedor.taxtable.2025` pp.1–3 |
| `de.pitres.l25` | Tax on Lump Sum Distribution (`PIT-STC`) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `dedor.pitres.2025` p.2 Line 25 |
| `de.pitres.l26` | TOTAL TAX | `l24 + l25` | dollars | `dedor.pitres.2025` p.2 Line 26 |
| `de.pitres.l27a` | Personal Credits | If `us.taxpayer.can_be_claimed_as_dependent`: `$0`; else `(1 + (1 if mfj else 0) + us.dependents.count) * $110` | dollars | `dedor.pitres.2025` p.2 Line 27a; `dedor.ipitres.2025` p.8 |
| `de.pitres.l27b` | Additional Personal Credits (age 60+) | `(1 if tp_age >= 60 else 0 + (1 if mfj and sp_age >= 60 else 0)) * $110` | dollars | `dedor.pitres.2025` p.2 Line 27b; `dedor.ipitres.2025` p.9 |
| `de.pitres.l28..l30` | Other State (`Sch I`), Vol. Firefighter, `PIT-CRS` | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `dedor.pitres.2025` p.2 Lines 28–30 |
| `de.pitres.l31` | Child Care Credit (`Form 2441`) | `min(3000, round_dollars(us.f2441.l11 * 50%))` | dollars | `dedor.pitres.2025` p.2 Line 31; `dedor.ipitres.2025` pp.9–10 |
| `de.pitres.l32` | TOTAL NON-REFUNDABLE CREDITS | `min(l26, l27a + l27b + l28 + l29 + l30 + l31)` | dollars | `dedor.pitres.2025` p.2 Line 32; `dedor.ipitres.2025` p.10 |
| `de.pitres.l33` | BALANCE | `max(0, l26 - l32)` | dollars | `dedor.pitres.2025` p.2 Line 33 |
| `de.pitres.l34` | Earned Income Tax Credit (`DE Schedule II`) | From `DE Schedule II` (`PIT-RSS` Lines 12–17): let `ref = round_dollars(us.f1040.l27a * 4.5%)`, `nonref = round_dollars(us.f1040.l27a * 20%)`; if `ref >= l33`: `ref` (Refundable); else `min(l33, nonref)` (Non-Refundable) | dollars | `dedor.pitres.2025` p.2 Line 34; `dedor.pitrss.2025` p.1; `dedor.ipitres.2025` pp.10, 14 |
| `de.pitres.l35` | Delaware Tax Withheld | `round_dollars(sum_state_w2_withholding("DE") + sum_state_1099_withholding("DE"))` (excludes city wage tax) | dollars | `dedor.pitres.2025` p.2 Line 35; `dedor.ipitres.2025` p.10 |
| `de.pitres.l36` | Estimated tax paid & extension payments | `round_dollars(de.estimated_payments)` | dollars | `dedor.pitres.2025` p.2 Line 36 |
| `de.pitres.l37..l39` | S-Corp, Refundable Business, `REW-EST` payments | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `dedor.pitres.2025` p.2 Lines 37–39 |
| `de.pitres.l40` | TOTAL REFUNDABLE CREDITS (payments) | `l35 + l36 + l37 + l38 + l39` | dollars | `dedor.pitres.2025` p.2 Line 40 |
| `de.pitres.l41` | BALANCE DUE | `max(0, l33 - (l34 + l40))` | dollars | `dedor.pitres.2025` p.3 Line 41 |
| `de.pitres.l42` | OVERPAYMENT | `max(0, (l34 + l40) - l33)` | dollars | `dedor.pitres.2025` p.3 Line 42 |
| `de.pitres.l43..l45` | Special Funds (`Sch III`), 2026 Est., Penalties | `l43 = 0`, `l45 = 0` in Tier 1; `l44 = min(l42, round_dollars(de.pitres.l44.apply_to_estimated_tax))` | dollars | `dedor.pitres.2025` p.3 Lines 43–45 |
| `de.pitres.l46` | NET BALANCE DUE | `l41 + l43 + l45` | dollars | `dedor.pitres.2025` p.3 Line 46 |
| `de.pitres.l47` | NET REFUND | `max(0, l42 - l43 - l44 - l45)` | dollars | `dedor.pitres.2025` p.3 Line 47 |

## Conditions and edge cases

1. **Progressive Brackets & Tax Table (`dedor.taxtable.2025` pp.1–3; `30 Del. C. § 1102(a)(14)`)**:
   - All filing statuses share one rate schedule: `0%` (`$0–$2,000`), `2.2%` (`$2,000–$5,000`), `3.9%` (`$5,000–$10,000`), `4.8%` (`$10,000–$20,000`), `5.2%` (`$20,000–$25,000`), `5.55%` (`$25,000–$60,000`), and `6.6%` (`>$60,000`).
   - For `Line 23 < $60,000`: Tax Table uses `$50` buckets (`[k, k+50)`) evaluated at midpoint `k + $25` and rounded to whole dollars (`$0–$2,000 -> $0`).
   - For `Line 23 >= $60,000`: `$2,943.50 + (Line 23 - $60,000) * 6.60%` rounded to whole dollars.
2. **Pension / Eligible Retirement Exclusion (`dedor.ipitres.2025` p.6 Line 6; `30 Del. C. § 1106(b)(3)`)**:
   - Under age 60: up to `$2,000` per spouse against employer pension distributions (or up to `$12,500` for U.S. military pensions); early distributions (Form 1099-R Box 7 Code `1` or Form 5329 early penalty) do **not** qualify.
   - Age 60+ on Dec 31, 2025: up to `$12,500` per spouse against **pension + eligible retirement income** (interest excluding U.S. obligations, dividends, capital gains net of capital losses, net rental income, and qualified retirement plans such as IRA, 401(k), Keogh, 457).
   - **Joint Asset Split (`dedor.ipitres.2025` p.6 Example)**: On a joint return, investment income from joint accounts is split `50%` to each spouse independently against each spouse's `$12,500` cap (an unused cap from one spouse does NOT transfer to the other!).
   - Note: U.S. Treasury interest (`Line 5`) and taxable Social Security (`Line 8a`) are NOT included in eligible retirement income for Line 6 so they are not double-excluded.
3. **Standard Deduction & Age 65+/Blind Additional Deduction (`dedor.pitres.2025` p.2 Lines 20–21; `dedor.ipitres.2025` p.8)**:
   - `$3,250` (`single`, `mfs`, `hoh`, `qss`) or `$6,500` (`mfj`), independent of federal itemizing election.
   - Additional `$2,500` per checked box on Line 21 (age 65+ on Dec 31, 2025; blind), ONLY if taking the standard deduction.
4. **Personal Credits `$110` (`Lines 27a–27b`, `dedor.ipitres.2025` pp.8–9)**:
   - `$110` per federal exemption (taxpayer, spouse if `mfj`, and each dependent), UNLESS `us.taxpayer.can_be_claimed_as_dependent == true` (`$0` on Line 27a).
   - Additional `$110` per spouse age 60+ on Dec 31, 2025 on Line 27b.
5. **Delaware Earned Income Tax Credit (`DE Schedule II`, `dedor.pitrss.2025` p.1; `30 Del. C. § 1117`)**:
   - Delaware gives the **better/statutory choice** between `4.5%` refundable (`Line 14`) and `20%` nonrefundable (`Line 15`): if `4.5% * Fed_EITC >= Line 33`, the refundable `4.5%` applies on Line 34; otherwise `min(Line 33, 20% * Fed_EITC)` nonrefundable applies!
6. **Check 3 (`$0`-Income Readiness) & Check 8 (`de.scope` Boundaries)**:
   - All optional Tier 1 flags default to `false` and optional money inputs to `$0`; at `$0` income, `de.pitres.l26 == $0` with zero `Error` or `Unsupported` diagnostics.
   - `de.scope` emits `Unsupported` when `de.residency != "full_year_resident"`, `de.combined_separate_elected == true` (Status 4), `de.itemizes_deductions == true` (`Form PIT-RSA`), `de.other_state_credit_claimed == true` (`DE Schedule I`), `de.local_tax_applicable == true` (Wilmington 1.25% Earned Income Tax), or any `de.unsupported.*` trigger is active.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Tax Table Schedule Example (`dedor.taxtable.2025` p.3) | Taxable income `de.pitres.l23 = $67,751` | `$2,943.50 + ($67,751 - $60,000) * 6.6% = $3,455.066 -> $3,455` |
| Booklet Line 6 Pension Exclusion Example (`dedor.ipitres.2025` p.6) | MFJ, both age 60+, Primary pension `$10,000`, Spouse pension `$0`, joint bank interest `$5,000`, joint dividends `$1,000`, joint capital gains `$3,000` | Primary eligible = `$10,000 + $2,500 + $500 + $1,500 = $14,500 -> $12,500` excl.; Spouse eligible = `$2,500 + $500 + $1,500 = $4,500 -> $4,500` excl.; Total Line 6 = `$17,000` |
| Synthetic single W-2 (`fixtures/states/2025/de/de-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, DE withheld `$3,000` | `l1` = `$75,000`, `l12` = `$75,000`, `l20` = `$3,250`, `l23` = `$71,750`, `l24` = `$3,719` (`$2,943.50 + 11750*0.066 = 3719.00`), `l27a` = `$110`, `l33` = `$3,609`, `l41` = `$609` |
| Synthetic MFJ + 2 dependents (`fixtures/states/2025/de/de-mfj-dependents.toml`) | MFJ, W-2 wages `$120,000`, 2 dependents, DE withheld `$5,500` | `l12` = `$120,000`, `l20` = `$6,500`, `l23` = `$113,500`, `l24` = `$6,475` (`$2,943.50 + 53500*0.066 = 6474.50 -> 6475`), `l27a` = `$440` (`4 * $110`), `l33` = `$6,035`, `l41` = `$535` |

## Changes from prior year

- **PIT-RSA SALT Cap Update (`dedor.ipitres.2025` p.12)**: Delaware Schedule A (`PIT-RSA`) Line 5f reflects the `$40,000` (`$20,000` MFS) federal SALT deduction cap and `$500,000` (`$250,000` MFS) phase-out worksheet (out of Tier 1 scope when itemizing).
- **Refundable vs Nonrefundable EITC (`dedor.pitrss.2025` p.1; `30 Del. C. § 1117(a)(2)`)**: Continues the dual `4.5%` refundable / `20%` nonrefundable EITC calculation on `DE Schedule II`.

## Open questions

- **Filing Status 4 (Married Filing Combined Separate) Optimization**: Delaware allows married couples to file Combined Separate on `PIT-RES` (`Column A` / `Column B`) to split income across two sets of brackets (`2.2%..6.6%`). Tier 1 supports Status 2 (`mfj`) and Status 3 (`mfs`), and emits `Unsupported` if `de.combined_separate_elected == true`.
- **City of Wilmington Earned Income Tax (`1.25%`)**: Levied separately by the City of Wilmington on residents and Wilmington workers (`Wilmington Code § 44-101`); excluded from `PIT-RES Line 35` withholding (`dedor.ipitres.2025` p.10). Tier 1 emits `Unsupported` when `de.local_tax_applicable == true`.

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W4a-Stage-B-AL-AR-DE-Verifier`):**
  - **Sources (`research/sources/de-2025.toml`):** `cargo xtask fetch-sources --filter de-2025.toml` verified `7/7` `dedor`/`deleg.*.2025` primary Delaware sources against SHA-256 hashes in `$T4A_CACHE_DIR`.
  - **Primary PDF, Statute & Parameter Audit (`crates/t4a-states-2025/params/de.toml`):** Independently checked cached `dedor.pitres.2025.pdf` (pp.1–4), `dedor.ipitres.2025.pdf` (pp.2, 5–10, 14), `dedor.pitrss.2025.pdf` (p.1 Schedule II), `deleg.title30_c11_sc02.2025.html` (`30 Del. C. §§ 1105–1118`, confirming `§§ 1106, 1108, 1110, 1113, 1114, 1117`), and all `1,162/1,162` rows of `dedor.taxtable.2025.pdf` (`0` mismatches vs `$50` midpoint formula `2.2%..5.55%`, plus `$60,000+` schedule `$2,943.50 + 6.60%` and `$67,751 -> $3,455` example). Fixed `de.toml` `[tax_brackets]` source note because `deleg.title30_c11_sc02.2025` covers Subchapter II (`§§ 1105–1118`) rather than `§ 1102` (Subchapter I). Verified `$3,250/$6,500` std ded + `$2,500` 65+/blind, `$110` credits + `$110` age 60+, `$12,500` 60+/military (`$2,000` <60) pension exclusion with 50/50 joint asset split, `4.5%` refundable vs `20%` nonrefundable DE EITC (`DE Schedule II`), and `de.local_tax_applicable` Wilmington `1.25%` boundary.
  - **Federal Node ID Alignment:** Cross-checked all `us.*` IDs against `crates/t4a-fed-2025/src/rules/` and fixed `us.taxpayer.can_be_claimed_as_dependent` and `us.taxpayer.is_blind` / `us.spouse.is_blind`.
  - **Formal, Monotonicity & Fixture Checks:** `python formal/z3/verify_brackets.py` passed `[tax_brackets]` across `$0..$10^9`; W-2 monotonicity (`$0..$1M`, 57 points, Single & MFJ) passed with 0 dips; all 6 `fixtures/states/2025/de/*.toml` passed `tomllib` quoted-string checks, hand-recomputation, and federal-only `t4a check` (`6/6` pass); confirmed Check 3 `$0`-income defaults and Check 8 `de.scope` refusal gates.

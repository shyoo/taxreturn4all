# Kentucky Resident Individual Income Tax (Form 740) — TY2026

| | |
|---|---|
| Form | `ky.f740` (`f740`, supported by Schedule M, Schedule P, Schedule ITC) |
| Sources | **2026 Primary:** `ky-dor.std-deduction.2026`, `ky-leg.krs141-020.2026`, `ky-leg.hb757.2026`, `ky-leg.krs141-066.2026`, `ky-leg.krs141-081.2026`<br>**Baseline Structural Reference (pending 2026 Form 740 / Schedule M / Schedule ITC release):** `ky-dor.f740-instructions.2025`, `ky-dor.f740.2025`, `ky-dor.sch-m.2025`, `ky-dor.sch-p.2025`, `ky-dor.sch-itc.2025`, `ky-dor.f740-np-instructions.2025` |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Tier 1 full-year Kentucky resident monetary core: Form 740 starting from Federal AGI (`ky.f740.l5 = us.f1040.l11b`, fallback `l11a`), Schedule M core modifications (`ky.schm.l1` other-state municipal bond interest, `ky.schm.l7` state tax refund, `ky.schm.l8` U.S. government bond interest, `ky.schm.l9` `$31,110` per-taxpayer pension income exclusion under `KRS 141.019(1)(g)`, `ky.schm.l10` Social Security / Tier 1 RRB exclusion under `KRS 141.019(1)(e)`), **TY2026 `$3,360` Kentucky standard deduction** (`ky.f740.l10`, `ky-dor.std-deduction.2026`), **TY2026 `3.5%` flat tax** (`ky.f740.l12`, `KRS 141.020(2)(f)`), Schedule ITC Section B personal tax credits (`$40` age 65+, `$40` blind, `$20` KY National Guard, max `$100` per spouse), KY withholding/estimated payments (`ky.f740.l31a`, `l31b`), and `ky.summary.*`. Explicit `Unsupported` boundaries: Schedule ITC Section C **Family Size Tax Credit** (`ky.family_size_credit`, guarded when `ky.f740.l19 > $0` and `MGI <= $45,000` pending DOR publication of the 2026 HHS FPL-rounded Schedule ITC table), local occupational/license taxes (`ky.local_tax`), nonresident/part-year Form 740-NP (`ky.nonresident`), Schedule ITC Section A other-state tax credit (`ky.other_state_credit`), Schedule A itemized deductions (`ky.itemized_deductions`), Schedule P pre-1998 government pension exempt-percentage worksheet, Married Filing Separately on Combined Return (Status 2) dual-column optimization, and HB 757 business/depreciation/§ 174A/§ 181/§ 139L decoupling items. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`; IRC reference date Dec. 31, 2025 per HB 757 § 6) | `ky-leg.hb757.2026` § 6; `ky-dor.f740.2025` Line 5 baseline |
| `us.f1040.l6b` | Money | Taxable Social Security and Tier 1 RRB benefits included in FAGI | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(e)`); `ky-dor.sch-m.2025` Line 10 |
| `us.1099-int.*.box3` | Money | Interest on direct U.S. government obligations (excludes FNMA/GNMA/FHLMC) | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(a)`); `ky-dor.sch-m.2025` Line 8 |
| `us.1099-r.*.box2a` (and `owner`) | Money | Taxable pension, annuity, IRA, 401(k), or deferred comp distributions (per spouse) | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(g)`); `ky-dor.sch-p.2025` |
| `us.sch1.l1` | Money | Taxable state income tax refund included in federal return | `ky-dor.sch-m.2025` Line 7 baseline |
| `ky.oos_muni_interest` | Money | Other states' municipal bond interest exempt federally (default `$0`) | `ky-dor.sch-m.2025` Line 1 baseline |
| `us.filing_status` | Enum | `single`/`hoh`/`qss` -> Status 1; `mfj` -> Status 3; `mfs` -> Status 4 (optional `ky.filing_status`) | `ky-dor.f740-instructions.2025` p. 11 baseline |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65+ by Dec. 31, 2026 (`dob <= 1962-01-01` / before close of tax year) | `ky-leg.krs141-020.2026` (`KRS 141.020(3)(a)4`) |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind at close of 2026 tax year | `ky-leg.krs141-020.2026` (`KRS 141.020(3)(a)6`) |
| `ky.taxpayer.ky_national_guard`, `ky.spouse.ky_national_guard` | Bool | Member of Kentucky National Guard at close of 2026 tax year | `ky-leg.krs141-020.2026` (`KRS 141.020(3)(a)8`) |
| `us.person.<n>.*` | Struct | Qualifying dependent children (`IRC § 152(c)`) for Family Size Tax Credit `l20` / MGI boundary | `ky-leg.krs141-066.2026` |
| `ky.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview` |
| `ky.local_tax_applicable` | Bool | Subject to local occupational/license/income tax | `ky-dor.f740-instructions.2025` p. 14 baseline |
| `ky.other_state_credit_claimed` | Bool | Claiming Schedule ITC Section A credit for tax paid to another state | `ky-dor.sch-itc.2025` baseline |
| `ky.estimated_payments` | Money | 2026 KY estimated tax and extension payments | `ky-dor.f740.2025` Line 31b baseline |
| `us.w2.*.box15`, `.box17`, `.box19` | String / Money | Employer state (`"KY"`), KY state tax withheld (`box17`), local tax (`box19`) | `ky-dor.f740-instructions.2025` p. 14 baseline |
| `us.1099-*.state` / withholding | Money | KY income tax withheld on Forms 1099 / W-2G matching `"KY"` | `ky-dor.f740.2025` Line 31a baseline |
| `ky.itemized.*` / `ky.unsupported.*` | Any | Optional Schedule A itemized deductions or out-of-scope KY markers | Engine boundary convention |

## Lines

All dollar amounts are rounded to whole dollars (`ROUND_HALF_UP`, `$0.50` rounds up).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ky.f740.l5` | Federal Adjusted Gross Income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `ky-leg.hb757.2026` § 6 (`KRS 141.010(21)`); `ky-dor.f740.2025` Line 5 |
| `ky.schm.l1` | Other states' municipal bond interest | `ky.oos_muni_interest` (default `$0`) | dollars | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(c)`); `ky-dor.sch-m.2025` |
| `ky.schm.l6` | Total Additions | `ky.schm.l1` (`Unsupported` if non-Tier-1 additions present) | dollars | `ky-dor.sch-m.2025` Line 6 baseline |
| `ky.f740.l6` | Additions from Schedule M | `ky.schm.l6` | dollars | `ky-dor.f740.2025` Line 6 baseline |
| `ky.f740.l7` | Federal AGI plus additions | `ky.f740.l5 + ky.f740.l6` | dollars | `ky-dor.f740.2025` Line 7 baseline |
| `ky.schm.l7` | State income tax refund | `us.sch1.l1` | dollars | `ky-dor.sch-m.2025` Line 7 baseline |
| `ky.schm.l8` | U.S. government bond interest | $\sum \text{us.1099-int.*.box3}$ (direct U.S. obligations; excludes FNMA/GNMA/FHLMC) | dollars | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(a)`); `ky-dor.sch-m.2025` |
| `ky.schm.l9` | Pension Income Exclusion | Per spouse independently: `min(taxable_retirement_income, $31,110)`, summed for MFJ (`Unsupported` if `> $31,110` with pre-1998 government service or Tier 2 RRB) | dollars | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(g)`); `ky-dor.sch-m.2025` Line 9 |
| `ky.schm.l10` | Social Security & RRB Tier 1 benefits | `us.f1040.l6b` | dollars | `ky-leg.hb757.2026` § 7 (`KRS 141.019(1)(e)`); `ky-dor.sch-m.2025` Line 10 |
| `ky.schm.l17` | Total Subtractions | `ky.schm.l7 + ky.schm.l8 + ky.schm.l9 + ky.schm.l10` | dollars | `ky-dor.sch-m.2025` Line 17 baseline |
| `ky.f740.l8` | Subtractions from Schedule M | `ky.schm.l17` | dollars | `ky-dor.f740.2025` Line 8 baseline |
| `ky.f740.l9` | Kentucky Adjusted Gross Income | `ky.f740.l7 - ky.f740.l8` | dollars | `ky-dor.f740.2025` Line 9 baseline |
| `ky.f740.l10` | Standard deduction | **`$3,360`** (`$3,360` per spouse if Status 2; `Unsupported` if KY Schedule A itemizing elected) | dollars | `ky-dor.std-deduction.2026`; `ky-leg.krs141-081.2026` |
| `ky.f740.l11` | Taxable Income | `max(0, ky.f740.l9 - ky.f740.l10)` (floored at `$0`) | dollars | `ky-dor.f740.2025` Line 11 baseline |
| `ky.f740.l12` | Tax Computation (`3.5%`) | `round_dollars(max(0, ky.f740.l11) * 3.5%)` (`0.035`) | dollars | `ky-leg.krs141-020.2026` (`KRS 141.020(2)(f)`) |
| `ky.f740.l14` | Total before credits | `ky.f740.l12 + ky.f740.l13` (`l13 = $0` in Tier 1) | dollars | `ky-dor.f740.2025` Line 14 baseline |
| `ky.f740.l16` | Balance after Section A credits | `max(0, ky.f740.l14 - ky.f740.l15)` (`l15 = $0`; `Unsupported` `ky.other_state_credit` if claimed) | dollars | `ky-dor.f740.2025` Line 16 baseline |
| `ky.f740.l17` | Personal tax credits (Sch. ITC Sec. B) | Taxpayer (`$40` if age 65+ + `$40` if blind + `$20` if KY National Guard, max `$100`) + Spouse if MFJ (max `$100`) | dollars | `ky-leg.krs141-020.2026` (`KRS 141.020(3)(a)4–8`); `ky-dor.sch-itc.2025` |
| `ky.f740.l18` | Tax after personal credits | `max(0, ky.f740.l16 - ky.f740.l17)` | dollars | `ky-dor.f740.2025` Line 18 baseline |
| `ky.f740.l19` | Combined line 18 tax | `ky.f740.l18` | dollars | `ky-dor.f740.2025` Line 19 baseline |
| `ky.f740.l20` | Family Size | `min(4, adults + qual_children)` (`1` single/hoh/qss 0 kids; `2` mfj 0 kids or 1+1; max `4`) | integer | `ky-leg.krs141-066.2026` (`KRS 141.066(1)(e)`) |
| `ky.f740.l21` | Family Size Tax Credit | `$0` when `ky.f740.l19 == $0` or `MGI > $45,000` (where `MGI = max(max(0, l5) + l1, max(0, l9))`); otherwise emit `Unsupported` (`ky.family_size_credit`) pending 2026 Schedule ITC table | dollars | `ky-leg.krs141-066.2026`; `ky-dor.sch-itc.2025` baseline |
| `ky.f740.l22` | Tax after Family Size Credit | `ky.f740.l19 - ky.f740.l21` | dollars | `ky-dor.f740.2025` Line 22 baseline |
| `ky.f740.l26` | Income Tax Liability | `max(0, ky.f740.l22 - ky.f740.l23 - ky.f740.l24)` (`$0` other credits in Tier 1) | dollars | `ky-dor.f740.2025` Line 26 baseline |
| `ky.f740.l28` | Total Tax Liability | `ky.f740.l26 + ky.f740.l27` (`l27` use tax default `$0`) | dollars | `ky-dor.f740.2025` Line 28 baseline |
| `ky.f740.l31a` | Kentucky income tax withheld | $\sum$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"KY"`; excludes `box19` local tax) | dollars | `ky-dor.f740.2025` Line 31a baseline |
| `ky.f740.l31b` | Estimated / extension payments | `ky.estimated_payments` | dollars | `ky-dor.f740.2025` Line 31b baseline |
| `ky.f740.l32` | Total payments | `ky.f740.l31a + ky.f740.l31b` | dollars | `ky-dor.f740.2025` Line 32 baseline |
| `ky.f740.l33` / `l36` | Additional tax due / Amount You Owe | `max(0, ky.f740.l30 - ky.f740.l32)` (`l30 = l28` on original return) | dollars | `ky-dor.f740.2025` Lines 33, 36 baseline |
| `ky.f740.l37` / `l41` | Amount Overpaid / Refund | `max(0, ky.f740.l32 - ky.f740.l30)` | dollars | `ky-dor.f740.2025` Lines 37, 41 baseline |
| `ky.summary.agi` | Kentucky AGI | `ky.f740.l9` | dollars | `ky-dor.f740.2025` Line 9 |
| `ky.summary.taxable_income` | Kentucky taxable income | `max(0, ky.f740.l11)` | dollars | `ky-dor.f740.2025` Line 11 |
| `ky.summary.total_tax` | Kentucky total tax liability | `ky.f740.l28` | dollars | `ky-dor.f740.2025` Line 28 |
| `ky.summary.refund_or_owed` | Net refund (+) or amount owed (-) | `ky.f740.l32 - ky.f740.l30` | dollars | `ky-dor.f740.2025` Lines 33, 37 |
| `ky.scope` | Scope guard | Emits `Unsupported` for `ky.nonresident`, `ky.local_tax`, `ky.other_state_credit`, `ky.itemized_deductions`, `ky.family_size_credit` (if `l19 > $0` and `MGI <= $45,000`), Status 2 dual-column, and `ky.unsupported.*` | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **IRC Conformity & P.L. 119-21 (OBBBA) Decoupling (`ky-leg.hb757.2026` §§ 6–7):**
   - `HB 757` (2026 Ky. Acts ch. 161, Sec. 6) advances Kentucky's IRC conformity reference date in `KRS 141.010(21)` to **`December 31, 2025`** for taxable years beginning on or after January 1, 2026.
   - However, Sec. 7 (`KRS 141.019(2)(k)–(m)`) explicitly disallows for KY taxable income any deduction under `IRC § 224` (qualified tips), `IRC § 225` (qualified overtime compensation), or `IRC § 163(h)(4)` (qualified passenger vehicle loan interest), and `(2)(j)` limits principal-residence mortgage interest under `IRC § 163(h)(3)`. Because Form 740 Line 5 starts from **Federal AGI** (`us.f1040.l11b`)—prior to federal Schedule 1-A (`us.f1040.l13b`), `IRC § 170(p)` non-itemizer charity, and `IRC § 199A` QBI deductions—none of those federal below-AGI deductions enter `ky.f740.l5` or reduce Kentucky taxable income. Business-level HB 757 decoupling (`KRS 141.019(1)(r)–(t)`: `IRC § 174`/`174A`, `§ 181`, `§ 139L`, plus `§ 199A` and `KRS 141.0101` depreciation; corporate `§ 163(j)` decoupling is in Sec. 8 `KRS 141.039(1)(m)`) stays out of Tier 1 scope (`Unsupported` if present).
2. **2026 Family Size Tax Credit Boundary (`ky-leg.krs141-066.2026`):**
   - `KRS 141.066` bases Family Size Tax Credit income brackets (`100%` through `133%` of HHS poverty guidelines in effect on June 30) on DOR-rounded tables published each fall in `Schedule ITC`. Because 2026 `Schedule ITC` has not yet been released as of `2026-11-26`, Tier 1 computes `$0` credit cleanly when `ky.f740.l19 == $0` (e.g., `$0`-income baseline) or `MGI > $45,000` (above 133% of 2026 FPL even for family size 4+), and emits `Diagnostic::unsupported` (`ky.family_size_credit`) when `ky.f740.l19 > $0 && MGI <= $45,000` rather than guessing rounded DOR brackets.
3. **Standard Deduction & Age 65+/Blind Credits:**
   - KY standard deduction (`$3,360`) is identical across Status 1, 3, and 4 with no additional age-65+ or blind deduction. Instead, `KRS 141.020(3)` grants nonrefundable Schedule ITC Section B tax credits (`$40` age 65+, `$40` blind, `$20` KY National Guard).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`ky-single-w2`) | Single full-year KY resident (`ky.local_tax_applicable = false`, under 65); W-2 wages `$75,000`, KY state withheld `$2,600` | `ky.f740.l5 = 75000`, `l9 = 75000`, `l10 = 3360`, `l11 = 71640`, `l12 = 2507` (`71640 * 0.035 = 2507.40`), `l17 = 0`, `l28 = 2507`, `ky.summary.refund_or_owed = 93` |
| Synthetic TY2026 Senior Pension (`ky-senior-pension-exclusion`) | Single full-year KY resident age 68 (`dob = 1958-04-10`, `ky.local_tax_applicable = false`); 1099-R pension `$45,000` (excl. `$31,110`), SSA-1099 `$22,000` (`us.f1040.l6b = 18700`), KY withheld `$600` | `us.f1040.l11b = 63700`, `ky.schm.l9 = 31110`, `ky.schm.l10 = 18700`, `ky.f740.l9 = 13890`, `l10 = 3360`, `l11 = 10530`, `l12 = 369` (`10530 * 0.035 = 368.55`), `l17 = 40`, `l18 = 329`, `l21 = 0` (`MGI 63700 > 45000`), `ky.summary.refund_or_owed = 271` |
| Synthetic TY2026 Investor (`ky-investor-treasury-interest`) | Single full-year KY resident (`ky.local_tax_applicable = false`, under 65); W-2 `$80,000`, 1099-INT box1 `$6,000` + box3 `$4,000`, LTCG `$20,000`, KY withheld `$3,500` | `us.f1040.l11b = 110000`, `ky.schm.l8 = 4000`, `ky.f740.l9 = 106000`, `l10 = 3360`, `l11 = 102640`, `l12 = 3592` (`102640 * 0.035 = 3592.40`), `l28 = 3592`, `ky.summary.refund_or_owed = -92` |
| Synthetic TY2026 Zero Income (`ky-zero-income`) | Single full-year KY resident, `$0` income, `$0` withholding | `ky.f740.l9 = 0`, `l11 = 0`, `l12 = 0`, `l21 = 0` (no `Unsupported` since `l19 == 0`), `ky.summary.total_tax = 0` |
| Synthetic TY2026 Low-Income Credit Boundary (`ky-family-size-unsupported`) | MFJ full-year KY residents (`ky.local_tax_applicable = false`), W-2 `$35,000`, 2 qualifying children (`l20 = 4`, `MGI = 35000 <= 45000`) | `ky.f740.l11 = 31640`, `l12 = 1107`, `expected_unsupported = ["ky.family_size_credit"]` |

## Changes from prior year

- **Tax Rate (`ky-leg.krs141-020.2026`, `KRS 141.020(2)(f)`):** Flat individual income tax rate decreased from **`4.0%`** (TY2025) to **`3.5%`** (TY2026), enacted under HB 1 / `KRS 141.020(2)(f)`.
- **Standard Deduction (`ky-dor.std-deduction.2026`):** Increased from **`$3,270`** (TY2025) to **`$3,360`** (TY2026, `+$90` per `KRS 141.081`).
- **IRC Conformity & Decoupling (`ky-leg.hb757.2026` §§ 6–7):** IRC reference date advanced from Dec. 31, 2024 to **`December 31, 2025`**, with explicit individual decoupling (`KRS 141.019(2)(k)–(m)`) from OBBBA tips (`IRC § 224`), overtime (`IRC § 225`), and car-loan interest (`IRC § 163(h)(4)`) deductions plus business/investment decoupling (`§ 174`/`174A`, `§ 181`, `§ 139L`; corporate `§ 163(j)` in § 8 `KRS 141.039(1)(m)`).
- **Pension Exclusion & Personal Credits (`KRS 141.019(1)(g)`, `141.020(3)`):** Unchanged at `$31,110` per taxpayer and `$40` (65+) / `$40` (blind) / `$20` (KY National Guard).

## Open questions

- **2026 Form 740 / Schedule M / Schedule ITC Release:** Awaiting 2026 `Schedule ITC` to replace the conservative `ky.family_size_credit` `Unsupported` guard (`l19 > $0 && MGI <= $45,000`) with exact DOR-rounded 2026 FPL MGI tables, and to confirm no Schedule M / Form 740 line-number reassignments.

## Verification log

- **2026-11-26 (Independent Stage B review):**
  - `cargo xtask fetch-sources --filter ky-2026`: verified 5/5 pinned sources (`ky-dor.std-deduction.2026`, `ky-leg.krs141-020.2026`, `ky-leg.hb757.2026`, `ky-leg.krs141-066.2026`, `ky-leg.krs141-081.2026`) and valid publisher codes (`KY-DOR`, `KY-Legislature`); `cargo xtask pii-scan` clean.
  - Audited cached primary sources directly: confirmed **`$3,360`** TY2026 standard deduction (`ky-dor.std-deduction.2026`, `KRS 141.081`), **`3.5%`** flat rate (`KRS 141.020(2)(f)`), `$40`/`$40`/`$20` personal credits (`KRS 141.020(3)(a)` & `Schedule ITC` Section B), HB 757 §§ 6–7 IRC conformity (`Dec. 31, 2025`), `$31,110` pension exclusion (`KRS 141.019(1)(g)`), Social Security & U.S. bond exclusions, OBBBA decoupling (`KRS 141.019(2)(j)–(m)`), and clarified corporate `§ 163(j)` (`KRS 141.039(1)(m)`) vs. individual `(1)(r)–(t)` (`§ 174`/`174A`, `§ 181`, `§ 139L`).
  - Recomputed all 5 worked examples (`ky-single-w2`, `ky-senior-pension-exclusion`, `ky-investor-treasury-interest`, `ky-zero-income`, `ky-family-size-unsupported`) independently in Python `Decimal` (`ROUND_HALF_UP`): exact match.

# Kentucky Resident Individual Income Tax (Form 740) — TY2025

| | |
|---|---|
| Form | `f740` (Form 740, 42A740 (10-25)) with Schedule M, Schedule P, Schedule ITC |
| Sources | `ky-dor.f740-instructions.2025`, `ky-dor.f740.2025`, `ky-dor.sch-m.2025`, `ky-dor.sch-p.2025`, `ky-dor.sch-itc.2025`, `ky-dor.f740-np-instructions.2025`, `ky-dor.std-deduction.2025`, `ky-leg.krs141-019.2025`, `ky-leg.krs141-020.2025`, `ky-leg.krs141-066.2025`, `ky-leg.krs141-081.2025` |
| Author | Worker W2b-A1, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached KY DOR sources (`ky-dor.f740-instructions.2025`, `ky-dor.f740.2025`, `ky-dor.sch-m.2025`, `ky-dor.sch-p.2025`, `ky-dor.sch-itc.2025`, `ky-dor.f740-np-instructions.2025`, `ky-dor.std-deduction.2025`) and Kentucky statutes (`ky-leg.krs141-019.2025`, `ky-leg.krs141-020.2025`, `ky-leg.krs141-066.2025`, `ky-leg.krs141-081.2025`), `crates/t4a-states-2025/params/ky.toml`, Z3 `[flat_tax]`, conformance readiness, and all 5 `ky` fixtures. |
| Scope | Partially supported (Tier 1 full-year Kentucky residents): Form 740 starting from Federal AGI (`ky.f740.l5`), Schedule M additions/subtractions (`ky.schm.l1` other-state muni bond interest, `ky.schm.l7` state tax refund, `ky.schm.l8` U.S. government bond interest, `ky.schm.l9` `$31,110` per-taxpayer pension income exclusion, `ky.schm.l10` Social Security / RRB Tier 1 exclusion), `$3,270` Kentucky standard deduction (`ky.f740.l10`), 4.0% flat tax (`ky.f740.l12`), Schedule ITC Section B personal tax credits (`$40` for 65+, `$40` for blind, `$20` for KY National Guard), Schedule ITC Section C Family Size Tax Credit (`ky.f740.l20`–`l21`), and KY withholding/estimated payments (`ky.f740.l31a`, `l31b`). Out of scope / `Unsupported`: Local occupational/license taxes (`ky.local_tax`), nonresident/part-year Form 740-NP (`ky.nonresident`), Schedule ITC Section A credit for taxes paid to other states (`ky.other_state_credit`), Schedule A itemized deductions, Schedule P pre-1998 government pension exempt-percentage worksheet, and Married Filing Separately on Combined Return (Filing Status 2) dual-column optimization. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11a` / `us.f1040.l11b` | Money | Federal Adjusted Gross Income (Form 1040 line 11a) | Form 740 line 5; Packet Instructions p. 11 |
| `us.f1040.l6b` | Money | Taxable Social Security and Tier 1 RRB benefits | Schedule M line 10; Schedule M Instructions p. 3 |
| `us.1099-int.*.box3` | Money | Interest on direct U.S. government bonds and securities (excludes FNMA/GNMA/FHLMC) | Schedule M line 8; Schedule M Instructions p. 2 |
| `us.1099-r.*.box2a` (and `owner`) | Money | Taxable pension, annuity, IRA, 401(k), or deferred comp retirement income (per spouse) | Schedule M line 9; Schedule P p. 2; KRS 141.019(1)(g) |
| `us.filing_status` | Enum | Federal filing status (`single`, `hoh`, `qss` -> KY Status 1; `mfj` -> KY Status 3; `mfs` -> KY Status 4; optional `ky.filing_status` override) | Form 740; Packet Instructions p. 11 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65+ on or before Dec. 31, 2025 | Schedule ITC Section B lines 1, 5 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind on Dec. 31, 2025 | Schedule ITC Section B lines 2, 6 |
| `ky.taxpayer.ky_national_guard`, `ky.spouse.ky_national_guard` | Bool | Member of Kentucky National Guard on Dec. 31, 2025 | Schedule ITC Section B lines 3, 7 |
| `us.person.<n>.*` | Struct | Qualifying dependent children under IRC § 152(c) for Family Size Tax Credit | Schedule ITC Section C; Packet Instructions p. 9; KRS 141.066(1)(b) |
| `ky.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | Packet Instructions p. 10; Form 740-NP |
| `ky.local_tax_applicable` | Bool | Whether taxpayer is subject to local government occupational/license/income tax | Packet Instructions p. 14 |
| `ky.other_state_credit_claimed` | Bool | Claiming Schedule ITC Section A line 6 credit for tax paid to another state | Schedule ITC p. 4; KRS 141.070 |
| `ky.estimated_payments` | Money | 2025 KY estimated tax and extension payments | Form 740 line 31b; Packet Instructions p. 14 |
| `us.w2.*.box15`, `box17`, `box19` | String/Money | Employer state (`"KY"`), KY state tax withheld (Box 17), local occupational tax (Box 19) | Form 740 line 31a; Packet Instructions p. 14 |
| `us.1099-*.state` / withholding | Money | KY income tax withheld on Forms 1099 / W-2G matching `"KY"` | Form 740 line 31a |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ky.f740.l5` | Federal Adjusted Gross Income | `us.f1040.l11a` (or `l11b` if present; nonconformity warning/unsupported if OBBBA post-2024 deductions present) | whole dollars | Form 740 line 5; Packet Instructions pp. 1, 11 |
| `ky.schm.l1` | Other states' municipal bond interest | `ky.oos_muni_interest` (default `$0`) | whole dollars | Schedule M line 1; Schedule M Instructions p. 2 |
| `ky.schm.l6` | Total Additions | Sum of Schedule M Part I lines 1–5 (`ky.schm.l1` in Tier 1) | whole dollars | Schedule M line 6; Form 740 line 6 |
| `ky.f740.l6` | Additions from Schedule M | `ky.schm.l6` | whole dollars | Form 740 line 6 |
| `ky.f740.l7` | Federal AGI plus additions | `ky.f740.l5 + ky.f740.l6` | whole dollars | Form 740 line 7 |
| `ky.schm.l7` | State income tax refund | Taxable state income tax refund on federal return | whole dollars | Schedule M line 7; Schedule M Instructions p. 2 |
| `ky.schm.l8` | U.S. government bond interest | $\Sigma$ `us.1099-int.*.box3` (direct U.S. obligations; excludes FNMA/GNMA/FHLMC) | whole dollars | Schedule M line 8; Schedule M Instructions p. 2; KRS 141.019(1)(a) |
| `ky.schm.l9` | Pension Income Exclusion | For each spouse independently: `min(taxable_retirement_income, $31,110)` (summed for MFJ; `Unsupported` if `> $31,110` with pre-1998 federal/KY government service or Tier 2 RRB) | whole dollars | Schedule M line 9; Schedule M Instructions p. 3; Schedule P; KRS 141.019(1)(g) |
| `ky.schm.l10` | Social Security & RRB Tier 1 benefits | `us.f1040.l6b` | whole dollars | Schedule M line 10; Schedule M Instructions p. 3; KRS 141.019(1)(e) |
| `ky.schm.l17` | Total Subtractions | Sum of Schedule M Part II lines 7–16 (`l7 + l8 + l9 + l10` in Tier 1) | whole dollars | Schedule M line 17; Form 740 line 8 |
| `ky.f740.l8` | Subtractions from Schedule M | `ky.schm.l17` | whole dollars | Form 740 line 8 |
| `ky.f740.l9` | Kentucky Adjusted Gross Income | `ky.f740.l7 - ky.f740.l8` | whole dollars | Form 740 line 9; Packet Instructions p. 11 |
| `ky.f740.l10` | Standard deduction (or Schedule A) | `$3,270` for Status 1, 3, or 4 (`$3,270` per column on Status 2; `Unsupported` if KY Schedule A itemizing elected) | whole dollars | Form 740 line 10; Packet Instructions p. 11; KY DOR 2025 Std Ded Announcement; KRS 141.081 |
| `ky.f740.l11` | Taxable Income | `max(0, ky.f740.l9 - ky.f740.l10)` (or signed difference, floored at `$0` for tax) | whole dollars | Form 740 line 11; Packet Instructions p. 11 |
| `ky.f740.l12` | Tax Computation (4%) | `max(0, ky.f740.l11) * 0.04` | whole dollars | Form 740 line 12; Packet Instructions pp. 1, 11; KRS 141.020(2) |
| `ky.f740.l14` | Total before credits | `ky.f740.l12 + ky.f740.l13` (`l13 = $0` in Tier 1) | whole dollars | Form 740 line 14 |
| `ky.f740.l16` | Balance after Section A credits | `max(0, ky.f740.l14 - ky.f740.l15)` (`l15 = $0` in Tier 1) | whole dollars | Form 740 line 16 |
| `ky.f740.l17` | Personal tax credits (Schedule ITC Section B) | Taxpayer (`$40` if age 65+ + `$40` if blind + `$20` if KY National Guard, max `$100`) + Spouse if MFJ (`$40` if 65+ + `$40` if blind + `$20` if KY National Guard, max `$100`). Note: `$0` for taxpayers under 65, sighted, and not KY National Guard! | whole dollars | Form 740 line 17; Schedule ITC Section B p. 2; KRS 141.020(3) |
| `ky.f740.l18` | Tax after personal credits | `max(0, ky.f740.l16 - ky.f740.l17)` | whole dollars | Form 740 line 18 |
| `ky.f740.l19` | Combined line 18 tax | `ky.f740.l18` (Col. B, or Col. A + Col. B) | whole dollars | Form 740 line 19 |
| `ky.f740.l20` | Family Size | `1` (`single`/`hoh`/`qss` w/ 0 kids, or `mfs` living apart), `2` (`mfj` w/ 0 kids or 1 adult + 1 qualifying child), `3`, or `4` (capped at 4) | integer | Form 740 line 20; Schedule ITC Section C p. 8; KRS 141.066(1)(e) |
| `ky.f740.l21` | Family Size Tax Credit | `round(ky.f740.l19 * family_size_pct(l20, MGI))` where `MGI = max(max(0, l5) + non_ky_muni, max(0, l9))` | whole dollars | Form 740 line 21; Schedule ITC pp. 2, 8; KRS 141.066(3) |
| `ky.f740.l22` | Tax after Family Size Credit | `ky.f740.l19 - ky.f740.l21` | whole dollars | Form 740 line 22 |
| `ky.f740.l26` | Income Tax Liability | `max(0, ky.f740.l22 - ky.f740.l23 - ky.f740.l24)` (`l23 = l24 = $0` in Tier 1 unless supported) | whole dollars | Form 740 line 26 |
| `ky.f740.l28` | Total Tax Liability | `ky.f740.l26 + ky.f740.l27` (`l27` use tax `$0` in Tier 1) | whole dollars | Form 740 line 28 |
| `ky.f740.l31a` | Kentucky income tax withheld | $\Sigma$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"KY"`). Excludes local occupational taxes (`box19`)! | whole dollars | Form 740 line 31a; Packet Instructions p. 14 |
| `ky.f740.l31b` | Estimated tax / extension payments | `ky.estimated_payments` | whole dollars | Form 740 line 31b; Packet Instructions p. 14 |
| `ky.f740.l32` | Total payments and refundable credits | `ky.f740.l31a + ky.f740.l31b` | whole dollars | Form 740 line 32 |
| `ky.f740.l33` / `l36` | Additional tax due / Amount You Owe | `max(0, ky.f740.l30 - ky.f740.l32)` (`l30 = l28` on original return) | whole dollars | Form 740 lines 33, 36 |
| `ky.f740.l37` / `l41` | Amount Overpaid / Refund | `max(0, ky.f740.l32 - ky.f740.l30)` | whole dollars | Form 740 lines 37, 41 |
| `ky.summary.agi` | Kentucky AGI | `ky.f740.l9` | whole dollars | Form 740 line 9 |
| `ky.summary.taxable_income` | Kentucky taxable income | `max(0, ky.f740.l11)` | whole dollars | Form 740 line 11 |
| `ky.summary.total_tax` | Kentucky total tax liability | `ky.f740.l28` | whole dollars | Form 740 line 28 |
| `ky.summary.refund_or_owed` | Net refund (+) or amount owed (-) | `ky.f740.l32 - ky.f740.l30` | whole dollars | Form 740 lines 33, 37 |

## Conditions and edge cases

- **Whole-dollar entries:** Form 740 prints `00` in every cents column; lines are rounded to whole dollars (`Money::round_dollars`).
- **Filing Status 1 includes federal HOH and QSS (Packet Instructions p. 11):** Unlike states with a separate HOH standard deduction, Kentucky has one `$3,270` standard deduction for Single, HOH, QSS, and MFS, and one `$3,270` standard deduction for Joint (Filing Status 3). Only Filing Status 2 (Married Filing Separately on a Combined Return) grants `$3,270` in each spouse's column when both have income.
- **Schedule ITC Section B personal credits (Schedule ITC p. 2):** Only taxpayers/spouses who are **65 or older**, **legally blind**, or **Kentucky National Guard members** receive personal tax credits (`$40` / `$40` / `$20`). General personal/dependent `$10`/`$20` credits were eliminated after 2017; taxpayers under 65, sighted, and non-Guard receive `$0` on Line 17.
- **Pension Income Exclusion (Schedule M line 9; Schedule P; KRS 141.019(1)(g)):** Up to **`$31,110` per spouse** (computed separately for each spouse!). Federal/KY government pensions attributable to pre-1998 service credits and Tier 2 RRB benefits are 100% exempt above `$31,110` via Schedule P Part I (emit `Unsupported` if pre-1998 government service or Tier 2 RRB is indicated).
- **2025 Family Size Tax Credit Table (Schedule ITC p. 2, `ky.sch-itc.2025`):**
  - Family Size 1 (threshold `$15,650`): `100%` (`<= 15,650`), `90%` (`15,651–16,276`), `80%` (`16,277–16,902`), `70%` (`16,903–17,528`), `60%` (`17,529–18,154`), `50%` (`18,155–18,780`), `40%` (`18,781–19,406`), `30%` (`19,407–19,876`), `20%` (`19,877–20,345`), `10%` (`20,346–20,815`), `0%` (`> 20,815`).
  - Family Size 2 (threshold `$21,150`): `100%` (`<= 21,150`), `90%` (`–21,996`), `80%` (`–22,842`), `70%` (`–23,688`), `60%` (`–24,534`), `50%` (`–25,380`), `40%` (`–26,226`), `30%` (`–26,861`), `20%` (`–27,495`), `10%` (`–28,130`), `0%` (`> 28,130`).
  - Family Size 3 (threshold `$26,650`): `100%` (`<= 26,650`), `90%` (`–27,716`), `80%` (`–28,782`), `70%` (`–29,848`), `60%` (`–30,914`), `50%` (`–31,980`), `40%` (`–33,046`), `30%` (`–33,846`), `20%` (`–34,645`), `10%` (`–35,445`), `0%` (`> 35,445`).
  - Family Size 4+ (threshold `$32,150`): `100%` (`<= 32,150`), `90%` (`–33,436`), `80%` (`–34,722`), `70%` (`–36,008`), `60%` (`–37,294`), `50%` (`–38,580`), `40%` (`–39,866`), `30%` (`–40,831`), `20%` (`–41,795`), `10%` (`–42,760`), `0%` (`> 42,760`).
- **IRC Conformity Nonconformity (Packet Instructions p. 1):** Kentucky's IRC date is Dec. 31, 2024 (`HB 775`); post-2024 federal deductions (qualified tips, overtime, car loan interest, etc.) are not deductible on KY Form 740. Because `us.f1040.l11a` (Federal AGI) is computed *before* federal Schedule 1-A deductions (`us.f1040.l13b`), Schedule 1-A items such as the federal Enhanced Deduction for Seniors (`us.sch1a.l37`) do not reduce `ky.f740.l5`.
- **Mandatory `Unsupported` boundaries (Tier 1):**
  - `ky.local_tax`: Kentucky cities and counties levy local occupational/license/payroll taxes (e.g., Louisville Metro, Lexington-Fayette, Covington) administered locally and excluded from Form 740 line 31a (`Packet Instructions p. 14`). When `ky.local_tax_applicable = true` or `us.w2.*.box19` has KY local withholding `> $0`, emit `Diagnostic::unsupported` with ID `"ky.local_tax"`.
  - `ky.nonresident`: Part-year residents and nonresidents file Form 740-NP (`Packet Instructions p. 10`, `Form 740-NP`). Emit `"ky.nonresident"` when `ky.residency != "full_year_resident"`.
  - `ky.other_state_credit`: Schedule ITC Section A line 6 credit for tax paid to another state (`ky.other_state_credit_claimed = true`) emits `"ky.other_state_credit"`.
  - KY Schedule A itemized deductions, Filing Status 2 dual-column combined returns, `mfs` living together when spouse MGI could affect Family Size Tax Credit (`Schedule ITC p. 8`), Schedule P pre-1998 exempt percentage, and Form 8863-K / Form 2441 child care credit emit `Unsupported` if triggered.
- **Conformance & Scope Gate (`ky.scope`, `t4a-testkit::conformance` Checks 3 & 8):**
  - **Clean `$0`-income resident baseline (Check 3):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `ky.residency = "full_year_resident"` leaves all optional Kentucky facts (`ky.local_tax_applicable`, `ky.other_state_credit_claimed`, `ky.estimated_payments`, `ky.taxpayer.ky_national_guard`, `ky.spouse.ky_national_guard`, `ky.oos_muni_interest`, `ky.unsupported.*`, etc.) defaulting cleanly to `false`/`$0`. With `$0` income less `$3,270` standard deduction, `ky.f740.l11` floors taxable income at `$0`, yielding `ky.f740.l28 = $0` (`total_tax == $0`) and zero `Error` or `Unsupported` diagnostics.
  - **Scope gate (`ky.scope`):** `ky.scope` must read `ky.residency` (emitting `Diagnostic::unsupported` `"ky.nonresident"` when `!= "full_year_resident"`), `ky.local_tax_applicable` / `us.w2.*.box19` (emitting `"ky.local_tax"` when triggered), `ky.other_state_credit_claimed` (emitting `"ky.other_state_credit"` when `true`), and `ky.unsupported.*` (including `ky.unsupported.test`) so `export_pdf` refuses cleanly in Check 8 and matches `expected_unsupported = ["ky.local_tax"]` in `ky-high-earner-local-boundary.toml`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/ky/ky-single-w2.toml`) | Single full-year KY resident (`ky.local_tax_applicable = false`, under 65); W-2 wages `$75,000`, KY state withheld `$3,000` | `ky.f740.l5 = $75,000`, `ky.f740.l9 = $75,000`, `ky.f740.l10 = $3,270`, `ky.f740.l11 = $71,730`, `ky.f740.l12 = $2,869` (`71730 * 0.04 = 2869.20` -> `$2,869`), `ky.f740.l17 = $0`, `ky.f740.l28 = $2,869`, `ky.f740.l41 = $131` |
| Hand-derived (`fixtures/states/2025/ky/ky-mfj-dependents-family-credit.toml`) | MFJ full-year KY residents (`ky.local_tax_applicable = false`, under 65); W-2 wages `$35,000`, KY state withheld `$1,000`; 2 qualifying children (Family Size 4, MGI `$35,000`) | `ky.f740.l9 = $35,000`, `ky.f740.l10 = $3,270`, `ky.f740.l11 = $31,730`, `ky.f740.l12 = $1,269` (`31730 * 0.04 = 1269.20`), `ky.f740.l20 = 4`, `ky.f740.l21 = $888` (`70%` of `$1,269` = `888.30` -> `$888`), `ky.f740.l26 = $381`, `ky.f740.l41 = $619` |
| Hand-derived (`fixtures/states/2025/ky/ky-senior-pension-exclusion.toml`) | Single full-year KY resident, age 68 (`dob = 1957-04-10`, `ky.local_tax_applicable = false`); 1099-R private pension `$45,000` (excl. `$31,110`), SSA-1099 box 5 `$22,000` (`us.f1040.l6b = $18,700`), KY withheld `$600` | `us.f1040.l11a = $63,700`, `ky.schm.l9 = $31,110`, `ky.schm.l10 = $18,700`, `ky.f740.l9 = $13,890`, `ky.f740.l10 = $3,270`, `ky.f740.l11 = $10,620`, `ky.f740.l12 = $425` (`10620 * 0.04 = 424.80`), `ky.f740.l17 = $40` (age 65+), `ky.f740.l20 = 1`, `ky.f740.l21 = $0` (MGI `$63,700 > $20,815`), `ky.f740.l26 = $385`, `ky.f740.l41 = $215` |
| Hand-derived (`fixtures/states/2025/ky/ky-investor-treasury-interest.toml`) | Single full-year KY resident (`ky.local_tax_applicable = false`, under 65); W-2 `$80,000`, 1099-INT #0 box 1 `$6,000`, 1099-INT #1 box 3 `$4,000` (US Treasury), LTCG `$20,000`, KY withheld `$3,800` | `us.f1040.l11a = $110,000`, `ky.schm.l8 = $4,000`, `ky.f740.l9 = $106,000`, `ky.f740.l10 = $3,270`, `ky.f740.l11 = $102,730`, `ky.f740.l12 = $4,109` (`102730 * 0.04 = 4109.20`), `ky.f740.l28 = $4,109`, `ky.f740.l36 = $309` |
| Hand-derived (`fixtures/states/2025/ky/ky-high-earner-local-boundary.toml`) | MFJ full-year KY resident (`ky.local_tax_applicable = true`, W-2 wages `$300,000`, KY state withheld `$11,500`, KY local occupational tax `$6,000`) | `ky.f740.l9 = $300,000`, `ky.f740.l11 = $296,730`, `ky.f740.l12 = $11,869`; `expected_unsupported = ["ky.local_tax"]` |

## Changes from prior year

- **TY2024 -> TY2025:**
  - Standard deduction increased by `$110` from `$3,160` (TY2024) to **`$3,270`** (TY2025) (`ky-dor.std-deduction.2025`; `KRS 141.081`).
  - Individual income tax rate remained **4.0%** for TY2025 (`KRS 141.020(2)`, `Form 740 line 12`, `Packet Instructions p. 1`).
  - Family Size Tax Credit thresholds updated to 2025 federal poverty levels (`$15,650` / `$21,150` / `$26,650` / `$32,150`, max 133% cutoff `$42,760` for family size 4+) (`Schedule ITC p. 2`, `Packet Instructions p. 1`).
  - IRC conformity date updated to Dec. 31, 2024 by `HB 775` (`KRS 141.010(21)`, `Packet Instructions p. 1`).

## Open questions

- None for Tier 1 full-year resident Form 740 rules; note that if `t4a-fed-2025` applies any post-2024 federal OBBBA deductions (e.g., enhanced senior deduction, overtime, tips), those sit on federal Schedule 1-A (`us.f1040.l13b`) below Federal AGI (`us.f1040.l11a`) so Form 740 line 5 is unaffected, while any post-2024 items affecting AGI itself would trigger KY IRC Dec. 31, 2024 nonconformity.

## Verification Log

- **Source & Hash Verification**: Verified all 11 sources in `research/sources/ky-2025.toml` (`ky-dor.f740-instructions.2025`, `ky-dor.f740.2025`, `ky-dor.sch-m.2025`, `ky-dor.sch-p.2025`, `ky-dor.sch-itc.2025`, `ky-dor.f740-np-instructions.2025`, `ky-dor.std-deduction.2025`, `ky-leg.krs141-019.2025`, `ky-leg.krs141-020.2025`, `ky-leg.krs141-066.2025`, `ky-leg.krs141-081.2025`) via `cargo xtask fetch-sources --filter ky-2025.toml` against `$T4A_CACHE_DIR`.
- **Primary Source Audit (`pymupdf` & HTML)**: Independently verified from cached primary sources:
  - **Rate & Standard Deduction**: Verified TY2025 **4.0%** flat rate (`Form 740` line 12; `Packet Instructions` printed p. 1 [PDF p. 3], p. 11; `KRS 141.020(2)(e)`) and **`$3,270`** standard deduction (`Form 740` line 10; `Packet Instructions` printed p. 1, p. 11; `ky-dor.std-deduction.2025.html`; `KRS 141.081`).
  - **Schedule M & Schedule P**: Verified U.S. government bond interest subtraction (`Schedule M` line 8; `KRS 141.019(1)(a)`), Social Security & Tier 1 RRB exclusion (`Schedule M` line 10; `KRS 141.019(1)(e)`), and **`$31,110`** per-taxpayer pension income exclusion (`Schedule M` line 9; `Schedule P`; `KRS 141.019(1)(g)(1)(b)`), plus pre-1998 govt service / Tier 2 RRB `Unsupported` boundary.
  - **Schedule ITC Section B & Section C**: Verified Section B personal tax credits (`$40` age 65+ on/before 12/31/2025, `$40` blind on 12/31/2025, `$20` KY National Guard on 12/31/2025; `$100` per-person / `$200` MFJ caps; `Schedule ITC p. 2`, `KRS 141.020(3)`). Verified all 40 inclusive MGI bounds across Family Sizes 1–4+ (`$15,650`/`$21,150`/`$26,650`/`$32,150` FPL thresholds; `$20,815`/`$28,130`/`$35,445`/`$42,760` 133% cutoffs; `100%`–`10%` bands) directly against `ky-dor.sch-itc.2025` p. 2 and `KRS 141.066`.
  - **Local Tax & IRC Date**: Verified local occupational/license tax exclusion from Form 740 line 31a (`Packet Instructions p. 14`) and Dec. 31, 2024 IRC conformity date (`HB 775`, `Packet Instructions` printed p. 1).
- **Z3 Formal Schema & Param Check**: Verified `crates/t4a-states-2025/params/ky.toml` parses cleanly via `tomllib` and `python formal/z3/verify_brackets.py` passes `[PASS]` for all 5 filing statuses on `[flat_tax]` (`rate = "4"`).
- **Federal & Fixture Verification**: Ran `t4a check` against `t4a-fed-2025` (`jurisdictions = ["us"]`) for all 5 `ky` fixtures — all 5 passed with 0 unread facts and exact federal line matches, and independently verified all KY lines, Family Size Tax Credit 70% band (`$35,000` MGI, Size 4 -> `$888`), rounding (`$71,730 * 4% = $2,869.20 -> $2,869`, `$10,620 * 4% = $424.80 -> $425`, `$102,730 * 4% = $4,109.20 -> $4,109`, `$296,730 * 4% = $11,869.20 -> $11,869`), and `expected_unsupported = ["ky.local_tax"]`. Added explicit Check 3 / Check 8 conformance guarantees.

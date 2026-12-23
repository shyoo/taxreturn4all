# Iowa Resident Individual Income Tax (Form IA 1040) — TY2026

| | |
|---|---|
| Form | `ia.ia1040` (`ia1040`, supported by IA 1040 Schedule 1) |
| Sources | **2026 Primary:** `ia-leg.code-422-5.2026`, `ia-leg.code-422-7.2026`, `ia-leg.code-422-12.2026`, `ia-dor.wh-formula.2026`, `ia-dor.ia1040es.2026`, `ia-dor.iaw4.2026`, `ia-dor.obbba-withholding.2026`<br>**Baseline Structural Reference (pending 2026 IA 1040 form release):** `ia-dor.ia1040-instructions.2025`, `ia-dor.ia1040.2025` |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Tier 1 full-year Iowa resident monetary core: Form IA 1040 starting from **Federal Taxable Income** (`ia.ia1040.l2 = us.f1040.l15` or computed FTI under rolling IRC conformity), Schedule 1 modifications (`ia.sch1.l1b` U.S. securities interest subtraction under `§ 422.7(1)`, `ia.sch1.l5b` Social Security benefits exclusion under `§ 422.7(8)`, `ia.sch1.l7b` qualifying retirement income exclusion for age 55+/disabled/surviving spouse under `§ 422.7(19)`), **TY2026 `3.8%` flat tax** (`ia.ia1040.l5`, `Iowa Code § 422.5(1)(a)`), Step 3 personal/dependent/65+/blind exemption credits (`$40`/`$80`/`$20`, `Iowa Code § 422.12(2)(a)`), Iowa withholding/estimated payments (`ia.ia1040.l28`, `l29`), and `ia.summary.*`. Explicit `Unsupported` boundaries: School District Surtax and county EMS Surtax (`ia.school_district_surtax`), nonresident/part-year Schedule IA 126 (`ia.nonresident`), out-of-state credit IA 130 (`ia.other_state_credit`), low-income exemption / `4.3%` alternate tax (`ia.alternate_tax`, guarded when net income plus add-backs does not clearly exceed statutory thresholds `$9,000`/`$13,500`/`$24,000`/`$32,000` or alternate tax might benefit), K-12 tuition & textbook credit (`§ 422.12(2)(b)`), IA 148 credits, IA EITC, and IRC pre-2021 depreciation/§ 179/§ 163(j) nonconformity items. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | Must match federal return (`single` \| `mfj` \| `mfs` \| `hoh` \| `qss`) | `ia-leg.code-422-5.2026` (`§ 422.5(11)`) |
| `us.f1040.l9`, `l10`, `l11b`, `l12e`, `l13a`, `l13b`, `l15` | Money | Federal total income (`1a`), adjustments (`1b`), AGI (`1c`, prefer `l11b`), std/itemized deduction (`1d`: 2026 std `$16,100`/`$24,150`/`$32,200` + extra `$1,650`/`$2,050`), QBI (`1e`), Schedule 1-A (`l13b`, incl. `us.sch1a.l37` senior deduction), and FTI (`l2`) | `ia-dor.iaw4.2026`; `ia-dor.obbba-withholding.2026`; `ia-dor.ia1040.2025` Lines 1–2 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits on federal return | `ia-leg.code-422-7.2026` (`§ 422.7(8)`) |
| `us.1099-int.*.box3` | Money | Interest from direct U.S. government securities (included in FTI) | `ia-leg.code-422-7.2026` (`§ 422.7(1)`) |
| `us.1099-r.*.boxes` | Struct | Retirement plan distributions (`box2a` taxable amount, `box7` code; code `"D"` nonqualified annuities excluded) | `ia-leg.code-422-7.2026` (`§ 422.7(19)`); `ia-dor.ia1040-instructions.2025` pp. 67–68 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth for age 55+ retirement exclusion (age 55 by `2026-12-31`, i.e., `dob <= 1971-12-31`) and age 65+ `$20` credit (age 65 on/before `2027-01-01`, i.e., `dob <= 1962-01-01`) | `ia-leg.code-422-7.2026` (`§ 422.7(19)`); `ia-leg.code-422-12.2026` (`§ 422.12`) |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind at end of 2026 (`$20` credit) | `ia-leg.code-422-12.2026` (`§ 422.12(2)(a)`) |
| `us.taxpayer.is_disabled`, `us.spouse.is_disabled` | Bool | Disabled for retirement income exclusion (if under 55) | `ia-leg.code-422-7.2026` (`§ 422.7(19)`) |
| `us.person.<n>.*` | Struct | Federal dependents claimed (`$40` dependent credit each) | `ia-leg.code-422-12.2026` (`§ 422.12(2)(a)`) |
| `ia.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview` |
| `ia.local_tax_applicable` | Bool | Whether taxpayer resides in a district imposing School District Surtax or EMS Surtax | `ia-dor.ia1040.2025` Line 19 baseline |
| `ia.other_state_credit_claimed` | Bool | Claiming Schedule IA 130 Out-of-State Tax Credit | `ia-dor.ia1040.2025` Line 15 baseline |
| `ia.estimated_payments` | Money | 2026 Iowa estimated tax and other payments | `ia-dor.ia1040es.2026`; `ia-dor.ia1040.2025` Line 29 |
| `us.w2.*.box15`, `.box17` | String / Money | Employer state (`"IA"`) and IA state income tax withheld | `ia-dor.ia1040.2025` Line 28 baseline |
| `us.1099-*.state` / withholding | Money | IA income tax withheld on Forms 1099 / W-2G matching `"IA"` | `ia-dor.ia1040.2025` Line 28 baseline |
| `ia.unsupported.*` | Any | Escape-hatch marker for out-of-scope Iowa adjustments/credits | Engine boundary convention |

## Lines

All dollar amounts are rounded to whole dollars (`ROUND_HALF_UP`, `$0.50` rounds up).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ia.ia1040.l1a` | Federal total income | `us.f1040.l9` | dollars | `ia-dor.ia1040.2025` Line 1a baseline |
| `ia.ia1040.l1b` | Federal adjustments to income | `us.f1040.l10` | dollars | `ia-dor.ia1040.2025` Line 1b baseline |
| `ia.ia1040.l1c` | Federal adjusted gross income | `us.f1040.l11b` (fallback `l11a`) | dollars | `ia-dor.ia1040.2025` Line 1c baseline |
| `ia.ia1040.l1d` | Standard or itemized deductions | `us.f1040.l12e` (`2026` fed std `$16,100`/`$24,150`/`$32,200` + extra `$1,650`/`$2,050`, or itemized) | dollars | `ia-dor.iaw4.2026`; `ia-dor.ia1040.2025` Line 1d |
| `ia.ia1040.l1e` | Qualified business income deduction | `us.f1040.l13a` | dollars | `ia-dor.ia1040.2025` Line 1e baseline |
| `ia.ia1040.l1f` | Enhanced Deduction for Seniors (Sch. 1-A l37) | `us.sch1a.l37` (tracked for low-income/alternate-tax addback; reflected inside `l2` via `l13b`) | dollars | `ia-dor.obbba-withholding.2026`; `ia-dor.ia1040-instructions.2025` p. 9 |
| `ia.ia1040.l2` | Federal taxable income | `us.f1040.l15` (if `> 0`), else `l11b - l12e - l13a - l13b - us.f1040.charity_non_itemizer` (signed; conforms to `IRC § 63`) | dollars | `ia-leg.code-422-7.2026`; `ia-dor.ia1040es.2026` Line 1 |
| `ia.sch1.l1b` | U.S. government securities interest subtraction | $\sum \text{us.1099-int.*.box3}$ | dollars | `ia-leg.code-422-7.2026` (`§ 422.7(1)`); `ia-dor.ia1040.2025` Sch. 1 |
| `ia.sch1.l5b` | Social Security benefits subtraction | `us.f1040.l6b` | dollars | `ia-leg.code-422-7.2026` (`§ 422.7(8)`) |
| `ia.sch1.l7b` | IRA/Pension/Railroad Retirement exclusion | $\sum$ qualifying `us.1099-r.*.box2a` (excl. code `"D"`) if owner is age 55+ on `2026-12-31`, disabled, or surviving spouse; plus RRB Tier 1/2 | dollars | `ia-leg.code-422-7.2026` (`§ 422.7(19)`); `ia-dor.ia1040-instructions.2025` pp. 67–68 |
| `ia.sch1.l21` | Net Iowa modifications | `additions - subtractions` (`- (ia.sch1.l1b + ia.sch1.l5b + ia.sch1.l7b)` in Tier 1) | dollars | `ia-dor.ia1040.2025` Sch. 1 Line 21 baseline |
| `ia.ia1040.l3` | Net Iowa modifications | `ia.sch1.l21` | dollars | `ia-dor.ia1040es.2026` Line 2; `ia-dor.ia1040.2025` Line 3 |
| `ia.ia1040.l4` | Iowa taxable income | `ia.ia1040.l2 + ia.ia1040.l3` | dollars | `ia-dor.ia1040es.2026` Line 3; `ia-dor.ia1040.2025` Line 4 |
| `ia.ia1040.l5` | Iowa tax (`3.8%`) | `round_dollars(max(0, ia.ia1040.l4) * 3.8%)` (`0.038`) | dollars | `ia-leg.code-422-5.2026` (`§ 422.5(1)(a)`); `ia-dor.wh-formula.2026`; `ia-dor.ia1040es.2026` Line 4 |
| `ia.ia1040.l7` | Total tax | `ia.ia1040.l5 + ia.ia1040.l6` (`l6 = $0` in Tier 1) | dollars | `ia-dor.ia1040.2025` Line 7 baseline |
| `ia.step3.a` | Personal exemption credit | `$80` (`2 * $40`) if `mfj` or `hoh`, else `$40` (`1 * $40`) | dollars | `ia-leg.code-422-12.2026` (`§ 422.12(2)(a)`); `ia-dor.wh-formula.2026` |
| `ia.step3.b` | Additional 65+ or blind credit | `$20` × count of (`taxpayer >= 65 on/before 2027-01-01`, `taxpayer blind`, `mfj && spouse >= 65`, `mfj && spouse blind`) | dollars | `ia-leg.code-422-12.2026` (`§ 422.12(2)(a)`) |
| `ia.step3.c` | Dependent exemption credit | `$40` × count of federal dependents | dollars | `ia-leg.code-422-12.2026` (`§ 422.12(2)(a)`) |
| `ia.ia1040.l8` | Total exemption credit | `ia.step3.a + ia.step3.b + ia.step3.c` | dollars | `ia-dor.ia1040es.2026` Line 5; `ia-dor.ia1040.2025` Line 8 |
| `ia.ia1040.l11` | Total Credits | `ia.ia1040.l8 + ia.ia1040.l9 + ia.ia1040.l10` (`$0` tuition/IA 148 in Tier 1) | dollars | `ia-dor.ia1040.2025` Line 11 baseline |
| `ia.ia1040.l12` | Balance after nonrefundable credits | `max(0, ia.ia1040.l7 - ia.ia1040.l11)` | dollars | `ia-dor.ia1040es.2026` Line 6; `ia-dor.ia1040.2025` Line 12 |
| `ia.ia1040.l19` | School district / EMS surtax | `$0` when `ia.local_tax_applicable = false`; `Unsupported` (`ia.school_district_surtax`) otherwise | dollars | `ia-dor.ia1040.2025` Line 19 baseline |
| `ia.ia1040.l20` | Total state tax and local surtax | `ia.ia1040.l18 + ia.ia1040.l19` (`l18 = l12` in Tier 1) | dollars | `ia-dor.ia1040.2025` Line 20 baseline |
| `ia.ia1040.l22` | Total state tax, local tax, and contributions | `ia.ia1040.l20 + ia.ia1040.l21` | dollars | `ia-dor.ia1040.2025` Line 22 baseline |
| `ia.ia1040.l28` | Iowa income tax withheld | $\sum$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"IA"`) | dollars | `ia-dor.ia1040.2025` Line 28 baseline |
| `ia.ia1040.l29` | Estimated and other payments | `ia.estimated_payments` | dollars | `ia-dor.ia1040.2025` Line 29 baseline |
| `ia.ia1040.l30` | Total refundable credits and payments | `ia.ia1040.l28 + ia.ia1040.l29` | dollars | `ia-dor.ia1040.2025` Line 30 baseline |
| `ia.ia1040.l31a` / `l32` | Amount overpaid / Refunded | `max(0, ia.ia1040.l30 - ia.ia1040.l22)` | dollars | `ia-dor.ia1040.2025` Lines 31a, 32 baseline |
| `ia.ia1040.l34` / `l37` | Amount of tax you owe | `max(0, ia.ia1040.l22 - ia.ia1040.l30)` | dollars | `ia-dor.ia1040.2025` Lines 34, 37 baseline |
| `ia.summary.agi` | Iowa Federal AGI reference | `ia.ia1040.l1c` | dollars | `ia-dor.ia1040.2025` Line 1c |
| `ia.summary.taxable_income` | Iowa taxable income | `max(0, ia.ia1040.l4)` | dollars | `ia-dor.ia1040.2025` Line 4 |
| `ia.summary.total_tax` | Iowa total tax after credits | `ia.ia1040.l20` | dollars | `ia-dor.ia1040.2025` Line 20 |
| `ia.summary.refund_or_owed` | Net refund (+) or amount owed (-) | `ia.ia1040.l30 - ia.ia1040.l22` | dollars | `ia-dor.ia1040.2025` Lines 31a, 34 |
| `ia.scope` | Scope guard | Emits `Unsupported` for `ia.nonresident`, `ia.school_district_surtax`, `ia.other_state_credit`, `ia.alternate_tax` boundary, and `ia.unsupported.*` | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **Rolling IRC Conformity & OBBBA (P.L. 119-21) Flow-Through (`ia-dor.obbba-withholding.2026`, `ia-dor.iaw4.2026`):**
   - Because `Iowa Code § 422.7` starts from federal taxable income (`IRC § 63`) under rolling conformity, **TY2026 federal deductions flow automatically into `ia.ia1040.l2`**, including: 2026 federal standard deductions (`$16,100` Single/MFS, `$24,150` HOH, `$32,200` MFJ/QSS, plus `$1,650`/`$2,050` age/blind extra amounts), P.L. 119-21 Schedule 1-A deductions (`IRC § 224` tips, `§ 225` overtime, `§ 163(h)(4)` car loan interest, and the `$6,000`/`$12,000` enhanced senior deduction on `us.sch1a.l37`), and `IRC § 170(p)` non-itemizer charity (`us.f1040.charity_non_itemizer`).
2. **Low-Income Exemption & `4.3%` Alternate Tax Boundary (`ia-leg.code-422-5.2026` §§ 422.5(2)–(3)):**
   - Under `Iowa Code § 422.5(2)–(3)`, net income for the low-income exemption (`$9,000` Single under 65; `$13,500` HOH/MFJ/MFS/QSS under 65; `$24,000` Single age 65+; `$32,000` non-single age 65+) and the **`4.3%`** alternate tax / tax reduction worksheet adds back excluded Social Security (`§ 422.7(8)`), pension/retirement exclusions (`§ 422.7(19)`), federal QBI/std/itemized/Schedule 1-A/charitable deductions, and applies combined income rules for MFS. When statutory alternate-tax net income is `> $0` and falls in the low-income / alternate-tax benefit zone (so alternate tax or tax reduction could reduce computed tax below `ia.ia1040.l12 > $0`), Tier 1 emits `Unsupported` (`ia.alternate_tax`) rather than overcharging tax. At `$0` income, computed tax is already `$0`, so no `Unsupported` is emitted.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`ia-single-w2`) | Single full-year IA resident (`ia.local_tax_applicable = false`); W-2 `$75,000`, IA withheld `$2,200`; 2026 fed std ded `$16,100`, FTI `$58,900` | `ia.ia1040.l1c = 75000`, `l2 = 58900`, `l4 = 58900`, `l5 = 2238` (`58900 * 0.038 = 2238.20`), `l8 = 40`, `l12 = 2198`, `ia.summary.refund_or_owed = 2` |
| Synthetic TY2026 MFJ Dependents (`ia-mfj-dependents`) | MFJ full-year IA residents (`ia.local_tax_applicable = false`); W-2 `$110,000`, IA withheld `$2,800`; 2 dependents; 2026 fed std ded `$32,200`, FTI `$77,800` | `ia.ia1040.l2 = 77800`, `l4 = 77800`, `l5 = 2956` (`77800 * 0.038 = 2956.40`), `l8 = 160` (`$80 + $80`), `l12 = 2796`, `ia.summary.refund_or_owed = 4` |
| Synthetic TY2026 Senior Retirement (`ia-senior-retirement-ss`) | Single full-year IA resident age 68 (`dob = 1958-04-10`, `ia.local_tax_applicable = false`); 1099-R pension `$45,000` (code 7), W-2 `$42,000`, SSA-1099 `$24,000` (`us.f1040.l6b = 20400`), IA withheld `$1,800` | `us.f1040.l11b = 107400`, `us.f1040.l12e = 18150` (`16100 + 2050`), `us.sch1a.l37 = 4056`, `ia.ia1040.l2 = 85194`, `ia.sch1.l5b = 20400`, `ia.sch1.l7b = 45000`, `ia.ia1040.l4 = 19794`, `l5 = 752` (`19794 * 0.038 = 752.172`), `l8 = 60`, `l12 = 692`, `ia.summary.refund_or_owed = 1108` |
| Synthetic TY2026 Investor (`ia-investor-treasury-interest`) | Single full-year IA resident (`ia.local_tax_applicable = false`); W-2 `$80,000`, 1099-INT box1 `$6,000` + box3 `$4,000`, LTCG `$20,000`, IA withheld `$3,000`; 2026 fed std ded `$16,100`, FTI `$93,900` | `us.f1040.l11b = 110000`, `l2 = 93900`, `ia.sch1.l1b = 4000`, `l4 = 89900`, `l5 = 3416` (`89900 * 0.038 = 3416.20`), `l8 = 40`, `l12 = 3376`, `ia.summary.refund_or_owed = -376` |
| Synthetic TY2026 Surtax Boundary (`ia-high-earner-surtax-boundary`) | MFJ full-year IA resident (`ia.local_tax_applicable = true`), W-2 `$300,000`, FTI `$267,800`, IA withheld `$10,000` | `ia.ia1040.l4 = 267800`, `l5 = 10176` (`267800 * 0.038 = 10176.40`), `l8 = 80`, `l12 = 10096`; `expected_unsupported = ["ia.school_district_surtax"]` |

## Changes from prior year

- **Tax Rate (`ia-leg.code-422-5.2026`, `ia-dor.wh-formula.2026`, `ia-dor.ia1040es.2026`):** Flat individual income tax rate remains **`3.8%`** (`0.038`) for TY2026 (completed phase-down enacted in SF 2442 / `Iowa Code § 422.5(1)(a)`).
- **Federal Starting Point & Rolling Conformity (`ia-dor.iaw4.2026`, `ia-dor.obbba-withholding.2026`):** Incorporates TY2026 federal standard deductions (`$16,100` Single/MFS, `$24,150` HOH, `$32,200` MFJ/QSS, plus `$1,650`/`$2,050` age/blind extra amounts) and rolling conformity to P.L. 119-21 deductions (tips, overtime, car loan interest, senior enhanced deduction) and `IRC § 170(p)`.
- **Exemption Credits (`ia-leg.code-422-12.2026`):** Unchanged (`$40` single/MFS/QSS, `$80` MFJ/HOH, `$40` per dependent, `$20` age 65+ on/before `2027-01-01` or blind).

## Open questions

- **2026 Form IA 1040 / IA 1040 Instructions Release:** Awaiting final 2026 Form IA 1040 to confirm whether Line `1a`–`1f` / Line `2` labels remain identical after addition of `IRC § 170(p)` non-itemizer charity in 2026 Federal Form 1040 (`ia-leg.code-422-7.2026` and `ia-dor.ia1040es.2026` already confirm FTI as Line 1 / starting point).

## Verification log

- **2026-11-26 (Independent Stage B review):**
  - `cargo xtask fetch-sources --filter ia-2026`: verified 7/7 pinned sources (`ia-leg.code-422-5.2026`, `ia-leg.code-422-7.2026`, `ia-leg.code-422-12.2026`, `ia-dor.wh-formula.2026`, `ia-dor.ia1040es.2026`, `ia-dor.iaw4.2026`, `ia-dor.obbba-withholding.2026`) and valid publisher codes (`IA-Legislature`, `IA-DOR`); `cargo xtask pii-scan` clean.
  - Audited cached primary sources directly: confirmed **`3.8%`** flat rate (`§ 422.5(1)(a)`, `IA 1040ES`, `Withholding Formula`), `$9,000`/`$13,500`/`$24,000`/`$32,000` low-income thresholds and **`4.3%`** alternate tax (`§ 422.5(2)–(3)`), FTI starting point and Schedule 1 exclusions (`§ 422.7(1), (8), (19)`), `$40`/`$80`/`$20` exemption credits (`§ 422.12(2)(a)`), 2026 federal std deduction & rolling OBBBA conformity (`IA W-4`, `ia-dor.obbba-withholding.2026`), and fixed filing-status subsection citation from `§ 422.5(10)` to **`§ 422.5(11)`**.
  - Recomputed all 5 worked examples (`ia-single-w2`, `ia-mfj-dependents`, `ia-senior-retirement-ss`, `ia-investor-treasury-interest`, `ia-high-earner-surtax-boundary`) independently in Python `Decimal` (`ROUND_HALF_UP`): exact match.

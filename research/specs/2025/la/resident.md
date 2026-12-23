# Form IT-540: Louisiana Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `it540` (with Schedule E adjustments) |
| Sources | `la-ldor.it540.2025`, `la-ldor.it540i.2025`, `la-leg.act11-2024-3es.2024`, `la-ldor.it540b.2025`, `la-ldor.it540bi.2025` |
| Author | Worker W2b-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W2b-B2) |
| Scope | **Tier 1 supported:** Full-year Louisiana resident filing Form IT-540 (`la.residency = full_year_resident`), starting from Federal AGI (`us.f1040.l11b` / `l11a`), Schedule E additions/exemptions for U.S. Government obligations (`01E`), qualifying public retirement (`02E`–`05E`), age-65+ annual retirement income exemption up to `$12,000` per qualifying taxpayer (`06E`), and 100% Social Security exemption (`07E`), tripled Louisiana standard deduction (`$12,500` Single/MFS; `$25,000` MFJ/HoH/QSS), excess federal medical/dental itemized deduction (Lines 9A–9D), flat **3%** tax rate (Line 11), Louisiana Earned Income Credit (`5%` of Federal EIC, Line 16), Louisiana W-2/1099 withholding (Line 27), prior-year credit forward (Line 28), and estimated/extension payments (Lines 29–30). **Explicitly `Unsupported` boundaries:** Nonresident and part-year resident returns (Form IT-540B, `la.residency != full_year_resident`); Credit for taxes paid to other states (`la.other_state_credit_claimed`, Schedule C Line 1 / Form R-10606) and all Schedule C Priority 1 credits (Codes `100`–`199`); Refundable & Nonrefundable Child Care / School Readiness credits (Lines 14–15, Schedule J Lines 1–5); Schedule F Priority 2 credits (Codes `52F`–`80F`); Schedule J Priority 3 credits (Codes `202`–`599`); Schedule I Priority 4 credits (Codes `50F`–`51F`); Consumer Use Tax (Line 23A); Electric & Hybrid Vehicle Road Usage Fee (Line 23B / Form R-19000A); Schedule D donations (Line 35) & additional donations (Lines 40–42); underpayment/delinquent penalties and interest (Lines 33, 43–46); and specialized Schedule E additions/exemptions (`2A`–`2E`, `08E`–`49E`) or `la.unsupported.*` marker keys. |

## Summary of TY2025 Structural Reform (Act 11 of 2024 3rd Ex. Sess.)

1. **Flat 3% Individual Income Tax Rate:** Enacted by Act 11 (HB 10) of the 2024 Third Extraordinary Session (`La. R.S. 47:32(A)`), replacing the prior graduated `1.85% / 3.5% / 4.25%` brackets effective for tax years beginning on or after January 1, 2025 (`IT540i (2025) p.1, What's New; p.2, Line 11`).
2. **Tripled Louisiana Standard Deduction & Repeal of Personal/Dependent Exemptions:** Under `La. R.S. 47:294(A)`, the standard deduction is `$12,500` for Single and Married Filing Separately, and `$25,000` for Married Filing Jointly, Head of Household, and Qualifying Surviving Spouse (`IT540i (2025) p.2, Line 8`). Act 11 repealed the prior `$1,000` additional exemptions for dependents, age 65+, and blindness (`IT540i (2025) p.1, What's New`).
3. **Excess Federal Itemized Deduction Restricted to Medical & Dental Expenses:** Lines 9A–9D allow an excess itemized deduction equal to `max(0, Federal Schedule A Line 4 medical/dental deduction - Federal Standard Deduction)` (`IT540 (2025) p.2, Lines 9A–9D`; `IT540i (2025) p.2`). Non-medical federal itemized deductions do not produce an excess deduction on Line 9D.
4. **Increased Age-65+ Retirement Exemption:** Under `La. R.S. 47:44.1(A)` as amended by Act 11, Schedule E Code `06E` exempts up to **`$12,000`** (increased from `$6,000`) of annual pension/annuity/IRA retirement income per taxpayer age 65 or older (`IT540i (2025) p.1, What's New; p.6, Code 06E`). Social Security benefits taxed federally (`1040 Line 6b`) remain 100% exempt (`Code 07E`).

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `id.taxpayer.name.*`, `id.taxpayer.ssn`, `id.taxpayer.dob` | Identity | Taxpayer name, SSN/ITIN, date of birth | IT-540 p.1; IT540i p.2 |
| `id.spouse.name.*`, `id.spouse.ssn`, `id.spouse.dob` | Identity | Spouse name, SSN/ITIN, date of birth (joint returns) | IT-540 p.1; IT540i p.2 |
| `id.taxpayer.street`, `city`, `state`, `zip` | Identity | Present home address | IT-540 p.1 |
| `id.dependent.N.*` | Identity | Dependent names, SSNs, relationships, DOBs (up to 8 on face; Line 6B) | IT-540 p.1; IT540i p.2 |

### Federal Computation & Source Document Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single` (1), `mfj` (2), `mfs` (3), `hoh` (4), `qss` (5) — must match federal | IT-540 p.1; IT540i p.2, Lines 1–5 |
| `us.taxpayer.dob` | Date | Used to determine age 65 or older on Dec. 31, 2025 (Line 6A, Code 06E) | IT-540 p.1; IT540i p.2, p.6 |
| `us.spouse.dob` | Date | Used to determine spouse age 65 or older on Dec. 31, 2025 (Line 6A, Code 06E) | IT-540 p.1; IT540i p.2, p.6 |
| `us.dependents.count` | Integer (derived federal node) | Total dependents claimed on federal return (Line 6B informational) | IT-540 p.1; IT540i p.2 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money (derived federal node) | Federal Adjusted Gross Income | IT-540 p.2 Line 7; Sch E Line 1 |
| `us.f1040.itemizes` | Boolean (derived federal node) | Whether federal return itemized deductions (driven by `us.itemizes_deductions`, `us.scha.itemize_election`, `us.spouse.itemizes_separate`, or `us.scha.l17 > us.std_deduction.total`; never set directly in fixture `[facts]`) | IT-540 p.2, Lines 9A–9D |
| `us.scha.l17` | Money (derived federal node) | Total federal itemized deductions (Line 9A) | IT540i p.2, Line 9A |
| `us.scha.l4` | Money (derived federal node) | Allowable federal itemized medical & dental expenses (Line 9B) | IT540i p.2, Line 9B |
| `us.f1040.l4b` | Money (derived federal node) | Taxable IRA distributions (Schedule E Code 06E Worksheet) | IT540i p.6, Code 06E |
| `us.f1040.l5b` | Money (derived federal node) | Taxable pensions and annuities (Schedule E Code 06E Worksheet) | IT540i p.6, Code 06E |
| `us.f1040.l6b` | Money (derived federal node) | Taxable Social Security benefits (Schedule E Code 07E) | IT540i p.6, Code 07E |
| `us.f1040.l27a` | Money (derived federal node) | Federal Earned Income Credit (LA EIC basis) | IT-540 p.15; IT540i p.3, Line 16 |
| `us.1099-int.*.box3` | Money | U.S. Savings Bonds & Treasury obligation interest included in AGI (Code 01E) | IT540i p.6, Code 01E |
| `us.1099-r.*.{owner,box2a}` | Money | Owner-level taxable pension/IRA amounts for Code 06E Worksheet | IT540i p.6, Code 06E |
| `us.w2.*.box15`, `us.w2.*.box17` | String/Money | W-2 state code (`"LA"`) and Louisiana income tax withheld | IT-540 p.3, Line 27 |
| `us.1099-*.state` / withholding | String/Money | 1099/W-2G Louisiana income tax withheld (`"LA"`) | IT-540 p.3, Line 27 |

### State Interview & Override Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `la.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | `register_tier1_resident_interview`; IT540i p.2 |
| `la.estimated_payments` | Money | 2025 Louisiana estimated tax payments (Line 29) | IT-540 p.3, Line 29 |
| `la.credit_forward_2024` | Money | 2024 overpayment credited forward to 2025 (Line 28) | IT-540 p.3, Line 28 |
| `la.extension_payment` | Money | 2025 extension payment made with Form R-2868V (Line 30) | IT-540 p.3, Line 30 |
| `la.other_state_credit_claimed` | Boolean | True if claiming credit for taxes paid to another state (Schedule C Line 1) | `register_tier1_resident_interview`; IT540i p.4 |
| `la.sche.exempt_public_retirement_taxpayer` | Money | Taxpayer retirement benefits exempt under Codes `02E`–`05E` (LASERS, TRSL, Federal, other LA public plans) | IT540i p.6, Codes 02E–05E |
| `la.sche.exempt_public_retirement_spouse` | Money | Spouse retirement benefits exempt under Codes `02E`–`05E` | IT540i p.6, Codes 02E–05E |
| `la.unsupported.*` | Any | Explicit trigger keys for out-of-scope schedules/credits (e.g., `la.unsupported.schedule_j`) | Engine scope boundary |

## Lines

### Schedule E — Adjustments to Income (`la.sche.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `la.sche.l1` | Federal Adjusted Gross Income | `us.f1040.l11b` (fallback `us.f1040.l11a`); may be negative on Sch E Line 1 | whole dollars | IT-540 Sch E Line 1; IT540i p.5 |
| `la.sche.l2a` | Interest & dividend income from other states (post-1980) | Tier 1 default `$0` unless non-LA municipal obligation input triggers `Unsupported` | whole dollars | IT-540 Sch E Line 2A; IT540i p.5 |
| `la.sche.l3` | Total | `max(0, la.sche.l1 + la.sche.l2a + ...)` (may not be less than zero) | whole dollars | IT-540 Sch E Line 3; IT540i p.6 |
| `la.sche.code_01e` | Interest and dividends on U.S. government obligations | $\Sigma$ `us.1099-int.*.box3` (net of any reported adjustments) included in AGI | whole dollars | IT-540 Sch E Code 01E; IT540i p.6 |
| `la.sche.code_02e_05e` | LA public & federal retirement benefits | `la.sche.exempt_public_retirement_taxpayer + la.sche.exempt_public_retirement_spouse` | whole dollars | IT-540 Sch E Codes 02E–05E; IT540i p.6 |
| `la.sche.code_06e` | Annual retirement income exemption for taxpayers 65 or older | Per-taxpayer age $\ge 65$: $\min(\max(0, \text{taxable 1099-R IRA/pension} - \text{Codes 02E–05E}), \$12,000)$; MFJ sums qualifying taxpayer + qualifying spouse (up to `$24,000` combined) | whole dollars | IT-540 Sch E Code 06E Worksheet; IT540i p.6; La. R.S. 47:44.1(A) |
| `la.sche.code_07e` | Taxable amount of Social Security | `us.f1040.l6b` | whole dollars | IT-540 Sch E Code 07E; IT540i p.6 |
| `la.sche.l4h` | Exempt income total | `code_01e + code_02e_05e + code_06e + code_07e` | whole dollars | IT-540 Sch E Line 4H; IT540i p.9 |
| `la.sche.l5` | Louisiana Adjusted Gross Income | `max(0, la.sche.l3 - la.sche.l4h)` | whole dollars | IT-540 Sch E Line 5; IT540i p.9 |

### Form IT-540 Main Return (`la.it540.*`) & Summary (`la.summary.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `la.it540.l7` | Federal / Louisiana Adjusted Gross Income | If Schedule E adjustments/exemptions non-zero: `la.sche.l5`; else `max(0, us.f1040.l11b / l11a)` | whole dollars | IT-540 p.2 Line 7; IT540i p.2 |
| `la.it540.l8` | Louisiana Standard Deduction | `$12,500` if `single` or `mfs`; `$25,000` if `mfj`, `hoh`, or `qss` | whole dollars | IT-540 p.2 Line 8; IT540i p.2; La. R.S. 47:294(A) |
| `la.it540.l9a` | Federal Itemized Deductions | `us.scha.l17` if `us.f1040.itemizes`, else `$0` (blank) | whole dollars | IT-540 p.2 Line 9A; IT540i p.2 |
| `la.it540.l9b` | Federal Itemized Deduction for Medical and Dental Expenses | `us.scha.l4` if `us.f1040.itemizes`, else `$0` (blank) | whole dollars | IT-540 p.2 Line 9B; IT540i p.2 |
| `la.it540.l9c` | Federal Standard Deduction | If `us.f1040.itemizes`: `$15,750` (Single/MFS), `$31,500` (MFJ/QSS), `$23,625` (HoH); else `$0` | whole dollars | IT-540 p.2 Line 9C; IT540i p.2 |
| `la.it540.l9d` | Excess Federal Itemized Deductions | If `us.f1040.itemizes`: `max(0, l9b - l9c)`; else `$0` | whole dollars | IT-540 p.2 Line 9D; IT540i p.2 |
| `la.it540.l10` | Your Louisiana Taxable Income | `max(0, l7 - l8 - l9d)` | whole dollars | IT-540 p.2 Line 10; IT540i p.2 |
| `la.it540.l11` | Your Louisiana Income Tax | `eval_flat_tax(l10, 3%).round_dollars()` (`l10 * 0.03` rounded to nearest dollar) | whole dollars | IT-540 p.2 Line 11; IT540i p.2; La. R.S. 47:32(A) |
| `la.it540.l12` | Nonrefundable Priority 1 Credits | `$0` in Tier 1 (`Unsupported` if `la.other_state_credit_claimed` or Sch C codes claimed) | whole dollars | IT-540 p.2 Line 12; Sch C |
| `la.it540.l13` | Tax Liability After Nonrefundable Priority 1 Credits | `max(0, l11 - l12)` (or `$0` if not required to file federal return) | whole dollars | IT-540 p.2 Line 13; IT540i p.2 |
| `la.it540.l16` | Earned Income Credit | `(us.f1040.l27a * 0.05).round_dollars()` (`5%` of Federal EIC) | whole dollars | IT-540 p.2 Line 16 & p.15; IT540i p.3; La. R.S. 47:297.8 |
| `la.it540.l18` | Total Refundable Priority 2 Credits | `l14 + l15 + l16 + l17` (`= l16` in Tier 1) | whole dollars | IT-540 p.2 Line 18; IT540i p.3 |
| `la.it540.l19` | Tax Liability After Refundable Priority 2 Credits | `max(0, l13 - l18)` | whole dollars | IT-540 p.2 Line 19; IT540i p.3 |
| `la.it540.l20` | Overpayment After Refundable Priority 2 Credits | `max(0, l18 - l13)` | whole dollars | IT-540 p.2 Line 20; IT540i p.3 |
| `la.it540.l21` | Nonrefundable Priority 3 Credits | `$0` in Tier 1 (`Unsupported` if Sch J credits claimed) | whole dollars | IT-540 p.2 Line 21; Sch J |
| `la.it540.l22` | Adjusted Louisiana Income Tax | `max(0, l19 - l21)` | whole dollars | IT-540 p.2 Line 22; IT540i p.3 |
| `la.it540.l24` | Total Income Tax, Consumer Use Tax, & EV Road Usage Fee | `l22 + l23a + l23b` (`= l22` in Tier 1) | whole dollars | IT-540 p.3 Line 24; IT540i p.3 |
| `la.it540.l25` | Overpayment of Refundable Priority 2 Credits | `l20` | whole dollars | IT-540 p.3 Line 25 |
| `la.it540.l27` | Amount of Louisiana Tax Withheld for 2025 | $\Sigma$ W-2 Box 17 + 1099/W-2G withholding where state = `"LA"`, rounded | whole dollars | IT-540 p.3 Line 27; IT540i p.3 |
| `la.it540.l28` | Credit Carried Forward from 2024 | `la.credit_forward_2024` | whole dollars | IT-540 p.3 Line 28 |
| `la.it540.l29` | Estimated Payments Made for 2025 | `la.estimated_payments` | whole dollars | IT-540 p.3 Line 29 |
| `la.it540.l30` | Extension Payment | `la.extension_payment` | whole dollars | IT-540 p.3 Line 30 |
| `la.it540.l31` | Total Refundable Tax Credits and Payments | `l25 + l26 + l27 + l28 + l29 + l30` | whole dollars | IT-540 p.3 Line 31 |
| `la.it540.l32` | Overpayment | `max(0, l31 - l24)` | whole dollars | IT-540 p.3 Line 32 |
| `la.it540.l38` | Amount to be Refunded | `max(0, l32 - l33 - l35 - l37)` (`= l32` in Tier 1) | whole dollars | IT-540 p.3 Line 38 |
| `la.it540.l39` | Amount You Owe | `max(0, l24 - l31)` | whole dollars | IT-540 p.4 Line 39 |
| `la.summary.agi` | Louisiana Adjusted Gross Income summary | `la.it540.l7` | whole dollars | IT-540 Line 7 |
| `la.summary.total_tax` | Louisiana Total Tax summary | `la.it540.l24` (tax after nonrefundable Priority 1/3 credits and Priority 2 refundable credits, plus consumer use tax & EV road usage fee; equals `l13` when `l18 = 0`) | whole dollars | IT-540 Lines 11–24 |
| `la.summary.refund_or_owed` | Louisiana Refund (+) or Amount Owed (-) | `la.it540.l31 - la.it540.l24` | whole dollars | IT-540 Lines 32, 38, 39 |
| `la.scope` | Louisiana Tier 1 scope boundary check | Emits `Unsupported` for non-resident/part-year residency, Schedule C/F/I/J credits, Child Care/School Readiness credits, use tax/EV fee, or `la.unsupported.*` | boolean | IT-540 & IT540i (2025) |

## Conditions and edge cases

- **No double subtraction of Code `02E`–`05E` in Code `06E`:** Per the Worksheet for Code `06E` (`IT540i (2025) p.6`), retirement benefits already exempted under `02E`–`05E` (LASERS, TRSL, Federal Civil Service/military retirement, or other LA statutory public plans) are subtracted on Worksheet Line 2 before applying the `$12,000` cap on Worksheet Line 4.
- **Per-spouse `$12,000` cap on MFJ (`Code 06E`):** Each spouse on a joint return must independently be age 65 or older as of December 31, 2025 and have their own qualifying retirement income on Form 1040 Lines 4b/5b to claim up to `$12,000` each (maximum `$24,000` combined). One spouse's unused `$12,000` cap cannot shelter the other spouse's retirement income (`IT540i (2025) p.6, Code 06E`).
- **Rounding:** All dollar amounts on Form IT-540 and worksheets are rounded to the nearest whole dollar (`Money::round_dollars`, `IT540i (2025) p.2, About This Form #4`).
- **Due date & automatic extension:** Calendar year 2025 Form IT-540 is due **May 15, 2026**, with an automatic 6-month filing extension to November 16, 2026 (extension of time to file is not an extension of time to pay; `IT540i (2025) p.1`).
- **Explicit Tier 1 `Unsupported` boundaries & Check 8 export-refusal readiness:**
  - `la.scope` declares and reads `la.residency`, `la.other_state_credit_claimed`, and `la.unsupported.*` (including `"la.unsupported.test"` used by `t4a-testkit` Check 8) so `export_pdf` refuses whenever an `Unsupported` diagnostic is active.
  - `la.residency != full_year_resident` -> emits `Diagnostic::unsupported` with ID `"la.residency"` (Form IT-540B required for nonresidents; part-year residents have election under Revenue Ruling 05-008).
  - `la.other_state_credit_claimed = true` -> emits `Diagnostic::unsupported` with ID `"la.other_state_credit_claimed"` (Schedule C Line 1 / Form R-10606 requires other-state tax return allocation).
  - `la.unsupported.*` or non-zero inputs for Child Care Credit (Line 14 / Sch J Line 2), School Readiness Credit (Line 15 / Sch J Line 4), Schedule F/I/J credits, Consumer Use Tax (Line 23A), EV Road Usage Fee (Line 23B), or out-of-state municipal interest (Line 2A) -> `Unsupported`.
- **Zero-income baseline readiness (`t4a-testkit` Check 3):**
  - Setting only `us.filing_status` (`single` or `mfj`), `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out = true`, and `la.residency = "full_year_resident"` with `$0` income produces `la.summary.total_tax = $0` and zero `Error` or `Unsupported` diagnostics.
  - All optional state facts (`la.estimated_payments`, `la.credit_forward_2024`, `la.extension_payment`, `la.other_state_credit_claimed`, `la.sche.exempt_public_retirement_taxpayer`, `la.sche.exempt_public_retirement_spouse`) default cleanly (`$0` / `false`) when unset. Note that `AGI <= $25,000` alone does **not** trigger an `Unsupported` Child Care / School Readiness diagnostic unless child care / school readiness inputs are present.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/la/la-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, LA withholding `$2,000` | `us.f1040.l11a = $75,000`, `la.it540.l7 = $75,000`, `la.it540.l8 = $12,500`, `la.it540.l10 = $62,500`, `la.it540.l11 = $1,875`, `la.summary.refund_or_owed = $125` |
| Hand-derived (`fixtures/states/2025/la/la-mfj-dependents.toml`) | MFJ, 2 qualifying children (`us.person.0`, `us.person.1`), W-2 wages `$80,000 + $40,000 = $120,000`, LA withholding `$3,000` | `us.f1040.l11a = $120,000`, `la.it540.l8 = $25,000`, `la.it540.l10 = $95,000`, `la.it540.l11 = $2,850`, `la.summary.refund_or_owed = $150` |
| Hand-derived (`fixtures/states/2025/la/la-senior-ss-retirement.toml`) | MFJ, both age 67; taxpayer 1099-R `$45,000`, spouse 1099-R `$10,000`, 1099-INT `$5,000`, SSA-1099 `$36,000` | `us.f1040.l6b = $30,600`, `us.f1040.l11a = $90,600`, `la.sche.code_06e = $22,000`, `la.sche.code_07e = $30,600`, `la.it540.l7 = $38,000`, `la.it540.l10 = $13,000`, `la.it540.l11 = $390` |
| Hand-derived (`fixtures/states/2025/la/la-investor-cg-treasury.toml`) | Single, age 45, W-2 `$60,000` (LA withholding `$2,500`), 1099-INT `$2,000` ordinary + `$8,000` U.S. Treasury (`box3`), LTCG `$25,000` | `us.f1040.l11a = $95,000`, `la.sche.code_01e = $8,000`, `la.it540.l7 = $87,000`, `la.it540.l8 = $12,500`, `la.it540.l10 = $74,500`, `la.it540.l11 = $2,235`, `la.summary.refund_or_owed = $265` |
| Hand-derived (`fixtures/states/2025/la/la-high-earner-unsupported.toml`) | Single, W-2 `$400,000` (LA withholding `$10,000`), `la.other_state_credit_claimed = true` | `us.f1040.l11a = $400,000`, `la.summary.agi = $400,000`, `la.it540.l10 = $387,500`, `la.it540.l11 = $11,625`, `expected_unsupported = ["la.other_state_credit_claimed"]` |

## Changes from prior year

- **TY2024 -> TY2025 (`Act 11 of 2024 3rd Ex. Sess.`, `IT540i (2025) p.1`):**
  - Individual tax rates changed from 3 progressive brackets (`1.85% / 3.5% / 4.25%`) to a flat **`3.0%`** rate (`La. R.S. 47:32(A)`).
  - Standard deduction increased from `$4,500 / $9,000` to **`$12,500` (Single/MFS) / `$25,000` (MFJ/HoH/QSS)** (`La. R.S. 47:294(A)`).
  - Additional `$1,000` exemptions for dependents, age 65+, and blindness were **repealed**.
  - Schedule E Code `06E` age-65+ annual retirement income exemption increased from `$6,000` to **`$12,000`** per qualifying person (`La. R.S. 47:44.1(A)`).
  - Excess federal itemized deductions on Lines 9A–9D are limited strictly to federal Schedule A medical & dental expenses above the federal standard deduction.

## Open questions

- `la.summary.total_tax` maps to `la.it540.l24` (consistent with `la.summary.refund_or_owed = la.it540.l31 - la.it540.l24 = l32 - l39`); when LA EIC (`la.it540.l16`) is `$0`, `l13 == l19 == l22 == l24`. Confirm during Stage C implementation whether `t4a-state` summary conventions prefer `l24` (after Priority 2 EIC) or `l13` (before EIC) if both `l16 > 0` and `refund_or_owed` invariants are checked.

## Verification Log

- **Source & Hash Verification (`2026-11-21`):** Ran `cargo xtask fetch-sources --filter la-2025.toml` against `$env:T4A_CACHE_DIR`; all 5 sources (`la-ldor.it540.2025`, `la-ldor.it540i.2025`, `la-ldor.it540b.2025`, `la-ldor.it540bi.2025`, `la-leg.act11-2024-3es.2024`) passed SHA-256 verification.
- **Primary PDF Audit (`pymupdf`):** Independently verified from cached primary PDFs:
  - Act 11 (`la-leg.act11-2024-3es.2024.pdf`): `La. R.S. 47:32(A)` flat `3%` rate, `La. R.S. 47:294` standard deduction `$12,500` Single/MFS and `200%` (`$25,000`) MFJ/QSS/HoH, and `La. R.S. 47:44.1(A)` increased age-65+ retirement exemption from `$6,000` to `$12,000`.
  - Form IT-540 (`la-ldor.it540.2025.pdf`) & Instructions (`la-ldor.it540i.2025.pdf`): repealed `$1,000` personal/dependent/65+/blind exemptions (`IT540i` p.1), excess federal medical/dental deduction above `$15,750` / `$31,500` / `$23,625` (`IT540i` p.2, Lines 9A–9D), Schedule E `01E`/`02E`–`05E`/`06E` worksheet/`07E` (`IT540i` pp.5–6), `5%` LA EIC (`IT540` p.15, `IT540i` p.3, `La. R.S. 47:297.8`), Child Care Credit `$25,000` refundable AGI cap (`IT540i` p.15, `La. R.S. 47:297.4`), whole-dollar rounding (`IT540i` p.2), and May 15, 2026 due date (`IT540i` p.14).
- **Z3 & Param Verification:** Verified `crates/t4a-states-2025/params/la.toml` parses via `tomllib` and passes `python formal/z3/verify_brackets.py` (`[flat_tax]` proofs for all 5 filing statuses).
- **Scenario, Federal Check & Conformance Readiness:** Verified all 5 fixtures under `fixtures/states/2025/la/*.toml` parse cleanly, contain zero derived federal nodes in `[facts]`, match federal lines with zero unread facts via `cargo run -p t4a-cli -- check <tmp>` (federal-only), and satisfy hand-derived `Money::round_dollars` arithmetic. Clarified derived federal nodes (`us.f1040.itemizes`, etc.), `la.summary.total_tax` wording, and explicit Check 3 / Check 8 guarantees in this spec.

# Iowa Resident Individual Income Tax (Form IA 1040) — TY2025

| | |
|---|---|
| Form | `ia1040` (Form IA 1040, 41-001, 07/24/2025) with IA 1040 Schedule 1 |
| Sources | `ia-dor.ia1040-instructions.2025`, `ia-dor.ia1040.2025`, `ia-leg.code-422-5.2025`, `ia-leg.code-422-7.2025`, `ia-leg.code-422-12.2025`, `ia-leg.sf2442.2024`, `ia-leg.hf2317.2022` |
| Author | Worker W2b-A1, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached IA DOR PDFs (`ia-dor.ia1040.2025`, `ia-dor.ia1040-instructions.2025`) and Iowa statutes/code (`ia-leg.code-422-5.2025`, `ia-leg.code-422-7.2025`, `ia-leg.code-422-12.2025`, `ia-leg.sf2442.2024`, `ia-leg.hf2317.2022`), `crates/t4a-states-2025/params/ia.toml`, Z3 `[flat_tax]`, conformance readiness, and all 5 `ia` fixtures. |
| Scope | Partially supported (Tier 1 full-year Iowa residents): Form IA 1040 starting from Federal Taxable Income (`ia.ia1040.l2`), Schedule 1 modifications (`ia.sch1.l1b` U.S. government interest subtraction, `ia.sch1.l5b` Social Security benefits subtraction, `ia.sch1.l7b` qualifying retirement income exclusion for age 55+/disabled/surviving spouse), 3.8% flat tax (`ia.ia1040.l5`), Step 3 personal/dependent/65+/blind exemption credits (`ia.ia1040.l8`), and Iowa withholding/estimated payments (`ia.ia1040.l28`, `l29`). Out of scope / `Unsupported`: School District Surtax and EMS Surtax (`ia.school_district_surtax`), nonresident/part-year Schedule IA 126 (`ia.nonresident`), out-of-state credit IA 130 (`ia.other_state_credit`), low-income alternate tax / tax reduction worksheet (`ia.alternate_tax`), K-12 tuition & textbook credit (`ia.ia1040.l9`), IA 148 credits, and IA EITC (`ia.ia1040.l25`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | Must match federal return (`single`, `mfj`, `mfs`, `hoh`, `qss`) | IA 1040 Step 2; Iowa Code § 422.5(10) |
| `us.f1040.l9`, `l10`, `l11a`, `l12e`, `l13a`, `l13b`, `l15` | Money | Federal total income (`1a`), adjustments (`1b`), AGI (`1c`), std/itemized deduction (`1d`), QBI (`1e`), and Federal Taxable Income (`l2`) | IA 1040 lines 1a–1f, 2; IA 1040 Expanded Instructions pp. 9–10 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits on federal return | IA 1040 Schedule 1 line 5; Expanded Instructions p. 67 |
| `us.1099-int.*.box3` | Money | Interest from direct U.S. government securities (Treasury bills/notes/bonds, Series EE/I) | IA 1040 Schedule 1 line 1 Col. B; Expanded Instructions pp. 64–65 |
| `us.1099-r.*.boxes` | Struct | Retirement plan distributions (`box2a` taxable amount, `box7` distribution code — code `"D"` nonqualified annuities excluded) | IA 1040 Schedule 1 line 7; Expanded Instructions pp. 67–68 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth for age 55+ retirement exclusion (on/before Dec. 31, 2025) and age 65+ `$20` credit (on/before Jan. 1, 2026) | Expanded Instructions pp. 8, 67 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind on Dec. 31, 2025 (`$20` credit) | Expanded Instructions p. 8; Iowa Code § 422.12(2)(a) |
| `us.taxpayer.is_disabled`, `us.spouse.is_disabled` | Bool | Disabled for retirement income exclusion eligibility (if under 55) | Expanded Instructions p. 67 |
| `us.person.<n>.*` | Struct | Federal dependents claimed (`$40` dependent credit each) | IA 1040 Step 3c; Expanded Instructions p. 8 |
| `ia.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | Expanded Instructions pp. 18, 96 |
| `ia.local_tax_applicable` | Bool | Whether taxpayer resides in a district imposing School District Surtax or county EMS Surtax | IA 1040 line 19; Expanded Instructions p. 42 |
| `ia.other_state_credit_claimed` | Bool | Claiming Schedule IA 130 Out-of-State Tax Credit | IA 1040 line 15; Expanded Instructions p. 24 |
| `ia.estimated_payments` | Money | 2025 Iowa estimated tax and other payments | IA 1040 line 29 |
| `us.w2.*.box15`, `box17` | String/Money | Employer state (`"IA"`) and Iowa state income tax withheld | IA 1040 line 28; Expanded Instructions p. 53 |
| `us.1099-*.state` / withholding | Money | Iowa income tax withheld on Forms 1099 / W-2G matching `"IA"` | IA 1040 line 28; Expanded Instructions p. 53 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ia.ia1040.l1a` | Federal total income | `us.f1040.l9` | whole dollars | IA 1040 line 1a; Expanded Instructions p. 9 |
| `ia.ia1040.l1b` | Federal adjustments to income | `us.f1040.l10` | whole dollars | IA 1040 line 1b; Expanded Instructions p. 9 |
| `ia.ia1040.l1c` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | IA 1040 line 1c; Expanded Instructions p. 9 |
| `ia.ia1040.l1d` | Standard or itemized deductions | `us.f1040.l12e` | whole dollars | IA 1040 line 1d; Expanded Instructions p. 9 |
| `ia.ia1040.l1e` | Qualified business income deduction | `us.f1040.l13a` | whole dollars | IA 1040 line 1e; Expanded Instructions p. 9 |
| `ia.ia1040.l1f` | Enhanced Deduction for Seniors (Sch. 1-A line 37) | `us.sch1a.l37` (tracked for low-income / alternate tax add-back; already included in `l2`) | whole dollars | IA 1040 line 1f; Expanded Instructions pp. 3, 9 |
| `ia.ia1040.l2` | Federal taxable income | `us.f1040.l15` if `> 0`, else `us.f1040.l11a - us.f1040.l12e - us.f1040.l13a - us.f1040.l13b` (may be negative) | whole dollars | IA 1040 line 2; Expanded Instructions pp. 9–10 |
| `ia.sch1.l1b` | U.S. government securities interest subtraction | $\Sigma$ `us.1099-int.*.box3` (direct U.S. obligations included in FTI) | whole dollars | IA 1040 Schedule 1 line 1 Col. B; Expanded Instructions pp. 64–65; Iowa Code § 422.7(1) |
| `ia.sch1.l5b` | Social Security benefits subtraction | `us.f1040.l6b` | whole dollars | IA 1040 Schedule 1 line 5 Col. B; Expanded Instructions p. 67 |
| `ia.sch1.l7b` | IRA/Pension/Railroad Retirement exclusion | $\Sigma$ qualifying `us.1099-r.*.box2a` (excluding code `"D"` nonqualified annuities/nonqualified deferred comp) if owner is age 55+ on Dec. 31, 2025, disabled, or surviving spouse; plus RRB Tier 1/2 included in FTI | whole dollars | IA 1040 Schedule 1 line 7 Col. B; Expanded Instructions pp. 67–68; HF 2317; Iowa Code § 422.7 |
| `ia.sch1.l21` | Net Iowa modifications | `additions - subtractions` (`- (ia.sch1.l1b + ia.sch1.l5b + ia.sch1.l7b)` in Tier 1 baseline) | whole dollars | IA 1040 Schedule 1 line 21 |
| `ia.ia1040.l3` | Net Iowa modifications | `ia.sch1.l21` | whole dollars | IA 1040 line 3; Expanded Instructions p. 10 |
| `ia.ia1040.l4` | Iowa taxable income | `ia.ia1040.l2 + ia.ia1040.l3` | whole dollars | IA 1040 line 4; Expanded Instructions p. 10 |
| `ia.ia1040.l5` | Iowa tax | `max(0, ia.ia1040.l4) * 0.038` (3.8%) | whole dollars | IA 1040 line 5; Expanded Instructions pp. 3, 12; SF 2442; Iowa Code § 422.5(1)(a) |
| `ia.ia1040.l7` | Total tax | `ia.ia1040.l5 + ia.ia1040.l6` (`l6 = $0` in Tier 1) | whole dollars | IA 1040 line 7; Expanded Instructions p. 14 |
| `ia.step3.a` | Personal exemption credit | `$80` (`2 * $40`) if `mfj` or `hoh`, else `$40` (`1 * $40`) | whole dollars | IA 1040 Step 3a; Expanded Instructions p. 8; Iowa Code § 422.12(2)(a) |
| `ia.step3.b` | Additional 65+ or blind credit | `$20` × count of (`taxpayer >= 65 on/before 2026-01-01`, `taxpayer blind`, `mfj && spouse >= 65`, `mfj && spouse blind`) | whole dollars | IA 1040 Step 3b; Expanded Instructions p. 8; Iowa Code § 422.12(2)(a) |
| `ia.step3.c` | Dependent exemption credit | `$40` × count of federal dependents | whole dollars | IA 1040 Step 3c; Expanded Instructions p. 8; Iowa Code § 422.12(2)(a) |
| `ia.ia1040.l8` | Total exemption credit | `ia.step3.a + ia.step3.b + ia.step3.c` | whole dollars | IA 1040 Step 3d, line 8; Expanded Instructions p. 14 |
| `ia.ia1040.l11` | Total Credits | `ia.ia1040.l8 + ia.ia1040.l9 + ia.ia1040.l10` | whole dollars | IA 1040 line 11; Expanded Instructions p. 18 |
| `ia.ia1040.l12` | Balance after nonrefundable credits | `max(0, ia.ia1040.l7 - ia.ia1040.l11)` | whole dollars | IA 1040 line 12; Expanded Instructions p. 18 |
| `ia.ia1040.l19` | School district / EMS surtax | `$0` when `ia.local_tax_applicable = false`; `Unsupported` (`ia.school_district_surtax`) otherwise | whole dollars | IA 1040 line 19; Expanded Instructions p. 42 |
| `ia.ia1040.l20` | Total state tax and local surtax | `ia.ia1040.l18 + ia.ia1040.l19` (`l18 = l12` in Tier 1) | whole dollars | IA 1040 line 20; Expanded Instructions p. 42 |
| `ia.ia1040.l22` | Total state tax, local tax, and contributions | `ia.ia1040.l20 + ia.ia1040.l21` | whole dollars | IA 1040 line 22; Expanded Instructions p. 43 |
| `ia.ia1040.l28` | Iowa income tax withheld | $\Sigma$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"IA"`) | whole dollars | IA 1040 line 28; Expanded Instructions p. 53 |
| `ia.ia1040.l29` | Estimated and other payments | `ia.estimated_payments` | whole dollars | IA 1040 line 29 |
| `ia.ia1040.l30` | Total refundable credits and payments | `ia.ia1040.l28 + ia.ia1040.l29` (plus refundable credits if supported) | whole dollars | IA 1040 line 30; Expanded Instructions p. 55 |
| `ia.ia1040.l31a` / `l32` | Amount overpaid / Refunded | `max(0, ia.ia1040.l30 - ia.ia1040.l22)` | whole dollars | IA 1040 lines 31a, 32; Expanded Instructions p. 55 |
| `ia.ia1040.l34` / `l37` | Amount of tax you owe | `max(0, ia.ia1040.l22 - ia.ia1040.l30)` | whole dollars | IA 1040 lines 34, 37 |
| `ia.summary.agi` | Iowa Federal AGI reference | `ia.ia1040.l1c` | whole dollars | IA 1040 line 1c |
| `ia.summary.taxable_income` | Iowa taxable income | `max(0, ia.ia1040.l4)` | whole dollars | IA 1040 line 4 |
| `ia.summary.total_tax` | Iowa total tax after credits | `ia.ia1040.l20` | whole dollars | IA 1040 line 20 |
| `ia.summary.refund_or_owed` | Net refund (+) or amount owed (-) | `ia.ia1040.l30 - ia.ia1040.l22` | whole dollars | IA 1040 lines 31a, 34 |

## Conditions and edge cases

- **Rounding election (Expanded Instructions p. 3):** Iowa allows rounding all amounts on the return and schedules to whole dollars (`< $0.50` down, `>= $0.50` up). Following `CONVENTIONS.md`, Tier 1 rounds line results to whole dollars with `Money::round_dollars`.
- **Federal Taxable Income starting point:** Because Iowa conforms to FTI (`us.f1040.l15`), the federal standard/itemized deduction (`l1d`), QBI deduction (`l1e`), and any federal Schedule 1-A Enhanced Deduction for Seniors (`l1f`) are already deducted before Line 2!
- **Negative FTI rule (Expanded Instructions pp. 9–10):** When `us.f1040.l15 == $0` because deductions exceed federal AGI, Iowa uses `us.f1040.l11a - l12e - l13a - l13b` (negative) on Line 2.
- **Retirement income exclusion (Expanded Instructions pp. 67–68; HF 2317):** Applies to qualifying pension/IRA/401(k)/annuity distributions when the recipient is **age 55+ on Dec. 31, 2025** (`dob <= 1970-12-31`), disabled, or a qualifying surviving spouse. Distributions with `1099-R` box 7 code `"D"` (nonqualified annuity) or from nonqualified deferred compensation plans are **not** eligible.
- **Exemption credit nuances (Expanded Instructions p. 8):** Both `mfj` and `hoh` receive **2** personal credits (`$80`). Dependents filing their own Iowa return still claim `$40`. Age 65+ is checked as of **on or before Jan. 1, 2026** (which under federal/Iowa rules includes individuals born on Jan. 1, 1961 — in standard calendar terms, `dob <= 1961-01-01`).
- **Low-income exemption / alternate tax (Iowa Code § 422.5(2)–(3); Expanded Instructions pp. 11–13, 18):** Adjusted Iowa net income (adding back `l1d`, `l1e`, `l1f`, etc.) `<= $9,000` (Single/MFS; `<= $24,000` if 65+) or `<= $13,500` (MFJ/HOH/QSS; `<= $32,000` if 65+) is exempt (`$0` tax); a dependent filer claimed on another person's Iowa return is exempt if Iowa taxable income `ia.ia1040.l4 < $5,000` (strictly `<`, without add-back of `l1d`/`l1e`/`l1f`). Just above those thresholds, the 4.3% alternate tax (MFJ/HOH/QSS/MFS; note `Expanded Instructions p. 12` line 2 prints `"12/31/2024"` as a minor DOR date typo for `"12/31/2025"` per `p. 11` and `Iowa Code § 422.5(3)`) or Income Tax Reduction Worksheet (Single) may apply. Tier 1 emits `Unsupported` (`ia.alternate_tax`) if low-income alternate tax or tax reduction worksheet would reduce tax.
- **Mandatory `Unsupported` boundaries (Tier 1):**
  - `ia.school_district_surtax`: School District Surtax and county EMS Surtax (IA 1040 line 19) require the 2025 School District Surtax/EMS table (41-027). When `ia.local_tax_applicable = true`, emit `Diagnostic::unsupported` with ID `"ia.school_district_surtax"`.
  - `ia.nonresident`: Part-year residents and nonresidents require Schedule IA 126 (`ia.ia1040.l13`). Emit `"ia.nonresident"` when `ia.residency != "full_year_resident"`.
  - `ia.other_state_credit`: IA 130 out-of-state tax credit (`ia.other_state_credit_claimed = true`) emits `"ia.other_state_credit"`.
  - K-12 Tuition & Textbook credit (`l9`), IA 148 credits (`l17`/`l26`), IA EITC (`l25`), lump-sum tax (`l6`), and Schedule 1 lines 1a/2/3/9–19 emit `Unsupported` if triggered.
- **Conformance & Scope Gate (`ia.scope`, `t4a-testkit::conformance` Checks 3 & 8):**
  - **Clean `$0`-income resident baseline (Check 3):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `ia.residency = "full_year_resident"` leaves all optional Iowa facts (`ia.local_tax_applicable`, `ia.other_state_credit_claimed`, `ia.estimated_payments`, `ia.unsupported.*`, etc.) defaulting cleanly to `false`/`$0`, yielding `ia.ia1040.l20 = $0` (`total_tax == $0`) and zero `Error` or `Unsupported` diagnostics (at `$0` income, `l4 <= $0` so `l5 = $0` cleanly under both flat tax and low-income exemption).
  - **Scope gate (`ia.scope`):** `ia.scope` must read `ia.residency` (emitting `Diagnostic::unsupported` `"ia.nonresident"` when `!= "full_year_resident"`), `ia.local_tax_applicable` (emitting `"ia.school_district_surtax"` when `true`), `ia.other_state_credit_claimed` (emitting `"ia.other_state_credit"` when `true`), alternate-tax / tax-reduction boundary triggers (emitting `"ia.alternate_tax"`), and `ia.unsupported.*` (including `ia.unsupported.test`) so `export_pdf` refuses cleanly in Check 8 and matches `expected_unsupported = ["ia.school_district_surtax"]` in `ia-high-earner-surtax-boundary.toml`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/ia/ia-single-w2.toml`) | Single full-year IA resident (`ia.local_tax_applicable = false`); W-2 wages `$75,000`, IA withheld `$2,200`; federal std deduction `$15,750`, FTI `$59,250` | `ia.ia1040.l1c = $75,000`, `ia.ia1040.l2 = $59,250`, `ia.ia1040.l4 = $59,250`, `ia.ia1040.l5 = $2,252` (`59250 * 0.038 = 2251.50` -> `$2,252`), `ia.ia1040.l8 = $40`, `ia.ia1040.l12 = $2,212`, `ia.ia1040.l34 = $12` |
| Hand-derived (`fixtures/states/2025/ia/ia-mfj-dependents.toml`) | MFJ full-year IA residents (`ia.local_tax_applicable = false`); W-2 wages `$110,000`, IA withheld `$2,800`; 2 dependent children; federal std deduction `$31,500`, FTI `$78,500` | `ia.ia1040.l2 = $78,500`, `ia.ia1040.l4 = $78,500`, `ia.ia1040.l5 = $2,983`, `ia.ia1040.l8 = $160` (`$80` personal + `$80` dep), `ia.ia1040.l12 = $2,823`, `ia.ia1040.l34 = $23` |
| Hand-derived (`fixtures/states/2025/ia/ia-senior-retirement-ss.toml`) | Single full-year IA resident, age 68 (`dob = 1957-04-10`, `ia.local_tax_applicable = false`); 1099-R pension `$45,000` (code 7), W-2 wages `$42,000`, SSA-1099 box 5 `$24,000` (`us.f1040.l6b = $20,400`), IA withheld `$1,800` | `us.f1040.l11a = $107,400`, `us.f1040.l12e = $17,750`, `us.sch1a.l37 = $4,056`, `us.f1040.l15 = $85,594`, `ia.sch1.l5b = $20,400`, `ia.sch1.l7b = $45,000`, `ia.ia1040.l4 = $20,194`, `ia.ia1040.l5 = $767`, `ia.ia1040.l8 = $60` (`$40 + $20`), `ia.ia1040.l12 = $707`, `ia.ia1040.l32 = $1,093` |
| Hand-derived (`fixtures/states/2025/ia/ia-investor-treasury-interest.toml`) | Single full-year IA resident (`ia.local_tax_applicable = false`); W-2 `$80,000`, 1099-INT #0 box 1 `$6,000`, 1099-INT #1 box 3 `$4,000` (US Treasury), LTCG `$20,000`, IA withheld `$3,000`; federal std ded `$15,750`, FTI `$94,250` | `us.f1040.l11a = $110,000`, `ia.ia1040.l2 = $94,250`, `ia.sch1.l1b = $4,000`, `ia.ia1040.l4 = $90,250`, `ia.ia1040.l5 = $3,430` (`90250 * 0.038 = 3429.50` -> `$3,430`), `ia.ia1040.l8 = $40`, `ia.ia1040.l12 = $3,390`, `ia.ia1040.l34 = $390` |
| Hand-derived (`fixtures/states/2025/ia/ia-high-earner-surtax-boundary.toml`) | MFJ full-year IA resident (`ia.local_tax_applicable = true`, W-2 wages `$300,000`, IA withheld `$10,000`; FTI `$268,500`) | `ia.ia1040.l4 = $268,500`, `ia.ia1040.l5 = $10,203`, `ia.ia1040.l8 = $80`, `ia.ia1040.l12 = $10,123`; `expected_unsupported = ["ia.school_district_surtax"]` |

## Changes from prior year

- **TY2024 -> TY2025:** Under **SF 2442** (`ia-leg.sf2442.2024`, amending `Iowa Code § 422.5(1)(a)`), Iowa eliminated its multi-bracket individual income tax schedule and moved to a **single flat tax rate of 3.8%** effective January 1, 2025 (`ia-dor.ia1040-instructions.2025` p. 3, p. 12).
- **Enhanced Deduction for Seniors (`Line 1f`):** Added to IA 1040 for 2025 to track the new federal Schedule 1-A line 37 deduction so it can be added back for Iowa's low-income exemption, alternate tax, and health insurance deduction income tests (`ia-dor.ia1040-instructions.2025` p. 3, p. 9).

## Open questions

- None for Tier 1 full-year resident Form IA 1040 rules; note that low-income taxpayers near `$9,000`/`$13,500` (`$24,000`/`$32,000` if 65+) require the Alternate Tax / Tax Reduction Worksheet (`ia.alternate_tax` boundary in Tier 1).

## Verification Log

- **Source & Hash Verification**: Verified all 7 sources in `research/sources/ia-2025.toml` (`ia-dor.ia1040-instructions.2025`, `ia-dor.ia1040.2025`, `ia-leg.code-422-5.2025`, `ia-leg.code-422-7.2025`, `ia-leg.code-422-12.2025`, `ia-leg.sf2442.2024`, `ia-leg.hf2317.2022`) via `cargo xtask fetch-sources --filter ia-2025.toml` against `$T4A_CACHE_DIR`.
- **Primary PDF Audit (`pymupdf`)**: Independently verified from cached primary sources:
  - **Rate & Rounding**: Verified TY2025 single **3.8%** flat rate (`IA 1040` line 5; `Expanded Instructions pp. 3, 12`; `SF 2442`; `Iowa Code § 422.5(1)(a)`) and whole-dollar half-away rounding (`Expanded Instructions p. 3`).
  - **FTI Starting Point & Schedule 1**: Verified Lines `1a`–`1f` (`us.f1040.l9`, `l10`, `l11a`, `l12e`, `l13a`, `us.sch1a.l37`), Line `2` negative FTI formula (`l1c - l1d - l1e - us.f1040.l13b` when `l15 == $0`, `Expanded Instructions pp. 9–10`), Schedule 1 line 1 Col. B U.S. government interest (`p. 64`, `Iowa Code § 422.7(1)`), line 5 Col. B Social Security (`p. 67`), and line 7 Col. B retirement exclusion (`pp. 67–68`, age 55+ by 12/31/2025 / disabled / surviving spouse; excluding `1099-R` box 7 code `"D"` nonqualified annuities).
  - **Exemption Credits & Low-Income Thresholds**: Verified Step 3a (`$40` Single/MFS/QSS, `$80` MFJ/HOH), Step 3b (`$20` each for 65+ on/before Jan. 1, 2026 or blind on Dec. 31, 2025), and Step 3c (`$40` per dependent) against `IA 1040` Step 3, `Expanded Instructions p. 8`, and `Iowa Code § 422.12(2)(a)`. Verified `$9,000`/`$13,500`/`$24,000`/`$32,000` (`<=`), `< $5,000` dependent filer, and `4.3%` alternate tax (`SF 2442 §§ 3–4`; `Iowa Code § 422.5(2)–(3)`; `Expanded Instructions pp. 11–13`), noting the minor `"12/31/2024"` DOR print typo on `Expanded Instructions p. 12`.
- **Z3 Formal Schema & Param Check**: Verified `crates/t4a-states-2025/params/ia.toml` parses cleanly via `tomllib` and `python formal/z3/verify_brackets.py` passes `[PASS]` for all 5 filing statuses on `[flat_tax]` (`rate = "3.8"`).
- **Federal & Fixture Verification**: Ran `t4a check` against `t4a-fed-2025` (`jurisdictions = ["us"]`) for all 5 `ia` fixtures — all 5 passed with 0 unread facts and exact federal line matches (including `us.sch1a.l37 = 4056` and `us.f1040.l15 = 85594` on `ia-senior-retirement-ss.toml`), verified Tax Reduction Worksheet does not trigger on `ia-senior-retirement-ss.toml` (`$42,000 - $24,000 = $18,000 >> $707`), and independently verified all IA lines, rounding (`$59,250 * 3.8% = $2,251.50 -> $2,252`; `$90,250 * 3.8% = $3,429.50 -> $3,430`), and `expected_unsupported = ["ia.school_district_surtax"]`. Added Check 3 / Check 8 conformance guarantees and lines `l1b`/`l1f`.

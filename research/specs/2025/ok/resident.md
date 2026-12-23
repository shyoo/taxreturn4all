# Oklahoma Resident Individual Income Tax (Form 511) — TY2025

| | |
|---|---|
| Form | `f511` (2025 Form 511, Oklahoma Resident Income Tax Return, with Schedules 511-A, 511-B, 511-D, 511-F, 511-G, Form 511-EIC, Form 538-S) |
| Sources | `ok-otc.f511-pkt.2025`, `ok-otc.f511-eic.2025`, `ok-otc.f538-s.2025`, `ok-otc.f511nr-pkt.2025`, `ok-leg.hb2764.2025` |
| Author | Stage A Spec Author, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached `ok-otc.f511-pkt.2025`, `ok-otc.f511-eic.2025`, `ok-otc.f538-s.2025`, `ok-otc.f511nr-pkt.2025`, and `ok-leg.hb2764.2025`, `crates/t4a-states-2025/params/ok.toml`, Z3 `[tax_brackets]`, `$0..$1,000,000` W-2 monotonicity (`0` children), conformance readiness (`Check 3` & `Check 8`), and all 6 `ok` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Partially supported (Tier 1 full-year Oklahoma residents): Form 511 starting from Federal AGI (`ok.f511.l1 = us.f1040.l11a`), Schedule 511-A subtractions (`l1` U.S. government obligations interest, `l2` Social Security benefits, `l3`–`l7` CSRS/military/RRB/up-to-`$10,000` qualifying retirement exclusions, `l13` taxable state income tax refund), Schedule 511-B line 1 non-Oklahoma state/municipal bond interest addition, Line 10 Oklahoma standard deduction (`$6,350`/`$12,700`/`$9,350`) or Schedule 511-D itemized deductions (`$17,000` cap on non-medical/non-charitable items), Line 11 exemptions (`$1,000` regular, dependent, blind, and special age 65+ under AGI cap), Line 14a progressive 6-bracket tax (`0.25%`–`4.75%` via 2025 Oklahoma Income Tax Table `< $100,000` and Computation Worksheets `>= $100,000`; HB 2764 restructure confirmed to begin TY2026), Line 15 Child Care / Child Tax Credit (`max(20% fed child care, 5% fed CTC+ACTC)` if Federal AGI `<= $100,000`), Line 25 Sales Tax Relief Credit (Form 538-S, `$40`/exemption when claimed under `$20,000`/`$50,000` household income limits), Line 28 Oklahoma Earned Income Credit (`5%` refundable under 2020 federal EIC rules via Form 511-EIC), and Oklahoma withholding/estimated payments (`l21`, `l22`). Out of scope / `Unsupported`: part-year/nonresident returns (`ok.nonresident`, Form 511-NR), out-of-state income exclusion (`ok.out_of_state_income`, Line 4 / Schedule 511-E), credit for tax paid to another state (`ok.other_state_credit`, Line 16 / Form 511-TX), Form 511-CR credits (`ok.other_credits`, Line 17), Form 561 capital gain deduction (`ok.capital_gain_deduction`), Schedule 511-C adjustments (`ok.adjustments_511c`), use tax if nonzero/unconfirmed (`ok.use_tax`, Line 19), and other specialized additions/subtractions/credits. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (must match federal except mixed-residency election) | Form 511 Packet (2025) p.8 |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income | Form 511 Line 1; Packet p.9 |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (triggers non-OK municipal bond check) | Schedule 511-B Line 1; Packet p.20 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits on federal Form 1040 | Schedule 511-A Line 2; Packet p.16 |
| `us.f1040.itemizes` | Bool | Whether taxpayer itemized deductions on Federal Schedule A | Form 511 Packet p.10, p.25 |
| `us.scha.l17`, `us.scha.l4`, `us.scha.l5a`, `us.scha.l5e`, `us.scha.l14` | Money | Federal Schedule A total, medical, state/local income/sales taxes, SALT total, and charitable gifts | Schedule 511-D; Packet p.46 |
| `us.sch1.l1` | Money | Taxable refunds of state/local income taxes included in Federal AGI | Schedule 511-A Line 13; Packet p.19 |
| `us.f1040.l19`, `us.f1040.l28`, `us.f2441.l11` | Money | Federal CTC, ACTC, and Child & Dependent Care Credit | Schedule 511-F; Packet pp.11, 47 |
| `us.1099-int.*.box3` | Money | Interest on U.S. savings bonds and Treasury obligations included in Federal AGI | Schedule 511-A Line 1; Packet p.16 |
| `us.1099-r.*.boxes` | Struct | Retirement distributions (`box2a` taxable amount, `box7` code, `7.ira_sep_simple`) | Schedule 511-A Lines 3–6; Packet p.17 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (age 65+ if born on or before `1961-01-01`) | Form 511 Packet p.9 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind exemption eligibility | Form 511 Packet p.9 |
| `us.taxpayer.can_be_claimed_as_dependent`, `us.spouse.can_be_claimed_as_dependent` | Bool | Whether taxpayer/spouse can be claimed as a dependent on another return (regular exemption = 0, still gets OK standard deduction) | Form 511 Packet pp.8, 10 |
| `us.person.<n>.*` | Struct | Dependents claimed (`$1,000` exemption each) | Form 511 Packet p.9 |
| `us.w2.*.box15`, `box17` | String/Money | Employer state (`"OK"`) and Oklahoma income tax withheld | Form 511 Line 21 |
| `us.1099-*.state` / withholding | Money | Oklahoma withholding on Forms 1099/W-2G matching `"OK"` | Form 511 Line 21 |
| `ok.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | Form 511 Packet p.3 |
| `ok.non_ok_muni_interest` | Money | Non-Oklahoma state/municipal bond interest exempt federally (optional; defaults `$0` if `us.f1040.l2a == $0`) | Schedule 511-B Line 1; Packet p.20 |
| `ok.estimated_payments` | Money | 2025 Oklahoma estimated tax and extension payments | Form 511 Lines 22–23 |
| `ok.use_tax_due` | Money | Oklahoma use tax (optional, defaults `$0`) | Form 511 Line 19; Packet p.13–14 |
| `ok.sales_tax_relief.claimed` | Bool | Whether taxpayer elects/qualifies to claim Form 538-S Sales Tax Relief Credit (optional, defaults `false`) | Form 538-S; Packet p.15, pp.50–52 |
| `ok.household_gross_income` | Money | Total taxable + nontaxable gross household income for Form 538-S (optional) | Form 538-S Part 3; Packet p.51–52 |
| `ok.eic.2020_fed_eic` | Money | Federal EIC computed under TY2020 federal rules (Form 511-EIC) when applicable | Form 511-EIC pp.1–2; Packet p.15 |
| `ok.out_of_state_income` | Money | Out-of-state property/business income (Line 4; triggers `Unsupported`) | Form 511 Line 4; Packet p.9 |
| `ok.other_state_credit_claimed` | Bool | Claiming Form 511-TX credit for tax paid to another state (triggers `Unsupported`) | Form 511 Line 16; Packet p.11 |
| `ok.unsupported.*` | Any | Generic test/unsupported boundary trigger facts read by `ok.scope` | Conformance Check 8 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ok.f511.l1` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | Form 511 (2025) Line 1; Packet p.9 |
| `ok.sch511a.l1` | Interest on U.S. government obligations | $\Sigma$ `us.1099-int.*.box3` | whole dollars | Sch. 511-A Line 1; Packet p.16 |
| `ok.sch511a.l2` | Social Security benefits taxed federally | `us.f1040.l6b` | whole dollars | Sch. 511-A Line 2; Packet p.16 |
| `ok.sch511a.l3` | Federal CSRS retirement in lieu of SS | Qualifying CSA/CSF 1099-R CSRS benefit in FAGI (100% exempt; `$0` if none indicated) | whole dollars | Sch. 511-A Line 3; Packet p.17 |
| `ok.sch511a.l4` | Military retirement | 100% of U.S. Armed Forces military retirement in FAGI (`$0` if none indicated) | whole dollars | Sch. 511-A Line 4; Packet p.17 |
| `ok.sch511a.l5` | OK govt or Federal CSRS retirement | Per person (taxpayer, spouse if MFJ): `min($10,000, qualifying OK/CSRS non-early 1099-R box2a)` (excludes code `"1"` early distributions) | whole dollars | Sch. 511-A Line 5; Packet p.17 |
| `ok.sch511a.l6` | Other retirement income | Per person: `min(max(0, $10,000 - person_l5), qualifying IRC 401/403/408/457 1099-R box2a)` (includes code `"1"` early IRA/401k distributions) | whole dollars | Sch. 511-A Line 6; Packet p.17 |
| `ok.sch511a.l7` | U.S. Railroad Retirement Board benefits | Qualifying RRB benefits in FAGI (`100%`; `$0` if none indicated) | whole dollars | Sch. 511-A Line 7; Packet p.18 |
| `ok.sch511a.l13` | Income tax refund | `us.sch1.l1` (taxable state/local refund in Federal AGI) | whole dollars | Sch. 511-A Line 13; Packet p.19 |
| `ok.sch511a.l18` | Total subtractions | `l1 + l2 + l3 + l4 + l5 + l6 + l7 + l13` (other lines `$0` in Tier 1 baseline) | whole dollars | Sch. 511-A Line 18 |
| `ok.f511.l2` | Oklahoma Subtractions | `ok.sch511a.l18` | whole dollars | Form 511 Line 2 |
| `ok.f511.l3` | Line 1 minus line 2 | `ok.f511.l1 - ok.f511.l2` | whole dollars | Form 511 Line 3 |
| `ok.f511.l4` | Out-of-state income | `$0` in Tier 1 (`Unsupported` `ok.out_of_state_income` if `> 0`) | whole dollars | Form 511 Line 4; Packet p.9 |
| `ok.f511.l5` | Line 3 minus line 4 | `ok.f511.l3 - ok.f511.l4` | whole dollars | Form 511 Line 5 |
| `ok.sch511b.l1` | State and municipal bond interest | `ok.non_ok_muni_interest` (non-Oklahoma tax-exempt muni bond interest) | whole dollars | Sch. 511-B Line 1; Packet p.20 |
| `ok.sch511b.l10` | Total additions | `ok.sch511b.l1` (other lines `$0` in Tier 1 baseline) | whole dollars | Sch. 511-B Line 10 |
| `ok.f511.l6` | Oklahoma Additions | `ok.sch511b.l10` | whole dollars | Form 511 Line 6 |
| `ok.f511.l7` | Oklahoma adjusted gross income | `ok.f511.l5 + ok.f511.l6` | whole dollars | Form 511 Line 7 |
| `ok.f511.l8` | Oklahoma Adjustments | `$0` in Tier 1 baseline (`Unsupported` if Sch. 511-C triggered) | whole dollars | Form 511 Line 8 |
| `ok.f511.l9` | Oklahoma income after adjustments | `ok.f511.l7 - ok.f511.l8` | whole dollars | Form 511 Line 9 |
| `ok.sch511d.l11` | Oklahoma Itemized Deductions | If `us.f1040.itemizes`: `base = us.scha.l17 - salt_included_in_5e`; `capped = min($17,000, max(0, base - us.scha.l4 - us.scha.l14))`; result = `capped + us.scha.l4 + us.scha.l14` | whole dollars | Sch. 511-D; Packet pp.10, 46 |
| `ok.f511.l10` | Standard or itemized deduction | If `us.f1040.itemizes`: `ok.sch511d.l11`; else `$6,350` (`single`/`mfs`), `$9,350` (`hoh`), `$12,700` (`mfj`/`qss`) | whole dollars | Form 511 Line 10; Packet p.10 |
| `ok.f511.exemptions_count` | Total Oklahoma exemptions | Regular self (`1` if not dependent) + regular spouse (`1` if `mfj` and not dependent) + dependents + blind (`taxpayer`, `spouse` if `mfj`) + special 65+ (`taxpayer` / `spouse` born `<= 1961-01-01` if `ok.f511.l1 <= agi_cap`: `$15,000` single, `$25,000` mfj/qss, `$12,500` mfs, `$19,000` hoh) | integer | Form 511 p.1, Packet pp.8–9 |
| `ok.f511.l11` | Exemptions | `ok.f511.exemptions_count * $1,000` | whole dollars | Form 511 Line 11; Packet p.10 |
| `ok.f511.l12` | Total deductions and exemptions | `ok.f511.l10 + ok.f511.l11` | whole dollars | Form 511 Line 12 |
| `ok.f511.l13` | Oklahoma Taxable Income | `max(0, ok.f511.l9 - ok.f511.l12)` | whole dollars | Form 511 Line 13 |
| `ok.f511.l14a` | Oklahoma Income Tax (Table/Worksheet) | If `l13 < $100,000`: 2025 OK Tax Table (`$50` bucket `[lo, lo+50)` evaluated at midpoint `lo + 25` on 6-bracket schedule `0.25%..4.75%`, rounded to dollars); else: `$4,562` (`single`/`mfs`) or `$4,373` (`mfj`/`hoh`/`qss`) `+ 4.75% * (l13 - $100,000)` | whole dollars | Form 511 Line 14a; Packet pp.27–38; 68 O.S. § 2355(C) |
| `ok.f511.l14` | Oklahoma Income Tax | `ok.f511.l14a + ok.f511.l14b` (`l14b = $0` in Tier 1) | whole dollars | Form 511 Line 14 |
| `ok.f511.l15` | Oklahoma child care/child tax credit | If `ok.f511.l1 <= $100,000`: `max(0.20 * us.f2441.l11, 0.05 * (us.f1040.l19 + us.f1040.l28)) * proration`, where `proration = 1` if `l7 >= l1` else `min(1, max(0, l7 / l1))` (Sch. 511-F); else `$0` | whole dollars | Form 511 Line 15; Sch. 511-F; Packet pp.11, 47 |
| `ok.f511.l18` | Income Tax after nonrefundable credits | `max(0, ok.f511.l14 - ok.f511.l15 - ok.f511.l16 - ok.f511.l17)` (`l16 = l17 = $0` in Tier 1) | whole dollars | Form 511 Line 18 |
| `ok.f511.l19` | Use tax due | `ok.use_tax_due` (defaults `$0`) | whole dollars | Form 511 Line 19 |
| `ok.f511.l20` | Balance | `ok.f511.l18 + ok.f511.l19` | whole dollars | Form 511 Line 20 |
| `ok.f511.l21` | Oklahoma withholding | $\Sigma$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"OK"`) | whole dollars | Form 511 Line 21 |
| `ok.f511.l22` | 2025 estimated tax payments | `ok.estimated_payments` | whole dollars | Form 511 Lines 22–23 |
| `ok.f511.l25` | Sales Tax Relief Credit (Form 538-S) | `$40 * qualified_exemptions` if `ok.sales_tax_relief.claimed = true` and `ok.household_gross_income <= $20,000` (or `<= $50,000` if dependent claimed, age 65+ by 12/31/2025, or physical disability); else `$0` | whole dollars | Form 511 Line 25; Form 538-S; Packet pp.15, 50–52 |
| `ok.f511.l28` | Oklahoma earned income credit | `0.05 * ok.eic.2020_fed_eic` (prorated by `min(1, max(0, l7 / l1))` via Sch. 511-G if `l7 < l1`) | whole dollars | Form 511 Line 28; Form 511-EIC; Packet p.15 |
| `ok.f511.l31` / `l33` | Total payments and credits | `l21 + l22 + l25 + l28` | whole dollars | Form 511 Lines 31, 33 |
| `ok.f511.l34` / `l38` | Overpayment / Refund | `max(0, ok.f511.l33 - ok.f511.l20)` | whole dollars | Form 511 Lines 34, 38 |
| `ok.f511.l39` / `l42` | Tax due | `max(0, ok.f511.l20 - ok.f511.l33)` | whole dollars | Form 511 Lines 39, 42 |
| `ok.summary.agi` | Oklahoma AGI | `ok.f511.l7` | whole dollars | Form 511 Line 7 |
| `ok.summary.taxable_income` | Oklahoma taxable income | `ok.f511.l13` | whole dollars | Form 511 Line 13 |
| `ok.summary.total_tax` | Oklahoma total tax after credits | `ok.f511.l20` | whole dollars | Form 511 Line 20 |
| `ok.summary.refund_or_owed` | Net refund (+) or tax due (-) | `ok.f511.l33 - ok.f511.l20` | whole dollars | Form 511 Lines 34, 39 |

## Conditions and edge cases

- **HB 2764 TY2025 confirmation (`ok-leg.hb2764.2025` pp. 10–12; `ok-otc.f511-pkt.2025` pp. 27–38):** Although Oklahoma HB 2764 was enacted in May 2025, `68 O.S. § 2355(C)` expressly retains the **6-bracket `0.25%`–`4.75%`** rate schedule for **tax years 2024 and 2025**. The restructured `0% / 2.5% / 3.5% / 4.5%` brackets in `68 O.S. § 2355(D)` take effect beginning **tax year 2026**.
- **Tax Table vs. $100,000+ Worksheet:** For `ok.f511.l13 < $100,000`, Form 511 Line 14a uses the 2025 Oklahoma Income Tax Table (`$50` intervals `[lo, lo+50)` evaluated at midpoint `lo + 25` under the 6-bracket schedule and rounded to whole dollars — exhaustively verified against all 2,000 rows in `ok-otc.f511-pkt.2025` pp. 27–38). At `>= $100,000`, Form 511 uses the two Tax Computation Worksheets on p. 38 (`$4,562 + 4.75% * (TI - 100,000)` for Single/MFS; `$4,373 + 4.75% * (TI - 100,000)` for MFJ/HOH/QSS).
- **Rounding (Packet p. 3):** Round all amounts on Form 511 and schedules to the nearest whole dollar (`< $0.50` down, `>= $0.50` up); round only the final total when summing intermediate cent amounts.
- **2020-Rule Oklahoma EITC (Form 511-EIC pp. 1–2):** Effective TY2022+, Oklahoma's 5% refundable EITC is computed using **2020 federal EIC rules** (including 2020 income phaseouts and investment income cap, with optional TY2024 prior-year earned income election). If `us.f1040.l27a > $0` and `ok.eic.2020_fed_eic` is not supplied (and not opted out), emit `Unsupported` (`ok.eic_2020_computation`) rather than guessing 2025 federal EIC equals 2020 federal EIC.
- **Retirement Exclusion (`Sch. 511-A` Lines 3–6):**
  - Line 3 (CSRS paid in lieu of Social Security) and Line 4 (U.S. Armed Forces military retirement) and Line 7 (U.S. RRB) are **100% exempt**.
  - Lines 5 and 6 share a combined **`$10,000` per-individual cap** (up to `$10,000` for taxpayer and `$10,000` for spouse on MFJ, each limited to their own qualifying retirement income included in Federal AGI). Early distributions (1099-R Box 7 code `"1"`) cannot be claimed on Line 5 but may qualify on Line 6.
- **Special Age 65+ Exemption (`Packet p. 9`):** Additional `$1,000` per qualifying individual age 65+ on or before Jan. 1, 2026 (`dob <= 1961-01-01`) only if Federal AGI (excluding traditional-to-Roth IRA conversions) `<= $15,000` (Single), `$25,000` (MFJ/QSS), `$12,500` (MFS), or `$19,000` (HOH).
- **Mandatory `Unsupported` boundaries & Conformance Checks 3 & 8:**
  - **Check 3 (`$0`-income baseline):** Baseline full-year resident facts (`ok.residency = "full_year_resident"`, all optional OK facts defaulting cleanly to `false`/`$0`) yield `ok.f511.l20 = $0` (`total_tax = $0`) and zero `Error` or `Unsupported` diagnostics.
  - **Check 8 (`ok.scope`):** `ok.scope` reads `ok.residency` (emitting `"ok.nonresident"` when `!= "full_year_resident"`), `ok.out_of_state_income` (`"ok.out_of_state_income"` when `> 0`), `ok.other_state_credit_claimed` (`"ok.other_state_credit"` when `true`), `us.f1040.l2a` vs `ok.non_ok_muni_interest`, `us.f1040.l27a` vs `ok.eic.2020_fed_eic`, and `ok.unsupported.*` (including `ok.unsupported.test`) so `export_pdf` refuses cleanly when out-of-scope features are active.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/ok/ok-single-w2.toml`) | Single full-year OK resident; W-2 wages `$65,000`, OK withheld `$2,500` | `ok.f511.l1 = $65,000`, `ok.f511.l10 = $6,350`, `ok.f511.l11 = $1,000`, `ok.f511.l13 = $57,650`, `ok.f511.l14a = $2,551`, `ok.f511.l20 = $2,551`, `ok.f511.l21 = $2,500`, `ok.f511.l39 = $51` |
| Hand-derived (`fixtures/states/2025/ok/ok-mfj-dependents.toml`) | MFJ full-year OK residents; W-2 wages `$85,000`, OK withheld `$2,600`; 2 dependent children (`us.f1040.l19 = $4,400`) | `ok.f511.l1 = $85,000`, `ok.f511.l10 = $12,700`, `ok.f511.l11 = $4,000`, `ok.f511.l13 = $68,300`, `ok.f511.l14a = $2,868`, `ok.f511.l15 = $220`, `ok.f511.l20 = $2,648`, `ok.f511.l39 = $48` |
| Hand-derived (`fixtures/states/2025/ok/ok-senior-retirement-ss.toml`) | Single age 68 (`dob = 1957-04-10`); 1099-R pension `$28,000` (OK withheld `$800`), SSA-1099 `$24,000` (`us.f1040.l6b = $9,600`, `us.f1040.l11a = $37,600`) | `ok.sch511a.l2 = $9,600`, `ok.sch511a.l6 = $10,000`, `ok.f511.l7 = $18,000`, `ok.f511.l10 = $6,350`, `ok.f511.l11 = $1,000`, `ok.f511.l13 = $10,650`, `ok.f511.l14a = $319`, `ok.f511.l38 = $481` |
| Hand-derived (`fixtures/states/2025/ok/ok-investor-treasury-cg.toml`) | Single full-year OK resident; W-2 `$80,000` (OK withheld `$3,500`), bank int `$5,000`, US Treasury int `$4,000`, LTCG `$20,000` (`Federal AGI = $109,000`) | `ok.sch511a.l1 = $4,000`, `ok.f511.l7 = $105,000`, `ok.f511.l13 = $97,650`, `ok.f511.l14a = $4,451`, `ok.f511.l39 = $951` |
| Hand-derived (`fixtures/states/2025/ok/ok-high-earner.toml`) | MFJ full-year OK residents; W-2 wages `$260,000`, OK withheld `$10,500` | `ok.f511.l7 = $260,000`, `ok.f511.l12 = $14,700`, `ok.f511.l13 = $245,300`, `ok.f511.l14a = $11,275`, `ok.f511.l39 = $775` |
| Boundary (`fixtures/states/2025/ok/ok-nonresident-boundary.toml`) | Single nonresident (`ok.residency = "nonresident"`), W-2 `$50,000` | `expected_unsupported = ["ok.nonresident"]` |

## Changes from prior year

- **TY2024 -> TY2025 (`ok-otc.f511-pkt.2025` p. 3; `ok-leg.hb2764.2025`):** Rates (`0.25%`–`4.75%`), standard deduction (`$6,350`/`$12,700`/`$9,350`), and `$1,000` exemptions remain unchanged for TY2025. HB 2764 rate cuts and bracket consolidation (`0%`–`4.5%`) take effect beginning TY2026 (`68 O.S. § 2355(D)`). Schedule 511-C line 6 added poll worker paid-leave exemption; Form 511-CR added Electric Vehicle Charging Tax Credit.

## Open questions

- None for Tier 1 full-year resident Form 511 rules. Note that `QSS` uses the MFJ `$25,000` special age 65+ AGI cap in `params/ok.toml` (`ok-otc.f511-pkt.2025` p. 9 lists "Joint return" without explicitly printing QSS, whereas Form 511 Line 10 and the Tax Table explicitly group QSS with MFJ).

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/ok-2025.toml`):** `cargo xtask fetch-sources --filter ok-2025.toml` verified all `5/5` primary OK-OTC / OK-Legislature sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs & `crates/t4a-states-2025/params/ok.toml`:**
    - Verified `ok-leg.hb2764.2025` pp.10–12 (`68 O.S. § 2355(C)`): confirmed the 6-bracket `0.25%`–`4.75%` schedule applies to tax years 2024 and 2025 (`$1,000/$2,500/$3,750/$4,900/$7,200` Single/MFS; `$2,000/$5,000/$7,500/$9,800/$14,400` MFJ/HOH/QSS), while the `0%/2.5%/3.5%/4.5%` restructure under `68 O.S. § 2355(D)` begins tax year 2026.
    - Verified `ok-otc.f511-pkt.2025` pp.3, 5, 8–11, 15–20, 25, 27–38, 42–47: filing thresholds (`$7,350/$14,700/$7,350/$10,350/$13,700`, dependent `$6,350`), standard deduction (`$6,350/$12,700/$9,350`), Schedule 511-D `$17,000` non-medical/non-charitable itemized cap, `$1,000` exemptions & special age 65+ AGI caps (`$15,000/$25,000/$12,500/$19,000`, `dob <= 1961-01-01`), Schedule 511-A 100% Social Security/CSRS/military/RRB/US-obligation exclusions and `$10,000` per-person retirement exclusion (Lines 5–6), Schedule 511-F `max(20% child care, 5% CTC+ACTC)` for Federal AGI `<= $100,000`, `ok-otc.f538-s.2025` `$40`/exemption Sales Tax Relief Credit (`<= $20,000` / `$50,000` limits), and `ok-otc.f511-eic.2025` 5% refundable EIC under 2020 federal rules.
    - Programmatically verified the 2025 Oklahoma Income Tax Table (`ok-otc.f511-pkt.2025` pp.27–38, `$0`–`$99,999` in `$50` midpoint buckets) and `$100,000+` Computation Worksheets (`$4,562` / `$4,373` + `4.75%` over `$100,000`) with `0` discrepancies.
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `ok.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Confirmed `Check 6` `$0..$1,000,000` W-2 monotonicity (`0` children -> Child Care/CTC = `$0`, `0` tax dips across all 154 test points for `single` and `mfj`), `Check 3` `$0`-income baseline (`ok.f511.l20 = $0`), and `Check 8` `ok.scope` (`ok.residency`, `ok.out_of_state_income`, `ok.other_state_credit_claimed`, `ok.unsupported.*`).
  - **Fixtures (`fixtures/states/2025/ok/*.toml`):** Confirmed all `[expected]` values are quoted TOML strings, all `us.*` node IDs exist in `crates/t4a-fed-2025/src/rules/`, re-derived all state calculations, and ran federal-only `t4a check` (`jurisdictions = ["us"]`): `6/6` passed with `0` failures and `0` unread facts.

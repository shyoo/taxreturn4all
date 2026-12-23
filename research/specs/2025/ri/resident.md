# Rhode Island Resident Individual Income Tax (Form RI-1040) — TY2025

| | |
|---|---|
| Form | `ri1040` (2025 Form RI-1040, Resident Individual Income Tax Return, with Schedules M, E, W, I, EIC, and Form IND-HEALTH) |
| Sources | `ri-dot.ri1040.2025`, `ri-dot.i1040.2025`, `ri-dot.rate-ws.2025`, `ri-dot.tax-tables.2025`, `ri-dot.sch-m.2025`, `ri-dot.ss-ws.2025`, `ri-dot.ind-health.2025`, `ri-dot.ind-health-instr.2025`, `ri-dot.i1040nr.2025` |
| Author | Stage A Spec Author, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached `ri-dot.{ri1040,i1040,rate-ws,tax-tables,sch-m,ss-ws,ind-health,ind-health-instr,i1040nr}.2025`, `crates/t4a-states-2025/params/ri.toml`, Z3 `[tax_brackets]`, `$0..$1,000,000` monotonicity across `$254,250–$283,250` phaseout, `ri.health_coverage.full_year` `Value::Absent` default (`Check 3`/`5`/`6`/`8`), and all 6 `ri` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Partially supported (Tier 1 full-year Rhode Island residents): Form RI-1040 lines `l1`–`l17` starting from Federal AGI (`ri.ri1040.l1 = us.f1040.l11a`), RI Schedule M modifications (`l1a` U.S. government obligations interest, `l1d` Railroad Retirement, `l1s` Social Security modification for born `<= 1959-03-01` under indexed AGI limits, `l1t` up-to-`$50,000` pension/annuity exclusion for born `<= 1959-03-01` under indexed AGI limits, `l1v` military service pension, `l2a` non-RI state/municipal bond interest), Line 4 RI standard deduction (`$10,900`/`$21,800`/`$16,350` with `$254,250`–`$283,250` 20% step-down phaseout), Line 6 personal/dependent exemptions (`$5,100` each via Schedule E, with identical `$254,250`–`$283,250` phaseout), Line 8 progressive 3-bracket tax (`3.75%`/`4.75%`/`5.99%` indexed TY2025 thresholds via 2025 RI Tax Table `< $100,000` and Computation Worksheet `>= $100,000`), Line 9a RI Dependent Care Credit (`25%` of federal Schedule 3 line 2 via Schedule I), Line 12b Individual Mandate Penalty (defaults cleanly to full-year coverage `$0` when optional coverage fact is unset; `Unsupported` `ri.health_mandate_penalty` when non-coverage is indicated), Line 14a RI withholding (`Schedule W`), Line 14b estimated payments, and Line 14d refundable RI Earned Income Credit (`16%` of Federal EITC via Schedule EIC). Out of scope / `Unsupported`: part-year/nonresident returns (`ri.nonresident`, Form RI-1040NR), credit for taxes paid to other states (`ri.other_state_credit`, Line 9b / Schedule II / RI-1040MU), Schedule CR credits/recapture (`ri.other_credits`, Lines 9c/10b), Property Tax Relief Credit (`ri.property_tax_credit`, Line 14c / RI-1040H), Lead Paint Credit (`ri.lead_paint_credit`, Line 14e / RI-6238), Schedule HR1 P.L. 119-21 business add-backs (`ri.hr1_addback`), Schedule U use tax if nonzero/unconfirmed (`ri.use_tax`), and Form IND-HEALTH penalty calculation (`ri.health_mandate_penalty`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | RI-1040 Instructions (2025) p.I-4 |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income | Form RI-1040 Line 1; Instructions p.I-4 |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (non-RI muni bond check) | Schedule M Line 2a; Instructions p.I-10 |
| `us.f1040.l5b` | Money | Taxable pensions and annuities (eligible for Sch. M Line 1t; IRAs on `l4b` are NOT eligible) | Instructions pp.I-9..I-10 |
| `us.f1040.l6a`, `us.f1040.l6b` | Money | Total and federally taxable Social Security benefits | Social Security Modification Worksheet (2025) p.18 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | RI Schedule EIC Line 39; Instructions p.I-7 |
| `us.f2441.l11` | Money | Federal Child and Dependent Care Credit (`Schedule 3 line 2`) | RI Schedule I Line 20; Instructions p.I-6 |
| `us.1099-int.*.box3` | Money | Interest from U.S. government obligations | Schedule M Line 1a; Instructions p.I-9 |
| `us.1099-r.*.boxes` | Struct | Retirement distributions (`box2a`, `7.ira_sep_simple` — IRAs excluded from Line 1t) | Instructions p.I-10 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (`<= 1959-03-01` full retirement age check for Sch. M Lines 1s/1t) | Instructions pp.I-9..I-10; SS Worksheet |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | If true, exemption amount on Line 6 is `$0` | Instructions p.I-5 |
| `us.person.<n>.*` | Struct | Dependents claimed on RI Schedule E (`$5,100` exemption each) | RI Schedule E; Instructions pp.I-5, I-7..I-8 |
| `us.w2.*.box15`, `box17` | String/Money | Employer state (`"RI"`) and RI income tax withheld (excludes RI TDI/SDI) | RI Schedule W; Instructions pp.I-5, I-7 |
| `us.1099-*.state` / withholding | Money | RI withholding on Forms 1099/W-2G matching `"RI"` | RI Schedule W; Instructions p.I-7 |
| `ri.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | Instructions p.I-1 |
| `ri.health_coverage.full_year` | Bool | Optional: whether tax household had full-year Minimum Essential Coverage (defaults `true` so Check 3 `$0`-income baseline passes cleanly; `false` triggers `Unsupported` `ri.health_mandate_penalty`) | Form RI-1040 Line 12b; IND-HEALTH Instructions p.IND-1 |
| `ri.non_ri_muni_interest` | Money | Non-Rhode Island state/municipal bond interest exempt federally (defaults `$0` if `us.f1040.l2a == $0`) | Schedule M Line 2a; Instructions p.I-10 |
| `ri.estimated_payments` | Money | 2025 RI estimated tax and extension payments | Form RI-1040 Lines 14b, 14f |
| `ri.use_tax_due` | Money | RI use tax from Schedule U (optional, defaults `$0`) | Form RI-1040 Line 12a; Instructions p.I-11 |
| `ri.other_state_credit_claimed` | Bool | Claiming RI Schedule II credit for tax paid to another state (triggers `Unsupported`) | Form RI-1040 Line 9b; Instructions p.I-6 |
| `ri.unsupported.*` | Any | Generic test/unsupported boundary trigger facts read by `ri.scope` | Conformance Check 8 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ri.ri1040.l1` | Federal AGI | `us.f1040.l11a` | whole dollars | Form RI-1040 Line 1; Instructions p.I-4 |
| `ri.schm.l1a` | U.S. government obligations interest | $\Sigma$ `us.1099-int.*.box3` (reduced by investment interest on Fed Sch. A if any) | whole dollars | Sch. M Line 1a; Instructions p.I-9; RIGL § 44-30-12(c)(1) |
| `ri.schm.l1s` | Social Security income modification | If (`taxpayer_dob <= 1959-03-01` or (`mfj` and `spouse_dob <= 1959-03-01`)) AND `ri.ri1040.l1 < agi_limit` (`$107,000` single/mfs/hoh; `$133,750` mfj/qss): `us.f1040.l6b * eligible_ss_share` (`1.0` if all recipients `<= 1959-03-01`); else `$0` | whole dollars | Sch. M Line 1s; SS Worksheet p.18; RIGL § 44-30-12(c)(8) |
| `ri.schm.l1t` | Pension/annuity income modification | If `ri.ri1040.l1 <= agi_limit` (`$107,000` single/mfs/hoh; `$133,750` mfj/qss): for each spouse born `<= 1959-03-01`, `min($50,000, non_ira_non_military_non_rrb_pension_l5b)`; else `$0` | whole dollars | Sch. M Line 1t; Instructions pp.I-9..I-10; RIGL § 44-30-12(c)(9) |
| `ri.schm.l1y` | Total modifications decreasing Fed AGI | `- (ri.schm.l1a + ri.schm.l1d + ri.schm.l1s + ri.schm.l1t + ri.schm.l1v)` (negative amount) | whole dollars | Sch. M Line 1y; Instructions p.I-10 |
| `ri.schm.l2a` | Non-RI state/municipal bond interest | `ri.non_ri_muni_interest` | whole dollars | Sch. M Line 2a; Instructions p.I-10 |
| `ri.schm.l2m` | Total modifications increasing Fed AGI | `ri.schm.l2a` (other lines `$0` in Tier 1 baseline) | whole dollars | Sch. M Line 2m; Instructions p.I-11 |
| `ri.schm.l3` | Net Modifications to Federal AGI | `ri.schm.l1y + ri.schm.l2m` | whole dollars | Sch. M Page 2 Line 3 |
| `ri.ri1040.l2` | Net modifications to Federal AGI | `ri.schm.l3` | whole dollars | Form RI-1040 Line 2 |
| `ri.ri1040.l3` | Modified Federal AGI | `ri.ri1040.l1 + ri.ri1040.l2` | whole dollars | Form RI-1040 Line 3 |
| `ri.ri1040.phaseout_factor` | Std deduction / exemption factor | If `l3 <= $254,250`: `1.00`; elif `l3 - $254,250 > $29,000` (`> $283,250`): `0.00`; else `1.00 - 0.20 * ceil((l3 - $254,250) / $7,250)` (`0.80`, `0.60`, `0.40`, or `0.20`) | exact ratio | Tax Rate & Worksheets (2025) p.1 |
| `ri.ri1040.l4` | RI Standard Deduction | `base_std_ded * ri.ri1040.phaseout_factor`, where base = `$10,900` (`single`/`mfs`), `$16,350` (`hoh`), `$21,800` (`mfj`/`qss`) | whole dollars | Form RI-1040 Line 4; Worksheets p.1 |
| `ri.ri1040.l5` | Modified AGI minus standard deduction | `max(0, ri.ri1040.l3 - ri.ri1040.l4)` | whole dollars | Form RI-1040 Line 5 |
| `ri.sche.l5` | Total exemptions count | `0` if taxpayer can be claimed as dependent; else (`1` + `1` if `mfj` + count of dependents) | integer | RI Schedule E Line 5; Instructions pp.I-5, I-8 |
| `ri.ri1040.l6` | Exemption amount | `(ri.sche.l5 * $5,100) * ri.ri1040.phaseout_factor` | whole dollars | Form RI-1040 Line 6; Worksheets p.1 |
| `ri.ri1040.l7` | RI Taxable Income | `max(0, ri.ri1040.l5 - ri.ri1040.l6)` | whole dollars | Form RI-1040 Line 7 |
| `ri.ri1040.l8` | RI income tax | If `l7 < $100,000`: 2025 RI Tax Table (`$0` for `[0, 50)`; else `$50` bucket `[lo, lo+50)` evaluated at midpoint `lo + 25` on `3.75%/4.75%/5.99%` schedule, rounded to dollars); else: Tax Computation Worksheet (`$100,000..$181,650`: `l7 * 4.75% - $799.00`; `> $181,650`: `l7 * 5.99% - $3,051.46`) | whole dollars | Form RI-1040 Line 8; Tax Tables pp.T-1..T-7 |
| `ri.schi.l22` | RI allowable federal care credit | `min(ri.ri1040.l8, 0.25 * us.f2441.l11)` | whole dollars | RI Schedule I Lines 19–22; Instructions p.I-6 |
| `ri.ri1040.l9a` | RI pct of allowable federal credit | `ri.schi.l22` | whole dollars | Form RI-1040 Line 9a |
| `ri.ri1040.l9d` | Total RI credits | `ri.ri1040.l9a + ri.ri1040.l9b + ri.ri1040.l9c` (`l9b = l9c = $0` in Tier 1) | whole dollars | Form RI-1040 Line 9d |
| `ri.ri1040.l10a` | RI income tax after credits | `max(0, ri.ri1040.l8 - ri.ri1040.l9d)` | whole dollars | Form RI-1040 Line 10a |
| `ri.ri1040.l12a` | Use/Sales tax due | `ri.use_tax_due` (defaults `$0`) | whole dollars | Form RI-1040 Line 12a |
| `ri.ri1040.l12b` | Individual Mandate Penalty | `$0` when `ri.health_coverage.full_year != false`; `Unsupported` (`ri.health_mandate_penalty`) when `false` | whole dollars | Form RI-1040 Line 12b; IND-HEALTH |
| `ri.ri1040.l13a` / `l13b` | Total RI tax and contributions | `l10a + l10b + l11 + l12a + l12b` (`l10b = l11 = $0` in Tier 1) | whole dollars | Form RI-1040 Lines 13a–13b |
| `ri.ri1040.l14a` | RI income tax withheld (Schedule W) | $\Sigma$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"RI"`, excluding RI TDI/SDI) | whole dollars | Form RI-1040 Line 14a; Sch. W |
| `ri.ri1040.l14b` | 2025 estimated & extension payments | `ri.estimated_payments` | whole dollars | Form RI-1040 Lines 14b, 14f |
| `ri.scheic.l41` | RI Earned Income Credit (16%) | `0.16 * us.f1040.l27a` | whole dollars | RI Schedule EIC Lines 39–41; Instructions p.I-7 |
| `ri.ri1040.l14d` | RI earned income credit | `ri.scheic.l41` | whole dollars | Form RI-1040 Line 14d |
| `ri.ri1040.l14g` / `l14i` | Total / Net payments and credits | `l14a + l14b + l14d` | whole dollars | Form RI-1040 Lines 14g, 14i |
| `ri.ri1040.l15a` / `l15c` | Amount due | `max(0, ri.ri1040.l13b - ri.ri1040.l14i)` | whole dollars | Form RI-1040 Lines 15a, 15c |
| `ri.ri1040.l16` / `l17` | Overpayment / Refund | `max(0, ri.ri1040.l14i - ri.ri1040.l13b)` | whole dollars | Form RI-1040 Lines 16–17 |
| `ri.summary.agi` | RI Modified Federal AGI | `ri.ri1040.l3` | whole dollars | Form RI-1040 Line 3 |
| `ri.summary.taxable_income` | RI Taxable Income | `ri.ri1040.l7` | whole dollars | Form RI-1040 Line 7 |
| `ri.summary.total_tax` | RI Total Tax | `ri.ri1040.l13b` | whole dollars | Form RI-1040 Line 13b |
| `ri.summary.refund_or_owed` | Net refund (+) or amount due (-) | `ri.ri1040.l14i - ri.ri1040.l13b` | whole dollars | Form RI-1040 Lines 15a, 16 |

## Conditions and edge cases

- **No itemized deductions:** Rhode Island does not allow federal itemized deductions (`Instructions p.I-4`); all residents use the RI Standard Deduction (`$10,900` / `$21,800` / `$16,350`), subject to the `$254,250`–`$283,250` step-down phaseout.
- **Pension/Annuity `$50,000` Modification (`Schedule M` Line 1t; `RIGL § 44-30-12(c)(9)`):** Effective for tax year 2025, Rhode Island increased the maximum pension/annuity modification from `$20,000` to **`$50,000` per qualifying individual** born on or before **March 1, 1959** whose Federal AGI is **`<= $107,000`** (`single`/`mfs`/`hoh`) or **`<= $133,750`** (`mfj`/`qss`). **IRAs (`1040 line 4b`) do NOT qualify** — only pensions and annuities (`1040 line 5b`) qualify. Military service pensions (`Line 1v`) and Railroad Retirement (`Line 1d`) are 100% exempt on their own lines and not subject to the `$50,000` cap or AGI limit.
- **Social Security Modification (`Schedule M` Line 1s; `RIGL § 44-30-12(c)(8)`):** Note the statutory inequality nuance: the 2025 Social Security Modification Worksheet line 7 tests whether Federal AGI is **strictly less than** (`<`) `$107,000` / `$133,750`, whereas Schedule M Line 1t tests `<=`. When both spouses (or a single filer) were born on or before `1959-03-01`, 100% of `us.f1040.l6b` is excluded; if MFJ and only one spouse reached `1959-03-01`, the exclusion is prorated by that spouse's share of `us.f1040.l6a`.
- **RI-1040 Check 3 `$0`-income & Health Mandate Default:** In `t4a-testkit::conformance` Check 3 (and Checks 5/6/8), only `ri.residency = "full_year_resident"` and baseline federal facts are set (`ri.health_coverage.full_year` is `Value::Absent`). Implementations MUST test `matches!(c.get("ri.health_coverage.full_year"), Value::Bool(false))` so `Value::Absent` defaults cleanly to `true` (noting also that even if uninsured, `IND-HEALTH` code `"NC"` exempts households below the RI filing threshold of `std_ded + exemptions * $5,100`). Only explicit `ri.health_coverage.full_year = false` emits `Diagnostic::unsupported` `"ri.health_mandate_penalty"`.
- **Check 8 (`ri.scope`):** `ri.scope` reads `ri.residency` (`"ri.nonresident"` if `!= "full_year_resident"`), `ri.health_coverage.full_year` (`"ri.health_mandate_penalty"` if `false`), `ri.other_state_credit_claimed` (`"ri.other_state_credit"` if `true`), `us.f1040.l2a` vs `ri.non_ri_muni_interest`, and `ri.unsupported.*` (including `ri.unsupported.test`).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/ri/ri-single-w2.toml`) | Single full-year RI resident; W-2 `$75,000`, RI withheld `$2,500` | `ri.ri1040.l1 = $75,000`, `ri.ri1040.l4 = $10,900`, `ri.ri1040.l6 = $5,100`, `ri.ri1040.l7 = $59,000`, `ri.ri1040.l8 = $2,213`, `ri.ri1040.l13b = $2,213`, `ri.ri1040.l17 = $287` |
| Hand-derived (`fixtures/states/2025/ri/ri-mfj-dependents-eitc.toml`) | MFJ full-year RI residents; W-2 `$32,000`, RI withheld `$400`; 2 dependent children (`us.f1040.l27a = $6,825`) | `ri.ri1040.l4 = $21,800`, `ri.ri1040.l6 = $20,400`, `ri.ri1040.l7 = $0`, `ri.ri1040.l8 = $0`, `ri.ri1040.l14d = $1,092` (`16% * $6,825`), `ri.ri1040.l17 = $1,492` |
| Hand-derived (`fixtures/states/2025/ri/ri-senior-retirement-ss.toml`) | Single age 68 (`dob = 1957-04-10`); W-2 `$40,000` (withheld `$1,500`), 1099-R non-IRA pension `$35,000` (withheld `$500`), SSA-1099 `$24,000` (`us.f1040.l6b = $20,400`, Fed AGI `$95,400 < $107,000`) | `ri.schm.l1s = $20,400`, `ri.schm.l1t = $35,000`, `ri.ri1040.l3 = $40,000`, `ri.ri1040.l7 = $24,000`, `ri.ri1040.l8 = $901`, `ri.ri1040.l17 = $1,099` |
| Hand-derived (`fixtures/states/2025/ri/ri-investor-treasury-cg.toml`) | Single full-year RI resident; W-2 `$80,000` (RI withheld `$3,500`), bank int `$5,000`, US Treasury int `$4,000`, LTCG `$20,000` (`Federal AGI = $109,000`) | `ri.schm.l1a = $4,000`, `ri.ri1040.l3 = $105,000`, `ri.ri1040.l7 = $89,000`, `ri.ri1040.l8 = $3,430`, `ri.ri1040.l17 = $70` |
| Hand-derived (`fixtures/states/2025/ri/ri-high-earner-phaseout.toml`) | MFJ full-year RI residents; W-2 `$295,000` (`> $283,250` full phaseout), RI withheld `$15,000` | `ri.ri1040.l4 = $0`, `ri.ri1040.l6 = $0`, `ri.ri1040.l7 = $295,000`, `ri.ri1040.l8 = $14,619`, `ri.ri1040.l17 = $381` |
| Boundary (`fixtures/states/2025/ri/ri-mandate-penalty-boundary.toml`) | Single full-year RI resident, `ri.health_coverage.full_year = false`, W-2 `$75,000` | `expected_unsupported = ["ri.health_mandate_penalty"]` |

## Changes from prior year

- **TY2024 -> TY2025 (`ri-dot.i1040.2025` p.I-1, pp.I-9..I-13):** Inflation adjustments increased brackets (`$79,900` / `$181,650`), standard deduction (`$10,900` / `$21,800` / `$16,350`), exemption (`$5,100`), phaseout threshold (`$254,250`, `$7,250` step), and SS/pension AGI caps (`$107,000` / `$133,750`). Schedule M Line 1t pension/annuity exclusion increased from `$20,000` to `$50,000` per qualifying individual (`RIGL § 44-30-12(c)(9)`). Added RI Schedule HR1 decoupling from P.L. 119-21 business provisions (§ 163(j), § 174A, § 179(b), § 181).

## Open questions

- None for Tier 1 full-year resident Form RI-1040 rules.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/ri-2025.toml`):** `cargo xtask fetch-sources --filter ri-2025.toml` verified all `9/9` primary RI-DOT sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs & `crates/t4a-states-2025/params/ri.toml`:**
    - Verified `ri-dot.ri1040.2025` pp.1–5, `ri-dot.i1040.2025` pp.I-1..I-13, and `ri-dot.rate-ws.2025` p.1: uniform `3.75%/4.75%/5.99%` TY2025 brackets (`$79,900` / `$181,650`), RI standard deduction (`$10,900`/`$21,800`/`$16,350`, no federal itemized deductions allowed), `$5,100` personal/dependent exemptions (`$0` if dependent), and identical `$254,250–$283,250` 20% step-down phaseout (`$7,250` step, `$29,000` max excess).
    - Programmatically verified all `2,000` rows of the 2025 RI Tax Table (`ri-dot.tax-tables.2025` pp.T-1..T-7) and `$100,000+` Tax Computation Worksheet (`4.75% - $799.00` and `5.99% - $3,051.46`) with `0` discrepancies.
    - Verified `ri-dot.sch-m.2025`, `ri-dot.ss-ws.2025` p.18, and `ri-dot.i1040.2025` pp.I-9..I-11: TY2025 `$50,000` per-person pension/annuity exclusion (`Line 1t`, `dob <= 1959-03-01`, `1040 line 5b` non-IRA pensions/annuities only, Federal AGI `<= $107,000`/`$133,750`), Social Security modification (`Line 1s`, `dob <= 1959-03-01`, Federal AGI strictly `< $107,000`/`$133,750`), `25%` Child Care Credit (`Schedule I`), `16%` refundable RI EIC (`Schedule EIC`), and `ri-dot.ind-health-instr.2025` pp.IND-7..IND-8 (`$57.92`/`$28.96`, `$2,085` cap, `2.5%`, `$357/mo`).
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `ri.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Swept `$0..$1,000,000` (including `$250` steps across `$254,000–$284,000`) for `single` and `mfj`: confirmed stepping down std ded & exemptions INCREASES RI tax (`0` dips across all 154 test points, confirming `Check 6` monotonicity).
    - Confirmed `ri.health_coverage.full_year` uses `matches!(c.get("ri.health_coverage.full_year"), Value::Bool(false))` so `Value::Absent` defaults cleanly to `true` on `Check 3`, `Check 5`, `Check 6`, and `Check 8`.
  - **Fixtures (`fixtures/states/2025/ri/*.toml`):** Confirmed all `[expected]` values are quoted TOML strings, all `us.*` node IDs exist in `crates/t4a-fed-2025/src/rules/`, re-derived all state calculations, and ran federal-only `t4a check` (`jurisdictions = ["us"]`): `6/6` passed with `0` failures and `0` unread facts.

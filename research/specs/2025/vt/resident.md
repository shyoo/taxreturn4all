# Vermont Resident Individual Income Tax (Form IN-111) — TY2025

| | |
|---|---|
| Form | `in111` (2025 Form IN-111, Vermont Income Tax Return, with Schedules IN-112, IN-119, IN-153) |
| Sources | `vt-tax.in111.2025`, `vt-tax.in111-instr.2025`, `vt-tax.in112.2025`, `vt-tax.in112-instr.2025`, `vt-tax.in119.2025`, `vt-tax.in119-instr.2025`, `vt-tax.rate-sched.2025`, `vt-tax.tax-tables.2025`, `vt-tax.in113.2025`, `vt-tax.in153.2025`, `vt-tax.in153-instr.2025`, `vt-leg.vsa32-5822.2025`, `vt-leg.vsa32-5828b.2025`, `vt-leg.vsa32-5830e.2025`, `vt-leg.vsa32-5830f.2025` |
| Author | Stage A Spec Author, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached `vt-tax.{in111,in111-instr,in112,in112-instr,in119,in119-instr,rate-sched,tax-tables,in113,in153,in153-instr}.2025` and `vt-leg.vsa32-{5822,5828b,5830e,5830f}.2025`, `crates/t4a-states-2025/params/vt.toml`, Z3 `[tax_brackets]`, `$0..$1,000,000` monotonicity across `$150k` minimum tax, conformance readiness (`Check 3`/`Check 8`), and all 6 `vt` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Partially supported (Tier 1 full-year Vermont residents): Form IN-111 starting from Federal AGI (`vt.in111.l1 = us.f1040.l11a`), Schedule IN-112 Part I modifications (`l3` non-Vermont state/local obligations interest addition, `l7` U.S. government obligations interest subtraction, `l8` Schedule IN-153 Part I `$5,000` flat capital gains exclusion capped at `40%` of FTI, `l10` taxable state income tax refund, `l12` Social Security exemption with `$55k–$65k` / `$70k–$80k` AGI phaseouts or `$10,000` non-SS government pension exemption, `l13` Act 71 military retirement exemption with `$125k–$175k` AGI phaseout, `l14` Railroad Retirement), Line 4 VT standard deduction (`$7,650`/`$15,300`/`$11,450` + `$1,250` per age 65+ or blind federal box), Line 5 personal exemptions (`$5,300` each for self, MFJ spouse, and dependents), Line 8 progressive 4-bracket tax (`3.35%`/`6.60%`/`7.60%`/`8.75%` via 2025 VT Tax Tables `< $75,000` and Tax Rate Schedules `>= $75,000`) plus `3%` minimum tax on `(Federal AGI - U.S. obligations interest)` when `Federal AGI > $150,000`, Lines 11–13 nonrefundable `5%` charitable contribution credit (max `$1,000`), Line 26a/26b withholding/estimated payments, and Line 26c / Schedule IN-112 Part II refundable credits (`72%` Child & Dependent Care Credit, `$1,000`/child Vermont Child Tax Credit for children born 2019–2025 with `$125,000`–`$174,000` AGI phaseout, and VT EITC at `38%` of federal EITC with qualifying children or `100%` of federal EITC with 0 qualifying children). Out of scope / `Unsupported`: part-year/nonresident returns (`vt.nonresident`, Schedule IN-113), credit for tax paid to another state/province (`vt.other_state_credit`, Line 17 / Schedule IN-117), Schedule IN-119 Part I 24% federal tax adjustments & Part II credits (`vt.in119_adjustments`, `vt.in119_credits`), Schedule IN-153 Part II 40% percentage capital gain exclusion (`vt.capital_gain_percentage_exclusion`), Line 21 self-employed Child Care Contribution (`0.11%` when VT SE income exists, `vt.child_care_contribution`), Line 22 use tax if nonzero/unconfirmed (`vt.use_tax`), and bonus depreciation/medical/student-loan/veteran-credit add-ons unless explicitly supported. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | IN-111 Instructions (2025) p.6 |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income | Form IN-111 Line 1; Instructions p.6 |
| `us.f1040.l15` | Money | Federal Taxable Income (used for 40% FTI cap on Schedule IN-153 Line 20) | Schedule IN-153 Line 20 |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (non-VT muni bond check) | Schedule IN-112 Line 1–3 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits on federal Form 1040 | Schedule IN-112 Instructions p.2 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | Schedule IN-112 Part II Line 6 |
| `us.eic.qualifying_children` | Int | Qualifying children count for federal EIC (`> 0` -> 38%, `0` -> 100%) | Schedule IN-112 Part II Line 5, 7; 32 V.S.A. § 5828b |
| `us.f2441.l11` | Money | Federal Child and Dependent Care Credit | Schedule IN-112 Part II Line 1 |
| `us.schd.l15`, `l16`, `l18`, `l19` | Money | Federal Schedule D net LTCG, combined gain/loss, 28% rate gain, unrecaptured § 1250 gain | Schedule IN-153 Lines 1–4 |
| `us.sch1.l1` | Money | Taxable state/local tax refunds included in Federal AGI | Schedule IN-112 Line 10 |
| `us.scha.l14` | Money | Federal Schedule A charitable gifts (or `vt.charitable_contributions` for non-itemizers) | IN-111 Lines 11–13; Instructions p.7 |
| `us.1099-int.*.box3` | Money | Interest from U.S. government obligations | Schedule IN-112 Line 7; Instructions p.1 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (`< 1961-01-02` for `$1,250` 65+ standard deduction addition) | IN-111 Instructions p.7 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind (`$1,250` standard deduction addition per box) | IN-111 Instructions p.7 |
| `us.taxpayer.can_be_claimed_as_dependent`, `us.spouse.can_be_claimed_as_dependent` | Bool | Dependent status (personal exemption `5a`/`5b` = 0 if claimable as dependent) | IN-111 Instructions p.7 |
| `us.person.<n>.*` | Struct | Dependents claimed (`$5,300` exemption each; those born `2019-01-01`..`2025-12-31` qualify for VT Child Tax Credit) | IN-111 Line 5c; Sch. IN-112 Part II Lines 3–4 |
| `us.w2.*.box15`, `box17` | String/Money | Employer state (`"VT"`) and Vermont income tax withheld | Form IN-111 Line 26a |
| `us.1099-*.state` / withholding | Money | Vermont withholding on Forms 1099/W-2G matching `"VT"` | Form IN-111 Line 26a |
| `vt.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | IN-111 Instructions pp.5–6 |
| `vt.non_vt_muni_interest` | Money | Non-Vermont state/municipal bond interest exempt federally (defaults `$0` if `us.f1040.l2a == $0`) | Schedule IN-112 Lines 1–3 |
| `vt.charitable_contributions` | Money | Optional charitable contributions for non-itemizers (defaults `$0`; falls back to `us.scha.l14` if itemizing) | Form IN-111 Line 11; Instructions p.7 |
| `vt.estimated_payments` | Money | 2025 VT estimated tax and extension payments | Form IN-111 Line 26b |
| `vt.use_tax_due` | Money | Vermont use tax (optional, defaults `$0`) | Form IN-111 Line 22 |
| `vt.other_state_credit_claimed` | Bool | Claiming Schedule IN-117 other-state tax credit (triggers `Unsupported`) | Form IN-111 Line 17 |
| `vt.capital_gains.percentage_exclusion_claimed` | Bool | Electing Schedule IN-153 Part II 40% percentage exclusion (triggers `Unsupported`) | Schedule IN-153 Part II |
| `vt.unsupported.*` | Any | Generic test/unsupported boundary trigger facts read by `vt.scope` | Conformance Check 8 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `vt.in111.l1` | Federal Adjusted Gross Income | `us.f1040.l11a` | whole dollars | Form IN-111 Line 1; Instructions p.6 |
| `vt.in112.l3` | Non-Vermont state/local obligations | `vt.non_vt_muni_interest` | whole dollars | Sch. IN-112 Part I Lines 1–3 |
| `vt.in112.l6` | Total Additions | `vt.in112.l3` (`l4 = $0` in Tier 1 baseline) | whole dollars | Sch. IN-112 Part I Line 6 |
| `vt.in112.l7` | Interest Income from U.S. Obligations | $\Sigma$ `us.1099-int.*.box3` | whole dollars | Sch. IN-112 Part I Line 7 |
| `vt.in153.l9` | Capital gains Flat Exclusion | If `min(us.schd.l15, us.schd.l16) > 0`: `min($5,000, max(0, min(l15, l16) - (us.schd.l18 + us.schd.l19)))`; else `$0` | whole dollars | Sch. IN-153 Part I Lines 1–9 |
| `vt.in153.l21` | Capital Gains Exclusion | `min(vt.in153.l9, 0.40 * us.f1040.l15)` (or `0` if `us.f1040.l15 <= 0`) | whole dollars | Sch. IN-153 Part III Lines 19–21 |
| `vt.in112.l8` | Capital Gains Exclusion | `vt.in153.l21` | whole dollars | Sch. IN-112 Part I Line 8 |
| `vt.in112.l10` | Taxable state/local tax refunds | `us.sch1.l1` | whole dollars | Sch. IN-112 Part I Line 10 |
| `vt.in112.l12` | Retirement Benefits Exempt (SS/Govt) | If `us.f1040.l6b > 0`: `full = $70,000` (`mfj`) / `$55,000` (other), `zero = $80,000` (`mfj`) / `$65,000` (other). If `l1 < full`: `1.00 * l6b`; elif `l1 >= zero`: `$0`; else `round_2_decimals((zero - l1) / $10,000) * l6b` (alternative non-SS govt pension max `$10,000` if elected) | whole dollars | Sch. IN-112 Part I Line 12; Instructions p.2; 32 V.S.A. § 5830e |
| `vt.in112.l18` | Total Subtractions | `l7 + l8 + l10 + l12 + l13 + l14` (`l13`/`l14` `$0` unless military/RRB present) | whole dollars | Sch. IN-112 Part I Line 18 |
| `vt.in112.l19` | Net Modifications to Federal AGI | `vt.in112.l6 - vt.in112.l18` (negative if subtractions exceed additions) | whole dollars | Sch. IN-112 Part I Line 19 |
| `vt.in111.l2` | Net Modifications to Federal AGI | `vt.in112.l19` | whole dollars | Form IN-111 Line 2 |
| `vt.in111.l3` | Federal AGI with Modifications | `vt.in111.l1 + vt.in111.l2` | whole dollars | Form IN-111 Line 3 |
| `vt.in111.l4` | 2025 VT Standard Deduction | Base (`$7,650` single/mfs, `$11,450` hoh, `$15,300` mfj/qss) + `$1,250 * fed_std_ded_boxes` (boxes for taxpayer `< 1961-01-02`, taxpayer blind; and if `mfj` or qualifying spouse exemption on `mfs`: spouse `< 1961-01-02`, spouse blind) | whole dollars | Form IN-111 Line 4; Instructions p.7 |
| `vt.in111.l5d` | Total Personal Exemptions | `5a` (`1` if taxpayer not dependent) + `5b` (`1` if `mfj` and spouse not dependent) + `5c` (count of federal dependents) | integer | Form IN-111 Lines 5a–5d; Instructions p.7 |
| `vt.in111.l5e` | Vermont Personal Exemption Deduction | `vt.in111.l5d * $5,300` | whole dollars | Form IN-111 Line 5e |
| `vt.in111.l6` | Std Deduction + Personal Exemptions | `vt.in111.l4 + vt.in111.l5e` | whole dollars | Form IN-111 Line 6 |
| `vt.in111.l7` | Vermont Taxable Income | `max(0, vt.in111.l3 - vt.in111.l6)` | whole dollars | Form IN-111 Line 7 |
| `vt.in111.l8` | Vermont Income Tax | `base_tax`: if `l7 < $75,000`: 2025 VT Tax Table (`$0` for `[0, 100)`; else `$100` bucket `[lo, lo+100)` evaluated at midpoint `lo + 50` using printed Base Tax schedules); else: Tax Rate Schedules X/Y-1/Y-2/Z (`3.35%/6.60%/7.60%/8.75%`). If `vt.in111.l1 > $150,000`: `max(base_tax, 0.03 * max(0, vt.in111.l1 - vt.in112.l7))` | whole dollars | Form IN-111 Line 8; Tax Tables; TaxRateSched-2025; 32 V.S.A. § 5822(a)(6) |
| `vt.in111.l10` | VT Income Tax with Adjustment | `max(0, vt.in111.l8 + vt.in111.l9)` (`l9 = $0` in Tier 1 baseline) | whole dollars | Form IN-111 Line 10 |
| `vt.in111.l13` | Charitable Contribution Deduction | `min($1,000, 0.05 * max(us.scha.l14, vt.charitable_contributions))` | whole dollars | Form IN-111 Lines 11–13; Instructions p.7 |
| `vt.in111.l14` / `l16` | Adjusted Vermont Income Tax | `max(0, vt.in111.l10 - vt.in111.l13) * 1.00` (100% for full-year residents) | whole dollars | Form IN-111 Lines 14–16 |
| `vt.in111.l20` | VT Income Tax after credits | `max(0, vt.in111.l16 - vt.in111.l19)` (`l19 = $0` in Tier 1 baseline) | whole dollars | Form IN-111 Line 20 |
| `vt.in111.l23` / `l25` | Total Vermont Taxes | `vt.in111.l20 + vt.in111.l21 + vt.in111.l22` (`l21 = $0` in Tier 1, `l22 = vt.use_tax_due`) | whole dollars | Form IN-111 Lines 23, 25 |
| `vt.in112.ii.l2` | VT Child and Dependent Care Credit | `0.72 * us.f2441.l11` | whole dollars | Sch. IN-112 Part II Lines 1–2 |
| `vt.in112.ii.l4` | VT Child Tax Credit | `qualifying_children_born_2019_2025 * per_child_credit`, where `per_child_credit = $1,000` if `l1 <= $125,000`, `$0` if `l1 > $174,000`, else `max(0, $1,000 - $20 * ceil((l1 - $125,000) / $1,000))` | whole dollars | Sch. IN-112 Part II Lines 3–4; Instructions pp.4–5; 32 V.S.A. § 5830f |
| `vt.in112.ii.l7` | VT Earned Income Tax Credit | If `us.eic.qualifying_children > 0`: `0.38 * us.f1040.l27a`; else: `1.00 * us.f1040.l27a` | whole dollars | Sch. IN-112 Part II Lines 5–7; 32 V.S.A. § 5828b |
| `vt.in112.ii.l13` | Total VT Refundable Tax Credits | `vt.in112.ii.l2 + vt.in112.ii.l4 + vt.in112.ii.l7 + vt.in112.ii.l12` (`l12 = $0` unless Veteran credit claimed) | whole dollars | Sch. IN-112 Part II Line 13 |
| `vt.in111.l26a` | 2025 VT Tax Withheld | $\Sigma$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"VT"`) | whole dollars | Form IN-111 Line 26a |
| `vt.in111.l26b` | Estimated & extension payments | `vt.estimated_payments` | whole dollars | Form IN-111 Line 26b |
| `vt.in111.l26c` | Refundable Credits | `vt.in112.ii.l13` | whole dollars | Form IN-111 Line 26c |
| `vt.in111.l26f` | Total Payments and Credits | `l26a + l26b + l26c` | whole dollars | Form IN-111 Line 26f |
| `vt.in111.l27` / `l29` | Overpayment / Refund | `max(0, vt.in111.l26f - vt.in111.l25)` | whole dollars | Form IN-111 Lines 27, 29 |
| `vt.in111.l30` / `l32` | Amount Due | `max(0, vt.in111.l25 - vt.in111.l26f)` | whole dollars | Form IN-111 Lines 30, 32 |
| `vt.summary.agi` | VT AGI with Modifications | `vt.in111.l3` | whole dollars | Form IN-111 Line 3 |
| `vt.summary.taxable_income` | VT Taxable Income | `vt.in111.l7` | whole dollars | Form IN-111 Line 7 |
| `vt.summary.total_tax` | VT Total Tax | `vt.in111.l25` | whole dollars | Form IN-111 Line 25 |
| `vt.summary.refund_or_owed` | Net refund (+) or amount due (-) | `vt.in111.l26f - vt.in111.l25` | whole dollars | Form IN-111 Lines 27, 30 |

## Conditions and edge cases

- **100% vs. 38% VT EITC (`32 V.S.A. § 5828b`; `Schedule IN-112` Part II Line 7):** Unlike prior years where 38% applied across the board, TY2025 Schedule IN-112 Line 7 explicitly pays **38%** of Federal EITC when `Line 5 > 0` (one or more qualifying children) and **100%** of Federal EITC when `Line 5 == 0` (childless workers).
- **Vermont Child Tax Credit (`32 V.S.A. § 5830f`; `Schedule IN-112` Instructions pp. 4–5):** Refundable `$1,000` per qualifying child **born 2019 through 2025** (age 6 or under at end of 2025), phased down by `$20` per `$1,000` (or fraction thereof) of Federal AGI (`IN-111 Line 1`) over `$125,000`, reaching `$0` above `$174,000`.
- **3% Minimum Tax over `$150,000` AGI (`32 V.S.A. § 5822(a)(6)`; `TaxRateSched-2025.pdf`):** When `IN-111 Line 1 > $150,000`, `IN-111 Line 8` is `max(rate_schedule_tax, 3% * max(0, IN-111_Line1 - IN-112_Line7))`, where `IN-112_Line7` is U.S. government obligations interest.
- **Tax Tables (`< $75,000`) vs. Rate Schedules (`>= $75,000`):** For `vt.in111.l7 < $75,000`, Form IN-111 uses the 2025 Vermont Tax Tables (`$100` buckets `[lo, lo+100)` evaluated at midpoint `lo + 50` against the printed Base Tax schedules, with `[0, 100) = $0` — verified across all 750 rows with 0 mismatches). At `>= $75,000`, the printed Tax Rate Schedules (`X`, `Y-1`, `Y-2`, `Z`) apply using their printed rounded `VT Base Tax` (`$1,655`/`$3,345`/`$6,295`/`$16,175` Single; `$2,513`/`$2,764`/`$10,482`/`$18,428` MFJ/QSS; `$1,382`/`$3,609`/`$5,241`/`$9,214` MFS; `$2,218`/`$2,799`/`$9,135`/`$17,179` HOH).
- **Schedule IN-153 Part I `$5,000` Flat Capital Gains Exclusion:** Any taxpayer with net LTCG (`min(Sch D l15, l16) > 0`) may claim the Part I Flat Exclusion of up to `$5,000` (even on publicly traded stocks), capped at `40%` of Federal Taxable Income (`us.f1040.l15`).
- **Social Security Exemption Phaseout (`Schedule IN-112` Instructions p. 2):** Notice that Line 7 of the Retirement Income Exemption Worksheet rounds `(zero_threshold - AGI) / $10,000` to **two decimal places** (e.g., `0.96` for MFJ at `$70,400` AGI).
- **Check 3 `$0`-income baseline & Check 8 (`vt.scope`):**
  - **Check 3:** With only baseline full-year resident facts (`vt.residency = "full_year_resident"`) and optional facts defaulting cleanly (`false`/`$0`), `vt.in111.l25 = $0` and zero `Error`/`Unsupported` diagnostics are emitted.
  - **Check 8 (`vt.scope`):** `vt.scope` reads `vt.residency` (`"vt.nonresident"` when `!= "full_year_resident"`), `vt.other_state_credit_claimed`, `vt.capital_gains.percentage_exclusion_claimed`, `us.f1040.l2a` vs `vt.non_vt_muni_interest`, Schedule IN-119 / Line 21 SE Child Care Contribution triggers, and `vt.unsupported.*` (including `vt.unsupported.test`).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/vt/vt-single-w2.toml`) | Single full-year VT resident; W-2 `$75,000`, VT withheld `$2,500` | `vt.in111.l1 = $75,000`, `vt.in111.l4 = $7,650`, `vt.in111.l5e = $5,300`, `vt.in111.l7 = $62,050`, `vt.in111.l8 = $2,490`, `vt.in111.l25 = $2,490`, `vt.in111.l29 = $10` |
| Hand-derived (`fixtures/states/2025/vt/vt-mfj-dependents-ctc.toml`) | MFJ full-year VT residents; W-2 `$45,000` (withheld `$600`); 2 children (born `2021-06-15` -> `$1,000` VT CTC; born `2015-03-10` -> over age 6); `us.f1040.l27a = $4,087` | `vt.in111.l4 = $15,300`, `vt.in111.l5e = $21,200`, `vt.in111.l7 = $8,500`, `vt.in111.l8 = $286`, `vt.in112.ii.l4 = $1,000`, `vt.in112.ii.l7 = $1,553` (`38% * $4,087`), `vt.in111.l26c = $2,553`, `vt.in111.l29 = $2,867` |
| Hand-derived (`fixtures/states/2025/vt/vt-senior-retirement-ss.toml`) | MFJ both age 68 (`1957-04-10`, `1958-08-20`); W-2 `$30,000` (withheld `$900`), 1099-R pension `$20,000` (withheld `$400`), SSA-1099 `$24,000` (`us.f1040.l6b = $20,400`, Fed AGI `$70,400`) | `vt.in112.l12 = $19,584` (`0.96 * $20,400`), `vt.in111.l3 = $50,816`, `vt.in111.l4 = $17,800` (`$15,300 + 2*$1,250`), `vt.in111.l5e = $10,600`, `vt.in111.l7 = $22,416`, `vt.in111.l8 = $752`, `vt.in111.l29 = $548` |
| Hand-derived (`fixtures/states/2025/vt/vt-investor-treasury-cg.toml`) | Single full-year VT resident; W-2 `$80,000` (VT withheld `$3,500`), bank int `$5,000`, US Treasury int `$4,000`, LTCG `$20,000` (`Fed AGI = $109,000`, `FTI = $93,250`) | `vt.in112.l7 = $4,000`, `vt.in112.l8 = $5,000`, `vt.in111.l3 = $100,000`, `vt.in111.l7 = $87,050`, `vt.in111.l8 = $4,140`, `vt.in111.l30 = $640` |
| Hand-derived (`fixtures/states/2025/vt/vt-high-earner-minimum-tax.toml`) | MFJ full-year VT residents; W-2 `$350,000`, VT withheld `$20,000` | `vt.in111.l1 = $350,000`, `vt.in111.l7 = $324,100`, `vt.in111.l8 = $20,187` (`max($20,187, 3% * $350,000 = $10,500)`), `vt.in111.l30 = $187` |
| Boundary (`fixtures/states/2025/vt/vt-nonresident-boundary.toml`) | Single nonresident (`vt.residency = "nonresident"`), W-2 `$50,000` | `expected_unsupported = ["vt.nonresident"]` |

## Changes from prior year

- **TY2024 -> TY2025 (`vt-tax.in111-instr.2025` p.7; `vt-tax.in112-instr.2025` pp.3–5; `vt-tax.rate-sched.2025`):** Inflation adjustments increased brackets, standard deduction (`$7,650`/`$15,300`/`$11,450`, `$1,250` 65+/blind addition), and personal exemption (`$5,300`). Act 71 (2025) added the Military Retirement Income Exemption (Schedule IN-112 Line 13, full exclusion `<= $125,000` AGI phasing out to `$0` at `$175,000`) and the `$250` refundable Veteran Tax Credit (Schedule IN-112 Part II Lines 8–12). VT Child Tax Credit covers children born 2019–2025 (age 6 or under), and VT EITC pays `100%` of federal EITC for childless filers and `38%` for filers with qualifying children.

## Open questions

- None for Tier 1 full-year resident Form IN-111 rules.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/vt-2025.toml`):** `cargo xtask fetch-sources --filter vt-2025.toml` verified all `15/15` primary VT-Tax / VT-Legislature sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs/HTMLs & `crates/t4a-states-2025/params/vt.toml`:**
    - Verified `vt-tax.rate-sched.2025` p.1, `vt-tax.tax-tables.2025`, `vt-tax.in111.2025`, `vt-tax.in111-instr.2025` pp.6–10, and `32 V.S.A. § 5822`: TY2025 `3.35%/6.60%/7.60%/8.75%` brackets across Schedules X/Y-1/Y-2/Z, `3%` minimum tax on `(Federal AGI - U.S. obligations interest)` when `Federal AGI > $150,000`, `$7,650/$15,300/$11,450` standard deduction + `$1,250` per age 65+ (`dob < 1961-01-02`) or blind box, `$5,300` personal exemptions, and `5%` nonrefundable charitable credit (max `$1,000` on first `$20,000`).
    - Verified the 2025 Vermont Tax Tables (`< $75,000`) against the printed rounded `VT Base Tax` schedule (`0` discrepancies across parsed rows, confirming VT uses the printed rounded Base Tax amounts such as `$1,382` MFS and `$1,655` Single).
    - Verified `vt-tax.in112.2025`, `vt-tax.in112-instr.2025` pp.1–5, `vt-tax.in153.2025`, `vt-tax.in153-instr.2025`, and `32 V.S.A. §§ 5828b, 5830e, 5830f`: Schedule IN-112 SS phaseout (`$55k–$65k` / `$70k–$80k` with 2-decimal rounded ratio), `$10,000` non-SS govt pension alternative, Act 71 military retirement (`$125k–$175k`), Schedule IN-153 `$5,000` flat CG exclusion capped at `40%` of FTI (`40%` percentage exclusion up to `$350k` flagged `Unsupported` if claimed), `72%` Child & Dependent Care Credit, `$1,000` VT Child Tax Credit (born `2019–2025`, `$20` per `$1,000` or fraction over `$125,000`, `$0 > $174,000`), `38%` (with children) / `100%` (childless) VT EITC, and `$250` Veteran Tax Credit (`$25k–$30k`).
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `vt.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Swept `$0..$1,000,000` (including `$100` steps across `$149,500–$151,000`) for `single` and `mfj`: confirmed `0` monotonicity dips across all 154 test points (`Check 6`).
    - Confirmed `Check 3` `$0`-income baseline (`vt.in111.l25 = $0`) and `Check 8` `vt.scope` (`vt.residency`, `vt.other_state_credit_claimed`, `vt.capital_gains.percentage_exclusion_claimed`, `vt.unsupported.*`).
  - **Fixtures (`fixtures/states/2025/vt/*.toml`):** Confirmed all `[expected]` values are quoted TOML strings, all `us.*` node IDs exist in `crates/t4a-fed-2025/src/rules/`, re-derived all state calculations, and ran federal-only `t4a check` (`jurisdictions = ["us"]`): `6/6` passed with `0` failures and `0` unread facts.

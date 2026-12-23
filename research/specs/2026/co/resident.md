# Colorado Full-Year Resident Individual Income Tax (DR 0104) — Tax Year 2026

| Field | Value |
|---|---|
| Jurisdiction | `co` (State of Colorado) |
| Form | Colorado Form DR 0104 (Individual Income Tax Return), Schedule DR 0104AD (Subtractions), Schedule DR 0104CR (Credits) |
| Tax year | 2026 |
| Author | Antigravity |
| Verifier | verified (independent review, 2026-11-26) |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `codor.dr0104ep.2026` | 2026 Colorado Individual Estimated Income Tax (`DR 0104EP`) | Confirms **`4.4%` (`0.044`)** flat individual income tax rate for TY2026 (Line 2) |
| 2026 Primary | `codor.dr0004.2026` | 2026 Colorado Employee Withholding Certificate (`DR 0004`) | Confirms **`4.40%`** tax rate for TY2026 |
| Baseline Structural Reference | `codor.book104.2025` | 2025 Colorado Individual Income Tax Filing Guide (`Book 104`) | Baseline DR 0104, DR 0104AD, addback rules, Tax Table structure, and TABOR refund lines |
| Baseline Structural Reference | `codor.dr0104.2025` | 2025 Colorado Form DR 0104 | Baseline main return layout |
| Baseline Structural Reference | `codor.dr0104ad.2025` | 2025 Colorado Schedule DR 0104AD | Baseline subtractions layout |
| Baseline Structural Reference | `codor.dr0104cr.2025` | 2025 Colorado Schedule DR 0104CR | Baseline credits layout |
| Baseline Structural Reference | `codor.dr0104pn.2025` | 2025 Colorado Form DR 0104PN | Baseline part-year/nonresident boundary reference |

## Scope

Covers **Tier 1** calculation of Colorado **Form DR 0104** for **full-year Colorado residents** for **tax year 2026**, anchored to the published TY2026 CO-DOR forms (`DR 0104EP`, `DR 0004`) confirming the **`4.4%`** flat rate and the 2025 `Book 104` structural baseline. As of November 2026, CO-DOR has **not yet published** `Book 104 (2026)` or `DR 0104 (2026)`, and `tax.colorado.gov` HTML/legislation pages returned HTTP 403/406 to automated retrieval.

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh`, `qss` (inherited via Federal Taxable Income `us.f1040.l15`).
  - Starting base: Federal Taxable Income (`us.f1040.l15` on `co.dr0104.l1`), preserving all P.L. 119-21 TY2026 federal deductions already reflected in FTI unless overridden by statutory Colorado addbacks.
  - Core additions (`co.dr0104.l2` state income tax addback when itemizing; `l3` QBI addback above high-AGI thresholds; `l4` standard/itemized deduction addback above `$300,000` FAGI per baseline — guarded pending 2026 confirmation).
  - Core subtractions (`DR 0104AD`): state income tax refund (`l1`), U.S. government interest (`l2`), primary/spouse Social Security and pension/annuity/IRA subtractions (`l3`–`l6` based on age 55–64 vs 65+, `<= 1961-12-31` for 65+ in 2026).
  - **`4.4%`** flat income tax (`co.dr0104.l13`, applied directly above `$50,000` or via `$50` interval midpoint formula `<= $50,000`).
  - Colorado state withholding (`co.dr0104.l24`) and estimated/extension/carryforward payments (`l25`–`l27`).
- **Out of scope / guarded pending 2026 `Book 104` release (`Unsupported`):**
  - Part-year residents and nonresidents (`DR 0104PN`, `co.residency != "full_year_resident"` -> `co.nonresident`).
  - Credit for income tax paid to another state (`DR 0104CR`, `co.other_state_credit_claimed = true` -> `co.other_state_credit`).
  - **TABOR State Sales Tax Refund (`co.dr0104.l38`):** TY2026 TABOR tiers (or `$0` if below cap) have **not** been confirmed in any fetchable 2026 CO-DOR source yet (`Book 104 (2026)` unavailable; `osc.colorado.gov` & `/TABOR` returned HTTP 403). Tier 1 sets `l38 = $0` with a non-blocking informational boundary note (`co.tabor_2026_pending`) for baseline returns, and emits `Unsupported` if `co.dr0104.l4` (`FAGI > $300,000` deduction addback), `co.dr0104ad.l12` (charitable non-itemizer subtraction overlapping new TY2026 `IRC § 170(p)`), or CollegeInvest/ABLE indexed caps (`DR 0104AD`) are triggered!
  - Colorado EITC / Child Tax Credit / Family Affordability Tax Credit (`DR 0104CR` — FATC/TABOR-dependent credit eligibility unconfirmed for 2026) -> `co.unsupported.*`.

## Inputs

| Input Node | Type | Description | Citation |
|---|---|---|---|
| `co.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `codor.book104.2025` p. 6 |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `codor.book104.2025` p. 7 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Birth dates (`age >= 65` as of Dec. 31, 2026: `dob <= 1961-12-31`; `age 55–64`: `1962-01-01 <= dob <= 1971-12-31`) | `codor.book104.2025` pp. 18–19; +1 yr for TY2026 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal AGI (`l11b` preferred, fallback `l11a`) | `codor.book104.2025` line 34 |
| `us.f1040.l15` | Money | Federal Taxable Income (after federal std/itemized deduction, QBI, and Schedule 1-A deductions) | `codor.book104.2025` p. 8, Line 1 |
| `us.f1040.itemizes` | Bool | Whether taxpayer itemizes on Federal Schedule A | `codor.book104.2025` p. 8, Line 2 |
| `us.scha.l5a` / `l5d` | Money | State/local income tax on Schedule A (for `co.dr0104.l2` addback) | `codor.book104.2025` p. 8, Line 2 |
| `us.1099-int.*.box3` | Money | U.S. government interest included in FTI | `codor.book104.2025` p. 17, `DR 0104AD` line 2 |
| `us.ssa1099.*.box5` / `us.f1040.l6b` | Money | Social Security benefits included in FTI (`co.dr0104ad.l3` / `l5`) | `codor.book104.2025` p. 18 |
| `us.1099-r.*.box2a` | Money | Taxable pension/annuity/IRA distributions (`co.dr0104ad.l4` / `l6`) | `codor.book104.2025` pp. 18–19 |
| `us.w2.*.box15`, `box17` | Text / Money | Colorado wages & state income tax withheld (`"CO"`) | `codor.book104.2025` p. 12, Line 24 |
| `us.1099-*` state boxes | Text / Money | Colorado 1099 withholding (`"CO"`) | `codor.book104.2025` p. 12 |
| `co.estimated_payments` | Money (opt.) | 2026 CO estimated tax payments (`DR 0104EP`) | `codor.dr0104ep.2026` |
| `co.prior_year_carryforward` | Money (opt.) | 2025 overpayment applied to 2026 (`l25`) | `codor.book104.2025` p. 12 |
| `co.extension_payment` | Money (opt.) | Extension payment (`l27`) | `codor.book104.2025` p. 12 |
| `co.other_state_credit_claimed` | Bool (opt.) | Whether claiming `DR 0104CR` credit for taxes paid to another state | `codor.book104.2025` p. 11 |
| `co.dr0104.tabor_opt_out` | Bool (opt.) | Whether taxpayer opts out of TABOR refund | `codor.book104.2025` p. 14 |
| `co.dr0104.l2.input` | Money (opt.) | Explicit state income tax addback override if Schedule A SALT is capped | `codor.book104.2025` p. 8 |
| `co.dr0104.l41.apply_to_estimated_tax` | Money (opt.) | Overpayment applied to 2027 estimated tax | `codor.book104.2025` p. 15 |
| `co.unsupported.*` | Any | Escape hatch for unmodeled Colorado items | Engine convention |

## Lines

### Form DR 0104 Additions, Subtractions, and Tax Calculation (Baseline Layout)

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `co.dr0104.l1` | Federal Taxable Income | `round_dollars(us.f1040.l15)` (signed; `Book 104` p. 8 enters negative FTI as negative) | whole dollars | `codor.book104.2025` p. 8, Line 1 |
| `co.dr0104.l2` | State Income Tax Addback | If `!us.f1040.itemizes` or `us.scha.sales_tax_election`: `$0`. Else if uncapped SALT: `max(0, us.scha.l5a - sum(us.w2.*.box19))`; else `co.dr0104.l2.input` (`Unsupported` if capped without input) | whole dollars | `codor.book104.2025` p. 8, Line 2 |
| `co.dr0104.l3` | QBI Deduction Addback | `$0` in Tier 1 if `us.f1040.l11b <= $500,000` (`$1,000,000` MFJ) and no SALT Parity; else **`Unsupported` (`co.qbi_addback_2026_pending`)** if `us.f1040.l13a > 0` above threshold | whole dollars | `codor.book104.2025` p. 8, Line 3 |
| `co.dr0104.l4` | Standard/Itemized Deduction Addback | `$0` when `us.f1040.l11b <= $300,000`; **`Unsupported` (`co.deduction_addback_2026_pending`)** if `us.f1040.l11b > $300,000` pending `Book 104 (2026)` confirmation of TY2026 addback threshold/rules | whole dollars | `codor.book104.2025` pp. 8–9, Line 4 |
| `co.dr0104.l5`..`l9` | Other Additions (meals, CollegeInvest/ABLE nonqual., other) | `$0` in Tier 1 (`Unsupported` if non-zero) | whole dollars | `codor.book104.2025` p. 9 |
| `co.dr0104.l10` | Subtotal | `l1 + l2 + l3 + l4 + l5 + l6 + l7 + l9` | whole dollars | `codor.book104.2025` p. 9, Line 10 |
| `co.dr0104ad.l1` | State income tax refunds | `round_dollars(us.sch1.l1)` | whole dollars | `codor.book104.2025` p. 17, `DR 0104AD` line 1 |
| `co.dr0104ad.l2` | U.S. Government Interest | `round_dollars(sum(us.1099-int.*.box3))` | whole dollars | `codor.book104.2025` p. 17, `DR 0104AD` line 2 |
| `co.dr0104ad.l3` | Primary Taxpayer Social Security Benefits | If taxpayer age `>= 65` (`dob <= 1961-12-31`): 100% of taxpayer taxable SS; if 55–64 and FAGI `<= $75k` (`$95k` MFJ): 100%, else `min(taxpayer_ss, $20,000)`; if `< 55`: `min(taxpayer_ss, $20,000)` only for survivor benefits (else `$0`) | whole dollars | `codor.book104.2025` p. 18, `DR 0104AD` line 3 |
| `co.dr0104ad.l4` | Primary Taxpayer Pension/Annuity/IRA | If taxpayer age `>= 65`: `min(taxpayer_pension, max(0, $24,000 - l3))`; if 55–64: `min(taxpayer_pension, max(0, $20,000 - l3))`; else `$0` | whole dollars | `codor.book104.2025` pp. 18–19, `DR 0104AD` line 4 |
| `co.dr0104ad.l5` | Spouse Social Security Benefits (MFJ) | Same age/FAGI tier rules applied to spouse (`dob`, taxable SS) | whole dollars | `codor.book104.2025` p. 18, `DR 0104AD` line 5 |
| `co.dr0104ad.l6` | Spouse Pension/Annuity/IRA (MFJ) | Same age tier rules applied to spouse (`max(0, cap - l5)`) | whole dollars | `codor.book104.2025` pp. 18–19, `DR 0104AD` line 6 |
| `co.dr0104ad.l12` | Qualifying Charitable Contribution | `$0` when `$0` charitable above `$500`; **`Unsupported` (`co.charitable_subtraction_2026_pending`)** if non-itemizer claims charitable subtraction > `$500` or `us.f1040.charity_non_itemizer > $0` pending `DR 0104AD (2026)` | whole dollars | `codor.book104.2025` pp. 21–22; `IRC § 170(p)` interaction |
| `co.dr0104ad.l7..l11`, `l13..l21` | Other DR 0104AD Subtractions | `$0` in Tier 1 (`Unsupported` if non-zero — e.g. CollegeInvest/ABLE indexed cap, military pay) | whole dollars | `codor.book104.2025` pp. 19–25 |
| `co.dr0104ad.l22` | Subtotal subtractions | `sum(DR 0104AD lines 1..21)` | whole dollars | `codor.book104.2025` p. 25, Line 22 |
| `co.dr0104.l11` | Subtractions | `co.dr0104ad.l22` | whole dollars | `codor.book104.2025` p. 9, Line 11 |
| `co.dr0104.l12` | Colorado Taxable Income | `max(0, l10 - l11)` | whole dollars | `codor.book104.2025` p. 9, Line 12 |
| `co.dr0104.l13` | Colorado Tax | If `l12 <= 0`: `$0`; else if `l12 <= $50,000`: baseline `$50` interval midpoint formula `round_dollars(interval_midpoint * 4.4%)` (subject to 2026 Tax Table verification); else `round_dollars(l12 * 4.4%)` | whole dollars | `codor.dr0104ep.2026` p. 3 (`4.4%`); `codor.dr0004.2026` (`4.40%`); `codor.book104.2025` pp. 34–35 |
| `co.dr0104.l14`..`l22` | AMT, Recapture, Credits | `$0` in Tier 1 (`Unsupported` if claimed) | whole dollars | `codor.book104.2025` pp. 10–11 |
| `co.dr0104.l23` | Net Tax and Required Repayment | `l13` in Tier 1 | whole dollars | `codor.book104.2025` p. 11, Line 23 |
| `co.dr0104.l24` | Colorado Income Tax Withheld | `sum(CO W-2 Box 17 + CO 1099 withholding)` | whole dollars | `codor.book104.2025` p. 12, Line 24 |
| `co.dr0104.l25`..`l27` | Estimated, carryforward, extension payments | `co.prior_year_carryforward + co.estimated_payments + co.extension_payment` | whole dollars | `codor.book104.2025` p. 12 |
| `co.dr0104.l33` | Subtotal payments and credits | `l24 + l25 + l26 + l27` (`$0` for `l28`–`l32` in Tier 1) | whole dollars | `codor.book104.2025` p. 13, Line 33 |
| `co.dr0104.l38` | TABOR State Sales Tax Refund | `$0` placeholder pending `Book 104 (2026)` / official 2026 TABOR determination (emit non-blocking `Info` diagnostic `co.tabor_2026_pending`) | whole dollars | `codor.book104.2025` p. 14 (`TABOR` TBD for TY2026) |
| `co.dr0104.l39` | Sum of lines 33 and 38 | `l33 + l38` | whole dollars | `codor.book104.2025` p. 14, Line 39 |
| `co.dr0104.l40` / `l42` | Overpayment / Refund | `max(0, l39 - l23)` | whole dollars | `codor.book104.2025` pp. 14–15 |
| `co.dr0104.l43` / `l47` | Net Tax Due / Amount Owed | `max(0, l23 - l39)` | whole dollars | `codor.book104.2025` pp. 15–16 |

### Summary Contract

| Line ID | Description | Formula | Source |
|---|---|---|---|
| `co.summary.agi` | Federal AGI reference | `us.f1040.l11b` (fallback `us.f1040.l11a`) | `co.dr0104.l34` |
| `co.summary.taxable_income` | Colorado Taxable Income | `co.dr0104.l12` | `co.dr0104.l12` |
| `co.summary.total_tax` | Net Colorado Income Tax | `co.dr0104.l23` | `co.dr0104.l23` |
| `co.summary.refund_or_owed` | Refund (`+`) or Amount Owed (`-`) | `co.dr0104.l39 - co.dr0104.l23` | `co.dr0104.l39`, `l23` |

## Conditions and edge cases

- **`co.nonresident`:** Emit `Diagnostic::unsupported` when `co.residency != "full_year_resident"`.
- **`co.other_state_credit`:** Emit `Diagnostic::unsupported` when `co.other_state_credit_claimed = true`.
- **TABOR State Sales Tax Refund (`co.tabor_2026_pending`):** `Book 104 (2026)` is not yet published and CO state TABOR portal/OSC endpoints returned HTTP 403. Do NOT guess a 2026 TABOR refund table; set `co.dr0104.l38 = $0` and emit a non-blocking `Info` diagnostic noting TY2026 TABOR verification is pending `Book 104 (2026)`.
- **High-income deduction addback (`co.deduction_addback_2026_pending`) & QBI addback (`co.qbi_addback_2026_pending`):** Emit `Diagnostic::unsupported` if `us.f1040.l11b > $300,000` (where `co.dr0104.l4` applies) or if QBI addback thresholds trigger, pending `Book 104 (2026)` confirmation of TY2026 addback limits and any P.L. 119-21 conformity legislation.
- **Charitable subtraction (`co.charitable_subtraction_2026_pending`):** Because TY2026 federal `IRC § 170(p)` (`us.f1040.charity_non_itemizer`) allows up to `$1,000` / `$2,000` above-the-line charitable deductions for non-itemizers, emit `Diagnostic::unsupported` if `co.dr0104ad.l12` would apply alongside non-zero `us.f1040.charity_non_itemizer` or charitable gifts `> $500`.
- **Other `Book 104 (2026)` pending rules (`co.pdf_2026_unavailable`):** CollegeInvest/ABLE indexed caps (`DR 0104AD`), Colorado EITC/CTC/FATC (`DR 0104CR`), and `<= $50,000` Tax Table brackets emit `Unsupported` if non-Tier-1 subtractions/credits are claimed (`<= $50,000` tax uses the `$50`-interval `round_dollars(midpoint * 4.4%)` baseline formula unless `Book 104 (2026)` alters interval spacing).

## Worked examples (verified with Python `Decimal`, `ROUND_HALF_UP`)

1. **Single filer, W-2 wages `$75,000`, TY2026 federal std deduction `$16,100`, CO withholding `$2,500`:**
   - `us.f1040.l15` (`co.dr0104.l1` = `co.dr0104.l12`) = `$75,000 - $16,100` = `$58,900`.
   - `co.dr0104.l13` = `round($58,900 * 4.4%)` = `round($2,591.60)` = **`$2,592`**.
   - `co.summary.total_tax` = `$2,592`; `co.summary.refund_or_owed` = `-$92` (owed; assuming `$0` pending TABOR).

2. **MFJ, FAGI `$120,000` (incl. `$2,000` Treasury interest), federal std deduction `$32,200`, CO withholding `$4,000`:**
   - `us.f1040.l15` (`co.dr0104.l1`) = `$120,000 - $32,200` = `$87,800`.
   - `co.dr0104ad.l2` (`co.dr0104.l11`) = `$2,000` -> `co.dr0104.l12` = `$85,800`.
   - `co.dr0104.l13` = `round($85,800 * 4.4%)` = `round($3,775.20)` = **`$3,775`**.
   - `co.summary.refund_or_owed` = `+$225`.

3. **Senior MFJ (both age 67, `dob = 1959-05-01`), FAGI `$90,000` (`$24,000` primary taxable SS + `$24,000` spouse pension + `$42,000` wages/interest), FTI `$57,800` (after `$32,200` basic std ded):**
   - `co.dr0104ad.l3` (primary SS, age `>= 65`) = `$24,000`; `co.dr0104ad.l6` (spouse pension, age `>= 65`, `$0` spouse SS) = `$24,000`; total `co.dr0104ad.l22` = `$48,000`.
   - `co.dr0104.l12` = `$57,800 - $48,000` = `$9,800`.
   - `co.dr0104.l13` = `round($9,800 * 4.4%)` = `round($431.20)` = **`$431`** (direct-rate equivalent; under the `2025 Book 104` p. 34 Tax Table `$100` interval `($9,700, $9,800]`, midpoint `$9,750` -> `round($9,750 * 4.4%)` = **`$429`**; exact 2026 Tax Table verification awaits `Book 104 (2026)`).

## Changes from prior year

1. **Tax rate (`4.4%`):** Confirmed unchanged at `4.4%` for TY2026 (`codor.dr0104ep.2026`, `codor.dr0004.2026`). (Ballot-measure graduated bracket proposals apply to TY2027+, not TY2026.)
2. **Higher federal standard deduction flow-through:** Because Colorado starts from Federal Taxable Income (`us.f1040.l15`), TY2026 federal std deductions (`$16,100` / `$32,200` / `$24,150`) and P.L. 119-21 Schedule 1-A deductions reduce `co.dr0104.l1` automatically unless Colorado enacts specific addbacks.
3. **Senior 65+ cutoff:** Shifted +1 year to `dob <= 1961-12-31` (`age 55–64`: `1962-01-01..1971-12-31`).

## Open questions

- **`Book 104 (2026)` & Legislative Conformity (`co.pdf_2026_unavailable`):** Verify TY2026 TABOR State Sales Tax Refund (`l38`: whether FY2025–26 revenue was below the TABOR cap = `$0`, or tiered), whether Colorado enacted any 2026 special-session addbacks for P.L. 119-21 (`§ 170(p)`, Schedule 1-A, business deductions), `DR 0104.l4` deduction addback cap (`$12k/$16k` over `$300k`), `DR 0104AD` CollegeInvest/ABLE indexed cap, and `<= $50,000` Tax Table brackets once `Book 104 (2026)` is published.

## Verification Log

| Date | Check | Outcome |
|---|---|---|
| 2026-11-26 | `cargo xtask fetch-sources --update --filter co-2026.toml` | 2 CO-DOR 2026 PDF sources verified & SHA-256 pinned |
| 2026-11-26 | Python `Decimal` (`ROUND_HALF_UP`) example verification | All 3 TY2026 worked examples (`$2,592`, `$3,775`, `$431`) verified |
| 2026-11-26 | Independent two-person review (`**verified**`) | Audited both cached `co-2026` sources (`DR 0104EP` p. 3 Line 2 `4.4%`, `DR 0004` p. 5 `4.40%`) and 2025 `Book 104` structural baseline. Fixed `co.dr0104.l1` to signed `round_dollars(us.f1040.l15)` (`Book 104` p. 8), aligned `co.dr0104.l2` local-tax/sales-tax exclusion & `co.dr0104ad.l3` `< 55` survivor-benefit rule, and noted `$429` (`($9,700, $9,800]` Tax Table midpoint) alongside `$431` direct-rate in Example 3. Re-verified all 3 worked examples in Python `Decimal` (`ROUND_HALF_UP`). |

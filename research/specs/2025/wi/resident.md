# Wisconsin Form 1: Full-Year Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `wi.form1` (with `wi.schsb` subtractions, `wi.sch1`/`wi.sch2` credits, and `wi.summary.*` adapter lines) |
| Sources | `wi-dor.form1.2025`, `wi-dor.form1-inst.2025`, `wi-dor.sch-ad.2025`, `wi-dor.sch-ad-inst.2025`, `wi-dor.sch-sb.2025`, `wi-dor.sch-sb-inst.2025`, `wi-dor.sch-os-inst.2025`, `wi-leg.act15.2025` |
| Author | Worker W3b-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W3b-Stage-B-OR-WI-Verifier) |
| Scope | Partially supported (Tier 1 full-year resident core): Form 1 full-year residents (`wi.residency = "full_year_resident"`); federal AGI starting point (`Line 1` / `Line 3`); Schedule SB subtractions for U.S. government interest (`Line 2`), Social Security 100% subtraction (`Line 4`), 30% long-term capital gain exclusion (`Line 5` / Schedule WD), and **2025 Wis. Act 15 age 67+ retirement income subtraction up to `$24,000`/`$48,000`** (`Line 16`, with statutory credit restriction); sliding-scale 2025 Standard Deduction (`Line 8`); Personal & dependent (`$700`) and age 65+ (`$250`) exemptions (`Lines 10a–10c`); TY2025 progressive tax brackets (`3.50%`, `4.40%`, `5.30%`, `7.65%`) reflecting **2025 Wis. Act 15 expanded `4.40%` bracket** via 2025 Tax Table (`< $100,000`) & Tax Computation Worksheet (`>= $100,000`) (`Line 12`); School Property Tax Credit (`Lines 16a–16b`); Married Couple Credit (`Line 18` / Schedule 2); Wisconsin Earned Income Credit (`Line 30`); Wisconsin withholding & estimated payments (`Lines 28–29`). **Explicitly unsupported (must emit `Diagnostic::unsupported`)**: `part_year_resident` / `nonresident` Form 1NPR (`wi.residency`), Credit for Net Income Tax Paid to Another State (`wi.other_state_credit_claimed` / Schedule OS / Line 20), Schedule I IRC nonconformity adjustments (`Line 2`), Schedule AD additions (`Line 4`), Itemized Deduction Credit (`Line 13`), Homestead Credit (`Line 33` / Schedule H), Schedule CR credits (`Lines 19, 35`), and `wi.unsupported.*`. |

## Inputs

Facts this jurisdiction reads:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wi.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Form 1 Inst. (2025) p.3 |
| `wi.estimated_payments` | Money | 2025 Wisconsin estimated tax payments + 2024 refund applied | Form 1 (2025) p.2, line 29; Inst. p.26 |
| `wi.other_state_credit_claimed` | Bool | Claiming credit for net income tax paid to another state (Schedule OS) | Form 1 (2025) p.2, line 20; Schedule OS Inst. (2025) p.1 |
| `wi.rent_paid_heat_included` | Money (optional) | 2025 Wisconsin rent paid for principal dwelling where heat was included | Form 1 (2025) p.2, line 16a; Inst. pp.18–19 |
| `wi.rent_paid_heat_not_included` | Money (optional) | 2025 Wisconsin rent paid for principal dwelling where heat was not included | Form 1 (2025) p.2, line 16a; Inst. pp.18–19 |
| `wi.property_taxes_paid` | Money (optional) | 2025 property taxes paid on Wisconsin home | Form 1 (2025) p.2, line 16b; Inst. pp.18–20 |
| `wi.claim_act15_retirement_subtraction` | Bool (optional) | Whether eligible age 67+ taxpayer elects Act 15 retirement subtraction (Schedule SB line 16), which bars Form 1 credits lines 13–20 and 30–35 (defaults to `true` if age 67+ with qualifying retirement income and no conflicting credits claimed, or auto-selected when beneficial; explicit bool avoids ambiguity) | Schedule SB Inst. (2025) p.7, Line 16; 2025 Wis. Act 15 § 220 |
| `wi.dependents.count` | Integer (optional) | Override for dependent count; defaults to `us.dependents.count` | Form 1 Inst. (2025) p.15, Line 10a |
| `wi.spouse_can_claim_itemized_or_dependent` | Bool (optional) | Guard for dependent-spouse or short-period / Form 4563 standard deduction exclusion (note: MFS filers still use the WI Standard Deduction Table because WI uses a 5% Itemized Deduction Credit on Schedule 1 rather than an itemized deduction on Form 1) | Form 1 Inst. (2025) p.15 |
| `wi.sales_use_tax_due` | Money (optional) | Wisconsin sales and use tax on untaxed out-of-state purchases (`$0` default when no purchases) | Form 1 (2025) p.2, line 23; Inst. p.23 |
| `wi.unsupported.*` | Any | Escape-hatch marker for out-of-scope Wisconsin items (Schedule I, Schedule AD, Schedule CR, Homestead Credit, etc.) | Engine boundary convention |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (WI Form 1 maps federal `qss` to `hoh`, Inst. p.13) | Form 1 (2025) p.1; Inst. pp.12–13 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Age 65+ if born before `1961-01-02`; age 67+ (for Act 15) if born before `1959-01-02` | Form 1 Inst. (2025) pp.3, 15; Schedule SB Inst. p.7 |
| `us.taxpayer.can_be_claimed_as_dependent` / `us.spouse.can_be_claimed_as_dependent` | Bool | Dependent status (removes `$700` & `$250` exemptions; caps standard deduction) | Form 1 Inst. (2025) p.15 |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`Form 1040` line 11) | Form 1 (2025) p.1, line 1; Inst. p.13 |
| `us.f1040.l4b`, `us.f1040.l5b` | Money | Taxable IRA distributions and taxable pensions/annuities (for Act 15 Line 16 subtraction) | Schedule SB Inst. (2025) pp.7–8 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`Form 1040` line 6b) | Schedule SB Inst. (2025) p.2, Line 4 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (for WI EIC Line 30) | Form 1 Inst. (2025) pp.26–27, Line 30 |
| `us.schd.l15` | Money | Net long-term capital gain (for 30% WI LTCG exclusion on Schedule SB Line 5 / Schedule WD) | Schedule SB Inst. (2025) p.2, Line 5 |
| `us.1099-int.*.box3` | Money | U.S. government bonds/Treasury interest (`Schedule SB` line 2) | Schedule SB Inst. (2025) p.1, Line 2 |
| `us.w2.*.owner`, `.box1`, `.box15`, `.box17` | Text / Money | W-2 wages by spouse (for Married Couple Credit) and `"WI"` withholding | Form 1 (2025) pp.2, 4 |
| `us.1099-*.box*` / `us.w2g.*.box*` | Text / Money | `"WI"` state income tax withheld via `sum_state_1099_withholding("WI")` | Form 1 (2025) p.2, line 28 |

## Lines

### Income & Modifications (`Form 1` lines 1–7, `Schedule SB`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1.l1` | Federal adjusted gross income | `us.f1040.l11a` | dollars | Form 1 (2025) p.1, line 1; Inst. p.13 |
| `wi.form1.l2` | Adjustments from Schedule I, line 3 | `$0` in Tier 1 (`Unsupported` if non-zero IRC nonconformity input provided) | dollars | Form 1 (2025) p.1, line 2; Inst. pp.13–14 |
| `wi.form1.l3` | Federal AGI for Wisconsin purposes | `l1 + l2` | dollars | Form 1 (2025) p.1, line 3 |
| `wi.form1.l4` | Total additions from Schedule AD, line 33 | `$0` in Tier 1 (`Unsupported` if state/muni bond interest or other Schedule AD addition input provided) | dollars | Form 1 (2025) p.1, line 4; Inst. p.14 |
| `wi.form1.l5` | Subtotal | `l3 + l4` | dollars | Form 1 (2025) p.1, line 5 |
| `wi.schsb.l2` | United States government interest | $\sum$ `us.1099-int.*.box3` (net of amortizable premium when elected) | dollars | Schedule SB (2025) p.1, line 2; Inst. p.1 |
| `wi.schsb.l4` | Social security adjustment | `us.f1040.l6b` | dollars | Schedule SB (2025) p.1, line 4; Inst. p.2 |
| `wi.schsb.l5` | Capital gain/loss subtraction (30% LTCG exclusion) | In Tier 1 (assuming no short-term loss offset or WI basis/carryover differences): `round(min(us.schd.l15, us.schd.l16) * 30%)` when `us.schd.l15 > 0` and `us.schd.l16 > 0` (`Unsupported` if `us.schd.l7 < 0` with `us.schd.l15 > 0`, net capital loss carryover, or farm 60% exclusion input provided) | dollars | Schedule SB (2025) p.1, line 5; Inst. p.2 |
| `wi.schsb.l16` | Retirement income subtraction (credits restricted, Act 15) | If `wi.claim_act15_retirement_subtraction` is not false and at least one spouse (taxpayer, or spouse if `mfj`) is age >= 67 (`dob < 1959-01-02`): `min(us.f1040.l4b + us.f1040.l5b, $48,000 if mfj and both age >= 67 else $24,000)`; else `$0`. Note: claiming > `$0` prohibits Form 1 lines 13–20 and 30–35! | dollars | 2025 Wis. Act 15 § 220 (Wis. Stat. § 71.05(6)(b)54m); Schedule SB Inst. (2025) p.7 |
| `wi.form1.l6` | Total subtractions from Schedule SB, line 50 | `wi.schsb.l2 + wi.schsb.l4 + wi.schsb.l5 + wi.schsb.l16` (+ `wi.schsb.l1` if taxable state refund input provided) | dollars | Form 1 (2025) p.1, line 6; Schedule SB (2025) p.3 |
| `wi.form1.l7` | Wisconsin income | `l5 - l6` | dollars | Form 1 (2025) p.1, line 7 |

### Deductions, Exemptions & Tax (`Form 1` lines 8–12)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1.l8` | Standard deduction | Lookup in 2025 Standard Deduction Table by `l7` and filing status (verified `$500`-bucket midpoint sliding-scale formula; see Conditions). If dependent: `min(table_amount, max($1,350, earned_income + $450))`. | dollars | Form 1 (2025) p.1, line 8; Inst. pp.15, 35–37 |
| `wi.form1.l9` | Income after standard deduction | `max(0, l7 - l8)` | dollars | Form 1 (2025) p.1, line 9 |
| `wi.form1.l10a` | Personal and dependent exemptions | `(personal_count + dependent_count) * $700`, where `personal_count` = `0` (dependent) / `1` (`single`/`hoh`/`mfs`, or `mfj` with 1 dependent spouse) / `2` (`mfj` neither dependent) | dollars | Form 1 (2025) p.1, line 10a; Inst. p.15 |
| `wi.form1.l10b` | Age 65 or older exemptions | `(1 if tp_age >= 65 and tp_allowed_10a else 0 + 1 if mfj and sp_age >= 65 and sp_allowed_10a else 0) * $250` | dollars | Form 1 (2025) p.1, line 10b; Inst. pp.15–16 |
| `wi.form1.l10c` | Total exemptions | `l10a + l10b` | dollars | Form 1 (2025) p.1, line 10c |
| `wi.form1.l11` | Taxable income | `max(0, l9 - l10c)` | dollars | Form 1 (2025) p.2, line 11 |
| `wi.form1.l12` | Tax | If `l11 < $100,000`: 2025 Tax Table (`$20`/`$60`/`$100` bucket midpoint); else: 2025 Tax Computation Worksheet (`3.50%`, `4.40%`, `5.30%`, `7.65%` Act 15 brackets). | dollars | 2025 Wis. Act 15 §§ 223, 226, 227; Form 1 Inst. (2025) pp.38–44 |

### Credits, Payments & Refund (`Form 1` lines 16–45, `Schedule 2`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1.l16a` | Renter's school property tax credit | `$0` if `wi.schsb.l16 > 0`; else `min(max_credit, round((rent_heat_incl * 20% + rent_heat_not_incl * 25%) * 12%))` using `$100`-bucket midpoint table (`$300` max, `$150` MFS/married HOH) | dollars | Form 1 (2025) p.2, line 16a; Inst. pp.18–19 |
| `wi.form1.l16b` | Homeowner's school property tax credit | `$0` if `wi.schsb.l16 > 0`; else `min(max_credit - l16a, round(property_taxes * 12%))` using `$25`-bucket midpoint table (`$300` combined cap on `l16a + l16b`, `$150` MFS/married HOH) | dollars | Form 1 (2025) p.2, line 16b; Inst. pp.18, 20 |
| `wi.form1.l18` | Married couple credit (Schedule 2) | `$0` if `wi.schsb.l16 > 0` or not `mfj`; else `round(min(tp_earned, sp_earned, $16,000) * 3%)` (max `$480`) | dollars | Form 1 (2025) p.2, line 18 & p.4; Inst. pp.20–21 |
| `wi.form1.l21` | Total nonrefundable credits | `l13 + l14 + l15 + l16a + l16b + l17 + l18 + l19 + l20` (`$0` if `wi.schsb.l16 > 0`; `l13=l14=l15=l17=l19=l20=$0` in Tier 1) | dollars | Form 1 (2025) p.2, line 21 |
| `wi.form1.l22` | Net tax | `max(0, l12 - l21)` | dollars | Form 1 (2025) p.2, line 22 |
| `wi.form1.l27` | Total tax and additions | `l22 + wi.sales_use_tax_due` (`l24 = l25 = l26 = $0` in Tier 1) | dollars | Form 1 (2025) p.2, line 27 |
| `wi.form1.l28` | Wisconsin tax withheld | `sum_state_w2_withholding("WI") + sum_state_1099_withholding("WI")` | dollars | Form 1 (2025) p.2, line 28 |
| `wi.form1.l29` | Estimated tax payments & 2024 applied | `wi.estimated_payments` | dollars | Form 1 (2025) p.2, line 29; Inst. p.26 |
| `wi.form1.l30` | Wisconsin Earned Income Credit | `$0` if `wi.schsb.l16 > 0` or `mfs` or `qualifying_children == 0`; else `round(us.f1040.l27a * rate)` where rate is `4%` (1 child), `11%` (2 children), `34%` (3+ children) | dollars | Form 1 (2025) p.2, line 30; Inst. pp.26–27 |
| `wi.form1.l37` | Total payments and refundable credits | `l28 + l29 + l30` (`l31..l36 = $0` in Tier 1) | dollars | Form 1 (2025) p.3, line 37 |
| `wi.form1.l40` | Amount you overpaid | `max(0, l37 - l27)` | dollars | Form 1 (2025) p.3, line 40 |
| `wi.form1.l43` | Amount you underpaid | `max(0, l27 - l37)` | dollars | Form 1 (2025) p.3, line 43 |

### Summary Adapter Lines (`wi.summary.*`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.summary.agi` | Wisconsin income (`Form 1` line 7) | `wi.form1.l7` (note `wi.form1.l1` is federal AGI) | dollars | Form 1 (2025) p.1, line 7 |
| `wi.summary.taxable_income` | Wisconsin taxable income | `wi.form1.l11` | dollars | Form 1 (2025) p.2, line 11 |
| `wi.summary.total_tax` | Wisconsin net tax | `wi.form1.l27` | dollars | Form 1 (2025) p.2, lines 22, 27 |
| `wi.summary.refund_or_owed` | Wisconsin refund (+) or amount owed (-) | `wi.form1.l37 - wi.form1.l27` | dollars | Form 1 (2025) p.3, lines 40–43 |

## Conditions and edge cases

1. **2025 Wisconsin Act 15 Bracket Expansion (Effective TY2025!):**
   - Enacted July 3, 2025 (`2025 Wis. Act 15 §§ 223, 226, 227`, creating Wis. Stat. § 71.06(1r), (2)(k), (2)(L) effective for taxable years beginning after Dec. 31, 2024; verified in `2025 Form 1 Instructions p.44` & `pp.38–43` Tax Table):
     - **Single & Head of Household** (and federal QSS, which files as HOH on WI Form 1 per Inst. p.13): `3.50%` on `$0–$14,680`; **`4.40%` on `$14,680–$50,480`**; `5.30%` on `$50,480–$323,290`; `7.65%` over `$323,290`.
     - **Married Filing Jointly**: `3.50%` on `$0–$19,580`; **`4.40%` on `$19,580–$67,300`**; `5.30%` on `$67,300–$431,060`; `7.65%` over `$431,060`.
     - **Married Filing Separately**: `3.50%` on `$0–$9,790`; **`4.40%` on `$9,790–$33,650`**; `5.30%` on `$33,650–$215,530`; `7.65%` over `$215,530`.
   - Below `$100,000` taxable income, Form 1 uses the 2025 Tax Table (`pp.38–43`, midpoint of `$100` buckets above `$100`, plus `$0–$20`, `$20–$40`, `$40–$100` initial rows; verified `0` mismatches across all `1,002` rows × `3` columns = `3,006` cells); at `$100,000` or more, Form 1 uses the Tax Computation Worksheet (`p.44`).

2. **2025 Wisconsin Act 15 Age 67+ Retirement Income Subtraction & Credit Restriction (`Schedule SB` line 16):**
   - Under `2025 Wis. Act 15 § 220` (Wis. Stat. § 71.05(6)(b)54m) and `Schedule SB Instructions (2025) p.7`, individuals age **67 or older** as of Dec. 31, 2025 may subtract up to **`$24,000`** of federally taxable distributions from qualified retirement plans or IRAs (`Form 1040` lines `4b` and `5b`, excluding amounts already subtracted on Schedule SB lines 12–15). For **MFJ where both spouses are 67+**, the combined limit is **`$48,000`** regardless of which spouse received the retirement income.
   - **Mandatory Credit Restriction (`Wis. Stat. § 71.05(6)(b)54m.d`):** Claiming ANY amount on Schedule SB line 16 **prohibits** claiming any tax credit on Form 1 lines 13–20 (Itemized Deduction Credit, Child/Dependent Care, Blind Worker, School Property Tax Credit, Married Couple Credit, Schedule CR, Credit for Tax Paid to Another State) and lines 30–35 (WI EIC, Farmland Preservation, Repayment Credit, Homestead Credit, Veterans Property Tax Credit).

3. **Sliding-Scale 2025 Standard Deduction (`Form 1` line 8, Inst. pp.35–37):**
   - Computed from Wisconsin income (`line 7`) using `$500`-bucket midpoints (`0`–`13,390` for MFS; `$500` intervals up to phaseout end; verified 0 mismatches across all 287 printed rows):
     - `single`: `$13,560` below `$19,550`, phases out at `12%` to `$0` at `$132,550`.
     - `mfj`: `$25,110` below `$28,210`, phases out at `19.778%` to `$0` at `$155,169`.
     - `mfs`: `$11,930` below `$13,390`, phases out at `19.778%` to `$0` at `$73,710`.
     - `hoh` (and `qss`): `max(single_std_ded, max(0, $17,520 - 22.515% * max(0, mid - $19,550)))`.
   - Dependent filers: `min(table_std_ded, max($1,350, earned_income + $450))` (Inst. p.15).

4. **School Property Tax Credit (`Form 1` lines 16a–16b, Inst. pp.18–20):**
   - Renters (`16a`): `20%` of rent (heat included) or `25%` of rent (heat not included), multiplied by `12%`, using `$100`-bucket midpoint, capped at `$300` (`$150` MFS / married HOH).
   - Homeowners (`16b`): `12%` of property taxes paid, using `$25`-bucket midpoint, capped at `$300` combined with `16a` (`$150` MFS / married HOH).
   - Special cases / marital separation / nursing home residency in Inst. p.18 or combined rent+homeowner > cap require care; barred if Act 15 Line 16 retirement subtraction is claimed.

5. **Explicit `Unsupported` Boundaries:**
   - `wi.residency != "full_year_resident"`: `part_year_resident` / `nonresident` require Form 1NPR (prorated brackets under Wis. Stat. § 71.06(2s)(d), prorated standard deduction/exemptions, and prorated Act 15 retirement subtraction) -> emit `Diagnostic::unsupported` (`wi.residency`).
   - `wi.other_state_credit_claimed == true`: Credit for Net Tax Paid to Another State (`Form 1` line 20 / Schedule OS) -> emit `Diagnostic::unsupported` (`wi.other_state_credit_claimed`).
   - Non-zero Schedule I IRC nonconformity adjustments, Schedule AD additions (such as state/municipal bond interest), Schedule CR credits, Itemized Deduction Credit (`Schedule 1`), Homestead Credit (`Schedule H`), capital loss carryovers or 60% farm LTCG exclusion, `$5,000` low-income retirement subtraction (`Line 17`), or `wi.unsupported.*` -> emit `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/wi/wi-single-w2.toml` | Single WI full-year resident, W-2 `$45,000` (`WI`, withheld `$2,200`), rent paid `$12,000` (heat not included) | `wi.form1.l7 = 45000`, `wi.form1.l8 = 10476`, `wi.form1.l10c = 700`, `wi.form1.l11 = 33824`, `wi.form1.l12 = 1357` (Tax Table), `wi.form1.l16a = 300`, `wi.form1.l22 = 1057`, `wi.form1.l40 = 1143` |
| `fixtures/states/2025/wi/wi-mfj-dependents-mcc.toml` | MFJ WI residents + 2 child dependents, W-2 taxpayer `$80,000` (`WI`, wh `$3,800`) + spouse `$40,000` (`WI`, wh `$1,800`), homeowner property tax `$3,200` | `wi.form1.l7 = 120000`, `wi.form1.l8 = 6906`, `wi.form1.l10c = 2800`, `wi.form1.l11 = 110294`, `wi.form1.l12 = 5064` (Worksheet), `wi.form1.l16b = 300`, `wi.form1.l18 = 480`, `wi.form1.l22 = 4284`, `wi.form1.l40 = 1316` |
| `fixtures/states/2025/wi/wi-senior-act15-retirement.toml` | Single senior (age 67, born `1958-04-10`), `SSA-1099` `$24,000`, `1099-R` pension `$42,000` (`WI`, wh `$500`), Act 15 retirement subtraction elected | `us.f1040.l6b = 20400`, `us.f1040.l11a = 62400`, `wi.schsb.l4 = 20400`, `wi.schsb.l16 = 24000`, `wi.form1.l7 = 18000`, `wi.form1.l8 = 13560`, `wi.form1.l10c = 950`, `wi.form1.l11 = 3490`, `wi.form1.l12 = 121`, `wi.form1.l40 = 379` |
| `fixtures/states/2025/wi/wi-investor-cg-treasury.toml` | Single WI resident, W-2 `$60,000` (`WI`, wh `$3,000`), LTCG `$20,000` (30% exclusion = `$6,000`), US Treasury interest `$5,000` (`1099-int` `box3 = 5000`) | `us.f1040.l11a = 85000`, `wi.schsb.l2 = 5000`, `wi.schsb.l5 = 6000`, `wi.form1.l7 = 74000`, `wi.form1.l8 = 6996`, `wi.form1.l10c = 700`, `wi.form1.l11 = 66304`, `wi.form1.l12 = 2930`, `wi.form1.l40 = 70` |
| `fixtures/states/2025/wi/wi-high-earner-boundary.toml` | MFJ WI residents, W-2 `$500,000` (`WI`, wh `$30,000`, `7.65%` top bracket, `$0` std deduction), `wi.other_state_credit_claimed = true` | Emits `Diagnostic::unsupported` (`expected_unsupported = ["wi.other_state_credit_claimed"]`); Tier 1 does not compute Schedule OS credit |

## Changes from prior year

Per `2025 Wis. Act 15`, `Form 1 Instructions (2025) p.1`, and `Schedule SB Instructions (2025) p.7`:
- **4.40% Tax Bracket Expansion (`2025 Wis. Act 15 §§ 223, 226, 227`):** Top of the `4.40%` bracket expanded retroactively for TY2025 to `$50,480` (Single/HOH), `$67,300` (MFJ), and `$33,650` (MFS), with corresponding inflation-adjusted `3.50%` and `5.30%` thresholds.
- **New Age 67+ Retirement Income Subtraction (`2025 Wis. Act 15 § 220`):** Up to `$24,000` (`$48,000` MFJ when both spouses 67+) of qualified retirement plan / IRA income on Schedule SB line 16, subject to the statutory credit restriction under Wis. Stat. § 71.05(6)(b)54m.d.
- **Indexed Standard Deduction (`Form 1 Inst. pp.35–37`):** Maximum standard deduction increased for TY2025 (`$13,560` Single; `$25,110` MFJ; `$11,930` MFS; `$17,520` HOH).

## Open questions

- **Automatic election vs explicit flag for Act 15 Line 16 vs credits:** In `wi.claim_act15_retirement_subtraction`, taxpayers who both qualify for Act 15 (`$24,000`/`$48,000`) and have small credits (e.g., `$300` School Property Tax Credit) must choose whether to take Line 16 or keep their credits. Modeling an explicit optional boolean (`wi.claim_act15_retirement_subtraction`, defaulting to `true` when age 67+ with retirement income and no conflicting credits) avoids silently choosing a suboptimal election.

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `wi.residency = "full_year_resident"` defaults all optional Tier 1 Wisconsin facts (`wi.estimated_payments = $0`, `wi.other_state_credit_claimed = false`, `wi.rent_paid_heat_included = $0`, `wi.rent_paid_heat_not_included = $0`, `wi.property_taxes_paid = $0`, `wi.sales_use_tax_due = $0`, `wi.spouse_can_claim_itemized_or_dependent = false`, `wi.claim_act15_retirement_subtraction` unused at `$0` retirement income) cleanly, producing `wi.form1.l7 = $0`, `wi.form1.l12 = $0`, `wi.summary.total_tax = $0`, and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** Across the 20-point W-2 wage sweep (`$0..$1,000,000`, Single & MFJ), the sliding-scale standard deduction phases out monotonically (`12%` Single / `19.778%` MFJ) so WI taxable income rises strictly faster than wages; all 1,002 Tax Table rows (`< $100,000`) are non-decreasing (`$4,711 -> $4,714` Single and `$4,515 -> $4,518` MFJ at the `$100,000` Tax Computation Worksheet boundary); and `params/wi.toml` `[tax_brackets]` passes Z3 continuity and monotonicity proofs across `$0..$1B`.
- **Check 8 (`wi.scope` export refusal readiness):** `wi.scope` reads `wi.residency` (`!= "full_year_resident"`), `wi.other_state_credit_claimed`, `wi.unsupported.*`, and computed out-of-scope triggers (Schedule I/AD/CR/1/H inputs, capital loss carryover / farm 60% exclusion, `$5,000` low-income retirement subtraction), emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W3b-Stage-B-OR-WI-Verifier against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter wi-2025.toml`: 8/8 WI sources SHA-256 verified (`wi-dor.form1.2025`, `wi-dor.form1-inst.2025`, `wi-dor.sch-ad.2025`, `wi-dor.sch-ad-inst.2025`, `wi-dor.sch-sb.2025`, `wi-dor.sch-sb-inst.2025`, `wi-dor.sch-os-inst.2025`, `wi-leg.act15.2025`).
- `wi-leg.act15.2025.pdf` (`SECTIONS 220, 223, 226, 227`), `wi-dor.form1.2025.pdf` (pp.1–5), `wi-dor.form1-inst.2025.pdf` (pp.1, 3, 12–23, 26–27, 35–44), `wi-dor.sch-sb.2025.pdf`, `wi-dor.sch-sb-inst.2025.pdf` (pp.1–2, 7–8), and `wi-dor.sch-os-inst.2025.pdf`:
  - Confirmed **2025 Wis. Act 15** expanded `4.40%` brackets (`3.50%/4.40%/5.30%/7.65%` at `$14,680/$50,480/$323,290` Single/HOH/QSS; `$19,580/$67,300/$431,060` MFJ; `$9,790/$33,650/$215,530` MFS), all `1,002` rows (`3,006` cells) of the 2025 Tax Table (`< $100,000`, `0` mismatches, non-decreasing), and all 2025 Tax Computation Worksheet subtraction constants (`$586.44`/`$8,183.76` Single/HOH, `$781.92`/`$10,911.83` MFJ, `$390.96`/`$5,455.92` MFS).
  - Confirmed **2025 Wis. Act 15** age 67+ retirement income subtraction (`$24,000` / `$48,000` MFJ both 67+, `born_before = 1959-01-02`, and `Wis. Stat. § 71.05(6)(b)54m.d` credit forfeiture on Form 1 lines 13–20 and 30–35 and Schedule CR).
  - Confirmed 2025 Standard Deduction Table (`$13,560/$25,110/$11,930/$17,520`, `0` mismatches across all `287` printed rows), `$700`/`$250` exemptions, School Property Tax Credit (`$300`/`$150`, `0` mismatches across `125` Renter and `100` Homeowner table rows), Married Couple Credit (`3%`, `$16,000`, `$480`), WI EIC (`4%/11%/34%`), and `30%` LTCG exclusion.
- `crates/t4a-states-2025/params/wi.toml` & `fixtures/states/2025/wi/*.toml`: verified Python `tomllib` parse across all TOML files, Z3 `[tax_brackets]` proofs (0 failures), federal-only `t4a check` across all 5 WI fixtures (`0` failures, 100% exact `us.*` matches), and independent table/worksheet verification of all WI fixture expectations and `expected_unsupported` boundaries.

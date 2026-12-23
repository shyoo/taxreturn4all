# Colorado Form DR 0104: Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `dr0104` (and `dr0104ad`) |
| Sources | `codor.book104.2025`, `codor.dr0104.2025`, `codor.dr0104ad.2025`, `codor.dr0104cr.2025`, `codor.dr0104pn.2025` |
| Author | Worker W2a-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Worker W2a-B1 |
| Scope | Partially supported (Tier 1 full-year resident core): Federal Taxable Income starting point (`us.f1040.l15`), State Income Tax Addback (Line 2, uncapped or explicit input), QBID Addback above `$500k/$1M` (Line 3), Standard/Itemized Deduction Addback above `$300k` AGI (Line 4), DR 0104AD subtractions for state tax refund (Line 1), U.S. government interest (Line 2), primary/spouse Social Security and pension/annuity subtractions with age 55–64 and 65+ caps (Lines 3–6), and non-itemizer charitable contribution subtraction over `$500` (Line 12), 2025 Tax Table (`<= $50,000`) and 4.4% flat tax (`> $50,000`), Colorado withholding & estimated/extension payments (Lines 24–27), TABOR State Sales Tax Refund (Lines 34–38), and Overpayment/Refund/Net Tax Due (Lines 39–47). Unsupported (must emit `Unsupported` diagnostic): part-year/nonresident (`DR 0104PN`), Colorado AMT (Line 14), nonrefundable credits / credit for tax paid to another state (`DR 0104CR` Lines 27–65, Enterprise Zone, CHIPS, Strategic Capital), refundable credits (`DR 0104CR` Lines 1–26 including CO CTC / CO EITC / DR 0347, Conservation Easement, EV credits), SALT-capped Schedule A proration / DR 0106K SALT Parity on Line 2, non-tier-1 additions (Lines 5–9) and subtractions (`DR 0104AD` Lines 7–11, 13–21), and delinquent/estimated penalties (Lines 44–46). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `co.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `codor.dr0104.2025` p.1; `codor.book104.2025` p.5 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `codor.book104.2025` p.5 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (determines age 55–64 / 65+ and TABOR age 18+) | `codor.book104.2025` pp.14, 18–19 |
| `us.spouse.dob` | Date | Spouse date of birth (for MFJ pension/SS subtraction) | `codor.book104.2025` pp.19–20 |
| `us.f1040.l11a` | Money | Federal AGI (used for Line 3/4 addback thresholds, SS 55–64 threshold, TABOR Line 34) | `codor.book104.2025` pp.8–9, 13, 18 |
| `us.f1040.l15` | Money | Federal Taxable Income (signed starting point on DR 0104 Line 1) | `codor.book104.2025` p.8, Line 1 |
| `us.f1040.itemizes` | Boolean (derived federal node) | Whether taxpayer itemized deductions on federal Schedule A (driven by `us.itemizes_deductions`, `us.scha.itemize_election`, `us.spouse.itemizes_separate`, or `us.scha.l17 > us.std_deduction.total`) | `codor.book104.2025` pp.8, 21 |
| `us.scha.l5a` | Money | State and local income taxes on federal Schedule A | `codor.book104.2025` p.8, Line 2 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `codor.book104.2025` p.18, DR 0104AD Line 2 |
| `us.ssa1099.*.box5` | Money | Primary (`taxpayer`) and spouse (`spouse`) gross Social Security benefits | `codor.book104.2025` pp.18–19 |
| `us.1099-r.*.box2a` | Money | Primary (`taxpayer`) and spouse (`spouse`) taxable pension/annuity/IRA | `codor.book104.2025` p.19 |
| `us.w2.*.box15` / `box17` | String / Money | State code `"CO"` and Colorado income tax withheld | `codor.book104.2025` p.12, Line 24 |
| `us.1099-*` state boxes | String / Money | State code `"CO"` and Colorado income tax withheld | `codor.book104.2025` p.12, Line 24 |
| `co.estimated_payments` | Money | 2025 quarterly CO estimated payments (Line 26) | `codor.book104.2025` p.12, Line 26 |
| `co.prior_year_carryforward` | Money | Prior-year estimated tax carryforward (Line 25) | `codor.book104.2025` p.12, Line 25 |
| `co.extension_payment` | Money | Extension payment remitted with DR 0158 (Line 27) | `codor.book104.2025` p.12, Line 27 |
| `co.other_state_credit_claimed` | Boolean | Claiming credit for tax paid to another state (`DR 0104CR` Lines 27–34) | `codor.book104.2025` p.29 |
| `co.dr0104.tabor_opt_out` | Boolean | Opt out of TABOR refund (e.g. incarcerated >= 180 days or late filing) | `codor.book104.2025` p.14, Line 38 |
| `co.dr0104.l2.input` | Money | Explicit state income tax addback override when federal SALT cap applies | `codor.book104.2025` p.8, Line 2 |
| `co.dr0104.l41.apply_to_estimated_tax` | Money | Overpayment carried forward to 2026 estimated tax | `codor.book104.2025` p.14, Line 41 |

## Lines

### DR 0104 Additions & Colorado Taxable Income (Pages 3–4)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `co.dr0104.l1` | Federal Taxable Income | `us.f1040.l15` (signed; negative allowed per instructions) | dollars | `codor.book104.2025` p.8, Line 1 |
| `co.dr0104.l2` | State Income Tax Addback | If `!us.f1040.itemizes`: `0`; else if `us.scha.l5d <= us.scha.ws.salt.l9` (uncapped): `us.scha.l5a` (excluding local/sales tax); else `co.dr0104.l2.input` (or `Unsupported` if capped without input) | dollars | `codor.book104.2025` p.8, Line 2 |
| `co.dr0104.l3` | Qualified Business Income Deduction Addback | If `us.f1040.l13a > 0` and (`us.f1040.l11a > threshold` (`$500,000`, or `$1,000,000` MFJ) and not Schedule F farmer, or SALT Parity): `us.f1040.l13a`; else `0` | dollars | `codor.book104.2025` p.8, Line 3 |
| `co.dr0104.l4` | Standard or Itemized Fed Deduction Addback | If `us.f1040.l11a > 300000`: `max(0, us.f1040.l12e - base_cap - l2)` where `base_cap` is `$12,000` (single/mfs/hoh) or `$16,000` (mfj/qss); else `0` | dollars | `codor.book104.2025` pp.8–9, Line 4 |
| `co.dr0104.l5` | Business meals deducted (IRC § 274(k)) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.9, Line 5 |
| `co.dr0104.l6` | Nonqualified CollegeInvest distributions | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.9, Line 6 |
| `co.dr0104.l7` | Nonqualified Colorado ABLE distributions | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.9, Line 7 |
| `co.dr0104.l9` | Other Additions | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.10, Line 9 |
| `co.dr0104.l10` | Subtotal | `l1 + l2 + l3 + l4 + l5 + l6 + l7 + l9` | dollars | `codor.book104.2025` p.10, Line 10 |
| `co.dr0104.l11` | Subtractions from DR 0104AD, line 22 | `co.dr0104ad.l22` | dollars | `codor.book104.2025` p.10, Line 11 |
| `co.dr0104.l12` | Colorado Taxable Income | `l10 - l11` (floored at `0` for tax table lookup) | dollars | `codor.book104.2025` p.10, Line 12 |

### DR 0104AD Subtractions from Income Schedule (Pages 1–3)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `co.dr0104ad.l1` | State income tax refunds (Fed Sch 1 line 1) | `us.sch1.l1` (if CO/state refund included federally) | dollars | `codor.book104.2025` p.18, Line 1 |
| `co.dr0104ad.l2` | U.S. Government Interest | `round_dollars(Σ us.1099-int.*.box3)` | dollars | `codor.book104.2025` p.18, Line 2 |
| `co.dr0104ad.l3` | Primary Taxpayer Social Security Benefits | If taxpayer age >= 65: 100% of taxpayer taxable SS; if 55–64 and `us.f1040.l11a <= threshold` (`$75k` single / `$95k` mfj): 100%, else `min(taxpayer_ss, 20000)`; if < 55: `0` (unless survivor benefits, capped at `$20k`) | dollars | `codor.book104.2025` p.18, Line 3 |
| `co.dr0104ad.l4` | Primary Taxpayer Pension/Annuity/IRA | If taxpayer age >= 65: `min(taxpayer_pension, max(0, 24000 - l3))`; if 55–64: `min(taxpayer_pension, max(0, 20000 - l3))`; else `0` (unless death beneficiary) | dollars | `codor.book104.2025` pp.18–19, Line 4 |
| `co.dr0104ad.l5` | Spouse Social Security Benefits (MFJ) | Same age/AGI rule for spouse on MFJ (`0` if not MFJ); `l3 + l5 <= us.f1040.l6b` | dollars | `codor.book104.2025` p.19, Line 5 |
| `co.dr0104ad.l6` | Spouse Pension/Annuity/IRA (MFJ) | If MFJ & spouse age >= 65: `min(spouse_pension, max(0, 24000 - l5))`; if 55–64: `min(spouse_pension, max(0, 20000 - l5))`; else `0` | dollars | `codor.book104.2025` pp.19–20, Line 6 |
| `co.dr0104ad.l12` | Qualifying Charitable Contribution | If `!us.f1040.itemizes`: `max(0, eligible_charitable - 500)`; else `0` | dollars | `codor.book104.2025` pp.21–22, Line 12 |
| `co.dr0104ad.l7..l11`, `l13..l21` | Other DR 0104AD Subtractions | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `codor.book104.2025` pp.20–24 |
| `co.dr0104ad.l22` | Subtotal subtractions | `sum(co.dr0104ad.l1..=l21)` | dollars | `codor.book104.2025` p.24, Line 22 |

### DR 0104 Tax, Credits, Prepayments, TABOR, and Refund/Owed (Pages 4–7)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `co.dr0104.l13` | Colorado Tax | If `l12 <= 0`: `0`; else if `l12 <= 50000`: Tax Table lookup (`round(interval_midpoint * 4.4%)`); else `round_dollars(l12 * 4.4%)` | dollars | `codor.book104.2025` pp.10, 34–35, Line 13 |
| `co.dr0104.l14` | Alternative Minimum Tax (`DR 0104AMT`) | `$0` in Tier 1 (`Unsupported` if federal/CO AMT applies) | dollars | `codor.book104.2025` p.11, Line 14 |
| `co.dr0104.l15` | Recapture of prior year credits | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.11, Line 15 |
| `co.dr0104.l16` | Subtotal tax | `l13 + l14 + l15` | dollars | `codor.book104.2025` p.11, Line 16 |
| `co.dr0104.l17..l20` | Nonrefundable Credits (`DR 0104CR`, EZ, CHIPS, Strategic) | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `codor.book104.2025` pp.11–12 |
| `co.dr0104.l21` | Net Income Tax | `max(0, l16 - (l17 + l18 + l19 + l20))` | dollars | `codor.book104.2025` p.12, Line 21 |
| `co.dr0104.l22` | Repayment of credit (`DR 0619`) | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.12, Line 22 |
| `co.dr0104.l23` | Net Tax and Required Repayment | `l21 + l22` | dollars | `codor.book104.2025` p.12, Line 23 |
| `co.dr0104.l24` | Colorado Income Tax Withheld | `round_dollars(sum_state_w2_withholding("CO") + sum_state_1099_withholding("CO"))` | dollars | `codor.book104.2025` p.12, Line 24 |
| `co.dr0104.l25` | Prior-year Estimated Tax Carryforward | `round_dollars(co.prior_year_carryforward)` | dollars | `codor.book104.2025` p.12, Line 25 |
| `co.dr0104.l26` | Quarterly Estimated Payments | `round_dollars(co.estimated_payments)` | dollars | `codor.book104.2025` p.12, Line 26 |
| `co.dr0104.l27` | Extension Payment (`DR 0158`) | `round_dollars(co.extension_payment)` | dollars | `codor.book104.2025` p.12, Line 27 |
| `co.dr0104.l28..l32` | Other prepayments & refundable credits (`DR 0104CR` / `DR 0617` / `DR 1305G` / `DR 0619`) | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `codor.book104.2025` pp.12–13 |
| `co.dr0104.l33` | Subtotal payments and credits | `sum(l24..=l32)` | dollars | `codor.book104.2025` p.13, Line 33 |
| `co.dr0104.l34` | Federal Adjusted Gross Income | `us.f1040.l11a` | dollars | `codor.book104.2025` p.13, Line 34 |
| `co.dr0104.l35` | Nontaxable Social Security Income | `max(0, us.f1040.l6a - us.f1040.l6b)` | dollars | `codor.book104.2025` p.13, Line 35 |
| `co.dr0104.l36` | Nontaxable interest from state/local bonds | Bond interest included in Line 9 (`0` if none) | dollars | `codor.book104.2025` p.14, Line 36 |
| `co.dr0104.l37` | Modified AGI for TABOR amount | `l34 + l35 + l36` | dollars | `codor.book104.2025` p.14, Line 37 |
| `co.dr0104.l38` | TABOR State Sales Tax Refund | Tiered lookup by `l37` and Single (`$19/$25/$29/$35/$37/$59`) vs Joint (`$38/$50/$58/$70/$74/$118`) if eligible (full-year resident, born `< 2007-01-01` or under 18 with `l13 > 0` or W-2 CO withholding, not opted out) | dollars | `codor.dr0104.2025` p.6; `codor.book104.2025` p.14, Line 38 |
| `co.dr0104.l39` | Sum of lines 33 and 38 | `l33 + l38` | dollars | `codor.book104.2025` p.14, Line 39 |
| `co.dr0104.l40` | Overpayment | `max(0, l39 - l23)` | dollars | `codor.book104.2025` p.14, Line 40 |
| `co.dr0104.l41` | Estimated Tax Carryforward to 2026 | `min(l40, round_dollars(co.dr0104.l41.apply_to_estimated_tax))` | dollars | `codor.book104.2025` p.14, Line 41 |
| `co.dr0104.l42` | Refund | `l40 - l41` | dollars | `codor.book104.2025` p.14, Line 42 |
| `co.dr0104.l43` | Net Tax Due | `max(0, l23 - l39)` | dollars | `codor.book104.2025` p.15, Line 43 |
| `co.dr0104.l44..l46` | Penalties and interest | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `codor.book104.2025` p.15 |
| `co.dr0104.l47` | Amount You Owe | `l43 + l44 + l45 + l46` | dollars | `codor.book104.2025` p.15, Line 47 |

## Conditions and edge cases

1. **Tax Rate & Tax Table (`codor.book104.2025` pp.10, 34–35)**:
   - For TY2025, Colorado's rate returned to the statutory **4.4%** (`0.044`) (no temporary TABOR rate reduction in 2025, unlike 2024's 4.25%).
   - Full-year residents with Colorado Taxable Income (Line 12) $\le \$50,000$ MUST use the **2025 Colorado Income Tax Table** (`Book 104 pp.34–35`), which defines 504 intervals (`$0–$10`, `$10–$30`, `$30–$50`, `$50–$75`, `$75–$100`, and `$100` buckets from `$100` to `$50,000`) where every single printed tax value equals `round_dollars(interval_midpoint * 4.4%)` (verified across all 504 rows). Taxable income `> $50,000` uses `round_dollars(Line 12 * 4.4%)`.
2. **Rounding (`codor.dr0104.2025` p.3)**: Form DR 0104 states `"Round To The Nearest Dollar"` at the top of Page 3.
3. **Splitting Social Security & Pension Between Spouses (`codor.book104.2025` pp.18–20)**:
   - On MFJ returns, when both spouses receive Social Security benefits, the proportion of taxable Social Security (`us.f1040.l6b`) attributable to each spouse is prorated by their gross `SSA-1099 Box 5` shares (summing to `us.f1040.l6b`), and each spouse's Line 3/4 or Line 5/6 subtraction is evaluated separately against their own age (`55–64` vs `65+`) and cap (`$20,000` vs `$24,000`).
   - Note that for ages 65+, **Social Security is 100% exempt**, and pension/annuity exclusion (`$24,000`) is reduced dollar-for-dollar by the Social Security subtraction on Line 3/5 (`max(0, $24,000 - Line 3)`).
4. **TABOR State Sales Tax Refund (`codor.dr0104.2025` p.6; `codor.book104.2025` p.14)**:
   - Automatic for timely full-year Colorado residents age 18+ as of Jan 1, 2025 (`dob <= 2006-12-31`), or under 18 with `l13 > 0` or W-2 CO withholding.
   - Six Modified AGI (`l37`) tiers: `<= $52,000`, `$52,001–$105,000`, `$105,001–$168,000`, `$168,001–$233,000`, `$233,001–$299,000`, `>= $299,001`.
   - `Single Filers` row (`$19 / $25 / $29 / $35 / $37 / $59`) applies to `single`, `hoh`, `mfs`; `Joint Filers` row (`$38 / $50 / $58 / $70 / $74 / $118`) applies to `mfj` (and `qss`? See Open Questions).
5. **State Income Tax Addback (`Line 2`) & Deduction Addback (`Line 4`)**:
   - Line 2 adds back state income tax deducted on federal Schedule A (excluding general sales taxes and local income taxes). When `us.scha.l5d` exceeds the federal SALT cap (`$40,000` / `$20,000` MFS or phased down), Tier 1 requires explicit `co.dr0104.l2.input` or emits `Unsupported` so SALT-cap ordering is never guessed.
   - Line 4 applies when Federal AGI exceeds `$300,000`: adds back federal deduction (`us.f1040.l12e`) exceeding `$12,000` (Single/MFS/HOH) or `$16,000` (MFJ), reduced by state income tax added back on Line 2. Note that Federal Schedule 1-A deductions (`us.f1040.l13b`, e.g., Senior Deduction) are on Form 1040 Line 13b, NOT Line 12e, so they are NOT added back on Line 4.
6. **Explicit `Unsupported` Boundaries**:
   - `co.residency != "full_year_resident"` (requires `DR 0104PN`).
   - `co.other_state_credit_claimed == true` or any `DR 0104CR` credits (including CO Child Tax Credit `DR 0104CN`, CO EITC, Child Care `DR 0347`).
   - Federal AMT (`us.sch2.l1 > 0` -> potential CO AMT on Line 14), SALT-capped Schedule A without `co.dr0104.l2.input`, or non-tier-1 additions/subtractions.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `codor.book104.2025` p.34, Tax Table | `co.dr0104.l12` = `$20,050` (in row Over `$20,000`, But not over `$20,100`; midpoint `$20,050 * 4.4% = $882.20`) | `co.dr0104.l13` = `$882` |
| `codor.book104.2025` p.35, Worksheet > `$50,000` | `co.dr0104.l12` = `$60,000` (`60000 * 4.4%`) | `co.dr0104.l13` = `$2,640` |
| Synthetic Tier 1 single (`fixtures/states/2025/co/co-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, CO withheld `$2,800` | Fed `l15` = `$59,250`, CO `l12` = `$59,250`, `l13` = `$2,607`, TABOR `l38` = `$25`, `l42` = `$218` |

## Changes from prior year

- **Tax rate returned to 4.4% (`codor.book104.2025` pp.10, 34)**: For TY2025, the Colorado income tax rate is `4.4%` (reverting from TY2024's temporary TABOR-reduced `4.25%` rate).
- **TABOR State Sales Tax Refund tiers updated (`codor.dr0104.2025` p.6)**: TY2025 TABOR Modified AGI brackets are `$52,000` / `$105,000` / `$168,000` / `$233,000` / `$299,000` with Single amounts `$19 / $25 / $29 / $35 / $37 / $59` and Joint amounts `$38 / $50 / $58 / $70 / $74 / $118`.
- **CollegeInvest / ABLE limit (`codor.book104.2025` p.21)**: Indexed per-beneficiary limit for TY2025 is `$25,400` (single) / `$38,100` (joint).

## Open questions

- **QSS treatment on DR 0104 Line 4 & TABOR Line 38**: `codor.book104.2025` p.9 (Line 4) explicitly lists `"single, married filing separately or head of household"` (`$12,000`) and `"married filing jointly"` (`$16,000`), and `DR 0104` p.6 (TABOR) lists `"Single Filers"` and `"Joint Filers"`. Verify against C.R.S. § 39-22-104(3)(p) and § 39-22-2003 whether Qualifying Surviving Spouse (`qss`) uses the Joint or Single tier before supporting `qss` without an `Unsupported` diagnostic.

## Verification Log

- **Source & Hash Verification**: Verified all 5 sources in `research/sources/co-2025.toml` (`codor.book104.2025`, `codor.dr0104.2025`, `codor.dr0104ad.2025`, `codor.dr0104cr.2025`, `codor.dr0104pn.2025`) via `cargo xtask fetch-sources --filter co-2025.toml`.
- **Primary PDF Audit (`pymupdf`)**: Independently verified from `codor.book104.2025.pdf`, `codor.dr0104.2025.pdf`, `codor.dr0104ad.2025.pdf`, and `codor.dr0104cr.2025.pdf`:
  - `4.4%` statutory flat rate and all 504 intervals in the 2025 Colorado Income Tax Table (`Book 104` pp.10, 34–35) programmatically checked: 0 mismatches against `round_dollars(interval_midpoint * 4.4%)`. Note `Book 104` p.35 worksheet header contains a minor DOR typo ("Form 104 line 11") referring to DR 0104 Line 12 Colorado Taxable Income.
  - Additions (`DR 0104` Lines 2–4): State income tax addback excluding general sales/local income taxes (`Book 104` p.8), QBID addback above `$500,000` / `$1,000,000` MFJ (`Book 104` p.8), and federal deduction addback above `$300,000` AGI over `$12,000` / `$16,000` MFJ less Schedule A state income tax added back on Line 2 (`Book 104` pp.8–9).
  - Subtractions (`DR 0104AD` Lines 1–6, 10–12): State refund (`Line 1`), U.S. government interest (`Line 2`), Social Security 100% age 65+ and age 55–64 thresholds (`$75,000` single / `$95,000` MFJ, else `$20,000` cap), pension/annuity caps (`$24,000` age 65+, `$20,000` age 55–64, reduced dollar-for-dollar by SS subtraction on Lines 3/5), CollegeInvest/ABLE `$25,400`/`$38,100` limits, and non-itemizer charitable contribution subtraction over `$500` (`Book 104` pp.18–22).
  - TABOR State Sales Tax Refund (`DR 0104` p.6; `Book 104` pp.13–14): all 6 Modified AGI tiers (`<= $52,000`, `<= $105,000`, `<= $168,000`, `<= $233,000`, `<= $299,000`, `$299,001+`), Single (`$19/$25/$29/$35/$37/$59`) and Joint (`$38/$50/$58/$70/$74/$118`), and eligibility (`born < 2007-01-01` or under 18 with `l13 > 0` or W-2 CO withholding).
- **Z3 Formal Schema & Param Check**: Added `[flat_tax]` (`rate = "4.4"`, `over = "0"`) to `crates/t4a-states-2025/params/co.toml` and verified `python formal/z3/verify_brackets.py` passes (`[PASS]` for all 5 filing statuses).
- **Scenario & Fact Fix**: Found and fixed a derived-node fact bug in `fixtures/states/2025/co/co-high-earner-addbacks.toml`: replaced `"us.f1040.itemizes" = true` (which is a computed node in `t4a-fed-2025` and caused `t4a check` to fail with `us.f1040.itemizes is a computed line, not an input fact`) with `"us.itemizes_deductions" = true`. Re-ran `t4a check` on federal rules for all 6 CO fixtures (all 6 passed with 0 unread facts) and independently verified all CO `[expected]` values, Tax Table lookups (`$29,300 -> $1,287`; `$48,500 -> $2,132`), rounding (`$57,450 * 4.4% = $2,527.80 -> $2,528`), and `expected_unsupported` boundaries.

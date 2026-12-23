# Puerto Rico Form 482.0: Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f482` (Planilla de Contribución sobre Ingresos de Individuos / Form 482.0, with `sch_ff` and `sch_ie` and `sch_p`) |
| Sources | `pr-hacienda.f482_en.2025`, `pr-hacienda.i482_en.2025`, `pr-hacienda.f482_es.2025`, `pr-hacienda.i482_es.2025`, `pr-hacienda.sch_ct_en.2025` |
| Author | Worker W4c-Stage-A, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached `pr-hacienda.f482_en.2025`, `pr-hacienda.i482_en.2025`, `pr-hacienda.f482_es.2025`, `pr-hacienda.i482_es.2025`, and `pr-hacienda.sch_ct_en.2025`, `crates/t4a-states-2025/params/pr.toml`, Z3 `[tax_brackets]`, Check 3/5/6/8 readiness, and all 7 `pr` fixtures (`t4a check` federal-only `7/7` pass). |
| Scope | Partially supported (`StateTaxRegime::Territory`, Tier 1 full-year resident): Form 482.0 full-year Puerto Rico resident return, Form W-2 / W-2PR wages (`Part 1 Line 1`), Schedule FF taxable interest (`Line 2C`, including `$100`/`$200` PR bank deposit exclusion vs. non-PR 1099-INT Column G), Schedule IE 100% Social Security exclusion (`Part I Line 4`) and 100% U.S./state/territory obligations interest exemption (`Part II Line 2A`), personal exemptions (`$7,000` Married / `$3,500` Individual or MFS), dependent exemptions (`$2,500` full / `$1,250` MFS or joint custody), veteran exemption (`$1,500` per veteran), progressive regular tax brackets (`0% / 7% / 14% / 25% / 33%`), Schedule P Gradual Adjustment (`NTI > $500,000`), `92%` (`<= $100k` gross income) / `95%` (`> $100k`) normal tax factor (`Part 3 Line 17`), and PR withholding/estimated payments. **Unsupported (emits `Diagnostic::unsupported`)**: Nonresident/part-year returns (`pr.nonresident_or_part_year`), federal Form 1040-SS / IRC § 933 dual-filing sourcing (`pr.irc933_dual_return`), Schedule O Alternate Basic Tax above `$25,000` net ABT income for non-wage filers (`pr.alternate_basic_tax`), Schedule X Optional Tax 6%–20% (`pr.optional_tax`), Schedule CO optional joint computation (`pr.schedule_co`), Act 60-2019 / Act 14-2017 / Schedule F1 decrees (`pr.act60`), Schedule A Individual itemized deductions (`pr.schedule_a`), Schedule CT Earned Income Credit / *Crédito por Trabajo* (`pr.schedule_ct`), Schedule A2 preferential rates (`pr.schedule_a2`), Schedule C credit for taxes paid to U.S./states/foreign countries (`pr.schedule_c`), and `pr.unsupported.*`. |

## Inputs

Facts this jurisdiction reads:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `pr.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`register_tier1_resident_interview`) |
| `pr.estimated_payments` | Money | 2025 PR estimated tax payments (`Schedule B Part III Line 1`) and extension payments (`Form AS 2644`, `Part 3 Line 27E`) | Form 482.0 Part 3 Lines 27B, 27E; `i482_en (2025)` p. 21 |
| `pr.other_state_credit_claimed` | Bool | Claiming Schedule C credit for taxes paid to foreign countries, U.S., states, or territories | Interview; Form 482.0 Part 3 Line 18 |
| `pr.irc933_dual_return` | Bool (optional) | Bona fide PR resident with federal Form 1040-SS / IRC § 933 dual-filing or U.S./PR income sourcing | `i482_en (2025)` pp. 11–12; `IRC § 933` |
| `pr.alternate_basic_tax_applicable` | Bool (optional) | Taxpayer is subject to Schedule O Alternate Basic Tax (`net ABT income > $25,000`) | Form 482.0 Part 3 Line 20; `i482_en (2025)` pp. 82–83 |
| `pr.optional_tax_elected` | Bool (optional) | Electing Schedule X Optional Tax (`PR IRC § 1021.06`, 6%–20% on gross income for services) | Form 482.0 Questionnaire Q7 & Part 3 Line 23; `i482_en (2025)` p. 21 |
| `pr.schedule_co_elected` | Bool (optional) | Married couple electing optional joint computation on Schedule CO Individual | Form 482.0 Heading H1; `i482_en (2025)` p. 14 |
| `pr.act60_decree` | Bool (optional) | Holding an Act 60-2019 / Act 22 / Act 14-2017 / Act 135-2014 tax exemption decree (`Q3`, `Q6`, `Schedule F1`) | Form 482.0 Questionnaire Q3, Q6; `i482_en (2025)` pp. 21, 61 |
| `pr.schedule_a_claimed` | Bool (optional) | Claiming Schedule A Individual deductions (mortgage interest, medical `> 6%` AGI, charitable, IRA up to `$7k`/`$14k`, education) | Form 482.0 Part 2 Line 6; `i482_en (2025)` pp. 18, 23–24 |
| `pr.schedule_ct_claimed` | Bool (optional) | Claiming Schedule CT Individual Earned Income Credit (*Crédito por Trabajo*, `Part 3 Line 27C`) | Form 482.0 Part 3 Line 27C; `sch_ct_en (2025)` |
| `pr.preferential_rates_claimed` | Bool (optional) | Electing Schedule A2 preferential tax rates on qualifying interest, dividends, or capital gains | Form 482.0 Part 3 Line 14 Oval 2; `i482_en (2025)` pp. 19–20 |
| `pr.taxpayer.is_veteran` / `pr.spouse.is_veteran` | Bool (optional) | Veteran of U.S. Armed Forces (`$1,500` additional exemption per veteran, `Part 2 Line 9`) | Form 482.0 Part 2 Line 9; `i482_en (2025)` p. 18 |
| `pr.dependents.count` | Count (optional) | Number of PR qualifying dependents (`Line 8A` full `$2,500`, or `Line 8B` `$1,250` if MFS) | Form 482.0 Part 2 Line 8; `i482_en (2025)` pp. 7, 18 |
| `pr.pr_bank_interest` | Money (optional) | Interest from PR financial institutions eligible for up to `$100` (`$200` MFJ) exclusion (`Schedule FF Part I Line 3`) | `i482_en (2025)` p. 60 |
| `pr.unsupported.*` | Any | Escape-hatch marker for Schedules D/F/G/H/J/K/L/M/N/R/B or other unimplemented items | Engine boundary convention |
| `us.filing_status` | Enum | Federal filing status (`single` \| `mfj` \| `mfs` \| `hoh` \| `qss`) | `t4a-fed-2025` |
| `us.f1040.l6b` | Money | Federal taxable Social Security (100% excluded in PR on `Schedule IE Part I Line 4`) | `f482_en (2025)` p. 39 |
| `us.1099-int.*.box1` / `box3` / `box8` | Money | Bank interest (`Col G` if U.S./non-PR), U.S. Treasury interest, and state/muni bond interest (`Schedule IE Part II Line 2A`) | `f482_en (2025)` p. 39; `i482_en (2025)` p. 60 |
| `us.1099-oid.*.box8` | Money | U.S. Treasury OID (`Schedule IE Part II Line 2A`, 100% exempt) | `f482_en (2025)` p. 39 |
| `us.w2.*` / `us.1099-*.*` | Docs | PR wages (`W-2` / `W-2PR` `"PR"`) and PR income tax withheld (`"PR"`, case-insensitive) | `t4a-states-common::withholding` |

## Lines

### Form 482.0 Parts 1–2: Income, Deductions, Exemptions, and Net Taxable Income

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `pr.f482.filing_status` | Personal status (`Heading H`) | `1` Married (`mfj`), `2` Individual taxpayer (`single`, `hoh`, `qss`), `3` Married filing separately (`mfs`) | enum | `f482_en (2025)` p. 1; `i482_en (2025)` pp. 13–14 |
| `pr.f482.l1` | Wages, commissions, allowances, and tips | Sum of W-2 / W-2PR wages (`Line 1B` + `Line 1C`) | dollars | `f482_en (2025)` p. 2; `i482_en (2025)` p. 16 |
| `pr.sch_ie.p1.l4` | Excluded federal Social Security benefits | `100%` of SSA-1099 Box 5 / federal Social Security benefits (excluded from gross income) | dollars | `f482_en (2025)` p. 39; `PR IRC § 1031.01(b)(4)` |
| `pr.sch_ie.p2.l2a` | Exempt U.S., state, territory obligation interest | `sum(us.1099-int.*.box3) + sum(us.1099-int.*.box8) + sum(us.1099-oid.*.box8)` | dollars | `f482_en (2025)` p. 39; `PR IRC § 1031.02(a)(3)` |
| `pr.sch_ff.p1.l5` | Taxable interests (`Line 2C`) | `max(0, pr.pr_bank_interest - pr_bank_cap) + sum(non_pr_1099_int_box1)` where `pr_bank_cap = $200` (`mfj`) or `$100` (`single`/`hoh`/`qss`/`mfs`) | dollars | `f482_en (2025)` p. 34; `i482_en (2025)` p. 60 |
| `pr.f482.l2c` | Interests (`Part 1 Line 2C`) | `pr.sch_ff.p1.l5` | dollars | `f482_en (2025)` p. 2 |
| `pr.f482.l3` | Total Income | `pr.f482.l1 + pr.f482.l2c` (Tier 1) | dollars | `f482_en (2025)` p. 2 |
| `pr.f482.l5` | Adjusted Gross Income | `pr.f482.l3` (Tier 1; alimony paid `l4` = `$0`) | dollars | `f482_en (2025)` p. 2 |
| `pr.f482.l6` | Total Deductions (`Schedule A`) | `$0` in Tier 1 (if `pr.schedule_a_claimed == true`, emits `pr.schedule_a`) | dollars | `f482_en (2025)` p. 2; `i482_en (2025)` p. 18 |
| `pr.f482.l7` | Personal Exemption | `$7,000` (`mfj`); `$3,500` (`single`, `hoh`, `qss`, `mfs`) | dollars | `f482_en (2025)` p. 2; `i482_en (2025)` p. 18; `PR IRC § 1033.18` |
| `pr.f482.l8` | Exemption for Dependents | `dependents * $2,500` (`mfj`, `single`, `hoh`, `qss`) or `dependents * $1,250` (`mfs` half-claim default) | dollars | `f482_en (2025)` p. 2; `i482_en (2025)` p. 18 |
| `pr.f482.l9` | Additional Personal Exemption for Veterans | `(1 if pr.taxpayer.is_veteran else 0 + (1 if mfj and pr.spouse.is_veteran else 0)) * $1,500` | dollars | `f482_en (2025)` p. 2; `i482_en (2025)` p. 18 |
| `pr.f482.l10` | Total Deductions and Exemptions | `pr.f482.l6 + pr.f482.l7 + pr.f482.l8 + pr.f482.l9` | dollars | `f482_en (2025)` p. 2 |
| `pr.f482.l13` | Net Taxable Income | `max(0, pr.f482.l5 - pr.f482.l10)` (Tier 1; Private Equity `l12` = `$0`) | dollars | `f482_en (2025)` p. 2 |

### Form 482.0 Part 3 & Schedule P: Tax, Gradual Adjustment, Normal Tax Factor, and Balance

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `pr.f482.l14` | Tax (`Oval 1 — Tax Table`) | `eval_brackets(pr.f482.l13, [0@0%, 9000@7%, 25000@14%, 41500@25%, 61500@33%]).round_dollars()` | dollars | `i482_en (2025)` p. 19; `PR IRC § 1021.01(a)` |
| `pr.sch_p.l7` | Gradual Adjustment (`Schedule P`) | If `pr.f482.l13 <= $500,000`: `$0`. Else `round_dollars(min(5% * (l13 - $500,000), $8,895 + 33% * (l7 + l8 + l9)))` | dollars | `f482_en (2025)` p. 52; `i482_en (2025)` pp. 20, 84; `PR IRC § 1021.01(b)` |
| `pr.f482.l15` | Gradual Adjustment Amount | `pr.sch_p.l7` | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l16` | Total Normal Tax | `pr.f482.l14 + pr.f482.l15` | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.gross_income_for_factor` | Gross income for `92%` / `95%` test | `pr.f482.l3 + pr.sch_ie.p2.l2a` (Part 1 gross income + Schedule IE Part II non-excluded exempt income) | dollars | `i482_en (2025)` p. 20 |
| `pr.f482.l17` | Regular Tax before the Credit | If `gross_income_for_factor <= $100,000`: `round_dollars(pr.f482.l16 * 92%)`; else `round_dollars(pr.f482.l16 * 95%)` | dollars | `f482_en (2025)` p. 3; `i482_en (2025)` p. 20; `PR IRC § 1021.01(c)` |
| `pr.f482.l19` | Net Regular Tax | `pr.f482.l17` (Tier 1; Schedule C credit `l18` = `$0`) | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l22` | Total Tax Determined | `pr.f482.l19` (Tier 1; Schedule O ABT excess `l20` and ABT credit `l21` = `$0`) | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l26` | Tax Liability | `pr.f482.l22` | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l27a` | Tax withheld on wages | `sum_state_withholding("PR")` across W-2 / W-2PR documents | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l27b` | Other payments and withholdings | `pr.estimated_payments` + PR 1099 withholding (`"PR"`) | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l27f` | Total Tax Withheld, Paid and Reimbursable Credits | `pr.f482.l27a + pr.f482.l27b` (Tier 1; `27C` Employment Credit unsupported if claimed) | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l28` | Amount of Tax Due | `max(0, pr.f482.l26 - pr.f482.l27f)` | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l29` | Excess of Tax Withheld, Paid and Credits | `max(0, pr.f482.l27f - pr.f482.l26)` | dollars | `f482_en (2025)` p. 3 |
| `pr.f482.l31` | Overpayment (+) or Tax Due (-) | `pr.f482.l29` if overpaid, else `pr.f482.l28` | dollars | `f482_en (2025)` pp. 1, 3 |
| `pr.summary.agi` | Puerto Rico Adjusted Gross Income (summary) | `pr.f482.l5` | dollars | `StateSummaryConfig` |
| `pr.summary.total_tax` | Puerto Rico Tax Liability (summary) | `pr.f482.l26` | dollars | `StateSummaryConfig` |
| `pr.summary.refund_or_owed` | Puerto Rico overpayment (+) or tax due (-) | `pr.f482.l27f - pr.f482.l26` | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **Territory Regime & Electronic Filing (`StateTaxRegime::Territory`, `i482_en` p. 4):**
   - Puerto Rico is modeled under `StateTaxRegime::Territory` with Form 482.0 as primary return (`PR IRC § 1021.01`). Under IR CL 26-02, TY2025 returns must be filed electronically via SURI or certified software (paper PDF is informative only).
2. **Normal Tax Table, Gradual Adjustment, and `92%` / `95%` Reduction (`PR IRC § 1021.01`):**
   - Progressive normal tax brackets (`0% / 7% / 14% / 25% / 33%`) apply uniformly across all Form 482.0 personal statuses (`Married`, `Individual taxpayer`, `MFS`).
   - When Net Taxable Income exceeds `$500,000`, **Schedule P Individual** adds the Gradual Adjustment: `min(5% * (NTI - $500,000), $8,895 + 33% * (Personal + Dependent + Veteran Exemptions))`.
   - **Part 3 Line 17** reduces Total Normal Tax (`Line 16 = Line 14 + Line 15`) by multiplying by **`92%`** when gross income (including non-excluded Schedule IE Part II exempt income such as U.S. Treasury interest) is `<= $100,000`, or **`95%`** when `> $100,000` (`i482_en` p. 20).
3. **Exemptions & No Standard Deduction (`f482_en` p. 2; `i482_en` p. 18):**
   - Puerto Rico does not have a standard deduction; itemized deductions live on Schedule A Individual (`pr.schedule_a` boundary).
   - Personal exemptions are `$7,000` (`Married` / `mfj`) and `$3,500` (`Individual taxpayer` / `MFS`), plus `$2,500` per dependent (`$1,250` under `mfs` / joint custody) and `$1,500` per U.S. veteran (`$3,000` if `mfj` and both spouses are veterans).
4. **Social Security, U.S. Obligations, and Bank Interest (`Schedule IE` & `Schedule FF`):**
   - Federal Social Security old-age/survivors benefits are **100% excluded** (`Schedule IE Part I Line 4`) regardless of federal taxable Social Security (`us.f1040.l6b`).
   - Interest on U.S., state, territory, and political subdivision obligations (`1099-INT` Boxes 3 and 8, `1099-OID` Box 8) is **100% exempt** from regular tax and ABT (`Schedule IE Part II Line 2A`).
   - Only interest from financial institutions engaged in trade or business in Puerto Rico qualifies for the `$100` (`$200` MFJ) exemption on `Schedule FF Part I Line 3`; federal `1099-INT` Box 1 interest from U.S./non-PR banks goes in `Column G` with `$0` exemption (`i482_en` p. 60).
5. **Alternate Basic Tax (`Schedule O`) Boundary (`i482_en` pp. 20, 82–83):**
   - Per `i482_en` p. 82, taxpayers whose **only** income is wages reported on Form 482.0 Lines `1B` and `1C` are **exempt** from Schedule O / Alternate Basic Tax regardless of wage level.
   - If a taxpayer has non-wage income (or `pr.alternate_basic_tax_applicable == true`) and net ABT income (`non-exempt ABT gross income - exemptions/deductions`) exceeds **`$25,000`**, Tier 1 emits `Diagnostic::unsupported` (`pr.alternate_basic_tax`).
6. **Check 3 (`$0`-Income Readiness) & Check 8 (`pr.scope`):**
   - Check 3: `pr.residency = "full_year_resident"` for `single` and `mfj` with `$0` income produces `$0` tax (`pr.f482.l26 = $0`) and zero `Error`/`Unsupported` diagnostics.
   - Check 8: `pr.scope` depends on `pr.residency`, `pr.irc933_dual_return`, `pr.alternate_basic_tax_applicable`, `pr.optional_tax_elected`, `pr.schedule_co_elected`, `pr.act60_decree`, `pr.schedule_a_claimed`, `pr.schedule_ct_claimed`, `pr.preferential_rates_claimed`, `pr.other_state_credit_claimed`, `pr.unsupported.*`, and non-wage ABT threshold inputs.
7. **Out-of-Scope Boundaries (`Diagnostic::unsupported`):**
   - `pr.residency != "full_year_resident"` -> `pr.nonresident_or_part_year`
   - `pr.irc933_dual_return == true` -> `pr.irc933_dual_return`
   - `pr.alternate_basic_tax_applicable == true` or non-wage net ABT income `> $25,000` -> `pr.alternate_basic_tax`
   - `pr.optional_tax_elected == true` -> `pr.optional_tax`
   - `pr.schedule_co_elected == true` -> `pr.schedule_co`
   - `pr.act60_decree == true` -> `pr.act60`
   - `pr.schedule_a_claimed == true` -> `pr.schedule_a`
   - `pr.schedule_ct_claimed == true` -> `pr.schedule_ct`
   - `pr.preferential_rates_claimed == true` -> `pr.schedule_a2`
   - `pr.other_state_credit_claimed == true` -> `pr.schedule_c`
   - `pr.unsupported.*` -> `pr.unsupported`

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/pr/pr-single-w2.toml` | Single PR resident, `$45,000` W-2 (`$1,500` PR withheld) | `pr.f482.l7 = 3500`, `pr.f482.l13 = 41500`, `pr.f482.l14 = 3430`, `pr.f482.l17 = 3156` (`92%`), `pr.summary.refund_or_owed = -1656` |
| `fixtures/states/2025/pr/pr-mfj-dependents-veteran.toml` | MFJ PR residents, 2 dependents, 1 veteran, `$75k + $45k` W-2s (`$4,500` PR withheld) | `pr.f482.l7 = 7000`, `pr.f482.l8 = 5000`, `pr.f482.l9 = 1500`, `pr.f482.l13 = 106500`, `pr.f482.l14 = 23280`, `pr.f482.l17 = 22116` (`95%`), `pr.summary.refund_or_owed = -17616` |
| `fixtures/states/2025/pr/pr-senior-ss-exempt.toml` | Single PR resident age 68, `$24,000` SS (`100%` excluded in PR), `$22,000` W-2 (`$200` withheld) | `pr.sch_ie.p1.l4 = 24000`, `pr.f482.l5 = 22000`, `pr.f482.l13 = 18500`, `pr.f482.l14 = 665`, `pr.f482.l17 = 612` (`92%`), `pr.summary.refund_or_owed = -412` |
| `fixtures/states/2025/pr/pr-investor-treasury.toml` | Single PR resident, `$20,000` W-2, `$6,000` U.S. Treasury int (`exempt`), `$1,500` U.S. bank int (`taxable`), `$100` withheld | `pr.sch_ie.p2.l2a = 6000`, `pr.f482.l5 = 21500`, `pr.f482.l13 = 18000`, `pr.f482.l14 = 630`, `pr.f482.l17 = 580` (`92%`), `pr.summary.refund_or_owed = -480` |
| `fixtures/states/2025/pr/pr-high-earner-gradual-adj.toml` | Single PR resident, `$600,000` W-2 wages only (`$185,000` withheld; exempt from ABT) | `pr.f482.l13 = 596500`, `pr.f482.l14 = 184980`, `pr.sch_p.l7 = 4825`, `pr.f482.l16 = 189805`, `pr.f482.l17 = 180315` (`95%`), `pr.summary.refund_or_owed = 4685` |
| `fixtures/states/2025/pr/pr-irc933-dual-return-boundary.toml` | Full-year PR resident with Form 1040-SS / IRC § 933 dual return | Emits `Diagnostic::unsupported` (`expected_unsupported = ["pr.irc933_dual_return"]`) |
| `fixtures/states/2025/pr/pr-abt-schedule-o-boundary.toml` | Full-year PR resident with `$60,000` non-wage interest (`net ABT income $56,500 > $25,000`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["pr.alternate_basic_tax"]`) |

## Changes from prior year

- **Schedule CT Inflation Adjustment (`i482_en` p. 6; `PR IRC § 1052.01(i)`):** Earned Income Credit thresholds/maximums on Schedule CT Individual increased for TY2025 inflation (out of Tier 1 core scope; triggers `pr.schedule_ct` if claimed).
- **Military Pension Full Exemption (`i482_en` p. 6, 65; `PR IRC § 1033.18(a)(3)`):** Full exemption granted for military pensions of U.S. Armed Forces veterans/retirees resident in PR (`Schedule H`, outside Tier 1 core scope).
- **Schedule A Deduction Increases (`i482_en` p. 6):** IRA contribution limit raised from `$5,000`/`$10,000` to `$7,000`/`$14,000` and Educational Contribution Account from `$500` to `$1,000` (`pr.schedule_a` boundary).
- **Schedule O ABT Exclusion (`i482_en` p. 6):** Qualified pension plan lump-sum distributions taxed at 10% (`PR IRC § 1081.01(b)`) are excluded from Alternate Basic Tax net income.
- **Electronic Filing Mandate (`i482_en` p. 4; `IR CL 26-02`):** Mandatory electronic filing through SURI or certified software for TY2025.

## Open questions

- **Federal-PR Dual-Return Sourcing (`IRC § 933`):** Bona fide Puerto Rico residents generally exclude PR-source income from U.S. Form 1040 under IRC § 933 and file Form 1040-SS (or Form 1040 with § 933 exclusion for federal employees / U.S.-source income). Tier 1 models Form 482.0 standalone PR computation and emits `pr.irc933_dual_return` whenever dual-return sourcing is indicated.
- **Form 499R-2/W-2PR vs. Federal W-2 Inputs:** In synthetic fixtures, `[[documents]]` with `kind = "w2"` and `boxes = { "15" = "PR", ... }` represents PR wage and withholding statements cleanly across both federal and PR graphs; native Form `499R-2/W-2PR` document schema fields can be added in Stage B/import phases if needed.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/pr-2025.toml`):** `cargo xtask fetch-sources --filter pr-2025.toml` verified all `5/5` primary Hacienda PDFs (`f482_en`, `i482_en`, `f482_es`, `i482_es`, `sch_ct_en`) against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs & `crates/t4a-states-2025/params/pr.toml`:**
    - Verified Form 482.0 (`pr-hacienda.f482_en.2025` pp. 1–3, 34, 39–40, 51–52; `pr-hacienda.i482_en.2025` pp. 4, 6, 13–14, 16, 18–21, 60–61, 65–67, 81–84; `pr-hacienda.i482_es.2025` pp. 20–22, 91–92): `StateTaxRegime::Territory`, uniform `0% / 7% / 14% / 25% / 33%` normal tax brackets (`$0 / $9,000 / $25,000 / $41,500 / $61,500`, cumulative bases `$0 / $1,120 / $3,430 / $8,430`), Schedule P Gradual Adjustment (`NTI > $500,000`: `min(5% * (NTI - $500,000), $8,895 + 33% * (l7 + l8 + l9))`), and Part 3 Line 17 normal tax factor (`92%` if gross income `<= $100,000`, `95%` if `> $100,000`, including non-excluded Schedule IE Part II exempt income such as Line 2A U.S./state/territory interest and excluding Schedule IE Part I Social Security and Part II Line 2D PR bank interest).
    - Verified exemptions (`$7,000` Married / `$3,500` Individual or MFS; `$2,500` full / `$1,250` MFS or joint custody dependent; `$1,500` per U.S. veteran, Part 2 Lines 7–9, p. 18), Schedule IE Part I Line 4 (`100%` federal Social Security exclusion), Schedule IE Part II Line 2A (`100%` U.S./state/territory obligation interest exemption), and Schedule FF Part I Line 3 (`$100` / `$200` MFJ PR financial institution deposit interest exclusion vs non-PR 1099-INT Col G).
    - Verified Check 5 W-2 `box15 = "PR"` isolation via `sum_state_w2_withholding(ctx, "PR")`, `sum_state_w2_wages(ctx, "PR")`, and `sum_state_1099_withholding(ctx, "PR")` in `crates/t4a-states-common/src/withholding.rs`, Schedule O wage-only exemption (`i482_es` p. 91) and `$25,000` non-wage net ABT boundary, and Check 8 `pr.scope` boundaries (`pr.nonresident_or_part_year`, `pr.irc933_dual_return`, `pr.alternate_basic_tax`, `pr.optional_tax`, `pr.schedule_co`, `pr.act60`, `pr.schedule_a`, `pr.schedule_ct`, `pr.schedule_a2`, `pr.schedule_c`, `pr.unsupported`).
  - **Formal, Monotonicity & Federal-Node Checks:**
    - `python formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and monotonicity for `pr.toml [tax_brackets]` across all 5 filing statuses (`0` failures).
    - Python W-2 monotonicity sweep (`$0..$1,000,000`, Single, MFJ+2+vet, MFS+1, dense around `$100,000` `92%->95%` upward step and `$500,000` Schedule P threshold) confirmed `0` tax dips for Check 6.
    - Confirmed Check 3 `$0`-income readiness (`pr.f482.l26 = $0`) and verified all referenced `us.*` node IDs exist in `crates/t4a-fed-2025/src/rules/` and `crates/t4a-model/src/`.
  - **Fixtures & TOML Checks (`fixtures/states/2025/pr/*.toml`):**
    - Verified `tomllib` parse and quoted string `[expected]` values across `pr-2025.toml`, `params/pr.toml`, and all `7` PR fixtures.
    - Ran federal-only `t4a check` (`jurisdictions = ["us"]` + `us.*` facts/expected) on all `7` PR fixtures: `7/7` passed (`0` failures, `0` unread facts, `0` derived-node fact bugs); hand-verified all PR line expectations and boundary triggers.

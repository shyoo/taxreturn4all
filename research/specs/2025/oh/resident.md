# Ohio Full-Year Resident Individual Income Tax (Form IT 1040) — TY2025

| | |
|---|---|
| Form | `it1040` (with `schadj`, `schcr`, `schdep`, `schwh`) |
| Sources | `oh-tax.it1040-booklet.2025`, `oh-tax.it1040-bundle.2025`, `oh-tax.sd100-bundle.2025`, `oh-leg.orc-5747-01.2025`, `oh-leg.orc-5747-02.2025`, `oh-leg.orc-5747-022.2025`, `oh-leg.orc-5747-025.2025`, `oh-leg.orc-5747-05.2025` |
| Author | Worker W3b-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification against cached primary Ohio sources (`IT 1040 / SD 100 Booklet`, `IT 1040` Bundle, `SD 100` Bundle, `ORC §§5747.01, 5747.02, 5747.022, 5747.025, 5747.05`), Z3 formal verification of `[nonbusiness_tax_brackets]` and statutory cliffs, federal-only `t4a check` across all 6 OH fixtures, and `t4a-testkit` Check 3 / Check 8 readiness |
| Scope | Partially supported (Tier 1 full-year resident core): Federal AGI starting point (`IT 1040` line 1), core Schedule of Adjustments additions/deductions (state/local tax refund subtraction, 100% Social Security subtraction, U.S. government obligation interest subtraction, non-Ohio municipal interest addition), MAGI calculation, tiered personal & dependent exemptions (`$2,400`/`$2,150`/`$1,900` with `$750,000` elimination), TY2025 HB 96 nonbusiness progressive tax schedule (`0%` / `$342 + 2.750%` / `$2,394.32 + 3.125%`), core nonrefundable Schedule of Credits (`$20` exemption credit, Retirement Income Credit, `$50` Senior Citizen Credit, Joint Filing Credit, `30%` Ohio EIC), Ohio withholding (`W-2`/`1099`) and estimated payments. **Explicit `Unsupported` boundaries:** Ohio School District Income Tax (`Form SD 100` / `oh.local_tax_applicable`) and municipal income taxes (`RITA`/`CCA`), part-year/nonresident returns (`IT NRC` / `oh.residency`), Resident Credit for taxes paid to another state (`IT RC` / `oh.other_state_credit_claimed`), Schedule of Business Income (`IT BUS` / `$250k` BID + `3%` flat tax), non-Ohio vs. Ohio muni-bond ambiguity when `us.f1040.l2a > 0` without split, and specialized credits/adjustments (`oh.unsupported.*`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (Ohio IT 1040 groups `single`/`hoh`/`qss` on one checkbox, `mfj`, `mfs`) | `IT 1040` (2025) p.1; `Booklet` p.15; `ORC §5747.08(E)` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`l11b` if present, else `l11a`) | `IT 1040` (2025) line 1; `Booklet` p.16 |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (triggers `oh.muni_interest` check if `> 0`) | `Booklet` p.19 |
| `us.f1040.l4b`, `us.f1040.l5b` | Money | Taxable IRA distributions and pensions/annuities included in Federal AGI | `Booklet` p.28 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits | `IT 1040 Sch. Adj.` line 16; `Booklet` p.20 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | `IT 1040 Sch. Cr.` line 13; `Booklet` p.30 |
| `us.sch1.l1` | Money | Taxable refunds, credits, or offsets of state and local income taxes | `IT 1040 Sch. Adj.` line 15; `Booklet` p.20 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `IT 1040 Sch. Adj.` line 26; `Booklet` p.22 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (age 65+ check as of Dec. 31, 2025 for Senior Citizen Credit) | `Booklet` p.28 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Whether taxpayer can be claimed as a dependent by another taxpayer | `IT 1040` (2025) p.1; `Booklet` pp.16-17 |
| `us.spouse.can_be_claimed_as_dependent` | Bool | Whether spouse (if MFJ) can be claimed as a dependent | `IT 1040` (2025) p.1; `Booklet` pp.16-17 |
| `us.dependents.count` / `oh.dependents.count` | Integer | Number of qualifying dependents claimed on federal return | `Booklet` pp.16-17 |
| `us.w2.*.box15`..`box17`, `us.1099-*.state` | Money / Text | Ohio state wages & income tax withheld (`"OH"`) | `IT 1040 Sch. WH`; `Booklet` p.17 |
| `us.w2.*.box18`..`box20` | Money / Text | Local / municipal / school district wages and tax withheld (local tax trigger) | `Booklet` pp.47-48, 57 |
| `oh.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `Booklet` pp.13, 16 |
| `oh.estimated_payments` | Money (opt., default `$0`) | 2025 Ohio estimated tax payments, extension payments, and 2024 credit carryforward | `IT 1040` line 15; `Booklet` p.17 |
| `oh.other_state_credit_claimed` | Bool (opt., default `false`) | Whether claiming Ohio Resident Credit (`IT RC`) for taxes paid to another state | `IT 1040 Sch. Cr.` line 39; `Booklet` p.33 |
| `oh.local_tax_applicable` | Bool (opt., default `false`) | Whether subject to Ohio School District (`SD 100`) or municipal (`RITA`/`CCA`) income tax | `Booklet` pp.16, 56-57; `ORC §5748` |
| `oh.non_ohio_muni_interest` | Money (opt.) | Non-Ohio state/local municipal bond interest included in `us.f1040.l2a` | `IT 1040 Sch. Adj.` line 1; `Booklet` p.19 |
| `oh.taxpayer.qualifying_income` / `oh.spouse.qualifying_income` | Money (opt.) | Optional explicit per-spouse Ohio qualifying income override for Joint Filing Credit | `IT 1040 Sch. Cr.` line 12; `Booklet` p.29 |
| `oh.lump_sum_retirement_previously_claimed` | Bool (opt.) | Whether Ohio lump sum retirement credit was claimed in a prior year | `Booklet` p.28 |
| `oh.lump_sum_distribution_previously_claimed` | Bool (opt.) | Whether Ohio lump sum distribution credit was claimed in a prior year | `Booklet` p.28 |
| `oh.unsupported.*` | Any | Escape-hatch marker for out-of-scope Ohio items | Engine boundary convention |

## Lines

### Schedule of Adjustments (`oh.schadj.*`) & MAGI Worksheet

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.schadj.l1` | Non-Ohio state/local interest & dividends | `oh.non_ohio_muni_interest` if present; `$0` if `us.f1040.l2a == 0` | whole dollars | `IT 1040 Sch. Adj.` line 1; `Booklet` p.19; `ORC §5747.01(A)(1)` |
| `oh.schadj.l12` | Total additions | Sum of Tier 1 Schedule of Adjustments additions (`l1`, plus any explicit Tier 1 supported additions) | whole dollars | `IT 1040 Sch. Adj.` line 12; `Booklet` p.16 |
| `oh.schadj.l13` | Business income deduction | `$0` in Tier 1; any non-zero business income emits `Unsupported` (`oh.business_income`) | whole dollars | `IT 1040 Sch. Adj.` line 13; `Booklet` pp.20, 26-27 |
| `oh.schadj.l15` | State & local income tax refunds | `us.sch1.l1` | whole dollars | `IT 1040 Sch. Adj.` line 15; `Booklet` p.20; `ORC §5747.01(A)(11)(a)` |
| `oh.schadj.l16` | Taxable Social Security benefits | `us.f1040.l6b` | whole dollars | `IT 1040 Sch. Adj.` line 16; `Booklet` p.20; `ORC §5747.01(A)(5)` |
| `oh.schadj.l26` | Exempt federal interest & dividends | `sum(us.1099-int.*.box3)` | whole dollars | `IT 1040 Sch. Adj.` line 26; `Booklet` p.22; `ORC §5747.01(A)(3)` |
| `oh.schadj.l47` | Total deductions | `l13 + l15 + l16 + l26` (capped at Tier 1 supported deductions) | whole dollars | `IT 1040 Sch. Adj.` line 47; `Booklet` p.16 |
| `oh.magi.l3` | Ohio Modified Adjusted Gross Income (MAGI) | `oh.it1040.l3 + oh.schadj.l13` | whole dollars | `Booklet` pp.8, 40; `ORC §5747.01(II)` |
| `oh.magi.l5` | MAGI less exemptions | `oh.magi.l3 - oh.it1040.l4` (can be zero or negative in credits test; floor at `0` for display) | whole dollars | `Booklet` p.40 MAGI Worksheet line 5 |

### Form IT 1040 (`oh.it1040.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.it1040.l1` | Federal adjusted gross income | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `IT 1040` line 1; `Booklet` p.16; `ORC §5747.01(A)` |
| `oh.it1040.l2a` | Additions (Schedule of Adjustments) | `oh.schadj.l12` | whole dollars | `IT 1040` line 2a; `Booklet` p.16 |
| `oh.it1040.l2b` | Deductions (Schedule of Adjustments) | `oh.schadj.l47` | whole dollars | `IT 1040` line 2b; `Booklet` p.16 |
| `oh.it1040.l3` | Ohio adjusted gross income | `l1 + l2a - l2b` (may be negative) | whole dollars | `IT 1040` line 3; `Booklet` p.16 |
| `oh.it1040.l4_count` | Number of personal & dependent exemptions | `(0 if us.taxpayer.can_be_claimed_as_dependent else 1) + (0 if not mfj or us.spouse.can_be_claimed_as_dependent else 1) + dependents` | integer | `IT 1040` line 4; `Booklet` pp.16-17 |
| `oh.it1040.l4` | Exemption amount | If `oh.magi.l3 >= $750,000`: `$0`. Else `l4_count * tier_amt` where `tier_amt` = `$2,400` (`MAGI <= $40,000`), `$2,150` (`$40,001..$80,000`), `$1,900` (`$80,001..$749,999`) | whole dollars | `IT 1040` line 4; `Booklet` p.17; `ORC §5747.025` |
| `oh.it1040.l5` | Ohio income tax base | `max(0, l3 - l4)` | whole dollars | `IT 1040` line 5 |
| `oh.it1040.l6` | Taxable business income | `$0` in Tier 1 (business income emits `Unsupported` `oh.business_income`) | whole dollars | `IT 1040` line 6; `Booklet` p.27 |
| `oh.it1040.l7` | Taxable nonbusiness income | `max(0, l5 - l6)` | whole dollars | `IT 1040` line 7 |
| `oh.it1040.l8a` | Nonbusiness income tax liability | If `l7 <= $26,050`: `$0`. Else if `l7 <= $100,000`: `$342.00 + 2.750% * (l7 - $26,050)`. Else: `$2,394.32 + 3.125% * (l7 - $100,000)` | whole dollars | `IT 1040` line 8a; `Booklet` p.18; `ORC §5747.02(A)(3)(b)` (2025 HB 96) |
| `oh.it1040.l8b` | Business income tax liability | `$0` in Tier 1 | whole dollars | `IT 1040` line 8b |
| `oh.it1040.l8c` | Income tax liability before credits | `l8a + l8b` | whole dollars | `IT 1040` line 8c |
| `oh.it1040.l9` | Ohio nonrefundable credits | `oh.schcr.l40` | whole dollars | `IT 1040` line 9 |
| `oh.it1040.l10` | Tax liability after nonrefundable credits | `max(0, l8c - l9)` | whole dollars | `IT 1040` line 10 |
| `oh.it1040.l13` | Total Ohio tax liability | `l10` (plus `l11` penalty / `l12` use tax if entered; `$0` in Tier 1 default) | whole dollars | `IT 1040` line 13 |
| `oh.it1040.l14` | Ohio income tax withheld | `sum_state_w2_withholding("OH") + sum_state_1099_withholding("OH")` | whole dollars | `IT 1040` line 14; `Booklet` p.17 |
| `oh.it1040.l15` | Estimated & extension payments | `oh.estimated_payments` | whole dollars | `IT 1040` line 15; `Booklet` p.17 |
| `oh.it1040.l17` | Total Ohio tax payments | `l14 + l15 + l16` (`l16 = 0` in Tier 1) | whole dollars | `IT 1040` line 17 |
| `oh.it1040.l20` | Tax due | `max(0, l13 - l17)` | whole dollars | `IT 1040` line 20 |
| `oh.it1040.l23` | Overpayment | `max(0, l17 - l13)` | whole dollars | `IT 1040` line 23 |
| `oh.it1040.l26` | Refund | `l23` (assuming `$0` carryforward/donations in Tier 1) | whole dollars | `IT 1040` line 26 |

### Schedule of Credits (`oh.schcr.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.schcr.l1` | Tax liability before credits | `oh.it1040.l8c` | whole dollars | `IT 1040 Sch. Cr.` line 1 |
| `oh.schcr.l2` | Retirement income credit | If `oh.magi.l5 < $100,000` and not previously claimed lump sum credit: Table 2 on eligible retirement income (`us.f1040.l4b + us.f1040.l5b`, excluding amounts deducted on Sch. Adj.): `$0–$500 -> $0`, `$501–$1,500 -> $25`, `$1,501–$3,000 -> $50`, `$3,001–$5,000 -> $80`, `$5,001–$8,000 -> $130`, `$8,001+ -> $200` | whole dollars | `IT 1040 Sch. Cr.` line 2; `Booklet` pp.28, 44; `ORC §5747.055(B)` |
| `oh.schcr.l4` | Senior citizen credit | `$50` if `oh.magi.l5 < $100,000`, primary or spouse (if MFJ) age `>= 65` on Dec. 31, 2025, and lump sum distribution credit not previously claimed | whole dollars | `IT 1040 Sch. Cr.` line 4; `Booklet` p.28; `ORC §5747.055(F)` |
| `oh.schcr.l9` | Exemption credit | `$20 * oh.it1040.l4_count` if `oh.magi.l5 < $30,000`; else `$0` | whole dollars | `IT 1040 Sch. Cr.` line 9; `Booklet` p.29; `ORC §5747.022` |
| `oh.schcr.l10` | Subtotal credits (lines 2–9) | `l2 + l4 + l9` | whole dollars | `IT 1040 Sch. Cr.` line 10 |
| `oh.schcr.l11` | Tax less credits | `max(0, l1 - l10)` | whole dollars | `IT 1040 Sch. Cr.` line 11 |
| `oh.schcr.l12` | Joint filing credit | If `mfj`, `oh.magi.l3 < $750,000`, and both spouses have `>= $500` qualifying income included in Ohio AGI: `min($650, rate * l11)` where `rate` by `oh.magi.l5` is `20%` (`<= $25,000`), `15%` (`$25,001..$50,000`), `10%` (`$50,001..$75,000`), `5%` (`$75,001..$749,999`) | whole dollars | `IT 1040 Sch. Cr.` line 12; `Booklet` p.29; `ORC §5747.05(E)` |
| `oh.schcr.l13` | Earned income credit | `30% * us.f1040.l27a` (nonrefundable via line 37/40 cap) | whole dollars | `IT 1040 Sch. Cr.` line 13; `Booklet` p.30; `ORC §5747.71` |
| `oh.schcr.l36` | Total additional credits | `l12 + l13` | whole dollars | `IT 1040 Sch. Cr.` line 36 |
| `oh.schcr.l40` | Total nonrefundable credits | `l10 + l36` (sum of lines 10, 36, 38, 39 on `Sch. Cr.`; `IT 1040` line 10 caps tax after credits at `max(0, l8c - l9)`) | whole dollars | `IT 1040 Sch. Cr.` lines 37, 40 |

### Summary Nodes (`oh.summary.*`)

| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `oh.summary.agi` | Ohio adjusted gross income | `oh.it1040.l3` | `IT 1040` line 3 |
| `oh.summary.total_tax` | Total Ohio individual income tax | `oh.it1040.l13` | `IT 1040` line 13 |
| `oh.summary.refund_or_owed` | Ohio refund or amount owed | `oh.it1040.l17 - oh.it1040.l13` | `IT 1040` lines 20, 23, 26 |

## Conditions and edge cases

1. **TY2025 Nonbusiness Tax Brackets & Two Statutory Cliffs (`ORC §5747.02(A)(3)(b)` as amended by 2025 H.B. 96):**
   - For taxable years beginning in 2025, H.B. 96 reduced the top nonbusiness rate (on taxable nonbusiness income `> $100,000`) from `3.500%` to **`3.125%`**, while preserving the `$0` threshold (`<= $26,050`) and the `$26,050–$100,000` rate (`2.750%`).
   - Note the two statutory jumps in `ORC §5747.02(A)(3)(b)`:
     - At `$26,050` -> `$26,051`: tax jumps from `$0` to `$342.00 + 2.750% * $1 = $342.03` (`+$342.00` cliff).
     - At `$100,000` -> `$100,001`: tax jumps from `$342.00 + 2.750% * $73,950 = $2,375.625` to `$2,394.32 + 3.125% * $1 = $2,394.35` (`+$18.695` jump, because H.B. 96 lowered the middle bracket base from `$360.69` to `$342.00` for TY2025 without adjusting the `$2,394.32` top bracket base).
   - Consequently, `crates/t4a-states-2025/params/oh.toml` records the exact statutory schedule under `[nonbusiness_tax_brackets]` rather than `[tax_brackets]` (whose Z3 check requires `<= $1` continuity), and Stage C must evaluate `[nonbusiness_tax_brackets]` directly and add a dedicated statutory-cliff check in `formal/z3/verify_brackets.py`.
2. **Joint Filing Credit Qualifying Income (`Booklet` p.29):**
   - Each spouse must independently have `>= $500` of **qualifying income included in Ohio AGI** (e.g., W-2 wages by `owner`, taxable non-deducted 1099-R pension/IRA by `owner`, or explicit `oh.taxpayer.qualifying_income` / `oh.spouse.qualifying_income`).
   - Interest, dividends, capital gains, rents/royalties, and items deducted on Schedule of Adjustments (Social Security, business income deduction, uniformed services retirement) do **not** count as qualifying income.
3. **Explicit `Unsupported` Boundaries (`oh.scope`):**
   - **School District & Municipal Income Taxes (`oh.local_tax_applicable`):** Ohio levies separate School District Income Tax (`Form SD 100`, `R.C. 5748`, traditional or earned-income base across 200+ taxing school districts) and municipal income taxes (`RITA`, `CCA`, city filings). Whenever `oh.local_tax_applicable == true` or local/school-district withholding appears on W-2 box 18–20, emit `Diagnostic::unsupported` with ID `oh.local_tax_applicable`.
   - **Residency (`oh.residency`):** Part-year residents and nonresidents require `Form IT NRC` allocation (`Booklet` pp.35–40); emit `Diagnostic::unsupported` (`oh.residency`) when `oh.residency != "full_year_resident"`.
   - **Resident Credit (`oh.resident_credit`):** When `oh.other_state_credit_claimed == true`, `Form IT RC` is required (`Booklet` p.40); emit `Diagnostic::unsupported` (`oh.resident_credit`).
   - **Schedule of Business Income (`oh.business_income`):** Whenever Schedule C/E/F business income/loss (`us.schc.*`, `us.sche.*`, `us.schf.*`) or `oh.business_income.*` is non-zero, emit `Diagnostic::unsupported` (`oh.business_income`) rather than misclassifying business income as nonbusiness income.
   - **Municipal Interest Split (`oh.muni_interest`):** If `us.f1040.l2a > 0` and `oh.non_ohio_muni_interest` is absent (nor `oh.ohio_muni_interest` confirming all is Ohio-issued), emit `Diagnostic::unsupported` (`oh.muni_interest`).
   - **Escape Hatch (`oh.unsupported.*`):** Any `oh.unsupported.*` key emits `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `Booklet` p.18 Official Tax Calculation Example | Taxable nonbusiness income (`oh.it1040.l7`) = `$68,050` | `oh.it1040.l8a = $342 + ($68,050 - $26,050) * 2.75% = $1,497` |
| `Booklet` p.17 Exemption Example | MFJ, 1 dependent, MAGI = `$75,000` | `3` exemptions $\times \$2,150 = \$6,450$ (`oh.it1040.l4`) |
| `Booklet` p.29 Joint Filing Credit Example | MFJ; Spouse 1 has `$50,000` W-2 + `$5,000` interest; Spouse 2 has `$40,000` business income + `$20,000` SS | Spouse 2 qualifying income = `$0` (< `$500`) $\Rightarrow$ Joint Filing Credit = `$0` |
| `fixtures/states/2025/oh/oh-single-w2-withholding.toml` | Single OH resident, W-2 `$75,000`, OH w/h `$1,800` | `oh.it1040.l3 = 75000`, `l4 = 2150`, `l7 = 72850`, `l8a = 1629`, `oh.summary.refund_or_owed = 171` |
| `fixtures/states/2025/oh/oh-mfj-dependents-joint-credit.toml` | MFJ OH residents, W-2s `$50,000` + `$25,000` (OH w/h `$1,500`), 2 dependents | `oh.it1040.l3 = 75000`, `l4 = 8600`, `l7 = 66400`, `l8a = 1452`, `oh.schcr.l12 = 145`, `l10 = 1307`, `oh.summary.refund_or_owed = 193` |
| `fixtures/states/2025/oh/oh-senior-social-security-retirement.toml` | MFJ age 67 & 66 OH residents, 1099-R `$42,000` (taxpayer only, OH w/h `$600`), SSA-1099 `$30,000` (`l6b = 17,050`) | `oh.it1040.l1 = 59050`, `oh.schadj.l16 = 17050`, `oh.it1040.l3 = 42000`, `l4 = 4300`, `l7 = 37700`, `l8a = 662`, `oh.schcr.l2 = 200`, `oh.schcr.l4 = 50`, `oh.schcr.l12 = 0`, `l10 = 412`, `oh.summary.refund_or_owed = 188` |
| `fixtures/states/2025/oh/oh-investor-treasury-interest.toml` | Single OH resident, W-2 `$22,000` (OH w/h `$500`), 1099-INT box 1 `$4,000` + box 3 `$5,000`, LTCG `$3,000` | `oh.it1040.l1 = 34000`, `oh.schadj.l26 = 5000`, `oh.it1040.l3 = 29000`, `l4 = 2400`, `l7 = 26600`, `l8a = 357`, `oh.schcr.l9 = 20`, `l10 = 337`, `oh.summary.refund_or_owed = 163` |
| `fixtures/states/2025/oh/oh-high-earner-exemption-elim.toml` | Single OH resident, W-2 `$800,000` (OH w/h `$25,000`) | `oh.it1040.l3 = 800000`, `l4 = 0` (MAGI `>= $750k`), `l7 = 800000`, `l8a = 24269`, `oh.summary.refund_or_owed = 731` |
| `fixtures/states/2025/oh/oh-school-district-boundary.toml` | Single OH resident with `oh.local_tax_applicable = true`, W-2 `$65,000` | `expected_unsupported = ["oh.local_tax_applicable"]` |

## Changes from prior year

- **Top Nonbusiness Income Tax Rate Reduced (`Booklet` pp.4-5, 18; `ORC §5747.02(A)(3)(b)` via 2025 H.B. 96):** For TY2025, the rate on taxable nonbusiness income over `$100,000` decreased from **`3.500%`** (TY2024) to **`3.125%`** (TY2025), and the middle bracket (`$26,050–$100,000`) base decreased from `$360.69` to `$342.00`. (Note: H.B. 96 further moves Ohio to a single `2.75%` rate above `$26,050` in TY2026 and reduces the MAGI exemption cap to `$500,000` in TY2026, while keeping `$750,000` for TY2025.)
- **Home School Expenses Credit (`Booklet` pp.4-5, 30):** Changed from `$250` per return to `$250` per qualifying student.
- **Ohio Educator Expense Deduction (`Booklet` pp.4-5, 25):** Increased to `$300` per taxpayer.

## Open questions

- **Stage C Rust Implementation of `[nonbusiness_tax_brackets]`:** In `formal/z3/verify_brackets.py` and `formal/z3/known_cliffs.toml`, Stage B has verified `[nonbusiness_tax_brackets]` and its exact statutory jumps (`+$342.00` at `$26,050` and `+$18.695` at `$100,000`). Stage C must implement `oh.it1040.l8a` using `[nonbusiness_tax_brackets]` from `crates/t4a-states-2025/params/oh.toml`, default optional Tier 1 facts (`oh.estimated_payments`, `oh.other_state_credit_claimed`, `oh.local_tax_applicable`) to `$0`/`false` for Check 3 `$0`-income readiness, and honor `oh.residency` / `oh.unsupported.*` for Check 8 refusal.

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W3b-Stage-B-OH-MN-Verifier`):**
  - **Sources (`research/sources/oh-2025.toml`):** `cargo xtask fetch-sources --filter oh-2025.toml` verified `8/8` primary Ohio sources against SHA-256 hashes (`oh-tax.it1040-booklet.2025`, `oh-tax.it1040-bundle.2025`, `oh-tax.sd100-bundle.2025`, `oh-leg.orc-5747-{01,02,022,025,05}.2025`).
  - **Statutory & Booklet Numbers (`crates/t4a-states-2025/params/oh.toml`):** Independently checked cached `IT 1040 / SD 100 Booklet (2025)` (pp. 4–5, 8, 15–30, 40, 44), `1040-bundle-original-fi.pdf` (IT 1040, Sch. of Adjustments, Sch. of Credits, Sch. of Dependents, Sch. of Withholding), and `ORC §§5747.02(A)(3)(b)`, `5747.022`, `5747.025`, `5747.05(E)`: confirmed TY2025 H.B. 96 `3.125%` top rate over `$100,000`, `2.750%` over `$26,050`, `$2,400/$2,150/$1,900` & `$0 >= $750,000` exemptions, `$20` exemption credit (`< $30,000` MAGI less exemptions), Retirement Income Credit Table 2 (`$0–$200`), `$50` Senior Citizen Credit, Joint Filing Credit (`20%/15%/10%/5%`, max `$650`), `30%` nonrefundable Ohio EIC, and `oh.local_tax_applicable` (`SD 100` / `RITA` / `CCA`) boundary. Corrected `oh.schcr.l40` spec description to match printed Sch. Cr. line 40 (`l10 + l36`, with `IT 1040` line 10 flooring `max(0, l8c - l9)`).
  - **Z3 Formal Verification (`formal/z3/known_cliffs.toml`, `formal/z3/verify_brackets.py`):** Documented the two `ORC §5747.02(A)(3)(b)` statutory jumps (`+$342.00` at `$26,050`, `+$18.695` at `$100,000`) and extended `verify_brackets.py` with `verify_nonbusiness_tax_brackets`; Z3 proved piecewise linearity, `0 <= tax(y) <= max_rate*y`, exact positive statutory jumps, and full monotonicity (`tax(y1) <= tax(y2)` and `tax_rd(y1) <= tax_rd(y2)`) across `$0..$10^9` (`[PASS]`, 0 failures).
  - **Fixtures & `t4a-testkit` Readiness:** Verified all 6 `fixtures/states/2025/oh/*.toml` calculations by hand and passed federal-only `t4a check` on `6/6` OH fixtures (`0` failures); confirmed Check 3 `$0`-income optional defaults and Check 8 `oh.scope` (`oh.residency`, `oh.local_tax_applicable`, `oh.unsupported.*`) refusal contract.

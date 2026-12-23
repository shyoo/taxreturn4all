# Ohio Full-Year Resident Individual Income Tax (IT 1040) — Tax Year 2026

| Field | Value |
|---|---|
| Jurisdiction | `oh` (State of Ohio) |
| Form | Ohio Form IT 1040 (Full-Year Resident Individual Income Tax Return), Schedule of Adjustments, Schedule of Credits, Schedule of Dependents, IT WH |
| Tax year | 2026 |
| Author | Antigravity |
| Verifier | verified (independent review, 2026-11-26) |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `oh-leg.orc-5747-02.2026` | `ORC § 5747.02` (H.B. 96, effective Sept. 30, 2025) | Enacts TY2026+ single-bracket nonbusiness schedule (`$0` up to `$26,050`; `$332.00 + 2.75%` of excess over `$26,050`) |
| 2026 Primary | `oh-leg.orc-5747-025.2026` | `ORC § 5747.025` (H.B. 96) | Lowers personal exemption MAGI cutoff from `< $750,000` to `< $500,000` for TY2026+ |
| 2026 Primary | `oh-leg.orc-5747-05.2026` | `ORC § 5747.05` (H.B. 96) | Lowers joint filing credit MAGI cutoff from `< $750,000` to `< $500,000` for TY2026+ |
| 2026 Primary | `oh-leg.orc-5747-022.2026` | `ORC § 5747.022` | `$20` personal exemption credit (`oh.magi.l5 < $30,000`) |
| 2026 Primary | `oh-leg.orc-5747-055.2026` | `ORC § 5747.055` | Retirement income credit (`$0`–`$200`) and `$50` senior citizen credit (`oh.magi.l5 < $100,000`) |
| 2026 Primary | `oh-leg.orc-5747-71.2026` | `ORC § 5747.71` | `30%` nonrefundable Ohio EIC (no 50% cap; capped only by remaining tax liability via `ORC § 5747.98`) |
| 2026 Primary | `oh-leg.hb96-analysis.2026` | LSC Final Bill Analysis of Am. Sub. H.B. 96 (136th GA, pp. 446, 456–463) | Confirms TY2026 nonbusiness rate (`$332 + 2.75%`), suspension of exemption inflation indexing in TY2025–TY2026 (`Section 757.120(A)` keeping `$2,400 / $2,150 / $1,900`), `$500,000` MAGI cliff, `$300` educator deduction, `$750` pregnancy resource center deduction, Space Force deduction, and political contribution credit repeal |
| 2026 Primary | `oh-tax.wht-pct.2026` | 2026 Ohio Employer Withholding Percentage Method Tables (Eff. Aug. 1, 2026) | Confirms H.B. 96 rate reduction implementation for 2026 |
| 2026 Primary | `oh-tax.wht-opt.2026` | 2026 Ohio Employer Withholding Optional Computer Formula (Rev. 07/26) | Optional computer withholding formula reflecting 2026 H.B. 96 changes |
| Baseline Structural Reference | `oh-tax.it1040-booklet.2025` | 2025 Ohio IT 1040 / SD 100 Instruction Booklet | Baseline line layout, frozen TY2024–TY2026 exemption tier amounts (`$2,400 / $2,150 / $1,900` per H.B. 96 `§ 757.120(A)`), and credit computation order |
| Baseline Structural Reference | `oh-tax.it1040-bundle.2025` | 2025 Ohio Form IT 1040 and Schedules Bundle | Baseline form structure (`IT 1040`, Schedule of Adjustments, Schedule of Credits, `IT WH`) |
| Baseline Structural Reference | `oh-leg.orc-5747-01.2025` | `ORC § 5747.01` | Baseline statutory Ohio AGI additions and deductions |

## Scope

Covers **Tier 1** calculation of Ohio **Form IT 1040** for **full-year Ohio residents** for **tax year 2026**, using enacted H.B. 96 (136th GA) statutes, LSC Final Analysis, and 2026 OH-Tax withholding publications together with the 2025 IT 1040 structural baseline (the 2026 IT 1040 return bundle and instruction booklet have not yet been published by OH-Tax).

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh`, `qss` (grouped onto Single/HOH/QSS, MFJ, or MFS checkboxes on IT 1040 per `oh-tax.it1040-booklet.2025` p. 15).
  - Federal AGI (`us.f1040.l11b`, fallback `us.f1040.l11a`) plus Tier 1 Schedule of Adjustments: non-Ohio municipal bond interest (`oh.schadj.l1`), state/local tax refund subtraction (`oh.schadj.l15`), taxable Social Security subtraction (`oh.schadj.l16`), and exempt federal interest subtraction (`oh.schadj.l26`).
  - Ohio MAGI (`oh.magi.l3`) and tiered personal/dependent exemptions frozen for TY2025–TY2026 at `$2,400` / `$2,150` / `$1,900` (`H.B. 96 § 757.120(A)`), with the lowered `< $500,000` MAGI eligibility ceiling (`ORC § 5747.025`).
  - TY2026 nonbusiness income tax schedule: `$0` on OTI `<= $26,050` and `$332.00 + 2.75%` of excess over `$26,050` (`ORC § 5747.02(A)(3)(c)`).
  - Tier 1 nonrefundable Schedule of Credits (`oh.schcr`): Retirement Income Credit (`$0`–`$200`, `ORC § 5747.055`), `$50` Senior Citizen Credit (born `<= 1961-12-31`, `oh.magi.l5 < $100,000`), `$20` Exemption Credit (`oh.magi.l5 < $30,000`, `ORC § 5747.022`), Joint Filing Credit (`20%/15%/10%/5%` by `oh.magi.l5`, capped at `$650`, when `oh.magi.l3 < $500,000` per `ORC § 5747.05(E)(1)–(2)`), and `30%` Ohio EIC (`ORC § 5747.71`).
  - Ohio state withholding (`IT WH` / `oh.it1040.l14`) and estimated payments (`oh.it1040.l15`).
- **Out of scope (Tier 1 -> emits `Unsupported`):**
  - Nonresidents and part-year residents (`oh.residency != "full_year_resident"` -> `oh.nonresident`).
  - Business income deduction (`IT BUS`, `oh.schadj.l13`) and 3% business income tax (`oh.it1040.l6` / `l8b`) -> `oh.business_income`.
  - School District Income Tax (`SD 100`) and Ohio municipal income taxes (`RITA` / `CCA` / local withholding in `W-2 Box 18–20`) -> `oh.local_tax`.
  - Ohio Resident Credit (`IT RC`) for taxes paid to another state -> `oh.other_state_credit`.
  - Non-Tier-1 Schedule of Adjustments items (`H.B. 96` educator expense excess up to `$300`, pregnancy resource center deduction up to `$750`, Space Force military subtraction, 529/ABLE, lump-sum retirement credits, adoption/other Schedule of Credits) -> `oh.unsupported.*` / `oh.schedule_adjustments_2026` / `oh.lump_sum_credit`.
  - Final TY2026 IT 1040 form line renumbering or booklet changes -> guarded for unmodeled forms (`oh.pdf_2026_unavailable` noted as open question; Schedule adjustments beyond Tier 1 emit `Unsupported`).

## Inputs

| Input Node | Type | Description | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `oh-tax.it1040-booklet.2025` p. 15 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`us.f1040.l11b` if present, else `us.f1040.l11a`) | `oh-tax.it1040-booklet.2025` p. 16 |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (triggers `oh.non_ohio_muni_interest` check if `> 0`) | `oh-tax.it1040-booklet.2025` p. 19 |
| `us.f1040.l4b`, `us.f1040.l5b` | Money | Taxable IRA distributions and pensions/annuities included in FAGI | `oh-tax.it1040-booklet.2025` p. 28 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits | `oh-tax.it1040-booklet.2025` p. 20 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | `oh-tax.it1040-booklet.2025` p. 30; `oh-leg.orc-5747-71.2026` |
| `us.sch1.l1` | Money | Taxable refunds, credits, or offsets of state and local income taxes | `oh-tax.it1040-booklet.2025` p. 20 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `oh-tax.it1040-booklet.2025` p. 22 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (age 65+ as of Dec. 31, 2026: `dob <= 1961-12-31` for Senior Citizen Credit) | `oh-tax.it1040-booklet.2025` p. 28; +1 yr for TY2026 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Whether taxpayer can be claimed as a dependent by another taxpayer | `oh-tax.it1040-booklet.2025` pp. 16–17 |
| `us.spouse.can_be_claimed_as_dependent` | Bool | Whether spouse (if MFJ) can be claimed as a dependent | `oh-tax.it1040-booklet.2025` pp. 16–17 |
| `us.dependents.count` / `oh.dependents.count` | Integer | Number of qualifying dependents claimed | `oh-tax.it1040-booklet.2025` pp. 16–17 |
| `us.w2.*.box15`..`box17`, `us.1099-*.state` | Money / Text | Ohio state wages & income tax withheld (`"OH"`) | `oh-tax.it1040-booklet.2025` p. 17 |
| `us.w2.*.box18`..`box20` | Money / Text | Local / municipal / school district wages and tax withheld | `oh-tax.it1040-booklet.2025` pp. 47–48, 57 |
| `oh.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `oh-tax.it1040-booklet.2025` pp. 13, 16 |
| `oh.estimated_payments` | Money (opt., default `$0`) | 2026 Ohio estimated tax payments, extension payments, and 2025 credit carryforward | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.other_state_credit_claimed` | Bool (opt., default `false`) | Whether claiming Ohio Resident Credit (`IT RC`) | `oh-tax.it1040-booklet.2025` p. 33 |
| `oh.local_tax_applicable` | Bool (opt., default `false`) | Whether subject to Ohio School District (`SD 100`) or municipal (`RITA`/`CCA`) tax | `oh-tax.it1040-booklet.2025` pp. 16, 56–57 |
| `oh.non_ohio_muni_interest` | Money (opt.) | Non-Ohio state/local municipal bond interest included in `us.f1040.l2a` | `oh-tax.it1040-booklet.2025` p. 19 |
| `oh.taxpayer.qualifying_income` / `oh.spouse.qualifying_income` | Money (opt.) | Explicit per-spouse Ohio qualifying income override for Joint Filing Credit | `oh-tax.it1040-booklet.2025` p. 29 |
| `oh.lump_sum_retirement_previously_claimed` | Bool (opt.) | Whether lump-sum retirement credit was claimed in a prior year | `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.lump_sum_distribution_previously_claimed` | Bool (opt.) | Whether lump-sum distribution credit was claimed in a prior year | `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.unsupported.*` | Any | Escape-hatch marker for out-of-scope Ohio items (e.g., H.B. 96 educator `$300` excess, pregnancy center deduction, Space Force) | Engine boundary convention |

## Lines

### Schedule of Adjustments & Ohio MAGI (Baseline IT 1040 Layout)

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.schadj.l1` | Non-Ohio state/local interest & dividends | `oh.non_ohio_muni_interest` if present; `$0` if `us.f1040.l2a == 0` (`Unsupported` if `us.f1040.l2a > 0` without input) | whole dollars | `oh-tax.it1040-booklet.2025` p. 19; `ORC § 5747.01(A)(1)` |
| `oh.schadj.l12` | Total additions | `oh.schadj.l1` (plus any supported Tier 1 additions; non-Tier-1 additions emit `Unsupported`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 16 |
| `oh.schadj.l13` | Business income deduction | `$0` in Tier 1 (`Unsupported` `oh.business_income` if any non-zero business income / `IT BUS`) | whole dollars | `oh-tax.it1040-booklet.2025` pp. 20, 26–27 |
| `oh.schadj.l15` | State & local income tax refunds | `us.sch1.l1` | whole dollars | `oh-tax.it1040-booklet.2025` p. 20; `ORC § 5747.01(A)(11)(a)` |
| `oh.schadj.l16` | Taxable Social Security benefits | `us.f1040.l6b` | whole dollars | `oh-tax.it1040-booklet.2025` p. 20; `ORC § 5747.01(A)(5)` |
| `oh.schadj.l26` | Exempt federal interest & dividends | `sum(us.1099-int.*.box3)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 22; `ORC § 5747.01(A)(3)` |
| `oh.schadj.l47` | Total deductions | `l13 + l15 + l16 + l26` (capped at `0` minimum; non-Tier-1 deductions emit `Unsupported`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 16 |
| `oh.magi.l3` | Ohio Modified Adjusted Gross Income (MAGI) | `oh.it1040.l3 + oh.schadj.l13` (in Tier 1 with `l13 == 0`, equals `oh.it1040.l3`) | whole dollars | `oh-leg.orc-5747-025.2026`; `oh-leg.orc-5747-05.2026` |
| `oh.magi.l5` | MAGI less exemptions | `max(0, oh.magi.l3 - oh.it1040.l4)` | whole dollars | `oh-leg.orc-5747-022.2026`; `oh-leg.orc-5747-055.2026` |

### Ohio Form IT 1040 Main Return

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.it1040.l1` | Federal adjusted gross income | `us.f1040.l11b` (fallback `us.f1040.l11a`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 16 |
| `oh.it1040.l2a` | Additions | `oh.schadj.l12` | whole dollars | `oh-tax.it1040-booklet.2025` p. 16 |
| `oh.it1040.l2b` | Deductions | `oh.schadj.l47` | whole dollars | `oh-tax.it1040-booklet.2025` p. 16 |
| `oh.it1040.l3` | Ohio adjusted gross income (OAGI) | `l1 + l2a - l2b` (signed per IT 1040 line 3 before exemption step; `l5` floors at `0`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 16; `oh-tax.it1040-bundle.2025` p. 1 |
| `oh.it1040.l4_count` | Number of personal & dependent exemptions | `(0 if taxpayer claimed as dep else 1) + (0 if !mfj or spouse claimed as dep else 1) + dependents_count` | integer | `oh-tax.it1040-booklet.2025` pp. 16–17; `oh-leg.orc-5747-025.2026` |
| `oh.it1040.l4` | Exemption amount | If `oh.magi.l3 >= $500,000`: `$0`. Else `l4_count * per_exemption(oh.magi.l3)` where `per_exemption` is `$2,400` (`<= $40,000`), `$2,150` (`$40,001`–`$80,000`), `$1,900` (`$80,001`–`$499,999`) | whole dollars | `oh-leg.hb96-analysis.2026` p. 457 (`Section 757.120(A)` indexing suspension); `oh-leg.orc-5747-025.2026` (`< $500,000` cliff) |
| `oh.it1040.l5` | Ohio income tax base | `max(0, l3 - l4)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l6` | Taxable business income | `$0` in Tier 1 (`Unsupported` if `> $0`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l7` | Taxable nonbusiness income | `max(0, l5 - l6)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l8a` | Nonbusiness income tax liability | If `l7 <= $26,050`: `$0`; else `round_dollars($332.00 + (l7 - $26,050) * 2.75%)` | whole dollars | `oh-leg.orc-5747-02.2026` `(A)(3)(c)`; `oh-leg.hb96-analysis.2026` p. 456 |
| `oh.it1040.l8b` | Business income tax liability | `$0` in Tier 1 | whole dollars | `oh-leg.orc-5747-02.2026` `(A)(4)` |
| `oh.it1040.l8c` | Income tax liability before credits | `l8a + l8b` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l9` | Ohio nonrefundable credits | `oh.schcr.l40` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l10` | Tax liability after nonrefundable credits | `max(0, l8c - l9)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l13` | Total Ohio tax liability | `l10` (assuming `$0` interest penalty `l11` and `$0` unpaid use tax `l12`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l14` | Ohio income tax withheld | `sum(W-2 Box 17 + 1099 OH withholding)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l15` | Estimated & extension payments | `oh.estimated_payments` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l17` | Total Ohio tax payments | `l14 + l15` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l20` | Tax due | `max(0, l13 - l17)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l23` | Overpayment | `max(0, l17 - l13)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |
| `oh.it1040.l26` | Refund | `l23` (assuming `$0` donations / carryforward) | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |

### Ohio Schedule of Credits (`oh.schcr`)

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `oh.schcr.l1` | Tax liability before credits | `oh.it1040.l8c` | whole dollars | `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.schcr.l2` | Retirement income credit | If `oh.magi.l5 >= $100,000`: `$0`. Else tier by `qualifying_ret = us.f1040.l4b + us.f1040.l5b`: `<= $500 -> $0`; `$501–$1,500 -> $25`; `$1,501–$3,000 -> $50`; `$3,001–$5,000 -> $80`; `$5,001–$8,000 -> $130`; `> $8,000 -> $200` | whole dollars | `oh-leg.orc-5747-055.2026`; `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.schcr.l4` | Senior citizen credit | `$50` if `oh.magi.l5 < $100,000` and taxpayer (or spouse if `mfj`) `dob <= 1961-12-31`; else `$0` | whole dollars | `oh-leg.orc-5747-055.2026`; `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.schcr.l9` | Exemption credit | If `oh.magi.l5 < $30,000`: `oh.it1040.l4_count * $20`; else `$0` | whole dollars | `oh-leg.orc-5747-022.2026`; `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.schcr.l10` | Subtotal credits (lines 2–9) | `l2 + l4 + l9` | whole dollars | `oh-tax.it1040-booklet.2025` p. 28 |
| `oh.schcr.l11` | Tax less credits | `max(0, l1 - l10)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 29 |
| `oh.schcr.l12` | Joint filing credit | If `!mfj` or `oh.magi.l3 >= $500,000` or each spouse's Ohio qualifying income `< $500`: `$0`. Else `min($650, round_dollars(l11 * pct))` where `pct` by **`oh.magi.l5` (MAGI less exemptions)** is `20%` (`<= $25,000`), `15%` (`$25,001–$50,000`), `10%` (`$50,001–$75,000`), `5%` (`> $75,000`) | whole dollars | `oh-leg.orc-5747-05.2026` `(E)(1)–(2)`; `oh-leg.hb96-analysis.2026` p. 457 |
| `oh.schcr.l13` | Earned income credit | `round_dollars(us.f1040.l27a * 30%)` (nonrefundable; capped only by remaining tax liability via `l40` / `oh.it1040.l10` per `ORC § 5747.71` as amended by 2019 H.B. 62) | whole dollars | `oh-leg.orc-5747-71.2026`; `oh-tax.it1040-booklet.2025` p. 30 |
| `oh.schcr.l36` | Total additional credits | `l12 + l13` (`0` for non-Tier-1 credits; political contribution credit repealed for TY2026+ per `H.B. 96`) | whole dollars | `oh-tax.it1040-booklet.2025` p. 33; `oh-leg.hb96-analysis.2026` p. 446 |
| `oh.schcr.l40` | Total nonrefundable credits | `min(l1, l10 + l36)` | whole dollars | `oh-tax.it1040-booklet.2025` p. 17 |

### Summary Contract

| Line ID | Description | Formula | Source |
|---|---|---|---|
| `oh.summary.agi` | Ohio adjusted gross income | `oh.it1040.l3` | `oh.it1040.l3` |
| `oh.summary.total_tax` | Total Ohio individual income tax | `oh.it1040.l13` | `oh.it1040.l13` |
| `oh.summary.refund_or_owed` | Ohio refund (`+`) or amount owed (`-`) | `oh.it1040.l17 - oh.it1040.l13` | `oh.it1040.l23` / `l20` |

## Conditions and edge cases

- **`oh.nonresident`:** Emit `Diagnostic::unsupported` when `oh.residency != "full_year_resident"`.
- **`oh.business_income`:** Emit `Diagnostic::unsupported` if business income (`IT BUS`) is non-zero.
- **`oh.local_tax`:** Emit `Diagnostic::unsupported` if `oh.local_tax_applicable = true` or `us.w2.*.box18`..`box20` has Ohio local/school district wages or tax (`SD 100` / municipal income taxes).
- **`oh.other_state_credit`:** Emit `Diagnostic::unsupported` if `oh.other_state_credit_claimed = true`.
- **`oh.muni_interest`:** If `us.f1040.l2a > 0` and `oh.non_ohio_muni_interest` is omitted, emit `Diagnostic::unsupported` (`oh.muni_interest`).
- **`oh.lump_sum_credit`:** If claiming lump-sum retirement or distribution credits, emit `Diagnostic::unsupported`.
- **`oh.unsupported.*`:** Escape hatch for new TY2026 H.B. 96 deductions not yet in Tier 1 (educator expenses excess up to `$300`, pregnancy resource center deduction up to `$750`, U.S. Space Force pay subtraction) or other Schedule of Adjustments/Credits lines.
- **No TY2026 IT 1040 PDF yet (`oh.pdf_2026_unavailable`):** All statutory tax rates, exemption freeze (`Section 757.120(A)`), and `$500,000` MAGI cutoffs are enacted and verified from `ORC` / `H.B. 96` LSC analysis and 2026 OH-Tax withholding tables; final line numbering of new Schedule of Adjustments deductions awaits OH-Tax release of the TY2026 IT 1040 Booklet.
- **P.L. 119-21 Federal Deductions:** Because Ohio starts from federal AGI (`us.f1040.l11b`), federal below-the-line deductions on Schedule 1-A (`us.sch1a.l13` tips, `l21` overtime, `l30` vehicle loan interest, `l37` senior deduction) and `us.f1040.charity_non_itemizer` (`IRC § 170(p)`) do NOT reduce FAGI and are not subtracted on Ohio IT 1040 (`ORC § 5747.01` does not add Schedule 1-A subtractions).

## Worked examples (verified with Python `Decimal`, `ROUND_HALF_UP`)

1. **Single filer, wages `$65,000`, OH withholding `$1,500`:**
   - `oh.it1040.l1` = `oh.it1040.l3` = `oh.magi.l3` = `$65,000` (tier `$40,001`–`$80,000` -> `$2,150` personal exemption).
   - `oh.it1040.l5` = `oh.it1040.l7` = `$65,000 - $2,150` = `$62,850`.
   - `oh.it1040.l8a` = `round($332.00 + ($62,850 - $26,050) * 2.75%)` = `round($332 + $1,012.00)` = **`$1,344`**.
   - `oh.summary.total_tax` = `$1,344`; `oh.summary.refund_or_owed` = `+$156`.

2. **MFJ, each spouse earns `$60,000` W-2 wages (total `$120,000`), 2 dependents, OH withholding `$2,800`:**
   - `oh.magi.l3` = `$120,000` (`$80,001`–`$499,999` tier -> `$1,900` per exemption); `l4_count` = `4`; `oh.it1040.l4` = `$7,600`.
   - `oh.it1040.l7` = `$120,000 - $7,600` = `$112,400`.
   - `oh.it1040.l8a` = `round($332.00 + ($112,400 - $26,050) * 2.75%)` = `round($332 + $2,374.625)` = **`$2,707`**.
   - Joint Filing Credit (`oh.magi.l3` = `$120,000 > $75,000` and `< $500,000`, both spouses `>= $500`): `min($650, round($2,707 * 5%))` = **`$135`**.
   - `oh.it1040.l10` = `oh.summary.total_tax` = `$2,707 - $135` = **`$2,572`**; `oh.summary.refund_or_owed` = `+$228`.

3. **High-earner MFJ, each spouse earns `$260,000` wages (total `$520,000`), 2 dependents — tests new TY2026 `$500,000` MAGI cliff:**
   - Under TY2025 (`< $750,000`), this couple received exemptions and JFC; for TY2026 (`>= $500,000`), `oh.it1040.l4` = **`$0`** and `oh.schcr.l12` = **`$0`**.
   - `oh.it1040.l7` = `$520,000`.
   - `oh.it1040.l8a` = `oh.summary.total_tax` = `round($332.00 + ($520,000 - $26,050) * 2.75%)` = `round($332 + $13,583.625)` = **`$13,916`**.

4. **Senior Single (`dob = 1960-06-15`), W-2 wages `$31,000`, `$0` retirement distributions:**
   - `oh.magi.l3` = `$31,000` (`<= $40,000` -> `$2,400` exemption); `oh.magi.l5` = `oh.it1040.l7` = `$28,600` (`< $30,000` and `< $100,000`).
   - `oh.it1040.l8a` = `round($332.00 + ($28,600 - $26,050) * 2.75%)` = `round($332 + $70.125)` = **`$402`**.
   - Credits: `oh.schcr.l4` (Senior) = `$50`; `oh.schcr.l9` (Exemption) = `$20`; total = `$70`.
   - `oh.it1040.l10` = `oh.summary.total_tax` = `$402 - $70` = **`$332`**.

## Changes from prior year

1. **Flat 2.75% nonbusiness tax rate (`ORC § 5747.02(A)(3)(c)`):** Eliminates the `$100,000+` (`3.125%`) bracket; TY2026 has `$0` up to `$26,050` and `$332.00 + 2.75%` of excess over `$26,050`.
2. **Personal exemptions frozen at `$2,400 / $2,150 / $1,900` (`H.B. 96 § 757.120(A)`):** Inflation indexing explicitly suspended for TY2025 and TY2026.
3. **High-income MAGI cliff lowered (`$750,000 -> $500,000`):** Personal exemptions (`ORC § 5747.025`) and the Joint Filing Credit (`ORC § 5747.05(E)(2)`) are now eliminated when `oh.magi.l3 >= $500,000`.
4. **H.B. 96 targeted adjustments & repeal:** Ohio educator expense deduction raised `$250 -> $300`, pregnancy resource center deduction (`<= $750`) and Space Force pay deduction added (outside Tier 1), political contribution credit repealed (`H.B. 96`, LSC Analysis p. 446), and senior age 65+ cutoff shifts to `dob <= 1961-12-31`.

## Open questions

- **2026 IT 1040 & Schedule of Adjustments Booklet release:** Once OH-Tax publishes the TY2026 IT 1040 Booklet and Schedules Bundle, verify final line numbering on the Schedule of Adjustments (especially placement of the `$300` educator deduction, `$750` pregnancy resource center deduction, and removal of the political contribution credit line from Schedule of Credits).
- **`oh.magi.l3` boundary inclusivity:** Confirm whether `IT 1040 (2026)` instructions write `< $500,000` (`>= $500,000` is `$0`) matching `ORC §§ 5747.025` and `5747.05` ("less than five hundred thousand dollars").

## Verification Log

| Date | Check | Outcome |
|---|---|---|
| 2026-11-26 | `cargo xtask fetch-sources --update --filter oh-2026.toml` | 9 primary sources verified & SHA-256 pinned |
| 2026-11-26 | Python `Decimal` (`ROUND_HALF_UP`) example verification | All 4 TY2026 worked examples (`$1,344`, `$2,572`, `$13,916`, `$332`) verified |
| 2026-11-26 | Independent two-person review (`**verified**`) | Audited all 9 cached `oh-2026` sources (`ORC §§ 5747.02, 5747.025, 5747.05, 5747.022, 5747.055, 5747.71`, `hb96-analysis.2026` pp. 446, 456–459, `wht-pct/opt`) and 2025 IT 1040 baseline. Fixed 2 spec discrepancies: (1) `oh.schcr.l12` JFC rate tiers use `oh.magi.l5` (MAGI less exemptions) while `< $500,000` cutoff uses `oh.magi.l3` (`ORC § 5747.05(E)(1)–(2)`); (2) removed obsolete 50%-of-tax cap on `oh.schcr.l13` Ohio EIC (`ORC § 5747.71`, `it1040-booklet.2025` p. 30). Clarified signed `oh.it1040.l3`. Re-verified all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`). |

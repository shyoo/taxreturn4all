# Alabama Full-Year Resident Individual Income Tax (Form 40) — Tax Year 2026

**Status**: verified (independent review, 2026-11-26)

| Field | Value |
|---|---|
| Jurisdiction | `al` (State of Alabama) |
| Form | Alabama Form 40 (`al.f40`), Schedule RS (`al.schrs`), Schedule DS (`al.schds`) |
| Tax year | 2026 |
| Author | Wave 3A Sources & Specs Author, 2026-11-26 |
| Verifier | Independent Wave 3A Specs Verifier, 2026-11-26 |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `aldor.f40es.2026` | 2026 Alabama Form 40ES Booklet — Individual Estimated Tax | Confirms TY2026 `2% / 4% / 5%` progressive tax brackets (`$500/$3,000` Single/MFS/HOF; `$1,000/$6,000` MFJ) |
| 2026 Primary | `aldor.filing_info.2026` | ALDOR Individual Income Tax: General Information for Individuals | Confirms graduated `2% / 4% / 5%` rates and statutory personal exemptions (`$1,500` Single/MFS; `$3,000` MFJ/HOF) |
| 2026 Primary | `aldor.obbba.2026` | ALDOR — The One, Big, Beautiful Bill Act (P.L. 119-21) Facts and Impact | Guidance on Alabama conformity vs decoupling from P.L. 119-21 |
| 2026 Primary | `aldor.obbba_exec.2026` | ALDOR OBBBA Executive Summary (Oct. 31, 2025; Updated 11/10/2025) | Confirms Alabama is **not tied** to IRC `§§ 224` (tips), `225` (overtime), `151(d)(5)/63(f)` (senior deduction), or `170(p)` (non-itemizer charity), and **is tied** to `§ 163(h)` car loan interest via `§ 40-18-15(a)(2)` Schedule A |
| 2026 Primary | `aldor.overtime_act2026_604.2026` | ALDOR — Overtime Premium Deduction (Act 2026-604) | TY2026–TY2028 deduction equal to `min(actual_overtime_premium, $1,000)` per taxpayer regardless of itemizing (W-2 Box 12 Code `TT`) |
| 2026 Primary | `aldor.portable_benefit.2026` | ALDOR — Portable Benefit Accounts (Act 2025-119) | Effective tax years beginning after Dec. 31, 2025; independent contractor portable benefit account contribution deduction |
| 2026 Primary | `aldor.withholding.2026` | ALDOR — Income Tax Withholding | Official ALDOR withholding overview |
| Baseline Structural Reference | `aldor.f40.2025`, `aldor.f40bk.2025`, `aldor.f40taxtable.2025`, `aldor.fedinctaxded.2025`, `aldor.schrs.2025`, `aldor.stdded40.2025`, `aldor.schdshof.2025`, `aldor.schcr.2025`, `aldor.schw2.2025` | 2025 Form 40, Booklet, Tax Table, Standard Deduction Chart, and Schedules | Baseline Form 40 line layout, `$100`-band tax table `< $100,000`, sliding-scale standard deduction, dependent tiers, and Federal Income Tax Deduction Worksheet pending `2026 Form 40` PDF release |

## Scope

Covers **Tier 1** calculation of Alabama **Form 40** for **full-year Alabama residents** for **tax year 2026**. Alabama computes Form 40 Line 10 (Alabama AGI) from the ground up rather than starting from Federal AGI.

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh` (Head of Family), with federal `qss` mapped to `single` (`aldor.f40bk.2025` p. 6; `aldor.filing_info.2026`).
  - Ground-up Alabama gross income (`al.f40.part1.l1`..`l8` and `al.f40.l5b`..`l8`): W-2 Alabama wages (`l5b`), taxable interest/dividends (`l6`, excluding U.S. obligations `1099-INT Box 3` and Alabama municipal interest `al.schb.non_al_muni_interest`), Schedule C/D/E/F, alimony received, and `Schedule RS` retirement exemptions (`100%` Social Security, defined-benefit pensions, military retirement, plus **`$6,000`** per-taxpayer age 65+ DC retirement exclusion for `dob <= 1961-12-31`).
  - Part II adjustments (`al.f40.part2.l16` -> `al.f40.l9`): IRA, Keogh/SEP, early withdrawal penalty, alimony paid, SE health insurance, HSA, and Alabama CollegeCounts 529 (`$5,000` / `$10,000` MFJ).
  - Sliding-scale Optional Standard Deduction (`al.f40.l11`: `$3,000–$2,500` Single, `$8,500–$5,000` MFJ, `$4,250–$2,500` MFS, `$5,200–$2,500` HOF; non-indexed under `Code of Ala. § 40-18-15`).
  - Federal Income Tax Deduction (`al.f40.l12`): `max(0, us.f1040.l22 + us.f8960.l17 - refundable_credits)` (`aldor.fedinctaxded.2025`).
  - Personal Exemption (`al.f40.l13`: `$1,500` Single/MFS; `$3,000` MFJ/HOF) and Dependent Exemption (`al.f40.l14`: `$1,000` if AL AGI `<= $50,000`; `$500` if `$50,000 < AL AGI <= $100,000`; `$300` if `AL AGI > $100,000`).
  - Statutory `2% / 4% / 5%` progressive tax (`al.f40.l17` on taxable income `al.f40.l16`: Form 40 Tax Table `$100`-band midpoint `< $100,000` with `$0–$49 -> $0` and `$50–$99 -> $1`; `$4,958`/`$4,918 + 5%` over `$100,000` per `aldor.f40es.2026` & `aldor.f40taxtable.2025`).
  - Alabama W-2/1099 withholding (`al.f40.l5a` -> `al.f40.l22`) and estimated payments (`al.f40.l23`).
- **OBBBA (P.L. 119-21) Conformity & Non-Conformity:**
  - Alabama is **NOT tied** to IRC `§ 224` (qualified tips), IRC `§ 225` (qualified overtime), IRC `§§ 151(d)(5)/63(f)` (enhanced `$6,000` senior deduction), or IRC `§ 170(p)` (non-itemizer charitable deduction) (`aldor.obbba_exec.2026` pp. 6–8, 11, 19). Because Alabama computes income from the ground up, these federal Schedule 1-A / non-itemizer deductions do not leak into `al.f40.l10`.
  - Alabama **IS tied** to IRC `§ 163(h)` car loan interest under `Code of Ala. § 40-18-15(a)(2)`, which is exclusively an **itemized deduction** (`al.itemizes_deductions == true` -> already `Unsupported`).
- **Out of scope / guarded pending `2026 Form 40` release (`Unsupported`):**
  - Nonresidents and part-year residents (`al.residency != "full_year_resident"` -> `al.residency` / `Form 40NR`).
  - Alabama Schedule A itemized deductions (`al.itemizes_deductions == true`, incl. `§ 163(h)` car loan interest and `§ 164(b)(6)` SALT).
  - Schedule CR other-state credit (`al.other_state_credit_claimed`), local occupational/municipal taxes (`al.local_tax_applicable`), and MFS filing a joint federal return (`al.mfs_joint_federal_return`).
  - **NEW TY2026 Act 2026-604 Overtime Premium Deduction (`al.overtime_deduction_2026`):** For TY2026–TY2028, taxpayers deduct `min(overtime_premium, $1,000)` per taxpayer regardless of itemizing, documented on W-2 Box 12 Code `TT` (`aldor.overtime_act2026_604.2026`). Until `2026 Form 40` assigns the exact deduction line and worksheet, emit `Diagnostic::unsupported` (`al.overtime_deduction_2026`) whenever `us.documents.w2_qualified_overtime > $0`, `us.sch1a.l21 > $0`, `us.overtime.* > $0`, or `al.overtime_premium > $0`.
  - **NEW TY2026 Act 2025-119 Portable Benefit Account Deduction (`al.portable_benefit_deduction_2026`):** Emit `Diagnostic::unsupported` if `al.portable_benefit_contributions > $0` pending `2026 Form 40` Part II line assignment.
  - Any fact matching `al.unsupported.*`.

## Inputs

| Fact / Line ID | Type | Meaning / Allowed Values | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (`qss` uses `single` rate/exemption/std-ded) | `aldor.filing_info.2026`; `aldor.f40bk.2025` p. 6 |
| `al.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `aldor.f40bk.2025` p. 5 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates for Schedule RS `$6,000` age 65+ DC exclusion (`dob <= 1961-12-31` for TY2026) | `aldor.schrs.2025`; `Code of Ala. § 40-18-19(a)(13)` |
| `us.dependents.count` | Integer | Qualifying dependents for Form 40 Line 14 | `aldor.f40bk.2025` p. 10 |
| `us.w2.*.box16` / `box17` / `box12{a..d}` | Money / Code | AL wages (`Box 15 == "AL"`), AL withholding, and Box 12 Code `TT` (`us.documents.w2_qualified_overtime`) | `aldor.overtime_act2026_604.2026`; `aldor.schw2.2025` |
| `us.1099-int.*`, `us.1099-div.*`, `us.1099-r.*` | Records | Interest (excl. Box 3 U.S. obs), dividends, Schedule RS retirement/DB/IRA/military distributions | `aldor.f40bk.2025` pp. 13–16 |
| `al.schb.non_al_muni_interest` | Money | Non-Alabama municipal bond interest (taxable) | `aldor.f40bk.2025` p. 20 |
| `al.part2.l8.college_counts_529` | Money | Alabama CollegeCounts 529 contribution (`$5,000` / `$10,000` MFJ) | `aldor.f40bk.2025` p. 22 |
| `al.estimated_payments`, `al.f40.l33.apply_to_estimated_tax` | Money | TY2026 estimated payments and overpayment applied to 2027 | `aldor.f40es.2026`; `aldor.f40.2025` |
| `al.itemizes_deductions`, `al.other_state_credit_claimed`, `al.local_tax_applicable`, `al.mfs_joint_federal_return` | Bool | Explicit Tier 1 `Unsupported` scope gates | `aldor.obbba_exec.2026`; `aldor.f40bk.2025` |
| `al.overtime_premium`, `al.portable_benefit_contributions`, `al.unsupported.*` | Money / Any | Explicit TY2026 Act 2026-604 / Act 2025-119 / escape-hatch `Unsupported` boundary triggers | `aldor.overtime_act2026_604.2026`; `aldor.portable_benefit.2026` |

## Lines & Parameter Rules

All dollar amounts round to the nearest whole dollar (`ROUND_HALF_UP`).

| Line ID | Label | Formula / TY2026 Rule | Rounding | Citation |
|---|---|---|---|---|
| `al.f40.l5a` | AL Income Tax Withheld | `round_dollars(sum_state_w2_withholding("AL") + sum_state_1099_withholding("AL"))` | dollars | `aldor.f40.2025` Line 5a; `aldor.schw2.2025` |
| `al.f40.l5b`..`l8` | AL Income Components & Total Income | Ground-up AL wages (`l5b`) + taxable int/div (`l6`, excl. U.S. obs & AL muni) + Sch C/D/E/F & Sch RS (`l7`, 100% SS/DB/military exempt; `$6,000` per spouse age 65+ DC exclusion for `dob <= 1961-12-31`); `l8 = l5b + l6 + l7` | dollars | `aldor.f40.2025` Lines 5b–8; `aldor.schrs.2025` |
| `al.f40.l9` (`al.f40.part2.l16`) | Total Adjustments to Income | IRA + Keogh/SEP + penalty + alimony paid + SE health + HSA + `min(college_counts_529, $5,000/$10,000)` | dollars | `aldor.f40.2025` Line 9 & Part II |
| `al.f40.l10` | Alabama Adjusted Gross Income (AL AGI) | `l8 - l9` (floored at `0` for deductions/exemptions) | dollars | `aldor.f40.2025` Line 10 |
| `al.f40.l11` | Optional Standard Deduction | Sliding-scale chart by AL AGI (`$3,000–$2,500` Single/QSS; `$8,500–$5,000` MFJ; `$4,250–$2,500` MFS; `$5,200–$2,500` HOF) | dollars | `aldor.stdded40.2025`; `Code of Ala. § 40-18-15` |
| `al.f40.l12` | Federal Income Tax Deduction | `max(0, us.f1040.l22 + us.f8960.l17 - refundable_credits)` | dollars | `aldor.fedinctaxded.2025` |
| `al.f40.l13` | Personal Exemption | `$1,500` (Single/MFS/QSS) or `$3,000` (MFJ/HOF) | dollars | `aldor.filing_info.2026` |
| `al.f40.l14` | Dependent Exemption | `us.dependents.count * ($1,000` if `l10 <= $50,000`; `$500` if `$50,000 < l10 <= $100,000`; `$300` if `l10 > $100,000)` | dollars | `aldor.f40bk.2025` p. 10 |
| `al.f40.l15` | Total Deductions | `l11 + l12 + l13 + l14` | dollars | `aldor.f40.2025` Line 15 |
| `al.f40.l16` | Alabama Taxable Income | `max(0, l10 - l15)` | dollars | `aldor.f40.2025` Line 16 |
| `al.f40.l17` | Income Tax Due | If `l16 < $100,000`: `$0–$49 -> $0`, `$50–$99 -> $1`, else evaluate `2%/4%/5%` brackets (`$500/$3,000` Single/MFS/HOF; `$1,000/$6,000` MFJ) at `$100`-band midpoint (`floor(l16/100)*100 + 50`) and round (`ROUND_HALF_UP`). If `l16 >= $100,000`: `$4,958` (`$4,918` MFJ) `+ round_dollars(5% * (l16 - $100,000))` | dollars | `aldor.f40es.2026`; `aldor.filing_info.2026`; `aldor.f40taxtable.2025` |
| `al.f40.l18`..`l35` | Net Tax Due, Payments & Refund/Owe | `l18 = l17` (Sch CR/OC `$0` in Tier 1); `l21 = l18` (`l19..l20b = $0`); `l22 = l5a`; `l23 = al.estimated_payments`; `l27 = l22 + l23`; `l30 = max(0, l21 - l29)`; `l32 = max(0, l29 - l21)` | dollars | `aldor.f40.2025` Lines 18–35 |
| `al.summary.{agi,total_tax,refund_or_owed}` | Summary outputs | `agi = l10`, `total_tax = l21`, `refund_or_owed = l29 - l21` | dollars | `StateSummaryConfig` |

## TY2026 vs TY2025 Changes

| Parameter / Rule | TY2025 | TY2026 | Source |
|---|---|---|---|
| Rate brackets (`2% / 4% / 5%`) | `$500 / $3,000` (`$1,000 / $6,000` MFJ) | Unchanged (`2% / 4% / 5%`) | `aldor.f40es.2026`; `aldor.filing_info.2026` |
| Standard Deduction & Exemptions | Sliding `$3,000–$2,500` / `$8,500–$5,000`; `$1,500/$3,000` | Unchanged (statutory, not CPI-indexed) | `aldor.filing_info.2026` |
| Schedule RS `$6,000` Age 65+ DC cutoff | `dob <= 1960-12-31` | `dob <= 1961-12-31` (+1 year) | `Code of Ala. § 40-18-19(a)(13)` |
| Overtime Exemption / Deduction | Act 2024-437 expired June 30, 2025 | **Act 2026-604:** up to `$1,000`/taxpayer overtime premium deduction (Code `TT`) — guarded `Unsupported` pending 2026 Form 40 | `aldor.overtime_act2026_604.2026` |
| Portable Benefit Accounts | Not effective | **Act 2025-119:** effective after Dec. 31, 2025 — guarded `Unsupported` | `aldor.portable_benefit.2026` |
| OBBBA (`P.L. 119-21`) | Effective mostly 2025/2026 | Not tied to `§§ 224, 225, 151(d)(5), 170(p)`; tied to `§ 163(h)` on Schedule A (out of Tier 1 scope) | `aldor.obbba.2026`; `aldor.obbba_exec.2026` |

## Statutory Cliff Notes (`known_cliffs.toml`)

- **Dependent exemption steps (`al.f40.l14`):** Statutory step-down at AL AGI `= $50,000` (`$1,000 -> $500` per dependent) and `= $100,000` (`$500 -> $300` per dependent).
- **Sliding-scale standard deduction (`al.f40.l11`):** `$500` AGI step-downs between `$26,000` and `$35,500` (`$175` step-downs for MFJ).

## Worked Examples (Verified in Python `Decimal`, `ROUND_HALF_UP`)

| Scenario | Inputs | Computed Outputs |
|---|---|---|
| Single Resident (`al-single-w2`) | `single`, W-2 AL `$42,000`, fed tax paid `$3,000`, AL WH `$1,800` | `l10 = $42,000`, `l11 = $2,500`, `l12 = $3,000`, `l13 = $1,500`, `l14 = $0`, `l15 = $7,000`, `l16 = $35,000`, midpoint `$35,050`, `l17 = $1,713`, `refund_or_owed = $87` |
| MFJ + 2 Dependents + Age 65 DC (`al-mfj-senior-deps`) | `mfj`, TP `dob = 1961-10-01`, W-2 AL `$30,000`, taxable SS `$24,000` (exempt), 1099-R DC `$8,000` (`$6,000` excl -> `$2,000` taxable), 2 deps, fed tax `$2,000` | `l10 = $32,000`, `l11 = $6,225` (`$32,000–$32,499` tier), `l12 = $2,000`, `l13 = $3,000`, `l14 = $2,000` (`2 × $1,000`), `l15 = $13,225`, `l16 = $18,775`, midpoint `$18,750`, `l17 = $858` |
| High Earner Single (`al-single-over-100k`) | `single`, W-2 AL `$125,000`, fed tax `$18,000` | `l10 = $125,000`, `l11 = $2,500`, `l12 = $18,000`, `l13 = $1,500`, `l15 = $22,000`, `l16 = $103,000`, `l17 = $4,958 + 5% × $3,000 = $5,108` |
| TY2026 Overtime Boundary (`al-overtime-unsupported`) | `single`, W-2 AL `$50,000`, Box 12 Code `TT` (`us.documents.w2_qualified_overtime = $800`) | Emits `Diagnostic::unsupported` (`al.overtime_deduction_2026`) |

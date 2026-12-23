# Mississippi Resident Individual Income Tax (Form 80-105) — TY2026

| | |
|---|---|
| Form | `ms.f80105` (`f80105`, supported by `f80107` Income/Withholding Schedule and `f80108` Adjustments & Contributions) |
| Sources | **2026 Primary:** `ms-leg.hb1.2025` (Build Up Mississippi Act, `Miss. Code Ann. § 27-7-5(1)(b)(ii)(3)`), `ms-dor.pub89-700.2026` (`Pub. 89-700-25-1`, rev. 07/25, updated Jan. 13, 2026)<br>**Baseline Structural Reference (pending 2026 Form 80-105 / 80-100 release):** `ms-dor.f80-100.2025`, `ms-dor.f80-105.2025`, `ms-dor.f80-107.2025`, `ms-dor.f80-108.2025`, `ms-leg.hb531.2022` |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Tier 1 full-year resident monetary core: Mississippi bottom-up income & adjustments (`Form 80-105` lines 38–66, including U.S. government interest exemption and 100% exemption of Social Security and qualified retirement income), Mississippi standard deduction (**`$2,300` / `$3,400` / `$4,600`**), filing status + dependent/age-65+/blind exemptions (**`$6,000` / `$8,000` / `$12,000` + `$1,500` each**), **TY2026 step tax rate (`0%` on first `$10,000`, `4.0%` on excess)** (`HB 1` § 1, `Pub. 89-700-25-1` p. 1), Mississippi withholding (`Form 80-107`), and `ms.summary.*`. Explicit `Unsupported` boundaries: MS itemized deductions (`ms.itemized_deductions` on `Form 80-108` Part I, guarded pending 2026 `Form 80-100`/`80-108` SALT-cap guidance), part-year/nonresident (`Form 80-205`), credit for tax paid to another state (`Form 80-160`), dual-earner combined-return Column A/B optimization, Schedule C/E/F state-vs-federal differences (`Schedule N`), catastrophe/MPACT/MACS/FTHB accounts, gaming withholding (`Miss. Code Ann. § 27-7-901`), and `Form 80-401` tax credit codes. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ms.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview` |
| `ms.estimated_payments` | Money | 2026 MS estimated tax, extension payments (`Form 80-106`), and prior-year credit | `ms-dor.f80-105.2025` Line 25 baseline |
| `ms.other_state_credit_claimed` | Bool | Claiming credit for income tax paid to another state (`Form 80-160`) | `ms-dor.f80-105.2025` Line 18 baseline |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (mapped to MS Single, Married, Head of Family) | `ms-dor.pub89-700.2026` p. 1; `ms-dor.f80-105.2025` |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65+ on Dec. 31, 2026 (`dob <= 1962-01-01`) | `ms-dor.f80-100.2025` p. 6 baseline |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Whether taxpayer/spouse is blind | `ms-dor.f80-100.2025` p. 6 baseline |
| `us.dependents.count` | Integer | Qualifying dependents claimed (`$1,500` each) | `ms-dor.pub89-700.2026` p. 1; `ms-dor.f80-105.2025` |
| `us.w2.*.box1` | Money | Wages, salaries, tips, etc. | `ms-dor.f80-105.2025` Line 38 baseline |
| `us.w2.*.box15`, `.box17` | Text / Money | State postal code (`"MS"`) and MS income tax withheld | `ms-dor.f80-107.2025` baseline |
| `us.1099-int.*.box1`, `.box3` | Money | Taxable interest (`box1` + `box3`) and exempt U.S. government obligations interest (`box3`) | `ms-dor.f80-108.2025` Part II baseline |
| `us.1099-div.*.box1a` | Money | Ordinary dividend income (minus `ms.nontaxable_dividends` for U.S. obligation dividends) | `ms-dor.f80-108.2025` Part II baseline |
| `us.f1040.l7a` | Money | Capital gain or (loss) (no preferential CG rate; federal `$3,000`/`$1,500` loss cap) | `ms-dor.f80-105.2025` Line 40 baseline |
| `us.1099-r.*.box2a`, `.box7` | Money / Text | Pension/annuity taxable amount and code (`Code 7` normal retirement exempt; `Code 1` early taxable) | `ms-dor.f80-105.2025` Line 46; `80-100` (2025) p. 11 |
| `us.f1040.l6b` | Money | Federal taxable Social Security benefits (100% exempt in MS) | `ms-dor.f80-100.2025` p. 11 baseline |
| `us.sch1.l7` | Money | Unemployment compensation (taxable in MS) | `ms-dor.f80-105.2025` Line 47 baseline |
| `us.1099-*.state` / withholding | Money | MS withholding on 1099/W-2G (excluding nonrefundable 3% MS casino W-2G gaming tax) | `ms-dor.f80-107.2025` baseline |
| `ms.muni_interest_non_ms` | Money | Non-MS state/municipal bond interest (taxable in MS; default `$0`) | `ms-dor.f80-100.2025` p. 16 baseline |
| `ms.itemized.*` / `ms.unsupported.*` | Any | Optional MS itemized deductions (`Unsupported` pending 2026 `Form 80-100`/`80-108`) or out-of-scope markers | Engine boundary convention |

## Lines

All dollar amounts are rounded to whole dollars (`ROUND_HALF_UP`, `$0.50` rounds up).

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ms.f80105.l38a` | Wages, salaries, tips, etc. | `us.f1040.l1z` | dollars | `ms-dor.f80-105.2025` Line 38 baseline |
| `ms.f80105.l39a` | Business income (loss) | `us.sch1.l3` (state differences require `Unsupported`) | dollars | `ms-dor.f80-105.2025` Line 39 baseline |
| `ms.f80105.l40a` | Capital gain (loss) | `us.f1040.l7a` | dollars | `ms-dor.f80-105.2025` Line 40 baseline |
| `ms.f80105.l41a` | Rent, royalties, partnerships, S corps, trusts | `us.sch1.l5` | dollars | `ms-dor.f80-105.2025` Line 41 baseline |
| `ms.f80105.l42a` | Farm income (loss) | `us.sch1.l6` | dollars | `ms-dor.f80-105.2025` Line 42 baseline |
| `ms.f80108.b.l1` | Interest income from all sources | `us.f1040.l2b + ms.muni_interest_non_ms` | dollars | `ms-dor.f80-108.2025` Part II Line 1 baseline |
| `ms.f80108.b.l2` | Mississippi nontaxable interest | $\sum \text{us.1099-int.*.box3}$ | dollars | `ms-dor.f80-108.2025` Part II Line 2 baseline |
| `ms.f80105.l43a` | Interest income (`80-108` Part II, Line 3) | `ms.f80108.b.l1 - ms.f80108.b.l2` | dollars | `ms-dor.f80-105.2025` Line 43 baseline |
| `ms.f80105.l44a` | Dividend income (`80-108` Part II, Line 6) | `us.f1040.l3b - ms.nontaxable_dividends` | dollars | `ms-dor.f80-105.2025` Line 44 baseline |
| `ms.f80105.l45a` | Alimony received | `us.sch1.l2a` | dollars | `ms-dor.f80-105.2025` Line 45 baseline |
| `ms.f80105.l46a` | Taxable pensions and annuities | Early/nonqualified 1099-R (`Box 7` `1`/`2`/`8`/`P`, etc.); **`$0`** for qualified normal retirement (`Code 7`/`3`/`4`) and Social Security/RRB | dollars | `ms-dor.f80-105.2025` Line 46; `ms-dor.f80-100.2025` p. 11 |
| `ms.f80105.l47a` | Unemployment compensation | `us.sch1.l7` | dollars | `ms-dor.f80-105.2025` Line 47 baseline |
| `ms.f80105.l48a` | Other income (loss) | Other taxable income (excl. Social Security & MS casino gaming winnings) | dollars | `ms-dor.f80-105.2025` Line 48 baseline |
| `ms.f80105.l49a` | Total income | $\sum \text{Lines 38a..48a}$ | dollars | `ms-dor.f80-105.2025` Line 49 baseline |
| `ms.f80105.l65a` | Total adjustments | Allowable MS above-the-line adjustments (`Lines 50–64`) | dollars | `ms-dor.f80-105.2025` Lines 50–65 baseline |
| `ms.f80105.l66` | Mississippi adjusted gross income | `ms.f80105.l49a - ms.f80105.l65a` | dollars | `ms-dor.f80-105.2025` Line 66 baseline |
| `ms.f80105.l7` | Total number of dependents | `us.dependents.count` | integer | `ms-dor.f80-105.2025` Line 7 baseline |
| `ms.f80105.l9` | Dependents + age 65+/blind boxes | `ms.f80105.l7` + count of `{taxpayer 65+, taxpayer blind, spouse 65+, spouse blind}` (`spouse` only if `mfj`/`qss`) | integer | `ms-dor.f80-105.2025` Lines 8–9 baseline |
| `ms.f80105.l10` | Additional exemption amount | `ms.f80105.l9 * $1,500` | dollars | `ms-dor.pub89-700.2026` p. 1; `ms-dor.f80-105.2025` Line 10 |
| `ms.f80105.l11` | Filing status exemption | `$6,000` (`single`), `$12,000` (`mfj`/`qss`/`mfs` pre-halving), `$8,000` (`hoh`) | dollars | `ms-dor.pub89-700.2026` p. 1; `ms-dor.f80-105.2025` Line 11 |
| `ms.f80105.l12` | Total exemptions | `ms.f80105.l10 + ms.f80105.l11` | dollars | `ms-dor.f80-105.2025` Line 12 baseline |
| `ms.f80105.l13a` | Mississippi adjusted gross income | `ms.f80105.l66` | dollars | `ms-dor.f80-105.2025` Line 13 baseline |
| `ms.f80105.l14a` | Standard deduction | `$2,300` (`single`/`mfs`), `$4,600` (`mfj`/`qss`), `$3,400` (`hoh`). (`ms.itemized.*` triggers `Unsupported` pending 2026 `Form 80-100`/`80-108`.) | dollars | `ms-dor.pub89-700.2026` p. 1 |
| `ms.f80105.l15a` | Exemptions | `ms.f80105.l12`, or `ms.f80105.l12 / 2` if `mfs` (`$6,000` + half of additional exemptions) | dollars | `ms-dor.f80-105.2025` Line 15 baseline |
| `ms.f80105.l16a` | Mississippi taxable income | `ms.f80105.l13a - ms.f80105.l14a - ms.f80105.l15a` | dollars | `ms-dor.f80-105.2025` Line 16 baseline |
| `ms.f80105.l17` | Income tax due (`4.0%` over `$10,000`) | `round_dollars(max(0, ms.f80105.l16a - $10,000) * 4.0%)` (`0.04`) | dollars | `ms-leg.hb1.2025` § 1 (`§ 27-7-5(1)(b)(ii)(3)`); `ms-dor.pub89-700.2026` p. 1 |
| `ms.f80105.l18` | Credit for tax paid to another state | `$0` in Tier 1 (`Unsupported` `ms.other_state_credit` if `ms.other_state_credit_claimed`) | dollars | `ms-dor.f80-105.2025` Line 18 baseline |
| `ms.f80105.l20` | Net income tax due | `max(0, ms.f80105.l17 - ms.f80105.l18 - ms.f80105.l19)` | dollars | `ms-dor.f80-105.2025` Line 20 baseline |
| `ms.f80105.l23` | Total Mississippi income tax due | `ms.f80105.l20 + ms.f80105.l21 + ms.f80105.l22` (use tax & catastrophe tax default `$0`) | dollars | `ms-dor.f80-105.2025` Line 23 baseline |
| `ms.f80105.l24` | Mississippi income tax withheld | $\sum$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"MS"`; excludes W-2G casino tax) | dollars | `ms-dor.f80-105.2025` Line 24; `ms-dor.f80-107.2025` baseline |
| `ms.f80105.l28` | Total payments | `ms.f80105.l24 + ms.f80105.l25` (`ms.estimated_payments`) | dollars | `ms-dor.f80-105.2025` Lines 24–28 baseline |
| `ms.f80105.l29` / `l34` | Overpayment / Refund | `max(0, ms.f80105.l28 - ms.f80105.l23)` | dollars | `ms-dor.f80-105.2025` Lines 29, 34 baseline |
| `ms.f80105.l35` | Balance due | `max(0, ms.f80105.l23 - ms.f80105.l28)` | dollars | `ms-dor.f80-105.2025` Line 35 baseline |
| `ms.summary.agi` | Summary AGI | `ms.f80105.l66` | dollars | `ms-dor.f80-105.2025` Line 66 |
| `ms.summary.total_tax` | Summary total tax | `ms.f80105.l23` | dollars | `ms-dor.f80-105.2025` Line 23 |
| `ms.summary.refund_or_owed` | Summary refund (+) or owed (-) | `ms.f80105.l28 - ms.f80105.l23` | dollars | `ms-dor.f80-105.2025` Lines 29, 35 |
| `ms.scope` | Scope guard | Emits `Unsupported` for `ms.nonresident`, `ms.other_state_credit`, `ms.itemized_deductions`, dual-earner combined optimization, and `ms.unsupported.*` | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **Bottom-Up Income Structure & Federal Below-AGI Deductions:**
   - Mississippi builds `Form 80-105` bottom-up from income components (`Lines 38–48`) minus MS adjustments (`Lines 50–64`), standard/itemized deduction, and personal exemptions (`$6,000`/`$8,000`/`$12,000` + `$1,500` each). Accordingly, federal below-AGI deductions (2026 federal standard deduction, `us.f1040.l13a` QBI, `us.f1040.l13b` Schedule 1-A deductions, and `IRC § 170(p)` non-itemizer charity) do **not** apply to Mississippi taxable income unless separately allowed by Mississippi statute.
2. **MS Itemized Deductions Boundary (`ms.itemized_deductions`):**
   - `Form 80-100 (2025)` applied a `$40,000` (`$20,000` MFS) property/other SALT cap mirroring the initial federal OBBBA SALT cap. Because federal P.L. 119-21 indexes the federal SALT cap by 1% in TY2026 (`$40,400` / `$20,200`) and 2026 Mississippi `Form 80-100` / `Form 80-108` has not yet been published to confirm MS conformity or fixed `$40,000` statutory cap, Tier 1 conservatively emits `Diagnostic::unsupported` (`ms.itemized_deductions`) when `ms.itemized.*` is supplied/claimed.
3. **Head-of-Family Exemption Structure (`ms-dor.pub89-700.2026` p. 1):**
   - Notice `Pub. 89-700-25-1` displays Head-of-Family total exemption as `$9,500` = `$8,000` filing-status exemption + `$1,500` for the first qualifying dependent; on `Form 80-105`, Line 11 is `$8,000` and each dependent adds `$1,500` on Line 10.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`ms-single-w2`) | Single MS resident, W-2 `$65,000`, MS withheld `$2,100` | `ms.f80105.l66 = 65000`, `l14a = 2300`, `l15a = 6000`, `l16a = 56700`, `l17 = 1868` (`(56700 - 10000) * 0.04`), `ms.summary.refund_or_owed = 232` |
| Synthetic TY2026 MFJ Dependents (`ms-mfj-dependents`) | MFJ MS residents (1 earner), W-2 `$85,000`, 2 dependents, MS withheld `$2,500` | `ms.f80105.l66 = 85000`, `l14a = 4600`, `l15a = 15000` (`12000 + 3000`), `l16a = 65400`, `l17 = 2216` (`(65400 - 10000) * 0.04`), `ms.summary.refund_or_owed = 284` |
| Synthetic TY2026 Senior Retirement (`ms-senior-retirement`) | Single MS resident age 68 (`dob = 1958-04-10`), W-2 `$20,000` (MS wh `$400`), 1099-R Code 7 `$36,000` (exempt), SSA-1099 `$24,000` (exempt) | `ms.f80105.l66 = 20000`, `l14a = 2300`, `l15a = 7500` (`6000 + 1500`), `l16a = 10200`, `l17 = 8` (`(10200 - 10000) * 0.04`), `ms.summary.refund_or_owed = 392` |
| Synthetic TY2026 Investor (`ms-investor-treasury`) | Single MS resident, W-2 `$50,000` (MS wh `$2,200`), 1099-INT box1 `$1,000` + box3 `$4,000`, div `$2,000`, LTCG `$15,000` | `ms.f80105.l66 = 68000`, `l14a = 2300`, `l15a = 6000`, `l16a = 59700`, `l17 = 1988` (`(59700 - 10000) * 0.04`), `ms.summary.refund_or_owed = 212` |
| Synthetic TY2026 Boundary (`ms-high-earner-unsupported`) | Single MS resident, W-2 `$350,000`, `ms.other_state_credit_claimed = true` | `ms.summary.agi = 350000`, `expected_unsupported = ["ms.other_state_credit"]` |

## Changes from prior year

- **Tax Rate (`ms-leg.hb1.2025` § 1, `ms-dor.pub89-700.2026` p. 1):** Statutory rate on taxable income in excess of `$10,000` (`Miss. Code Ann. § 27-7-5(1)(b)(ii)(3)`) decreased from **`4.4%`** (TY2025) to **`4.0%`** (TY2026); the first `$10,000` remains taxed at `0%`. (`HB 1` also enacts further post-2026 reductions: `3.75%` for 2027, `3.5%` for 2028, `3.25%` for 2029, and `3.0%` for 2030.)
- **Standard Deductions & Exemptions (`ms-dor.pub89-700.2026` p. 1):** Unchanged for TY2026 (`$2,300`/`$3,400`/`$4,600` standard deductions; `$6,000`/`$8,000`/`$12,000` filing-status exemptions plus `$1,500` per dependent/65+/blind).
- **Itemized SALT Cap Guard (`ms.itemized_deductions`):** Guarded `Unsupported` in TY2026 pending 2026 `Form 80-100` / `Form 80-108` confirmation of whether MS retains the `$40,000` (`$20,000` MFS) cap or indexes with federal P.L. 119-21 (`$40,400` / `$20,200`).

## Open questions

- **2026 `Form 80-105` / `Form 80-100` / `Form 80-108` Release:** Awaiting 2026 MS individual forms to confirm exact `Form 80-108` Part I SALT-cap rules (`ms.itemized_deductions`) and whether any line numbers or MS Schedule N conformity items changed for TY2026.

## Verification log

- **2026-11-26 (Independent Stage B review):**
  - `cargo xtask fetch-sources --filter ms-2026`: verified 2/2 pinned sources (`ms-leg.hb1.2025`, `ms-dor.pub89-700.2026`) and valid publisher codes (`MS-Legislature`, `MS-DOR`); `cargo xtask pii-scan` clean.
  - Audited cached primary sources directly: confirmed TY2026 **`0%`** on first `$10,000` and **`4.0%`** on excess (`HB 1` § 1 `Miss. Code Ann. § 27-7-5(1)(b)(ii)(3)`, `Pub. 89-700-25-1` p. 1 / PDF p. 2), standard deductions (`$2,300` / `$3,400` / `$4,600`), exemptions (`$6,000` / `$8,000` / `$12,000` + `$1,500` dependent/65+/blind), and `ms.itemized_deductions` `Unsupported` guard pending 2026 `Form 80-100` / `80-108`.
  - Recomputed all 4 numeric worked examples (`ms-single-w2`, `ms-mfj-dependents`, `ms-senior-retirement`, `ms-investor-treasury`) independently in Python `Decimal` (`ROUND_HALF_UP`): exact match.

# Mississippi Resident Individual Income Tax (Form 80-105) — TY2025

| | |
|---|---|
| Form | `f80105` (supported by `f80107` Income/Withholding Schedule and `f80108` Adjustments & Contributions) |
| Sources | `ms-dor.f80-100.2025`, `ms-dor.f80-105.2025`, `ms-dor.f80-107.2025`, `ms-dor.f80-108.2025`, `ms-leg.hb531.2022` |
| Author | Worker W2c-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W2c-Stage-B) |
| Scope | Tier 1 full-year resident monetary core: Mississippi bottom-up income & adjustments (`Form 80-105` lines 38–66, including U.S. government interest exemption and 100% exemption of Social Security and qualified retirement income), Mississippi standard deduction or itemized deductions (`Form 80-108` Part I), filing status + dependent/age-65+/blind exemptions, TY2025 step tax computation (`0%` on first `$10,000`, `4.4%` over `$10,000`), Mississippi withholding (`Form 80-107`), and summary nodes (`ms.summary.*`). Unsupported / explicit `Unsupported` boundaries: part-year/nonresident (`Form 80-205`), credit for tax paid to another state (`Form 80-160`), dual-earner combined-return Column A/B optimization when both spouses have taxable income, Schedule C/E/F state-vs-federal differences (`Schedule N`), catastrophe/MPACT/MACS/first-time home buyer accounts, gaming withholding (`Miss. Code Ann. § 27-7-901`), and `Form 80-401` tax credit codes. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ms.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `80-100` (2025) p.4 |
| `ms.estimated_payments` | Money | 2025 MS estimated tax payments, extension payments (`Form 80-106`), and prior-year credit | `register_tier1_resident_interview`; `f80-105` (2025) p.1, Line 25 |
| `ms.other_state_credit_claimed` | Bool | Whether claiming credit for income tax paid to another state (`Form 80-160`) | `register_tier1_resident_interview`; `f80-105` (2025) p.1, Line 18 |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (mapped to MS statuses: Single, Married–Joint/Combined, Married–Separate, Head of Family, Married–Spouse Died) | `f80-105` (2025) p.1, Lines 1–5; `80-100` (2025) pp.5–6 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65 or over on Dec. 31, 2025 (born before `1961-01-02`) | `f80-105` (2025) p.1, Line 8; `80-100` (2025) p.6 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Whether taxpayer/spouse is blind | `f80-105` (2025) p.1, Line 8; `80-100` (2025) p.6 |
| `us.dependents.count` | Integer | Number of qualifying dependents claimed (must match federal) | `f80-105` (2025) p.1, Lines 6–7; `80-100` (2025) p.6 |
| `us.w2.*.box1` | Money | Wages, salaries, tips, etc. | `f80-105` (2025) p.2, Line 38 |
| `us.w2.*.box15`, `.box17` | Text / Money | State postal code (`"MS"`) and MS income tax withheld | `f80-107` (2025); `f80-105` (2025) p.1, Line 24 |
| `us.1099-int.*.box1`, `.box3` | Money | Taxable interest (`box1` + `box3`) and exempt U.S. government obligations interest (`box3`) | `f80-108` (2025) p.1, Part II Lines 1–3; `80-100` (2025) pp.11, 16 |
| `us.1099-div.*.box1a` | Money | Ordinary dividend income (and `ms.nontaxable_dividends` for U.S. obligation dividend portion, if any) | `f80-108` (2025) p.1, Part II Lines 4–6; `80-100` (2025) p.16 |
| `us.schd.l16`, `us.f1040.l7a` | Money | Capital gain or (loss) (no preferential CG rate in MS; federal $3,000 loss limit applies) | `f80-105` (2025) p.2, Line 40; `80-100` (2025) p.11 |
| `us.1099-r.*.box2a`, `.box7` | Money / Text | Pension/annuity taxable amount and distribution code (`Code 7` normal retirement exempt; `Code 1` early distribution taxable) | `f80-105` (2025) p.2, Line 46; `80-100` (2025) p.11 |
| `us.f1040.l6b` | Money | Federal taxable Social Security benefits (100% exempt in MS) | `80-100` (2025) p.11, Line 46 |
| `us.sch1.l7` | Money | Unemployment compensation (taxable in MS) | `f80-105` (2025) p.2, Line 47; `80-100` (2025) p.11 |
| `us.1099-*.state` / withholding | Money | State income tax withheld on 1099/W-2G where state = `"MS"` (excluding non-refundable MS casino W-2G 3% gaming tax) | `f80-107` (2025); `80-100` (2025) p.15 |
| `ms.itemized.*` | Money | Optional MS itemized deductions (`Form 80-108` Part I: medical > 7.5% FAGI, property/other taxes capped at `$40,000`/`$20,000` MFS excluding state income tax and MS gaming tax, interest, charity, casualty, misc excluding gaming losses) | `f80-108` (2025) p.1, Part I; `80-100` (2025) pp.15–16 |
| `ms.muni_interest_non_ms` | Money | Interest from non-Mississippi state/municipal obligations (taxable in MS) | `80-100` (2025) pp.11, 16 |
| `ms.unsupported.*` | Any | Escape-hatch marker for out-of-scope Mississippi items | Engine boundary convention |

## Lines

All dollar amounts are rounded to the nearest whole dollar (`$0.50` rounds up, `< $0.50` rounds down; `80-100` p.22). In Tier 1 single-return / single-earner calculations, primary totals map to Column A (`l*a`) with Column B (`l*b`) zero; dual-earner combined optimization is documented under Conditions and edge cases.

### Page 2 — Income, Adjustments, and Mississippi AGI (`Form 80-105` Lines 38–66)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ms.f80105.l38a` | Wages, salaries, tips, etc. | `us.f1040.l1z` (sum of W-2 Box 1 + taxable compensation) | dollars | `f80-105` (2025) p.2, Line 38; `80-100` (2025) p.10 |
| `ms.f80105.l39a` | Business income (loss) | `us.sch1.l3` (Federal Schedule C net profit/loss; differences require `Unsupported` / Schedule N) | dollars | `f80-105` (2025) p.2, Line 39; `80-100` (2025) pp.10–11 |
| `ms.f80105.l40a` | Capital gain (loss) | `us.f1040.l7a` (Federal Schedule D capital gain or loss; capped at `-$3,000`/`-$1,500` MFS) | dollars | `f80-105` (2025) p.2, Line 40; `80-100` (2025) p.11 |
| `ms.f80105.l41a` | Rent, royalties, partnerships, S corps, trusts | `us.sch1.l5` (`Form 80-108` Part IV; state K-1 differences require `Unsupported`) | dollars | `f80-105` (2025) p.2, Line 41; `80-100` (2025) p.11 |
| `ms.f80105.l42a` | Farm income (loss) | `us.sch1.l6` | dollars | `f80-105` (2025) p.2, Line 42; `80-100` (2025) p.11 |
| `ms.f80108.b.l1` | Interest income from all sources | `us.f1040.l2b` + `ms.muni_interest_non_ms` (federal taxable interest + non-MS muni interest) | dollars | `f80-108` (2025) p.1, Part II Line 1; `80-100` (2025) p.16 |
| `ms.f80108.b.l2` | Mississippi nontaxable interest | $\sum \text{us.1099-int.*.box3}$ (U.S. Government obligations interest included in Line 1) | dollars | `f80-108` (2025) p.1, Part II Line 2; `80-100` (2025) p.16 |
| `ms.f80105.l43a` | Interest income (`80-108` Part II, Line 3) | `ms.f80108.b.l1 - ms.f80108.b.l2` | dollars | `f80-105` (2025) p.2, Line 43; `f80-108` (2025) p.1, Part II Line 3 |
| `ms.f80105.l44a` | Dividend income (`80-108` Part II, Line 6) | `us.f1040.l3b` minus any U.S. obligation exempt dividends (`ms.nontaxable_dividends`) | dollars | `f80-105` (2025) p.2, Line 44; `f80-108` (2025) p.1, Part II Lines 4–6 |
| `ms.f80105.l45a` | Alimony received | `us.sch1.l2a` | dollars | `f80-105` (2025) p.2, Line 45; `80-100` (2025) p.11 |
| `ms.f80105.l46a` | Taxable pensions and annuities | Early/excess 1099-R distributions (`Box 7` code `1`, `2`, `8`, `P`, etc. subject to Form 5329 / pre-retirement); **$0** for qualified federal/state/private retirement (`Code 7`), death/disability (`Code 3`/`4`), and **Social Security / Railroad Retirement** | dollars | `f80-105` (2025) p.2, Line 46; `80-100` (2025) p.11 |
| `ms.f80105.l47a` | Unemployment compensation | `us.sch1.l7` | dollars | `f80-105` (2025) p.2, Line 47; `80-100` (2025) p.11 |
| `ms.f80105.l48a` | Other income (loss) (`Schedule N`) | Other taxable income excluding Social Security and MS casino gambling winnings | dollars | `f80-105` (2025) p.2, Line 48; `80-100` (2025) pp.12, 16 |
| `ms.f80105.l49a` | Total income | $\sum \text{Lines 38a..48a}$ | dollars | `f80-105` (2025) p.2, Line 49; `80-100` (2025) p.12 |
| `ms.f80105.l65a` | Total adjustments | Sum of allowable federal/MS above-the-line adjustments (`Lines 50–64`: IRA, SEP/SIMPLE, early withdrawal penalty, alimony paid, moving, NG/Reserve up to `$15,000`, MPACT/MACS, SE health ins., HSA, catastrophe savings, 50% SE tax, FTHB, ag disaster, ABLE) | dollars | `f80-105` (2025) p.2, Lines 50–65; `80-100` (2025) pp.12–13 |
| `ms.f80105.l66` | Mississippi adjusted gross income | `ms.f80105.l49a - ms.f80105.l65a` (plus Column B if combined) | dollars | `f80-105` (2025) p.2, Line 66; `80-100` (2025) p.13 |

### Page 1 — Exemptions, Deductions, Tax, Payments, and Refund/Balance Due (`Form 80-105` Lines 1–37)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ms.f80105.l7` | Total number of dependents | `us.dependents.count` | integer | `f80-105` (2025) p.1, Line 7; `80-100` (2025) p.6 |
| `ms.f80105.l9` | Total dependents + age 65+/blind boxes | `ms.f80105.l7` + count of `{taxpayer 65+, taxpayer blind, spouse 65+, spouse blind}` (`spouse` counted only if `mfj`/`qss`) | integer | `f80-105` (2025) p.1, Lines 8–9; `80-100` (2025) p.6 |
| `ms.f80105.l10` | Additional exemption amount | `ms.f80105.l9 * $1,500` | dollars | `f80-105` (2025) p.1, Line 10; `80-100` (2025) p.6 |
| `ms.f80105.l11` | Filing status exemption | `$6,000` (`single`), `$12,000` (`mfj`/`qss`/`mfs` pre-halving), `$8,000` (`hoh`) | dollars | `f80-105` (2025) p.1, Lines 1–5, 11; `80-100` (2025) pp.5–6 |
| `ms.f80105.l12` | Total exemptions | `ms.f80105.l10 + ms.f80105.l11` | dollars | `f80-105` (2025) p.1, Line 12; `80-100` (2025) p.6 |
| `ms.f80105.l13a` | Mississippi adjusted gross income | `ms.f80105.l66` | dollars | `f80-105` (2025) p.1, Line 13; `80-100` (2025) p.6 |
| `ms.f80105.l14a` | Standard or itemized deductions | `max(std_deduction, ms_itemized_deductions)` where `std_deduction` is `$2,300` (`single`/`mfs`), `$4,600` (`mfj`/`qss`), `$3,400` (`hoh`); if `mfs` and spouse itemizes, must itemize | dollars | `f80-105` (2025) p.1, Line 14; `80-100` (2025) pp.5, 7 |
| `ms.f80105.l15a` | Exemptions | `ms.f80105.l12`, or `ms.f80105.l12 / 2` if `mfs` (`$6,000` filing-status exemption + half of additional exemptions) | dollars | `f80-105` (2025) p.1, Line 15; `80-100` (2025) pp.5, 7 |
| `ms.f80105.l16a` | Mississippi taxable income | `ms.f80105.l13a - ms.f80105.l14a - ms.f80105.l15a` | dollars | `f80-105` (2025) p.1, Line 16; `80-100` (2025) p.7 |
| `ms.f80105.l17` | Income tax due | `max(0, ms.f80105.l16a - $10,000) * 4.4%` (`Schedule of Tax Computation`) | dollars | `f80-105` (2025) p.1, Line 17; `80-100` (2025) pp.22, 27; `HB 531` (2022) § 2 |
| `ms.f80105.l18` | Credit for tax paid to another state | `$0` in Tier 1 (if `ms.other_state_credit_claimed`, emit `Unsupported` ID `ms.other_state_credit`) | dollars | `f80-105` (2025) p.1, Line 18; `80-100` (2025) p.7 |
| `ms.f80105.l20` | Net income tax due | `max(0, ms.f80105.l17 - ms.f80105.l18 - ms.f80105.l19)` | dollars | `f80-105` (2025) p.1, Line 20 |
| `ms.f80105.l23` | Total Mississippi income tax due | `ms.f80105.l20 + ms.f80105.l21 + ms.f80105.l22` (use tax & catastrophe tax default `$0`) | dollars | `f80-105` (2025) p.1, Line 23 |
| `ms.f80105.l24` | Mississippi income tax withheld | `sum_state_w2_withholding("MS") + sum_state_1099_withholding("MS")` (excluding W-2G MS casino withholding) | dollars | `f80-105` (2025) p.1, Line 24; `f80-107` (2025); `80-100` (2025) p.15 |
| `ms.f80105.l28` | Total payments | `ms.f80105.l24 + ms.f80105.l25` (`ms.estimated_payments`) | dollars | `f80-105` (2025) p.1, Lines 24–28 |
| `ms.f80105.l29` | Overpayment | `max(0, ms.f80105.l28 - ms.f80105.l23)` | dollars | `f80-105` (2025) p.1, Line 29 |
| `ms.f80105.l34` | Overpayment refund | `ms.f80105.l29 - ms.f80105.l30 - ms.f80105.l32 - ms.f80105.l33` | dollars | `f80-105` (2025) p.1, Line 34 |
| `ms.f80105.l35` | Balance due | `max(0, ms.f80105.l23 - ms.f80105.l28)` | dollars | `f80-105` (2025) p.1, Line 35 |
| `ms.summary.agi` | Summary AGI | `ms.f80105.l66` | dollars | `f80-105` (2025) p.1, Line 13 / p.2, Line 66 |
| `ms.summary.total_tax` | Summary total tax | `ms.f80105.l23` | dollars | `f80-105` (2025) p.1, Line 23 |
| `ms.summary.refund_or_owed` | Summary refund (+) or owed (-) | `ms.f80105.l28 - ms.f80105.l23` | dollars | `f80-105` (2025) p.1, Lines 29, 35 |
| `ms.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year residency, `ms.other_state_credit_claimed`, `ms.unsupported.*`, and out-of-scope schedules/credits | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **TY2025 Rate Phase-Down (`HB 531`, 2022 Reg. Sess. § 2; `80-100` pp.22, 27):**
   - For calendar year 2025, the first `$10,000` of taxable income is taxed at `0%`, and taxable income in excess of `$10,000` is taxed at **`4.4%`** (down from `4.7%` in 2024).
2. **Retirement, Pension, and Social Security Exemptions (`80-100` p.11, Line 46):**
   - Social Security benefits, Railroad Retirement benefits, and **qualified retirement income from federal, state, and private retirement systems** (e.g., Form 1099-R Code `7` normal distributions, Code `3`/`4` death/disability) are **100% exempt** from Mississippi income tax.
   - Early or excess distributions taxable under IRC § 72(t) / Federal Form 5329 (e.g., 1099-R Code `1` early withdrawals) and deferred compensation distributions received before attainment of retirement age/service requirements **do NOT qualify** for exemption and are taxable on Line 46.
3. **Combined Return Dual-Earner Splitting (`80-100` pp.5–7, 27):**
   - Married taxpayers where **both** spouses have separate income may file one combined return using Column A (Taxpayer) and Column B (Spouse). Each column receives its own `$10,000` at `0%` on the Schedule of Tax Computation (up to `$20,000` total at `0%`), and deductions/exemptions may be split in any manner. When only one spouse has income, income may **not** be split across columns (`80-100` p.5).
   - In Tier 1, single-earner MFJ returns use Column A (`$10,000` at `0%`); if both spouses have separate income and `mfj` is selected, a future Tier 2 implementation should support Column A / Column B splitting or emit `Unsupported` (`ms.combined_split`) if spouse income split is required.
4. **Married Filing Separately (`mfs`):**
   - Each spouse receives `$6,000` filing-status exemption (computed on Form 80-105 as `Line 12 / 2` on Line 15) and `$2,300` standard deduction (if neither spouse itemizes). If one spouse itemizes, both must itemize (`80-100` p.5, p.7).
5. **Head of Family (`hoh`):**
   - Requires a qualifying dependent living in the taxpayer's home for the entire year (`80-100` p.6). Receives `$8,000` filing status exemption (`Line 11`) plus `$1,500` for the dependent (`Line 10`) = `$9,500`, and `$3,400` standard deduction.
6. **Mississippi Casino Gaming Winnings (`Miss. Code Ann. § 27-7-901`; `80-100` p.15):**
   - Subject to a 3% non-refundable tax withheld at payout; winnings and withholding are excluded from Form 80-105.
7. **Out-of-Scope `Unsupported` Boundaries:**
   - Part-year / nonresident returns (`Form 80-205`, prorated deductions/exemptions).
   - Credit for income tax paid to another state (`Form 80-160`, `ms.other_state_credit_claimed` -> `ms.other_state_credit`).
   - Mississippi-specific credits (`Form 80-401`), catastrophe savings / first-time home buyer / MPACT / MACS / Schedule N adjustments, and Schedule C/E/F nonconformity.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/ms/ms-single-w2.toml` | Single MS resident, W-2 `$65,000`, MS withheld `$2,100` | `ms.f80105.l66 = 65000`, `l14a = 2300`, `l15a = 6000`, `l16a = 56700`, `l17 = 2055`, `refund_or_owed = 45` |
| `fixtures/states/2025/ms/ms-mfj-dependents.toml` | MFJ MS residents (1 earner), W-2 `$85,000`, 2 dependents, MS withheld `$2,500` | `ms.f80105.l66 = 85000`, `l14a = 4600`, `l15a = 15000`, `l16a = 65400`, `l17 = 2438`, `refund_or_owed = 62` |
| `fixtures/states/2025/ms/ms-senior-retirement.toml` | Single MS resident age 68, W-2 `$20,000` (MS wh `$400`), 1099-R Code 7 `$36,000`, SSA-1099 `$24,000` | `us.f1040.l6b = 20400`, `us.f1040.l11a = 76400`, `ms.f80105.l66 = 20000`, `l15a = 7500`, `l16a = 10200`, `l17 = 9`, `refund_or_owed = 391` |
| `fixtures/states/2025/ms/ms-investor-treasury.toml` | Single MS resident, W-2 `$50,000` (MS wh `$2,200`), 1099-INT box1 `$1,000` + box3 `$4,000`, 1099-DIV `$2,000`, LTCG `$15,000` | `us.f1040.l11a = 72000`, `ms.f80105.l66 = 68000`, `l16a = 59700`, `l17 = 2187`, `refund_or_owed = 13` |
| `fixtures/states/2025/ms/ms-high-earner-unsupported.toml` | Single MS resident, W-2 `$350,000`, `ms.other_state_credit_claimed = true` | `ms.summary.agi = 350000`, `expected_unsupported = ["ms.other_state_credit"]` |

## Changes from prior year

- **Tax Rate (`HB 531` § 2; `80-100` pp.22, 27):** Taxable income in excess of `$10,000` decreased from **`4.7%`** (TY2024) to **`4.4%`** (TY2025); the first `$10,000` remains at `0%`.
- **Itemized SALT Cap (`80-100` p.15):** Reflects federal OBBBA `$40,000` (`$20,000` MFS) cap on allowable itemized taxes (state income tax and MS gaming tax remain non-deductible).

## Open questions

- Dual-earner combined-return (`Form 80-105` Columns A and B) automatic tax-minimizing split of deductions/exemptions across spouses is deferred to Tier 2 (or requires explicit spouse-attributed income/deductions).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `ms.residency = "full_year_resident"` defaults all optional Mississippi facts (`ms.estimated_payments`, `ms.other_state_credit_claimed`, `ms.itemized.*`, `ms.muni_interest_non_ms`, `ms.nontaxable_dividends`) to `$0` / `false`, producing `ms.summary.total_tax = $0` and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** `max(0, taxable - $10,000) * 4.4%` is monotonically non-decreasing across `$0..$1,000,000` of W-2 wages for both `single` and `mfj` (verified in Z3 via `formal/z3/verify_brackets.py`).
- **Check 8 (`ms.scope` export refusal readiness):** `ms.scope` reads `ms.residency` (non-`full_year_resident`), `ms.other_state_credit_claimed`, and `ms.unsupported.*`, emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W2c-Stage-B against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter ms-2025.toml`: 5/5 MS sources SHA-256 verified (`ms-dor.f80-100.2025`, `ms-dor.f80-105.2025`, `ms-dor.f80-107.2025`, `ms-dor.f80-108.2025`, `ms-leg.hb531.2022`).
- `ms-dor.f80-100.2025.pdf` pp.4–7, 10–16, 22, 27 & `ms-leg.hb531.2022.pdf` § 2: confirmed TY2025 rates (`0%` on first `$10,000`, `4.4%` over `$10,000`), standard deductions (`$2,300` single/MFS, `$3,400` HOH, `$4,600` MFJ/QSS), exemptions (`$6,000` single, `$12,000` MFJ/QSS/MFS pre-halving, `$8,000` HOH, `$1,500` dependent/age-65+/blind), Form 80-108 Part I itemized deductions (7.5% medical floor, OBBBA `$40,000`/`$20,000` SALT cap excluding state income tax and MS gaming tax), 100% Social Security & qualified retirement exclusions, and early/excess retirement taxability.
- `crates/t4a-states-2025/params/ms.toml` & `fixtures/states/2025/ms/*.toml`: verified `tomllib` parse, Z3 `[flat_tax]` proofs (`formal/z3/verify_brackets.py`), federal-only `t4a check` across all 5 MS fixtures (0 unread facts, exact `us.*` matches), and hand-verified all MS line calculations.

# Pennsylvania Resident Personal Income Tax (Form PA-40 & Schedule SP) — TY2025

| | |
|---|---|
| Form | `pa40` (supported by `pa40sp` Schedule SP Tax Forgiveness, `pa40a` Schedule A, `pa40b` Schedule B, `pa40d` Schedule D) |
| Sources | `pa-dor.pa40in.2025`, `pa-dor.pa40.2025`, `pa-dor.pa40-schsp.2025`, `pa-dor.pa40-scha.2025`, `pa-dor.pa40-schb.2025`, `pa-dor.pa40-schd.2025`, `pa-dor.pit-guide-overview.2025`, `pa-dor.pit-guide-forgiveness.2025` |
| Author | Worker W2c-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W2c-Stage-B) |
| Scope | Tier 1 full-year resident monetary core: 8 enumerated classes of PA gross/net income (`PA-40` Lines 1c–8) with **strict non-offsetting loss isolation** (`Line 9` sums only positive class amounts; no cross-class loss offset, no spousal loss offset, no standard deduction, no personal exemptions), U.S. government obligation interest exemption, Social Security & eligible retirement (`Code 7` / `Code 3`/`4` / military / civil service) exemption, mutual fund capital gain distributions classified as Line 3 Dividends, flat `3.07%` tax (`Line 12`), Schedule SP Tax Forgiveness Credit (`Line 21`, Tables 1 & 2), PA withholding (`Line 13`), and summary nodes (`pa.summary.*`). Unsupported / explicit `Unsupported` boundaries: nonresident/part-year returns, Resident Credit (`PA Schedule G-L`, `pa.other_state_credit`), `Schedule UE` employee expenses (`Line 1b`), `Schedule O` 529/ABLE deductions (`Line 10`), `Schedule DC` dependent care credit (`Line 23`), early retirement distribution cost-recovery basis (`Code 1`/`2` without basis), PA-specific depreciation/basis adjustments on Schedules C/D/E, and local earned income tax / LST (`pa.local_tax_applicable` note). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `pa.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `pa40` (2025) p.1 |
| `pa.estimated_payments` | Money | 2025 PA estimated installment payments + extension payment + 2024 carryover | `register_tier1_resident_interview`; `pa40` (2025) p.2, Lines 14–16 |
| `pa.other_state_credit_claimed` | Bool | Whether claiming Resident Credit (`Schedule G-L`) for taxes paid to another state | `register_tier1_resident_interview`; `pa40` (2025) p.2, Line 22 |
| `pa.local_tax_applicable` | Bool | Informational flag for local PA Earned Income Tax / LST (filed separately with local tax collector, not on Form PA-40) | `register_tier1_resident_interview` |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (PA recognizes only `S` Single, `J` Married Filing Jointly, `M` Married Filing Separately; `hoh`/`qss` file `S`) | `pa40` (2025) p.1; `pa40in` (2025) p.8 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Whether taxpayer is claimed as a dependent on another person's federal return (disqualifies Schedule SP unless parent also qualifies) | `pa40-schsp` (2025) p.1, Eligibility Question 1 |
| `us.dependents.count`, `us.person.*.relationship` | Integer / Enum | Dependent children for Schedule SP Section II (only dependent children claimed on federal return qualify on Schedule SP; no adult dependents) | `pa40-schsp` (2025) p.4, Section II |
| `us.w2.*.box1`, `.box15`, `.box16`, `.box17` | Money / Text | W-2 wages (`box16` if `box15 == "PA"`, else `box1` + employee 401k/403b/457 deferrals) and PA tax withheld (`box17`) | `pa40in` (2025) pp.10, 21 |
| `us.1099-int.*.box1`, `.box3` | Money | Interest income (`box1` taxable; `box3` U.S. Treasury/savings bond interest is exempt from PA Line 2, but included in Schedule SP Line 2!) | `pa40in` (2025) pp.14, 31–32; `pa40-schsp` (2025) p.5 |
| `us.1099-div.*.box1a`, `.box2a` | Money | Ordinary dividends + mutual fund capital gains distributions (both taxed on PA Line 3!) | `pa40in` (2025) p.15, Line 3 |
| `us.schd.l16`, `us.capital_sales.*` | Money | Net gain or (loss) from sale/exchange/disposition of property (PA Line 5; no `$3,000` loss deduction against other income; no carryover) | `pa40in` (2025) pp.15, 17 |
| `us.1099-r.*.box2a`, `.box7` | Money / Text | Retirement distributions (`Code 7` normal, `Code 3`/`4` death/disability exempt from PA tax and Schedule SP; `Code 1`/`2` early distributions require cost-recovery check) | `pa40in` (2025) pp.8, 12–14; `pa40-schsp` (2025) p.6 |
| `us.f1040.l6b` | Money | Social Security benefits (100% exempt from PA tax AND excluded from Schedule SP Eligibility Income) | `pa40in` (2025) p.8; `pa40-schsp` (2025) p.6 |
| `us.1099-*.state` / withholding | Money | PA tax withheld on Forms 1099-R, 1099-MISC, 1099-NEC, W-2G matching `"PA"` | `pa40in` (2025) p.21, Line 13 |
| `pa.sp.*` | Any | Optional Schedule SP nontaxable eligibility income inputs (non-PA muni interest, alimony, gifts, excluded residence gain, etc.) | `pa40-schsp` (2025) pp.5–6, Section III Lines 2–10 |
| `pa.use_tax` | Money | PA consumer use tax (Line 25; default `$0`) | `pa40` (2025) p.2, Line 25; `pa40in` (2025) pp.22–23 |
| `pa.unsupported.*` | Any | Escape-hatch marker for out-of-scope PA items | Engine boundary convention |

## Lines

All dollar amounts on Form PA-40 and Schedule SP are rounded to the nearest whole dollar (`< $0.50` round down, `>= $0.50` round up; `pa40in` p.4, `pa40-schsp` p.3).

### Side 1 — Eight Enumerated Classes of Income (`PA-40` Lines 1a–11)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `pa.pa40.l1a` | Gross compensation | $\sum$ PA-taxable compensation (for `"PA"` W-2s use `box16` if present, else `box1`; excludes qualifying retirement/SS/unemployment) | dollars | `pa40` (2025) p.1, Line 1a; `pa40in` (2025) pp.8, 10–14 |
| `pa.pa40.l1b` | Unreimbursed employee business expenses | `$0` in Tier 1 (`Schedule UE`; non-zero triggers `Unsupported`) | dollars | `pa40` (2025) p.1, Line 1b; `pa40in` (2025) pp.14, 27 |
| `pa.pa40.l1c` | Net compensation | `pa.pa40.l1a - pa.pa40.l1b` | dollars | `pa40` (2025) p.1, Line 1c |
| `pa.pa40.l2` | Interest income (`Schedule A`) | $\sum \text{us.1099-int.*.box1} + \text{non-PA muni interest}$ (excludes `us.1099-int.*.box3` U.S. government obligations & PA muni interest; no expense deductions) | dollars | `pa40` (2025) p.1, Line 2; `pa40in` (2025) pp.14, 31–32 |
| `pa.pa40.l3` | Dividend & capital gains distributions (`Schedule B`) | $\sum \text{us.1099-div.*.box1a} + \sum \text{us.1099-div.*.box2a}$ (excludes U.S./PA exempt-interest dividends) | dollars | `pa40` (2025) p.1, Line 3; `pa40in` (2025) p.15 |
| `pa.pa40.l4` | Net income or loss from business/profession/farm | `us.sch1.l3 + us.sch1.l6` (may be negative `LOSS`; non-zero depreciation/federal differences require `Unsupported`) | dollars | `pa40` (2025) p.1, Line 4; `pa40in` (2025) pp.9, 15, 17 |
| `pa.pa40.l5` | Net gain or loss from disposition of property (`Schedule D`) | Net gain/loss from capital asset sales (excluding mutual fund `1099-DIV box2a` reported on Line 3; may be negative `LOSS`; no carryover; no `$3,000` limit) | dollars | `pa40` (2025) p.1, Line 5; `pa40in` (2025) pp.15, 17 |
| `pa.pa40.l6` | Net income or loss from rents, royalties, patents, copyrights | `Schedule E` net income/loss (may be negative `LOSS`; requires `Unsupported` if nonconformity exists) | dollars | `pa40` (2025) p.1, Line 6; `pa40in` (2025) pp.15, 18 |
| `pa.pa40.l7` | Estate or trust income (`Schedule J`) | Positive estate/trust income (`$0` if absent; losses not allowed) | dollars | `pa40` (2025) p.1, Line 7; `pa40in` (2025) p.19 |
| `pa.pa40.l8` | Gambling and lottery winnings (`Schedule T`) | Net non-PA-lottery gambling/lottery winnings (`>= 0`) | dollars | `pa40` (2025) p.1, Line 8; `pa40in` (2025) p.19 |
| `pa.pa40.l9` | Total PA taxable income | $\max(0,\text{l1c}) + \max(0,\text{l2}) + \max(0,\text{l3}) + \max(0,\text{l4}) + \max(0,\text{l5}) + \max(0,\text{l6}) + \max(0,\text{l7}) + \max(0,\text{l8})$. **Losses on Lines 4, 5, or 6 MUST NOT offset positive income in any other class (or across spouses).** | dollars | `pa40` (2025) p.1, Line 9; `pa40in` (2025) p.15 |
| `pa.pa40.l10` | Other deductions (`Schedule O`) | `$0` in Tier 1 (PA 529 / PA ABLE / HSA; non-zero triggers `Unsupported`) | dollars | `pa40` (2025) p.1, Line 10; `pa40in` (2025) pp.20–21 |
| `pa.pa40.l11` | Adjusted PA taxable income | `max(0, pa.pa40.l9 - pa.pa40.l10)` | dollars | `pa40` (2025) p.1, Line 11; `pa40in` (2025) p.21 |

### Side 2 — Tax, Schedule SP Forgiveness, Payments, and Refund/Due (`PA-40` Lines 12–36)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `pa.pa40.l12` | PA tax liability | `pa.pa40.l11 * 3.07%` (`0.0307`) | dollars | `pa40` (2025) p.2, Line 12; `pa40in` (2025) p.21 |
| `pa.pa40.l13` | Total PA tax withheld | `sum_state_w2_withholding("PA") + sum_state_1099_withholding("PA")` | dollars | `pa40` (2025) p.2, Line 13; `pa40in` (2025) p.21 |
| `pa.pa40.l18` | Total estimated payments & credits | `pa.estimated_payments` (`Lines 14 + 15 + 16 + 17`) | dollars | `pa40` (2025) p.2, Line 18; `pa40in` (2025) pp.21–22 |
| `pa.pa40.l19b` | Dependent children (`Schedule SP` Sec. II, Line 2) | Count of federal dependent children (`us.person.*.relationship` child/son/daughter/stepchild/foster/grandchild; excludes adult dependents) | integer | `pa40` (2025) p.2, Line 19b; `pa40-schsp` (2025) pp.1, 4 |
| `pa.pa40sp.l11` / `pa.pa40.l20` | Total eligibility income (`Schedule SP` Sec. III, Line 11) | `pa.pa40.l9` + nontaxable interest/dividends/gains (including `us.1099-int.*.box3` U.S. Treasury interest and tax-exempt interest) + nontaxable SP Lines 3–10. **Excludes Social Security, Railroad Retirement, and eligible retirement pensions.** | dollars | `pa40` (2025) p.2, Line 20; `pa40-schsp` (2025) pp.2, 5–6 |
| `pa.pa40sp.l15` | Tax forgiveness percentage | Lookup in Table 1 (unmarried/separated/deceased) or Table 2 (married, joint or separate) using `pa.pa40.l19b` and `pa.pa40.l20` (`0%` if `can_be_claimed_as_dependent` unless parent qualifies) | decimal (`0.0`..`1.0`) | `pa40-schsp` (2025) pp.2, 6; `pa40in` (2025) p.39 |
| `pa.pa40sp.l16` / `pa.pa40.l21` | Tax forgiveness credit | `(pa.pa40.l12 - pa.pa40.l22) * pa.pa40sp.l15` | dollars | `pa40` (2025) p.2, Line 21; `pa40-schsp` (2025) p.2, Line 16 |
| `pa.pa40.l22` | Resident credit (`Schedule G-L`) | `$0` in Tier 1 (if `pa.other_state_credit_claimed`, emit `Unsupported` ID `pa.other_state_credit`) | dollars | `pa40` (2025) p.2, Line 22; `pa40in` (2025) p.22 |
| `pa.pa40.l24` | Total payments and credits | `l13 + l18 + l21 + l22 + l23` | dollars | `pa40` (2025) p.2, Line 24; `pa40in` (2025) p.23 |
| `pa.pa40.l25` | Use tax | `pa.use_tax` (default `$0`) | dollars | `pa40` (2025) p.2, Line 25; `pa40in` (2025) p.23 |
| `pa.pa40.l26` | Tax due | `max(0, (l12 + l25) - l24)` | dollars | `pa40` (2025) p.2, Line 26; `pa40in` (2025) p.23 |
| `pa.pa40.l29` | Overpayment | `max(0, l24 - (l12 + l25 + l27))` | dollars | `pa40` (2025) p.2, Line 29; `pa40in` (2025) p.24 |
| `pa.summary.agi` | Summary PA taxable income reference | `pa.pa40.l9` (PA does not use Federal AGI; records PA Line 9 Total PA Taxable Income) | dollars | `pa40` (2025) p.1, Line 9 |
| `pa.summary.total_tax` | Summary net PA tax after Tax Forgiveness | `max(0, pa.pa40.l12 - pa.pa40.l21 - pa.pa40.l22 - pa.pa40.l23) + pa.pa40.l25` | dollars | `pa40` (2025) p.2, Lines 12, 21–25 |
| `pa.summary.refund_or_owed` | Summary refund (+) or owed (-) | `pa.pa40.l24 - (pa.pa40.l12 + pa.pa40.l25)` | dollars | `pa40` (2025) p.2, Lines 26, 29 |
| `pa.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year residency, `pa.other_state_credit_claimed`, `pa.unsupported.*`, early 1099-R without cost-recovery basis, `Schedule UE`/`O`/`DC`, and nonconforming Schedules C/E | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **No Standard Deduction, No Personal Exemptions, No Cross-Class or Spousal Loss Offsets (`pa40in` pp.9, 15):**
   - PA has `$0` standard deduction and `$0` personal/dependent exemptions.
   - Any filing threshold (`$33` of PA gross taxable income, or any net loss; `pa40in` p.4) triggers a filing obligation.
   - A loss on Line 4, 5, or 6 **cannot** offset positive income on Line 1c, 2, 3, 4, 5, 6, 7, or 8, and cannot carry forward or back (`pa40in` p.15).
   - **Joint Return Spouse Isolation (`pa40in` p.15):** Even on a joint PA-40, one spouse's net loss in a class (e.g., Line 5 stock loss) **cannot** offset the other spouse's net gain in the same class (`PA-40 IN` p.15 Examples). Tier 1 handles single-owner / net-per-person classes and must flag `Unsupported` (`pa.spousal_class_loss_split`) if joint filers have opposing-sign gains/losses across spouses in Line 4, 5, or 6 without per-owner attribution.
2. **W-2 Box 16 vs. Box 1 & 401(k) Deferrals (`pa40in` pp.10, 12):**
   - Employee contributions to 401(k), 403(b), and 457 plans (`W-2 Box 12` codes `D`, `E`, `G`) are **taxable compensation in PA**. Employers reporting `"PA"` in Box 15 include these deferrals in Box 16; if Box 16 is missing on a PA W-2 with Box 12 retirement deferrals, `Unsupported` or `Box 1 + deferrals` applies.
3. **Retirement, Pension & Social Security Exemptions (`pa40in` pp.8, 12–14):**
   - Social Security, Railroad Retirement, eligible employer-sponsored retirement plans received after qualifying for retirement and retiring (`1099-R Code 7`), death/disability (`Code 3`/`4` except `3D`/`4D`), military pensions, and civil service annuities are **exempt**.
   - Early distributions (`Code 1`/`2`) are taxable only after recovering the employee's previously PA-taxed contributions (cost-recovery method; `pa40in` p.9, p.13). In Tier 1, `Code 1`/`2` without cost-recovery basis emits `Unsupported`.
4. **Mutual Fund Capital Gain Distributions (`pa40in` p.15):**
   - `1099-DIV Box 2a` capital gains distributions are taxable on **PA-40 Line 3 (Dividends)**, NOT Line 5 (Schedule D).
5. **Schedule SP Special Tax Forgiveness (`pa40-schsp` pp.1–6; `pa40in` p.39):**
   - Married claimants MUST combine both spouses' Eligibility Income and use **Table 2** (`$13,000` base + `$9,500` per dependent child for `100%` forgiveness), even if filing separately.
   - Unmarried/separated/deceased claimants use **Table 1** (`$6,500` base + `$9,500` per dependent child for `100%` forgiveness).
   - Each `$250` bracket above the `100%` threshold reduces forgiveness by `10%` (`90%` .. `10%`).
   - Dependent children only (`pa40-schsp` p.4: *"No other adult can be claimed as a dependent, even if doing so on a federal tax return."*).
6. **Refund / Payment `$1.00` De Minimis (`pa40in` p.24):**
   - PA does not issue refunds of `$1.00` or less, and taxpayers owing `$1.00` or less need not remit payment. (Exact computed amounts are still shown on Lines 26 and 29.)
7. **Local Earned Income Tax (`pa.local_tax_applicable`):**
   - PA municipal/school district Earned Income Tax (EIT) and Local Services Tax (LST) are collected locally (e.g., Berkheimer/Keystone/Jordan) and are **not** reported on Form PA-40.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/pa/pa-single-w2.toml` | Single PA resident, W-2 `$70,000`, PA withheld `$2,149` | `pa.pa40.l1c = 70000`, `l9 = 70000`, `l12 = 2149`, `pa.summary.total_tax = 2149`, `refund_or_owed = 0` |
| `fixtures/states/2025/pa/pa-mfj-dependents.toml` | MFJ PA residents, W-2 `$90,000` (PA wh `$2,800`), 2 dependent children | `pa.pa40.l9 = 90000`, `l12 = 2763`, `l21 = 0`, `pa.summary.total_tax = 2763`, `refund_or_owed = 37` |
| `fixtures/states/2025/pa/pa-senior-retirement-forgiveness.toml` | Single PA resident age 68, W-2 `$7,000` (PA wh `$215`), 1099-R Code 7 `$25,000`, SSA-1099 `$20,000` | `pa.pa40.l9 = 7000`, `l12 = 215`, `pa.pa40sp.l11 = 7000`, `l21 = 172` (80% SP), `pa.summary.total_tax = 43`, `refund_or_owed = 172` |
| `fixtures/states/2025/pa/pa-investor-treasury-loss-isolation.toml` | Single PA resident, W-2 `$80,000` (PA wh `$2,500`), 1099-INT box1 `$2,000` + box3 `$3,000`, 1099-DIV `$4,000`, capital loss `-$10,000` | `us.f1040.l11a = 86000`, `pa.pa40.l2 = 2000`, `l3 = 4000`, `l5 = -10000`, `l9 = 86000` (loss isolated!), `l12 = 2640`, `refund_or_owed = -140` |
| `fixtures/states/2025/pa/pa-high-earner-unsupported.toml` | Single PA resident, W-2 `$420,000`, `pa.other_state_credit_claimed = true` | `pa.summary.agi = 420000`, `expected_unsupported = ["pa.other_state_credit"]` |

## Changes from prior year

- **Tax Rate & Schedule SP Tables (`pa40in` pp.21, 39; `pa40-schsp` p.6):** The flat `3.07%` rate and Schedule SP Eligibility Income Tables (`$6,500` / `$13,000` base + `$9,500` per dependent child) are unchanged for TY2025.
- **PA ABLE Annual Contribution Limit (`pa40in` p.21):** Updated to the 2025 federal gift tax exclusion of **`$19,000`** (up from `$18,000` in 2024).

## Open questions

- None for Tier 1 full-year resident scope (`pa40in` pp.8–24, 31–39).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `pa.residency = "full_year_resident"` defaults all optional Pennsylvania facts (`pa.estimated_payments`, `pa.other_state_credit_claimed`, `pa.local_tax_applicable`, `pa.use_tax`, `pa.sp.*`, `us.taxpayer.can_be_claimed_as_dependent`) cleanly, producing `pa.pa40.l12 = $0`, `pa.pa40.l21 = $0`, `pa.summary.total_tax = $0`, and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** Net tax after Schedule SP Tax Forgiveness is `tax(y) = gross(y) - round(gross(y) * sp_pct(y))` where `gross(y) = round(y * 3.07%)` is non-decreasing and `(1 - sp_pct(y))` is non-decreasing (`0% -> 10% -> ... -> 100%` as `y` crosses `$250` steps above `$6,500` Single / `$13,000` MFJ). Exhaustive whole-dollar verification across `$0..$16,000` (and Z3 `[flat_tax]` proofs for `3.07%`) confirms zero rounding dips (`tax(y + 1) >= tax(y)` everywhere) for both `single` and `mfj`.
- **Check 8 (`pa.scope` export refusal readiness):** `pa.scope` reads `pa.residency` (non-`full_year_resident`), `pa.other_state_credit_claimed`, `pa.unsupported.*`, `pa.local_tax_applicable` (informational only; does not trigger `Unsupported`), and unsupported 1099-R / Schedule UE/O/DC / C/E boundaries, emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W2c-Stage-B against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter pa-2025.toml`: 8/8 PA sources SHA-256 verified (`pa-dor.pa40in.2025`, `pa-dor.pa40.2025`, `pa-dor.pa40-schsp.2025`, `pa-dor.pa40-scha.2025`, `pa-dor.pa40-schb.2025`, `pa-dor.pa40-schd.2025`, `pa-dor.pit-guide-overview.2025`, `pa-dor.pit-guide-forgiveness.2025`).
- `pa-dor.pa40.2025.pdf`, `pa-dor.pa40in.2025.pdf` pp.4, 8–24, 31–32, 39 & `pa-dor.pa40-schsp.2025.pdf` pp.1–6: confirmed TY2025 flat `3.07%` rate, `$0` standard deduction/exemptions, `$33` filing threshold, 8 income classes with strict non-offsetting loss isolation (`Line 9`) and spousal loss isolation, `1099-DIV Box 2a` classification on `Line 3`, U.S. obligation interest exemption on `Line 2` (included in `Schedule SP` Line 2), Social Security & eligible retirement (`Code 7`/`3`/`4`) exemptions from both `PA-40` and `Schedule SP`, `Schedule SP` Tables 1 & 2 (`$6,500`/`$13,000` base + `$9,500` per dependent child, `$250` steps of `10%`), and `$19,000` PA ABLE / 529 contribution limits.
- `crates/t4a-states-2025/params/pa.toml` & `fixtures/states/2025/pa/*.toml`: verified `tomllib` parse, Z3 `[flat_tax]` proofs, exhaustive `$0..$16,000` Schedule SP monotonicity, federal-only `t4a check` across all 5 PA fixtures (0 unread facts, exact `us.*` matches), and hand-verified all PA line calculations.

# North Carolina Resident Individual Income Tax (Form D-400) — TY2025

| | |
|---|---|
| Form | `d400` (supported by `d400schs` Schedule S, `d400scha` Schedule A, and `d400tc` Tax Credits) |
| Sources | `nc-dor.d401.2025`, `nc-dor.d400.2025`, `nc-dor.d400-schs.2025`, `nc-dor.d400-scha.2025`, `nc-dor.d400tc.2025`, `nc-leg.gs105-153-7.2025`, `nc-leg.gs105-153-5.2025` |
| Author | Worker W2c-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W2c-Stage-B) |
| Scope | Tier 1 full-year resident monetary core: Federal AGI starting point (`D-400` Line 6), core Schedule S adjustments (state tax refund, U.S. government obligation interest, Social Security/Railroad Retirement benefits, non-NC municipal bond interest), NC Child Deduction (`Line 10a–10b` by filing status and FAGI tier), NC Standard Deduction (`$12,750` / `$25,500` / `$19,125`) or NC Schedule A Itemized Deductions, TY2025 flat `4.25%` tax (`Line 15`), NC withholding (`Line 20a–20b`), estimated payments (`Line 21a–b`), and summary nodes (`nc.summary.*`). Unsupported / explicit `Unsupported` boundaries: part-year/nonresident (`Schedule PN`), `D-400TC` credit for income taxes paid to another state, Bailey/Uniformed Services retirement deductions (`Schedule S` Lines 20–21 unless explicitly claimed/unsupported), bonus depreciation/§ 179/NOL/PTE/post-2023-01-01 IRC nonconformity adjustments (`D-401` p.17), and consumer use tax (`Line 18`) unless explicitly input. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nc.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `d400` (2025) p.2 |
| `nc.estimated_payments` | Money | 2025 NC estimated tax and extension payments | `register_tier1_resident_interview`; `d400` (2025) p.3, Lines 21a–b |
| `nc.other_state_credit_claimed` | Bool | Whether claiming `D-400TC` credit for income taxes paid to another state | `register_tier1_resident_interview`; `d400` (2025) p.3, Line 16 |
| `us.f1040.l11b`, `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b` if present, else `l11a`) | `d400` (2025) p.2, Line 6; `d401` (2025) p.13 |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `d400` (2025) p.2, Lines 1–5 |
| `us.dependents.ctc_count` | Integer | Number of qualifying children allowed a federal child tax credit under `IRC § 24` | `d400` (2025) p.2, Line 10a; `d401` (2025) p.13 |
| `us.sch1.l1` | Money | State or local income tax refund included in federal AGI | `d400-schs` (2025) p.2, Line 17; `d401` (2025) p.18 |
| `us.1099-int.*.box3` | Money | Interest from obligations of the United States or U.S. possessions included in FAGI | `d400-schs` (2025) p.2, Line 18; `d401` (2025) p.18 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits included in FAGI | `d400-schs` (2025) p.2, Line 19; `d401` (2025) p.18 |
| `us.w2.*.box15`, `.box17` | Text / Money | State postal code (`"NC"`) and NC income tax withheld | `d400` (2025) p.3, Lines 20a–b; `d401` (2025) p.14 |
| `us.1099-*.state` / withholding | Money | NC income tax withheld on Forms 1099 / W-2G matching `"NC"` | `d401` (2025) p.14 |
| `nc.muni_interest_non_nc` | Money | Interest from obligations of states other than NC (tax-exempt federally, added back on Sch S Line 1) | `d400-schs` (2025) p.2, Line 1 |
| `nc.mfs_spouse_itemizes` | Bool | For MFS filers, whether the other spouse claims itemized deductions (reduces NC standard deduction to `$0`) | `d401` (2025) p.14; `d400-scha` (2025) p.2 |
| `nc.itemized.*` | Money | Optional NC Schedule A itemized deductions (mortgage interest, real estate property tax, charity, medical, claim of right) | `d400-scha` (2025) p.2; `d401` (2025) p.20 |
| `nc.use_tax` | Money | NC Consumer Use Tax (Line 18; default `$0`) | `d400` (2025) p.3, Line 18; `d401` (2025) p.14 |
| `nc.unsupported.*` | Any | Escape-hatch marker for out-of-scope NC adjustments/credits | Engine boundary convention |

## Lines

All dollar amounts are rounded to the nearest whole dollar (drop `< $0.50`, round `$0.50`–`$0.99` up; `d401` p.4).

### Form D-400 Schedule S & Schedule A

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nc.d400schs.l1` | Interest from non-NC state obligations | `nc.muni_interest_non_nc` (default `$0`) | dollars | `d400-schs` (2025) p.2, Line 1; `G.S. 105-153.5(c)(1)` |
| `nc.d400schs.l16` | Total additions | Sum of `Schedule S` Part A Lines 1–15 (Tier 1: Line 1; non-zero Lines 2–14 trigger `Unsupported`) | dollars | `d400-schs` (2025) p.2, Line 16; `d401` (2025) pp.17–18 |
| `nc.d400schs.l17` | State or local income tax refund | `us.sch1.l1` | dollars | `d400-schs` (2025) p.2, Line 17; `d401` (2025) p.18 |
| `nc.d400schs.l18` | Interest from U.S. obligations | $\sum \text{us.1099-int.*.box3}$ | dollars | `d400-schs` (2025) p.2, Line 18; `d401` (2025) p.18 |
| `nc.d400schs.l19` | Taxable Social Security & RR benefits | `us.f1040.l6b` (+ any RR retirement benefits) | dollars | `d400-schs` (2025) p.2, Line 19; `d401` (2025) p.18 |
| `nc.d400schs.l41` | Total deductions | `l17 + l18 + l19` (Lines 20–39 out of scope unless supported) | dollars | `d400-schs` (2025) p.2, Line 41; `d401` (2025) pp.18–20 |
| `nc.d400scha.l5` | Mortgage interest & real estate taxes (capped) | `min(nc.itemized.mortgage_interest + min(nc.itemized.property_taxes, $10,000 / $5,000 MFS), $20,000)` | dollars | `d400-scha` (2025) p.2, Lines 1–5; `d401` (2025) p.20 |
| `nc.d400scha.l10` | Total NC itemized deductions | `l5 + charity + max(0, medical - 7.5% * FAGI) + (claim_of_right > $3,000 ? claim_of_right : max(0, claim_of_right - 2% * FAGI))` | dollars | `d400-scha` (2025) p.2, Lines 6–10; `d401` (2025) p.20 |

### Form D-400 Page 1 & Page 2 (`Lines 6–34`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nc.d400.l6` | Federal adjusted gross income | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `d400` (2025) p.2, Line 6; `d401` (2025) p.13 |
| `nc.d400.l7` | Additions to federal AGI | `nc.d400schs.l16` | dollars | `d400` (2025) p.2, Line 7 |
| `nc.d400.l8` | Add Lines 6 and 7 | `nc.d400.l6 + nc.d400.l7` | dollars | `d400` (2025) p.2, Line 8 |
| `nc.d400.l9` | Deductions from federal AGI | `nc.d400schs.l41` | dollars | `d400` (2025) p.2, Line 9 |
| `nc.d400.l10a` | Number of qualifying children | `us.dependents.ctc_count` (`IRC § 24`) | integer | `d400` (2025) p.2, Line 10a; `d401` (2025) p.13 |
| `nc.d400.l10b` | Child deduction | `nc.d400.l10a * table_amount(us.filing_status, nc.d400.l6)` (see Child Deduction Table below) | dollars | `d400` (2025) p.2, Line 10b; `d401` (2025) p.13 |
| `nc.d400.l11` | NC standard or itemized deductions | `max(nc_std_deduction, nc.d400scha.l10)` (or `nc.d400scha.l10` if `mfs` & spouse itemizes). `nc_std_deduction`: `$12,750` (`single`/`mfs` no spouse itemize), `$0` (`mfs` spouse itemizes or ineligible for fed std ded), `$19,125` (`hoh`), `$25,500` (`mfj`/`qss`). No extra 65+/blind amount. | dollars | `d400` (2025) p.2, Line 11; `d401` (2025) p.14; `G.S. 105-153.5(a)(1)` |
| `nc.d400.l12a` | Add Lines 9, 10b, and 11 | `nc.d400.l9 + nc.d400.l10b + nc.d400.l11` | dollars | `d400` (2025) p.2, Line 12a |
| `nc.d400.l12b` | Subtract Line 12a from Line 8 | `nc.d400.l8 - nc.d400.l12a` | dollars | `d400` (2025) p.2, Line 12b |
| `nc.d400.l14` | North Carolina taxable income | `nc.d400.l12b` (full-year resident) | dollars | `d400` (2025) p.2, Line 14; `d401` (2025) p.14 |
| `nc.d400.l15` | North Carolina income tax | `max(0, nc.d400.l14) * 4.25%` (`0.0425`) | dollars | `d400` (2025) p.2, Line 15; `d401` (2025) p.14; `G.S. 105-153.7(a)` |
| `nc.d400.l16` | Tax credits (`D-400TC`) | `$0` in Tier 1 (if `nc.other_state_credit_claimed`, emit `Unsupported` ID `nc.other_state_credit`) | dollars | `d400` (2025) p.3, Line 16; `d401` (2025) pp.14, 22–24 |
| `nc.d400.l17` | Net tax after credits | `max(0, nc.d400.l15 - nc.d400.l16)` | dollars | `d400` (2025) p.3, Line 17 |
| `nc.d400.l18` | Consumer use tax | `nc.use_tax` (default `$0`) | dollars | `d400` (2025) p.3, Line 18; `d401` (2025) p.14 |
| `nc.d400.l19` | Total tax | `nc.d400.l17 + nc.d400.l18` | dollars | `d400` (2025) p.3, Line 19 |
| `nc.d400.l20a` | Taxpayer NC tax withheld | Taxpayer `W-2` / `1099` NC withholding (or combined single-payer `"NC"` withholding) | dollars | `d400` (2025) p.3, Line 20a; `d401` (2025) p.14 |
| `nc.d400.l20b` | Spouse NC tax withheld | Spouse `W-2` / `1099` NC withholding (if MFJ) | dollars | `d400` (2025) p.3, Line 20b |
| `nc.d400.l23` | Total payments | `l20a + l20b + l21a + l21b + l21c + l21d + l22` | dollars | `d400` (2025) p.3, Line 23 |
| `nc.d400.l25` | Net payments | `nc.d400.l23 - nc.d400.l24` | dollars | `d400` (2025) p.3, Line 25 |
| `nc.d400.l26a` | Tax due | `max(0, nc.d400.l19 - nc.d400.l25)` | dollars | `d400` (2025) p.3, Line 26a |
| `nc.d400.l28` | Overpayment | `max(0, nc.d400.l25 - nc.d400.l19)` | dollars | `d400` (2025) p.3, Line 28 |
| `nc.d400.l34` | Amount to be refunded | `nc.d400.l28 - sum(l29..l32)` | dollars | `d400` (2025) p.3, Line 34 |
| `nc.summary.agi` | Summary AGI | `nc.d400.l6` (or `l8 - l9`) | dollars | `d400` (2025) p.2, Line 6 |
| `nc.summary.total_tax` | Summary total tax | `nc.d400.l19` | dollars | `d400` (2025) p.3, Line 19 |
| `nc.summary.refund_or_owed` | Summary refund (+) or owed (-) | `nc.d400.l25 - nc.d400.l19` | dollars | `d400` (2025) p.3, Lines 26a, 28 |
| `nc.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year (`Schedule PN`), `nc.other_state_credit_claimed`, `nc.unsupported.*`, and unmodeled post-2023-01-01 IRC nonconformity items | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **TY2025 Child Deduction Table (`d401` p.13; `G.S. 105-153.5(a1)`):**
   Based on `us.filing_status` and **Federal AGI (`nc.d400.l6`)**, per qualifying child (`IRC § 24`, `nc.d400.l10a`):
   - **MFJ / QSS:** `<= $40,000`: `$3,000`; `> $40,000–$60,000`: `$2,500`; `> $60,000–$80,000`: `$2,000`; `> $80,000–$100,000`: `$1,500`; `> $100,000–$120,000`: `$1,000`; `> $120,000–$140,000`: `$500`; `> $140,000`: `$0`.
   - **HOH:** `<= $30,000`: `$3,000`; `> $30,000–$45,000`: `$2,500`; `> $45,000–$60,000`: `$2,000`; `> $60,000–$75,000`: `$1,500`; `> $75,000–$90,000`: `$1,000`; `> $90,000–$105,000`: `$500`; `> $105,000`: `$0`.
   - **Single / MFS:** `<= $20,000`: `$3,000`; `> $20,000–$30,000`: `$2,500`; `> $30,000–$40,000`: `$2,000`; `> $40,000–$50,000`: `$1,500`; `> $50,000–$60,000`: `$1,000`; `> $60,000–$70,000`: `$500`; `> $70,000`: `$0`.
2. **IRC Conformity Date (`d401` p.17):**
   - North Carolina's IRC conformity date for TY2025 is **January 1, 2023**. Federal reconciliation act (`P.L. 119-21` / "OBBBA") deductions on Federal Schedule 1-A (senior enhanced deduction, tips, overtime, car loan interest) are below Federal AGI (`Line 13b`) and do **not** reduce Federal AGI (`Line 11a`/`11b`), so they automatically do not flow into NC taxable income. If a taxpayer has post-2023-01-01 federal provisions that alter Federal AGI itself (e.g., § 179/bonus changes), `nc.scope` / Schedule S must flag or adjust rather than silently accept.
3. **No Extra Age-65+ or Blind Standard Deduction (`d401` p.14):**
   - Unlike federal Form 1040, North Carolina grants **no** additional standard deduction for age 65+ or blindness.
4. **NC Retirement Deductions (`d401` pp.18–19):**
   - Private pensions, IRAs, and out-of-state government pensions are **taxable** in North Carolina. Only **Bailey Settlement** vested NC/local/federal retirees (5+ years creditable service as of Aug. 12, 1989; `Schedule S Line 20`) and **20+ year / medically retired U.S. Uniformed Services** retirees (`Schedule S Line 21`) qualify for retirement deduction. Both require documentation and are out-of-scope (`Unsupported`) in Tier 1 unless explicitly extended.
5. **Social Security & U.S. Obligations (`d401` p.18):**
   - Title 2 Social Security benefits (`us.f1040.l6b`) and interest from direct U.S. obligations (`us.1099-int.*.box3`) are 100% deductible on `Schedule S` Lines 19 and 18.
6. **Out-of-Scope `Unsupported` Boundaries:**
   - Part-year / nonresident allocation (`Schedule PN`, `nc.residency != full_year_resident`).
   - Other-state tax credit (`Form D-400TC`, `nc.other_state_credit_claimed` -> `nc.other_state_credit`).
   - NC Net Operating Loss (`Form NC-NOL`), Taxed PTE (`Line 14`/`38`), Bailey/Uniformed Services retirement (`Lines 20–21`), and bonus depreciation/§ 179 addbacks/deductions.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/nc/nc-single-w2.toml` | Single NC resident, W-2 `$72,750`, NC withheld `$2,600` | `nc.d400.l6 = 72750`, `l11 = 12750`, `l14 = 60000`, `l15 = 2550`, `refund_or_owed = 50` |
| `fixtures/states/2025/nc/nc-mfj-dependents.toml` | MFJ NC residents, W-2 `$75,000` (NC wh `$2,000`), 2 CTC children | `nc.d400.l6 = 75000`, `l10a = 2`, `l10b = 4000`, `l11 = 25500`, `l14 = 45500`, `l15 = 1934`, `refund_or_owed = 66` |
| `fixtures/states/2025/nc/nc-senior-retirement.toml` | Single NC resident age 68, 1099-R Code 7 `$30,000` (NC wh `$800`), SSA-1099 `$24,000` | `us.f1040.l6b = 11300`, `nc.d400.l6 = 41300`, `l9 = 11300`, `l11 = 12750`, `l14 = 17250`, `l15 = 733`, `refund_or_owed = 67` |
| `fixtures/states/2025/nc/nc-investor-treasury.toml` | Single NC resident, W-2 `$60,000` (NC wh `$2,800`), 1099-INT box1 `$1,500` + box3 `$3,500`, 1099-DIV `$2,000`, LTCG `$12,000` | `nc.d400.l6 = 79000`, `l9 = 3500`, `l11 = 12750`, `l14 = 62750`, `l15 = 2667`, `refund_or_owed = 133` |
| `fixtures/states/2025/nc/nc-high-earner-unsupported.toml` | Single NC resident, W-2 `$400,000`, `nc.other_state_credit_claimed = true` | `nc.summary.agi = 400000`, `expected_unsupported = ["nc.other_state_credit"]` |

## Changes from prior year

- **Tax Rate (`G.S. 105-153.7(a)`; `d401` p.14):** Individual income tax flat rate decreased from **`4.5%`** (TY2024) to **`4.25%`** (TY2025).
- **Standard Deduction & Child Deduction (`d401` pp.13–14):** Standard deduction remains `$12,750` (Single/MFS) / `$19,125` (HOH) / `$25,500` (MFJ/QSS), and the Child Deduction tiers remain unchanged.
- **OBBBA Nonconformity Notice (`d401` p.17):** Explicitly clarifies NC's Jan. 1, 2023 IRC conformity date does not adopt 2025 federal reconciliation act changes (`Schedule 1-A`, etc.).

## Open questions

- None for Tier 1 full-year resident scope (`d401` pp.13–20; `G.S. 105-153.5`, `105-153.7`).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `nc.residency = "full_year_resident"` defaults all optional North Carolina facts (`nc.estimated_payments`, `nc.other_state_credit_claimed`, `nc.muni_interest_non_nc`, `nc.mfs_spouse_itemizes`, `nc.itemized.*`, `nc.use_tax`) to `$0` / `false`, producing `nc.summary.total_tax = $0` and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** `max(0, taxable) * 4.25%` is monotonically non-decreasing across `$0..$1,000,000` of W-2 wages for both `single` and `mfj` (verified in Z3 via `formal/z3/verify_brackets.py`).
- **Check 8 (`nc.scope` export refusal readiness):** `nc.scope` reads `nc.residency` (non-`full_year_resident`), `nc.other_state_credit_claimed`, `nc.unsupported.*`, and out-of-scope Schedule S adjustments, emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W2c-Stage-B against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter nc-2025.toml`: 7/7 NC sources SHA-256 verified (`nc-dor.d401.2025`, `nc-dor.d400.2025`, `nc-dor.d400-schs.2025`, `nc-dor.d400-scha.2025`, `nc-dor.d400tc.2025`, `nc-leg.gs105-153-7.2025`, `nc-leg.gs105-153-5.2025`).
- `nc-dor.d401.2025.pdf` pp.4, 13–15, 17–20, 22–24 & `nc-leg.gs105-153-{5,7}.2025.html`: confirmed TY2025 `4.25%` flat rate, NC standard deductions (`$12,750` / `$25,500` / `$19,125` / `$0` MFS spouse itemizing), Child Deduction Table tiers, Jan. 1, 2023 IRC conformity (OBBBA Schedule 1-A excluded), Social Security & U.S. obligations exemptions, Bailey/Uniformed Services `Unsupported` boundary, and Schedule A `$10,000`/`$5,000` real estate property tax sub-cap + `$20,000` mortgage/property tax cap + `$3,000` Claim of Right threshold (added to `params/nc.toml` and spec).
- `fixtures/states/2025/nc/nc-high-earner-unsupported.toml`: caught and fixed `"us.f1040.l12e"` expectation (`"15750"` -> `"17000"`) via federal-only `t4a check` because W-2 box 17 (`$17,000` NC tax withheld) exceeds the `$15,750` federal standard deduction under OBBBA `$40k` SALT cap. All 5 NC fixtures pass federal-only `t4a check` with 0 unread facts.

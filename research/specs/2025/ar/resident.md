# Arkansas Form AR1000F: Full Year Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `ar1000f` (and `ar1000d`, `ar1000adj`) |
| Sources | `ardfa.ar1000f.2025`, `ardfa.i1000f.2025`, `ardfa.taxbrackets.2025`, `ardfa.taxtables.2025`, `ardfa.whatsnew.2025`, `ardfa.ar1000adj.2025`, `ardfa.iar1000adj.2025`, `ardfa.ar1000d.2025`, `ardfa.ar3.2025`, `ardfa.aroi_inst.2025` |
| Author | Worker W4a-A, 2026-11-21 |
| Verifier | Antigravity (`subagent-W4a-Stage-B-AL-AR-DE-Verifier`), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `ardfa.ar1000f.2025`, `ardfa.i1000f.2025`, `ardfa.taxbrackets.2025`, `ardfa.taxtables.2025` (Low Income + 948/948 Regular Tax Table rows verified), `ardfa.ar1000adj.2025`, `ardfa.iar1000adj.2025`, `ardfa.ar1000d.2025`, `ardfa.ar3.2025`, `ardfa.aroi_inst.2025`, `crates/t4a-states-2025/params/ar.toml`, Z3 `[tax_brackets]`, `$94,701` recapture cliff (`formal/z3/known_cliffs.toml`), W-2 monotonicity (`$0..$1M`), conformance readiness (`Check 3` & `Check 8`), and all 6 `ar` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Partially supported (Tier 1 full-year resident core): Arkansas Gross Income starting point (`Form AR1000F` Lines 8–23, NOT Federal AGI), W-2 wages (`Line 8`), taxable interest & dividends (`Lines 10–11`, excluding U.S. obligations and Arkansas municipal obligations), alimony received (`Line 12`), Schedule C/E/F net income (`Lines 13, 19, 20`), `Form AR1000D` capital gains (`Line 14`: 50% exclusion on net LTCG up to `$10,000,000` and 100% exclusion on net capital gain over `$10,000,000`, with `$3,000` / `$1,500` MFS loss cap), retirement distributions (`Lines 16–18`: 100% Social Security / Railroad Retirement / military retirement exemption; `$6,000` per-taxpayer exemption on employer pension plans and qualified traditional IRA distributions age 59½+ reduced by military retirement exemption), taxable unemployment compensation (`Line 21`), `AR1000ADJ` Tier 1 adjustments (IRA, HSA, student loan interest, early withdrawal penalty, alimony paid, SE health insurance, AR 529 tuition savings up to `$5,000` per taxpayer), TY2025 indexed Standard Deduction (`$2,470` Single/HOH/MFS/QSS; `$4,940` MFJ), Regular Tax Table (`0% / 2% / 3% / 3.4% / 3.9%` indexed brackets with `$94,701–$97,800` lower-bracket recapture and `$3,809 + 3.9%` over `$100,000`) and Low Income Tax Tables (`Line 26`), `$29` Personal Tax Credits (`Lines 7A–7C`, `Line 34`: self, spouse, age 65+, 65 Special, blind, deaf, HOH/QSS, and dependents), Arkansas W-2 & 1099/K-1 withholding (`Lines 39A–39B`) and estimated payments (`Line 40`), and Refund / Amount Due (`Lines 47–51`). Unsupported (must emit `Unsupported` diagnostic): part-year/nonresident (`Form AR1000NR`), `AR1000F` Status 4 MFS on Same Return (`Column B`), `Form AR3` itemized deductions (`Line 27`), `Form AR-OI` depreciation/PET adjustments (`Line 22` if non-zero), Texarkana border city exemption (`AR1000ADJ Line 1`), `Form AR1000TD` lump-sum averaging (`Line 31`), `Line 32` Form 5329 10% additional tax, `Form AR2441` child care credit (`Lines 35, 43`), `Form AR1000TC` other state / business credits (`Line 36`), `Form AR1000CO` check-offs (`Line 49`), and `Form AR2210`/`AR2210A` underestimate penalty (`Lines 52A–52B`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ar.residency` | Choice | `full_year_resident`, `part_year_resident`, or `nonresident` | `ardfa.i1000f.2025` pp.9–10 |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `ardfa.ar1000f.2025` p.1 Lines 1–6 |
| `ar.mfs_same_return` | Boolean | Filing Status 4 (MFS on Same Return, Column B) vs Status 5 (Different Returns); default `false` | `ardfa.ar1000f.2025` p.1 Lines 4–5 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Date of birth (age 65+ on Jan 1, 2026 for `$29` credit; age 59½+ for Line 18 IRA `$6,000` exclusion) | `ardfa.i1000f.2025` pp.11–13 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Boolean | Blind status on Dec 31, 2025 (`$29` credit each) | `ardfa.ar1000f.2025` p.1 Line 7A; `ardfa.i1000f.2025` p.12 |
| `ar.taxpayer.deaf` / `ar.spouse.deaf` | Boolean | Deaf status on Dec 31, 2025 (`$29` credit each; default `false`) | `ardfa.ar1000f.2025` p.1 Line 7A; `ardfa.i1000f.2025` p.12 |
| `us.dependents.count` | Integer | Number of qualifying dependents (`Line 7B`, `$29` each) | `ardfa.ar1000f.2025` p.1 Line 7B; `ardfa.i1000f.2025` pp.9, 12 |
| `us.w2.*.box1` / `box15` / `box16` / `box17` | Money / String | Wages, state code `"AR"`, AR wages, and AR W-2 withholding (`Line 39A`) | `ardfa.ar1000f.2025` pp.2–3 Lines 8, 39A |
| `ar.active_duty_military_pay` | Money | Exempt U.S. active-duty military pay reported on `Line 9` (default `$0`) | `ardfa.ar1000f.2025` p.2 Line 9; `ardfa.i1000f.2025` p.12 |
| `us.1099-int.*.box1` / `box3` | Money | Total interest and exempt U.S. obligation interest | `ardfa.i1000f.2025` pp.10, 13 |
| `ar.non_ar_muni_interest` | Money | Interest from non-Arkansas state/municipal bonds (taxable in AR; default `$0`) | `ardfa.i1000f.2025` p.10 #7 |
| `us.1099-div.*.box1a` | Money | Ordinary dividends | `ardfa.i1000f.2025` p.13 Line 11 |
| `us.schd.l15` / `us.schd.l7` | Derived federal nodes | Net long-term and net short-term capital gain/loss (for `Form AR1000D` 50% / >`$10M` 100% exclusion) | `ardfa.ar1000d.2025`; `ardfa.i1000f.2025` p.13 |
| `us.1099-r.*` | Document | Retirement distributions (Box 1, Box 2a, Box 7 distribution code, state `"AR"` withholding `Line 39B`) | `ardfa.ar1000f.2025` pp.2–3 Lines 16–18B, 39B |
| `ar.military_retirement_taxpayer` / `spouse` | Money | Exempt uniformed services military retirement (`Line 17`; reduces `$6,000` Line 18 exclusion dollar-for-dollar) | `ardfa.i1000f.2025` p.13 Line 17 |
| `us.f1040.l7a` / `us.sch1.l7` / `us.schc.l31` / `us.sch1.l5` / `us.schf.l34` | Derived federal nodes | Capital gain/loss, unemployment compensation (`Line 21`, taxable in AR), Schedule C/E/F, alimony received | `ardfa.i1000f.2025` pp.13–14 |
| `ar.adj.l2.tuition_529` | Money | Arkansas Tax Deferred Tuition Savings Program contributions (capped `$5,000` per taxpayer; default `$0`) | `ardfa.ar1000adj.2025` Line 2; `ardfa.iar1000adj.2025` p.1 |
| `ar.itemizes_deductions` | Boolean | Elects `Form AR3` itemized deductions (default `false`) | `ardfa.ar1000f.2025` p.2 Line 27; `ardfa.i1000f.2025` p.14 |
| `ar.f1000f.l26.table_choice` | Choice | `"auto"` (default: selects Low Income Tax Table when eligible and lower than Regular Tax Table), `"regular"`, or `"low_income"` | `ardfa.i1000f.2025` p.14 Line 26; `ardfa.taxtables.2025` pp.1–3 |
| `ar.estimated_payments` | Money | 2025 AR estimated payments + extension payments (`Lines 40–41`; default `$0`) | `ardfa.ar1000f.2025` p.3 Lines 40–41 |
| `ar.other_state_credit_claimed` | Boolean | Claiming `Form AR1000TC` credit for tax paid to another state (default `false`) | `ardfa.i1000f.2025` p.15 Line 36 |
| `ar.border_city_exemption` | Boolean | Claiming Texarkana border city exemption (`AR1000ADJ Line 1`; default `false`) | `ardfa.iar1000adj.2025` p.1 Line 1 |
| `ar.aroi_adjustments_nonzero` | Boolean | Has `Form AR-OI` depreciation/PET/other adjustments (default `false`) | `ardfa.i1000f.2025` pp.6, 13–14 |

## Lines

### Form AR1000F Page 1 — Filing Status & Personal Tax Credits

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ar.f1000f.l1..l6` | Filing Status | Maps `us.filing_status`: `single` -> `1`, `mfj` -> `2`, `hoh` -> `3`, `mfs` -> `5` (`4` if `ar.mfs_same_return`, `Unsupported`), `qss` -> `6` | enum | `ardfa.ar1000f.2025` p.1 Lines 1–6; `ardfa.i1000f.2025` pp.11–12 |
| `ar.f1000f.l7a` | Personal Tax Credits | `boxes_checked * $29`: Yourself (`1`) + Spouse (`1` if `mfj`) + HOH/SS (`1` if `hoh`/`qss`) + 65+ (`1` per spouse age 65+ on 1/1/2026) + 65 Special (`1` per spouse age 65+ NOT claiming Line 18 retirement exclusion) + Blind (`1` per blind spouse) + Deaf (`1` per deaf spouse) | dollars | `ardfa.ar1000f.2025` p.1 Line 7A; `ardfa.i1000f.2025` p.12 |
| `ar.f1000f.l7b` | Dependent Tax Credits | `us.dependents.count * $29` | dollars | `ardfa.ar1000f.2025` p.1 Line 7B; `ardfa.i1000f.2025` p.12 |
| `ar.f1000f.l7c` | Total Personal Tax Credits | `l7a + l7b` -> flows to `ar.f1000f.l34` | dollars | `ardfa.ar1000f.2025` p.1 Line 7C |

### Form AR1000F Page 2 — Income, AGI, Deductions, Tax & Credits

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ar.f1000f.l8` | Wages, salaries, tips, etc. | `round_dollars(sum_ar_w2_wages - ar.active_duty_military_pay)` | dollars | `ardfa.ar1000f.2025` p.2 Line 8; `ardfa.i1000f.2025` p.12 |
| `ar.f1000f.l10` | Interest income | `round_dollars(sum(1099-int.box1) + ar.non_ar_muni_interest)` (`1099-int.box3` U.S. obligations are exempt and excluded) | dollars | `ardfa.ar1000f.2025` p.2 Line 10; `ardfa.i1000f.2025` pp.10, 13 |
| `ar.f1000f.l11` | Dividend income | `round_dollars(sum(1099-div.box1a))` | dollars | `ardfa.ar1000f.2025` p.2 Line 11; `ardfa.i1000f.2025` p.13 |
| `ar.f1000f.l12` | Alimony received | `round_dollars(us.sch1.l2a)` | dollars | `ardfa.ar1000f.2025` p.2 Line 12 |
| `ar.f1000f.l13` | Business or professional income | `round_dollars(us.schc.l31)` | dollars | `ardfa.ar1000f.2025` p.2 Line 13 |
| `ar.f1000f.l14` | Capital gains (losses) (`AR1000D`) | `ar.ar1000d.l12` (ST gain/loss 100%, net LTCG after ST loss capped at `$10,000,000` * `50%`, gain above `$10,000,000` 100% exempt; net capital loss capped at `-$3,000` / `-$1,500` MFS) | dollars | `ardfa.ar1000f.2025` p.2 Line 14; `ardfa.ar1000d.2025` |
| `ar.f1000f.l15` | Other gains or (losses) (Form 4797) | `round_dollars(us.sch1.l4)` | dollars | `ardfa.ar1000f.2025` p.2 Line 15 |
| `ar.f1000f.l16` | Non-qualified IRA & taxable annuities | Non-exempt early/premature retirement distributions not qualifying for Line 18 exclusion | dollars | `ardfa.ar1000f.2025` p.2 Line 16; `ardfa.i1000f.2025` p.13 |
| `ar.f1000f.l18a` / `l18b` | Primary / Spouse Employer Pension & Qualified IRA | For each spouse: `max(0, round_dollars(qual_pension_ira_taxable) - remaining_6000_excl)` where `remaining_6000_excl = max(0, $6,000 - military_retirement_exempt)` | dollars | `ardfa.ar1000f.2025` p.2 Lines 18A–18B; `ardfa.i1000f.2025` pp.11, 13 |
| `ar.f1000f.l19` | Rents, royalties, partnerships, estates, trusts | `round_dollars(us.sch1.l5)` (`us.sche.l26` / `us.sche.l41`) | dollars | `ardfa.ar1000f.2025` p.2 Line 19 |
| `ar.f1000f.l20` | Farm income | `round_dollars(us.schf.l34)` | dollars | `ardfa.ar1000f.2025` p.2 Line 20 |
| `ar.f1000f.l21` | Unemployment | `round_dollars(us.sch1.l7)` (taxable in Arkansas) | dollars | `ardfa.ar1000f.2025` p.2 Line 21; `ardfa.i1000f.2025` p.14 |
| `ar.f1000f.l22` | Other income / depreciation differences (`AR-OI`) | `$0` in Tier 1 (`Unsupported` if `ar.aroi_adjustments_nonzero` or bonus depreciation difference) | dollars | `ardfa.ar1000f.2025` p.2 Line 22; `ardfa.i1000f.2025` p.14 |
| `ar.f1000f.l23` | TOTAL INCOME | `l8 + l10 + l11 + l12 + l13 + l14 + l15 + l16 + l18a + l18b + l19 + l20 + l21 + l22` | dollars | `ardfa.ar1000f.2025` p.2 Line 23 |
| `ar.f1000f.l24` | TOTAL ADJUSTMENTS (`AR1000ADJ`) | `ar.adj.l19` (AR 529 + IRA + HSA + student loan interest + SE health + Keogh/SEP + early withdrawal penalty + alimony paid) | dollars | `ardfa.ar1000f.2025` p.2 Line 24; `ardfa.ar1000adj.2025` |
| `ar.f1000f.l25` | ADJUSTED GROSS INCOME | `l23 - l24` | dollars | `ardfa.ar1000f.2025` p.2 Line 25 |
| `ar.f1000f.l27` | Standard or Itemized Deductions | If Low Income Table used: `$0`; else if `ar.itemizes_deductions`: `Unsupported`; else `min(max(0, l25), $2,470 or $4,940 MFJ)` | dollars | `ardfa.ar1000f.2025` p.2 Line 27; `ardfa.i1000f.2025` p.14 |
| `ar.f1000f.l28` | NET TAXABLE INCOME | `max(0, l25 - l27)` | dollars | `ardfa.ar1000f.2025` p.2 Line 28 |
| `ar.f1000f.l29` / `l30` | TAX / Combined Tax | If Low Income Table selected & eligible: Low Income Table lookup on `l25`; else Regular Tax Table on `l28` (`0%/2%/3%/3.4%/3.9%` midpoint formula up to `$94,700`; `$94,701–$100,000` recapture subtraction `$399.30` -> `$89.30`; `>$100,000`: `$3,809 + 3.9% * (l28 - 100000)`) | dollars | `ardfa.ar1000f.2025` p.2 Lines 29–30; `ardfa.taxbrackets.2025`; `ardfa.taxtables.2025` |
| `ar.f1000f.l31..l32` | Lump-sum averaging (`AR1000TD`) & F5329 10% tax | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `ardfa.ar1000f.2025` p.2 Lines 31–32 |
| `ar.f1000f.l33` | TOTAL TAX | `l30 + l31 + l32` | dollars | `ardfa.ar1000f.2025` p.2 Line 33 |
| `ar.f1000f.l34` | Personal tax credit(s) | `l7c` | dollars | `ardfa.ar1000f.2025` p.2 Line 34 |
| `ar.f1000f.l35..l36` | Child Care Credit (`AR2441`) & Other Credits (`AR1000TC`) | `$0` in Tier 1 (`Unsupported` if claimed) | dollars | `ardfa.ar1000f.2025` p.2 Lines 35–36 |
| `ar.f1000f.l37` | TOTAL CREDITS | `l34 + l35 + l36` | dollars | `ardfa.ar1000f.2025` p.2 Line 37 |
| `ar.f1000f.l38` | NET TAX | `max(0, l33 - l37)` | dollars | `ardfa.ar1000f.2025` p.2 Line 38 |

### Form AR1000F Page 3 — Payments, Overpayment & Amount Due

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ar.f1000f.l39a` | Arkansas income tax withheld on W-2s/W-2Gs | `round_dollars(sum_state_w2_withholding("AR"))` | dollars | `ardfa.ar1000f.2025` p.3 Line 39A; `ardfa.i1000f.2025` p.6 |
| `ar.f1000f.l39b` | Arkansas income tax withheld on 1099s / AR-K1s | `round_dollars(sum_state_1099_withholding("AR"))` | dollars | `ardfa.ar1000f.2025` p.3 Line 39B; `ardfa.i1000f.2025` p.6 |
| `ar.f1000f.l40..l43` | Estimated tax, extension, previous payments, Early Childhood | `round_dollars(ar.estimated_payments)` (`l42 = 0`, `l43 = 0` in Tier 1) | dollars | `ardfa.ar1000f.2025` p.3 Lines 40–43 |
| `ar.f1000f.l44..l46` | Total / Adjusted Total Payments | `l39a + l39b + l40 + l41 + l42 + l43` | dollars | `ardfa.ar1000f.2025` p.3 Lines 44–46 |
| `ar.f1000f.l47` | OVERPAYMENT | `max(0, l46 - l38)` | dollars | `ardfa.ar1000f.2025` p.3 Line 47 |
| `ar.f1000f.l48..l49` | Applied to 2026 est. tax & Check-Off contributions | `min(l47, round_dollars(ar.f1000f.l48.apply_to_estimated_tax))`; `l49 = 0` in Tier 1 | dollars | `ardfa.ar1000f.2025` p.3 Lines 48–49 |
| `ar.f1000f.l50` | REFUND | `max(0, l47 - l48 - l49)` | dollars | `ardfa.ar1000f.2025` p.3 Line 50 |
| `ar.f1000f.l51` | TAX DUE | `max(0, l38 - l46)` | dollars | `ardfa.ar1000f.2025` p.3 Line 51 |
| `ar.f1000f.l52c` | TOTAL DUE | `l51 + l52b` (`l52b = 0` in Tier 1) | dollars | `ardfa.ar1000f.2025` p.3 Line 52C |

## Conditions and edge cases

1. **TY2025 Indexed Brackets & Bracket Recapture (`ardfa.taxbrackets.2025` pp.1–2; `ardfa.taxtables.2025` pp.26–30)**:
   - Under Act 1 of 2024 2nd Ex. Sess. and TY2025 DFA inflation indexing, the progressive marginal brackets are:
     - `$0 – $5,599`: `0.00%`
     - `$5,600 – $11,199`: `2.00%` (minus `$111.98`)
     - `$11,200 – $15,999`: `3.00%` (minus `$223.97`)
     - `$16,000 – $26,399`: `3.40%` (minus `$287.97`)
     - `$26,400 – $94,700`: `3.90%` (minus `$419.96`)
   - **Recapture Cliff & Phase-Out (`$94,701 – $100,000`)**: At `$94,701`, Arkansas phases out the benefit of the lower brackets via a jump in subtraction from `$419.96` to `$399.30` (causing a `$25` tax cliff from `$3,271` at `$94,700` to `$3,296` at `$94,701`), then steps the subtraction down by `$10.00` per `$100` bracket through `$97,800` (`$99.30`) and `$89.30` for `$97,801–$100,000` (`$3,809` at `$99,901–$100,000`). Above `$100,000`, tax is **`$3,809 + 3.9% * (TI - $100,000)`** rounded to whole dollars.
   - Regular Tax Table midpoint convention: `$100` intervals (`[5600, 5700)` -> `$5,650`, shifting to `[75001, 75101)` at `$75,001` where `$74,900–$75,000` is the boundary bucket; `ardfa.taxtables.2025` pp.26–30).
2. **Low Income Tax Tables vs Regular Tax Table (`ardfa.taxtables.2025` pp.1–3; `ardfa.i1000f.2025` p.14)**:
   - Available only to Status `1` (`<= $17,500` AGI; `$0` tax up to `$14,643`), Status `3`/`6` (`<= $25,300` with `0–1` dep / `<= $29,000` with `2+` dep; `$0` up to `$20,820` / `$24,818`), and Status `2` (`<= $29,000` with `0–1` dep / `<= $36,100` with `2+` dep; `$0` up to `$24,695` / `$29,722`).
   - Prohibited if itemizing deductions, filing MFS (`4` or `5`), or claiming any exemption for military pay, military retirement, or employer pension/IRA (`Line 18`). When used, `Line 27 = $0` and tax is looked up on `Line 25` (AGI).
3. **Standard Deduction (`ardfa.i1000f.2025` p.14)**:
   - TY2025 indexed amounts: `$2,470` (`single`, `hoh`, `mfs`, `qss`) and `$4,940` (`mfj`), capped at `max(0, Line 25)` (Arkansas AGI). Does not apply to dependents (though independent of federal standard/itemized choice).
4. **Personal Credits (`$29`) & `65 Special` (`ardfa.ar1000f.2025` p.1; `ardfa.i1000f.2025` p.12)**:
   - `$29` per box: Taxpayer, Spouse (MFJ), HOH/QSS, Age 65+ on Jan 1, 2026, `65 Special` (Age 65+ AND not claiming Line 18 retirement exclusion), Blind, Deaf, and `$29` per dependent.
   - Note: *Additional Tax Credit for Qualified Individuals* (`AR1000TC Line 6`, `ardfa.i1000f.2025` p.21) provides `$60` stepping down to `$5` when `Line 28 <= $27,600` (`$120`..`$10` MFJ); Tier 1 documents this as an `AR1000TC` credit (do not trigger `Unsupported` at `$0` income so Check 3 passes cleanly).
5. **Retirement & Capital Gains Exclusions**:
   - **Social Security & Railroad Retirement**: 100% exempt (`ardfa.i1000f.2025` p.11 #8).
   - **Employer Pension / Qualified Traditional IRA (`Line 18A/B`)**: First `$6,000` per taxpayer exempt (`ardfa.i1000f.2025` pp.11, 13; age `59½+` for traditional IRA unless death/disability). Reduced dollar-for-dollar by military retirement exemption (`A.C.A. § 26-51-307(f)`).
   - **Capital Gains (`Form AR1000D`)**: 50% of net long-term capital gain (after short-term loss) up to `$10,000,000` is excluded, and **100%** of net capital gain exceeding `$10,000,000` is excluded (`Act 1488 of 2013`). Net capital loss limited to `$3,000` (`$1,500` MFS).
6. **Check 3 (`$0`-Income Readiness) & Check 8 (`ar.scope` Boundaries)**:
   - All optional flags default to `false` and optional money inputs to `$0`; at `$0` income, `ar.f1000f.l38 == $0` with zero `Error`/`Unsupported` diagnostics.
   - `ar.scope` emits `Unsupported` when `ar.residency != "full_year_resident"`, `ar.mfs_same_return == true`, `ar.itemizes_deductions == true` (`Form AR3`), `ar.other_state_credit_claimed == true` (`Form AR1000TC`), `ar.border_city_exemption == true`, `ar.aroi_adjustments_nonzero == true` (`Form AR-OI`), or any `ar.unsupported.*` trigger is active.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Bracket pamphlet Example 1 (`ardfa.taxbrackets.2025` p.2) | Regular Tax Table Net Taxable Income `$75,950` (`$75,900–$76,000` midpoint) | `$75,950 * 3.9% - $419.96 = $2,542.09 -> $2,542` |
| Bracket pamphlet Example 2 (`ardfa.taxbrackets.2025` p.2) | Regular Tax Table Net Taxable Income `$14,850` (`$14,800–$14,900` midpoint) | `$14,850 * 3.0% - $223.97 = $221.53 -> $222` |
| Synthetic single W-2 (`fixtures/states/2025/ar/ar-single-w2.toml`) | Single, age 35, W-2 wages `$75,000`, AR withheld `$2,200` | `ar.f1000f.l25` = `$75,000`, `l27` = `$2,470`, `l28` = `$72,530` (bucket `$72,500–$72,600`, midpoint `$72,550` -> `$2,409`), `l34` = `$29`, `l38` = `$2,380`, `l51` = `$180` |
| Synthetic MFJ + 2 dependents (`fixtures/states/2025/ar/ar-mfj-dependents.toml`) | MFJ, W-2 wages `$120,000`, 2 dependents, AR withheld `$3,800` | `l25` = `$120,000`, `l27` = `$4,940`, `l28` = `$115,060`, `l29` = `$4,396` (`$3,809 + round(15060 * 3.9% = 587.34 -> 587)`), `l34` = `$116` (`4 * $29`), `l38` = `$4,280`, `l51` = `$480` |

## Changes from prior year

- **Top marginal rate reduced to 3.9% (`ardfa.i1000f.2025` p.6; Act 1 of 2024 2nd Ex. Sess.)**: Top rate lowered from `4.4%` (prior law / initial 2024 rate) to `3.9%` for TY2025, with inflation-indexed brackets (`$0–$5,599` 0%, `$5,600–$11,199` 2%, `$11,200–$15,999` 3%, `$16,000–$26,399` 3.4%, `$26,400+` 3.9%) and `$94,701–$97,800` bracket recapture.
- **Standard deduction indexed (`ardfa.i1000f.2025` p.14)**: Increased to `$2,470` (`$4,940` MFJ) for TY2025.
- **Separate W-2 vs 1099/K-1 withholding lines (`ardfa.i1000f.2025` p.6)**: `Line 39A` reports W-2/W-2G withholding and `Line 39B` reports 1099-R/1099-PT/AR-K1 withholding.

## Open questions

- **Additional Tax Credit for Qualified Individuals (`ardfa.i1000f.2025` p.21; `Form AR1000TC Line 6`)**: Taxpayers with Net Taxable Income `<= $27,600` who file timely qualify for a `$5–$60` (`$10–$120` MFJ) nonrefundable credit on `AR1000TC Line 6`. Stage C may optionally implement this table directly when `Line 28 <= $27,600` (and `l30 > $0`) or keep `AR1000TC` gated on explicit election.
- **Federal Bonus Depreciation Nonconformity (`ardfa.ar1000d.2025`; `ardfa.i1000f.2025` pp.13, 20)**: Arkansas does not conform to federal bonus depreciation (IRC § 168(k)), and IRC § 179 conforms to Jan 1, 2022 (`$1,250,000` limit). Taxpayers with business/rental assets claiming bonus depreciation must use `Form AR-OI` (`ar.aroi_adjustments_nonzero = true` -> `Unsupported` in Tier 1).

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W4a-Stage-B-AL-AR-DE-Verifier`):**
  - **Sources (`research/sources/ar-2025.toml`):** `cargo xtask fetch-sources --filter ar-2025.toml` verified `10/10` `ardfa.*.2025` primary Arkansas sources against SHA-256 hashes in `$T4A_CACHE_DIR`. Note: `ardfa.whatsnew.2025` (`Whatsnew2025_1.pdf`) is DFA's *Sales Tax* What's New; actual TY2025 Individual Income Tax changes are verified in `ardfa.i1000f.2025` p.6 (`SPECIAL INFORMATION FOR TAX YEAR 2025`).
  - **Primary PDF & Parameter Audit (`crates/t4a-states-2025/params/ar.toml`):** Independently checked cached `ardfa.ar1000f.2025.pdf`, `ardfa.i1000f.2025.pdf` (pp.6, 9–15, 21), `ardfa.taxbrackets.2025.pdf`, `ardfa.ar1000d.2025.pdf`, `ardfa.ar1000adj.2025.pdf`, `ardfa.iar1000adj.2025.pdf`, and `ardfa.taxtables.2025.pdf` (all 5 Low Income Tax Tables pp.24–25 and `948/948` rows of the Regular Income Tax Table pp.26–30, `0` mismatches). Confirmed TY2025 `0%/2%/3%/3.4%/3.9%` indexed brackets, `$94,701–$97,800` lower-bracket recapture (`+$25` cliff at `$94,701`: `$3,271 -> $3,296`) and `$3,809 + 3.9%` over `$100,000`, `$2,470/$4,940` standard deduction, `$29` personal/dependent credits (`65 Special`), `50%` LTCG (`100% > $10M` on `AR1000D`), and `$6,000` pension/IRA exclusion (age 59½+, reduced by military retirement). Note: `ardfa.i1000f.2025` p.10 prints `$28,723` for MFJ 2+ dependents filing threshold while `ardfa.taxtables.2025` p.25 prints `$29,722` as the Low Income zero-tax ceiling; `ar.toml` faithfully records both printed values.
  - **Federal Node ID Alignment:** Cross-checked all `us.*` IDs against `crates/t4a-fed-2025/src/rules/` and fixed `us.taxpayer.is_blind` / `us.spouse.is_blind`, `us.schd.l15` / `us.schd.l7`, `us.f1040.l7a`, `us.schc.l31`, `us.sch1.l5` (`us.sche.l26`/`l41`), and `us.schf.l34`.
  - **Formal, Monotonicity & Fixture Checks:** Documented AR's `$94,701` `+$25` statutory recapture cliff in `formal/z3/known_cliffs.toml`; `python formal/z3/verify_brackets.py` passed `[tax_brackets]` across `$0..$10^9`; W-2 monotonicity (`$0..$1M`, 57 points, Single & MFJ) passed with 0 dips; all 6 `fixtures/states/2025/ar/*.toml` passed `tomllib` quoted-string checks, hand-recomputation, and federal-only `t4a check` (`6/6` pass); confirmed Check 3 `$0`-income defaults and Check 8 `ar.scope` refusal gates.

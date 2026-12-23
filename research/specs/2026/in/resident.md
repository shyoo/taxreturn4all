# Indiana Full-Year Resident Individual Income Tax (IT-40) — Tax Year 2026

| Field | Value |
|---|---|
| Jurisdiction | `in` (State of Indiana) |
| Form | Indiana Form IT-40 (Full-Year Resident Individual Income Tax Return), Schedules 1–6, Schedule IN-DEP, Schedule CT-40 |
| Tax year | 2026 |
| Author | Antigravity |
| Verifier | verified (independent review, 2026-11-26) |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `in-dor.dn01.2026` | Indiana DOR Departmental Notice `#1` (`R47 / 10-26`, Eff. Oct. 1, 2026) | Confirms TY2026 **`2.95%`** individual state income tax rate and 92 county tax rates (`0.5%`–`3.0%`) |
| 2026 Primary | `in-dor.es40.2026` | 2026 Indiana Form `ES-40` Estimated Tax (`R26 / 9-25`) | Estimated tax worksheet Line D explicitly multiplies taxable income by **`.0295` (`2.95%`)** |
| 2026 Primary | `in-dor.ib128.2026` | Indiana DOR Income Tax Information Bulletin `#128` (June 2026) | Details TY2026-only deductions under `IC 6-3-2-31` (tips), `IC 6-3-2-32` (overtime), and `IC 6-3-2-33` (vehicle loan interest); Example `#11` also applies **`.0295`** |
| 2026 Primary | `in-dor.ind-deductions.2026` | IN DOR Individual Income Tax Deductions Guidance | Confirms TY2026 tips, overtime, and passenger vehicle loan interest deductions |
| 2026 Primary | `in-dor.rates-fees.2026` | IN DOR Tax Rates, Fees, and Penalties | Official rate schedule listing TY2026 `2.95%` rate |
| Baseline Structural Reference | `in-dor.it40-booklet.2025`, `it40.2025`, `it40-sch1..3.2025`, `it40-sch-dep.2025`, `ct40.2025` | 2025 Form IT-40 Booklet & Schedules | Baseline IT-40 and Schedules 1–3, IN-DEP, 5, and CT-40 line structure (`2026 IT-40` PDF not yet released) |
| Baseline Structural Reference | `in-dor.ib117.2025` | IN DOR Information Bulletin `#117` | Baseline personal, dependent, additional child, age 65+/blind, and low-income senior exemption rules (`IC 6-3-1-3.5`) |

## Scope

Covers **Tier 1** calculation of Indiana **Form IT-40** for **full-year Indiana residents** for **tax year 2026**, anchored to IN DOR's TY2026 publications (`Departmental Notice #1`, `Form ES-40 (2026)`, `IB #128`) and the 2025 IT-40 structural baseline (the 2026 Form IT-40 booklet and schedule PDFs have not yet been published).

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh`, `qss` (Indiana uses FAGI `us.f1040.l11b`/`l11a` and `$1,000` personal / `$2,000` MFJ exemptions).
  - Schedule 1 core add-back: out-of-state municipal obligation interest (`in.sch1.l3`).
  - Schedule 2 core deductions: renter's deduction (`<= $3,000` or `$1,500` MFS, `l1`), homeowner residential property tax deduction (`<= $2,500` or `$1,250` MFS, `l2`), state tax refund (`l3`), U.S. govt interest (`l4`), taxable Social Security (`l5`), taxable railroad retirement (`l6`).
  - Schedule 3 exemptions (`IC 6-3-1-3.5`): `$1,000` personal (`$2,000` MFJ), `$1,000` dependent, `$1,500` additional qualifying child (`$3,000` if first-time qualifying child on `IN-DEP`), `$1,000` age 65+ (`dob <= 1961-12-31`) / blind, `$500` low-income 65+ (`in.it40.l1 < $40,000` or `< $20,000` MFS), `$3,000` adopted child (`l6`).
  - **TY2026 Flat State Rate (`in.it40.l8`):** **`2.95%` (`.0295`)** of `max(0, in.it40.l7)` (`in-dor.dn01.2026`, `in-dor.es40.2026`, `in-dor.ib128.2026`).
  - Indiana state withholding (`in.sch5.l1`) and estimated/extension payments (`in.sch5.l4`).
- **Out of scope / guarded (`Unsupported`):**
  - **County Income Tax (`in.county_tax`):** All 92 Indiana counties levy local tax (`0.5%`–`3.0%` in `DN #1 (2026)`). Emit `Diagnostic::unsupported` (`in.county_tax`) if `in.local_tax_applicable = true`, or `us.w2.*.box19` has IN county withholding `> $0`, or `in.county_code` is provided.
  - Nonresidents / part-year residents / reciprocal filers (`IT-40PNR` / `IT-40RNR`) -> `in.nonresident`.
  - Credit for taxes paid to other states (`Schedule 6` line 5) -> `in.other_state_credit`.
  - **NEW TY2026-only Schedule 2 Deductions (`in.sch1a_deductions_2026`, `IB #128`, `IC 6-3-2-31..33`):** Full-year residents may deduct federal Schedule 1-A deductions for qualified tips (`us.sch1a.l13`), qualified overtime (`us.sch1a.l21`), and qualified passenger vehicle loan interest (`us.sch1a.l30`) — NOT the senior deduction (`us.sch1a.l37`). Emit `Diagnostic::unsupported` (`in.sch1a_deductions_2026`) if `us.sch1a.l13 > 0`, `us.sch1a.l21 > 0`, or `us.sch1a.l30 > 0` pending 2026 `Schedule 2` line placement (`in.pdf_2026_unavailable`).
  - Schedule 1 lines other than `l3`, Schedule 2 lines `7–11`, Schedule 6 other credits, and `in.unsupported.*`.

## Inputs

| Input Node | Type | Description | Citation |
|---|---|---|---|
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`l11b` preferred, fallback `l11a`) | `in-dor.it40-booklet.2025` line 1 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`in.sch2.l5`) | `in-dor.it40-booklet.2025` Sch. 2 line 5 |
| `us.1099-int.*.box3` | Money | Interest on U.S. government obligations (`in.sch2.l4`) | `in-dor.it40-booklet.2025` Sch. 2 line 4 |
| `us.sch1.l1` | Money | State tax refund reported on federal return (`in.sch2.l3`) | `in-dor.it40-booklet.2025` Sch. 2 line 3 |
| `us.sch1a.l13`, `l21`, `l30` | Money | P.L. 119-21 tips (`IC 6-3-2-31`), overtime (`IC 6-3-2-32`), vehicle loan interest (`IC 6-3-2-33`) — triggers `in.sch1a_deductions_2026` if `> 0` | `in-dor.ib128.2026` |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `in-dor.it40-booklet.2025` |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates (`dob <= 1961-12-31` for age 65+ exemption) | `in-dor.ib117.2025` p. 5; +1 yr for TY2026 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Blindness flags (`$1,000` each) | `in-dor.ib117.2025` p. 5 |
| `us.person.<n>.*` | Struct | Dependents for `in.sch3.l2` / `l3` | `in-dor.ib117.2025` pp. 2–4 |
| `in.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `in-dor.it40-booklet.2025` |
| `in.local_tax_applicable` | Bool (opt.) | Whether Schedule CT-40 county income tax applies | `in-dor.dn01.2026` |
| `in.other_state_credit_claimed` | Bool (opt.) | Whether claiming Schedule 6 credit for taxes paid to other states | `in-dor.it40-booklet.2025` |
| `in.estimated_payments` | Money (opt.) | 2026 `ES-40` estimated & extension payments | `in-dor.es40.2026` |
| `in.rent_paid`, `in.property_tax_paid` | Money (opt.) | Renter (`l1`) and residential property tax (`l2`) deductions | `in-dor.it40-booklet.2025` |
| `in.oos_muni_interest` | Money (opt.) | Non-Indiana municipal bond interest (`in.sch1.l3`) | `in-dor.it40-booklet.2025` |
| `in.dependents.<n>.first_time_child` | Bool (opt.) | First-time qualifying child (`$3,000` total on `IN-DEP` / `Sch. 3 l3`) | `in-dor.ib117.2025` pp. 3–4 |
| `us.w2.*.box15`, `box17`, `box19`, `us.1099-*` | Text / Money | IN state withholding (`"IN"`) and county withholding (`box19`, triggers `in.county_tax`) | `in-dor.it40-booklet.2025` |
| `in.unsupported.*` | Any | Escape hatch for non-Tier-1 Indiana lines | Engine convention |

## Lines

### Schedules 1–3, IT-40 Main Return, and Schedule 5 (Baseline Line Layout)

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `in.it40.l1` | Federal Adjusted Gross Income | `round_dollars(us.f1040.l11b)` (fallback `us.f1040.l11a`) | whole dollars | `in-dor.it40.2025` line 1 |
| `in.sch1.l3` / `l7` | OOS muni interest / Total Add-Backs | `round_dollars(in.oos_muni_interest)` (`Unsupported` if non-Tier-1 add-backs claimed) | whole dollars | `in-dor.it40-sch1.2025` |
| `in.it40.l2` / `l3` | Indiana Add-Backs / Total Income | `l2 = in.sch1.l7`; `l3 = l1 + l2` | whole dollars | `in-dor.it40.2025` lines 2–3 |
| `in.sch2.l1` | Renter's deduction | `min(round_dollars(in.rent_paid), $3,000)` (`$1,500` if `mfs`) | whole dollars | `in-dor.it40-sch2.2025` line 1 |
| `in.sch2.l2` | Homeowner's property tax deduction | `min(round_dollars(in.property_tax_paid), $2,500)` (`$1,250` if `mfs`) | whole dollars | `in-dor.it40-sch2.2025` line 2; `in-dor.it40-booklet.2025` p. 16 | |
| `in.sch2.l3`..`l6` | State tax refund / US govt int / SS / RR | `l3 = us.sch1.l1`; `l4 = sum(1099-int.*.box3)`; `l5 = us.f1040.l6b`; `l6 = RR` | whole dollars | `in-dor.it40-sch2.2025` lines 3–6 |
| `in.sch2.l12` | Total Deductions | `l1 + l2 + l3 + l4 + l5 + l6` (new TY2026 `IC 6-3-2-31..33` tips/overtime/car-loan deductions guarded `Unsupported` if non-zero) | whole dollars | `in-dor.it40-sch2.2025`; `in-dor.ib128.2026` |
| `in.it40.l4` / `l5` | Indiana Deductions / Income after ded. | `l4 = in.sch2.l12`; `l5 = l3 - l4` | whole dollars | `in-dor.it40.2025` lines 4–5 |
| `in.sch3.l1` | Personal exemption | `$2,000` if `mfj`, else `$1,000` (even if claimed as dependent) | whole dollars | `in-dor.ib117.2025` p. 2 |
| `in.sch3.l2` | Dependent exemptions | `$1,000` × qualifying dependents (baseline gross income threshold `$4,400`, check 2026 booklet) | whole dollars | `in-dor.ib117.2025` pp. 2–3 |
| `in.sch3.l3` | Additional dependent child exemption | `$1,500` × qualifying child (`< 19` or student `< 24`) + `$1,500` if `first_time_child` (`$3,000` total) | whole dollars | `in-dor.ib117.2025` pp. 3–4 |
| `in.sch3.l4` | Age 65+ (`<= 1961-12-31`) / blind | `$1,000` × count (`tp >= 65`, `tp blind`, `mfj && sp >= 65`, `mfj && sp blind`) | whole dollars | `in-dor.ib117.2025` p. 5; +1 yr for TY2026 |
| `in.sch3.l5` | Additional age 65+ low-income | `$500` × count (`tp >= 65`, `mfj && sp >= 65`) if `in.it40.l1 < $40,000` (`< $20,000` if `mfs`); else `$0` | whole dollars | `in-dor.ib117.2025` pp. 5–6 |
| `in.sch3.l6` | Adopted child exemption | `$3,000` × finalized adopted qualifying children (`in.adopted_children_count`, default `$0`) | whole dollars | `in-dor.ib117.2025` p. 5; `in-dor.it40-sch3.2025` line 6 |
| `in.sch3.l7` | Total Exemptions | `l1 + l2 + l3 + l4 + l5 + l6` | whole dollars | `in-dor.it40-sch3.2025` line 7 |
| `in.it40.l6` / `l7` | Exemptions / Indiana Adjusted Gross Income | `l6 = in.sch3.l7`; `l7 = l5 - l6` | whole dollars | `in-dor.it40.2025` lines 6–7 |
| `in.it40.l8` | State adjusted gross income tax | `round_dollars(max(0, in.it40.l7) * 2.95%)` (**`.0295`**) | whole dollars | `in-dor.dn01.2026` p. 2; `in-dor.es40.2026` p. 2; `in-dor.ib128.2026` p. 7 |
| `in.it40.l9` | County tax (`Schedule CT-40`) | `$0` when no county tax applies; `Unsupported` (`in.county_tax`) otherwise | whole dollars | `in-dor.dn01.2026` p. 5; `in-dor.ct40.2025` |
| `in.it40.l11` | Indiana Taxes | `l8 + l9` (`l10 = $0` in Tier 1) | whole dollars | `in-dor.it40.2025` line 11 |
| `in.sch5.l1` / `l4` | State withheld / estimated payments | `l1 = sum(IN W-2/1099 state withheld)`; `l4 = in.estimated_payments` | whole dollars | `in-dor.it40-booklet.2025` p. 29 |
| `in.it40.l14` | Indiana Credits | `in.sch5.l1 + in.sch5.l4` (`$0` for non-Tier-1 credits) | whole dollars | `in-dor.it40.2025` line 14 |
| `in.it40.l16` / `l21` / `l23` / `l26` | Overpayment / Refund / Amount Due | `l16 = l21 = max(0, l14 - l11)`; `l23 = l26 = max(0, l11 - l14)` | whole dollars | `in-dor.it40.2025` lines 16–26 |

### Summary Contract

| Line ID | Description | Formula | Source |
|---|---|---|---|
| `in.summary.agi` | Indiana Federal AGI summary | `in.it40.l1` | `in.it40.l1` |
| `in.summary.taxable_income` | Indiana taxable AGI | `max(0, in.it40.l7)` | `in.it40.l7` |
| `in.summary.total_tax` | Indiana total tax | `in.it40.l11` | `in.it40.l11` |
| `in.summary.refund_or_owed` | Refund (`+`) or Owed (`-`) | `in.it40.l14 - in.it40.l11` | `in.it40.l14`, `l11` |

## Conditions and edge cases

- **`in.county_tax`:** All 92 Indiana counties impose a county tax (`0.5%` to `3.0%` in `DN #1 (2026)`). Emit `Diagnostic::unsupported` (`in.county_tax`) if `in.local_tax_applicable = true`, `us.w2.*.box19 > 0` for IN, or `in.county_code` is set.
- **`in.nonresident`:** Emit `Diagnostic::unsupported` if `in.residency != "full_year_resident"`.
- **`in.other_state_credit`:** Emit `Diagnostic::unsupported` if `in.other_state_credit_claimed = true`.
- **`in.sch1a_deductions_2026`:** Under `IB #128` (June 2026), Indiana enacted TY2026-only deductions for federal qualified tips (`IC 6-3-2-31` / `us.sch1a.l13`), overtime (`IC 6-3-2-32` / `us.sch1a.l21`), and passenger vehicle loan interest (`IC 6-3-2-33` / `us.sch1a.l30`), while NOT adopting the federal senior deduction (`us.sch1a.l37`). Emit `Diagnostic::unsupported` if `us.sch1a.l13 > 0`, `us.sch1a.l21 > 0`, or `us.sch1a.l30 > 0` pending `2026 Schedule 2` form line placement (`in.pdf_2026_unavailable`).

## Worked examples (verified with Python `Decimal`, `ROUND_HALF_UP`)

1. **Single filer, W-2 wages `$65,000`, IN state withholding `$1,900` (`in.local_tax_applicable = false`):**
   - `in.it40.l1` = `$65,000`; `in.sch3.l1` = `$1,000`; `in.it40.l7` = `$64,000`.
   - `in.it40.l8` = `in.summary.total_tax` = `round($64,000 * 2.95%)` = **`$1,888`**.
   - `in.summary.refund_or_owed` = `+$12`.

2. **MFJ, W-2 wages `$110,000`, 2 continuing qualifying dependent children (`first_time_child = false`), IN withholding `$3,100`:**
   - `in.sch3.l1` = `$2,000`; `in.sch3.l2` = `2 * $1,000` = `$2,000`; `in.sch3.l3` = `2 * $1,500` = `$3,000`; total exemptions = `$7,000`.
   - `in.it40.l7` = `$110,000 - $7,000` = `$103,000`.
   - `in.it40.l8` = `round($103,000 * 2.95%)` = `round($3,038.50)` = **`$3,039`**.
   - `in.summary.refund_or_owed` = `+$61`.

3. **Senior Single (`dob = 1959-08-01`), FAGI `$28,000` (`$20,000` wages + `$8,000` taxable Social Security), IN withholding `$550`:**
   - `in.sch2.l5` = `$8,000` (Social Security deduction) -> `in.it40.l5` = `$20,000`.
   - `in.sch3`: `$1,000` personal + `$1,000` age 65+ + `$500` low-income 65+ (`in.it40.l1 = $28,000 < $40,000`) = `$2,500`.
   - `in.it40.l7` = `$20,000 - $2,500` = `$17,500`.
   - `in.it40.l8` = `round($17,500 * 2.95%)` = `round($516.25)` = **`$516`**.
   - `in.summary.refund_or_owed` = `+$34`.

## Changes from prior year

1. **State income tax rate reduced (`3.00% -> 2.95%`):** Verified via `DN #1 (2026)`, `Form ES-40 (2026)`, `IB #128`, and IN DOR Rates guidance.
2. **New TY2026-only Schedule 2 deductions (`IC 6-3-2-31..33`, `IB #128`):** Indiana allows deducting federal qualified tips, overtime, and passenger vehicle loan interest for TY2026 only (guarded pending 2026 `Schedule 2` PDF).
3. **Senior 65+ cutoff:** Shifts +1 year to `dob <= 1961-12-31`.

## Open questions

- **2026 `IT-40` & `Schedule 2` / `Schedule 3` PDF release (`in.pdf_2026_unavailable`):** Verify exact `Schedule 2` line codes for `IC 6-3-2-31..33` (`tips`, `overtime`, `vehicle loan interest`) and confirm `Schedule 3` dependent gross-income threshold (`$4,400` in 2025 booklet vs `$4,700` in 2023 `IB #117`) when IN DOR publishes the 2026 IT-40 Booklet.

## Verification Log

| Date | Check | Outcome |
|---|---|---|
| 2026-11-26 | `cargo xtask fetch-sources --update --filter in-2026.toml` | 5 primary sources verified & SHA-256 pinned |
| 2026-11-26 | Python `Decimal` (`ROUND_HALF_UP`) example verification | All 3 TY2026 worked examples (`$1,888`, `$3,039`, `$516`) verified |
| 2026-11-26 | Independent two-person review (`**verified**`) | Audited all 5 cached `in-2026` sources (`DN #1 R47/10-26`, `Form ES-40 2026`, `IB #128 June 2026`, `ind-deductions`, `rates-fees`) and 2025 `IT-40` / `IB #117` structural baseline. Confirmed `2.95%` state rate, 92 county tax rates (`0.5%`–`3.0%`), and TY2026-only `IC 6-3-2-31..33` boundary. Fixed `in.sch2.l2` MFS `$1,250` homeowner property tax cap (`it40-booklet.2025` p. 16) and added `in.sch3.l6` (`$3,000` adopted child exemption) to `in.sch3.l7`. Re-verified all 3 worked examples in Python `Decimal` (`ROUND_HALF_UP`). |

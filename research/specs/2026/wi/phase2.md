# Wisconsin Tier 2: Form 1NPR (Nonresident & Part-Year Resident) & Schedule OS (Credit for Net Tax Paid to Another State) — TY2026

| | |
|---|---|
| Form | `wi.form1npr` (`2026 Form 1NPR`), `wi.schos` (`2026 Schedule OS`) on `2026 Form 1` / `2026 Form 1NPR` |
| Sources | **2026 Primary:** `wi-dor.form1npr.2026`, `wi-dor.form1npr-inst.2026`, `wi-dor.sch-os.2026`, `wi-dor.sch-os-inst.2026`, `wi-dor.form1.2026`, `wi-dor.form1-inst.2026`, `wi-dor.sch-sb.2026`, `wi-dor.sch-sb-inst.2026` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/wi/resident.md`](resident.md): **2026 Form 1NPR** (`Part-Year Resident` & `Nonresident` lines `30–39` using 4-decimal WI/Federal ratio capped at `1.0000`, `"larger of Col B or Col A"` tax base `Line 33` using `Col A` standard deduction, `Line 39` prorated tax, `IL/IN/KY/MI` wage reciprocity exclusion, and prorated School Property Tax Credit on `Line 44c`) and **2026 Schedule OS** (Full-Year & Part-Year Resident credit on `Form 1 Line 21` / `Form 1NPR Line 50`, skipping the WI proportional cap `Line 34` when the other state is `MN`, `IA`, `IL`, or `MI`, blocking reciprocal-state wages in `IL/IN/KY/MI`, enforcing Act 15 `Schedule SB Line 16` credit prohibition on `Form 1 Line 21`, and blocking nonresidents & local/PR/territories). Tier 1 scope gates for `Schedule AD`, `Schedule CR`, `Itemized Deduction Credit`, `Schedule I`, `EIC` for PY/NR (`Full-year Wisconsin residents only`), and `wi.unsupported.*` remain active. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wi.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `wi-dor.form1npr.2026` p. 1 |
| `wi.nr.domicile_state` | Text | Nonresident domicile USPS code (`"IL"`, `"IN"`, `"KY"`, `"MI"` trigger reciprocity wage exclusion on `1NPR Line 1 Col B`) | `wi-dor.form1npr-inst.2026` pp. 17, 27 |
| `wi.nr.joint_mixed_residency` | Bool | True when MFJ spouses require separate domicile/period treatment not supplied (`Unsupported`) | `wi-dor.form1npr-inst.2026` p. 4 |
| `wi.form1npr.wi_wages` | Money | Override for `1NPR Line 1 Col B` (WI-allocated wages). For NR defaults to `$0` if `wi.nr.domicile_state` in `{IL, IN, KY, MI}`, else `sum_state_w2_wages("WI")`; for PY defaults to `sum_state_w2_wages("WI")` (fallback `us.f1040.l1z` if no W-2 state codes). | `wi-dor.form1npr-inst.2026` p. 17 |
| `wi.form1npr.wi_other_income` | Money | Override for `1NPR Lines 2–15 Col B` minus `Lines 17–28 Col B` adjustments/modifications (`Schedule M`) allocated to WI (defaults `$0`) | `wi-dor.form1npr-inst.2026` pp. 17–26 |
| `wi.other_state_credit_claimed` | Bool | Claiming Credit for Net Tax Paid to Another State (`Schedule OS`) | `wi-dor.sch-os.2026` p. 1 |
| `wi.ostc.other_state` | Text | Other U.S. state USPS code or `"DC"` (`"PR"`/territories/local -> `Error` & `$0`) | `wi-dor.sch-os-inst.2026` p. 1 |
| `wi.ostc.qualifying_income` | Money | Income taxable to both WI and the other state (`Schedule OS Line 19` & `Line 30`) | `wi-dor.sch-os.2026` Lines 19, 30 |
| `wi.ostc.other_state_total_income` | Money | Total income taxed by the other state before standard/itemized deductions or exemptions (`Schedule OS Line 20`; defaults to `qualifying_income` when omitted/zero) | `wi-dor.sch-os.2026` Line 20; `wi-dor.sch-os-inst.2026` p. 4 |
| `wi.ostc.tax_paid` | Money | Net tax from other state's return after all nonrefundable and refundable credits (`Schedule OS Line 22`) | `wi-dor.sch-os.2026` Line 22; `wi-dor.sch-os-inst.2026` p. 4 |
| `wi.ostc.non_wage_income` | Bool | True if qualifying income from `"IL"`, `"IN"`, `"KY"`, or `"MI"` is non-wage income (business, rental, real property, gambling) | `wi-dor.sch-os-inst.2026` p. 1 |
| `wi.ostc.is_local_or_territory` | Bool | True if tax was paid to a local government, Puerto Rico, or a U.S. territory (`Error` & `$0`) | `wi-dor.sch-os-inst.2026` p. 1 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1npr.l30` | Wisconsin income (`1NPR Line 30 Col B`) | `max(0, wi.form1npr.wi_wages + wi.form1npr.wi_other_income)` (`1NPR-Inst` p. 26: *"If line 29 is more than line 16, fill in 0"*) | dollars | `wi-dor.form1npr.2026` p. 2 Line 30; `wi-dor.form1npr-inst.2026` p. 26 |
| `wi.form1npr.l31` | Federal income (`1NPR Line 31 Col A`) | `max(0, wi.form1.l5)` (= non-negative Federal AGI + WI `Schedule I`/other Col A income adjustments per `1NPR-Inst` p. 26) | dollars | `wi-dor.form1npr.2026` p. 2 Line 31; `wi-dor.form1npr-inst.2026` p. 26 |
| `wi.form1npr.l32` | Wisconsin ratio (`1NPR Line 32`) | If `l30 == 0` or `l31 == 0`: `1.0000` (per `1NPR-Inst` p. 26: *"If the amount on line 30 or line 31 is zero, fill in 1.0000 on line 32"*); else `clamp_unit(round_4(l30 / l31))` | 4 dec (`0.0000`) | `wi-dor.form1npr.2026` p. 2 Line 32; `wi-dor.form1npr-inst.2026` p. 26 |
| `wi.form1npr.l33` | Tax computation base (`1NPR Line 33`) | If `l30 <= 0` then `$0`, else `max(l30, l31)` | dollars | `wi-dor.form1npr.2026` p. 2 Line 33 |
| `wi.form1npr.l34c` | Standard deduction (`1NPR Line 34c`) | Table/formula evaluated on **Federal income `Line 31` (`Col A`)** (`$0` if `l34b` alien checked; dependent limitation checks `std_ded * l32 > l30` -> tax `$0`) | dollars | `wi-dor.form1npr-inst.2026` p. 27 Line 34c |
| `wi.form1npr.l35` | Income after standard deduction (`1NPR Line 35`) | `max(0, l33 - l34c)` | dollars | `wi-dor.form1npr.2026` p. 2 Line 35 |
| `wi.form1npr.l36c` | Exemptions (`1NPR Line 36c`) | Copy `wi.form1.l10c` (`$700 * count + $250 * 65+`, **unprorated** before `Line 39` since tax is prorated on `Line 39`) | dollars | `wi-dor.form1npr.2026` p. 2 Line 36c |
| `wi.form1npr.l37` | Taxable income (`1NPR Line 37`) | `max(0, l35 - l36c)` | dollars | `wi-dor.form1npr.2026` p. 2 Line 37 |
| `wi.form1npr.l38` | Unprorated tax (`1NPR Line 38`) | `compute_wi_tax(status, wi.form1npr.l37)` (`Tax Table < $100k`, `Tax Computation Worksheet >= $100k`) | dollars | `wi-dor.form1npr.2026` p. 2 Line 38 |
| `wi.form1npr.l39` | Prorated tax (`1NPR Line 39`) | `round_dollars(wi.form1npr.l38 * wi.form1npr.l32)` (`$0` for full-year residents) | dollars | `wi-dor.form1npr.2026` p. 2 Line 39 |
| `wi.form1.l12` | Wisconsin tax (`Form 1 Line 12` / `1NPR Line 39`) | Full-year: `compute_wi_tax(status, wi.form1.l11)`. Part-year / Nonresident: `wi.form1npr.l39`. | dollars | `wi-dor.form1.2026` Line 12; `wi-dor.form1npr.2026` Line 39 |
| `wi.schos.l21` | Other-state share decimal (`Sch OS Line 21`) | `clamp_unit(round_4(l19 / l20))` | 4 dec (`0.0000`) | `wi-dor.sch-os.2026` Line 21 |
| `wi.schos.l23` | Attributable other-state net tax (`Sch OS Line 23`) | `round_dollars(l22 * l21)` | dollars | `wi-dor.sch-os.2026` Line 23 |
| `wi.schos.l31` | Wisconsin income (`Sch OS Line 31`) | Full-year: `wi.form1.l7`. Part-year: `wi.form1npr.l30`. | dollars | `wi-dor.sch-os.2026` Line 31; `wi-dor.sch-os-inst.2026` p. 6 |
| `wi.schos.l32` | WI share decimal (`Sch OS Line 32`) | `clamp_unit(round_4(l30 / l31))` | 4 dec (`0.0000`) | `wi-dor.sch-os.2026` Line 32 |
| `wi.schos.l33` | WI net tax before Schedule OS (`Sch OS Line 33`) | Full-year: `max(0, form1.l12 - sum(l13..l20))`. PY/NR: `max(0, l46 - (l47 + l48 + l49))` where `l46 = max(0, l39 - l45)`. | dollars | `wi-dor.sch-os.2026` Line 33 |
| `wi.schos.l34` | WI proportional tax limit (`Sch OS Line 34`) | `round_dollars(l33 * l32)` (skipped if `other_state` is `MN`, `IA`, `IL`, or `MI`) | dollars | `wi-dor.sch-os.2026` Lines 34, 38 |
| `wi.schos.l38` / `wi.schos.l41` | Allowable Schedule OS credit | If `other_state` in `{"MN", "IA", "IL", "MI"}`: `min(l23, l33)`. Else: `min(l23, l34, l33)`. `$0` for nonresidents, Act 15 credit prohibition, or reciprocal wages (`IL/IN/KY/MI`). Flows to `wi.form1.l21` (FY) / `wi.form1npr.l50` -> `wi.form1.l22`. | dollars | `wi-dor.sch-os.2026` Lines 38–41; `wi-dor.form1npr.2026` Line 50 |

## Conditions and edge cases

1. **Form 1NPR `"Larger Of"` Base (`Line 33`) & Four-Decimal Proration (`Line 32` -> `Line 39`):**
   - `1NPR Line 30` and `Line 31` floor at `$0` (`1NPR-Inst` p. 26). `Line 32` is `1.0000` when either `Line 30` or `Line 31` is zero (`1NPR-Inst` p. 26), while `Line 33` uses `max(Line 30 Col B, Line 31 Col A)`, except if `Line 30 <= 0` then `$0` (so a zero WI income nonresident gets `l38 = $0` and `l39 = $0 * 1.0000 = $0`; reciprocity-only refund filers per `1NPR-Inst` p. 17 may also enter `0` on lines 1, 30, and 38 directly).
   - Standard deduction (`Line 34c`) is looked up from **Federal income `Line 31` (`Col A`)**, not `Line 30`.
   - `Line 39 = round_dollars(Line 38 * Line 32)` proration occurs *after* subtracting full `Line 34c` standard deduction and `Line 36c` exemptions.
   - Per `1NPR-Inst` p. 27, if claimed as a dependent and `dep_std_ded * l32 > l30`, lines `35, 38, 39, 52` are `$0` (tax = `$0`).
2. **Wisconsin Reciprocity (`IL, IN, KY, MI` — `wi-dor.form1npr-inst.2026` p. 17; `wi-dor.sch-os-inst.2026` p. 1):**
   - Wisconsin has wage reciprocity with **Illinois (`IL`)**, **Indiana (`IN`)**, **Kentucky (`KY`)**, and **Michigan (`MI`)**. (Wisconsin does **NOT** have reciprocity with Minnesota or Iowa.)
   - **Nonresident from `IL/IN/KY/MI`:** Employee wages earned in WI while resident of `IL/IN/KY/MI` are excluded from `1NPR Line 1 Col B` (`wi.form1npr.wi_wages = $0`).
   - **Resident / Part-Year claiming `Schedule OS` on `IL/IN/KY/MI` wages (`!wi.ostc.non_wage_income`):** Emit `Error` and set `Schedule OS = $0`. Non-wage income in those states (business, rental, real property) IS eligible.
3. **Border-State `Schedule OS Line 34` Exception (`MN, IA, IL, MI` — `wi-dor.sch-os.2026` Lines 23, 38; `wi-dor.sch-os-inst.2026` p. 1):**
   - When claiming Schedule OS on eligible income taxed by **Minnesota (`MN`)**, **Iowa (`IA`)**, **Illinois (`IL`)**, or **Michigan (`MI`)**, the WI proportional limit (`Line 34 = Line 32 * Line 33`) does **NOT** apply (`Line 38` takes `Line 37` capped only by total WI net tax `Line 33` on Form 1 Line 22 / Form 1NPR Line 51). Note this means non-wage income in `IL` or `MI` or any income in `MN` or `IA` skips the `Line 34` cap.
4. **Act 15 Age 67+ Credit Restriction & Residency Credit Restrictions:**
   - When the Act 15 age 67+ retirement income subtraction is claimed (`wi.schsb.l16 > $0` on Form 1 Schedule SB Line 16, or via `Schedule M` on Form 1NPR — note `wi.claim_act15_retirement_subtraction` defaults to `true` in `wi.rs` so credit forfeiture gates on `wi.schsb.l16 > $0`), statutory rules prohibit claiming credits on `Form 1 Lines 13–21` / `1NPR Lines 40–44c, 47–50` (which includes `Form 1 Line 21` / `1NPR Line 50` Schedule OS); claiming Schedule OS alongside a non-zero Act 15 subtraction emits an `Error` / `$0` credit per `wi-dor.sch-sb-inst.2026` p. 7.
   - Nonresidents are ineligible for Schedule OS (`Error` & `$0`) and ineligible for `WI EIC` (`Full-year Wisconsin residents only`; `$0` for PY/NR on `1NPR Line 60`). Part-Year/Nonresident claiming School Property Tax Credit prorate it via `Line 32` on `Line 44c` (or emit `Unsupported` if `sptc` non-zero and unmodeled).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 WI Single Std Ded table & brackets):

| Scenario | Inputs | Expected |
|---|---|---|
| **WI Nonresident (zero WI source)** | Single, `wi.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `wi.form1npr.l30 = 0`, `l32 = 1.0000`, `l33 = 0`, `wi.form1npr.l39 = 0`, `wi.form1.l12 = 0`, `wi.summary.total_tax = 0` |
| **WI Nonresident (mixed TX + WI W-2s)** | Single, `wi.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), WI W-2 `$40,000` (`box15="WI"`, `$1,500` withheld) | `wi.form1npr.l30 = 40000`, `l31 = 100000`, `l32 = 0.4000`, `l34c = 4344`, `l36c = 700`, `l37 = 94956` (table midpoint `$94,950`), `l38 = 4429`, `wi.form1.l12 = 1772`, `wi.summary.total_tax = 1772`, `wi.summary.refund_or_owed = -272` |
| **WI Nonresident Reciprocity (`IL`)** | Single, `wi.residency = "nonresident"`, `wi.nr.domicile_state = "IL"`, WI W-2 `$50,000` (`box15="WI"`, `$1,600` withheld), IL W-2 `$30,000` (`box15="IL"`) | `wi.form1npr.l30 = 0`, `l32 = 1.0000`, `wi.form1.l12 = 0`, `wi.summary.total_tax = 0`, `wi.summary.refund_or_owed = 1600` |
| **WI Resident Schedule OS (`NY`)** | Single, `wi.residency = "full_year_resident"`, WI W-2 `$60,000` + NY W-2 `$40,000` (`WI Income = $100,000`), `wi.other_state_credit_claimed = true`, `wi.ostc.other_state = "NY"`, `wi.ostc.qualifying_income = 40000`, `wi.ostc.tax_paid = 2500` | `wi.form1.l12 = 4429`, `wi.schos.l32 = 0.4000`, `wi.schos.l34 = 1772`, `wi.schos.l41 = 1772`, `wi.form1.l21 = 1772`, `wi.summary.total_tax = 2657` |

## Verification log

- **2026-11-28 (independent two-person review):** Checked `research/cache/wi-dor.form1npr.2026.pdf`, `wi-dor.form1npr-inst.2026.pdf`, `wi-dor.sch-os.2026.pdf`, `wi-dor.sch-os-inst.2026.pdf`, `wi-dor.sch-sb-inst.2026.pdf`, `wi-dor.form1.2026.pdf`, and `crates/t4a-states-2026/src/wi.rs` / `params/wi.toml`; recomputed all four worked examples in Python `Decimal` (`ROUND_HALF_UP`). Confirmed `1NPR` `Line 33` "larger of" base, dependent standard deduction `dep_std_ded * l32 > l30 -> $0` rule (`1NPR-Inst` p. 27), `IL`/`IN`/`KY`/`MI` reciprocity, `Schedule OS` `Line 34` skip for `MN`/`IA`/`IL`/`MI`, `1NPR-Inst` p. 56 `$4,429` tax table row at `$94,900–$95,000`, and `Sch SB-Inst` p. 7 Act 15 credit prohibition. Corrections made: (1) fixed `wi.form1npr.l30`/`l31` `$0` floor and `wi.form1npr.l32` zero rule to `1.0000` when `l30 == 0` or `l31 == 0` per `1NPR-Inst` p. 26 (updating Examples 1 & 3 `l32` from `0.0000` to `1.0000`); (2) fixed `wi.schos.l33` PY/NR formula from `max(0, l39 - l45..l49)` to `max(0, l46 - (l47 + l48 + l49))` (`Sch OS` Line 33); (3) clarified Act 15 credit forfeiture triggers on `wi.schsb.l16 > $0` rather than `wi.claim_act15_retirement_subtraction = true` alone; (4) corrected Worked Example 2 Single standard deduction at `$100,000` from `4390` / `l37 = 94910` to `4344` (`1NPR-Inst` p. 49 `$100,000–$100,500` row) / `l37 = 94956` (`l38 = 4429`, `l12 = 1772`, `refund_or_owed = -272` unchanged).

# Wisconsin Form 1: Full-Year Resident Individual Income Tax Return — TY2026

**Status**: verified (independent review, 2026-11-26)

| | |
|---|---|
| Form | `wi.form1` (with `wi.schsb` subtractions, `wi.sch1`/`wi.sch2` credits, and `wi.summary.*` adapter lines) |
| Sources | **2026 Primary:** `wi-dor.form1.2026`, `wi-dor.form1-inst.2026`, `wi-dor.sch-ad.2026`, `wi-dor.sch-ad-inst.2026`, `wi-dor.sch-sb.2026`, `wi-dor.sch-sb-inst.2026`, `wi-dor.sch-os.2026`, `wi-dor.sch-os-inst.2026`, `wi-dor.form1npr-inst.2026` |
| Author | Antigravity (Wave 3B Sources & Specs Author), 2026-11-26 |
| Verifier | Independent Wave 3B Specs Verifier, 2026-11-26 |
| Scope | Full-year Wisconsin resident monetary core on 2026 Form 1 (Tier 1): Form 1 full-year residents (`wi.residency = "full_year_resident"`); federal AGI starting point (`Line 1` / `Line 3`); Schedule SB subtractions for U.S. government interest (`Line 2`), Social Security 100% subtraction (`Line 4`), 30% long-term capital gain exclusion (`Line 5` / Schedule WD), and **Act 15 age 67+ retirement income subtraction up to `$24,000`/`$48,000`** (`Line 16`, barring Form 1 credits on Lines 13–21 and 31–36 and Schedule CR); **indexed TY2026 sliding-scale Standard Deduction (`$13,960 / $25,840 / $12,280 / $18,030`, `Line 8`)**; Personal & dependent (`$700`) and age 65+ (`$250`) exemptions (`Lines 10a–10c`); **indexed TY2026 progressive tax brackets (`3.50%`, `4.40%`, `5.30%`, `7.65%`)** via 2026 Tax Table (`< $100,000`) & 2026 Tax Computation Worksheet (`>= $100,000`) (`Line 12`); **renumbered Lines 16–47** reflecting new `Line 15` Stillborn Child Credit: School Property Tax Credit (`Lines 17a–17b`, `$300` / `$150` max), Married Couple Credit (`Line 19` / Schedule 2, max `$480`), Wisconsin Earned Income Credit (`Line 31`, `4% / 11% / 34%`), Wisconsin withholding & estimated payments (`Lines 29–30`), and overpayment / refund / apply-to-2027 / underpaid (`Lines 41–46`). **Explicitly unsupported (must emit `Diagnostic::unsupported`):** `part_year_resident` / `nonresident` Form 1NPR (`wi.residency`), Credit for Net Income Tax Paid to Another State (`wi.other_state_credit_claimed` / Schedule OS / `Line 21`), Schedule I IRC nonconformity adjustments (`Line 2`, including P.L. 119-21 OBBBA differences), Schedule AD additions (`Line 4`), Itemized Deduction Credit (`Line 13`), Child/Dependent Care Credit (`Line 14`), **Stillborn Child Credit (`Line 15`)**, Blind Worker Credit (`Line 16`), Homestead Credit (`Line 34` / Schedule H), Schedule CR credits (`Lines 20, 36`, incl. new Film Production `FP`, Rail `RR`, Childcare `WI-8882`), and `wi.unsupported.*`. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wi.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `wi-dor.form1-inst.2026` p.3 |
| `wi.estimated_payments` | Money | 2026 WI estimated tax payments + 2025 overpayment applied (`Line 30`) | `wi-dor.form1.2026` p.2 Line 30; `form1-inst` p.26 |
| `wi.other_state_credit_claimed` | Bool | Claiming Schedule OS credit (`Line 21`) | `wi-dor.form1.2026` p.2 Line 21; `sch-os-inst` p.1 |
| `wi.rent_paid_heat_included`, `wi.rent_paid_heat_not_included`, `wi.property_taxes_paid` | Money (opt.) | 2026 WI principal-residence rent (`Line 17a`) and property taxes (`Line 17b`) | `wi-dor.form1.2026` p.2 Lines 17a–17b; `form1-inst` pp.18–20 |
| `wi.claim_act15_retirement_subtraction` | Bool (opt.) | Election for age 67+ retirement subtraction (`Sch SB Line 16`), barring `Lines 13–21` and `31–36` | `wi-dor.sch-sb-inst.2026` p.7 Line 16 |
| `wi.dependents.count`, `wi.spouse_can_claim_itemized_or_dependent`, `wi.sales_use_tax_due` | Int / Bool / Money | Dependent count override, dependent-spouse/Form 4563 guard, use tax (`Line 24`, default `$0`) | `wi-dor.form1-inst.2026` pp.15, 23 |
| `wi.unsupported.*` | Any | Out-of-scope triggers (Schedule I/AD/CR, Line 15 Stillborn, Line 13 Itemized, Line 14 WI-2441, Line 16 Blind, Homestead, Penalties) via `wi.unsupported.*` or line-specific inputs (`wi.form1.l2.input`, `l4.input`, `l13.input`–`l16.input`, `l20.input`, `l26.input`–`l27.input`, `l32.input`–`l36.input`) | Engine boundary convention |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (`qss` maps to `hoh` on WI Form 1) | `wi-dor.form1.2026` p.1; `form1-inst` pp.12–13 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Age `65+` (`dob < 1962-01-02`); Act 15 age `67+` (`dob < 1960-01-02`) | `wi-dor.form1-inst.2026` pp.3, 15; `sch-sb-inst` p.7 |
| `us.taxpayer.can_be_claimed_as_dependent` / `us.spouse.can_be_claimed_as_dependent` | Bool | Dependent status (removes `$700`/`$250` exemptions; caps std. ded.) | `wi-dor.form1-inst.2026` p.15 |
| `us.f1040.l11a`, `l4b`, `l5b`, `l6b`, `l27a`, `us.sch1.l1`, `us.schd.l15`, `l16` | Money | Federal AGI, IRA/pension (Act 15), taxable SS (`Sch SB Line 4`), Fed EIC (`Line 31`), taxable state refund (`Sch SB Line 1`), LTCG (`30%`) | `wi-dor.form1-inst.2026` pp.13, 26; `sch-sb-inst` pp.1–2, 7 |
| `us.1099-int.*.box3`, `us.w2.*.owner`/`.box1`/`.box15`/`.box17`, `us.1099-*` | Text / Money | U.S. govt interest (`Sch SB Line 2`), per-spouse wages (`Sch 2`), `"WI"` withholding (`Line 29`) | `wi-dor.form1.2026` pp.2, 4; `form1-inst` p.25 |

## Lines

### Income & Modifications (`Form 1` Lines 1–7, `Schedule SB`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1.l1`..`l5` | FAGI, Sch I, WI FAGI, Sch AD, Subtotal | `l1 = us.f1040.l11a`; `l2 = $0` (`Unsupported` if Sch I > 0); `l3 = l1 + l2`; `l4 = $0` (`Unsupported` if Sch AD > 0); `l5 = l3 + l4` | dollars | `wi-dor.form1.2026` p.1 Lines 1–5; `form1-inst` pp.13–14 |
| `wi.schsb.l1`, `l2`, `l4`, `l5` | Taxable refund, U.S. interest, SS, 30% LTCG | `l1 = us.sch1.l1`; `l2 = sum(1099-int.*.box3)`; `l4 = us.f1040.l6b`; `l5 = round(min(us.schd.l15, us.schd.l16) * 30%)` when positive (`Unsupported` if loss offset / carryover / 60% farm) | dollars | `wi-dor.sch-sb.2026` p.1 Line 1; `wi-dor.sch-sb-inst.2026` pp.1–2 |
| `wi.schsb.l16` | Act 15 Retirement Income Subtraction | If `wi.claim_act15_retirement_subtraction` not false and >=1 spouse age `>= 67` (`dob < 1960-01-02`): `min(us.f1040.l4b + us.f1040.l5b, $48,000 if mfj && both >= 67 else $24,000)`; else `$0`. Claiming `> $0` bars `Form 1` Lines `13–21`, `31–36`, and `Sch CR`! | dollars | `wi-dor.sch-sb-inst.2026` p.7 Line 16 |
| `wi.form1.l6`, `l7` | Total Subtractions & Wisconsin Income | `l6 = wi.schsb.l1 + l2 + l4 + l5 + l16` (note `wi-2025` omitted `l1`; 2026 includes `Schedule SB Line 1` `us.sch1.l1`); `l7 = l5 - l6` | dollars | `wi-dor.form1.2026` p.1 Lines 6–7; `wi-dor.sch-sb.2026` p.1 |

### Deductions, Exemptions & Tax (`Form 1` Lines 8–12)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1.l8` | Standard deduction | 2026 Standard Deduction Table lookup by `l7` and status (`$13,960 / $25,840 / $12,280 / $18,030` sliding scale); if dependent: `min(table_amount, max($1,350, earned_income + $450))` | dollars | `wi-dor.form1.2026` p.1 Line 8; `form1-inst` pp.15, 35–37 |
| `wi.form1.l9`..`l10c` | After Std Ded & Exemptions | `l9 = max(0, l7 - l8)`; `l10a = (personal_count + dependent_count) * $700`; `l10b = eligible_65_plus_count * $250`; `l10c = l10a + l10b` | dollars | `wi-dor.form1.2026` p.1 Lines 9–10c; `form1-inst` pp.15–16 |
| `wi.form1.l11`, `l12` | Taxable Income & Tax | `l11 = max(0, l9 - l10c)`; `l12`: if `l11 < $100,000`: 2026 Tax Table (`pp.38–43`); else 2026 Tax Computation Worksheet (`p.44`, `3.50%/4.40%/5.30%/7.65%`) | dollars | `wi-dor.form1.2026` p.2 Lines 11–12; `form1-inst` pp.38–44 |

### Credits, Payments & Refund (`Form 1` Lines 13–47 — Renumbered for TY2026!)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wi.form1.l13`..`l16` | Itemized, WI-2441, Stillborn (NEW), Blind | `$0` in Tier 1 (`Unsupported` if claimed; note Line 15 is new Stillborn Child Credit `$1,000`/`$2,000`) | dollars | `wi-dor.form1.2026` p.2 Lines 13–16; `form1-inst` pp.16–18 |
| `wi.form1.l17a` | Renter's school property tax credit | `$0` if `wi.schsb.l16 > 0`; else `min(max_credit, round((rent_heat_incl * 20% + rent_heat_not_incl * 25%) * 12%))` via `$100` midpoint table (`$300` max, `$150` MFS/married HoH) | dollars | `wi-dor.form1.2026` p.2 Line 17a; `form1-inst` pp.18–19 |
| `wi.form1.l17b` | Homeowner's school property tax credit | `$0` if `wi.schsb.l16 > 0`; else `min(max_credit - l17a, round(property_taxes * 12%))` via `$25` midpoint table (`$300`/`$150` combined cap with `l17a`) | dollars | `wi-dor.form1.2026` p.2 Line 17b; `form1-inst` pp.18, 20 |
| `wi.form1.l18` | Working families tax credit | `$0` (inst. p.21 notes no credit allowable) | dollars | `wi-dor.form1.2026` p.2 Line 18; `form1-inst` p.21 |
| `wi.form1.l19` | Married couple credit (`Schedule 2`) | `$0` if `wi.schsb.l16 > 0` or not `mfj`; else `round(min(tp_earned, sp_earned, $16,000) * 3%)` (max `$480`) | dollars | `wi-dor.form1.2026` p.2 Line 19, p.4; `form1-inst` p.21 |
| `wi.form1.l20`, `l21` | Schedule CR & Schedule OS | `$0` in Tier 1 (`Unsupported` if claimed or `wi.other_state_credit_claimed`) | dollars | `wi-dor.form1.2026` p.2 Lines 20–21; `form1-inst` pp.21–23 |
| `wi.form1.l22`, `l23` | Total nonrefundable credits & Net tax | `l22 = sum(l13..l21)` (`$0` if `wi.schsb.l16 > 0`); `l23 = max(0, l12 - l22)` | dollars | `wi-dor.form1.2026` p.2 Lines 22–23 |
| `wi.form1.l24`..`l28` | Use tax, Donations, Penalties, Total | `l24 = wi.sales_use_tax_due`, `l25..l27 = $0` (`Unsupported` if penalties > 0), `l28 = l23 + sum(l24..l27)` | dollars | `wi-dor.form1.2026` p.2 Lines 24–28 |
| `wi.form1.l29`, `l30` | WI Withheld & Estimated Payments | `l29 = sum("WI" W-2 + 1099/W-2G wh)`, `l30 = wi.estimated_payments` | dollars | `wi-dor.form1.2026` p.2 Lines 29–30; `form1-inst` pp.25–26 |
| `wi.form1.l31` | Wisconsin Earned Income Credit | `$0` if `wi.schsb.l16 > 0` or `mfs` or `qualifying_children == 0`; else `round(us.f1040.l27a * rate)` (`4%` 1 child, `11%` 2 children, `34%` 3+ children) | dollars | `wi-dor.form1.2026` p.2 Line 31; `form1-inst` pp.26–27 |
| `wi.form1.l32`..`l40` | Farmland/Repayment/Homestead/Vets/CR & Total | `l32..l37, l39 = $0` (`Unsupported` if > 0); `l38 = l40 = l29 + l30 + l31` | dollars | `wi-dor.form1.2026` pp.2–3 Lines 32–40 |
| `wi.form1.l41`..`l46` | Overpaid, Refund, Applied to 2027, Underpaid | `l41 = max(0, l40 - l28)`, `l43 = min(l41, apply_to_2027)`, `l42 = l41 - l43`, `l44 = l46 = max(0, l28 - l40)` | dollars | `wi-dor.form1.2026` p.3 Lines 41–46 |

## Conditions and edge cases

1. **TY2026 Tax Table & Brackets (`wi-dor.form1-inst.2026` pp. 38–44; `wi-dor.form1npr-inst.2026` p. 57):**
   - Indexed `3.50% / 4.40% / 5.30% / 7.65%` brackets, verified with **0 mismatches across all 1,002 Tax Table rows (`3,006` cells, `< $100,000`)** and exact Tax Computation Worksheet subtraction constants (`p. 44`, `>= $100,000`):
     - **Single & HoH (`qss` -> HoH)**: `3.50%` `$0–$15,110`; `4.40%` `$15,110–$51,950`; `5.30%` `$51,950–$332,720` (`* 5.3% - $603.54`); `7.65%` over `$332,720` (`* 7.65% - $8,422.46`).
     - **MFJ**: `3.50%` `$0–$20,150`; `4.40%` `$20,150–$69,260`; `5.30%` `$69,260–$443,630` (`* 5.3% - $804.69`); `7.65%` over `$443,630` (`* 7.65% - $11,230.00`).
     - **MFS**: `3.50%` `$0–$10,080`; `4.40%` `$10,080–$34,630`; `5.30%` `$34,630–$221,820` (`* 5.3% - $402.39`); `7.65%` over `$221,820` (`* 7.65% - $5,615.16`).
2. **TY2026 Sliding-Scale Standard Deduction (`wi-dor.form1-inst.2026` pp. 35–37):**
   - Verified with **0 mismatches across all 294 numeric-bracket rows (`295` total rows including `$159,690 or more`)** (`$500`-bucket midpoints):
     - `single`: `$13,960` below `$20,120`, phases out at `12%` to `$0` at `$136,500+`.
     - `mfj`: `$25,840` below `$29,040`, phases out at `19.778%` to `$0` at `$159,690+`.
     - `mfs`: `$12,280` below `$13,780`, phases out at `19.778%` to `$0` at `$76,000+`.
     - `hoh` (`qss`): `max(single_std_ded, max(0, $18,030 - 22.515% * max(0, mid - $20,120)))`.
     - Dependent cap (`p. 15`): `min(table_amount, max($1,350, earned_income + $450))`.
3. **2026 Form 1 Line Renumbering (`wi-dor.form1.2026` pp. 2–3):** Adding `Line 15` Stillborn Child Credit shifts all subsequent Form 1 lines by `+1` (`Blind Worker` `16`, `School Property Tax Credit` **`17a/17b`**, `Working Families` `18`, `Married Couple Credit` **`19`**, `Schedule CR` `20`, `Schedule OS` `21`, `Net Tax` `23`, `Total Tax` `28`, `Withholding` `29`, `Estimated` `30`, `WI EIC` **`31`**, `Total Payments` `38/40`, `Overpaid` `41`, `Refund` `42`, `Apply 2027` `43`, `Underpaid` `44`, `Owe` `46`).
4. **Act 15 Age 67+ Retirement Subtraction & Credit Forfeiture (`wi-dor.sch-sb-inst.2026` p. 7):** Age `>= 67` on `2026-12-31` (`dob < 1960-01-02`, using WI's Jan. 1 birthday rule per `wi-dor.form1-inst.2026` p. 3) qualifies for up to `$24,000` (`$48,000` MFJ both `>= 67`). Claiming any amount on `Schedule SB Line 16` strictly prohibits credits on Form 1 `Lines 13–21` and `31–36` and `Schedule CR` (creating an elective statutory forfeiture boundary; WI `[tax_brackets]` itself is continuous with zero cliff entries needed in `formal/z3/known_cliffs.toml`).
5. **OBBBA (P.L. 119-21) Nonconformity (`wi-dor.form1-inst.2026` p. 1; `wi-dor.sch-sb-inst.2026` p. 11):** Wisconsin did not adopt P.L. 119-21 changes. Because Form 1 starts from FAGI (`Line 1`), below-the-line federal Schedule 1-A deductions and `§ 170(p)` non-itemizer charity do not reduce `wi.form1.l1`; any non-zero `Schedule I` adjustment triggers `Unsupported`.
6. **`$0`-Income Readiness & `wi.scope`:** Defaulting optional flags/inputs leaves `wi.form1.l12 = $0` and zero `Error`/`Unsupported` diagnostics. `wi.scope` emits `Unsupported` on `wi.residency != "full_year_resident"`, `wi.other_state_credit_claimed`, `wi.spouse_can_claim_itemized_or_dependent`, `us.f1040.l2a > 0` (`wi.form1.l4` potential non-WI muni addition), `us.schd.l7 < 0 && us.schd.l15 > 0` (`wi.schsb.l5`), any active `wi.unsupported.*`, or out-of-scope line inputs (`wi.form1.l2.input` Schedule I, `l4.input` Schedule AD, `l13.input`–`l16.input` incl. `l15` Stillborn, `l20.input` Schedule CR, `l26.input`–`l27.input` penalties, `l32.input`–`l36.input` Farmland/Repayment/Homestead/Veterans/CR).

## Worked examples (become tests)

| Scenario | Key Inputs | Expected (Python `Decimal` verified) |
|---|---|---|
| Single W-2 + Rent Credit | Single, W-2 `$45,000` (`WI`, wh `$2,200`), rent `$12,000` (heat not included) | `l7 = $45,000`, `l8 = $10,944`, `l10c = $700`, `l11 = $33,356`, `l12 = $1,331` (Tax Table), `l17a = $300`, `l23 = $1,031`, `l41 = $1,169` |
| MFJ + 2 Dependents + Homeowner + MCC | MFJ + 2 kids, TP `$80,000` (wh `$3,800`) + SP `$40,000` (wh `$1,800`), prop tax `$3,200` | `l7 = $120,000`, `l8 = $7,800`, `l10c = $2,800`, `l11 = $109,400`, `l12 = $4,994` (Worksheet), `l17b = $300`, `l19 = $480`, `l23 = $4,214`, `l41 = $1,386` |
| Single Senior + Act 15 Subtraction | Single age 67, SSA `$24,000` (`l6b = $20,400`), pension `$42,000` (wh `$500`), Act 15 Line 16 elected | `schsb.l4 = $20,400`, `schsb.l16 = $24,000`, `l7 = $18,000`, `l8 = $13,960`, `l10c = $950`, `l11 = $3,090`, `l12 = $107`, `l41 = $393` |
| Single Investor + LTCG + Treasury | Single, W-2 `$60,000` (wh `$3,000`), LTCG `$20,000` (30% = `$6,000`), U.S. Treasury `$5,000` | `schsb.l2 = $5,000`, `schsb.l5 = $6,000`, `l7 = $74,000`, `l8 = $7,464`, `l10c = $700`, `l11 = $65,836`, `l12 = $2,887`, `l41 = $113` |

## Changes from prior year

- **Indexed Brackets & Tax Computation Worksheet (`wi-dor.form1-inst.2026` pp. 38–44):** Thresholds indexed for TY2026 (`$15,110/$51,950/$332,720` S/HoH; `$20,150/$69,260/$443,630` MFJ; `$10,080/$34,630/$221,820` MFS).
- **Indexed Standard Deduction Table (`wi-dor.form1-inst.2026` pp. 35–37):** Maximums increased to **`$13,960` Single, `$25,840` MFJ, `$12,280` MFS, `$18,030` HoH**.
- **New Credits & Form 1 Renumbering (`wi-dor.form1.2026` p. 2, `form1-inst` pp. 1, 17–26):** Added `Line 15` Stillborn Child Credit, shifting `Lines 16–47` (`School Property Tax` -> `17a/17b`, `Married Couple` -> `19`, `WI EIC` -> `31`); added Schedule `WI-8882`, `FP`, and `RR` credits on Schedule CR. Note `2026-Form1-Inst.pdf` p. 27 Step 4 still says "line 30" in prose while Form 1 and Step 1 correctly place EIC on **`Line 31`**.

## Open questions

- None for Tier 1 full-year resident computation; all 2026 forms, instructions, tables, and worksheets are directly published and verified.

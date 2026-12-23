# Form ND-1: North Dakota Resident Individual Income Tax — TY2025

| | |
|---|---|
| Form | `nd1` (Form ND-1, SFN 28702, 12-2025) — full-year resident |
| Sources | `nd-stc.nd1.2025`, `nd-stc.nd1-booklet.2025`, `nd-stc.nd1sa.2025`, `nd-stc.nd1tc.2025`, `nd-stc.nd1nr.2025`, `nd-stc.tax-tables.2025`, `nd-stc.prc.2025`, `nd-leg.cc-57-38.2025`, `nd-leg.cc-57-02.2025` |
| Author | Antigravity (W4b Stage A), 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification against cached primary North Dakota sources (`2025 Form ND-1`, `ND-1 Booklet`, `Schedule ND-1SA`, `Schedule ND-1TC`, `Schedule ND-1NR`, `2025 Tax Tables & Rate Schedules`, `tax.nd.gov/prc`, `N.D.C.C. ch. 57-38` & `ch. 57-02`), Z3 formal verification of `[tax_brackets]`, federal-only `t4a check` across all 6 ND fixtures, and `t4a-testkit` Check 3 / Check 5 / Check 6 / Check 8 readiness |
| Scope | Full-year North Dakota resident monetary core on Form ND-1 (Tier 1): perpetual conformity to federal taxable income (`nd.nd1.l1b` = `us.f1040.l15`, including negative FTI when deductions exceed AGI), statutory subtractions on Form ND-1 (`l5` U.S. obligations interest, `l6` 40% net long-term capital gain exclusion, `l8` U.S. Railroad Retirement Board benefits, `l13` 40% qualified dividend exclusion, `l14` 100% military retirement benefit exclusion, `l15` 100% Social Security benefit exclusion), TY2025 consolidated 3-bracket schedule (`0%` / `1.95%` / `2.50%` under 2023 HB 1158 & `N.D.C.C. § 57-38-30.3`), Marriage Penalty Credit (`l22`), `$5.00` de minimis overpayment/refund/tax-due threshold, North Dakota W-2 and 1099/W-2G withholding (`l26`), estimated payments (`l27`), and refund / carryforward / balance due (`l29`, `l30`, `l32`, `l33`, `l36`). Explicitly unsupported (must emit `Unsupported` diagnostic): nonresident or part-year resident apportionment (`Schedule ND-1NR`), Minnesota/Montana reciprocity (`Item F`), credit for income tax paid to another state (`Schedule ND-1CR` / `nd1.l21`), Schedule ND-1SA additions/subtractions (`l3`, `l16` — lump-sum Form 4972, S-corp electing C-corp, Renaissance zone, new/expanding business, organ donor, workforce recruitment, stillborn child, college expense reimbursement), Schedule ND-1TC tax credits (`nd1.l23`), Native American on-reservation exempt income (`nd1.l7`), licensed peace officer retirement exclusion (`nd1.l9`), active/reserve military pay exclusion (`nd1.l11`), ND College SAVE deduction (`nd1.l12`), farm income averaging (`Schedule ND-1FA`), sale of research credit (`Schedule ND-1CS`), voluntary contributions (`l31`, `l35`), and penalty/interest (`l34`, `l37`). Note: the Primary Residence Property Tax Credit (up to `$1,600` for TY2025 under 2025 HB 1176 / `N.D.C.C. § 57-02-08.9`) is a county property tax credit applied at `tax.nd.gov/prc`, not a Form ND-1 income tax credit. |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nd.taxpayer.name.first`, `middle_initial`, `last` | String | Taxpayer legal name | `nd-stc.nd1.2025` p.1 |
| `nd.taxpayer.ssn` | String | Taxpayer SSN | `nd-stc.nd1.2025` p.1 |
| `nd.spouse.name.*`, `ssn` | String | Spouse legal name and SSN (if MFJ) | `nd-stc.nd1.2025` p.1 |
| `nd.taxpayer.street`, `apt`, `city`, `state`, `zip` | String | Mailing address | `nd-stc.nd1.2025` p.1 |
| `nd.header.school_district_code`, `income_source_code` | String / Integer | Items B and C metadata codes | `nd-stc.nd1-booklet.2025` pp.11, 19 |
| `nd.refund.direct_deposit.*` | String / Enum | Account type, routing number, account number | `nd-stc.nd1.2025` p.2; `nd-stc.nd1-booklet.2025` p.15 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (must match federal return) | `nd-stc.nd1.2025` p.1 Item A; `N.D.C.C. § 57-38-30.3(3)` |
| `us.f1040.l11a` | Money | Federal adjusted gross income | `nd-stc.nd1.2025` p.1 Line 1a |
| `us.f1040.l12e` | Money | Federal standard or itemized deduction (for negative FTI computation) | `nd-stc.nd1-booklet.2025` p.11 Line 1b |
| `us.f1040.l13a` | Money | Qualified business income deduction (for negative FTI computation) | `nd-stc.nd1-booklet.2025` p.11 Line 1b |
| `us.f1040.l13b` | Money | Additional deductions from Federal Schedule 1-A (OBBBA senior/tips/overtime/car loan) | `nd-stc.nd1-booklet.2025` p.2, p.11 |
| `us.f1040.l15` | Money | Federal taxable income (`l11a - l12e - l13a - l13b` if negative allowed on Line 1b) | `nd-stc.nd1.2025` p.1 Line 1b; `nd-stc.nd1-booklet.2025` p.11 |
| `us.f1040.l3a` | Money | Qualified dividends (40% exclusion on Line 13) | `nd-stc.nd1-booklet.2025` p.13 Line 13 |
| `us.f1040.l6b` | Money | Federally taxable Social Security benefits (100% exclusion on Line 15, excluding RRB Tier 1) | `nd-stc.nd1-booklet.2025` p.13 Line 15 |
| `us.f1040.l7a` | Money | Capital gain or loss (capital gain distributions when Schedule D not filed) | `nd-stc.nd1-booklet.2025` p.13 LTCG Ws. |
| `us.schd.l15`, `l16` | Money | Net long-term capital gain (`l15`) and combined Schedule D gain (`l16`) | `nd-stc.nd1-booklet.2025` p.13 LTCG Ws. |
| `us.w2.*.box1`, `us.w2.*.owner` | Money / Enum | Per-spouse W-2 wages (`us.f1040.l1z` aggregate) for Marriage Penalty Credit Worksheet | `nd-stc.nd1-booklet.2025` pp.14–15 |
| `us.ira.taxpayer.taxable`, `us.ira.spouse.taxable`, `us.1099-r.*.box2a`, `us.1099-r.*.owner`, `us.ssa-1099.*.box5`, `us.ssa-1099.*.owner`, `us.f1040.l5b` | Money / Enum | Per-spouse taxable IRA, pension/annuity, and SS benefits for Marriage Penalty Credit (`us.f1040.l4b`, `l5b`, `l6b` aggregates) | `nd-stc.nd1-booklet.2025` p.15 |
| `us.schse.taxpayer.l3`, `us.schse.spouse.l3`, `us.schse.taxpayer.l13`, `us.schse.spouse.l13` | Money | Per-spouse net SE income less SE tax deduction for Marriage Penalty Credit | `nd-stc.nd1-booklet.2025` p.15 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `box17` | String / Money | Employer state (`"ND"`) and North Dakota income tax withheld | `nd-stc.nd1-booklet.2025` p.15 Line 26 |
| `us.1099-int.*.box3` | Money | Interest on U.S. savings bonds and Treasury obligations | `nd-stc.nd1-booklet.2025` p.12 Line 5 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `nd-stc.nd1-booklet.2025` p.12 Line 5 |
| `us.1099-*.state` / withholding | Money | ND income tax withheld on 1099s / W-2G matching `"ND"` (excluding mineral extraction/production taxes) | `nd-stc.nd1-booklet.2025` p.15 Line 26 |

### North Dakota State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nd.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `nd-stc.nd1-booklet.2025` pp.4–5 |
| `nd.reciprocity_mn_mt` | Boolean | Filing solely for MN/MT reciprocity withholding refund (`Item F`) | `nd-stc.nd1-booklet.2025` pp.6, 11 |
| `nd.estimated_payments` | Money | 2025 Form ND-1ES / ND-1EXT payments plus 2024 overpayment applied | `nd-stc.nd1-booklet.2025` p.15 Line 27 |
| `nd.other_state_credit_claimed` | Boolean | Claiming Schedule ND-1CR credit for tax paid to another state | `nd-stc.nd1-booklet.2025` p.14 Line 21 |
| `nd.military_retirement_pay` | Money | Taxable U.S. armed forces / reserve / National Guard / dual-status technician retirement pay (or surviving spouse benefit) included in `1040 l5b` (default `$0`) | `nd-stc.nd1-booklet.2025` p.2, p.13 Line 14; `N.D.C.C. § 57-38-30.3(2)(r)` |
| `nd.rrb_benefits` | Money | Taxable U.S. Railroad Retirement Board benefits (including Tier 1 on `RRB-1099`, default `$0`) | `nd-stc.nd1-booklet.2025` pp.12–13 Lines 8, 15 |
| `nd.refund.apply_to_estimated_tax` | Money | Overpayment on Line 29 applied to 2026 estimated tax | `nd-stc.nd1-booklet.2025` p.15 Line 30 |

## Lines

### Form ND-1: Federal Starting Point & Additions/Subtractions (Page 1)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nd.nd1.l1a` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | `nd-stc.nd1.2025` p.1 Line 1a |
| `nd.nd1.l1b` | Federal taxable income | `us.f1040.l15` if `> 0`, else `us.f1040.l11a - us.f1040.l12e - us.f1040.l13a - us.f1040.l13b` (negative FTI entered with minus sign) | whole dollars | `nd-stc.nd1.2025` p.1 Line 1b; `nd-stc.nd1-booklet.2025` p.11 |
| `nd.nd1.l2` | Planned gift / endowment tax credit add-back | `$0` in Tier 1 (`Unsupported` if Schedule ND-1PG / ND-1QEC claimed) | whole dollars | `nd-stc.nd1-booklet.2025` p.12 Line 2 |
| `nd.nd1.l3` | Total other additions (Schedule ND-1SA) | `$0` in Tier 1 (`Unsupported` if ND-1SA additions supplied) | whole dollars | `nd-stc.nd1.2025` p.1 Line 3; `nd-stc.nd1sa.2025` |
| `nd.nd1.l4a` | Total additions | `nd.nd1.l2 + nd.nd1.l3` | whole dollars | `nd-stc.nd1.2025` p.1 Line 4a |
| `nd.nd1.l4b` | Subtotal | `nd.nd1.l1b + nd.nd1.l4a` | whole dollars | `nd-stc.nd1.2025` p.1 Line 4b |
| `nd.nd1.l5` | Interest from U.S. obligations | `sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8)` | whole dollars | `nd-stc.nd1-booklet.2025` p.12 Line 5 |
| `nd.nd1.l6` | Net long-term capital gain exclusion (40%) | `round_dollars(max(0, net_ltcg) * 40%)`, where `net_ltcg = min(max(0, us.schd.l15), max(0, us.schd.l16))` (or `max(0, us.f1040.l7a)` capital gain distribution when no Schedule D) | whole dollars | `nd-stc.nd1-booklet.2025` pp.12–13 LTCG Ws.; `N.D.C.C. § 57-38-30.3(2)(d)(1)` |
| `nd.nd1.l7` | Exempt income of eligible Native American | `$0` in Tier 1 (`Unsupported` if claimed) | whole dollars | `nd-stc.nd1-booklet.2025` p.12 Line 7 |
| `nd.nd1.l8` | U.S. Railroad Retirement Board benefits | `nd.rrb_benefits` | whole dollars | `nd-stc.nd1-booklet.2025` pp.12–13 Lines 8, 15 |
| `nd.nd1.l9` | Licensed peace officer retirement exclusion | `$0` in Tier 1 (`Unsupported` if claimed) | whole dollars | `nd-stc.nd1-booklet.2025` p.12 Line 9 |
| `nd.nd1.l10` | Nonresident SCRA military pay | `$0` (full-year resident only; `Unsupported` if `nd.residency != full_year_resident`) | whole dollars | `nd-stc.nd1-booklet.2025` p.12 Line 10 |
| `nd.nd1.l11` | Military pay exclusion (active/reserve/Guard) | `$0` in Tier 1 (`Unsupported` if active-duty/reserve military pay exclusion claimed) | whole dollars | `nd-stc.nd1-booklet.2025` p.13 Line 11 |
| `nd.nd1.l12` | ND College SAVE account deduction | `$0` in Tier 1 (`Unsupported` if claimed; max `$5,000` / `$10,000` MFJ) | whole dollars | `nd-stc.nd1-booklet.2025` p.13 Line 12 |
| `nd.nd1.l13` | Qualified dividend exclusion (40%) | `round_dollars(us.f1040.l3a * 40%)` | whole dollars | `nd-stc.nd1-booklet.2025` p.13 Line 13; `N.D.C.C. § 57-38-30.3(2)(d)(2)` |
| `nd.nd1.l14` | Military retirement benefit exclusion (100%) | `min(us.f1040.l5b, nd.military_retirement_pay)` | whole dollars | `nd-stc.nd1-booklet.2025` p.13 Line 14; `N.D.C.C. § 57-38-30.3(2)(r)` |
| `nd.nd1.l15` | Social security benefit exclusion (100%) | `max(0, us.f1040.l6b - taxable_rrb_tier1)` (when no RRB Tier 1, equals `us.f1040.l6b`) | whole dollars | `nd-stc.nd1-booklet.2025` p.13 Line 15; `N.D.C.C. § 57-38-30.3(2)(s)` |
| `nd.nd1.l16` | Total other subtractions (Schedule ND-1SA) | `$0` in Tier 1 (`Unsupported` if ND-1SA subtractions supplied) | whole dollars | `nd-stc.nd1.2025` p.1 Line 16; `nd-stc.nd1sa.2025` |
| `nd.nd1.l17` | Total subtractions | `sum(nd.nd1.l5..l16)` | whole dollars | `nd-stc.nd1.2025` p.1 Line 17 |
| `nd.nd1.l18` | North Dakota taxable income | `max(0, nd.nd1.l4b - nd.nd1.l17)` | whole dollars | `nd-stc.nd1.2025` p.1 Line 18 |

### Form ND-1: Tax, Credits, Payments, and Refund / Balance Due (Page 2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nd.nd1.l19` | North Dakota taxable income (carryover) | `nd.nd1.l18` | whole dollars | `nd-stc.nd1.2025` p.2 Line 19 |
| `nd.nd1.l20` | North Dakota tax | `round_dollars(bracket_tax(nd.nd1.l19, us.filing_status))` using TY2025 HB 1158 indexed brackets (`0% / 1.95% / 2.50%`), or `$50`-band Tax Table (`round_dollars(bracket_tax(band_midpoint))`) when `< $100,000` (see Condition 4) | whole dollars | `nd-stc.tax-tables.2025` pp.1–8; `nd-stc.nd1-booklet.2025` pp.14, 20–27; `N.D.C.C. § 57-38-30.3(1)` |
| `nd.nd1.l21` | Credit for tax paid to another state | `$0` in Tier 1 (`Unsupported` if `nd.other_state_credit_claimed`) | whole dollars | `nd-stc.nd1.2025` p.2 Line 21 |
| `nd.nd1.l22` | Marriage penalty credit for joint filers | If `us.filing_status == mfj` and `nd.nd1.l18 > $81,036` and `min(q_tp, q_sp) > $47,550`: `min($312, max(0, mfj_schedule_tax(nd.nd1.l18) - (single_schedule_tax(min(q_tp, q_sp) - $47,550) + single_schedule_tax(nd.nd1.l18 - (min(q_tp, q_sp) - $47,550)))))`, else `$0` (worksheet lines 7, 9, and 10 all use p. 27 Tax Rate Schedules) | whole dollars | `nd-stc.nd1-booklet.2025` pp.14–15 Marriage Penalty Credit Ws. |
| `nd.nd1.l23` | Total other credits (Schedule ND-1TC) | `$0` in Tier 1 (`Unsupported` if Schedule ND-1TC credits claimed) | whole dollars | `nd-stc.nd1.2025` p.2 Line 23; `nd-stc.nd1tc.2025` |
| `nd.nd1.l24` | Total credits | `nd.nd1.l21 + nd.nd1.l22 + nd.nd1.l23` | whole dollars | `nd-stc.nd1.2025` p.2 Line 24 |
| `nd.nd1.l25` | Net tax liability | `max(0, nd.nd1.l20 - nd.nd1.l24)` | whole dollars | `nd-stc.nd1.2025` p.2 Line 25 |
| `nd.nd1.l26` | North Dakota income tax withheld | `sum(W-2 box 17 + 1099/W-2G state withholding)` where state == `"ND"` (excluding mineral extraction/production taxes) | whole dollars | `nd-stc.nd1-booklet.2025` p.15 Line 26 |
| `nd.nd1.l27` | Estimated tax paid (ND-1ES/EXT & 2024 carryforward) | `nd.estimated_payments` | whole dollars | `nd-stc.nd1-booklet.2025` p.15 Line 27 |
| `nd.nd1.l28` | Total payments | `nd.nd1.l26 + nd.nd1.l27` | whole dollars | `nd-stc.nd1.2025` p.2 Line 28 |
| `nd.nd1.l29` | Overpayment | If `nd.nd1.l28 > nd.nd1.l25`: `nd.nd1.l28 - nd.nd1.l25` (if `< $5`, enter `$0`); else `$0` | whole dollars | `nd-stc.nd1.2025` p.2 Line 29 |
| `nd.nd1.l30` | Amount applied to 2026 estimated tax | `min(nd.nd1.l29, max(0, nd.refund.apply_to_estimated_tax))` | whole dollars | `nd-stc.nd1.2025` p.2 Line 30 |
| `nd.nd1.l32` | Refund | `let r = max(0, nd.nd1.l29 - nd.nd1.l30 - nd.nd1.l31); if r < $5 { $0 } else { r }` | whole dollars | `nd-stc.nd1.2025` p.2 Line 32 |
| `nd.nd1.l33` | Tax due | If `nd.nd1.l28 < nd.nd1.l25`: `let d = nd.nd1.l25 - nd.nd1.l28; if d < $5 { $0 } else { d }`; else `$0` | whole dollars | `nd-stc.nd1.2025` p.2 Line 33 |
| `nd.nd1.l36` | Balance due | `nd.nd1.l33 + nd.nd1.l34 + nd.nd1.l35 + nd.nd1.l37` (`l34/l35/l37 = $0` in Tier 1) | whole dollars | `nd-stc.nd1.2025` p.2 Line 36 |
| `nd.summary.agi` | ND Federal AGI reference | `nd.nd1.l1a` | whole dollars | `nd-stc.nd1.2025` p.1 Line 1a |
| `nd.summary.taxable_income` | ND taxable income | `nd.nd1.l18` | whole dollars | `nd-stc.nd1.2025` p.1 Line 18 |
| `nd.summary.total_tax` | ND net tax liability | `nd.nd1.l25` | whole dollars | `nd-stc.nd1.2025` p.2 Line 25 |
| `nd.summary.refund_or_owed` | Net refund (+) or tax due (-) | `nd.nd1.l28 - nd.nd1.l25` (subject to `< $5` line-29/32/33 de minimis threshold on form lines) | whole dollars | `nd-stc.nd1.2025` p.2 Lines 29, 32, 33 |

## Conditions and edge cases

1. **Residency gate (`nd.residency`)**: Tier 1 applies ONLY when `nd.residency == "full_year_resident"`. Nonresidents and part-year residents must complete `Schedule ND-1NR` (`nd-stc.nd1-booklet.2025` p.11) and emit `Unsupported` on `["nd.residency"]`. If `nd.reciprocity_mn_mt = true`, emit `Unsupported`.
2. **Other-state tax credit (`nd.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["nd.other_state_credit_claimed"]` (`nd-stc.nd1-booklet.2025` p.14 Line 21).
3. **Rounding (`N.D.C.C. § 57-38-75`)**: Amounts under `$0.50` round down and `$0.50` or more round up to the nearest whole dollar, matching `Money::round_dollars`.
4. **2025 Consolidated Tax Brackets vs. `$50` Tax Table (`nd-stc.tax-tables.2025` pp.1–8; `N.D.C.C. § 57-38-30.3(1)`)**:
   - Under 2023 HB 1158 (`N.D.C.C. § 57-38-30.3`), North Dakota consolidated its 5 brackets into 3 brackets (`0.00%`, `1.95%`, `2.50%`), indexed annually for inflation. For TY2025 (`nd-stc.tax-tables.2025` p.8):
     - `single`: `$0–$48,475` (`0%`), `$48,475–$244,825` (`1.95%`), `> $244,825` (`$3,828.83 + 2.50%`)
     - `mfj` / `qss`: `$0–$80,975` (`0%`), `$80,975–$298,075` (`1.95%`), `> $298,075` (`$4,233.45 + 2.50%`)
     - `mfs`: `$0–$40,475` (`0%`), `$40,475–$149,025` (`1.95%`), `> $149,025` (`$2,116.73 + 2.50%`)
     - `hoh`: `$0–$64,950` (`0%`), `$64,950–$271,450` (`1.95%`), `> $271,450` (`$4,026.75 + 2.50%`)
   - Note: For taxable income `< $100,000`, `nd-stc.tax-tables.2025` pp.1–7 prints `$50`-wide rows evaluated at the midpoint (`band_lo + $25`, e.g., `$59,250–$59,300` -> `$59,275` -> `$211`). Above `$100,000`, the Rate Schedules apply directly. Tier 1 parameters in `crates/t4a-states-2025/params/nd.toml` `[tax_brackets]` store the exact continuous brackets; all `< $100,000` fixtures in `fixtures/states/2025/nd/` sit on exact `$50` band midpoints (`59,275`, `70,575`, `90,275`) so both Tax Table and exact Rate Schedule produce identical whole-dollar tax.
5. **Negative Federal Taxable Income (`nd-stc.nd1-booklet.2025` p.11 Line 1b)**: When federal deductions exceed FAGI (`us.f1040.l15 == $0`), Form ND-1 Line 1b uses the negative difference `us.f1040.l11a - us.f1040.l12e - us.f1040.l13a - us.f1040.l13b`. (With `$0` additions/subtractions, `nd.nd1.l18` floors at `$0`.)
6. **Federal Conformity / OBBBA (`nd-stc.nd1-booklet.2025` p.2)**: North Dakota perpetually conforms to federal taxable income (`IRC`), so TY2025 federal standard/itemized deduction increases (`$15,750 / $23,625 / $31,500`, `$40,000` SALT cap) and federal Schedule 1-A deductions (`$6,000` senior deduction, tips, overtime, auto loan interest) automatically flow into `nd.nd1.l1b`.
7. **Primary Residence Property Tax Credit (`nd-stc.prc.2025`; `N.D.C.C. § 57-02-08.9`, amended by 2025 HB 1176)**:
   - Increased from `$500` to up to **`$1,600`** per eligible primary residential property parcel with no age or income limits.
   - This is a **property tax credit** applied directly against the homeowner's county property tax statement via separate annual online application (`tax.nd.gov/prc`, Jan 1 – Apr 1), **NOT** an income tax credit on Form ND-1 or Schedule ND-1TC. (If the taxpayer itemizes real estate taxes on federal Schedule A, the property tax deduction already reflects the net tax paid after any PRC.)
8. **Marriage Penalty Credit (`nd.nd1.l22`, `nd-stc.nd1-booklet.2025` pp.14–15)**:
   - Applies only to `mfj` when `nd.nd1.l18 > $81,036` AND both spouses have qualified income AND the lower-earning spouse's qualified income (`wages + net SE less 1/2 SE tax + taxable IRA/pension/SS less ND Lines 8 & 15`) exceeds `$47,550`; capped at `$312`.
9. **`$5.00` De Minimis Payment / Refund Threshold (`nd-stc.nd1.2025` p.2 Lines 29, 32, 33)**: Overpayment, refund, and tax due strictly less than `$5` are entered as `$0`.
10. **Conformance & Scope Gate (`nd.scope`, `t4a-testkit::conformance` Checks 3 & 8)**:
    - **Clean `$0`-income resident baseline (Check 3)**: With only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `nd.residency = "full_year_resident"` set, all optional ND facts (`nd.estimated_payments`, `nd.other_state_credit_claimed`, `nd.military_retirement_pay`, `nd.rrb_benefits`, `nd.reciprocity_mn_mt`, `nd.refund.apply_to_estimated_tax`, etc.) default cleanly to `$0`/`false`, yielding `nd.nd1.l18 = $0`, `nd.nd1.l20 = $0`, `nd.nd1.l25 = $0` (`total_tax == $0`), and zero `Error` or `Unsupported` diagnostics.
    - **Scope gate (`nd.scope`)**: `nd.scope` must read `nd.residency` (emitting `Unsupported` when `!= "full_year_resident"`), `nd.other_state_credit_claimed`, `nd.reciprocity_mn_mt`, and `nd.unsupported.*` (e.g., `nd.unsupported.test`, plus out-of-scope Schedule ND-1SA / ND-1TC / ND-1FA / ND-1CS / active military pay / ND College SAVE / peace officer / Native American income claims) so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 6 Tier 1 scenarios in `fixtures/states/2025/nd/` are hand-derived and verified against `t4a-fed-2025` via `t4a check`:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `nd-single-w2.toml` | Single W-2 | Single, W-2 `$75,025`, ND wh `$600` | `l1a = 75025`, `l1b = 59275`, `l18 = 59275`, `l20 = 211`, `l26 = 600`, `l29 = 389` |
| `nd-mfj-dependents.toml` | MFJ + 2 dependents | MFJ, W-2 `$95,000` + `$75,000` (`$170,000`), ND wh `$2,000`, 2 dependents | `l1b = 138500`, `l18 = 138500`, `l20 = 1122`, `l22 = 0`, `l26 = 2000`, `l29 = 878` |
| `nd-senior-military-ss.toml` | Single senior + military retirement + SS | Age 67, W-2 `$85,005` (ND wh `$1,000`), military pension `$40,000`, int `$5,000`, SS `$20,000` (`l6b = 17000`) | `l1a = 147005`, `l1b = 127575` (after `$1,680` Sch 1-A), `l14 = 40000`, `l15 = 17000`, `l18 = 70575`, `l20 = 431`, `l29 = 569` |
| `nd-investor-treasury-ltcg.toml` | Single investor + Treasury + LTCG + QDiv | W-2 `$90,025` (ND wh `$2,000`), bank int `$1,000`, Treasury int `$4,000`, QDiv `$5,000`, LTCG `$20,000` | `l1b = 104275`, `l5 = 4000`, `l6 = 8000`, `l13 = 2000`, `l17 = 14000`, `l18 = 90275`, `l20 = 815`, `l29 = 1185` |
| `nd-high-earner-250pct.toml` | Single high-earner (`2.50%` bracket) | W-2 `$280,000`, ND wh `$4,000` | `l1b = 264250`, `l18 = 264250`, `l20 = 4314` (`> $244,825` `2.50%` bracket), `l33 = 314` |
| `nd-part-year-unsupported.toml` | Part-year boundary | `nd.residency = "part_year_resident"` | Emits `Unsupported` on `nd.residency` (Schedule ND-1NR out of Tier 1 scope) |

## Changes from prior year

- **TY2025 Bracket Indexing (`nd-stc.tax-tables.2025` p.8; `N.D.C.C. § 57-38-30.3(1)(g)`)**: Zero-bracket (`0.00%`), `1.95%`, and `2.50%` thresholds indexed for TY2025 (`Single`: `$48,475 / $244,825`; `MFJ/QSS`: `$80,975 / $298,075`; `MFS`: `$40,475 / $149,025`; `HoH`: `$64,950 / $271,450`).
- **Marriage Penalty Credit Thresholds (`nd-stc.nd1-booklet.2025` p.14)**: Joint taxable income threshold indexed to `$81,036` and lower-earning spouse qualified income threshold indexed to `$47,550` (max credit `$312`).
- **OBBBA Federal Conformity (`nd-stc.nd1-booklet.2025` p.2)**: Perpetual conformity to FTI (`Line 1b`) automatically incorporates TY2025 federal standard deduction increases (`$15,750 / $23,625 / $31,500`), `$40,000` SALT cap, and Schedule 1-A deductions (senior `$6,000`, tips, overtime, car loan interest).
- **Primary Residence Property Tax Credit (`nd-stc.prc.2025`; `N.D.C.C. § 57-02-08.9`)**: 2025 HB 1176 increased the separate property tax Primary Residence Credit from `$500` to up to `$1,600` (administered outside Form ND-1).
- **Employer Child Care Contribution Credit (`nd-stc.nd1-booklet.2025` p.2)**: 2025 SB 2282 created `Schedule ECC` / `Schedule ND-1TC` Line 10 (out of Tier 1 scope).

## Open questions

- **Tax Table (`< $100,000`) vs. Exact Rate Schedule (Stage B Resolution)**: `nd-stc.nd1-booklet.2025` p. 14 and `nd-stc.tax-tables.2025` p. 8 explicitly prescribe the `$50`-band Tax Table (`round_dollars(bracket_tax(band_lo + 25))` where `band_lo = floor(l19 / 50) * 50`, `$0` at `l19 <= zero_threshold`) when `nd.nd1.l19 < $100,000`, and the Tax Rate Schedules (`round_dollars(bracket_tax(l19))`) when `nd.nd1.l19 >= $100,000`. Stage C should implement that exact `< $100,000` `$50`-band midpoint lookup + `>= $100,000` Tax Rate Schedule dispatch (all `< $100,000` ND fixtures sit on exact `$50` band midpoints `59,275`, `70,575`, `90,275`, so both yield identical whole-dollar tax `$211`, `$431`, `$815`).

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W4b-Stage-B-NM-ND-Verifier`):**
  - **Sources (`research/sources/nd-2025.toml`):** `cargo xtask fetch-sources --filter nd-2025.toml` verified `9/9` primary North Dakota sources against SHA-256 hashes (`nd-stc.nd1.2025`, `nd-stc.nd1-booklet.2025`, `nd-stc.nd1sa.2025`, `nd-stc.nd1tc.2025`, `nd-stc.nd1nr.2025`, `nd-stc.tax-tables.2025`, `nd-stc.prc.2025`, `nd-leg.cc-57-38.2025`, `nd-leg.cc-57-02.2025`).
  - **Primary PDF, HTML & Statute Verification (`crates/t4a-states-2025/params/nd.toml`):** Independently checked cached `2025 Form ND-1` (pp. 1–2), `ND-1 Booklet` (pp. 2, 11–16), `2025 Tax Tables & Rate Schedules` (pp. 1, 3, 4, 6, 8), `tax.nd.gov/prc` HTML, `N.D.C.C. §§ 57-38-30.3, 57-38-75`, and `N.D.C.C. § 57-02-08.9`: confirmed TY2025 indexed brackets (`0% / 1.95% / 2.50%`), `< $100,000` `$50`-band midpoint Tax Table vs `>= $100,000` Tax Rate Schedules, FTI starting point (including negative FTI on Line 1b), Lines `5` (`100%` U.S. obligations), `6` (`40%` net LTCG), `8` (`100%` RRB), `13` (`40%` qualified dividends), `14` (`100%` military retirement), `15` (`100%` Social Security), Marriage Penalty Credit Worksheet (`l22`: `> $81,036` joint TI, `> $47,550` lower qualified income, max `$312`, p. 27 Rate Schedules on lines 7/9/10), `$5` de minimis threshold on Lines `29/32/33`, and Primary Residence Credit (`$1,600` under 2025 HB 1176) being a county property tax credit outside Form ND-1.
  - **Federal Node ID Corrections:** Replaced non-existent `us.f1040.l1z.taxpayer/spouse`, `us.f1040.l4b.*`, `us.f1040.l5b.*`, `us.schse.l3.*`, and `us.sch1.l15.*` with actual `t4a-fed-2025` node IDs (`us.w2.*.box1` + `owner`, `us.ira.{taxpayer,spouse}.taxable`, `us.1099-r.*.box2a` + `owner`, `us.ssa-1099.*.box5` + `owner`, `us.schse.{taxpayer,spouse}.l3`, `us.schse.{taxpayer,spouse}.l13`), and clarified `nd.nd1.l22` Line 10 uses the MFJ Tax Rate Schedule on p. 27.
  - **Z3 Formal Verification (`formal/z3/verify_brackets.py`):** Verified `crates/t4a-states-2025/params/nd.toml` `[tax_brackets]` across all 5 filing statuses (`single`, `mfj`, `mfs`, `hoh`, `qss`) — exact boundary continuity, exact bounds, and whole-dollar & unrounded monotonicity across `$0..$10^9` (`[PASS]`).
  - **Fixtures & `t4a-testkit` Readiness:** Verified all 6 `fixtures/states/2025/nd/*.toml` files parse cleanly via `tomllib` with quoted `[expected]` strings, verified all expected values by hand against `nd-stc.tax-tables.2025` (`$211`, `$431`, `$815`, `$1,122`, `$4,314`), and passed federal-only `t4a check` on `6/6` ND fixtures (`0` failures). Confirmed Check 5 withholding linearity (`+$1,234` / `+$1,111` at `$0` initial tax -> `nd.summary.refund_or_owed` shifts linearly while `l29/l32/l33` enforce `< $5 -> $0`), Check 3 `$0`-income defaults, Check 6 monotonicity, and Check 8 `nd.scope` (`nd.residency`, `nd.other_state_credit_claimed`, `nd.reciprocity_mn_mt`, `nd.unsupported.*`) refusal contract.

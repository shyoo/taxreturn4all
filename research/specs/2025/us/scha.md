# Schedule A — TY2025

| | |
|---|---|
| Form | `scha` |
| Sources | `irs.blank.f1040sa.2025`, `irs.i1040sca.2025`, `irs.p936.2025`, `irs.p526.2025` in `research/sources/*.toml` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex implementation agent, independent of spec author, 2026-10-21: checked every listed line/formula, parameter and worked example against the hash-verified cached TY2025 Schedule A (created Nov.20,2025), Dec.8,2025 Schedule A instructions, Pub936 (Oct.28,2025), and Pub526 (Feb.5,2026). Supported numerical examples are engine tests; narrative valuation/legal-fact examples were checked for source attribution and evidence/unsupported boundaries, not claimed as automated legal/valuation decisions. See correction and implementation limits below. Integration recheck 2026-10-22: scope and corrections recorded under Open questions. |
| Scope | Partially supported: medical floor, paid income/property taxes, SALT phase-down, qualified home mortgage interest and ordinary points/refinancing, ordinary charitable gifts. Unsupported cases are explicit below. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.scha.medical.*.paid` | Money | Eligible unreimbursed expense actually paid for an eligible person; exclude tax-free HSA reimbursements and amounts deducted elsewhere | irs.i1040sca.2025 pp.1–3, line 1 |
| `us.scha.taxes.*.amount` | Money | Tax actually paid, assessed type, allocation to taxpayer, and refund adjustments; escrow deposits alone are insufficient | irs.i1040sca.2025 pp.3–7, lines 5–6 |
| `us.scha.sales_tax_election` | Boolean | Elect general sales taxes instead of income taxes; actual eligible receipts supported; optional table calculation unsupported pending separate spec | irs.i1040sca.2025 pp.3–6 |
| `us.scha.salt_exclusions.*` | Money | Excluded Puerto Rico, Form 2555 lines 45/50, Form 4563 line 15; nonzero requires unsupported foreign-income diagnostic | irs.i1040sca.2025 p.7 worksheet lines 3a–3d |
| `us.1098.*.box1` | Money | Interest reported; qualify and allocate before deduction | irs.p936.2025 pp.10,16 |
| `us.1098.*.box6` | Money | Purchase points reported; qualify before deduction | irs.p936.2025 pp.8–10 |
| `us.scha.mortgage.*` | Record | Secured qualified home, ownership/payment share, original/acquisition/refinance dates, old principal, use of each advance, balances/payment history, prepaid interest, interest not on 1098, remaining points, lender continuity and term | irs.p936.2025 pp.3–6,8–16 |
| `us.scha.charity.*` | Record | Qualified organization category, delivery date, cash/property amount, FMV, basis, holding period, goods/services received, records/acknowledgment, appraisals and carryover origin/category/year | irs.p526.2025 pp.3–5,17–19,22–33 |
| `us.scha.itemize_election` | Boolean | Elect itemizing even below standard deduction | irs.blank.f1040sa.2025 p.1 line 18 |

## Lines

All amounts use exact Money/Rate; aggregate cents before whole-dollar line rounding per conventions. Worksheet references within each named worksheet use that worksheet's line ids. No nonzero unsupported input may be replaced by zero.

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.scha.l1` | Medical and dental expenses | Sum eligible paid amounts after reimbursements and exclusions | dollars | irs.i1040sca.2025 pp.1–3 |
| `us.scha.l2` | AGI | `us.f1040.l11b` | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l3` | Medical floor | l2 × `us.param.medical.agi_floor_rate` (7.5%) | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l4` | Medical deduction | max(0,l1−l3) | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l5a` | Income or general sales taxes | Sum eligible income taxes (including W-2 state/local withholding and estimates paid), or elected eligible general sales taxes; never both | dollars | irs.i1040sca.2025 pp.3–6 |
| `us.scha.l5b` | Real estate taxes | Deductible assessed real property taxes paid, excluding service charges/improvements; allocate purchase/sale period | dollars | irs.i1040sca.2025 pp.6–7 |
| `us.scha.l5c` | Personal property taxes | Paid tax based only on value and imposed annually | dollars | irs.i1040sca.2025 p.7 |
| `us.scha.l5d` | Total SALT | l5a+l5b+l5c | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l5e` | Limited SALT | SALT worksheet l10, or min(l5d,cap/divisor) if no MAGI addbacks and AGI at/below threshold; if l5d at/below floor/divisor use l5d | dollars | irs.i1040sca.2025 p.7 |
| `us.scha.l6` | Other taxes | Eligible foreign income taxes elected as deduction (never also credit); GST unsupported | dollars | irs.i1040sca.2025 p.7 |
| `us.scha.l7` | Taxes total | l5e+l6 | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l8` | Nonacquisition proceeds checkbox | Check when any outstanding mortgage proceeds were not all used to buy, build or substantially improve secured home; apply grandfathered-debt exception and Pub936 qualification; no amount | none | irs.i1040sca.2025 p.8, Line8 |
| `us.scha.l8a` | Mortgage interest/points on 1098 | Qualified deductible reported share after Table 1 limits and points qualification; prior-year refund is separate income question | dollars | irs.i1040sca.2025 p.8; irs.p936.2025 pp.14–16 |
| `us.scha.l8b` | Mortgage interest not on 1098 | Qualified deductible unreported share after limits, with required lender/shared-borrower statement | dollars | irs.i1040sca.2025 pp.8–9 |
| `us.scha.l8c` | Points not on 1098 | Currently deductible unreported points after qualification, amortization and Table 1 ratio | dollars | irs.i1040sca.2025 p.9; irs.p936.2025 p.16 |
| `us.scha.l8d` | Reserved | No amount | none | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l8e` | Mortgage total | l8a+l8b+l8c | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l9` | Investment interest | Allow only instructions exception: expense strictly below interest + ordinary dividends − qualified dividends, no other deductible investment expenses, no prior-year disallowed interest; otherwise unsupported Form 4952 | dollars | irs.i1040sca.2025 p.9 |
| `us.scha.l10` | Interest total | l8e+l9 | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l11` | Cash gifts | Qualified deductible cash gifts net benefits and subject to charity limits; exclude QCD already excluded from IRA income | dollars | irs.i1040sca.2025 pp.9–10; irs.p526.2025 pp.22–28 |
| `us.scha.l12` | Noncash gifts | Qualified deductible property value after basis/FMV rules and percentage limits; attach Form 8283 if total noncash deduction **before income limits** exceeds $500; unsupported attachment path blocks completion | dollars | irs.i1040sca.2025 p.10; irs.p526.2025 pp.17–19,33 |
| `us.scha.l13` | Carryover | Prior-year qualifying gifts allowed under category/order/expiry rules; unsupported complex carryovers block completion | dollars | irs.p526.2025 pp.28–29 |
| `us.scha.l14` | Charity total | l11+l12+l13 | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l15` | Disaster casualty/theft | Unsupported Form 4684; cannot assume loss deductible | dollars | irs.i1040sca.2025 pp.10–11 |
| `us.scha.l16` | Other deductions | Unsupported other itemized deductions until individually specified, including gambling losses, IRD estate tax and qualified disaster losses | dollars | irs.i1040sca.2025 p.11 |
| `us.scha.l17` | Itemized deductions | l4+l7+l10+l14+l15+l16 → `us.f1040.l12e` when itemizing | dollars | irs.blank.f1040sa.2025 p.1 |
| `us.scha.l18` | Elect itemizing | Set checkbox if explicit election despite lower standard deduction; coordinate forced MFS itemization | none | irs.blank.f1040sa.2025 p.1; irs.i1040sca.2025 p.1 |

State and Local Tax Deduction Worksheet (MFS divisor applied only at l10).

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.scha.ws.salt.l1` | Starting cap | `us.param.salt.cap` = 40000 after l5d eligibility test | dollars | irs.i1040sca.2025 p.7, worksheet l1 |
| `us.scha.ws.salt.l2` | AGI | `us.f1040.l11b` | dollars | irs.i1040sca.2025 p.7, worksheet l2 |
| `us.scha.ws.salt.l3a` | Puerto Rico | Excluded Puerto Rico income; nonzero unsupported | dollars | irs.i1040sca.2025 p.7, worksheet l3a |
| `us.scha.ws.salt.l3b` | 2555 income | Form 2555 l45; nonzero unsupported | dollars | irs.i1040sca.2025 p.7, worksheet l3b |
| `us.scha.ws.salt.l3c` | 2555 housing | Form 2555 l50; nonzero unsupported | dollars | irs.i1040sca.2025 p.7, worksheet l3c |
| `us.scha.ws.salt.l3d` | 4563 income | Form 4563 l15; nonzero unsupported | dollars | irs.i1040sca.2025 p.7, worksheet l3d |
| `us.scha.ws.salt.l3e` | Add exclusions | l3a+l3b+l3c+l3d | dollars | irs.i1040sca.2025 p.7, worksheet l3e |
| `us.scha.ws.salt.l4` | MAGI | l2+l3e | dollars | irs.i1040sca.2025 p.7, worksheet l4 |
| `us.scha.ws.salt.l5` | Threshold | `us.param.salt.phase_down_threshold.<status>` | dollars | irs.i1040sca.2025 p.7, worksheet l5 |
| `us.scha.ws.salt.l6` | Excess | If l4≤l5 skip l7/l8, l9=l1; else l4−l5 | dollars | irs.i1040sca.2025 p.7, worksheet l6 |
| `us.scha.ws.salt.l7` | Reduction | l6 × `us.param.salt.phase_down_rate` = 30% | dollars | irs.i1040sca.2025 p.7, worksheet l7 |
| `us.scha.ws.salt.l8` | Reduced cap | l1−l7 | dollars | irs.i1040sca.2025 p.7, worksheet l8 |
| `us.scha.ws.salt.l9` | Floor | max(l8,`us.param.salt.floor`=10000); if no excess use l1 | dollars | irs.i1040sca.2025 p.7, worksheet l9 |
| `us.scha.ws.salt.l10` | Deduction | min(`us.scha.l5d`,l9/(MFS ? `us.param.salt.mfs_divisor`:1)) | dollars | irs.i1040sca.2025 p.7, worksheet l10 |

Pub 936 Table 1: one worksheet combines the main and second qualified home.

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.scha.ws.mortgage.l1` | Grandfathered debt | Average qualifying pre-October 14, 1987 debt, including eligible refinances | dollars | irs.p936.2025 p.14 Table 1 l1; pp.15–17 instructions |
| `us.scha.ws.mortgage.l2` | Older acquisition debt | Average debt after October 13, 1987 and before December 16, 2017 | dollars | irs.p936.2025 p.14 Table 1 l2; pp.15–17 instructions |
| `us.scha.ws.mortgage.l3` | Older cap | 1000000 (500000 MFS); missing mortgage parameter | dollars | irs.p936.2025 p.14 Table 1 l3; pp.15–17 instructions |
| `us.scha.ws.mortgage.l4` | Larger | max(l1,l3) | dollars | irs.p936.2025 p.14 Table 1 l4; pp.15–17 instructions |
| `us.scha.ws.mortgage.l5` | Older debt total | l1+l2 | dollars | irs.p936.2025 p.14 Table 1 l5; pp.15–17 instructions |
| `us.scha.ws.mortgage.l6` | Older qualified limit | min(l4,l5); if no newer debt or l6≥750000 (375000 MFS), l11=l6; skip l7–l10 | dollars | irs.p936.2025 p.14 Table 1 l6; pp.15–17 instructions |
| `us.scha.ws.mortgage.l7` | New acquisition debt | Average acquisition debt after December 15, 2017 | dollars | irs.p936.2025 p.14 Table 1 l7; pp.15–17 instructions |
| `us.scha.ws.mortgage.l8` | New cap | 750000 (375000 MFS); missing mortgage parameter | dollars | irs.p936.2025 p.14 Table 1 l8; pp.15–17 instructions |
| `us.scha.ws.mortgage.l9` | Larger | max(l6,l8) | dollars | irs.p936.2025 p.14 Table 1 l9; pp.15–17 instructions |
| `us.scha.ws.mortgage.l10` | Combined balance | l6+l7 | dollars | irs.p936.2025 p.14 Table 1 l10; pp.15–17 instructions |
| `us.scha.ws.mortgage.l11` | Qualified loan limit | min(l9,l10), unless shortcut at l6 | dollars | irs.p936.2025 p.14 Table 1 l11; pp.15–17 instructions |
| `us.scha.ws.mortgage.l12` | Average debt | Total qualifying mortgage average balances under pp.15–16; if l11≥l12 all relevant interest deductible and stop | dollars | irs.p936.2025 p.14 Table 1 l12; pp.15–17 instructions |
| `us.scha.ws.mortgage.l13` | Interest | Interest paid on l12 debts, excluding points and mortgage insurance | dollars | irs.p936.2025 p.14 Table 1 l13; pp.15–17 instructions |
| `us.scha.ws.mortgage.l14` | Ratio | l11/l12 rounded to three decimal places; do not divide if stopped at l12 | 3 decimals | irs.p936.2025 p.14 Table 1 l14; pp.15–17 instructions |
| `us.scha.ws.mortgage.l15` | Deductible mortgage interest | l13×l14 → split l8a/l8b by reporting status | dollars | irs.p936.2025 p.14 Table 1 l15; pp.15–17 instructions |
| `us.scha.ws.mortgage.l16` | Other interest | l13−l15; not deductible as home mortgage interest; allocation elsewhere requires supported activity | dollars | irs.p936.2025 p.14 Table 1 l16; pp.15–17 instructions |
| `us.scha.ws.balance.l1` | First balance | First secured-qualified-home day balance; eligibility described below | dollars | irs.p936.2025 p.15 |
| `us.scha.ws.balance.l2` | Last balance | Last secured-qualified-home day balance; eligibility described below | dollars | irs.p936.2025 p.15 |
| `us.scha.ws.balance.l3` | Total | l1+l2; eligibility described below | dollars | irs.p936.2025 p.15 |
| `us.scha.ws.balance.l4` | Average | l3/2; eligibility described below | dollars | irs.p936.2025 p.15 |
| `us.scha.ws.interestbalance.l1` | Interest | Interest attributable to current year, including current-year interest paid in an earlier year, excluding points/future-year prepaid interest; eligibility described below | dollars | irs.p936.2025 p.15 |
| `us.scha.ws.interestbalance.l2` | Annual rate | Annual rate; use lowest if varied; eligibility described below | exact Rate | irs.p936.2025 p.15 |
| `us.scha.ws.interestbalance.l3` | Average | l1/l2; eligibility described below | dollars | irs.p936.2025 p.15 |

Pub 526 Worksheet 2, only when no prior-year carryover. Each subtraction is floored at zero. Category-specific zero-input shortcuts on pp.27–28 apply. Conservation rows are specified for traceability but unsupported, not presumed absent.

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.scha.ws.charity.l1` | Farmer QCC | Unsupported farmer/rancher qualified conservation gifts | dollars | irs.p526.2025 p.27, Worksheet 2 l1 |
| `us.scha.ws.charity.l2` | Other QCC | Unsupported other conservation gifts | dollars | irs.p526.2025 p.27, Worksheet 2 l2 |
| `us.scha.ws.charity.l3` | Reserved | No amount | none | irs.p526.2025 p.27, Worksheet 2 l3 |
| `us.scha.ws.charity.l4` | Capital gain for use | Capital gain property held for use of charity (trust); unsupported | dollars | irs.p526.2025 p.27, Worksheet 2 l4 |
| `us.scha.ws.charity.l5` | Other for use | Other gifts for use of charity; unsupported trust arrangements | dollars | irs.p526.2025 p.27, Worksheet 2 l5 |
| `us.scha.ws.charity.l6` | Other organization capital gain | Capital gain gifts to non-50%-limit organizations | dollars | irs.p526.2025 p.27, Worksheet 2 l6 |
| `us.scha.ws.charity.l7` | Other organization gifts | Other gifts to non-50%-limit organizations | dollars | irs.p526.2025 p.27, Worksheet 2 l7 |
| `us.scha.ws.charity.l8` | 50% organization capital gain | Capital gain gifts deducted at FMV to 50%-limit organizations | dollars | irs.p526.2025 p.27, Worksheet 2 l8 |
| `us.scha.ws.charity.l9` | 50% organization noncash | Noncash other than unreduced capital gain FMV to 50%-limit organizations | dollars | irs.p526.2025 p.27, Worksheet 2 l9 |
| `us.scha.ws.charity.l10` | 50% organization cash | Cash gifts to 50%-limit organizations | dollars | irs.p526.2025 p.27, Worksheet 2 l10 |
| `us.scha.ws.charity.l11` | AGI | `us.f1040.l11b` | dollars | irs.p526.2025 p.27, Worksheet 2 l11 |
| `us.scha.ws.charity.l12` | 60% ceiling | l11×60% | dollars | irs.p526.2025 p.27, Worksheet 2 l12 |
| `us.scha.ws.charity.l13` | Cash deduction | min(l10,l12) | dollars | irs.p526.2025 p.27, Worksheet 2 l13 |
| `us.scha.ws.charity.l14` | Cash carryover | l10−l13 | dollars | irs.p526.2025 p.27, Worksheet 2 l14 |
| `us.scha.ws.charity.l15` | 50% ceiling | l11×50% | dollars | irs.p526.2025 p.27, Worksheet 2 l15 |
| `us.scha.ws.charity.l16` | Remaining 50% | l15−l13 | dollars | irs.p526.2025 p.27, Worksheet 2 l16 |
| `us.scha.ws.charity.l17` | Noncash deduction | min(l9,l16) | dollars | irs.p526.2025 p.27, Worksheet 2 l17 |
| `us.scha.ws.charity.l18` | Noncash carryover | l9−l17 | dollars | irs.p526.2025 p.27, Worksheet 2 l18 |
| `us.scha.ws.charity.l19` | 50% ceiling | l11×50% | dollars | irs.p526.2025 p.27, Worksheet 2 l19 |
| `us.scha.ws.charity.l20` | 50% organization gifts | l8+l9+l10 | dollars | irs.p526.2025 p.27, Worksheet 2 l20 |
| `us.scha.ws.charity.l21` | Remaining 50% | l19−l20 | dollars | irs.p526.2025 p.27, Worksheet 2 l21 |
| `us.scha.ws.charity.l22` | 30% ceiling | l11×30% | dollars | irs.p526.2025 p.27, Worksheet 2 l22 |
| `us.scha.ws.charity.l23` | Other 30% gifts | l5+l7 | dollars | irs.p526.2025 p.27, Worksheet 2 l23 |
| `us.scha.ws.charity.l24` | Other 30% deduction | min(l21,l22,l23) | dollars | irs.p526.2025 p.27, Worksheet 2 l24 |
| `us.scha.ws.charity.l25` | Other 30% carryover | l23−l24 | dollars | irs.p526.2025 p.27, Worksheet 2 l25 |
| `us.scha.ws.charity.l26` | 50% ceiling | l11×50% | dollars | irs.p526.2025 p.27, Worksheet 2 l26 |
| `us.scha.ws.charity.l27` | Earlier gifts | l9+l10 | dollars | irs.p526.2025 p.27, Worksheet 2 l27 |
| `us.scha.ws.charity.l28` | Remaining 50% | l26−l27 | dollars | irs.p526.2025 p.27, Worksheet 2 l28 |
| `us.scha.ws.charity.l29` | 30% ceiling | l11×30% | dollars | irs.p526.2025 p.27, Worksheet 2 l29 |
| `us.scha.ws.charity.l30` | Capital gain 30% deduction | min(l8,l28,l29) | dollars | irs.p526.2025 p.27, Worksheet 2 l30 |
| `us.scha.ws.charity.l31` | Capital gain 30% carryover | l8−l30 | dollars | irs.p526.2025 p.27, Worksheet 2 l31 |
| `us.scha.ws.charity.l32` | 50% ceiling | l11×50% | dollars | irs.p526.2025 p.28, Worksheet 2 l32 |
| `us.scha.ws.charity.l33` | Earlier deductions | l13+l17+l24+l30 | dollars | irs.p526.2025 p.28, Worksheet 2 l33 |
| `us.scha.ws.charity.l34` | Remaining 50% | l32−l33 | dollars | irs.p526.2025 p.28, Worksheet 2 l34 |
| `us.scha.ws.charity.l35` | 30% ceiling | l11×30% | dollars | irs.p526.2025 p.28, Worksheet 2 l35 |
| `us.scha.ws.charity.l36` | Remaining other 30% | l35−l24 | dollars | irs.p526.2025 p.28, Worksheet 2 l36 |
| `us.scha.ws.charity.l37` | Remaining capital 30% | l35−l30 | dollars | irs.p526.2025 p.28, Worksheet 2 l37 |
| `us.scha.ws.charity.l38` | 20% ceiling | l11×20% | dollars | irs.p526.2025 p.28, Worksheet 2 l38 |
| `us.scha.ws.charity.l39` | 20% gifts | l4+l6 | dollars | irs.p526.2025 p.28, Worksheet 2 l39 |
| `us.scha.ws.charity.l40` | 20% deduction | min(l34,l36,l37,l38,l39) | dollars | irs.p526.2025 p.28, Worksheet 2 l40 |
| `us.scha.ws.charity.l41` | 20% carryover | l39−l40 | dollars | irs.p526.2025 p.28, Worksheet 2 l41 |
| `us.scha.ws.charity.l42` | QCC 50% ceiling | l11×50%; unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l42 |
| `us.scha.ws.charity.l43` | Earlier deductions | l13+l17+l24+l30+l40; unsupported QCC path | dollars | irs.p526.2025 p.28, Worksheet 2 l43 |
| `us.scha.ws.charity.l44` | Remaining 50% | l42−l43; unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l44 |
| `us.scha.ws.charity.l45` | QCC deduction | min(l2,l44); unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l45 |
| `us.scha.ws.charity.l46` | QCC carryover | l2−l45; unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l46 |
| `us.scha.ws.charity.l47` | QCC 100% ceiling | l11; unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l47 |
| `us.scha.ws.charity.l48` | Earlier deductions | l13+l17+l24+l30+l40+l45; unsupported QCC path | dollars | irs.p526.2025 p.28, Worksheet 2 l48 |
| `us.scha.ws.charity.l49` | Remaining AGI | l47−l48; unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l49 |
| `us.scha.ws.charity.l50` | Farmer QCC deduction | min(l1,l49); unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l50 |
| `us.scha.ws.charity.l51` | Farmer QCC carryover | l1−l50; unsupported QCC | dollars | irs.p526.2025 p.28, Worksheet 2 l51 |
| `us.scha.ws.charity.l52` | Total deduction | l13+l17+l24+l30+l40+l45+l50; allocate cash to l11/noncash to l12 | dollars | irs.p526.2025 p.28, Worksheet 2 l52 |

## Conditions and edge cases

- SALT: use worksheet exactly, including MFS halving after floor, excluded foreign-income addbacks and low-paid-tax shortcut. Existing parameters: `us.param.salt.cap`, `.floor`, `.mfs_divisor`, `.phase_down_rate`, `.phase_down_threshold.<status>`. Medical: `us.param.medical.agi_floor_rate`; eligible medical mileage `us.param.mileage.medical_moving`, charity mileage `us.param.mileage.charitable`. No deduction twice for employer-paid premiums, HSA distributions, self-employed health insurance, or reimbursements. Long-term-care premium age caps require missing parameters and are unsupported pending implementation (irs.i1040sca.2025 pp.1–3,7).
- Mortgage: secured debt on taxpayer's main/qualified second home and paid by taxpayer; not all 1098 interest qualifies. Acquisition proceeds must buy/build/substantially improve the securing home. The $1,000,000/$500,000 versus $750,000/$375,000 limits combine old/new debt, reduced by grandfathered debt. Binding contract before December 15, 2017, purchase before April 1, 2018, with contractual closing before January 1, 2018 may retain older treatment. Refinance preserves acquisition character only to old principal balance; extra proceeds qualify only by eligible use. Track original debt category through refinances (irs.i1040sca.2025 p.8; irs.p936.2025 pp.11–14).
- Grandfathered debt must remain secured since October 13, 1987. Refinancing preserves it only up to old principal and remaining old term; original nonamortizing/balloon debt exception extends through first refinance, at most 30 years. Tax-exempt-security-financed interest is not deductible (irs.p936.2025 pp.6,13).
- Average balances: first/last method requires no additional borrowing, no prepayment beyond one month's principal, and level payments at least semiannually. Interest/rate method requires qualified security all year and interest paid at least monthly. Lender annual average or monthly balances are alternatives. Mixed-use debt requires category-specific monthly tracking; apply principal first to nonacquisition home equity, then grandfathered, then acquisition debt, rather than an undifferentiated average. Do not use box 2 alone as annual average (irs.p936.2025 pp.15–16).
- Points: immediate deduction requires main-home security, customary local practice/amount, cash method, true interest rather than services, own closing funds plus seller points at least points charged (no borrowing from lender/broker), main-home purchase/build use, points as percent of principal and clearly shown on settlement. Improvement exception requires first six tests. Second-home points amortize. Refinance points amortize except qualifying own-funded improvement share; exclude service fees. Ratable method requires secured home, cash basis, term at most 30 years, customary terms if over 10 years, and principal at most $250,000 or at most four points for ≤15-year term/six for longer. Otherwise original-issue-discount method unsupported. Unamortized points are deductible on early termination except same-lender refinance, where spread over new term. Multiply otherwise deductible points by Table 1 ratio when limited (irs.p936.2025 pp.8–9,16).
- Exclude future-year prepaid interest, mortgage insurance (2025 line 8d reserved), government-paid amounts and nondeductible personal-use loan proceeds. Required seller/shared-interest statements retain PII only in local return data, never fixtures. Unsupported: Form 8396 mortgage credit, co-op allocation, rental/divided-use homes, redeemable ground rents, reverse-mortgage/OID calculations, divorce-related allocation and business tracing until separately specified; emit diagnostic instead of using full box 1 (irs.p936.2025 pp.4–6,9,17; irs.i1040sca.2025 pp.8–9).
- Charitable limits classify recipient and gift, not just total value: cash to first-category organizations uses 60%; other noncash 50%; unreduced capital gain FMV to first category 30%; ordinary gifts to second category or for-use gifts 30%; capital gain to second category/for-use 20%. Mixed categories use Worksheet 2 in order, never independently sum each percentage ceiling. The election to reduce capital gain gifts to basis applies consistently to all such first-category gifts and carryovers. 2021 qualified cash carryovers use60% in2025, even if the contribution-year election had a higher limit (irs.i1040sca.2025 p.11, Line13). Ordinary carryovers retain category, expire after five succeeding years, use current gifts before same-category carryovers and oldest carryover first; first-category carryover before current gifts to other organizations. Prior carryovers disqualify Worksheet 2; complex changes in marital status, NOL or standard deduction years unsupported (irs.p526.2025 pp.23–29).
- Gifts require eligible organization and substantiation; subtract goods/services value. Cash gifts require bank record or charity receipt regardless of amount. Each gift of $250 or more needs timely written acknowledgment; do not aggregate separate gifts for that threshold. Clothing/household goods generally good used condition or better. Total noncash deduction **over $500 before income limits** requires Form 8283; generally over $5,000 per item/group of similar items requires qualified appraisal and Section B, with specified exceptions such as publicly traded securities. Phase 1 does not prepare Form 8283/appraisal attachments: diagnostic blocks filing where required; amount below trigger does not waive records (irs.i1040sca.2025 p.10; irs.p526.2025 pp.29–34).
- Unsupported charity: conservation easements, trusts/partial interests, vehicles/boats/airplanes, intellectual property, food inventory, bargain sales, foreign treaty gifts, donor-advised-fund special issues, property recapture and other special valuation; retain source's examples as future tests. No deduction for volunteer time, earmarked individual gifts, political donations, or QCD amounts excluded from income (irs.p526.2025 pp.6–21; irs.i1040sca.2025 p.10).

## Worked examples (become tests)

The numerical values below are transcribed from official examples; outputs for excluded paths are reference values plus an unsupported diagnostic, not claims of implemented coverage.

| Source | Inputs | Expected |
|---|---|---|
| irs.i1040sca.2025 p.9, dinner | Paid $70; dinner value $40 | Charitable gift $30 |
| irs.p936.2025 p.5, sale | Interest through April $1,220; sale May 7, six days' interest $50 | Deductible interest $1,270 |
| irs.p936.2025 p.8, ratable points | $100,000, 20-year loan; $4,800 points; three payments | 2025 $60; twelve-payment following year $240 |
| irs.p936.2025 pp.8–9, refinance Example 1 | $100,000 15-year refinance; $2,000 interest points + $1,000 service charge; six payments | $67 deduction; service charge nondeductible |
| irs.p936.2025 p.9, refinance Example 2 | Same; $25,000 improvement, $75,000 old principal | $500 immediate + $50 amortized = $550 |
| irs.p936.2025 p.9, funds Example 1 | $100,000 purchase loan; $1,000 points; own funds $750 | $750 now; $250 spread over loan |
| irs.p936.2025 p.9, funds Example 2 | Same plus seller paid $1,000 points | $1,750 now; $250 spread; basis reduced $1,000 |
| irs.p936.2025 p.9, early termination | $3,000 points over 15 years; $2,200 deducted through 2024; paid off 2025 | Remaining $800 deductible in 2025 |
| irs.p936.2025 p.12, acquisition Example 1 | June 3 cash purchase $175,000; July 15 mortgage $150,000 used for stocks | Full $150,000 acquisition debt within 90-day rule |
| irs.p936.2025 p.12, construction Example 2 | $45,000 own building funds; complete October 31; November 21 mortgage $36,000 | Full $36,000 acquisition debt |
| irs.p936.2025 p.13, grandfather refinance | 1986 $200,000 ten-year balloon; 1996 30-year refinance | Grandfathered for 30-year refinance term |
| irs.p936.2025 p.15, interest/rate average | Interest $2,500, 9% annual rate | Average $27,778 |
| irs.p936.2025 p.15, monthly average | Main home secured all year, twelve monthly average balances | Sum divided by twelve |
| irs.p936.2025 p.16, mixed use Example 1 | Old grandfather mortgage $500,000 owed; March second loan $200,000, improvement $180,000/car $20,000; ten $1,000 principal payments | Car debt remaining $10,000; acquisition average $150,000 |
| irs.p936.2025 p.16, mixed use Example 2 | Continuation into 2026; car balance extinguished October; acquisition $179,000 November/$178,000 December | Acquisition average $179,750 (future-year source example only) |
| irs.p936.2025 p.17, allocation | Mortgage averages personal $90,000/business $110,000; interest $14,000/$16,000; given home deduction $15,000 | Business allocation min($15,000,$16,500)=$15,000; unsupported business tracing |
| irs.p526.2025 p.4, dinner dance | Paid $65; benefit FMV $25 | Gift $40 |
| irs.p526.2025 p.5, auction | Paid $600 for beach-house week equal to fair rental value | No gift deduction |
| irs.p526.2025 p.5, film | Paid $40, regular admission $8 | Gift $32 |
| irs.p526.2025 p.5, state-credit Example 1 | Cash $1,000; 70% state credit | Gift $300; state-credit interaction unsupported |
| irs.p526.2025 p.5, state-credit Example 2 | Painting FMV $100,000; 10% state credit | No credit reduction; $100,000 before other limits; unsupported appraisal path |
| irs.p526.2025 p.5, state deduction | Cash $1,000; equal $1,000 state deduction | No reduction, $1,000 before other limits |
| irs.p526.2025 p.21, bargain sale | Ordinary-income property FMV $10,000/basis $4,000 sold to mosque for $2,000; AGI $20,000 | Contributed FMV $8,000; allocated basis/deduction $3,200; unsupported bargain sale |
| irs.p526.2025 p.24, category Examples 1–2 | Temple cash $200; synagogue clothing FMV $200 | Cash 60% category; clothing 50% category |
| irs.p526.2025 p.24, two 30% limits | AGI $50,000; first-category capital gain property $15,000; second-category cash $10,000 | Both fully deductible, total $25,000 |
| irs.p526.2025 p.26, limits example | AGI $50,000; worship cash $2,000, land FMV $28,000/basis $22,000 held >one year; private foundation cash $5,000 | Deduct $17,000; land carryover $13,000; foundation carryover $5,000; Form 8283 unsupported |
| irs.p526.2025 p.26, basis election | Same with 50% election for land | Deduct $25,000 ($2,000+$22,000+$1,000); foundation carryover $4,000 |
| irs.p526.2025 pp.28–29, carryover Example 1 | Prior cash $11,000/$10,000 deducted, carry $1,000; current AGI $20,000, cash $9,500 | Deduct $10,500, below $12,000 ceiling |
| irs.p526.2025 p.29, carryover Example 2 | AGI $24,000; 60%-cash $6,000; other 30%-cash $3,000; prior first-category capital gain carry $5,000 | Deduct $12,000; other 30% carry $2,000 |
| irs.p526.2025 p.29, refigure carryover | Prior AGI $50,000, property FMV $27,000/basis $20,000, deducted $15,000; current AGI $60,000, FMV $25,000/basis $24,000 with basis election | Refigured carry $5,000; current total $29,000 |
| irs.p936.2025 p.4, unsecured wraparound | Home sale100000; existing mortgage40000; buyer down10000 and wraparound note90000 not recorded/perfected | No home mortgage interest deduction on unsecured90000 note; require secured-debt evidence |
| irs.p526.2025 p.3, qualified-government Example1 | Cash to city police reward fund for information about crime | Qualified public-purpose contribution, deductible subject to other limits |
| irs.p526.2025 p.3, qualified-government Example2 | Voluntary Social Security trust fund gift not earmarked to an individual account | Gift to qualified US government organization deductible subject to other limits |
| irs.p526.2025 p.8, foster-child example | Foster-child expenses motivated by hoped-for adoption, not service to placing agency | No charitable deduction |
| irs.p526.2025 p.8, travel Example1 | Youth-group troop leader supervises camp setup, activities and return throughout trip | Travel expenses deductible despite enjoyment; require actual unreimbursed expenses |
| irs.p526.2025 p.8, travel Example2 | Sail island to island; eight hours daily counting marine life for qualified project | In most circumstances travel expenses not deductible; unresolved purpose/pleasure facts unsupported |
| irs.p526.2025 p.8, travel Example3 | Several hours each morning at charitable archaeological dig; rest of day recreation/sightseeing | No charitable travel deduction |
| irs.p526.2025 p.8, travel Example4 | Chosen representative attends charitable regional meeting all day; theater in evening | Travel deductible; theater cost excluded |
| irs.p526.2025 p.9, disaster-relief example | Gift to qualified disaster-relief organization versus gift earmarked to particular individual/family | General relief gift potentially deductible; individual/family earmark not deductible |
| irs.p526.2025 p.9, missionary example | Pay own child’s missionary service expenses | No charitable deduction for another person’s service expenses |
| irs.p526.2025 p.10, insurance example | Charity purchases cash-value life policy benefiting donor’s family with donated money | No deduction for any part of gift |
| irs.p526.2025 p.12, donated vehicle example | Vehicle cost9000 three years earlier; guide FMV6000; charity sale reported1098C2900; no exception | Deduction2900; attach1098C/8283; unsupported vehicle/attachment path |
| irs.p526.2025 p.13, partial-interest Example1 | Donate rent-free top floor of ten-story office building but retain ownership | No deduction for contributed partial use |
| irs.p526.2025 p.13, partial-interest Example2 | Donate one week use of vacation home; auction winner pays fair rental value | Owner no deduction under partial-interest rule; winner no deduction for equal-value benefit |
| irs.p526.2025 p.13, remainder-interest example | Keep lifetime residence right; give church remainder effective at death | Remainder interest potentially deductible; unsupported valuation/partial-interest path |
| irs.p526.2025 p.13, voting-stock example | Contribute voting stock but retain voting right | No deduction: substantial right retained, not undivided entire interest |
| irs.p526.2025 p.13, fractional-interest example | One-quarter undivided painting interest entitles museum to three months possession annually | Fractional interest; unsupported partial-interest/recapture path |
| irs.p526.2025 p.16, retained-car example | Give museum antique car ownership but retain possession in own collection | No current deduction; deductible only in later year giving up all use/possession/enjoyment; unsupported vehicle path |
| irs.p526.2025 p.17, coat example | Coat cost300 three years earlier; comparable thrift-store price50 | FMV/deduction limited50 |
| irs.p526.2025 p.18, car valuation example | Poor-condition car to school repair program; dealer guide1600 versus private-sale750 | FMV750; unsupported vehicle/attachment path |
| irs.p526.2025 p.18, bulk-books example | 500 religious books bought1000; seller claims retail3000; charity exempt-purpose use | Contribution at most1000 absent evidence similar bulk quantities sell higher; unsupported8283 path |
| irs.p526.2025 p.19, short-held-stock example | Stock held five months; FMV1000; basis800 | Deduction800; appreciation200 would be short-term gain; unsupported8283 path |
| irs.p526.2025 p.20, painting-use example | Painting donated to school: library study/display versus sold to fund school | Study/display related use; sale unrelated use; valuation limits/attachment reviewed or unsupported |
| irs.p526.2025 p.20, installment-note example | Donate note FMV10000/basis7000; recognize3000 short-term gain in contribution year | Gift10000; do not reduce for3000 gain included in income; unsupported installment-note path |
| irs.p526.2025 p.22, conditional-gift Example1 | School-gym donation refundable if fundraising target unmet | No deduction until refund possibility absent or negligible; unresolved condition unsupported |
| irs.p526.2025 p.22, conditional-gift Example2 | Land to city while used as park; other-use possibility absent/negligible | Deduction in contribution year, subject to ordinary limits; unsupported land appraisal/attachment path |

## Changes from prior year

The 2025 instructions explicitly implement the increased SALT limit and MAGI phase-down from P.L. 119-21: $40,000/$20,000 cap, $500,000/$250,000 threshold and $10,000/$5,000 floor. Use the printed 2025 worksheet, not a pre-enactment 2025 projection (irs.i1040sca.2025 pp.1,7). New Schedule 1-A deductions are separate from Schedule A and available to eligible itemizers (same p.1). Mortgage insurance line 8d remains reserved; do not infer a deduction from a populated Form 1098 box 5 (irs.blank.f1040sa.2025 p.1).

## Implemented input contract

- Medical: `us.scha.medical.*.{paid,is_eligible}`. Eligibility confirms the expense/person, payment timing, lack of reimbursement and no duplicate deduction. LTC premium limits use `us.scha.has_unsupported_medical`.
- Taxes: `us.scha.taxes.{income,sales,real_estate,personal_property,foreign_income}` are eligible paid amounts after allocation, excluding W-2 boxes 17/19 and 1099-B box 16 already transferred automatically. `us.scha.sales_tax_election` substitutes sales taxes for income taxes/withholding. Optional sales tables, GST and unresolved tax treatment use `us.scha.has_unsupported_taxes`. Foreign tax deduction plus `us.foreign_tax.elect_without_1116` emits an error.
- Mortgage Table 1: `us.scha.mortgage.{grandfathered_average,older_acquisition_average,newer_acquisition_average}` are substantiated category averages. Line 12 is their sum. `.is_eligible` confirms secured qualified-home/acquisition tracing, reporting share, vintage/refinancing treatment and removal of nonqualified interest. Form 1098 box 1 transfers automatically; `.interest_not_reported` supplies unreported qualified interest. Never use box 2 alone as an average. An optional single-loan `.average_method` (`first_last` or `interest_rate`), `.average_vintage` (`grandfathered`, `older`, `newer`) and `.average_is_eligible` feed the selected category in addition to aggregate inputs; do not enter the same loan twice. Inputs are `.first_balance`, `.last_balance`, or `.current_year_interest` and `.annual_rate_percent` (9 means 9%). Eligibility confirms all p.15 prerequisites. Mixed-use monthly reconstruction/date classification and special mortgages use `us.scha.has_unsupported_mortgage` unless independently substantiated category averages and qualified interest are available.
- Points: `us.scha.mortgage.points.*.{paid,eligible_immediate_share,previously_deducted,term_months,payments_this_year,is_reported,is_eligible,has_ended,is_same_lender_refinance}`. The engine computes ratable amounts and early termination balances. Eligibility confirms pp.8–9 immediate/ratable prerequisites and source of funds; seller-paid points require local home-basis adjustment. Same-lender early refinancing is unsupported until remaining points transfer to the new term. Nonzero box 6 without allocated records emits unsupported. Final points use the Table 1 ratio.
- Gifts: `us.scha.charity.<category>.*.{amount,benefits,is_eligible,has_acknowledgment}`. Categories are `cash_first`, `ordinary_first` (noncash), `capital_gain_first` (FMV), `ordinary_other` (cash only), `capital_gain_other`. `ordinary_other.is_noncash=true` is explicitly unsupported pending cash/noncash allocation. Eligibility attests qualified organization/category, records, delivery, and independently established deductible value after basis/FMV/election requirements. Automatic valuation, state-credit reductions and conditional/partial-interest determinations are not inferred; unresolved cases use `us.scha.has_unsupported_charity`. Noncash deduction over $500 blocks filing for missing Form 8283. The acknowledgment check is per gift record.
- Prior cash-only carryovers: `us.scha.charity.carryover.*.{amount,year,category}` with category `cash_first`, origin 2020–2024. Other current categories plus carryover, noncash carryovers, complex filing-status/NOL/standard-deduction years, conservation and for-use/trust gifts are unsupported. Worksheet columns expose unused current gifts; multi-year persistence/expiry allocation awaits a carryover model.
- `us.scha.investment_interest.{paid,has_other_expenses,has_carryover}` implements only the no-Form-4952 exception. `.casualty_loss` and `.other_deductions` remain unsupported. `us.scha.itemize_election` selects itemization below the standard deduction; Form 1040 handles forced MFS itemization.

## Open questions

- Mortgage limits and charity percentage/record/carryover parameters were added in `crates/t4a-fed-2025/itemized-params.toml` to avoid concurrent shared-file edits. Existing SALT/medical parameters remain in `params.toml`. LTC age caps and automatic points/date eligibility thresholds remain unsupported pending evidence review.
- Confirmed Pub 526 pp.27–28 Worksheet 2 ordering; l37 is l35−l30, independent of l36. The implementation test distinguishes the two ceilings. Carryovers disqualify the worksheet; only the simple cash-only carryover path is implemented. Pub 526 p.29 mixed capital-gain carryover and refigured-basis examples remain unsupported.
- Pub 936 pp.15–16 mixed-use method text says add monthly balances, while examples explicitly divide by twelve. The examples establish an annual average; independent verifier should confirm all partial-year variants before implementation. Unsupported if average category balances cannot be substantiated.
- **Verification correction:** original l12/recordkeeping prose left the Form 8283 $500 threshold ambiguous after the percentage limits. The final i1040sca p.10 expressly tests the deduction **before** income limits that create a carryover. Clarified the spec and implemented that test, including where the currently allowed deduction is $500 or less.
- **Verification clarification:** Pub936 p.15 lender-statement averages divide by the number of qualifying secured-home months; its full-year example divides by twelve. The mixed-use p.16 examples instead explicitly annualize their twelve monthly category balances, including zero January/February. Automatic partial-year/mixed-use reconstruction remains unsupported; use substantiated category averages.
- Implemented `src/rules/scha.rs`, tested in `tests/itemized.rs`; two synthetic SALT cap/phase-down fixtures pass `t4a check`. The supported numerical examples and all listed excluded/narrative examples have amount/diagnostic or eligibility-evidence tests. Form 8283/appraisal and required lender/shared-interest statements are not prepared by this module; filing must remain blocked where required. Narrative acquisition/refinancing classification, valuation and legal-fact examples are verified evidence decisions rather than automated classifications.

- Integration recheck (Codex, 2026-10-22): rechecked final i1040sca p.3 paid-income-tax transfer and p.7 SALT worksheet, Pub 936 p.14 Table 1 and Pub 526 pp.27-28 Worksheet 2. Corrected brokerage withholding dependency from `us.1099b.*.box16` to `us.1099-b.*.box16`, with an income-vs-sales-tax regression. Malformed monetary payment/balance inputs now emit blocking errors rather than silently becoming zero. Explicit and forced MFS itemization control both Form 1040 line 12e and Form 6251 line 2a; NIIT line 9a receives investment interest only when Schedule A is actually deducted. Cross-form regression tests cover these transfers.

# Form PIT-1, Schedule PIT-ADJ & Schedule PIT-RC (Partial): New Mexico Resident Personal Income Tax — TY2025

| | |
|---|---|
| Form | `pit1`, `pitadj`, `pitrc` (partial) — full-year resident |
| Sources | `nm-trd.pit1.2025`, `nm-trd.pit1-ins.2025`, `nm-trd.pit-adj.2025`, `nm-trd.pit-adj-ins.2025`, `nm-trd.pit-trt.2025`, `nm-trd.pit-rc.2025`, `nm-trd.pit-rc-ins.2025`, `nm-trd.pit-cr.2025`, `nm-trd.pit-b.2025`, `nm-leg.hb252.2024`, `nm-leg.hb163.2022` |
| Author | Antigravity (W4b Stage A), 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification against cached primary New Mexico sources (`2025 PIT-1`, `PIT-1` Instructions, `PIT-ADJ` & Instructions, `PIT-TRT`, `PIT-RC` & Instructions, `PIT-CR`, `PIT-B`, `2024 HB 252`, `2022 HB 163`), Z3 formal verification of `[tax_brackets]`, federal-only `t4a check` across all 6 NM fixtures, and `t4a-testkit` Check 3 / Check 6 / Check 8 readiness |
| Scope | Partially supported (Tier 1 full-year New Mexico resident monetary core): Form PIT-1 starting from Federal Adjusted Gross Income (`nm.pit1.l9` = `us.f1040.l11b`), Line 10 itemized SALT addback worksheet, Line 12 conforming federal standard or itemized deduction, Line 13 Deduction for Certain Dependents (`$4,000` per dependent beyond the first for MFJ/HoH), Line 14 New Mexico Low- and Middle-Income Tax Exemption (up to `$2,500` per exemption, phased out by AGI), Schedule PIT-ADJ primary subtractions (`l9` U.S. obligation interest, `l10` RRB benefits, `l13` Age 65+/Blind exemption up to `$8,000`, `l16` Net capital gains deduction up to `$2,500` / `$1,250` MFS under 2024 HB 252, `l18` `$3,000` Medical care expense exemption for 65+ with `>= $28,000` expenses, `l21` taxable state tax refund subtraction, `l25` Social Security income exemption per HB 163 AGI thresholds), TY2025 HB 252 six-bracket progressive tax (`1.5% / 3.2% / 4.3% / 4.7% / 4.9% / 5.9%`), PIT-RC refundable credits (`l23` `$2,800` Medical care credit 65+, `l25` TY2025 CPI-indexed Child Income Tax Credit `$26–$637`/child), Working Families Tax Credit (`l25` = `25%` of federal EIC), NM withholding (`l27`), estimated/other payments (`l30`, `l31`), and tax due / overpayment / refund / carryforward (`l33`, `l39`, `l41`, `l42`). Explicitly unsupported (must emit `Unsupported` diagnostic): first-year/part-year/nonresident returns (`Schedule PIT-B`), credit for taxes paid to another state (`PIT-1` Line 20), business-related credits (`Schedule PIT-CR` / `PIT-1` Lines 21, 26), lump-sum 5-year averaging (`PIT-1` Line 19 / Form 4972), Schedule CC alternative tax, PIT-RC Section 2–5 rebates/credits (Low-Income Comprehensive Tax Rebate when MGI `<= $36,000`, Property Tax Rebate 65+ when MGI `<= $16,000`, Additional County Property Tax Rebate when MGI `<= $24,000`, Child Day Care Credit when MGI `<= $30,160`, Special Needs Adopted Child Credit `l24`), business-sale 40% capital gain exclusion (`> $2,500` on `PIT-ADJ` Line 16), centenarian exemption (`PIT-ADJ` Line 12), Native American reservation income (`PIT-ADJ` Line 11), NM NOL (`Form RPD-41369` / `PIT-ADJ` Lines 2, 8), federal tax-exempt bond additions (`PIT-ADJ` Line 1), NM 529 / NMMSA / active-duty / armed forces retirement / teacher supplies / cannabis 280E / liquor license / organ donor adjustments unless modeled, oil & gas or PTE withholding (`PIT-1` Lines 28, 29), voluntary contributions (`Schedule PIT-D` / `PIT-1` Line 40), and penalties/interest (`Lines 34–37`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nm.taxpayer.name.first`, `middle`, `last` | String | Taxpayer legal name | `nm-trd.pit1.2025` p.1, Line 1a |
| `nm.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `nm-trd.pit1.2025` p.1, Line 1b |
| `nm.spouse.name.*`, `ssn` | String | Spouse legal name and SSN/ITIN (required for MFJ and MFS) | `nm-trd.pit1.2025` p.1, Lines 2a–2b |
| `nm.taxpayer.street`, `city`, `state`, `zip` | String | Mailing address | `nm-trd.pit1.2025` p.1, Lines 3a–3d |
| `nm.refund.direct_deposit.*` | String / Enum | Routing number, account number, checking/savings, foreign-account check (`RE.1`–`RE.4`) | `nm-trd.pit1.2025` p.2 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (NM box 5 "Surviving Spouse with dependent child") | `nm-trd.pit1-ins.2025` p.PIT-1-23, Line 7 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (age 65+ on Dec 31, 2025 -> born on or before `1960-12-31`; age 100+ -> born on or before `1925-12-31`) | `nm-trd.pit1-ins.2025` p.PIT-1-21; `nm-trd.pit-adj-ins.2025` p.ADJ-3 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Boolean | Blind for federal income tax purposes (boxes `1c`, `2c`) | `nm-trd.pit1-ins.2025` p.PIT-1-21 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Taxpayer can be claimed as dependent on another's return | `nm-trd.pit1-ins.2025` pp.PIT-1-22–23, Line 5 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Spouse can be claimed as dependent on another's return | `nm-trd.pit1-ins.2025` pp.PIT-1-22–23, Line 5 |
| `us.dependents.count` | Integer | Total qualifying dependents & other dependents on Form 1040 | `nm-trd.pit1-ins.2025` p.PIT-1-22, Line 5 |
| `us.person.*` (`relationship`, `dob`, `citizenship`, `lived_with_taxpayer_more_than_half_year` / `months_lived_with_taxpayer`, `is_permanently_totally_disabled`, `is_full_time_student`, `provided_over_half_own_support`, `files_joint_return`) | Person facts | Qualifying children under IRC § 152(c) (for NM Child Income Tax Credit; includes ages 17–18 and 19–23 full-time students / permanently disabled, unlike federal `us.dependents.ctc_count` which stops at `< 17`) | `nm-trd.pit-rc-ins.2025` p.RC-10, Line 25 |
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (equals `us.f1040.l11a`) | `nm-trd.pit1.2025` p.1, Line 9 |
| `us.f1040.l12e` | Money | Federal standard or itemized deduction claimed | `nm-trd.pit1.2025` p.1, Line 12 |
| `us.f1040.l6b` | Money | Federally taxable Social Security benefits (IRC § 86) | `nm-trd.pit-adj-ins.2025` p.ADJ-7, Line 25 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (EIC) | `nm-trd.pit1-ins.2025` p.PIT-1-29, Line 25a |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemized on federal Form 1040 | `nm-trd.pit1-ins.2025` p.PIT-1-25, Line 12a |
| `us.std_deduction.total` | Money | Allowable federal standard deduction had taxpayer not itemized (Line 10 Worksheet Line 7) | `nm-trd.pit1-ins.2025` p.PIT-1-24, Line 10 Ws. |
| `us.scha.l5a`, `l5d`, `l5e` | Money | State/local income or sales tax (`5a`), uncapped SALT (`5d`), capped SALT (`5e`) | `nm-trd.pit1-ins.2025` p.PIT-1-24, Line 10 Ws. |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in FAGI | `nm-trd.pit-adj-ins.2025` p.ADJ-7, Line 21 |
| `us.schd.l15`, `l16` | Money | Net long-term capital gain (`l15`) and combined Schedule D net gain (`l16`) for IRC § 1222(11) net capital gain | `nm-trd.pit-adj-ins.2025` p.ADJ-5, Line 16 |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (triggers `Unsupported` if non-zero municipal bond interest requires `PIT-ADJ` Line 1/7) | `nm-trd.pit-adj-ins.2025` p.ADJ-1, Line 1 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `box17` | String / Money | State postal code (`"NM"`) and NM income tax withheld | `nm-trd.pit1-ins.2025` p.PIT-1-30, Line 27 |
| `us.1099-int.*.box3` | Money | Interest on U.S. savings bonds and Treasury obligations | `nm-trd.pit-adj-ins.2025` p.ADJ-3, Line 9 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `nm-trd.pit-adj-ins.2025` p.ADJ-3, Line 9 |
| `us.1099-*.state` / withholding | Money | NM withholding on 1099-R, 1099-INT, 1099-DIV, 1099-NEC, 1099-MISC, W-2G (excluding oil/gas RPD-41285 and PTE RPD-41359) | `nm-trd.pit1-ins.2025` p.PIT-1-30, Line 27 |

### New Mexico State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nm.residency` | Choice | `full_year_resident` / `first_year_resident` / `part_year_resident` / `nonresident` | `nm-trd.pit1-ins.2025` pp.PIT-1-21–22 |
| `nm.estimated_payments` | Money | 2025 PIT-ES estimated payments and 2024 overpayment applied | `nm-trd.pit1-ins.2025` p.PIT-1-32, Line 30 |
| `nm.other_payments` | Money | PIT-EXT extension payments and prior PIT-PV return payments | `nm-trd.pit1-ins.2025` p.PIT-1-32, Line 31 |
| `nm.other_state_credit_claimed` | Boolean | Claiming credit for taxes paid to another state (`PIT-1` Line 20) | `nm-trd.pit1-ins.2025` p.PIT-1-28, Line 20 |
| `nm.medical_expenses_65_plus` | Money | Unreimbursed and uncompensated qualifying medical care expenses when taxpayer or spouse is age 65+ (default `$0`) | `nm-trd.pit-adj-ins.2025` pp.ADJ-5–6; `nm-trd.pit-rc-ins.2025` p.RC-10 |
| `nm.refund.apply_to_estimated_tax` | Money | Amount of overpayment on Line 39 applied to 2026 estimated tax | `nm-trd.pit1-ins.2025` p.PIT-1-33, Line 41 |

## Lines

### Form PIT-1: Exemptions & Income Modifications (Page 1)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nm.pit1.l5` | Exemptions | `(0 if us.taxpayer.can_be_claimed_as_dependent else 1) + (1 if us.filing_status == mfj and not us.spouse.can_be_claimed_as_dependent else 0) + us.dependents.count` | integer | `nm-trd.pit1-ins.2025` p.PIT-1-22, Line 5 Ws. |
| `nm.pit1.l9` | Federal adjusted gross income | `us.f1040.l11b` (may be negative) | whole dollars | `nm-trd.pit1.2025` p.1 Line 9; `nm-trd.pit1-ins.2025` p.PIT-1-24 |
| `nm.pit1.l10` | Itemized state and local tax deduction addback | If `us.f1040.itemizes` and `us.scha.l5d > 0`: `min(round_dollars(us.scha.l5e * round_places(us.scha.l5a / us.scha.l5d, 4)), max(0, us.f1040.l12e - us.std_deduction.total))`; else `$0` | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-24, Line 10 Ws. |
| `nm.pit1.l11` | Total additions to FAGI | `nm.pitadj.l6` | whole dollars | `nm-trd.pit1.2025` p.1 Line 11 |
| `nm.pit1.l12` | Federal standard or itemized deduction | `us.f1040.l12e` | whole dollars | `nm-trd.pit1.2025` p.1 Line 12 |
| `nm.pit1.l12a` | Itemized deduction indicator | `us.f1040.itemizes` | boolean | `nm-trd.pit1.2025` p.1 Line 12a |
| `nm.pit1.l13` | Deduction for certain dependents | If `us.filing_status in {mfj, hoh}` and `not us.taxpayer.can_be_claimed_as_dependent`: `max(0, us.dependents.count - 1) * $4,000`; else `$0` | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-25, Line 13 Ws. |
| `nm.pit1.l14` | NM low- and middle-income tax exemption | If `nm.pit1.l9 <= agi_limit`: `round_dollars(max(0, $2,500 - max(0, nm.pit1.l9 - phaseout_start) * phaseout_rate)) * nm.pit1.l5`; else `$0`. (`single`: start `$20,000`, rate `15%`, limit `$36,667`; `mfj`/`hoh`/`qss`: start `$30,000`, rate `10%`, limit `$55,000`; `mfs`: start `$15,000`, rate `20%`, limit `$27,500`) | whole dollars | `nm-trd.pit1-ins.2025` pp.PIT-1-25–26 |
| `nm.pit1.l15` | Total deductions and exemptions | `nm.pitadj.l28` | whole dollars | `nm-trd.pit1.2025` p.1 Line 15 |
| `nm.pit1.l17` | New Mexico taxable income | `max(0, nm.pit1.l9 + nm.pit1.l10 + nm.pit1.l11 - nm.pit1.l12 - nm.pit1.l13 - nm.pit1.l14 - nm.pit1.l15)` | whole dollars | `nm-trd.pit1.2025` p.1 Line 17 |

### Schedule PIT-ADJ: Additions, Deductions, and Exemptions (Tier 1 Core)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nm.pitadj.l1`–`l5` | Additions (`l1` Fed tax-exempt bonds, `l2` Fed NOL, `l3` 529 recapture, `l4` conservation land charity, `l5` PTE withholding) | `$0` in Tier 1 (`Unsupported` if non-zero federal tax-exempt interest `us.f1040.l2a > 0`, Fed NOL, or other additions supplied) | whole dollars | `nm-trd.pit-adj.2025` Lines 1–5; `nm-trd.pit-adj-ins.2025` pp.ADJ-1–2 |
| `nm.pitadj.l6` | Total Additions | `sum(nm.pitadj.l1..l5)` | whole dollars | `nm-trd.pit-adj.2025` Line 6 |
| `nm.pitadj.l9` | Interest on U.S. government obligations | `sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8)` | whole dollars | `nm-trd.pit-adj.2025` Line 9; `nm-trd.pit-adj-ins.2025` p.ADJ-3 |
| `nm.pitadj.l10` | Railroad Retirement Act annuities & sick pay | Taxable RRB benefits included in FAGI (`$0` when none) | whole dollars | `nm-trd.pit-adj.2025` Line 10; `nm-trd.pit-adj-ins.2025` p.ADJ-3 |
| `nm.pitadj.l13` | Exemption for persons age 65 or older, or blind | Table 1 amount per qualifying person (taxpayer 65+ or blind; plus joint spouse 65+ or blind if `mfj`; 1 exemption max per person; `$0` if centenarian exemption claimed). Table 1 steps `$8,000` down by `$1,000` per bracket (`Single`: `<=18k..28.5k`; `MFJ/HoH/QSS`: `<=30k..51k`; `MFS`: `<=15k..25.5k`) | whole dollars | `nm-trd.pit-adj.2025` Line 13; `nm-trd.pit-adj-ins.2025` pp.ADJ-4–5 Table 1 |
| `nm.pitadj.l16` | Net capital gains deduction | Net capital gain = `max(0, min(us.schd.l15, us.schd.l16))` (or capital gain distributions on `us.f1040.l7a` when no Sch D). Deduction = `min(net_cg, $2,500)` (`$1,250` if `mfs`). Business-sale 40% exclusion (`<= $1,000,000`) emits `Unsupported` if claimed | whole dollars | `nm-trd.pit-adj-ins.2025` p.ADJ-5; `nm-leg.hb252.2024` § 8 (`NMSA § 7-2-34`) |
| `nm.pitadj.l18` | Medical care expense exemption (65+) | If `(taxpayer_65_plus or (mfj and spouse_65_plus))` and `nm.medical_expenses_65_plus >= $28,000`: `$3,000`; else `$0` | whole dollars | `nm-trd.pit-adj.2025` Line 18; `nm-trd.pit-adj-ins.2025` pp.ADJ-5–6 |
| `nm.pitadj.l21` | Taxable state/local income tax refunds | `us.sch1.l1` | whole dollars | `nm-trd.pit-adj.2025` Line 21; `nm-trd.pit-adj-ins.2025` p.ADJ-7 |
| `nm.pitadj.l25` | Exemption for social security income | If `nm.pit1.l9 <= ss_agi_limit`: `us.f1040.l6b`; else `$0` (`single`: `$100,000`; `mfs`: `$75,000`; `mfj`/`hoh`/`qss`: `$150,000`) | whole dollars | `nm-trd.pit-adj-ins.2025` p.ADJ-7 Table 2; `nm-leg.hb163.2022` § 7 (`NMSA § 7-2-5.13`) |
| `nm.pitadj.l28` | Total Deductions and Exemptions | `sum(nm.pitadj.l7..l27)` (transfers to `nm.pit1.l15`) | whole dollars | `nm-trd.pit-adj.2025` Line 28 |

### Form PIT-1 Tax & Schedule PIT-RC / Payments (Pages 1–2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nm.pit1.l18` | New Mexico tax | `round_dollars(bracket_tax(nm.pit1.l17, us.filing_status))` using TY2025 HB 252 brackets (`1.5% / 3.2% / 4.3% / 4.7% / 4.9% / 5.9%`) | whole dollars | `nm-leg.hb252.2024` § 5 (`NMSA § 7-2-7`); `nm-trd.pit-trt.2025` |
| `nm.pit1.l18a` | Tax source indicator | `"R"` (Rate tables) for Tier 1 full-year residents | enum | `nm-trd.pit1.2025` p.1 Line 18a |
| `nm.pit1.l19` | Lump-sum distributions tax (Form 4972) | `$0` in Tier 1 (`Unsupported` if Form 4972 used) | whole dollars | `nm-trd.pit1-ins.2025` pp.PIT-1-27, 30 |
| `nm.pit1.l20` | Credit for taxes paid to another state | `$0` in Tier 1 (`Unsupported` if `nm.other_state_credit_claimed`) | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-28, Line 20 |
| `nm.pit1.l21` | Business-related credits applied (PIT-CR Line A) | `$0` in Tier 1 (`Unsupported` if PIT-CR credits claimed) | whole dollars | `nm-trd.pit1-ins.2025` pp.PIT-1-28–29 |
| `nm.pit1.l22` | Net New Mexico income tax | `max(0, nm.pit1.l18 + nm.pit1.l19 - nm.pit1.l20 - nm.pit1.l21)` | whole dollars | `nm-trd.pit1.2025` p.1 Line 22 |
| `nm.pitrc.l23` | Refundable medical care credit (65+) | If `not us.taxpayer.can_be_claimed_as_dependent` and `(taxpayer_65_plus or (mfj and spouse_65_plus))` and `nm.medical_expenses_65_plus >= $28,000`: `$1,400` if `mfs` else `$2,800`; else `$0` | whole dollars | `nm-trd.pit-rc.2025` p.2 Line 23; `nm-trd.pit-rc-ins.2025` p.RC-10 |
| `nm.pitrc.l25` | Child Income Tax Credit | If `not us.taxpayer.can_be_claimed_as_dependent` and `qc_152c > 0` (computed from `us.person.*` under IRC § 152(c)): `table4_amount(nm.pit1.l9) * qc_152c` (`half` if `mfs`). Table 4: `<=25k: $637`, `<=50k: $424`, `<=75k: $212`, `<=100k: $106`, `<=200k: $79`, `<=350k: $53`, `>350k: $26` | whole dollars | `nm-trd.pit-rc-ins.2025` pp.RC-10–11 Table 4; `nm-leg.hb163.2022` § 5 |
| `nm.pitrc.l26` | Total Rebates and Credits Claimed | `nm.pitrc.l14 + l17c + l18c + l22 + l23 + l24 + l25` (`l14/l17c/l18c/l22/l24` must be `$0` or emit `Unsupported`) | whole dollars | `nm-trd.pit-rc.2025` p.2 Line 26 |
| `nm.pit1.l24` | Total claimed on PIT-RC | `nm.pitrc.l26` | whole dollars | `nm-trd.pit1.2025` p.2 Line 24 |
| `nm.pit1.l25a` | Federal EIC (or NM Expansion) | `us.f1040.l27a` (NM Expansion `l25b` emits `Unsupported` if requested) | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-29 |
| `nm.pit1.l25` | Working families tax credit | `round_dollars(nm.pit1.l25a * 25%)` | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-29 |
| `nm.pit1.l26` | Refundable business credits (PIT-CR Line B) | `$0` in Tier 1 (`Unsupported` if PIT-CR refundable credits claimed) | whole dollars | `nm-trd.pit1.2025` p.2 Line 26 |
| `nm.pit1.l27` | New Mexico income tax withheld | `sum(W-2 box 17 + 1099/W-2G state withholding)` where state == `"NM"` (excluding oil/gas & PTE) | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-30 |
| `nm.pit1.l30` | 2025 estimated income tax payments | `nm.estimated_payments` | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-32 |
| `nm.pit1.l31` | Other payments | `nm.other_payments` | whole dollars | `nm-trd.pit1-ins.2025` p.PIT-1-32 |
| `nm.pit1.l32` | Total payments and credits | `l24 + l25 + l26 + l27 + l28 + l29 + l30 + l31` | whole dollars | `nm-trd.pit1.2025` p.2 Line 32 |
| `nm.pit1.l33` | Tax due | `max(0, nm.pit1.l22 - nm.pit1.l32)` | whole dollars | `nm-trd.pit1.2025` p.2 Line 33 |
| `nm.pit1.l38` | Tax, penalty, and interest due | `l33 + l34 + l36 + l37` (`l34/l36/l37 = $0` in Tier 1) | whole dollars | `nm-trd.pit1.2025` p.2 Line 38 |
| `nm.pit1.l39` | Overpayment | `max(0, nm.pit1.l32 - nm.pit1.l22)` | whole dollars | `nm-trd.pit1.2025` p.2 Line 39 |
| `nm.pit1.l41` | Apply to 2026 estimated tax | `min(nm.pit1.l39, max(0, nm.refund.apply_to_estimated_tax))` | whole dollars | `nm-trd.pit1.2025` p.2 Line 41 |
| `nm.pit1.l42` | Amount to be refunded to you | `max(0, nm.pit1.l39 - nm.pit1.l40 - nm.pit1.l41)` (`<= $1` requires signed request per `PIT-1-33`) | whole dollars | `nm-trd.pit1.2025` p.2 Line 42 |
| `nm.summary.agi` | NM Federal AGI reference | `nm.pit1.l9` | whole dollars | `nm-trd.pit1.2025` p.1 Line 9 |
| `nm.summary.taxable_income` | NM taxable income | `nm.pit1.l17` | whole dollars | `nm-trd.pit1.2025` p.1 Line 17 |
| `nm.summary.total_tax` | Net NM income tax | `nm.pit1.l22` | whole dollars | `nm-trd.pit1.2025` p.1 Line 22 |
| `nm.summary.refund_or_owed` | Net refund (+) or tax due (-) | `nm.pit1.l32 - nm.pit1.l22` | whole dollars | `nm-trd.pit1.2025` p.2 Lines 33, 39 |

## Conditions and edge cases

1. **Residency gate (`nm.residency`)**: Tier 1 applies ONLY when `nm.residency == "full_year_resident"`. First-year resident (`"F"`), part-year resident (`"P"`), and nonresident (`"N"`) require `Schedule PIT-B` allocation/apportionment and emit `Unsupported` on `["nm.residency"]` (`nm-trd.pit1-ins.2025` pp.PIT-1-4, PIT-1-21–22).
2. **Other-state tax credit (`nm.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["nm.other_state_credit_claimed"]` (`nm-trd.pit1-ins.2025` p.PIT-1-28, Line 20).
3. **Rounding (`nm-trd.pit1-ins.2025` p.PIT-1-21)**: "Round all numbers and enter only whole dollar amounts. For example, enter $10.49 as $10 and $10.50 as $11." Matches `Money::round_dollars`.
4. **2024 HB 252 TY2025 Tax Brackets vs. Printed Tax Look Up Table (`nm-leg.hb252.2024` § 5; `nm-trd.pit-trt.2025`)**:
   - Statutory `NMSA 1978 § 7-2-7` defines six continuous marginal brackets (`1.5% / 3.2% / 4.3% / 4.7% / 4.9% / 5.9%`) with exact piecewise continuity verified by `formal/z3/verify_brackets.py`.
   - `nm-trd.pit-trt.2025` pp. T-1–T-6 prints `$100` lookup rows for taxable income `<= $100,000` evaluated at the `$50` midpoint (`X + $50`, e.g., `$99,950`), and carries that `$2` midpoint offset into the `> $100,000` table on p. T-7 (`$4,087` vs statutory `$4,089` for MFJ). Tier 1 computes exact statutory brackets from `crates/t4a-states-2025/params/nm.toml` `[tax_brackets]` (note this `$2` printed-table difference in Stage B if comparing against `pit-trt` p. T-7 above `$100,000`).
5. **Deduction for Certain Dependents (`PIT-1` Line 13, `nm-trd.pit1-ins.2025` p.PIT-1-25)**:
   - Available ONLY to `mfj` and `hoh` (and not if taxpayer can be claimed as a dependent of another). Note the worksheet subtracts `1` from total dependents (`$4,000 * max(0, total_dependents - 1)`), so 1 dependent yields `$0` and 2 dependents yields `$4,000`.
   - QSS ("Surviving Spouse") is not listed in the Line 13 instructions text (`head of household or married filing jointly`); emit `Unsupported` or verify statute if `qss` has `>= 2` dependents.
6. **Low- and Middle-Income Exemption (`PIT-1` Line 14, `nm-trd.pit1-ins.2025` pp.PIT-1-25–26)**:
   - Zero if federal AGI exceeds `$36,667` (Single), `$55,000` (MFJ/HoH/QSS), or `$27,500` (MFS). Uses `nm.pit1.l5` exemption count (`0` for taxpayer/spouse if claimable as dependent on another's return).
7. **2024 HB 252 Net Capital Gains Deduction (`PIT-ADJ` Line 16, `NMSA § 7-2-34`)**:
   - Repealed the old `greater of $1,000 or 40%` rule for general capital gains. For TY2025+, general net capital gains (stocks, bonds, crypto, etc.) are capped at `$2,500` (`$1,250` MFS). The `40% of up to $1,000,000` deduction applies ONLY to net capital gain from the sale of a business apportioned to New Mexico under `NMSA § 7-2-11` (out of Tier 1 scope -> `Unsupported` if claimed).
8. **Social Security Income Exemption (`PIT-ADJ` Line 25, `2022 HB 163 § 7`)**:
   - All-or-nothing AGI cliff (`<= $100,000` Single; `<= $150,000` MFJ/HoH/QSS; `<= $75,000` MFS). If `nm.pit1.l9` exceeds the threshold by even `$1`, exemption is `$0`.
9. **Age 65+ / Blind Exemption (`PIT-ADJ` Line 13) & Medical Care Exemption/Credit (`PIT-ADJ` Line 18 / `PIT-RC` Line 23)**:
   - Line 13 gives at most ONE exemption per qualifying individual (65+ OR blind, not both) and cannot be combined with the centenarian exemption (`Line 12`).
   - Line 18 (`$3,000` exemption) and `PIT-RC` Line 23 (`$2,800` refundable credit, `$1,400` MFS) apply when taxpayer or joint spouse is `65+` and has `>= $28,000` of qualifying unreimbursed medical care expenses.
10. **PIT-RC Means-Tested Rebates & Credits Boundary**:
    - `PIT-RC` Sections 2–5 (LICTR for MGI `<= $36,000`, Property Tax Rebate 65+ for MGI `<= $16,000`, County Property Tax Rebate for MGI `<= $24,000`, Child Day Care Credit for MGI `<= $30,160`) require Modified Gross Income (`MGI`, which adds nontaxable Social Security, public assistance, etc.) and county/rent/childcare inputs outside Tier 1 scope. If a low-income resident explicitly claims PIT-RC Sections 2–5 or Special Needs Adopted Child Credit (`Line 24`), emit `Unsupported`.
11. **Conformance & Scope Gate (`nm.scope`, `t4a-testkit::conformance` Checks 3 & 8)**:
    - **Clean `$0`-income resident baseline (Check 3)**: With only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `nm.residency = "full_year_resident"` set, all optional NM facts (`nm.estimated_payments`, `nm.other_payments`, `nm.other_state_credit_claimed`, `nm.medical_expenses_65_plus`, `nm.refund.apply_to_estimated_tax`, etc.) default cleanly to `$0`/`false`, yielding `nm.pit1.l17 = $0`, `nm.pit1.l18 = $0`, `nm.pit1.l22 = $0` (`total_tax == $0`), and zero `Error` or `Unsupported` diagnostics. (Check that `$0`-income baseline does NOT trigger PIT-RC LICTR `Unsupported` unless the taxpayer explicitly requests/claims PIT-RC Sections 2–5!)
    - **Scope gate (`nm.scope`)**: `nm.scope` must read `nm.residency` (emitting `Unsupported` when `!= "full_year_resident"`), `nm.other_state_credit_claimed`, and `nm.unsupported.*` (e.g., `nm.unsupported.test`, plus out-of-scope PIT-CR / PIT-B / PIT-RC rebates / Form 4972 / NM NOL / municipal bond additions / business-sale 40% CG exclusion) so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 6 Tier 1 scenarios in `fixtures/states/2025/nm/` are hand-derived and verified against `t4a-fed-2025` via `t4a check`:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `nm-single-w2.toml` | Single W-2 | Single, W-2 `$60,000`, NM wh `$2,000` | `l9 = 60000`, `l12 = 15750`, `l14 = 0`, `l17 = 44250`, `l18 = 1671`, `l27 = 2000`, `l39 = 329` |
| `nm-mfj-dependents-ctc-wftc.toml` | MFJ + 2 children + CTC + WFTC | MFJ, W-2 `$27,030` + `$18,000` (`$45,030`), NM wh `$500`, 2 qualifying children | `l5 = 4`, `l13 = 4000`, `l14 = 3988`, `l17 = 5542`, `l18 = 83`, `pitrc.l25 = 848`, `l25a = 4087`, `l25 = 1022`, `l39 = 2287` |
| `nm-senior-ss-medical.toml` | Single senior + SS + 65+ medical | Age 67, pension `$18,000` (NM wh `$400`), int `$2,000`, SS `$18,000` (`l6b = 2000`), medical `$29,000` | `l9 = 22000`, `l14 = 2200`, `pitadj.l13 = 5000`, `pitadj.l18 = 3000`, `pitadj.l25 = 2000`, `l17 = 0`, `pitrc.l23 = 2800`, `l39 = 3200` |
| `nm-investor-treasury-cg.toml` | Single investor + Treasury + LTCG | W-2 `$55,000` (NM wh `$2,000`), bank int `$1,000`, Treasury int `$4,000`, LTCG `$8,000` | `l9 = 68000`, `pitadj.l9 = 4000`, `pitadj.l16 = 2500`, `l15 = 6500`, `l17 = 45750`, `l18 = 1741`, `l39 = 259` |
| `nm-high-earner-itemized.toml` | Single high-earner itemized SALT addback | W-2 `$260,000` (NM wh `$12,000`), Sch A: SALT `$12k` income + `$12k` real estate (`$24k`), charity `$16k` (`$40k` total) | `l9 = 260000`, `l10 = 12000`, `l12 = 40000`, `l17 = 232000`, `l18 = 11046` (`5.9%` bracket), `l39 = 954` |
| `nm-part-year-unsupported.toml` | Part-year boundary | `nm.residency = "part_year_resident"` | Emits `Unsupported` on `nm.residency` (Schedule PIT-B out of Tier 1 scope) |

## Changes from prior year

- **TY2025 Bracket Overhaul (`nm-leg.hb252.2024` § 5; `nm-trd.pit-trt.2025`)**: Replaced the prior 5-bracket schedule (`1.7%`–`5.9%`) with 6 brackets (`1.5%, 3.2%, 4.3%, 4.7%, 4.9%, 5.9%`) effective for taxable years beginning on or after January 1, 2025.
- **Net Capital Gains Deduction Restriction (`nm-leg.hb252.2024` § 8; `nm-trd.pit-adj-ins.2025` p.ADJ-5)**: Replaced the prior `greater of $1,000 or 40%` deduction with `100% up to $2,500` (`$1,250` MFS) for general capital gains, restricting the `40%` deduction (up to `$1,000,000`) to sales of a NM-apportioned business.
- **CPI-Indexed Child Income Tax Credit (`nm-trd.pit-rc-ins.2025` pp.RC-10–11 Table 4)**: TY2025 per-child credit amounts indexed to `$637 / $424 / $212 / $106 / $79 / $53 / $26` by AGI tier (up from base `$600..$25`).
- **Public School Teacher Supplies Deduction (`nm-trd.pit-adj-ins.2025` pp.ADJ-7–8)**: Increased from `$500` (2024) to `$1,000` (2025–2028) on `PIT-ADJ` Line 27.

## Open questions

- **Tax Look Up Table vs. Statutory Formula (Stage B Resolution)**: `NMSA 1978 § 7-2-7` (2024 HB 252 § 5) defines exact continuous piecewise brackets (`$4,089` MFJ/HoH/QSS, `$9,748` Single, `$7,312` MFS at the `5.9%` threshold), whereas `nm-trd.pit-trt.2025` prints `$100` midpoint table rows up to `$100,000` and carries a `$2` midpoint offset onto the `> $100,000` table on p. T-7 (`$4,087` / `$9,746` / `$7,310`). Stage C should implement exact `eval_brackets` + `Money::round_dollars` from `crates/t4a-states-2025/params/nm.toml` `[tax_brackets]` (matching statutory `NMSA § 7-2-7`, Z3 continuous proofs, and `nm-high-earner-itemized.toml` `$11,046`; all `<= $100,000` NM fixtures also sit on exact `$100` row midpoints where both agree).

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W4b-Stage-B-NM-ND-Verifier`):**
  - **Sources (`research/sources/nm-2025.toml`):** `cargo xtask fetch-sources --filter nm-2025.toml` verified `11/11` primary New Mexico sources against SHA-256 hashes (`nm-trd.pit1.2025`, `nm-trd.pit1-ins.2025`, `nm-trd.pit-adj.2025`, `nm-trd.pit-adj-ins.2025`, `nm-trd.pit-trt.2025`, `nm-trd.pit-rc.2025`, `nm-trd.pit-rc-ins.2025`, `nm-trd.pit-cr.2025`, `nm-trd.pit-b.2025`, `nm-leg.hb252.2024`, `nm-leg.hb163.2022`).
  - **Primary PDF & Statute Verification (`crates/t4a-states-2025/params/nm.toml`):** Independently checked cached `2025 PIT-1` (pp. 1–2), `PIT-1 Instructions` (pp. PIT-1-21–33), `PIT-ADJ` & `PIT-ADJ Instructions` (pp. ADJ-1–8), `PIT-TRT` (pp. T-1, T-3, T-6, T-7), `PIT-RC` & `PIT-RC Instructions` (pp. RC-9–11), `2024 HB 252` (§§ 5, 8, pp. 16–18, 29–30), and `2022 HB 163` (§§ 5, 7, pp. 14–15, 17): confirmed TY2025 6-bracket schedule (`1.5%/3.2%/4.3%/4.7%/4.9%/5.9%`), Certain Dependents deduction (`$4,000 * max(0, dependents - 1)` for MFJ/HoH), Low/Middle Income exemption (`$2,500`, `15%/10%/20%` phaseouts up to `$36,667 / $55,000 / $27,500`), Age 65+/Blind Table 1 (`$8,000` down to `$1,000`), HB 252 general net CG deduction (`100%` up to `$2,500` / `$1,250` MFS; `40%` business-sale exclusion out of Tier 1 scope), `$3,000` Medical Care exemption (`PIT-ADJ` L18) & `$2,800` (`$1,400` MFS) Medical Care credit (`PIT-RC` L23, `>= $28,000` expenses), Social Security AGI cliffs (`$100,000 / $150,000 / $75,000`), CPI-indexed NM CTC Table 4 (`$637/$424/$212/$106/$79/$53/$26`), and `25%` WFTC (`PIT-1` L25).
  - **Federal Node ID & Formula Corrections:** Replaced non-existent `us.f1040.std_deduction_allowable`, `us.dependents.qualifying_children_152c`, and `1040 l7` in spec tables with actual `t4a-fed-2025` node IDs (`us.std_deduction.total`, `us.person.*` § 152(c) qualifying child attributes, and `us.f1040.l7a`), and recorded `round_places(4)` on `us.scha.l5a / us.scha.l5d` in `nm.pit1.l10` per `PIT-1-24` Line 10 Worksheet.
  - **Z3 Formal Verification (`formal/z3/verify_brackets.py`):** Verified `crates/t4a-states-2025/params/nm.toml` `[tax_brackets]` across all 5 filing statuses (`single`, `mfj`, `mfs`, `hoh`, `qss`) — exact boundary continuity at all 5 interior thresholds, exact bounds, and whole-dollar & unrounded monotonicity across `$0..$10^9` (`[PASS]`).
  - **Fixtures, Monotonicity & `t4a-testkit` Readiness:** Verified all 6 `fixtures/states/2025/nm/*.toml` files parse cleanly via `tomllib` with quoted `[expected]` strings, verified all expected values by hand against `nm-trd.pit-trt.2025` (`$83`, `$1,671`, `$1,741`) and `NMSA § 7-2-7` (`$11,046`), and passed federal-only `t4a check` on `6/6` NM fixtures (`0` failures). Verified Check 6 monotonicity across W-2 sweeps `$0..$1,000,000` including `$1`-step sweep through the `PIT-1` Line 14 Low/Middle-Income phaseout, Check 3 `$0`-income clean defaults, and Check 8 `nm.scope` refusal contract.

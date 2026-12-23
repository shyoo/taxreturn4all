# Form IL-1040, Schedule M & Schedule IL-E/EITC: Illinois Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `il1040`, `schm`, `schile`, `schicr`, `schwit` (full-year resident) |
| Sources | `ildor.il1040.2025`, `ildor.il1040i.2025`, `ildor.schm.2025`, `ildor.schmi.2025`, `ildor.schile.2025`, `ildor.schilei.2025`, `ildor.schicr.2025`, `ildor.schicri.2025`, `ildor.schwit.2025`, `ildor.il1040v.2025`, `ildor.pub101.2025`, `ildor.pub120.2025` |
| Author | Antigravity (W2a-A2), 2026-11-21 |
| Verifier | Antigravity (W2a-Stage-B-ID-IL-Verifier), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `ildor.il1040.2025`, `ildor.il1040i.2025`, `ildor.schm.2025`, `ildor.schmi.2025`, `ildor.schicr.2025`, `ildor.schicri.2025`, `ildor.schile.2025`, `ildor.schilei.2025`, `ildor.schwit.2025`, `ildor.pub101.2025`, `ildor.pub120.2025`, `crates/t4a-states-2025/params/il.toml`, Z3 `[flat_tax]`, `formal/z3/known_cliffs.toml`, conformance readiness, and all 6 `il` fixtures. |
| Scope | Full-year Illinois resident monetary core on Form IL-1040 (Tier 1): federal AGI starting point (`us.f1040.l11a`), federally tax-exempt interest/dividend addback (`Line 2 = us.f1040.l2a`), Schedule M primary additions/subtractions (specifically Line 22 U.S. Treasury/agency interest subtraction and Line 25 non-Illinois state tax refund recovery), Line 5 subtraction for federally taxed Social Security (`us.f1040.l6b`) and qualifying retirement income (`us.f1040.l4b`, `us.f1040.l5b`), Line 6 Illinois income tax refund subtraction, Step 4 personal/age-65+/blind/dependent exemption allowances (`$2,850` personal/dependent + `$1,000` age 65+/blind, subject to dependent base-income test and `$250,000`/`$500,000` AGI cliff), flat `4.95%` tax on net income (`Line 12`), use tax reporting (`Line 21`, `"none"` or UT table/worksheet), Illinois W-2 and 1099/W-2G withholding (`Box 15 == "IL"`), estimated payments (`Line 26`), and overpayment/refund/credit-forward/amount-owed. Explicitly unsupported (must emit `Unsupported` diagnostic): part-year resident or nonresident (`Schedule NR`, Step 1 Line D), credit for tax paid to other states (`Line 15` / `Schedule CR`), Schedule ICR property tax / K-12 education / volunteer emergency worker credits (`Line 16`), Schedule 1299-C credits (`Line 17`), investment credit recapture (`Line 13` / `Schedule 4255`), household employment tax (`Line 20`), cannabis/gaming asset surcharge (`Line 22`), pass-through withholding / PTET credits (`Lines 27–28`), Illinois EITC and Illinois Child Tax Credit (`Lines 29–30` / `Schedule IL-E/EITC` Steps 3–5), underpayment penalty (`Line 34` / `Form IL-2210`), and complex Schedule M lines requiring specialized Illinois schedules (`Form IL-4562`, `K-1-P`/`K-1-T`, `Schedule F`, `Schedule 1299-C`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `id.taxpayer.name.first` | String | Taxpayer first name | `ildor.il1040.2025` Step 1 Line A |
| `id.taxpayer.name.last` | String | Taxpayer last name | `ildor.il1040.2025` Step 1 Line A |
| `id.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `ildor.il1040.2025` Step 1 Line A; `ildor.il1040i.2025` p.6 |
| `id.spouse.name.first` | String | Spouse first name (if married) | `ildor.il1040.2025` Step 1 Line A |
| `id.spouse.name.last` | String | Spouse last name | `ildor.il1040.2025` Step 1 Line A |
| `id.spouse.ssn` | String | Spouse SSN or ITIN | `ildor.il1040.2025` Step 1 Line A |
| `id.taxpayer.county` | String | Illinois county of residence as of 12/31/2025 | `ildor.il1040.2025` Step 1 Line A; `ildor.il1040i.2025` p.6 |
| `id.refund.direct_deposit.*` | String / Enum | Bank routing, account number, checking/savings (`Line 39`) | `ildor.il1040.2025` p.2 Line 39; `ildor.il1040i.2025` p.14 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (mapped to `Widowed` on IL-1040) | `ildor.il1040.2025` Step 1 Line B; `ildor.il1040i.2025` p.6 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (required in Step 1 Line A; age 65+ if born before `1961-01-02`) | `ildor.il1040i.2025` pp.1, 6, 8 |
| `us.spouse.dob` | Date | Spouse date of birth | `ildor.il1040i.2025` pp.6, 8 |
| `us.taxpayer.date_of_death` | Date | Taxpayer date of death if deceased in 2025 | `ildor.il1040i.2025` p.6 |
| `us.spouse.date_of_death` | Date | Spouse date of death if deceased in 2025 | `ildor.il1040i.2025` p.6 |
| `us.taxpayer.is_blind` | Boolean | Taxpayer legally blind | `ildor.il1040.2025` Line 10c; `ildor.il1040i.2025` p.8 |
| `us.spouse.is_blind` | Boolean | Spouse legally blind | `ildor.il1040.2025` Line 10c; `ildor.il1040i.2025` p.8 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Someone else can claim taxpayer as dependent | `ildor.il1040.2025` Step 1 Line C; `ildor.il1040i.2025` pp.6, 8 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Someone else can claim spouse as dependent | `ildor.il1040.2025` Step 1 Line C; `ildor.il1040i.2025` pp.6, 8 |
| `us.dependents.count` | Integer | Total qualifying dependents claimed | `ildor.schile.2025` Step 2 Line 1 |
| `us.f1040.l11a` | Money | Federal adjusted gross income | `ildor.il1040.2025` Line 1; `ildor.il1040i.2025` p.7 |
| `us.f1040.l2a` | Money | Federally tax-exempt interest and dividend income | `ildor.il1040.2025` Line 2; `ildor.il1040i.2025` p.7 |
| `us.f1040.l4b` | Money | Taxable IRA distributions | `ildor.il1040.2025` Line 5; `ildor.pub120.2025` p.2 |
| `us.f1040.l5b` | Money | Taxable pensions and annuities | `ildor.il1040.2025` Line 5; `ildor.pub120.2025` p.2 |
| `us.f1040.l6b` | Money | Taxable Social Security / railroad benefits | `ildor.il1040.2025` Line 5; `ildor.pub120.2025` p.2 |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in federal AGI | `ildor.il1040.2025` Line 6; `ildor.schm.2025` Line 25 |
| `us.f4972.l30` | Money | Form 4972 10-year averaging lump-sum distribution (not subtractable on Line 5) | `ildor.pub120.2025` p.3 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15` | String | State postal code (`"IL"` for Illinois) | `ildor.schwit.2025` p.1 |
| `us.w2.*.box16` | Money | Illinois state wages | `ildor.schwit.2025` p.1 Col. D |
| `us.w2.*.box17` | Money | Illinois income tax withheld | `ildor.il1040.2025` Line 25; `ildor.schwit.2025` Col. E |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `ildor.schm.2025` Line 22; `ildor.pub101.2025` p.3 |
| `us.1099-oid.*.box8` | Money | Original issue discount on U.S. Treasury obligations | `ildor.schm.2025` Line 22; `ildor.pub101.2025` p.3 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding from 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K, W-2G where state == `"IL"` | `ildor.schwit.2025` p.1; `t4a-states-common` |

### Illinois State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `il.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `ildor.il1040.2025` Step 1 Line D; `register_tier1_resident_interview` |
| `il.estimated_payments` | Money | 2025 Form IL-1040-ES / IL-505-I payments + 2024 overpayment applied | `ildor.il1040.2025` Line 26; `ildor.il1040i.2025` p.12 |
| `il.other_state_credit_claimed` | Boolean | Claiming credit for tax paid to another state (Schedule CR) | `ildor.il1040.2025` Line 15; `ildor.il1040i.2025` p.9 |
| `il.use_tax.method` | Choice | `none` / `table` / `worksheet` for IL-1040 Line 21 | `ildor.il1040.2025` Line 21; `ildor.il1040i.2025` pp.9–10 |
| `il.use_tax.amount` | Money | Direct use tax amount when `il.use_tax.method == "worksheet"` | `ildor.il1040i.2025` p.10 UT Worksheet |
| `il.retirement.nonqualified_subtraction_excluded` | Money | Portion of `us.f1040.l4b` or `l5b` from non-qualified plans not eligible for Line 5 | `ildor.pub120.2025` p.3 |
| `il.retirement.govt_plan_wages` | Money | Government retirement / Sec. 457 deferred comp reported on `1040` Line 1z | `ildor.pub120.2025` p.2 |
| `il.schm.l22.excluded` | Money | Portion of `1099-int.*.box3` not exempt (e.g., secondary/contingent obligations) | `ildor.pub101.2025` p.3 |
| `il.il_refund_in_sch1_l1` | Money | Illinois overpayment included in federal Schedule 1 Line 1 | `ildor.il1040i.2025` p.7 Line 6 |
| `il.other_state_refund_in_sch1_l1` | Money | Non-Illinois state/local tax refunds included in federal Schedule 1 Line 1 | `ildor.schmi.2025` p.4 Line 25 |
| `il.schicr.claimed` | Boolean | Claiming Schedule ICR credits (Property Tax, K-12 Ed., Vol. Emergency Worker) | `ildor.schicr.2025` |
| `il.eitc.claimed` | Boolean | Claiming Illinois EITC / Child Tax Credit (Schedule IL-E/EITC Steps 3–5) | `ildor.schile.2025` |
| `il.refund.apply_to_estimated_tax` | Money | Overpayment on Line 37 credited forward to next year (Line 40) | `ildor.il1040.2025` Line 40; `ildor.il1040i.2025` p.14 |
| `il.donations.*` | Money | Voluntary donations via Schedule G (`Line 35`, optional, default `$0`) | `ildor.il1040.2025` Line 35; `ildor.il1040i.2025` p.13 |

## Lines

### Schedule M: Other Additions and Subtractions (Tier 1 subset)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `il.schm.l12` | Total Additions | Sum of Schedule M Lines `1..11` (`$0` in Tier 1; `Unsupported` if any Schedule M addition supplied) | whole dollars | `ildor.schm.2025` Step 2 Line 12 |
| `il.schm.l22` | U.S. Treasury bonds, bills, notes, savings bonds, and U.S. agency interest | $\max(0, \sum \text{us.1099-int.*.box3} + \sum \text{us.1099-oid.*.box8} - \text{il.schm.l22.excluded})$ | whole dollars | `ildor.schm.2025` Line 22; `ildor.schmi.2025` p.3; `ildor.pub101.2025` p.3 |
| `il.schm.l25` | Recovery of items deducted on federal Sch. A (other than IL refunds) | `il.other_state_refund_in_sch1_l1` (and other cited Sch. A recoveries if supported) | whole dollars | `ildor.schm.2025` Line 25; `ildor.schmi.2025` p.4 |
| `il.schm.l42` | Total Subtractions | Sum of Schedule M Lines `13..41` (transfers to `il.il1040.l7`) | whole dollars | `ildor.schm.2025` Step 3 Line 42 |

### Schedule IL-E/EITC: Dependent Exemption Allowance (Step 2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `il.schile.s2.l1` | Dependent exemption allowance | `us.dependents.count * $2,850` (subject to `$0` if federal AGI exceeds `$500,000` MFJ / `$250,000` other) | whole dollars | `ildor.schile.2025` Step 2 Line 1; `ildor.schilei.2025` p.2 |

### Form IL-1040: Steps 2–7 (Income, Base Income, Exemptions, Net Income, Tax)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `il.il1040.l1` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | `ildor.il1040.2025` Line 1; `ildor.il1040i.2025` p.7 |
| `il.il1040.l2` | Federally tax-exempt interest and dividend income | `us.f1040.l2a` | whole dollars | `ildor.il1040.2025` Line 2; `ildor.il1040i.2025` p.7 |
| `il.il1040.l3` | Other additions (Schedule M) | `il.schm.l12` | whole dollars | `ildor.il1040.2025` Line 3 |
| `il.il1040.l4` | Total income | `il.il1040.l1 + il.il1040.l2 + il.il1040.l3` | whole dollars | `ildor.il1040.2025` Line 4 |
| `il.il1040.l5` | Social Security benefits and certain retirement plans | `max(0, us.f1040.l4b + us.f1040.l5b + us.f1040.l6b + il.retirement.govt_plan_wages - il.retirement.nonqualified_subtraction_excluded)` | whole dollars | `ildor.il1040.2025` Line 5; `ildor.il1040i.2025` p.7; `ildor.pub120.2025` pp.2–3 |
| `il.il1040.l6` | Illinois Income Tax overpayment | `il.il_refund_in_sch1_l1` (note: non-IL state refunds go on Schedule M Line 25, not Line 6) | whole dollars | `ildor.il1040.2025` Line 6; `ildor.il1040i.2025` p.7 |
| `il.il1040.l7` | Other subtractions (Schedule M) | `il.schm.l42` | whole dollars | `ildor.il1040.2025` Line 7 |
| `il.il1040.l8` | Total subtractions | `il.il1040.l5 + il.il1040.l6 + il.il1040.l7` | whole dollars | `ildor.il1040.2025` Line 8 |
| `il.il1040.l9` | Illinois base income | `max(0, il.il1040.l4 - il.il1040.l8)` | whole dollars | `ildor.il1040.2025` Line 9; `ildor.il1040i.2025` p.7 |
| `il.il1040.l10a` | Personal exemption (yourself and spouse) | `$0` if AGI > limit (`$500,000` MFJ, `$250,000` other). Otherwise per `ildor.il1040i.2025` p.8 chart: Single/HoH/Widowed/MFS `$2,850` (`$0` if dependent and `l9 > $2,850`); MFJ `$5,700` (reduced by `$2,850` per spouse claimed as dependent if `l9 > $2,850` when one claimed, or `$0` if both claimed and `l9 > $5,700`). | whole dollars | `ildor.il1040.2025` Line 10a; `ildor.il1040i.2025` p.8 |
| `il.il1040.l10b` | Age 65 or older exemption | `$0` if AGI > limit; else `(# of qualifying spouses born before 1961-01-02) * $1,000` | whole dollars | `ildor.il1040.2025` Line 10b; `ildor.il1040i.2025` p.8 |
| `il.il1040.l10c` | Legally blind exemption | `$0` if AGI > limit; else `(# of qualifying blind spouses) * $1,000` | whole dollars | `ildor.il1040.2025` Line 10c; `ildor.il1040i.2025` p.8 |
| `il.il1040.l10d` | Dependent exemption | `$0` if AGI > limit; else `il.schile.s2.l1` (`us.dependents.count * $2,850`) | whole dollars | `ildor.il1040.2025` Line 10d; `ildor.il1040i.2025` p.8 |
| `il.il1040.l10` | Exemption allowance | `$0` if AGI > limit (`$500,000` MFJ, `$250,000` other); else `l10a + l10b + l10c + l10d` | whole dollars | `ildor.il1040.2025` Line 10; `ildor.il1040i.2025` p.8 |
| `il.il1040.l11` | Net income | `max(0, il.il1040.l9 - il.il1040.l10)` | whole dollars | `ildor.il1040.2025` Line 11; `ildor.il1040i.2025` p.8 |
| `il.il1040.l12` | Tax amount | `round_dollars(il.il1040.l11 * 4.95%)` (floored at `$0`) | whole dollars | `ildor.il1040.2025` Line 12; `ildor.il1040i.2025` pp.1, 4 |
| `il.il1040.l13` | Recapture of investment tax credits | `$0` in Tier 1 (`Unsupported` if Schedule 4255 supplied > 0) | whole dollars | `ildor.il1040.2025` Line 13 |
| `il.il1040.l14` | Income tax | `max(0, il.il1040.l12 + il.il1040.l13)` | whole dollars | `ildor.il1040.2025` Line 14 |
| `il.il1040.l15` | Credit for tax paid to other states | `$0` in Tier 1 (`Unsupported` if `il.other_state_credit_claimed`) | whole dollars | `ildor.il1040.2025` Line 15 |
| `il.il1040.l16` | Credits from Schedule ICR | `$0` in Tier 1 (`Unsupported` if `il.schicr.claimed` or non-zero inputs) | whole dollars | `ildor.il1040.2025` Line 16 |
| `il.il1040.l17` | Credit from Schedule 1299-C | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ildor.il1040.2025` Line 17 |
| `il.il1040.l18` | Total nonrefundable credits | `min(il.il1040.l14, l15 + l16 + l17)` | whole dollars | `ildor.il1040.2025` Line 18 |
| `il.il1040.l19` | Tax after nonrefundable credits | `max(0, il.il1040.l14 - il.il1040.l18)` | whole dollars | `ildor.il1040.2025` Line 19 |
| `il.il1040.l20` | Household employment tax | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ildor.il1040.2025` Line 20; `ildor.il1040i.2025` p.9 |
| `il.il1040.l21` | Use tax | If `il.use_tax.method` is `"none"` or unset (when `il.use_tax.amount` is unset/`$0`): `$0`. If `"table"`: UT Table lookup / `round_dollars(l1 * 0.05%)` above `$100k`. If `"worksheet"`: `il.use_tax.amount`. (`Unsupported` if > `$600` / `$1,200` MFJ -> Form ST-44 required, or if an unrecognized method is provided) | whole dollars | `ildor.il1040.2025` Line 21; `ildor.il1040i.2025` pp.9–10 |
| `il.il1040.l22` | Cannabis / gaming licensee surcharges | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ildor.il1040.2025` Line 22; `ildor.il1040i.2025` p.11 |
| `il.il1040.l23` | Total Tax | `l19 + l20 + l21 + l22` | whole dollars | `ildor.il1040.2025` Line 23 |

### Form IL-1040: Steps 8–11 (Payments, Overpayment, Refund / Amount Owed)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `il.il1040.l24` | Total tax carried forward | `il.il1040.l23` | whole dollars | `ildor.il1040.2025` p.2 Line 24 |
| `il.il1040.l25` | Illinois Income Tax withheld | $\sum \text{W-2 Box 17} + \sum \text{1099/W-2G state withholding}$ where state == `"IL"` | whole dollars | `ildor.il1040.2025` p.2 Line 25; `ildor.schwit.2025` Line 11 |
| `il.il1040.l26` | Estimated payments | `il.estimated_payments` | whole dollars | `ildor.il1040.2025` p.2 Line 26; `ildor.il1040i.2025` p.12 |
| `il.il1040.l27` | Pass-through withholding | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ildor.il1040.2025` p.2 Line 27 |
| `il.il1040.l28` | Pass-through entity tax credit | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ildor.il1040.2025` p.2 Line 28 |
| `il.il1040.l29` | Illinois Earned Income Tax Credit | `$0` in Tier 1 (`Unsupported` if `il.eitc.claimed` or `us.f1040.l27a > 0` without explicit opt-out) | whole dollars | `ildor.il1040.2025` p.2 Line 29; `ildor.schile.2025` Step 4 |
| `il.il1040.l30` | Illinois Child Tax Credit | `$0` in Tier 1 (`Unsupported` if `il.eitc.claimed`) | whole dollars | `ildor.il1040.2025` p.2 Line 30; `ildor.schile.2025` Step 5 |
| `il.il1040.l31` | Total payments and refundable credit | `l25 + l26 + l27 + l28 + l29 + l30` | whole dollars | `ildor.il1040.2025` p.2 Line 31 |
| `il.il1040.l32` | Overpayment before penalty/donations | `max(0, il.il1040.l31 - il.il1040.l24)` | whole dollars | `ildor.il1040.2025` p.2 Line 32 |
| `il.il1040.l33` | Tax balance due before penalty/donations | `max(0, il.il1040.l24 - il.il1040.l31)` | whole dollars | `ildor.il1040.2025` p.2 Line 33 |
| `il.il1040.l34` | Estimated tax penalty (Form IL-2210) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ildor.il1040.2025` p.2 Line 34; `ildor.il1040i.2025` p.13 |
| `il.il1040.l35` | Voluntary charitable donations (Sch. G) | `sum(il.donations.*)` (default `$0`) | whole dollars | `ildor.il1040.2025` p.2 Line 35; `ildor.il1040i.2025` p.13 |
| `il.il1040.l36` | Total penalty and donations | `il.il1040.l34 + il.il1040.l35` | whole dollars | `ildor.il1040.2025` p.2 Line 36 |
| `il.il1040.l37` | Overpayment | `max(0, il.il1040.l32 - il.il1040.l36)` | whole dollars | `ildor.il1040.2025` p.2 Line 37 |
| `il.il1040.l38` | Refund | `max(0, il.il1040.l37 - il.il1040.l40)` (refunds < `$1` not issued) | whole dollars | `ildor.il1040.2025` p.2 Line 38; `ildor.il1040i.2025` p.14 |
| `il.il1040.l40` | Amount credited forward | `min(il.il1040.l37, max(0, il.refund.apply_to_estimated_tax))` | whole dollars | `ildor.il1040.2025` p.2 Line 40; `ildor.il1040i.2025` p.14 |
| `il.il1040.l41` | Amount you owe | If `l33 > 0`: `l33 + l36`; else if `l32 < l36`: `l36 - l32`; else `$0` (payments < `$1` not required) | whole dollars | `ildor.il1040.2025` p.2 Line 41; `ildor.il1040i.2025` p.15 |

## Conditions and edge cases

1. **Residency gate (`il.residency`)**: Form IL-1040 without Schedule NR applies ONLY when `il.residency == "full_year_resident"`. If `il.residency` is `"part_year_resident"` or `"nonresident"` (or missing/unrecognized), emit `Unsupported` on `["il.residency"]` (`ildor.il1040.2025` Step 1 Line D; `ildor.il1040i.2025` pp.3, 6).
2. **Reciprocity states (`IA, KY, MI, WI`)**: Illinois has reciprocal wage agreements with Iowa, Kentucky, Michigan, and Wisconsin (`ildor.il1040i.2025` p.3). Illinois residents working in those states include all wages in IL income and claim any erroneous out-of-state withholding as a refund from the other state, not on Illinois Schedule CR.
3. **Exemption Allowance AGI Cliff (`ildor.il1040i.2025` p.8, Income Exceptions)**:
   - If `us.filing_status == mfj` and `us.f1040.l11a > $500,000`, OR if `us.filing_status` is `single`/`hoh`/`mfs`/`qss` and `us.f1040.l11a > $250,000`, the **entire** Line 10 exemption allowance (`l10a + l10b + l10c + l10d`) is `$0`! (This is a cliff, not a gradual phaseout.)
4. **Dependent Personal Exemption Rule (`ildor.il1040i.2025` p.8, Line 10a chart)**:
   - When `us.taxpayer.can_be_claimed_as_dependent` is true (Single/HoH/MFS/Widowed): personal exemption is `$2,850` ONLY if Illinois base income (`il.il1040.l9`) <= `$2,850`; if `l9 >= $2,851`, it drops to `$0`.
   - When MFJ and one spouse is claimed as dependent: `$5,700` if `l9 <= $2,850`, else `$2,850`. When both spouses are claimed as dependents: `$5,700` if `l9 <= $5,700`, else `$0`.
5. **Line 5 Retirement & Social Security Subtraction (`ildor.il1040i.2025` p.7; `ildor.pub120.2025` pp.2–3)**:
   - Illinois exempts **100%** of federally taxed Social Security and railroad retirement benefits (`us.f1040.l6b`) AND **100%** of qualifying employee benefit plans, 401(k)s, IRAs (including Roth IRA conversions), SEP/SIMPLE plans, and government/military retirement plans (`us.f1040.l4b`, `us.f1040.l5b`).
   - Non-qualified deferred compensation/disability plans and Form 4972 10-year averaging lump-sum distributions do NOT qualify (`ildor.pub120.2025` p.3); if `us.f4972.l30 > $0`, emit `Unsupported` on `["us.f4972.l30"]` (and `il.retirement.nonqualified_subtraction_excluded` reduces `l5` directly).
6. **Rounding (`ildor.il1040i.2025` p.4)**: "drop amounts under 50 cents and increase amounts of 50 to 99 cents to the next dollar... include cents when adding the amounts and round only the total." Matches `Money::round_dollars` at line boundaries.
7. **State Tax Refunds (`Line 6` vs. `Schedule M Line 25`)**: If `us.sch1.l1 > $0` and `il.il_refund_in_sch1_l1 + il.other_state_refund_in_sch1_l1 != us.sch1.l1` (unallocated refund amount), emit `Unsupported` on `["us.sch1.l1"]`.
8. **Schedule ICR / Schedule CR / Schedule IL-E/EITC Scope Boundaries**:
   - `il.other_state_credit_claimed == true` -> emit `Unsupported` on `["il.other_state_credit_claimed"]`.
   - `il.schicr.claimed == true` -> emit `Unsupported` on `["il.schicr.claimed"]` (Property Tax 5% credit, K-12 Education 25% credit above `$250` up to `$750`, Volunteer Emergency Worker `$500` credit).
   - `il.eitc.claimed == true` -> emit `Unsupported` on `["il.eitc.claimed"]` (20% IL EITC and 40% IL Child Tax Credit for dependent children under age 12).
9. **Use Tax (`il.il1040.l21`, `ildor.il1040i.2025` pp.9–10)**: Form IL-1040 Line 21 prints `"0"` when no use tax is owed; `il.use_tax.method` defaults to `"none"` (`$0`) when unset (so `$0`-income baseline has zero Error/Unsupported diagnostics) and also supports `"table"` or `"worksheet"`. If `il.il1040.l21 > $600` (`$1,200` MFJ), emit `Unsupported` because Form ST-44 is required.
10. **Conformance & Scope Gate (`il.scope`, `t4a-testkit::conformance` Checks 3 & 8)**:
    - **Clean `$0`-income resident baseline (Check 3)**: When only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `il.residency = "full_year_resident"` are set, all optional Illinois state facts (`il.estimated_payments`, `il.other_state_credit_claimed`, `il.use_tax.method`, `il.schicr.claimed`, `il.eitc.claimed`, `il.donations.*`, etc.) default cleanly to `$0`/`false`/`"none"`, yielding `il.il1040.l23 = $0` (`total_tax == $0`) and zero `Error` or `Unsupported` diagnostics.
    - **Scope gate (`il.scope`)**: `il.scope` must read `il.residency` (must be `"full_year_resident"`), `il.other_state_credit_claimed`, `il.schicr.claimed`, `il.eitc.claimed`, `il.unsupported.*` (e.g., `il.unsupported.test` and any out-of-scope Schedule M / Schedule NR / Schedule ICR / Schedule 1299-C / IL-2210 / K-1-P / K-1-T inputs), and emit `Severity::Unsupported` when triggered so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All scenarios in `fixtures/states/2025/il/` are hand-derived from the rules above:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `il-single-w2.toml` | Single W-2 | Single, W-2 `$60,000`, IL wh `$2,900` | `l1 = 60000`, `l9 = 60000`, `l10a = 2850`, `l11 = 57150`, `l12 = 2829`, `l25 = 2900`, `l32 = 71`, `l38 = 71` |
| `il-mfj-dependents.toml` | MFJ + 2 dependents | MFJ, W-2 `$80,000` + `$40,000`, IL wh `$5,000`, 2 dependents | `l1 = 120000`, `l10a = 5700`, `l10d = 5700`, `l10 = 11400`, `l11 = 108600`, `l12 = 5376`, `l25 = 5000`, `l33 = 376`, `l41 = 376` |
| `il-senior-retirement-exclusion.toml` | Single senior + SS + 401(k) + IRA | Age 67, pension `$30,000` (IL wh `$200`), IRA `$10,000`, SS `$20,000` (taxable `$17,000`), bank int `$10,000` | `l1 = 67000`, `l5 = 57000`, `l9 = 10000`, `l10a = 2850`, `l10b = 1000`, `l10 = 3850`, `l11 = 6150`, `l12 = 304`, `l33 = 104`, `l41 = 104` |
| `il-investor-treasury-cg.toml` | Single investor + Treasury + LTCG | W-2 `$50,000` (IL wh `$2,500`), bank int `$1,000`, US Treasury int `$4,000`, LTCG `$10,000` | `l1 = 65000`, `schm.l22 = 4000`, `l7 = 4000`, `l9 = 61000`, `l10 = 2850`, `l11 = 58150`, `l12 = 2878`, `l33 = 378`, `l41 = 378` |
| `il-high-agi-exemption-cliff.toml` | Single high-AGI exemption cliff | Single, W-2 `$300,000`, IL wh `$14,000` (`AGI > $250,000`) | `l1 = 300000`, `l9 = 300000`, `l10 = 0`, `l11 = 300000`, `l12 = 14850`, `l33 = 850`, `l41 = 850` |
| `il-part-year-unsupported.toml` | Part-year boundary | `il.residency = "part_year_resident"` | Emits `Unsupported` on `il.residency` (Schedule NR out of Tier 1 scope) |

## Changes from prior year

- **Personal & dependent exemption allowance (`ildor.il1040i.2025` pp.1, 8; `ildor.schile.2025` Step 2)**: Indexed to `$2,850` per exemption for TY2025 (up from `$2,775` in TY2024).
- **Schedule M (`ildor.il1040i.2025` p.1; `ildor.schmi.2025` p.3)**: Added Line 18 medical debt relief subtraction (PA 103-0647) effective tax years beginning on/after Jan 1, 2025; Line 30 updated.
- **Illinois Child Tax Credit (`ildor.il1040i.2025` pp.1, 12; `ildor.schile.2025` Step 5)**: Increased to `40%` of the Illinois EITC for TY2025 (up from 20% in TY2024) for qualifying taxpayers with a dependent child under age 12.
- **Form IL-1040 Step 1 Line A & Step 12 Line 42 (`ildor.il1040i.2025` p.1)**: Full date of birth now required in Step 1; health insurance marketplace consent checkboxes added to Line 42.

## Open questions

- None for Tier 1 full-year resident computation; all parameters and formulas are directly verified in `ildor.il1040.2025`, `ildor.il1040i.2025`, `ildor.schm.2025`, `ildor.schile.2025`, `ildor.pub101.2025`, and `ildor.pub120.2025`.

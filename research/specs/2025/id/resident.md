# Form 40 & Form 39R: Idaho Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f40`, `f39r` (full-year resident) |
| Sources | `idstc.f40.2025`, `idstc.i40.2025`, `idstc.f39r.2025`, `idstc.ws1a.2025`, `idstc.f24.2025`, `idstc.cg.2025` |
| Author | Antigravity (W2a-A2), 2026-11-21 |
| Verifier | Antigravity (W2a-Stage-B-ID-IL-Verifier), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `idstc.f40.2025`, `idstc.i40.2025`, `idstc.f39r.2025`, `idstc.ws1a.2025`, `idstc.itemized_ws.2025`, `idstc.f24.2025`, `idstc.cg.2025`, `crates/t4a-states-2025/params/id.toml`, Z3 `[flat_tax]`, conformance readiness, and all 5 `id` fixtures. |
| Scope | Full-year Idaho resident monetary core on Form 40 and Form 39R (Tier 1): federal AGI starting point (`us.f1040.l11b`), Form 39R Part A/B primary resident additions (non-Idaho municipal bond interest) and subtractions (state income tax refund included in federal income, U.S. government obligation interest, federally taxed Social Security/railroad retirement benefits), standard vs. Idaho itemized deduction (subtracting federal Schedule A state/local income or general sales tax), Line 18 conformity to federal QBI (`us.f1040.l13a`) and Schedule 1-A deductions (`us.f1040.l13b`), flat 5.3% tax above zero-tax bracket threshold (`$4,811` Single/MFS; `$9,622` MFJ/HoH/QSS), Idaho Child Tax Credit (`$205` per qualifying child age 16 or under), `$10` Permanent Building Fund tax and exemptions, Food Tax Credit (`$155` per qualifying full-year resident), Idaho W-2 and 1099/W-2G withholding (`Box 15 == "ID"`), estimated payments, and tax due / overpayment / refund / apply-to-2026. Explicitly unsupported (must emit `Unsupported` diagnostic): part-year resident or nonresident (`Form 43` / `Form 39NR`), credit for income tax paid to other states (`Form 40` Line 21 / `Form 39R` Part C), Idaho NOL (`Form 56`), out-of-state capital loss carryover (`39R` Part A Line 2), bonus depreciation (`39R` Part A Line 5 / Part B Line 21), Idaho capital gains deduction (`Form CG` / `39R` Part B Line 10), special retirement deduction (`39R` Part B Line 8 — military/CSRS/FRF/city police), Form 39R Part D/E credits and Form 44 business credits, Parental Choice Tax Credit (`Line 42`), receipt-based Food Tax Credit (`> $155`), fuels tax (`Form 75`), QIE/credit recapture (`Form 44`/`49ER`), ABE/K-1 withholding (`Line 48`), Claim of Right (`Line 49`), and penalty/interest (`Line 52`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `id.taxpayer.name.first` | String | Taxpayer first name | `idstc.f40.2025` p.1 |
| `id.taxpayer.name.middle_initial` | String | Taxpayer middle initial | `idstc.f40.2025` p.1 |
| `id.taxpayer.name.last` | String | Taxpayer last name | `idstc.f40.2025` p.1 |
| `id.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `idstc.f40.2025` p.1; `idstc.i40.2025` p.7 |
| `id.spouse.name.first` | String | Spouse first name (if joint/separate) | `idstc.f40.2025` p.1 |
| `id.spouse.name.last` | String | Spouse last name | `idstc.f40.2025` p.1 |
| `id.spouse.ssn` | String | Spouse SSN or ITIN | `idstc.f40.2025` p.1 |
| `id.taxpayer.street` | String | Current mailing address | `idstc.f40.2025` p.1 |
| `id.taxpayer.city` | String | City | `idstc.f40.2025` p.1 |
| `id.taxpayer.state` | String | State | `idstc.f40.2025` p.1 |
| `id.taxpayer.zip` | String | ZIP code | `idstc.f40.2025` p.1 |
| `id.refund.direct_deposit.*` | String / Enum | Bank routing, account number, checking/savings | `idstc.f40.2025` p.3, Line 57 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (Idaho filing status must match federal) | `idstc.i40.2025` p.2, p.7 Lines 1–5 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 65+ if born before `1961-01-02`) | `idstc.i40.2025` pp.8–9, Line 12a & Std. Ded. Ws. |
| `us.spouse.dob` | Date | Spouse date of birth | `idstc.i40.2025` pp.8–9, Line 12a |
| `us.taxpayer.date_of_death` | Date | Taxpayer date of death if deceased in 2025 | `idstc.f40.2025` p.1 |
| `us.spouse.date_of_death` | Date | Spouse date of death if deceased in 2025 | `idstc.f40.2025` p.1 |
| `us.taxpayer.is_blind` | Boolean | Taxpayer legally blind at end of 2025 | `idstc.i40.2025` p.8 Line 12b, p.10 Line 31 |
| `us.spouse.is_blind` | Boolean | Spouse legally blind at end of 2025 | `idstc.i40.2025` p.8 Line 12b, p.10 Line 31 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Someone else can claim taxpayer as dependent | `idstc.i40.2025` p.7 Line 6a, p.8 Line 12c, p.11 Line 43 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Someone else can claim spouse as dependent | `idstc.i40.2025` p.7 Line 6b, p.8 Line 16 |
| `us.taxpayer.is_dual_status` | Boolean | Dual-status nonresident alien | `idstc.i40.2025` p.8 ("You Must Itemize If") |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes | `idstc.i40.2025` p.8 ("You Must Itemize If") |
| `us.dependents.count` | Integer | Total qualifying dependents claimed | `idstc.f40.2025` p.1 Line 6c |
| `us.dependents.ctc_count` | Integer | Qualifying children age 16 or under as of Dec 31, 2025 | `idstc.i40.2025` pp.9–10, Line 24 |
| `us.f1040.l1z` | Money | Federal wages, salaries, tips (earned income for dependent std. ded.) | `idstc.i40.2025` p.9, Std. Ded. Ws. |
| `us.f1040.l9` | Money | Federal total income (used for resident gross income filing test) | `idstc.i40.2025` p.4 |
| `us.f1040.l11b` | Money | Federal adjusted gross income (equals `us.f1040.l11a`) | `idstc.f40.2025` p.1 Line 7 |
| `us.f1040.l6b` | Money | Federally taxable Social Security / equivalent railroad benefits | `idstc.f39r.2025` Part B Line 7; `idstc.i40.2025` p.30 |
| `us.f1040.l13a` | Money | Qualified business income deduction | `idstc.i40.2025` p.9, Line 18 |
| `us.f1040.l13b` | Money | Additional deductions from Federal Schedule 1-A | `idstc.i40.2025` p.9, Line 18 |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemizes on federal Schedule A | `idstc.i40.2025` p.8 |
| `us.scha.l5a` | Money | State and local income taxes or general sales taxes on Sch. A | `idstc.i40.2025` p.8, Line 14 |
| `us.scha.l5b` | Money | State and local real estate taxes on Sch. A | `idstc.i40.2025` p.8, Line 14 |
| `us.scha.l5c` | Money | State and local personal property taxes on Sch. A | `idstc.i40.2025` p.8, Line 14 |
| `us.scha.l5d` | Money | Total SALT before cap (Sch. A Line 5d) | `idstc.i40.2025` p.8, Line 14 |
| `us.scha.l5e` | Money | Capped SALT deduction (Sch. A Line 5e) | `idstc.i40.2025` p.8, Line 14 |
| `us.scha.l17` | Money | Federal Schedule A total itemized deductions | `idstc.f40.2025` p.2 Line 13 |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in federal AGI | `idstc.f39r.2025` Part B Line 2; `idstc.i40.2025` p.29 |
| `us.f1040.l20` / `us.f1116.*` | Money | Federal foreign tax credit (adds to ID itemized if claimed) | `idstc.i40.2025` p.8 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15` | String | State postal code (`"ID"` for Idaho) | `idstc.i40.2025` p.12, Line 46 |
| `us.w2.*.box16` | Money | State wages, tips, etc. | `idstc.i40.2025` p.12, Line 46 |
| `us.w2.*.box17` | Money | Idaho income tax withheld | `idstc.f40.2025` p.3 Line 46; `idstc.i40.2025` p.12 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `idstc.f39r.2025` Part B Line 3; `idstc.i40.2025` p.29 |
| `us.1099-oid.*.box8` | Money | Original issue discount on U.S. Treasury obligations | `idstc.f39r.2025` Part B Line 3; `idstc.i40.2025` p.29 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding from 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K, W-2G where state == `"ID"` | `idstc.f40.2025` p.3 Line 46; `t4a-states-common` |

### Idaho State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `id.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `idstc.i40.2025` pp.2, 5; `register_tier1_resident_interview` |
| `id.estimated_payments` | Money | 2025 Form 51 estimated payments and 2024 overpayment applied | `idstc.f40.2025` p.3 Line 47; `idstc.i40.2025` p.12 |
| `id.other_state_credit_claimed` | Boolean | Claiming credit for tax paid to another state (Form 39R Part C) | `idstc.f40.2025` p.2 Line 21; `idstc.i40.2025` p.9 |
| `id.f39r.a.l3.input` | Money | Non-Idaho state and local municipal bond interest and dividends | `idstc.f39r.2025` Part A Line 3; `idstc.i40.2025` p.28 |
| `id.f39r.b.l3.excluded` | Money | Portion of `1099-int.*.box3` not exempt (e.g., FNMA/GNMA if misreported) | `idstc.i40.2025` p.29, Part B Line 3 |
| `id.use_tax.amount` | Money | Sales/use tax due on untaxed out-of-state purchases (6% of purchases) | `idstc.f40.2025` p.2 Line 28; `idstc.i40.2025` p.10 |
| `id.public_assistance_received` | Boolean | Received Idaho public assistance at year-end (exempts PBF $10 tax) | `idstc.f40.2025` p.2 Line 31; `idstc.i40.2025` p.10 |
| `id.food_credit.donate` | Boolean | Elect to donate entire Food Tax Credit to Cooperative Welfare Fund | `idstc.f40.2025` p.3 Line 43; `idstc.i40.2025` p.12 |
| `id.food_credit.disqualified_months` | Integer | Total person-months disqualified (SNAP, incarcerated, unlawful presence) | `idstc.i40.2025` p.11, Line 43 |
| `id.refund.apply_to_estimated_tax` | Money | Amount of overpayment on Line 55 applied to 2026 estimated tax | `idstc.f40.2025` p.3 Line 56; `idstc.i40.2025` p.13 |
| `id.donations.*` | Money | Voluntary donations on Form 40 Lines 33–40 (optional, default `$0`) | `idstc.f40.2025` p.2 Lines 33–40 |

## Lines

### Form 39R: Resident Supplemental Schedule

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `id.f39r.a.l1` | Federal NOL deduction | `$0` in Tier 1 (`Unsupported` if non-zero federal NOL deduction) | whole dollars | `idstc.f39r.2025` Part A Line 1; `idstc.i40.2025` p.27 |
| `id.f39r.a.l2` | Non-Idaho capital loss carryover | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f39r.2025` Part A Line 2; `idstc.i40.2025` p.27 |
| `id.f39r.a.l3` | Non-Idaho state and local bond interest | `id.f39r.a.l3.input` | whole dollars | `idstc.f39r.2025` Part A Line 3; `idstc.i40.2025` p.28 |
| `id.f39r.a.l4` | Nonqualified IDeal withdrawal | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f39r.2025` Part A Line 4; `idstc.i40.2025` p.28 |
| `id.f39r.a.l5` | Bonus depreciation addition | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f39r.2025` Part A Line 5; `idstc.i40.2025` p.28 |
| `id.f39r.a.l6` | Other additions | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f39r.2025` Part A Line 6; `idstc.i40.2025` pp.28–29 |
| `id.f39r.a.l7` | Total additions | $\sum \text{Lines } 1..6$ (transfers to `id.f40.l8`) | whole dollars | `idstc.f39r.2025` Part A Line 7 |
| `id.f39r.b.l2` | State income tax refund | `us.sch1.l1` (when included in federal AGI after prior-year itemizing) | whole dollars | `idstc.f39r.2025` Part B Line 2; `idstc.i40.2025` p.29 |
| `id.f39r.b.l3` | Interest from U.S. government obligations | $\max(0, \sum \text{us.1099-int.*.box3} + \sum \text{us.1099-oid.*.box8} - \text{id.f39r.b.l3.excluded})$ | whole dollars | `idstc.f39r.2025` Part B Line 3; `idstc.i40.2025` p.29 |
| `id.f39r.b.l7` | Social Security and railroad benefits | `us.f1040.l6b` (plus taxable RRB on `l5b` if indicated) | whole dollars | `idstc.f39r.2025` Part B Line 7; `idstc.i40.2025` pp.30–31 |
| `id.f39r.b.l8f` | Retirement benefits deduction | `$0` in Tier 1 (`Unsupported` if qualifying military/CSRS/FRF/police pension claimed) | whole dollars | `idstc.f39r.2025` Part B Lines 8a–8f; `idstc.i40.2025` pp.31–32 |
| `id.f39r.b.l10` | Idaho capital gains deduction | `$0` in Tier 1 (`Unsupported` if Form CG claimed) | whole dollars | `idstc.f39r.2025` Part B Line 10; `idstc.i40.2025` p.32 |
| `id.f39r.b.l24` | Total subtractions | $\sum$ Part B Lines `1..4`, `5e`, `6..7`, `8f..23` (transfers to `id.f40.l10`) | whole dollars | `idstc.f39r.2025` Part B Line 24 |

### Form 40: Header, Household, and Income (Page 1)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `id.f40.l6a` | Household: Yourself | `0` if `us.taxpayer.can_be_claimed_as_dependent` else `1` | integer | `idstc.f40.2025` p.1 Line 6a; `idstc.i40.2025` p.7 |
| `id.f40.l6b` | Household: Spouse | `1` if `us.filing_status == mfj` and not `us.spouse.can_be_claimed_as_dependent` else `0` | integer | `idstc.f40.2025` p.1 Line 6b; `idstc.i40.2025` p.7 |
| `id.f40.l6c` | Household: Dependents | `us.dependents.count` | integer | `idstc.f40.2025` p.1 Line 6c; `idstc.i40.2025` p.7 |
| `id.f40.l6d` | Household: Total | `id.f40.l6a + id.f40.l6b + id.f40.l6c` | integer | `idstc.f40.2025` p.1 Line 6d; `idstc.i40.2025` p.7 |
| `id.f40.l7` | Federal adjusted gross income | `us.f1040.l11b` | whole dollars | `idstc.f40.2025` p.1 Line 7; `idstc.i40.2025` p.7 |
| `id.f40.l8` | Additions from Form 39R | `id.f39r.a.l7` | whole dollars | `idstc.f40.2025` p.1 Line 8 |
| `id.f40.l9` | Total | `id.f40.l7 + id.f40.l8` | whole dollars | `idstc.f40.2025` p.1 Line 9 |
| `id.f40.l10` | Subtractions from Form 39R | `id.f39r.b.l24` | whole dollars | `idstc.f40.2025` p.1 Line 10 |
| `id.f40.l11` | Total Adjusted Income | `id.f40.l9 - id.f40.l10` (`Unsupported` if `< 0`, Form 56 NOL) | whole dollars | `idstc.f40.2025` p.1 Line 11; `idstc.i40.2025` p.7 |

### Form 40: Tax Calculation, Credits, and Other Taxes (Page 2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `id.f40.l12a.taxpayer` | Age 65 or older: Yourself | `us.taxpayer.dob < 1961-01-02` (adjusted for date of death) | boolean | `idstc.f40.2025` p.2 Line 12a; `idstc.i40.2025` p.8 |
| `id.f40.l12a.spouse` | Age 65 or older: Spouse | `us.filing_status == mfj` and `us.spouse.dob < 1961-01-02` | boolean | `idstc.f40.2025` p.2 Line 12a; `idstc.i40.2025` p.8 |
| `id.f40.l12b.taxpayer` | Blind: Yourself | `us.taxpayer.is_blind` | boolean | `idstc.f40.2025` p.2 Line 12b; `idstc.i40.2025` p.8 |
| `id.f40.l12b.spouse` | Blind: Spouse | `us.filing_status == mfj` and `us.spouse.is_blind` | boolean | `idstc.f40.2025` p.2 Line 12b; `idstc.i40.2025` p.8 |
| `id.f40.l12c` | Claimed dependent | `us.taxpayer.can_be_claimed_as_dependent` | boolean | `idstc.f40.2025` p.2 Line 12c; `idstc.i40.2025` p.8 |
| `id.f40.l13` | Itemized deductions | `us.scha.l17` if federal Schedule A used, else `$0` | whole dollars | `idstc.f40.2025` p.2 Line 13; `idstc.i40.2025` p.8 |
| `id.f40.l14` | State/local income or sales taxes on Sch. A | If `us.scha.l5d <= 40000` (`20000` MFS): `us.scha.l5a`; else `max(0, us.scha.l5e - us.scha.l5b - us.scha.l5c)` | whole dollars | `idstc.f40.2025` p.2 Line 14; `idstc.i40.2025` p.8 |
| `id.f40.l15` | Idaho itemized deductions | `max(0, id.f40.l13 - id.f40.l14)` if itemizing, else `$0` | whole dollars | `idstc.f40.2025` p.2 Line 15; `idstc.i40.2025` p.8 |
| `id.f40.l16` | Idaho standard deduction | Standard Deduction Worksheet (`$15,750` Single/MFS; `$23,625` HoH; `$31,500` MFJ/QSS + age/blind `$2,000` Single/HoH or `$1,600` MFJ/MFS/QSS per checked `12a`/`12b` box; dependent limitation `min(basic, max($1,350, earned + $450))` + age/blind when taxpayer, or joint spouse, can be claimed as dependent; `$0` if MFS spouse itemizes or dual-status alien) | whole dollars | `idstc.f40.2025` p.2 Line 16; `idstc.i40.2025` pp.8–9 |
| `id.f40.l17` | Subtotal after deduction | `max(0, id.f40.l11 - deduction)`, where `deduction = id.f40.l15` if mandatory itemizing else `max(id.f40.l15, id.f40.l16)` | whole dollars | `idstc.f40.2025` p.2 Line 17; `idstc.i40.2025` p.8 |
| `id.f40.l18` | QBI and Federal Schedule 1-A deductions | `us.f1040.l13a + us.f1040.l13b` | whole dollars | `idstc.f40.2025` p.2 Line 18; `idstc.i40.2025` p.9 |
| `id.f40.l19` | Idaho taxable income | `max(0, id.f40.l17 - id.f40.l18)` | whole dollars | `idstc.f40.2025` p.2 Line 19 |
| `id.f40.l20` | Idaho tax | If filing required: `round_dollars(max(0, (id.f40.l19 - threshold) * 5.3%))`, where `threshold = $4,811` (Single/MFS) or `$9,622` (MFJ/HoH/QSS); `$0` ("NRF") if not required to file | whole dollars | `idstc.i40.2025` p.9, Line 20 Tax Worksheet |
| `id.f40.l21` | Credit for tax paid to other states | `$0` in Tier 1 (`Unsupported` if `id.other_state_credit_claimed`) | whole dollars | `idstc.f40.2025` p.2 Line 21; `idstc.i40.2025` p.9 |
| `id.f40.l22` | Form 39R Part D credits | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.2 Line 22; `idstc.i40.2025` p.9 |
| `id.f40.l23` | Form 44 business credits | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.2 Line 23 |
| `id.f40.l24` | Idaho Child Tax Credit | `min(us.dependents.ctc_count * $205, max(0, id.f40.l20 - (l21 + l22 + l23)))` | whole dollars | `idstc.f40.2025` p.2 Line 24; `idstc.i40.2025` pp.9–10 |
| `id.f40.l25` | Total Credits | `l21 + l22 + l23 + l24` | whole dollars | `idstc.f40.2025` p.2 Line 25 |
| `id.f40.l26` | Tax after credits | `max(0, id.f40.l20 - id.f40.l25)` | whole dollars | `idstc.f40.2025` p.2 Line 26 |
| `id.f40.l27` | Fuels tax due (Form 75) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.2 Line 27; `idstc.i40.2025` p.10 |
| `id.f40.l28` | Sales/use tax due | `id.use_tax.amount` (6% of untaxed out-of-state purchases; `$0` if none) | whole dollars | `idstc.f40.2025` p.2 Line 28; `idstc.i40.2025` p.10 |
| `id.f40.l29` | Credit recapture (Form 44) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.2 Line 29; `idstc.i40.2025` p.10 |
| `id.f40.l30` | QIE recapture (Form 49ER) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.2 Line 30; `idstc.i40.2025` p.10 |
| `id.f40.l31` | Permanent building fund tax | `$10` if filing required (gross income >= filing threshold) AND NOT blind AND NOT receiving Idaho public assistance; else `$0` | whole dollars | `idstc.f40.2025` p.2 Line 31; `idstc.i40.2025` pp.4–5, 10 |
| `id.f40.l32` | Total Tax | `l26 + l27 + l28 + l29 + l30 + l31` | whole dollars | `idstc.f40.2025` p.2 Line 32 |
| `id.f40.l41` | Total Tax Plus Donations | `id.f40.l32 + sum(l33..l40)` | whole dollars | `idstc.f40.2025` p.2 Line 41 |

### Form 40: Payments, Other Credits, and Tax Due / Refund (Page 3)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `id.f40.l42` | Parental Choice Tax Credit | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.3 Line 42; `idstc.i40.2025` p.11 |
| `id.f40.l43` | Food Tax Credit | If `id.f40.l12c` (claimed as dependent) or `id.food_credit.donate`: `$0`. Else if `disqualified_months == 0`: `id.f40.l6d * $155`; else `round_dollars(max(0, id.f40.l6d * 12 - disqualified_months) * $12.92)` (capped at `id.f40.l6d * $155`) | whole dollars | `idstc.f40.2025` p.3 Line 43; `idstc.i40.2025` pp.11–12 |
| `id.f40.l44` | Maintaining home for aged/disabled | `$0` in Tier 1 (`Unsupported` if Form 39R Part E claimed) | whole dollars | `idstc.f40.2025` p.3 Line 44; `idstc.i40.2025` p.12 |
| `id.f40.l45` | Special fuels / gasoline tax refund | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.3 Line 45; `idstc.i40.2025` p.12 |
| `id.f40.l46` | Idaho income tax withheld | $\sum \text{W-2 Box 17} + \sum \text{1099/W-2G state withholding}$ where state == `"ID"` | whole dollars | `idstc.f40.2025` p.3 Line 46; `idstc.i40.2025` p.12 |
| `id.f40.l47` | Form 51 estimated payments | `id.estimated_payments` | whole dollars | `idstc.f40.2025` p.3 Line 47; `idstc.i40.2025` p.12 |
| `id.f40.l48` | Paid by entity / withheld / ABE | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.3 Line 48; `idstc.i40.2025` p.12 |
| `id.f40.l49` | Tax Reimbursement / Claim of Right | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.3 Line 49; `idstc.i40.2025` pp.12–13 |
| `id.f40.l50` | Total Payments and Other Credits | `l42 + l43 + l44 + l45 + l46 + l47 + l48 + l49` | whole dollars | `idstc.f40.2025` p.3 Line 50 |
| `id.f40.l51` | Tax Due | `max(0, id.f40.l41 - id.f40.l50)` | whole dollars | `idstc.f40.2025` p.3 Line 51 |
| `id.f40.l52` | Penalty and Interest | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.3 Line 52; `idstc.i40.2025` p.13 |
| `id.f40.l53` | Prior-year denied refund credit | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `idstc.f40.2025` p.3 Line 53; `idstc.i40.2025` p.13 |
| `id.f40.l54` | Total Due | `max(0, l51 + l52 - l53)` (payment < `$1` not required) | whole dollars | `idstc.f40.2025` p.3 Line 54; `idstc.i40.2025` p.13 |
| `id.f40.l55` | Overpaid | `max(0, id.f40.l50 - id.f40.l41 - id.f40.l52)` | whole dollars | `idstc.f40.2025` p.3 Line 55 |
| `id.f40.l56a` | Refund | `max(0, id.f40.l55 - id.f40.l56b)` (refunds < `$1` not issued) | whole dollars | `idstc.f40.2025` p.3 Line 56; `idstc.i40.2025` p.13 |
| `id.f40.l56b` | Apply to 2026 | `min(id.f40.l55, max(0, id.refund.apply_to_estimated_tax))` | whole dollars | `idstc.f40.2025` p.3 Line 56; `idstc.i40.2025` p.13 |

## Conditions and edge cases

1. **Residency gate (`id.residency`)**: Form 40 applies ONLY when `id.residency == "full_year_resident"`. If `id.residency` is `"part_year_resident"` or `"nonresident"` (or missing/unrecognized), emit `Unsupported` on `["id.residency"]` because Form 43 / Form 39NR is outside Tier 1 scope (`idstc.i40.2025` p.5).
2. **Other-state tax credit (`id.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["id.other_state_credit_claimed"]` (`idstc.f40.2025` Line 21; `idstc.f39r.2025` Part C).
3. **Rounding (`idstc.i40.2025` p.6)**: "Round the amounts on your return to the nearest whole dollar. Round down if under 50 cents, round up if 50 cents or more." Matches `Money::round_dollars` at line boundaries.
4. **Idaho Child Tax Credit (`idstc.i40.2025` pp.9–10, Line 24)**: `$205` per qualifying child age 16 or under as of Dec 31, 2025 (`us.dependents.ctc_count`), nonrefundable and capped at `max(0, id.f40.l20 - (l21 + l22 + l23))`.
5. **Food Tax Credit (`idstc.i40.2025` pp.11–12, Line 43)**:
   - Disallowed (`$0`) if `id.f40.l12c` is true (taxpayer can be claimed as dependent on another's return).
   - Otherwise `$155` per eligible household member (`id.f40.l6d`: taxpayer, joint spouse if not claimed as dependent, and claimed dependents), reduced by `$12.92` per disqualified month if SNAP/incarcerated/unlawful presence reported.
   - If taxpayer elects `id.food_credit.donate = true`, credit is `$0` (donated to Cooperative Welfare Fund).
   - Receipt-based Food Tax Credit (actual Idaho food sales tax paid up to `$250` per person) emits `Unsupported` if requested.
6. **Permanent Building Fund Tax (`idstc.i40.2025` p.10, Line 31)**:
   - `$10` if taxpayer meets Idaho Resident Filing Requirements (`idstc.i40.2025` pp.4–5): gross income (`us.f1040.l9`) meets or exceeds `$15,750` (`$17,750` if 65+) Single; `$23,625` (`$25,625` if 65+) HoH; `$31,500` (`$33,100` one 65+, `$34,700` both 65+) MFJ; `$31,500` (`$33,100` if 65+) QSS; `$5` MFS; or dependent thresholds on p.5.
   - Exempt (`$0`) if gross income is below filing threshold ("NRF"), OR taxpayer/spouse is legally blind (`id.f40.l12b.taxpayer || id.f40.l12b.spouse`), OR taxpayer received Idaho public assistance at year-end (`id.public_assistance_received`).
7. **Idaho Retirement Benefits Deduction (`idstc.f39r.2025` Part B Line 8; `idstc.i40.2025` pp.31–32)**:
   - Unlike Illinois, Idaho does **not** exempt general private pensions, 401(k)s, IRAs, FERS, or PERSI Base Plan distributions. Line 8 applies exclusively to qualifying retired military service members, pre-1984 CSRS/FSRDS, Idaho Firefighters FRF, and certain closed Idaho city police funds. In Tier 1, non-zero qualifying retirement deduction flags `Unsupported` unless explicitly modeled in Stage B.
   - Social Security benefits (`us.f1040.l6b`) are 100% subtracted on Form 39R Part B Line 7.
8. **Foreign tax credit itemized add-on (`idstc.i40.2025` p.8)**: If federal foreign tax credit (`us.f1040.l20 > $0`) is claimed AND taxpayer itemizes on Idaho Form 40, emit `Unsupported` on `["us.f1040.l20"]` in Tier 1.
9. **State withholding provenance**: Non-zero state withholding on W-2/1099/W-2G with missing state code emits `Unsupported`; withholding for other states is excluded (`idstc.i40.2025` p.12 Line 46).
10. **Conformance & Scope Gate (`id.scope`, `t4a-testkit::conformance` Checks 3 & 8)**:
    - **Clean `$0`-income resident baseline (Check 3)**: When only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `id.residency = "full_year_resident"` are set, all optional Idaho state facts (`id.estimated_payments`, `id.other_state_credit_claimed`, `id.use_tax.amount`, `id.public_assistance_received`, `id.food_credit.*`, `id.donations.*`, etc.) default cleanly to `$0`/`false`/`0`. Gross income (`$0`) is below the filing threshold ("NRF"), so `id.f40.l20 = $0`, `id.f40.l31 = $0`, `id.f40.l32 = $0` (`total_tax == $0`), and zero `Error` or `Unsupported` diagnostics are emitted.
    - **Scope gate (`id.scope`)**: `id.scope` must read `id.residency` (must be `"full_year_resident"`), `id.other_state_credit_claimed`, `id.unsupported.*` (e.g., `id.unsupported.test` and any out-of-scope Form 39R/Form 44/Form 75/Form CG/Form 56 inputs), and emit `Severity::Unsupported` when triggered so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 5 Tier 1 scenarios in `fixtures/states/2025/id/` are hand-derived from the rules above:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `id-single-w2.toml` | Single W-2 | Single, W-2 `$60,000`, ID wh `$2,400` | `l7 = 60000`, `l16 = 15750`, `l19 = 44250`, `l20 = 2090`, `l31 = 10`, `l32 = 2100`, `l43 = 155`, `l46 = 2400`, `l55 = 455` |
| `id-mfj-dependents.toml` | MFJ + 2 qualifying children | MFJ, W-2 `$80,000` + `$40,000`, ID wh `$4,000`, 2 children <= 16 | `l6d = 4`, `l19 = 88500`, `l20 = 4181`, `l24 = 410`, `l26 = 3771`, `l32 = 3781`, `l43 = 620`, `l55 = 839` |
| `id-senior-social-security.toml` | Single senior + SS + pension + Sch 1-A | Age 67, pension `$30,000` (ID wh `$400`), SS `$20,000` (taxable `$13,850`), bank int `$5,000` | `l7 = 48850`, `39R.b.l7 = 13850`, `l11 = 35000`, `l16 = 17750`, `l18 = 6000`, `l19 = 11250`, `l20 = 341`, `l32 = 351`, `l43 = 155`, `l55 = 204` |
| `id-investor-treasury-cg.toml` | Single investor + Treasury + LTCG | W-2 `$50,000` (ID wh `$2,000`), bank int `$1,000`, US Treasury int `$4,000`, LTCG `$10,000` | `l7 = 65000`, `39R.b.l3 = 4000`, `l11 = 61000`, `l19 = 45250`, `l20 = 2143`, `l32 = 2153`, `l43 = 155`, `l55 = 2` |
| `id-part-year-unsupported.toml` | Part-year boundary | `id.residency = "part_year_resident"` | Emits `Unsupported` on `id.residency` (Form 43 / 39NR out of Tier 1 scope) |

## Changes from prior year

- **Tax rate reduction (`idstc.i40.2025` p.2)**: Individual income tax flat rate reduced to `5.3%` effective January 1, 2025 (down from 5.695%).
- **Zero-tax bracket thresholds (`idstc.i40.2025` p.9)**: `$4,811` (Single/MFS) and `$9,622` (MFJ/HoH/QSS).
- **IRC conformity & Schedule 1-A (`idstc.i40.2025` pp.2, 8–9)**: Idaho conforms to the IRC as of January 1, 2026, adopting the increased TY2025 federal standard deduction (`$15,750` / `$23,625` / `$31,500`) and allowing federal Schedule 1-A deductions (tips, overtime, car loan interest, enhanced senior deduction) via Form 40 Line 18.
- **Food Tax Credit (`idstc.i40.2025` pp.2, 11–12)**: Renamed from Grocery Credit and increased to `$155` per person (with optional receipt-based claim up to `$250`).
- **Idaho Child Tax Credit (`idstc.i40.2025` pp.9–10)**: `$205` per qualifying child age 16 or under.

## Open questions

- None for Tier 1 full-year resident computation; all parameters and formulas are directly verified in `idstc.f40.2025`, `idstc.i40.2025`, and `idstc.f39r.2025`.

# Schedule 1-A (Form 1040): Additional Deductions — TY2025

| | |
|---|---|
| Form | `sch1a` |
| Sources | `irs.f1040s1a.2025`, `irs.i1040gi.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Full Schedule 1-A computation for individuals. Part I (MAGI), Part II (No Tax on Tips up to $25,000 and phaseout), Part III (No Tax on Overtime up to $12,500 / $25,000 MFJ and phaseout), Part IV (No Tax on Car Loan Interest up to $10,000 and phaseout), Part V (Enhanced Deduction for Seniors up to $6,000 / $12,000 MFJ and 6% phaseout), Part VI (Total to Form 1040 line 13b). Both non-itemizers and itemizers are eligible. Unsupported for Phase 1: Form 2555, Form 4563, and Form 1041 estate/trust car loan interest. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` | Money | Adjusted Gross Income from Form 1040 line 11b | Form 1040 line 11b |
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | i1040gi (2025) p.13-16 |
| `us.taxpayer.ssn_valid_for_employment` | Boolean | True if taxpayer SSN is valid for employment issued by due date | i1040gi (2025) p.104 |
| `us.spouse.ssn_valid_for_employment` | Boolean | True if spouse SSN is valid for employment issued by due date | i1040gi (2025) p.104 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth | i1040gi (2025) p.110 |
| `us.spouse.dob` | Date | Spouse date of birth (if MFJ) | i1040gi (2025) p.110 |
| `us.w2.*.box7_qualified_tips` | Money | Social security tips from W-2 box 7 (in qualified occupation) | i1040gi (2025) p.103 |
| `us.f4137.line1_col_c_tips` | Money | Qualified tips reported on Form 4137 line 1 row A col (c) | i1040gi (2025) p.104 |
| `us.tips.trade_or_business` | Money | Qualified tips from 1099-NEC/MISC/K in course of trade/business | i1040gi (2025) p.104 |
| `us.tips.trade_or_business_net_income` | Money | Net profit of the trade or business in which tips were earned | i1040gi (2025) p.104-105 |
| `us.overtime.w2_box1_qualified` | Money | Qualified FLSA overtime compensation included in W-2 box 1 | i1040gi (2025) p.107-108 |
| `us.overtime.1099_qualified` | Money | Qualified overtime compensation in 1099-NEC box 1 / 1099-MISC box 3 | i1040gi (2025) p.108 |
| `us.car_loan.*.vin` | String | 17-character Vehicle Identification Number (APV) | i1040gi (2025) p.109-110 |
| `us.car_loan.*.personal_use_pct` | Rate | Percentage of vehicle use for personal purposes (> 50%) | i1040gi (2025) p.109-110 |
| `us.car_loan.*.interest_paid` | Money | Qualified passenger vehicle loan interest (QPVLI) paid in 2025 | i1040gi (2025) p.109-110 |
| `us.car_loan.*.interest_deducted_business` | Money | Amount of interest deducted on Schedule C, E, or F | i1040gi (2025) p.110 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch1a.l1` | Amount from Form 1040, line 11b | `us.f1040.l11b` | dollars | f1040s1a (2025) Line 1 |
| `us.sch1a.l2a` | Income from Puerto Rico excluded | $0 (Phase 1) | dollars | f1040s1a (2025) Line 2a |
| `us.sch1a.l2b` | Form 2555, line 45 | $0 (Phase 1) | dollars | f1040s1a (2025) Line 2b |
| `us.sch1a.l2c` | Form 2555, line 50 | $0 (Phase 1) | dollars | f1040s1a (2025) Line 2c |
| `us.sch1a.l2d` | Form 4563, line 15 | $0 (Phase 1) | dollars | f1040s1a (2025) Line 2d |
| `us.sch1a.l2e` | Add lines 2a, 2b, 2c, and 2d | `l2a` + `l2b` + `l2c` + `l2d` | dollars | f1040s1a (2025) Line 2e |
| `us.sch1a.l3` | MAGI amount | `l1` + `l2e` | dollars | f1040s1a (2025) Line 3 |
| `us.sch1a.l4a` | Qualified tips on Form W-2, box 7 | Σ `us.w2.*.box7_qualified_tips` (single employer) | dollars | i1040gi (2025) p.103-104, Line 4a |
| `us.sch1a.l4b` | Qualified tips on Form 4137 | `us.f4137.line1_col_c_tips` | dollars | i1040gi (2025) p.104, Line 4b |
| `us.sch1a.l4c` | Qualified tips employee total | If single employer: max(`l4a`, `l4b`); Else Qualified Tips WS | dollars | i1040gi (2025) p.104, Line 4c |
| `us.sch1a.l5` | Qualified tips from trade or business | min(`us.tips.trade_or_business`, max(0, `us.tips.trade_or_business_net_income`)) | dollars | i1040gi (2025) p.104-105, Line 5 |
| `us.sch1a.l6` | Add lines 4c and 5 | `l4c` + `l5` | dollars | f1040s1a (2025) Line 6 |
| `us.sch1a.l7` | Smaller of line 6 or $25,000 | min(`l6`, $25,000) | dollars | f1040s1a (2025) Line 7 |
| `us.sch1a.l8` | MAGI amount from line 3 | `us.sch1a.l3` | dollars | f1040s1a (2025) Line 8 |
| `us.sch1a.l9` | Tips phaseout threshold | If MFJ: $300,000; Else: $150,000 | dollars | f1040s1a (2025) Line 9 |
| `us.sch1a.l10` | Excess MAGI over threshold | max(0, `l8` - `l9`) | dollars | f1040s1a (2025) Line 10 |
| `us.sch1a.l11` | Divide line 10 by $1,000 (floor) | floor(`l10` / $1,000) | integer | f1040s1a (2025) Line 11 |
| `us.sch1a.l12` | Multiply line 11 by $100 | `l11` * $100 | dollars | f1040s1a (2025) Line 12 |
| `us.sch1a.l13` | Qualified tips deduction | If married and !MFJ, 0; Else max(0, `l7` - `l12`) | dollars | f1040s1a (2025) Line 13 |
| `us.sch1a.l14a`| Qualified overtime compensation W-2 | Σ `us.overtime.w2_box1_qualified` | dollars | i1040gi (2025) p.107-108, Line 14a |
| `us.sch1a.l14b`| Qualified overtime compensation 1099 | Σ `us.overtime.1099_qualified` | dollars | i1040gi (2025) p.108, Line 14b |
| `us.sch1a.l14c`| Add lines 14a and 14b | `l14a` + `l14b` | dollars | f1040s1a (2025) Line 14c |
| `us.sch1a.l15` | Smaller of line 14c or cap | min(`l14c`, If MFJ: $25,000; Else: $12,500) | dollars | f1040s1a (2025) Line 15 |
| `us.sch1a.l16` | MAGI amount from line 3 | `us.sch1a.l3` | dollars | f1040s1a (2025) Line 16 |
| `us.sch1a.l17` | Overtime phaseout threshold | If MFJ: $300,000; Else: $150,000 | dollars | f1040s1a (2025) Line 17 |
| `us.sch1a.l18` | Excess MAGI over threshold | max(0, `l16` - `l17`) | dollars | f1040s1a (2025) Line 18 |
| `us.sch1a.l19` | Divide line 18 by $1,000 (floor) | floor(`l18` / $1,000) | integer | f1040s1a (2025) Line 19 |
| `us.sch1a.l20` | Multiply line 19 by $100 | `l19` * $100 | dollars | f1040s1a (2025) Line 20 |
| `us.sch1a.l21` | Qualified overtime deduction | If married and !MFJ, 0; Else max(0, `l15` - `l20`) | dollars | f1040s1a (2025) Line 21 |
| `us.sch1a.l22a.iii`| Vehicle a: Schedule 1-A interest | max(0, `us.car_loan.0.interest_paid` - `us.car_loan.0.interest_deducted_business`) | dollars | f1040s1a (2025) Line 22a(iii) |
| `us.sch1a.l22b.iii`| Vehicle b: Schedule 1-A interest | max(0, `us.car_loan.1.interest_paid` - `us.car_loan.1.interest_deducted_business`) | dollars | f1040s1a (2025) Line 22b(iii) |
| `us.sch1a.l23` | Add lines 22a and 22b, col (iii) | `l22a.iii` + `l22b.iii` | dollars | f1040s1a (2025) Line 23 |
| `us.sch1a.l24` | Smaller of line 23 or $10,000 | min(`l23`, $10,000) | dollars | f1040s1a (2025) Line 24 |
| `us.sch1a.l25` | MAGI amount from line 3 | `us.sch1a.l3` | dollars | f1040s1a (2025) Line 25 |
| `us.sch1a.l26` | Car loan phaseout threshold | If MFJ: $200,000; Else: $100,000 | dollars | f1040s1a (2025) Line 26 |
| `us.sch1a.l27` | Excess MAGI over threshold | max(0, `l25` - `l26`) | dollars | f1040s1a (2025) Line 27 |
| `us.sch1a.l28` | Divide line 27 by $1,000 (ceiling) | ceil(`l27` / $1,000) | integer | f1040s1a (2025) Line 28 |
| `us.sch1a.l29` | Multiply line 28 by $200 | `l28` * $200 | dollars | f1040s1a (2025) Line 29 |
| `us.sch1a.l30` | Car loan interest deduction | max(0, `l24` - `l29`) | dollars | f1040s1a (2025) Line 30 |
| `us.sch1a.l31` | MAGI amount from line 3 | `us.sch1a.l3` | dollars | f1040s1a (2025) Line 31 |
| `us.sch1a.l32` | Senior phaseout threshold | If MFJ: $150,000; Else: $75,000 | dollars | f1040s1a (2025) Line 32 |
| `us.sch1a.l33` | Excess MAGI over threshold | max(0, `l31` - `l32`) | dollars | f1040s1a (2025) Line 33 |
| `us.sch1a.l34` | Multiply line 33 by 6% (0.06) | `l33` * 0.06 | dollars | f1040s1a (2025) Line 34 |
| `us.sch1a.l35` | Per-person senior deduction | max(0, $6,000 - `l34`) | dollars | f1040s1a (2025) Line 35 |
| `us.sch1a.l36a`| Taxpayer senior deduction | If born < 1961-01-02 and valid SSN: `l35`; Else $0 | dollars | f1040s1a (2025) Line 36a |
| `us.sch1a.l36b`| Spouse senior deduction | If MFJ, spouse born < 1961-01-02 and valid SSN: `l35`; Else $0 | dollars | f1040s1a (2025) Line 36b |
| `us.sch1a.l37` | Enhanced deduction for seniors total | If married and !MFJ, 0; Else `l36a` + `l36b` | dollars | f1040s1a (2025) Line 37 |
| `us.sch1a.l38` | Total additional deductions | `l13` + `l21` + `l30` + `l37` -> Form 1040 line 13b | dollars | f1040s1a (2025) Line 38 |

## Conditions and edge cases

### Joint Return Requirements for Married Taxpayers
- **No Tax on Tips (Part II)**: If married, the taxpayer **MUST file a joint return** with their spouse to claim the deduction (i1040gi (2025) p.101). Married Filing Separately is completely ineligible.
- **No Tax on Overtime (Part III)**: If married, the taxpayer **MUST file a joint return** to claim the deduction (i1040gi (2025) p.106).
- **Enhanced Senior Deduction (Part V)**: If married, the taxpayer **MUST file a joint return** to claim the deduction (i1040gi (2025) p.110).

### Valid SSN Requirement
- For Tips, Overtime, and Seniors deductions: The individual claiming the deduction (taxpayer and/or spouse) must have an SSN issued by the SSA that is valid for employment issued before the due date of the return (including extensions). An ITIN or non-work SSN does not qualify.

### Rounding Differences in Phaseout Calculations
- **Tips (Line 11)** and **Overtime (Line 19)**: Divide excess MAGI by $1,000 and **decrease** to the next lower whole number (`floor`). Multiply by $100.
- **Car Loan Interest (Line 28)**: Divide excess MAGI by $1,000 and **increase** to the next higher whole number (`ceil`). Multiply by $200.
- **Senior Deduction (Line 34)**: Exact continuous 6% multiplication (`excess * 0.06`).

### Parameters Needed
- `tips_deduction.max_amount` ($25,000)
- `tips_deduction.phaseout_single` ($150,000)
- `tips_deduction.phaseout_mfj` ($300,000)
- `overtime_deduction.max_single` ($12,500)
- `overtime_deduction.max_mfj` ($25,000)
- `overtime_deduction.phaseout_single` ($150,000)
- `overtime_deduction.phaseout_mfj` ($300,000)
- `car_loan_interest.max_amount` ($10,000)
- `car_loan_interest.phaseout_single` ($100,000)
- `car_loan_interest.phaseout_mfj` ($200,000)
- `senior_deduction.max_per_person` ($6,000)
- `senior_deduction.phaseout_rate` (0.06)
- `senior_deduction.phaseout_single` ($75,000)
- `senior_deduction.phaseout_mfj` ($150,000)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| i1040gi (2025) p.103, Tips Example 1 | Restaurant server, single employer, W-2 box 7 = $18,000, MAGI = $50,000 | Line 4a = $18,000; Line 4c = $18,000; Line 7 = $18,000; Line 13 = $18,000 |
| i1040gi (2025) p.104, Tips Example 2 | Guided tours sole proprietor, 1099-K tips substantiated by log = $7,000; net profit = $20,000 | Line 5 = $7,000; Line 7 = $7,000; Line 13 = $7,000 |
| i1040gi (2025) p.107, Overtime Example 1 | FLSA employee, regular pay $50,000, overtime pay $15,000 (time-and-a-half); MAGI = $65,000 | Line 14a = $15,000 / 3 = $5,000; Line 15 = $5,000; Line 21 = $5,000 |
| i1040gi (2025) p.107, Overtime Example 2 | FLSA employee paid double time ($20,000 overtime pay); 1.5x FLSA premium is $5,000 | Line 14a = $5,000; Line 15 = $5,000; Line 21 = $5,000 |
| i1040gi (2025) p.108, Overtime Example 5 | State employee compensatory time wages $4,500; 1/3 portion is $1,500 | Line 14a = $1,500; Line 15 = $1,500; Line 21 = $1,500 |
| i1040gi (2025) p.110, Senior deduction | Single taxpayer born Feb 14, 1960; MAGI = $70,000 | Line 33 = $0; Line 35 = $6,000; Line 36a = $6,000; Line 37 = $6,000 |
| i1040gi (2025) p.110, Senior phaseout | Single taxpayer born 1958; MAGI = $85,000 | Excess MAGI = $10,000; Line 34 = $10,000 * 0.06 = $600; Line 35 = $6,000 - $600 = $5,400 |
| i1040gi (2025) p.110, Senior deceased | Spouse born Feb 14, 1960; died Feb 13, 2025; MAGI = $100,000 | Considered age 65 at death; Line 36b = $6,000 |

## Changes from prior year

- **Entire form is brand new for TY2025**: Created pursuant to Public Law 119-21 (Reconciliation Act of 2025) to implement four new below-the-line deductions available to all taxpayers (itemizers and non-itemizers):
  1. No tax on qualified tips up to $25,000 (IRC § 67A).
  2. No tax on qualified overtime compensation up to $12,500 ($25,000 MFJ) (IRC § 67B).
  3. No tax on qualified passenger vehicle loan interest up to $10,000 (IRC § 163(h)(5)).
  4. Enhanced deduction for seniors up to $6,000 ($12,000 MFJ) (IRC § 151(d)(5)).
- Total from Schedule 1-A line 38 flows to Form 1040 line 13b.

## Open questions

### Independent verification corrections (2026-10-21)

- Qualified business tips are limited by net profit AFTER allocable above-the-line deductions, not just Schedule C profit (i1040gi pp.104-105). Multiple businesses apply this limit separately; multiple employers sum the larger reported/unreported tip amount for each employer.
- Verified floor division for tips/overtime and ceiling division for vehicle interest directly against Schedule 1-A lines 11,19,28. These phaseouts have statutory jumps; tests must not demand mathematical continuity at those jumps.
- Age at death matters for the enhanced senior deduction as well as the standard deduction (i1040gi p.110). MFJ eligibility includes an SSN check for each deduction recipient.
- Qualified-tip/FLSA/vehicle eligibility is an explicit interview confirmation, not inferred from arbitrary payment amounts. More than two vehicles and unresolved eligibility/reconciliation cases remain unsupported pending additional statement handling. Illustrative arithmetic cases in this spec are synthetic unless explicitly identified as a quoted IRS narrative.

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


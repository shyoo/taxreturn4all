# Standard Deduction — TY2025

| | |
|---|---|
| Form | `std-deduction` |
| Sources | `irs.i1040gi.2025`, `irs.p501.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Basic standard deduction for all 5 filing statuses, additional standard deduction for age 65+ and blindness, Standard Deduction Worksheet for Dependents (Form 1040 line 12e), and Married Filing Separately spouse-itemizes rule. Unsupported for Phase 1: Dual-status alien returns, election to increase standard deduction for net qualified disaster loss (Form 4684). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | i1040gi (2025) p.13-16 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth | i1040gi (2025) p.34 |
| `us.taxpayer.is_blind` | Boolean | Taxpayer legally blind on Dec 31, 2025 | i1040gi (2025) p.34 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Someone can claim taxpayer as a dependent | i1040gi (2025) p.34 |
| `us.spouse.dob` | Date | Spouse date of birth (if MFJ or MFS) | i1040gi (2025) p.34 |
| `us.spouse.is_blind` | Boolean | Spouse legally blind on Dec 31, 2025 | i1040gi (2025) p.34 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Someone can claim spouse as a dependent (MFJ) | i1040gi (2025) p.34 |
| `us.spouse.itemizes_separate` | Boolean | Spouse itemizes deductions on a separate return (MFS) | i1040gi (2025) p.34 |
| `us.spouse.mfs_no_income_not_dependent` | Boolean | MFS: Spouse had no gross income, not filing return, cannot be claimed as dependent by anyone | i1040gi (2025) p.35 |
| `us.f1040.l1z` | Money | Wages, salaries, tips, etc. | Form 1040 line 1z |
| `us.sch1.l3` | Money | Business income or loss | Schedule 1 line 3 |
| `us.sch1.l6` | Money | Farm income or loss | Schedule 1 line 6 |
| `us.sch1.l8r` | Money | Taxable scholarship and fellowship grants not on W-2 | Schedule 1 line 8r |
| `us.sch1.l8t` | Money | Pension/annuity from nonqualified deferred comp | Schedule 1 line 8t |
| `us.sch1.l8u` | Money | Wages earned while incarcerated | Schedule 1 line 8u |
| `us.sch1.l15` | Money | Deductible part of self-employment tax | Schedule 1 line 15 |

## Lines

Standard Deduction determination and worksheet lines:

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.std_ded.taxpayer_65_or_older` | Taxpayer age condition met | `us.taxpayer.dob < 1961-01-02` | none | i1040gi (2025) p.34 |
| `us.std_ded.taxpayer_blind` | Taxpayer blind condition met | `us.taxpayer.is_blind == true` | none | i1040gi (2025) p.34 |
| `us.std_ded.spouse_65_or_older` | Spouse age condition met | (`us.filing_status == mfj` or (`us.filing_status == mfs` and `us.spouse.mfs_no_income_not_dependent`)) and `us.spouse.dob < 1961-01-02` | none | i1040gi (2025) p.34-35 |
| `us.std_ded.spouse_blind` | Spouse blind condition met | (`us.filing_status == mfj` or (`us.filing_status == mfs` and `us.spouse.mfs_no_income_not_dependent`)) and `us.spouse.is_blind == true` | none | i1040gi (2025) p.34-35 |
| `us.std_ded.num_age_blind_conditions` | Count of age/blind conditions | Count of true values in above 4 condition flags (0..4) | none | i1040gi (2025) p.34-35 |
| `us.std_ded.basic_amount` | Basic standard deduction | Single: $15,750; MFJ/QSS: $31,500; HOH: $23,625; MFS: $15,750 | dollars | i1040gi (2025) p.34; Rev. Proc. 2024-40 § 3.15; P.L. 119-21 § 70101 |
| `us.std_ded.additional_per_condition` | Additional amount per condition | If Single or HOH: $2,000; If MFJ, MFS, or QSS: $1,600 | dollars | i1040gi (2025) p.35; Rev. Proc. 2024-40 § 3.15 |
| `us.std_ded.regular_amount` | Regular standard deduction | `basic_amount` + (`num_age_blind_conditions` * `additional_per_condition`) | dollars | i1040gi (2025) p.35 |
| `us.f1040.ws.std_ded_dep.l1` | Dependent WS: Age/blind count | `us.std_ded.num_age_blind_conditions` (0..4) | none | i1040gi (2025) p.35, WS line 1 |
| `us.f1040.ws.std_ded_dep.earned_income` | Dependent WS: Earned income | max(0, `l1z` + `sch1.l3` + `sch1.l6` + `sch1.l8r` + `sch1.l8t` + `sch1.l8u` - `sch1.l15`) | dollars | i1040gi (2025) p.35, WS footnote |
| `us.f1040.ws.std_ded_dep.l2` | Dependent WS: Earned income + $450 or $1,350 | If `earned_income > $900`, `earned_income + $450`; else $1,350 | dollars | i1040gi (2025) p.35, WS line 2 |
| `us.f1040.ws.std_ded_dep.l3` | Dependent WS: Basic amount for filing status | `us.std_ded.basic_amount` | dollars | i1040gi (2025) p.35, WS line 3 |
| `us.f1040.ws.std_ded_dep.l4a` | Dependent WS: Smaller of line 2 or line 3 | min(`ws.std_ded_dep.l2`, `ws.std_ded_dep.l3`) | dollars | i1040gi (2025) p.35, WS line 4a |
| `us.f1040.ws.std_ded_dep.l4b` | Dependent WS: Additional age/blind | `ws.std_ded_dep.l1` * `additional_per_condition` | dollars | i1040gi (2025) p.35, WS line 4b |
| `us.f1040.ws.std_ded_dep.l4c` | Dependent WS: Total standard deduction | `ws.std_ded_dep.l4a` + `ws.std_ded_dep.l4b` | dollars | i1040gi (2025) p.35, WS line 4c |
| `us.std_deduction.total` | Total allowable standard deduction | If MFS and `us.spouse.itemizes_separate`: $0; Else if (Taxpayer or Spouse claimed as dependent): `ws.std_ded_dep.l4c`; Else: `regular_amount` | dollars | i1040gi (2025) p.34-35 |

## Conditions and edge cases

### MFS Spouse-Itemizes Rule (IRC § 63(c)(6)(A))
- If a married taxpayer files separately (MFS) and the spouse itemizes deductions on Schedule A, the taxpayer's standard deduction is **$0**.
- The taxpayer must itemize deductions (even if deductions are less than the basic standard deduction) or claim $0.
- This rule applies even if the taxpayer is age 65 or older or blind (i1040gi (2025) p.34, Exception 2).

### Dual-Status Alien Rule (IRC § 63(c)(6)(B))
- If the taxpayer is a dual-status alien, the standard deduction is **$0**, even if age 65 or older or blind (i1040gi (2025) p.34, Exception 3).

### Age 65 Determination Rule
- A person is treated as reaching age 65 on the day **before** their 65th birthday (i1040gi (2025) p.33; p501 (2025) p.23).
- For TY2025, a taxpayer reaches age 65 if born before January 2, 1961. A taxpayer born on January 1, 1961 reaches age 65 on December 31, 2025 and is eligible for the higher deduction. A taxpayer born on January 2, 1961 does not reach age 65 until January 1, 2026 and is not eligible for TY2025.

### Blindness Determination Rule
- Taxpayer is blind if completely blind on December 31, 2025, or has a statement from an eye doctor certifying that central visual acuity cannot be corrected better than 20/200 in the better eye or visual field is no greater than 20 degrees.

### Dependent Filing Joint Return
- If married filing jointly and either spouse can be claimed as a dependent, the dependent worksheet applies.

### Parameters Needed
- `std_deduction.single` ($15,750)
- `std_deduction.mfj` ($31,500)
- `std_deduction.mfs` ($15,750)
- `std_deduction.hoh` ($23,625)
- `std_deduction.qss` ($31,500)
- `std_deduction.additional_age_blind_unmarried` ($2,000)
- `std_deduction.additional_age_blind_married` ($1,600)
- `std_deduction.dependent_min` ($1,350)
- `std_deduction.dependent_earned_increment` ($450)
- `std_deduction.dependent_earned_threshold` ($900)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic check 1 of p501 (2025) p.24 rules | Single dependent, age 18, not blind; earned income = $2,600, unearned income = $200 | Earned income ($2,600) + $450 = $3,050; Standard deduction = $3,050 |
| Synthetic check 2 of p501 (2025) p.24 rules | Single dependent, age 18, not blind; earned income = $0, unearned income = $1,500 | Earned income not > $900; Standard deduction = $1,350 |
| Synthetic check 3 of p501 (2025) p.24 rules | Single dependent, age 18, not blind; earned income = $15,400 | Earned income + $450 = $15,850; Capped at basic ($15,750); Standard deduction = $15,750 |
| Synthetic check 4 of p501 (2025) p.24 rules | Single dependent, age 66 (born 1959), not blind; earned income = $700 | Line 4a = $1,350; Line 4b = 1 * $2,000 = $2,000; Line 4c = $3,350 |
| i1040gi (2025) p.35, Chart | Single, born before Jan 2, 1961, not blind (1 box) | Standard deduction = $15,750 + $2,000 = $17,750 |
| i1040gi (2025) p.35, Chart | Single, born before Jan 2, 1961, blind (2 boxes) | Standard deduction = $15,750 + $4,000 = $19,750 |
| i1040gi (2025) p.35, Chart | MFJ, both born before Jan 2, 1961, neither blind (2 boxes) | Standard deduction = $31,500 + 2 * $1,600 = $34,700 |
| i1040gi (2025) p.35, Chart | MFJ, both born before Jan 2, 1961, both blind (4 boxes) | Standard deduction = $31,500 + 4 * $1,600 = $37,900 |
| i1040gi (2025) p.34, Exception 2 | MFS, spouse itemizes on separate return | Standard deduction = $0 |

## Changes from prior year

- **Basic standard deduction increased**:
  - Single / MFS: Increased from $14,600 (2024) to $15,750 (2025) (+ $1,150) (P.L. 119-21 § 70101; Rev. Proc. 2024-40 § 3.15).
  - MFJ / QSS: Increased from $29,200 (2024) to $31,500 (2025) (+ $2,300) (P.L. 119-21 § 70101; Rev. Proc. 2024-40 § 3.15).
  - HOH: Increased from $21,900 (2024) to $23,625 (2025) (+ $1,725) (P.L. 119-21 § 70101; Rev. Proc. 2024-40 § 3.15).
- **Additional standard deduction for 65+/blind increased**:
  - Unmarried (Single / HOH): Increased from $1,950 (2024) to $2,000 (2025) (Rev. Proc. 2024-40 § 3.15).
  - Married (MFJ / MFS / QSS): Increased from $1,550 (2024) to $1,600 (2025) (Rev. Proc. 2024-40 § 3.15).
- **Dependent standard deduction minimum increased**:
  - Minimum dependent deduction increased from $1,300 (2024) to $1,350 (2025); earned income increment remains $450; threshold is $900 ($1,350 - $450) (Rev. Proc. 2024-40 § 3.15).

## Open questions

### Independent verification corrections (2026-10-21)

- Corrected dependent earned income: combine business/farm losses with wages before flooring the TOTAL at zero. Do not floor each business/farm amount independently (i1040gi p.35 worksheet footnote; Pub 501 p.24 dependent Example 4).
- The first four alleged Pub 501 p.24 examples in the original draft were synthetic and did not match that page. The actual dependent examples are wages $150 -> $1,350; MFS wages $3,800 -> $4,250; blind single wages $2,900 -> $5,350; wages $7,000 less business loss $3,000 -> $4,450. Tests retain the synthetic checks and add all four actual examples.
- Corrected age determination to account for death before reaching 65, including the day-before-birthday rule (i1040gi p.33; Pub 501 p.23). Spouse boxes count only for MFJ or the qualifying no-income MFS spouse condition.
- Disaster-loss increased deductions and dual-status returns remain unsupported. The dependent increment threshold is derived from the parameter minimum minus the increment rather than an additional yearly literal.

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


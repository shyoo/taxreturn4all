# NY-3: New York State Refundable Credits Specification — TY2025

| | |
|---|---|
| Form Family | `it213`, `it214`, `it215`, `it216`, `it272` |
| Primary Sources | `nys.it201i.2025`, `nys.blank.it213.2025`, `nys.it213i.2025`, `nys.blank.it214.2025`, `nys.it214i.2025`, `nys.blank.it215.2025`, `nys.it215i.2025`, `nys.blank.it216.2025`, `nys.it216i.2025`, `nys.blank.it272.2025`, `nys.it272i.2025`, `nys.taxtables-it201.2025` |
| Author | Antigravity, 2026-11-14 |
| Verifier | Antigravity, 2026-11-14 (independent second-agent verification per docs/CONVENTIONS.md#form-specs) |
| Scope | TY2025 New York State resident refundable credits increment (NY-3) flowing into Form IT-201 Step 8 (Lines 63–70): Form IT-213 (Empire State Child Credit, Line 63), Form IT-216 (NYS & NYC Child and Dependent Care Credit, Line 64), Form IT-215 (NYS Earned Income Credit, Line 65, and NYC Earned Income Credit, Line 70), Form IT-214 (Real Property Tax Credit, Line 67), and Form IT-272 (College Tuition Credit, Line 68) for full-year New York State residents using the standard deduction. Explicitly unsupported / out-of-scope for NY-3: Noncustodial parent NYS EIC (Form IT-209, Line 66); Part-year NYS residents and nonresidents (Form IT-203, Form IT-203-ATT); NYC school tax credit (fixed amount Line 69 and rate reduction Line 69a, covered under NY-2); NYC income tax elimination credit (Form IT-270, Line 70a); Other refundable credits (Form IT-201-ATT Part 1 Section D, Line 71); Form IT-272 Part 4 itemized deduction election on Form IT-196 (scheduled for NY-4 itemized deductions increment). |

---

## 1. Executive Overview and Scope Architecture

The New York State personal income tax system provides five major refundable credits on Form IT-201 Lines 63–70:
1. **Form IT-213 (Empire State Child Credit)**: Flows to Form IT-201 Line 63. Under statutory changes for tax year 2025 (Tax Law § 606(c-1)), New York State **decoupled** from the federal child tax credit (`nys.it213i.2025 p. 1`). Instead of the prior 33% federal CTC piggyback, the credit is now directly computed as `$1,000` per qualifying child under age 4 on December 31, 2025, and `$330` per qualifying child at least age 4 but less than 17, subject to a statutory phaseout of `$16.50` per `$1,000` (`1.65%`) of federal adjusted gross income above `$110,000` (MFJ), `$75,000` (Single/HOH/QSS), or `$55,000` (MFS).
2. **Form IT-216 (Claim for Child and Dependent Care Credit)**: Flows to Form IT-201 Line 64. Implements Tax Law § 606(c). Available to taxpayers qualifying under IRC § 21 (whether claimed federally or not). Caps eligible expenses at `$3,000` (1 qualifying person), `$6,000` (2 persons), `$7,500` (3 persons), `$8,500` (4 persons), or `$9,000` (5+ persons). Combines federal rate (`35%` down to `20%` by FAGI) with New York State limitation percentage (`110%` down to `20%` by NYAGI). For NYC full-year residents with FAGI `≤ $30,000` and qualifying children under age 4, computes the refundable NYC child care credit (up to `75%` of NYS credit) via Worksheet 2, adding it directly to Form IT-201 Line 64.
3. **Form IT-215 (Claim for Earned Income Credit)**: Flows to Form IT-201 Line 65 for New York State EIC (`30%` of federal EIC under Tax Law § 606(d)) and Line 70 for New York City EIC (`10%` to `30%` of federal EIC by NYAGI under Tax Law § 1310(f)). Crucially, NYS EIC is reduced by the New York State household credit allowed on Form IT-201 Line 40 (specifically, the lesser of NYS tax before household credit on Worksheet B Line 5 or the household credit on Line 14 per `nys.it215i.2025 p. 1`). NYC EIC is computed via the progressive NYC EIC rate schedule (Worksheet C) and flows to Line 70.
4. **Form IT-214 (Claim for Real Property Tax Credit for Homeowners and Renters)**: Flows to Form IT-201 Line 67. Implements Tax Law § 606(e). Available to full-year NY residents with FAGI `≤ $18,000` who occupied their residence for `≥ 6` months, where real property market value `≤ $85,000` (homeowners) or average monthly adjusted rent `≤ $450` (renters). Credit is selected from Table A (`$150`–`$375` for seniors age 65+) or Table B (`$50`–`$75` for individuals under 65) when real property tax equivalent (Line 18) exceeds statutory threshold (Line 19).
5. **Form IT-272 (Claim for College Tuition Credit or Itemized Deduction)**: Flows to Form IT-201 Line 68. Implements Tax Law § 606(t). Available to full-year NY residents paying qualified undergraduate tuition for the taxpayer, spouse, or dependents. Maximum qualified tuition is `$10,000` per student. For tuition `< $5,000`, the credit is the lesser of tuition or `$200` (Part 2); for tuition `≥ $5,000`, the credit is `4%` of qualified tuition (Part 3, max `$400` per student).

---

## 2. Inputs and Facts

### 2.1 Shared Federal Return Computation Facts

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | Federal filing status: `single`, `mfj`, `mfs`, `hoh`, `qss` | `nys.it201i.2025 p. 4` |
| `us.f1040.l1z` | Money | Wages, salaries, tips, etc. | `nys.it201i.2025 p. 7` |
| `us.f1040.l1i` | Money | Nontaxable combat pay election | `nys.it215i.2025 p. 1` |
| `us.f1040.l2a` | Money | Tax-exempt interest income | `nys.it215i.2025 p. 1` |
| `us.f1040.l2b` | Money | Taxable interest income | `nys.it215i.2025 p. 1` |
| `us.f1040.l3b` | Money | Ordinary dividends | `nys.it215i.2025 p. 1` |
| `us.f1040.l7a` | Money | Capital gain net income | `nys.it215i.2025 p. 1` |
| `us.f1040.l11b` | Money | Federal adjusted gross income (FAGI) | `nys.it201i.2025 p. 7` |
| `us.f1040.l27a` | Money | Federal earned income credit claimed | `nys.it215i.2025 p. 1` |
| `us.eic.investment_income` | Money | Federal investment income (`l2a + l2b + l3b + max(0, l7a) + ...`) | `nys.it215i.2025 p. 1` |
| `us.f2441.qualifying_persons_count` | Integer | Number of qualifying persons for child/dependent care | `nys.it216i.2025 p. 1` |
| `us.f2441.expenses_paid` | Money | Total qualifying child and dependent care expenses paid (engine fact ID: `us.dcare.expenses_paid_2025` or `us.f2441.l3`/`l6`) | `nys.it216i.2025 p. 1` |
| `us.taxpayer.earned_income` | Money | Taxpayer earned income (wages + net self-employment earnings) | `nys.it216i.2025 p. 2` |
| `us.spouse.earned_income` | Money | Spouse earned income (for MFJ) | `nys.it216i.2025 p. 2` |

### 2.2 Form IT-201 Parent Return Computed Facts

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it201.l19` | Money | Federal adjusted gross income entered on Form IT-201 Line 19 | `nys.it201i.2025 p. 7` |
| `ny.it201.l33` | Money | New York adjusted gross income (NYAGI) | `nys.it201i.2025 p. 10` |
| `ny.it201.l34` | Money | New York deduction (standard deduction in NY-1/NY-3) | `nys.it201i.2025 p. 11` |
| `ny.it201.l36` | Money | New York dependent exemption amount (`$1,000` per Item H dependent) | `nys.it201i.2025 p. 11` |
| `ny.it201.l38` | Money | New York taxable income | `nys.it201i.2025 p. 11` |
| `ny.it201.l39` | Money | New York State tax on Line 38 (from Tax Table or Rate Schedule) | `nys.it201i.2025 p. 12` |
| `ny.it201.l40` | Money | New York State household credit (from Household Credit Table 1, 2, or 3) | `nys.it201i.2025 p. 12` |
| `ny.it201.l47a` | Money | New York City resident tax (from NYC Tax Table or Rate Schedule) | `nys.it201i.2025 p. 13` |
| `ny.it201.l48` | Money | New York City household credit (from NYC Household Credit Table 4, 5, or 6) | `nys.it201i.2025 p. 13` |
| `ny.nyc.full_year_resident` | Boolean | True if taxpayer was full-year New York City resident | `nys.it201i.2025 p. 5` |

### 2.3 Form IT-213 Input Facts (Empire State Child Credit)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it213.claim_credit` | Boolean | Taxpayer elects to claim Empire State Child Credit | `nys.it213i.2025 p. 1` |
| `ny.it213.child.N.name.first` | String | Qualifying child first name | `nys.blank.it213.2025 p. 1` |
| `ny.it213.child.N.name.mi` | String | Qualifying child middle initial | `nys.blank.it213.2025 p. 1` |
| `ny.it213.child.N.name.last` | String | Qualifying child last name | `nys.blank.it213.2025 p. 1` |
| `ny.it213.child.N.name.suffix` | String | Qualifying child suffix (Jr., III, etc.) | `nys.blank.it213.2025 p. 1` |
| `ny.it213.child.N.ssn` | String | Qualifying child SSN or ITIN | `nys.it213i.2025 p. 1` |
| `ny.it213.child.N.dob` | Date | Qualifying child date of birth | `nys.it213i.2025 p. 1` |
| `ny.it213.child.N.age_dec31` | Integer | Age of qualifying child on December 31, 2025 | `nys.it213i.2025 p. 1` |
| `ny.it213.part2.child.N.*` | Identity | Alias for qualifying child details entered in Part 2 of Form IT-213 (`name.*`, `ssn`, `dob`, `age_dec31`) | `nys.blank.it213.2025 p. 1, Part 2` |

### 2.4 Form IT-216 Input Facts (Child and Dependent Care Credit)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it216.claim_credit` | Boolean | Taxpayer elects to claim NYS/NYC child care credit | `nys.it216i.2025 p. 1` |
| `ny.it216.mfs_separate_head_of_household` | Boolean | MFS filer meets requirements to be treated as unmarried | `nys.it216i.2025 p. 1` |
| `ny.it216.provider.N.name` | String | Care provider name (person or organization) | `nys.blank.it216.2025 p. 1` |
| `ny.it216.provider.N.street` | String | Care provider street address | `nys.blank.it216.2025 p. 1` |
| `ny.it216.provider.N.city` | String | Care provider city | `nys.blank.it216.2025 p. 1` |
| `ny.it216.provider.N.state` | String | Care provider state | `nys.blank.it216.2025 p. 1` |
| `ny.it216.provider.N.zip` | String | Care provider ZIP code | `nys.blank.it216.2025 p. 1` |
| `ny.it216.provider.N.id_number` | String | Care provider SSN or EIN | `nys.blank.it216.2025 p. 1` |
| `ny.it216.provider.N.amount_paid` | Money | Amount paid to care provider | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.name.first` | String | Qualifying person first name | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.name.mi` | String | Qualifying person middle initial | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.name.last` | String | Qualifying person last name | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.name.suffix` | String | Qualifying person suffix | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.expenses_paid` | Money | Qualified expenses paid for this qualifying person | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.is_disabled` | Boolean | True if person was disabled / incapable of self-care | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.ssn` | String | Qualifying person SSN | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.dob` | Date | Qualifying person date of birth | `nys.blank.it216.2025 p. 1` |
| `ny.it216.person.N.under_4_dec31` | Boolean | True if qualifying child under age 4 on Dec 31, 2025 | `nys.it216i.2025 p. 1` |
| `ny.it216.has_employer_dependent_care_benefits` | Boolean | Received employer dependent care benefits (W-2 Box 10) | `nys.it216i.2025 p. 4` |
| `ny.it216.ws1.benefits_received` | Money | Total dependent care benefits received in 2025 (W-2 Box 10) | `nys.it216i.2025 p. 4` |
| `ny.it216.ws1.grace_period_carryover` | Money | 2024 benefits carried over and used during 2025 grace period | `nys.it216i.2025 p. 4` |
| `ny.it216.ws1.forfeited_or_carried_forward` | Money | Benefits forfeited or carried forward to 2026 | `nys.it216i.2025 p. 4` |
| `ny.it216.student_or_disabled_spouse_months` | Integer | Months spouse was full-time student or disabled | `nys.it216i.2025 p. 5` |
| `ny.it216.prior_year_expenses_paid_in_2025` | Money | Prior year (2024) expenses paid in 2025 (PYE) | `nys.it216i.2025 p. 5` |

### 2.5 Form IT-215 Input Facts (Earned Income Credit)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it215.claim_credit` | Boolean | Taxpayer elects to claim NYS/NYC EIC | `nys.it215i.2025 p. 1` |
| `ny.it215.claimed_federal_eic` | Boolean | Claimed federal EIC on Form 1040 Line 27a | `nys.it215i.2025 p. 1` |
| `ny.it215.mfs_qualifies_unmarried` | Boolean | MFS filer meets requirements to be treated as unmarried for EIC | `nys.it215i.2025 p. 1` |
| `ny.it215.child.N.name.*` | Identity | Name, suffix, relationship, SSN, DOB, months lived with taxpayer | `nys.blank.it215.2025 p. 1` |
| `ny.it215.child.N.full_time_student` | Boolean | Child was full-time student (checked on federal Sch EIC 4a) | `nys.blank.it215.2025 p. 1` |
| `ny.it215.child.N.person_with_disability` | Boolean | Child was person with disability (checked on federal Sch EIC 4b) | `nys.blank.it215.2025 p. 1` |
| `ny.it215.irs_computing_federal_eic` | Boolean | True if taxpayer asked IRS to calculate federal EIC | `nys.blank.it215.2025 p. 1` |
| `ny.it215.medicaid_waiver_payments_excluded` | Money | Medicaid waiver payments excluded on federal return | `nys.it215i.2025 p. 1` |
| `ny.it215.business_income_loss` | Money | Net business income/loss from federal EIC Worksheet B | `nys.it215i.2025 p. 1` |
| `ny.it215.business_ein` | String | EIN for primary business activity (or SSN) | `nys.it215i.2025 p. 1` |
| `ny.it215.wsb.resident_credit` | Money | Form IT-112-R Line 30 or IT-112-C Line 46 | `nys.it215i.2025 p. 2` |
| `ny.it215.wsb.accumulation_distribution_credit` | Money | Available accumulation distribution credit | `nys.it215i.2025 p. 2` |

### 2.6 Form IT-214 Input Facts (Real Property Tax Credit)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it214.claim_credit` | Boolean | Taxpayer elects to claim Real Property Tax Credit | `nys.it214i.2025 p. 1` |
| `ny.it214.residence_same_six_months` | Boolean | Occupied same NY residence for $\ge 6$ months in 2025 (Line 2) | `nys.it214i.2025 p. 1` |
| `ny.it214.property_value_over_85k` | Boolean | Owned real property with market value $> \$85,000$ (Line 3) | `nys.it214i.2025 p. 1` |
| `ny.it214.claimed_as_dependent` | Boolean | Can be claimed as dependent on another's return (Line 4) | `nys.it214i.2025 p. 1` |
| `ny.it214.exempt_public_housing` | Boolean | Residence completely exempt from property taxes (Line 5) | `nys.it214i.2025 p. 1` |
| `ny.it214.nursing_home` | Boolean | Lived in nursing home during 2025 (Line 6) | `nys.it214i.2025 p. 2` |
| `ny.it214.senior_65_or_older` | Boolean | Taxpayer, spouse (MFJ), or dependent was age 65+ on Jan 1, 2026 | `nys.it214i.2025 p. 2` |
| `ny.it214.occupancy_type` | Enum | `renter`, `homeowner`, `both` | `nys.it214i.2025 p. 2` |
| `ny.it214.total_rent_paid` | Money | Total rent paid during 2025 (Line 11) | `nys.it214i.2025 p. 2` |
| `ny.it214.rent_includes_utilities` | Enum | Utility/furnishing inclusion: `none` (100%), `heat_only` (85%), `heat_gas_electric` (80%), `heat_gas_electric_furnishings` (75%), `all_including_board` (50%) | `nys.blank.it214.2025 p. 2` |
| `ny.it214.months_rent_paid` | Integer | Number of months rent was paid in 2025 | `nys.blank.it214.2025 p. 2` |
| `ny.it214.real_property_taxes_paid` | Money | Real property taxes paid during 2025 less STAR credit (Line 15) | `nys.it214i.2025 p. 2` |
| `ny.it214.special_assessments` | Money | Special assessments paid during 2025 (Line 16) | `nys.it214i.2025 p. 2` |

### 2.7 Form IT-272 Input Facts (College Tuition Credit)

| Fact ID | Type | Meaning | Source |
|---|---|---|---|
| `ny.it272.claim_credit` | Boolean | Taxpayer elects to claim College Tuition Credit | `nys.it272i.2025 p. 1` |
| `ny.it272.claimed_as_dependent_on_ny` | Boolean | Taxpayer claimed as dependent on another NY return (Line 1) | `nys.it272i.2025 p. 1` |
| `ny.it272.full_year_resident` | Boolean | Taxpayer (and spouse if MFJ) NY resident all year (Line 2) | `nys.it272i.2025 p. 1` |
| `ny.it272.student.N.name.*` | Identity | Eligible student first, MI, last name, suffix, SSN, DOB | `nys.blank.it272.2025 p. 1` |
| `ny.it272.student.N.is_dependent` | Boolean | Student claimed as dependent on NYS return (Box D) | `nys.it272i.2025 p. 1` |
| `ny.it272.student.N.college_ein` | String | EIN of college or university attended (Box E) | `nys.it272i.2025 p. 1` |
| `ny.it272.student.N.college_name` | String | Name of college or university attended (Box F) | `nys.it272i.2025 p. 1` |
| `ny.it272.student.N.is_undergraduate` | Boolean | Expenses were for undergraduate enrollment/attendance (Box G) | `nys.it272i.2025 p. 2` |
| `ny.it272.student.N.tuition_expenses_paid` | Money | Gross qualified college tuition expenses paid | `nys.it272i.2025 p. 2` |
| `ny.it272.student.N.scholarships_grants` | Money | Scholarships, financial aid, or refunds received (Excelsior, etc.) | `nys.it272i.2025 p. 2` |
| `ny.it272.elect_itemized_deduction` | Boolean | Elects college tuition itemized deduction on IT-196 (Line 8) | `nys.it272i.2025 p. 2` |

---

## 3. Statutory Parameters and Rate Tables

### 3.1 Form IT-213 Parameters (Empire State Child Credit)

```toml
[empire_state_child_credit]
source = "nys.it213i.2025 p. 1; Tax Law § 606(c-1)"
credit_per_child_under_4 = "1000"
credit_per_child_age_4_to_16 = "330"
phaseout_rate = "0.0165"                  # $16.50 per $1,000 excess (1.65%)
fagi_rounding_divisor = "1000"

[empire_state_child_credit.thresholds]
mfj = "110000"
single = "75000"
hoh = "75000"
qss = "75000"
mfs = "55000"
```

### 3.2 Form IT-216 Parameters (Child and Dependent Care Credit)

```toml
[child_care_credit]
source = "nys.it216i.2025 pp. 1, 4, 5, 7; Tax Law § 606(c)"
max_expenses_1_person = "3000"
max_expenses_2_persons = "6000"
max_expenses_3_persons = "7500"
max_expenses_4_persons = "8500"
max_expenses_5_plus_persons = "9000"

deemed_earned_income_1_person_monthly = "250"
deemed_earned_income_2_plus_persons_monthly = "500"

employer_plan_max_exclusion_single_mfj_hoh = "5000"
employer_plan_max_exclusion_mfs = "2500"

nyc_fagi_eligibility_ceiling = "30000"
nyc_qualifying_child_max_age = "3"       # under age 4 on December 31
```

#### Table for Line 10: Federal Percentage by Federal AGI (`nys.it216i.2025 p. 5`)

| Federal AGI Over | But Not Over | Decimal Amount | Citation |
|---|---|---:|---|
| `$0` (or negative) | `$15,000` | `0.35` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$15,000` | `$17,000` | `0.34` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$17,000` | `$19,000` | `0.33` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$19,000` | `$21,000` | `0.32` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$21,000` | `$23,000` | `0.31` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$23,000` | `$25,000` | `0.30` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$25,000` | `$27,000` | `0.29` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$27,000` | `$29,000` | `0.28` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$29,000` | `$31,000` | `0.27` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$31,000` | `$33,000` | `0.26` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$33,000` | `$35,000` | `0.25` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$35,000` | `$37,000` | `0.24` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$37,000` | `$39,000` | `0.23` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$39,000` | `$41,000` | `0.22` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$41,000` | `$43,000` | `0.21` | `nys.it216i.2025 p. 5, Table for line 10` |
| `$43,000` | *No limit* | `0.20` | `nys.it216i.2025 p. 5, Table for line 10` |

#### New York State Child and Dependent Care Credit Limitation Table (`nys.it216i.2025 p. 7`)

| NYAGI Over | But Not Over | Line 13 Decimal | NYAGI Over | But Not Over | Line 13 Decimal |
|---|---|---:|---|---|---:|
| `$0` (or negative) | `$25,000` | `1.100` | `$37,000` | `$37,200` | `1.019` |
| `$25,000` | `$25,200` | `1.099` | `$37,200` | `$37,400` | `1.018` |
| `$25,200` | `$25,400` | `1.098` | `$37,400` | `$37,600` | `1.017` |
| `$25,400` | `$25,600` | `1.097` | `$37,600` | `$37,800` | `1.015` |
| `$25,600` | `$25,800` | `1.095` | `$37,800` | `$38,000` | `1.014` |
| `$25,800` | `$26,000` | `1.094` | `$38,000` | `$38,200` | `1.013` |
| `$26,000` | `$26,200` | `1.093` | `$38,200` | `$38,400` | `1.011` |
| `$26,200` | `$26,400` | `1.091` | `$38,400` | `$38,600` | `1.010` |
| `$26,400` | `$26,600` | `1.090` | `$38,600` | `$38,800` | `1.009` |
| `$26,600` | `$26,800` | `1.089` | `$38,800` | `$39,000` | `1.007` |
| `$26,800` | `$27,000` | `1.087` | `$39,000` | `$39,200` | `1.006` |
| `$27,000` | `$27,200` | `1.086` | `$39,200` | `$39,400` | `1.005` |
| `$27,200` | `$27,400` | `1.085` | `$39,400` | `$39,600` | `1.003` |
| `$27,400` | `$27,600` | `1.083` | `$39,600` | `$39,800` | `1.002` |
| `$27,600` | `$27,800` | `1.082` | `$39,800` | `$40,000` | `1.001` |
| `$27,800` | `$28,000` | `1.081` | `$40,000` | `$50,000` | `1.000` |
| `$28,000` | `$28,200` | `1.079` | `$50,000` | `$50,200` | `1.162` |
| `$28,200` | `$28,400` | `1.078` | `$50,200` | `$50,400` | `1.150` |
| `$28,400` | `$28,600` | `1.077` | `$50,400` | `$50,600` | `1.137` |
| `$28,600` | `$28,800` | `1.075` | `$50,600` | `$50,800` | `1.125` |
| `$28,800` | `$29,000` | `1.074` | `$50,800` | `$51,000` | `1.112` |
| `$29,000` | `$29,200` | `1.073` | `$51,000` | `$51,200` | `1.099` |
| `$29,200` | `$29,400` | `1.071` | `$51,200` | `$51,400` | `1.088` |
| `$29,400` | `$29,600` | `1.070` | `$51,400` | `$51,600` | `1.075` |
| `$29,600` | `$29,800` | `1.069` | `$51,600` | `$51,800` | `1.062` |
| `$29,800` | `$30,000` | `1.067` | `$51,800` | `$52,000` | `1.050` |
| `$30,000` | `$30,200` | `1.066` | `$52,000` | `$52,200` | `1.037` |
| `$30,200` | `$30,400` | `1.065` | `$52,200` | `$52,400` | `1.025` |
| `$30,400` | `$30,600` | `1.063` | `$52,400` | `$52,600` | `1.013` |
| `$30,600` | `$30,800` | `1.062` | `$52,600` | `$52,800` | `1.000` |
| `$30,800` | `$31,000` | `1.061` | `$52,800` | `$53,000` | `0.987` |
| `$31,000` | `$31,200` | `1.059` | `$53,000` | `$53,200` | `0.975` |
| `$31,200` | `$31,400` | `1.058` | `$53,200` | `$53,400` | `0.963` |
| `$31,400` | `$31,600` | `1.057` | `$53,400` | `$53,600` | `0.950` |
| `$31,600` | `$31,800` | `1.055` | `$53,600` | `$53,800` | `0.938` |
| `$31,800` | `$32,000` | `1.054` | `$53,800` | `$54,000` | `0.925` |
| `$32,000` | `$32,200` | `1.053` | `$54,000` | `$54,200` | `0.912` |
| `$32,200` | `$32,400` | `1.051` | `$54,200` | `$54,400` | `0.901` |
| `$32,400` | `$32,600` | `1.050` | `$54,400` | `$54,600` | `0.888` |
| `$32,600` | `$32,800` | `1.049` | `$54,600` | `$54,800` | `0.875` |
| `$32,800` | `$33,000` | `1.047` | `$54,800` | `$55,000` | `0.863` |
| `$33,000` | `$33,200` | `1.046` | `$55,000` | `$55,200` | `0.927` |
| `$33,200` | `$33,400` | `1.045` | `$55,200` | `$55,400` | `0.913` |
| `$33,400` | `$33,600` | `1.043` | `$55,400` | `$55,600` | `0.900` |
| `$33,600` | `$33,800` | `1.042` | `$55,600` | `$55,800` | `0.886` |
| `$33,800` | `$34,000` | `1.041` | `$55,800` | `$56,000` | `0.872` |
| `$34,000` | `$34,200` | `1.039` | `$56,000` | `$56,200` | `0.859` |
| `$34,200` | `$34,400` | `1.038` | `$56,200` | `$56,400` | `0.845` |
| `$34,400` | `$34,600` | `1.037` | `$56,400` | `$56,600` | `0.831` |
| `$34,600` | `$34,800` | `1.035` | `$56,600` | `$56,800` | `0.819` |
| `$34,800` | `$35,000` | `1.034` | `$56,800` | `$57,000` | `0.805` |
| `$35,000` | `$35,200` | `1.033` | `$57,000` | `$57,200` | `0.791` |
| `$35,200` | `$35,400` | `1.031` | `$57,200` | `$57,400` | `0.778` |
| `$35,400` | `$35,600` | `1.030` | `$57,400` | `$57,600` | `0.764` |
| `$35,600` | `$35,800` | `1.029` | `$57,600` | `$57,800` | `0.750` |
| `$35,800` | `$36,000` | `1.027` | `$57,800` | `$58,000` | `0.737` |
| `$36,000` | `$36,200` | `1.026` | `$58,000` | `$58,200` | `0.723` |
| `$36,200` | `$36,400` | `1.025` | `$58,200` | `$58,400` | `0.709` |
| `$36,400` | `$36,600` | `1.023` | `$58,400` | `$58,600` | `0.696` |
| `$36,600` | `$36,800` | `1.022` | `$58,600` | `$58,800` | `0.682` |
| `$36,800` | `$37,000` | `1.021` | `$58,800` | `$59,000` | `0.668` |
| `$59,000` | `$59,200` | `0.656` | `$62,000` | `$62,200` | `0.824` |
| `$59,200` | `$59,400` | `0.642` | `$62,200` | `$62,400` | `0.799` |
| `$59,400` | `$59,600` | `0.628` | `$62,400` | `$62,600` | `0.773` |
| `$59,600` | `$59,800` | `0.615` | `$62,600` | `$62,800` | `0.750` |
| `$59,800` | `$60,000` | `0.601` | `$62,800` | `$63,000` | `0.724` |
| `$60,000` | `$60,200` | `1.070` | `$63,000` | `$63,200` | `0.699` |
| `$60,200` | `$60,400` | `1.047` | `$63,200` | `$63,400` | `0.676` |
| `$60,400` | `$60,600` | `1.022` | `$63,400` | `$63,600` | `0.650` |
| `$60,600` | `$60,800` | `0.996` | `$63,600` | `$63,800` | `0.625` |
| `$60,800` | `$61,000` | `0.973` | `$63,800` | `$64,000` | `0.601` |
| `$61,000` | `$61,200` | `0.947` | `$64,000` | `$64,200` | `0.576` |
| `$61,200` | `$61,400` | `0.922` | `$64,200` | `$64,400` | `0.550` |
| `$61,400` | `$61,600` | `0.899` | `$64,400` | `$64,600` | `0.527` |
| `$61,600` | `$61,800` | `0.873` | `$64,600` | `$64,800` | `0.502` |
| `$61,800` | `$62,000` | `0.848` | `$64,800` | `$65,000` | `0.476` |
| `$65,000` | `$150,000` | `0.600` | `$150,000` | *No limit* | `0.200` |

#### New York City Child and Dependent Care Credit Limitation Table (`nys.it216i.2025 p. 7`)

| Federal AGI Over | But Not Over | Worksheet 2 Line 6 Decimal | Citation |
|---|---|---:|---|
| `$0` (or negative) | `$25,000` | `0.750` | `nys.it216i.2025 p. 7` |
| `$25,000` | `$25,200` | `0.735` | `nys.it216i.2025 p. 7` |
| `$25,200` | `$25,400` | `0.705` | `nys.it216i.2025 p. 7` |
| `$25,400` | `$25,600` | `0.675` | `nys.it216i.2025 p. 7` |
| `$25,600` | `$25,800` | `0.645` | `nys.it216i.2025 p. 7` |
| `$25,800` | `$26,000` | `0.615` | `nys.it216i.2025 p. 7` |
| `$26,000` | `$26,200` | `0.585` | `nys.it216i.2025 p. 7` |
| `$26,200` | `$26,400` | `0.555` | `nys.it216i.2025 p. 7` |
| `$26,400` | `$26,600` | `0.525` | `nys.it216i.2025 p. 7` |
| `$26,600` | `$26,800` | `0.495` | `nys.it216i.2025 p. 7` |
| `$26,800` | `$27,000` | `0.465` | `nys.it216i.2025 p. 7` |
| `$27,000` | `$27,200` | `0.435` | `nys.it216i.2025 p. 7` |
| `$27,200` | `$27,400` | `0.405` | `nys.it216i.2025 p. 7` |
| `$27,400` | `$27,600` | `0.375` | `nys.it216i.2025 p. 7` |
| `$27,600` | `$27,800` | `0.345` | `nys.it216i.2025 p. 7` |
| `$27,800` | `$28,000` | `0.315` | `nys.it216i.2025 p. 7` |
| `$28,000` | `$28,200` | `0.285` | `nys.it216i.2025 p. 7` |
| `$28,200` | `$28,400` | `0.255` | `nys.it216i.2025 p. 7` |
| `$28,400` | `$28,600` | `0.225` | `nys.it216i.2025 p. 7` |
| `$28,600` | `$28,800` | `0.195` | `nys.it216i.2025 p. 7` |
| `$28,800` | `$29,000` | `0.165` | `nys.it216i.2025 p. 7` |
| `$29,000` | `$29,200` | `0.135` | `nys.it216i.2025 p. 7` |
| `$29,200` | `$29,400` | `0.105` | `nys.it216i.2025 p. 7` |
| `$29,400` | `$29,600` | `0.075` | `nys.it216i.2025 p. 7` |
| `$29,600` | `$29,800` | `0.045` | `nys.it216i.2025 p. 7` |
| `$29,800` | `$30,000` | `0.015` | `nys.it216i.2025 p. 7` |
| `$30,000` | *No limit* | `0.000` | `nys.it216i.2025 p. 7` |

### 3.3 Form IT-215 Parameters (Earned Income Credit)

```toml
[earned_income_credit]
source = "nys.it215i.2025 pp. 1–3; Tax Law §§ 606(d), 1310(f)"
max_investment_income = "11950"
nys_eic_rate = "0.30"
nyc_eic_slope = "0.00002"
```

#### New York City EIC Rate Table (`nys.it215i.2025 p. 3`)

| NYAGI Equal To Or Over | But Under | NYC Rate Worksheet Line 2 Amount | NYC Rate Worksheet Line 5 Amount | NYC Rate Worksheet Line 6 Amount (Rate) | Citation |
|---|---|---:|---:|---:|---|
| `$0` | `$5,000` | *Skip lines 2–5* | *Skip lines 2–5* | `0.30` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$5,000` | `$7,500` | `$4,999` | `0.30` | `0.30 - (NYAGI - 4,999) * 0.00002` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$7,500` | `$15,000` | *Skip lines 2–5* | *Skip lines 2–5* | `0.25` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$15,000` | `$17,500` | `$14,999` | `0.25` | `0.25 - (NYAGI - 14,999) * 0.00002` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$17,500` | `$20,000` | *Skip lines 2–5* | *Skip lines 2–5* | `0.20` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$20,000` | `$22,500` | `$19,999` | `0.20` | `0.20 - (NYAGI - 19,999) * 0.00002` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$22,500` | `$40,000` | *Skip lines 2–5* | *Skip lines 2–5* | `0.15` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$40,000` | `$42,500` | `$39,999` | `0.15` | `0.15 - (NYAGI - 39,999) * 0.00002` | `nys.it215i.2025 p. 3, NYC EIC rate table` |
| `$42,500` | *No limit* | *Skip lines 2–5* | *Skip lines 2–5* | `0.10` | `nys.it215i.2025 p. 3, NYC EIC rate table` |

### 3.4 Form IT-214 Parameters (Real Property Tax Credit)

```toml
[real_property_tax_credit]
source = "nys.it214i.2025 pp. 1–3; Tax Law § 606(e)"
max_fagi = "18000"
max_market_value = "85000"
max_monthly_adjusted_rent = "450"
min_occupancy_months = "6"
rent_to_tax_percentage = "0.25"
```

#### Table 1: Real Property Tax Rate by Federal AGI (`nys.blank.it214.2025 p. 3`)

| Federal AGI (Line 8) Over | But Not Over | Rate (Line 9) | Citation |
|---|---|---:|---|
| `$0` | `$3,000` | `0.035` | `nys.blank.it214.2025 p. 3, Table 1` |
| `$3,000` | `$5,000` | `0.040` | `nys.blank.it214.2025 p. 3, Table 1` |
| `$5,000` | `$7,000` | `0.045` | `nys.blank.it214.2025 p. 3, Table 1` |
| `$7,000` | `$9,000` | `0.050` | `nys.blank.it214.2025 p. 3, Table 1` |
| `$9,000` | `$11,000` | `0.055` | `nys.blank.it214.2025 p. 3, Table 1` |
| `$11,000` | `$14,000` | `0.060` | `nys.blank.it214.2025 p. 3, Table 1` |
| `$14,000` | `$18,000` | `0.065` | `nys.blank.it214.2025 p. 3, Table 1` |

#### Table A: Taxpayers Age 65 or Older (`nys.blank.it214.2025 p. 3`)

| Federal AGI (Line 8) Over | But Not Over | Credit Amount (Line 20) | Citation |
|---|---|---:|---|
| `$0` | `$3,000` | `$375` | `nys.blank.it214.2025 p. 3, Table A` |
| `$3,000` | `$5,000` | `$330` | `nys.blank.it214.2025 p. 3, Table A` |
| `$5,000` | `$7,000` | `$300` | `nys.blank.it214.2025 p. 3, Table A` |
| `$7,000` | `$9,000` | `$260` | `nys.blank.it214.2025 p. 3, Table A` |
| `$9,000` | `$11,000` | `$230` | `nys.blank.it214.2025 p. 3, Table A` |
| `$11,000` | `$14,000` | `$200` | `nys.blank.it214.2025 p. 3, Table A` |
| `$14,000` | `$18,000` | `$150` | `nys.blank.it214.2025 p. 3, Table A` |

#### Table B: Taxpayers Under Age 65 (`nys.blank.it214.2025 p. 3`)

| Federal AGI (Line 8) Over | But Not Over | Credit Amount (Line 20) | Citation |
|---|---|---:|---|
| `$0` | `$5,000` | `$75` | `nys.blank.it214.2025 p. 3, Table B` |
| `$5,000` | `$9,000` | `$70` | `nys.blank.it214.2025 p. 3, Table B` |
| `$9,000` | `$14,000` | `$60` | `nys.blank.it214.2025 p. 3, Table B` |
| `$14,000` | `$18,000` | `$50` | `nys.blank.it214.2025 p. 3, Table B` |

### 3.5 Form IT-272 Parameters (College Tuition Credit)

```toml
[college_tuition_credit]
source = "nys.it272i.2025 pp. 1–2; Tax Law § 606(t)"
max_tuition_per_student = "10000"
part2_low_tuition_threshold = "5000"
part2_fixed_credit_limit = "200"
part3_credit_rate = "0.04"               # 4% of qualified expenses
max_credit_per_student = "400"           # 4% of $10,000
```

---

## 4. Form Line-by-Line Rules

### 4.1 Form IT-213: Claim for Empire State Child Credit

| Fact ID | Label / Line | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it213.part2.child.N.*` | Part 2: Qualifying child details | Report First, MI, Last, Suffix, SSN/ITIN, DOB (`mmddyyyy`) for each child on Lines 1 and 3 | text | `nys.blank.it213.2025 p. 1, Part 2`; `nys.it213i.2025 p. 1` |
| `ny.it213.l1` | Line 1: Qualifying children under age 4 | Count of qualifying children with `age_dec31 < 4` | integer | `nys.blank.it213.2025 p. 1, Line 1`; `nys.it213i.2025 p. 1` |
| `ny.it213.l2` | Line 2: Multiply line 1 by 1,000 | `ny.it213.l1 * $1,000` | dollars | `nys.blank.it213.2025 p. 1, Line 2`; `nys.it213i.2025 p. 1` |
| `ny.it213.l3` | Line 3: Qualifying children at least 4 but under 17 | Count of qualifying children with `4 <= age_dec31 < 17` | integer | `nys.blank.it213.2025 p. 1, Line 3`; `nys.it213i.2025 p. 1` |
| `ny.it213.l4` | Line 4: Multiply line 3 by 330 | `ny.it213.l3 * $330` | dollars | `nys.blank.it213.2025 p. 1, Line 4`; `nys.it213i.2025 p. 1` |
| `ny.it213.l5` | Line 5: Add lines 2 and 4 | `ny.it213.l2 + ny.it213.l4` | dollars | `nys.blank.it213.2025 p. 1, Line 5`; `nys.it213i.2025 p. 1` |
| `ny.it213.l6` | Line 6: Federal AGI rounded down to nearest $1,000 | If `ny.it201.l19 <= 0`, then `$0`; else `floor(ny.it201.l19 / 1,000) * 1,000` | dollars | `nys.blank.it213.2025 p. 1, Line 6`; `nys.it213i.2025 p. 1` |
| `ny.it213.l7` | Line 7: Excess of line 6 over filing status threshold | Threshold $T = \$110,000$ (MFJ), $\$75,000$ (Single/HOH/QSS), $\$55,000$ (MFS). If `ny.it213.l6 <= T`, enter `0`; else `ny.it213.l6 - T` | dollars | `nys.blank.it213.2025 p. 1, Line 7`; `nys.it213i.2025 p. 1` |
| `ny.it213.l8` | Line 8: Multiply line 7 by 1.65% | `round_dollars(ny.it213.l7 * 0.0165)` | dollars | `nys.blank.it213.2025 p. 1, Line 8`; `nys.it213i.2025 p. 1` |
| `ny.it213.l9` | Line 9: Empire State child credit | `max(0, ny.it213.l5 - ny.it213.l8)`. If `ny.it213.l9 <= 0`, no credit allowed. Flows to `ny.it201.l63`. | dollars | `nys.blank.it213.2025 p. 1, Line 9`; `nys.it213i.2025 p. 1`; `nys.it201i.2025 p. 19` |

### 4.2 Form IT-216: Claim for Child and Dependent Care Credit

| Fact ID | Label / Line | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it216.l1` | Line 1: MFS qualifying unmarried check | Checked Yes only if MFS and checked Box A on federal Form 2441 | boolean | `nys.blank.it216.2025 p. 1, Line 1`; `nys.it216i.2025 p. 3` |
| `ny.it216.l2` | Line 2: Care providers | Name, address, SSN/EIN, amount paid for up to 2 providers | text / dollars | `nys.blank.it216.2025 p. 1, Line 2`; `nys.it216i.2025 p. 3` |
| `ny.it216.l3` | Line 3: Total number of qualifying persons | Count of qualifying persons (youngest to oldest) | integer | `nys.blank.it216.2025 p. 1, Line 3`; `nys.it216i.2025 p. 3` |
| `ny.it216.l3a` | Line 3a: Total qualified expenses paid | Sum of Column C qualified expenses across all qualifying persons | dollars | `nys.blank.it216.2025 p. 1, Line 3a`; `nys.it216i.2025 p. 3` |
| `ny.it216.l3b` | Line 3b: Worksheet 1 Line 16 amount | From Worksheet 1 Line 16 if employer dependent care benefits received | dollars | `nys.blank.it216.2025 p. 1, Line 3b`; `nys.it216i.2025 p. 4` |
| `ny.it216.l4` | Line 4: Exemption for all persons | Checked Yes if taxpayer claims an exemption for all persons on Line 3 | boolean | `nys.blank.it216.2025 p. 1, Line 4`; `nys.it216i.2025 p. 3` |
| `ny.it216.l5` | Line 5: Smallest expense limit | Smallest of: `Line 3a`, `Line 3b` (if applicable), and statutory cap (`$3,000` if 1 person, `$6,000` if 2, `$7,500` if 3, `$8,500` if 4, `$9,000` if 5+) | dollars | `nys.blank.it216.2025 p. 1, Line 5`; `nys.it216i.2025 p. 3` |
| `ny.it216.l6` | Line 6: Taxpayer earned income | Taxpayer earned income (wages + self-employment) | dollars | `nys.blank.it216.2025 p. 1, Line 6`; `nys.it216i.2025 pp. 3, 5` |
| `ny.it216.l7` | Line 7: Spouse earned income / Line 6 | If MFJ, spouse earned income (including student/disabled deemed earnings of `$250`/mo or `$500`/mo); all others enter Line 6 | dollars | `nys.blank.it216.2025 p. 1, Line 7`; `nys.it216i.2025 pp. 3, 5` |
| `ny.it216.l8` | Line 8: Smallest of Line 5, 6, or 7 | `min(Line 5, min(Line 6, Line 7))`; if `Line 8 <= 0`, no credit allowed | dollars | `nys.blank.it216.2025 p. 1, Line 8`; `nys.it216i.2025 p. 3` |
| `ny.it216.l9` | Line 9: Federal AGI | Amount from Form IT-201 Line 19 | dollars | `nys.blank.it216.2025 p. 1, Line 9`; `nys.it216i.2025 p. 5` |
| `ny.it216.l10` | Line 10: Decimal amount from Table for line 10 | Lookup from Table for line 10 (`0.35` down to `0.20` based on Line 9 FAGI) | decimal (2 dp) | `nys.blank.it216.2025 p. 1, Line 10`; `nys.it216i.2025 p. 5` |
| `ny.it216.l11` | Line 11: Multiply line 8 by line 10 | `round_dollars(ny.it216.l8 * ny.it216.l10)` plus any allowable PYE prior year expenses | dollars | `nys.blank.it216.2025 p. 1, Line 11`; `nys.it216i.2025 p. 5` |
| `ny.it216.l12` | Line 12: Amount from line 11 | From Line 11 | dollars | `nys.blank.it216.2025 p. 2, Line 12`; `nys.it216i.2025 p. 5` |
| `ny.it216.l13` | Line 13: NYAGI limitation decimal | Lookup decimal from New York State child and dependent care credit limitation table based on Form IT-201 Line 33 NYAGI | decimal (3 dp) | `nys.blank.it216.2025 p. 2, Line 13`; `nys.it216i.2025 pp. 5, 7` |
| `ny.it216.l14` | Line 14: New York State child care credit | `round_dollars(ny.it216.l12 * ny.it216.l13)`. If not claiming NYC credit, flows to `ny.it201.l64`. | dollars | `nys.blank.it216.2025 p. 2, Line 14`; `nys.it216i.2025 p. 5` |
| `ny.it216.l23` | Line 23: Expenses paid for children under age 4 | Portion of Line 3a expenses paid for qualifying children with `age_dec31 < 4` | dollars | `nys.blank.it216.2025 p. 2, Line 23`; `nys.it216i.2025 p. 5` |
| `ny.it216.ws2.l1` | Worksheet 2 Line 1 | Form IT-216 Line 14 | dollars | `nys.it216i.2025 p. 6, Worksheet 2` |
| `ny.it216.ws2.l2` | Worksheet 2 Line 2 | Form IT-216 Line 23 | dollars | `nys.it216i.2025 p. 6, Worksheet 2` |
| `ny.it216.ws2.l3` | Worksheet 2 Line 3 | Form IT-216 Line 3a | dollars | `nys.it216i.2025 p. 6, Worksheet 2` |
| `ny.it216.ws2.l4` | Worksheet 2 Line 4: Under-4 expense ratio | `min(1.0000, round_4dp(Line 2 / Line 3))` | decimal (4 dp) | `nys.it216i.2025 p. 6, Worksheet 2` |
| `ny.it216.ws2.l5` | Worksheet 2 Line 5 | `round_dollars(Line 1 * Line 4)` | dollars | `nys.it216i.2025 p. 6, Worksheet 2` |
| `ny.it216.ws2.l6` | Worksheet 2 Line 6: NYC limitation decimal | Lookup from NYC limitation table based on Line 9 FAGI (`0.750` down to `0.000`) | decimal (3 dp) | `nys.it216i.2025 pp. 6, 7` |
| `ny.it216.ws2.l7` | Worksheet 2 Line 7: NYC credit | `round_dollars(Line 5 * Line 6)` | dollars | `nys.it216i.2025 p. 6, Worksheet 2` |
| `ny.it216.l24` | Line 24: NYC refundable child care credit | Full-year NYC residents enter Worksheet 2 Line 7 | dollars | `nys.blank.it216.2025 p. 2, Line 24`; `nys.it216i.2025 p. 6` |
| `ny.it216.l25` | Line 25: Total NYS and NYC child care credit | `ny.it216.l14 + ny.it216.l24`. Flows to `ny.it201.l64`. | dollars | `nys.blank.it216.2025 p. 2, Line 25`; `nys.it216i.2025 p. 5`; `nys.it201i.2025 p. 19` |

### 4.3 Form IT-215: Claim for Earned Income Credit

| Fact ID | Label / Line | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it215.l1` | Line 1: Claimed federal EIC | Must be Yes. If No, stop; no credit allowed. | boolean | `nys.blank.it215.2025 p. 1, Line 1`; `nys.it215i.2025 p. 1` |
| `ny.it215.l2` | Line 2: Investment income check | Is investment income $> \$11,950$? If Yes, stop; no credit allowed. | boolean | `nys.blank.it215.2025 p. 1, Line 2`; `nys.it215i.2025 p. 1` |
| `ny.it215.l3` | Line 3: MFS considered unmarried check | Marked Yes if MFS and meets IRC § 32(d) requirements to be considered unmarried | boolean | `nys.blank.it215.2025 p. 1, Line 3`; `nys.it215i.2025 p. 1` |
| `ny.it215.l4` | Line 4: Qualifying children claimed | Yes/No; lists up to 3 children (First, MI, Last, Suffix, Relationship, SSN, DOB, months lived, student, disability) | text | `nys.blank.it215.2025 p. 1, Line 4`; `nys.it215i.2025 p. 1` |
| `ny.it215.l5` | Line 5: IRS figuring credit check | Yes/No (taxpayer computes credit: No) | boolean | `nys.blank.it215.2025 p. 1, Line 5`; `nys.it215i.2025 p. 1` |
| `ny.it215.wsa.l1` | Worksheet A Line 1 | Federal Form 1040 Line 1z | dollars | `nys.it215i.2025 p. 1, Worksheet A` |
| `ny.it215.wsa.l2` | Worksheet A Line 2 | Nontaxable combat pay from Form 1040 Line 1i | dollars | `nys.it215i.2025 p. 1, Worksheet A` |
| `ny.it215.wsa.l3` | Worksheet A Line 3 | `wsa.l1 + wsa.l2` (enters on Line 6) | dollars | `nys.it215i.2025 p. 1, Worksheet A` |
| `ny.it215.l6` | Line 6: Wages, salaries, tips | From Worksheet A Line 3 | dollars | `nys.blank.it215.2025 p. 1, Line 6`; `nys.it215i.2025 p. 1` |
| `ny.it215.l7` | Line 7: Earned income adjustments | Medicaid waiver payments excluded on federal return | dollars | `nys.blank.it215.2025 p. 1, Line 7`; `nys.it215i.2025 p. 1` |
| `ny.it215.l8` | Line 8: Business income or loss | From federal Form 1040 instructions EIC Worksheet B (lines 1e + 2c + 3); EIN | dollars | `nys.blank.it215.2025 p. 1, Line 8`; `nys.it215i.2025 p. 1` |
| `ny.it215.l9` | Line 9: Federal AGI | Amount from Form IT-201 Line 19 | dollars | `nys.blank.it215.2025 p. 1, Line 9`; `nys.it215i.2025 p. 1` |
| `ny.it215.l10` | Line 10: Federal EIC claimed | Federal Form 1040 Line 27a | dollars | `nys.blank.it215.2025 p. 1, Line 10`; `nys.it215i.2025 p. 1` |
| `ny.it215.l11` | Line 11: NYS EIC rate | Preprinted `30% (.30)` | decimal | `nys.blank.it215.2025 p. 1, Line 11`; `nys.it215i.2025 p. 1` |
| `ny.it215.l12` | Line 12: Tentative NYS EIC | `round_dollars(ny.it215.l10 * 0.30)` | dollars | `nys.blank.it215.2025 p. 1, Line 12`; `nys.it215i.2025 p. 1` |
| `ny.it215.wsb.l1` | Worksheet B Line 1: NYS tax | From Form IT-201 Line 39 | dollars | `nys.blank.it215.2025 p. 2, Worksheet B` |
| `ny.it215.wsb.l2` | Worksheet B Line 2: Resident credit | Form IT-112-R Line 30 or IT-112-C Line 46 | dollars | `nys.blank.it215.2025 p. 2, Worksheet B` |
| `ny.it215.wsb.l3` | Worksheet B Line 3: Accumulation distribution credit | Available accumulation distribution credit | dollars | `nys.blank.it215.2025 p. 2, Worksheet B` |
| `ny.it215.wsb.l4` | Worksheet B Line 4 | `wsb.l2 + wsb.l3` | dollars | `nys.blank.it215.2025 p. 2, Worksheet B` |
| `ny.it215.wsb.l5` | Worksheet B Line 5 | `max(0, wsb.l1 - wsb.l4)`. Enters on Line 13. | dollars | `nys.blank.it215.2025 p. 2, Worksheet B` |
| `ny.it215.l13` | Line 13: Worksheet B Line 5 amount | Amount from Worksheet B Line 5 | dollars | `nys.blank.it215.2025 p. 1, Line 13`; `nys.it215i.2025 p. 1` |
| `ny.it215.l14` | Line 14: NYS household credit | Amount from Form IT-201 Line 40 | dollars | `nys.blank.it215.2025 p. 1, Line 14`; `nys.it215i.2025 p. 1` |
| `ny.it215.l15` | Line 15: Household credit reduction | `min(ny.it215.l13, ny.it215.l14)` | dollars | `nys.blank.it215.2025 p. 1, Line 15`; `nys.it215i.2025 p. 1` |
| `ny.it215.l16` | Line 16: Allowable NYS EIC | `max(0, ny.it215.l12 - ny.it215.l15)`. Full-year residents enter on `ny.it201.l65`. | dollars | `nys.blank.it215.2025 p. 1, Line 16`; `nys.it215i.2025 p. 1`; `nys.it201i.2025 p. 19` |
| `ny.it215.nyc_rate_ws.l1` | NYC Rate Worksheet Line 1 | Form IT-201 Line 33 (NYAGI) | dollars | `nys.it215i.2025 p. 2, NYC EIC rate worksheet` |
| `ny.it215.nyc_rate_ws.l2` | NYC Rate Worksheet Line 2 | Subtrahend from NYC EIC Rate Table for NYAGI bracket (`$4,999`, `$14,999`, `$19,999`, or `$39,999`) | dollars | `nys.it215i.2025 p. 2, NYC EIC rate worksheet` |
| `ny.it215.nyc_rate_ws.l3` | NYC Rate Worksheet Line 3 | `nyc_rate_ws.l1 - nyc_rate_ws.l2` | dollars | `nys.it215i.2025 p. 2, NYC EIC rate worksheet` |
| `ny.it215.nyc_rate_ws.l4` | NYC Rate Worksheet Line 4 | `round_4dp(nyc_rate_ws.l3 * 0.00002)` | decimal (4 dp) | `nys.it215i.2025 p. 2, NYC EIC rate worksheet` |
| `ny.it215.nyc_rate_ws.l5` | NYC Rate Worksheet Line 5 | Base decimal from NYC EIC Rate Table (`0.30`, `0.25`, `0.20`, or `0.15`) | decimal (2 dp) | `nys.it215i.2025 p. 2, NYC EIC rate worksheet` |
| `ny.it215.nyc_rate_ws.l6` | NYC Rate Worksheet Line 6: NYC EIC rate | If fixed bracket, decimal from table (`0.30`, `0.25`, `0.20`, `0.15`, or `0.10`); if transition bracket, `nyc_rate_ws.l5 - nyc_rate_ws.l4` | decimal (4 dp) | `nys.it215i.2025 p. 2, NYC EIC rate worksheet` |
| `ny.it215.wsc.l1` | Worksheet C Line 1 | Form IT-215 Line 10 (federal EIC) | dollars | `nys.it215i.2025 p. 3, Worksheet C` |
| `ny.it215.wsc.l2` | Worksheet C Line 2 | Decimal from NYC Rate Worksheet Line 6 | decimal (4 dp) | `nys.it215i.2025 p. 3, Worksheet C` |
| `ny.it215.wsc.l3` | Worksheet C Line 3: Allowable NYC EIC | `round_dollars(wsc.l1 * wsc.l2)`. Enters on Form IT-215 Line 27 and `ny.it201.l70`. | dollars | `nys.it215i.2025 p. 3, Worksheet C`; `nys.it201i.2025 p. 21` |
| `ny.it215.l27` | Line 27: NYC earned income credit | From Worksheet C Line 3 (or Line 4 if MFS). Enters on `ny.it201.l70`. | dollars | `nys.blank.it215.2025 p. 2, Line 27`; `nys.it215i.2025 p. 3` |

### 4.4 Form IT-214: Claim for Real Property Tax Credit

| Fact ID | Label / Line | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it214.l1` | Line 1: Full-year NY resident | Must be Yes. If No, stop; no credit. | boolean | `nys.blank.it214.2025 p. 1, Line 1`; `nys.it214i.2025 p. 1` |
| `ny.it214.l2` | Line 2: Same residence $\ge 6$ months | Must be Yes. If No, stop; no credit. | boolean | `nys.blank.it214.2025 p. 1, Line 2`; `nys.it214i.2025 p. 1` |
| `ny.it214.l3` | Line 3: Real property value $> \$85,000$ | Must be No. If Yes, stop; no credit. | boolean | `nys.blank.it214.2025 p. 1, Line 3`; `nys.it214i.2025 p. 1` |
| `ny.it214.l4` | Line 4: Claimed as dependent on federal return | Must be No. If Yes, stop; no credit. | boolean | `nys.blank.it214.2025 p. 1, Line 4`; `nys.it214i.2025 p. 1` |
| `ny.it214.l5` | Line 5: Public / tax-exempt housing | Must be No. If Yes, stop; no credit. | boolean | `nys.blank.it214.2025 p. 1, Line 5`; `nys.it214i.2025 p. 1` |
| `ny.it214.l6` | Line 6: Nursing home | Yes/No. If Yes, requires explanation statement showing rent $\le \$450$/mo and FAGI $\le \$18k$. | boolean | `nys.blank.it214.2025 p. 1, Line 6`; `nys.it214i.2025 p. 2` |
| `ny.it214.l7` | Line 7: Age 65 or older indicator | Name, SSN, DOB if taxpayer, spouse (MFJ), or dependent was age 65+ on Jan 1, 2026 | text | `nys.blank.it214.2025 p. 1, Line 7`; `nys.it214i.2025 p. 2` |
| `ny.it214.l8` | Line 8: Federal AGI | Amount from Form IT-201 Line 19 (cannot be $< 0$). If $> \$18,000$, stop; no credit. | dollars | `nys.blank.it214.2025 p. 1, Line 8`; `nys.it214i.2025 p. 2` |
| `ny.it214.l9` | Line 9: Rate from Table 1 | Rate based on Line 8 FAGI from Table 1 (`0.035` to `0.065`) | decimal (3 dp) | `nys.blank.it214.2025 p. 1, Line 9; p. 3, Table 1` |
| `ny.it214.l10` | Line 10: Multiply line 8 by line 9 | `round_dollars(ny.it214.l8 * ny.it214.l9)` | dollars | `nys.blank.it214.2025 p. 1, Line 10`; `nys.it214i.2025 p. 2` |
| `ny.it214.l11` | Line 11: Rent paid (renters) | Total rent paid during 2025 (excluding subsidies) | dollars | `nys.blank.it214.2025 p. 2, Line 11`; `nys.it214i.2025 p. 2` |
| `ny.it214.l12` | Line 12: Adjusted rent (renters) | Percentage of Line 11: `100%` (none), `85%` (heat or heat/gas), `80%` (heat/gas/electric), `75%` (heat/gas/electric/furnishings), `50%` (all including board) | dollars | `nys.blank.it214.2025 p. 2, Line 12`; `nys.it214i.2025 p. 2` |
| `ny.it214.l13` | Line 13: Average monthly adjusted rent | `round_dollars(ny.it214.l12 / ny.it214.months_rent_paid)`. If $> \$450$, stop; no credit. | dollars | `nys.blank.it214.2025 p. 2, Line 13`; `nys.it214i.2025 p. 2` |
| `ny.it214.l14` | Line 14: 25% of adjusted rent | `round_dollars(ny.it214.l12 * 0.25)` | dollars | `nys.blank.it214.2025 p. 2, Line 14`; `nys.it214i.2025 p. 2` |
| `ny.it214.l15` | Line 15: Real property taxes paid (homeowners) | Real property taxes paid on residence + up to 1 acre during 2025 minus STAR credit | dollars | `nys.blank.it214.2025 p. 2, Line 15`; `nys.it214i.2025 p. 2` |
| `ny.it214.l16` | Line 16: Special assessments (homeowners) | Special assessments paid during 2025 (no penalty/interest) | dollars | `nys.blank.it214.2025 p. 2, Line 16`; `nys.it214i.2025 p. 2` |
| `ny.it214.l17` | Line 17: Total homeowner taxes | `ny.it214.l15 + ny.it214.l16` | dollars | `nys.blank.it214.2025 p. 2, Line 17`; `nys.it214i.2025 p. 2` |
| `ny.it214.l18` | Line 18: Real property tax equivalent | Renters: Line 14. Homeowners: Line 17. Combination: Line 14 + Line 17. Must be $> 0$. | dollars | `nys.blank.it214.2025 p. 2, Line 18`; `nys.it214i.2025 p. 2` |
| `ny.it214.l19` | Line 19: Amount from line 10 | Value of Line 10. If `Line 19 >= Line 18`, stop; no credit allowed. | dollars | `nys.blank.it214.2025 p. 2, Line 19`; `nys.it214i.2025 p. 2` |
| `ny.it214.l20` | Line 20: Real property tax credit | Lookup from Table A (if Line 7 entry) or Table B (if no Line 7 entry) based on Line 8 FAGI. Flows to `ny.it201.l67`. | dollars | `nys.blank.it214.2025 p. 2, Line 20; p. 3, Tables A & B`; `nys.it201i.2025 p. 19` |

### 4.5 Form IT-272: Claim for College Tuition Credit or Itemized Deduction

| Fact ID | Label / Line | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it272.l1` | Line 1: Claimed as dependent on another NY return | Must be No. If Yes, stop; no credit or deduction. | boolean | `nys.blank.it272.2025 p. 1, Line 1`; `nys.it272i.2025 p. 1` |
| `ny.it272.l2` | Line 2: Full-year NY resident | Must be Yes. If No, stop; no credit (credit is full-year resident only). | boolean | `nys.blank.it272.2025 p. 1, Line 2`; `nys.it272i.2025 p. 1` |
| `ny.it272.part1.student.N.*` | Part 1: Eligible student details | Boxes A–F: Student name, SSN, DOB, dependent check, college EIN, college name | text | `nys.blank.it272.2025 p. 1, Part 1`; `nys.it272i.2025 pp. 1–2` |
| `ny.it272.part1.student.N.box_g` | Box G: Undergraduate tuition check | Must be Yes. If No, expenses do not qualify. | boolean | `nys.blank.it272.2025 p. 1, Box G`; `nys.it272i.2025 p. 2` |
| `ny.it272.part1.student.N.line_h` | Line H: Qualified college tuition expenses paid | Net undergraduate tuition expenses paid in 2025 for student (`gross tuition - scholarships/grants/refunds`) | dollars | `nys.blank.it272.2025 p. 1, Line H`; `nys.it272i.2025 p. 2` |
| `ny.it272.part1.student.N.line_i` | Line I: Capped student tuition | `min(ny.it272.part1.student.N.line_h, $10,000)` | dollars | `nys.blank.it272.2025 p. 1, Line I`; `nys.it272i.2025 p. 2` |
| `ny.it272.l3` | Line 3: Total qualified college tuition expenses | Sum of Line I amounts for all eligible students | dollars | `nys.blank.it272.2025 p. 1, Line 3`; `nys.it272i.2025 p. 2` |
| `ny.it272.l4` | Line 4: Credit limitation | Preprinted `$200` (used when Line 3 $< \$5,000$) | dollars | `nys.blank.it272.2025 p. 2, Line 4`; `nys.it272i.2025 p. 2` |
| `ny.it272.l5` | Line 5: Part 2 college tuition credit | `min(ny.it272.l3, $200)`. If Line 3 $< \$5,000$ and standard deduction taken, flows to `ny.it201.l68`. | dollars | `nys.blank.it272.2025 p. 2, Line 5`; `nys.it272i.2025 p. 2` |
| `ny.it272.l6` | Line 6: Amount from line 3 | Value of Line 3 (used when Line 3 $\ge \$5,000$) | dollars | `nys.blank.it272.2025 p. 2, Line 6`; `nys.it272i.2025 p. 2` |
| `ny.it272.l7` | Line 7: Part 3 college tuition credit | `round_dollars(ny.it272.l6 * 0.04)`. If Line 3 $\ge \$5,000$ and standard deduction taken, flows to `ny.it201.l68`. | dollars | `nys.blank.it272.2025 p. 2, Line 7`; `nys.it272i.2025 p. 2` |
| `ny.it272.l8` | Line 8: Part 4 itemized deduction election | Checkbox to elect itemized deduction on Form IT-196 (out of scope for NY-3 standard deduction filers) | boolean | `nys.blank.it272.2025 p. 2, Line 8`; `nys.it272i.2025 pp. 2–5` |

---

## 5. Integration with Form IT-201 Parent Return

The five credits specify values for Form IT-201 Step 8 (Lines 63–70), replacing the NY-1 `Unsupported` boundary for these lines:

```mermaid
flowchart TD
    IT213["Form IT-213 Line 9<br/>Empire State Child Credit"] -->|Line 63| L63["ny.it201.l63"]
    IT216["Form IT-216 Line 14 / 25<br/>NYS & NYC Child Care Credit"] -->|Line 64| L64["ny.it201.l64"]
    IT215_NYS["Form IT-215 Line 16<br/>NYS Earned Income Credit"] -->|Line 65| L65["ny.it201.l65"]
    IT214["Form IT-214 Line 20<br/>Real Property Tax Credit"] -->|Line 67| L67["ny.it201.l67"]
    IT272["Form IT-272 Line 5 / 7<br/>College Tuition Credit"] -->|Line 68| L68["ny.it201.l68"]
    IT215_NYC["Form IT-215 Line 27<br/>NYC Earned Income Credit"] -->|Line 70| L70["ny.it201.l70"]

    L63 --> L76["ny.it201.l76<br/>Total Payments & Credits"]
    L64 --> L76
    L65 --> L76
    L67 --> L76
    L68 --> L76
    L70 --> L76

    W2["ny.it201.l72<br/>NYS Tax Withheld"] --> L76
    NYC_W2["ny.it201.l73<br/>NYC Tax Withheld"] --> L76

    L76 --> RefundCheck{"Line 76 > Line 62?"}
    RefundCheck -->|Yes| L77["ny.it201.l77<br/>Amount Overpaid (Refund)"]
    RefundCheck -->|No| L80["ny.it201.l80<br/>Amount You Owe"]
```

### 5.1 Form IT-201 Step 8 Summary Formulas

| IT-201 Line | Description | Formula / Rule | Citation |
|---|---|---|---|
| `ny.it201.l63` | Empire State child credit | Form IT-213 Line 9 | `nys.it201i.2025 p. 19, Line 63` |
| `ny.it201.l64` | NYS and NYC child and dependent care credit | Form IT-216 Line 14 (if outside NYC) or Form IT-216 Line 25 (if NYC resident with under-4 credit) | `nys.it201i.2025 p. 19, Line 64` |
| `ny.it201.l65` | NYS earned income credit | Form IT-215 Line 16 | `nys.it201i.2025 p. 19, Line 65` |
| `ny.it201.l67` | Real property tax credit | Form IT-214 Line 20 | `nys.it201i.2025 p. 19, Line 67` |
| `ny.it201.l68` | College tuition credit | Form IT-272 Line 5 (if Line 3 $< \$5,000$) or Line 7 (if Line 3 $\ge \$5,000$) | `nys.it201i.2025 p. 20, Line 68` |
| `ny.it201.l70` | NYC earned income credit | Form IT-215 Line 27 (from Worksheet C Line 3) | `nys.it201i.2025 p. 21, Line 70` |
| `ny.it201.l76` | Total payments | Sum of Lines 63 through 75 (withholding, estimated payments, and refundable credits) | `nys.it201i.2025 p. 22, Line 76` |
| `ny.it201.l77` | Amount overpaid | If `ny.it201.l76 > ny.it201.l62`, `ny.it201.l76 - ny.it201.l62`; else `$0` | `nys.it201i.2025 p. 22, Line 77` |
| `ny.it201.l78` | Amount available for refund | `ny.it201.l77 - ny.it201.l79` (estimated tax applied) | `nys.it201i.2025 p. 22, Line 78` |
| `ny.it201.l80` | Amount you owe | If `ny.it201.l62 > ny.it201.l76`, `ny.it201.l62 - ny.it201.l76`; else `$0` | `nys.it201i.2025 p. 23, Line 80` |

---

## 6. Scope Boundaries and Validation Diagnostics

The following conditions remain unsupported in NY-3 and emit explicit diagnostics:
1. `ny.it215.noncustodial_eic`: Claiming Form IT-209 (Noncustodial Parent NYS EIC) on Line 66 emits `Unsupported("Noncustodial parent NYS EIC (Form IT-209) is not supported")`.
2. `ny.it272.itemized_deduction`: Electing the college tuition itemized deduction on Form IT-196 (Form IT-272 Line 8) emits `Unsupported("Form IT-196 itemized deductions are scheduled for the NY-4 increment")`.
3. `ny.it214.property_value_exceeded`: Owning real property with current market value $> \$85,000$ disqualifies the filer under `nys.it214i.2025 p. 1`.
4. `ny.it214.rent_exceeded`: Average monthly adjusted rent $> \$450$ disqualifies the filer under `nys.it214i.2025 p. 1`.
5. `ny.it214.fagi_exceeded`: Federal AGI $> \$18,000$ disqualifies the filer under `nys.it214i.2025 p. 1`.
6. `ny.it215.investment_income_exceeded`: Investment income $> \$11,950$ disqualifies the filer from NYS and NYC EIC under `nys.it215i.2025 p. 1`.
7. `ny.it216.nyc_fagi_exceeded`: FAGI $> \$30,000$ disqualifies the filer from the NYC Child and Dependent Care Credit under `nys.it216i.2025 p. 1`.

---

## 7. Verification Log

- **Date:** 2026-11-14
- **Verifier:** Antigravity (independent second agent per `docs/CONVENTIONS.md#form-specs` two-person rule)
- **Primary Sources Checked (in `research/cache/`):**
  - `nys.blank.it213.2025.pdf` & `nys.it213i.2025.pdf` (Form IT-213)
  - `nys.blank.it216.2025.pdf` & `nys.it216i.2025.pdf` (Form IT-216)
  - `nys.blank.it215.2025.pdf` & `nys.it215i.2025.pdf` (Form IT-215)
  - `nys.blank.it214.2025.pdf` & `nys.it214i.2025.pdf` (Form IT-214)
  - `nys.blank.it272.2025.pdf` & `nys.it272i.2025.pdf` (Form IT-272)
  - `nys.blank.it201.2025.pdf`, `nys.it201i.2025.pdf` & `nys.taxtables-it201.2025.htm` (Form IT-201 Step 8)

### Verification Summary:
1. **Form IT-213 (Empire State Child Credit):**
   - Verified 2025 statutory decoupling from federal CTC (Tax Law § 606(c-1); `nys.it213i.2025 p. 1`).
   - Verified credit amounts: `$1,000` for each child under 4, `$330` for each child ages 4–16.
   - Verified phaseout formula: `$16.50` per `$1,000` (`1.65%`) above filing status thresholds (`$110,000` MFJ; `$75,000` Single/HOH/QSS; `$55,000` MFS).
   - Verified line instructions: Line 6 rounds FAGI down to nearest `$1,000`; Line 9 flows to Form IT-201 Line 63.
2. **Form IT-216 (Child and Dependent Care Credit):**
   - Verified expense caps: `$3,000` (1 person), `$6,000` (2 persons), `$7,500` (3 persons), `$8,500` (4 persons), `$9,000` (5+ persons) per `nys.it216i.2025 p. 4`.
   - Verified Table for Line 10 (15 brackets from `0.35` down to `0.20` for FAGI $> \$43,000$, `nys.it216i.2025 p. 5`).
   - Verified New York State Limitation Table (`nys.it216i.2025 p. 7`): all 154 tiers parsed from cached PDF and compared programmatically with 0 mismatches.
   - Verified New York City Limitation Table (`nys.it216i.2025 p. 7`): all 27 tiers parsed from cached PDF and compared programmatically with 0 mismatches.
   - Verified Worksheet 1 (dependent care benefits, max exclusion `$5,000` MFJ/Single/HOH, `$2,500` MFS).
   - Verified Worksheet 2 (NYC under-4 credit ratio and credit calculation, Lines 1–13).
   - Verified Line 14 flows to Form IT-201 Line 64 (outside NYC) or Line 25 flows to Line 64 (NYC resident).
3. **Form IT-215 (Earned Income Credit):**
   - Verified investment income limit: `$11,950` (`nys.it215i.2025 p. 1`).
   - Verified NYS EIC rate: `30%` (`0.30`) of federal EIC on Line 10.
   - Verified Worksheet B and household credit reduction on Lines 13–16: `Line 16 = max(0, Line 12 - min(Worksheet B Line 5, Line 14 household credit))`.
   - Verified NYC EIC Rate Table and NYC Rate Worksheet (`nys.it215i.2025 pp. 2–3`): slope `0.00002`, fixed brackets at `0.30`, `0.25`, `0.20`, `0.15`, and `0.10`, transition brackets using subtrahends `$4,999`, `$14,999`, `$19,999`, `$39,999`.
   - Verified Worksheet C Lines 1–3 and Form IT-215 Line 27 flowing to Form IT-201 Line 70.
4. **Form IT-214 (Real Property Tax Credit):**
   - Verified eligibility ceilings: FAGI $\le \$18,000$, property value $\le \$85,000$, monthly adjusted rent $\le \$450$, occupancy $\ge 6$ months.
   - Verified Line 12 utility factors: `100%` (none), `85%` (heat or heat/gas), `80%` (heat/gas/electric), `75%` (heat/gas/electric/furnishings), `50%` (all including board).
   - Verified Line 14 rent-to-tax factor: `25%` (`0.25`).
   - Verified Table 1 (7 tiers, rates `0.035` to `0.065`).
   - Verified Table A (7 tiers, `$150` to `$375` for age 65+).
   - Verified Table B (4 tiers, `$50` to `$75` for under 65).
   - Verified threshold condition: Line 18 must exceed Line 19 for credit to be allowed.
   - Verified Line 20 flows to Form IT-201 Line 67.
5. **Form IT-272 (College Tuition Credit):**
   - Verified per-student tuition cap: `$10,000`.
   - Verified Part 2 low tuition threshold: $< \$5,000$ yields lesser of tuition or `$200`.
   - Verified Part 3 credit calculation: $\ge \$5,000$ yields `4%` (`0.04`) of Line 6.
   - Verified maximum credit per student: `$400`.
   - Verified Part 4 itemized deduction election remains out-of-scope for standard deduction filers.
   - Verified credit flows to Form IT-201 Line 68.
6. **Integration with Form IT-201:**
   - Verified Step 8 line assignments: Line 63 (IT-213), Line 64 (IT-216), Line 65 (IT-215 NYS), Line 67 (IT-214), Line 68 (IT-272), Line 70 (IT-215 NYC), Line 76 (payments total), Line 77 (overpayment), Line 80 (amount owed).
   - Verified fact ID conventions and engine node alignment with `crates/t4a-ny-2025/src/rules.rs` and `research/specs/2025/ny/it201.md`.


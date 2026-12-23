# Filing Status and Dependents Determination — TY2025

| | |
|---|---|
| Form | `filing-status-dependents` |
| Sources | `irs.p501.2025`, `irs.i1040gi.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-21 — core arithmetic and transfers checked; exceptions below remain unsupported |
| Scope | Supported: Determination of all 5 filing statuses (Single, MFJ, MFS, HOH, QSS), including "considered unmarried" rules for HOH. Determination of Qualifying Child (QC) and Qualifying Relative (QR) dependents under IRC §§ 151, 152 and Pub 501. Tiebreaker rules for competing claims. Unsupported for Phase 1: Multiple Support Agreements (Form 2120), kidnapped children special rules, non-resident alien spouses without §6013(g)/(h) election. |

## Inputs

Facts the interview must ask the taxpayer to determine filing status and dependency.

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.taxpayer.marital_status_dec31` | Enum | Marital status on Dec 31, 2025: `never_married`, `married`, `divorced`, `legally_separated`, `widowed` | p501 (2025) p.5-6 |
| `us.taxpayer.spouse_date_of_death` | Date | Date of spouse's death (if widowed) | p501 (2025) p.6, 10-11 |
| `us.taxpayer.remarried_before_end_of_year` | Boolean | True if taxpayer remarried in 2025 after spouse died | p501 (2025) p.6, 11 |
| `us.taxpayer.paid_home_keeping_costs_pct` | Rate | Percentage of costs paid to maintain main household (> 50%) | p501 (2025) p.8-9 |
| `us.taxpayer.spouse_lived_in_home_last_6_months` | Boolean | True if spouse lived in home at any time between July 1 and Dec 31, 2025 | p501 (2025) p.9-10 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | True if someone else can claim taxpayer as a dependent | p501 (2025) p.11 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | True if someone else can claim spouse as a dependent | p501 (2025) p.11 |
| `us.person.*.name` | String | Person's legal name | p501 (2025) p.11 |
| `us.person.*.ssn` | String | Person's SSN, ITIN, or ATIN | p501 (2025) p.23 |
| `us.person.*.ssn_valid_for_employment` | Boolean | True if SSN is issued by SSA and valid for work | i1040gi (2025) p.17-18; p501 (2025) p.23 |
| `us.person.*.dob` | Date | Person's date of birth | p501 (2025) p.12 |
| `us.person.*.relationship` | Enum | Relationship: `son`, `daughter`, `stepchild`, `foster_child`, `brother`, `sister`, `half_sibling`, `step_sibling`, `grandchild`, `niece`, `nephew`, `parent`, `grandparent`, `aunt`, `uncle`, `in_law`, `other_member_of_household`, `unrelated` | p501 (2025) p.12, 19 |
| `us.person.*.months_lived_with_taxpayer` | Integer | Number of months person lived with taxpayer in 2025 (0 to 12) | p501 (2025) p.13, 19 |
| `us.person.*.temporary_absence_reason` | Enum | Temporary absence reason: `none`, `education`, `illness`, `business`, `vacation`, `military` | p501 (2025) p.13 |
| `us.person.*.is_full_time_student` | Boolean | Full-time student during some part of each of any 5 calendar months in 2025 | p501 (2025) p.12 |
| `us.person.*.is_permanently_totally_disabled` | Boolean | Permanently and totally disabled at any time in 2025 | p501 (2025) p.12-13 |
| `us.person.*.provided_own_support_pct` | Rate | Percentage of own total support provided by the person | p501 (2025) p.15-16 |
| `us.person.*.taxpayer_provided_support_pct` | Rate | Percentage of person's total support provided by taxpayer | p501 (2025) p.20-21 |
| `us.person.*.gross_income` | Money | Person's gross taxable income in 2025 | p501 (2025) p.20 |
| `us.person.*.marital_status` | Enum | `single` or `married` | p501 (2025) p.11, 16 |
| `us.person.*.files_joint_return` | Boolean | True if person files a joint return with their spouse for 2025 | p501 (2025) p.11, 16 |
| `us.person.*.joint_return_filed_only_for_refund` | Boolean | True if joint return is filed solely to claim refund of withheld tax and neither spouse had tax liability | p501 (2025) p.11, 16 |
| `us.person.*.citizenship` | Enum | `us_citizen`, `us_national`, `us_resident_alien`, `canada_mexico_resident`, `other` | p501 (2025) p.11 |
| `us.person.*.custodial_parent_released_claim` | Boolean | Form 8332 executed releasing claim to noncustodial parent | p501 (2025) p.13-15 |

## Lines

Determination rules expressed as derived facts in the tax engine:

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.dependent_taxpayer_test` | Dependent taxpayer test | If `us.taxpayer.can_be_claimed_as_dependent` or (`mfj` and `us.spouse.can_be_claimed_as_dependent`), taxpayer cannot claim any dependents | none | p501 (2025) p.11 |
| `us.person.*.meets_citizen_test` | Citizen/resident test | `citizenship` ∈ {`us_citizen`, `us_national`, `us_resident_alien`, `canada_mexico_resident`} | none | p501 (2025) p.11 |
| `us.person.*.meets_joint_return_test` | Joint return test | `!files_joint_return` or `joint_return_filed_only_for_refund` | none | p501 (2025) p.11 |
| `us.person.*.qc_relationship` | QC Relationship test | `relationship` ∈ {`son`, `daughter`, `stepchild`, `foster_child`, `brother`, `sister`, `half_sibling`, `step_sibling`, `grandchild`, `niece`, `nephew`} | none | p501 (2025) p.12 |
| `us.person.*.qc_age` | QC Age test | (Age < 19 and younger than taxpayer) OR (Age < 24 and `is_full_time_student` and younger than taxpayer) OR `is_permanently_totally_disabled` | none | p501 (2025) p.12-13 |
| `us.person.*.qc_residency` | QC Residency test | `months_lived_with_taxpayer` > 6 (including temporary absences for school/illness/vacation/military), OR special rule for child of divorced parents (Form 8332) | none | p501 (2025) p.13-15 |
| `us.person.*.qc_support` | QC Support test | `provided_own_support_pct <= 50%` | none | p501 (2025) p.15-16 |
| `us.person.*.is_qualifying_child` | Is Qualifying Child | `qc_relationship` and `qc_age` and `qc_residency` and `qc_support` and `meets_joint_return_test` and `meets_citizen_test` | none | p501 (2025) p.12-16 |
| `us.person.*.qr_not_qc` | QR Not a Qualifying Child test | Not a QC of taxpayer or any other taxpayer | none | p501 (2025) p.19 |
| `us.person.*.qr_relationship` | QR Relationship / Member test | `relationship` in relatives list (ancestor, descendant, sibling, aunt/uncle, niece/nephew, in-law) OR (`months_lived_with_taxpayer == 12` as member of household) | none | p501 (2025) p.19-20 |
| `us.person.*.qr_gross_income` | QR Gross Income test | `gross_income < $5,200` | dollars | p501 (2025) p.20; Rev. Proc. 2024-40 § 3.26 |
| `us.person.*.qr_support` | QR Support test | `taxpayer_provided_support_pct > 50%` | none | p501 (2025) p.20-22 |
| `us.person.*.is_qualifying_relative` | Is Qualifying Relative | `qr_not_qc` and `qr_relationship` and `qr_gross_income` and `qr_support` and `meets_joint_return_test` and `meets_citizen_test` | none | p501 (2025) p.19-22 |
| `us.hoh.qualifying_people` | HOH qualifying people | Comma-separated `N:qc` / `N:qr` for each `us.person.N` that is a qualifying child, or a related qualifying relative, who meets the residency test or the parent-home rule (the same test that sets head of household eligibility). Read by California FTB 3532 Part III | none | p501 (2025) p.8-9 (Head of Household qualifying person) |
| `us.person.*.is_dependent` | Can be claimed as dependent | `!us.dependent_taxpayer_test` and (`is_qualifying_child` or `is_qualifying_relative`) | none | p501 (2025) p.11 |
| `us.person.*.eligible_ctc` | Eligible for Child Tax Credit | `is_qualifying_child` and (Age at Dec 31, 2025 < 17) and `ssn_valid_for_employment` and `citizenship` ∈ {`us_citizen`, `us_national`, `us_resident_alien`} | none | i1040gi (2025) p.18-19; Schedule 8812 line 4 |
| `us.person.*.eligible_odc` | Eligible for Credit for Other Dependents | `is_dependent` and `!eligible_ctc` and (has valid SSN, ITIN, or ATIN) and `citizenship` ∈ {`us_citizen`, `us_national`, `us_resident_alien`} | none | i1040gi (2025) p.19-20; Schedule 8812 line 6 |
| `us.status.qualifies_mfj` | Qualifies for MFJ | Married on Dec 31, 2025, or spouse died in 2025 without remarrying | none | p501 (2025) p.6-7 |
| `us.status.qualifies_mfs` | Qualifies for MFS | Married on Dec 31, 2025, choosing to file separate returns | none | p501 (2025) p.7-8 |
| `us.status.qualifies_qss` | Qualifies for QSS | Spouse died in 2023 or 2024; not remarried in 2025; qualified for MFJ in year of death; paid > 50% home costs; home is main home for full year of dependent child/stepchild | none | p501 (2025) p.10-11 |
| `us.status.qualifies_hoh` | Qualifies for HOH | (Unmarried or "considered unmarried" on Dec 31); paid > 50% home keeping costs; maintained home for > 6 months for qualifying person (child or dependent relative; parent need not live in taxpayer's home) | none | p501 (2025) p.8-10 |
| `us.status.qualifies_single` | Qualifies for Single | Unmarried, divorced, or legally separated on Dec 31, and does not qualify for HOH or QSS | none | p501 (2025) p.5-6 |

## Conditions and edge cases

### "Considered Unmarried" Rules for Head of Household (p501 p.9-10)
A married taxpayer is considered unmarried and may file as Head of Household if ALL of the following apply:
1. Taxpayer files a separate return (MFS);
2. Taxpayer paid more than half the cost of keeping up their home for the year;
3. Taxpayer's spouse did not live in the home during the last 6 months of the tax year (July 1 to Dec 31, 2025);
4. Taxpayer's home was the main home of taxpayer's child, stepchild, or eligible foster child for more than half the year;
5. Taxpayer must be able to claim the child as a dependent, OR the child meets all tests for a qualifying child except that the noncustodial parent is entitled to claim the child under the release-of-claim rules (Form 8332).

### Head of Household Qualifying Person Tests (p501 p.8-9)
- **Qualifying Child**: If unmarried, is always a qualifying person. If married, must be claimable as a dependent (or exempt under Form 8332).
- **Parent**: Can be a qualifying person even if parent does not live with taxpayer, provided taxpayer paid more than half the cost of keeping up the parent's home (including nursing home) for the entire year, and parent is taxpayer's qualifying relative dependent.
- **Other Qualifying Relative**: Must have lived with taxpayer as a member of the household for more than half the year and be claimable as a dependent, and must be related by blood or marriage (not mere member of household for 365 days).

### Tiebreaker Rules (p501 p.16-17)
If a child meets the rules to be a qualifying child of more than one person:
1. If only one person is the child's parent, the parent claims the child.
2. If both persons are the parents and do not file MFJ together:
   - The parent with whom the child lived longer during the tax year claims the child.
   - If the child lived with each parent an equal amount of time, the parent with the higher AGI claims the child.
3. If neither person is the child's parent, the person with the higher AGI claims the child.
4. If a parent can claim the child but chooses not to, another person can claim the child only if that person's AGI is higher than that of any parent who can claim the child.

### Parameters Needed
- `dependents.gross_income_limit` ($5,200 for TY2025 per Rev. Proc. 2024-40 § 3.26 and Pub 501 p.4, 20)
- `dependents.ctc_age_limit` (17, must be under age 17 at end of year)
- `dependents.qc_age_limit_general` (19, must be under age 19 at end of year)
- `dependents.qc_age_limit_student` (24, must be under age 24 at end of year)

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| p501 (2025) p.9, Example 1 | Unmarried taxpayer; 18-year-old child lived with taxpayer all year; child didn't provide > half support; no other QC tests | Child is Qualifying Child; taxpayer qualifies for Head of Household |
| p501 (2025) p.9, Example 3 | Taxpayer maintains home; friend lived in home all year; friend's gross income is $2,000; taxpayer provided > 70% support | Friend is Qualifying Relative dependent, but friend is NOT a qualifying person for HOH |
| p501 (2025) p.9, Example | Unmarried taxpayer; parent lives in own home; taxpayer pays > 50% of parent's home costs; parent qualifies as taxpayer's dependent | Parent is qualifying person for HOH; taxpayer qualifies for HOH |
| p501 (2025) p.11, Example | Spouse died in 2023; taxpayer not remarried; taxpayer maintained home for dependent child in 2024 and 2025 | Taxpayer qualifies for Qualifying Surviving Spouse (QSS) for 2025 |
| p501 (2025) p.18, Example 1 | 22-year-old full-time student child earned $6,000; taxpayer provided 60% of child's support; child lived with taxpayer > 6 mos | Child is Qualifying Child dependent (age < 24 student, gross income does not apply to QC) |
| p501 (2025) p.20, Example | Parent received $2,400 nontaxable Social Security and $5,000 wages ($5,000 taxable gross income); taxpayer provided > 50% support | Parent satisfies the QR gross income test ($5,000 < $5,200); support and other tests still apply |

## Changes from prior year

- **Gross income test for Qualifying Relative**: The gross income limit increased from $5,050 (TY2024) to $5,200 (TY2025) based on cost-of-living adjustment (p501 (2025) p.4, 20; Rev. Proc. 2024-40 § 3.26).
- **CTC child SSN requirement**: Form 1040 and Schedule 8812 explicitly mandate an SSN valid for employment issued before return due date to claim CTC/ACTC for the qualifying child (p501 (2025) p.23; i1040s8 (2025) p.1).

## Open questions

### Independent verification corrections (2026-10-21)

- Corrected the parent example: $5,000 is BELOW $5,200; nontaxable Social Security is excluded from gross income. Such a parent can satisfy the gross-income test. At $5,200 of taxable gross income the test fails (Pub 501 p.19). The draft arithmetic $5,000 >= $5,200 was false.
- A married taxpayer considered unmarried for HOH must have the qualifying CHILD specified by the considered-unmarried test, not merely any qualifying relative. A spouse dying during 2025 without remarriage preserves married filing status for that year (Pub 501 pp.6,8).
- The model uses boolean confirmations of the support-percentage comparisons and integer residence months including allowed temporary absences. Tiebreaker inputs identify parents, nights, competing claims and AGIs; the parent-first and residence/AGI comparisons follow Pub 501 pp.16-17.
- Form 8332/released-claim cases, multiple-support agreements, partial-year birth/death residency exceptions, exact six-month residency and specialized QSS exceptions remain unsupported. Individual dependent outputs are aggregated into count/eligibility facts; raw identity information is not introduced into this graph. These exceptions have not been independently verified for implementation.

See [the implementation verification record](../../../FEDERAL-2025-VERIFICATION.md) for input conventions, test coverage and remaining boundaries.


# Federal Paper Filing Procedures and Assembly: Form 1040 & Form 1040-V — TY2025

| | |
|---|---|
| Form | `paper-filing-federal`, `f1040v` |
| Sources | `irs.i1040gi.2025`, `irs.p501.2025`, `irs.f1040v.2025`, `irs.f1040.2025`, `irs.rp-24-40.2024` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Gemini, 2026-10-22; independent non-Gemini review: Codex (GPT-6), 2026-10-23. Source formulas checked; implementation findings remain. See [review](../../../CREDITS-PAPER-2025-REVIEW.md). |
| Scope | Source specification (implementation gaps are listed in the independent review): Paper filing threshold determination (Chart A, Chart B, Chart C, Who Should File), California resident mailing addresses (with payment vs. refund/no payment), attachment sequence assembly order for TY2025 forms and schedules (including new Schedule 1-A), physical signature and date execution requirements, required attachments (Forms W-2 Copy B, W-2c, W-2G, 1099-R with withholding, 2439 Copy B), and Form 1040-V payment voucher / check preparation and handling rules. Unsupported for Phase 1: Private Delivery Service street address routing, electronic filing (e-file / PIN signatures), non-California paper mailing address routing (documented in reference table), cash payments at retail partners, Form 8453 paper document transmission for e-filing. |

## Inputs

Facts this module evaluates to determine filing requirements, assembly sequence, mailing addresses, and payment voucher preparation.

| Fact id | Type | Meaning | Source | Supported |
|---|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | i1040gi (2025) p. 13–16 | Yes |
| `us.taxpayer.dob` | Date | Primary taxpayer date of birth (age >= 65 if born before Jan 2, 1961) | i1040gi (2025) p. 9, 13 | Yes |
| `us.taxpayer.is_blind` | Boolean | Primary taxpayer legally blind on Dec 31, 2025 | i1040gi (2025) p. 34 | Yes |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Primary taxpayer can be claimed as dependent by another | i1040gi (2025) p. 10 | Yes |
| `us.spouse.dob` | Date | Spouse date of birth (if MFJ or MFS) | i1040gi (2025) p. 9, 13 | Yes |
| `us.spouse.is_blind` | Boolean | Spouse legally blind on Dec 31, 2025 | i1040gi (2025) p. 34 | Yes |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Spouse can be claimed as dependent by another | i1040gi (2025) p. 10 | Yes |
| `us.spouse.itemizes_separate` | Boolean | Spouse itemizes deductions on separate return (MFS) | i1040gi (2025) p. 10, 34 | Yes |
| `us.mfj_lived_with_spouse` | Boolean | Spouses lived together at end of 2025 (or on date spouse died) | i1040gi (2025) p. 9 | Yes |
| `us.income.gross_income` | Money | Total gross income before deductions/losses (IRC § 61) | i1040gi (2025) p. 9 | Yes |
| `us.income.earned` | Money | Earned income (wages, salaries, tips, professional fees, taxable scholarships) | i1040gi (2025) p. 10; p501 p. 4 | Yes |
| `us.income.unearned` | Money | Unearned income (taxable interest, dividends, capital gains, pensions, trusts) | i1040gi (2025) p. 10; p501 p. 4 | Yes |
| `us.f6251.required` | Boolean | Alternative Minimum Tax owed or Form 6251 required | i1040gi (2025) p. 11 | Yes |
| `us.sch2.l21` | Money | Schedule 2 total other taxes | i1040gi (2025) p. 11 | Yes |
| `us.self_employment.net_earnings` | Money | Net earnings from self-employment (Schedule SE) | i1040gi (2025) p. 11 | Yes |
| `us.church_wages` | Money | Wages from church/church-controlled organization exempt from FICA | i1040gi (2025) p. 11 | Yes |
| `us.hsa_msa_distributions` | Boolean | Taxpayer/spouse received HSA, Archer MSA, or Medicare Advantage MSA distributions | i1040gi (2025) p. 11 | Yes |
| `us.advance_ptc_received` | Boolean | Advance premium tax credit was received (Form 1095-A) | i1040gi (2025) p. 11 | Yes |
| `us.sec965_liability` | Boolean | IRC § 965 inclusion or net tax liability payable in installments | i1040gi (2025) p. 11 | Yes |
| `us.clean_vehicle_credit_transferred` | Boolean | Clean vehicle credit transferred to registered dealer at time of sale | i1040gi (2025) p. 11 | Yes |
| `us.f1040.l34` | Money | Form 1040 line 34 (overpayment / refund amount) | f1040 (2025) p. 2 | Yes |
| `us.f1040.l37` | Money | Form 1040 line 37 (amount you owe) | f1040 (2025) p. 2 | Yes |
| `us.address.state` | String | State of residence (California = "CA") | f1040 (2025) p. 1 | Yes |
| `us.payment.amount_enclosed` | Money | Amount paying by check or money order with Form 1040-V | f1040v (2025) p. 1 | Yes |

---

## 1. Filing Requirements Determination (Who Must File)

The filing requirement determination evaluates whether the taxpayer is legally mandated to file Form 1040 under IRC § 6012 and IRS Instructions for Form 1040 (pp. 9–11) and Publication 501 (pp. 3–5).

### Chart A: Most People (Non-Dependents)

Applies to taxpayers who cannot be claimed as a dependent on another taxpayer's return (i1040gi p. 9; Pub 501 p. 3).

| Filing Status | Age at End of 2025 | Gross Income Filing Threshold | Citation |
|---|---|---|---|
| `single` | Under 65 | $15,750 | i1040gi (2025) p. 9, Chart A |
| `single` | 65 or older | $17,750 | i1040gi (2025) p. 9, Chart A |
| `mfj` | Under 65 (both spouses) | $31,500 | i1040gi (2025) p. 9, Chart A |
| `mfj` | 65 or older (one spouse) | $33,100 | i1040gi (2025) p. 9, Chart A |
| `mfj` | 65 or older (both spouses) | $34,700 | i1040gi (2025) p. 9, Chart A |
| `mfj` | Any age, spouses did not live together at end of year | $5 | i1040gi (2025) p. 9, Chart A, footnote *** |
| `mfs` | Any age | $5 | i1040gi (2025) p. 9, Chart A |
| `hoh` | Under 65 | $23,625 | i1040gi (2025) p. 9, Chart A |
| `hoh` | 65 or older | $25,625 | i1040gi (2025) p. 9, Chart A |
| `qss` | Under 65 | $31,500 | i1040gi (2025) p. 9, Chart A |
| `qss` | 65 or older | $33,100 | i1040gi (2025) p. 9, Chart A |

*Age note*: An individual born on January 1, 1961, is considered age 65 at the end of 2025 (i1040gi p. 9).
*Gross income definition*: All income in the form of money, goods, property, and services not exempt from tax. Includes gains without reduction by losses reported on Schedule D or Form 8949, and gross business receipts on Schedule C line 7 or Schedule F line 9 before any losses. Excludes social security unless subject to tax under the provisional income formula (i1040gi p. 9).

### Chart B: Children and Other Dependents

Applies if the taxpayer can be claimed as a dependent on another taxpayer's return (i1040gi p. 10; Pub 501 p. 4). A return must be filed if any of the applicable conditions are met:

#### Single Dependents

1. **Under 65 and not blind**:
   - `us.income.unearned > $1,350`, OR
   - `us.income.earned > $15,750`, OR
   - `us.income.gross_income > max($1,350, min(us.income.earned, $15,300) + $450)`
2. **65 or older OR blind (1 condition)**:
   - `us.income.unearned > $3,350`, OR
   - `us.income.earned > $17,750`, OR
   - `us.income.gross_income > max($3,350, min(us.income.earned, $15,300) + $2,450)`
3. **65 or older AND blind (2 conditions)**:
   - `us.income.unearned > $5,350`, OR
   - `us.income.earned > $19,750`, OR
   - `us.income.gross_income > max($5,350, min(us.income.earned, $15,300) + $4,450)`

#### Married Dependents

1. **Under 65 and not blind**:
   - `us.income.gross_income >= $5` AND spouse files a separate return and itemizes deductions, OR
   - `us.income.unearned > $1,350`, OR
   - `us.income.earned > $15,750`, OR
   - `us.income.gross_income > max($1,350, min(us.income.earned, $15,300) + $450)`
2. **65 or older OR blind (1 condition)**:
   - `us.income.gross_income >= $5` AND spouse files a separate return and itemizes deductions, OR
   - `us.income.unearned > $2,950`, OR
   - `us.income.earned > $17,350`, OR
   - `us.income.gross_income > max($2,950, min(us.income.earned, $15,300) + $2,050)`
3. **65 or older AND blind (2 conditions)**:
   - `us.income.gross_income >= $5` AND spouse files a separate return and itemizes deductions, OR
   - `us.income.unearned > $4,550`, OR
   - `us.income.earned > $18,950`, OR
   - `us.income.gross_income > max($4,550, min(us.income.earned, $15,300) + $3,650)`

### Chart C: Other Situations When You Must File

A taxpayer must file a 2025 return regardless of gross income if ANY of the following 7 conditions apply (i1040gi p. 11):

1. **Special taxes owed**:
   - Alternative minimum tax (Form 6251).
   - Additional tax on qualified plans / IRAs / tax-favored accounts (Form 5329).
   - Household employment taxes (Schedule H).
   - Unreported tip or wage Social Security and Medicare taxes (Form 4137 / Form 8919).
   - Uncollected Social Security / Medicare / RRTA taxes on tips or group-term life insurance (Form 1040 line 17 / Schedule 2 line 13).
   - Recapture taxes (e.g., investment credit, low-income housing credit, clean vehicle credit).
2. **Health account distributions**:
   - Taxpayer or spouse received HSA (Form 8889), Archer MSA (Form 8853), or Medicare Advantage MSA distributions.
3. **Self-employment income**:
   - Net earnings from self-employment were at least **$400** (Schedule SE / Schedule C).
4. **Church employee income**:
   - Received wages of **$108.28 or more** from an exempt church or church-controlled organization.
5. **Advance Premium Tax Credit (APTC)**:
   - Advance payments of the premium tax credit were made for taxpayer, spouse, or a dependent (Form 1095-A / Form 8962).
6. **Section 965 net tax liability**:
   - Amounts included under IRC § 965 or paying net tax liability in installments under § 965(h) / § 965(i).
7. **Clean vehicle credit transferred to dealer**:
   - Purchased a new or used clean vehicle and transferred the credit to the registered dealer at point of sale (Form 8936, Schedule A).

### Who Should File (Elective Filing)

Even if not legally mandated under Charts A, B, or C, a return should be filed if any of the following apply (i1040gi p. 8; Pub 501 p. 5):
1. **Withholding refund**: Federal income tax was withheld from pay (Form W-2 box 2, Form 1099 box 4).
2. **Estimated tax payments**: Estimated tax payments were made or 2024 overpayment was applied to 2025.
3. **Refundable credits**: Eligible for:
   - Earned Income Credit (EIC / Schedule EIC)
   - Additional Child Tax Credit (ACTC / Schedule 8812)
   - American Opportunity Tax Credit (AOTC / Form 8863 refundable portion)
   - Premium Tax Credit (PTC / Form 8962)
4. **Form 1099-B / 1099-DA unadjusted basis**: Gross proceeds reported without basis showing that gross proceeds would exceed filing threshold.

---

## 2. Mailing Addresses for California Residents

Paper returns must be mailed to the designated IRS submission processing center based on taxpayer residence and whether a check/money order payment is enclosed (i1040gi p. 126; Form 1040-V p. 2).

### California Resident Addresses

| Situation | Mailing Address | Authority |
|---|---|---|
| **Requesting a refund OR no check/money order enclosed** | **Department of the Treasury<br>Internal Revenue Service<br>Ogden, UT 84201-0002** | i1040gi (2025) p. 126 |
| **Enclosing check or money order (with Form 1040-V)** | **Internal Revenue Service<br>P.O. Box 931000<br>Louisville, KY 40293-1000** | i1040gi (2025) p. 126;<br>Form 1040-V (2025) p. 2 |

### Private Delivery Services (PDS) Notice

- Under IRC § 7502(f), designated PDS carriers include DHL Express, FedEx, and UPS (i1040gi p. 9).
- **CRITICAL RESTRICTION**: Only the U.S. Postal Service (USPS) can deliver to IRS P.O. Boxes. If enclosing payment to the Louisville P.O. Box (`P.O. Box 931000`), a private delivery service **CANNOT** be used.
- Taxpayers using PDS must use the designated physical street address published at `IRS.gov/PDSStreetAddresses` (i1040gi p. 9, 126).

---

## 3. Attachment Sequence Order

All schedules and forms assembled behind Form 1040 must follow the numerical order of the **"Attachment Sequence No."** printed in the upper right corner of each official IRS form (i1040gi p. 67).

### TY2025 Form 1040 Sequence Table

| Assembly Position | Form / Schedule Title | Attachment Sequence No. | Printed Location |
|---|---|---|---|
| **Root (Top)** | **Form 1040 (or 1040-SR)** (Pages 1 and 2) | *None (Primary)* | Top of package |
| 1 | **Schedule 1 (Form 1040)**: Additional Income and Adjustments to Income | **01** | Upper right corner |
| 2 | **Schedule 1-A (Form 1040)**: Additional Deductions (P.L. 119-21) | **1A** | Upper right corner |
| 3 | **Schedule 2 (Form 1040)**: Additional Taxes | **02** | Upper right corner |
| 4 | **Schedule 3 (Form 1040)**: Additional Credits and Payments | **03** | Upper right corner |
| 5 | **Form 2210**: Underpayment of Estimated Tax | **06** | Upper right corner |
| 6 | **Schedule A (Form 1040)**: Itemized Deductions | **07** | Upper right corner |
| 7 | **Schedule B (Form 1040)**: Interest and Ordinary Dividends | **08** | Upper right corner |
| 8 | **Schedule C (Form 1040)**: Profit or Loss From Business | **09** | Upper right corner |
| 9 | **Schedule D (Form 1040)**: Capital Gains and Losses | **12** | Upper right corner |
| 10 | **Form 8949**: Sales and Other Dispositions of Capital Assets | **12A** | Upper right corner |
| 11 | **Schedule E (Form 1040)**: Supplemental Income and Loss | **13** | Upper right corner |
| 12 | **Schedule SE (Form 1040)**: Self-Employment Tax | **17** | Upper right corner |
| 13 | **Form 2441**: Child and Dependent Care Expenses | **21** | Upper right corner |
| 14 | **Form 5329**: Additional Taxes on Qualified Plans (Including IRAs) | **29** | Upper right corner |
| 15 | **Form 6251**: Alternative Minimum Tax — Individuals | **32** | Upper right corner |
| 16 | **Schedule EIC (Form 1040)**: Earned Income Credit | **43** | Upper right corner |
| 17 | **Schedule 8812 (Form 1040)**: Credits for Qualifying Children and Other Dependents | **47** | Upper right corner |
| 18 | **Form 8606**: Nondeductible IRAs | **48** | Upper right corner |
| 19 | **Form 8863**: Education Credits (American Opportunity and Lifetime Learning) | **50** | Upper right corner |
| 20 | **Form 8889**: Health Savings Accounts (HSAs) | **52** | Upper right corner |
| 21 | **Form 8880**: Credit for Qualified Retirement Savings Contributions | **54** | Upper right corner |
| 22 | **Form 8995**: Qualified Business Income Deduction Simplified Computation | **55** | Upper right corner |
| 23 | **Form 8959**: Additional Medicare Tax | **71** | Upper right corner |
| 24 | **Form 8960**: Net Investment Income Tax — Individuals, Estates, and Trusts | **72** | Upper right corner |
| 25 | **Form 7206**: Self-Employed Health Insurance Deduction | **206** | Upper right corner |
| 26 (Last) | **Supporting Statements & Explanations** | Arranged in order of supported forms | Bottom of package |
| *Separate Enclosure* | **Form 1040-V**: Payment Voucher (with check or money order) | *None* | Placed loose in envelope (do not attach/staple) |

*Note on Schedule 1-A*: Under P.L. 119-21, Schedule 1-A is assigned Attachment Sequence No. **1A**, placing it immediately after Schedule 1 (01) and before Schedule 2 (02) (f1040s1a p. 1; i1040gi p. 67).

---

## 4. Required Physical Attachments

Documents that must be physically attached to the paper return (i1040gi p. 67):

1. **Form W-2 (Copy B)**:
   - Must be stapled to the front of **Form 1040, page 1**, in the designated attachment space on the left margin (i1040gi p. 67).
   - If Form W-2c (Corrected W-2) was received, attach both the original Form W-2 and Copy B of Form W-2c.
2. **Form W-2G (Copy B)**:
   - Attach to the front of Form 1040, page 1, **ONLY IF** federal income tax was withheld (box 4 > $0) (i1040gi p. 67).
3. **Form 1099-R (Copy B)**:
   - Attach to the front of Form 1040, page 1, **ONLY IF** federal income tax was withheld (box 4 > $0) (i1040gi p. 67).
4. **Form 2439 (Copy B)**:
   - Notice to Shareholder of Undistributed Long-Term Capital Gains: Attach Copy B to Form 1040 (i1040gi p. 67).
5. **Non-attached documents (DO NOT ATTACH)**:
   - Do **NOT** attach Form 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, or 1099-B based solely on withholding; attach additional documents only when their specific instructions require it. The cited p.67 rule names W-2G and 1099-R for withholding attachments.
   - Do **NOT** attach general correspondence, copies of receipts, or worksheets unless specifically instructed by the IRS (i1040gi p. 67).

---

## 5. Signature and Date Execution Requirements

Requirements for executing a legally valid paper Form 1040 (i1040gi pp. 66–67):

1. **Mandatory Handwritten Ink Signature**:
   - "You must handwrite your signature on your return if you file it on paper. Digital, electronic, or typed-font signatures are not valid signatures for Form 1040 or 1040-SR filed on paper." (i1040gi p. 66).
   - Rubber stamps, electronic signatures, and font-rendered signatures on paper will invalidate the return.
2. **Joint Returns**:
   - Both spouses must physically sign and date the return, even if only one spouse had gross income (i1040gi p. 66).
3. **Minor Child**:
   - If a minor child is required to file but cannot sign due to age, either parent may sign the child's name in the space provided, followed by: `"By [parent's signature], parent for minor child"` (i1040gi p. 66; Pub 501 p. 3).
4. **Incapacitated / Mentally or Physically Incompetent Individual**:
   - Court-appointed conservator, guardian, or other fiduciary signs their own name for the individual and files Form 56 (Notice Concerning Fiduciary Relationship) (i1040gi p. 66).
5. **Deceased Taxpayer**:
   - If taxpayer died before filing: Check the "Deceased" box on Form 1040 page 1, enter date of death.
   - Surviving spouse signs and writes `"filing as surviving spouse"` in the signature area.
   - Personal representative (executor/administrator) signs (i1040gi p.12). Additional refund and representative documentation depends on the circumstances; do not require a court certificate on every return.
6. **Identity Protection PIN (IP PIN)**:
   - If issued a 6-digit IP PIN by the IRS, all 6 digits must be entered in the IP PIN space next to the taxpayer's occupation (i1040gi p. 66). Both spouses must enter their respective IP PINs if both were issued one.
7. **Paid Preparer Area**:
   - Unpaid self-prepared software (such as taxreturn4all): Left blank. Anyone who prepares a return without charging must not sign as paid preparer (i1040gi p. 67).

---

## 6. Form 1040-V: Payment Voucher

Form 1040-V is the official statement mailed with a check or money order when the taxpayer owes a balance on Form 1040 line 37 (f1040v p. 1).

### Voucher Line Specifications

| Line id | Label (as printed) | Rule / Value | Format | Citation |
|---|---|---|---|---|
| `us.f1040v.l1` | Your social security number (SSN) | Primary taxpayer SSN (first SSN on joint return) | 9 digits (`XXX-XX-XXXX`) | f1040v (2025) p. 1, Line 1 |
| `us.f1040v.l2` | If a joint return, spouse's SSN | Spouse SSN (if MFJ; otherwise blank) | 9 digits (`XXX-XX-XXXX`) | f1040v (2025) p. 1, Line 2 |
| `us.f1040v.l3` | Amount you are paying by check or money order | Total payment enclosed (`us.payment.amount_enclosed`, typically `us.f1040.l37`) | Whole dollars + cents (`$ XXX.XX`) | f1040v (2025) p. 1, Line 3 |
| `us.f1040v.l4a` | Your first name and middle initial | Taxpayer first name and middle initial | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4b` | Last name | Taxpayer last name | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4c` | Spouse's first name and middle initial | Spouse first name and middle initial (if MFJ) | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4d` | Spouse's last name | Spouse last name (if MFJ) | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4e` | Home address (number and street) | Street address matching Form 1040 | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4f` | Apt. no. | Apartment/suite number | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4g` | City, town, or post office | City matching Form 1040 | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4h` | State | 2-letter state code (e.g. "CA") | Text | f1040v (2025) p. 1, Line 4 |
| `us.f1040v.l4i` | ZIP code | ZIP code matching Form 1040 | 5 or 9 digits | f1040v (2025) p. 1, Line 4 |

### Check / Money Order Preparation Rules

- **Payable To**: Must be made payable to `"United States Treasury"` (f1040v p. 1). Never payable to "IRS".
- **Taxpayer Identification on Check**:
  - Primary taxpayer SSN (first SSN shown on return).
  - Daytime phone number.
  - Tax year and form designation: `"2025 Form 1040"`.
- **Amount Notation**: Amount entered on right side as `$ XXX.XX` (no dashes, e.g. avoid `$ XXX--` or `$ XXX xx/100`).
- **Single Check Dollar Limit**: Checks of $100,000,000 ($100 million) or more are not accepted; payments must be spread over multiple checks (f1040v p. 1).

### Critical Handling and Enclosure Rule

> [!CAUTION]
> **DO NOT STAPLE OR TAPE**: "Don't staple or otherwise attach your payment or Form 1040-V to your return or to each other. Instead, just put them loose in the envelope." (f1040v p. 1; i1040gi p. 67).

---

## Conditions and Edge Cases

1. **MFS Spouse Itemizes**:
   - If filing status is MFS and the spouse itemizes deductions, the standard deduction is $0 and the gross income filing threshold drops to **$5** regardless of age (Chart A footnote; Chart B).
2. **MFJ Spouses Living Apart**:
   - If filing MFJ and the spouses did not live together at the end of 2025, the gross income filing threshold drops to **$5** regardless of age (i1040gi p. 9 footnote ***).
3. **Dependents with Gross Income >= $5,200**:
   - If a dependent has gross income of $5,200 or more, they cannot be claimed as a qualifying relative dependent (Pub 501 p. 4, 15).
4. **Paper Size and Formatting**:
   - File the return and attachments on standard-size paper; do not cut the paper (i1040gi p.67). The official form PDFs supply the page size.
5. **Postage Requirements**:
   - The IRS cautions that an oversized envelope or one containing more than five pages may need extra postage (i1040gi p.126). This is conditional guidance, not a rule that every such mailing requires a fixed surcharge. Determine postage from the actual mailing.

---

## Worked Examples

### Example 1: California Single Non-Dependent with Refund (Elective Filing)

- **Taxpayer**: Single, age 28, lives in San Francisco, CA.
- **Income**: W-2 wages $14,000 (Box 1); Federal withholding $1,100 (Box 2). No other income.
- **Evaluation**:
  - Chart A threshold for Single under 65 is $15,750. Gross income ($14,000) < $15,750.
  - Chart C conditions do not apply.
  - Taxpayer is **not legally required to file**.
  - **Who Should File applies**: Taxpayer had $1,100 federal tax withheld; must file to claim $1,100 refund.
- **Assembly and Mailing**:
  - Package: Form 1040 (pages 1 and 2). Form W-2 (Copy B) stapled to page 1 left margin.
  - Signature: Handwritten ink signature and date.
  - Mailing Address: `Department of the Treasury, Internal Revenue Service, Ogden, UT 84201-0002` (refund requested / no payment enclosed).

### Example 2: California MFJ Couple with Tax Owed and Form 1040-V

- **Taxpayers**: Married Filing Jointly, both age 42, living in Los Angeles, CA.
- **Income**: W-2 wages $180,000; Qualified car loan interest $4,000 (Schedule 1-A).
- **Return Lines**: Form 1040 line 24 tax $22,400; line 25d withholding $20,600; line 37 amount owed = $1,800.
- **Evaluation**:
  - Chart A threshold for MFJ both under 65 is $31,500. Gross income ($180,000) >= $31,500.
  - Taxpayers are **legally required to file**.
- **Assembly and Mailing**:
  - Position 1: Form 1040 (pages 1 and 2), with W-2 Copy B stapled to left margin of page 1.
  - Position 2: Schedule 1-A (Attachment Sequence No. 1A).
  - Signatures: Both spouses handwrite ink signature and date on page 2.
  - Payment Voucher: Form 1040-V completed with primary SSN (Line 1), spouse SSN (Line 2), payment amount $1,800.00 (Line 3), names and address (Line 4).
  - Check: Made payable to "United States Treasury", written for $1,800.00, noting primary SSN, phone, and "2025 Form 1040".
  - Enclosure: Form 1040-V and check placed **loose** in the envelope (NOT stapled).
  - Mailing Address: `Internal Revenue Service, P.O. Box 931000, Louisville, KY 40293-1000`.

### Example 3: Single Dependent Filing Requirement (Chart B)

- **Taxpayer**: Single student, age 20, claimed as dependent by parents.
- **Income**: W-2 wages $3,200; Bank interest (unearned) $1,600. Total gross income = $4,800.
- **Evaluation**:
  - Chart B applies (Single dependent, under 65, not blind).
  - Unearned income ($1,600) > $1,350 threshold.
  - **Legally required to file** under Chart B condition 1.
- **Assembly**: Form 1040, Schedule B (Attachment Sequence No. 08), Form W-2 Copy B stapled to page 1. Handwritten ink signature. Mails to Ogden, UT.

---

## Changes from Prior Year

1. **Filing Threshold Inflation Adjustments**:
   - Final Chart A thresholds reflect inflation adjustments plus P.L. 119-21; use final i1040gi (2025) p.9 rather than Rev. Proc. 2024-40 alone:
     - Single under 65: $15,750 (was $14,600 in 2024).
     - Single 65 or older: $17,750 (was $16,550 in 2024).
     - Married Filing Jointly (both under 65): $31,500 (was $29,200 in 2024).
     - Head of Household under 65: $23,625 (was $21,900 in 2024).
   - Chart B dependent unearned income threshold increased from $1,300 to $1,350; earned income threshold increased from $14,600 to $15,750.
2. **New Schedule 1-A Sequence Position**:
   - Enactment of P.L. 119-21 added Schedule 1-A (Additional Deductions) with Attachment Sequence No. **1A**, situated between Schedule 1 (01) and Schedule 2 (02).
3. **Form 1099-DA Notice**:
   - Added reference in Who Should File for digital asset broker reporting (Form 1099-DA) (Pub 501 p. 5).
4. **Strict Paper Signature Reiteration**:
   - IRS 2025 Form 1040 instructions explicitly clarify that paper filed returns require handwritten physical ink signatures; electronic, typed-font, or stamp signatures will be rejected (i1040gi p. 66).

---

## Open Questions

### Second-Agent Verification Corrections (2026-10-22)

- Verified attachment sequence numbers directly against the official 2025 IRS blank form headers for all forms the engine computes: Form 2210 (06), Form 8949 (12A), Form 2441 (21), Form 5329 (29), Form 6251 (32), Schedule EIC (43), Schedule 8812 (47), Form 8606 (48), Form 8863 (50), Form 8889 (52), Form 8880 (54), Form 8995 (55), Form 8959 (71), Form 8960 (72), and Form 7206 (206).
- Form 1040-V: Confirmed it bears no attachment sequence number and must NOT be attached or stapled behind Form 1040; it must be enclosed loose in the mailing envelope along with the check or money order (f1040v p. 1; i1040gi p. 67).
- Verified California resident mailing addresses against cached i1040gi p. 126: Ogden, UT 84201-0002 (refund / no payment) and P.O. Box 931000, Louisville, KY 40293-1000 (payment enclosed with Form 1040-V). Confirmed PDS restriction that private delivery services cannot deliver to IRS P.O. Boxes.
- Confirmed mandatory physical handwritten ink signatures for paper filings (typed/stamped invalid, i1040gi p. 66) and required attachments (W-2 Copy B, W-2c, 2439 Copy B; W-2G and 1099-R only if withholding > 0, i1040gi p. 67).

### Independent review (2026-10-23)

Source procedures checked by Codex (GPT-6); see [review](../../../CREDITS-PAPER-2025-REVIEW.md).
The filing charts are a source specification, not a complete implemented filing-
requirement module. The cover now routes an explicit payment amount correctly and
shows both conditional California addresses when tax is owed but payment method
is unknown. W-2c, W-2G and 2439 reminders are included. Separate the cover and the
payment voucher from the assembled signed return. Overall conditional form
selection, non-CA routing and special filing situations still need broader checks.

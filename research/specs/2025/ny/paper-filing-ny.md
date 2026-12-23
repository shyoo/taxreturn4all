# New York Form IT-201 Paper Filing — TY2025

| | |
|---|---|
| Form | `paper-filing-ny` |
| Sources | `nys.pub75.2025`, `nys.it201i.2025`, `nys.blank.it201.2025`, `nys.blank.it201v.2025`, `nys.swd-paper.2025`, `nys.disclaimer.2021`, `nys.copyright.2013` |
| Author | Antigravity, 2026-11-12 |
| Verifier | Track 1 Independent Verifier (2026-11-21); verified against cached NYS-DTF sources `nys.pub75.2025`, `nys.it201i.2025`, `nys.blank.it201.2025`, `nys.blank.it201v.2025`, `nys.swd-paper.2025`, `nys.disclaimer.2021`, `nys.copyright.2013` and repository `forms/2025/*.fields.toml` |
| Scope | Official NYS-DTF paper-filing requirements for TY2025 Form IT-201: Publication 75 substitute-form approval and testing process, 2D barcode specifications vs. official fill-in PDFs, Form IT-201-I paper return instructions (assembly, mailing addresses, whole-dollar/negative-number/X-mark rules, IT-2/IT-1099-R attachments, e-file statements), Form IT-201-V payment voucher, site disclaimer/copyright terms, implications for taxreturn4all, and open owner decisions. |

---

## 1. Publication 75 and Substitute Form Testing Process

### 1.1 Document Identification
New York State Publication 75 is publicly published by the New York State Department of Taxation and Finance (NYS-DTF) at:
`https://www.tax.ny.gov/pdf/publications/income/pub75.pdf` (registered as `nys.pub75.2025`).

Its official title is:
**"Publication 75 (10/25) — New York State Reproduction of Income Tax Forms: A Guide for Software Developers for Tax Year 2025 (For Personal Income, Fiduciary, Estate, and Partnership Tax)"**.

The related software developer guidance web page is:
`https://www.tax.ny.gov/bus/efile/income-tax-information-for-paper-software-developers.htm` (registered as `nys.swd-paper.2025`).

### 1.2 Target Audience and Stated Scope
Publication 75 defines its purpose and intended audience on page 3 (Section 1: *Introduction to paper vendor testing*):
> "Introduction
> NYSDTF has established these guidelines and standards for National Association Computerized Tax Processors (NACTP) members that plan to market, distribute, or file substitute tax forms.
> 
> Publication 75
> This publication provides the testing requirements for vendors who plan to reproduce NYSDTF scannable and nonscannable forms. The information provided in this publication applies to all associated tax types: personal income tax (PIT), fiduciary (FID), estate (ET), and partnership tax (PT)." (p.3)

On page 12 (Section 4: *Tax form design standards*):
> "Introduction
> Working with the NACTP, we have developed these design standards to make substitute forms compatible with our processing and printing systems. Complying with these standards results in fewer forms being rejected from the processing stream, thus reducing processing time for taxpayers." (p.12)

### 1.3 Testing, Letter of Intent (LOI), and Approval Process
For developers producing substitute tax forms, NYSDTF establishes a formal testing and certification procedure:
- **NACTP Vendor Code:**
  > "All products require a separate vendor code. If you are unable to receive a vendor code from the NACTP, email the 1D Test Team at 1D.Vendor.Inquiries@tax.ny.gov." (p.6)
- **Letter of Intent (Form TR-376-IT):**
  > "Vendors interested in testing paper reproduction of NYSDTF forms must submit an LOI.
  > New this year the department will only use one LOI (Form TR-376-IT). Both 1D and 2D testing can utilize the same form to streamline the process. Form TR-376-IT will be available on the Forms Bulletin Board for Practitioners at www.tax.ny.gov/draftforms/incomefinal.htm. This site is password protected." (p.6)
  > "New for tax year 2025, NYSDTF has combined the 1D and 2D Letter of Intent into one Letter of Intent (LOI), Form TR-376-IT, Letter of Intent (LOI) to Develop Substitute Income Tax Forms." (p.4)
- **Submission Coversheets:**
  > "Coversheet for 1D testing: Form TR-376.1-IT, Software Developer Forms Approval – 1D
  > Coversheet for 2D testing: Form TR-376.2-IT, Software Developer Forms Approval – 2D" (p.7)
- **Copy of Software Requirement:**
  > "NYSDTF requires that software developers provide us with a copy of their software or access to an online service upon completion of 1D/2D testing and prior to our final approval. NYSDTF will use the software for research and to troubleshoot production issues, as well as simulate printing. NYSDTF does not require a source code. We will not use it to prepare or file returns." (p.5)
- **Mandatory E-File / Paper Warnings in Software:**
  - Consumer e-file mandate notice (displayed at the start of filing):
    > "You are required to electronically file your New York State return. New York State requires most taxpayers to file electronically if they are using tax software to prepare their returns. Please note that there is no additional fee for e-filing. The law also provides that once you’ve paid for tax preparation software, you cannot be charged an additional fee for e-filing." (p.5)
  - Paper-return warning (displayed during preparation of a personal income tax or fiduciary income tax return or extension):
    > "Filing your return on paper is not recommended. If it is necessary to file a paper return, do not write on the return. Only signatures are allowed. Other handwritten information will not be used in tax computation or for processing your return." (p.6)

### 1.4 Applicability to Software Filling the Department's Own Fill-in PDFs
Does Publication 75 apply to software that fills in the Department's own published fill-in PDFs (such as `it201_2025_fill_in.pdf`) and prints them for the taxpayer to sign and mail?

The key sentence deciding this appears on page 9 of Publication 75 (Section 3: *Review process / For 1D testing*):
> **"When replicating NYS forms, vendors must utilize their 4-digit vendor code in the 1D barcode. Utilizing public forms that use 0099 or 0094 from the Forms Bulletin Board for Practitioners and Software Vendors in the barcode is not allowed."** (p.9)

This rule establishes that:
1. **Public forms are distinct from replicated/substitute forms:** NYSDTF explicitly recognizes "public forms" that carry static department scanline identifiers ending in `0094` (the Department's public distribution code) or `0099`.
2. **Replicating vendors cannot use public forms:** Software vendors participating in the paper reproduction testing program are prohibited from using the public forms with vendor code `0094`; they must generate substitute forms bearing their own 4-digit NACTP vendor code.
3. **Publication 75 governs form reproduction/substitute forms:** Pub 75 regulates entities that *reproduce* or *replicate* forms (i.e. generate substitute forms from scratch or layouts). It does not provide a separate testing track for software that fills out the Department's own AcroForm PDFs.
4. **Official fill-in forms are provided for typing and printing:** Form IT-201-I p.3 explicitly instructs taxpayers:
   > "Use black ink only (no red or other color ink or pencils) to print or type (if you are using a fill-in form) all entries." (`nys.it201i.2025` p.3)

However, Pub 75 does **not** contain an exemption authorizing commercial software developers to bypass the 2D barcode substitute-form certification program merely by wrapping the Department's public fill-in PDF. To the contrary, software developers marketing tax preparation tools are expected by NYS-DTF to register, test, and emit 2D barcodes under Pub 75 (see Section 2 below).

---

## 2. 2D Barcode Requirements vs. Official 2025 Fill-in Forms

### 2.1 Observations from the Official 2025 Fill-in Forms
Examination of the official NYSDTF fill-in PDF `it201_2025_fill_in.pdf` (`nys.blank.it201.2025`) reveals:
- **Pages and Layout:** 4 pages.
- **Top Scanline Identifiers:** Each page carries a static 12-digit number in the top-left margin:
  - Page 1: `201001250094`
  - Page 2: `201002250094`
  - Page 3: `201003250094`
  - Page 4: `201004250094`
- **Breakdown per Pub 75 p.15:**
  - Digits 1–3 (`201`): Form type identifier (Form IT-201).
  - Digits 4–6 (`001`, `002`, `003`, `004`): Page number.
  - Digits 7–8 (`25`): Tax year (2025).
  - Digits 9–12 (`0094`): Public form vendor code of the Department itself (confirming Pub 75 p.9).
- **AcroForm Fields:** 233 widget annotations across 214 unique AcroForm field names across 4 pages (201 text widgets and 32 checkbox widgets; certain fields such as `TP_SSN` repeat across multiple pages).
- **Absence of 2D Barcode:** There is **no 2D barcode field**, no dynamic AcroForm script, and no 2D barcode graphic on `it201_2025_fill_in.pdf`. The fill-in PDF cannot generate or render a 2D barcode.
- **Other 2025 NY Forms:** The companion fill-in forms (`it2_2025_fill_in.pdf`, `it1099r_2025_fill_in.pdf`, `it201att_2025_fill_in.pdf`, `it225_2025_fill_in.pdf`, `it196_2025_fill_in.pdf`, `it213_2025_fill_in.pdf`, `it214_2025_fill_in.pdf`, `it215_2025_fill_in.pdf`, `it216_2025_fill_in.pdf`, `it272_2025_fill_in.pdf`, `it201v_fill_in.pdf`) similarly carry static Department scanline identifiers ending in `0094` (for `it201v_fill_in.pdf`: `0401250094` and `040001250094` on p.1, `040002250094` and `0402250094` on p.2) and contain no 2D barcode fields.

### 2.2 Pub 75 Requirements for Software-Prepared Paper Returns
In contrast to the blank fill-in PDFs, Publication 75 mandates that software vendors generating computer-prepared personal income tax returns **must** include a 2D barcode on Form IT-201 and related schedules:

- **Form Classification (Pub 75 p.11):**
  Under *Forms accepted for paper testing*, IT-201 and its key schedules are classified under **Test Code 4** ("forms with 2D barcodes"):
  - `IT-201 (2D)` — Test Code 4, Form Code 201
  - `IT-201-ATT (2D)` — Test Code 4, Form Code 241
  - `IT-2 (2D)` — Test Code 4, Form Code 102
  - `IT-1099-R (2D)` — Test Code 4, Form Code 099
  - `IT-196 (2D)` — Test Code 4, Form Code 196
  - `IT-213 (2D)` — Test Code 4, Form Code 213
  - `IT-214 (2D)` — Test Code 4, Form Code 214
  - `IT-215 (2D)` — Test Code 4, Form Code 215
  - `IT-216 (2D)` — Test Code 4, Form Code 216
  - `IT-225 (2D)` — Test Code 4, Form Code 225
  - `IT-272 (2D)` — Test Code 4, Form Code 272
- **2D Barcode Mandate (Pub 75 p.15–16):**
  > "Each form supported by the 2D program will contain one 2D barcode per page. The 2D barcode size and position will vary based on the form and page; the 2D barcode required placement is provided on each page of the form." (p.15)
  > 
  > "Barcode printing
  > The vendor must make printing the 2D barcode required in their software program. The vendor must ensure that the 2D barcode cannot be altered, manipulated, or deleted." (p.16)
- **Technical Specifications for 2D Barcodes (Pub 75 p.16):**
  - Format: PDF417
  - Error correction level: Level 4
  - X (horizontal) dimension: 10.0 mils; Y:X ratio: 2:1
  - White space: 1/8-inch margin around each barcode; Minimum 300 DPI
  - Structure: Header Information, Tax Form Data (all fields separated by carriage return `<CR>`, no zero-filling, uppercase characters), and Trailer (`*EOD*`).
- **Watermark Requirement for 2D Forms (Pub 75 p.12):**
  > "Forms with 2D barcodes must have a watermark on the right-hand side of each printed page. The watermark must be in ALL CAPS. Main forms and attachment forms have different watermarks, see the following:
  > • Watermark for main forms (including standalone forms): 'NO HANDWRITTEN ENTRIES, OTHER THAN SIGNATURE, ON THIS FORM.'
  > • Watermark for attachment forms: 'NO HANDWRITTEN ENTRIES ON THIS FORM.'" (p.12)

### 2.3 Synthesis: Do 2025 Fill-in Forms Require a 2D Barcode?
1. The Department's official fill-in PDFs do **not** require, contain, or support a 2D barcode. A taxpayer who types into the official fill-in PDF and prints it submits a valid return with only the static 1D scanline (`20100x250094`).
2. However, a software developer distributing software that produces substitute returns under the NYSDTF paper vendor program is required by Pub 75 to generate 2D barcodes (PDF417) with the developer's NACTP vendor code.

---

## 3. Paper Filing Requirements under Form IT-201-I

Form IT-201-I (`nys.it201i.2025`, *Instructions for Form IT-201, Full-Year Resident Income Tax Return (2025)*) establishes the following rules for paper-filed returns:

### 3.1 E-File Statement (p.2)
On page 2, under *E-file information / Using software?*:
> **"Using software?
> You must e-file if your software allows you to e-file your return, or if you are a tax preparer who is subject to the e-file mandate. E-file is easy, safe, and allows you to get your refund faster. Most New York taxpayers e-file."** (`nys.it201i.2025` p.2)

Also on page 2:
> "If you do file a paper return, see Income tax full-year resident forms (search: full)." (`nys.it201i.2025` p.2)

### 3.2 Form Formatting Rules (p.3)
On page 3, under *How to fill in the forms*:
> "As you complete your form, follow these guidelines to avoid processing delays:
> • Use black ink only (no red or other color ink or pencils) to print or type (if you are using a fill-in form) all entries.
> • If you are entering a loss (an amount less than zero), place a minus sign immediately to the left of the loss amount. Do not use brackets or parentheses.
> • Mark an X to fill in boxes as appropriate. Do not use a check mark. Keep your Xs and numerals inside the boxes.
> • Do not write in dollar signs or commas when you enter amounts or numbers." (`nys.it201i.2025` p.3)

**Whole Dollars:** On page 2 under *Entering whole dollar amounts*, Form IT-201-I requires whole-dollar rounding on all returns, credit forms, and schedules:
> "When you enter amounts on your return, enter whole dollar amounts only. This includes amounts on any credit forms, schedules, or other forms you submit with your New York State return.
> Do not enter any cent amounts. We preprinted the zeros in that box. Instead, round cents to the nearest dollar using the following rules:
> • Drop amounts that are less than 50 cents. For example, $1.39 becomes $1.
> • Increase amounts that are 50 cents or more to the next dollar. For example, $2.50 becomes $3." (`nys.it201i.2025` p.2)

Form IT-201 preprints `.00` on calculation lines (e.g., lines 19, 24, 25, 32, 33, 39, 44, 46, 61, 76, 77, 80). Amounts entered on these lines are whole dollars. (Pub 75 p.13 corroborates: "The preferred format for dollar amounts is the whole dollar, which may or may not be followed by a decimal point: Commas are never permitted. Negative dollar amounts must have a floating minus sign directly to the left of the first number with no extra space between the minus and the number.")

### 3.3 State Withholding and Attachments: Form IT-2 and Form IT-1099-R (p.22, p.26)
On page 22:
> "Submit all your Forms IT-2 and IT-1099-R with your Form IT-201. In addition, submit any federal Forms 1099-G and W-2G that show any New York State, New York City, and Yonkers tax withheld.
> **Do not submit federal Form W-2 or 1099-R with your return.** Keep copies of those forms and the forms you submitted with your return for your records." (`nys.it201i.2025` p.22)

On page 26 (Step 11, item 2):
> "• Form IT-2 (and Forms IT-1099-R, 1099-G, and W-2G, if applicable). **Do not send federal Form W-2 or 1099-R**" (`nys.it201i.2025` p.26)

New York requires paper filers to transcribe W-2 withholding onto state Form IT-2 (*Summary of W-2 Statements*) and 1099-R withholding onto state Form IT-1099-R (*Summary of Federal Form 1099-R Statements*). Federal Forms W-2 and 1099-R must not be enclosed. Federal Forms 1099-G and W-2G showing NY withholding are enclosed directly.

### 3.4 Assembly and Enclosure Order (p.26)
On page 26, under *Step 11: Finish your return*:
> "Take a moment to go over your return to avoid errors that may delay your refund. If you are filing a paper return, finish your return as shown below. **Do not staple any items to the return.**
> 1. Make a copy of your return, and any other forms or papers you are submitting, for your records...
> 2. Enclose the following in an envelope (see illustration):
> • your check or money order and Form IT-201-V if you owe tax and are not paying by another option
> • your original, signed return
> • other forms, including Form IT-196, Form IT-225, Form IT-227, and Form IT-201-ATT
> • any correspondence and computation sheets
> • Form IT-2 (and Forms IT-1099-R, 1099-G, and W-2G, if applicable). Do not send federal Form W-2 or 1099-R" (`nys.it201i.2025` p.26)

The illustration on page 26 specifies the exact physical stacking order from bottom (back) to top (front):
1. New York State Form IT-2 (and Form IT-1099-R, if applicable)
2. Federal Forms 1099-G and W-2G, if applicable
3. Any correspondence and computation sheets
4. Other forms (including Form IT-196, Form IT-225, Form IT-227, Form IT-201-ATT)
5. Original signed Form IT-201
6. Form IT-201-V
7. Check or money order

### 3.5 Mailing Addresses (p.26, p.41)
On page 26 and page 41:
- **Returns enclosing a payment (check or money order and Form IT-201-V):**
  ```text
  STATE PROCESSING CENTER
  PO BOX 15555
  ALBANY NY 12212-5555
  ```
- **Returns not enclosing a payment (refund or no amount due):**
  ```text
  STATE PROCESSING CENTER
  PO BOX 61000
  ALBANY NY 12261-0001
  ```
- **Designated Private Delivery Services:** If not using the U.S. Postal Service, filers must consult Publication 55 (*Designated Private Delivery Services*) for street addresses (IT-201-I p.26, p.41). (By contrast, Pub 75 p.3 lists `NYS TAX DEPARTMENT, OPTS PIT 1D FORMS REVIEW, 90 COHOES AVE, GREEN ISLAND NY 12183` for software vendors mailing paper-testing form samples, not taxpayer returns.)

### 3.6 Form IT-201-V Payment Voucher
- **Official URL:** `https://www.tax.ny.gov/pdf/current_forms/it/it201v_fill_in.pdf` (registered as `nys.blank.it201v.2025`).
- **Current Revision:** `IT-201-V (12/25)`.
- **Form Layout:** 2 pages; instructions and the voucher occupy page 1 (the voucher is at the bottom below "Cut here ► ◄", with `Tax year (yyyy)`, `Email:`, and `Payment amount` `Dollars` plus preprinted `00` in `Cents`). Page 2 contains fee notices ($50 returned-payment fee notice) and privacy information.
- **Scanlines:** Static OCR-A scanlines `0401250094` and `040001250094` on page 1, and `040002250094` and `0402250094` on page 2 (`040` = Form IT-201-V, `25` = TY2025, `0094` = Department public code).
- **Payment Instructions:**
  - Make check or money order payable in U.S. funds to **New York State Income Tax**.
  - Write on check/money order: the last four digits of SSN, the tax year (`2025`), and `Income Tax`.
  - **Do not staple or clip** payment to Form IT-201-V; place loose in the envelope.
  - When filed with a paper return, mail to: `STATE PROCESSING CENTER, PO BOX 15555, ALBANY NY 12212-5555`.
  - (If e-filed or paying a previously filed return separately, mail to: `NYS PERSONAL INCOME TAX, PROCESSING CENTER, PO BOX 4124, BINGHAMTON NY 13902-4124`).

---

## 4. Terms for Reproducing and Redistributing NYS Forms

### 4.1 Official Website Copyright Notice
The official copyright page for NYS-DTF is published at:
`https://www.tax.ny.gov/help/tech/copyright.htm` (registered as `nys.copyright.2013`).

The exact text states:
> **"Copyright
> This material is proprietary to the New York State Department of Taxation and Finance.  It is not to be reproduced, used, or disclosed except upon written authorization of the New York State Department of Taxation and Finance, WA Harriman State Campus, Albany, NY 12227
> Copyright © 1996-2013
> Updated: March 6, 2013"** (`nys.copyright.2013`)

### 4.2 Official Website Disclaimer
The general website disclaimer is published at:
`https://www.tax.ny.gov/help/tech/disclaimer.htm` (registered as `nys.disclaimer.2021`).

Relevant exact text states:
> **"General disclaimer of liability
> This website is provided as a public service by the New York State Department of Taxation and Finance (hereinafter, “DTF”). In providing information on this site, DTF attempts to be as accurate as possible. However, DTF makes no claims, guarantees or promises about the accuracy, currency, or completeness of the information provided. Documents as displayed on this website, including tax forms and publications, could contain technical inaccuracies or typographical errors. Changes are made periodically to the tax laws, administrative rules, tax releases, tax rates and other materials. These changes may not be incorporated in materials displayed on this website on a timely basis.  In no event shall DTF be liable for any errors or omissions with respect to any information on this site...
> 
> Information contained on this site should not be construed as giving business, legal, or other advice, or warranting as fail proof, the accuracy or security of information provided via the Internet. DTF hereby disclaims all warranties, express or implied, including, but not limited to, any implied warranties of merchantability or fitness for a particular purpose and makes no warranty or representation that use of this website will not infringe privately owned or intellectual property rights...
> 
> Updated: April 29, 2021"** (`nys.disclaimer.2021`)

### 4.3 Publication 75 Reservation of Rights
On page 1 of Publication 75:
> "The New York State Department of Taxation and Finance (NYSDTF) reserves the right to reject any reproduced form that does not meet the criteria mentioned in this publication and to change the criteria at any time. The information provided is current as of this publication’s print date." (`nys.pub75.2025` p.1)

### 4.4 Factual Comparison with Federal Works
- **Federal works (IRS):** Under 17 U.S.C. § 105, copyright protection is not available for works of the United States Government, placing official IRS tax forms in the public domain.
- **New York State works (NYS-DTF):** State works are not covered by 17 U.S.C. § 105. NYS-DTF explicitly claims proprietary rights on `tax.ny.gov` and states that its material "is not to be reproduced, used, or disclosed except upon written authorization of the New York State Department of Taxation and Finance." The site does not grant an automatic open license or public-domain waiver for commercial or offline redistribution of its official PDF forms.

---

## 5. Implications for taxreturn4all

1. **E-File Mandate Compliance:**
   - IT-201-I p.2 states: *"You must e-file if your software allows you to e-file your return"*.
   - taxreturn4all is strictly a paper preparer and does not support electronic filing (no MeF transmission, no credentials, no network transmission of returns).
   - Because the software does not allow e-filing, the taxpayer is legally permitted to paper-file.
   - However, the application should display clear informational text advising the taxpayer of New York's strong e-filing preference and confirming that taxreturn4all only produces paper returns.
2. **Form Generation Strategy (Official Fill-in vs. Substitute 2D Barcode Form):**
   - **Current taxreturn4all architecture:** Populates official fill-in PDFs via AcroForm field mapping files under `forms/2025/` (`it201.fields.toml`, `it2.fields.toml`, `it1099r.fields.toml`, `it201v.fields.toml`, `it201att.fields.toml`, `it196.fields.toml`, `it225.fields.toml`, `it213.fields.toml`, `it214.fields.toml`, `it215.fields.toml`, `it216.fields.toml`, `it272.fields.toml`, `it112r.fields.toml`, `it203.fields.toml`, `it203att.fields.toml`, `it203b.fields.toml`, `it209.fields.toml`, `it2105_9.fields.toml`, `it227.fields.toml`, `it360_1.fields.toml`, and `y203.fields.toml`). Blank NYS PDFs are **not** bundled under `forms/official/2025/` (see §4.1 and §5.5); each `*.fields.toml` references `research/cache/nys.blank.*.2025.pdf` and `t4a-session` resolves those blanks from local cache or `$T4A_CACHE_DIR`. (`it201att.fields.toml`, `it227.fields.toml`, and `it360_1.fields.toml` are marked `complete = true`; the remaining 18 NY field maps currently carry `complete = false` for unmapped optional/signature/informational boxes.)
   - **Regulatory standing:** This produces a document identical to a return filled out manually by a taxpayer using the Department's public fill-in PDF with Department scanline `201001250094`.
   - **Trade-off:**
     - It avoids the need to implement complex NACTP-certified substitute form layouts or PDF417 2D barcode generation engines.
     - However, under Pub 75 p.9, software developers are forbidden from using forms with `0094` in the vendor testing program, and Pub 75 expects software-prepared returns to undergo approval and feature 2D barcodes.
     - While paper returns on official fill-in forms are accepted by NYS-DTF processing centers from taxpayers, taxreturn4all does not hold an approved NACTP vendor code or Pub 75 approval.
3. **Form Formatting Rules in `t4a-ny-2025` and `t4a-pdf`:**
   - **Whole dollars:** Dollar fields on IT-201 and schedules use `kind = "money-dollars"` in `forms/2025/*.fields.toml`, which rounds to whole dollars without cents or trailing `.00` (matching the preprinted `.00` boxes on the official PDFs).
   - **Negative amounts:** `t4a-pdf` defaults to `NegativeStyle::Minus`, formatting negative amounts with a leading minus sign directly adjacent to the first numeral (`-125`), never with parentheses or brackets (`(125)`).
   - **Checkboxes:** Checkbox widgets emit `"X"` when selected and remain blank when unchecked.
   - **No punctuation:** Numeric/dollar fields omit dollar signs (`$`) and commas (`,`).
   - **Withholding transcription:**
     - Never attach federal W-2 or 1099-R to a New York return.
     - Populate Form IT-2 (`forms/2025/it2.fields.toml`, `nys.blank.it2.2025`) from W-2 facts for state withholding.
     - Populate Form IT-1099-R (`forms/2025/it1099r.fields.toml`, `nys.blank.it1099r.2025`) from 1099-R facts when state tax is withheld.
   - **Payment Voucher:**
     - When Form IT-201 balance due (`ny.it201.l80`) > `$0` and `ny.pay_by_electronic_funds_withdrawal` is false, `t4a-ny-2025::form_required` activates Form IT-201-V (`forms/2025/it201v.fields.toml`, `nys.blank.it201v.2025`).
4. **Assembly and Mailing Cover Sheet:**
   - `t4a-ny-2025::export_cover` produces the New York cover sheet instructing the user:
     - **Do not staple** any items to the return.
     - Enclose check or money order and Form IT-201-V if owing tax and not paying by electronic funds withdrawal.
     - Enclose original, signed Form IT-201.
     - Enclose Form IT-2 and any Form IT-1099-R, 1099-G, or W-2G showing NY tax withheld; do not send federal Form W-2 or 1099-R.
     - Mailing address with payment: `STATE PROCESSING CENTER, PO BOX 15555, ALBANY NY 12212-5555`.
     - Mailing address without payment (or when paying via electronic funds withdrawal): `STATE PROCESSING CENTER, PO BOX 61000, ALBANY NY 12261-0001`.
5. **Redistribution and Bundling of NYS Blank PDFs:**
   - Due to the explicit copyright statement on `tax.ny.gov/help/tech/copyright.htm`, NY blank PDFs are **not** bundled under `forms/official/2025/` in git. Instead, they live in the gitignored `research/cache/` (or `$T4A_CACHE_DIR`), avoiding redistribution exposure while keeping PDF export functional when cached blanks are present.

---

## 6. Open Questions for the Owner

1. **Blank PDF Bundling vs. Dynamic Fetching (Current State: Local Cache / `$T4A_CACHE_DIR`):**
   - *Issue:* NYS-DTF asserts proprietary rights and requires written authorization on `tax.ny.gov/help/tech/copyright.htm`.
   - *Current state:* Blank NY PDFs are resolved from `research/cache/` (or `$T4A_CACHE_DIR`) rather than committed in `forms/official/2025/`.
   - *Option A:* Keep NY PDFs out of git/installer and have the desktop app download official PDFs on-demand directly from `tax.ny.gov` to local app-data storage when the user selects New York (zero redistribution risk).
   - *Option B:* Submit a formal request for written authorization to NYS-DTF at W.A. Harriman Campus if offline bundling in a distributed installer is desired.
2. **Substitute Form & 2D Barcode Participation:**
   - *Issue:* Pub 75 establishes a testing and approval process for software vendors that generates 2D barcodes, while taxreturn4all fills the public fill-in PDF (scanline `201001250094`).
   - *Decision:* Confirm that the Phase 4 pilot continues with the fill-in PDF approach (processing as an official taxpayer-typed return), deferring NACTP vendor registration and 2D barcode generation to a future enhancement if paper returns without 2D barcodes face intake delays.
3. **E-File Mandate UI Advisory:**
   - *Issue:* IT-201-I p.2 states filers must e-file if software allows it, and Pub 75 p.5–6 mandates warning messages regarding e-filing and paper filing.
   - *Decision:* Approve the text of an informational notice in the NY interview/export screen advising the taxpayer that New York encourages e-filing and that this software only prepares paper-filed returns.

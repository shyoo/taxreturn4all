# P08: dependent parent and qualifying relative HOH, TY2025

This is an independent derivation for the synthetic fixture
`fixtures/parity/2025/parity-2025-p08-hoh-dependent-parent.toml`, using
registered primary sources before checking engine totals. It verifies the
qualifying-relative dependent-parent Head of Household (HOH) rules, the $500
Credit for Other Dependents (ODC) on Schedule 8812 and Form 1040 Line 19,
California Form 540 dependent exemption credits, and FTB 3532 Parts I–III
(Line 1b surviving spouse, Line 2d parent, Lines 3a/3b age-test checkboxes,
Line 4 gross income, and Line 5 co-residency days), together with the federal
and California separate-home parent and qualifying-relative boundaries.

## Evidence and assumptions

The cached primary sources match the SHA-256 values in `research/sources/` for:
- `irs.p501.2025` (`research/cache/irs.p501.2025.pdf`): IRS Publication 501 (2025), *Dependents, Standard Deduction, and Filing Information*
- `irs.i1040gi.2025` (`research/cache/irs.i1040gi.2025.pdf`): IRS 2025 Form 1040 Instructions
- `irs.f1040s8.2025` (`research/cache/irs.f1040s8.2025.pdf`): IRS 2025 Schedule 8812 (Form 1040)
- `irs.i1040s8.2025` (`research/cache/irs.i1040s8.2025.pdf`): IRS 2025 Instructions for Schedule 8812
- `ftb.p540.2025` (`research/cache/ftb.p540.2025.pdf`): California 2025 540 Personal Income Tax Booklet
- `ftb.f3532.2025` (`research/cache/ftb.f3532.2025.pdf`): California 2025 FTB 3532, *Head of Household Filing Status Schedule*
- `ftb.i3532.2025` (`research/cache/ftb.i3532.2025.html`): California 2025 Instructions for Form FTB 3532
- `ftb.p1540.2025` (`research/cache/ftb.p1540.2025.pdf`): California 2025 FTB Publication 1540, *Tax Information for Head of Household Filing Status*

Synthetic assumptions:
- **Filer:** Born `1983-05-14` (age 42 at year-end 2025). Spouse died on `2020-06-15` (before `01/01/2025`), and the filer did not remarry before the end of 2025 (`us.taxpayer.marital_status_dec31 = "unmarried"`, `ca.ftb3532.marital_status = "surviving_spouse"`). Not claimable as a dependent by another taxpayer; paid more than half the cost of keeping up the home for 2025 (`us.taxpayer.paid_over_half_home_costs = true`). Full-year California resident with full-year qualifying health coverage and no use tax.
- **Dependent Parent (`us.person.0`):** Parent (`relationship = "parent"`), born `1955-09-20` (age 70 at year-end 2025), U.S. citizen (`citizenship = "us_citizen"`), valid SSN (`ssn_valid_for_employment = true`, `ssn_valid_for_eic = true`, `has_valid_tin = true`), unmarried (`is_married = false`, `files_joint_return = false`), not a full-time student (`is_full_time_student = false`), not permanently and totally disabled (`is_permanently_totally_disabled = false`), not a qualifying child of another taxpayer (`is_qc_of_other_taxpayer = false`), no competing claim or multiple support agreement (`has_competing_claim = false`, `multiple_support_agreement = false`). Lived with the filer all 12 months (`months_lived_with_taxpayer = 12`, `ca.ftb3532.person.0.days = 365`). Gross taxable income in 2025 is `$1,800.00` (excluding any nontaxable Social Security), and the filer provided more than half of the parent's total support in 2025 (`taxpayer_provided_over_half_support = true`, `provided_over_half_own_support = false`).
- **Income & Withholding:** One W-2 with Box 1 federal wages `$56,000.00`, Box 2 federal withholding `$3,800.00`, Box 15 `"CA"`, Box 16 California wages `$56,000.00`, Box 17 California withholding `$1,100.00`; one 1099-INT with Box 1 taxable interest `$250.00`.

## Federal derivation

1. **Qualifying Relative & Head of Household Eligibility:**
   - [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) pp. 11–12 (Table 5) and pp. 18–22: The parent is not a qualifying child (fails relationship test for QC under p. 12 and age test), is not a qualifying child of any other taxpayer (Test 1, p. 18), is the taxpayer's parent (satisfies the member-of-household or relationship test as a relative who need not live with the taxpayer to be a qualifying relative, p. 18–19), has gross income of `$1,800.00 < $5,200.00` (Test 3, p. 19), and receives over half of their total support from the taxpayer without a Multiple Support Agreement (Test 4, p. 20). The parent also meets the dependent taxpayer, joint return, and citizen/resident tests (pp. 11–12).
   - [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) pp. 8–10 (Table 4, "Mother or father"): Because the taxpayer is unmarried on December 31, 2025 (spouse died in 2020, so neither married nor Qualifying Surviving Spouse under p. 10), paid more than half the cost of keeping up the home, and can claim the parent as a dependent (not under a multiple support agreement), the parent is a qualifying person for Head of Household (`us.status.qualifies_hoh = true`, `us.hoh.qualifying_people = "0:qr"`).
   - [Form 1040 Instructions (2025)](https://www.irs.gov/pub/irs-prior/i1040gi--2025.pdf) pp. 17–20 & 41: On Form 1040 page 1 Dependents row 0, box (5)(a) (`us.f1040.l0.dependent.0.lived`) is `true` (lived with the taxpayer more than half of 2025), box (5)(b) (`us.f1040.l0.dependent.0.us`) is `false` (checked only for an EIC qualifying child), boxes (6) student/disabled are `false`, box (7) Child Tax Credit (`ctc`) is `false`, and box (7) Credit for Other Dependents (`odc`) is `true` (`us.dependents.count = 1`, `us.dependents.ctc_count = 0`, `us.dependents.odc_count = 1`).

2. **Income, Standard Deduction, Tax, and Credits:**
   - [Form 1040 Instructions (2025)](https://www.irs.gov/pub/irs-prior/i1040gi--2025.pdf) pp. 24–39 & 68–79, and [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) p. 25 Table 6:

| Line or worksheet | Independent derivation |
|---|---|
| Form 1040 Line 1a / 1z | W-2 Box 1 wages: `$56,000` |
| Form 1040 Line 2b | 1099-INT Box 1 taxable interest: `$250` |
| Form 1040 Lines 9, 11a, 11b | Total income and AGI: `$56,000 + $250 = $56,250` |
| Form 1040 Line 12e | 2025 HOH standard deduction (Pub 501 p. 25 Table 6): `$23,625` |
| Form 1040 Line 15 | Taxable income: `$56,250 - $23,625 = $32,625` |
| Form 1040 Line 16 / 18 | 2025 Tax Table (`i1040gi` p. 72, row `32,600` to `32,650`, Head of a household column): **`$3,575`** |
| Schedule 8812 Lines 1–3 | AGI `$56,250`; no foreign/territory exclusions (`l2d = $0`, `l3 = $56,250`) |
| Schedule 8812 Lines 4–8 | `l4 = 0` qualifying children under 17 (`l5 = $0`); `l6 = 1` other dependent (`l7 = $500`, `l8 = $500`) |
| Schedule 8812 Lines 9–12 | Threshold `$200,000` (other filing statuses, `f1040s8` p. 1); `l10 = $0`, `l11 = $0`, `l12 = $500`, `l12.yes = true` |
| Schedule 8812 Lines 13–14 | Credit Limit Worksheet A (`i1040s8` p. 4) = Line 18 tax `$3,575`; `l14 = min($500, $3,575) = $500` |
| Schedule 8812 Part II-A | `l4 == 0` so no ACTC (`l16a = $0`, `l16b = $0`, `l17 = $0`, `l27 = $0`) |
| Form 1040 Line 19 | Nonrefundable Credit for Other Dependents from Schedule 8812 Line 14: **`$500`** |
| Form 1040 Lines 22 / 24 | Total tax after credits: `$3,575 - $500 = $3,075` |
| Form 1040 Line 27a | EIC = `$0` (no EIC qualifying child per `i1040gi` p. 41 Step 3, and AGI `$56,250 >= $19,104` no-child limit per p. 40 Step 1) |
| Form 1040 Line 28 | ACTC = `$0` (Schedule 8812 is attached because Line 19 > `$0`, per `f1040s8` p. 1 & `i1040gi` p. 39) |
| Form 1040 Lines 25a, 25d, 33 | Federal income tax withheld and total payments: `$3,800` |
| Form 1040 Lines 34 / 35a | Overpaid tax and refund: `$3,800 - $3,075 =` **`$725`** |

## California derivation

1. **FTB 3532 Head of Household Schedule:**
   - [FTB Pub 1540 (2025)](https://www.ftb.ca.gov/forms/2025/2025-1540.pdf) pp. 4–8, [FTB 3532 (2025)](https://www.ftb.ca.gov/forms/2025/2025-3532.pdf) p. 1, and [FTB 3532 Instructions (2025)](https://www.ftb.ca.gov/forms/2025/2025-3532-instructions.html):
     - **Part I Marital Status (`ca.f3532.l1b = true`):** Spouse died before `01/01/2025` and the filer did not remarry (`surviving_spouse` -> Box 1b).
     - **Part II Qualifying Person Relationship (`ca.f3532.l2d = true`):** Father, mother, stepfather, or stepmother (`relationship = "parent"` -> Box 2d).
     - **Part III Qualifying Person Information:**
       - Line 3 DOB (`ca.f3532.l3.dob`): `"09/20/1955"` (age 70 on December 31, 2025).
       - Lines 3a and 3b (`ca.f3532.l3a.no = true`, `ca.f3532.l3b.no = true`): Because the qualifying person was 19 or older at year-end, Lines 3a (full-time student under 24) and 3b (permanently and totally disabled) are answered `No` (`ftb.f3532.2025` Line 3 instruction).
       - Line 4 Gross Income (`ca.f3532.l4 = $1,800`): Gross income of `$1,800.00` is strictly less than the `$5,200` 2025 threshold (`ftb.f3532.2025` Line 4 note; `ftb.p1540.2025` p. 8).
       - Line 5 Days (`ca.f3532.l5 = 365`): Lived with the taxpayer all 365 days in 2025 (`> 182` days).

2. **Form 540 Computation:**
   - [FTB 540 Booklet (2025)](https://www.ftb.ca.gov/forms/2025/2025-540-booklet.pdf) pp. 12–16, 39–44, 69–74:

| Line | Independent derivation |
|---|---|
| Form 540 Line 4 | Filing status 4: Head of household (`ca.f540.l4.hoh = true`) |
| Form 540 Line 7 | Personal exemption: `1 x $153 = $153` (`ftb.p540.2025` p. 12) |
| Form 540 Line 10 | Dependent exemption: `1 x $475 = $475` (`ftb.p540.2025` p. 12; AGI `$56,250 < $353,991` HOH phaseout threshold) |
| Form 540 Line 11 / 32 | Total exemption credits: `$153 + $475 = $628` |
| Form 540 Line 12 | State wages (W-2 Box 16): `$56,000` |
| Form 540 Lines 13, 15, 17 | Federal and California AGI (no Schedule CA adjustments): `$56,250` |
| Form 540 Line 18 | 2025 California HOH standard deduction (`ftb.p540.2025` p. 13): `$11,412` |
| Form 540 Line 19 | California taxable income: `$56,250 - $11,412 = $44,838` |
| Form 540 Line 31 | 2025 California Tax Table (`ftb.p540.2025` p. 71, row `44,751` to `44,850`, Filing Status 4 HOH column): **`$674`** |
| Form 540 Lines 33, 35, 48, 64 | Tax less exemption credits (strictly positive, proving the full `$475` dependent exemption credit): `$674 - $628 =` **`$46`** |
| Form 540 Lines 71, 78, 95 | California income tax withheld and total payments: `$1,100` (CalEITC `l75 = $0` since income `$56,250 > $32,900`; use tax `l91 = $0`) |
| Form 540 Lines 97, 99, 115 | Overpaid tax and refund: `$1,100 - $46 =` **`$1,054`** |

## Separate-home parent & qualifying-relative boundaries

The Session test suite (`crates/t4a-session/tests/dependent_parent_p08.rs`) verifies both the supported scenario above and the explicit statutory boundaries:
1. **Separate-home dependent parent (Federal HOH supported vs. California FTB 3532 unsupported boundary):**
   - Under [Form 1040 Instructions (2025)](https://www.irs.gov/pub/irs-prior/i1040gi--2025.pdf) p. 14 (Head of Household Test 1) and [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) p. 9 ("Special rule for parent"), an unmarried taxpayer who pays over half the cost of keeping up a home that was the main home for all of 2025 of a parent whom the taxpayer can claim as a dependent (`us.person.0.taxpayer_paid_over_half_parent_home = true`, `months_lived_with_taxpayer = 0`) qualifies for Federal HOH (`us.status.qualifies_hoh = true`) even if the parent did not live with the taxpayer (`us.f1040.l0.dependent.0.lived = false`) and without requiring `us.taxpayer.paid_over_half_home_costs = true`. A federal-only return exports `["f1040", "sch8812"]` cleanly.
   - On California FTB 3532 Line 5 (`ca.ftb3532.person.0.days < 183` for a parent), `crates/t4a-ca-2025/src/hoh.rs` emits `Severity::Unsupported` on `ca.ftb3532.person.0.days` citing `FTB Pub 1540 (2025) p.6, Qualifying Person; FTB 3532 instructions (2025), Part III, Line 5` (since FTB 3532 has no separate checkbox for a parent's separate main home), and `export_pdf` refuses the California package while preserving any existing destination file.
2. **Multiple Support Agreement (`us.person.0.multiple_support_agreement = true`, Form 2120):**
   - [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) p. 9 Table 4 footnote 3 and p. 21: A person claimed under a Multiple Support Agreement cannot qualify a filer for HOH, and Form 2120 is outside supported scope (`Severity::Unsupported` on `us.person.0.relationship` citing `Pub 501 (2025) pp.5-23`; export refused).
3. **Qualifying Relative Gross Income Threshold (`$5,200`):**
   - [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) p. 19 and [FTB Pub 1540 (2025)](https://www.ftb.ca.gov/forms/2025/2025-1540.pdf) p. 8: Setting `us.person.0.gross_income = "5200.00"` disqualifies the parent from QR dependency (`us.dependents.count = 0`, `us.dependents.odc_count = 0`, `us.f1040.l19 = $0`) and HOH in both Federal (`us.status.qualifies_hoh = false`, `us.status.valid = false`) and California (`ca.f3532.check = false`, `Severity::Error` on `us.person.0.gross_income` citing the `$5,200` limit).
4. **Non-HOH Qualifying Relatives (Unrelated 12-month household member & non-cohabiting non-parent relative):**
   - [Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf) p. 10 Table 4 & pp. 18–19 and [FTB Pub 1540 (2025)](https://www.ftb.ca.gov/forms/2025/2025-1540.pdf) p. 4:
     - An unrelated person who lived with the taxpayer all 12 months (`relationship = "other_member_of_household"`, `months_lived_with_taxpayer = 12`, `household_relationship_is_legal = true`) and a non-parent relative who did not live with the taxpayer (`relationship = "grandparent"`, `months_lived_with_taxpayer = 0`) both fail HOH (`us.status.qualifies_hoh = false` and `ca.f3532.check` `Error` when `us.filing_status = "hoh"`).
     - When filing as `single` (`us.filing_status = "single"`), both qualify as a Qualifying Relative dependent (`us.dependents.count = 1`, `us.dependents.odc_count = 1`, `us.f1040.l19 = $500`, `ca.f540.l10 = $475`) and export `["f1040", "sch8812", "f540"]` cleanly.

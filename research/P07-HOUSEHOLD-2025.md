# P07: divorced parent and adult student, TY2025

This is an independent derivation for the synthetic fixture
`fixtures/parity/2025/parity-2025-p07-hoh-divorced-student.toml`, using
registered primary sources, before checking engine totals. It extends the
previously verified filing-status, credit and FTB 3532 specs; no new tax rule
or parameter is introduced. This is a source review, not an independently
supplied comparison PDF or a certification of the entire filing package.

## Evidence and assumptions

The cached PDFs match the SHA-256 values in `research/sources/` for
`irs.p501.2025`, `irs.i1040gi.2025`, `irs.f1040s8.2025`, `irs.i1040s8.2025`, `ftb.p540.2025`,
`ftb.b3514.2025` and `ftb.f3532.2025` (checked 2026-11-09).
FTB 3532's separately registered instructions are `ftb.i3532.2025`.
Page numbers below are the printed page numbers, also the PDF page numbers.

Synthetic assumptions: final divorce before 2025; former spouse absent all year;
filer not claimable by another taxpayer; filer pays more than half the home's
costs. Both unmarried U.S.-citizen children live with the filer all year in the
United States, file no joint return, provide none of their own support and have
no competing claimant or released dependency claim. The son is 21 at year end,
a full-time student for at least five months and not disabled; the daughter is 9.
Both have timely valid identifiers for the claimed benefits. No education or care
expenses, foster-youth credit, itemized deductions, adjustments, other income,
other taxes, estimated payments or refund applied forward. Full-year California
residence and health coverage are confirmed. The fixture's aggregate California
eligibility/count answers are synthetic confirmations, not a separate derivation
of every CalEITC eligibility condition.

## Federal derivation

[Pub 501 (2025)](https://www.irs.gov/pub/irs-prior/p501--2025.pdf), pp.6,8-9,12-16:
final divorce permits unmarried status; home costs and two qualifying children
permit HOH. The student exception applies to the adult son. Neither child
provides over half their own support. Both are dependents; only the daughter is
under 17. This case does **not** exercise Form 8332, shared custody or tiebreakers.

[Form 1040 instructions (2025)](https://www.irs.gov/pub/irs-prior/i1040gi--2025.pdf),
pp.17-20,34,46,52,68, Pub 501 p.25 (standard deduction), and the official Form 1040 line labels:

| Line or worksheet | Independent result |
|---|---|
| 1040 1a / 2b | Wages 24,500 / interest 85 |
| 9, 11a, 11b | 24,500 + 85 = 24,585; no adjustments |
| 12e / 15 | HOH deduction 23,625; taxable income 960 |
| 16 | Tax Table p.68, 950 to under 975, HOH: 96 |
| EIC Worksheet A 1 / 2 | Earned income 24,500; p.52 row 24,500 to under 24,550, non-joint two-child column: 6,905 |
| EIC Worksheet A 3 / 5 / 6 | AGI 24,585; row 24,550 to under 24,600: 6,894; use smaller credit 6,894 |

[Schedule 8812 (2025)](https://www.irs.gov/pub/irs-prior/f1040s8--2025.pdf),
Parts I and II-A: one CTC child gives 2,200; the adult dependent adds 500.
The 2,700 total is below the phaseout threshold and limited to 96 of available
tax on line 14. [Schedule 8812 instructions (2025)](https://www.irs.gov/pub/irs-prior/i1040s8--2025.pdf)
p.4, Credit Limit Worksheet A, takes 1040 line 18 (96), subtracts no other credits
and no Worksheet B adjustment, and supplies 96 to Schedule 8812 line 13.
Remaining credit 2,604; line 16b caps ACTC at 1,700;
15% of (24,500 - 2,500) is 3,300, so ACTC is 1,700. Thus 1040 line 19 = 96,
line 24 = 0, line 27a = 6,894, line 28 = 1,700, line 32 = 8,594.
Withholding is 300, so payments and refund (33/34/35a) are **8,894**.
Schedule EIC is attached for the two qualifying children.

## California derivation

[FTB 540 Booklet (2025)](https://www.ftb.ca.gov/forms/2025/2025-540-booklet.pdf),
pp.12-14,16-18,39-40,69: no income adjustments, so AGI is 24,585.
HOH standard deduction 11,412 gives taxable income 13,173. The p.69 table row
13,151 through 13,250 gives HOH tax 132. Personal exemption 153 and two dependent
exemptions of 475 total 1,103, exhausting that tax; net and total tax are zero.
W-2 box 17 supplies withholding 120.

[FTB 3514 Booklet (2025)](https://www.ftb.ca.gov/forms/2025/2025-3514-booklet.pdf),
pp.4-8,28: Worksheet 3 uses the greater of California earned income 24,500 and
AGI 24,585. Row 24,551 through 24,600, two-child column, gives **349**.
Neither child is under six, so YCTC is zero. Total payments and refund are
120 + 349 = **469** (540 lines 78/97/99/115; line 91 use tax is zero). No refund is applied forward.

[FTB 3532 instructions (2025)](https://www.ftb.ca.gov/forms/2025/2025-3532-instructions.html),
Parts I-III: final decree box 1d, child box 2a, adult son's DOB 03/01/2004,
3a Yes (student under 24), 3b No (not disabled), gross income 0 and 365 days.
Choosing this eligible adult son as the qualifying person is a presentation
choice; the younger child is eligible too. The scenario uses the first eligible
person by default. FTB 540 Booklet p.5 requires the schedule for HOH filers.

## Acceptance and boundaries

Test these amounts through fresh Session entry, calculation, encrypted reopen
and official-form PDF read-back, using synthetic identity only. Exercise the UI
without injecting scenario facts through the test driver. Removal must preserve
survivors' identity and California days and reindex an explicit FTB 3532 selector;
removing the selected person must refuse until reassigned or cleared.

This case does not prove split-custody/8332 support, education expenses,
monthly childcare allocations, dependent-parent exceptions, more than four
household interview entries, extra-row statements, installed-package operation
or human screen-reader acceptance. An independently supplied comparison PDF
remains pending. The existing filing gate and unsupported paths still apply.

The P07 review previously noted output gaps across `f540`, `f3514` and `scheic`.
These household PDF identity and detail bindings have now been completed and validated:
- `forms/2025/scheic.fields.toml`: all 38 widgets on official `f1040sei.pdf` (Lines 1 to 6 for Children 1–3) are mapped with primary source citations to `irs.f1040sei.2025`. Child names (`us.scheic.l1.0..2`), SSNs (`us.scheic.l2.0..2`), and birth year digits (`us.scheic.l3.0..2.digit0..3`) are marked `pii = true`. Lines 4a, 4b (skipped when Line 4a is Yes per `f1040sei` Line 4a instruction), 5, and 6 are mapped. `complete = true` is now set.
- `forms/2025/f540.fields.toml`: Side 2 Line 10 dependent identity fields (`540_form_2003`..`2014`, first name, last name, SSN, relationship) are mapped with `pii = true` and primary source citation to `ftb.p540.2025` p.12. Line 10 count (`540_form_2015`, `ca.f540.l10.count`) is mapped. Claimed dependents are compacted without gaps from nondependent household entries, and inactive dependent rows (>= line 10 count) are cleared on export.
- `forms/2025/f3514.fields.toml`: Part 3 (Qualifying Child Information, Lines 5–12) is mapped for Children 1–3 with `pii = true` on identity fields (`ca.f3514.l5..l7`), DOB (`ca.f3514.l8`), Lines 9a/9b checkboxes with skip-logic, relationship (`ca.f3514.l10`), CA days (`ca.f3514.l11`), and address (`ca.f3514.l12a..12d`).
- `forms/2025/f1040.fields.toml`: dependent relationship text and CTC/ODC checkboxes are bound from claimed household dependents; inactive dependent rows (>= `us.dependents.count`) are cleared.
- `crates/t4a-session/src/export.rs`: `validate_household_export` unconditionally enforces required identity fields (non-empty first/last name, valid 9-digit SSN unless born/died without SSN is confirmed for EIC) and official form capacity limits (Form 1040 <= 4 dependents per Form 1040 p.1; Schedule EIC <= 3 children per Schedule EIC p.1; Form 540 <= 3 dependents per FTB 540 Booklet p.12; FTB 3514 <= 3 children per FTB 3514 Booklet p.4). When limits are exceeded, export is refused with informative diagnostic messages and official source citations.
- Validated with synthetic fixtures in `crates/t4a-session/tests/household_p07.rs` covering widget readback across all four forms and refusal of invalid SSNs, missing names, and excess counts.

The nonstudent transition is also source-derived: at 21 the son no longer meets
the QC age test without full-time student status or disability, but his zero
income, relatedness and full support satisfy the QR tests (Pub 501 pp.12,19-22).
He remains an ODC dependent; only the daughter is an EIC child. IRS p.52's same
AGI row gives one-child EIC 4,132, so the Federal refund becomes 6,132. After the
California qualifying-child count is confirmed as one, FTB p.28's same AGI row
gives 250 and the California refund becomes 370. These are eligibility/count
transitions, not an education-expense or Form 8332 test.

# California FTB 2D Barcode & Paper Fill-In Form Acceptance — TY2025

**Status**: verified (primary source review, 2026-11-26)

| | |
|---|---|
| Jurisdiction | California (`ca`) |
| Author | Antigravity, 2026-11-26 |
| Verifier | Primary source review (FTB Pub 1006, FTB paper/substitute-forms guidance), 2026-11-26 |
| Forms covered | Form 540, Schedule CA (540), FTB 3506, FTB 3514, FTB 3532, FTB 3801, FTB 3885A, FTB 5805, Form 540NR, Schedule CA (540NR) |
| Primary sources | `ftb.p540.2025` (Booklet pp. 20–23, 77); `ftb.blank.f540.2025` (official 2025 Form 540 fillable PDF); FTB [*File by paper*](https://www.ftb.ca.gov/file/ways-to-file/paper/index.html) (updated 01/20/2026); FTB [*Substitute forms*](https://www.ftb.ca.gov/tax-pros/efile/substitute-forms.html) (updated 09/24/2025); FTB Publication 1006 (2025) |
| Research item | `docs/PLAN.md § 5` & `docs/PDF.md` ("whether FTB requires/accepts its 2D barcode on paper 540 and whether filled-and-printed fill-in forms are accepted as-is") |

---

## 1. Publication distinction (FTB Pub 1006 vs. FTB Pub 1098)

1. **FTB Publication 1006** (*California Tax Forms and Related Federal Forms*, `2025-1006-publication.pdf`) is only a cross-reference table mapping California forms/schedules to corresponding federal forms and stating whether a federal schedule may substitute for California. It contains **no** 2D barcode or substitute-form layout rules.
2. **FTB Publication 1098** (*Annual Requirements and Specifications for the Development and Use of Substitute, Scannable, and Reproduced Tax Forms*) — together with Form **FTB 1096** and the **California State Letter of Intent (LOI)** — is the governing technical specification for software-generated substitute returns and 2D barcodes. Per FTB's [*Substitute forms*](https://www.ftb.ca.gov/tax-pros/efile/substitute-forms.html) page (updated 09/24/2025), those specifications and 2D barcode schemas are distributed only to enrolled software developers via the Federation of Tax Administrators (FTA) State Exchange System (SES) after submitting a California State LOI.

---

## 2. Are filled-and-printed official FTB fill-in PDFs accepted as-is without a 2D barcode?

**Yes — when filling and flattening the official FTB-published blank PDFs (`forms/official/2025/f540.pdf`, etc.) without generating an unapproved 2D barcode.** Evidence from FTB's primary publications:

1. **Official FTB Form 540 Booklet (2025), p. 77 (*"How To Get Forms and Publications"*):** Explicitly directs taxpayers to download, fill in, and print official FTB forms from `ftb.ca.gov/forms` for paper submission.
2. **Official FTB *File by paper* guidance (`ftb.ca.gov/file/ways-to-file/paper/index.html`, updated 01/20/2026):** Lists the complete paper-filing requirements — download and print the forms and instructions from FTB, check math and SSNs, sign (photocopied/scanned signature pages accepted under PSB 23.16), attach required federal return & W-2/1099/592-B/593 copies, and mail original printouts to the refund or balance-due PO Box (`942840` or `942867`). Neither Booklet pp. 20–23 nor *File by paper* requires a 2D barcode on taxpayer-printed official FTB forms.
3. **Reserved box semantics vs. software-generated barcodes:** The `"This space reserved for 2D barcode"` area on official FTB downloadable PDFs is reserved for FTB-certified substitute/software packages tested through FTB's Substitute Forms Program (Pub 1098 / LOI / Form FTB 1096 Letter of Approval). Standard downloadable official fill-in PDFs leave that area blank when printed by a taxpayer.
4. **Substitute-form risk avoidance (`docs/PLAN.md § 5`):** `t4a-pdf` does **not** draw substitute forms from scratch and does **not** synthesize unapproved 2D barcodes. It strictly populates and flattens the unaltered official FTB blank PDF (`ftb.blank.f540.2025`, etc.) with `T4AOutputFont` / `T4AUnicodeFont` page content inside the official widget rectangles, leaving the 2D barcode reservation blank and clean.

---

## 3. Production policy for `taxreturn4all`

- **Keep current behavior:** Fill and flatten FTB's official downloadable PDFs with **no** self-generated 2D barcode (`PLAN § 5` and `PDF.md`).
- **Do not add a 2D barcode generator** unless an enrolled organization submits a California State LOI through the FTA State Exchange System (SES), obtains FTB Pub 1098 specs, and passes FTB Substitute Forms Program testing/approval.
- **Note for paper filers:** As FTB notes on *File by paper*, mailed returns without an approved software 2D barcode are processed accurately but take longer to scan/key than e-filed returns.

# Official PDF output (TY2025)

`t4a-pdf` fills the publisher's official AcroForm fields and puts the same generated
appearance content into the original pages when flattening. It does not draw substitute
tax forms. All `116` official blank TY2025 PDFs (`40` federal/CA core blanks + `76` pinned state
DOR/NYS-DTF blanks) are committed in git under `forms/official/2025/` and bundled directly into
desktop installers for 100% offline PDF export; their URLs, edition, and SHA-256 hashes are
registered in `research/sources/*.toml`. The printed 2025 edition was checked against text
extracted from each download, and `crates/t4a-pdf/tests/official.rs` checks hashes, year text, and
presence of fillable fields across all `116` mapped forms. IRS filenames are retained: `f1040s8.pdf`
is Schedule 8812, `f1040sei.pdf` is Schedule EIC, `f1040sse.pdf` is Schedule SE.

## Coverage

“Complete” means every AcroForm widget on every physical page has a semantic id, including
identity, header, checkbox, description and preparer fields. It does not mean the tax
engine computes that form or that an arbitrary combination of supplied values is valid.
All mapped identities have `pii = true`. No taxpayer data was used for development.

| Form | Jurisdiction | Sequence | Mapped widgets / official widgets | Status |
|---|:---:|:---:|---:|---|
| Form 1040 | US | 00 | 199 / 199 | Complete |
| Schedule 1 | US | 01 | 73 / 73 | Complete |
| Schedule 1-A | US | 1A | 54 / 54 | Complete |
| Schedule 2 | US | 02 | 63 / 63 | Complete |
| Schedule 3 | US | 03 | 37 / 37 | Complete |
| Schedule A | US | 07 | 33 / 33 | Complete |
| Schedule B | US | 08 | 72 / 72 | Complete |
| Schedule C | US | 09 | 105 / 105 | Complete |
| Schedule D | US | 12 | 55 / 55 | Complete |
| Form 8949 | US | 12A | 202 / 202 | Complete; 11 transaction rows per part, digital asset boxes |
| Schedule SE | US | 17 | 25 / 27 | Partial; user-entry widgets (excludes two 1-pt constants on lines 7 & 14) |
| Form 2441 | US | 21 | 72 / 72 | Complete |
| Form 5329 | US | 29 | 21 / 75 | Partial; Part I early distribution tax mapped |
| Form 6251 | US | 32 | 62 / 62 | Complete |
| Schedule EIC | US | 43 | 14 / 38 | Partial; Qualifying child 1 identity, SSN, relationship, residency |
| Schedule 8812 | US | 47 | 41 / 41 | Complete |
| Form 8606 | US | 48 | 45 / 45 | Complete; ratio integer/fraction components are text |
| Form 8863 | US | 50 | 77 / 77 | Complete; one summary and repeated Part III student pages |
| Form 8889 | US | 52 | 27 / 27 | Complete |
| Form 8880 | US | 54 | 23 / 23 | Complete |
| Form 8995 | US | 55 | 33 / 33 | Complete |
| Form 2210 | US | 06 | 11 / 199 | Partial; Part I lines 1–9 and Part II required box |
| Schedule E | US | 13 | 71 / 124 | Partial; Part I lines 1a–26 rental real estate & royalties |
| Form 8582 | US | 88 | 19 / 54 | Partial; Part I lines 1a–3, Part II lines 4–9, Part III lines 10–11 |
| Form 8959 | US | 71 | 26 / 26 | Complete |
| Form 8960 | US | 72 | 38 / 38 | Complete |
| Form 7206 | US | 206 | 16 / 16 | Complete |
| Form 1040-V | US | 999 | 15 / 15 | Complete |
| Form 1040-SR | US | 0 | 200 / 200 | Complete |
| Form 4562 | US | 179 | 87 mapped | Partial; depreciation & amortization lines mapped |
| Form 8283 | US | 36 | 117 mapped | Partial; Section A & Section B charity lines mapped |
| California 540 | CA | 00 | 79 / 184 | Partial; identity, filing status, exemptions, lines 10–19, 31–48, 61–78, 91–115 |
| Schedule CA (540) | CA | 01 | 58 / 255 | Partial; identity, Part I additions/subtractions, Part II lines 18–30 |
| Form 540NR | CA | 0 | 121 mapped | Partial; nonresident/part-year lines |
| Schedule CA (540NR) | CA | 1 | 399 mapped | Partial; Part I residency & Part II CA/federal adjustments |
| FTB 3514 | CA | 02 | 22 / 103 | Partial; identity, eligibility questions, lines 2–4, 13–20, 23, 28, 34, 39 |
| FTB 3532 | CA | 03 | 27 / 27 | Complete; Part III name/SSN bind to `id.dependent.N.*` of the chosen person |
| FTB 3506 | CA | 04 | 26 / 97 | Partial; identity, lines 1–10, 12–20, 22–33 |
| FTB 5805 | CA | 05 | 6 / 128 | Partial; Part I lines 1–3, Part II checkboxes, Part III line 13 |
| FTB 3801 | CA | 81 | 19 / 83 | Partial; Side 1 Part I lines 1a–3, Part II lines 4–9, Part III lines 10–11 |
| FTB 3885A | CA | 85 | 6 / 48 | Partial; Part I activity type, Part III line 6, line 7, line 8a/8b |
| Form IT-201 | NY | 00 | 176 / 176 | Complete; pages 1–4 identity, locality, Items A–E, lines 1–82, line 84 amount |
| Form IT-203 | NY | 00 | 246 / 246 | Complete; pages 1–4 identity, locality, Items A–H, lines 1–70, lines 71–86 |
| Form IT-2 | NY | 01 | 12 / 12 | Complete; 2 W-2 stubs (Box a, b, c1, 1, 16a, 17a) |
| Form IT-1099-R | NY | 02 | 12 / 77 | Partial; 2 1099-R statement stubs (payer name, EIN, Box 1, 2a, 14) |
| Form IT-196 | NY | 196 | 56 / 68 | Partial; pages 1–3 identity, lines 1–49 New York Itemized Deductions |
| Form IT-213 | NY | 13 | 11 / 67 | Partial; identity, lines 1–9 Empire State Child Credit |
| Form IT-214 | NY | 14 | 28 / 64 | Partial; identity, lines 1–6 eligibility, lines 7–17 real property tax, line 18–33 credit |
| Form IT-215 | NY | 15 | 13 / 68 | Partial; identity, lines 1–5, 6–17 NYS/NYC Earned Income Credit |
| Form IT-216 | NY | 16 | 18 / 62 | Partial; identity, line 1 eligibility, lines 2–14 NYS/NYC Child and Dependent Care Credit |
| Form IT-225 | NY | 225 | 95 / 121 | Partial; pages 1–2 identity, Schedule A lines 1a–9 additions, Schedule B lines 10a–18 subtractions |
| Form IT-203-B | NY | 234 | 116 / 116 | Complete; pages 1–3 identity, Schedule A lines 1–19, Schedule B lines 20–28, Schedule C lines 1–9 |
| Form IT-203-ATT | NY | 243 | 121 / 121 | Complete; pages 1–2 identity, Schedule A lines 1–18, Schedule B lines 1–22, Schedule C lines 23–34 |
| Form IT-272 | NY | 27 | 8 / 38 | Partial; identity, lines 1–7 College Tuition Credit |
| Form Y-203 | NY | 203 | 69 / 75 | Partial; pages 1–2 identity, lines 1–6 wages, Schedule A Allocation of wage and salary income |
| Form IT-112-R | NY | 112 | 65 / 65 | Complete; pages 1–2 identity, Part 1 lines 1–22, Part 2 lines 23–28, Part 3 lines 29–34, Part 4 lines 35–37 |
| Form IT-201-ATT | NY | 241 | 40 / 122 | Partial; pages 1–2 identity, Part 1 lines 1–18 other NYS credits, Part 2 lines 19–32 other NYC/Yonkers taxes |
| Form IT-360.1 | NY | 360 | 143 / 143 | Complete; pages 1–3 identity, Part 1 lines 1–23, Part 2 lines 24–47, Part 3 lines 48–60, Part 4 lines 61–74 |
| Form IT-209 | NY | 209 | 32 mapped | Partial; Claim for Noncustodial Parent New York State Earned Income Credit |
| Form IT-2105.9 | NY | 59 | 60 mapped | Partial; Underpayment of Estimated Tax by Individuals and Fiduciaries |
| Form IT-227 | NY | 227 | 39 / 39 | Complete; New York State Voluntary Contributions |
| Form IT-201-V | NY | 999 | 12 / 12 | Complete; payment voucher identity and line 1 amount |

### Additional State Field Maps (Batches 1–6: 45 Maps Across 35 States)

Beyond US (`31`), CA (`10`), and NY (`21`), `forms/2025/` contains `45` official state DOR field
maps across `35` states (`research/cache/*.pdf` or `$T4A_CACHE_DIR`), all exported and flattened
through `t4a-session`:

- **Batch 1–2:** `co_dr0104`, `il1040`, `in_it40`, `ma_form1`, `md502`, `mn_m1`, `or40`, `pa40`,
  `ut_tc40`, `va760`
- **Batch 3:** `ar1000f`, `az140`, `id40`, `ks_k40`, `ky740`, `la_it540`, `mo1040`, `ms_80_105`,
  `ne_1040n`, `oh_it1040`
- **Batch 4:** `hi_n11`, `nj_1040`, `ok_511`, `ri_1040`, `ri_sch_m`, `vt_in111`, `wi_form1`
- **Batch 5:** `dc_d40`, `dc_schi`, `dc_schs`, `de_pitres`, `de_pitrss`, `ga_f500`, `ia_1040`,
  `nd_nd1`
- **Batch 6:** `al_f40`, `mi_mi1040`, `mi_sch1`, `mi_schedulew`, `mi_f4884`, `mt_f2`, `mt_sch1`,
  `nc_d400`, `nc_schs`, `nc_scha`

The 6 remaining TY2025 income-tax jurisdictions (`ct`, `me`, `nm`, `pr`, `sc`, `wv`) are documented
in [`research/STATE-PDF-BATCH5-AUDIT-2025.md`](../research/STATE-PDF-BATCH5-AUDIT-2025.md) (`5`
publish flat print-only PDFs with `0` AcroForm widgets; `me` returns HTTP 403 on automated downloads).

The California maps cover all currently implemented engine lines and rules. Their ordering
keys (`00`, `01`, `02`, `03`, `04`, `05`, `81`, `85`, plus `540NR`/`Sch CA NR`) represent
California package attachment sequence. FTB barcode and paper acceptance research in PLAN §5
remains open.

The New York maps cover NY-1 through NY-7. All `116` official TY2025 blanks (including NY and state
DOR fill-in PDFs) are bundled in `forms/official/2025/` and checked offline by SHA-256
(`research/cache/` or `$T4A_CACHE_DIR` remain optional fallbacks during development). All `116`
TY2025 field maps (`31` US, `10` CA, `21` NY, and Batch 1–6 state maps) are integrated into
`t4a-session` export and embedded into `t4a-extract` classification and extraction.

Note on TY2026: `t4a-session` refuses TY2026 PDF export until final 2026 agency forms are published
and mapped. To diff a `forms/2025/*.fields.toml` map against a newly released 2026 blank PDF and
generate an unverified `year = 2026`, `complete = false` draft, run:

```sh
cargo xtask pdf-migrate <old-map.fields.toml> <new-blank.pdf> [--year 2026] [--source <id>] [--pdf <filename>] [--write <out.fields.toml>] [--json]
```

## Mapping format and coordinate contract

Each `forms/2025/<form>.fields.toml` records `form`, `jurisdiction`, `year`, source-registry
id, repository-relative PDF path, attachment `sequence` string, and `complete` flag.
`sequence` preserves the official suffix: `1A` follows `01`; `12A` follows `12`. 1040
uses `00`. Stable sorting preserves caller order among multiple copies of the same form.

Each `[[fields]]` has `id`, fully qualified `field`, `kind`, one-based physical `page`,
`rect = [left, bottom, right, top]` in PDF points, and an explicit `pii` boolean. Checkbox
entries also record the publisher's `on_value`. Rectangles are PDF user-space coordinates,
with origin at the bottom left, before display rotation; they are not OCR pixels or
top-left screen coordinates. A flattened-printout extractor must transform coordinates
for page rotation/scaling and must skip every entry flagged `pii`.

Ids use CONVENTIONS' line and subcolumn syntax. The PDF layer reserves `l0` for unnumbered
headings and checkboxes (for example `us.f1040.l0.filing.single`). Repeated table rows use
zero-based segments after the line (`us.schb.l1.0.payer`, `us.f8949.short.l1.0.d`). Parts
that repeat printed line numbers put a part segment before `l`, such as `short`/`long`
on 8949. Multiple copies are separate `fill` calls; the caller owns the instance-to-facts
binding. Identity fragments use `id.taxpayer.name.first`, `id.taxpayer.name.last`, etc.
The engine must use the actual 2025 1040 line ids (`l11a`, `l11b`, `l12e`, `l13a`, `l13b`),
not carry older editions' line numbers into these maps.

Kinds are `money-dollars`, `money-cents`, `text`, `checkbox`, `ssn`, `date`. Whole-dollar
values use integer rounding through the same half-away-from-zero convention as Money;
`money-cents` keeps two decimal places. Neither emits dollar signs or grouping commas.

### Number and Negative Amount Formatting

Field maps specify `negative` formatting per field where required by official instructions:
- `minus` (default): Emits leading minus sign `-`. Used for general negative dollar amounts
  where forms do not prescribe parentheses.
- `parentheses`: Emits `(1234)` or `(1234.56)`. Specified for fields where IRS or FTB instructions
  explicitly instruct to enclose losses or negative adjustments in parentheses:
  - Form 8949 Part I and Part II Columns (g) (amount of adjustment) and (h) (gain or loss):
    *IRS Form 8949 Instructions (2025)*: "If the adjustment is a negative amount, enter it in parentheses."
    and "If the result is a loss, enter the amount in parentheses."
  - California Form 540 line 18 (and line 15):
    *FTB Form 540 Booklet (2025)*: "If the result is less than zero, enter the amount in parentheses."
- `preprinted-parentheses`: Emits the absolute magnitude inside the form's preprinted parentheses:
  - Schedule 1 line 8a (Net Operating Loss): form preprints `(          )`
  - Form 6251 line 2b (Alternative tax net operating loss deduction): form preprints `(          )`

Dates and ratio fragments are already formatted strings supplied by the caller. SSNs
are normalized to nine digits; comb fields (including 1040 SSN, routing and account fields)
space characters to match the official boxes while retaining one string in the text layer.

## API and Filing Package Assembly

```rust,ignore
let map = FieldMap::parse(&std::fs::read_to_string(map_path)?)?;
let editable = fill(lopdf::Document::load(pdf_path)?, &map, &values)?;
let before_flatten = read_values(editable.document(), &map)?;
let printed = editable.flatten()?;
let package = assemble("us", vec![printed], &Cover {
    mailing_address: researched_address_lines,
    attachments: researched_attachment_instructions,
})?;
```

`values` is a `BTreeMap<String, Value>`: `Money(Money)`, `Text(String)` or `Checkbox(bool)`.
Unknown ids, type mismatches, maximum-length violations, multiple selections in an actual
radio group, unsupported glyphs and text that cannot fit fail explicitly. Inputs must be
official blanks; existing nonblank `/V` values are rejected. Fields omitted by the caller
stay blank. All fields in a complete map can be filled; `complete` is checked against the
PDF, not trusted as a label. Flattening removes every widget and the AcroForm, strips XFA
and invalidated permissions, prunes unreachable objects, and preserves other annotations.
Before flattening, generated `/AP` streams and `/V` values are available for round trips.

The default renderer uses PDF's standard Courier font with `WinAnsiEncoding` (printable ASCII plus
the CP1252 / Latin-1 WinAnsi character set, keeping standard forms compact). When
`FillOptions { unicode_font: Some(&font) }` is supplied to `fill_with_options` or
`assemble_with_options`, any non-WinAnsi field value (e.g., CJK or Cyrillic scripts) automatically
upgrades to an embedded TrueType/CID (`CIDFontType2` + `Identity-H` + `/ToUnicode` CMap) font via
`UnicodeFont`, failing explicitly only on control characters or glyphs absent from the font. Multi-line
wrapping, signatures, and arbitrary XFA-only documents remain unsupported. It shrinks text down to a
minimum of 5 points and refuses overflow. Pixel-for-pixel font rasterization across viewers is not
promised; the positions and printed content no longer depend on a viewer regenerating AcroForm appearances.

### Paper Filing Package Assembly and CLI

Paper returns are assembled through the session API:
```rust,ignore
let resp = session.export_pdf(ExportPdfRequest {
    path: "output.pdf".to_string(),
})?;
```
And via the CLI:
```sh
cargo run -p t4a-cli -- pdf <scenario.toml> --out <file.pdf>
```

Assembly rules:
1. **Jurisdiction Separation & Covers**: Federal and each selected state package receive a dedicated
   cover page specifying official DOR/FTB/NYS-DTF/IRS mailing addresses (refund vs. payment where
   applicable), filing instructions, and the inventory of enclosed forms (`export_cover`).
2. **Official Attachment Sequence Ordering**: Within each jurisdiction, forms are sorted strictly
   by their official sequence numbers (`us.f1040` sequence 00, Schedules 1–3 sequences 01–03,
   Schedule C sequence 09, Schedule D sequence 12, Schedule SE sequence 17, Form 8995 sequence 55,
   Form 1040-V sequence 999; California 540 sequence 00 through FTB 3885A sequence 85; NY and the
   mapped Batch 1–6 states in DOR order). Official blanks load offline from `forms/official/2025/`
   (falling back to `research/cache/` or `$T4A_CACHE_DIR` only if absent).
3. **Attachment Triggers**: Forms and schedules are attached only when required (`form_required`):
   - Schedule A is included when the taxpayer itemizes (`f1040.l12 == scha.l17`).
   - Schedules 1, 2, and 3 are included when their parent lines on Form 1040 are non-zero.
   - Form 1040-V / IT-201-V is included when a balance is due or payment is enclosed.
   - FTB 3532 is included on every California head-of-household return (FTB 540 Booklet (2025) p.5).
   - Schedule CA (540) is included when CA additions/subtractions exist or itemized deductions exceed standard deduction.
4. **State Return Federal Form 1040 Copy Attachment**: When a state requires a copy of the federal return (`state_federal_copy_policy` in `crates/t4a-session/src/export.rs`), `export_pdf_bytes_impl` clones all non-voucher federal forms (`f1040` and active schedules, excluding `f1040v`) in statutory attachment order behind that state's assembled return:
   - **CA (`ftb.p540.2025` p. 23 & `ftb.p540nr.2025`):** Always appended behind Form 540NR; appended behind full-year Form 540 when any federal form/schedule beyond Schedule A or B is filed (Schedule A only when CA itemizes while federal takes the standard deduction; omitted with an FTB p. 23 note when only Form 1040/A/B are filed).
   - **Always-attach states:** `AL`, `DE`, `IA`, `ID`, `MN`, `MS`, `MT`, `ND`, `NE`, `OR`, `VT`, `WI`.
   - **Conditional states:** `OK` (OK AGI != Federal AGI), `KY` (Schedule C or E filed), `KS`/`NC` (out-of-state mailing address), `MO` (Form MO-WFTC claimed).

## Remaining work

- FTB 2D barcode and paper fill-in acceptance research (`PLAN § 5`) is completed in
  [`ftb-barcode-paper-acceptance.md`](../research/specs/2025/ca/ftb-barcode-paper-acceptance.md):
  official FTB fill-in PDFs printed without a 2D barcode are accepted by mail; unapproved 2D
  barcodes must not be generated without an FTB Substitute Forms LOI / Pub 1098 approval.
- Expand visual regression coverage to all mapped forms across multiple PDF viewers and physical prints.
- Wire an optional bundled/system `UnicodeFont` selector into `Session::export_pdf_bytes` when non-WinAnsi identities are present.

## Credit-form export requirements

Session export binds the Form 8863 `student` mapping segment to each active
`us.f8863.<n>` instance. It prints page 1 once and repeats the official page 2 for
each student (i8863 2025 p.8). Identity fields bind to `id.edu.student.<n>.*`;
split SSN/EIN fields preserve text and leading zeroes. Ratios and Yes/No widgets
are populated from canonical engine values. This map is complete, including the
line-7 restriction box; it does not implement additional-institution statements.

Form 2441 uses `us.dcare.provider_count`, provider amounts/household-employee
answers, and `us.dcare.qp.<n>.expenses_paid_2025` / `.over12_disabled` for up to
three rows of each kind. Provider identity is `id.provider.<n>.*`; qualifying
person identity is `id.careperson.<n>.first`, `.last`, `.ssn`. For credit claims,
printed qualifying-person expenses must sum to the aggregate net expense input.
Boxes A/B, line 8's decimal and line 22 Yes/No are bound to engine facts.

Credit export refuses unresolved credit diagnostics, missing identity/institution/
provider answers, incomplete qualifying-person rows, and unimplemented statement
cases. These checks occur before the output file is created. No-provider,
missing-identifier/due-diligence and additional-row statement paths require more
work. `t4a-extract` embeds all `107` TY2025 US, CA, NY, and Batch 1–6 state form maps.

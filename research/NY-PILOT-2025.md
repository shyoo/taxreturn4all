# New York pilot (Phase 4) — TY2025 plan

Owner decision (t1338, 2026-11-11): the Phase 4 state pilot is **New York**. This file is the
plan and the scope record for that pilot. Current state still lives in [HANDOFF.md](../HANDOFF.md).
The roadmap item is [docs/NEXT_STEPS.md §4](../docs/NEXT_STEPS.md).

Nothing here is a tax rule. Every amount and formula goes into a spec under
`research/specs/2025/ny/` with a citation into a registered source, and is checked by a second
agent before code relies on it (docs/CONVENTIONS.md#citations).

## 1. Why New York exercises `StateModule` beyond California

Facts below are from the cached `nys.it201i.2025` (IT-201-I) and `nys.blank.it201.2025`.

- **Local taxes on the state form.** Form IT-201 carries New York City resident tax
  (lines 47–53, plus NYC credits on lines 64 and 69–70a), Yonkers surcharges/earnings tax
  (lines 55–57) and the MCTMT (lines 54a–54e) on the same return (IT-201-I pp.13–18, 20–21).
  California has no equivalent, so this is the first time a state return holds several taxing
  jurisdictions.
- **Residency items that drive local taxes.** Items D2 (Yonkers living quarters/months),
  E (NYC living quarters/days, left blank by full-year NYC residents) and F (NYC months)
  (IT-201-I p.5).
- **Mandatory non-money entries.** County of residence and school district name/code are
  required for every filer (IT-201-I p.4); line 59 sales/use tax must be 0, not blank, when
  none is owed (IT-201-I p.19).
- **Tax computation.** Tax Table only when NYAGI ≤ $107,650 and taxable income < $65,000;
  rate schedule otherwise; a separate tax computation for NYAGI over $107,650
  (IT-201-I p.12, pp.33–39). The table is the HTML source `nys.taxtables-it201.2025`.
- **Paper package.** IT-201 plus Form IT-2 (W-2 summary) and IT-1099-R where applicable;
  federal W-2/1099-R are *not* sent; two Albany PO boxes depending on payment (IT-201-I p.26).
- **Export is California-shaped today.** `crates/t4a-session/src/export.rs` has ~41 `"ca"`
  literals: per-form attach triggers, `us`/`ca` ordering, a `ca_printed` bucket, the CA cover,
  and the federal "Where do you file" row known only for CA. `crates/t4a-pdf/src/fields.rs:238`
  accepts only `us`/`ca` maps; `crates/t4a-cli/src/entry_sheet.rs` names only California.
  `crates/t4a-extract/src/output.rs` already accepts `ny`.

## 2. Sources (registered in `research/sources/ny-2025.toml`)

Publisher `NYS-DTF` was added to `xtask` and docs/CONVENTIONS.md. 21 sources are cached and
hashed, including the HTML tax-table page; a fresh download of that page reproduces its hash.
They cover IT-201-I, the NYS/NYC tax tables, blank IT-201 / IT-201-ATT / IT-2 / IT-1099-R, and
forms with instructions for IT-225, IT-196, IT-213, IT-214, IT-215, IT-216, IT-272, plus
Pub 95-T. Later increments register what they need (IT-201-V, school-district list, Pub 75).

## 3. Oracles

- No public NYS answer key was found. Pub 95-T (`nys.pub95t.2025`) says NYS ATS scenarios
  are "posted separately" with calculation lines missing; none were linked from the public
  software-developer page on 2026-11-11.
- So NY ground truth is **independently hand-derived synthetic scenarios** documented by IT-201
  line number from the cached sources, written before (and without) running the engine, as in
  P07–P10.

## 4. Scope of the first increment (NY-1)

**Supported:** full-year New York State resident on Form IT-201, outside NYC and Yonkers, with
no MCTMT liability.

- Header/items: filing status (federal status, with the IT-201-I p.4–5 exceptions
  Unsupported), items B, C, D1, D2 = No, E, F blank, G none, H dependents.
- Lines 1–19 from the federal return (line 1 equals federal Form 1040 line 1z; whole
  dollars; line 19 never blank — IT-201-I p.7).
- Additions 20–24 and subtractions 25–32: only lines the spec can cite without IT-225
  (e.g. line 20 non-NY state/local bond interest, 21 414(h), 25 taxable state refunds,
  26 NYS/local government and federal government pensions, 27 taxable Social Security, 28 U.S. obligation interest,
  29 pension/annuity exclusion, 30 NY 529 contributions — final list set by the spec).
  Lines 23/31 (IT-225 modifications) and line 22 are Unsupported when non-zero.
- Line 34 standard deduction only (IT-196 itemized is Unsupported in NY-1); line 36
  dependent exemptions; lines 37–38.
- Lines 39–46: NYS tax (table, rate schedule, >$107,650 computation), household credit
  (line 40); resident credit (41) and IT-201-ATT credits/taxes (42, 44) Unsupported if used.
- Lines 47–58: NYC, Yonkers and MCTMT → explicit Unsupported diagnostics when the residency
  answers or self-employment facts say they apply.
- Line 59 sales/use tax: user-entered amount (zero allowed, blank not allowed). Line 60
  voluntary contributions Unsupported when non-zero.
- Payments: NYS withholding (W-2 state box for NY, 1099-R, 1099-G), estimated payments;
  refundable credits (63–71) Unsupported when claimed. Lines 72–80 refund/owed; line 81
  penalty Unsupported (IT-2105.9) unless the spec cites a safe default.
- Output: IT-201 and IT-2 on the official fill-in PDFs, NY cover page with the IT-201-I
  p.26 mailing addresses, encrypted save/reopen, extractor page IDs (`201001250094`…).

**Later increments, in order:** NY-2 NYC resident tax and NYC household/school/EIC credits;
NY-3 refundable credits (IT-213, IT-215, IT-216, IT-214, IT-272); NY-4 IT-196 itemized and
IT-225 modifications; NY-5 Yonkers and MCTMT; NY-6 IT-203 part-year/nonresident.

## 5. Owner decisions on open questions (2026-11-13)

1. **Substitute-form rules (Pub 75):** **Resolved (t1338, 2026-11-13).** Proceed with filling the Department's official public fill-in PDFs (`0094` code) for the Phase 4 pilot rather than NACTP 2D barcode substitute forms, with clear cover/advisory guidance that `taxreturn4all` prepares paper returns only.
2. **Bundling NYS PDFs:** **Resolved (t1338, 2026-11-13).** Do **not** commit or bundle NYS PDF binaries under `forms/official/2025/` given the `tax.ny.gov` copyright notice (`nys.copyright.2013`). Instead, NY field maps (`forms/2025/it201.fields.toml`, `forms/2025/it2.fields.toml`, etc.) reference the downloaded cache paths under `research/cache/nys.blank.*.pdf` (fetched on demand from `tax.ny.gov`).
3. **NYC timing:** NY-1 leaves NYC Unsupported to keep the first increment small; a large share of NY filers live in NYC, so NY-2 follows directly.

## 6. Work plan and delegation

Pieces go to the low tier, each on its own branch, and are reviewed and merged by the
coordinator. Branches do not see each other, so dependent work waits for a merge.

| Wave | Piece | Output | Depends on |
|---|---|---|---|
| 1 | A. IT-201 NY-1 spec | `research/specs/2025/ny/it201.md` (unverified) | — |
| 1 | B. Hand-derived NY-1 scenarios | `research/NY1-SCENARIOS-2025.md` | — |
| 1 | C. Jurisdiction-neutral export | `StateModule` export hooks; CA triggers/cover moved into `t4a-ca-2025`; no behavior change | — |
| 1 | D. NY paper-filing research | `research/specs/2025/ny/paper-filing-ny.md`; Pub 75 registered or reported missing | — |
| 2 | E. Independent spec verification | Verifier row + fixes in `it201.md`; scenario cross-check | A, B merged |
| 3 | F. `t4a-ny-2025` crate | Rules, interview, registration, fixtures from B | E, C merged |
| 4 | G. IT-201/IT-2 PDF maps and export | Field maps, export, session/PDF round-trip tests, extractor IDs | F merged; Q1/Q2 answered |

### Wave 1 outcome (t1340–t1343, merged 2026-11-12)

All four pieces were reviewed and merged. Coordinator corrections on merge: N1–N4 item D1/D2
labels (D1 is the foreign-account question, D2 is Yonkers), uncited NY Tax Law references
replaced with IT-201-I citations, an uncited year-over-year claim removed from the spec, and the
paper-filing report's "recommended" bundling option neutralized pending the owner.

Checklist for wave 2 (independent verification), beyond re-deriving every spec row:
- school district codes in N1–N4 (011, 556, 073, 541) are not cited to a registered source;
  register the NYS school-district list or replace them with placeholders;
- the spec's W-2/1099 state facts (`ny.w2.*.box17`, etc.) must align with the existing federal
  document model before the crate uses them;
- worksheets 1–6 and 11–16 (MFJ/HOH) were not spot-checked by the coordinator;
- line 81/82 and IT-2/IT-1099-R handling in the spec against IT-201-I pp.21–24.

Owner questions §5.1 and §5.2 now have evidence in `research/specs/2025/ny/paper-filing-ny.md`:
Pub 75 covers vendors producing substitute forms and is silent on filling the Department's
fill-in PDFs; the tax.ny.gov copyright notice requires written authorization to reproduce its
material.

### Wave 2 outcome (t1345, merged 2026-11-12)

Independent verification of `research/specs/2025/ny/it201.md` and `research/NY1-SCENARIOS-2025.md`
against cached `nys.blank.it201.2025.pdf`, `nys.it201i.2025.pdf`, and `nys.taxtables-it201.2025.htm`:
- Restored Form IT-201 Page 2 Line 12 ("Rental real estate included in line 11", excluded from Line 17 sum)
  and realigned lines 13–19 and Line 27 (`ny.it201.l15`).
- Confirmed Page 3–4 line numbering for lines 47–62 (`l50`..`l54e`, `l58`, `l61`, `l62`).
- Aligned fact IDs with engine conventions (`id.*` identity facts, `us.f1040.l11b`, `us.f1040.itemizes`,
  `us.dependents.count`, and `us.w2.*` / `us.1099-r.*` / `us.1099-g.*` / `us.w2g.*` withholding filtered by `"NY"`).
- Verified all 1,302 rows (3,906 cells) of `nys.taxtables-it201.2025.htm`, all 9 brackets per status on p.33,
  Household Credit Tables 1–3, and all 16 Tax Computation Worksheets (pp.34–39).
- Confirmed N1–N4 scenario math and labeled school district names/codes as synthetic user-entered strings.

### Wave 3 outcome (t1347, merged 2026-11-13)

Implemented `crates/t4a-ny-2025` (`NewYork2025`) and registered it in `crates/t4a-session`:
- `params.toml` and `src/lib.rs`: all statutory parameters with source citations; interval-midpoint NYS Tax Table verified against all 1,302 rows (`tests/data/tax-table-2025.csv`) of `nys.taxtables-it201.2025.htm` with zero discrepancies; NYS Rate Schedules; Tax Computation Worksheets 1–16; and Household Credit Tables 1–3.
- `src/rules.rs`: full computation graph for Form IT-201 lines 1–84, Items A–H, Line 22 7-line 529 basis recovery worksheet, Line 29 pension exclusion, Line 30 529 deduction, NY state withholding filter across W-2 / 1099-R / 1099-G / W-2G, `ny.scope` boundary and validation diagnostics, `form_required` (`it201`, `it2`, `it1099r`, `it201v`), and `export_cover` (`PO BOX 15555, ALBANY NY 12212-5555` with payment; `PO BOX 61000, ALBANY NY 12261-0001` without payment per `IT-201-I p.26`).
- `tests/ny1_scenarios.rs`: scenarios N1–N4, Worked Examples 1–2, Worksheets 1–16, Household Credit Tables 1–3, Line 22 basis recovery, export cover hooks, and unsupported/error diagnostics.

### Wave 4 outcome (Piece G, 2026-11-13)

Implemented New York TY2025 PDF field maps, page classification, extraction, session PDF export, and round-trip extraction tests:
- `forms/2025/it201.fields.toml`: 176 mapped fields covering Pages 1–4 identity, locality (`.l0.`), Items A–E, and numbered lines 1–82 and 84 amount. Points to `research/cache/nys.blank.it201.2025.pdf` (not committed).
- `forms/2025/it2.fields.toml`: 12 mapped fields covering W-2 stubs 0 and 1 (Box a, b, c1, 1, 16a, 17a). Points to `research/cache/nys.blank.it2.2025.pdf`.
- `forms/2025/it201v.fields.toml`: 12 mapped fields covering payment voucher identity and line 1 amount. Points to `research/cache/nys.blank.it201v.2025.pdf`.
- `crates/t4a-pdf`: updated identity regex in `FieldMap::validate` to allow underscores (`[a-z0-9_]`) for banking identifiers (`id.refund.routing_number`, `id.refund.account_number`); updated `fill.rs` to format 8-digit dates (MMDDYYYY) and 9-digit text fields (stripping hyphens for EINs); verified official blank test handles NY sources in `ny-2025.toml`.
- `crates/t4a-extract`: classified Form IT-201 (pages 1..=4), IT-2 (page 1), and IT-201-V (page 1) via official DTF scanlines (`201001250094`..`201004250094`, `102001250094`, `0401250094`/`040001250094`) and distinctive page headers; added `it201`, `it2`, and `it201v` to `EMBEDDED_MAPS` and singleton deduplication; updated `test_classify_all_twenty_two_official_forms` to verify all 26 official forms.
- `crates/t4a-session`: wired PDF loading fallback to repo root cached blanks; implemented NY dependent row filtering (up to `ny.it201.item_h.count`); resolved multi-page identity suffixes (`.page2`, `.page3`, `.page4`); implemented Form IT-201-I p.11 Line 37/38 blanking when Line 36 > Line 35 and lines are $0.
- `crates/t4a-session/tests/ny_export.rs`: integration tests for Scenario N1 (refund -> `f1040`, `it201`, `it2`; encrypted save/reopen; cover with `PO BOX 61000`; round-trip extraction of lines 1, 33, 34, 39, 72, 77, and IT-2 stub 0 lines 1, 17a) and Scenario N3 (balance due -> `f1040`, `f1040v`, `it201`, `it2`, `it201v`; cover with `PO BOX 15555`; round-trip extraction of lines 39, 80, and IT-201-V line 1).

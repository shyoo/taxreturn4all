# Batch 5 Official TY2025 State PDF Audit & Mapping (`15` Jurisdictions)

Audit of the 15 remaining income-tax jurisdictions for TY2025 official PDF exportability:
`al`, `ct`, `dc`, `de`, `ga`, `ia`, `me`, `mi`, `mt`, `nc`, `nd`, `nm`, `pr`, `sc`, `wv`.

## Summary

- **Mapped in Batch 5 (`5` jurisdictions, `8` `.fields.toml` maps):**
  - `dc`: `dc_d40` (`dc-otr.d40_fillable.2025`), `dc_schi` (`dc-otr.schi_fillable.2025`), `dc_schs` (`dc-otr.schs_fillable.2025`)
  - `de`: `de_pitres` (`dedor.pitres.2025`), `de_pitrss` (`dedor.pitrss.2025`)
  - `ga`: `ga_f500` (`gador.f500_fillable.2025`)
  - `ia`: `ia_1040` (`ia-dor.ia1040_fillable.2025`)
  - `nd`: `nd_nd1` (`nd-stc.nd1.2025`)
- **Unblocked & Mapped in Batch 6 (`4` jurisdictions, `10` `.fields.toml` maps via `t4a_pdf::load` / `fill` encryption fixes):**
  - `al`: `al_f40` (`aldor.f40_fillable.2025`) — stale `/Encrypt` trailer stripped after empty-password decryption (`crates/t4a-pdf/src/load.rs`, `fill.rs`).
  - `mi`: `mi_mi1040`, `mi_sch1`, `mi_schedulew`, `mi_f4884` (`mi-treasury.*.2025`) — Adobe 127-byte `/O` and `/U` zero-padding normalized in place to 48 bytes before `lopdf` `/V 5 /R 6 /AESV3` decryption (`crates/t4a-pdf/src/load.rs`).
  - `mt`: `mt_f2`, `mt_sch1` (`mtdor.f2.2025`, `mtdor.sch1.2025`).
  - `nc`: `nc_d400`, `nc_schs`, `nc_scha` (`nc-dor.d400*.2025`).
- **Remaining Unfillable / Unavailable (`6` jurisdictions):**
  - `ct`, `nm`, `pr`, `sc`, `wv`: Flat print-only PDFs (`0` AcroForm widgets; PR Hacienda explicitly notes paper Form 482 is informative-only / SURI e-file; WV Tax Division does not publish fillable TY2025 IT-140 PDFs).
  - `me`: Official `www.maine.gov` `memrs.*` PDF URLs return `HTTP 403` (WAF / bot block on automated fetches).

`export_cover` (with DOR-cited TY2025 mailing addresses and assembly/payment instructions) is implemented for all `6` jurisdictions whose `StateModule` forms were mapped or staged (`al`, `dc`, `de`, `ga`, `ia`, `nd`), and `form_required` was added to `ga` and `ia` (the other four already had `form_required`).

---

## Jurisdiction-by-Jurisdiction Disposition

| State | Disposition | Source ID(s) | Form Map(s) | Pages / Widgets | Notes / Wave 4 Blocker |
|---|---|---|---|---|---|
| **AL** | Blocked (`t4a-pdf` `/Encrypt` trailer bug) | `aldor.f40_fillable.2025` (newly discovered & pinned); `aldor.f40.2025` (flat) | Staged cover + `form_required` in `al.rs`; `.fields.toml` withheld | 45p / `2,846` widgets (`aldor.f40.2025`: 2p / `0`) | Non-XFA `/AcroForm` encrypted with `/V 4 /R 4 /CFM /V2`. `inspect` and `fill` succeed, but `save_to` preserves a stale `/Encrypt` trailer on decrypted output, causing `Document::load_mem` + `read_values` in `official.rs:260` to fail with `Invalid("map geometry/name mismatch: id.taxpayer.ssn")`. |
| **CT** | Flat / Print-Only | `ctdrs.f1040.2025` (and all 11 cached `ctdrs.*.2025.pdf` files) | — | 4p / `0` widgets (`xfa=null`) | No fillable TY2025 Form CT-1040 AcroForm PDF published on `portal.ct.gov/DRS`; official TY2025 PDFs are flat print forms (myconneCT online filing). |
| **DC** | **Mapped in Batch 5** | `dc-otr.d40_fillable.2025`, `dc-otr.schi_fillable.2025`, `dc-otr.schs_fillable.2025` (newly discovered & pinned; print editions `d40`, `schi`, `schs` had `0` widgets) | `forms/2025/dc_d40.fields.toml`, `forms/2025/dc_schi.fields.toml`, `forms/2025/dc_schs.fields.toml` | D-40: 3p / `120`; Sch I: 1p / `30`; Sch S: 2p / `103` (`xfa=null`) | End-to-end refund (PO Box 96145) and balance-due (PO Box 96169, DC Treasurer) tests pass (`d40` + `schi`). `dc_schs.fields.toml` maps header + Dependents #1–#4 (`id.*`) on p.1 and header on p.2 (`dc.schs.g1.*` node names omit `l<digits>` required by `FieldMap::validate`). |
| **DE** | **Mapped in Batch 5** | `dedor.pitres.2025`, `dedor.pitrss.2025` (cached) | `forms/2025/de_pitres.fields.toml`, `forms/2025/de_pitrss.fields.toml` | PIT-RES: 4p / `198`; PIT-RSS: 3p / `209` (`xfa=null`) | Uses Column B widgets (`ln01ColB`..`ln47ColB`) for Status 1/2/3/5 (Status 4 Combined Separate is out of Tier 1 scope). `de_pitrss.fields.toml` maps taxpayer header IDs on pp.1–3 when EITC requires PIT-RSS. End-to-end refund (P.O. Box 8710) and balance-due (P.O. Box 508) pass. |
| **GA** | **Mapped in Batch 5** | `gador.f500_fillable.2025` (newly discovered & pinned; `gador.f500.2025` was flat `0` widgets + `/V 5 /R 6`) | `forms/2025/ga_f500.fields.toml` | 28p / `676` widgets (`xfa=null`) | Official DOR FillableForms edition (`2025GA500.pdf`). Added `form_required` (`f500`, `sch1`) and `export_cover` (PO Box 740392 refund vs PO Box 740399 payment) to `ga.rs`. Note: Form 500 + Schedule 1 share one multi-page packet, so `ga_f500.fields.toml` maps `ga.f500.*` and `id.*` (same pattern as `wi_form1`). |
| **IA** | **Mapped in Batch 5** | `ia-dor.ia1040_fillable.2025` (newly discovered & pinned; `ia-dor.ia1040.2025` had `0` widgets) | `forms/2025/ia_1040.fields.toml` | 6p / `253` widgets (`xfa=null`) | Uses split dollar/cents boxes; dollars fields (`ml=15`) mapped as `money-dollars` (`id.address.zip` `ml=5`, DOBs `ml=8` formatted `MMDDYYYY` by `t4a-pdf`). Added `form_required` (`ia1040`, `sch1`) and `export_cover` (P.O. Box 9187) to `ia.rs`. |
| **ME** | Download Blocked (`HTTP 403`) | `memrs.f1040me.2025`, `memrs.sch1a.2025`, `memrs.sch1s.2025`, `memrs.sch2.2025`, `memrs.scha.2025`, `memrs.dep_tax_cr.2025`, `memrs.eitc.2025`, etc. | — | Not cached (`0` PDFs downloaded; `6` `me-leg.*` HTML statutes verified) | All 12 `www.maine.gov/revenue/...` PDF URLs return `HTTP 403` (WAF / anti-bot gate). Cannot inspect or verify without violating download policy. |
| **MI** | Blocked (`t4a-pdf` `/V 5 /R 6 /AESV3`) | `mi-treasury.mi1040.2025`, `mi-treasury.schedule1.2025`, `mi-treasury.schedulew.2025` | — | MI-1040: 3p / `103`; Sch 1: 2p / `55`; Sch W: 2p / `78` (`xfa=null`) | Genuine non-XFA AcroForms encrypted with PDF 2.0 `/Filter /Standard /V 5 /R 6 /CFM /AESV3 /Length 256` (empty user password). `t4a_pdf::inspect` (`lopdf 0.38.0`) returns `0` widgets. |
| **MT** | Blocked (`t4a-pdf` `/V 5 /R 6 /AESV3`) | `mtdor.f2.2025`, `mtdor.sch1.2025`..`mtdor.sch5.2025`, `mtdor.sch2ec.2025` | — | Form 2: 10p / `351`; Sch 1: 1p / `44`; Sch 3: 2p / `57` (`xfa=null`) | Genuine non-XFA AcroForms encrypted with PDF 2.0 `/V 5 /R 6 /CFM /AESV3 /Length 256` (empty user password). `t4a_pdf::inspect` returns `0` widgets. |
| **NC** | Blocked (`t4a-pdf` `/V 5 /R 6 /AESV3`) | `nc-dor.d400.2025`, `nc-dor.d400-schs.2025`, `nc-dor.d400-scha.2025`, `nc-dor.d400tc.2025` | — | D-400: 3p / `97`; Sch S: 3p / `63`; Sch A: 2p / `18`; TC: 2p / `30` (`xfa=null`) | Genuine non-XFA AcroForms encrypted with PDF 2.0 `/V 5 /R 6 /CFM /AESV3 /Length 256` (empty user password). `t4a_pdf::inspect` returns `0` widgets. |
| **ND** | **Mapped in Batch 5** | `nd-stc.nd1.2025` (cached) | `forms/2025/nd_nd1.fields.toml` | 2p / `92` widgets (`xfa=null`) | Non-XFA AcroForm verified cleanly. Note: Line 37 widget name on p.2 is `SO 27` (`rect=[346.297, 196.556, 445.297, 210.556]`). End-to-end refund and balance-due (PO Box 5621, Bismarck, ND 58506-5621) pass. |
| **NM** | Flat / Print-Only | `nm-trd.pit1.2025`, `nm-trd.pit-adj.2025`, `nm-trd.pit-b.2025`, `nm-trd.pit-cr.2025`, `nm-trd.pit-rc.2025` | — | PIT-1: 2p / `0`; PIT-ADJ: 1p / `0`; PIT-RC: 2p / `0` (`xfa=null`) | Flat print-only PDFs; New Mexico TRD publishes TAP e-file instead of fillable AcroForm PIT-1 PDFs. |
| **PR** | Flat / SURI E-File Only | `pr-hacienda.f482_en.2025`, `pr-hacienda.f482_es.2025`, `pr-hacienda.sch_ct_en.2025` | — | F482 EN: 57p / `0`; F482 ES: 57p / `0`; Sch CT: 5p / `0` (`xfa=null`) | Empty `/Fields []` with no widgets; Hacienda designates Form 482 PDFs as informative-only (mandatory SURI electronic filing). |
| **SC** | Flat / Print-Only | `sc-dor.sc1040.2025`, `sc-dor.sc1040tc.2025`, `sc-dor.schnr.2025`, `sc-dor.tc60.2025` | — | SC1040: 3p / `0`; SC1040TC: 6p / `0` (`xfa=null`) | Flat print-only PDFs on `dor.sc.gov` (MyDORWAY / third-party e-file). |
| **WV** | Flat / Print-Only | `wv-tax.i_it140.2025`, `wv-tax.sch_m.2025`, `wv-tax.sch_a.2025`, `wv-tax.sch_e.2025`, `wv-tax.ftc1.2025`, `wv-tax.heptc1.2025` | — | IT-140 booklet: 56p / `0`; Sch M/A/E: `0` (`xfa=null`) | West Virginia Tax Division publishes flat print PDFs (`0` fields) and does not provide fillable TY2025 IT-140 PDFs. |

---

## Batch 6 Resolution Status (`crates/t4a-pdf` & `crates/t4a-session`)

1. **Resolved in Batch 6 (`al`, `mi`, `mt`, `nc`):**
   - `crates/t4a-pdf/src/load.rs` (`t4a_pdf::load`, `t4a_pdf::load_mem`) normalizes Adobe PDF 2.0 `/V 5 /R 6 /AESV3` 127-byte zero-padded `/O` & `/U` entries in place to 48 bytes without changing xref offsets and strips stale `/Encrypt` trailers left after `lopdf` empty-password decryption (`fill.rs` also strips stale `/Encrypt` before saving).
   - `10` official field maps (`al_f40`, `mi_mi1040`, `mi_sch1`, `mi_schedulew`, `mi_f4884`, `mt_f2`, `mt_sch1`, `nc_d400`, `nc_schs`, `nc_scha`) and DOR-cited `export_cover` / `form_required` hooks pass `t4a-pdf` (`official.rs`) and `t4a-session` (`state_pdf_batch6.rs`) end-to-end refund and balance-due export tests.
2. **Optional printed-form checkbox/label nodes (`l0.*`):**
   - Filing-status and age/blind display-only `l0.*` checkbox nodes remain optional future enhancements across Batch 5 & Batch 6 `.fields.toml` maps cleanly layered without changing tax math.

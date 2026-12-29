# TY2026 Draft & Final PDF Migration Audit

> **Status:** Informational readiness audit only (`2026-12-28`) — TY2026 PDF export remains **gated** in [`crates/t4a-session/src/export.rs`](../crates/t4a-session/src/export.rs) until final official TY2026 fillable publisher PDFs are mapped and verified under `forms/2026/*.fields.toml`. No files under `forms/2026/` were generated or unlocked.

## How to Reproduce

```sh
cargo xtask pdf-migrate-batch --year 2026
cargo xtask pdf-migrate-batch --year 2026 --json   # structured machine-readable diff summary
```

For any individual form ready for interactive draft inspection:

```sh
cargo xtask pdf-migrate forms/2025/<map>.fields.toml research/cache/<draft>.2026.pdf --year 2026
```

## Summary (`forms/2025/*.fields.toml` -> `research/cache/*.2026.pdf`)

Observed `cargo xtask pdf-migrate-batch --year 2026` counts (`2026-12-28`) across all **117** bundled TY2025 field maps:

| Category | Count | Meaning |
| --- | ---: | --- |
| `exact_match` | 1 | Overlay or identical field names & geometry (`ct_f1040`) |
| `shifted_only` | 8 | Zero missing or renamed fields; only widget coordinates shifted (`f2210`, `f5329`, `f6251`, `f8995a`, `ks_k40`, `ne_1040n`, `nj_1040`, `schd`) |
| `needs_mapping_review` | 19 | Renamed candidates, removed/missing fields, or non-fillable PDFs requiring AcroForm review |
| `missing_draft_pdf` | 89 | No matching cached `*.2026.pdf` in `research/cache/` for this run (incl. 5 prior-audit maps whose unmodified upstream drafts drifted or were absent: `f1040x`, `f4562`, `scha`, `ut_tc40`, `wi_form1`) |
| `parse_error` | 0 | Zero PDF or TOML parse failures |

## Audited Cached TY2026 PDFs (`28` matched on `2026-12-28`)

| Map File | Jur | Form | Cached TY2026 PDF | Status | Exact | Shifted | Renamed | Missing | Overlay | New Unmapped |
| --- | --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `ct_f1040.fields.toml` | `ct` | `f1040` | `ctdrs.f1040.2026.pdf` | `exact_match` | 0 | 0 | 0 | 0 | 81 | 0 |
| `f2210.fields.toml` | `us` | `f2210` | `irs.dft.f2210.2026.pdf` | `shifted_only` | 0 | 51 | 0 | 0 | 0 | 152 |
| `f5329.fields.toml` | `us` | `f5329` | `irs.dft.f5329.2026.pdf` | `shifted_only` | 1 | 20 | 0 | 0 | 0 | 64 |
| `f6251.fields.toml` | `us` | `f6251` | `irs.dft.f6251.2026.pdf` | `shifted_only` | 61 | 1 | 0 | 0 | 0 | 0 |
| `f8995a.fields.toml` | `us` | `f8995a` | `irs.dft.f8995a.2026.pdf` | `shifted_only` | 20 | 91 | 0 | 0 | 0 | 3 |
| `ks_k40.fields.toml` | `ks` | `k40` | `ksdor.k40.2026.pdf` | `shifted_only` | 47 | 19 | 0 | 0 | 0 | 64 |
| `ne_1040n.fields.toml` | `ne` | `f1040n` | `nedor.f1040n.2026.pdf` | `shifted_only` | 22 | 40 | 0 | 0 | 0 | 119 |
| `nj_1040.fields.toml` | `nj` | `nj1040` | `nj-dot.nj1040.2026.pdf` | `shifted_only` | 361 | 81 | 0 | 0 | 0 | 404 |
| `schd.fields.toml` | `us` | `schd` | `irs.dft.f1040sd.2026.pdf` | `shifted_only` | 0 | 55 | 0 | 0 | 0 | 0 |
| `az140.fields.toml` | `az` | `f140` | `azdor.f140.2026.pdf` | `needs_mapping_review` | 12 | 0 | 71 | 6 | 0 | 346 |
| `f1040.fields.toml` | `us` | `f1040` | `irs.dft.f1040.2026.pdf` | `needs_mapping_review` | 40 | 113 | 27 | 19 | 0 | 27 |
| `f1116.fields.toml` | `us` | `f1116` | `irs.dft.f1116.2026.pdf` | `needs_mapping_review` | 0 | 27 | 2 | 89 | 0 | 101 |
| `f2441.fields.toml` | `us` | `f2441` | `irs.dft.f2441.2026.pdf` | `needs_mapping_review` | 7 | 47 | 2 | 16 | 0 | 16 |
| `f8582.fields.toml` | `us` | `f8582` | `irs.dft.f8582.2026.pdf` | `needs_mapping_review` | 0 | 10 | 0 | 9 | 0 | 195 |
| `f8863.fields.toml` | `us` | `f8863` | `irs.dft.f8863.2026.pdf` | `needs_mapping_review` | 0 | 76 | 0 | 1 | 0 | 1 |
| `f8995.fields.toml` | `us` | `f8995` | `irs.dft.f8995.2026.pdf` | `needs_mapping_review` | 5 | 17 | 9 | 2 | 0 | 5 |
| `ga_f500.fields.toml` | `ga` | `f500` | `gador.f500.2026.pdf` | `needs_mapping_review` | 0 | 0 | 0 | 67 | 0 | 0 |
| `hi_n11.fields.toml` | `hi` | `n11` | `hidotax.n11.2026.pdf` | `needs_mapping_review` | 0 | 0 | 0 | 103 | 0 | 0 |
| `mn_m1.fields.toml` | `mn` | `m1` | `mn-dor.m1.2026.pdf` | `needs_mapping_review` | 0 | 0 | 0 | 46 | 0 | 0 |
| `mo1040.fields.toml` | `mo` | `f1040` | `modor.f1040.2026.pdf` | `needs_mapping_review` | 0 | 1 | 83 | 15 | 0 | 87 |
| `ok_511.fields.toml` | `ok` | `f511` | `ok-otc.f511-pkt.2026.pdf` | `needs_mapping_review` | 0 | 0 | 0 | 91 | 0 | 0 |
| `sch1.fields.toml` | `us` | `sch1` | `irs.dft.f1040s1.2026.pdf` | `needs_mapping_review` | 15 | 57 | 1 | 0 | 0 | 0 |
| `sch1a.fields.toml` | `us` | `sch1a` | `irs.dft.f1040s1a.2026.pdf` | `needs_mapping_review` | 0 | 10 | 8 | 36 | 0 | 167 |
| `sch2.fields.toml` | `us` | `sch2` | `irs.dft.f1040s2.2026.pdf` | `needs_mapping_review` | 0 | 44 | 2 | 17 | 0 | 22 |
| `sch3.fields.toml` | `us` | `sch3` | `irs.dft.f1040s3.2026.pdf` | `needs_mapping_review` | 3 | 32 | 2 | 0 | 0 | 1 |
| `schc.fields.toml` | `us` | `schc` | `irs.f1040sc.2026.pdf` | `needs_mapping_review` | 2 | 51 | 41 | 11 | 0 | 15 |
| `sche.fields.toml` | `us` | `sche` | `irs.dft.f1040se.2026.pdf` | `needs_mapping_review` | 0 | 2 | 1 | 68 | 0 | 202 |
| `va760.fields.toml` | `va` | `f760` | `va-tax.f760.2026.pdf` | `needs_mapping_review` | 58 | 0 | 2 | 0 | 0 | 55 |

## Key Findings for TY2026 Paper-Filing Readiness

1. **Zero parse errors** across all 28 matched TY2026 PDFs.
2. **Newly audited final 2026 state forms (`2026-12-28`, 9 states):**
   - `ks_k40` (`47` exact, `19` shifted, `0` missing) and `nj_1040` (`361` exact, `81` shifted, `0` missing) are **`shifted_only`** alongside `ne_1040n` (`22` exact, `40` shifted, `0` missing).
   - `va760` has `58` exact, `2` renamed candidates, `0` missing (`55` new unmapped).
   - `az140` (`12` exact, `71` renamed, `6` missing) and `mo1040` (`1` shifted, `83` renamed, `15` missing) need AcroForm rename/field review.
   - `ga_f500`, `hi_n11`, and `ok_511` (packet PDF) currently report `new_unmapped = 0` and all TY2025 AcroForm fields `missing` (flattened/non-fillable PDFs).
3. **Prior-audit IRS & state drafts left untouched:** In this state-focused intake, unmodified registries (`us-2026-*`, `ut-2026.toml`, `wi-2026.toml`) were not re-pinned, so 5 previously audited draft PDFs (`f1040x`, `f4562`, `scha`, `ut_tc40`, `wi_form1`) were absent from `research/cache/` and counted under `missing_draft_pdf` (`89`). Separate follow-up: final IRS 2026 Form 1040, `i1040gi`, and schedules `1, 1-A, 2, 3, B, C, D, E, SE, 8812, 8889, 8962` are now live on `irs.gov`.
4. **Flattened state PDFs vs fillable releases:** `ga_f500`, `hi_n11`, `mn_m1`, and `ok_511` (plus previously audited `ut_tc40`, `wi_form1`) embed no interactive AcroForm widgets yet.
5. **Draft AcroForm widget churn:** `irs.dft.f1040.2026.pdf` has `27` renamed candidates and `19` missing TY2025 fields, `irs.dft.f1116.2026.pdf` has `89` missing / `101` new unmapped, and `irs.dft.f1040s1a.2026.pdf` has `36` missing / `167` new unmapped fields.
6. **TY2026 Form 8962 (`irs.dft.f8962.2026.pdf`):** Cached and rules-implemented in `t4a-fed-2026`; has no prior TY2025 map under `forms/2025/`, so its first `.fields.toml` map will be authored once the final IRS Form 8962 fillable PDF ships.

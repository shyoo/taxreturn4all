# California Form 540 Phase 3 & Form 540NR Specification — TY2026

| Field | Value |
| :--- | :--- |
| Form | `f540` Phase 3 (`ftb3885a`, `ftb3801`, `ftb3532`, `ftb3506`, `schca` Line 5) and `f540nr` / `schcanr` (`ca.f540nr.*`, `ca.schcanr.*`) |
| Crate / Modules | `crates/t4a-ca-2026`: `src/rental.rs`, `src/hoh.rs`, `src/credits.rs`, `src/f540nr.rs`, `src/rules.rs` |
| Sources | `ftb.taxnews-2026-10.2026`, `ftb.i540es.2026`, `ftb.f540es.2026`, `irs.rp-25-32.2025`, `ftb.f3885a.2025`, `ftb.i3885a.2025`, `ftb.f3801.2025`, `ftb.i3801.2025`, `ftb.blank.schca.2025`, `ftb.f3532.2025`, `ftb.p1540.2025`, `ftb.f3506.2025`, `ftb.f540nr.2025`, `ftb.b540nr.2025`, `ftb.schcanr.2025` |
| Verifier | verified (independent review, 2026-11-28) |
| Status | verified (independent review, 2026-11-28) |
| Scope | California (`ca`) TY2026 Phase 3 extensions: residential rental PAL/depreciation (`FTB 3885A`/`FTB 3801`), HOH (`FTB 3532`), child and dependent care credit (`FTB 3506` on Form 540), and `Form 540NR` / `Schedule CA (540NR)`, with explicit TY2026 `Unsupported` boundaries preserved. |

---

## 1. Sources

- `ftb.taxnews-2026-10.2026` — TY2026 California brackets (Schedules X/Y/Z), basic standard deduction, personal/blind/senior/dependent exemption credits, Renter's Credit AGI caps, SB 711 / SB 1435 conformity.
- `ftb.i540es.2026`, `ftb.f540es.2026` — 2026 Mental / Behavioral Health Services Tax (`1%` over `$1,000,000`).
- `irs.rp-25-32.2025` (§ 4.23) — TY2026 qualifying relative gross income limit (`$5,300`) incorporated by FTB 3532 Part III Line 4.
- `ftb.f3885a.2025`, `ftb.i3885a.2025`, `ftb.f3801.2025`, `ftb.i3801.2025`, `ftb.blank.schca.2025` — Form FTB 3885A, FTB 3801 passive activity loss worksheet, Schedule CA (540) Part I Line 5.
- `ftb.f3532.2025`, `ftb.p1540.2025` — Form FTB 3532 Head of Household Filing Status Schedule (date references shifted to TY2026; `ca.ftb3532.confirmed` shortcut retained for core scenarios).
- `ftb.f3506.2025` — Form FTB 3506 Child and Dependent Care Expenses Credit (statutory unindexed limits `$3,000` / `$6,000`, `$100,000` Federal AGI cap, `$5,000` employer plan limit, R&TC § 17052.6 Line 7 & Line 9 percentage tables).
- `ftb.f540nr.2025`, `ftb.b540nr.2025`, `ftb.schcanr.2025` — Form 540NR and Schedule CA (540NR) layout and proration rules (R&TC §§ 17041(b), (d), 17053.5, 17054, 17077, 17304, 17951-17955) mapped for TY2026 pending late-December 2026 FTB form publication.

---

## 2. Implemented Scope

### 2.1 Rental Real Estate (`rental.rs` — FTB 3885A, FTB 3801, Schedule CA Line 5)
- Up to 3 residential rental properties (`0..=2`).
- Computes CA depreciation (`ca.ftb3885a.{p}.l6`) supporting explicit override, 40-year ADS, or conforming Federal depreciation (`us.rental.property.{p}.l18`).
- Computes FTB 3801 passive loss special allowance (`$150,000` AGI cap / `$75,000` MFS lived apart; `$25,000` / `$12,500` max allowance) and property-level carryforwards (`ca.rental.property.{p}.unallowed_loss_carryforward`).
- Routes Step 4 differences to `ca.schca.s1.l5.b` / `ca.schca.s1.l5.c` and includes them in `ca.schca.s1.l10.{b,c}`.

### 2.2 Head of Household (`hoh.rs` — Form FTB 3532)
- Evaluates FTB 3532 Part I marital status boxes (`1a`–`1f` with TY2026 July 1 / Dec 31 boundaries), Part II relationship boxes (`2a`–`2e`), and Part III age/student/disabled, `$5,300` gross income (`irs.rp-25-32.2025`), and 183/365-day residency tests.
- Preserves compatibility with `ca.ftb3532.confirmed` / `ca.hoh.ftb3532_confirmed` when detailed schedule inputs are omitted; emits `Unsupported` when HOH lacks both confirmation and FTB 3532 details.

### 2.3 Child and Dependent Care Expenses Credit (`credits.rs` — Form FTB 3506)
- Implements statutory R&TC § 17052.6 Line 3–12 calculation and Part IV employer dependent care benefits adjustment (`ca.f3506.l13`–`l33`).
- Wires `ca.f540.l40 = min(ca.f3506.l12, ca.f540.l35)`.
- Emits an `Info` diagnostic when credit > `$0` noting statutory R&TC § 17052.6 tables from `ftb.f3506.2025` pending 2026 FTB 3506 release.

### 2.4 Nonresident & Part-Year Resident (`f540nr.rs` — Form 540NR & Schedule CA (540NR))
- Supports `ResidencyKind::PartYearResident` (`part_year` / `part_year_resident`) and `ResidencyKind::Nonresident` (`nonresident`) alongside `FullYearResident`.
- Schedule CA (540NR) Part I–IV computes California AGI (`ca.schcanr.l1 = ca.schcanr.s1.l27.e`), prorated deduction percentage (`ca.schcanr.l3 = round_4_half_even(CA_AGI / Total_CA_Law_AGI).clamp_unit()`), and CA taxable income (`ca.schcanr.l5`).
- Form 540NR Lines 31–40 compute total-income tax using TY2026 Schedules X/Y/Z, CA tax rate `ca.f540nr.l36`, prorated exemption credit percentage `ca.f540nr.l38`, Behavioral Health Services Tax (`l72`), and part-year Nonrefundable Renter's Credit (`ca.f540nr.l61`) using TY2026 AGI caps (`$55,830` / `$111,660`) and statutory monthly table (`$30`–`$60` / `$60`–`$120` for 6–12 months).
- Routes `ca.summary.*` dynamically between `ca.f540nr.*` and `ca.f540.*` via `ca.f540nr.required`.
- Emits a non-blocking `Info` diagnostic when `ca.f540nr.required` is active.

---

## 3. Explicit TY2026 `Unsupported` Boundaries Preserved

1. **Form FTB 3514 (CalEITC / YCTC / FYTC)** and **Form FTB 5805** remain `Unsupported` pending late-December 2026 FTB publications.
2. **Form 540NR Lines 51–53** (Joint Custody HOH, Dependent Parent, Senior HOH special credits) emit `Unsupported` when claimed because 2026 CCPI-indexed caps/income limits are unpublished.
3. **Exemption credit phaseout (`ca.f540nr.l39`)** and **Itemized deduction Pease limitation (`ca.schcanr.s2.l29`)** emit `Unsupported` when Federal AGI exceeds the conservative TY2025 `phaseout_floor_2025`.
4. **Estimated Use Tax Lookup Table (`ca.f540nr.l95` `"lookup_table"` or `purchases_under_1000`)** emits `Unsupported` pending the 2026 FTB lookup table; `"worksheet"` and direct `ca.use_tax` remain supported.
5. **Specialty nonresident adjustments** (Military SCRA/MSRRA, Schedule S OSTC, Schedule R apportionment, Schedule P AMT, multi-state stock options, FTB 3840/3805E/3853, and FTB 3506 on Form 540NR Line 50) remain `Unsupported`.

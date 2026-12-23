# New York Form IT-201 Phase 3, IT-112-R, IT-203 & IT-360.1 Specification — TY2026

| Field | Value |
| :--- | :--- |
| Form | `it201` Phase 3 (`it112r`, `it203`, `it203b`, `it203att`, `it360_1`, `it201att`) |
| Crate / Modules | `crates/t4a-ny-2026`: `src/it112r.rs`, `src/it203.rs`, `src/it360_1.rs`, `it360_1_params.toml`, `src/rules.rs`, `src/nyc.rs`, `src/yonkers.rs` |
| Sources | `nys.it2105i.2026`, `nys.nys50-nys.2026`, `nys.nys50-nyc.2026`, `nys.nys50-y.2026`, `nys.blank.it112r.2025`, `nys.it112ri.2025`, `nys.blank.it203.2025`, `nys.blank.it203b.2025`, `nys.blank.it203att.2025`, `nys.it203i.2025`, `nys.blank.it360-1.2025`, `nys.it360-1i.2025`, `nys.blank.it201att.2025`, `nys.it201i.2025` |
| Verifier | verified (independent review, 2026-11-28) |
| Status | verified (independent review, 2026-11-28) |
| Scope | New York (`ny`) TY2026 Phase 3 extensions: Resident Credit (`Form IT-112-R`), Nonresident / Part-Year Resident (`Form IT-203`, `IT-203-B`, `IT-203-ATT`), and Change of City Resident Status (`Form IT-360.1` / `IT-201-ATT`), with explicit TY2026 `Unsupported` boundaries preserved. |

---

## 1. Sources

- `nys.it2105i.2026`, `nys.nys50-nys.2026` — TY2026 New York State standard deductions, rate schedules (including NYC `3.078%`–`3.876%` resident rate schedules in `nys.it2105i.2026` p. 10 and Yonkers `16.75%` surcharge in `nys.it2105i.2026` p. 8), and Chapter 59 Tax Computation Worksheets 1–16 (`$107,650` NYAGI recapture threshold).
- `nys.nys50-nyc.2026`, `nys.nys50-y.2026` — TY2026 NYC withholding publication (`2.05%`–`4.25%`) and Yonkers withholding publication confirming the `16.75%` Yonkers resident surcharge rate (pp. 16–19, 22) and `0.50%` nonresident rate (pp. 24–25).
- `nys.blank.it112r.2025` / `nys.it112ri.2025`, `nys.blank.it203.2025` / `nys.blank.it203b.2025` / `nys.blank.it203att.2025` / `nys.it203i.2025`, `nys.blank.it360-1.2025` / `nys.it360-1i.2025`, `nys.blank.it201att.2025` / `nys.it201i.2025` — Form layouts, IT-203-B Schedule A day-ratio allocation, IT-360.1 monthly proration tables, and IT-201-ATT / IT-203-ATT credit/tax wiring mapped onto TY2026 rate schedules pending late-December 2026 NYS DTF forms.

---

## 2. Implemented Scope

### 2.1 New York Resident Credit (`it112r.rs` — Form IT-112-R)
- Computes `ny.it112r.col_a.*`, `ny.it112r.col_b.*`, Line 26 half-up 4-decimal limitation fraction (`col_b.l22 / col_a.l22`), Line 27 limitation amount, and Line 34 allowable resident credit (`min(l30, l33)`).
- Wires `ny.it201.l41` in `rules.rs` to `ny.it112r.l34` (with fallback to `ny.resident_credit_it112r`), while `ny.it112r.scope` in `it112r.rs` emits an `Info` diagnostic when active.
- Form IT-112-C (Canadian province taxes, `ny.it112c.claimed`) emits `Unsupported`.

### 2.2 Nonresident & Part-Year Resident (`it203.rs` — Form IT-203, IT-203-B, IT-203-ATT)
- Supports `ResidencyKind::PartYearResident` (`part_year` / `part_year_resident`) and `ResidencyKind::Nonresident` (`nonresident`).
- Implements Form IT-203-B Schedule A multi-job working-day allocation ratio (`l{j}l / l{j}m` rounded to 4 decimals).
- Computes base NYS tax using TY2026 `crate::nys_tax(status, l32, l37)` and TY2026 household credit `crate::nys_household_credit(...)`, allocates tax by 4-decimal income percentage `ny.it203.l45 = round_4_decimals(l31.nys, l31.fed)`, and integrates part-year NYC (`ny.it360_1.l55`) and Yonkers (`ny.it360_1.l77`).
- Switches `ny.summary.{agi,total_tax,refund_or_owed}` dynamically via `is_it203_active(c)`.
- Emits an `Info` diagnostic when IT-203 is active.

### 2.3 Change of City Resident Status (`it360_1.rs` & `it360_1_params.toml` — Form IT-360.1 & IT-201-ATT)
- Computes Part 1–5 NYC/Yonkers resident period allocations, prorated standard deductions and dependent exemptions, NYC part-year resident tax (`ny.it360_1.l55`) under `nys.it2105i.2026` (p. 10) / `nys.it360-1i.2025` (p. 6), and part-year Yonkers surcharge (`ny.it360_1.l77`, `16.75%`) under `nys.nys50-y.2026`.
- Wires `ny.it201.l50` (`nyc.rs`) to `ny.it360_1.l55` (and `ny.nyc.part_year_tax_it360_1`) and `ny.it201.l57` (`yonkers.rs`) to `ny.it360_1.l77` (and `ny.yonkers.part_year_surcharge_it360_1`).
- Emits an `Info` diagnostic when part-year NYC/Yonkers calculation is active.

---

## 3. Explicit TY2026 `Unsupported` Boundaries Preserved

1. **Form IT-216 (Child & Dependent Care Credit)**, **Form IT-214 (Real Property Tax Credit)**, **Form IT-272 (College Tuition Credit)**, **Form IT-209 (Noncustodial EIC)**, and **Form IT-215 on Form IT-203** remain `Unsupported`.
2. **Form IT-2105.9 underpayment penalty**, late penalties/interest, **IT-196 Pease itemized limitation above TY2025 floor**, **IT-112-C Canadian credit**, **Form IT-201-ATT lines on IT-201 (`l42`, `l45`, `l51`, `l53`, `l71`)**, and **Form IT-195 / IT-227** remain `Unsupported`. (Statutory TY2026 **Form Y-203** and **MCTMT** are specified separately in `research/specs/2026/ny/y203-mctmt.md`.)

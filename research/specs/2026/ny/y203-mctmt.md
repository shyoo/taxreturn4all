# New York Form Y-203 & MCTMT Specification — TY2026

| Field | Value |
| :--- | :--- |
| Form | `y203` (Form Y-203 Page 1 Lines 1–6, Schedules A & C) and MCTMT (`ny.it201.l54a`–`l54e`, `ny.it203.l52b`–`l52f`) |
| Crate / Modules | `crates/t4a-ny-2026`: `params.toml` (`[yonkers_nonresident]`, `[mctmt]`), `src/lib.rs`, `src/yonkers.rs`, `src/it203.rs`, `src/rules.rs` |
| Sources | `nys.it2105i.2026`, `nys.nys50-y.2026`, `nys.y203i.2025`, `nys.blank.y203.2025` |
| Verifier | verified (independent review, 2026-11-28) |
| Status | verified (independent review, 2026-11-28) |
| Scope | Statutory TY2026 Form Y-203 (Yonkers nonresident earnings tax, `0.50%` rate and monthly exclusion tiers) and TY2026 MCTMT (`$150,000` per-individual net earnings threshold per zone, Zone 1 `0.60%`, Zone 2 `0.34%`) on both Form IT-201 and Form IT-203. |

---

## 1. Sources

- `nys.it2105i.2026` (pp. 1, 8, 10–12) — Confirms the TY2026 MCTMT per-individual net earnings threshold increase to **$150,000** per zone (`> $150,000` triggers tax in that zone; each spouse evaluated separately), statutory rates **0.60%** (Zone 1: NYC counties) and **0.34%** (Zone 2: Dutchess, Nassau, Orange, Putnam, Rockland, Suffolk, Westchester), and continued Form Y-203 Yonkers nonresident filing (`p. 8`).
- `nys.nys50-y.2026` (pp. 24–25) — Confirms **0.50%** (`0.0050`) Yonkers nonresident earnings tax rate and annual `$3,000 / $2,000 / $1,000 / $0` exclusion tiers (`> $0–$10,000` on Form Y-203 with `$3,999.99` withholding floor on p. 25, `> $10,000–$20,000`, `> $20,000–$30,000`, `> $30,000`) for TY2026.
- `nys.y203i.2025` (pp. 1–4) & `nys.blank.y203.2025` (pp. 1–2) — Form Y-203 36-cell monthly proration Exclusion Table (`1..=12` months under NY Tax Law Art. 30-B § 1340(c), p. 1), Schedule A working-day allocation (`l7`–`l22`, p. 2), and Schedule C three-factor business allocation (`l23`–`l32`, p. 2), mapped pending late-December 2026 NYS DTF blank form release.

---

## 2. Implemented Scope

### 2.1 MCTMT (Form IT-201 Lines 54a–54e; Form IT-203 Lines 52b–52f)
- **Threshold (`ny.it201.l54a` / `l54b`):** Evaluates Zone 1 and Zone 2 self-employment net earnings per individual against `params.mctmt.net_earnings_threshold = $150,000`: if taxpayer (or spouse on MFJ) exceeds `$150,000` in a zone, that individual's zone earnings enter the zone base; `<= $150,000` contributes `$0`. Direct overrides (`ny.mctmt_zone1_net_earnings`, `ny.mctmt.zone1_net_earnings`, `ny.it203.l52b_override`, and Zone 2 equivalents) likewise apply the `> $150,000` threshold.
- **Tax (`ny.it201.l54c`–`l54e` and `ny.it203.l52d`–`l52f`):** `round_half_up(Zone 1 base * 0.60%) + round_half_up(Zone 2 base * 0.34%)`, carried into `ny.it201.l58` and `ny.it203.l55`.

### 2.2 Yonkers Nonresident Earnings Tax (Form Y-203; IT-201 Line 56; IT-203 Line 53)
- **Exclusions (`[yonkers_nonresident]` in `params.toml`):** Statutory 36-cell table (`months 1..=12` x tiers `<= $10,000`, `<= $20,000`, `<= $30,000`, `> $30,000` = `$0`).
- **Schedules A & C (`ny.y203.sch_a.l7`–`l22`, `ny.y203.sch_c.l23`–`l32`):** Allocates Yonkers wages by working-day ratio (`round_places(4)`) and Yonkers self-employment earnings by property/payroll/gross-income factors (`round_places(4)`).
- **Page 1 (`ny.y203.l1`–`l6`):** Computes `l3b = max(0, l1 + l2 - l3a)`, subtracts `l4 = lookup_exclusion(l3b, months_nonresident)`, and computes `l6 = round_half_up(max(0, l3b - l4) * 0.50%)`. Emits a non-blocking `Info` diagnostic when active/non-zero.
- **Transfers (`ny.it201.l56`, `ny.it203.l53`):** `$0` when `is_yonkers_full_year_resident(c)` is true; otherwise uses explicit override if `> $0` or falls back to `ny.y203.l6`.

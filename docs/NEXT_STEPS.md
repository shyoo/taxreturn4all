# Completed roadmap record (`t1317`–`t1338`)

Historical planning record for the four roadmap items established in `t1317`–`t1338`. All four items
below have been implemented in the current tree; current status and upcoming priorities live in
[`HANDOFF.md`](../HANDOFF.md) and [`docs/activity_history.md`](activity_history.md).

## 1. Remove commercial-product tooling and references from Git (Current Tree Complete)

Tracked commercial-product automation, run ledgers, and references were removed from Git and
preserved locally in gitignored `/internal_tools/` plus external private storage; independent
official-form PDF comparison, extraction, and source-backed synthetic regression tests were retained.

Coordinated **Git history cleanup** was deferred from pooled worker branches and has its dedicated
procedure in [`HISTORY_CLEANUP.md`](HISTORY_CLEANUP.md).

## 2. Unified `Unsupported`/Error filing gate (Complete)

Session export, CLI `pdf`, and `t4a parity` share one filing gate: any active `Error` or
`Unsupported` diagnostic (including non-credit rules, unread saved inputs, and `required_forms`
without registered rules, plus the TY2026 PDF export gate pending final agency forms) refuses the
entire package before creating outputs, while calculation, explanations, and saving remain available.
See [`ENGINE_API.md`](ENGINE_API.md).

## 3. Expanded Federal and California household scenarios (`P07`–`P10` Complete)

Built out divorced-parent/adult-student (`P07`), dependent-parent (`P08`), monthly dependent-care
earnings & employer benefits (`P09`), and per-period Form 8863 education credits (`P10`), plus Form
4562, Form 8283, FBAR, and CA `540NR` scenarios with interview entry, encrypted `.t4a` reopen, and
official-PDF round trips. Manual clean-VM MSI/NSIS installation and human `Narrator`/`NVDA`
acceptance remain tracked in [`DESKTOP_VALIDATION.md`](DESKTOP_VALIDATION.md).

## 4. State Pilot & Sub-Federal Expansion (`NY` Pilot + `52/52` TY2025 States Complete)

**Chosen (`t1338`):** New York (`t4a-ny-2025`; plan in [`research/NY-PILOT-2025.md`](../research/NY-PILOT-2025.md))
was completed across NY-1 through NY-7 (`IT-201`, `IT-203`, credits, NYC/Yonkers/MCTMT, 21 official
PDF field maps), followed by all 50 remaining TY2025 sub-federal jurisdictions (`t4a-states-2025`) and
Wave-1 TY2026 states (`t4a-states-2026`).

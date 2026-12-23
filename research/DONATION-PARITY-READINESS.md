# Donation parity input contract

Coordinator review of t1279, 2026-10-29. This records existing code behavior and
synthetic regression coverage. It adds no tax rules or private parity claim.
The independently verified specs and registered sources are
`research/specs/2025/us/scha.md` (`irs.p526.2025`, `irs.i1040sca.2025`) and
`research/specs/2025/ca/schca.md` (`ftb.p540.2025`).

## Inputs and evidence

Each current gift uses `us.scha.charity.<category>.<index>.amount`, `.benefits`,
`.is_eligible`, and `.has_acknowledgment`. Categories are `cash_first`,
`ordinary_first`, `capital_gain_first`, `ordinary_other`, `capital_gain_other`.
`ordinary_other.<index>.is_noncash=true` is unsupported. These normalized inputs
require separately supported category and valuation decisions; the engine does
not independently establish donor eligibility or property value.

The existing net gift calculation floors amount minus benefits at zero. Eligibility
confirmation is required for positive gifts; the acknowledgment gate uses each
gross gift at or above the parameterized $250 threshold (Pub 526 pp.30-31).
The existing Form 8283 boundary uses eligible noncash totals before income limits,
strictly greater than $500; over $5,000 also produces an appraisal review advisory
(Pub 526 pp.33-34). These are current engine gates, not a complete implementation
of appraisal exceptions or Form 8283. Unsupported diagnostics can coexist with
numeric outputs; a diagnostic is not proof that export is blocked.

## Carryovers and remaining implementation gaps

Each opening record uses `us.scha.charity.carryover.<index>.amount`, `.year`
(integer source year), and `.category`. The implemented path accepts only
`cash_first`, source years 2020-2024, with current gifts limited to first-category
cash. Other source years/categories and current mixed/noncash gifts produce
Unsupported diagnostics (Pub 526 pp.27-29; verified Schedule A spec).

The existing `us.scha.l13` aggregates accepted opening amounts and limits the
deduction to remaining cash capacity after current gifts. This produces an
aggregate deduction only. It does not allocate absorption oldest-year-first,
produce a source-year remainder ledger, or establish amounts eligible to survive
into 2026. Do not carry the aggregate remainder forward automatically: source-year
expiry and category history still need reconciliation. An input year within the
accepted window does not prove the opening balance correct. Malformed records
need explicit validation review before relying on this path for private inputs.

Outputs `us.scha.l11`, `.l12`, `.l13`, `.l14` are current-year cash, noncash,
carryover and total deductions. The existing California node
`ca.schca.s2.l14` reads these and optional `ca.itemized.charity`; it emits an
Unsupported diagnostic for over-50%-CA-AGI amounts or nonzero federal noncash or
carryover deductions. It still returns a numeric value. No separate California
carryover ledger or allocation worksheet was added.

## Rental dependency and comparison scope

Gift amounts, benefit disclosures, category/evidence records and source-year
history can be reconciled without final AGI. Deduction percentage limits and
carryover absorption require supported AGI (`us.f1040.l11b` and `ca.f540.l13`).
Schedule E remains unsupported through `us.sch1.l5`. Omitting that activity
must not turn its missing effect into a verified zero. Even a numerically small
gift cannot be declared unaffected without an independently supported AGI bound;
this audit establishes no such bound or passive-loss cap for the private case.

## Added regressions

`charitable_substantiation_carryover_and_boundary_rules` in
`crates/t4a-fed-2025/tests/itemized.rs` exercises acknowledgment boundaries,
eligibility confirmation, Form 8283 aggregation, appraisal advisory, noncash
refusal, source-year/category exclusions, mixed-category carryover refusals,
aggregate capacity, benefit flooring and conservation/for-use boundaries.
`ca_charitable_deduction_limits_and_boundaries` in
`crates/t4a-ca-2025/src/rules.rs` checks existing California diagnostics and
numeric transfer behavior. These tests use synthetic inputs, including direct
federal-line inputs in isolated California unit graphs. They do not authorize
computed-line overrides in a real scenario or verify a 2026 source-year ledger.

Keep all private records and references outside the repository. Prior-return
figures remain reported assumptions unless independently reconciled from the
available records. Compare official IRS/FTB form lines only; commercial worksheets
are outside the clean-room boundary. No final-return totals may be back-filled
as current inputs, and no full-return match is established by this audit.

# Capital-loss parity input contract

Coordinator review of t1278, 2026-10-29. This describes existing implementation
and synthetic coverage, not a new tax specification or a private parity result.
Rules and registered primary-source citations remain in
`research/specs/2025/us/schd.md` and `research/specs/2025/ca/schca.md`.

## Opening balances

The incoming carryover worksheet uses these actual facts:

| Fact | Required meaning |
|---|---|
| `us.capital_loss.prior.taxable_income` | Signed prior-year taxable income before the zero floor; a printed zero alone cannot establish this input. |
| `us.capital_loss.prior.schd_l7` | Signed prior-year Schedule D line 7. |
| `us.capital_loss.prior.schd_l15` | Signed prior-year Schedule D line 15. |
| `us.capital_loss.prior.schd_l21` | Prior-year allowed loss deduction, normalized as negative. |
| `us.capital_loss.prior.schd_l16` | Optional consistency check: line 7 plus line 15. |

Source: registered `irs.i1040sd.2025` p.10, Capital Loss Carryover Worksheet.
For the 2025 return these are 2024 amounts. Keep edition-specific printed line
labels separate from engine identifiers. Do not copy the 2025 AGI label into a
2024 input checklist. Missing mandatory facts and inconsistent deduction/net-loss
amounts produce diagnostics.

Prior-return lines are permitted opening assumptions with private document/page
references. They do not independently prove original transactions or prior-year
basis, holding periods, wash sales, or historical return correctness.

## Current transactions and classification limits

The existing normalized lot contract accepts `us.capital_sales.<n>` with
`proceeds`, `basis`, `term` (`short`/`long`), `records_complete=true`, and
`wash_sale_reviewed=true`. Broker equivalents use `us.1099-b.<n>.box1d`, `box1e`,
and `box2`; see the verified spec for corrections, covered status and wash inputs.
Positive wash adjustments require separately verified replacement-basis transfer.
Absent basis must not be invented as zero.

A zero-proceeds lot tests ordinary capital-loss arithmetic. It does not establish
whether stock became worthless in a particular year, whether a forfeiture is a
capital disposition, or whether section 1244 applies. These legal/evidence decisions
remain outside automatic classification. Any `special_case` remains unsupported;
never omit that field merely to obtain a calculation for an unresolved specialty.
Source and scope: `irs.i1040sd.2025` pp.1-9; verified Schedule D spec, Conditions
and edge cases and implementation contract. The engine does not derive holding
periods from dates or automatically match wash sales.

## Outputs and regression coverage

Incoming short/long carryovers feed `us.schd.l6` / `.l14`; current net amounts feed
`.l7`, `.l15`, `.l16`, `.l21` and `us.f1040.l7a`. Next-year worksheet outputs are
`us.schd.ws.next_carryover.l8` and `.l13`. They remain provisional if current
income or deductions are unresolved. A TY2026 importer must verify its own final
instructions; the helper uses the existing verified worksheet arithmetic.

Added tests in `crates/t4a-fed-2025/tests/capital.rs` cover positive and negative
signed taxable income, short-term absorption priority, zero-proceeds arithmetic,
specialty refusals, missing basis/confirmation, and inconsistent opening records.
They extend the earlier carryover, broker, rounding and wash-adjustment tests.
The added California test in `crates/t4a-ca-2025/tests/review.rs` checks only the
federal transfer to `ca.schca.l7a.a`. It does not test a California capital-loss
worksheet. Separate California basis/carryover differences remain unsupported.

## Private comparison protocol

Keep inputs, evidence references and targets outside git and logs. Compare only
values on official IRS/FTB forms; never inspect commercial supporting worksheets
or use their text as evidence (`docs/CLEANROOM.md`). Report next-year carryovers
as provisional when there is no permitted independent target. Never inject a
computed current-year line as an input or certify historical balances from a
single matching transfer. No private calculation match has been established here.

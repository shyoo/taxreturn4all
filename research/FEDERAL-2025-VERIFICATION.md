# Federal 2025 implementation and verification record

Verifier: Gemini, 2026-10-21. HANDOFF.md intentionally remains unchanged for this task.

The federal crate now registers the Form 1040 monetary lines, Schedules 1/1-A/2/3,
standard/dependent deductions, filing-status/dependent eligibility facts, regular tax and
the QDCGT worksheet, Schedule 8812, and Forms 8959/8960/6251. Every derived node has a label,
formula, declared dependencies and citations. Annual amounts/rates and Tax Table row widths
come from `Params`. Source documents were downloaded using `cargo xtask fetch-sources`;
all 56 registered sources passed their recorded SHA-256 verification.

The Verifier rows in the twelve computation specs identify the scope actually checked:
core arithmetic and printed transfers, with unsupported exceptions called out explicitly.
They do **not** certify unfinished upstream forms or unimplemented eligibility exceptions.
The paper-filing specification remains unverified and unchanged.

## Source audit and corrections

| Area | Cached primary material checked | Corrections |
|---|---|---|
| 1040 | f1040 pp.1-2; i1040gi pp.33-38,68-80 | Signed AGI; death-before-65; specialized tax additions and negative audit adjustments |
| Standard deduction | i1040gi pp.33-35; p501 pp.23-24 | Business losses reduce dependent earned income; four actual Pub 501 examples replace false narrative attribution |
| Filing status/dependents | p501 pp.6,8-19; i1040gi dependent instructions | $5,000 is below $5,200; exclude nontaxable SSA; considered-unmarried HOH requires the specified child; parent/nights/AGI tiebreakers |
| Schedule 1 | f1040s1 pp.1-2; i1040gi pp.91-99 | HSA income is lines 16+20, not penalties; IRA rounding/minimum; student-loan MAGI excludes its own deduction |
| Schedule 1-A | f1040s1a pp.1-2; i1040gi pp.104-110 | Business tips after allocable deductions; per-employer/per-business worksheets; floor/ceiling phaseouts; age at death |
| Schedules 2/3 | f1040s2 pp.1-2; f1040s3; i1040gi pp.111-117 | No FICA double count; memo line excluded; Schedule 3 page references; negative Form 8978 sign; per-person/per-employer SS cap |
| Income tax | i1040gi pp.36,38,68-80 | QDCGT example is $7,420: ordinary table tax $5,920 plus $1,500, limited by $8,120 regular tax |
| 8812 | f1040s8 pp.1-2; i1040s8 pp.1,4,8-9 | Joint-return TIN requirements; combat pay and business losses; Additional Medicare adjustment to ACTC FICA; Worksheet B triggers |
| 8959 | f8959; i8959 pp.1-4 | Line 19 includes uncollected Medicare codes B/N; all seven IRS examples and the joint wages/SE example tested |
| 8960 | f8960; i8960 pp.17-18,22-23 | Individual investment interest comes from Schedule A; no arbitrary tax allocation for standard-deduction filers; miscellaneous investment fees disallowed |
| 6251 | f6251 pp.1-2; i6251 pp.1-2,9-10 | Correct regular-tax comparison, refund adjustment, Schedule D worksheet transfers and fourth must-file condition |
| Employee FICA | cached `congress.usc26.2026` IRC 3101(a),(b)(1) | 6.2% Social Security and 1.45% regular Medicare rates |

Each spec's Open questions section records its corrections and implementation boundaries.
Some original “worked examples” were synthetic arithmetic checks with misleading IRS narrative
attribution. Tests retain those checks and add the actual Pub 501 and Form 8959 examples.

## Input and integration contract

`t4a-session` and the CLI select the TY2025 rule set for jurisdiction `us`. Unsupported years
and jurisdictions return an error. Demo federal rules compile only in session unit tests.
The session summary uses Form 1040 AGI, total tax, refund and amount owed. Document removal
compares before/after graphs so the delta reports lines that become zero.

Scenario and session money strings such as `"50000"` and `"50000.00"` are both money;
integer JSON/TOML values are counts. Document kind spellings follow the existing document
contract (`1099-int`, `1099-div`, `1099-g`, `1098-e`). Callers cannot overwrite derived lines
through the session, CLI scenario facts, or saved-return facts.

Interview metadata is registered for introduced facts, with typed kinds, help, citations and
relevance predicates. Repeating document/person inputs use `*` templates. Support percentages
and qualified-compensation/loan conditions are normalized factual confirmations; a dollar
amount alone never establishes eligibility. Dependent facts contain no names or identifiers.
Qualified tips and overtime amounts must already be included in income elsewhere on the return.

Use `us.person.<n>.*` for dependent facts. Aggregate eligibility/count facts feed Schedule 8812;
the graph also exposes each filing-status eligibility flag. Use actual upstream form line ids,
for example `us.schc.l31`, `us.schse.l12`, and `us.f2441.l11`. Absent upstream lines are zero;
supplied unfinished-form inputs emit `unsupported`, including supplied zero amounts. Those
transfers support worksheet development but do not certify a filing-ready return.

`t4a compute` returns values and diagnostics; `t4a check` fails on errors/unsupported diagnostics
as well as expected-line mismatches. EIC is computed (research/specs/2025/us/eic.md); a return
within the EIC limits must answer the eligibility questions or decline the credit. Synthetic
low-income cases outside the eic-* fixtures decline EIC to isolate other arithmetic.

## Validation

- `tests/data/tax-table-2025.csv` contains 2,062 contiguous published IRS rows, extracted from
  the pinned PDF rather than generated from the implementation. Tests check each interval's
  first and last cent for all five statuses. Reproduce with
  `python research/extract_tax_table_2025.py` after installing PyMuPDF and fetching sources.
- Unit tests exercise the worked examples in the twelve specs, actual IRS examples, worksheet
  phaseouts, age/blind/dependent deductions, negative amounts, unsupported-input diagnostics,
  and incremental/full-recompute equivalence.
- Ordinary tax monotonicity is checked at every dollar through $1 million for all statuses;
  marginal bracket continuity is checked around each threshold. Phaseout tests distinguish
  continuous formulas from the legally prescribed CTC/tips/overtime/car-loan step changes.
- Ten hand-computed returns in `fixtures/synthetic/2025/federal-*.toml` cover all filing statuses,
  CTC/ODC/ACTC, qualified dividends, senior deductions, standard deduction with irrelevant SALT,
  Additional Medicare Tax, NIIT and AMT. Each fixture documents the arithmetic in `notes`.
- The initial 433-node release measurement exceeded 1 ms (about 1.30 ms). A reverse-dependency
  index reduced it to about 163 microseconds per wage change. Re-run the final graph with
  `cargo test -p t4a-fed-2025 --release --test federal incremental_recompute_latency -- --ignored --nocapture`.
  Registration batches rebuild topology and dependency indexes once for the form family.

## Remaining verification and unsupported scope

Paper-filing/package selection, the separate investment/retirement/HSA/itemized/self-employment/
other-credit specifications, California and unused parameter groups are outside this verification.
The existing desktop app still uses its mock engine; this task wires the session and CLI only.

The following need further implementation/source verification before they can be accepted as
supported returns: released-claim/Form 8332 cases and multiple support agreements; specialized
residency/QSS exceptions; IRA low-compensation joint-return exceptions; tax-benefit refunds for
prior-year itemizers; complex retirement-plan and health-insurance deductions; credit-limit
Worksheet B; RRTA ACTC/excess-withholding worksheets; AMTFTC/ATNOLD and specialized AMT
adjustments; Schedule D/AMT refiguring; and the other unfinished upstream forms. Monetary form
lines expose explicit unsupported boundaries for those situations. Bank/identity fields belong
to the PDF/identity layer, not this computation graph.

No live taxpayer returns or commercial tax software were read or run.

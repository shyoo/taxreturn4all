# Foreign tax credit election without Form 1116 — TY2025

| | |
|---|---|
| Form | `f1116` |
| Sources | `irs.i1116.2025`, `irs.f1040s3.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex second-agent review, 2026-10-21: every election line, threshold, creditability condition, carryover restriction and both worked examples checked against cached final i1116 (2025), printed Dec 23, 2025, pp.1–3,19–20,25; Schedule 3 line 1 checked against cached final form. Full Form 1116 remains unsupported. Integration recheck 2026-10-22: scope and corrections recorded under Open questions. |
| Scope | Partially supported; qualified-payee-statement passive income election only; every Form1116-required situation unsupported |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-div.<n>.box7` | Money | Foreign tax paid; qualified payee statement | irs.i1116.2025 pp.1–3 |
| `us.1099-int.<n>.box6` | Money | Foreign tax paid; qualified payee statement | irs.i1116.2025 pp.1–3 |
| `us.foreign_tax.statement.<n>` | Statement/classification | Foreign-source gross income category, creditability, holding-period and related-payment facts, actual legal tax, exclusions/reductions | irs.i1116.2025 pp.1–3,19–20 |
| `us.foreign_tax.elect_without_1116` | Boolean | Annual affirmative election; credit vs deduction choice | irs.i1116.2025 pp.1–2 |
| `us.foreign_tax.carryover` | Prior-year record | Track carryovers preserved outside election year; not usable in election year | irs.i1116.2025 pp.1–2,19 |

Implemented factual confirmations: `us.foreign_tax.is_eligible_individual`,
`has_only_passive_foreign_income`, `has_all_income_on_qualified_statements`,
`has_no_line12_reductions`, `has_no_special_cases` (all prefixed `us.foreign_tax.`) and
`elect_without_1116` must each explicitly be true. `has_other_foreign_taxes` and
`has_redetermination` trigger unsupported when true. Each entered tax box requires
`us.1099-div.<n>.foreign_tax.is_eligible` (or `1099-int`) and explicit Money amounts
`refundable_excess` and `related_payment_tax`, including explicit zeroes. The eligibility
confirmation establishes ordinary holding-period compliance, eligible-country status and
all other creditability restrictions listed on p.3; it does not infer eligibility from a box.
The confirmation's interview help describes these facts. Foreign-source gross income without
withholding is covered by the return-wide passive-income and qualified-statement confirmations.

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1116.ws.election.l1` | Creditable taxes | Sum legally owed creditable foreign income taxes on qualified statements, after required reductions; not gross withholding when refund available | dollars | irs.i1116.2025 pp.1–3,19–20 |
| `us.f1116.ws.election.l2` | Election threshold | 600 MFJ;300 otherwise; total creditable taxes must not exceed threshold | dollars | irs.i1116.2025 p.1 |
| `us.f1116.ws.election.l3` | Eligible election | All foreign-source gross income passive category (including special high-taxed income/certain export-financing interest for this election); all income/taxes on qualified payee statements; l1<=l2; individual | none | irs.i1116.2025 p.1 |
| `us.f1116.ws.election.l4` | Regular tax | us.f1040.l16 + us.sch2.l1z - tax included from4972; Form8978 adjustment unsupported | dollars | irs.i1116.2025 p.25, line20 |
| `us.foreign_tax.credit` → `us.sch3.l1` | Foreign tax credit | If eligible and election made, min(l1,l4); never include NIIT or self-employment tax in regular-tax limit | dollars | irs.i1116.2025 p.2 election; p.25 line20; irs.f1040s3.2025 p.1 line1 |

## Conditions and edge cases

The worksheet IDs above are internal election steps, not printed Form1116 lines; no Form1116 is produced. Qualified statements include1099DIV,1099INT and certain K1/K3 or substitute statements; phase1 supports ordinary1099 passive-income statements only and diagnoses K1/K3 or unclear character (irs.i1116.2025 p.1). All foreign gross income must pass, including income with no tax withheld. The threshold is on total creditable tax, not the amount remaining after limiting credit to regular tax.

Creditability must be established: no refundable excess, subsidy or contingent tax, disallowed-country tax, insufficient holding period, related-payment withholding or other listed disallowance. Ordinary dividend/property holding test is at least16 days in31-day window beginning15 days before ex-date/payment right; special preferred-stock rules need further source review and are unsupported (irs.i1116.2025 p.3). Any unanswered condition blocks the election calculation.

General reductions from Form1116 line12 still apply despite exemption. Excluded foreign earned income, boycott, foreign oil/gas and other special reduction facts are unsupported, not assumed zero (irs.i1116.2025 pp.2,19–20).

No carryover to/from an election year. Preserve unrelated-year carryovers and their original expiration; the election does not extend carry periods. Never generate current-year excess carryover from this election. Taxpayer can choose eligible deduction instead, with no duplicate credit/deduction on same eligible taxes (irs.i1116.2025 pp.1–2,19).

Unsupported: threshold exceeded; any nonpassive foreign gross income; nonqualified statement income; foreign tax redeterminations; Form1116/SchB/SchC requirement; Form2555, Form8978, estate/trust/nonresident or territorial special cases. Emit explicit unsupported; do not cap tax to threshold and claim election (irs.i1116.2025 pp.1–3,19–20,25).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| irs.i1116.2025 p.3, refundable-tax example | CountryX withholding25; treaty legal liability15; refund available10 | Only15 creditable whether refund claimed or not |
| irs.i1116.2025 p.3, related-dividend-payment example | Foreign dividend withholding; obligation to pay equivalent dividends to another person | No foreign tax credit for those dividend withholding taxes |

## Changes from prior year

The2025 instruction confirms election300/600 and smaller-of regular-tax limit. P.L.119-21 senior deduction affects full Form1116 limitation, which is outside scope; do not apply that taxable-income limitation to the exemption election (irs.i1116.2025 pp.1–2).

## Open questions

- Verified correction: the election explicitly waives Form 1116 lines 15–23, but p.2
  separately imposes the smaller-of-total-tax-or-regular-tax rule. The engine applies only
  that regular-tax ceiling; it does not impose the foreign/worldwide taxable-income fraction.
- Verified clarification: the p.3 related-payment example has no dollar amount. The test's
  25 withholding is synthetic; the source establishes its complete disallowance.
- Verified clarification: country eligibility is a required normalized factual confirmation,
  not an inferred whitelist. Preferred-stock extended holding periods and unreviewed country
  eligibility remain unsupported; a user cannot establish these merely by entering withholding.
- The annual 300/600 thresholds are in `foreign-tax-params.toml` with the p.1 citation,
  isolated from concurrently edited shared parameters. Holding-period days are interview
  factual criteria; this module does not calculate date windows or preferred-stock periods.
- The engine deducts explicit refundable excess and related-payment withholding from each
  statement. Other p.3 disallowances must be absent under the statement review confirmation.
  Missing confirmation, missing zero disallowance amounts, invalid negative amounts,
  reductions, redeterminations, nonpassive income, unsupported statements, threshold excess,
  Form 2555/8978, CFC/PTEP, territories, foreign-currency conversion and full Form 1116 are
  explicit error/unsupported boundaries. The no-special-cases confirmation covers otherwise
  unmodeled special situations. Simultaneous foreign-income-tax deduction input is blocked.
- Prior-year carryover persistence is a save-file responsibility: this module neither consumes
  prior carryovers nor creates an election-year excess carryover. The interview explains that
  the original expiration remains unchanged; no carryover is erased or extended.
- Boundary review covers every supplied `us.f1116.**` fact, including supplied zeroes,
  arbitrary printed lines such as `us.f1116.l1` and unimplemented worksheet facts. Only
  the four computed `us.f1116.ws.election.l1` through `l4` steps are allowed. The review
  emits unsupported diagnostics and blocks the credit for all other Form 1116 facts.
  The actual Schedule A deduction input is `us.scha.taxes.foreign_income`; the obsolete
  draft alias `us.scha.foreign_income_tax` was corrected during integration. Supplying the
  deduction with the credit election both blocks the credit and emits Schedule A's
  duplicate credit/deduction error, even where the standard deduction would be larger.
- Validation: both actual i1116 p.3 examples, single/MFJ threshold edges, regular-tax ceiling,
  combined INT/DIV statements, total-line rounding, full-form boundary checks, a cross-form
  credit/deduction conflict and missing/special eligibility boundaries have nine dedicated
  graph integration tests in `tests/foreign_tax_credit.rs`. The synthetic
  `foreign-credit-election.toml` documents all arithmetic and supplies affirmative factual review.

- Integration recheck (Codex, 2026-10-22): re-read cached final i1116 pp.1-3 and i6251 p.10. The elected eligible credit transfers to Schedule 3 line 1 and, as i6251 expressly requires for the no-1116 election, the same amount transfers to Form 6251 line 8. A cross-form regression confirms both and Form 1040 line 20. Full Form 1116 and standalone AMTFTC calculations remain unsupported.

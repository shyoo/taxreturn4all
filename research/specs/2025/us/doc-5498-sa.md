# Form 5498-SA source-document mapping — TY2025

| | |
|---|---|
| Form | `5498-sa` |
| Sources | `irs.i1099sa.2025`, `irs.f5498sa.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex second agent, 2026-10-21: every numbered box/form line, listed parameter, condition and worked example independently checked in hash-verified cached PDFs; final i8889 Nov.25,2025 and p969 Feb.11,2026; implementation boundaries below |
| Scope | Partially supported; every numbered box retained; unsupported paths diagnosed |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.5498-sa.<n>.box1` | Money | Employee/self-employed Archer MSA contributions | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box2` | Money | Total contributions made in2025 | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box3` | Money | Contributions made in2026 for2025 | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box4` | Money | Rollover contributions | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box5` | Money | Year-end fair market value | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box6` | Enum | Account type | irs.f5498sa.2025 p.3 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.5498-sa.<n>.box1` | Employee/self-employed Archer MSA contributions | Archer MSA unsupported; not HSA contributions | preserve source cents; round at destination | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box2` | Total contributions made in2025 | Reconcile personal/employer/IRA funding and designated year; includes 2024 contributions made in2025; NOT automatically f8889 l2 | preserve source cents; round at destination | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box3` | Contributions made in2026 for2025 | Reconcile with contribution ledger and W2 employer adjustments; allocate by source to f8889 l2/l9/l10 | preserve source cents; round at destination | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box4` | Rollover contributions | Reconcile rollover receipts; not deductible and not limit-consuming; do not add to l2 | preserve source cents; round at destination | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box5` | Year-end fair market value | Retain HSA year-end value for f5329 excess-contribution tax; not taxable income | preserve source cents; round at destination | irs.f5498sa.2025 p.3 |
| `us.5498-sa.<n>.box6` | Account type | HSA f8889; Archer or MA MSA unsupported Form8853 | none | irs.f5498sa.2025 p.3 |

## Conditions and edge cases

Keep this information form; do not attach it to return. Boxes2/3 alone do not identify deductible contributions: obtain actual contribution year/source ledger and W2 codeW. Box2 includes qualified IRA funding distributions; box4 excludes them. Direct HSA trustee transfers and repaid mistaken distributions are not contributions for this reporting (irs.i1099sa.2025 pp.1,3–4). Each `<n>` has owner, year and corrected flag; identity/account fields are local PII. Unsupported Archer/MA MSA, qualified IRA funding distribution, nonspouse inheritance (irs.f5498sa.2025 p.3; irs.i1099sa.2025 p.3).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| No numerical worked example in the cited recipient instructions | — | Mapping/validation cases are specified above; no invented IRS example |

## Changes from prior year

2025 printed form checked; box3 refers to2026 contributions designated2025; no inference from calendar-year totals (irs.f5498sa.2025 pp.2–3).

## Open questions

No new mapping parameters; HSA contribution limits reuse `us.param.hsa.*`. Form5329 must consume year-end FMV only for its specified excise-tax limitation. Source ledger is required if box2 cannot be reconciled (irs.i1099sa.2025 p.4).

### Second-agent verification and implementation boundary

Cached printed TY2025 form p.3 and 2025 payer instructions pp.3–4 checked independently: boxes1–6, rollover exclusion from boxes1–3, designated-year distinction, IRA-funding inclusion and no-attachment instruction agree. No numerical worked example is published. Native checkbox `box6.hsa=true` identifies HSA. Box5 supplies the year-end value used to limit Form5329 excise tax. Boxes2/3 require a personal/employer/designated-year ledger and never automatically create a deduction. Unreconciled contribution sources, IRA funding, nonspouse inheritance and Archer/MA MSA remain unsupported. Preserve source cents until destination rounding.

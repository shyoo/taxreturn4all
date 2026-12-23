# <Form / worksheet name> — TY<year>

| | |
|---|---|
| Form | `<form id>` (e.g. `f1040`, `scha`) |
| Sources | `research/sources/*.toml` ids, e.g. `irs.i1040.2025`, `irs.f1040.2025` |
| Author | <agent/person, date> |
| Verifier | <agent/person, date> — **unverified** until filled |
| Scope | Supported / partially supported (list exclusions) |

## Inputs

Facts this form reads that are not lines of another form (taxpayer answers, source-document boxes).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box1` | Money | Wages, tips, other compensation | f W-2 (2025) box 1 |

## Lines

One row per printed line and per worksheet line used. Formula in plain terms, referencing line ids.

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.l1a` | Total amount from Form(s) W-2, box 1 | Σ `us.w2.*.box1` | dollars | i1040 (2025) p.xx, Line 1a |

## Conditions and edge cases

Eligibility tests, phase-outs, "if zero or less enter -0-", checkboxes, elections, and every
situation the form covers that we do **not** support (the engine must emit an unsupported-situation
diagnostic for these, never a silent wrong answer).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|

## Changes from prior year

What changed versus the prior tax year's form and why (legislation / inflation adjustment), with
citations.

## Open questions

Ambiguities found while reading the sources, and how they were resolved (with citation) or that they
remain open.

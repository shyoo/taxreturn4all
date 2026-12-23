# Form 1099-SA source-document mapping — TY2025

| | |
|---|---|
| Form | `1099-sa` |
| Sources | `irs.i1099sa.2025`, `irs.i8889.2025`, `irs.f1099sa.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex second agent, 2026-10-21: every numbered box/form line, listed parameter, condition and worked example independently checked in hash-verified cached PDFs; final i8889 Nov.25,2025 and p969 Feb.11,2026; implementation boundaries below |
| Scope | Partially supported; every numbered box retained; unsupported paths diagnosed |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-sa.<n>.box1` | Money | Gross distribution | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box2` | Money | Earnings on excess contributions | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box3` | Enum | Distribution code | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box4` | Money | FMV on date of death | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box5` | Enum | Account type | irs.f1099sa.2025 p.3 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.1099-sa.<n>.box1` | Gross distribution | HSA to us.f8889.<owner>.l14a; box2 already included; do not add again | preserve source cents; round at destination | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box2` | Earnings on excess contributions | Taxable other income in distribution year, even if spent on medical expenses; timely excess return including earnings to f8889 l14b | preserve source cents; round at destination | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box3` | Distribution code | 1 normal; 2 returned excess; 3 disability; 4 death other than6; 5 prohibited transaction; 6 after-year-of-death nonspouse. Codes4–6 unsupported; code3 may exempt additional tax; code2 requires correction facts | none | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box4` | FMV on date of death | Inherited/decedent path unsupported; never count as ordinary qualified expense | preserve source cents; round at destination | irs.f1099sa.2025 p.3 |
| `us.1099-sa.<n>.box5` | Account type | HSA routes f8889; Archer/MA MSA unsupported Form8853 | none | irs.f1099sa.2025 p.3 |

## Conditions and edge cases

Each instance `<n>` has owner taxpayer/spouse, calendar year2025, corrected-state flag and local identity metadata. Names, TINs, addresses and account number are PII and remain outside research/fixtures; never deduplicate by amount alone (irs.f1099sa.2025 pp.2–3). File Form8889 even for entirely tax-free HSA distributions. Trustee does not certify qualified expenses. Direct trustee transfers are not reported distributions; use corrected statements for permitted mistaken-distribution repayments (irs.i1099sa.2025 pp.1–2). Require dates and rollover/expense substantiation. Unsupported inherited nonspouse/estate, prohibited transaction, Archer/MA MSA (irs.f1099sa.2025 p.3).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| No numerical worked example in the cited recipient instructions | — | Mapping/validation cases are specified above; no invented IRS example |

## Changes from prior year

Retrieved form is printed Rev.April2025 continuous use, not a year-specific tax-rule change; calendar year must be2025 (irs.f1099sa.2025 pp.1–2).

## Open questions

Use f8889 parameters `us.param.hsa.self_only`, `.family`, `.catch_up`; no additional mapping thresholds. Earnings other-income destination must be coordinated with Schedule1 line8z; do not send returned earnings into both l16 and other income (irs.f1099sa.2025 p.3; irs.i8889.2025 p.8).

### Second-agent verification and implementation boundary

Cached Rev.April2025 recipient p.3 and 2025 payer instructions pp.1–2 checked independently: boxes1–5 and all six distribution-code meanings agree; no numerical worked example is published. Clarification: code2 also covers PATRIOT Act account closure, so it alone cannot certify timely excess correction (i1099sa p.2). The owner ledger identifies the full line14b exclusion and the principal attributable to2025. Returned earnings box2 go to Schedule1 line8z once and are already in gross box1. The native checkbox fact `box5.hsa=true` identifies HSA; Archer/MA MSA and codes4–6 are unsupported. Actual qualified expenses, correction/rollover timing and partial disability/age65 exceptions are separately substantiated under f8889. Identity/account fields remain local, outside fixtures.

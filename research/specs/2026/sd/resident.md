# South Dakota Individual Income Tax (None) — TY2026

| | |
|---|---|
| Form | None (`NoIncomeTax` regime; South Dakota imposes no individual income tax and requires no individual income tax return) |
| Sources | `sd-dor.individuals-taxes.2026`, `sd-dor.businesses-taxes.2026`, `sd-leg.constitution.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Supported: Full-year, part-year, and nonresident summary (`sd.summary.agi`, `sd.summary.total_tax = $0`, `sd.summary.refund_or_owed`) and erroneous SD withholding check (`sd.scope`). Out of scope / `Unsupported`: South Dakota Bank Franchise Tax (SDCL Chapter 10-43), sales/use/excise taxes, property taxes, or any `sd.unsupported.*` marker facts. |

## Summary of TY2026 Legal Status

1. **No state individual income tax:** `sd-dor.individuals-taxes.2026` confirms South Dakota imposes no individual state income tax, inheritance tax, or estate tax.
2. **No general corporate income tax:** `sd-dor.businesses-taxes.2026` confirms no general corporate income tax (aside from specialized bank franchise tax).
3. **Constitutional framework:** `S.D. Const. art. XI, §§ 2, 13, 14` (`sd-leg.constitution.2026` pp. 51, 53–54) require either voter initiative or a two-thirds legislative supermajority to enact any new income tax; no individual income tax has been enacted.

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `sd.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | Engine residency input |
| `us.w2.*.box15` / `.box17` | Text / Money | W-2 Box 15 state code (`"SD"`) and Box 17 withholding | Form W-2 boxes 15, 17 |
| `us.1099-*.state` / withholding | Money | State tax withheld on Forms 1099 / W-2G matching `"SD"` | Forms 1099 / W-2G |
| `sd.unsupported.*` | Any | Marker facts for out-of-scope specialized taxes | Engine scope boundary |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `sd.summary.agi` | South Dakota Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `sd-dor.individuals-taxes.2026` |
| `sd.summary.total_tax` | South Dakota individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | `sd-dor.individuals-taxes.2026`; `sd-leg.constitution.2026` |
| `sd.summary.refund_or_owed` | South Dakota refund or amount owed | `sum_state_w2_withholding("SD") + sum_state_1099_withholding("SD") - sd.summary.total_tax` | whole dollars | `sd-dor.individuals-taxes.2026` |
| `sd.scope` | South Dakota scope and zero-withholding check | Emits `Warning` if SD state withholding `> $0`; emits `Unsupported` for any `sd.unsupported.*` | boolean | `sd-dor.individuals-taxes.2026` |

## Conditions and edge cases

1. **No filing requirement:** `primary_form()` is `None` and `forms()` is empty.
2. **All personal income categories untaxed:** Wages, interest, dividends, capital gains, retirement distributions, and Social Security incur **`$0`** South Dakota tax.
3. **Erroneous SD withholding:** Non-zero `"SD"` state withholding emits a `Severity::Warning` diagnostic, and `sd.summary.refund_or_owed` equals the overwithheld amount.
4. **Out-of-scope / `Unsupported` boundaries:** Bank Franchise Tax (SDCL Ch. 10-43) and sales/use/excise/property taxes trigger `Diagnostic::unsupported` via `sd.unsupported.*`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`sd-single-wages-investments`) | Single SD resident, W-2 `$72,000` (`box17 = 0`), 1099-INT `$3,000` | `sd.summary.agi = 75000`, `sd.summary.total_tax = 0`, `sd.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ (`sd-mfj-retirement-capital-gains`) | MFJ SD residents, W-2 `$40,000`, 1099-R `$54,000`, LTCG `$12,000` | `sd.summary.agi = 106000`, `sd.summary.total_tax = 0`, `sd.summary.refund_or_owed = 0` |

## Changes from prior year

- **TY2025 -> TY2026:** No change (`sd-dor.individuals-taxes.2026`).

## Open questions

- None (`sd-dor.individuals-taxes.2026`, `sd-dor.businesses-taxes.2026`, `sd-leg.constitution.2026`).

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter sd-2026`: verified 3/3 pinned sources (`sd-dor.individuals-taxes.2026`, `sd-dor.businesses-taxes.2026`, `sd-leg.constitution.2026`).
  - Audited cached sources directly: confirmed `S.D. Const. art. XI, §§ 2, 13, 14` (pp. 51, 53–54) voter-initiative / two-thirds supermajority requirement and SD DOR individual/business tax pages showing no individual or general corporate income tax.
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `sd.summary.{agi,total_tax,refund_or_owed}`, `sd.scope`) and verified both worked examples in Python `Decimal`.

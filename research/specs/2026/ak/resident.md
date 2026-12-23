# Alaska Individual Income Tax — TY2026

| | |
|---|---|
| Form | None (`ak` has no state individual income tax return) |
| Sources | `ak-dor.spring-forecast.2026`, `ak-leg.as43-20.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year, part-year, and nonresident individual income tax summary (`$0.00` state individual income tax; federal AGI reference; state-filtered W-2/1099 withholding refund/error check; explicit `ak.unsupported.*` boundary gate). Unsupported / out of scope: corporate net income tax (`AS 43.20.011(e)`), petroleum/oil & gas taxes, fisheries/mining/excise/gaming taxes, local/municipal taxes, unappropriated statutory individual credits (`AS 43.20.012(b)`, `AS 43.20.013`), and any fact matching `ak.unsupported.*`. |

## Statutory Authority

- **Repeal of prior individual tax:** `AS 43.20.010` ("Tax on individuals, fiduciaries, and corporations") was repealed by `§ 13 ch 70 SLA 1975`. Individual tax rate subsections `AS 43.20.011(a)–(d)` and `(f)` were repealed by `§ 10 ch 1 SSSLA 1980` (`ak-leg.as43-20.2026`).
- **Statutory exclusion of individuals:** `AS 43.20.012(a)(1)–(2)` states: *"The tax imposed by this chapter does not apply to (1) an individual; (2) a fiduciary"* (`ak-leg.as43-20.2026`).
- **TY2026 tax law confirmation:** Alaska Department of Revenue, *Spring 2026 Revenue Forecast* press release (`26-003`, March 13, 2026; `ak-dor.spring-forecast.2026`), confirms Unrestricted General Fund revenues derive from the Permanent Fund POMV transfer and oil/gas/corporate/excise sources, with no individual income tax enacted for TY2026.

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ak.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | `AS 43.20.012(a)(1)` (no tax applies regardless of residency) |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.w2.*.box15` | Text | W-2 Box 15 employer state code (case-insensitive match against `"AK"`) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | W-2 Box 17 state income tax withheld | Form W-2 box 17 |
| `us.w2g.*.box13`/`box15`, `us.1099-*` state boxes | Text / Money | State-coded withholding from W-2G, 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K filtered by `"AK"` | Federal information returns |
| `ak.unsupported.*` | Any | Explicit unsupported-scope trigger facts (e.g., `ak.unsupported.corporate_income_tax`, `ak.unsupported.as43_20_013_credit`) | Engine boundary guard |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ak.summary.agi` | Alaska Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `AS 43.20.012(a)(1)`; `ak-leg.as43-20.2026` |
| `ak.summary.total_tax` | Alaska individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | `AS 43.20.012(a)(1)`; `AS 43.20.011(a)-(d), (f)` [Repealed 1980] |
| `ak.summary.refund_or_owed` | Alaska refund or amount owed | `(Σ AK-filtered W-2 Box 17 + Σ AK-filtered 1099/W-2G withholding) - ak.summary.total_tax` | whole dollars | `AS 43.20.012(a)(1)` |
| `ak.scope` | Alaska scope and zero-withholding check | `true`; emits `Unsupported` for each `ak.unsupported.*` fact and `Warning` if AK withholding > `$0.00` | boolean | `AS 43.20.012(a)(1)`; `ak-dor.spring-forecast.2026` |

## Conditions and edge cases

1. **Zero individual income tax across all residencies:** Under `AS 43.20.012(a)(1)`, `ak.summary.total_tax` is `$0.00` for `full_year_resident`, `part_year_resident`, and `nonresident` taxpayers.
2. **Non-zero W-2 / 1099 withholding warning:** Non-zero `"AK"` state income tax withholding emits a `Severity::Warning` diagnostic alerting the user of a likely employer/payer reporting error, and `ak.summary.refund_or_owed` reflects `withheld - $0.00`.
3. **State isolation:** Only documents whose state code matches `"AK"` contribute to `ak.summary.refund_or_owed` and the withholding warning.
4. **Non-individual and unappropriated credits (unsupported):** Corporate net income tax (`AS 43.20.011(e)`), unappropriated `AS 43.20.013` credits, and non-income taxes are out of scope; asserting `ak.unsupported.*` emits `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`ak-single-w2`) | Single, `ak.residency = "full_year_resident"`, W-2 AK Box 1 `$75,000`, Box 17 `$0` | `ak.summary.agi = 75000`, `ak.summary.total_tax = 0`, `ak.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ Isolation (`ak-mfj-state-isolation`) | MFJ, `ak.residency = "full_year_resident"`, W-2 #0 AK `$90,000` (`box17 = 0`), W-2 #1 CA `$50,000` (`box17 = 2,500`) | `ak.summary.agi = 140000`, `ak.summary.total_tax = 0`, `ak.summary.refund_or_owed = 0` |
| Synthetic TY2026 Unsupported (`ak-unsupported`) | Single, `ak.residency = "full_year_resident"`, `ak.unsupported.corporate_income_tax = true`, W-2 AK `$60,000` | `ak.summary.agi = 60000`, `ak.summary.total_tax = 0`, `expected_unsupported = ["ak.unsupported.corporate_income_tax"]` |

## Changes from prior year

- No individual income tax changes for TY2026 (`AS 43.20.012(a)(1)` remains unchanged; confirmed by `ak-dor.spring-forecast.2026` and `ak-leg.as43-20.2026`).

## Open questions

- None for TY2026 individual income tax (`$0.00`).

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter ak-2026`: verified 2/2 pinned sources (`ak-dor.spring-forecast.2026`, `ak-leg.as43-20.2026`).
  - Audited cached sources directly: confirmed `AS 43.20.010` repealed (1975), `AS 43.20.011(a)–(d), (f)` repealed (1980), `AS 43.20.012(a)(1)–(2)` exempting individuals/fiduciaries, and March 13, 2026 DOR Spring Forecast release (`26-003`).
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `ak.summary.{agi,total_tax,refund_or_owed}`, `ak.scope` withholding warning & `ak.unsupported.*` guard) and verified all 3 worked examples in Python `Decimal`.

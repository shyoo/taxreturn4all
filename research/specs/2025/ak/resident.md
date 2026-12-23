# Alaska Individual Income Tax — TY2025

| | |
|---|---|
| Form | None (`ak` has no state individual income tax return) |
| Sources | `ak.statutes.as43_20.2025`, `ak.dor.revenue_forecast.2025` |
| Author | Worker W1-A1, 2026-11-21 |
| Verifier | Worker W1-B1, Verified (2026-11-21) |
| Scope | Full-year, part-year, and nonresident individual income tax summary (`$0.00` state individual income tax; federal AGI reference; state-filtered W-2/1099 withholding refund/error check; explicit `ak.unsupported.*` boundary gate). Unsupported / out of scope: corporate net income tax (`AS 43.20.011(e)`), petroleum/oil & gas taxes, fisheries/mining/excise/gaming taxes, local/municipal taxes, unappropriated statutory individual credits (`AS 43.20.012(b)`, `AS 43.20.013`), and any fact matching `ak.unsupported.*`. |

## Statutory Authority

- **Repeal of prior individual tax:** `AS 43.20.010` ("Tax on individuals, fiduciaries, and corporations") was repealed by `§ 13 ch 70 SLA 1975`. Individual tax rate subsections `AS 43.20.011(a)–(d)` and `(f)` were repealed by `§ 10 ch 1 SSSLA 1980` (`ak.statutes.as43_20.2025`).
- **Statutory exclusion of individuals:** `AS 43.20.012(a)(1)–(2)` states: *"The tax imposed by this chapter does not apply to (1) an individual; (2) a fiduciary"* (`ak.statutes.as43_20.2025`).
- **TY2025 tax law confirmation:** Alaska Department of Revenue, Tax Division, *Fall 2025 Revenue Forecast Summary Tables* (Revised `2025-12-11`, "assumes tax laws in place as of December 2025"), Tables 2-1 and 2-2 (`ak.dor.revenue_forecast.2025`), enumerates all state unrestricted and restricted revenue sources (Permanent Fund, petroleum taxes, corporate income tax, excise taxes, fisheries, mining, and gaming) with no individual income tax.

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ak.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | `AS 43.20.012(a)(1)` (no tax applies regardless of residency) |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (referenced for summary display) | `us.f1040` (2025) line 11b / 11a |
| `us.w2.*.box15` | Text | W-2 Box 15 employer state code (case-insensitive match against `"AK"`) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | W-2 Box 17 state income tax withheld | Form W-2 box 17 |
| `us.w2g.*.box13`/`box15`, `us.1099-*` state boxes | Text / Money | State-coded withholding from W-2G, 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K filtered by `"AK"` | Federal information returns |
| `ak.unsupported.*` | Any | Explicit unsupported-scope trigger facts (e.g. `ak.unsupported.corporate_income_tax`, `ak.unsupported.as43_20_013_credit`) | Engine boundary guard |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ak.summary.agi` | Alaska Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `AS 43.20.012(a)(1)`; `us.f1040` (2025) line 11b |
| `ak.summary.total_tax` | Alaska individual income tax | `0.00` (`Money::ZERO`) | whole dollars | `AS 43.20.012(a)(1)`; `AS 43.20.011(a)-(d), (f)` [Repealed 1980] |
| `ak.summary.refund_or_owed` | Alaska refund or amount owed | `(Σ AK-filtered W-2 Box 17 + Σ AK-filtered 1099/W-2G withholding) - ak.summary.total_tax` | whole dollars | `AS 43.20.012(a)(1)` |
| `ak.scope` | Alaska scope and zero-withholding check | `true`; emits `Unsupported` for each `ak.unsupported.*` fact and `Warning` if AK withholding > `0.00` | boolean | `AS 43.20.012(a)(1)`; `ak.dor.revenue_forecast.2025` Tables 2-1, 2-2 |

## Conditions and edge cases

1. **Zero individual income tax across all residencies:** Because `AS 43.20.012(a)(1)` exempts all individuals from the Alaska Net Income Tax Act, `ak.summary.total_tax` is `0.00` for `full_year_resident`, `part_year_resident`, and `nonresident` taxpayers.
2. **Non-zero W-2 / 1099 withholding warning:** Alaska levies no individual wage or income tax and requires no state income tax withholding. If any W-2 (`box15 == "AK"`, case-insensitive) or 1099/W-2G reports state income tax withheld `> 0.00`, `ak.scope` emits a `Severity::Warning` diagnostic alerting the user that non-zero `AK` withholding may indicate an employer/payer reporting error, and `ak.summary.refund_or_owed` reflects the overwithheld amount (`withheld - 0.00`).
3. **State isolation:** Only W-2 and 1099/W-2G documents whose state code matches `"AK"` (case-insensitive, trimmed) contribute to `ak.summary.refund_or_owed` and the `ak.scope` withholding warning. Withholding for another state (e.g., `"CA"`, `"NY"`) on another W-2 is ignored by Alaska rules.
4. **Permanent Fund Dividend (PFD):** The Alaska Permanent Fund Dividend is distributed by the state and is not subject to Alaska state income tax, though it remains reportable on the taxpayer's *federal* Form 1040 Schedule 1 (`us.sch1`).
5. **Statutory individual credits (`AS 43.20.012(b)`, `AS 43.20.013`):** `AS 43.20.013` describes political contribution ($100 cap) and 16% dependent-care credits, but `AS 43.20.013(c)` specifies that *"payment may not be made without an appropriation for that purpose."* These credits are unappropriated/out of scope; any assertion under `ak.unsupported.*` triggers `Severity::Unsupported`.
6. **Non-individual and local taxes (unsupported):** Corporate net income tax (`AS 43.20.011(e)`), petroleum production/property taxes, mining/fisheries/excise taxes, and municipal/borough local sales or property taxes are outside individual income tax scope. Asserting `ak.unsupported.*` emits `Severity::Unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/ak/ak-single-w2.toml` | Single, `ak.residency = "full_year_resident"`, W-2 AK Box 1 `$75,000`, Box 17 `$0` | `ak.summary.agi = 75000`, `ak.summary.total_tax = 0`, `ak.summary.refund_or_owed = 0` |
| `fixtures/states/2025/ak/ak-mfj-state-isolation.toml` | MFJ, `ak.residency = "full_year_resident"`, W-2 #0 AK `$90,000` (`box17 = 0`), W-2 #1 CA `$50,000` (`box17 = 2,500`) | `ak.summary.agi = 140000`, `ak.summary.total_tax = 0`, `ak.summary.refund_or_owed = 0` |
| `fixtures/states/2025/ak/ak-unsupported.toml` | Single, `ak.residency = "full_year_resident"`, `ak.unsupported.corporate_income_tax = true`, W-2 AK `$60,000` (`box17 = 0`) | `ak.summary.agi = 60000`, `ak.summary.total_tax = 0`, `ak.summary.refund_or_owed = 0`; `Unsupported` diagnostic `ak.unsupported.corporate_income_tax` |

## Changes from prior year

No individual income tax changes for TY2025; `AS 43.20.012(a)(1)` continues to exempt individuals from `AS 43.20`, as confirmed by `ak.dor.revenue_forecast.2025` (law as of December 2025). (`AS 43.20.012(c)–(d)` were previously repealed by `§ 5 ch 55 SLA 2023`.)

## Open questions

None for TY2025 individual income tax scope (`$0.00`). Verified for implementation in `t4a-states-2025`.

## Verification Log

Verified independently by Worker W1-B1 on 2026-11-21 against cached primary documents and `docs/CONVENTIONS.md`:

- **SHA-256 & source fetch (`research/sources/ak-2025.toml`):** `cargo xtask fetch-sources --filter ak-2025.toml` passed (`ok ak.dor.revenue_forecast.2025`, `ok ak.statutes.as43_20.2025`).
- **`ak.statutes.as43_20.2025.html`:** Confirmed `AS 43.20.010` repeal (`§ 13 ch 70 SLA 1975`), `AS 43.20.011(a)–(d), (f)` repeal (`§ 10 ch 1 SSSLA 1980`), `AS 43.20.011(e)` corporate income tax, `AS 43.20.012(a)(1)–(2)` verbatim exclusion of individuals and fiduciaries, `AS 43.20.012(c)–(d)` repeal (`§ 5 ch 55 SLA 2023`), and `AS 43.20.013(a)–(c)` individual tax credits and appropriation condition (`"payment may not be made without an appropriation for that purpose"`).
- **`ak.dor.revenue_forecast.2025.pdf`:** Confirmed title (*Fall 2025 Revenue Forecast Summary Tables*), revision `12/11/2025`, key assumption (`"This forecast assumes tax laws in place as of December 2025"`), and Tables 2-1 / 2-2 listing state revenue sources (Permanent Fund, petroleum taxes, corporate income tax, excise taxes, fisheries, mining, gaming) with no individual income tax.
- **`crates/t4a-states-2025/params/ak.toml` & fixtures (`fixtures/states/2025/ak/*.toml`):** Confirmed parameter metadata/citations, TOML parsing, federal/state `[expected]` arithmetic (`ak-single-w2`, `ak-mfj-state-isolation`, `ak-unsupported`), and `expected_unsupported` boundary alignment.

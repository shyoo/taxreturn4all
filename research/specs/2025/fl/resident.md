# Florida Individual Income Tax — TY2025

| | |
|---|---|
| Form | None (`fl` has no state individual income tax return) |
| Sources | `fl.const.art7_s5.2025`, `fl.dor.gt800025.2025` |
| Author | Worker W1-A1, 2026-11-21 |
| Verifier | Worker W1-B1, Verified (2026-11-21) |
| Scope | Full-year, part-year, and nonresident individual income tax summary (`$0.00` state individual income tax; federal AGI reference; state-filtered W-2/1099 withholding refund/error check; explicit `fl.unsupported.*` boundary gate). Unsupported / out of scope: Florida corporate income/franchise tax (`Fla. Const. art. VII, § 5(b)`), sales and use tax (Form DR-15MO), documentary stamp tax, nonrecurring intangible tax on mortgages/liens, local ad valorem property tax, reemployment tax, and any fact matching `fl.unsupported.*`. |

## Constitutional and Administrative Authority

- **Constitutional prohibition:** `Fla. Const. art. VII, § 5(a)` (*Estate, inheritance and income taxes — Natural persons*) provides: *"No tax upon estates or inheritances or upon the income of natural persons who are residents or citizens of the state shall be levied by the state, or under its authority, in excess of the aggregate of amounts which may be allowed to be credited upon or deducted from any similar tax levied by the United States or any state"* (`fl.const.art7_s5.2025`).
- **Florida DOR TY2025 guidance:** Florida Department of Revenue, *Tax Information for New Residents* (`GT-800025`, `R. 08/25`), p. 3 (`fl.dor.gt800025.2025`), states: *"Florida does not impose personal income tax, inheritance tax, gift taxes, or tax on intangible personal property."*

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `fl.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | `GT-800025 (R. 08/25)` p. 1; `Fla. Const. art. VII, § 5(a)` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (referenced for summary display) | `us.f1040` (2025) line 11b / 11a |
| `us.w2.*.box15` | Text | W-2 Box 15 employer state code (case-insensitive match against `"FL"`) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | W-2 Box 17 state income tax withheld | Form W-2 box 17 |
| `us.w2g.*.box13`/`box15`, `us.1099-*` state boxes | Text / Money | State-coded withholding from W-2G, 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K filtered by `"FL"` | Federal information returns |
| `fl.unsupported.*` | Any | Explicit unsupported-scope trigger facts (e.g. `fl.unsupported.use_tax_dr15mo`, `fl.unsupported.corporate_income_tax`) | Engine boundary guard |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `fl.summary.agi` | Florida Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `Fla. Const. art. VII, § 5(a)`; `us.f1040` (2025) line 11b |
| `fl.summary.total_tax` | Florida individual income tax | `0.00` (`Money::ZERO`) | whole dollars | `Fla. Const. art. VII, § 5(a)`; `GT-800025 (R. 08/25)` p. 3 |
| `fl.summary.refund_or_owed` | Florida refund or amount owed | `(Σ FL-filtered W-2 Box 17 + Σ FL-filtered 1099/W-2G withholding) - fl.summary.total_tax` | whole dollars | `Fla. Const. art. VII, § 5(a)`; `GT-800025 (R. 08/25)` p. 3 |
| `fl.scope` | Florida scope and zero-withholding check | `true`; emits `Unsupported` for each `fl.unsupported.*` fact and `Warning` if FL withholding > `0.00` | boolean | `Fla. Const. art. VII, § 5(a)`; `GT-800025 (R. 08/25)` p. 3 |

## Conditions and edge cases

1. **Zero individual income tax across all residencies:** Under `Fla. Const. art. VII, § 5(a)` and `GT-800025 (R. 08/25)` p. 3, Florida levies no personal income tax on natural persons. `fl.summary.total_tax` is `0.00` for `full_year_resident`, `part_year_resident`, and `nonresident` taxpayers.
2. **Non-zero W-2 / 1099 withholding warning:** Florida imposes no individual wage or income tax and no individual income tax withholding. If any W-2 (`box15 == "FL"`, case-insensitive) or 1099/W-2G reports state income tax withheld `> 0.00`, `fl.scope` emits a `Severity::Warning` diagnostic noting a potential employer/payer reporting error, and `fl.summary.refund_or_owed` reflects `withheld - 0.00`.
3. **State isolation:** Only W-2 and 1099/W-2G documents whose state code matches `"FL"` (case-insensitive, trimmed) contribute to `fl.summary.refund_or_owed` and the `fl.scope` withholding warning. Withholding for another state (e.g., `"NY"`) on another W-2 is isolated and does not affect Florida.
4. **Non-income Florida taxes (unsupported):** `GT-800025 (R. 08/25)` pp. 1–3 describes Florida's 6% sales and use tax (plus local discretionary sales surtax; Form DR-15MO), ad valorem property taxes, documentary stamp tax, nonrecurring intangible tax on mortgages/liens, and corporate income tax (`Fla. Const. art. VII, § 5(b)`). None of these are individual income taxes, and all are outside scope; asserting `fl.unsupported.*` emits `Severity::Unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/fl/fl-single-w2.toml` | Single, `fl.residency = "full_year_resident"`, W-2 FL Box 1 `$68,000`, Box 17 `$0` | `fl.summary.agi = 68000`, `fl.summary.total_tax = 0`, `fl.summary.refund_or_owed = 0` |
| `fixtures/states/2025/fl/fl-mfj-state-isolation.toml` | MFJ, `fl.residency = "full_year_resident"`, W-2 #0 FL `$85,000` (`box17 = 0`), W-2 #1 NY `$45,000` (`box17 = 2,200`) | `fl.summary.agi = 130000`, `fl.summary.total_tax = 0`, `fl.summary.refund_or_owed = 0` |
| `fixtures/states/2025/fl/fl-unsupported.toml` | Single, `fl.residency = "full_year_resident"`, `fl.unsupported.use_tax_dr15mo = true`, W-2 FL `$55,000` (`box17 = 0`) | `fl.summary.agi = 55000`, `fl.summary.total_tax = 0`, `fl.summary.refund_or_owed = 0`; `Unsupported` diagnostic `fl.unsupported.use_tax_dr15mo` |

## Changes from prior year

No individual income tax changes for TY2025 (`Fla. Const. art. VII, § 5(a)`; `GT-800025`, `R. 08/25`).

## Open questions

None for TY2025 individual income tax scope (`$0.00`). Verified for implementation in `t4a-states-2025`.

## Verification Log

Verified independently by Worker W1-B1 on 2026-11-21 against cached primary documents and `docs/CONVENTIONS.md`:

- **SHA-256 & source fetch (`research/sources/fl-2025.toml`):** `cargo xtask fetch-sources --filter fl-2025.toml` passed (`ok fl.dor.gt800025.2025`, `ok fl.const.art7_s5.2025`).
- **`fl.const.art7_s5.2025.html`:** Confirmed `Fla. Const. art. VII, § 5(a)` (*NATURAL PERSONS*) and `§ 5(b)` (*OTHERS*) verbatim text prohibiting any tax upon the income of natural persons who are residents or citizens of Florida in excess of aggregate federal/state credits or deductions.
- **`fl.dor.gt800025.2025.pdf`:** Confirmed publication *Tax Information for New Residents* (`GT-800025`, `R. 08/25`), p. 1 residency criteria, 6% sales/use tax + discretionary sales surtax, and Form DR-15MO (*Out-of-State Purchase Return*); p. 2 ad valorem property tax, documentary stamp tax, and nonrecurring intangible tax; and p. 3 verbatim statement (`"Florida does not impose personal income tax, inheritance tax, gift taxes, or tax on intangible personal property."`) plus corporate income tax and reemployment tax.
- **`crates/t4a-states-2025/params/fl.toml` & fixtures (`fixtures/states/2025/fl/*.toml`):** Confirmed parameter metadata/citations, TOML parsing, federal/state `[expected]` arithmetic (`fl-single-w2`, `fl-mfj-state-isolation`, `fl-unsupported`), and `expected_unsupported` boundary alignment.

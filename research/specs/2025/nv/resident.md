# Nevada Individual Income Tax — TY2025

| | |
|---|---|
| Form | None (`nv` has no state individual income tax return) |
| Sources | `nv.const.art10_s1.2025`, `nv.tax.income_tax_info.2025` |
| Author | Worker W1-A1, 2026-11-21 |
| Verifier | Worker W1-B1, Verified (2026-11-21) |
| Scope | Full-year, part-year, and nonresident individual income tax summary (`$0.00` state individual income tax; federal AGI reference; state-filtered W-2/1099 withholding refund/error check; explicit `nv.unsupported.*` boundary gate). Unsupported / out of scope: Nevada Commerce Tax (gross revenue > `$4,000,000`), sales tax, property tax, other business taxes permitted under `Nev. Const. art. 10, § 1(9)`, and any fact matching `nv.unsupported.*`. |

## Constitutional and Administrative Authority

- **Constitutional prohibition:** `Nev. Const. art. 10, § 1(9)` states: *"No income tax shall be levied upon the wages or personal income of natural persons. Notwithstanding the foregoing provision, and except as otherwise provided in subsection 1 of this Section, taxes may be levied upon the income or revenue of any business in whatever form it may be conducted for profit in the State."* (`nv.const.art10_s1.2025`).
- **Nevada Department of Taxation guidance:** *Income Tax in Nevada* (`nv.tax.income_tax_info.2025`) states: *"The State of Nevada does not impose a state income tax on individuals or participate in the administration of Federal Income Tax. This means that if you live and work in Nevada, you do not need to file a state income tax return based on your earned income, such as wages or salaries. The Department of Taxation does not require informational copies of Nevada residents' Federal Income Tax forms."*

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nv.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | `Nev. Const. art. 10, § 1(9)`; `nv.tax.income_tax_info.2025` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (referenced for summary display) | `us.f1040` (2025) line 11b / 11a |
| `us.w2.*.box15` | Text | W-2 Box 15 employer state code (case-insensitive match against `"NV"`) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | W-2 Box 17 state income tax withheld | Form W-2 box 17 |
| `us.w2g.*.box13`/`box15`, `us.1099-*` state boxes | Text / Money | State-coded withholding from W-2G, 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K filtered by `"NV"` | Federal information returns |
| `nv.unsupported.*` | Any | Explicit unsupported-scope trigger facts (e.g. `nv.unsupported.commerce_tax`, `nv.unsupported.business_tax`) | Engine boundary guard |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nv.summary.agi` | Nevada Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `Nev. Const. art. 10, § 1(9)`; `us.f1040` (2025) line 11b |
| `nv.summary.total_tax` | Nevada individual income tax | `0.00` (`Money::ZERO`) | whole dollars | `Nev. Const. art. 10, § 1(9)`; `nv.tax.income_tax_info.2025` |
| `nv.summary.refund_or_owed` | Nevada refund or amount owed | `(Σ NV-filtered W-2 Box 17 + Σ NV-filtered 1099/W-2G withholding) - nv.summary.total_tax` | whole dollars | `Nev. Const. art. 10, § 1(9)`; `nv.tax.income_tax_info.2025` |
| `nv.scope` | Nevada scope and zero-withholding check | `true`; emits `Unsupported` for each `nv.unsupported.*` fact and `Warning` if NV withholding > `0.00` | boolean | `Nev. Const. art. 10, § 1(9)`; `nv.tax.income_tax_info.2025` |

## Conditions and edge cases

1. **Zero individual income tax across all residencies:** Under `Nev. Const. art. 10, § 1(9)` and `nv.tax.income_tax_info.2025`, Nevada cannot levy an income tax on the wages or personal income of natural persons. `nv.summary.total_tax` is `0.00` for `full_year_resident`, `part_year_resident`, and `nonresident` taxpayers.
2. **Non-zero W-2 / 1099 withholding warning:** Nevada levies no individual wage or income tax and requires no employee state income tax withholding. If any W-2 (`box15 == "NV"`, case-insensitive) or 1099/W-2G reports state income tax withheld `> 0.00`, `nv.scope` emits a `Severity::Warning` diagnostic noting a potential employer/payer reporting error, and `nv.summary.refund_or_owed` reflects `withheld - 0.00`.
3. **State isolation:** Only W-2 and 1099/W-2G documents whose state code matches `"NV"` (case-insensitive, trimmed) contribute to `nv.summary.refund_or_owed` and the `nv.scope` withholding warning. Withholding for another state (e.g., `"CA"`) on another W-2 is isolated and does not affect Nevada.
4. **Business and other taxes (unsupported):** `Nev. Const. art. 10, § 1(9)` permits taxes on business income or revenue, and `nv.tax.income_tax_info.2025` notes the Nevada Commerce Tax (for businesses whose gross revenue exceeds `$4 million` in a fiscal year), sales tax, and property tax. Those taxes are outside individual income tax scope; asserting `nv.unsupported.*` emits `Severity::Unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/nv/nv-single-w2.toml` | Single, `nv.residency = "full_year_resident"`, W-2 NV Box 1 `$82,000`, Box 17 `$0` | `nv.summary.agi = 82000`, `nv.summary.total_tax = 0`, `nv.summary.refund_or_owed = 0` |
| `fixtures/states/2025/nv/nv-mfj-state-isolation.toml` | MFJ, `nv.residency = "full_year_resident"`, W-2 #0 NV `$95,000` (`box17 = 0`), W-2 #1 CA `$65,000` (`box17 = 3,100`) | `nv.summary.agi = 160000`, `nv.summary.total_tax = 0`, `nv.summary.refund_or_owed = 0` |
| `fixtures/states/2025/nv/nv-unsupported.toml` | Single, `nv.residency = "full_year_resident"`, `nv.unsupported.commerce_tax = true`, W-2 NV `$70,000` (`box17 = 0`) | `nv.summary.agi = 70000`, `nv.summary.total_tax = 0`, `nv.summary.refund_or_owed = 0`; `Unsupported` diagnostic `nv.unsupported.commerce_tax` |

## Changes from prior year

No individual income tax changes for TY2025 (`Nev. Const. art. 10, § 1(9)`; `nv.tax.income_tax_info.2025`).

## Open questions

None for TY2025 individual income tax scope (`$0.00`). Verified for implementation in `t4a-states-2025`.

## Verification Log

Verified independently by Worker W1-B1 on 2026-11-21 against cached primary documents and `docs/CONVENTIONS.md`:

- **SHA-256 & source fetch (`research/sources/nv-2025.toml`):** `cargo xtask fetch-sources --filter nv-2025.toml` passed (`ok nv.tax.income_tax_info.2025`, `ok nv.const.art10_s1.2025`).
- **`nv.const.art10_s1.2025.html`:** Confirmed `Nev. Const. art. 10, § 1(9)` verbatim text prohibiting any income tax upon the wages or personal income of natural persons while permitting taxes upon business income or revenue.
- **`nv.tax.income_tax_info.2025.html`:** Confirmed Nevada Department of Taxation guidance verbatim text (*"The State of Nevada does not impose a state income tax on individuals..."*) and references to sales tax, property tax, and Commerce Tax for businesses whose gross revenue exceeds `$4 million` in a fiscal year. Removed uncited references to Modified Business Tax and use tax from `Scope`/`Inputs`/edge-case prose.
- **`crates/t4a-states-2025/params/nv.toml` & fixtures (`fixtures/states/2025/nv/*.toml`):** Confirmed parameter metadata/citations, TOML parsing, federal/state `[expected]` arithmetic (`nv-single-w2`, `nv-mfj-state-isolation`, `nv-unsupported`), and `expected_unsupported` boundary alignment.

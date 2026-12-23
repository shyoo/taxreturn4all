# Nevada Individual Income Tax — TY2026

| | |
|---|---|
| Form | None (`nv` has no state individual income tax return) |
| Sources | `nv-leg.const-art10-s1.2026`, `nv-tax.income-tax-info.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year, part-year, and nonresident individual income tax summary (`$0.00` state individual income tax; federal AGI reference; state-filtered W-2/1099 withholding refund/error check; explicit `nv.unsupported.*` boundary gate). Unsupported / out of scope: Nevada Commerce Tax (gross revenue `> $4,000,000`), sales tax, property tax, other business taxes permitted under `Nev. Const. art. 10, § 1(9)`, and any fact matching `nv.unsupported.*`. |

## Constitutional and Administrative Authority

- **Constitutional prohibition:** `Nev. Const. art. 10, § 1(9)` (`nv-leg.const-art10-s1.2026`) states: *"No income tax shall be levied upon the wages or personal income of natural persons."*
- **Nevada Department of Taxation guidance:** `nv-tax.income-tax-info.2026` confirms: *"The State of Nevada does not impose a state income tax on individuals or participate in the administration of Federal Income Tax."*

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nv.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | `Nev. Const. art. 10, § 1(9)`; `nv-tax.income-tax-info.2026` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.w2.*.box15` / `.box17` | Text / Money | W-2 Box 15 state code (`"NV"`) and Box 17 state tax withheld | Form W-2 boxes 15, 17 |
| `us.w2g.*`, `us.1099-*` state boxes | Text / Money | State-coded withholding filtered by `"NV"` | Federal information returns |
| `nv.unsupported.*` | Any | Explicit unsupported-scope trigger facts (e.g., `nv.unsupported.commerce_tax`) | Engine boundary guard |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nv.summary.agi` | Nevada Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `Nev. Const. art. 10, § 1(9)` |
| `nv.summary.total_tax` | Nevada individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | `Nev. Const. art. 10, § 1(9)`; `nv-tax.income-tax-info.2026` |
| `nv.summary.refund_or_owed` | Nevada refund or amount owed | `sum_state_w2_withholding("NV") + sum_state_1099_withholding("NV") - nv.summary.total_tax` | whole dollars | `Nev. Const. art. 10, § 1(9)`; `nv-tax.income-tax-info.2026` |
| `nv.scope` | Nevada scope and zero-withholding check | `true`; emits `Unsupported` for `nv.unsupported.*` and `Warning` if NV withholding `> $0.00` | boolean | `Nev. Const. art. 10, § 1(9)`; `nv-tax.income-tax-info.2026` |

## Conditions and edge cases

1. **Zero individual income tax across all residencies:** `nv.summary.total_tax` is `$0.00` for `full_year_resident`, `part_year_resident`, and `nonresident` taxpayers.
2. **Non-zero W-2 / 1099 withholding warning:** Non-zero `"NV"` state withholding emits a `Severity::Warning` diagnostic, and `nv.summary.refund_or_owed` reflects `withheld - $0.00`.
3. **State isolation:** Only `"NV"`-coded withholding affects `nv.summary.refund_or_owed`.
4. **Business and other taxes (unsupported):** Commerce Tax (`> $4M` business gross revenue), sales tax, and property tax are out of scope; `nv.unsupported.*` emits `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`nv-single-w2`) | Single, `nv.residency = "full_year_resident"`, W-2 NV `$82,000`, Box 17 `$0` | `nv.summary.agi = 82000`, `nv.summary.total_tax = 0`, `nv.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ Isolation (`nv-mfj-state-isolation`) | MFJ, W-2 #0 NV `$95,000` (`box17 = 0`), W-2 #1 CA `$65,000` (`box17 = 3,100`) | `nv.summary.agi = 160000`, `nv.summary.total_tax = 0`, `nv.summary.refund_or_owed = 0` |
| Synthetic TY2026 Unsupported (`nv-unsupported`) | Single, `nv.unsupported.commerce_tax = true`, W-2 NV `$70,000` | `nv.summary.agi = 70000`, `nv.summary.total_tax = 0`, `expected_unsupported = ["nv.unsupported.commerce_tax"]` |

## Changes from prior year

- No individual income tax changes for TY2026 (`Nev. Const. art. 10, § 1(9)`; `nv-tax.income-tax-info.2026`).

## Open questions

- None for TY2026 individual income tax (`$0.00`).

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter nv-2026`: verified 2/2 pinned sources (`nv-tax.income-tax-info.2026`, `nv-leg.const-art10-s1.2026`).
  - Audited cached sources directly: confirmed `Nev. Const. art. 10, § 1(9)` prohibition on taxing wages or personal income of natural persons and Nevada Dept. of Taxation guidance.
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `nv.summary.{agi,total_tax,refund_or_owed}`, `nv.scope`) and verified all 3 worked examples in Python `Decimal`.

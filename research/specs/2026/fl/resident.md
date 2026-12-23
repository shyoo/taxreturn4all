# Florida Individual Income Tax — TY2026

| | |
|---|---|
| Form | None (`fl` has no state individual income tax return) |
| Sources | `fl-leg.const-art7-s5.2026`, `fl-dor.gt800025.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year, part-year, and nonresident individual income tax summary (`$0.00` state individual income tax; federal AGI reference; state-filtered W-2/1099 withholding refund/error check; explicit `fl.unsupported.*` boundary gate). Unsupported / out of scope: Florida corporate income/franchise tax (`Fla. Const. art. VII, § 5(b)`), sales and use tax (Form DR-15MO), documentary stamp tax, nonrecurring intangible tax, local ad valorem property tax, reemployment tax, and any fact matching `fl.unsupported.*`. |

## Constitutional and Administrative Authority

- **Constitutional prohibition:** `Fla. Const. art. VII, § 5(a)` (`fl-leg.const-art7-s5.2026`) prohibits any state tax upon the income of natural persons who are residents or citizens of Florida in excess of aggregate amounts allowed to be credited upon or deducted from a similar federal or state tax.
- **Florida DOR guidance:** Current Florida DOR publication *Tax Information for New Residents* (`GT-800025`, `R. 08/25`, p. 3; `fl-dor.gt800025.2026`) states: *"Florida does not impose personal income tax, inheritance tax, gift taxes, or tax on intangible personal property."*

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `fl.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | `Fla. Const. art. VII, § 5(a)`; `fl-dor.gt800025.2026` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.w2.*.box15` / `.box17` | Text / Money | W-2 Box 15 state code (`"FL"`) and Box 17 state tax withheld | Form W-2 boxes 15, 17 |
| `us.w2g.*`, `us.1099-*` state boxes | Text / Money | State-coded withholding filtered by `"FL"` | Federal information returns |
| `fl.unsupported.*` | Any | Explicit unsupported-scope trigger facts (e.g., `fl.unsupported.use_tax_dr15mo`, `fl.unsupported.corporate_income_tax`) | Engine boundary guard |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `fl.summary.agi` | Florida Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `Fla. Const. art. VII, § 5(a)` |
| `fl.summary.total_tax` | Florida individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | `Fla. Const. art. VII, § 5(a)`; `fl-dor.gt800025.2026` p. 3 |
| `fl.summary.refund_or_owed` | Florida refund or amount owed | `(Σ FL-filtered W-2 Box 17 + Σ FL-filtered 1099/W-2G withholding) - fl.summary.total_tax` | whole dollars | `Fla. Const. art. VII, § 5(a)`; `fl-dor.gt800025.2026` p. 3 |
| `fl.scope` | Florida scope and zero-withholding check | `true`; emits `Unsupported` for `fl.unsupported.*` and `Warning` if FL withholding > `$0.00` | boolean | `Fla. Const. art. VII, § 5(a)`; `fl-dor.gt800025.2026` p. 3 |

## Conditions and edge cases

1. **Zero individual income tax across all residencies:** `fl.summary.total_tax` is `$0.00` for `full_year_resident`, `part_year_resident`, and `nonresident` taxpayers.
2. **Non-zero W-2 / 1099 withholding warning:** Non-zero `"FL"` state income tax withholding triggers a `Severity::Warning` diagnostic, and `fl.summary.refund_or_owed` reflects `withheld - $0.00`.
3. **State isolation:** Only documents with state `"FL"` affect `fl.summary.refund_or_owed` and `fl.scope`.
4. **Non-income taxes (unsupported):** Sales/use tax (Form DR-15MO), property tax, documentary stamp tax, corporate income tax (`Fla. Const. art. VII, § 5(b)`), and reemployment tax are out of scope (`fl.unsupported.*` emits `Diagnostic::unsupported`).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`fl-single-w2`) | Single, `fl.residency = "full_year_resident"`, W-2 FL Box 1 `$68,000`, Box 17 `$0` | `fl.summary.agi = 68000`, `fl.summary.total_tax = 0`, `fl.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ Isolation (`fl-mfj-state-isolation`) | MFJ, `fl.residency = "full_year_resident"`, W-2 #0 FL `$85,000` (`box17 = 0`), W-2 #1 NY `$45,000` (`box17 = 2,200`) | `fl.summary.agi = 130000`, `fl.summary.total_tax = 0`, `fl.summary.refund_or_owed = 0` |
| Synthetic TY2026 Unsupported (`fl-unsupported`) | Single, `fl.residency = "full_year_resident"`, `fl.unsupported.use_tax_dr15mo = true`, W-2 FL `$55,000` | `fl.summary.agi = 55000`, `fl.summary.total_tax = 0`, `expected_unsupported = ["fl.unsupported.use_tax_dr15mo"]` |

## Changes from prior year

- No individual income tax changes for TY2026 (`Fla. Const. art. VII, § 5(a)`; `fl-dor.gt800025.2026`).

## Open questions

- None for TY2026 individual income tax (`$0.00`).

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter fl-2026`: verified 2/2 pinned sources (`fl-dor.gt800025.2026`, `fl-leg.const-art7-s5.2026`).
  - Audited cached sources directly: confirmed `Fla. Const. art. VII, § 5(a)` natural-person income tax prohibition and `GT-800025` (`R. 08/25`, p. 3) confirmation of no personal income tax.
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `fl.summary.{agi,total_tax,refund_or_owed}`, `fl.scope`) and verified all 3 worked examples in Python `Decimal`.

# Wyoming Individual Income Tax (No State Income Tax) — TY2026

| | |
|---|---|
| Form | `none` (no state individual income tax return; summary lines `wy.summary.*` via `NoIncomeTaxState`) |
| Sources | `wy-leg.const-title97.2026`, `wy-dor.home.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Supported for all residency statuses (`full_year_resident`, `part_year_resident`, `nonresident`); excise, mineral, and property taxes are out of scope (`wy.unsupported.*`) |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wy.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`NoIncomeTaxState`) |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.w2.*.box15` / `.box17` | Text / Money | Employer state postal code (`"WY"`) and state income tax withheld | Form W-2 boxes 15, 17 |
| `us.1099-*` / `us.w2g.*` state boxes | Text / Money | State tax withheld matching `"WY"` | Federal information returns |
| `wy.unsupported.*` | Any | Escape-hatch marker for out-of-scope Wyoming tax items | Engine boundary convention |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wy.summary.agi` | Wyoming Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `wy-leg.const-title97.2026`, art. 15, § 18 |
| `wy.summary.total_tax` | Wyoming individual income tax | `$0.00` (no state individual income tax enacted) | dollars | `wy-leg.const-title97.2026`, art. 15, § 18; `wy-dor.home.2026` |
| `wy.summary.refund_or_owed` | Wyoming refund or amount owed | `sum_state_w2_withholding("WY") + sum_state_1099_withholding("WY") - wy.summary.total_tax` | dollars | `wy-leg.const-title97.2026`, art. 15, § 18 |
| `wy.scope` | Wyoming scope & zero-withholding check | Emits `Unsupported` for any `wy.unsupported.*`; emits `Warning` if WY state withholding `> $0` | n/a | `wy-leg.const-title97.2026`, art. 15, § 18; `wy-dor.home.2026` |

## Conditions and edge cases

1. **Constitutional Rule & Absence of Individual Income Tax:** `Wyo. Const. art. 15, § 18` (`wy-leg.const-title97.2026`, PDF p. 60) mandates a full credit for all sales, use, and ad valorem taxes against any income tax; Wyoming has enacted no individual income tax (`wy-dor.home.2026`). `wy.summary.total_tax` is `$0` for all residencies.
2. **Erroneous State Income Tax Withholding:** Non-zero `"WY"` withholding triggers a `Severity::Warning` diagnostic, and `wy.summary.refund_or_owed` reflects `withheld - $0`.
3. **Out-of-Scope Taxes (`wy.unsupported.*`):** Excise, mineral, and property taxes emit `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`wy-single-w2`) | Single WY resident, W-2 `$85,000`, Box 15 `"WY"`, Box 17 `$0` | `wy.summary.agi = 85000`, `wy.summary.total_tax = 0`, `wy.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ Retiree (`wy-mfj-retiree`) | MFJ WY residents, 1099-R `$60,000` + SS `$36,000` + 1099-INT `$5,000` | `wy.summary.total_tax = 0`, `wy.summary.refund_or_owed = 0` |
| Synthetic TY2026 Warning (`wy-erroneous-withholding`) | Single WY resident, W-2 `$60,000`, Box 15 `"WY"`, Box 17 `$800` | `wy.summary.agi = 60000`, `wy.summary.total_tax = 0`, `wy.summary.refund_or_owed = 800` + Warning |

## Changes from prior year

- No individual income tax changes for TY2026 (`wy-leg.const-title97.2026`, `wy-dor.home.2026`).

## Open questions

- None for TY2026 individual income tax.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter wy-2026`: verified 2/2 pinned sources (`wy-leg.const-title97.2026`, `wy-dor.home.2026`).
  - Audited cached sources directly: confirmed `Wyo. Const. art. 15, § 18` (PDF p. 60) full sales/use/ad valorem credit requirement and WY DOR tax divisions showing no individual income tax.
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `wy.summary.{agi,total_tax,refund_or_owed}`, `wy.scope`) and verified all 3 worked examples in Python `Decimal`.

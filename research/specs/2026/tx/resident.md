# Texas Individual Income Tax (No State Income Tax) — TY2026

| | |
|---|---|
| Form | `none` (no state individual income tax return; summary lines `tx.summary.*` via `NoIncomeTaxState`) |
| Sources | `tx-leg.txconst.2026`, `tx-comptroller.taxes.2026` |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Supported for all residency statuses (`full_year_resident`, `part_year_resident`, `nonresident`); business franchise tax and non-income taxes are out of scope (`tx.unsupported.*`) |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `tx.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`NoIncomeTaxState`) |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `us.w2.*.box15` / `.box17` | Text / Money | Employer state postal code (`"TX"`) and state income tax withheld | Form W-2 boxes 15, 17 |
| `us.1099-*` / `us.w2g.*` state boxes | Text / Money | State tax withheld matching `"TX"` | Federal information returns |
| `tx.unsupported.*` | Any | Escape-hatch marker for out-of-scope Texas tax items | Engine boundary convention |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `tx.summary.agi` | Texas Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `tx-leg.txconst.2026`, art. VIII, § 24-a |
| `tx.summary.total_tax` | Texas individual income tax | `$0.00` (prohibited by Texas Constitution) | dollars | `tx-leg.txconst.2026`, art. VIII, §§ 24-a, 24-b; `tx-comptroller.taxes.2026` |
| `tx.summary.refund_or_owed` | Texas refund or amount owed | `sum_state_w2_withholding("TX") + sum_state_1099_withholding("TX") - tx.summary.total_tax` | dollars | `tx-leg.txconst.2026`, art. VIII, § 24-a |
| `tx.scope` | Texas scope & zero-withholding check | Emits `Unsupported` for any `tx.unsupported.*`; emits `Warning` if TX state withholding `> $0` | n/a | `tx-leg.txconst.2026`, art. VIII, § 24-a; `tx-comptroller.taxes.2026` |

## Conditions and edge cases

1. **Constitutional Prohibition on Individual Income Tax & Capital Gains Tax:**
   - `Tex. Const. art. VIII, § 24-a` (`tx-leg.txconst.2026`, p. 163) prohibits imposing a tax on the net incomes of individuals.
   - `Tex. Const. art. VIII, § 24-b` (added Nov. 4, 2025; `tx-leg.txconst.2026`, pp. 163–164) prohibits imposing a tax on realized or unrealized capital gains of an individual, family, estate, or trust.
   - `tx.summary.total_tax` is always `$0` regardless of residency status or income composition.
2. **Erroneous State Income Tax Withholding on W-2 / 1099:** Non-zero `"TX"` state withholding emits a `Severity::Warning` diagnostic, and `tx.summary.refund_or_owed` equals the overwithheld amount.
3. **Out-of-Scope Taxes (`tx.unsupported.*`):** Texas Franchise Tax, sales/use taxes, and property taxes trigger `Diagnostic::unsupported` via `tx.unsupported.*`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`tx-single-w2`) | Single TX resident, W-2 `$95,000`, Box 15 `"TX"`, Box 17 `$0` | `tx.summary.agi = 95000`, `tx.summary.total_tax = 0`, `tx.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ Investor (`tx-mfj-investor`) | MFJ TX residents, W-2 `$180,000` + LTCG `$150,000` + 1099-DIV `$12,000` | `tx.summary.agi = 342000`, `tx.summary.total_tax = 0`, `tx.summary.refund_or_owed = 0` |
| Synthetic TY2026 Warning (`tx-erroneous-withholding`) | Single TX resident, W-2 `$70,000`, Box 15 `"TX"`, Box 17 `$1,200` | `tx.summary.agi = 70000`, `tx.summary.total_tax = 0`, `tx.summary.refund_or_owed = 1200` + Warning |

## Changes from prior year

- No individual income tax changes for TY2026 (`Tex. Const. art. VIII, §§ 24-a, 24-b`; `tx-comptroller.taxes.2026`).

## Open questions

- None for TY2026 individual income tax.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter tx-2026`: verified 2/2 pinned sources (`tx-leg.txconst.2026`, `tx-comptroller.taxes.2026`).
  - Audited cached sources directly: confirmed `Tex. Const. art. VIII, § 24-a` (p. 163) and `§ 24-b` (added Nov. 4, 2025, pp. 163–164) prohibiting individual net income and capital gains taxes, and TX Comptroller tax list.
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `tx.summary.{agi,total_tax,refund_or_owed}`, `tx.scope`) and verified all 3 worked examples in Python `Decimal`.

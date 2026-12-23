# Texas Individual Income Tax (No State Income Tax) — TY2025

| | |
|---|---|
| Form | `none` (no state individual income tax return; summary lines `tx.summary.*` via `NoIncomeTaxState`) |
| Sources | `tx-leg.txconst.2025`, `tx-comptroller.taxes.2025` |
| Author | Worker W1-A3, 2026-11-21 |
| Verifier | Verified (2026-11-21) (Worker W1-B3) |
| Scope | Supported for all residency statuses (`full_year_resident`, `part_year_resident`, `nonresident`); business franchise tax and non-income taxes are out of scope (`tx.unsupported.*`) |

## Inputs

Facts this jurisdiction reads (via `t4a_states_common::NoIncomeTaxState` and `t4a_states_common::withholding`):

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `tx.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`NoIncomeTaxState`) |
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (preferred if present) | `t4a-fed-2025` |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (fallback if `l11b` is absent) | `t4a-fed-2025` |
| `us.w2.*.box15` | Text | Employer state postal code (`TX`, case-insensitive) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | State income tax withheld on W-2 | Form W-2 box 17 |
| `us.1099-r.*.box14` / `.box15` | Money / Text | State tax withheld / state code on Form 1099-R | Form 1099-R boxes 14–15 |
| `us.1099-int.*.box17` / `.box15` | Money / Text | State tax withheld / state code on Form 1099-INT | Form 1099-INT boxes 15, 17 |
| `us.1099-div.*.box16` / `.box14` | Money / Text | State tax withheld / state code on Form 1099-DIV | Form 1099-DIV boxes 14, 16 |
| `us.1099-misc.*.box16` / `.box17` | Money / Text | State tax withheld / state code on Form 1099-MISC | Form 1099-MISC boxes 16–17 |
| `us.1099-nec.*.box5` / `.box6` | Money / Text | State tax withheld / state code on Form 1099-NEC | Form 1099-NEC boxes 5–6 |
| `us.1099-oid.*.box14` / `.box12` | Money / Text | State tax withheld / state code on Form 1099-OID | Form 1099-OID boxes 12, 14 |
| `us.1099-k.*.box8` / `.box6` | Money / Text | State tax withheld / state code on Form 1099-K | Form 1099-K boxes 6, 8 |
| `us.w2g.*.box15` / `.box13` | Money / Text | State tax withheld / state code on Form W-2G | Form W-2G boxes 13, 15 |
| `tx.unsupported.*` | Any | Escape-hatch marker for out-of-scope Texas tax items | Engine boundary convention |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `tx.summary.agi` | Texas Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `tx-leg.txconst.2025`, art. VIII, § 24-a |
| `tx.summary.total_tax` | Texas individual income tax | `$0.00` (prohibited by Texas Constitution) | dollars | `tx-leg.txconst.2025`, art. VIII, § 24-a (p. 163); `tx-comptroller.taxes.2025` |
| `tx.summary.refund_or_owed` | Texas refund or amount owed | `sum_state_w2_withholding("TX") + sum_state_1099_withholding("TX") - tx.summary.total_tax` | dollars | `tx-leg.txconst.2025`, art. VIII, § 24-a |
| `tx.scope` | Texas scope & zero-withholding check | Emits `Unsupported` for any `tx.unsupported.*`; emits `Warning` if TX state withholding > `$0` | n/a | `tx-leg.txconst.2025`, art. VIII, § 24-a; `tx-comptroller.taxes.2025` |

## Conditions and edge cases

1. **Constitutional Prohibition on Individual Income Tax & Capital Gains Tax:**
   - Under `Tex. Const. art. VIII, § 24-a` (added Nov. 5, 2019; `tx-leg.txconst.2025`, p. 163): *"The legislature may not impose a tax on the net incomes of individuals, including an individual's share of partnership and unincorporated association income."*
   - Under `Tex. Const. art. VIII, § 24-b` (added Nov. 4, 2025; `tx-leg.txconst.2025`, pp. 163–164), the legislature may also not impose a tax on realized or unrealized capital gains of an individual, family, estate, or trust.
   - Accordingly, Texas has no individual income tax return (`primary_form() = None`), and `tx.summary.total_tax` is always `$0` regardless of residency status (`full_year_resident`, `part_year_resident`, or `nonresident`) or income level/composition (wages, dividends, capital gains, pass-through income).
2. **Erroneous State Income Tax Withholding on W-2 / 1099:**
   - Because Texas levies no individual income tax (`tx-comptroller.taxes.2025` lists ~100 administered taxes/fees such as Sales & Use and Franchise Tax, with no individual income tax), W-2 Box 17 or 1099 state withholding for `"TX"` should be `$0`.
   - If non-zero `"TX"` state withholding appears on any W-2 or 1099/W-2G, `tx.scope` emits a `Severity::Warning` diagnostic alerting the user to a likely employer/payer reporting error, and `tx.summary.refund_or_owed` equals the overwithheld amount (`withheld - $0`).
3. **Out-of-Scope Taxes (`tx.unsupported.*`):**
   - Business entity taxes (Texas Franchise Tax), sales/use taxes, and local property taxes are not individual income taxes. Any `tx.unsupported.*` fact emits `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/tx/tx-single-w2.toml` | Single TX full-year resident, W-2 box 1 = `$95,000`, box 15 = `"TX"`, box 17 = `$0` | `tx.summary.agi = 95000`, `tx.summary.total_tax = 0`, `tx.summary.refund_or_owed = 0` (0 diagnostics) |
| `fixtures/states/2025/tx/tx-mfj-investor.toml` | MFJ TX full-year residents, W-2 `$180,000` + long-term capital gain `$150,000` + 1099-DIV `$12,000` | `tx.summary.agi = 342000`, `tx.summary.total_tax = 0`, `tx.summary.refund_or_owed = 0` (0 diagnostics) |
| `fixtures/states/2025/tx/tx-erroneous-withholding.toml` | Single TX resident, W-2 box 1 = `$70,000`, box 15 = `"TX"`, box 17 = `$1,200` | `tx.summary.agi = 70000`, `tx.summary.total_tax = 0`, `tx.summary.refund_or_owed = 1200` + `Warning` diagnostic |

## Changes from prior year

- `Tex. Const. art. VIII, § 24-b` (prohibiting capital gains taxes on individuals, families, estates, or trusts) was approved by voters on Nov. 4, 2025 (`tx-leg.txconst.2025`, pp. 163–164), reinforcing § 24-a (`$0` individual income tax unchanged from TY2024).

## Open questions

- None for TY2025 individual income tax.

## Verification Log

Verified (2026-11-21) by Worker W1-B3 against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter tx-2025.toml`: 2/2 sources SHA-256 verified (`tx-leg.txconst.2025`, `tx-comptroller.taxes.2025`).
- `tx-leg.txconst.2025.pdf` (printed pp. 163–164, PDF pp. 170–171 of 285): confirmed verbatim text of `Tex. Const. art. VIII, § 24-a` (added Nov. 5, 2019, prohibiting net income tax on individuals) and `§ 24-b` (added Nov. 4, 2025, prohibiting tax on realized or unrealized capital gains of an individual, family, estate, or trust).
- `tx-comptroller.taxes.2025.html`: confirmed Texas Comptroller administers ~100 taxes/fees (Sales Tax, Franchise Tax, Motor Vehicle, Property Tax Assistance, Severance Taxes) with no individual income tax.
- `crates/t4a-states-2025/params/tx.toml` and `fixtures/states/2025/tx/*.toml` (`tx-single-w2`, `tx-mfj-investor`, `tx-erroneous-withholding`): verified `NoIncomeTaxState` line IDs (`tx.summary.agi`, `tx.summary.total_tax`, `tx.summary.refund_or_owed`, `tx.scope`), TOML syntax, zero unread facts, and federal expected values via `t4a check` (federal-only).

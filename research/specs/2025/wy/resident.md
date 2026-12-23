# Wyoming Individual Income Tax (No State Income Tax) — TY2025

| | |
|---|---|
| Form | `none` (no state individual income tax return; summary lines `wy.summary.*` via `NoIncomeTaxState`) |
| Sources | `wy-leg.const-title97.2025`, `wy-dor.home.2025` |
| Author | Worker W1-A3, 2026-11-21 |
| Verifier | Verified (2026-11-21) (Worker W1-B3) |
| Scope | Supported for all residency statuses (`full_year_resident`, `part_year_resident`, `nonresident`); excise, mineral, and property taxes are out of scope (`wy.unsupported.*`) |

## Inputs

Facts this jurisdiction reads (via `t4a_states_common::NoIncomeTaxState` and `t4a_states_common::withholding`):

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wy.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`NoIncomeTaxState`) |
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (preferred if present) | `t4a-fed-2025` |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (fallback if `l11b` is absent) | `t4a-fed-2025` |
| `us.w2.*.box15` | Text | Employer state postal code (`WY`, case-insensitive) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | State income tax withheld on W-2 | Form W-2 box 17 |
| `us.1099-r.*.box14` / `.box15` | Money / Text | State tax withheld / state code on Form 1099-R | Form 1099-R boxes 14–15 |
| `us.1099-int.*.box17` / `.box15` | Money / Text | State tax withheld / state code on Form 1099-INT | Form 1099-INT boxes 15, 17 |
| `us.1099-div.*.box16` / `.box14` | Money / Text | State tax withheld / state code on Form 1099-DIV | Form 1099-DIV boxes 14, 16 |
| `us.1099-misc.*.box16` / `.box17` | Money / Text | State tax withheld / state code on Form 1099-MISC | Form 1099-MISC boxes 16–17 |
| `us.1099-nec.*.box5` / `.box6` | Money / Text | State tax withheld / state code on Form 1099-NEC | Form 1099-NEC boxes 5–6 |
| `us.1099-oid.*.box14` / `.box12` | Money / Text | State tax withheld / state code on Form 1099-OID | Form 1099-OID boxes 12, 14 |
| `us.1099-k.*.box8` / `.box6` | Money / Text | State tax withheld / state code on Form 1099-K | Form 1099-K boxes 6, 8 |
| `us.w2g.*.box15` / `.box13` | Money / Text | State tax withheld / state code on Form W-2G | Form W-2G boxes 13, 15 |
| `wy.unsupported.*` | Any | Escape-hatch marker for out-of-scope Wyoming tax items | Engine boundary convention |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wy.summary.agi` | Wyoming Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `wy-leg.const-title97.2025`, art. 15, § 18 |
| `wy.summary.total_tax` | Wyoming individual income tax | `$0.00` (no state individual income tax enacted) | dollars | `wy-leg.const-title97.2025`, art. 15, § 18 (PDF p. 60); `wy-dor.home.2025` |
| `wy.summary.refund_or_owed` | Wyoming refund or amount owed | `sum_state_w2_withholding("WY") + sum_state_1099_withholding("WY") - wy.summary.total_tax` | dollars | `wy-leg.const-title97.2025`, art. 15, § 18 |
| `wy.scope` | Wyoming scope & zero-withholding check | Emits `Unsupported` for any `wy.unsupported.*`; emits `Warning` if WY state withholding > `$0` | n/a | `wy-leg.const-title97.2025`, art. 15, § 18; `wy-dor.home.2025` |

## Conditions and edge cases

1. **Constitutional Rule on Income Tax & Absence of Enacted Individual Income Tax:**
   - Under `Wyo. Const. art. 15, § 18` (`wy-leg.const-title97.2025`, PDF p. 60): *"Full tax credit allowed against any liability arising from a tax on income. No tax shall be imposed upon income without allowing full credit against such tax liability for all sales, use, and ad valorem taxes paid in the taxable year by the same taxpayer to any taxing authority in Wyoming."*
   - Wyoming has enacted no individual income tax; the Wyoming Department of Revenue administers only Excise Tax, Mineral Tax, Property Tax, and Liquor divisions (`wy-dor.home.2025`).
   - Consequently, `primary_form() = None` and `wy.summary.total_tax` is `$0` for all residency statuses (`full_year_resident`, `part_year_resident`, `nonresident`).
2. **Erroneous State Income Tax Withholding on W-2 / 1099:**
   - Because Wyoming imposes no individual income tax, `"WY"` state income tax withholding on any W-2 or 1099/W-2G should be `$0`.
   - Non-zero `"WY"` state withholding emits a `Severity::Warning` diagnostic in `wy.scope`, and `wy.summary.refund_or_owed` reflects the overwithheld amount (`withheld - $0`).
3. **Out-of-Scope Taxes (`wy.unsupported.*`):**
   - Sales/use excise taxes, mineral severance taxes, and property taxes are not individual income taxes. Any `wy.unsupported.*` fact emits `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/wy/wy-single-w2.toml` | Single WY full-year resident, W-2 box 1 = `$85,000`, box 15 = `"WY"`, box 17 = `$0` | `wy.summary.agi = 85000`, `wy.summary.total_tax = 0`, `wy.summary.refund_or_owed = 0` (0 diagnostics) |
| `fixtures/states/2025/wy/wy-mfj-retiree.toml` | MFJ WY residents, 1099-R `$60,000` + Social Security `$36,000` + 1099-INT `$5,000` | `wy.summary.agi = 95600` (federal taxable SS + pension + int), `wy.summary.total_tax = 0`, `wy.summary.refund_or_owed = 0` (0 diagnostics) |
| `fixtures/states/2025/wy/wy-erroneous-withholding.toml` | Single WY resident, W-2 box 1 = `$60,000`, box 15 = `"WY"`, box 17 = `$800` | `wy.summary.agi = 60000`, `wy.summary.total_tax = 0`, `wy.summary.refund_or_owed = 800` + `Warning` diagnostic |

## Changes from prior year

- No changes for TY2025 (`$0` individual income tax unchanged from TY2024).

## Open questions

- None for TY2025 individual income tax.

## Verification Log

Verified (2026-11-21) by Worker W1-B3 against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter wy-2025.toml`: 2/2 sources SHA-256 verified (`wy-leg.const-title97.2025`, `wy-dor.home.2025`).
- `wy-leg.const-title97.2025.pdf` (PDF p. 60 of 81): confirmed verbatim text of `Wyo. Const. art. 15, § 18` requiring full credit for all sales, use, and ad valorem taxes paid against any tax imposed upon income.
- `wy-dor.home.2025.html`: confirmed Wyoming Department of Revenue administers Excise Tax, Mineral Tax, Property Tax, and Liquor divisions, with no individual income tax.
- `crates/t4a-states-2025/params/wy.toml` and `fixtures/states/2025/wy/*.toml` (`wy-single-w2`, `wy-mfj-retiree`, `wy-erroneous-withholding`): verified `NoIncomeTaxState` line IDs (`wy.summary.agi`, `wy.summary.total_tax`, `wy.summary.refund_or_owed`, `wy.scope`), TOML syntax, zero unread facts, and federal expected values via `t4a check` (federal-only).

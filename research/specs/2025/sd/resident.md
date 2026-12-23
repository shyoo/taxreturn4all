# South Dakota Resident Individual Income Tax (None) — TY2025

| | |
|---|---|
| Form | None (`NoIncomeTax` regime; South Dakota imposes no individual income tax and requires no individual income tax return) |
| Sources | `sd-dor.individuals-taxes.2025`, `sd-dor.businesses-taxes.2025`, `sd-leg.constitution.2024` |
| Author | Worker W1-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Worker W1-B2 |
| Scope | Supported: Full-year, part-year, and nonresident summary (`sd.summary.agi`, `sd.summary.total_tax = $0`, `sd.summary.refund_or_owed`) and erroneous SD withholding check (`sd.scope`). Out of scope / `Unsupported`: South Dakota Bank Franchise Tax (financial institutions under SDCL Chapter 10-43), sales/use/excise taxes, property taxes, or any `sd.unsupported.*` marker facts. |

## Summary of TY2025 Legal Status

1. **No state individual income tax:** The South Dakota Department of Revenue confirms: *"South Dakota is one of seven states that does not impose a state income tax."* (`sd-dor.individuals-taxes.2025`). No state individual income tax return is filed or required.
2. **No inheritance, estate, or general corporate income tax:**
   - South Dakota has no inheritance tax (repealed effective July 1, 2001 by **S.D. Const. art. XI, § 15**, `sd-leg.constitution.2024` p. 54) and no state estate tax (`sd-dor.individuals-taxes.2025`).
   - South Dakota imposes no general corporate income tax (`sd-dor.businesses-taxes.2025`).
3. **Constitutional taxation framework:**
   - **S.D. Const. art. XI, § 2** (`sd-leg.constitution.2024` p. 51) empowers the Legislature to impose taxes upon incomes and occupations, which may be graduated and progressive with reasonable exemptions; however, the South Dakota Legislature has **not** enacted an individual income tax.
   - **S.D. Const. art. XI, §§ 13 & 14** (`sd-leg.constitution.2024` pp. 53–54) prohibit imposing any new tax or increasing the rate of any state tax (including any personal or corporate income tax) unless by consent of the people by initiative or a two-thirds vote of all members elect of each branch of the Legislature.

## Inputs

Facts this module reads from federal computation, taxpayer answers, and source documents:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (post-amendment / primary AGI node when present) | Federal Form 1040 line 11b |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (fallback when `l11b` absent) | Federal Form 1040 line 11a |
| `sd.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | Engine residency input |
| `us.w2.*.box15` | String | Employer state code on Form W-2 (`"SD"` matches South Dakota) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | State income tax withheld on Form W-2 (expected `$0` for SD) | Form W-2 box 17 |
| `us.1099-*.state` / withholding | Money | State tax withheld on Forms 1099 / W-2G matching `"SD"` | Forms 1099 / W-2G |
| `sd.unsupported.*` | Any | Marker facts for out-of-scope specialized taxes | Engine scope boundary |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `sd.summary.agi` | South Dakota Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | Federal Form 1040 line 11a/11b; SD DOR Individual Taxes (`sd-dor.individuals-taxes.2025`) |
| `sd.summary.total_tax` | South Dakota individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | SD DOR Individual Taxes (`sd-dor.individuals-taxes.2025`); S.D. Const. art. XI, §§ 2, 13–14 |
| `sd.summary.refund_or_owed` | South Dakota refund or amount owed | $\Sigma$ SD withholding (`us.w2.*.box17` + `us.1099-*` where state = `"SD"`) $-$ `sd.summary.total_tax` | whole dollars | SD DOR Individual Taxes (`sd-dor.individuals-taxes.2025`); `NoIncomeTaxState` |
| `sd.scope` | South Dakota scope and zero-withholding check | Emits `Warning` if SD state withholding $> \$0$; emits `Unsupported` for any `sd.unsupported.*` key | boolean | SD DOR Individual Taxes (`sd-dor.individuals-taxes.2025`) |

## Conditions and edge cases

- **No filing requirement:** `primary_form()` is `None` and `forms()` is empty; no state individual income tax return exists or is generated for TY2025.
- **All personal income categories untaxed:** Wages, salaries, self-employment income, interest, dividends, capital gains, pensions, IRA/401(k) distributions, and Social Security benefits are all subject to **$0** South Dakota state income tax.
- **Erroneous SD withholding:** If a W-2 or Form 1099 reports non-zero `"SD"` state income tax withholding, `sd.scope` emits a `Warning` diagnostic noting employer reporting error, and `sd.summary.refund_or_owed` equals the overwithheld amount (`withheld - $0`).
- **Out-of-scope / `Unsupported` boundaries:**
  - Bank Franchise Tax (SDCL Chapter 10-43, applicable to banks and financial corporations) and sales/use/excise/property taxes are outside individual income tax scope.
  - Any `sd.unsupported.*` input fact causes `sd.scope` to emit an `Unsupported` diagnostic.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/sd/sd-single-wages-investments.toml`) | Single, full-year SD resident; W-2 wages `$72,000` (`box15 = "SD"`, `box17 = "0.00"`), 1099-INT `$3,000` | `us.f1040.l11a = $75,000`, `sd.summary.agi = $75,000`, `sd.summary.total_tax = $0`, `sd.summary.refund_or_owed = $0` |
| Hand-derived (`fixtures/states/2025/sd/sd-mfj-retirement-capital-gains.toml`) | MFJ, full-year SD residents; W-2 wages `$40,000`, 1099-R `$54,000` taxable, long-term capital gain `$12,000` | `us.f1040.l11a = $106,000`, `sd.summary.agi = $106,000`, `sd.summary.total_tax = $0`, `sd.summary.refund_or_owed = $0` |

## Changes from prior year

- **TY2024 -> TY2025:** No change. South Dakota continues to impose no state individual income tax (`sd-dor.individuals-taxes.2025`).

## Open questions

- None (`sd-dor.individuals-taxes.2025`, `sd-dor.businesses-taxes.2025`, `sd-leg.constitution.2024`).

## Verification Log

- **Source hashes (`cargo xtask fetch-sources --filter sd-2025.toml`):** All 3 sources (`sd-dor.individuals-taxes.2025`, `sd-dor.businesses-taxes.2025`, `sd-leg.constitution.2024`) verified `ok` against cached files.
- **Primary legal text check:** Inspected `sd-dor.individuals-taxes.2025.html` ("South Dakota is one of seven states that does not impose a state income tax"; no inheritance or estate tax), `sd-dor.businesses-taxes.2025.html` ("South Dakota does not impose a corporate income tax"; Bank Franchise Tax listed separately), and `sd-leg.constitution.2024.pdf` pp. 50–54 (Art. XI, § 2 on p. 51, §§ 13–14 on pp. 53–54, § 15 on p. 54).
- **Parameters & scenarios check:** Verified `crates/t4a-states-2025/params/sd.toml` and both fixtures under `fixtures/states/2025/sd/*.toml` (`sd-single-wages-investments.toml`, `sd-mfj-retirement-capital-gains.toml`) for TOML syntax, known federal/state facts (including `us.capital_sales.0.*`), `NoIncomeTaxState` line IDs (`sd.summary.agi`, `sd.summary.total_tax`, `sd.summary.refund_or_owed`), and expected math. Updated the `sd-mfj-retirement-capital-gains` worked example row from `us.f1040.l11b` to `us.f1040.l11a` to match the fixture's `[expected]` key.

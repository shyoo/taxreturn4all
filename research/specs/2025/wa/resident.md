# Washington Individual Income Tax & Capital Gains Excise Tax Boundary — TY2025

| | |
|---|---|
| Form | `none` for individual income tax (`wa.summary.*` via `NoIncomeTaxState` + Tier 1 capital gains boundary hook) |
| Sources | `wa-dor.income-tax.2025`, `wa-dor.capital-gains-tax.2025`, `wa-dor.capital-gains-owe.2025`, `wa-dor.essb5813-notice.2025`, `wa-leg.rcw-82-87-040.2025`, `wa-leg.rcw-82-87-060.2025` |
| Author | Worker W1-A3, 2026-11-21 |
| Verifier | Verified (2026-11-21) (Worker W1-B3) |
| Scope | Partially supported (Tier 1): `$0` individual wage/ordinary income tax is supported for all residency statuses; Washington Capital Gains Excise Tax (`RCW 82.87`) above the TY2025 `$278,000` standard deduction triggers an explicit `Unsupported` diagnostic (`wa.capital_gains`) |

## Inputs

Facts this jurisdiction reads:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wa.residency` | Enum | Residency status (`full_year_resident` \| `part_year_resident` \| `nonresident`) | Interview (`NoIncomeTaxState`) |
| `wa.capital_gains.wa_long_term_gains` | Money (optional) | Net long-term capital gains allocated to Washington after `RCW 82.87.050` exemptions (real estate, retirement accounts, depreciable business assets, etc.) | `RCW 82.87.040`; `wa-dor.capital-gains-owe.2025` |
| `us.schd.l15` | Money | Federal net long-term capital gain or (loss) from Schedule D Line 15 (conservative proxy when `wa.capital_gains.wa_long_term_gains` is absent) | `t4a-fed-2025` |
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (preferred if present) | `t4a-fed-2025` |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (fallback if `l11b` is absent) | `t4a-fed-2025` |
| `us.w2.*.box15` | Text | Employer state postal code (`WA`, case-insensitive) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | State income tax withheld on W-2 | Form W-2 box 17 |
| `us.1099-r.*.box14` / `.box15` | Money / Text | State tax withheld / state code on Form 1099-R | Form 1099-R boxes 14–15 |
| `us.1099-int.*.box17` / `.box15` | Money / Text | State tax withheld / state code on Form 1099-INT | Form 1099-INT boxes 15, 17 |
| `us.1099-div.*.box16` / `.box14` | Money / Text | State tax withheld / state code on Form 1099-DIV | Form 1099-DIV boxes 14, 16 |
| `us.1099-misc.*.box16` / `.box17` | Money / Text | State tax withheld / state code on Form 1099-MISC | Form 1099-MISC boxes 16–17 |
| `us.1099-nec.*.box5` / `.box6` | Money / Text | State tax withheld / state code on Form 1099-NEC | Form 1099-NEC boxes 5–6 |
| `us.1099-oid.*.box14` / `.box12` | Money / Text | State tax withheld / state code on Form 1099-OID | Form 1099-OID boxes 12, 14 |
| `us.1099-k.*.box8` / `.box6` | Money / Text | State tax withheld / state code on Form 1099-K | Form 1099-K boxes 6, 8 |
| `us.w2g.*.box15` / `.box13` | Money / Text | State tax withheld / state code on Form W-2G | Form W-2G boxes 13, 15 |
| `wa.unsupported.*` | Any | Escape-hatch marker for out-of-scope Washington tax items | Engine boundary convention |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wa.summary.agi` | Washington Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | dollars | `wa-dor.income-tax.2025` |
| `wa.summary.total_tax` | Washington individual income tax | `$0.00` for ordinary/wage income; Tier 1 does **not** compute `RCW 82.87` capital gains excise tax (see boundary in `wa.scope` / `wa.capital_gains.scope`) | dollars | `wa-dor.income-tax.2025`; `wa-leg.rcw-82-87-040.2025` |
| `wa.summary.refund_or_owed` | Washington refund or amount owed | `sum_state_w2_withholding("WA") + sum_state_1099_withholding("WA") - wa.summary.total_tax` | dollars | `wa-dor.income-tax.2025` |
| `wa.scope` | Washington scope & zero-withholding check | Emits `Unsupported` for `wa.unsupported.*`; emits `Warning` if WA state withholding > `$0` | n/a | `wa-dor.income-tax.2025` |
| `wa.capital_gains.scope` | Washington Capital Gains Excise Tax Tier 1 boundary | Let `ltcg = wa.capital_gains.wa_long_term_gains` if present, else `us.schd.l15`. If `ltcg > $278,000`, emit `Diagnostic::unsupported` with ID `wa.capital_gains` | n/a | `wa-leg.rcw-82-87-040.2025`; `wa-leg.rcw-82-87-060.2025`; `wa-dor.capital-gains-owe.2025`; `wa-dor.essb5813-notice.2025` |

## Conditions and edge cases

1. **No Individual Wage / Ordinary Income Tax for TY2025:**
   - Per `wa-dor.income-tax.2025`, *"Washington does not currently have an individual income tax."*
   - Note on future legislation: Senate Bill 6346 (enacted in 2026) establishes a 9.9% individual income tax on AGI over `$1,000,000`, but it takes effect **January 1, 2028** (first returns due April 2029) and does **not** apply to TY2025 (`wa-dor.income-tax.2025`).
2. **Washington Capital Gains Excise Tax (`RCW 82.87`) — Tier 1 `Unsupported` Boundary:**
   - Washington imposes an excise tax on individuals' long-term capital gains allocated to Washington (`RCW 82.87.040`, `wa-dor.capital-gains-tax.2025`).
   - **TY2025 Standard Deduction (`$278,000`):** Per `wa-dor.capital-gains-owe.2025` and `wa-dor.capital-gains-tax.2025` (adjusting `RCW 82.87.060(1)` under `RCW 82.87.150`), the TY2025 standard deduction is **`$278,000`** per individual, married couple, or domestic partnership (shared single deduction regardless of joint or separate filing). Individuals owing `$0` capital gains tax are not required to file a Washington capital gains return (`wa-dor.capital-gains-tax.2025`).
   - **TY2025 Tiered Rates (`ESSB 5813`, Chapter 421, Laws of 2025):** Beginning with tax year 2025 (`RCW 82.87.040(1)(a)–(b)`, `wa-dor.essb5813-notice.2025` issued June 30, 2025):
     - **`7%`** on the first `$1,000,000` of taxable Washington capital gains (net WA-allocated LTCG minus `$278,000` standard deduction and allowable QFOSB/charitable deductions).
     - **`9.9%`** (`7%` base + `2.90%` additional tax) on taxable Washington capital gains exceeding `$1,000,000`.
   - **Other TY2025 Thresholds (`wa-dor.capital-gains-owe.2025`):** Charitable donation threshold `$278,000`; max charitable deduction `$111,000`; QFOSB max income `$11,095,000`.
   - **Tier 1 Boundary Guard (must never silently return `$0`):**
     - If `wa.capital_gains.wa_long_term_gains` is present and `> $278,000`, `wa.capital_gains.scope` MUST emit `Diagnostic::unsupported` with ID `wa.capital_gains` citing `RCW 82.87.040; RCW 82.87.060; wa-dor.capital-gains-owe.2025; wa-dor.essb5813-notice.2025`.
     - If `wa.capital_gains.wa_long_term_gains` is absent and federal `us.schd.l15 > $278,000`, `wa.capital_gains.scope` MUST likewise emit `Diagnostic::unsupported` (`wa.capital_gains`) because federal Schedule D may include Washington-taxable long-term capital gains above the `$278,000` threshold.
     - If `wa.capital_gains.wa_long_term_gains` is explicitly set `<= $278,000` (for example, when federal `us.schd.l15` exceeds `$278,000` solely due to exempt real estate gains or retirement-account gains under `RCW 82.87.050` / `wa-dor.capital-gains-tax.2025`), no `Unsupported` diagnostic is emitted and `wa.summary.total_tax` is `$0`.
     - **MFS / Separate Filers Warning (future Tier 2 note):** Under `RCW 82.87.060(1)`, spouses/domestic partners share a combined `$278,000` standard deduction even when filing separate returns. In Tier 1, single-return MFS facts cannot observe the other spouse's WA capital gains; if `us.filing_status == "mfs"` and `wa.capital_gains.wa_long_term_gains` or `us.schd.l15` is positive (`> $0`) and `<= $278,000`, a future Tier 2 implementation must collect combined spousal WA LTCG (`wa.capital_gains.spouse_long_term_gains`).
3. **Erroneous State Income Tax Withholding on W-2 / 1099:**
   - Washington has no individual wage/income tax withholding. Non-zero `"WA"` state income tax withholding on a W-2 or 1099 triggers a `Severity::Warning` diagnostic in `wa.scope`, and `wa.summary.refund_or_owed` equals the overwithheld amount.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/wa/wa-single-w2.toml` | Single WA resident, W-2 `$120,000`, box 15 = `"WA"`, box 17 = `$0`, no capital gains | `wa.summary.agi = 120000`, `wa.summary.total_tax = 0`, `wa.summary.refund_or_owed = 0` (0 diagnostics) |
| `fixtures/states/2025/wa/wa-ltcg-under-threshold.toml` | Single WA resident, W-2 `$100,000` + LTCG `$200,000` (`<= $278,000` standard deduction) | `wa.summary.agi = 300000`, `wa.summary.total_tax = 0`, `wa.summary.refund_or_owed = 0` (0 diagnostics) |
| `fixtures/states/2025/wa/wa-ltcg-over-threshold-boundary.toml` | Single WA resident, W-2 `$100,000` + `wa.capital_gains.wa_long_term_gains = 350000` (or federal LTCG `$350,000 > $278,000`) | Emits `Diagnostic::unsupported` (`expected_unsupported = ["wa.capital_gains"]`); Tier 1 refuses silent `$0` |
| `fixtures/states/2025/wa/wa-real-estate-exempt-override.toml` | MFJ WA residents, federal LTCG `$400,000` on Schedule D from exempt real estate (`wa.capital_gains.wa_long_term_gains = 0`) | `wa.summary.agi = 400000`, `wa.summary.total_tax = 0`, `wa.summary.refund_or_owed = 0` (0 `Unsupported` diagnostics) |

## Changes from prior year

- **Standard deduction (`wa-dor.capital-gains-owe.2025`):** Increased from `$270,000` (TY2024) to **`$278,000`** (TY2025). Charitable donation threshold increased from `$270,000` to `$278,000`; max charitable deduction increased from `$108,000` to `$111,000`; QFOSB max income increased from `$10,790,000` to `$11,095,000`.
- **Tiered Capital Gains Rate (`ESSB 5813`, Ch. 421, Laws of 2025; `RCW 82.87.040(1)(b)`; `wa-dor.essb5813-notice.2025`):** Effective Jan. 1, 2025, added a `2.90%` surtax on taxable Washington capital gains exceeding `$1,000,000` (making the top rate `9.9%`, while the first `$1,000,000` remains taxed at `7%`).
- **B&O Tax Credit (`wa-dor.capital-gains-tax.2025`):** Starting TY2025, replaced the prior B&O credit with a WA capital gains tax credit equal to B&O tax paid on a sale or exchange also subject to WA capital gains tax.

## Open questions

- **Tier 2 Full `RCW 82.87` Calculator:** Defer full Washington Capital Gains Excise Tax computation (including `7%`/`9.9%` tiered brackets, `RCW 82.87.050` exemptions, `RCW 82.87.070` QFOSB deduction, `RCW 82.87.080` `$111,000` charitable deduction above `$278,000`, `RCW 82.87.090` B&O/other-state tax credits, and MFS combined spousal standard deduction) to a future Tier 2 implementation; until then, `wa.capital_gains.scope` guards the boundary with `Diagnostic::unsupported`.

## Verification Log

Verified (2026-11-21) by Worker W1-B3 against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter wa-2025.toml`: 6/6 sources SHA-256 verified (`wa-dor.income-tax.2025`, `wa-dor.capital-gains-tax.2025`, `wa-dor.capital-gains-owe.2025`, `wa-dor.essb5813-notice.2025`, `wa-leg.rcw-82-87-040.2025`, `wa-leg.rcw-82-87-060.2025`).
- `wa-dor.income-tax.2025.html`: confirmed *"Washington does not currently have an individual income tax"* for TY2025 (SB 6346 9.9% over `$1M` takes effect Jan. 1, 2028, first returns due April 2029).
- `wa-dor.capital-gains-owe.2025.html` & `wa-dor.capital-gains-tax.2025.html`: confirmed TY2025 standard deduction `$278,000` (up from `$270,000` in TY2024), charitable donation threshold `$278,000`, max charitable deduction `$111,000`, QFOSB max income `$11,095,000`, real estate & retirement account exemptions, no-tax-owed non-filing rule, and TY2025 B&O credit update.
- `wa-dor.essb5813-notice.2025.html` & `wa-leg.rcw-82-87-040.2025.html`: confirmed ESSB 5813 (`2025 c 421 s 101`) tiered rates effective Jan. 1, 2025 (`7%` on `$1`–`$1,000,000`; `9.9%` = `7%` + `2.90%` over `$1,000,000`).
- `wa-leg.rcw-82-87-060.2025.html`: confirmed combined single standard deduction for spouses/domestic partners regardless of joint or separate returns, adjusted under `RCW 82.87.150`.
- `crates/t4a-states-2025/params/wa.toml` and `fixtures/states/2025/wa/*.toml` (`wa-single-w2`, `wa-ltcg-under-threshold`, `wa-ltcg-over-threshold-boundary`, `wa-real-estate-exempt-override`): verified `wa.capital_gains.wa_long_term_gains` input ID, `expected_unsupported = ["wa.capital_gains"]` alignment with `wa.capital_gains.scope` and `t4a check`, zero unread facts, and federal expected values via `t4a check` (federal-only).

# PSL Tax-Calculator Differential Testing (CC0 1.0)

Independent federal tax cross-validation harness comparing Tax Return 4 All (`t4a compute --json`)
against **`PSLmodels/Tax-Calculator` v6.9.1** — an open-source U.S. individual income tax
calculator dedicated to the **public domain (CC0 1.0 Universal)** (`setup.py` / `LICENSE`).

## Why This Is Clean-Room Safe

- **License:** CC0 1.0 Universal (public domain worldwide — compatible with Apache-2.0 and
  [`docs/CLEANROOM.md`](CLEANROOM.md), unlike AGPL/GPL tools such as PolicyEngine US or OpenTaxSolver).
- **Zero external microdata:** [`scripts/diff_taxcalc.py`](../scripts/diff_taxcalc.py) feeds *only*
  deterministic synthetic households generated in-process (and eligible synthetic federal fixtures
  from `fixtures/synthetic/` and `fixtures/parity/`). No PUF/CPS or real taxpayer data is used.
- **OBBBA / P.L. 119-21 coverage:** `taxcalc==6.9.1` natively models both **TY2025 and TY2026**
  enacted parameters (`STD`, `STD_Aged`, `II_brk1`, `CG_brk1`, `CTC_c`, `ODC_c`, `EITC_c`,
  `ID_AllTaxes_c` `$40k`/`$40.4k` with `$500k`/`$505k` phase-down, `ID_Charity_frt = 0.005` in
  2026, `SeniorDed_c`, `TipIncomeDed_c`, `OvertimeIncomeDed_c`, and `AutoLoanInterestDed_c`).

## Setup & Usage

```powershell
# One-time setup (gitignored under .venv-taxcalc/)
python -m venv .venv-taxcalc
.venv-taxcalc\Scripts\python.exe -m pip install taxcalc==6.9.1

# Fast unit tests (no taxcalc install required)
python scripts/diff_taxcalc.py --self-test

# Full TY2025 + TY2026 sweep (~16s for ~265 synthetic returns / ~3,450+ metric checks)
cargo build -p t4a-cli
.venv-taxcalc\Scripts\python.exe scripts/diff_taxcalc.py --year both --fixtures
```

## Variable Mapping

| Metric | Tax Return 4 All (`t4a compute --json`) | PSL Tax-Calculator 6.9.1 |
| --- | --- | --- |
| AGI | `us.f1040.l11b` (fallback `l11a`) | `c00100` |
| Taxable Social Security | `us.f1040.l6b` | `c02500` |
| Std / Itemized Deduction | `us.f1040.l12e` | `max(standard, c04470)` |
| QBI Deduction | `us.f1040.l13a` | `qbided` |
| Schedule 1-A Deductions | `us.f1040.l13b` | `senior_deduction + tip_income_deduction + overtime_income_deduction + auto_loan_interest_deduction` |
| Taxable Income | `us.f1040.l15` | `c04800` |
| Regular / QDCGT Tax | `us.f1040.l16` | `taxbc` |
| AMT | `us.f6251.l11` | `c09600` |
| SE Tax | `us.schse.l12` | `setax` |
| NIIT | `us.f8960.l17` | `niit` |
| Additional Medicare Tax | `us.f8959.l18` | `ptax_amc` |
| Nonrefundable CTC + ODC | `us.f1040.l19` | `c07220 + odc` |
| EIC | `us.f1040.l27a` | `eitc` |
| ACTC | `us.f1040.l28` | `c11070` |
| Net Federal Tax | `us.f1040.l24 - l27a - l28` | `iitax + ptax_amc + setax` |

*(Note: Both `t4a-fed-2025` and `t4a-fed-2026` currently expose `us.f1040.l13a` for QBI and `us.f1040.l13b` for Schedule 1-A. Also note `taxcalc` 6.9.1 excludes `ptax_amc` and `setax` from `iitax`, so the harness adds both to align 1-for-1 with Form 1040 Line 24 less refundable credits.)*

## Measured Run Results (`2026-12-28`, `taxcalc==6.9.1`)

| Tax Year | Cases Run | Metric Checks | `EXACT` (`<= $1`) | `KNOWN_METHODOLOGY_DIFF` | Remaining `INVESTIGATE` |
| --- | --- | --- | --- | --- | --- |
| **TY2025** | `147` | `1,813` | **`1,639` (`90.4%`)** | `95` (`5.2%`) | `79` *(28 fixture/fact-schema diagnostic skips + 51 unmapped specialized-fixture lines + 1 `+$6` QDCGT ordinary-slice table rounding)* |
| **TY2026** | `118` | `1,644` | **`1,593` (`96.9%`)** | `14` (`0.9%`) | `37` *(9 fact-schema diagnostic skips + 28 documented differences below)* |

## Documented Methodological Differences & Findings

1. **IRS `$50`-bin Tax Table vs continuous brackets:** Under `$100,000` taxable income (or QDCGT ordinary slice `< $100,000` such as `tc-2025-inv-qdiv-15pct` `+$6.00`), `t4a` follows the IRS `$50`-bin midpoint table while `taxcalc` evaluates continuous bracket formulas (`±$6` max tax delta).
2. **MFS mortgage acquisition debt cap (`tc-2026-item-salt-mfs-20k`, `-$496.00`):** On a `$400,000` loan, `t4a` enforces IRC § 163(h)(3)(F)'s `$375,000` MFS cap and IRS Pub. 936's 3-decimal ratio (`375/400 = 0.9375 → 0.938`, `$8,000 × 0.938 = $7,504`), whereas `taxcalc` does not cap `e19200`.
3. **MFS "lived with spouse" Social Security rule (`tc-2026-ret-ss-mfs-live-with`, `+$14,500`):** `t4a` applies the IRS `$0` base amount (85% taxable = `$17,000` on `$20,000` SS per Pub. 915), while `taxcalc` 6.9.1 applies the `$25,000` single base (`$2,500` taxable).
4. **TY2026 non-itemizer charity deduction (`tc-2026-item-charity-small-std`, `-$500`):** `taxcalc` folds the `$500` P.L. 119-21 § 70424 deduction into `standard` (`$16,600`); `t4a` tracks it separately via Form 1040 Line 12f confirmation inputs rather than `us.scha.charity_cash`.
5. **TY2026 3-child HOH EIC (`tc-2026-fam-fam-hoh-3c-mid`, `t4a = $3,996` vs `taxcalc = $0`):** Verified directly against `taxcalc`'s own 2026 parameters: `$8,231 - ($44,000 - $23,890) × 0.2106 = $3,995.83 → $3,996`. `t4a` is correct; `taxcalc` returned `0` due to an internal `EIC` record-attribute constraint.
6. **Childless EIC eligibility confirmation (`tc-2026-fam-fam-s-0c-eic`):** `t4a` requires explicit age/residency eligibility confirmation facts before paying EIC; `taxcalc` auto-awards it from `age_head` alone.
7. **Silent-default note caught during harness authoring:** In [`crates/t4a-fed-2026/src/rules/capital.rs`](../crates/t4a-fed-2026/src/rules/capital.rs), missing `box2` silently defaults to `"long"` instead of emitting a diagnostic (discovered when the initial script sent `"term"` instead of `"2"` on `1099-b` documents; harness and `ats-2026-s03`/`s13` were fixed to use `"2"`).

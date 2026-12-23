# New Hampshire Resident Individual Income Tax (Repealed) — TY2025

| | |
|---|---|
| Form | None (`NoIncomeTax` regime; Interest & Dividends Tax Form DP-10 repealed for TY2025) |
| Sources | `nh-leg.rsa77.2025`, `nh-leg.rsa77-toc.2025`, `nh-leg.hb2-2021.2021`, `nh-leg.hb2-2023.2023` *(Note: `www.revenue.nh.gov` returned HTTP 403 to automated requests; official `NH-Legislature` enacted statutes and session laws are cited)* |
| Author | Worker W1-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Worker W1-B2 |
| Scope | Supported: Full-year, part-year, and nonresident summary (`nh.summary.agi`, `nh.summary.total_tax = $0`, `nh.summary.refund_or_owed`) and erroneous NH withholding check (`nh.scope`). Out of scope / `Unsupported`: New Hampshire business-entity taxes (Business Profits Tax under RSA Chapter 77-A and Business Enterprise Tax under RSA Chapter 77-E, if triggered by `nh.unsupported.*` inputs) and prior-year (TY2024 and earlier) Interest & Dividends Tax returns (Form DP-10). |

## Summary of TY2025 Legal Status

1. **No broad-based personal income tax:** New Hampshire imposes no personal income tax on wages, salaries, capital gains, pensions, Social Security, or other earned/retirement income.
2. **Interest & Dividends Tax repealed effective January 1, 2025:** New Hampshire previously levied a limited Interest and Dividends (I&D) Tax under RSA Chapter 77 ("Taxation of Incomes").
   - Under **Laws of 2021, Chapter 91 (`91:99, II`, `91:101`, `91:102, II`)**, RSA Chapter 77 was slated for repeal effective January 1, 2027.
   - Under **Laws of 2023, Chapter 79 (HB 2-FN-A-LOCAL, `79:85`–`79:88`)**, the New Hampshire General Court accelerated the repeal:
     - `79:85` set the final rate under RSA 77:1 at `3%` for taxable periods ending on or after December 31, 2024, and struck the scheduled `2%` (2025) and `1%` (2026) rates.
     - `79:86` amended `2021, 91:100` so persons liable as of December 31, 2024 must file final returns for prior periods, while preserving administrative/audit provisions for those pre-repeal periods.
     - `79:87` amended `2021, 91:101` so the repeal of RSA Chapter 77 (`91:99, II`) applies to **taxable periods beginning after December 31, 2024** (i.e., January 1, 2025 and later).
     - `79:88` amended `2021, 91:102, II` to change the effective date of repeal from January 1, 2027 to **January 1, 2025**.
   - **RSA Chapter 77 (`77-mrg.htm`, `NHTOC-V-77.htm`)** states: *"Chapter 77 Repealed – Entire Chapter was repealed [Repealed by 2021, 91:99, II, eff. Jan. 1, 2025.]"*
3. **Result for TY2025:** For calendar-year 2025 taxpayers (and any taxable period beginning on or after January 1, 2025), New Hampshire imposes **$0** individual income tax on all personal income, including wages, interest, dividends, capital gains, and retirement distributions, and requires **no individual income tax return**.

## Inputs

Facts this module reads from federal computation, taxpayer answers, and source documents:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (post-amendment / primary AGI node when present) | Federal Form 1040 line 11b |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (fallback when `l11b` absent) | Federal Form 1040 line 11a |
| `nh.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | Engine residency input |
| `us.w2.*.box15` | String | Employer state code on Form W-2 (`"NH"` matches New Hampshire) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | State income tax withheld on Form W-2 (expected `$0` for NH) | Form W-2 box 17 |
| `us.1099-*.state` / withholding | Money | State tax withheld on Forms 1099 / W-2G matching `"NH"` | Forms 1099 / W-2G |
| `nh.unsupported.*` | Any | Marker facts for out-of-scope NH business-entity taxes (BPT/BET) or pre-2025 I&D filings | Engine scope boundary |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nh.summary.agi` | New Hampshire Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | Federal Form 1040 line 11a/11b; RSA Ch. 77 repealed eff. Jan. 1, 2025 |
| `nh.summary.total_tax` | New Hampshire individual income tax | `$0.00` (`Money::ZERO`) for all taxable periods beginning on or after Jan. 1, 2025 | whole dollars | RSA Ch. 77 (`77-mrg.htm`); Laws 2023, ch. 79 (`79:85`–`79:88`) |
| `nh.summary.refund_or_owed` | New Hampshire refund or amount owed | $\Sigma$ NH withholding (`us.w2.*.box17` + `us.1099-*` where state = `"NH"`) $-$ `nh.summary.total_tax` | whole dollars | Laws 2023, ch. 79 (`79:87`–`79:88`); `NoIncomeTaxState` |
| `nh.scope` | New Hampshire scope and zero-withholding check | Emits `Warning` if NH state withholding $> \$0$; emits `Unsupported` for any `nh.unsupported.*` key | boolean | RSA Ch. 77 (`77-mrg.htm`); Laws 2023, ch. 79 (`79:87`–`79:88`) |

## Conditions and edge cases

- **No filing requirement:** Because RSA Chapter 77 is repealed effective January 1, 2025, `primary_form()` is `None` and `forms()` is empty; no state return PDF is generated for TY2025.
- **Interest & dividends received in TY2025:** Regardless of dollar amount (even amounts that exceeded prior-law RSA 77 thresholds of $2,400 / $4,800), interest and dividends received in taxable periods beginning on or after January 1, 2025 incur **$0** NH tax.
- **Erroneous NH withholding:** If a W-2 or Form 1099 reports non-zero `"NH"` state income tax withholding, `nh.scope` emits a `Warning` diagnostic noting employer reporting error, and `nh.summary.refund_or_owed` equals the overwithheld amount (`withheld - $0`).
- **Out-of-scope / `Unsupported` boundaries:**
  - Business Profits Tax (RSA Chapter 77-A) and Business Enterprise Tax (RSA Chapter 77-E) for sole proprietorships, single-member LLCs, partnerships, or trusts are business-level taxes outside individual income tax scope.
  - Prior-year (TY2024 and earlier) I&D liabilities and returns (RSA 77:1 3% rate for TY2024; `Laws 2023, 79:86`) are outside TY2025 calculation.
  - Any `nh.unsupported.*` input fact causes `nh.scope` to emit an `Unsupported` diagnostic.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/nh/nh-wages-interest-dividends.toml`) | Single, full-year NH resident; W-2 wages `$85,000`, 1099-INT `$6,000`, 1099-DIV `$4,500` (all `"NH"` withholding `$0`) | `us.f1040.l11a = $95,500`, `nh.summary.agi = $95,500`, `nh.summary.total_tax = $0`, `nh.summary.refund_or_owed = $0` |
| Hand-derived (`fixtures/states/2025/nh/nh-mfj-retiree-investments.toml`) | MFJ, both age 65+, full-year NH residents; 1099-R pension `$48,000`, 1099-INT `$15,000`, 1099-DIV `$25,000` (qualified `$25,000`) | `us.f1040.l11a = $88,000`, `nh.summary.agi = $88,000`, `nh.summary.total_tax = $0`, `nh.summary.refund_or_owed = $0` |
| Hand-derived (`fixtures/states/2025/nh/nh-erroneous-withholding.toml`) | Single, full-year NH resident; W-2 wages `$60,000`, Box 15 `"NH"`, Box 17 `$1,200` | `us.f1040.l11a = $60,000`, `nh.summary.agi = $60,000`, `nh.summary.total_tax = $0`, `nh.summary.refund_or_owed = $1,200` (with Warning diagnostic) |

## Changes from prior year

- **TY2024 -> TY2025:** In TY2024 (taxable periods ending on or after Dec. 31, 2024), New Hampshire taxed interest and dividend income at **3%** under RSA 77:1 (`Laws 2023, 79:85`). Effective **January 1, 2025**, RSA Chapter 77 is **completely repealed** (`Laws 2021, 91:99, II` as amended by `Laws 2023, 79:87`–`79:88`), reducing the TY2025 I&D tax rate to **0%** and eliminating the TY2025 Form DP-10 filing requirement.

## Open questions

- None for individual TY2025 personal income tax rules (`nh-leg.rsa77.2025`, `nh-leg.hb2-2023.2023`). Note that `www.revenue.nh.gov` blocked automated HTTP requests (`403 Forbidden`), so NHDRA Form DP-10 / TIR web pages should be checked manually if an independent human/browser check is desired during Wave 2 verification.

## Verification Log

- **Source hashes (`cargo xtask fetch-sources --filter nh-2025.toml`):** All 4 sources (`nh-leg.rsa77.2025`, `nh-leg.rsa77-toc.2025`, `nh-leg.hb2-2021.2021`, `nh-leg.hb2-2023.2023`) verified `ok` against cached files.
- **Primary legal text check:** Inspected `nh-leg.rsa77.2025.htm` ("Entire Chapter was repealed [Repealed by 2021, 91:99, II, eff. Jan. 1, 2025.]"), `nh-leg.rsa77-toc.2025.htm` ("Chapter is repealed"), `nh-leg.hb2-2021.2021.html` (`91:99, II`, `91:100`, `91:101`, `91:102, II`), and `nh-leg.hb2-2023.2023.html` (`79:85` setting TY2024 rate at 3% and striking 2025/2026 rates; `79:86`–`79:88` accelerating repeal to taxable periods beginning after Dec. 31, 2024 / eff. Jan. 1, 2025).
- **Parameters & scenarios check:** Verified `crates/t4a-states-2025/params/nh.toml` (`regime = "no_income_tax"`, `filing_required = false`, rates `"0"`, repeal effective `"2025-01-01"`, prior 2024 rate `"3"`) and all 3 fixtures under `fixtures/states/2025/nh/*.toml` (`nh-wages-interest-dividends.toml`, `nh-mfj-retiree-investments.toml`, `nh-erroneous-withholding.toml`) for TOML syntax, known federal/state facts, `NoIncomeTaxState` line IDs (`nh.summary.agi`, `nh.summary.total_tax`, `nh.summary.refund_or_owed`), and expected math.

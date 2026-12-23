# New Hampshire Individual Income Tax (Repealed) — TY2026

| | |
|---|---|
| Form | None (`NoIncomeTax` regime; Interest & Dividends Tax RSA Chapter 77 repealed for taxable periods beginning on or after Jan. 1, 2025) |
| Sources | `nh-leg.rsa77.2026`, `nh-leg.rsa77-toc.2026`, `nh-leg.hb2-2023.2026` *(Note: `www.revenue.nh.gov` returned HTTP 403 to automated requests; official `NH-Legislature` enacted statutes and session laws are cited)* |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Supported: Full-year, part-year, and nonresident summary (`nh.summary.agi`, `nh.summary.total_tax = $0`, `nh.summary.refund_or_owed`) and erroneous NH withholding check (`nh.scope`). Out of scope / `Unsupported`: New Hampshire business-entity taxes (Business Profits Tax RSA Chapter 77-A and Business Enterprise Tax RSA Chapter 77-E, triggered by `nh.unsupported.*`) and pre-2025 Interest & Dividends Tax returns (Form DP-10). |

## Summary of TY2026 Legal Status

1. **No broad-based personal income tax:** New Hampshire imposes no personal income tax on wages, salaries, capital gains, pensions, Social Security, or other earned/retirement income.
2. **Interest & Dividends Tax (RSA Chapter 77) permanently repealed for TY2025+:**
   - Under **Laws of 2023, Chapter 79 (HB 2-FN-A-LOCAL, `79:85`–`79:88`; `nh-leg.hb2-2023.2026`)**, the New Hampshire General Court struck the scheduled `2%` (2025) and `1%` (2026) rates and accelerated full repeal of RSA Chapter 77 to **taxable periods beginning after December 31, 2024** (`eff. Jan. 1, 2025`).
   - Current **RSA Chapter 77 (`nh-leg.rsa77.2026`, `nh-leg.rsa77-toc.2026`)** states: *"Chapter 77 Repealed – Entire Chapter was repealed [Repealed by 2021, 91:99, II, eff. Jan. 1, 2025.]"*
3. **Result for TY2026:** For calendar-year 2026 taxpayers, New Hampshire imposes **$0** individual income tax on all personal income (including wages, interest, dividends, capital gains, and retirement distributions) and requires **no individual income tax return**.

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `nh.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | Engine residency input |
| `us.w2.*.box15` / `.box17` | Text / Money | W-2 Box 15 state code (`"NH"`) and Box 17 withholding | Form W-2 boxes 15, 17 |
| `us.1099-*.state` / withholding | Money | State tax withheld on Forms 1099 / W-2G matching `"NH"` | Forms 1099 / W-2G |
| `nh.unsupported.*` | Any | Marker facts for out-of-scope NH business-entity taxes (BPT/BET) or pre-2025 I&D filings | Engine scope boundary |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nh.summary.agi` | New Hampshire Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `nh-leg.rsa77.2026` |
| `nh.summary.total_tax` | New Hampshire individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | `nh-leg.rsa77.2026`; `nh-leg.hb2-2023.2026` (`79:85`–`79:88`) |
| `nh.summary.refund_or_owed` | New Hampshire refund or amount owed | `sum_state_w2_withholding("NH") + sum_state_1099_withholding("NH") - nh.summary.total_tax` | whole dollars | `nh-leg.hb2-2023.2026` |
| `nh.scope` | New Hampshire scope and zero-withholding check | Emits `Warning` if NH state withholding `> $0`; emits `Unsupported` for any `nh.unsupported.*` | boolean | `nh-leg.rsa77.2026` |

## Conditions and edge cases

1. **No filing requirement:** `primary_form()` is `None` and `forms()` is empty; no state individual return exists for TY2026.
2. **Interest & dividends received in TY2026:** All interest and dividend income in TY2026 incurs **`$0`** NH tax (`nh-leg.rsa77.2026`).
3. **Erroneous NH withholding:** Non-zero `"NH"` state income tax withholding triggers a `Severity::Warning` diagnostic, and `nh.summary.refund_or_owed` equals the overwithheld amount.
4. **Out-of-scope / `Unsupported` boundaries:** Business Profits Tax (RSA 77-A), Business Enterprise Tax (RSA 77-E), and pre-2025 I&D returns trigger `Diagnostic::unsupported` via `nh.unsupported.*`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`nh-wages-interest-dividends`) | Single NH resident, W-2 `$85,000`, 1099-INT `$6,000`, 1099-DIV `$4,500` (`NH` wh `$0`) | `nh.summary.agi = 95500`, `nh.summary.total_tax = 0`, `nh.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ (`nh-mfj-retiree-investments`) | MFJ both age 65+ NH residents, 1099-R `$48,000`, 1099-INT `$15,000`, 1099-DIV `$25,000` | `nh.summary.agi = 88000`, `nh.summary.total_tax = 0`, `nh.summary.refund_or_owed = 0` |
| Synthetic TY2026 Warning (`nh-erroneous-withholding`) | Single NH resident, W-2 `$60,000`, Box 15 `"NH"`, Box 17 `$1,200` | `nh.summary.agi = 60000`, `nh.summary.total_tax = 0`, `nh.summary.refund_or_owed = 1200` (with Warning) |

## Changes from prior year

- **TY2025 -> TY2026:** No change; RSA Chapter 77 remains repealed for all taxable periods beginning on or after Jan. 1, 2025 (`nh-leg.rsa77.2026`, `nh-leg.hb2-2023.2026`).

## Open questions

- Note: `www.revenue.nh.gov` blocked automated HTTP requests (`403 Forbidden`), so NHDRA web notices were not directly fetched; statutory repeal in `nh-leg.rsa77.2026` and `nh-leg.hb2-2023.2026` is authoritative.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter nh-2026`: verified 3/3 pinned sources (`nh-leg.rsa77.2026`, `nh-leg.rsa77-toc.2026`, `nh-leg.hb2-2023.2026`).
  - Audited cached statutory sources directly: confirmed RSA Chapter 77 repealed effective Jan. 1, 2025 (`2021, 91:99, II` as accelerated by Laws 2023 Ch. 79 `79:85–79:88`), leaving `$0` NH individual income tax for TY2026.
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `nh.summary.{agi,total_tax,refund_or_owed}`, `nh.scope`) and verified all 3 worked examples in Python `Decimal`.

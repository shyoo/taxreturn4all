# Tennessee Individual Income Tax (None / Repealed) — TY2026

| | |
|---|---|
| Form | None (`NoIncomeTax` regime; Hall Income Tax repealed effective January 1, 2021) |
| Sources | `tn-leg.sjr1-108.2026`, `tn-leg.hb534-110-sa0402.2026`, `tn-leg.hb534-110-fm1477.2026` *(Note: `www.tn.gov` / `revenue.support.tn.gov` blocked automated requests; official `TN-Legislature` enacted constitutional and statutory texts are cited)* |
| Author | Antigravity (Subagent 1B), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Supported: Full-year, part-year, and nonresident summary (`tn.summary.agi`, `tn.summary.total_tax = $0`, `tn.summary.refund_or_owed`) and erroneous TN withholding check (`tn.scope`). Out of scope / `Unsupported`: Tennessee Franchise & Excise Tax (T.C.A. Title 67, Ch. 4, Parts 20–21), Business Tax, sales/use/property taxes, pre-2021 Hall Income Tax filings, or any `tn.unsupported.*` marker facts. |

## Summary of TY2026 Legal Status

1. **Constitutional prohibition on payroll and earned personal income taxes:** Under `Tenn. Const. art. II, § 28` (Amendment 3, SJR0001; `tn-leg.sjr1-108.2026`), the General Assembly may not levy, authorize, or permit any state or local tax upon or measured by payroll or earned personal income.
2. **Hall Income Tax eliminated effective January 1, 2021+:** Under the IMPROVE Act (`Public Chapter 181`, `SA0402 §§ 13–15`; `tn-leg.hb534-110-sa0402.2026`, `tn-leg.hb534-110-fm1477.2026`), `T.C.A. § 67-2-102` sets the tax rate on stock dividends and bond interest to **`0%`** for all tax years beginning on or after January 1, 2021 and subsequent tax years.
3. **Result for TY2026:** Tennessee imposes **`$0`** individual income tax on wages, retirement income, capital gains, interest, and dividends, and requires **no individual income tax return**.

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (prefer `l11b`, fallback `l11a`) | `research/specs/2026/us/f1040-core.md` |
| `tn.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | Engine residency input |
| `us.w2.*.box15` / `.box17` | Text / Money | W-2 Box 15 state code (`"TN"`) and Box 17 withholding | Form W-2 boxes 15, 17 |
| `us.1099-*.state` / withholding | Money | State tax withheld on Forms 1099 / W-2G matching `"TN"` | Forms 1099 / W-2G |
| `tn.unsupported.*` | Any | Marker facts for out-of-scope F&E taxes or pre-2021 Hall filings | Engine scope boundary |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `tn.summary.agi` | Tennessee Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `Tenn. Const. art. II, § 28` |
| `tn.summary.total_tax` | Tennessee individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | `tn-leg.sjr1-108.2026`; `tn-leg.hb534-110-sa0402.2026` § 13 |
| `tn.summary.refund_or_owed` | Tennessee refund or amount owed | `sum_state_w2_withholding("TN") + sum_state_1099_withholding("TN") - tn.summary.total_tax` | whole dollars | `T.C.A. § 67-2-102` (`0%` eff. 2021+) |
| `tn.scope` | Tennessee scope and zero-withholding check | Emits `Warning` if TN state withholding `> $0`; emits `Unsupported` for any `tn.unsupported.*` | boolean | `Tenn. Const. art. II, § 28`; `T.C.A. § 67-2-102` |

## Conditions and edge cases

1. **No filing requirement:** `primary_form()` is `None` and `forms()` is empty.
2. **Interest & dividends in TY2026:** Incur **`$0`** TN tax (`T.C.A. § 67-2-102`).
3. **Erroneous TN withholding:** Non-zero `"TN"` withholding emits a `Severity::Warning` diagnostic, and `tn.summary.refund_or_owed` equals the overwithheld amount.
4. **Out-of-scope / `Unsupported` boundaries:** Business-level Franchise & Excise Tax, Business Tax, and pre-2021 Hall filings trigger `Diagnostic::unsupported` via `tn.unsupported.*`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Synthetic TY2026 Single (`tn-single-wages-interest-dividends`) | Single TN resident, W-2 `$90,000`, 1099-INT `$8,000`, 1099-DIV `$12,000` | `tn.summary.agi = 110000`, `tn.summary.total_tax = 0`, `tn.summary.refund_or_owed = 0` |
| Synthetic TY2026 MFJ (`tn-mfj-retiree-investments`) | MFJ both age 65+ TN residents, 1099-R `$60,000`, 1099-INT `$12,000`, 1099-DIV `$18,000` | `tn.summary.agi = 90000`, `tn.summary.total_tax = 0`, `tn.summary.refund_or_owed = 0` |
| Synthetic TY2026 Warning (`tn-erroneous-withholding`) | Single TN resident, W-2 `$50,000`, Box 15 `"TN"`, Box 17 `$900` | `tn.summary.agi = 50000`, `tn.summary.total_tax = 0`, `tn.summary.refund_or_owed = 900` (with Warning) |

## Changes from prior year

- **TY2025 -> TY2026:** No change; constitutional prohibition (`Tenn. Const. art. II, § 28`) and `0%` Hall Income Tax (`T.C.A. § 67-2-102`) continue unchanged.

## Open questions

- Note: `www.tn.gov` / `revenue.support.tn.gov` blocked automated requests; `TN-Legislature` enacted texts in `tn-2026.toml` are authoritative.

## Verification log

- **2026-11-26 (Subagent 2A, independent review):**
  - `cargo xtask fetch-sources --filter tn-2026`: verified 3/3 pinned sources (`tn-leg.sjr1-108.2026`, `tn-leg.hb534-110-sa0402.2026`, `tn-leg.hb534-110-fm1477.2026`).
  - Audited cached sources directly: confirmed `Tenn. Const. art. II, § 28` prohibition on payroll/earned personal income tax (`SJR0001`) and `T.C.A. § 67-2-102` `0%` Hall Income Tax rate for tax years beginning on or after Jan. 1, 2021 (`Public Chapter 181`, `SA0402` § 13).
  - Confirmed `NoIncomeTaxState` compatibility (`primary_form() = None`, `tn.summary.{agi,total_tax,refund_or_owed}`, `tn.scope`) and verified all 3 worked examples in Python `Decimal`.

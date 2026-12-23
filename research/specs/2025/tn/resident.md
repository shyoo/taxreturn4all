# Tennessee Resident Individual Income Tax (None / Repealed) — TY2025

| | |
|---|---|
| Form | None (`NoIncomeTax` regime; Hall Income Tax repealed effective January 1, 2021) |
| Sources | `tn-leg.sjr1-108.2014`, `tn-leg.sjr1-108-info.2014`, `tn-leg.sb47-109.2016`, `tn-leg.hb534-110-info.2017`, `tn-leg.hb534-110-sa0402.2017`, `tn-leg.hb534-110-fm1477.2017` *(Note: `www.tn.gov` reset connections and `revenue.support.tn.gov` / `publications.tnsosfiles.com` returned HTTP 403 to automated requests; official `TN-Legislature` enacted texts and fiscal records are cited)* |
| Author | Worker W1-A2, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Worker W1-B2 |
| Scope | Supported: Full-year, part-year, and nonresident summary (`tn.summary.agi`, `tn.summary.total_tax = $0`, `tn.summary.refund_or_owed`) and erroneous TN withholding check (`tn.scope`). Out of scope / `Unsupported`: Tennessee Franchise & Excise Tax (business entities under T.C.A. Title 67, Ch. 4, Parts 20–21), Business Tax, sales/use/property taxes, prior-year (pre-2021) Hall Income Tax filings, or any `tn.unsupported.*` marker facts. |

## Summary of TY2025 Legal Status

1. **Constitutional prohibition on payroll and earned personal income taxes:**
   - Under **Senate Joint Resolution 1 (SJR0001)** of the 108th Tennessee General Assembly (`tn-leg.sjr1-108.2014` p. 2; adopted by the General Assembly April 8, 2013 per `tn-leg.sjr1-108-info.2014` and ratified by voters November 4, 2014 as Amendment 3), **Tenn. Const. art. II, § 28** explicitly provides:
     > *"Notwithstanding the authority to tax privileges or any other authority set forth in this Constitution, the Legislature shall not levy, authorize or otherwise permit any state or local tax upon payroll or earned personal income or any state or local tax measured by payroll or earned personal income; however, nothing contained herein shall be construed as prohibiting any tax in effect on January 1, 2011, or adjustment of the rate of such tax."*
   - As recited in SJR0001 (`tn-leg.sjr1-108.2014` p. 1), Tennessee Supreme Court precedent (*Evans v. McCabe*, 52 S.W.2d 159; *Jack Cole Co. v. MacFarland*, 337 S.W.2d 453; *Gallagher v. Butler*, 378 S.W.2d 161) likewise held that Art. II, § 28 prohibited any income tax other than on income derived from stocks and bonds.
2. **Hall Income Tax (T.C.A. Title 67, Chapter 2) repealed effective January 1, 2021:**
   - The sole pre-existing tax on unearned investment income (stock dividends and bond interest, T.C.A. § 67-2-102) was placed on a conditional revenue-growth phase-down schedule by **2016 SB0047** (`tn-leg.sb47-109.2016`, retaining a 6% statutory base subject to qualifying 1%/0.75% reductions; Public Chapter 1064 reduced the rate to 5%, as reflected in pre-amendment T.C.A. § 67-2-102 quoted in `tn-leg.hb534-110-sa0402.2017` § 13 and `tn-leg.hb534-110-fm1477.2017` p. 8, alongside T.C.A. § 67-2-124's Jan. 1, 2022 elimination intent).
   - Under the **IMPROVE Act / 2017 Tax Cut Act (Public Chapter 181, HB0534 / SB1221, SA0402 §§ 13–15)** (`tn-leg.hb534-110-sa0402.2017` pp. 6–7; `tn-leg.hb534-110-fm1477.2017` pp. 3, 8; `tn-leg.hb534-110-info.2017`), T.C.A. § 67-2-102 was amended to phase the Hall Income Tax rate down annually:
     - Tax years beginning on or after Jan. 1, 2017 and prior to Jan. 1, 2018: **4%**
     - Tax years beginning on or after Jan. 1, 2018 and prior to Jan. 1, 2019: **3%**
     - Tax years beginning on or after Jan. 1, 2019 and prior to Jan. 1, 2020: **2%**
     - Tax years beginning on or after Jan. 1, 2020 and prior to Jan. 1, 2021: **1%**
     - **Tax years beginning on or after January 1, 2021, and for subsequent tax years: 0% (`zero percent`)**
   - `SA0402, § 15` amended T.C.A. § 67-2-124(c) to set the elimination date to **January 1, 2021**.
3. **Result for TY2025:** Tennessee imposes **$0** individual state income tax on earned income, retirement income, capital gains, interest, or dividends, and requires **no individual income tax return**.

## Inputs

Facts this module reads from federal computation, taxpayer answers, and source documents:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income (post-amendment / primary AGI node when present) | Federal Form 1040 line 11b |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income (fallback when `l11b` absent) | Federal Form 1040 line 11a |
| `tn.residency` | Enum | `full_year_resident`, `part_year_resident`, or `nonresident` | Engine residency input |
| `us.w2.*.box15` | String | Employer state code on Form W-2 (`"TN"` matches Tennessee) | Form W-2 box 15 |
| `us.w2.*.box17` | Money | State income tax withheld on Form W-2 (expected `$0` for TN) | Form W-2 box 17 |
| `us.1099-*.state` / withholding | Money | State tax withheld on Forms 1099 / W-2G matching `"TN"` | Forms 1099 / W-2G |
| `tn.unsupported.*` | Any | Marker facts for out-of-scope business-entity F&E taxes or pre-2021 Hall filings | Engine scope boundary |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `tn.summary.agi` | Tennessee Federal AGI reference | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | Federal Form 1040 line 11a/11b; Tenn. Const. art. II, § 28 |
| `tn.summary.total_tax` | Tennessee individual income tax | `$0.00` (`Money::ZERO`) | whole dollars | Tenn. Const. art. II, § 28 (`tn-leg.sjr1-108.2014`); T.C.A. § 67-2-102 (`tn-leg.hb534-110-sa0402.2017` § 13) |
| `tn.summary.refund_or_owed` | Tennessee refund or amount owed | $\Sigma$ TN withholding (`us.w2.*.box17` + `us.1099-*` where state = `"TN"`) $-$ `tn.summary.total_tax` | whole dollars | T.C.A. § 67-2-102 (`0%` eff. Jan. 1, 2021); `NoIncomeTaxState` |
| `tn.scope` | Tennessee scope and zero-withholding check | Emits `Warning` if TN state withholding $> \$0$; emits `Unsupported` for any `tn.unsupported.*` key | boolean | Tenn. Const. art. II, § 28; T.C.A. § 67-2-102 |

## Conditions and edge cases

- **No filing requirement:** `primary_form()` is `None` and `forms()` is empty; no Tennessee individual income tax return exists for TY2025.
- **Interest & dividends received in TY2025:** Under T.C.A. § 67-2-102 (`SA0402 § 13(5)`), the Hall Income Tax rate is **0%** for tax years beginning on or after January 1, 2021. Stock dividends and bond interest received in TY2025 incur **$0** TN tax.
- **Erroneous TN withholding:** If a W-2 or Form 1099 reports non-zero `"TN"` state income tax withholding, `tn.scope` emits a `Warning` diagnostic noting employer reporting error, and `tn.summary.refund_or_owed` equals the overwithheld amount (`withheld - $0`).
- **Out-of-scope / `Unsupported` boundaries:**
  - Tennessee Franchise & Excise Tax (T.C.A. Title 67, Ch. 4, Parts 20–21) and Business Tax are business-level taxes outside individual income tax scope.
  - Prior-year (pre-2021) Hall Income Tax filings are outside TY2025 calculation.
  - Any `tn.unsupported.*` input fact causes `tn.scope` to emit an `Unsupported` diagnostic.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/tn/tn-single-wages-interest-dividends.toml`) | Single, full-year TN resident; W-2 wages `$90,000`, 1099-INT `$8,000`, 1099-DIV `$12,000` | `us.f1040.l11a = $110,000`, `tn.summary.agi = $110,000`, `tn.summary.total_tax = $0`, `tn.summary.refund_or_owed = $0` |
| Hand-derived (`fixtures/states/2025/tn/tn-mfj-retiree-investments.toml`) | MFJ, both age 65+, full-year TN residents; 1099-R pension `$60,000`, 1099-INT `$12,000`, 1099-DIV `$18,000` (qualified `$15,000`) | `us.f1040.l11a = $90,000`, `tn.summary.agi = $90,000`, `tn.summary.total_tax = $0`, `tn.summary.refund_or_owed = $0` |
| Hand-derived (`fixtures/states/2025/tn/tn-erroneous-withholding.toml`) | Single, full-year TN resident; W-2 wages `$50,000`, Box 15 `"TN"`, Box 17 `$900` | `us.f1040.l11a = $50,000`, `tn.summary.agi = $50,000`, `tn.summary.total_tax = $0`, `tn.summary.refund_or_owed = $900` (with Warning diagnostic) |

## Changes from prior year

- **TY2024 -> TY2025:** No change. Earned personal income taxes remain constitutionally prohibited (`Tenn. Const. art. II, § 28`), and the Hall Income Tax remains at **0%** / eliminated for all tax years beginning on or after January 1, 2021 (`T.C.A. § 67-2-102`).

## Open questions

- None for individual TY2025 personal income tax rules (`tn-leg.sjr1-108.2014`, `tn-leg.hb534-110-sa0402.2017`). Note that `www.tn.gov`, `revenue.support.tn.gov`, and `publications.tnsosfiles.com` blocked automated requests during fetch, so TN DOR's HIT-3 notice page and 2023 TN Constitution PDF should be checked manually if a human/browser check is desired during Wave 2 verification.

## Verification Log

- **Source hashes (`cargo xtask fetch-sources --filter tn-2025.toml`):** All 6 sources (`tn-leg.sjr1-108.2014`, `tn-leg.sjr1-108-info.2014`, `tn-leg.sb47-109.2016`, `tn-leg.hb534-110-info.2017`, `tn-leg.hb534-110-sa0402.2017`, `tn-leg.hb534-110-fm1477.2017`) verified `ok` against cached files.
- **Primary legal text check:** Inspected `tn-leg.sjr1-108.2014.pdf` pp. 1–3 (exact Art. II, § 28 Amendment 3 text and case citations *Evans*, *Jack Cole*, *Gallagher*), `tn-leg.sjr1-108-info.2014.html` (Senate 02/14/2013; House concurred 04/08/2013), `tn-leg.sb47-109.2016.pdf` pp. 1–6 (conditional phase-down text), `tn-leg.hb534-110-info.2017.html` (Pub. Ch. 181 enacted 05/03/2017; SA0402 adopted), `tn-leg.hb534-110-sa0402.2017.pdf` pp. 6–7 (§§ 13–15 reducing T.C.A. § 67-2-102 to 4%/3%/2%/1%/0% and setting `zero percent (0%)` for tax years beginning on or after Jan. 1, 2021), and `tn-leg.hb534-110-fm1477.2017.pdf` pp. 3, 8. Refined the 2016 SB0047 description to match the cached `SB0047` PDF vs. the 5% pre-2017 baseline documented in `SA0402` and `FM1477`.
- **Parameters & scenarios check:** Verified `crates/t4a-states-2025/params/tn.toml` and all 3 fixtures under `fixtures/states/2025/tn/*.toml` (`tn-single-wages-interest-dividends.toml`, `tn-mfj-retiree-investments.toml`, `tn-erroneous-withholding.toml`) for TOML syntax, known federal/state facts, `NoIncomeTaxState` line IDs (`tn.summary.agi`, `tn.summary.total_tax`, `tn.summary.refund_or_owed`), and expected math.

# FBAR (FinCEN Report 114) determination and worksheet — calendar year 2026

**Status**: verified (independent review, 2026-11-28)

| | |
|---|---|
| Form | `fbar` (worksheet only; FinCEN Report 114 is not produced) and Schedule B Part III answers (`us.schb.l7a.account`, `us.schb.l7a.fbar`, `us.schb.l7b`) + Form 8938 screen (`us.f8938.may_be_required`) |
| Sources | **Statutory / Continuous-Use FinCEN & IRS:** `fincen.fbar-instructions.2017`, `fincen.31cfr1010-350.2025`, `fincen.31cfr1010-306.2025`, `congress.pl114-41.2015`, `treasury.reporting-rates-exchange.2026`, `treasury.tfm-v1p2c3200.2026`, `irs.i8938.2021`, `irs.8938-fbar-comparison.2026`<br>**Schedule B Baseline:** `irs.i1040sb.2025`, `irs.blank.f1040sb.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Partially supported for TY2026: individual filers (taxpayer and spouse) with U.S.-dollar (`USD`) financial-interest or signature-authority foreign accounts held in their own names, Schedule B Part III lines 7a/7b, and Form 8938 dollar-account screening. **Explicitly `Unsupported`:** non-USD foreign currencies (pending December 31, 2026 Treasury Reporting Rates of Exchange publication), FBAR Parts III–V owner identity entries, entity filers, interests through an entity/trust, unknown maximum values, and Form 8938 production. |

The FBAR is **not part of the income tax return**. Each required filer submits FinCEN Report 114 electronically at FinCEN's BSA E-Filing System (`fincen.fbar-instructions.2017` p. 8; `irs.i1040sb.2025` p. 3). For calendar year 2026, unindexed statutory thresholds (`$10,000` aggregate maximum value; `25` financial-interest account rule; Form 8938 `$50k / $75k / $100k / $150k / $200k / $300k / $400k / $600k` thresholds) and due dates (`2027-04-15` Thursday; automatic extension to `2027-10-15` Friday under `P.L. 114-41 § 2006(b)(11)`) apply unchanged.

## Parameters (`crates/t4a-fed-2026/fbar-params.toml`)

- `fbar.threshold = "10000"`, `fbar.many_accounts = 25`, `fbar.calendar_year = 2026` (`31 CFR 1010.350`, `31 CFR 1010.306(c)`, `fincen.fbar-instructions.2017` pp. 4, 10–11, 14–15).
- `fbar.due.due_date = "2027-04-15"`, `fbar.due.extended_due_date = "2027-10-15"` (`congress.pl114-41.2015` § 2006(b)(11); `fincen.fbar-instructions.2017` pp. 4, 8).
- `f8938.*`: U.S. (`$50k/$75k`, `$100k/$150k` MFJ) and abroad (`$200k/$300k`, `$400k/$600k` MFJ) thresholds (`irs.i8938.2021` p. 4).

## Foreign Currency Boundary

As of `2026-11-28`, Treasury Reporting Rates of Exchange effective December 31, 2026 have not yet been published. `t4a_fed_2026::fbar::treasury_rate` returns `None`, and any account whose `currency` is not `"USD"` emits a cited `Unsupported` diagnostic on `us.foreign_account.<n>.currency` rather than guessing or allowing a filer rate that would conflict with mandatory Treasury rates once published.

## Lines & Worksheet

- **Account validation & Item 15 (`us.fbar.accounts`, `us.fbar.account.<n>.max_value_usd`):** Checks ownership (`taxpayer`, `spouse`, `joint` with married filing status; `joint` + `signature_authority` is an Error), interest type, account type, English country name, ISO 3166-1 country code, exception validity, and converts USD maximum value (`max(0, max_value)` ceiling rounded to whole dollars).
- **Filer determination (`us.fbar.<person>.aggregate`, `us.fbar.<person>.required`):** Sums entire joint + separate reportable Item 15 USD values for each U.S. person; `required = true` iff `aggregate > $10,000` (exact `$10,000.00` is `false`).
- **Schedule B Part III (`us.schb.l7a.account`, `us.schb.l7a.fbar`, `us.schb.l7b`, `us.schb.l7b.countries.{0,1}`):** Preserves `us.schb.l7a` compatibility; lists deduplicated reportable countries over two lines (50 / 80 chars, longer is `Unsupported`).
- **Form 8938 screen (`us.f8938.may_be_required`):** Screens financial-interest foreign accounts (counting joint accounts once) and `us.f8938.has_other_assets` against the lower last-day threshold (`irs.i8938.2021` pp. 4–5).

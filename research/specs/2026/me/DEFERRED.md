# Maine (ME) TY2026 Individual Income Tax — DEFERRED

- **Status:** DEFERRED
- **Date Checked:** 2026-12-28
- **Reason:**
  1. Official Maine Revenue Services (MRS) domain (`https://www.maine.gov/revenue/...`) blocks automated `cargo xtask fetch-sources` requests (`User-Agent: taxreturn4all/0.1` and `taxreturn4all/0.1.0`) with `HTTP 403 Forbidden`, preventing reproducible SHA-256 verification and caching under `research/sources/me-2026.toml`.
  2. Official TY2026 `Form 1040ME`, `Form 1040ME Instructions`, `Schedule 1A`, `Schedule 1S`, `Schedule 2`, `Schedule A`, and the CPI-adjusted `2026 Dependent Exemption Tax Credit Worksheet` (`36 M.R.S. §§ 5219-SS, 5403(9)-(10)`) remain unfetchable / unpublished.

## Official URLs Checked (2026-12-28)

| Resource | URL | Automated Fetch (`taxreturn4all/0.1`) | Publication State |
| --- | --- | --- | --- |
| MRS 2026 Individual Tax Rate Schedules (Rev. May 20, 2026) | `https://www.maine.gov/revenue/sites/maine.gov.revenue/files/inline-files/ind_tax_rate_sched_2026_rev.pdf` | `HTTP 403 Forbidden` | Published (rate schedule & exemption/standard deduction notice) |
| MRS 2026 Form 1040ES-ME / Phaseout Worksheets | `https://www.maine.gov/revenue/sites/maine.gov.revenue/files/inline-files/26_1040es_fillable.pdf` | `HTTP 403 Forbidden` | Published |
| MRS Income/Estate Tax Forms Page | `https://www.maine.gov/revenue/tax-return-forms/income-estate-tax` | `HTTP 403 Forbidden` | Lists 2025 annual 1040ME return forms; 2026 annual 1040ME packet not yet published |
| MRS 2026 `26_1040ME_fillable.pdf`, `26_1040me_gen_instr_w_cover_pg.pdf`, `26_tax_tables.pdf` | `https://www.maine.gov/revenue/sites/maine.gov.revenue/files/inline-files/...` | `HTTP 403 Forbidden` | Blocked |
| Maine Revised Statutes Title 36, `§ 5111` | `https://legislature.maine.gov/statutes/36/title36sec5111.html` | `200 OK` (statutes only) | Lacks CPI-adjusted TY2026 dollar tables |

## Partial TY2026 Figures Noted (Unfetchable via `fetch-sources`)

- **Rate schedule & 2% High-Earner Surcharge (`ind_tax_rate_sched_2026_rev.pdf`, Rev. May 20, 2026):** Single/MFS `$0–$27,400` (`5.80%`), `$27,400–$64,850` (`6.75%`), `$64,850–$1,000,000` (`7.15%` Single) / `$750,000` (MFS), plus `2.00%` surcharge above; HoH `$0–$41,100 / $97,300 / $1,500,000`; MFJ/QSS `$0–$54,850 / $129,750 / $1,500,000`.
- **Standard deduction & personal exemption:** Single/MFS `$15,700`, HoH `$23,550`, MFJ/QSS `$31,400` (+ aged/blind `$2,050`/`$1,650`); personal exemption `$5,300`.

## Exact Missing / Blocked Items Required for Full TY2026 Spec

1. `research/sources/me-2026.toml` cannot pass `cargo xtask fetch-sources` while `www.maine.gov` returns `HTTP 403 Forbidden` to `taxreturn4all/*`.
2. Final `2026 Dependent Exemption Tax Credit` amount/phaseout (`36 M.R.S. §§ 5219-SS, 5403(9)-(10)`).
3. Final `2026 Form 1040ME`, `Form 1040ME Instructions`, `Schedule 1A`, `Schedule 1S`, `Schedule 2`, `Schedule A`, and printed `2026 Tax Table`.

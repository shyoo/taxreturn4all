# Maryland (MD) TY2026 Individual Income Tax — DEFERRED

- **Status:** DEFERRED
- **Date Checked:** 2026-12-28
- **Reason:** Maryland Comptroller has not yet published TY2026 `Form 502`, `Resident Tax Booklet`, or the full 24-county TY2026 Local Tax Rate Chart (TY2026 Pension Exclusion max `$40,600`, Allegany `3.20%`, Kent `3.30%`, and `forms/2026/{mw507,pv}.pdf` are live).

## Official URLs Checked (2026-12-28, `User-Agent: taxreturn4all/0.1`)

| Resource | URL | HTTP | Publication State |
| --- | --- | --- | --- |
| Comptroller Individual Forms Portal | `https://services.marylandcomptroller.gov/taxes/en/individual-income-tax-forms-and-instructions?id=kb_article_view&sysparm_article=KB0010191` | `200` | ServiceNow JS SPA shell (API routes return empty/`405`) |
| 2025 Form 502 & 2026 `mw507.pdf` / `pv.pdf` | `https://www.marylandcomptroller.gov/content/dam/mdcomp/tax/forms/{2025/502,2026/mw507,2026/pv}.pdf` | `200` | Direct DAM PDFs work for published files |
| 2026 `502.pdf`, `resident-booklet.pdf`, `local-tax-rates-2026.pdf` | `https://www.marylandcomptroller.gov/content/dam/mdcomp/tax/...` | `404` | Unpublished |

## Exact Missing Items Required to Unblock

1. TY2026 `Form 502` and `Resident Tax Booklet` (`<$100k` Tax Table; `$40,600` Pension Exclusion max confirmed).
2. Full 24-county TY2026 Local Income Tax Rate Chart (Allegany `3.20%` & Kent `3.30%` confirmed) and 2026 HHS Poverty Guidelines for Poverty Level Credit.

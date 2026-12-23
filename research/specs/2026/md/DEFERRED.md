# Maryland (MD) TY2026 Individual Income Tax — DEFERRED

- **Status:** DEFERRED
- **Date Checked:** 2026-12-02
- **Reason:** Maryland Comptroller has not yet published TY2026 `Form 502`, `Resident Tax Booklet`, the TY2026 Local Tax Rate Chart, or TY2026 Pension Exclusion maximum.

## Official URLs Checked (2026-12-02, `User-Agent: taxreturn4all/0.1`)

| Resource | URL | HTTP | Publication State |
| --- | --- | --- | --- |
| Comptroller Individual Forms Portal | `https://services.marylandcomptroller.gov/taxes/en/individual-income-tax-forms-and-instructions?id=kb_article_view&sysparm_article=KB0010191` | `200` | ServiceNow JS SPA shell (API routes return empty/`405`) |
| 2025 Form 502 & 2026 MW507 | `https://www.marylandcomptroller.gov/content/dam/mdcomp/tax/forms/{2025/502,2026/mw507}.pdf` | `200` | Direct DAM PDFs work for published files |
| 2026 `502.pdf`, `resident-booklet.pdf`, `local-tax-rates-2026.pdf` | `https://www.marylandcomptroller.gov/content/dam/mdcomp/tax/...` | `404` | Unpublished |

## Exact Missing Items Required to Unblock

1. TY2026 `Form 502` and `Resident Tax Booklet` (`<$100k` Tax Table & TY2026 Pension Exclusion maximum).
2. TY2026 Local Income Tax Rate Chart (capturing scheduled county changes) and 2026 HHS Poverty Guidelines for Poverty Level Credit.

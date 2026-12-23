# Oregon (OR) TY2026 Individual Income Tax — DEFERRED

- **Status:** DEFERRED
- **Date Checked:** 2026-12-02
- **Reason:** The Oregon Department of Revenue (OR-DOR) has not yet published the final TY2026 `Form OR-40`, `Form OR-40 Instructions`, `Publication OR-17`, or `Schedule OR-ASC`. Available 2026 documents (`Publication OR-ESTIMATE` Rev. `10-07-25` and `Withholding Tax Formulas` Rev. `12-31-25`) omit key individual return parameters and show that preliminary estimates were subsequently superseded.

## Official URLs Checked (2026-12-02, `User-Agent: taxreturn4all/0.1`)

| Resource | URL | Status Observed |
| --- | --- | --- |
| OR-DOR Forms Index | `https://www.oregon.gov/dor/forms/Pages/default.aspx` | `200 OK` |
| 2026 `Form OR-40`, `OR-40 Instructions`, `Pub OR-17`, `Schedule OR-ASC` | `https://www.oregon.gov/dor/forms/FormsPubs/*_2026.pdf` | `404 Not Found` |
| 2026 `Publication OR-ESTIMATE` (Rev. `10-07-25`) | `https://www.oregon.gov/dor/forms/FormsPubs/publication-or-estimate_101-026_2026.pdf` | `200 OK` (preliminary estimates superseded by Dec. 31, 2025 withholding formulas) |
| 2026 `Withholding Tax Formulas` (Rev. `12-31-25`) | `https://www.oregon.gov/dor/forms/FormsPubs/withholding-tax-formulas_206-436_2026.pdf` | `200 OK` (payroll withholding only; omits HoH, dependent std ded, Kids Credit) |
| OR-DOR Oregon Surplus Kicker Page | `https://www.oregon.gov/dor/programs/individuals/pages/kicker.aspx` | `200 OK` (`$0` kicker in even-numbered TY2026) |

## Exact Missing Items Required for Full TY2026 Spec

1. **Final 2026 HoH & Additional Aged/Blind Standard Deductions** (`OR-ESTIMATE` HoH estimate is stale).
2. **Final 2026 Dependent Standard Deduction (`ORS 316.695`)** (`dependent_min` / `dependent_earned_add`).
3. **Final 2026 `Oregon Kids Credit` (`ORS 315.273`)** CPI-adjusted amount & phaseout thresholds.
4. **Final 2026 `< $50,000` Tax Table / `$50,000+` Tax Charts & `Form OR-40` / `Pub OR-17` OBBBA (`P.L. 119-21`) conformity instructions.**

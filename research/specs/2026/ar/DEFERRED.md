# Arkansas (AR) TY2026 Individual Income Tax — DEFERRED

- **Status:** DEFERRED
- **Date Checked:** 2026-12-28
- **Reason:** Arkansas DFA has not yet published TY2026 annual individual return forms (`Form AR1000F`, `Instructions`), `2026_TaxBrackets.pdf`, or `2026_TaxTables.pdf` (needed for the Low Income Tax Tables zero-tax cutoffs and full Regular Tax Table recapture steps).

## Official URLs Checked (2026-12-28, `User-Agent: taxreturn4all/0.1`)

| Resource | URL | HTTP | Publication State |
| --- | --- | --- | --- |
| AR-DFA Individual Forms Portal | `https://www.dfa.arkansas.gov/office/taxes/income-tax-administration/individual-income-tax/forms/` | `200` | Accessible; individual return forms stop at 2025 (2027 employer withholding tables & TY2026 W-2/1099 e-file specs uploaded 2026-12-28) |
| AR-DFA 2026 Final Form AR1000ES | `https://www.dfa.arkansas.gov/wp-content/uploads/2026_Final_AR1000ES_2.pdf` | `200` | Published (`rev. 5/6/2026`) |
| 2026 AR1000F / Instructions / TaxTables / TaxBrackets / WhatsNew | `https://www.dfa.arkansas.gov/wp-content/uploads/2026_{AR1000F_*,TaxTables,TaxBrackets}.pdf` | `404` | Unpublished |

## Partial TY2026 Figures Observed (`2026_Final_AR1000ES_2.pdf`)

- Standard deduction: `$2,470` per taxpayer (`$4,940` MFJ); personal tax credit `$29` per credit (`$58` MFJ/HoH/QSS).
- Enacted rate reduction: top marginal rate `3.7%` (`0%` `<$5,599`; `2.0%` `$5,600–$11,199.99`; `3.0%` `$11,200–$15,999.99`; `3.4%` `$16,000–$26,399.99`; `3.7%` `$26,400–$94,700.99`, plus `$94,701–$97,600.99` recapture).

## Exact Missing Items Required to Unblock

1. `2026_TaxTables.pdf` (Low Income Tax Tables `zero_max` thresholds by filing status & dependents, plus full Regular Tax Table recapture schedule).
2. `2026_AR1000F` and `2026_AR1000F_and_AR1000NR_Instructions` (filing thresholds, line formulas, and P.L. 119-21 conformity updates).

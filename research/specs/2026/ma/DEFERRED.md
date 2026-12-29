# Massachusetts (MA) TY2026 Individual Income Tax — DEFERRED

- **Status:** DEFERRED
- **Date Checked:** 2026-12-28
- **Reason:** Official Massachusetts DOR endpoints (`www.mass.gov`) reject `taxreturn4all/*` with `HTTP 403 Forbidden`, preventing reproducible `cargo xtask fetch-sources` verification, and only early-release `DRAFT 2026` forms (`CAUTION: DRAFT – DO NOT FILE`) are posted (`4%` Surtax threshold announced at `$1,107,750`).

## Official URLs Checked (2026-12-28, `User-Agent: taxreturn4all/0.1` and `taxreturn4all/0.1.0`)

| Resource | URL | HTTP | Publication State |
| --- | --- | --- | --- |
| MA DOR Forms & Instructions | `https://www.mass.gov/lists/dor-personal-income-tax-forms-and-instructions` | `403` | Blocked (`WAF`) |
| 2026 Form 1 / Instructions / Tax Rates | `https://www.mass.gov/doc/2026-form-1-*/download` | `403` | Blocked (`WAF`) |
| M.G.L. c. 62 § 4 | `https://malegislature.gov/Laws/GeneralLaws/PartI/TitleIX/Chapter62/Section4` | `200` | Statutory base rates only; lacks CPI-indexed thresholds |

## Exact Missing / Blocked Items Required to Unblock

1. Fetchable (`HTTP 200` via `cargo xtask fetch-sources`) official MA DOR primary sources for `research/sources/ma-2026.toml`.
2. Final TY2026 CPI-indexed 4% Surtax threshold (`$1,083,150` in TY2025), Senior Circuit Breaker thresholds, `<$24k` Tax Table, and 2026 `Form 1` / `Instructions`.

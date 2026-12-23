# Oklahoma Full-Year Resident Individual Income Tax (Form 511) — Tax Year 2026

**Status**: verified (independent review, 2026-11-26)

| Field | Value |
|---|---|
| Jurisdiction | `ok` (State of Oklahoma) |
| Form | Oklahoma Form 511 (`ok.f511`), Schedules 511-A..511-F (`ok.sch511*`), Form 538-S (`ok.f538s`), Form 511-EIC (`ok.f511eic`) |
| Tax year | 2026 |
| Author | Wave 3A Sources & Specs Author, 2026-11-26 |
| Verifier | Independent Wave 3A Specs Verifier, 2026-11-26 |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `ok-leg.hb2764.2025` | Enrolled House Bill No. 2764 (`68 O.S. § 2355(D)`) | Enacts TY2026+ **4-bracket** schedule (`0% / 2.5% / 3.5% / 4.5%`) and consolidates prior 6-bracket schedule (`0.25%–4.75%`) |
| 2026 Primary | `ok-otc.whtables.2026` | 2026 Oklahoma Income Tax Withholding Tables (Packet OW-2, Rev. 11-2025) | Independently corroborates TY2026 `0%/2.5%/3.5%/4.5%` brackets, exact cumulative base taxes (`$28.75/$109.25` Single; `$57.50/$218.50` Married), `$6,350/$12,700` standard deduction, and `$1,000` allowance |
| 2026 Primary | `ok-otc.ow8es.2026` | 2026 Form OW-8-ES — Individual Estimated Tax Worksheet (Rev. 6-2025) | Confirms `$1,000` per exemption and estimated tax safe-harbor rules (`$500` threshold) |
| Baseline Structural Reference | `ok-otc.f511-pkt.2025`, `ok-otc.f511-eic.2025`, `ok-otc.f538-s.2025`, `ok-otc.f511nr-pkt.2025` | 2025 Form 511 Packet, Form 511-EIC, Form 538-S, and Form 511-NR Packet | Baseline Form 511 / Schedule 511-A..F line numbers, standard deduction (`$6,350/$12,700/$9,350`), `$17,000` Schedule 511-D cap, `$10,000` retirement cap, Form 538-S `$40` credit, and Form 511-EIC `5%` 2020-rule EIC pending `2026 511-Pkt` release |

## Scope

Covers **Tier 1** calculation of Oklahoma **Form 511** for **full-year Oklahoma residents** for **tax year 2026**, implementing the statutory rate/bracket restructure of **HB 2764 (`68 O.S. § 2355(D)`)**.

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh`, `qss` (`single`/`mfs` share the lower bracket schedule; `mfj`/`hoh`/`qss` share the doubled bracket schedule).
  - Federal AGI starting point (`ok.f511.l1 = us.f1040.l11b`, fallback `us.f1040.l11a`).
  - Schedule 511-B additions (`l1` non-OK municipal interest) and Schedule 511-A subtractions: U.S. government obligations (`l1`), Social Security (`l2`, `100%`), CSRS in lieu of SS (`l3`, `100%`), military retirement (`l4`, `100%`), OK govt / CSRS retirement (`l5`, up to `$10,000`/person), other retirement exclusion (`l6`, up to `$10,000 - l5`/person), railroad retirement (`l7`, `100%`), and taxable state income tax refund (`l13`).
  - Oklahoma Standard Deduction (`$6,350` Single/MFS, `$12,700` MFJ/QSS, `$9,350` HOH — non-indexed, `68 O.S. § 2358`, confirmed by `ok-otc.whtables.2026`) when claiming the federal standard deduction, OR Schedule 511-D itemized deductions (`us.scha.l17 - salt_tax` with `$17,000` cap on non-medical/non-charitable deductions) when itemizing federally.
  - Exemptions (`ok.f511.l11`): **`$1,000`** per regular, special (age `65+` by `2026-12-31`, i.e., `dob <= 1962-01-01`, with Federal AGI ex-Roth cap `<= $15k/$25k/$12.5k/$19k`), blind, and dependent exemption (`ok-otc.ow8es.2026`).
  - **TY2026 4-Bracket Schedule (`ok.f511.l14`, `68 O.S. § 2355(D)`):**
    - `single` / `mfs`: **`0%`** `$0–$3,750`, **`2.5%`** `$3,750–$4,900`, **`3.5%`** `$4,900–$7,200`, **`4.5%`** over `$7,200`.
    - `mfj` / `hoh` / `qss`: **`0%`** `$0–$7,500`, **`2.5%`** `$7,500–$9,800`, **`3.5%`** `$9,800–$14,400`, **`4.5%`** over `$14,400`.
    - Below `$100,000`: evaluated at `$50`-band midpoint (`floor(l13/50)*50 + 25`) and rounded (`ROUND_HALF_UP`), matching `ok-otc.f511-pkt.2025` Tax Table convention; at/above `$100,000`: `round_dollars($4,285.25 + 4.5% * (l13 - $100,000))` Single/MFS or `round_dollars($4,070.50 + 4.5% * (l13 - $100,000))` MFJ/HOH/QSS (note: verify whether `2026 511-Pkt` rounds `$100,000` worksheet base to `$4,285` / `$4,071` upon packet release).
  - Schedule 511-F Child Care / Child Tax Credit (`max(20% fed child care, 5% fed CTC+ACTC)` if FAGI `<= $100,000`, prorated by `OK AGI / Fed AGI`).
  - Form 538-S Sales Tax Relief Credit (`$40`/exemption if `household_gross_income <= $20,000`, or `<= $50,000` with dependent/age 65+/physical disability; refundable).
  - Form 511-EIC (`5%` refundable EIC computed under TY2020 federal EIC rules via `ok.eic.2020_fed_eic`).
  - Consumer use tax (`ok.f511.l19`), OK withholding (`l21`), and estimated payments (`l22`).
- **OBBBA (P.L. 119-21) Conformity & Non-Conformity:**
  - Form 511 starts from **Federal AGI** (`us.f1040.l11a/b`). Federal Schedule 1-A deductions (`§§ 224` tips, `225` overtime, `163(h)(4)` car loan interest on `us.sch1a.l30`, `151(d)(5)` senior deduction) and `§ 170(p)` non-itemizer charity are below-AGI deductions (not on Schedule A) and do **not** reduce Oklahoma taxable income (monitor `2026 511-Pkt` release for any 2026 Oklahoma conformity/decoupling updates).
- **Out of scope / guarded (`Unsupported`):**
  - Nonresidents and part-year residents (`ok.residency != "full_year_resident"` -> `Form 511-NR`).
  - `ok.other_state_credit_claimed`, `ok.out_of_state_income > $0`, `ok.eic_2020_computation` when missing `ok.eic.2020_fed_eic`, Form 538-S disability without docs, and `ok.unsupported.*`.

## Inputs

| Fact / Line ID | Type | Meaning / Allowed Values | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `ok-leg.hb2764.2025` |
| `ok.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `ok-otc.f511nr-pkt.2025` |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates (`dob <= 1962-01-01` for age 65+ special exemption in TY2026) | `ok-otc.f511-pkt.2025` p. 9 |
| `us.f1040.l11b` / `l11a` | Money | Federal Adjusted Gross Income (`l11b` preferred, fallback `l11a`) | `ok-otc.f511-pkt.2025` Line 1 |
| `us.f1040.itemizes`, `us.scha.l17`, `us.scha.l5a` | Bool / Money | Selects OK standard deduction (`!itemizes`) vs Schedule 511-D (`itemizes`) | `ok-otc.f511-pkt.2025` pp. 10, 25 |
| `ok.household_gross_income`, `ok.eic.2020_fed_eic` | Money | Form 538-S household income and TY2020-rule federal EIC input | `ok-otc.f538-s.2025`; `ok-otc.f511-eic.2025` |
| `ok.estimated_payments`, `ok.unsupported.*` | Money / Any | Estimated payments and explicit `Unsupported` scope gates | `ok-otc.ow8es.2026` |

## TY2026 vs TY2025 Changes

| Parameter / Rule | TY2025 | TY2026 | Source |
|---|---|---|---|
| Tax Brackets (`single`/`mfs`) | 6 brackets (`0.25%..4.75%` from `$0` to `>$7,200`) | **4 brackets:** `0%` (`$0–$3,750`), `2.5%` (`$3,750–$4,900`), `3.5%` (`$4,900–$7,200`), `4.5%` (`>$7,200`) | `ok-leg.hb2764.2025` (`68 O.S. § 2355(D)`); `ok-otc.whtables.2026` |
| Tax Brackets (`mfj`/`hoh`/`qss`) | 6 brackets (`0.25%..4.75%` from `$0` to `>$14,400`) | **4 brackets:** `0%` (`$0–$7,500`), `2.5%` (`$7,500–$9,800`), `3.5%` (`$9,800–$14,400`), `4.5%` (`>$14,400`) | `ok-leg.hb2764.2025`; `ok-otc.whtables.2026` |
| Standard Deduction & Exemptions | `$6,350/$12,700/$9,350`; `$1,000`/exemption | Unchanged (`$6,350/$12,700/$9,350`; `$1,000`) | `ok-otc.whtables.2026`; `ok-otc.ow8es.2026` |
| Age 65+ DOB cutoff | `dob <= 1961-01-01` | `dob <= 1962-01-01` (+1 year) | `ok-otc.f511-pkt.2025` p. 9 |

## Statutory Cliff Notes (`known_cliffs.toml`)

- **Form 538-S Sales Tax Relief (`ok.f538s`):** `$40` per exemption drops abruptly to `$0` when `household_gross_income` exceeds `$20,000` (base) or `$50,000` (elevated).
- **Schedule 511-F Child Care / CTC (`ok.sch511f`):** Drops to `$0` when Federal AGI exceeds `$100,000`.
- **Special age 65+ exemption (`ok.f511.l11`):** `$1,000` per qualifying senior drops to `$0` when Federal AGI ex-Roth exceeds `$15,000 / $25,000 / $12,500 / $19,000`.

## Worked Examples (Verified in Python `Decimal`, `ROUND_HALF_UP`)

| Scenario | Inputs | Computed Outputs |
|---|---|---|
| Single Resident (`ok-single-w2`) | `single`, FAGI `$55,000`, OK WH `$2,000` | OK AGI `$55,000`, Std Ded `$6,350`, Exemptions `$1,000`, `l13 = $47,650`, midpoint `$47,675`, `l14 = $1,931` (`$109.25 + 4.5% × $40,475 = $1,930.625`), `refund = $69` |
| MFJ Senior + 2 Deps + Retirement (`ok-mfj-senior`) | `mfj`, TP `dob = 1961-12-31`, FAGI `$45,000` (`$15,000` SS + `$18,000` 1099-R + `$12,000` wages), 2 deps (`4` exemptions) | `Sch 511-A = $15,000 + $10,000 = $25,000`, OK AGI `$20,000`, Std Ded `$12,700`, Exemp `$4,000`, `l13 = $3,300`, `l14 = $0` (`<= $7,500` `0%` tier), `Form 538-S = $160` (`4 × $40`) |
| High-Income MFJ (`ok-mfj-over-100k`) | `mfj`, FAGI `$150,000`, 2 exemptions | OK AGI `$150,000`, Std Ded `$12,700`, Exemp `$2,000`, `l13 = $135,300`, `l14 = $5,659` (`$218.50 + 4.5% × $120,900`) |
| Nonresident Boundary (`ok-nonresident`) | `ok.residency = "nonresident"` | Emits `Diagnostic::unsupported` (`ok.nonresident`) |

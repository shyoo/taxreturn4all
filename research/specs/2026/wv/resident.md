# West Virginia Full-Year Resident Personal Income Tax (Form IT-140) — Tax Year 2026

**Status**: verified (independent review, 2026-11-26)

| Field | Value |
|---|---|
| Jurisdiction | `wv` (State of West Virginia) |
| Form | West Virginia Form IT-140 (`wv.f_it140`), Schedule M (`wv.sch_m`), Schedule FTC-1 (`wv.ftc1`) |
| Tax year | 2026 |
| Author | Wave 3A Sources & Specs Author, 2026-11-26 |
| Verifier | Independent Wave 3A Specs Verifier, 2026-11-26 |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `wv-tax.sb392-rate-cut.2026` | WV Tax Division — 2026 Income Tax Rate Cut (SB 392, `W. Va. Code § 11-21-4j`) | Enacts `5%` across-the-board rate reduction retroactive to Jan. 1, 2026: Rate Schedule I (`2.11% / 2.81% / 3.16% / 4.22% / 4.58%`) and Rate Schedule II (`mfs`, halved thresholds) |
| 2026 Primary | `wv-tax.ss-mod.2026` | WV Tax Division — Social Security Modification (`W. Va. Code § 11-21-12(c)(8)-(9)`) | Confirms **100%** Social Security decreasing modification beginning TY2026 for all FAGI levels (eliminating TY2025 `65%` phaseout above `$50k/$100k`) and interaction with `$8,000` senior modification |
| 2026 Primary | `wv-tax.it100_2a.2026`, `wv-tax.it100_2b.2026` | 2026 Percentage & Table Withholding Schedules (`IT-100.2.A` / `IT-100.2.B`) | Corroborates TY2026 `2.11%–4.58%` rates and `$2,000` personal exemption |
| 2026 Primary | `wv-tax.tsd411.2026` | WV Publication TSD-411 (Rev. July 2026) — Senior Citizen Tax Credit | Publishes official 2026 `150%` HHS Poverty Guidelines (`$23,940` / `$32,460` / `$40,980` / `+$8,520`), establishing 2026 `100%` FPL base `= $15,960 + (n - 1) × $5,680` for Schedule FTC-1 |
| 2026 Primary | `wv-tax.tsd413.2026`, `wv-tax.tsd418.2026`, `wv-tax.it140esi.2026` | Active WV Tax Tips & Estimated Instructions (`TSD-413`, `TSD-418`, `IT-140ESI`) | Confirms `$2,000` exemptions, `$8,000` senior modification, MFS Schedule II mandate, mailing addresses, and FTC credit mechanics |
| Baseline Structural Reference | `wv-tax.i_it140.2025`, `wv-tax.sch_m.2025`, `wv-tax.ftc1.2025`, `wv-tax.tax_rate_schedules.2025`, `wv-tax.sch_a.2025`, `wv-tax.sch_e.2025`, `wv-tax.heptc1.2025` | 2025 Form IT-140 Booklet, Schedule M, FTC-1, and Rate Schedules | Baseline IT-140 / Schedule M / FTC-1 line layout pending `2026 Form IT-140` PDF release |

## Scope

Covers **Tier 1** calculation of West Virginia **Form IT-140** (`StateTaxRegime::Progressive`) for **full-year West Virginia residents** for **tax year 2026**, reflecting **SB 392** (`5%` rate cut) and the full **100% Social Security exemption**.

- **In scope (Tier 1):**
  - Filing statuses: `single`, `hoh`, `mfj`, `qss` (Rate Schedule I); `mfs` (Rate Schedule II, thresholds halved).
  - Federal AGI starting point (`wv.f_it140.l1 = us.f1040.l11b`, fallback `us.f1040.l11a`).
  - Schedule M (`wv.sch_m`) additions (`l52` non-WV municipal bond interest) and subtractions: `l29` U.S./WV government obligations interest, `l30` federal law enforcement/firefighter pensions (100%), `l31` WV police/deputy/fire pensions (100%), `l32` military retirement (100%), `l33` WV TRS/PERS & federal CSRS/FERS (`$2,000` per spouse), **`l34` 100% of federally taxable Social Security (`W. Va. Code § 11-21-12(c)(8)`, ALL FAGI levels in TY2026)**, `l38` state/local tax refunds, `l40` railroad retirement (`100%`), `l47` Age `65+` (`dob <= 1961-12-31`) / permanent disability up to `$8,000` per eligible spouse reduced dollar-for-dollar by `l29–l34` modifications, and `l48` surviving spouse `$8,000` deduction.
  - Low-income earned income exclusion (`wv.f_it140.l5`): `min(FAGI, earned_income, $10,000/$5,000 MFS)` when `FAGI <= $10,000` (`$5,000` MFS).
  - Personal Exemptions (`wv.f_it140.l6`): **`$2,000`** per exemption (or **`$500`** if zero exemptions / claimed as dependent). West Virginia has no standard deduction or itemized deductions (`wv-tax.tsd413.2026`).
  - **TY2026 SB 392 Progressive Brackets (`wv.f_it140.l8`, `W. Va. Code § 11-21-4j`):**
    - Schedule I (`single`, `mfj`, `hoh`, `qss`): **`2.11%`** `<= $10,000`; `$211.00 + 2.81%` `$10,000–$25,000`; `$632.50 + 3.16%` `$25,000–$40,000`; `$1,106.50 + 4.22%` `$40,000–$60,000`; `$1,950.50 + 4.58%` `>$60,000`.
    - Schedule II (`mfs`): **`2.11%`** `<= $5,000`; `$105.50 + 2.81%` `$5,000–$12,500`; `$316.25 + 3.16%` `$12,500–$20,000`; `$553.25 + 4.22%` `$20,000–$30,000`; `$975.25 + 4.58%` `>$30,000`.
    - Rounded to nearest whole dollar (`ROUND_HALF_UP`).
  - **TY2026 Family Tax Credit (`wv.ftc1.l8`, `W. Va. Code § 11-21-22`):** Uses 2026 HHS Poverty Guidelines (`wv-tax.tsd411.2026` confirms `150%` FPL = `$23,940` / `$32,460` / `$40,980` / `+$8,520`, so `100%` FPL base `= $15,960 + (min(8, family_size) - 1) × $5,680` for Table 1 with `$300` bands; Table 2 MFS `= $7,980 + (min(8, family_size) - 1) × $2,840` with `$150` bands). Nonrefundable; zero if `us.f6251.l11 > $0` or `family_size == 0`.
  - WV withholding (`l15`), estimated/extension payments (`l16`).
- **OBBBA (P.L. 119-21) Conformity Note:**
  - Form IT-140 Line 1 starts from **Federal AGI** (`us.f1040.l11a/b`). Federal Schedule 1-A deductions (`§§ 224, 225, 163(h), 151(d)(5)`) and `§ 170(p)` non-itemizer charity are below-AGI deductions and do not reduce WV taxable income (verified against `tax.wv.gov` active guidance; monitor 2026 `Form IT-140` release for any SB 400 IRC conformity nuances).
- **Out of scope / guarded (`Unsupported`):**
  - Nonresidents and part-year residents (`wv.residency != "full_year_resident"` -> `Schedule A`).
  - Credit for taxes paid to another state (`Schedule E`), Senior Citizen Tax Credit (`wv.sctc_claimed`), Homestead Excess Property Tax Credit (`wv.heptc_claimed`), WV use tax (`wv.use_tax_applicable`), other recap credits (`wv.other_recap_credits_claimed`), and `wv.unsupported.*`.

## Inputs

| Fact / Line ID | Type | Meaning / Allowed Values | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `wv-tax.sb392-rate-cut.2026` |
| `wv.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `wv-tax.sch_a.2025` |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates (`dob <= 1961-12-31` for TY2026 `$8,000` age 65+ modification) | `wv-tax.tsd413.2026` |
| `us.f1040.l11b` / `l11a`, `us.f1040.l6b`, `us.f6251.l11` | Money | Federal AGI, taxable SS (`100%` exempt on Line 34), and federal AMT (`>0` bars FTC-1) | `wv-tax.ss-mod.2026`; `wv-tax.ftc1.2025` |
| `wv.dependents.count`, `wv.surviving_spouse_exemption` | Int / Bool | Additional exemptions (`$2,000` each) and family size for Schedule FTC-1 | `wv-tax.tsd413.2026`; `wv-tax.tsd411.2026` |
| `wv.estimated_payments`, `wv.unsupported.*` | Money / Any | Estimated payments and explicit `Unsupported` gates | `wv-tax.it140esi.2026` |

## TY2026 vs TY2025 Changes

| Parameter / Rule | TY2025 | TY2026 | Source |
|---|---|---|---|
| Rate Schedule I (`single`/`mfj`/`hoh`/`qss`) | `2.22% / 2.96% / 3.33% / 4.44% / 4.82%` | **`2.11% / 2.81% / 3.16% / 4.22% / 4.58%`** (`5%` SB 392 cut) | `wv-tax.sb392-rate-cut.2026`; `wv-tax.it100_2a.2026` |
| Rate Schedule II (`mfs`) cumulative bases | `$111.00 / $333.00 / $582.75 / $1,026.75` | **`$105.50 / $316.25 / $553.25 / $975.25`** | `wv-tax.sb392-rate-cut.2026` |
| Social Security Modification (`Sch M Line 34`) | `100%` `<= $50k/$100k` FAGI; `65%` above | **`100%` for ALL FAGI levels** (cliff eliminated) | `wv-tax.ss-mod.2026` (`W. Va. Code § 11-21-12(c)(8)`) |
| Age 65+ DOB cutoff (`Sch M Line 47`) | `dob <= 1960-12-31` | `dob <= 1961-12-31` (+1 year) | `wv-tax.tsd413.2026` |
| Schedule FTC-1 Poverty Base (`100%` FPL) | `$15,650 + (n - 1) × $5,500` (`$7,825 / $2,750` MFS) | **`$15,960 + (n - 1) × $5,680`** (`$7,980 / $2,840` MFS) | `wv-tax.tsd411.2026` (`150%` = `$23,940/$32,460/$40,980/+$8,520`) |

## Statutory Cliff Notes (`known_cliffs.toml`)

- **REMOVED TY2026 Cliff — WV Social Security FAGI threshold:** Beginning TY2026, `W. Va. Code § 11-21-12(c)(8)` grants **100%** SS exclusion at all FAGI levels (`wv-tax.ss-mod.2026`), eliminating the TY2025 `$50,000 / $100,000` (`100% -> 65%`) cliff (`formal/z3/known_cliffs.toml` contains no WV entry because TY2026 WV brackets are continuous and the SS FAGI cliff is eliminated).
- **Retained TY2026 Cliff — Low-Income Earned Income Exclusion (`wv.f_it140.l5`):** Drops from `min(FAGI, earned_income, $10,000)` to `$0` above `$10,000` FAGI (`$5,000` MFS).

## Worked Examples (Verified in Python `Decimal`, `ROUND_HALF_UP`)

| Scenario | Inputs | Computed Outputs |
|---|---|---|
| Single Resident (`wv-single-w2`) | `single`, FAGI `$52,000`, 1 exemption (`$2,000`), WV WH `$1,600` | Taxable `$50,000`, `l8 = $1,529` (`$1,106.50 + 4.22% × $10,000 = $1,528.50`), `refund = $71` |
| MFS Resident (`wv-mfs-w2`) | `mfs`, FAGI `$27,000`, 1 exemption (`$2,000`) | Taxable `$25,000`, Schedule II `l8 = $764` (`$553.25 + 4.22% × $5,000 = $764.25`) |
| MFJ High-FAGI Senior (`wv-mfj-senior-100pct-ss`) | `mfj`, TP & SP `dob = 1961-05-01`, FAGI `$130,000` (`$30,000` TP SS + `$90,000` TP pension/int + `$10,000` SP pension/int; SP `$0` SS) | `l34 = $30,000` (`100%` SS even at `$130k` FAGI), TP `l47 = $0`, SP `l47 = $8,000`, `Sch M = $38,000`, WV AGI `$92,000`, Exemptions `$4,000`, Taxable `$88,000`, `l8 = $3,233` (`$1,950.50 + 4.58% × $28,000 = $3,232.90`) |
| MFJ Family Tax Credit (`wv-mfj-ftc1-2026`) | `mfj`, FAGI `$28,000` (W-2 wages), 1 dependent (`family_size = 3`), `$0` AMT | `2026` 100% FPL `= $27,320`, excess `$680` -> band 3 (`70%`), Exemptions `$6,000`, Taxable `$22,000`, `l8 = $548` (`$211.00 + 2.81% × $12,000 = $548.20`), `FTC-1 l8 = $384` (`round($548 × 70%)`), `l10 = $164` |

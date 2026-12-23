# Louisiana Full-Year Resident Individual Income Tax (Form IT-540) — Tax Year 2026

**Status**: verified (independent review, 2026-11-26)

| Field | Value |
|---|---|
| Jurisdiction | `la` (State of Louisiana) |
| Form | Louisiana Form IT-540 (`la.it540`) and Schedule E (`la.sche`) |
| Tax year | 2026 |
| Author | Wave 3A Sources & Specs Author, 2026-11-26 |
| Verifier | Independent Wave 3A Specs Verifier, 2026-11-26 |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `la-ldor.rib26-019.2026` | Revenue Information Bulletin No. 26-019 (Sept. 28, 2026) | Establishes official TY2026 `2.7%` CPI-U adjusted Standard Deduction (**`$12,838`** Single/MFS; **`$25,676`** MFJ/HOH/QSS) and Age 65+ Retirement Exemption (**`$12,324`** per person) |
| 2026 Primary | `la-ldor.it540esi.2026` | 2026 Form IT-540ESi — Estimated Tax Instructions | Confirms `3%` flat tax rate and 2026 estimated tax worksheet |
| 2026 Primary | `la-ldor.r1306.2026` | Form R-1306 (1/26) — Withholding Tables | Confirms `3%` rate (Jan. 2026 standard deduction figures superseded by RIB 26-019) |
| 2026 Primary | `la-leg.rs47-32.2026` | `La. R.S. 47:32(A)` | Statutory `3%` flat rate on individual taxable income |
| 2026 Primary | `la-leg.rs47-44-1.2026` | `La. R.S. 47:44.1(A)` | `$12,000` base age 65+ retirement exemption indexed annually by CPI-U starting Jan. 1, 2026 |
| 2026 Primary | `la-leg.rs47-297-8.2026` | `La. R.S. 47:297.8` | `5%` refundable Louisiana EIC through Dec. 31, 2030 |
| 2026 Federal Reference | `irs.rp-25-32.2025` | IRS Rev. Proc. 2025-32 (2026 inflation-adjusted items) | Provides TY2026 federal basic standard deduction (`$16,100` / `$24,150` / `$32,200`) for IT-540 Line 9C excess medical/dental calculation |
| Baseline Structural Reference | `la-ldor.it540.2025`, `la-ldor.it540i.2025`, `la-leg.act11-2024-3es.2024` | 2025 Form IT-540, Instructions, and Act 11 (2024 3ES) | Baseline IT-540/Schedule E line layout, repealed `$1,000` exemptions, `Lines 9A–9D` medical excess worksheet, and Schedule E exemption codes (`01E–07E`) pending `2026 IT-540` PDF release |

## Scope

Covers **Tier 1** calculation of Louisiana **Form IT-540** (`StateTaxRegime::FlatTax`, **`3%`**) for **full-year Louisiana residents** for **tax year 2026**.

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh`, `qss`.
  - Federal / Louisiana AGI (`la.it540.l7 = la.sche.l5` when Schedule E adjustments/exemptions apply, else `max(0, us.f1040.l11b)` with fallback `us.f1040.l11a`).
  - Schedule E (`la.sche`) starting point (`la.sche.l1` = `us.f1040.l11b`/`l11a`) and subtractions: `Code 01E` (U.S. government obligations interest), `Code 02E–05E` (100% exempt qualifying LA/federal public retirement), `Code 06E` (**`$12,324`** per qualifying taxpayer age 65+ on `2026-12-31`, `dob <= 1961-12-31`, per `RIB 26-019`), and `Code 07E` (100% taxable Social Security benefits).
  - TY2026 CPI-U Indexed Standard Deduction (`la.it540.l8`, `RIB 26-019`): **`$12,838`** (Single/MFS) or **`$25,676`** (MFJ/HOH/QSS).
  - Excess Federal Itemized Medical and Dental Expense Deduction (`la.it540.l9a`–`l9d`): `max(0, us.scha.l4 - fed_basic_std_ded)` when itemizing federally, where TY2026 `l9c` equals **`$16,100`** (Single/MFS), **`$24,150`** (HOH), or **`$32,200`** (MFJ/QSS) per `irs.rp-25-32.2025` & `la-ldor.it540i.2025` p. 2.
  - Repealed personal/dependent/age-65+/blind `$1,000` exemptions remain **`$0`** (`Act 11 of 2024 3ES`).
  - Flat **`3%`** income tax (`la.it540.l11 = round_dollars(l10 * 3%)`).
  - Refundable Louisiana EIC (`la.it540.l16 = round_dollars(us.f1040.l27a * 5%)`, `La. R.S. 47:297.8`).
  - LA withholding (`l27`), prior-year credit forward (`l28`), estimated payments (`l29`), and extension payment (`l30`).
- **OBBBA (P.L. 119-21) & Schedule 1-A Note:**
  - IT-540 Line 7 starts from **Federal AGI** (`us.f1040.l11a/b`). Federal Schedule 1-A deductions (`§§ 224, 225, 163(h), 151(d)(5)`) and `§ 170(p)` non-itemizer charitable deduction are subtracted *below* Federal AGI on Form 1040, so they do not automatically enter Louisiana taxable income unless separately enacted.
- **Out of scope / guarded (`Unsupported`):**
  - Nonresidents and part-year residents (`la.residency != "full_year_resident"` -> `la.residency` / `IT-540B`).
  - Credit for income tax paid to another state (`la.other_state_credit_claimed`), Louisiana Child Care / School Readiness credit (`la.child_care_claimed`, Lines 14–15), Schedule E Line 2A non-LA municipal bond interest when non-zero (`la.sche.other_state_muni_interest > $0`), Consumer Use Tax (`la.use_tax > $0`, Line 23A), EV/Hybrid Road Usage Fee (`la.ev_road_usage_fee > $0`, Line 23B), other Schedule E codes (`04E` disability, `08E` START 529, `12E`, etc.), Schedule C/F/I/J credits, and `la.unsupported.*`.

## Inputs

| Fact / Line ID | Type | Meaning / Allowed Values | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `la-ldor.rib26-019.2026` |
| `la.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `la-ldor.it540bi.2025` |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates for `Code 06E` (`dob <= 1961-12-31` -> age 65+ in TY2026) | `la-leg.rs47-44-1.2026`; `la-ldor.rib26-019.2026` |
| `us.f1040.l11b` / `l11a` | Money | Federal AGI (`l11b` preferred, fallback `l11a`) | `la-ldor.it540i.2025` Line 7 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`Code 07E`) | `la-ldor.it540i.2025` p. 6 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (basis for `5%` LA EIC) | `la-leg.rs47-297-8.2026` |
| `us.scha.l4` | Money | Federal Schedule A Line 4 medical/dental deduction (if itemizing) | `la-ldor.it540i.2025` Lines 9A–9D |
| `us.1099-int.*.box3`, `us.1099-r.*`, `us.ira.*.taxable` | Records | U.S. obs (`01E`) and retirement distributions (`06E`) | `la-ldor.it540i.2025` p. 6 |
| `la.sche.other_state_muni_interest`, `la.sche.exempt_public_retirement.{taxpayer,spouse}` | Money | Non-LA muni interest (`l2a`) and exempt public pensions (`02E–05E`) | `la-ldor.it540i.2025` pp. 5–6 |
| `la.estimated_payments`, `la.extension_payment`, `la.credit_forward_2025` | Money | Estimated, extension, and prior-year credit carryforward | `la-ldor.it540esi.2026`; `la-ldor.it540.2025` |
| `la.use_tax`, `la.ev_road_usage_fee`, `la.other_state_credit_claimed`, `la.child_care_claimed`, `la.unsupported.*` | Money / Bool | Use tax, EV fee, and explicit Tier 1 `Unsupported` scope gates | `la-ldor.it540i.2025` |

## Lines & Parameter Rules

All dollar amounts round to the nearest whole dollar (`ROUND_HALF_UP`).

| Line ID | Label | Formula / TY2026 Rule | Rounding | Citation |
|---|---|---|---|---|
| `la.sche.l1` / `l2a` / `l3` | Schedule E Income & Additions | `l1 = us.f1040.l11b` (fallback `l11a`); `l2a = round(other_state_muni_interest)` (`Unsupported` if `> $0`); `l3 = max(0, l1 + l2a)` | dollars | `la-ldor.it540i.2025` |
| `la.sche.code_01e` | U.S. Govt Interest | `100%` of U.S. Treasury/Savings bond interest (`us.1099-int.*.box3`) | dollars | `la-ldor.it540i.2025` p. 6 |
| `la.sche.code_06e` | Age 65+ Retirement Exemption | Per qualifying person (`dob <= 1961-12-31`): `min(max(0, taxable_pension_ira - codes_02e_05e), $12,324)` | dollars | `la-ldor.rib26-019.2026`; `la-leg.rs47-44-1.2026` |
| `la.sche.code_07e` | Social Security Benefits | `100%` of `us.f1040.l6b` | dollars | `la-ldor.it540i.2025` p. 6 |
| `la.it540.l7` | Louisiana Adjusted Gross Income | `la.sche.l5` (`max(0, l3 - total_exemptions_01e_to_07e)`) if Schedule E used, else `max(0, us.f1040.l11b / l11a)` | dollars | `la-ldor.it540.2025` Line 7 |
| `la.it540.l8` | Standard Deduction | **`$12,838`** (`single`/`mfs`) or **`$25,676`** (`mfj`/`hoh`/`qss`) | dollars | `la-ldor.rib26-019.2026` |
| `la.it540.l9a`..`l9d` | Excess Federal Medical Deduction | `l9b = us.scha.l4` (if itemizing); `l9c = $16,100` (`single`/`mfs`), `$24,150` (`hoh`), `$32,200` (`mfj`/`qss`); `l9d = max(0, l9b - l9c)` | dollars | `la-ldor.it540i.2025` p. 2; `irs.rp-25-32.2025` |
| `la.it540.l10` | Louisiana Taxable Income | `max(0, l7 - l8 - l9d)` | dollars | `la-ldor.it540.2025` Line 10 |
| `la.it540.l11` | Louisiana Income Tax (`3%`) | `round_dollars(l10 * 3%)` | dollars | `la-leg.rs47-32.2026`; `la-ldor.it540esi.2026` |
| `la.it540.l16` | Louisiana EIC (`5%` refundable) | `round_dollars(us.f1040.l27a * 5%)` (`l18 = l16`, `l19 = max(0, l13 - l18)`, `l20 = max(0, l18 - l13)`) | dollars | `la-leg.rs47-297-8.2026`; `la-ldor.it540.2025` Line 16 |
| `la.it540.l24`..`l39` | Total Tax, Payments & Refund/Due | `l24 = l22` (`l23a = l23b = $0` in Tier 1); `l27 = WH`, `l28 = cf25`, `l29 = est`, `l30 = ext`; `l31 = l25 + l27..l30`; `l38 = max(0, l31 - l24)`, `l39 = max(0, l24 - l31)` | dollars | `la-ldor.it540.2025` Lines 24–39 |

## TY2026 vs TY2025 Changes

| Parameter / Rule | TY2025 | TY2026 | Source |
|---|---|---|---|
| Standard Deduction (`single`/`mfs` vs `mfj`/`hoh`/`qss`) | `$12,500` / `$25,000` | **`$12,838` / `$25,676`** (`+2.7%` CPI-U) | `la-ldor.rib26-019.2026` |
| Age 65+ Retirement Exemption (`Code 06E`) | `$12,000` per person | **`$12,324`** per person (`+2.7%` CPI-U) | `la-ldor.rib26-019.2026`; `la-leg.rs47-44-1.2026` |
| Age 65+ DOB cutoff | `dob <= 1960-12-31` | `dob <= 1961-12-31` (+1 year) | `la-leg.rs47-44-1.2026` |
| Line 9C Federal Basic Standard Deduction | `$15,750 / $23,625 / $31,500` | **`$16,100 / $24,150 / $32,200`** | `irs.rp-25-32.2025` |
| Flat Tax Rate & LA EIC | `3%`; `5%` EIC | Unchanged (`3%`; `5%` EIC) | `la-leg.rs47-32.2026`; `la-leg.rs47-297-8.2026` |

## Worked Examples (Verified in Python `Decimal`, `ROUND_HALF_UP`)

| Scenario | Inputs | Computed Outputs |
|---|---|---|
| Single Resident (`la-single-w2`) | `single`, FAGI `$45,000`, LA WH `$1,000` | `l7 = $45,000`, `l8 = $12,838`, `l10 = $32,162`, `l11 = $965`, `refund = $35` |
| MFJ Senior + Medical (`la-mfj-senior-med`) | `mfj`, TP `dob = 1961-06-15`, FAGI `$75,000` (`$20,000` SS + `$15,000` IRA + `$40,000` wages/int), `us.scha.l4 = $35,000` (itemizing) | `06E = $12,324`, `07E = $20,000`, `l7 = $42,676`, `l9d = $35,000 - $32,200 = $2,800`, `l8 = $25,676`, `l10 = $14,200`, `l11 = $426` |
| HOH Refundable EIC (`la-hoh-eic`) | `hoh`, FAGI `$28,000`, `us.f1040.l27a = $3,500`, LA WH `$100` | `l7 = $28,000`, `l8 = $25,676`, `l10 = $2,324`, `l11 = $70`, `l16 = $175`, `refund = $205` |
| Nonresident Boundary (`la-nonresident`) | `la.residency = "nonresident"` | Emits `Diagnostic::unsupported` (`la.residency`) |

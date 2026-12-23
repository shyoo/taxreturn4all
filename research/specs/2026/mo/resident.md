# Missouri Full-Year Resident Individual Income Tax (Form MO-1040) — Tax Year 2026

**Status**: verified (independent review, 2026-11-26)

| Field | Value |
|---|---|
| Jurisdiction | `mo` (State of Missouri) |
| Form | Missouri Form MO-1040 (`mo.f1040`), Form MO-A (`mo.moa`), Form MO-WFTC (`mo.mowftc`) |
| Tax year | 2026 |
| Author | Wave 3A Sources & Specs Author, 2026-11-26 |
| Verifier | Independent Wave 3A Specs Verifier, 2026-11-26 |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `modor.mo1040es.2026` | 2026 Form MO-1040ES (Rev. 12-2025) | Official TY2026 Tax Rate Chart (`$0–$1,348` `0%` through `>$9,436` `$263 + 4.7%`), TY2026 standard deductions (`$16,100 / $24,150 / $32,200`), and `$1,400` HOH/QW exemption |
| 2026 Primary | `modor.whformula.2026` | 2026 Missouri Income Tax Withholding Formula | Corroborates TY2026 `$16,100 / $32,200` standard deductions and `$1,348`-stepped brackets up to `$9,436` |
| 2026 Primary | `modor.f4282.2026` | 2026 Missouri Employer's Tax Guide (Form 4282, Rev. 03-2026) | Corroborates TY2026 `$16,100 / $24,150 / $32,200` standard deductions |
| 2026 Primary | `modor.pension_faq.2026` | Missouri DOR — Individual Pension and Social Security FAQs | Establishes official TY2026 maximum Social Security benefit cap (**`$48,967`**) for Form MO-A Part 3 public pension exemption |
| 2026 Primary | `modor.leg_changes.2026` | Missouri DOR — 2026 Tax Legislative Changes | Documents HB 754 specie capital gains subtraction (`RSMo § 143.121`, eff. Jan. 1, 2026) and PTC updates; confirms no TY2026 rate or WFTC cap change |
| 2026 Primary | `moleg.rsmo143_177.2026` | `RSMo § 143.177` — Working Family Tax Credit Act | Statutory `20%` nonrefundable WFTC (2026 investment income cap pending Form MO-WFTC release) |
| 2026 Federal Reference | `irs.rp-25-32.2025`, `irs.dft.f2210.2026` | IRS Rev. Proc. 2025-32 & 2026 Draft Form 2210 | Federal age 65+/blind additional standard deduction (`$2,050` / `$1,650`) and dependent std ded (`$1,350` / `+$450`); `$184,500` OASDI wage base (`6.2% = $11,439`) |
| Baseline Structural Reference | `modor.f1040.2025`, `modor.i1040.2025`, `modor.moa.2025`, `moleg.rsmo143_011.2025`, `moleg.rsmo143_121.2025`, `moleg.rsmo143_124.2025`, `moleg.rsmo143_131.2025`, `moleg.rsmo143_171.2025` | 2025 MO-1040, Instructions, MO-A, and RSMo Ch. 143 | Baseline MO-1040 / MO-A line numbers and Married Filing Combined (`Y`/`S`) income split mechanics pending 2026 MO-1040 PDF release (`2026 Tax Chart_2026.pdf` and `MO-1040 Instructions_2026.pdf` return HTTP 403; `MO-1040_2026.pdf`, `MO-A_2026.pdf`, and `MO-WFTC_2026.pdf` return HTTP 404) |

## Scope

Covers **Tier 1** calculation of Missouri **Form MO-1040** (`StateTaxRegime::Progressive`) for **full-year Missouri residents** for **tax year 2026**. Note that while `2026 Tax Chart_2026.pdf` and `MO-1040 Instructions_2026.pdf` return HTTP 403 and `MO-WFTC_2026.pdf` returns HTTP 404, all core TY2026 Missouri brackets, standard deductions, exemptions, and public pension caps are published in accessible `200 OK` DOR sources (`MO-1040ES_2026.pdf`, `Withholding Formula_2026.pdf`, `pension.html`); unpublished 2026 items (`MO-WFTC` investment income cap when `> $0` and `MO-A Part 2` itemized deductions) are conservatively guarded `Unsupported`.

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj` (Married Filing Combined with `Y`/`S` income split & percentage proration `l7y`/`l7s`), `mfs`, `hoh`, `qss`.
  - Federal AGI starting point (`us.f1040.l11b`, fallback `us.f1040.l11a`), floored at `$0` (`12 CSR 10-2.710`).
  - Form MO-A Part 1 additions (`l1` non-MO municipal bond interest) and subtractions: U.S. government obligations (`l8`), state tax refund (`l9`), military retirement (`l10`), railroad retirement (`l11`), MOST 529 (`l12`, up to `$8,000` / `$16,000`), ABLE (`l15`, up to `$8,000` / `$16,000`), and **100% Capital Gains Subtraction (`l18`)** (`max(0, us.f1040.l7a)` per `RSMo § 143.121`).
  - Form MO-A Part 3 exemptions: **100% Social Security** (age `62+`, `dob <= 1964-12-31`, or SSDI; no MAGI cap), **Public Pension Exemption** (up to **`$48,967`** per spouse in TY2026 per `modor.pension_faq.2026`, reduced dollar-for-dollar by that spouse's Section C Social Security exemption), and **Private Pension Exemption** (`$6,000` per spouse phased out above `$25,000` Single/HOH/QSS, `$32,000` MFC, `$16,000` MFS MAGI per `RSMo § 143.124`).
  - Federal Income Tax Deduction (`l9–l13`, `RSMo § 143.171`): `35% / 25% / 15% / 5% / 0%` by Total Missouri AGI, capped at `$5,000` (individual) / `$10,000` (MFC).
  - Missouri Standard Deduction (`l14`, `modor.mo1040es.2026`, `RSMo § 143.131`, `irs.rp-25-32.2025`): **`$16,100`** (Single/MFS), **`$24,150`** (HOH), **`$32,200`** (MFJ/QSS), plus age 65+ (`dob <= 1962-01-01` under IRC `§ 63(f)`) / blind addition (**`$2,050`** Single/HOH; **`$1,650`** MFJ/MFS/QSS); dependent filer standard deduction `min(max($1,350, earned_income + $450), $16,100)`.
  - Additional Exemption (`l15`): **`$1,400`** for HOH/QSS (`modor.mo1040es.2026` Line 5; `modor.i1040.2025` p. 8). There is no `$1,200` dependent deduction while federal personal exemptions remain `$0` under IRC `§ 151(d)(5)`.
  - TY2026 Progressive Brackets (`l30y`, `l30s`, `modor.mo1040es.2026`): `0%` on `$0–$1,348`, `2.0%`–`4.7%` (`>$9,436`: `$263` printed / `$262.86` continuous `+ 4.7%`), evaluated via `eval_brackets` separately on `l29y` and `l29s` and rounded to whole dollars.
  - Missouri W-2/1099 withholding (`l37`), estimated/extension payments (`l38`/`l41`).
- **OBBBA (P.L. 119-21) & Schedule 1-A Note:**
  - Missouri starts from Federal AGI (`us.f1040.l11a/b`). Federal Schedule 1-A deductions (`§§ 224, 225, 163(h), 151(d)(5)`) and `§ 170(p)` non-itemizer charity are subtracted below Federal AGI; note `modor.leg_changes.2026` reports no 2026 statutory adoption of federal Schedule 1-A deductions for MO AGI.
- **Out of scope / guarded pending 2026 Missouri forms (`Unsupported`):**
  - Nonresidents and part-year residents (`mo.residency != "full_year_resident"` -> `MO-NRI`).
  - Credit for taxes paid to another state (`MO-CR`), Missouri Property Tax Credit (`MO-PTC`, substantially amended for TY2026 by HB 594/508 per `modor.leg_changes.2026`), and miscellaneous credits (`MO-TC`).
  - **Working Family Tax Credit (`mo.mowftc` / `mo.mowftc_2026_cap_pending`):** `MO-WFTC_2026.pdf` returns HTTP 404 and MO-DOR has not yet published the TY2026 indexed investment income disqualification limit (`$4,400` in 2025 under `RSMo § 143.177`, tied to `26 U.S.C. § 32` as of Jan. 1, 2021 + CPI-U). If `us.f1040.l27a > $0 && us.eic.investment_income > $0` (or if `us.f4797`, `us.sche`, or `us.f8814` is active), emit `Diagnostic::unsupported` (`mo.mowftc_2026_cap_pending`).
  - **Missouri Itemized Deductions (`MO-A Part 2`, `mo.itemized_2026_pending`):** Guard `mo.itemizes_deductions == true` (when `us.f1040.itemizes` is true) with `Diagnostic::unsupported` when `mo.moa.p2.rr_tier2 > $0` (TY2026 Railroad Tier II wage base not yet published in `us-2026-params.toml`), `us.scha.l5d > $40,000` (`$20,000` MFS) or `us.scha.l5e < us.scha.l5d` (federal SALT worksheet / OBBBA `$40,400/$20,200` cap pending 2026 `MO-A` Part 2 Worksheet), or `us.f1040.l11a > $500,000` (`$250,000` MFS, pending 2026 `MO-A` SALT phaseout / IRC `§ 68` 2/37 worksheet); for non-RRTA itemizers below worksheet triggers, FICA Social Security / RRTA Tier I cap increases to **`$11,439`** (`6.2% × $184,500` per `irs.dft.f2210.2026`).
  - Long-term care deduction (`MO-1040 Line 16`) and `mo.unsupported.*`.

## Inputs

| Fact / Line ID | Type | Meaning / Allowed Values | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `modor.mo1040es.2026` |
| `mo.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `modor.monri.2025` |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates for `62+` SS exemption (`dob <= 1964-12-31`) and `65+` std ded (`dob <= 1962-01-01`) | `moleg.rsmo143_124.2025`; `irs.rp-25-32.2025` |
| `us.f1040.l11b` / `l11a` | Money | Federal AGI (`l11b` preferred, fallback `l11a`) | `moleg.rsmo143_121.2025` |
| `us.f1040.l7a` | Money | Federal net capital gain (`100%` subtracted if `> $0`) | `moleg.rsmo143_121.2025`; `modor.leg_changes.2026` |
| `us.f1040.l22`, `us.f1040.l27a`, `us.eic.investment_income` | Money | Federal income tax (`l22`), Federal EIC (`l27a`), and EIC investment income | `moleg.rsmo143_171.2025`; `moleg.rsmo143_177.2026` |
| `mo.moa.p3.{public_pension,private_pension,ss_disability}.{taxpayer,spouse}` | Money | Public pension (capped at **`$48,967`** less SS), private pension, and SSDI inputs | `modor.pension_faq.2026`; `moleg.rsmo143_124.2025` |
| `mo.estimated_payments`, `mo.extension_payment`, `mo.unsupported.*` | Money / Any | Payments and explicit `Unsupported` scope gates | `modor.mo1040es.2026` |

## Lines & Parameter Rules

All dollar amounts round to the nearest whole dollar (`ROUND_HALF_UP`, `modor.mo1040es.2026` Item 9).

### TY2026 Tax Rate Chart (`modor.mo1040es.2026`, `RSMo § 143.011`)

Applied separately to `mo.f1040.l29y` and `mo.f1040.l29s`:

| Taxable Income (`l29y` / `l29s`) | Rate | Cumulative Base (printed / continuous) |
|---|---|---|
| `$0` – `$1,348` | `0.0%` | `$0` |
| Over `$1,348` – `$2,696` | `2.0%` | `2.0%` of excess over `$1,348` |
| Over `$2,696` – `$4,044` | `2.5%` | `$27` (`$26.96`) + `2.5%` of excess over `$2,696` |
| Over `$4,044` – `$5,392` | `3.0%` | `$61` (`$60.66`) + `3.0%` of excess over `$4,044` |
| Over `$5,392` – `$6,740` | `3.5%` | `$101` (`$101.10`) + `3.5%` of excess over `$5,392` |
| Over `$6,740` – `$8,088` | `4.0%` | `$148` (`$148.28`) + `4.0%` of excess over `$6,740` |
| Over `$8,088` – `$9,436` | `4.5%` | `$202` (`$202.20`) + `4.5%` of excess over `$8,088` |
| Over `$9,436` | `4.7%` | `$263` (`$262.86`) + `4.7%` of excess over `$9,436` |

## TY2026 vs TY2025 Changes

| Parameter / Rule | TY2025 | TY2026 | Source |
|---|---|---|---|
| Top bracket threshold & `0%` tier | `$0–$1,313` (`0%`) through `>$9,191` (`4.7%`) | **`$0–$1,348` (`0%`)** through **`>$9,436` (`4.7%`, `$263` base)** | `modor.mo1040es.2026`; `modor.whformula.2026` |
| Standard Deduction (basic) | `$15,750 / $23,625 / $31,500` | **`$16,100 / $24,150 / $32,200`** | `modor.mo1040es.2026`; `irs.rp-25-32.2025` |
| Age 65+/blind std ded addition | `$2,000` / `$1,600` (`born < 1961-01-02`) | **`$2,050` / `$1,650`** (`born < 1962-01-02`) | `irs.rp-25-32.2025`; `RSMo § 143.131` |
| Public Pension Max SS Benefit Cap | `$47,633` | **`$48,967`** | `modor.pension_faq.2026` |
| MO-A Part 2 FICA SS / RRTA Tier I cap | `$10,918` (`6.2% × $176,100`) | **`$11,439`** (`6.2% × $184,500`) | `irs.dft.f2210.2026` |
| MO-WFTC investment income cap | `$4,400` | Unpublished (404) -> guarded `Unsupported` if `us.f1040.l27a > $0 && us.eic.investment_income > $0` | `moleg.rsmo143_177.2026` |

## Worked Examples (Verified in Python `Decimal`, `ROUND_HALF_UP`)

| Scenario | Inputs | Computed Outputs |
|---|---|---|
| Single Resident (`mo-single-w2`) | `single`, FAGI `$60,000`, fed tax `$5,000`, MO WH `$2,000` | `l6 = $60,000`, `l12 = 15%`, `l13 = $750`, `l14 = $16,100`, `l29y = $43,150`, `l30y = $1,847` (`$262.86 + 4.7% × $33,714`), `refund = $153` |
| MFC Two-Earner Senior + Capital Gain (`mo-mfc-senior-cg`) | `mfj`, Y `dob = 1963-05-01` (W-2 `$50k` + public pension `$30k` + LTCG `$10k`), S `dob = 1962-08-01` (W-2 `$30k` + SS `$20k`), FAGI `$140,000` | `MO-A CG sub = $10,000`, `l6 = $130,000`, `l7y = 62%` (`$80k/$130k`), `l7s = 38%`, `Fed Tax Ded = $0` (`>$125k`), `Part 3 = $30k + $20k = $50,000` (`$30k <= $48,967` cap), `l14 = $32,200`, `l26 = $47,800`, `l29y = $29,636` -> `$1,212`, `l29s = $18,164` -> `$673`, `total_tax = $1,885` |
| MO-WFTC Pending Cap Boundary (`mo-wftc-pending`) | `hoh`, `us.f1040.l27a = $3,000`, `us.eic.investment_income = $1,000` | Emits `Diagnostic::unsupported` (`mo.mowftc_2026_cap_pending`) |

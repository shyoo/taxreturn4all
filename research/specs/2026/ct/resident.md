# Form CT-1040: Connecticut Resident Individual Income Tax Return — TY2026

**Status**: verified (independent review, 2026-11-26)

| | |
|---|---|
| Form | `ct1040`, `sch1`, `sch3`, `tcs`, `cteitc` (full-year resident) |
| Sources | **2026 Primary:** `ctdrs.f1040.2026`, `ctdrs.i1040.2026`, `ctdrs.tcs.2026`, `ctdrs.tables.2026`, `ctdrs.eitc.2026`, `ctdrs.dependent.2026`, `ctdrs.nrpy.2026`, `ctdrs.itcredit.2026`, `ctdrs.ip2026_1.2026`, `ctdrs.ip2026_7.2026`<br>**Baseline Statutory Reference:** `ctleg.chap229.2025` (CGS Chapter 229 §§ 12-700 to 12-746) |
| Author | Antigravity (Wave 3B Sources & Specs Author), 2026-11-26 |
| Verifier | Independent Wave 3B Specs Verifier, 2026-11-26 |
| Scope | Full-year Connecticut resident monetary core on Form CT-1040 (Tier 1): federal AGI starting point (`us.f1040.l11a`), Schedule 1 primary resident additions (non-CT municipal bond interest `l31` and exempt-interest dividends `l32`) and subtractions (U.S. government obligation interest `l39`, qualifying mutual fund U.S. obligation dividends `l40`, Social Security benefit adjustment `l41` using `$75,000`/`$100,000` thresholds and `25%` cap worksheet, state/local income tax refunds `l42`, Tier 1/Tier 2 railroad retirement benefits `l43`, military/PHS retirement pay `l44`, 50% CT Teachers' Retirement `l45`, CHET 529 contributions `l48` up to `$5,000`/`$10,000`, pension/annuity/IRA subtraction `l48b` at **100% pension and 100% non-Roth IRA eligibility for TY2026** with `$75,000–$99,999` / `$100,000–$149,999` phase-out, and ABLE contributions `l48d`), Tax Calculation Schedule (`Form CT-1040 TCS`) with Table A personal exemptions (`$15k/$24k/$19k/$12k` phased out), Table B progressive rates (`2.00%`, `4.5%`, `5.5%`, `6.0%`, `6.5%`, `6.9%`, `6.99%`), Table C 2% tax rate phase-out add-back, Table D statutory tax benefit recapture, and Table E personal tax credits (`75%..0%`), Schedule 3 Property Tax Credit (`$300` max, 1 or 2 vehicles, `0%..100%` phaseout), Schedule CT-EITC (`40%` of federal EIC plus `$250` qualifying-child expansion bonus, **`$12,200`** investment income cap), individual use tax (`l15`), CT W-2 and 1099/W-2G withholding (`Box 15 == "CT"`), estimated/extension payments, and tax due / overpayment / refund / apply-to-2027. Explicitly unsupported (must emit `Unsupported` diagnostic): part-year resident or nonresident (`ct.residency != "full_year_resident"`, Form CT-1040NR/PY), credit for income taxes paid to qualifying jurisdictions (`ct.other_state_credit_claimed`, Schedule 2), Connecticut Alternative Minimum Tax (`Form CT-6251`, Line 9), Schedule CT-IT Credit (`Line 13`), Claim of Right Credit (`Line 20b`), Pass-Through Entity Tax Credit (`Schedule CT-PE`, Line 20c), Historic Homes Rehabilitation Credit (`Line 20d`), Licensed Family Child Care Home Credit (`Line 20e`), Farm Investment Property Tax Credit (`Line 20f`), Exchange of R&D Expenditures Tax Credit (`Line 20g`), Schedule 1 complex items (Form 4972 lump-sum `l33`, fiduciary adjustment `l34`/`l46`, CT bond gain/loss `l35`/`l47`, § 168(k) bonus depreciation `l36`/`l48a`, 80% § 179 addback `l36a`, Ch. 420f/420h cannabis expenses `l48c`, other `l37`/`l49`), MFS-on-CT-with-MFJ-federal EITC proration (`Schedule CT-EITC` Lines 11–15), CHET refund contribution (`Line 24`), and late/underpayment penalty & interest (`Lines 27–29`, Form CT-2210). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ct.taxpayer.name.first`, `middle_initial`, `last` | String | Taxpayer legal name | `ctdrs.f1040.2026` p.1 |
| `ct.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `ctdrs.f1040.2026` p.1; `ctdrs.i1040.2026` p.1 |
| `ct.spouse.name.first`, `last`, `ct.spouse.ssn` | String | Spouse legal name and SSN/ITIN (if joint) | `ctdrs.f1040.2026` p.1 |
| `ct.taxpayer.street`, `city`, `state`, `zip`, `town_of_residence` | String | Mailing address and CT town of residence if different | `ctdrs.f1040.2026` p.1 |
| `ct.refund.direct_deposit.*` | String / Enum | Routing number, account number, checking/savings, foreign bank check | `ctdrs.f1040.2026` p.2 Lines 25a–25d |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `ctdrs.i1040.2026` p.1 |
| `us.married.lived_apart_all_year` | Boolean | MFS lived apart from spouse all year (affects SS worksheet Line B) | `ctdrs.i1040.2026` p.24 Line B |
| `us.dependents.count` | Integer | Total qualifying dependents (Schedule CT-Dependent) | `ctdrs.f1040.2026` p.1; `ctdrs.dependent.2026` |
| `us.f1040.l2a`, `l2b`, `l3b`, `l7a`, `us.eic.investment_income` | Money | Tax-exempt interest, taxable interest, ordinary dividends, capital gain/loss, or explicit investment income (for `$12,200` CT-EITC investment income test) | `ctdrs.i1040.2026` p.16 Line 2; `ctdrs.eitc.2026` p.1 Line 2 |
| `us.f1040.l4b`, `l5b`, `l6b` | Money | Federal taxable IRA distributions, pensions/annuities, and taxable SS benefits | `ctdrs.i1040.2026` pp.8–10, 24 |
| `us.f1040.l11a` | Money | Federal adjusted gross income | `ctdrs.f1040.2026` p.1 Line 1; `ctdrs.i1040.2026` p.2 |
| `us.f1040.l27a` | Money | Federal earned income credit (EIC) | `ctdrs.eitc.2026` p.2 Line 8 |
| `us.eic.qualifying_children` | Integer | Qualifying children claimed on federal Schedule EIC | `ctdrs.eitc.2026` pp.1–2 Lines 4–5, 15a |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in federal AGI | `ctdrs.i1040.2026` p.9 Line 42 |
| `us.f1040.ws.ssbenefits.l1`, `l7`, `l9`, `l18` | Money | Federal Social Security Benefits Worksheet lines for CT SS Worksheet Line 41 | `ctdrs.i1040.2026` p.24 |
| `us.taxpayer.ssn_valid_for_employment`, `us.spouse.ssn_valid_for_employment` | Boolean | Valid SSN by return due date for CT-EITC eligibility | `ctdrs.i1040.2026` pp.16–17 |
| `us.f6251.l11` | Money | Federal alternative minimum tax owed (triggers Form CT-6251 boundary) | `ctdrs.i1040.2026` p.2 Line 9 |

### Source Document & Connecticut State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `.box16`, `.box17` | String / Money | State postal code (`"CT"`), CT wages, CT income tax withheld | `ctdrs.f1040.2026` p.2 Lines 18a–18f; `ctdrs.i1040.2026` p.3 |
| `us.1099-int.*.box3`, `us.1099-oid.*.box8` | Money | Interest / OID on U.S. government obligations | `ctdrs.i1040.2026` p.8 Line 39 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding where state == `"CT"` | `ctdrs.f1040.2026` p.2 Line 18 |
| `ct.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `ctdrs.i1040.2026` p.1 |
| `ct.other_state_credit_claimed` | Boolean | Claiming Schedule 2 credit for taxes paid to qualifying jurisdictions | `ctdrs.f1040.2026` p.1 Line 7, p.3 Sch. 2 |
| `ct.sch1.l31.input`, `l32.input` | Money | Non-CT state/local municipal bond interest and mutual fund dividends | `ctdrs.f1040.2026` p.3 Lines 31–32 |
| `ct.sch1.l39.excluded`, `l40.input` | Money | Non-exempt portion of box 3 (FNMA/GNMA/FHLMC); qualifying >=50% U.S. govt mutual fund dividends | `ctdrs.i1040.2026` p.8 Lines 39–40 |
| `ct.sch1.l43.input`, `l44.input`, `l45.input` | Money | Tier 1/2 RRB benefits, qualifying military/PHS retirement pay, CT Teachers' Retirement income | `ctdrs.f1040.2026` p.3 Lines 43–45 |
| `ct.sch1.l48.input`, `l48b.roth_ira_excluded`, `l48d.input` | Money | CHET 529 contributions (`$5k`/`$10k` cap), taxable Roth IRA portion excluded from `l48b`, CT ABLE contributions (`$5k`/`$10k` cap) | `ctdrs.f1040.2026` p.3 Lines 48, 48b, 48d; `ctdrs.i1040.2026` pp.9–10 |
| `ct.sch3.l60.input`, `l61.input`, `l62.input` | Money | Qualifying CT property taxes paid in 2026 on primary residence, Auto 1, Auto 2 (MFJ/QSS only) | `ctdrs.f1040.2026` p.4 Lines 60–62 |
| `ct.use_tax.amount`, `ct.estimated_payments`, `ct.extension_payment`, `ct.refund.apply_to_estimated_tax`, `ct.donations.*` | Money | Individual use tax (`Line 15`/`69`), 2026 CT estimated & extension payments, 2027 credit forward, Sch. 5 donations | `ctdrs.f1040.2026` pp.1–2, 4 |
| `ct.unsupported.*` | Any | Escape-hatch triggers plus out-of-scope line inputs (`ct.f1040.l9.input`, `l13.input`, `l20b.input`–`l20g.input`, `l24.input`, `l27.input`–`l29.input`, `ct.sch1.l33.input`–`l37.input`, `l46.input`, `l47.input`, `l48a.input`, `l48c.input`, `l49.input`) | `ctdrs.f1040.2026` pp.1–3 |

## Lines

### Schedule 1: Modifications to Federal Adjusted Gross Income (Page 3)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.sch1.l31` | Non-CT state/local bond interest | `ct.sch1.l31.input` | whole dollars | `ctdrs.f1040.2026` p.3 Line 31 |
| `ct.sch1.l32` | Non-CT muni mutual fund dividends | `ct.sch1.l32.input` | whole dollars | `ctdrs.f1040.2026` p.3 Line 32 |
| `ct.sch1.l33`..`l37` | Complex additions (Form 4972, fiduciary, CT bond loss, § 168(k), 80% § 179, other) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2026` p.3 Lines 33–37 |
| `ct.sch1.l38` | Total additions | `l31 + l32 + sum(l33..l37)` (transfers to `ct.f1040.l2`) | whole dollars | `ctdrs.f1040.2026` p.3 Line 38 |
| `ct.sch1.l39` | Interest on U.S. government obligations | `max(0, sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) - ct.sch1.l39.excluded)` | whole dollars | `ctdrs.f1040.2026` p.3 Line 39 |
| `ct.sch1.l40` | Exempt mutual fund dividends (U.S. govt) | `ct.sch1.l40.input` | whole dollars | `ctdrs.f1040.2026` p.3 Line 40 |
| `ct.sch1.l41` | Social Security benefit adjustment | If `us.f1040.l11a < threshold` (`$75,000` Single/MFS; `$100,000` MFJ/HoH/QSS): `us.f1040.l6b`. Else `max(0, ws.ssbenefits.l18 - round(25% * min(ws.ssbenefits.l1, B)))`, where `B = ws.ssbenefits.l7` if MFS lived with spouse, else `ws.ssbenefits.l9`. | whole dollars | `ctdrs.f1040.2026` p.3 Line 41; `ctdrs.i1040.2026` p.24 |
| `ct.sch1.l42` | Refunds of state and local income taxes | `us.sch1.l1` | whole dollars | `ctdrs.f1040.2026` p.3 Line 42 |
| `ct.sch1.l43` | Tier 1 and Tier 2 railroad retirement | `ct.sch1.l43.input` | whole dollars | `ctdrs.f1040.2026` p.3 Line 43 |
| `ct.sch1.l44` | Military or PHS retirement pay | `min(us.f1040.l5b, ct.sch1.l44.input)` | whole dollars | `ctdrs.f1040.2026` p.3 Line 44 |
| `ct.sch1.l45` | 50% CT Teachers' Retirement System | `round(50% * ct.sch1.l45.input)` when teachers' pension is not fully claimed via `l48b` (e.g., FAGI >= phaseout start or partial phaseout where `50%` exceeds `l48b` decimal); `$0` if claimed via `l48b` (no double benefit) | whole dollars | `ctdrs.f1040.2026` p.3 Line 45; `ctdrs.i1040.2026` p.24 |
| `ct.sch1.l46`..`l47` | Fiduciary adjustment / CT bond gain | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2026` p.3 Lines 46–47 |
| `ct.sch1.l48` | CHET 529 contributions | `min(ct.sch1.l48.input, limit)` (`$5,000` Single/MFS/HoH; `$10,000` MFJ/QSS) | whole dollars | `ctdrs.f1040.2026` p.3 Line 48 |
| `ct.sch1.l48a` | 25% of prior-year § 168(k) addback | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2026` p.3 Line 48a |
| `ct.sch1.l48b` | Pension or annuity income | `round((eligible_pension + eligible_ira) * phaseout_decimal)` where `eligible_pension = max(0, us.f1040.l5b - l44 - l43_in_5b - teachers_if_on_l45)`, **`eligible_ira = max(0, us.f1040.l4b - roth_excluded)` (100% eligible for TY2026)**, and `phaseout_decimal` comes from `ctdrs.i1040.2026` p.25 (`1.00` down to `0`) | whole dollars | `ctdrs.f1040.2026` p.3 Line 48b; `ctdrs.i1040.2026` pp.24–25 |
| `ct.sch1.l48c` | Ch. 420f/420h business expenses | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2026` p.3 Line 48c |
| `ct.sch1.l48d` | ABLE account contributions | `min(ct.sch1.l48d.input, limit)` (`$5,000` Single/MFS/HoH; `$10,000` MFJ/QSS) | whole dollars | `ctdrs.f1040.2026` p.3 Line 48d |
| `ct.sch1.l49` | Other subtractions | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2026` p.3 Line 49 |
| `ct.sch1.l50` | Total subtractions | `sum(ct.sch1.l39..l49)` (transfers to `ct.f1040.l4`) | whole dollars | `ctdrs.f1040.2026` p.3 Line 50 |

### Tax Calculation Schedule (`Form CT-1040 TCS`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.tcs.l1` | Connecticut AGI | `ct.f1040.l5` | whole dollars | `ctdrs.tcs.2026` p.1 Line 1 |
| `ct.tcs.l2` | Personal exemption (Table A) | `Table A(filing_status, ct.tcs.l1)`: max `$15k` Single, `$24k` MFJ/QSS, `$12k` MFS, `$19k` HoH; reduced `$1,000` per `$1,000` (or fraction) above `$30k/$48k/$24k/$38k`, `$0` above `$44k/$71k/$35k/$56k` | whole dollars | `ctdrs.tcs.2026` p.1 Line 2 & Table A |
| `ct.tcs.l3` | Connecticut Taxable Income | `max(0, ct.tcs.l1 - ct.tcs.l2)` | whole dollars | `ctdrs.tcs.2026` p.1 Line 3 |
| `ct.tcs.l4` | Initial Tax Calculation (Table B) | `round(eval_brackets(ct.tcs.l3, params.tax_brackets[status]))` (`2.00%`, `4.5%`, `5.5%`, `6.0%`, `6.5%`, `6.9%`, `6.99%`) | whole dollars | `ctdrs.tcs.2026` p.2 Table B |
| `ct.tcs.l5` | 2% Tax Rate Phase-Out Add-Back (Table C) | `Table C(filing_status, ct.tcs.l1)`: `$0` if `<= $56.5k/$100.5k/$50.25k/$78.5k`; stepped up to `$250` (Single/MFS), `$500` (MFJ/QSS), `$400` (HoH) | whole dollars | `ctdrs.tcs.2026` p.3 Table C |
| `ct.tcs.l6` | Tax Recapture (Table D) | `Table D(filing_status, ct.tcs.l1)`: stepped recapture up to `$3,400` (Single/MFS), `$6,800` (MFJ/QSS), `$5,320` (HoH) | whole dollars | `ctdrs.tcs.2026` p.4 Table D |
| `ct.tcs.l7` | Subtotal tax before personal credit | `ct.tcs.l4 + ct.tcs.l5 + ct.tcs.l6` | whole dollars | `ctdrs.tcs.2026` p.1 Line 7 |
| `ct.tcs.l8` | Personal Tax Credit decimal (Table E) | `Table E(filing_status, ct.tcs.l1)`: `.75` down to `.00` | 2 decimals | `ctdrs.tcs.2026` p.5 Table E |
| `ct.tcs.l9` | Personal Tax Credit amount | `round(ct.tcs.l7 * ct.tcs.l8)` | whole dollars | `ctdrs.tcs.2026` p.1 Line 9 |
| `ct.tcs.l10` | Connecticut Income Tax | `max(0, ct.tcs.l7 - ct.tcs.l9)` (transfers to `ct.f1040.l6`) | whole dollars | `ctdrs.tcs.2026` p.1 Line 10 |

### Schedule 3: Property Tax Credit (Page 4) & Schedule CT-EITC

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.sch3.l60`..`l63` | Primary residence + Auto 1 + Auto 2 property tax | `l60 + l61 + (l62 if mfj or qss else 0)` | whole dollars | `ctdrs.f1040.2026` p.4 Lines 60–63 |
| `ct.sch3.l64`, `l65` | Cap & lesser | `$300`; `min(ct.sch3.l63, $300)` | whole dollars | `ctdrs.f1040.2026` p.4 Lines 64–65 |
| `ct.sch3.l66`, `l67` | Phaseout decimal & reduction | `0..1.00` from Property Tax Credit Table (`ctdrs.i1040.2026` p.27); `round(l65 * l66)` | 2 dec / dollars | `ctdrs.i1040.2026` p.27 |
| `ct.sch3.l68` | Property Tax Credit | If `ct.f1040.l10 == $0`: `$0`; else `min(ct.f1040.l10, max(0, l65 - l67))` (transfers to `ct.f1040.l11`) | whole dollars | `ctdrs.f1040.2026` p.4 Line 68 |
| `ct.cteitc.l8` | Federal EIC claimed | `us.f1040.l27a` (if investment income **`<= $12,200`** and valid SSNs) | whole dollars | `ctdrs.eitc.2026` pp.1–2 Lines 2, 8 |
| `ct.cteitc.l10` | 40% of Federal EIC | `round(ct.cteitc.l8 * 40%)` (zero if disallowed) | whole dollars | `ctdrs.eitc.2026` p.2 Lines 9–10 |
| `ct.cteitc.l15a` | Qualifying child EITC expansion | `$250` if `ct.cteitc.l8 > $0` and `us.eic.qualifying_children >= 1`, else `$0` | whole dollars | `ctdrs.eitc.2026` p.2 Line 15a |
| `ct.cteitc.l16` | Total Connecticut EITC | `ct.cteitc.l10 + ct.cteitc.l15a` (transfers to `ct.f1040.l20a`) | whole dollars | `ctdrs.eitc.2026` p.2 Line 16 |

### Form CT-1040: Main Return (Pages 1–2)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.f1040.l1`..`l5` | FAGI, Additions, Total, Subtractions, Connecticut AGI | `l1 = us.f1040.l11a`, `l2 = sch1.l38`, `l3 = l1 + l2`, `l4 = sch1.l50`, `l5 = l3 - l4` | whole dollars | `ctdrs.f1040.2026` p.1 Lines 1–5 |
| `ct.f1040.l6` | Income tax | `ct.tcs.l10` (`$0` if `ct.f1040.l5 <= exemption_max`) | whole dollars | `ctdrs.f1040.2026` p.1 Line 6; `ctdrs.i1040.2026` p.2 |
| `ct.f1040.l7`..`l10` | Other-state credit, net, CT AMT, subtotal | `l7 = $0` (`Unsupported` if `ct.other_state_credit_claimed`), `l8 = max(0, l6 - l7)`, `l9 = $0` (`Unsupported` if federal AMT > 0 or CT-6251), `l10 = l8 + l9` | whole dollars | `ctdrs.f1040.2026` p.1 Lines 7–10 |
| `ct.f1040.l11`..`l17` | Property credit, CT-IT credit, CT tax, Use tax, Total | `l11 = sch3.l68`, `l12 = max(0, l10 - l11)`, `l13 = $0` (`Unsupported` if > 0), `l14 = max(0, l12 - l13)`, `l15 = ct.use_tax.amount`, `l16 = l17 = l14 + l15` | whole dollars | `ctdrs.f1040.2026` pp.1–2 Lines 11–17 |
| `ct.f1040.l18`..`l20a` | Withholding, Estimated, EXT, CT EITC | `l18 = sum("CT" W-2 + 1099/W-2G wh)`, `l19 = ct.estimated_payments`, `l20 = ct.extension_payment`, `l20a = ct.cteitc.l16` | whole dollars | `ctdrs.f1040.2026` p.2 Lines 18–20a |
| `ct.f1040.l20b`..`l20g` | CRC, PE Tax, Historic Homes, Family Child Care, Farm Inv., R&D XCH | `$0` in Tier 1 (`Unsupported` if any supplied > 0) | whole dollars | `ctdrs.f1040.2026` p.2 Lines 20b–20g; `ctdrs.i1040.2026` p.4 |
| `ct.f1040.l21` | Total payments and refundable credits | `l18 + l19 + l20 + l20a + sum(l20b..l20g)` | whole dollars | `ctdrs.f1040.2026` p.2 Line 21 |
| `ct.f1040.l22`..`l25` | Overpayment, Apply to 2027, CHET, Charity, Refund | `l22 = max(0, l21 - l17)`, `l23 = min(l22, ct.refund.apply_to_estimated_tax)`, `l24 = $0` (`Unsupported` if > 0), `l24a = min(l22 - l23, sum(ct.donations.*))`, `l25 = max(0, l22 - l23 - l24 - l24a)` | whole dollars | `ctdrs.f1040.2026` p.2 Lines 22–25 |
| `ct.f1040.l26`..`l30` | Tax due, Penalty/Interest, Total amount due | `l26 = max(0, l17 - l21)`, `l27..l29 = $0` (`Unsupported` if > 0), `l30 = l26 + l27 + l28 + l29` | whole dollars | `ctdrs.f1040.2026` p.2 Lines 26–30 |

## Conditions and edge cases

1. **100% IRA Subtraction in TY2026 (`ctdrs.i1040.2026` pp. 24–25; CGS § 12-701(a)(20)(B)(xxviii)):** Unlike TY2025 (75% IRA eligibility), TY2026 allows **100%** of taxable non-Roth IRA distributions (`Form 1040 Line 4b`, excluding Roth IRAs) alongside **100%** of qualifying pensions/annuities (`Line 5b`, excluding military/PHS/RRB/Teachers' already subtracted on Lines 43–45), subject to the phase-out decimal (`$75,000–$99,999` Single/MFS/HoH; `$100,000–$149,999` MFJ/QSS).
2. **Schedule CT-EITC Investment Income Cap (`ctdrs.eitc.2026` p. 1 Line 2):** Indexed to **`$12,200`** for TY2026 (up from `$11,950` in TY2025). Credit remains `40%` of federal EIC plus `$250` expansion bonus when claiming at least one qualifying child (`Line 15a`).
3. **New Refundable Credit Lines (`ctdrs.f1040.2026` p. 2 Lines 20e–20g; `ctdrs.i1040.2026` p. 4):** Form CT-1040 adds Lines `20e` (Licensed Family Child Care Home `$500` credit), `20f` (Farm Investment Property Tax Credit, `Form CT-FIP`), and `20g` (Exchange of R&D Expenditures Credit, `Form CT-QSB XCH`). All three emit `Unsupported` if claimed in Tier 1.
4. **OBBBA (P.L. 119-21) Impact (`ctdrs.i1040.2026` p. 2):** Form CT-1040 starts from Federal AGI (`Form 1040 Line 11a`); federal Schedule 1-A deductions (`Line 13b` tips/overtime/auto interest/senior) and `§ 170(p)` non-itemizer charity are below FAGI and do not reduce `ct.f1040.l1`.
5. **Tables A–E, Stepped Cliffs & Property Tax Credit (`ctdrs.tcs.2026` pp. 1–5; `ctdrs.i1040.2026` p. 27):** Unchanged from TY2025 (`2.00%..6.99%` Table B, `$250/$500/$400` Table C, `$3,400/$6,800/$5,320` max Table D, `75%..0%` Table E, and `$300` max Property Tax Credit; `qss` uses the MFJ column across Tables A–E, Property Tax Credit, and `Line 48b` phaseout). Form CT-1040 is whole-dollar rounded (`ROUND_HALF_UP`). Note that Tables A, C, D, and E create discrete statutory step cliffs at `$1,000` (Table A), `$2,500/$4,000/$5,000` (Table C), `$5,000/$8,000/$10,000` (Table D — up to `+$90` Single/MFS, `+$140` HoH, `+$180` MFJ/QSS per step), and `$500` (Table E) CT AGI boundaries outside `[tax_brackets]` (Table B itself is continuous; no `formal/z3/known_cliffs.toml` bracket entry needed).
6. **`$0`-Income Readiness & `ct.scope`:** Setting `ct.residency = "full_year_resident"` with `$0` income produces `ct.f1040.l5 = $0`, `ct.tcs.l2 = $15,000` (Single), `ct.f1040.l16 = $0`, and zero `Error`/`Unsupported` diagnostics. `ct.scope` emits `Unsupported` for `ct.residency != "full_year_resident"`, `ct.other_state_credit_claimed == true`, `us.f6251.l11 > $0` / `ct.f1040.l9.input > $0`, or any active `ct.unsupported.*` or out-of-scope line input (`ct.sch1.l33.input`–`l37.input`, `l46.input`, `l47.input`, `l48a.input`, `l48c.input`, `l49.input`; `ct.f1040.l13.input`, `l20b.input`–`l20g.input`, `l24.input`, `l27.input`–`l29.input`), emitting on the respective line ID (`ct.f1040.l20e`, `ct.f1040.l20f`, `ct.f1040.l20g`, etc.) and `ct.scope`.

## Worked examples (become tests)

| Scenario | Key Inputs | Expected (Python `Decimal` verified) |
|---|---|---|
| Single W-2 + Property Tax Credit | Single, W-2 `$60,000` (`CT`, wh `$2,500`), auto property tax `$450` | `l5 = $60,000`, `tcs.l4 = $2,550`, `tcs.l5 = $25`, `tcs.l9 = $258`, `l6 = $2,317`, `sch3.l68 = $210`, `l14 = $2,107`, `l25 = $393` |
| Single Senior + 100% IRA & Pension (`100%` TY2026 rule) | Single age 67, pension `$40,000`, non-Roth IRA `$10,000`, bank int `$10,000`, SS `$24,000` (`l6b = $20,400`, FAGI `$80,400`, `ws.l9 = $47,000`, `CT` wh `$800`) | `sch1.l41 = $14,400`, `sch1.l48b = $27,500` (`100% * $50,000 * 0.55`), `l5 = $38,500`, `tcs.l2 = $6,000`, `tcs.l3 = $32,500`, `tcs.l4 = $1,213`, `tcs.l9 = $121`, `l6 = $1,092`, `l26 = $292` |
| MFJ + 2 Dependents + CT EITC | MFJ, W-2 `$40,000` (`CT`, wh `$800`), 2 kids, `us.f1040.l27a = $5,200` | `l5 = $40,000`, `tcs.l2 = $24,000`, `tcs.l3 = $16,000`, `tcs.l4 = $320`, `tcs.l9 = $112`, `l6 = $208`, `cteitc.l10 = $2,080`, `cteitc.l15a = $250`, `cteitc.l16 = $2,330`, `l25 = $2,922` |
| High-Earner Table D Recapture | Single, W-2 `$300,000` (`CT`, wh `$18,000`) | `l5 = $300,000`, `tcs.l4 = $17,450`, `tcs.l5 = $250`, `tcs.l6 = $2,050`, `l6 = $19,750`, `l26 = $1,750` |

## Changes from prior year

- **100% Non-Roth IRA Subtraction (`ctdrs.i1040.2026` pp. 24–25):** Phase-in completes for TY2026 (`100%` of taxable non-Roth IRA distributions eligible on `Line 48b`, up from `75%` in TY2025).
- **Schedule CT-EITC Investment Income Cap (`ctdrs.eitc.2026` p. 1 Line 2):** Indexed to `$12,200` (up from `$11,950` in TY2025).
- **New Refundable Credits on Form CT-1040 (`ctdrs.f1040.2026` p. 2 Lines 20e–20g):** Added Licensed Family Child Care Home (`20e`), Farm Investment Property (`20f`), and R&D Exchange (`20g`), plus `2027` estimated tax label on `Line 23`.

## Open questions

- `ctleg.chap229.2026` (`https://www.cga.ct.gov/current/pub/chap_229.htm`) failed `cargo xtask fetch-sources` TLS verification (`UnknownIssuer`); all TY2026 rates, tables, and rules are fully authoritative from the 10 verified `portal.ct.gov` DRS sources (`ct-2026.toml`).

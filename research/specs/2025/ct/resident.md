# Form CT-1040: Connecticut Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `ct1040`, `sch1`, `sch3`, `tcs`, `cteitc` (full-year resident) |
| Sources | `ctdrs.f1040.2025`, `ctdrs.i1040.2025`, `ctdrs.tcs.2025`, `ctdrs.tables.2025`, `ctdrs.eitc.2025`, `ctdrs.dependent.2025`, `ctdrs.nrpy.2025`, `ctdrs.ct6251.2025`, `ctdrs.itcredit.2025`, `ctdrs.pe.2025`, `ctleg.chap229.2025` |
| Author | Antigravity (W3c-Stage-A-CT-MO-Spec-Author), 2026-11-21 |
| Verifier | Antigravity (W3c-Stage-B-CT-MO-Verifier), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `ctdrs.f1040.2025`, `ctdrs.i1040.2025`, `ctdrs.tcs.2025`, `ctdrs.tables.2025`, `ctdrs.eitc.2025`, `ctdrs.dependent.2025`, `ctdrs.nrpy.2025`, `ctdrs.ct6251.2025`, `ctdrs.itcredit.2025`, `ctdrs.pe.2025`, `ctleg.chap229.2025`, `crates/t4a-states-2025/params/ct.toml`, Z3 `[tax_brackets]`, TCS monotonicity sweep (`$0..$1.2M`), conformance readiness (`Check 3` & `Check 8`), and all 7 `ct` fixtures (`t4a check` federal-only `7/7` pass). |
| Scope | Full-year Connecticut resident monetary core on Form CT-1040 (Tier 1): federal AGI starting point (`us.f1040.l11a`), Schedule 1 primary resident additions (non-CT municipal bond interest `l31` and exempt-interest dividends `l32`) and subtractions (U.S. government obligation interest `l39`, qualifying mutual fund U.S. obligation dividends `l40`, Social Security benefit adjustment `l41` using the `$75,000`/`$100,000` thresholds and `25%` cap worksheet, state/local income tax refunds `l42`, Tier 1/Tier 2 railroad retirement benefits `l43`, military retirement pay `l44`, 50% CT Teachers' Retirement `l45`, CHET 529 contributions `l48` up to `$5,000`/`$10,000`, pension/annuity/IRA subtraction `l48b` at 100% pension / 75% non-Roth IRA with `$75,000–$99,999` / `$100,000–$149,999` phaseout, and ABLE contributions `l48d`), Tax Calculation Schedule (Form CT-1040 TCS) with Table A personal exemptions (`$15k/$24k/$19k/$12k` phased out), Table B progressive rates (`2.00%`, `4.5%`, `5.5%`, `6.0%`, `6.5%`, `6.9%`, `6.99%`), Table C 2% tax rate phase-out add-back (formerly 3% prior to TY2024), Table D statutory tax benefit recapture, and Table E personal tax credits (`75%..0%`), Schedule 3 Property Tax Credit (`$300` max, 1 or 2 vehicles, `0%..100%` phaseout), Schedule CT-EITC (`40%` of federal EIC plus `$250` qualifying-child expansion bonus, `$11,950` investment income cap), individual use tax (`l15`), CT W-2 and 1099/W-2G withholding (`Box 15 == "CT"`), estimated/extension payments, and tax due / overpayment / refund / apply-to-2026. Explicitly unsupported (must emit `Unsupported` diagnostic): part-year resident or nonresident (`ct.residency != "full_year_resident"`, Form CT-1040NR/PY), credit for income taxes paid to qualifying jurisdictions (`ct.other_state_credit_claimed`, Schedule 2), Connecticut Alternative Minimum Tax (`Form CT-6251`, Line 9), Pass-Through Entity Tax Credit (`Schedule CT-PE`, Line 20c), Schedule CT-IT Credit (`Line 13`), Claim of Right Credit (`Form CT-1040 CRC`, Line 20b), Historic Home Rehabilitation Credit (`Line 20d`), Schedule 1 complex items (Form 4972 lump-sum `l33`, fiduciary adjustment `l34`/`l46`, CT bond gain/loss `l35`/`l47`, § 168(k) bonus depreciation `l36`/`l48a`, 80% § 179 addback `l36a`, Ch. 420f/420h cannabis expenses `l48c`, Schedule CT-BIO, other `l37`/`l49`), MFS-on-CT-with-MFJ-federal EITC proration (`Schedule CT-EITC` Lines 11–15), CHET refund contribution (`Line 24`), and late/underpayment penalty & interest (`Lines 27–29`, Form CT-2210). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ct.taxpayer.name.first` | String | Taxpayer first name | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.name.middle_initial` | String | Taxpayer middle initial | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.name.last` | String | Taxpayer last name | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `ctdrs.f1040.2025` p.1; `ctdrs.i1040.2025` p.1 |
| `ct.spouse.name.first` | String | Spouse first name (if joint) | `ctdrs.f1040.2025` p.1 |
| `ct.spouse.name.last` | String | Spouse last name | `ctdrs.f1040.2025` p.1 |
| `ct.spouse.ssn` | String | Spouse SSN or ITIN | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.street` | String | Mailing address | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.city` | String | City, town, or post office | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.state` | String | State | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.zip` | String | ZIP code | `ctdrs.f1040.2025` p.1 |
| `ct.taxpayer.town_of_residence` | String | CT city/town of residence if different from mailing address | `ctdrs.f1040.2025` p.1 |
| `ct.refund.direct_deposit.*` | String / Enum | Routing number, account number, checking/savings, foreign bank check | `ctdrs.f1040.2025` p.2, Lines 25a–25d |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | `ctdrs.i1040.2025` p.1 |
| `us.married.lived_apart_all_year` | Boolean | MFS lived apart from spouse all year (affects SS worksheet Line B) | `ctdrs.i1040.2025` p.24, Line B |
| `us.dependents.count` | Integer | Total qualifying dependents (Schedule CT-Dependent) | `ctdrs.f1040.2025` p.1; `ctdrs.dependent.2025` |
| `us.f1040.l2a` | Money | Federal tax-exempt interest (for CT-EITC investment income test) | `ctdrs.i1040.2025` p.16, Line 2 |
| `us.f1040.l2b` | Money | Federal taxable interest (for CT-EITC investment income test) | `ctdrs.i1040.2025` p.16, Line 2 |
| `us.f1040.l3b` | Money | Federal ordinary dividends (for CT-EITC investment income test) | `ctdrs.i1040.2025` p.16, Line 2 |
| `us.f1040.l4b` | Money | Federal taxable IRA distributions | `ctdrs.i1040.2025` pp.10, 24 |
| `us.f1040.l5b` | Money | Federal taxable pensions and annuities | `ctdrs.i1040.2025` pp.9–10, 24 |
| `us.f1040.l6b` | Money | Federal taxable Social Security benefits | `ctdrs.i1040.2025` pp.8–9, 24 |
| `us.f1040.l7a` | Money | Federal capital gain or loss (for CT-EITC investment income test) | `ctdrs.i1040.2025` p.16, Line 2 |
| `us.f1040.l11a` | Money | Federal adjusted gross income | `ctdrs.f1040.2025` p.1 Line 1 |
| `us.f1040.l27a` | Money | Federal earned income credit (EIC) | `ctdrs.eitc.2025` p.2 Line 8 |
| `us.eic.qualifying_children` | Integer | Qualifying children claimed on federal Schedule EIC | `ctdrs.eitc.2025` pp.1–2 Lines 4–5, 15a |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds included in federal AGI | `ctdrs.i1040.2025` p.9 Line 42 |
| `us.f1040.ws.ssbenefits.l1` | Money | Net Social Security benefits (federal SS Worksheet Line 1) | `ctdrs.i1040.2025` p.24 Line A |
| `us.f1040.ws.ssbenefits.l7` | Money | Adjusted combined income (federal SS Worksheet Line 7) | `ctdrs.i1040.2025` p.24 Line B |
| `us.f1040.ws.ssbenefits.l9` | Money | Income above federal SS base (federal SS Worksheet Line 9) | `ctdrs.i1040.2025` p.24 Line B |
| `us.f1040.ws.ssbenefits.l18` | Money | Federal taxable SS benefits (federal SS Worksheet Line 18) | `ctdrs.i1040.2025` p.24 Line E |
| `us.taxpayer.ssn_valid_for_employment` | Boolean | Valid SSN for EITC eligibility | `ctdrs.i1040.2025` pp.16–17 |
| `us.spouse.ssn_valid_for_employment` | Boolean | Valid spouse SSN for EITC eligibility (MFJ) | `ctdrs.i1040.2025` pp.16–17 |
| `us.f6251.l11` / AMT flag | Money | Federal alternative minimum tax owed (triggers Form CT-6251 boundary) | `ctdrs.i1040.2025` p.2 Line 9 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15` | String | State postal code (`"CT"` for Connecticut) | `ctdrs.i1040.2025` p.3, Line 18 |
| `us.w2.*.box16` | Money | Connecticut wages, tips, etc. | `ctdrs.f1040.2025` p.2, Lines 18a–18f |
| `us.w2.*.box17` | Money | Connecticut income tax withheld | `ctdrs.f1040.2025` p.2, Lines 18a–18f |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `ctdrs.i1040.2025` p.8, Line 39 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `ctdrs.i1040.2025` p.8, Line 39 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding from 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K, W-2G where state == `"CT"` | `ctdrs.f1040.2025` p.2, Line 18; `t4a-states-common` |

### Connecticut State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ct.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `ctdrs.i1040.2025` p.1; `register_tier1_resident_interview` |
| `ct.other_state_credit_claimed` | Boolean | Claiming Schedule 2 credit for taxes paid to qualifying jurisdictions | `ctdrs.f1040.2025` p.1 Line 7, p.3 Sch. 2 |
| `ct.sch1.l31.input` | Money | Non-Connecticut state and local bond interest (tax-exempt federally) | `ctdrs.i1040.2025` p.7, Line 31 |
| `ct.sch1.l32.input` | Money | Mutual fund exempt-interest dividends from non-CT municipal bonds | `ctdrs.i1040.2025` p.7, Line 32 |
| `ct.sch1.l39.excluded` | Money | Portion of `1099-int.*.box3` not exempt (e.g., FNMA/GNMA/FHLMC) | `ctdrs.i1040.2025` p.8, Line 39 |
| `ct.sch1.l40.input` | Money | Exempt dividends from qualifying mutual funds (>=50% U.S. govt obligations) | `ctdrs.i1040.2025` p.8, Line 40 |
| `ct.sch1.l43.input` | Money | Tier 1 and Tier 2 railroad retirement benefits and supplemental annuities in FAGI (not already on Line 41) | `ctdrs.i1040.2025` p.9, Line 43 |
| `ct.sch1.l44.input` | Money | Qualifying military retirement pay included in `1040 Line 5b` | `ctdrs.i1040.2025` p.9, Line 44 |
| `ct.sch1.l45.input` | Money | Qualifying Connecticut Teachers' Retirement System income included in `1040 Line 5b` | `ctdrs.i1040.2025` pp.9–10, Line 45 |
| `ct.sch1.l48.input` | Money | Current-year CHET 529 contributions (plus unused 5-year carryforward) | `ctdrs.i1040.2025` p.9, Line 48 |
| `ct.sch1.l48b.roth_ira_excluded` | Money | Taxable Roth IRA portion included in `1040 Line 4b` (if any; excluded from Line 48b) | `ctdrs.i1040.2025` p.10, Line 48b |
| `ct.sch1.l48d.input` | Money | Current-year Connecticut ABLE account contributions | `ctdrs.i1040.2025` p.10, Line 48d |
| `ct.sch3.l60.input` | Money | Qualifying property tax paid in 2025 on CT primary residence | `ctdrs.f1040.2025` p.4 Line 60 |
| `ct.sch3.l61.input` | Money | Qualifying property tax paid in 2025 on CT Auto 1 | `ctdrs.f1040.2025` p.4 Line 61 |
| `ct.sch3.l62.input` | Money | Qualifying property tax paid in 2025 on CT Auto 2 (MFJ/QSS only) | `ctdrs.f1040.2025` p.4 Line 62 |
| `ct.use_tax.amount` | Money | Connecticut individual use tax due (Schedule 4, Line 69; `$0` if none) | `ctdrs.f1040.2025` p.1 Line 15, p.4 Sch. 4 |
| `ct.estimated_payments` | Money | 2025 CT estimated tax payments and 2024 overpayment applied | `ctdrs.f1040.2025` p.2 Line 19 |
| `ct.extension_payment` | Money | Payment made with Form CT-1040 EXT | `ctdrs.f1040.2025` p.2 Line 20 |
| `ct.refund.apply_to_estimated_tax` | Money | Overpayment applied to 2026 CT estimated tax | `ctdrs.f1040.2025` p.2 Line 23 |
| `ct.donations.*` | Money | Schedule 5 voluntary contributions to designated charities (Lines 70a–70h) | `ctdrs.f1040.2025` p.2 Line 24a, p.4 Sch. 5 |
| `ct.unsupported.*` | Money / Bool | Explicit boundary triggers (CT-6251 AMT, CT-PE, CT-IT Credit, CT-1040 CRC, complex Sch 1 items, etc.) | `ctdrs.f1040.2025` pp.1–3 |

## Lines

### Schedule 1: Modifications to Federal Adjusted Gross Income (Page 3)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.sch1.l31` | Non-CT state/local bond interest | `ct.sch1.l31.input` | whole dollars | `ctdrs.f1040.2025` p.3 Line 31; `ctdrs.i1040.2025` p.7 |
| `ct.sch1.l32` | Non-CT municipal mutual fund dividends | `ct.sch1.l32.input` | whole dollars | `ctdrs.f1040.2025` p.3 Line 32; `ctdrs.i1040.2025` p.7 |
| `ct.sch1.l33`..`l37` | Complex additions (Form 4972, fiduciary, CT bond loss, § 168(k), 80% § 179, other) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.3 Lines 33–37; `ctdrs.i1040.2025` pp.7–8 |
| `ct.sch1.l38` | Total additions | `ct.sch1.l31 + ct.sch1.l32 + sum(l33..l37)` (transfers to `ct.f1040.l2`) | whole dollars | `ctdrs.f1040.2025` p.3 Line 38 |
| `ct.sch1.l39` | Interest on U.S. government obligations | `max(0, sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) - ct.sch1.l39.excluded)` | whole dollars | `ctdrs.f1040.2025` p.3 Line 39; `ctdrs.i1040.2025` p.8 |
| `ct.sch1.l40` | Exempt mutual fund dividends (U.S. govt) | `ct.sch1.l40.input` | whole dollars | `ctdrs.f1040.2025` p.3 Line 40; `ctdrs.i1040.2025` p.8 |
| `ct.sch1.l41` | Social Security benefit adjustment | If `us.f1040.l11a < threshold` (`$75,000` Single/MFS; `$100,000` MFJ/HoH/QSS): `us.f1040.l6b`. Else `max(0, ws.ssbenefits.l18 - round(25% * min(ws.ssbenefits.l1, B)))`, where `B = ws.ssbenefits.l7` if MFS lived with spouse, else `ws.ssbenefits.l9`. | whole dollars | `ctdrs.f1040.2025` p.3 Line 41; `ctdrs.i1040.2025` pp.8–9, 24 |
| `ct.sch1.l42` | Refunds of state and local income taxes | `us.sch1.l1` | whole dollars | `ctdrs.f1040.2025` p.3 Line 42; `ctdrs.i1040.2025` p.9 |
| `ct.sch1.l43` | Tier 1 and Tier 2 railroad retirement | `ct.sch1.l43.input` | whole dollars | `ctdrs.f1040.2025` p.3 Line 43; `ctdrs.i1040.2025` p.9 |
| `ct.sch1.l44` | Military retirement pay | `ct.sch1.l44.input` (capped at `us.f1040.l5b`) | whole dollars | `ctdrs.f1040.2025` p.3 Line 44; `ctdrs.i1040.2025` p.9 |
| `ct.sch1.l45` | 50% CT Teachers' Retirement System | When teachers' pension is not fully claimed on `l48b` (e.g., FAGI >= phaseout start or partial phaseout where `50%` exceeds `l48b` phaseout factor): `round(50% * ct.sch1.l45.input)`; `$0` if full teachers' pension is claimed via `l48b` (no double benefit) | whole dollars | `ctdrs.f1040.2025` p.3 Line 45; `ctdrs.i1040.2025` pp.9–10 |
| `ct.sch1.l46`..`l47` | Fiduciary adjustment / CT bond gain | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.3 Lines 46–47 |
| `ct.sch1.l48` | CHET 529 contributions | `min(ct.sch1.l48.input, limit)` (`$5,000` Single/MFS/HoH; `$10,000` MFJ/QSS) | whole dollars | `ctdrs.f1040.2025` p.3 Line 48; `ctdrs.i1040.2025` p.9 |
| `ct.sch1.l48a` | 25% of prior-year § 168(k) addback | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.3 Line 48a |
| `ct.sch1.l48b` | Pension or annuity income | `round((eligible_pension + round(75% * eligible_ira)) * phaseout_decimal)` where `eligible_pension = max(0, us.f1040.l5b - l44 - l43_in_5b - (teachers_if_on_l45))`, `eligible_ira = max(0, us.f1040.l4b - roth_excluded)`, and `phaseout_decimal` comes from the p.25 table (`1.00` down to `0`). | whole dollars | `ctdrs.f1040.2025` p.3 Line 48b; `ctdrs.i1040.2025` pp.10, 24–25 |
| `ct.sch1.l48c` | Ch. 420f/420h business expenses | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.3 Line 48c |
| `ct.sch1.l48d` | ABLE account contributions | `min(ct.sch1.l48d.input, limit)` (`$5,000` Single/MFS/HoH; `$10,000` MFJ/QSS) | whole dollars | `ctdrs.f1040.2025` p.3 Line 48d; `ctdrs.i1040.2025` p.10 |
| `ct.sch1.l49` | Other subtractions | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.3 Line 49; `ctdrs.i1040.2025` pp.10–11 |
| `ct.sch1.l50` | Total subtractions | `sum(ct.sch1.l39..l49)` (transfers to `ct.f1040.l4`) | whole dollars | `ctdrs.f1040.2025` p.3 Line 50 |

### Tax Calculation Schedule (Form CT-1040 TCS)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.tcs.l1` | Connecticut AGI | `ct.f1040.l5` | whole dollars | `ctdrs.tcs.2025` p.1 Line 1 |
| `ct.tcs.l2` | Personal exemption (Table A) | `Table A(filing_status, ct.tcs.l1)`: max `$15k` Single, `$24k` MFJ/QSS, `$12k` MFS, `$19k` HoH; reduced `$1,000` per `$1,000` (or fraction) above `$30k/$48k/$24k/$38k`, `$0` above `$44k/$71k/$35k/$56k`. | whole dollars | `ctdrs.tcs.2025` p.1 Line 2 & Table A; CGS § 12-702 |
| `ct.tcs.l3` | Connecticut Taxable Income | `max(0, ct.tcs.l1 - ct.tcs.l2)` | whole dollars | `ctdrs.tcs.2025` p.1 Line 3 |
| `ct.tcs.l4` | Initial Tax Calculation (Table B) | `round(eval_brackets(ct.tcs.l3, params.tax_brackets[status]))` (`2.00%`, `4.5%`, `5.5%`, `6.0%`, `6.5%`, `6.9%`, `6.99%`) | whole dollars | `ctdrs.tcs.2025` p.2 Table B; CGS § 12-700 |
| `ct.tcs.l5` | 2% Tax Rate Phase-Out Add-Back (Table C) | `Table C(filing_status, ct.tcs.l1)`: `$0` if `<= $56.5k/$100.5k/$50.25k/$78.5k`; stepped add-back up to `$250` (Single/MFS), `$500` (MFJ/QSS), `$400` (HoH) | whole dollars | `ctdrs.tcs.2025` p.3 Table C; CGS § 12-700(a)(10) |
| `ct.tcs.l6` | Tax Recapture (Table D) | `Table D(filing_status, ct.tcs.l1)`: statutory high-earner benefit recapture up to `$3,400` (Single/MFS), `$6,800` (MFJ/QSS), `$5,320` (HoH) | whole dollars | `ctdrs.tcs.2025` p.4 Table D; CGS § 12-700(a)(10) |
| `ct.tcs.l7` | Subtotal tax before personal credit | `ct.tcs.l4 + ct.tcs.l5 + ct.tcs.l6` | whole dollars | `ctdrs.tcs.2025` p.1 Line 7 |
| `ct.tcs.l8` | Personal Tax Credit decimal (Table E) | `Table E(filing_status, ct.tcs.l1)`: `.75` down to `.00` | 2 decimals | `ctdrs.tcs.2025` p.5 Table E; CGS § 12-703 |
| `ct.tcs.l9` | Personal Tax Credit amount | `round(ct.tcs.l7 * ct.tcs.l8)` | whole dollars | `ctdrs.tcs.2025` p.1 Line 9 |
| `ct.tcs.l10` | Connecticut Income Tax | `max(0, ct.tcs.l7 - ct.tcs.l9)` (transfers to `ct.f1040.l6`) | whole dollars | `ctdrs.tcs.2025` p.1 Line 10 |

### Schedule 3: Property Tax Credit (Page 4) & Schedule CT-EITC

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.sch3.l60` | Primary residence property tax paid | `ct.sch3.l60.input` | whole dollars | `ctdrs.f1040.2025` p.4 Line 60 |
| `ct.sch3.l61` | Auto 1 property tax paid | `ct.sch3.l61.input` | whole dollars | `ctdrs.f1040.2025` p.4 Line 61 |
| `ct.sch3.l62` | Auto 2 property tax paid | `ct.sch3.l62.input` if `mfj` or `qss`, else `$0` | whole dollars | `ctdrs.f1040.2025` p.4 Line 62; `ctdrs.i1040.2025` p.14 |
| `ct.sch3.l63` | Total property tax paid | `l60 + l61 + l62` | whole dollars | `ctdrs.f1040.2025` p.4 Line 63 |
| `ct.sch3.l64` | Maximum property tax credit allowed | `$300` | whole dollars | `ctdrs.f1040.2025` p.4 Line 64 |
| `ct.sch3.l65` | Lesser of Line 63 or Line 64 | `min(ct.sch3.l63, $300)` | whole dollars | `ctdrs.f1040.2025` p.4 Line 65 |
| `ct.sch3.l66` | Property tax credit phaseout decimal | `0`, `.15`, `.30`, `.45`, `.60`, `.75`, `.90`, or `1.00` from Property Tax Credit Table | 2 decimals | `ctdrs.i1040.2025` p.27 |
| `ct.sch3.l67` | Phaseout reduction amount | `round(ct.sch3.l65 * ct.sch3.l66)` | whole dollars | `ctdrs.f1040.2025` p.4 Line 67 |
| `ct.sch3.l68` | Property Tax Credit | If `ct.f1040.l10 == $0`: `$0`; else `min(ct.f1040.l10, max(0, ct.sch3.l65 - ct.sch3.l67))` (transfers to `ct.f1040.l11`) | whole dollars | `ctdrs.f1040.2025` p.4 Line 68; `ctdrs.i1040.2025` pp.2, 14–15 |
| `ct.cteitc.l8` | Federal EIC claimed | `us.f1040.l27a` (if investment income `<= $11,950` and valid SSNs) | whole dollars | `ctdrs.eitc.2025` p.2 Line 8 |
| `ct.cteitc.l10` | 40% of Federal EIC | `round(ct.cteitc.l8 * 40%)` (zero if disallowed) | whole dollars | `ctdrs.eitc.2025` p.2 Lines 9–10 |
| `ct.cteitc.l15a` | Qualifying child EITC expansion | `$250` if `ct.cteitc.l8 > $0` and `us.eic.qualifying_children >= 1`, else `$0` | whole dollars | `ctdrs.eitc.2025` p.2 Line 15a; `ctdrs.i1040.2025` pp.3, 17 |
| `ct.cteitc.l16` | Total Connecticut EITC | `ct.cteitc.l10 + ct.cteitc.l15a` (transfers to `ct.f1040.l20a`) | whole dollars | `ctdrs.eitc.2025` p.2 Line 16 |

### Form CT-1040: Main Return (Pages 1–2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ct.f1040.l1` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | `ctdrs.f1040.2025` p.1 Line 1 |
| `ct.f1040.l2` | Additions to federal AGI | `ct.sch1.l38` | whole dollars | `ctdrs.f1040.2025` p.1 Line 2 |
| `ct.f1040.l3` | Total | `ct.f1040.l1 + ct.f1040.l2` | whole dollars | `ctdrs.f1040.2025` p.1 Line 3 |
| `ct.f1040.l4` | Subtractions from federal AGI | `ct.sch1.l50` | whole dollars | `ctdrs.f1040.2025` p.1 Line 4 |
| `ct.f1040.l5` | Connecticut adjusted gross income | `ct.f1040.l3 - ct.f1040.l4` | whole dollars | `ctdrs.f1040.2025` p.1 Line 5 |
| `ct.f1040.l6` | Income tax | `ct.tcs.l10` (`$0` if `ct.f1040.l5 <= exemption_max`) | whole dollars | `ctdrs.f1040.2025` p.1 Line 6; `ctdrs.i1040.2025` p.2 |
| `ct.f1040.l7` | Credit for taxes paid to other jurisdictions | `$0` in Tier 1 (`Unsupported` if `ct.other_state_credit_claimed`) | whole dollars | `ctdrs.f1040.2025` p.1 Line 7 |
| `ct.f1040.l8` | Tax after other-state credit | `max(0, ct.f1040.l6 - ct.f1040.l7)` | whole dollars | `ctdrs.f1040.2025` p.1 Line 8 |
| `ct.f1040.l9` | Connecticut alternative minimum tax | `$0` in Tier 1 (`Unsupported` if federal AMT > 0 or CT-6251 supplied) | whole dollars | `ctdrs.f1040.2025` p.1 Line 9 |
| `ct.f1040.l10` | Total income tax before property credit | `ct.f1040.l8 + ct.f1040.l9` | whole dollars | `ctdrs.f1040.2025` p.1 Line 10 |
| `ct.f1040.l11` | Credit for property taxes paid | `ct.sch3.l68` | whole dollars | `ctdrs.f1040.2025` p.1 Line 11 |
| `ct.f1040.l12` | Tax after property tax credit | `max(0, ct.f1040.l10 - ct.f1040.l11)` | whole dollars | `ctdrs.f1040.2025` p.1 Line 12 |
| `ct.f1040.l13` | Schedule CT-IT Credit | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.1 Line 13 |
| `ct.f1040.l14` | Connecticut income tax | `max(0, ct.f1040.l12 - ct.f1040.l13)` | whole dollars | `ctdrs.f1040.2025` p.1 Line 14 |
| `ct.f1040.l15` | Individual use tax | `ct.use_tax.amount` | whole dollars | `ctdrs.f1040.2025` p.1 Line 15 |
| `ct.f1040.l16` | Total CT income and use tax | `ct.f1040.l14 + ct.f1040.l15` | whole dollars | `ctdrs.f1040.2025` p.1 Line 16 |
| `ct.f1040.l17` | Carry forward from Line 16 | `ct.f1040.l16` | whole dollars | `ctdrs.f1040.2025` p.2 Line 17 |
| `ct.f1040.l18` | Connecticut income tax withheld | `sum(W-2 box17) + sum(1099/W-2G state wh)` where state == `"CT"` | whole dollars | `ctdrs.f1040.2025` p.2 Line 18; `ctdrs.i1040.2025` p.3 |
| `ct.f1040.l19` | 2025 estimated tax payments | `ct.estimated_payments` | whole dollars | `ctdrs.f1040.2025` p.2 Line 19 |
| `ct.f1040.l20` | Payments with Form CT-1040 EXT | `ct.extension_payment` | whole dollars | `ctdrs.f1040.2025` p.2 Line 20 |
| `ct.f1040.l20a` | Connecticut EITC | `ct.cteitc.l16` | whole dollars | `ctdrs.f1040.2025` p.2 Line 20a |
| `ct.f1040.l20b`..`l20d` | Claim of right / PE Tax Credit / Historic Home Credit | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.2 Lines 20b–20d |
| `ct.f1040.l21` | Total payments and refundable credits | `l18 + l19 + l20 + l20a + l20b + l20c + l20d` | whole dollars | `ctdrs.f1040.2025` p.2 Line 21 |
| `ct.f1040.l22` | Overpayment | `max(0, ct.f1040.l21 - ct.f1040.l17)` | whole dollars | `ctdrs.f1040.2025` p.2 Line 22 |
| `ct.f1040.l23` | Apply to 2026 estimated tax | `min(ct.f1040.l22, max(0, ct.refund.apply_to_estimated_tax))` | whole dollars | `ctdrs.f1040.2025` p.2 Line 23 |
| `ct.f1040.l24` | CHET refund contribution | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.2 Line 24 |
| `ct.f1040.l24a` | Designated charity contributions (Sch. 5) | `min(ct.f1040.l22 - ct.f1040.l23, sum(ct.donations.*))` | whole dollars | `ctdrs.f1040.2025` p.2 Line 24a; `ctdrs.i1040.2025` p.4 |
| `ct.f1040.l25` | Refund | `max(0, ct.f1040.l22 - ct.f1040.l23 - ct.f1040.l24 - ct.f1040.l24a)` | whole dollars | `ctdrs.f1040.2025` p.2 Line 25 |
| `ct.f1040.l26` | Tax due | `max(0, ct.f1040.l17 - ct.f1040.l21)` | whole dollars | `ctdrs.f1040.2025` p.2 Line 26 |
| `ct.f1040.l27`..`l29` | Late penalty, late interest, Form CT-2210 | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `ctdrs.f1040.2025` p.2 Lines 27–29 |
| `ct.f1040.l30` | Total amount due | `ct.f1040.l26 + l27 + l28 + l29` | whole dollars | `ctdrs.f1040.2025` p.2 Line 30 |

## Conditions and edge cases

1. **Residency gate (`ct.residency`)**: Form CT-1040 applies ONLY when `ct.residency == "full_year_resident"`. If `ct.residency` is `"part_year_resident"` or `"nonresident"` (or missing/unrecognized), emit `Unsupported` on `["ct.residency"]` because Form CT-1040NR/PY is outside Tier 1 scope (`ctdrs.i1040.2025` p.1).
2. **Other-state tax credit (`ct.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["ct.other_state_credit_claimed"]` (`ctdrs.f1040.2025` p.1 Line 7, p.3 Schedule 2).
3. **Rounding (`ctdrs.f1040.2025` p.1; `ctdrs.tcs.2025` p.2)**: Form CT-1040 is "Whole Dollars Only" (half-away-from-zero rounding at line boundaries, as demonstrated in Table B examples `$112.50 -> $113` and `$1,747.50 -> $1,748`, matching `Money::round_dollars`).
4. **Tax Calculation Schedule vs. Printed Tax Tables (`ctdrs.i1040.2025` p.2)**: For CT AGI `<= $102,000`, taxpayers may look up tax in `2025-income-tax-tables.pdf` (which evaluates the TCS formula at `$50`-wide AGI interval midpoints) or compute exact tax via `Form CT-1040 TCS` / `myconneCT`. Tier 1 implements the exact statutory `Form CT-1040 TCS` pipeline (Tables A–E) across all income levels; note up-to-a-few-dollars midpoint-band variance if comparing against printed `$50`-bracket lookup tables.
5. **2% Rate Phase-Out & Tax Benefit Recapture (`ctdrs.tcs.2025` pp.3–4, Tables C & D; CGS § 12-700(a)(10))**:
   - **Table C (2% Tax Rate Phase-Out Add-Back)**: Following the TY2024 rate cut from 3% to 2% on the first `$10,000`/`$20,000`/`$16,000` bracket, Table C phases out that 2% bracket benefit (formerly the "3% bracket phaseout") by adding up to `$250` (Single/MFS), `$500` (MFJ/QSS), or `$400` (HoH) as CT AGI rises above `$56,500` / `$100,500` / `$50,250` / `$78,500`.
   - **Table D (Tax Benefit Recapture)**: Claws back the lower-bracket rate benefits for higher-income filers in stepped bands starting above `$105,000` (Single/MFS), `$210,000` (MFJ/QSS), and `$168,000` (HoH), plateauing at `$250 / $500 / $400` (`$150k–$200k` Single), `$2,950 / $5,900 / $4,600` (`$345k–$500k` Single), and reaching maximum recapture of `$3,400` (Single/MFS `> $540k`), `$6,800` (MFJ/QSS `> $1.08M`), and `$5,320` (HoH `> $864k`).
6. **Social Security & Pension/Annuity/IRA Subtractions (`ctdrs.i1040.2025` pp.8–10, 24–25)**:
   - Social Security (`Line 41`): 100% of `us.f1040.l6b` if Federal AGI `< $75,000` (Single/MFS) or `< $100,000` (MFJ/HoH/QSS). Above threshold, CT taxes at most `25%` of `min(Net SS, Excess over federal base)`.
   - Pension/Annuity & IRA (`Line 48b`): In TY2025, eligible non-Roth IRA distributions (`1040 Line 4b`) are `75%` eligible (before phaseout) and qualifying pensions/annuities (`1040 Line 5b`, excluding military/RRB) are `100%` eligible, multiplied by the phaseout decimal (`1.00` down to `0` across `$75k–$100k` Single/MFS/HoH and `$100k–$150k` MFJ/QSS).
   - Teachers' Retirement (`Line 45`): `50%` subtraction with no income cap, or `100%` via `Line 48b` if below phaseout, without double counting.
7. **Property Tax Credit (`ctdrs.i1040.2025` pp.14–15, 27)**: Capped at `$300` per return regardless of filing status, nonrefundable against `Line 10` tax, covering primary residence and up to 1 vehicle (2 for MFJ/QSS), and phased out by `15%` per `$10,000` (`$5,000` MFS) above `$49,500` Single / `$70,500` MFJ/QSS / `$35,250` MFS / `$54,500` HoH.
8. **CT EITC (`ctdrs.eitc.2025` pp.1–2)**: `40%` of federal EIC plus `$250` expansion bonus if claiming `>= 1` qualifying child on Schedule EIC (`Line 15a`), refundable, disallowed if investment income `> $11,950`.
9. **State withholding provenance**: Non-zero state withholding on W-2/1099/W-2G with missing state code emits `Unsupported`; withholding for other states is excluded.
10. **Conformance & Scope Gate (`ct.scope`, `t4a-testkit::conformance` Checks 3 & 8)**:
    - **Clean `$0`-income resident baseline (Check 3)**: Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `ct.residency = "full_year_resident"` yields `ct.f1040.l5 = $0`, `ct.tcs.l2 = $15,000` (Single), `ct.f1040.l6 = $0`, `ct.f1040.l16 = $0` (`total_tax == $0`), and zero `Error` or `Unsupported` diagnostics.
    - **Scope gate (`ct.scope`)**: `ct.scope` must read `ct.residency`, `ct.other_state_credit_claimed`, `ct.unsupported.*`, and any out-of-scope Schedule 1/2/CT-6251/CT-PE/CT-IT Credit triggers, emitting `Severity::Unsupported` so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 7 Tier 1 scenarios in `fixtures/states/2025/ct/` are hand-derived from the rules above:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `ct-single-w2.toml` | Single W-2 + Property Tax Credit | Single, W-2 `$60,000` (CT wh `$2,500`), auto property tax `$450` | `l5 = 60000`, `tcs.l4 = 2550`, `tcs.l5 = 25`, `tcs.l9 = 258`, `l6 = 2317`, `sch3.l68 = 210`, `l14 = 2107`, `l25 = 393` |
| `ct-mfj-dependents-eitc.toml` | MFJ + 2 dependents + CT EITC | MFJ, W-2 `$40,000` (CT wh `$800`), 2 kids (`us.f1040.l27a = 5140`) | `l5 = 40000`, `tcs.l2 = 24000`, `tcs.l3 = 16000`, `tcs.l4 = 320`, `tcs.l9 = 112`, `l6 = 208`, `cteitc.l16 = 2306`, `l25 = 2898` |
| `ct-senior-retirement-ss.toml` | Single senior + SS/Pension/IRA phaseout | Age 67, pension `$40,000` (CT wh `$800`), IRA `$10,000`, int `$10,000`, SS `$24,000` (`l6b = 20400`, FAGI `$80,400`) | `sch1.l41 = 14400`, `sch1.l48b = 26125`, `l5 = 39875`, `tcs.l2 = 5000`, `l6 = 1187`, `l26 = 387` |
| `ct-investor-treasury-cg.toml` | Single investor + Treasury + LTCG | W-2 `$80,000` (CT wh `$3,800`), bank int `$1,000`, US Treasury `$4,000`, LTCG `$10,000` | `sch1.l39 = 4000`, `l5 = 91000`, `tcs.l4 = 4255`, `tcs.l5 = 175`, `l6 = 4430`, `l26 = 630` |
| `ct-high-earner-recapture.toml` | High-earner + Table D Recapture | Single, W-2 `$300,000` (CT wh `$18,000`) | `l5 = 300000`, `tcs.l4 = 17450`, `tcs.l5 = 250`, `tcs.l6 = 2050`, `l6 = 19750`, `l26 = 1750` |
| `ct-part-year-unsupported.toml` | Part-year boundary | `ct.residency = "part_year_resident"` | Emits `Unsupported` on `ct.residency` (Form CT-1040NR/PY out of Tier 1 scope) |
| `ct-other-state-credit-unsupported.toml` | Other-state credit boundary | `ct.other_state_credit_claimed = true` | Emits `Unsupported` on `ct.other_state_credit_claimed` (Schedule 2 out of Tier 1 scope) |

## Changes from prior year

- **Rate cut preserved (`ctdrs.tcs.2025` p.2; CGS § 12-700)**: Bottom two bracket rates remain `2.00%` and `4.5%` (reduced in TY2024 from `3%` and `5%`), with Table C reflecting the `2%` phase-out add-back (`$250`/`$500`/`$400`).
- **IRA deduction phase-in (`ctdrs.i1040.2025` pp.10, 24)**: Non-Roth IRA subtraction eligibility increases to `75%` for TY2025 (up from `50%` in TY2024).
- **CT EITC child expansion (`ctdrs.eitc.2025` p.2 Line 15a)**: Adds `$250` expansion credit when claiming at least one qualifying child on Schedule EIC.

## Open questions

- None for Tier 1 full-year resident computation; all tables, thresholds, and formulas are directly verified in `ctdrs.f1040.2025`, `ctdrs.i1040.2025`, `ctdrs.tcs.2025`, and `ctdrs.eitc.2025`.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/ct-2025.toml`):** `cargo xtask fetch-sources --filter ct-2025.toml` verified all `11/11` primary CT-DRS / CT-Legislature sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs/HTMLs & `crates/t4a-states-2025/params/ct.toml`:**
    - Verified Form CT-1040 (`ctdrs.f1040.2025` pp.1–4) line numbers `1`–`30`, Schedule 1 (`31`–`50`), Schedule 2 (`51`–`59`), Schedule 3 (`60`–`68`), Schedule 4 (`69`/`69a`–`69d`), and Schedule 5 (`70`/`70a`–`70h`).
    - Verified Form CT-1040 TCS (`ctdrs.tcs.2025` pp.1–5) Tables A–E across all 5 filing statuses (`single`, `mfj`, `mfs`, `hoh`, `qss`), including programmatic comparison of all `140` Table E personal tax credit rows (`28` tiers × `5` statuses), Table B rates (`2.00%`–`6.99%`), Table C 2% phase-out add-back (`$250`/`$500`/`$400`), and Table D tax recapture (`$3,400`/`$6,800`/`$5,320` max).
    - Verified `ctdrs.i1040.2025` pp.8–10, 14–17, 24–25, 27 and `ctleg.chap229.2025` CGS § 12-701(a)(20)(B)(xxi), (xxii), (xxviii), (xxix): Social Security `$75k`/`$100k` thresholds and `25%` cap; TY2025 `100%` pension / `75%` non-Roth IRA subtraction with `$75k–$99,999` / `$100k–$149,999` phaseout; `$300` Property Tax Credit (`1`/`2` vehicles, `15%` steps); and `ctdrs.eitc.2025` (`40%` federal EIC + `$250` child expansion bonus, `$11,950` investment income cap).
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `ct.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Python full-TCS monotonicity sweep across `$0..$1,200,000` (combining Tables A, B, C, D, and E) confirmed `0` tax dips across all 5 filing statuses (`Check 6`).
    - Confirmed `Check 3` `$0`-income baseline (`ct.f1040.l5 = $0`, `ct.tcs.l2 = $15,000`, `ct.f1040.l16 = $0`) and `Check 8` `ct.scope` (`ct.residency`, `ct.other_state_credit_claimed`, `ct.unsupported.*`).
  - **Fixtures (`fixtures/states/2025/ct/*.toml`):** Re-derived all `7` CT fixtures and ran federal-only `t4a check` (`jurisdictions = ["us"]` + `us.*` facts/expected): `7/7` passed with zero errors and zero unread facts.

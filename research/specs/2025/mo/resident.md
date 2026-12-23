# Form MO-1040: Missouri Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `mo1040`, `moa`, `mowftc` (full-year resident) |
| Sources | `modor.f1040.2025`, `modor.i1040.2025`, `modor.moa.2025`, `modor.taxchart.2025`, `modor.mocr.2025`, `modor.monri.2025`, `modor.moptc.2025`, `modor.mowftc.2025`, `moleg.rsmo143_011.2025`, `moleg.rsmo143_121.2025`, `moleg.rsmo143_124.2025`, `moleg.rsmo143_131.2025`, `moleg.rsmo143_171.2025` |
| Author | Antigravity (W3c-Stage-A-CT-MO-Spec-Author), 2026-11-21 |
| Verifier | Antigravity (W3c-Stage-B-CT-MO-Verifier), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `modor.f1040.2025`, `modor.i1040.2025`, `modor.moa.2025`, `modor.taxchart.2025`, `modor.mocr.2025`, `modor.monri.2025`, `modor.moptc.2025`, `modor.mowftc.2025`, `moleg.rsmo143_011.2025`, `moleg.rsmo143_121.2025`, `moleg.rsmo143_124.2025`, `moleg.rsmo143_131.2025`, `moleg.rsmo143_171.2025`, `crates/t4a-states-2025/params/mo.toml`, Z3 `[tax_brackets]`, conformance readiness (`Check 3` & `Check 8`), and all 7 `mo` fixtures (`t4a check` federal-only `7/7` pass). |
| Scope | Full-year Missouri resident monetary core on Form MO-1040 and Form MO-A (Tier 1): federal AGI starting point (`us.f1040.l11a`) with `12 CSR 10-2.710` `$0` floor on negative FAGI and Married Filing Combined (`Y`/`S`) income split + percentage proration (`l7Y`/`l7S`), Form MO-A Part 1 primary additions (non-Missouri state/local bond interest `l1`) and subtractions (U.S. government obligation interest `l8`, state income tax refund `l9`, military retirement benefits `l10`, Tier I/II railroad retirement `l11`, MOST 529 contributions `l12` up to `$8,000`/`$16,000`, ABLE contributions `l15` up to `$8,000`/`$16,000`, and TY2025 100% Capital Gain subtraction `l18`), Form MO-A Part 3 pension and Social Security exemptions (100% Social Security at age 62+ or SSDI with no MAGI limit, public pension up to `$47,633` minus SS exemption with no MAGI limit, private pension up to `$6,000`/spouse phased out dollar-for-dollar above `$25k/$32k/$16k` of `MO AGI - taxable SS`), Federal Income Tax Deduction (`l9`–`l13`, `35%/25%/15%/5%/0%` by Line 6 MO AGI, capped at `$5,000` individual / `$10,000` combined), Missouri Standard Deduction (`$15,750/$23,625/$31,500` + age 65+/blind additions matching `us.f1040.l12e`) or MO-A Part 2 Missouri Itemized Deductions (FICA SS/RR/Medicare/SE taxes added, net state/local income taxes subtracted), `$1,400` HoH/Qualifying Widow(er) additional exemption (`l15`), TY2025 progressive tax brackets (`0%` up to `$1,313`, `2.0%`..`4.7%` over `$9,191`) applied separately to `l29Y` and `l29S`, Form MO-WFTC Missouri Working Family Tax Credit (`20%` of federal EIC, nonrefundable, `$4,400` investment income cap), Missouri W-2 and 1099/W-2G withholding (`Box 15 == "MO"`), estimated/extension payments, and tax due / overpayment / refund / apply-to-2026. Explicitly unsupported (must emit `Unsupported` diagnostic): part-year resident or nonresident (`mo.residency != "full_year_resident"`, Form MO-NRI), credit for income taxes paid to other states (`mo.other_state_credit_claimed`, Form MO-CR), St. Louis or Kansas City municipal earnings tax (`mo.local_tax_applicable`, Form E-1 / RD-109), Missouri Property Tax Credit (`Form MO-PTC` / `MO-PTS`, Line 43), Miscellaneous Tax Credits (`Form MO-TC`, Line 42), Lines 16–24 special deductions (long-term care insurance `l16`, health care sharing `l17`, active/inactive military `l18`/`l19`, beginning farmer `l21`, foster parent `l24`), enterprise/rural empowerment zone (`l28`), lump-sum/LIHC recapture tax (`l34`), MO-A complex items (partnership/fiduciary/S-corp/NOL/529-ABLE nonqualified/food pantry `l2`–`l6`, `l11` non-RRB items, Form 5695 health insurance `l13`, depreciation `l14`, ag disaster `l16`, 20% MO business income deduction `l17`), MOST 529 refund deposit (`l52`), and MO-2210 penalty (`l55`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mo.taxpayer.name.first` | String | Taxpayer first name | `modor.f1040.2025` p.1 |
| `mo.taxpayer.name.middle_initial` | String | Taxpayer middle initial | `modor.f1040.2025` p.1 |
| `mo.taxpayer.name.last` | String | Taxpayer last name | `modor.f1040.2025` p.1 |
| `mo.taxpayer.ssn` | String | Taxpayer SSN | `modor.f1040.2025` p.1 |
| `mo.spouse.name.first` | String | Spouse first name (if combined) | `modor.f1040.2025` p.1 |
| `mo.spouse.name.last` | String | Spouse last name | `modor.f1040.2025` p.1 |
| `mo.spouse.ssn` | String | Spouse SSN | `modor.f1040.2025` p.1 |
| `mo.taxpayer.street` | String | Present address | `modor.f1040.2025` p.1 |
| `mo.taxpayer.city` | String | City, town, or post office | `modor.f1040.2025` p.1 |
| `mo.taxpayer.state` | String | State | `modor.f1040.2025` p.1 |
| `mo.taxpayer.zip` | String | ZIP code | `modor.f1040.2025` p.1 |
| `mo.taxpayer.county` | String | County of residence | `modor.f1040.2025` p.1 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj` (Married Filing Combined), `mfs`, `hoh`, `qss` (Qualifying Widow(er)) | `modor.i1040.2025` p.6 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 62+ for SS exemption; age 65+ for std. ded.) | `modor.i1040.2025` pp.6, 8, 17 |
| `us.spouse.dob` | Date | Spouse date of birth | `modor.i1040.2025` pp.6, 8, 17 |
| `us.taxpayer.is_blind` | Boolean | Taxpayer blind (additional standard deduction) | `modor.i1040.2025` pp.6, 8 |
| `us.spouse.is_blind` | Boolean | Spouse blind (additional standard deduction) | `modor.i1040.2025` pp.6, 8 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Claimed as a dependent (MO-1040 checkbox; disqualifies MO-WFTC) | `modor.i1040.2025` p.6; `modor.mowftc.2025` p.1 |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes (mandatory itemizing on MO) | `modor.i1040.2025` p.8 |
| `us.taxpayer.is_dual_status` | Boolean | Dual-status nonresident alien (mandatory itemizing on MO) | `modor.i1040.2025` p.8 |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemizes on federal Schedule A | `modor.i1040.2025` pp.8, 16 |
| `us.f1040.l2a` | Money | Tax-exempt interest (MO-WFTC investment income test) | `modor.mowftc.2025` p.2 |
| `us.f1040.l2b` | Money | Taxable interest (MO-WFTC investment income test) | `modor.mowftc.2025` p.2 |
| `us.f1040.l3b` | Money | Ordinary dividends (MO-WFTC investment income test) | `modor.mowftc.2025` p.2 |
| `us.f1040.l4b` | Money | Taxable IRA distributions | `modor.moa.2025` p.3 |
| `us.f1040.l5b` | Money | Taxable pensions and annuities | `modor.moa.2025` p.3 |
| `us.f1040.l6a` | Money | Gross Social Security benefits (used to allocate `l6b` between Y/S) | `modor.i1040.2025` p.17 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits | `modor.moa.2025` p.3 |
| `us.f1040.l7a` | Money | Capital gain or (loss) (MO-A Line 18 subtraction; MO-WFTC test) | `modor.moa.2025` p.2; `modor.i1040.2025` p.16 |
| `us.f1040.l11a` | Money | Federal adjusted gross income | `modor.f1040.2025` p.2 Line 1 |
| `us.f1040.l12e` | Money | Federal standard deduction or Schedule A itemized deductions | `modor.i1040.2025` pp.8, 16 |
| `us.f1040.l22` | Money | Federal tax from Form 1040 Line 22 | `modor.i1040.2025` p.7 Line 9 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (EIC) | `modor.i1040.2025` p.7 Line 9; `modor.mowftc.2025` p.1 |
| `us.f1040.l29` | Money | Refundable education credit (Form 8863, subtracted from Line 22) | `modor.i1040.2025` p.7 Line 9 |
| `us.sch1.l1` | Money | State/local income tax refund included in federal AGI | `modor.i1040.2025` p.14 Line 9 |
| `us.sch2.*`, `us.sch3.*` | Money | Federal Schedule 2/3 other taxes & credits for Lines 9–10 | `modor.i1040.2025` p.7 |
| `us.scha.l5a`, `l5d`, `l5e`, `l17` | Money | Federal Schedule A SALT & itemized totals (MO-A Part 2) | `modor.i1040.2025` p.16 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.owner` | Enum | `taxpayer` (`Y`) or `spouse` (`S`) for combined split | `modor.i1040.2025` p.7 |
| `us.w2.*.box4` | Money | Social Security tax withheld (MO-A Part 2 Lines 2–3, up to `$10,918`/spouse) | `modor.i1040.2025` p.16 |
| `us.w2.*.box6` | Money | Medicare tax withheld (MO-A Part 2 Line 6) | `modor.i1040.2025` p.16 |
| `us.w2.*.box15` | String | State postal code (`"MO"` for Missouri) | `modor.i1040.2025` pp.10, 21 |
| `us.w2.*.box17` | Money | Missouri income tax withheld | `modor.f1040.2025` p.3 Line 37 |
| `us.w2.*.box19` | Money | Local earnings tax withheld (St. Louis / Kansas City — triggers local tax check) | `modor.i1040.2025` pp.10, 16, 21 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `modor.i1040.2025` p.13 Line 8 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `modor.i1040.2025` p.13 Line 8 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding where state == `"MO"` | `modor.i1040.2025` p.10 Line 37 |

### Missouri State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mo.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `modor.i1040.2025` pp.4–5; `register_tier1_resident_interview` |
| `mo.other_state_credit_claimed` | Boolean | Claiming Form MO-CR credit for income taxes paid to other states | `modor.f1040.2025` p.3 Line 31; `modor.mocr.2025` |
| `mo.local_tax_applicable` | Boolean | Taxpayer lived or worked in St. Louis or Kansas City (1% municipal earnings tax) | `modor.i1040.2025` pp.10, 16, 21 |
| `mo.f1040.l1y.input` / `l1s.input` | Money | Optional explicit Y/S federal AGI split override (otherwise auto-allocated by document owner) | `modor.i1040.2025` p.7 |
| `mo.moa.l1.input` | Money | Non-Missouri state and local bond interest (net of expenses > `$500`) | `modor.i1040.2025` p.12 Line 1 |
| `mo.moa.l8.excluded` | Money | Non-exempt portion of `1099-int.*.box3` (e.g., FNMA/GNMA) or related expenses > `$500` | `modor.i1040.2025` p.13 Line 8 |
| `mo.moa.l10.input` | Money | Military retirement benefits included in `1040 Line 5b` | `modor.i1040.2025` p.14 Line 10 |
| `mo.moa.l11.rrb` | Money | Tier I / Tier II railroad retirement benefits included in FAGI | `modor.i1040.2025` p.14 Line 11 |
| `mo.moa.l12.input` | Money | Qualified 529 (MOST) contributions | `modor.i1040.2025` p.15 Line 12 |
| `mo.moa.l15.input` | Money | Qualified ABLE account contributions | `modor.i1040.2025` p.15 Line 15 |
| `mo.moa.p3.public_pension.taxpayer` / `.spouse` | Money | Public pension (federal/state/local government, excl. military/RRB) included in `1040 Line 5b` | `modor.moa.2025` p.3; `modor.i1040.2025` p.17 |
| `mo.moa.p3.private_pension.taxpayer` / `.spouse` | Money | Private pension/annuity/IRA/401(k) included in `1040 Lines 4b + 5b` | `modor.moa.2025` p.3; `modor.i1040.2025` p.17 |
| `mo.moa.p3.ss_disability.taxpayer` / `.spouse` | Money | Taxable SSDI benefits for individuals under age 62 | `modor.moa.2025` p.3; `modor.i1040.2025` p.17 |
| `mo.estimated_payments` | Money | 2025 MO estimated tax payments and 2024 overpayment applied | `modor.f1040.2025` p.3 Line 38 |
| `mo.extension_payment` | Money | Payment made with Form MO-60 | `modor.f1040.2025` p.3 Line 41 |
| `mo.refund.apply_to_estimated_tax` | Money | Overpayment applied to 2026 estimated tax | `modor.f1040.2025` p.4 Line 50 |
| `mo.donations.*` | Money | Trust fund donations (`Lines 51a–51n`) | `modor.f1040.2025` p.4 Line 51 |
| `mo.unsupported.*` | Money / Bool | Explicit boundary triggers (MO-PTC, MO-TC, Lines 16–24, 28, 34, MO-2210, etc.) | `modor.f1040.2025` pp.2–4 |

## Lines

### Form MO-A Part 1: Missouri Modifications to Federal AGI (Page 1–2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mo.moa.p1.l1.y` / `.s` | Non-Missouri state/local bond interest | `mo.moa.l1.input` (split Y/S) | whole dollars | `modor.moa.2025` p.1 Line 1; `modor.i1040.2025` p.12 |
| `mo.moa.p1.l2`..`l6` | Complex additions (PTE/fiduciary/NOL, 529/ABLE nonqual, food pantry, NR prop tax) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.moa.2025` p.1 Lines 2–6; `modor.i1040.2025` p.13 |
| `mo.moa.p1.l7.y` / `.s` | Total additions | `sum(l1..l6)` per column (transfers to `mo.f1040.l2y` / `.l2s`) | whole dollars | `modor.moa.2025` p.1 Line 7 |
| `mo.moa.p1.l8.y` / `.s` | Exempt U.S. government obligations | `max(0, sum(1099-int.*.box3) + sum(1099-oid.*.box8) - mo.moa.l8.excluded)` per owner | whole dollars | `modor.moa.2025` p.1 Line 8; `modor.i1040.2025` p.13 |
| `mo.moa.p1.l9.y` / `.s` | State income tax refund | `us.sch1.l1` | whole dollars | `modor.moa.2025` p.1 Line 9; `modor.i1040.2025` p.14 |
| `mo.moa.p1.l10.y` / `.s` | Military retirement benefits | `mo.moa.l10.input` | whole dollars | `modor.moa.2025` p.1 Line 10; `modor.i1040.2025` p.14 |
| `mo.moa.p1.l11.y` / `.s` | Railroad retirement benefits (and complex) | `mo.moa.l11.rrb` (`Unsupported` if other Part 1 Line 11 subtractions claimed) | whole dollars | `modor.moa.2025` p.1 Line 11; `modor.i1040.2025` pp.14–15 |
| `mo.moa.p1.l12.y` / `.s` | Qualified 529 (MOST) contributions | `min(mo.moa.l12.input, limit)` (`$8,000` individual / `$16,000` combined) | whole dollars | `modor.moa.2025` p.1 Line 12; `modor.i1040.2025` p.15 |
| `mo.moa.p1.l13`..`l14`, `l16`..`l17` | Health ins (5695), depreciation, ag disaster, 20% business deduction | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.moa.2025` pp.1–2 Lines 13–14, 16–17 |
| `mo.moa.p1.l15.y` / `.s` | Qualified ABLE contributions | `min(mo.moa.l15.input, limit)` (`$8,000` individual / `$16,000` combined) | whole dollars | `modor.moa.2025` p.2 Line 15; `modor.i1040.2025` p.15 |
| `mo.moa.p1.l18.y` / `.s` | Capital Gain subtraction (TY2025) | `max(0, us.f1040.l7a)` (100% of positive federal capital gain; `$0` if negative) | whole dollars | `modor.moa.2025` p.2 Line 18; `modor.i1040.2025` p.16 |
| `mo.moa.p1.l19.y` / `.s` | Total subtractions | `sum(l8..l18)` per column (transfers to `mo.f1040.l4y` / `.l4s`) | whole dollars | `modor.moa.2025` p.2 Line 19 |

### Form MO-A Part 3: Pension and Social Security / SSDI Exemption (Page 3)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mo.moa.p3.c.l3y` / `.l3s` | Social Security / SSDI exemption | `taxable_ss` for each spouse age 62+ by Dec 31 (or any age if SSDI); no MAGI limit in TY2025 | whole dollars | `modor.moa.2025` p.3 Sec. C; RSMo § 143.124 |
| `mo.moa.p3.c.l4` | Total SS / SSDI exemption | `mo.moa.p3.c.l3y + mo.moa.p3.c.l3s` | whole dollars | `modor.moa.2025` p.3 Sec. C Line 4 |
| `mo.moa.p3.a.l4y` / `.l4s` | Public pension exemption per spouse | `max(0, min(public_pension, $47,633) - mo.moa.p3.c.l3y/s)`; no MAGI limit in TY2025 | whole dollars | `modor.moa.2025` p.3 Sec. A; RSMo § 143.124 |
| `mo.moa.p3.a.l5` | Total public pension exemption | `mo.moa.p3.a.l4y + mo.moa.p3.a.l4s` | whole dollars | `modor.moa.2025` p.3 Sec. A Line 5 |
| `mo.moa.p3.b.l3` | MAGI for private pension | `max(0, mo.f1040.l6 - us.f1040.l6b)` | whole dollars | `modor.moa.2025` p.3 Sec. B Lines 1–3 |
| `mo.moa.p3.b.l5` | Excess over MAGI threshold | `max(0, mo.moa.p3.b.l3 - threshold)` (`$25k` Single/HoH/QW; `$32k` MFC; `$16k` MFS) | whole dollars | `modor.moa.2025` p.3 Sec. B Lines 4–5 |
| `mo.moa.p3.b.l8` | Private pension base | `min(private_y, $6,000) + min(private_s, $6,000)` | whole dollars | `modor.moa.2025` p.3 Sec. B Lines 6–8 |
| `mo.moa.p3.b.l9` | Total private pension exemption | `max(0, mo.moa.p3.b.l8 - mo.moa.p3.b.l5)` | whole dollars | `modor.moa.2025` p.3 Sec. B Line 9 |
| `mo.moa.p3.d` | Total pension & SS exemption | `mo.moa.p3.a.l5 + mo.moa.p3.b.l9 + mo.moa.p3.c.l4` (transfers to `mo.f1040.l8`) | whole dollars | `modor.moa.2025` p.3 Sec. D |

### Form MO-1040: Income, Deductions, Tax, and Refund / Due

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mo.f1040.l1y` / `.l1s` | Federal AGI (Yourself / Spouse) | `max(0, fagi_y)` and `max(0, fagi_s)` per `12 CSR 10-2.710` (for non-MFC, `l1s = $0` and `l1y = max(0, us.f1040.l11a)`; for MFC when optional `l1y.input`/`l1s.input` are unset, auto-allocate from document `owner` and default cleanly to `$0` / `$0` on a `$0`-income baseline) | whole dollars | `modor.f1040.2025` p.2 Line 1; `modor.i1040.2025` pp.6–7 |
| `mo.f1040.l2y` / `.l2s` | Total additions | `mo.moa.p1.l7.y` / `.s` | whole dollars | `modor.f1040.2025` p.2 Line 2 |
| `mo.f1040.l3y` / `.l3s` | Total income | `l1 + l2` per column | whole dollars | `modor.f1040.2025` p.2 Line 3 |
| `mo.f1040.l4y` / `.l4s` | Total subtractions | `mo.moa.p1.l19.y` / `.s` | whole dollars | `modor.f1040.2025` p.2 Line 4 |
| `mo.f1040.l5y` / `.l5s` | Missouri AGI per spouse | `l3 - l4` per column | whole dollars | `modor.f1040.2025` p.2 Line 5 |
| `mo.f1040.l6` | Total Missouri AGI | `mo.f1040.l5y + mo.f1040.l5s` | whole dollars | `modor.f1040.2025` p.2 Line 6 |
| `mo.f1040.l7y` / `.l7s` | Income percentages | `100%` / `0%` if `single`/`hoh`/`mfs`/`qss`, or `l6 <= 0` (`$0` baseline), or `l5s <= 0 && l5y > 0`; `0%` / `100%` if `l5y <= 0 && l5s > 0`; else `round(l5y / l6 * 100%)` and `100% - l7y` | integer % | `modor.f1040.2025` p.2 Line 7; `modor.i1040.2025` p.7 |
| `mo.f1040.l8` | Pension and Social Security exemption | `mo.moa.p3.d` | whole dollars | `modor.f1040.2025` p.2 Line 8 |
| `mo.f1040.l9` | Tax from federal return | `max(0, us.f1040.l22 - us.f1040.l27a - us.f1040.l29 - sch2_p1_l3 - sch3_p2_l9)` | whole dollars | `modor.f1040.2025` p.2 Line 9; `modor.i1040.2025` p.7 |
| `mo.f1040.l10` | Other tax from federal return | `sch2_p1_l3 + sch2_p2_l8_14_15_recap + sch3_p1_l1` | whole dollars | `modor.f1040.2025` p.2 Line 10; `modor.i1040.2025` p.7 |
| `mo.f1040.l11` | Total tax from federal return | `mo.f1040.l9 + mo.f1040.l10` | whole dollars | `modor.f1040.2025` p.2 Line 11 |
| `mo.f1040.l12` | Federal tax percentage | Based on `mo.f1040.l6`: `35%` (`<= $25k`), `25%` (`$25,001–$50k`), `15%` (`$50,001–$100k`), `5%` (`$100,001–$125k`), `0%` (`>= $125,001`) | integer % | `modor.f1040.2025` p.2 Line 12; RSMo § 143.171 |
| `mo.f1040.l13` | Federal income tax deduction | `min(round(mo.f1040.l11 * mo.f1040.l12), cap)` (`$5,000` individual; `$10,000` MFC) | whole dollars | `modor.f1040.2025` p.2 Line 13; `modor.i1040.2025` p.8 |
| `mo.f1040.l14` | Standard or itemized deductions | If `!us.f1040.itemizes`: `us.f1040.l12e` (`$15,750/$23,625/$31,500` + age/blind `$2,000/$1,600`, dependent rules); else `max(std_ded, mo_itemized)` (or `mo_itemized` if mandatory federal itemizer) | whole dollars | `modor.f1040.2025` p.2 Line 14; `modor.i1040.2025` pp.8, 16; RSMo § 143.131 |
| `mo.f1040.l15` | Additional HoH / QW exemption | `$1,400` if `us.filing_status` is `hoh` or `qss`, else `$0` | whole dollars | `modor.f1040.2025` p.2 Line 15; `modor.i1040.2025` p.8 |
| `mo.f1040.l16`..`l24` | LTC, health sharing, military, beginning farmer, foster parent | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` pp.2–3 Lines 16–24 |
| `mo.f1040.l25` | Total deductions | `l8 + sum(l13..l24)` | whole dollars | `modor.f1040.2025` p.3 Line 25 |
| `mo.f1040.l26` | Subtotal | `max(0, mo.f1040.l6 - mo.f1040.l25)` | whole dollars | `modor.f1040.2025` p.3 Line 26 |
| `mo.f1040.l27y` / `.l27s` | Allocated subtotal | `round(mo.f1040.l26 * l7y)` and `mo.f1040.l26 - l27y` (if non-MFC, `l27y = l26, l27s = $0`) | whole dollars | `modor.f1040.2025` p.3 Line 27 |
| `mo.f1040.l28y` / `.l28s` | Enterprise / rural empowerment zone | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` p.3 Line 28 |
| `mo.f1040.l29y` / `.l29s` | Missouri taxable income | `max(0, l27 - l28)` per spouse | whole dollars | `modor.f1040.2025` p.3 Line 29 |
| `mo.f1040.l30y` / `.l30s` | Missouri tax | `round(eval_brackets(l29, params.tax_brackets))` per spouse (`0%` `<= $1,313`, `2.0%`..`4.7%` `> $9,191`) | whole dollars | `modor.f1040.2025` p.3 Line 30; `modor.taxchart.2025` |
| `mo.f1040.l31y` / `.l31s` | Resident credit (Form MO-CR) | `$0` in Tier 1 (`Unsupported` if `mo.other_state_credit_claimed`) | whole dollars | `modor.f1040.2025` p.3 Line 31 |
| `mo.f1040.l32y` / `.l32s` | Missouri income percentage (Form MO-NRI) | `100%` in Tier 1 (`Unsupported` if `mo.residency != "full_year_resident"`) | integer % | `modor.f1040.2025` p.3 Line 32 |
| `mo.f1040.l33y` / `.l33s` | Balance | `max(0, l30 - l31)` per spouse | whole dollars | `modor.f1040.2025` p.3 Line 33 |
| `mo.f1040.l34y` / `.l34s` | Lump sum / LIHC recapture | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` p.3 Line 34 |
| `mo.f1040.l35y` / `.l35s` | Subtotal tax per spouse | `l33 + l34` per spouse | whole dollars | `modor.f1040.2025` p.3 Line 35 |
| `mo.f1040.l36` | Total Tax | `mo.f1040.l35y + mo.f1040.l35s` | whole dollars | `modor.f1040.2025` p.3 Line 36 |
| `mo.f1040.l37` | Missouri tax withheld | `sum(W-2 box17) + sum(1099/W-2G state wh)` where state == `"MO"` (excludes city earnings tax) | whole dollars | `modor.f1040.2025` p.3 Line 37; `modor.i1040.2025` p.10 |
| `mo.f1040.l38` | 2025 estimated tax payments | `mo.estimated_payments` | whole dollars | `modor.f1040.2025` p.3 Line 38 |
| `mo.f1040.l39`..`l40` | NR partner/S-corp / entertainer payments | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` p.3 Lines 39–40 |
| `mo.f1040.l41` | Extension payment (Form MO-60) | `mo.extension_payment` | whole dollars | `modor.f1040.2025` p.3 Line 41 |
| `mo.f1040.l42`..`l43` | Misc credits (MO-TC) / Property tax credit (MO-PTS) | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` p.3 Lines 42–43 |
| `mo.f1040.l44` | Missouri Working Family Tax Credit | If not MFS, not dependent, and `inv_income <= $4,400`: `min(round(20% * us.f1040.l27a), max(0, l36 - (l42 + l43)))`, else `$0` | whole dollars | `modor.f1040.2025` p.3 Line 44; `modor.mowftc.2025` |
| `mo.f1040.l45` | Total payments and credits | `sum(l37..l44)` | whole dollars | `modor.f1040.2025` p.3 Line 45 |
| `mo.f1040.l49` | Overpayment | `max(0, mo.f1040.l45 - mo.f1040.l36)` | whole dollars | `modor.f1040.2025` p.4 Line 49 |
| `mo.f1040.l50` | Apply to 2026 estimated tax | `min(mo.f1040.l49, max(0, mo.refund.apply_to_estimated_tax))` | whole dollars | `modor.f1040.2025` p.4 Line 50 |
| `mo.f1040.l51` | Trust fund donations | `min(mo.f1040.l49 - l50, sum(mo.donations.*))` | whole dollars | `modor.f1040.2025` p.4 Line 51 |
| `mo.f1040.l52` | MOST 529 deposit | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` p.4 Line 52 |
| `mo.f1040.l53` | Refund | `max(0, mo.f1040.l49 - l50 - l51 - l52)` | whole dollars | `modor.f1040.2025` p.4 Line 53 |
| `mo.f1040.l54` | Underpayment (Tax Due) | `max(0, mo.f1040.l36 - mo.f1040.l45)` | whole dollars | `modor.f1040.2025` p.5 Line 54 |
| `mo.f1040.l55` | Underpayment of estimated tax penalty | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `modor.f1040.2025` p.5 Line 55 |
| `mo.f1040.l56` | Amount Due | `mo.f1040.l54 + mo.f1040.l55` | whole dollars | `modor.f1040.2025` p.5 Line 56 |

## Conditions and edge cases

1. **Residency gate (`mo.residency`)**: Form MO-1040 full-year resident computation applies ONLY when `mo.residency == "full_year_resident"`. If `mo.residency` is `"part_year_resident"` or `"nonresident"` (or missing/unrecognized), emit `Unsupported` on `["mo.residency"]` (`modor.i1040.2025` pp.4–5, 9; Form MO-NRI).
2. **Other-state tax credit (`mo.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["mo.other_state_credit_claimed"]` (`modor.f1040.2025` Line 31; Form MO-CR).
3. **St. Louis / Kansas City local earnings tax (`mo.local_tax_applicable`)**: Both St. Louis City (1%) and Kansas City (1%) levy municipal earnings taxes on separate local returns (Forms E-1 / RD-109, excluded from MO state withholding on Line 37). If `mo.local_tax_applicable == true` (or W-2 Box 19/20 shows MO local earnings tax), emit `Unsupported` on `["mo.local_tax_applicable"]` (`modor.i1040.2025` pp.10, 16, 21).
4. **Rounding (`modor.i1040.2025` p.4)**: "For 1 cent through 49 cents, round down to the previous whole dollar amount. For 50 cents through 99 cents, round up to the next whole dollar amount." Matches `Money::round_dollars` at line boundaries.
5. **2025 Progressive Tax Brackets (`modor.taxchart.2025`; RSMo § 143.011)**:
   - Top rate reduced to `4.7%` for TY2025 (down from `4.8%` in TY2024), with `$0–$1,313` at `0%` and marginal steps of `2.0%`, `2.5%`, `3.0%`, `3.5%`, `4.0%`, `4.5%`, `4.7%` above `$9,191`.
   - Note: `2025 Tax Chart` Section A prints integer-rounded cumulative bases (`$26`, `$59`, `$98`, `$144`, `$197`, `$256`), whereas `eval_brackets` computes exact continuous piecewise increments without `base` (within `$1` across all brackets).
   - For Married Filing Combined (`mfj`), Missouri splits income between Yourself (`29Y`) and Spouse (`29S`) using Line `7Y`/`7S` income percentages and applies the tax chart separately to each spouse (`30Y` and `30S`), summing into `Line 36`.
6. **Federal Income Tax Deduction (`modor.i1040.2025` pp.7–8; RSMo § 143.171)**: `Line 13 = min(round(Line 11 * pct), cap)` where `pct` is `35% / 25% / 15% / 5% / 0%` based on Total Missouri AGI (`Line 6`) and `cap` is `$5,000` (Single/MFS/HoH/QW) or `$10,000` (Married Filing Combined).
7. **Standard Deduction & Line 15 Additional Exemption (`modor.i1040.2025` p.8; RSMo § 143.131)**: Conforms directly to TY2025 IRC § 63 (`$15,750` Single/MFS, `$23,625` HoH, `$31,500` MFC/QW, plus `$2,000` Single/HoH or `$1,600` MFC/MFS/QW per age 65+/blind condition, dependent limits, and mandatory itemizing rules). HoH and Qualifying Widow(er) receive an additional `$1,400` exemption on `Line 15`.
8. **Retirement, Social Security & Capital Gains Subtractions (`modor.moa.2025` pp.2–3; `modor.i1040.2025` pp.16–17; RSMo § 143.124)**:
   - **Social Security (`Part 3 Sec. C`)**: 100% exempt if age 62+ by Dec 31 (or any age if SSDI) with **no** MAGI cap in TY2025.
   - **Public Pension (`Part 3 Sec. A`)**: Exempt up to `$47,633` per spouse minus that spouse's Section C Social Security exemption, with **no** MAGI cap in TY2025.
   - **Private Pension (`Part 3 Sec. B`)**: Exempt up to `$6,000` per spouse, reduced dollar-for-dollar by `max(0, (MO AGI - taxable SS) - threshold)` where threshold is `$25,000` (Single/HoH/QW), `$32,000` (MFC), or `$16,000` (MFS).
   - **Capital Gains (`Part 1 Line 18`)**: Newly enacted for TY2025: `100%` subtraction of positive federal net capital gain (`Form 1040 Line 7a`; `$0` if negative).
9. **Missouri Working Family Tax Credit (`modor.mowftc.2025`)**: `20%` of allowed federal EIC, nonrefundable (applied against `Line 36` after `Lines 42–43`), disallowed for MFS, dependents, or investment income `> $4,400`.
10. **Conformance & Scope Gate (`mo.scope`, `t4a-testkit::conformance` Checks 3 & 8)**:
    - **Clean `$0`-income resident baseline (Check 3)**: Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `mo.residency = "full_year_resident"` yields `mo.f1040.l6 = $0`, `mo.f1040.l29y = $0`, `mo.f1040.l36 = $0` (`total_tax == $0`), and zero `Error` or `Unsupported` diagnostics.
    - **Scope gate (`mo.scope`)**: `mo.scope` must read `mo.residency`, `mo.other_state_credit_claimed`, `mo.local_tax_applicable`, `mo.unsupported.*`, and any out-of-scope Form MO-PTC/MO-TC/MO-A/MO-2210 inputs, emitting `Severity::Unsupported` so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 7 Tier 1 scenarios in `fixtures/states/2025/mo/` are hand-derived from the rules above:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `mo-single-w2.toml` | Single W-2 | Single, W-2 `$60,000` (MO wh `$2,200`), federal tax `$5,075` | `l6 = 60000`, `l13 = 761`, `l14 = 15750`, `l29y = 43489`, `l36 = 1868`, `l53 = 332` |
| `mo-mfc-dependents-wftc.toml` | MFC + 2 dependents + MO-WFTC | MFC (`28k` Y + `12k` S, MO wh `$400`), 2 kids (`us.f1040.l27a = 5140`) | `l6 = 40000`, `l27y = 5950`, `l27s = 2550`, `l30y = 123`, `l30s = 25`, `l36 = 148`, `l44 = 148`, `l53 = 400` |
| `mo-senior-retirement-ss.toml` | Single senior + Public/Private Pension + SS | Age 67, public pension `$20,000` (MO wh `$300`), private `$7,000`, int `$1,000`, SS `$16,000` (`l6b = 6200`) | `p3.c.l4 = 6200`, `p3.a.l5 = 13800`, `p3.b.l9 = 3000`, `l8 = 23000`, `l13 = 262`, `l14 = 17750`, `l36 = 0`, `l53 = 300` |
| `mo-investor-treasury-cg.toml` | Single investor + Treasury + 100% CG | W-2 `$50,000` (MO wh `$1,500`), bank int `$1,000`, US Treasury `$4,000`, LTCG `$10,000` | `p1.l8 = 4000`, `p1.l18 = 10000`, `l6 = 51000`, `l13 = 692`, `l29y = 34558`, `l36 = 1448`, `l53 = 52` |
| `mo-high-earner.toml` | Single high-earner (0% fed tax ded) | Single, W-2 `$200,000` (MO wh `$8,500`) | `l6 = 200000`, `l13 = 0`, `l14 = 15750`, `l29y = 184250`, `l36 = 8484`, `l53 = 16` |
| `mo-part-year-unsupported.toml` | Part-year boundary | `mo.residency = "part_year_resident"` | Emits `Unsupported` on `mo.residency` (Form MO-NRI out of Tier 1 scope) |
| `mo-local-earnings-unsupported.toml` | St. Louis / KC earnings tax boundary | `mo.local_tax_applicable = true`, W-2 STL box 19 `$650` | Emits `Unsupported` on `mo.local_tax_applicable` (municipal earnings tax out of Tier 1 scope) |

## Changes from prior year

- **Top rate cut (`modor.taxchart.2025`; RSMo § 143.011)**: Top individual income tax rate reduced to `4.7%` (down from `4.8%` in TY2024), with `$0–$1,313` zero-tax bracket.
- **100% Capital Gains Subtraction (`modor.moa.2025` Part 1 Line 18; `modor.i1040.2025` p.16)**: Newly enacted 100% subtraction of positive federal net capital gains (`Form 1040 Line 7a`).
- **Standard deduction conformity (`modor.f1040.2025` Line 14; RSMo § 143.131)**: Adopts TY2025 federal standard deduction amounts (`$15,750` / `$23,625` / `$31,500`).

## Open questions

- None for Tier 1 full-year resident computation; all parameters and formulas are directly verified in `modor.f1040.2025`, `modor.i1040.2025`, `modor.moa.2025`, `modor.taxchart.2025`, and `modor.mowftc.2025`.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/mo-2025.toml`):** `cargo xtask fetch-sources --filter mo-2025.toml` verified all `13/13` primary MO-DOR / MO-Legislature sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs/HTMLs & `crates/t4a-states-2025/params/mo.toml`:**
    - Verified Form MO-1040 (`modor.f1040.2025` pp.1–5) Lines `1`–`56` (`Y`/`S` split columns), Form MO-A (`modor.moa.2025` pp.1–3) Part 1 (`1`–`19`), Part 2 (`1`–`12` + Net State Income Taxes worksheet), and Part 3 (`Sections A–D`), and `2025 Tax Chart` (`modor.taxchart.2025` p.1: `$0–$1,313` at `0%`, `2.0%`–`4.7%` above `$9,191`).
    - Verified TY2025 `MO-A` Part 1 Line 18 `100%` Capital Gain subtraction (`modor.i1040.2025` p.16: `max(0, us.f1040.l7a)`), Federal Income Tax Deduction (`35%/25%/15%/5%/0%` capped `$5,000`/`$10,000`), `$15,750/$23,625/$31,500` standard deduction + `$2,000/$1,600` age 65+/blind additions, `$1,400` HoH/QW additional exemption (`Line 15`), `$47,633` public pension & `$6,000` private pension exemptions (`$25k/$32k/$16k` MAGI thresholds), and `20%` nonrefundable Form MO-WFTC (`modor.mowftc.2025` pp.1–2, `$4,400` investment income limit).
    - Tightened `mo.f1040.l1y`/`l1s` and `mo.f1040.l7y`/`l7s` specification wording to match `modor.i1040.2025` pp.6–7 for `l5y <= 0 && l5s > 0` (`0%`/`100%`) and Check 3 `$0`-income `mfj` baseline (optional `l1y.input`/`l1s.input` unset -> clean `$0`/`$0` without division by zero, `Error`, or `Unsupported`).
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `mo.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Confirmed `Check 3` `$0`-income baseline (including `mfj` with unset split overrides) and `Check 8` `mo.scope` (`mo.residency`, `mo.other_state_credit_claimed`, `mo.local_tax_applicable`, `mo.unsupported.*`).
  - **Fixtures (`fixtures/states/2025/mo/*.toml`):** Re-derived all `7` MO fixtures and ran federal-only `t4a check` (`jurisdictions = ["us"]` + `us.*` facts/expected): `7/7` passed with zero errors and zero unread facts.

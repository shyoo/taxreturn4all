# Form 1040N: Nebraska Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f1040n` (supported by `sch1` Schedule I, `sch2` Schedule II, `sch3` Schedule III, `f2441n` Form 2441N, and `fptc` Form PTC) |
| Sources | `nedor.f1040n.2025`, `nedor.booklet.2025`, `nedor.schs.2025`, `nedor.taxcalc.2025`, `nedor.taxtables.2025`, `nedor.f2441n.2025`, `nedor.fptc.2025`, `ne-leg.nrs77-2715-03.2025`, `ne-leg.nrs77-2716.2025`, `ne-leg.nrs77-2716-01.2025`, `ne-leg.nrs77-2715-07.2025` |
| Author | Antigravity (W4b-Stage-A-ME-MT-NE-Spec-Author), 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (W4b-Stage-B-ME-MT-NE-Verifier) against cached Nebraska DOR 2025 Form 1040N, Booklet, Schedules I–III, Tax Calculation Schedule, and Neb. Rev. Stat. HTMLs |
| Scope | Full-year Nebraska resident monetary core on Form 1040N (Tier 1): federal AGI starting point (`us.f1040.l11a`), Nebraska standard deduction (`$8,600` / `$17,200` / `$12,600` + age 65+/blind `$2,000`/`$1,650`, dependent cap `min(fed_l12e, chart)`) vs. Nebraska itemized deductions (`us.scha.l17 - us.scha.l5a` state/local income tax, taking `max(std, ne_itemized)`), Schedule I adjustments increasing AGI (non-Nebraska state/local bond interest) and decreasing AGI (state income tax refund, U.S. government obligation interest/dividends, 100% Social Security exemption `Schedule I Line 31`), TY2025 LB 754 progressive brackets (`2.46% / 3.51% / 5.01% / 5.20%`, `Line 15`), `$171` Nebraska personal exemption credit (`Line 18`), `Line 35` Federal Tax Liability Worksheet cap (when net AGI adjustments `< $5,000`), refundable Nebraska Earned Income Credit (`10%` of federal EIC, `Line 44`), Nebraska W-2/1099 withholding (`Lines 36–37`), estimated payments (`Line 40`), use tax (`Line 58`, default `$0`), and balance due / overpayment / refund (`Lines 59–63`). Explicitly unsupported (must emit `Unsupported` diagnostic): partial-year or nonresident (`Schedule III`), credit for tax paid to another state (`Schedule II`, `Line 19`), `Line 16` other tax (`29.6%` of Form 4972 / Form 5329), Nebraska Child/Dependent Care Credits (`Lines 23, 42` / `Form 2441N`), Community College Property Tax Credit (`Form PTC`, `Line 45`), military retirement / CSRS / Railroad Retirement / Nebraska 529 / Enable / special capital gains (`Form 4797N`) / bullion / National Guard / Relocation Incentive subtractions (`Schedule I Lines 18–30, 32–43`), Form 3800N / CDAA / NFC / TANF / blighted area / School Readiness / caregiver / volunteer emergency responder / stillborn / reverse osmosis credits (`Lines 20–22, 24–33, 41, 43, 46–51`), K-1N / PTET (`Lines 38–39`), and Form 2210N penalty (`Line 56`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ne.taxpayer.name.first` | String | Taxpayer first name and middle initial | `nedor.f1040n.2025` p.1 |
| `ne.taxpayer.name.last` | String | Taxpayer last name | `nedor.f1040n.2025` p.1 |
| `ne.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `nedor.f1040n.2025` p.1 |
| `ne.spouse.name.first` | String | Spouse first name and middle initial | `nedor.f1040n.2025` p.1 |
| `ne.spouse.name.last` | String | Spouse last name | `nedor.f1040n.2025` p.1 |
| `ne.spouse.ssn` | String | Spouse SSN or ITIN | `nedor.f1040n.2025` p.1 |
| `ne.taxpayer.street` | String | Mailing address | `nedor.f1040n.2025` p.1 |
| `ne.taxpayer.city` | String | City | `nedor.f1040n.2025` p.1 |
| `ne.taxpayer.state` | String | State | `nedor.f1040n.2025` p.1 |
| `ne.taxpayer.zip` | String | ZIP code | `nedor.f1040n.2025` p.1 |
| `ne.high_school_district_code` | String | Public high school district code where domiciled Dec 31, 2025 | `nedor.f1040n.2025` p.1; `nedor.booklet.2025` p.11 |
| `ne.refund.direct_deposit.*` | String / Enum | Bank routing (`64a`), account type (`64b`), account number (`64c`) | `nedor.f1040n.2025` p.3 Line 64 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (Nebraska filing status matches federal) | `nedor.f1040n.2025` p.1 Line 1; `nedor.booklet.2025` p.12 |
| `us.taxpayer.dob` | Date | Taxpayer DOB (age 65+ if born before `1961-01-02`) | `nedor.booklet.2025` p.12 Line 2a |
| `us.spouse.dob` | Date | Spouse DOB (age 65+ if born before `1961-01-02`) | `nedor.booklet.2025` p.12 Line 2a |
| `us.taxpayer.is_blind` | Boolean | Taxpayer blind (`Line 2a Box 2`) | `nedor.f1040n.2025` p.1 Line 2a |
| `us.spouse.is_blind` | Boolean | Spouse blind (`Line 2a Box 4`) | `nedor.f1040n.2025` p.1 Line 2a |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Taxpayer can be claimed as a dependent (`Line 2b Box 1`) | `nedor.f1040n.2025` p.1 Line 2b, Line 4a |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Spouse can be claimed as a dependent (`Line 2b Box 2`) | `nedor.f1040n.2025` p.1 Line 2b, Line 4b |
| `us.spouse.mfs_no_income_not_dependent` | Boolean | MFS spouse had no gross income and cannot be claimed as dependent (allows MFS spouse age/blind boxes on Line 2a) | `nedor.booklet.2025` p.13 |
| `us.dependents.ctc_count` | Integer | Dependents qualifying for federal child tax credit (`IRC § 24`) | `nedor.booklet.2025` p.12 Line 4c |
| `us.dependents.odc_count` | Integer | Dependents qualifying for federal credit for other dependents (`IRC § 24`) | `nedor.booklet.2025` p.12 Line 4c |
| `us.f1040.l6b` | Money | Taxable Social Security benefits included in federal AGI | `nedor.schs.2025` p.1 Line 31; `nedor.booklet.2025` p.26 |
| `us.f1040.l11a` | Money | Federal Adjusted Gross Income | `nedor.f1040n.2025` p.1 Line 5 |
| `us.std_deduction.total` | Money | Federal standard deduction allowed (used for Line 2b dependent standard deduction cap) | `nedor.booklet.2025` p.13 Line 6 |
| `us.f1040.l12e` | Money | Federal standard deduction or itemized deduction | `nedor.booklet.2025` p.13 Line 6 |
| `us.f1040.l16` | Money | Federal regular tax before credits (used in `Line 35` Federal Tax Liability Worksheet) | `nedor.booklet.2025` p.17 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (`EIC`) | `nedor.f1040n.2025` p.2 Line 44 |
| `us.eic.n_children` | Integer | Number of qualifying children from Federal Schedule EIC (`Line 44 Box 97`) | `nedor.f1040n.2025` p.2 Line 44 |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemized on federal Schedule A | `nedor.booklet.2025` pp.13–14 |
| `us.scha.l5a` | Money | State and local income taxes (or sales taxes if elected) on Federal Schedule A Line 5a | `nedor.f1040n.2025` p.1 Line 8; `nedor.booklet.2025` p.14 |
| `us.scha.sales_tax_election` | Boolean | Whether general sales tax was elected on Schedule A Line 5a (if `true`, `Line 8 = $0`) | `nedor.booklet.2025` p.14 Line 8 |
| `us.scha.l17` | Money | Federal Schedule A Line 17 total itemized deductions | `nedor.f1040n.2025` p.1 Line 7 |
| `us.sch1.l1` | Money | State/local income tax refund included in federal AGI | `nedor.schs.2025` p.1 Line 14 |
| `us.sch2.l2` / `us.sch2.l8` | Money | Federal AMT / additional tax on IRAs & retirement plans (for `Line 35` cap & `Line 16`) | `nedor.booklet.2025` pp.14, 17 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `.box17` | String / Money | State postal code (`"NE"`) and Nebraska tax withheld (`Line 36`) | `nedor.f1040n.2025` p.2 Line 36 |
| `us.1099-int.*.box3` | Money | Interest on U.S. government obligations (`Schedule I, Line 15`) | `nedor.schs.2025` p.1 Line 15; `nedor.booklet.2025` p.24 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `nedor.schs.2025` p.1 Line 15 |
| `us.1099-*` / `us.w2g.*` | String / Money | Nebraska tax withheld (`STATE_1099_WITHHOLDING_DEPS`: `w2g` `box15`/`box13`, `1099-r` `box14`/`box15`, `1099-int` `box17`/`box15`, `1099-div` `box16`/`box14`, `1099-misc` `box16`/`box17`, `1099-nec` `box5`/`box6`, `1099-oid` `box14`/`box12`, `1099-k` `box8`/`box6`; `Line 37`) where state == `"NE"` | `nedor.f1040n.2025` p.2 Line 37 |

### Nebraska State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ne.residency` | Choice | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `nedor.f1040n.2025` p.1 Line 3 |
| `ne.estimated_payments` | Money | 2025 estimated payments, 2024 carryover, extension payments (`Line 40`; default `$0`) | `register_tier1_resident_interview`; `nedor.f1040n.2025` p.2 Line 40 |
| `ne.other_state_credit_claimed` | Boolean | Claiming credit for tax paid to another state (`Schedule II`, `Line 19`) | `register_tier1_resident_interview`; `nedor.f1040n.2025` p.2 Line 19 |
| `ne.muni_interest_non_ne` | Money | Non-Nebraska state/local bond interest exempt federally (`Schedule I, Line 3`; default `$0`) | `nedor.schs.2025` p.1 Lines 1–3 |
| `ne.use_tax` | Money | Nebraska state + local use tax due (`Line 58`; default `$0`) | `nedor.f1040n.2025` p.3 Line 58 |
| `ne.refund.apply_to_estimated_tax` | Money | Overpayment applied to 2026 estimated tax (`Line 61`; default `$0`) | `nedor.f1040n.2025` p.3 Line 61 |
| `ne.unsupported.*` | Any | Escape-hatch marker for out-of-scope Nebraska credits/modifications/schedules | Engine boundary convention |

## Lines

All dollar amounts on Form 1040N and its schedules are rounded to whole dollars (`< $0.50` down, `>= $0.50` up; `nedor.booklet.2025` p.6).

### Form 1040N Schedule I: Nebraska Adjustments to Income

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ne.sch1.l3` | Taxable non-Nebraska state/local bond interest | `ne.muni_interest_non_ne` (default `$0`) | whole dollars | `nedor.schs.2025` p.1 Lines 1–3; `Neb. Rev. Stat. § 77-2716` |
| `ne.sch1.l13` | Total adjustments increasing federal AGI | `ne.sch1.l3` (`Lines 4–12` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `nedor.schs.2025` p.1 Line 13 |
| `ne.sch1.l14` | State income tax refund deduction | `us.sch1.l1` | whole dollars | `nedor.schs.2025` p.1 Line 14; `nedor.booklet.2025` p.24 |
| `ne.sch1.l15` | U.S. government obligations | $\sum \text{us.1099-int.*.box3} + \sum \text{us.1099-oid.*.box8}$ | whole dollars | `nedor.schs.2025` p.1 Line 15; `nedor.booklet.2025` p.24 |
| `ne.sch1.l17` | Total U.S. government obligations | `ne.sch1.l15` (`Line 16` RIC dividends = `$0` unless supplied -> `Unsupported` if non-zero) | whole dollars | `nedor.schs.2025` p.1 Line 17 |
| `ne.sch1.l31` | Social Security included in Federal AGI | `us.f1040.l6b` (100% exempt, no AGI phaseout) | whole dollars | `nedor.schs.2025` p.1 Line 31; `nedor.booklet.2025` p.26 |
| `ne.sch1.l44` | Total adjustments decreasing federal AGI | `l14 + l17 + l31` (`Lines 18–30, 32–43` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `nedor.schs.2025` p.1 Line 44 |

### Form 1040N: Main Return (`Lines 2–63`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ne.f1040n.l2a.boxes` | Age 65+ / blind boxes checked | Count of (`tp 65+`, `tp blind`, and if `mfj` or (`mfs` with `us.spouse.mfs_no_income_not_dependent`): `sp 65+`, `sp blind`) (`dob < 1961-01-02`) | integer | `nedor.f1040n.2025` p.1 Line 2a; `nedor.booklet.2025` pp.12–13 |
| `ne.f1040n.l4a` | Yourself personal exemption | `0` if `us.taxpayer.can_be_claimed_as_dependent` else `1` | integer | `nedor.f1040n.2025` p.1 Line 4a; `nedor.booklet.2025` p.12 |
| `ne.f1040n.l4b` | Spouse personal exemption | `1` if `us.filing_status == mfj` and not `us.spouse.can_be_claimed_as_dependent` else `0` | integer | `nedor.f1040n.2025` p.1 Line 4b; `nedor.booklet.2025` p.12 |
| `ne.f1040n.l4c` | Dependents qualifying for CTC/ODC | `us.dependents.ctc_count + us.dependents.odc_count` | integer | `nedor.f1040n.2025` p.1 Line 4c; `nedor.booklet.2025` p.12 |
| `ne.f1040n.l4` | Total Nebraska personal exemptions | `l4a + l4b + l4c` | integer | `nedor.f1040n.2025` p.1 Line 4 |
| `ne.f1040n.l5` | Federal Adjusted Gross Income | `us.f1040.l11a` | whole dollars | `nedor.f1040n.2025` p.1 Line 5 |
| `ne.f1040n.l6` | Nebraska standard deduction | Chart amount (`$8,600` single/MFS, `$12,600` HoH, `$17,200` MFJ/QSS + `$2,000` single/HoH or `$1,650` MFJ/MFS/QSS per Line 2a box); if `l2b` (`tp` or `sp` dependent), `min(us.std_deduction.total, chart)` | whole dollars | `nedor.f1040n.2025` p.1 Line 6; `nedor.booklet.2025` p.13 |
| `ne.f1040n.l7` | Total federal itemized deductions | `us.scha.l17` if `us.f1040.itemizes` else `$0` | whole dollars | `nedor.f1040n.2025` p.1 Line 7 |
| `ne.f1040n.l8` | State and local income taxes | `us.scha.l5a` if `us.f1040.itemizes` and not `us.scha.sales_tax_election` else `$0` | whole dollars | `nedor.f1040n.2025` p.1 Line 8; `nedor.booklet.2025` p.14 |
| `ne.f1040n.l9` | Nebraska itemized deductions | `max(0, l7 - l8)` if `us.f1040.itemizes` else `$0` | whole dollars | `nedor.f1040n.2025` p.1 Line 9 |
| `ne.f1040n.l10` | Nebraska deductions | `max(ne.f1040n.l6, ne.f1040n.l9)` (all filers get larger of NE std ded or NE itemized ded) | whole dollars | `nedor.f1040n.2025` p.1 Line 10; `nedor.booklet.2025` pp.13–14 |
| `ne.f1040n.l11` | Nebraska income before adjustments | `ne.f1040n.l5 - ne.f1040n.l10` | whole dollars | `nedor.f1040n.2025` p.1 Line 11 |
| `ne.f1040n.l12` | Adjustments increasing federal AGI | `ne.sch1.l13` | whole dollars | `nedor.f1040n.2025` p.1 Line 12 |
| `ne.f1040n.l13` | Adjustments decreasing federal AGI | `ne.sch1.l44` | whole dollars | `nedor.f1040n.2025` p.1 Line 13 |
| `ne.f1040n.l14` | Nebraska taxable income | `max(0, l11 + l12 - l13)` | whole dollars | `nedor.f1040n.2025` p.1 Line 14 |
| `ne.f1040n.l15` | Nebraska income tax | `round_dollars(eval_brackets(ne.f1040n.l14, tax_brackets[us.filing_status]))` (`2.46% / 3.51% / 5.01% / 5.20%`) | whole dollars | `nedor.f1040n.2025` p.1 Line 15; `nedor.taxcalc.2025` p.1; `Neb. Rev. Stat. § 77-2715.03` |
| `ne.f1040n.l16` | Nebraska other tax | `$0` in Tier 1 (`Unsupported` if Form 4972 or `us.sch2.l8 > 0`) | whole dollars | `nedor.f1040n.2025` p.1 Line 16 |
| `ne.f1040n.l17` | Total Nebraska tax before personal exemption credit | `l15 + l16` | whole dollars | `nedor.f1040n.2025` p.1 Line 17 |
| `ne.f1040n.l18` | Nebraska personal exemption credit | `ne.f1040n.l4 * $171` | whole dollars | `nedor.f1040n.2025` p.2 Line 18; `nedor.booklet.2025` p.14 |
| `ne.f1040n.l19` | Credit for tax paid to another state | `$0` in Tier 1 (`Unsupported` if `ne.other_state_credit_claimed`) | whole dollars | `nedor.f1040n.2025` p.2 Line 19 |
| `ne.f1040n.l34` | Total nonrefundable credits | `ne.f1040n.l18` (`Lines 20–33` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `nedor.f1040n.2025` p.2 Line 34 |
| `ne.f1040n.l35` | Nebraska tax after nonrefundable credits | `raw = max(0, l17 - l34)`; if `l12 - l13 < $5,000`, `min(raw, us.f1040.l16 + us.sch2.l2 + us.sch2.l8)` else `raw` | whole dollars | `nedor.f1040n.2025` p.2 Line 35; `nedor.booklet.2025` p.17 |
| `ne.f1040n.l36` | Nebraska tax withheld on W-2 | $\sum \text{W-2 Box 17}$ where `Box 15 == "NE"` | whole dollars | `nedor.f1040n.2025` p.2 Line 36 |
| `ne.f1040n.l37` | Nebraska tax withheld on 1099 / W-2G | $\sum \text{1099/W-2G state withholding}$ where state == `"NE"` | whole dollars | `nedor.f1040n.2025` p.2 Line 37 |
| `ne.f1040n.l40` | 2025 estimated tax payments | `ne.estimated_payments` (default `$0`) | whole dollars | `nedor.f1040n.2025` p.2 Line 40 |
| `ne.f1040n.l44` | Nebraska earned income credit | `round_dollars(us.f1040.l27a * 10%)` (subject to NOL addback worksheet if claiming federal NOL) | whole dollars | `nedor.f1040n.2025` p.2 Line 44; `nedor.booklet.2025` p.18 |
| `ne.f1040n.l53` | Total payments & refundable credits | `l36 + l37 + l40 + l44` (`Lines 38–39, 41–43, 45–52` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `nedor.f1040n.2025` p.2 Line 53 |
| `ne.f1040n.l55` | Actual tax paid | `l53` (`l54 = $0` on original return) | whole dollars | `nedor.f1040n.2025` p.2 Line 55 |
| `ne.f1040n.l57` | Total tax & underpayment penalty | `l35 + l56` (`l56 = $0` in Tier 1) | whole dollars | `nedor.f1040n.2025` p.3 Line 57 |
| `ne.f1040n.l58` | Use tax due | `ne.use_tax` (default `$0`) | whole dollars | `nedor.f1040n.2025` p.3 Line 58 |
| `ne.f1040n.l59` | Total amount due | `max(0, l57 + l58 - l55)` (`< $2` need not be paid) | whole dollars | `nedor.f1040n.2025` p.3 Line 59; `nedor.booklet.2025` p.21 |
| `ne.f1040n.l60` | Overpayment | `max(0, l55 - (l57 + l58))` | whole dollars | `nedor.f1040n.2025` p.3 Line 60 |
| `ne.f1040n.l61` | Applied to 2026 estimated tax | `min(l60, max(0, ne.refund.apply_to_estimated_tax))` | whole dollars | `nedor.f1040n.2025` p.3 Line 61 |
| `ne.f1040n.l63` | Refund | `max(0, l60 - l61 - l62)` (`< $2` not refunded) | whole dollars | `nedor.f1040n.2025` p.3 Line 63; `nedor.booklet.2025` p.22 |
| `ne.summary.agi` | Summary AGI | `ne.f1040n.l5 + ne.f1040n.l12 - ne.f1040n.l13` | whole dollars | `nedor.f1040n.2025` p.1 Lines 5, 12, 13 |
| `ne.summary.total_tax` | Summary total tax | `ne.f1040n.l35 + ne.f1040n.l58` | whole dollars | `nedor.f1040n.2025` pp.2–3 Lines 35, 58 |
| `ne.summary.refund_or_owed` | Summary refund (+) or owed (-) | `ne.f1040n.l55 - (ne.f1040n.l35 + ne.f1040n.l58)` | whole dollars | `nedor.f1040n.2025` p.3 Lines 59–60 |
| `ne.scope` | Scope guard | Emits `Unsupported` for non-resident/partial-year (`ne.residency`), `ne.other_state_credit_claimed`, `ne.unsupported.*`, and out-of-scope Schedule I/II/III/Form 2441N/Form PTC items | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **Residency gate (`ne.residency`)**: Form 1040N resident path applies ONLY when `ne.residency == "full_year_resident"`. If `"part_year_resident"`, `"nonresident"`, or missing/unrecognized, emit `Unsupported` on `["ne.residency"]` (`nedor.f1040n.2025` p.1 Line 3).
2. **Other-state tax credit (`ne.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["ne.other_state_credit_claimed"]` (`nedor.f1040n.2025` p.2 Line 19; `nedor.schs.2025` p.2 Schedule II).
3. **LB 754 Tax Calculation Schedule vs. Tax Table (`nedor.taxcalc.2025` p.1; `nedor.booklet.2025` p.14)**:
   - Nebraska requires electronic filers to use the **Tax Calculation Schedule** (`2.46% / 3.51% / 5.01% / 5.20%`, `8-460-2025`). Paper filers may use the Tax Table (`$100` intervals). Exact piecewise evaluation of `crates/t4a-states-2025/params/ne.toml` `[tax_brackets]` matches electronic filing and passes Z3 verification.
4. **Nebraska Standard vs. Itemized Deductions (`nedor.booklet.2025` pp.13–14)**:
   - Even if a taxpayer itemized on federal Schedule A, Nebraska allows **`max(ne_std_deduction, us.scha.l17 - ne.f1040n.l8)`** where `ne.f1040n.l8` is `us.scha.l5a` unless `us.scha.sales_tax_election` is true.
   - On Line 8, **full** state and local income taxes on Federal Schedule A Line 5a are subtracted—even if SALT was capped at `$40,000` (`$20,000` MFS) on Federal Schedule A Line 5e (`nedor.booklet.2025` p.14). General sales taxes on Line 5a are NOT subtracted.
   - If taxpayer or spouse can be claimed as a dependent for federal CTC/ODC (`Line 2b`), Nebraska standard deduction is `min(us.std_deduction.total, ne_std_deduction_chart)`.
5. **100% Social Security Exemption (`nedor.schs.2025` p.1 Line 31; `nedor.booklet.2025` p.26)**:
   - Nebraska exempts **100%** of Social Security income included in federal AGI (`us.f1040.l6b`) with **no** federal AGI threshold.
6. **Federal Tax Liability Worksheet Cap (`nedor.booklet.2025` p.17, Line 35)**:
   - When net adjustments to federal AGI (`Line 12 - Line 13`) are **less than `$5,000`**, Form 1040N Line 35 (`Nebraska tax after nonrefundable credits`) cannot exceed total federal tax before credits (`us.f1040.l16 + us.sch2.l2 + us.sch2.l8`).
7. **Nebraska Personal Exemption Credit (`nedor.booklet.2025` p.14, Line 18)**:
   - Indexed to **`$171`** for TY2025 per allowable Nebraska personal exemption (`Line 4`), nonrefundable (`Line 34`).
8. **Nebraska Child/Dependent Care & Property Tax Credits (`Lines 23, 42, 45`)**:
   - Following LB 34 (2024 Special Session), school district property tax relief is applied directly before property tax billing; `Form PTC` (`Line 45`) remains for community college property taxes paid. Claiming `Form PTC`, `Form 2441N` (`Line 42`), or `Line 23` child care credit triggers `Unsupported` in Tier 1.
9. **Payment & Refund Minimum (`nedor.booklet.2025` pp.21–22)**:
   - Balance due `< $2` need not be paid; refund `< $2` is not issued. (Note: `Lines 59` / `63` retain exact computed amounts in summary math; payment/refund threshold notes govern remittance/disbursement.)

## Worked examples (become tests)

All 6 Tier 1 scenarios in `fixtures/states/2025/ne/` are hand-derived from the rules above and cross-checked on federal-only copies with `t4a check`:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `ne-single-w2.toml` | Single W-2 | Single, W-2 `$60,000`, NE wh `$2,000` | `l5 = 60000`, `l6 = 8600`, `l14 = 51400`, `l15 = 2195`, `l18 = 171`, `l35 = 2024`, `l36 = 2000`, `l59 = 24` |
| `ne-mfj-dependents-eitc.toml` | MFJ + 2 children + 10% EITC | MFJ, W-2 `$36,000` (NE wh `$500`), 2 qualifying children | `l4 = 4`, `l5 = 36000`, `l6 = 17200`, `l14 = 18800`, `l15 = 575`, `l18 = 684`, `l35 = 0`, `us.f1040.l27a = 5982`, `l44 = 598`, `l53 = 1098`, `l63 = 1098` |
| `ne-senior-ss-pension.toml` | Single senior + 100% SS exempt | Age 67, pension `$35,000` (NE wh `$800`), int `$3,000`, SSA `$20,000` (`l6b = 16400`) | `l5 = 54400`, `l6 = 10600` (`8600 + 2000`), `sch1.l31 = 16400`, `l13 = 16400`, `l14 = 27400`, `l15 = 969`, `l18 = 171`, `l35 = 798`, `l60 = 2`, `l63 = 2` |
| `ne-investor-treasury-cg.toml` | Single investor + Treasury + LTCG | W-2 `$50,000` (NE wh `$2,000`), bank int `$1,000`, US Treasury int `$4,000`, LTCG `$12,000` | `l5 = 67000`, `l6 = 8600`, `sch1.l15 = 4000`, `l13 = 4000`, `l14 = 54400`, `l15 = 2351`, `l18 = 171`, `l35 = 2180`, `l59 = 180` |
| `ne-high-earner-unsupported.toml` | High earner other-state credit boundary | Single, W-2 `$400,000` (NE wh `$18,000`, triggers fed itemizing `l12e = 18000`), `ne.other_state_credit_claimed = true` | `us.f1040.l12e = 18000`, emits `Unsupported` on `ne.other_state_credit_claimed` |
| `ne-part-year-unsupported.toml` | Part-year boundary | `ne.residency = "part_year_resident"` | Emits `Unsupported` on `ne.residency` (`Schedule III` out of Tier 1 scope) |

## Changes from prior year

- **LB 754 TY2025 Rate Reduction (`nedor.taxcalc.2025` p.1; `Neb. Rev. Stat. § 77-2715.03`)**: Top marginal rate reduced from **`5.84%`** (TY2024) to **`5.20%`** (TY2025), with lower bracket thresholds indexed (`$4,030 / $24,120 / $38,870` Single/MFS; `$8,040 / $48,250 / $77,730` MFJ/QSS; `$7,510 / $38,590 / $57,630` HoH).
- **Indexed Standard Deduction & Personal Exemption Credit (`nedor.booklet.2025` pp.13–14)**: Standard deduction indexed to **`$8,600 / $17,200 / $12,600`** (`+$2,000` / `+$1,650` age 65+/blind); personal exemption credit indexed to **`$171`** (up from `$166` in TY2024).
- **OBBBA Federal Deductions (`nedor.f1040n.2025` p.1 Line 5)**: Form 1040N starts from Federal AGI (`Form 1040 Line 11a`); below-the-line federal Schedule 1-A deductions (`Line 13b`) and QBI (`Line 13a`) do not reduce Form 1040N Line 5.

## Open questions

- None for Tier 1 full-year resident scope (`nedor.f1040n.2025`, `nedor.booklet.2025`, `nedor.schs.2025`, `nedor.taxcalc.2025`).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness)**: Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `ne.residency = "full_year_resident"` defaults all optional Nebraska facts (`ne.estimated_payments`, `ne.other_state_credit_claimed`, `ne.muni_interest_non_ne`, `ne.use_tax`, `ne.refund.apply_to_estimated_tax`) to `$0` / `false`, producing `ne.summary.total_tax = $0` and zero `Error` or `Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness)**: Exact piecewise evaluation of `2.46% / 3.51% / 5.01% / 5.20%` brackets in `crates/t4a-states-2025/params/ne.toml` is formally verified monotonically non-decreasing across `$0..$1B` by `formal/z3/verify_brackets.py`. Note on `Line 35` Federal Tax Liability cap: for a pure W-2 sweep (`Line 12 - Line 13 = $0 < $5,000`), `us.f1040.l16` starts at `10%` above `$15,750` (higher than Nebraska's `2.46%..5.20%`), so federal tax exceeds `l17 - l34` everywhere and never introduces non-monotonicity.
- **Check 8 (`ne.scope` export refusal readiness)**: `ne.scope` reads `ne.residency` (non-`full_year_resident`), `ne.other_state_credit_claimed`, `ne.unsupported.*`, and out-of-scope Schedule I/II/III/Form 2441N/Form PTC items, emitting `Severity::Unsupported` so `export_pdf` cleanly refuses unsupported returns.

## Verification Log

- **Stage B Verifier (2026-11-21):** Independently verified all 11 `research/sources/ne-2025.toml` sources via `cargo xtask fetch-sources --filter ne-2025.toml` against cached primary PDFs/HTMLs in `T4A_CACHE_DIR`.
- **Primary Source Cross-Check:** Verified TY2025 LB 754 `2.46% / 3.51% / 5.01% / 5.20%` top-rate brackets (`nedor.taxcalc.2025` p.1, `nedor.booklet.2025` p.39, `Neb. Rev. Stat. § 77-2715.03`), `$8,600 / $17,200 / $12,600` standard deduction + `$2,000 / $1,650` age/blind additions (`nedor.booklet.2025` p.13), `$171` personal exemption credit (`Line 18`), `Line 35` Federal Tax Liability Worksheet cap when net AGI adjustments `< $5,000` (`nedor.booklet.2025` p.17), 100% Social Security exemption (`Schedule I Line 31`) and U.S. government interest (`Schedule I Line 15`), and `10%` refundable NE EITC (`Line 44`).
- **Engine Node & Fixture Parity:** Aligned `us.scha.l5a_is_sales_tax` -> `us.scha.sales_tax_election`, `us.f1040.l12e_std` -> `us.std_deduction.total`, added `us.spouse.mfs_no_income_not_dependent`, and clarified `STATE_1099_WITHHOLDING_DEPS` boxes against `crates/t4a-fed-2025/src/rules/`. Verified all 6 `fixtures/states/2025/ne/*.toml` fixtures have quoted `[expected]` strings, pass federal-only `t4a check` (`6/6`), pass Python `Decimal` arithmetic cross-checks, and `crates/t4a-states-2025/params/ne.toml` passes `formal/z3/verify_brackets.py`.

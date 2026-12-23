# Form 2: Montana Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `f2` (supported by `sch1` Schedule I, `sch3` Schedule III, and `sch4` Schedule IV) |
| Sources | `mtdor.f2.2025`, `mtdor.i2.2025`, `mtdor.sch1.2025`, `mtdor.sch2.2025`, `mtdor.sch3.2025`, `mtdor.sch4.2025`, `mtdor.sch5.2025`, `mtdor.sch2ec.2025` |
| Author | Antigravity (W4b-Stage-A-ME-MT-NE-Spec-Author), 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (W4b-Stage-B-ME-MT-NE-Verifier) against cached Montana DOR 2025 Form 2, Schedules I–IV/2EC, and Form 2 Instructions |
| Scope | Full-year Montana resident monetary core on Form 2 (Tier 1): post-SB 121 federal taxable income starting point (`Form 2, Lines 1–3`: Federal AGI `us.f1040.l11b` minus Form 1040 `l12e` standard/itemized deduction and `l13b` Schedule 1-A deductions, excluding `l13a` QBI deduction), Schedule I additions (non-Montana municipal bond interest, Worksheet B state income tax itemized deduction addback) and subtractions (state income tax refund, U.S. government obligation interest/dividends, Tier I & Tier II Railroad Retirement Benefits), `$5,660` (`$11,320` MFJ both 65+) age-65+ subtraction (`Line 6`), Form 2 Page 2 bifurcated tax calculation (`4.7% / 5.9%` ordinary income tax brackets + `3.0% / 4.1%` stacked net long-term capital gains tax brackets), refundable Montana Earned Income Tax Credit (`10%` of federal EIC, `Line 15`), Montana W-2/1099 withholding (`Lines 11a–11b`), estimated/extension payments (`Lines 12–14`), and tax due / overpayment / refund (`Lines 21–26`). Explicitly unsupported (must emit `Unsupported` diagnostic): part-year, nonresident, or mixed residency (`Schedule II`), ND reciprocity / nonresident military spouse (`Page 1` checkboxes), credit for income taxes paid to another state or country (`Schedule III Part II`), Elderly Homeowner/Renter Credit (`Schedule 2EC`, `Line 16`), Schedule I special additions/subtractions (MSA Part II, First-Time Homebuyer, 529/ABLE, active-duty/working military retirement `Form WMRE`, enrolled tribal member `Form ETM`, NOL transition adjustment, cannabis/business subtractions), Schedule III business/endowment/adoption/public-lands credits (`Lines 2–17`), Schedule K-1/PTET/LOWCERT withholding (`Lines 11c–11e`), and Schedule IV penalties/interest/voluntary contributions (`Line 19`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mt.taxpayer.name.first` | String | Taxpayer first name | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.name.middle_initial` | String | Taxpayer middle initial | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.name.last` | String | Taxpayer last name | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.ssn` | String | Taxpayer SSN or ITIN | `mtdor.f2.2025` p.1; `mtdor.i2.2025` p.4 |
| `mt.spouse.name.first` | String | Spouse first name (if joint/separate) | `mtdor.f2.2025` p.1 |
| `mt.spouse.name.last` | String | Spouse last name | `mtdor.f2.2025` p.1 |
| `mt.spouse.ssn` | String | Spouse SSN or ITIN | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.street` | String | Mailing address | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.city` | String | City | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.state` | String | State | `mtdor.f2.2025` p.1 |
| `mt.taxpayer.zip` | String | ZIP code + 4 | `mtdor.f2.2025` p.1 |
| `mt.refund.direct_deposit.*` | String / Enum | Bank routing, account number, checking/savings (not available to first-time MT filers) | `mtdor.f2.2025` p.2; `mtdor.i2.2025` p.13 |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (Montana filing status matches federal) | `mtdor.f2.2025` p.1; `mtdor.i2.2025` p.4 |
| `us.taxpayer.dob` | Date | Taxpayer date of birth (age 65+ if born before `1961-01-02`) | `mtdor.f2.2025` p.1 Line 6; `mtdor.i2.2025` p.7 |
| `us.spouse.dob` | Date | Spouse date of birth (age 65+ if born before `1961-01-02`) | `mtdor.f2.2025` p.1 Line 6; `mtdor.i2.2025` p.7 |
| `us.f1040.l7a` | Money | Capital gain or (loss) (when Schedule D exception applies for Page 2 Line 2) | `mtdor.i2.2025` p.11 Line 2 |
| `us.schd.l15` | Money | Net long-term capital gain or (loss) from federal Schedule D Line 15 | `mtdor.i2.2025` p.11 Line 2 |
| `us.schd.l16` | Money | Net capital gain or (loss) from federal Schedule D Line 16 | `mtdor.i2.2025` p.11 Line 2 |
| `us.f1040.l11b` | Money | Federal Adjusted Gross Income | `mtdor.f2.2025` p.1 Line 1; `mtdor.i2.2025` pp.6–7 |
| `us.f1040.l12e` | Money | Federal standard deduction or federal itemized deductions | `mtdor.f2.2025` p.1 Line 2; `mtdor.i2.2025` p.7 |
| `us.f1040.l13b` | Money | Federal Schedule 1-A deductions (tips, overtime, car loan interest, senior deduction) | `mtdor.f2.2025` p.1 Line 2; `mtdor.i2.2025` p.7 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit (`EIC`) | `mtdor.f2.2025` p.1 Line 15; `mtdor.i2.2025` p.8 |
| `us.f1040.itemizes` | Boolean | Whether taxpayer itemized deductions on federal Schedule A | `mtdor.i2.2025` pp.7, 16 |
| `us.scha.l5b` | Money | Federal Schedule A Line 5b state/local real estate taxes | `mtdor.i2.2025` p.16 Worksheet B |
| `us.scha.l5c` | Money | Federal Schedule A Line 5c personal property taxes | `mtdor.i2.2025` p.16 Worksheet B |
| `us.scha.l5e` | Money | Federal Schedule A Line 5e SALT deduction | `mtdor.i2.2025` p.16 Worksheet B |
| `us.scha.l17` | Money | Federal Schedule A Line 17 total itemized deductions | `mtdor.i2.2025` p.16 Worksheet B |
| `us.f1040.l6b` | Money | Taxable Social Security & Tier I RRB benefits included in federal AGI (SS is NOT subtracted; Tier I RRB is subtracted on Line 22) | `mtdor.sch1.2025` Line 22; `mtdor.i2.2025` p.22 |
| `us.std_deduction.total` | Money | Federal standard deduction for filing status (used in Worksheet B Line 7) | `mtdor.i2.2025` p.16 Worksheet B |
| `us.ssa1099.benefits` | Money | Total net Social Security benefits received (`SSA-1099 Box 5`) | `mtdor.i2.2025` p.22 |
| `us.sch1.l1` | Money | State/local income tax refund included in federal taxable income | `mtdor.sch1.2025` Line 8; `mtdor.i2.2025` p.17 |

### Source Document Facts (W-2, 1099, and RRB-1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box15`, `.box17` | String / Money | State postal code (`"MT"`) and Montana income tax withheld | `mtdor.f2.2025` p.1 Line 11a; `mtdor.i2.2025` p.7 |
| `us.1099-int.*.box3` | Money | Interest on U.S. government obligations | `mtdor.sch1.2025` Line 9; `mtdor.i2.2025` pp.17–18 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `mtdor.sch1.2025` Line 9 |
| `us.rrb-1099.*.box5` | Money | Gross Tier I Railroad Retirement benefits received (proportioned into `us.f1040.l6b` for `Schedule I, Line 22`) | `mtdor.sch1.2025` Line 22; `mtdor.i2.2025` p.22 |
| `us.1099-*` / `us.w2g.*` | String / Money | Montana withholding (`STATE_1099_WITHHOLDING_DEPS`: `1099-r` `box14`/`box15`, `1099-misc` `box16`/`box17`, `1099-int` `box17`/`box15`, `1099-div` `box16`/`box14`, `1099-nec` `box5`/`box6`, `1099-oid` `box14`/`box12`, `1099-k` `box8`/`box6`, `w2g` `box15`/`box13`) where state == `"MT"` | `mtdor.f2.2025` p.1 Line 11b; `mtdor.i2.2025` p.7 |

### Montana State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mt.residency` | Choice | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `mtdor.i2.2025` pp.4–6 |
| `mt.estimated_payments` | Money | 2025 estimated payments (`Line 12`), 2024 overpayment applied (`Line 13`), extension payments (`Line 14`) (default `$0`) | `register_tier1_resident_interview`; `mtdor.f2.2025` p.1 Lines 12–14 |
| `mt.other_state_credit_claimed` | Boolean | Claiming credit for income taxes paid to another state or country (`Schedule III Part II`) | `register_tier1_resident_interview`; `mtdor.sch3.2025` p.2 |
| `mt.muni_interest_non_mt` | Money | Interest/dividends from state, county, or municipal bonds of other states (`Schedule I, Line 1`; default `$0`) | `mtdor.sch1.2025` Line 1; `mtdor.i2.2025` p.15 |
| `mt.scha_local_income_tax` | Money | Local income tax (excluding state income tax) included on federal Schedule A Line 5a (`Worksheet B, Line 2`; default `$0`) | `mtdor.i2.2025` p.16 Worksheet B Line 2 |
| `mt.rrb_tier2` | Money | Taxable Tier II Railroad Retirement benefits (and RRB sickness pay) included on `Form 1040, line 5b` / W-2 (`Schedule I, Line 23`; default `$0`) | `mtdor.sch1.2025` Line 23; `mtdor.i2.2025` p.22 |
| `mt.refund.apply_to_estimated_tax` | Money | Overpayment applied to 2026 estimated taxes (`Line 24`; default `$0`) | `mtdor.f2.2025` p.1 Line 24 |
| `mt.unsupported.*` | Any | Escape-hatch marker for out-of-scope Montana schedules/credits/modifications | Engine boundary convention |

## Lines

All dollar amounts on Form 2 and its schedules are reported in whole dollars (`00` cents pre-printed on form; `Money::round_dollars` at line boundaries).

### Form 2 Schedule I: Montana Adjustments to Federal Taxable Income

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mt.sch1.l1` | Non-Montana state/municipal bond interest | `mt.muni_interest_non_mt` (default `$0`) | whole dollars | `mtdor.sch1.2025` Line 1; `mtdor.i2.2025` p.15 |
| `mt.sch1.l4` | State income tax deduction addback (Worksheet B) | If `us.f1040.itemizes`: `min(max(0, us.scha.l5e - (mt.scha_local_income_tax + us.scha.l5b + us.scha.l5c)), max(0, us.scha.l17 - us.std_deduction.total))`; else `$0` (PTE/mineral royalty tax addback on Worksheet B Line 10 triggers `Unsupported` if non-zero) | whole dollars | `mtdor.sch1.2025` Line 4; `mtdor.i2.2025` p.16 Worksheet B |
| `mt.sch1.l7` | Total Montana additions | `mt.sch1.l1 + mt.sch1.l4` (`Lines 2–3, 5–6` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `mtdor.sch1.2025` Line 7 |
| `mt.sch1.l8` | State income tax refunds | `us.sch1.l1` | whole dollars | `mtdor.sch1.2025` Line 8; `mtdor.i2.2025` p.17 |
| `mt.sch1.l9` | U.S. government bond interest & dividends | $\sum \text{us.1099-int.*.box3} + \sum \text{us.1099-oid.*.box8}$ | whole dollars | `mtdor.sch1.2025` Line 9; `mtdor.i2.2025` pp.17–18 |
| `mt.sch1.l22` | Tier I Railroad Retirement benefits (`Form 1040 l6b`) | If $\sum \text{us.rrb-1099.*.box5} > 0$: `round_dollars(us.f1040.l6b * (rrb_box5 / (us.ssa1099.benefits + rrb_box5)))`; else `$0` (Social Security itself is NOT subtracted) | whole dollars | `mtdor.sch1.2025` Line 22; `mtdor.i2.2025` p.22 |
| `mt.sch1.l23` | Tier II Railroad Retirement benefits (`Form 1040 l5b`) | `mt.rrb_tier2` (default `$0`) | whole dollars | `mtdor.sch1.2025` Line 23; `mtdor.i2.2025` p.22 |
| `mt.sch1.l24` | Total Montana subtractions | `mt.sch1.l8 + mt.sch1.l9 + mt.sch1.l22 + mt.sch1.l23` (`Lines 10–21` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `mtdor.sch1.2025` Line 24 |

### Form 2 Page 2: Ordinary Income Tax & Net Long-Term Capital Gains Tax

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mt.f2.p2.l1` | Total Montana taxable income | `mt.f2.l7` | whole dollars | `mtdor.f2.2025` p.2 Line 1 |
| `mt.f2.p2.l2` | Net long-term capital gains | `max(0, min(us.schd.l15, us.schd.l16))` if Schedule D filed, else `max(0, us.f1040.l7a)` | whole dollars | `mtdor.f2.2025` p.2 Line 2; `mtdor.i2.2025` p.11 |
| `mt.f2.p2.l3` | Taxable net long-term capital gains | `min(mt.f2.p2.l1, mt.f2.p2.l2)` | whole dollars | `mtdor.f2.2025` p.2 Line 3 |
| `mt.f2.p2.l4` | Montana ordinary taxable income | `max(0, mt.f2.p2.l1 - mt.f2.p2.l3)` | whole dollars | `mtdor.f2.2025` p.2 Line 4 |
| `mt.f2.p2.l5` | LTCG 3% bracket threshold | `$21,100` (`single`/`mfs`), `$42,200` (`mfj`/`qss`), `$31,700` (`hoh`) | whole dollars | `mtdor.f2.2025` p.2 Line 5; `mtdor.i2.2025` p.12 |
| `mt.f2.p2.l6` | Remaining 3% bracket room | `max(0, mt.f2.p2.l5 - mt.f2.p2.l4)` | whole dollars | `mtdor.f2.2025` p.2 Line 6 |
| `mt.f2.p2.l7` | Net LTCG taxed at 3% | `min(mt.f2.p2.l3, mt.f2.p2.l6)` | whole dollars | `mtdor.f2.2025` p.2 Line 7 |
| `mt.f2.p2.l8` | 3% LTCG tax | `round_dollars(mt.f2.p2.l7 * 3.0%)` | whole dollars | `mtdor.f2.2025` p.2 Line 8 |
| `mt.f2.p2.l9` | Net LTCG taxed at 4.1% | `max(0, mt.f2.p2.l3 - mt.f2.p2.l6)` | whole dollars | `mtdor.f2.2025` p.2 Line 9 |
| `mt.f2.p2.l10` | 4.1% LTCG tax | `round_dollars(mt.f2.p2.l9 * 4.1%)` | whole dollars | `mtdor.f2.2025` p.2 Line 10 |
| `mt.f2.p2.l11` | Total net LTCG tax | `mt.f2.p2.l8 + mt.f2.p2.l10` (`$0` if `l2 <= $0`) | whole dollars | `mtdor.f2.2025` p.2 Line 11 |
| `mt.f2.p2.l12` | Montana ordinary income tax | `round_dollars(eval_brackets(mt.f2.p2.l4, tax_brackets[us.filing_status]))` (`4.7%` up to `$21,100`/`$42,200`/`$31,700`, `5.9%` above) | whole dollars | `mtdor.f2.2025` p.2 Line 12; `mtdor.i2.2025` p.12 |
| `mt.f2.p2.l13` | Total Montana resident tax | `mt.f2.p2.l11 + mt.f2.p2.l12` (transfers to `mt.f2.l8`) | whole dollars | `mtdor.f2.2025` p.2 Line 13; `mtdor.i2.2025` p.13 |

### Form 2 Page 1: Taxable Income, Credits, Payments, and Refund / Tax Due

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mt.f2.l1` | Federal adjusted gross income | `us.f1040.l11b` | whole dollars | `mtdor.f2.2025` p.1 Line 1; `mtdor.i2.2025` pp.6–7 |
| `mt.f2.l2` | Federal deductions (`1040 l12e + l13b`) | `us.f1040.l12e + us.f1040.l13b` (excludes `l13a` QBI deduction) | whole dollars | `mtdor.f2.2025` p.1 Line 2; `mtdor.i2.2025` p.7 |
| `mt.f2.l3` | Federal taxable income (excl. QBI) | `max(0, mt.f2.l1 - mt.f2.l2)` | whole dollars | `mtdor.f2.2025` p.1 Line 3 |
| `mt.f2.l4` | Montana additions | `mt.sch1.l7` | whole dollars | `mtdor.f2.2025` p.1 Line 4 |
| `mt.f2.l5` | Montana subtractions | `mt.sch1.l24` | whole dollars | `mtdor.f2.2025` p.1 Line 5 |
| `mt.f2.l6` | Age 65+ subtraction | `$5,660 * count_65_plus`, where `taxpayer 65+` if `us.taxpayer.dob < 1961-01-02` and (if `mfj`) `spouse 65+` if `us.spouse.dob < 1961-01-02` (`$5,660` or `$11,320`) | whole dollars | `mtdor.f2.2025` p.1 Line 6; `mtdor.i2.2025` p.7 |
| `mt.f2.l7` | Montana taxable income | `max(0, mt.f2.l3 + mt.f2.l4 - mt.f2.l5 - mt.f2.l6)` | whole dollars | `mtdor.f2.2025` p.1 Line 7 |
| `mt.f2.l8` | Tax liability before credits | `mt.f2.p2.l13` | whole dollars | `mtdor.f2.2025` p.1 Line 8 |
| `mt.f2.l9` | Nonrefundable tax credits | `$0` in Tier 1 (`Unsupported` if `mt.other_state_credit_claimed` or `Schedule III Part I > 0`) | whole dollars | `mtdor.f2.2025` p.1 Line 9 |
| `mt.f2.l10` | Tax after nonrefundable credits | `max(0, mt.f2.l8 - mt.f2.l9)` | whole dollars | `mtdor.f2.2025` p.1 Line 10 |
| `mt.f2.l11a` | Montana tax withheld from W-2 | $\sum \text{W-2 Box 17}$ where `Box 15 == "MT"` | whole dollars | `mtdor.f2.2025` p.1 Line 11a |
| `mt.f2.l11b` | Montana tax withheld from 1099 | $\sum \text{1099/W-2G state withholding}$ where state == `"MT"` | whole dollars | `mtdor.f2.2025` p.1 Line 11b |
| `mt.f2.l11` | Total Montana withholding | `l11a + l11b` (`l11c..l11e` = `$0` in Tier 1; non-zero triggers `Unsupported`) | whole dollars | `mtdor.f2.2025` p.1 Line 11 |
| `mt.f2.l12` | 2025 estimated tax payments | `mt.estimated_payments` (default `$0`) | whole dollars | `mtdor.f2.2025` p.1 Line 12 |
| `mt.f2.l15` | Montana Earned Income Tax Credit | `round_dollars(us.f1040.l27a * 10%)` (full-year resident without Worksheet A reservation/501(d)/active-duty reduction) | whole dollars | `mtdor.f2.2025` p.1 Line 15; `mtdor.i2.2025` p.8 |
| `mt.f2.l21` | Total payments | `l11 + l12 + l13 + l14 + l15 + l16 + l17 + l18 - l19 - l20` | whole dollars | `mtdor.f2.2025` p.1 Line 21 |
| `mt.f2.l22` | Tax due | `max(0, mt.f2.l10 - mt.f2.l21)` | whole dollars | `mtdor.f2.2025` p.1 Line 22 |
| `mt.f2.l23` | Tax overpaid | `max(0, mt.f2.l21 - mt.f2.l10)` | whole dollars | `mtdor.f2.2025` p.1 Line 23 |
| `mt.f2.l24` | Applied to 2026 estimated taxes | `min(mt.f2.l23, max(0, mt.refund.apply_to_estimated_tax))` | whole dollars | `mtdor.f2.2025` p.1 Line 24 |
| `mt.f2.l26` | Refund | `max(0, mt.f2.l23 - mt.f2.l24 - mt.f2.l25)` | whole dollars | `mtdor.f2.2025` p.1 Line 26 |
| `mt.summary.agi` | Summary AGI | `mt.f2.l1` (or `mt.f2.l3`) | whole dollars | `mtdor.f2.2025` p.1 Line 1 |
| `mt.summary.total_tax` | Summary total tax | `mt.f2.l10` | whole dollars | `mtdor.f2.2025` p.1 Line 10 |
| `mt.summary.refund_or_owed` | Summary refund (+) or owed (-) | `mt.f2.l21 - mt.f2.l10` | whole dollars | `mtdor.f2.2025` p.1 Lines 22–23 |
| `mt.scope` | Scope guard | Emits `Unsupported` for non-resident/part-year/mixed (`mt.residency`), `mt.other_state_credit_claimed`, `mt.unsupported.*`, and out-of-scope Schedule I/III/IV/2EC items | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **Residency gate (`mt.residency`)**: Form 2 resident path applies ONLY when `mt.residency == "full_year_resident"`. If `"part_year_resident"`, `"nonresident"`, or missing/unrecognized, emit `Unsupported` on `["mt.residency"]` (`mtdor.i2.2025` pp.4–6).
2. **Other-state tax credit (`mt.other_state_credit_claimed`)**: If `true`, emit `Unsupported` on `["mt.other_state_credit_claimed"]` (`mtdor.sch3.2025` p.2 Part II).
3. **Post-SB 121 Starting Point & OBBBA Conformity (`mtdor.i2.2025` pp.i, 7)**:
   - Montana begins from Federal AGI (`us.f1040.l11b`) minus Federal standard/itemized deductions (`us.f1040.l12e`) AND Federal Schedule 1-A deductions (`us.f1040.l13b`: qualified tips, overtime, vehicle loan interest, enhanced senior deduction).
   - **Important (`mtdor.i2.2025` p.7)**: Montana explicitly **disallows** the federal Qualified Business Income (QBI) deduction (`us.f1040.l13a`).
4. **Social Security vs. Railroad Retirement (`mtdor.sch1.2025` Lines 22–23; `mtdor.i2.2025` p.22)**:
   - Unlike Nebraska and Maine, Montana **taxes** the federally taxable portion of Social Security benefits (`us.f1040.l6b` stays inside `mt.f2.l3` with no Schedule I subtraction). Only federal Tier I and Tier II Railroad Retirement benefits are subtracted on Schedule I Lines 22–23.
5. **TY2025 Age 65+ Subtraction (`mtdor.f2.2025` p.1 Line 6; `mtdor.i2.2025` p.7)**:
   - Inflation-adjusted to **`$5,660`** for TY2025 (`$11,320` if MFJ and both spouses are 65 or older). No income phaseout applies.
6. **Ordinary Income vs. Net Long-Term Capital Gains Bifurcation (`mtdor.f2.2025` p.2; `mtdor.i2.2025` pp.11–12)**:
   - Ordinary taxable income (`mt.f2.p2.l4 = l7 - min(l7, net_ltcg)`) is taxed at **`4.7%`** up to `$21,100` (`single`/`mfs`), `$31,700` (`hoh`), or `$42,200` (`mfj`/`qss`), and **`5.9%`** above.
   - Net long-term capital gains (`min(l7, net_ltcg)`) sit on top of ordinary taxable income: the portion remaining inside the lower bracket (`max(0, threshold - ordinary_ti)`) is taxed at **`3.0%`**, and any excess is taxed at **`4.1%`**.
   - Note: `mtdor.i2.2025` p.12 prints a simplified shortcut subtraction (`"Less $253 / $506 / $380"`), which differs from exact cumulative bracket evaluation (`$253.20 / $506.40 / $380.40`) by at most `$0.40`; `crates/t4a-states-2025/params/mt.toml` uses exact piecewise `{ over = "...", rate = "..." }` brackets verified by Z3.
7. **State Income Tax Addback (`Worksheet B`, `mtdor.i2.2025` p.16)**:
   - For TY2025, taxpayers who itemized on federal Schedule A no longer adjust Line 2; instead, state income taxes included in federal itemized deductions are added back on `Schedule I, Line 4` via `Worksheet B`, capped at `max(0, us.scha.l17 - federal_std_deduction)` and reduced after accounting for local income taxes, real estate taxes, and personal property taxes under the OBBBA `$40k`/`$20k` SALT cap.
8. **Montana EITC (`mtdor.i2.2025` p.8 Line 15)**:
   - Refundable credit equal to **`10%`** of federal EIC (`us.f1040.l27a`) for full-year Montana residents. (HB 337 increases this to 20% starting TY2026.)

## Worked examples (become tests)

All 6 Tier 1 scenarios in `fixtures/states/2025/mt/` are hand-derived from the rules above and cross-checked on federal-only copies with `t4a check`:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `mt-single-w2.toml` | Single W-2 | Single, W-2 `$60,000`, MT wh `$2,200` | `l1 = 60000`, `l2 = 15750`, `l3 = 44250`, `l7 = 44250`, `l8 = 2358`, `l11 = 2200`, `l22 = 158` |
| `mt-mfj-eitc.toml` | MFJ + 1 child + 10% EITC | MFJ, W-2 `$28,000` (MT wh `$400`), 1 qualifying child | `l1 = 28000`, `l2 = 31500`, `l3 = 0`, `l7 = 0`, `l8 = 0`, `us.f1040.l27a = 4328`, `l15 = 433`, `l21 = 833`, `l26 = 833` |
| `mt-senior-65plus-ss.toml` | Single senior 67 + SS + pension + Sch 1-A | Age 67, pension `$35,000` (MT wh `$900`), int `$3,000`, SSA `$20,000` (`l6b = 16400`) | `l1 = 54400`, `l2 = 23750` (`17750 + 6000`), `l3 = 30650`, `l6 = 5660`, `l7 = 24990`, `l8 = 1221`, `l22 = 321` |
| `mt-investor-treasury-ltcg.toml` | Single investor + Treasury + LTCG | W-2 `$30,000` (MT wh `$1,200`), bank int `$1,000`, US Treasury int `$3,000`, LTCG `$25,000` | `l1 = 59000`, `l2 = 15750`, `l3 = 43250`, `sch1.l9 = 3000`, `l7 = 40250`, `p2.l4 = 15250`, `p2.l7 = 5850`, `p2.l8 = 176`, `p2.l9 = 19150`, `p2.l10 = 785`, `p2.l11 = 961`, `p2.l12 = 717`, `l8 = 1678`, `l22 = 478` |
| `mt-high-earner-other-state-unsupported.toml` | High earner other-state credit boundary | Single, W-2 `$300,000`, `mt.other_state_credit_claimed = true` | Emits `Unsupported` on `mt.other_state_credit_claimed` |
| `mt-part-year-unsupported.toml` | Part-year boundary | `mt.residency = "part_year_resident"` | Emits `Unsupported` on `mt.residency` (`Schedule II` out of Tier 1 scope) |

## Changes from prior year

- **Line 2 OBBBA & Itemized Deduction Change (`mtdor.i2.2025` pp.i, 7, 16)**: Line 2 now equals `Form 1040, lines 12e and 13b` (including Schedule 1-A deductions, still excluding QBI `13a`), and state income tax itemized deduction addback moved from a Line 2 reduction to `Schedule I, Line 4` (`Worksheet B`).
- **Age 65+ Subtraction (`mtdor.f2.2025` p.1 Line 6; `mtdor.i2.2025` p.7)**: Indexed to **`$5,660`** (`$11,320` MFJ both 65+) for TY2025 (up from `$5,500`/`$11,000` in TY2024).
- **Indexed Brackets (`mtdor.i2.2025` p.12)**: Ordinary (`4.7% / 5.9%`) and Net LTCG (`3.0% / 4.1%`) bracket threshold indexed to **`$21,100`** (`single`/`mfs`), **`$31,700`** (`hoh`), **`$42,200`** (`mfj`/`qss`) for TY2025 (up from `$20,500`/`$30,750`/`$41,000`). Note: HB 337's rate drop to `5.65%` and threshold expansion to `$47,500`/`$95,000` takes effect in TY2026 (`p.42`), NOT TY2025.

## Open questions

- None for Tier 1 full-year resident scope (`mtdor.f2.2025`, `mtdor.i2.2025`, `mtdor.sch1.2025`, `mtdor.sch3.2025`).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness)**: Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `mt.residency = "full_year_resident"` defaults all optional Montana facts (`mt.estimated_payments`, `mt.other_state_credit_claimed`, `mt.muni_interest_non_mt`, `mt.scha_local_income_tax`, `mt.refund.apply_to_estimated_tax`) to `$0` / `false`, producing `mt.summary.total_tax = $0` and zero `Error` or `Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness)**: Exact piecewise evaluation of `4.7% / 5.9%` ordinary brackets in `crates/t4a-states-2025/params/mt.toml` is formally verified monotonically non-decreasing across `$0..$1B` by `formal/z3/verify_brackets.py`, and for pure ordinary wage sweeps (`LTCG = $0`) `p2.l11 = $0` and `p2.l12` increases monotonically.
- **Check 8 (`mt.scope` export refusal readiness)**: `mt.scope` reads `mt.residency` (non-`full_year_resident`), `mt.other_state_credit_claimed`, `mt.unsupported.*`, and out-of-scope Schedule I/III/IV/2EC items, emitting `Severity::Unsupported` so `export_pdf` cleanly refuses unsupported returns.

## Verification Log

- **Stage B Verifier (2026-11-21):** Independently verified all 8 `research/sources/mt-2025.toml` sources via `cargo xtask fetch-sources --filter mt-2025.toml` against cached primary PDFs in `T4A_CACHE_DIR`.
- **Primary Source Cross-Check:** Verified TY2025 post-SB 121 FTI starting point `Form 2 Lines 1–3` (`us.f1040.l11b - (us.f1040.l12e + us.f1040.l13b)`, excluding `l13a` QBI; `mtdor.f2.2025` p.1, `mtdor.i2.2025` p.7), Schedule I Worksheet B state income tax addback (`mtdor.i2.2025` p.16), U.S. government interest (`Line 9`) and Tier I/II Railroad Retirement subtraction (`Lines 22–23`, while taxable Social Security remains taxed; `mtdor.i2.2025` pp.17–18, 22), `$5,660 / $11,320` age 65+ subtraction (`Line 6`), bifurcated `4.7% / 5.9%` ordinary + stacked `3.0% / 4.1%` net LTCG brackets at `$21,100 / $31,700 / $42,200` (`mtdor.f2.2025` p.2, `mtdor.i2.2025` pp.11–12), and `10%` refundable MT EITC (`Line 15`).
- **Engine Node & Fixture Parity:** Aligned `us.f1040.std_deduction` -> `us.std_deduction.total`, added `mt.sch1.l22` (`us.rrb-1099.*.box5` proportional share of `us.f1040.l6b`) and `mt.sch1.l23` (`mt.rrb_tier2`) to the Schedule I Lines table so it matches Scope, Edge Case 4, and `params/mt.toml`, and clarified `STATE_1099_WITHHOLDING_DEPS` boxes. Verified all 6 `fixtures/states/2025/mt/*.toml` fixtures have quoted `[expected]` strings, pass federal-only `t4a check` (`6/6`), pass Python `Decimal` arithmetic cross-checks, and `crates/t4a-states-2025/params/mt.toml` passes `formal/z3/verify_brackets.py`.

# Form N-11: Hawaii Resident Individual Income Tax Return — TY2025

| | |
|---|---|
| Form | `n11` (Form N-11, Rev. 2025, full-year resident) |
| Sources | `hidotax.n11.2025`, `hidotax.n11ins.2025`, `hidotax.n15.2025`, `hidotax.n15ins.2025`, `hidotax.schx.2025`, `hidotax.schcr.2025`, `hidotax.schcrins.2025`, `hileg.hrs235_51.2025`, `hileg.hrs235_54.2025`, `hileg.hrs235_7.2025`, `hileg.hrs235_2_4.2025` |
| Author | Antigravity (W4a-Stage-A), 2026-11-21 |
| Verifier | Antigravity (W4a-Stage-B-HI-KS-Verifier), Verification: Verified (2026-11-21) — Independent Stage B verification against cached `hidotax.n11.2025`, `hidotax.n11ins.2025`, `hileg.hrs235_51.2025`, `hileg.hrs235_54.2025`, `hileg.hrs235_7.2025`, `hileg.hrs235_2_4.2025`, `crates/t4a-states-2025/params/hi.toml`, Z3 `[tax_brackets]`, Tax Table + Schedule monotonicity sweep (`$0..$1M`), conformance readiness (`Check 3`, `Check 6`, `Check 8`), and all 6 `hi` fixtures (`t4a check` federal-only `6/6` pass). |
| Scope | Full-year Hawaii resident monetary core on Form N-11 (Tier 1): federal AGI starting point (`us.f1040.l11a`), Hawaii additions (`Line 8` COLA/ERS wage difference, `Line 9` out-of-state municipal bond interest), Hawaii subtractions (`Line 13` qualifying employer-funded and government retirement pensions, `Line 14` 100% Social Security / Tier 1 RRB benefits, `Line 15` up to `$8,636` military reserve / Hawaii National Guard duty pay, `Line 18` U.S. government obligations interest), Hawaii standard deduction (`$4,400` Single/MFS; `$6,424` HoH; `$8,800` MFJ/QSS; dependent limitation `min(std, max($500, earned_income))`), Hawaii personal/dependent/age-65+ exemptions (`$1,144` each) and certified disability exemption (`$7,000` in lieu of regular/age/dependent exemptions), TY2025 widened 12-bracket progressive tax schedule (`1.40%`–`11.00%` under Act 46, SLH 2024; Tax Table `$50` bands `< $100,000` and Tax Rate Schedules `>= $100,000`), `7.25%` alternative maximum net capital gains rate (`Tax on Capital Gains Worksheet` / `Line 27a`), Hawaii income tax withheld (`Line 37`), estimated/prior-year/extension payments (`Lines 38–40`), voluntary contributions (`Lines 43a–43c`), and overpayment / refund / apply-to-2026 / balance due (`Lines 42–49`). Explicitly unsupported (must emit `Unsupported` diagnostic): nonresident or part-year resident (`Form N-15`), credit for income taxes paid to other states/foreign countries (`Schedule CR` Line 12 / `Other State and Foreign Tax Credit Worksheet`), Hawaii itemized deductions (`Lines 21a–22` / Pease phaseout above `$166,800` / `$83,400` MFS), Schedule X credits (`Line 29` Low-Income Household Renters, `Line 30` Child & Dependent Care), Form N-311 Refundable Food/Excise Tax Credit (`Line 28`), Child Passenger Restraint Credit (`Line 31`), Schedule CR refundable/nonrefundable credits including Hawaii EITC (`Form N-356`), Individual Housing Account (`Line 16`), Exceptional Trees (`Line 17`), complex `Line 10` / `Line 18` IRC Dec. 31, 2024 nonconformity worksheets (Student Loan Interest, Adoption Benefits, PTE additions, QHTB, NOL), special tax computation forms (`Form N-2`, `N-103`, `N-152`, `N-168`, `N-615`, `N-814`, credit recaptures), and estimated tax penalty (`Form N-210`, `Line 50`). |

## Inputs

### Identity Facts (Outside Computation Graph, PII)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `hi.taxpayer.name.*`, `hi.taxpayer.ssn` | String | Taxpayer name and SSN/ITIN | `hidotax.n11.2025` p.1 |
| `hi.spouse.name.*`, `hi.spouse.ssn` | String | Spouse name and SSN/ITIN (if married) | `hidotax.n11.2025` p.1; `hidotax.n11ins.2025` p.2 |
| `hi.taxpayer.street`, `city`, `state`, `zip` | String | Mailing address | `hidotax.n11.2025` p.1 |
| `hi.refund.direct_deposit.*` | String / Enum | Routing number, account type (`checking`/`savings`), account number | `hidotax.n11.2025` p.4, Lines 47b–47d |

### Federal Computation Facts (Consumed from Federal Return)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` (Form N-11 Boxes 1–5) | `hidotax.n11.2025` p.1; `hidotax.n11ins.2025` pp.7–9 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65+ as of Jan. 1, 2026 (`dob < 1961-01-02`) | `hidotax.n11.2025` p.1 Lines 6a–6b; `hidotax.n11ins.2025` p.9 |
| `us.taxpayer.date_of_death`, `us.spouse.date_of_death` | Date | Date of death if deceased in 2025 | `hidotax.n11.2025` p.1; `hidotax.n11ins.2025` p.9 |
| `us.taxpayer.can_be_claimed_as_dependent` | Boolean | Someone else can claim taxpayer as dependent (disallows Line 6a/6b exemptions, limits Line 23 std. ded.) | `hidotax.n11.2025` p.1, p.2 above Line 21; `hidotax.n11ins.2025` pp.9, 20 |
| `us.spouse.can_be_claimed_as_dependent` | Boolean | Someone else can claim spouse as dependent | `hidotax.n11.2025` p.1 Line 6b; `hidotax.n11ins.2025` p.9 |
| `us.spouse.itemizes_separate` | Boolean | MFS spouse itemizes (forces mandatory itemizing on Form N-11) | `hidotax.n11ins.2025` p.15 ("You MUST Itemize Deductions") |
| `us.dependents.count` | Integer | Total dependent children (`6c`) and other dependents (`6d`) | `hidotax.n11.2025` p.1 Lines 6c–6d; `hidotax.n11ins.2025` pp.9–10 |
| `us.f1040.l1z` | Money | Federal wages, salaries, tips (also used in earned income for dependent std. ded.) | `hidotax.n11ins.2025` p.20 |
| `us.f1040.l6b` | Money | Federally taxable Social Security / Tier 1 RRB benefits | `hidotax.n11.2025` p.2 Line 14; `hidotax.n11ins.2025` p.13 |
| `us.f1040.l7a` | Money | Federal capital gain or (loss) | `hidotax.n11ins.2025` p.33, Tax on Capital Gains Worksheet |
| `us.f1040.l11a` | Money | Federal adjusted gross income (AGI) | `hidotax.n11.2025` p.2 Line 7; `hidotax.n11ins.2025` p.11 |
| `us.schd.l15` | Money | Federal Schedule D net long-term capital gain | `hidotax.n11ins.2025` p.33, Tax on Capital Gains Worksheet line 2 |
| `us.schd.l16` | Money | Federal Schedule D net capital gain (combine short- and long-term) | `hidotax.n11ins.2025` p.33, Tax on Capital Gains Worksheet line 5 |
| `us.f8815.l14` | Money | U.S. Savings Bond interest already excluded on federal Form 8815 | `hidotax.n11ins.2025` p.14, p.31 |

### Source Document Facts (W-2 and 1099 Forms)

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.*.box1`, `.box15`, `.box16`, `.box17` | Money / String | Federal wages (`box1`), state code (`box15 == "HI"`), state wages (`box16`), HI tax withheld (`box17`) | `hidotax.n11ins.2025` pp.11, 22 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `hidotax.n11ins.2025` pp.14, 31 |
| `us.1099-oid.*.box8` | Money | OID on U.S. Treasury obligations | `hidotax.n11ins.2025` pp.14, 31 |
| `us.1099-*.box*` / `us.w2g.*` | Money / String | State withholding on 1099-R, 1099-G, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC, 1099-OID, 1099-K, W-2G where state == `"HI"` | `hidotax.n11ins.2025` p.22 Line 37; `t4a-states-common` |

### Hawaii State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `hi.residency` | Choice | `full_year_resident` / `part_year_resident` / `nonresident` | `hidotax.n11ins.2025` pp.5, 11; `register_tier1_resident_interview` |
| `hi.estimated_payments` | Money | 2025 Form N-200V estimated tax payments (Line 38) | `hidotax.n11.2025` p.3 Line 38; `register_tier1_resident_interview` |
| `hi.other_state_credit_claimed` | Boolean | Claiming Schedule CR Line 12 credit for taxes paid to another state/country | `hidotax.n11ins.2025` p.33 |
| `hi.prior_year_overpayment_applied` | Money | 2024 overpayment applied to 2025 estimated tax (Line 39, default `$0`) | `hidotax.n11.2025` p.3 Line 39 |
| `hi.extension_payments` | Money | Amount paid with Form N-200V extension (Line 40, default `$0`) | `hidotax.n11.2025` p.3 Line 40 |
| `hi.oos_muni_interest` | Money | Interest on out-of-state (non-HI/PR/USVI/Guam/AS) municipal bonds (Line 9, default `$0`) | `hidotax.n11.2025` p.2 Line 9; `hidotax.n11ins.2025` p.11 |
| `hi.exempt_pension` | Money | Qualifying employer-funded or government retirement pension excluded by Hawaii (Line 13, default `$0`) | `hidotax.n11.2025` p.2 Line 13; `hidotax.n11ins.2025` p.13 |
| `hi.military_reserve_guard_pay` | Money | Qualifying military reserve or Hawaii National Guard duty pay (capped at `$8,636` per qualifying member on Line 15, default `$0`) | `hidotax.n11.2025` p.2 Line 15; `hidotax.n11ins.2025` pp.2, 13–14 |
| `hi.taxpayer.is_disabled_n172`, `hi.spouse.is_disabled_n172` | Boolean | Certified blind, deaf, or totally disabled via Form N-172 (`$7,000` disability exemption, default `false`) | `hidotax.n11.2025` p.3 Line 25; `hidotax.n11ins.2025` p.20 |
| `hi.refund.apply_to_estimated_tax` | Money | Amount of overpayment on Line 45 applied to 2026 estimated tax (Line 46, default `$0`) | `hidotax.n11.2025` p.4 Line 46 |
| `hi.donations.*` | Money | Voluntary checkoffs on Lines 43a–43c (default `$0`) | `hidotax.n11.2025` p.3 Lines 43a–43c |
| `hi.unsupported.*` | Any | Escape-hatch marker for out-of-scope Hawaii items (`hi.scope`) | Engine boundary convention |

## Lines

### Form N-11: Exemptions and Income (Pages 1–2)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `hi.n11.l6a` | Exemptions: Yourself (+ 65 or over) | `0` if `us.taxpayer.can_be_claimed_as_dependent` else `1 + (1 if dob < 1961-01-02 else 0)` | integer | `hidotax.n11.2025` p.1 Line 6a; `hidotax.n11ins.2025` p.9 |
| `hi.n11.l6b` | Exemptions: Spouse (+ 65 or over) | `0` if `us.spouse.can_be_claimed_as_dependent` or not `mfj` (note MFS no-income spouse rule); else `1 + (1 if spouse.dob < 1961-01-02 else 0)` | integer | `hidotax.n11.2025` p.1 Line 6b; `hidotax.n11ins.2025` p.9 |
| `hi.n11.l6c` | Dependent children | Qualifying dependent children (`us.dependents.count` split) | integer | `hidotax.n11.2025` p.1 Line 6c; `hidotax.n11ins.2025` pp.9–10 |
| `hi.n11.l6d` | Other dependents | Other qualifying dependents (`l6c + l6d = us.dependents.count`) | integer | `hidotax.n11.2025` p.1 Line 6d; `hidotax.n11ins.2025` pp.9–10 |
| `hi.n11.l6e` | Total exemptions claimed | `l6a + l6b + l6c + l6d` | integer | `hidotax.n11.2025` p.1 Line 6e |
| `hi.n11.l7` | Federal adjusted gross income | `us.f1040.l11a` | whole dollars | `hidotax.n11.2025` p.2 Line 7; `hidotax.n11ins.2025` p.11 |
| `hi.n11.l8` | Difference in state/federal wages | `sum_over_hi_w2(max(0, box16 - box1))` (for COLA/ERS/LQA differences) | whole dollars | `hidotax.n11.2025` p.2 Line 8; `hidotax.n11ins.2025` p.11 |
| `hi.n11.l9` | Interest on out-of-state bonds | `hi.oos_muni_interest` (default `$0`) | whole dollars | `hidotax.n11.2025` p.2 Line 9; `hidotax.n11ins.2025` p.11 |
| `hi.n11.l10` | Other Hawaii additions to federal AGI | `$0` in Tier 1 (`Unsupported` if non-zero additions worksheet items supplied) | whole dollars | `hidotax.n11.2025` p.2 Line 10; `hidotax.n11ins.2025` pp.11–13, 31 |
| `hi.n11.l11` | Total Hawaii additions to federal AGI | `l8 + l9 + l10` | whole dollars | `hidotax.n11.2025` p.2 Line 11 |
| `hi.n11.l12` | Federal AGI plus Hawaii additions | `l7 + l11` | whole dollars | `hidotax.n11.2025` p.2 Line 12 |
| `hi.n11.l13` | Pensions taxed federally but not by HI | `hi.exempt_pension` (qualifying employer-funded / government pensions; excludes 401(k)/457/TSP/IRA unless qualifying rollover) | whole dollars | `hidotax.n11.2025` p.2 Line 13; `hidotax.n11ins.2025` p.13; `hileg.hrs235_7.2025` |
| `hi.n11.l14` | Social Security benefits taxed federally | `us.f1040.l6b` (100% of federally taxable SS and Tier 1 RRB) | whole dollars | `hidotax.n11.2025` p.2 Line 14; `hidotax.n11ins.2025` p.13 |
| `hi.n11.l15` | Military reserve / HI National Guard pay | `min($8,636, hi.military_reserve_guard_pay)` (per qualifying member) | whole dollars | `hidotax.n11.2025` p.2 Line 15; `hidotax.n11ins.2025` pp.2, 13–14 |
| `hi.n11.l16` | Payments to Individual Housing Account | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `hidotax.n11.2025` p.2 Line 16; `hidotax.n11ins.2025` p.14 |
| `hi.n11.l17` | Exceptional trees deduction | `$0` in Tier 1 (`Unsupported` if supplied > 0) | whole dollars | `hidotax.n11.2025` p.2 Line 17; `hidotax.n11ins.2025` p.14 |
| `hi.n11.l18` | Other Hawaii subtractions from FAGI | `max(0, sum(us.1099-int.*.box3) + sum(us.1099-oid.*.box8) - us.f8815.l14)` (`Unsupported` if other Subtractions Worksheet lines b–n supplied) | whole dollars | `hidotax.n11.2025` p.2 Line 18; `hidotax.n11ins.2025` pp.14–15, 31 |
| `hi.n11.l19` | Total Hawaii subtractions | `l13 + l14 + l15 + l16 + l17 + l18` | whole dollars | `hidotax.n11.2025` p.2 Line 19 |
| `hi.n11.l20` | Hawaii Adjusted Gross Income (HI AGI) | `l12 - l19` (`Unsupported` if `< 0` NOL) | whole dollars | `hidotax.n11.2025` p.2 Line 20; `hidotax.n11ins.2025` p.15 |

### Form N-11: Deductions, Exemptions, and Tax Computation (Pages 2–3)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `hi.n11.l22` | Total itemized deductions | `$0` in Tier 1 (`Unsupported` if HI itemizing elected or mandatory via `us.spouse.itemizes_separate`) | whole dollars | `hidotax.n11.2025` p.2 Line 22; `hidotax.n11ins.2025` pp.15–20 |
| `hi.n11.l23` | Standard Deduction | `$4,400` (`single`/`mfs`), `$6,424` (`hoh`), `$8,800` (`mfj`/`qss`); if `us.taxpayer.can_be_claimed_as_dependent`: `min(status_std, max($500, earned_income))` | whole dollars | `hidotax.n11.2025` p.2 Line 23; `hidotax.n11ins.2025` p.20; `hileg.hrs235_2_4.2025` |
| `hi.n11.l24` | Hawaii AGI minus deduction | `l20 - l23` (if non-itemizing) | whole dollars | `hidotax.n11.2025` p.2 Line 24; `hidotax.n11ins.2025` p.20 |
| `hi.n11.l25` | Exemptions | If neither disabled (`N-172`): `l6e * $1,144`. If Form N-172 disability applies: `$7,000` (1 disabled, replaces all regular/age/dep exemptions), `$8,144` (1 disabled + non-disabled spouse `< 65`), `$9,288` (1 disabled + non-disabled spouse `65+`), `$14,000` (both disabled) | whole dollars | `hidotax.n11.2025` p.3 Line 25; `hidotax.n11ins.2025` p.20; `hileg.hrs235_54.2025` |
| `hi.n11.l26` | Hawaii Taxable Income | `max(0, l24 - l25)` | whole dollars | `hidotax.n11.2025` p.3 Line 26; `hidotax.n11ins.2025` p.20 |
| `hi.n11.l27a` | Net capital gain (Alt. Tax Worksheet) | Line 14 of `Tax on Capital Gains Worksheet` if alternative tax applies (`min(ws.l17, ws.l18) == ws.l17` and `l26 > floor`); else `$0` | whole dollars | `hidotax.n11.2025` p.3 Line 27a; `hidotax.n11ins.2025` pp.21, 33 |
| `hi.n11.l27` | Hawaii Tax | Regular tax (`Tax Table` `$50` midpoint if `l26 < $100,000`, `Tax Rate Schedule` if `l26 >= $100,000`), or `min(regular_tax, tax(max(l26 - hawaii_net_cg, floor)) + (l26 - max(l26 - hawaii_net_cg, floor)) * 7.25%)` via `Tax on Capital Gains Worksheet` | whole dollars | `hidotax.n11.2025` p.3 Line 27; `hidotax.n11ins.2025` pp.21, 33, 36–48; `hileg.hrs235_51.2025` |
| `hi.n11.l28`–`l32` | Refundable credits | `$0` in Tier 1 (`Unsupported` if Form N-311 / Schedule X / Child Restraint / Schedule CR Part I claimed) | whole dollars | `hidotax.n11.2025` p.3 Lines 28–32; `hidotax.n11ins.2025` pp.21–22 |
| `hi.n11.l33` | Total Refundable Credits | `l28 + l29 + l30 + l31 + l32` | whole dollars | `hidotax.n11.2025` p.3 Line 33 |
| `hi.n11.l34` | Adjusted Tax Liability | `l27 - l33` | whole dollars | `hidotax.n11.2025` p.3 Line 34 |
| `hi.n11.l35` | Total Nonrefundable Credits (Sch. CR) | `$0` in Tier 1 (`Unsupported` if `hi.other_state_credit_claimed` or Sch. CR Part II claimed) | whole dollars | `hidotax.n11.2025` p.3 Line 35; `hidotax.n11ins.2025` p.22 |
| `hi.n11.l36` | Balance | `l34 - l35` | whole dollars | `hidotax.n11.2025` p.3 Line 36 |
| `hi.n11.l37` | Hawaii income tax withheld | `sum_state_w2_withholding("HI") + sum_state_1099_withholding("HI")` | whole dollars | `hidotax.n11.2025` p.3 Line 37; `hidotax.n11ins.2025` p.22 |
| `hi.n11.l38` | 2025 estimated tax payments | `hi.estimated_payments` | whole dollars | `hidotax.n11.2025` p.3 Line 38; `hidotax.n11ins.2025` p.22 |
| `hi.n11.l39` | 2024 overpayment applied to 2025 | `hi.prior_year_overpayment_applied` | whole dollars | `hidotax.n11.2025` p.3 Line 39; `hidotax.n11ins.2025` p.22 |
| `hi.n11.l40` | Amount paid with extension | `hi.extension_payments` | whole dollars | `hidotax.n11.2025` p.3 Line 40; `hidotax.n11ins.2025` p.22 |
| `hi.n11.l41` | Total Payments | `l37 + l38 + l39 + l40` | whole dollars | `hidotax.n11.2025` p.3 Line 41 |
| `hi.n11.l42` | Amount Overpaid | `l41 - l36` if `l41 > l36`, else `$0` | whole dollars | `hidotax.n11.2025` p.3 Line 42; `hidotax.n11ins.2025` p.22 |
| `hi.n11.l44` | Voluntary contributions total | `l43a + l43b + l43c` (default `$0`) | whole dollars | `hidotax.n11.2025` p.3 Lines 43–44 |
| `hi.n11.l45` | Overpayment after contributions | `max(0, l42 - l44)` | whole dollars | `hidotax.n11.2025` p.3 Line 45 |
| `hi.n11.l46` | Applied to 2026 estimated tax | `min(l45, max(0, hi.refund.apply_to_estimated_tax))` | whole dollars | `hidotax.n11.2025` p.4 Line 46 |
| `hi.n11.l47a` | Refund | `l45 - l46` (only issued if `l41 + l33` exceeds `l27 - l35` by at least `$1`) | whole dollars | `hidotax.n11.2025` p.4 Line 47a; `hidotax.n11ins.2025` p.21 |
| `hi.n11.l48` | Amount You Owe | `max(0, l36 - l41)` | whole dollars | `hidotax.n11.2025` p.4 Line 48; `hidotax.n11ins.2025` p.23 |
| `hi.summary.agi` | Hawaii AGI | `hi.n11.l20` | whole dollars | `hidotax.n11.2025` p.2 Line 20 |
| `hi.summary.taxable_income` | Hawaii taxable income | `hi.n11.l26` | whole dollars | `hidotax.n11.2025` p.3 Line 26 |
| `hi.summary.total_tax` | Hawaii total tax after nonrefundable credits | `max(0, hi.n11.l36)` | whole dollars | `hidotax.n11.2025` p.3 Line 36 |
| `hi.summary.refund_or_owed` | Net refund (+) or balance due (-) | `hi.n11.l41 - hi.n11.l36` | whole dollars | `hidotax.n11.2025` p.3–4 Lines 42, 48 |

## Conditions and edge cases

1. **Act 46, SLH 2024 TY2025 Bracket Widening & Standard Deduction (`hileg.hrs235_51.2025`, `hileg.hrs235_2_4.2025`, `hidotax.n11ins.2025` pp. 2, 20, 48):**
   - For taxable years beginning after Dec. 31, 2024, Hawaii widened all 12 progressive tax brackets (`1.40%` through `11.00%`) across Schedules I (`single`/`mfs`), II (`mfj`/`qss`), and III (`hoh`). Note that `n11ins.pdf` p. 2 prints `(Act 45, SLH 2024)` while the enacted Hawaii Revised Statutes (`HRS §§ 235-51, 235-2.4`) record `L 2024, c 46` (Act 46, SLH 2024).
   - For TY2025, the Hawaii standard deduction remains `$4,400` (`single`/`mfs`), `$6,424` (`hoh`), and `$8,800` (`mfj`/`qss`) (`HRS § 235-2.4(a)(2)(E)`); the next scheduled statutory increase to `$8,000`/`$12,000`/`$16,000` takes effect for taxable years beginning after Dec. 31, 2025 (`TY2026`).
   - Hawaii does **not** adopt federal TCJA standard deduction amounts, federal 65+/blind additional standard deductions, federal QBI deduction (`IRC § 199A`), or federal Schedule 1-A deductions (`O.B.B.B.A.`, because Hawaii's IRC conformity date is Dec. 31, 2024 under Act 123, SLH 2025; `n11ins` p. 2).
2. **Tax Table vs. Tax Rate Schedules (`hidotax.n11ins.2025` pp. 21, 36–48):**
   - When `hi.n11.l26 < $100,000`, Hawaii requires using the Tax Table (`$50`-wide bands `[lo, lo+50)` evaluated at midpoint `lo + 25` using the Tax Rate Schedule formula and rounded to nearest whole dollar). Note that DOTAX's printed Tax Table uses the whole-dollar rounded base amounts printed in the Tax Rate Schedules on p. 48 (which can differ by `$1` at a handful of bands from exact unrounded incremental summation, e.g., `14,400–14,450` HoH `$203` vs. `$202` and `96,000+` MFJ `$1` difference).
   - When `hi.n11.l26 >= $100,000`, Hawaii uses the Tax Rate Schedules (`p. 48`).
3. **7.25% Alternative Tax on Net Capital Gains (`hidotax.n11ins.2025` pp. 21, 33; `HRS § 235-51(f)`):**
   - Applies only if Hawaii taxable income (`hi.n11.l26`) exceeds `$24,000` (`single`/`mfs`), `$36,000` (`hoh`), or `$48,000` (`mfj`/`qss`), and the taxpayer has positive Hawaii net capital gain (`min(net_ltcg, net_cg) - Form N-158 line 4e > 0`).
   - Computes `ordinary_floor_ti = max(l26 - hawaii_net_cg, status_floor)` and taxes `ordinary_floor_ti` under the regular Tax Table / Rate Schedule plus `(l26 - ordinary_floor_ti) * 7.25%`. Uses the smaller of that sum and the regular tax on `l26`, and populates `hi.n11.l27a` with the net capital gain taxed at `7.25%`.
4. **Exemptions (`hidotax.n11ins.2025` pp. 9, 20; `HRS § 235-54`):**
   - Regular personal exemption is `$1,144` per taxpayer, eligible spouse, dependent, and an extra `$1,144` for taxpayer/spouse age 65 or over as of Jan. 1, 2026 (`dob < 1961-01-02`).
   - If taxpayer/spouse is certified blind, deaf, or totally disabled via Form N-172 (`hi.*.is_disabled_n172 = true`), the `$7,000` Disability Exemption replaces the `$1,144` regular personal exemption and disallows additional exemptions for dependents or age 65+ (max `$7,000` single, `$8,144` MFJ w/ non-disabled spouse `< 65`, `$9,288` MFJ w/ non-disabled spouse `65+`, `$14,000` MFJ both disabled).
5. **Retirement, Social Security, and U.S. Obligations (`hidotax.n11ins.2025` pp. 13–14, 31; `HRS § 235-7`):**
   - **Social Security & Tier 1 RRB (`Line 14`)**: 100% of federally taxable benefits (`us.f1040.l6b`) excluded.
   - **Employer-Funded & Government Pensions (`Line 13`)**: Qualifying distributions from non-contributory private employer pension plans and public/government retirement systems (federal civil service, military pension, state/county ERS) paid on retirement, disability, or death are 100% excluded. Employee-elective deferred compensation (`401(k)`, `457`, `TSP`, `SARSEP`) and self-funded `IRA` distributions remain taxable unless rolled over from an exempt employer-funded pension (`n11ins` p. 13).
   - **U.S. Government Obligations (`Line 18`)**: Interest on U.S. Treasury obligations and U.S. Savings Bonds (`1099-int.*.box3` + `1099-oid.*.box8`, net of Form 8815 excluded savings bond interest) is 100% excluded.
   - **Military Reserve / HI National Guard (`Line 15`)**: Up to `$8,636` per qualifying member excluded.
6. **Whole-Dollar Rounding (`hidotax.n11ins.2025` p. 11):** All dollar entries on Form N-11 are rounded to the nearest whole dollar (`< $0.50` down, `>= $0.50` up; `Money::round_dollars`).
7. **County GET & Local Income Tax Note:** Hawaii imposes no county or municipal individual income tax on Form N-11 (`has_local_tax = false` in `register_tier1_resident_interview`). Form N-11 Lines 51–53 collect Hawaii General Excise Tax (GET) IDs and gross receipts only for Schedule C/E/F filers.
8. **Conformance & Scope Gate (`hi.scope`, `t4a-testkit::conformance` Checks 3 & 8):**
   - **Clean `$0`-income resident baseline (Check 3):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `hi.residency = "full_year_resident"` leaves all optional Hawaii facts (`hi.estimated_payments`, `hi.other_state_credit_claimed`, `hi.oos_muni_interest`, `hi.exempt_pension`, `hi.military_reserve_guard_pay`, `hi.taxpayer.is_disabled_n172`, `hi.unsupported.*`, etc.) defaulting cleanly to `false`/`$0`. With `$0` income, `hi.n11.l26 = $0`, `hi.n11.l27 = $0`, `hi.summary.total_tax = $0`, and zero `Error` or `Unsupported` diagnostics are emitted.
   - **Scope gate (`hi.scope`):** `hi.scope` must read `hi.residency` (emitting `Diagnostic::unsupported` `"hi.residency"` when `!= "full_year_resident"` because Form N-15 is out of Tier 1 scope), `hi.other_state_credit_claimed` (emitting `Diagnostic::unsupported` `"hi.other_state_credit_claimed"` when `true`), `hi.unsupported.*` (including `hi.unsupported.test`), and out-of-scope Schedule X / Schedule CR / Form N-311 / Hawaii itemized deduction / special-form triggers so `export_pdf` refuses cleanly in Check 8.

## Worked examples (become tests)

All 6 scenarios in `fixtures/states/2025/hi/` are hand-derived from the rules above:

| Fixture | Scenario | Key Inputs | Expected Highlights |
|---|---|---|---|
| `hi-single-w2.toml` | Single W-2 | Single, W-2 `$60,019`, HI wh `$3,200` | `l7 = 60019`, `l23 = 4400`, `l25 = 1144`, `l26 = 54475`, `l27 = 3031`, `l37 = 3200`, `l42 = 169`, `l47a = 169` |
| `hi-mfj-dependents.toml` | MFJ + 2 dependents | MFJ, W-2 `$80,005` + `$40,000`, HI wh `$5,000`, 2 children | `l6e = 4`, `l23 = 8800`, `l25 = 4576`, `l26 = 106629`, `l27 = 5886`, `l41 = 5000`, `l48 = 886` |
| `hi-senior-retirement-ss.toml` | Single senior + pension + SS | Age 68, W-2 `$15,063` (HI wh `$400`), govt/employer pension `$24,000` (`hi.exempt_pension`), bank int `$6,000`, SS `$20,000` (taxable `$17,000`) | `l7 = 62063`, `l13 = 24000`, `l14 = 17000`, `l20 = 21063`, `l23 = 4400`, `l6e = 2`, `l25 = 2288`, `l26 = 14375`, `l27 = 287`, `l47a = 113` |
| `hi-investor-treasury-cg.toml` | Single investor + Treasury + 7.25% CG | W-2 `$50,019` (HI wh `$2,500`), bank int `$1,000`, US Treasury int `$4,000`, LTCG `$30,000` | `l7 = 85019`, `l18 = 4000`, `l20 = 81019`, `l26 = 75475`, `l27a = 30000`, `l27 = 4532` (saves `$95` vs regular `$4,627`), `l48 = 2032` |
| `hi-high-earner.toml` | MFJ high-earner (11% bracket) | MFJ, W-2 `$450,005` + `$300,000` (HI wh `$55,000`), 1 child | `l6e = 3`, `l23 = 8800`, `l25 = 3432`, `l26 = 737773`, `l27 = 61587`, `l48 = 6587` |
| `hi-part-year-unsupported.toml` | Part-year boundary | `hi.residency = "part_year_resident"` | Emits `Unsupported` on `hi.residency` (Form N-15 out of Tier 1 scope) |

## Changes from prior year

- **Widened tax brackets (`hileg.hrs235_51.2025`; `hidotax.n11ins.2025` p. 2, p. 48):** Effective for taxable years beginning after Dec. 31, 2024 (`TY2025`), Act 46, SLH 2024 significantly widened the lower and middle income bracket thresholds across all filing statuses (e.g., `1.40%` bracket expanded from `$2,400` to `$9,600` Single / `$19,200` MFJ; top `11.00%` threshold shifted to `$325,000` Single / `$650,000` MFJ).
- **Standard deduction (`hileg.hrs235_2_4.2025`; `hidotax.n11ins.2025` p. 20):** Remains at `$4,400` Single/MFS, `$6,424` HoH, `$8,800` MFJ/QSS for TY2025 (doubled starting TY2024 under Act 46, SLH 2024; next scheduled increase to `$8,000`/`$12,000`/`$16,000` takes effect in TY2026).
- **Military reserve / HI National Guard exclusion (`hidotax.n11ins.2025` p. 2, Line 15):** Increased to `$8,636` for TY2025.
- **IRC conformity (`hidotax.n11ins.2025` p. 2):** Updated to Dec. 31, 2024 (`Act 123, SLH 2025`).

## Open questions

- None for Tier 1 full-year resident Form N-11 computation; all parameters and formulas are directly verified in `hidotax.n11.2025`, `hidotax.n11ins.2025`, `hileg.hrs235_51.2025`, `hileg.hrs235_54.2025`, `hileg.hrs235_7.2025`, and `hileg.hrs235_2_4.2025`.

## Verification Log

- **2026-11-21 (Stage B — Independent Spec Verifier):**
  - **Sources (`research/sources/hi-2025.toml`):** `cargo xtask fetch-sources --filter hi-2025.toml` verified all `11/11` primary HI-DOTAX / HI-Legislature sources against SHA-256-pinned cached files in `T4A_CACHE_DIR`.
  - **Primary PDFs/HTMLs & `crates/t4a-states-2025/params/hi.toml`:**
    - Verified Form N-11 (`hidotax.n11.2025` pp.1–4) line numbers `6a`–`6e`, `7`–`27a`, `28`–`49`, and questionnaire `51`–`53` (noting `hidotax.n11ins.2025` p.23 mislabels the questionnaire as lines `53`–`55`).
    - Verified `hidotax.n11ins.2025` p.2, p.4, p.9, pp.11–15, pp.20–23, pp.31–33, pp.36–48 and `hileg.hrs235_51.2025`, `hileg.hrs235_54.2025`, `hileg.hrs235_7.2025`, `hileg.hrs235_2_4.2025`: Act 46 SLH 2024 TY2025 widened 12-bracket schedules (`1.40%`–`11.00%`) across Schedules I (`single`/`mfs`), II (`mfj`/`qss`), and III (`hoh`); standard deduction (`$4,400`/`$6,424`/`$8,800`, dependent floor `$500`); exemptions (`$1,144` regular/dep/65+, `$7,000`/`$8,144`/`$9,288`/`$14,000` Form N-172 disability); `7.25%` alternative max net capital gains Tax Worksheet (`Line 27a`, floors `$24k`/`$36k`/`$48k`); Tax Table (`< $100k` `$50` bands) vs. Tax Rate Schedules (`>= $100k`); 100% SS/Tier 1 RRB, qualifying employer-funded/government pension, U.S. obligation interest, and `$8,636` military reserve / HI National Guard exclusions.
    - Verified `us.*` node IDs referenced in this spec exist in `crates/t4a-fed-2025/src/rules/`.
  - **Formal & Conformance Checks:**
    - `formal/z3/verify_brackets.py` proved exact boundary continuity, bounds (`0..10^9`), and whole-dollar/exact monotonicity for `hi.toml [tax_brackets]` across all 5 statuses (`0` failures).
    - Python Tax Table (`< $100k`) + Tax Rate Schedule (`>= $100k`) monotonicity sweep across `4,028` points in `$0..$1,000,000` confirmed `0` dips across all 5 filing statuses (`Check 6`).
    - Confirmed `Check 3` `$0`-income baseline readiness and `Check 8` `hi.scope` boundary (`hi.residency`, `hi.other_state_credit_claimed`, `hi.unsupported.*`).
  - **Fixtures (`fixtures/states/2025/hi/*.toml`):** Verified all `[expected]` values are quoted TOML strings, cross-checked all state calculations against `hidotax.n11ins.2025` Tax Table (`14,350–14,400`=`$287`, `45,450–45,500`=`$2,357`, `54,450–54,500`=`$3,031`, `75,450–75,500`=`$4,627`) and Schedule II, and ran federal-only `t4a check` (`jurisdictions = ["us"]` + `us.*` facts/expected): `6/6` passed (`0` failures, `0` unread facts, `0` derived-node fact bugs).

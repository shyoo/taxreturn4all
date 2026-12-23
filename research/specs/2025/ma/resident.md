# Form 1: Massachusetts Resident Income Tax Return — TY2025

| | |
|---|---|
| Form | `f1` (Form 1, plus Schedules B, D, Y, and 4% Surtax) |
| Sources | `ma-dor.form1.2025`, `ma-dor.form1i.2025`, `ma-dor.sch4surtax.2025`, `ma-dor.schb.2025`, `ma-dor.schd.2025`, `ma-dor.schy.2025`, `ma-dor.schojc.2025`, `ma-dor.form1nrpyi.2025`, `ma-leg.mgl-c62-s3.2025`, `ma-leg.mgl-c62-s4.2025`, `ma-leg.mgl-c62-s6.2025` |
| Author | Worker W3a-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification (Worker W3a-Stage-B) |
| Scope | Partially supported (Tier 1): Full-year Massachusetts residents (`ma.residency == "full_year_resident"`) on Form 1 with W-2 wages, taxable pensions/annuities (with Social Security exempt), MA bank and non-MA bank interest (with U.S. government obligations exempt), ordinary dividends, short-term capital gains (`8.5%`) and long-term capital gains (`5%`) without collectibles/pre-1996 installment sales/QSB overrides, Form 1 Line 11a/11b FICA/Medicare/MA retirement deduction (`$2,000` cap per spouse), Line 14 rental deduction (50% up to `$4,000` / `$2,000` MFS), Line 2 personal/dependent/age 65+/blindness exemptions (plus excess exemption overflow to Schedule B / Schedule D), No Tax Status (Line 27), Limited Income Credit (Line 29), Schedule 4% Surtax above `$1,083,150` (Line 28b), refundable Child and Family Tax Credit (`$440` per qualifying dependent, Line 46), MA withholding, and MA estimated payments. Explicit `Unsupported` boundaries: part-year/nonresident returns (Form 1-NR/PY, `ma.nonresident_part_year`), Schedule OJC other-state credit (`ma.other_state_credit`), MA EITC (`ma.eitc`), Senior Circuit Breaker Credit (`ma.senior_circuit_breaker`), Schedule C/E/F business/pass-through income, Schedule X/Y complex adjustments, collectibles (`12%`) / Schedule D-IS, Schedule HC health care penalty (`ma.health_care_penalty`), Use Tax (`ma.use_tax`), and excess PFML withholding. |

## Inputs

### Federal Facts and Source Documents Consumed

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh` (note: federal `qss` maps to `mfj` or `single` depending on MA eligibility; flag `qss` or map consistently per Form 1 Instructions p.9) | Form 1 p.1, Line 1; Form 1I p.9 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth for age 65+ before 2026 (`$700` each) | Form 1 p.1, Line 2c; Form 1I p.10 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Bool | Legal blindness (`$2,200` each) | Form 1 p.1, Line 2d; Form 1I p.10 |
| `us.dependents.count` | Int | Number of qualifying dependents (`$1,000` each) | Form 1 p.1, Line 2b; Form 1I p.10 |
| `us.person.N.dob` / `.relationship` / `.is_disabled` | Date / Text / Bool | Used to determine Child & Family Tax Credit qualifying dependents (under age 13 on 12/31/2025, or disabled/age 65+) | Form 1 p.4, Line 46; Form 1I p.17 |
| `us.w2.*.box1` / `box4` / `box6` / `box15` / `box16` / `box17` | Money / Text | Wages (Box 16 if MA public pension employee, else Box 1), FICA Social Security (Box 4) & Medicare (Box 6) for Line 11a/11b, and MA withholding (Box 17) | Form 1I pp.10–12, 16 |
| `us.1099-int.*.box1` / `box3` / `box8` / `box15` / `box17` | Money / Text | Interest (`box1` bank/corporate; `box3` U.S. obligations, exempt in MA; `box8` tax-exempt muni interest) | Form 1I pp.6, 11, 24–25 |
| `us.1099-div.*.box1a` / `box14` / `box16` | Money / Text | Ordinary dividends (`box1a`) and MA withholding | Form 1I p.24; Schedule B |
| `us.1099-r.*.box2a` / `box1` / `box14` / `box15` | Money / Text | Taxable pensions/annuities (`box2a`, or `box1`) and MA withholding | Form 1I pp.10–11 |
| `us.schd.l7` / `us.schd.l15` | Money | Federal net short-term (`l7`) and long-term (`l15`) capital gains/losses for Schedule B Part 2 (`8.5%`) and Schedule D (`5%`) | Form 1I pp.25–29 |
| `us.f1040.l27a` | Money | Federal EIC (triggers `ma.eitc` boundary check if > 0) | Form 1I p.17, Line 43 |

### Massachusetts State Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ma.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | Form 1I pp.5–6 |
| `ma.estimated_payments` | Money | 2025 MA estimated tax payments / extension / 2024 overpayment applied | Form 1 p.4, Lines 39–41 |
| `ma.other_state_credit_claimed` | Bool | Claiming Schedule OJC credit for taxes paid to another jurisdiction | Form 1I pp.14–15, Line 30 |
| `ma.bank_interest` | Money | Interest from Massachusetts banks (Form 1 Line 5; subset of `1099-int.box1`; remainder goes to Schedule B Line 1) | Form 1 p.2, Line 5; Form 1I p.11 |
| `ma.interest.non_ma_muni` | Money | Interest from obligations of other states/political subdivisions (Schedule B Line 3, taxable in MA) | Form 1I pp.6, 24 |
| `ma.rent_paid` | Money | Total qualified rent paid in 2025 for principal residence in MA (Form 1 Line 14a; 50% capped at `$4,000` / `$2,000` MFS) | Form 1 p.2, Line 14; Form 1I p.12 |
| `ma.retirement.exempt_gov_pension` | Money | Exempt contributory U.S./MA government or military pension included on 1099-R | Form 1I pp.6, 10–11 |
| `ma.child_family_credit.qualifying_count` | Int (optional) | Explicit override count of qualifying individuals for Line 46 (`$440` each) | Form 1I p.17, Line 46 |
| `ma.health_coverage.mcc_full_year` | Bool (optional, default `true`) | Full-year Minimum Creditable Coverage (if explicitly `false`, triggers `ma.health_care_penalty` Unsupported boundary; missing defaults cleanly to `true` so `$0`-income baseline does not block) | Form 1I pp.3, 16, Line 35 |
| `ma.unsupported.*` | Any | Escape-hatch / boundary flags for unimplemented schedules/credits | Engine boundary convention |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ma.f1.l2a` | Personal exemptions | `$4,400` (`single`/`mfs`), `$6,800` (`hoh`), `$8,800` (`mfj`) | dollars | Form 1I p.10, Line 2a |
| `ma.f1.l2b` | Dependent exemptions | `us.dependents.count * $1,000` | dollars | Form 1I p.10, Line 2b |
| `ma.f1.l2c` | Age 65 or over before 2026 | `count(taxpayer/spouse age >= 65 on 12/31/2025) * $700` | dollars | Form 1I p.10, Line 2c |
| `ma.f1.l2d` | Blindness exemption | `count(taxpayer/spouse blind) * $2,200` | dollars | Form 1I p.10, Line 2d |
| `ma.f1.l2g` | Total exemptions | `l2a + l2b + l2c + l2d + l2e + l2f` | dollars | Form 1I p.10, Line 2g |
| `ma.f1.l3` | Wages, salaries, tips, etc. | `Σ W-2.box16` (if `box15 == "MA"` and `box16 > box1`, else `box1`) | dollars | Form 1I p.10, Line 3 |
| `ma.f1.l4` | Taxable pensions and annuities | `max(0, Σ 1099-R.box2a - ma.retirement.exempt_gov_pension)` | dollars | Form 1I pp.10–11, Line 4 |
| `ma.f1.l5` | Massachusetts bank interest | `ma.bank_interest` (fully taxable; `$100/$200` exemption repealed eff. TY2024) | dollars | Form 1I p.11, Line 5 |
| `ma.f1.l10` | Total 5.0% income | `l3 + l4 + l5 + l6a + l6b + l7 + l8a + l8b + l9` | dollars | Form 1 p.2, Line 10 |
| `ma.f1.l11a` | Taxpayer FICA / Medicare / MA ret. | `min($2,000, taxpayer W-2 box 4 + W-2 box 6 + half SE tax)` | dollars | Form 1I pp.11–12, Line 11 |
| `ma.f1.l11b` | Spouse FICA / Medicare / MA ret. | `min($2,000, spouse W-2 box 4 + W-2 box 6)` (if MFJ) | dollars | Form 1I pp.11–12, Line 11 |
| `ma.f1.l14` | Rental deduction | `min(0.50 * ma.rent_paid, rental_max(status))` (`$4,000`; `$2,000` MFS) | dollars | Form 1I p.12, Line 14 |
| `ma.f1.l16` | Total deductions | `l11a + l11b + l14 + l15` | dollars | Form 1 p.2, Line 16 |
| `ma.f1.l17` | 5.0% income after deductions | `max(0, l10 - l16)` | dollars | Form 1I p.12, Line 17 |
| `ma.f1.l18` | Total exemption amount | `l2g` | dollars | Form 1 p.2, Line 18 |
| `ma.f1.l19` | 5.0% income after exemptions | `max(0, l17 - l18)` | dollars | Form 1I p.12, Line 19 |
| `ma.schb.l9` | Net non-MA-bank interest & dividends | `max(0, (Σ 1099-INT.box1 - ma.bank_interest) + Σ 1099-OID.box1 + Σ 1099-DIV.box1a + ma.interest.non_ma_muni)` (excludes `1099-INT.box3` U.S. obligations) | dollars | Form 1I pp.24–25, Sch B |
| `ma.schb.l19c` | Net short-term capital gains/(losses) | `us.schd.l7` (Tier 1: no collectibles/4797/carryover overrides) | dollars | Form 1I pp.25–26, Sch B |
| `ma.schb.l35` | Adjusted interest, dividends, STCG | `max(0, l9 - min(2000, ST/LT loss offsets)) + max(0, net_stcg_after_lt_loss)` | dollars | Form 1I pp.26–27, Sch B |
| `ma.schb.l36` | Excess exemptions applied to Sch B | If not `mfs`: `min(l35, max(0, l18 - l17))`; else `0` | dollars | Form 1I pp.12, 27 |
| `ma.schb.l37` | Schedule B taxable base | `max(0, l35 - l36)` | dollars | Schedule B, Line 37 |
| `ma.schb.l38` | Interest & dividends to Form 1 Line 20 | `min(l9, l37)` | dollars | Schedule B, Line 38 |
| `ma.schb.l39` | Taxable 8.5% short-term gains | `max(0, l37 - l38)` | dollars | Schedule B, Line 39 |
| `ma.f1.l20` | Interest and dividend income | `ma.schb.l38` | dollars | Form 1I p.12, Line 20 |
| `ma.f1.l21` | Total taxable 5.0% income | `l19 + l20` | dollars | Form 1 p.2, Line 21 |
| `ma.f1.l22` | Tax on 5.0% income | If `l21 <= $9`: `$0`; if `$9 < l21 <= $24,000`: Tax Table `(lo, hi]` `$50` bins (`round_dollars(0.05 * (floor((l21 - 1) / 50) * 50 + 25))`, e.g., `$1` for `($9, $50]`, `$1,199` for `($23,950, $24,000]`); else (`l21 > $24,000`): `round_dollars(l21 * 0.05)` | dollars | Form 1I pp.12, 38, Line 22 |
| `ma.f1.l23a` | Tax on 8.5% ST capital gains | `round_dollars(ma.schb.l39 * 0.085)` | dollars | Form 1I p.13, Line 23a |
| `ma.f1.l23` | Total tax on Schedule B gains | `l23a + l23b` (`l23b = 0` in Tier 1) | dollars | Form 1 p.2, Line 23 |
| `ma.schd.l19` | Net long-term capital gains after offsets | `max(0, us.schd.l15 - ST_loss_offset)` | dollars | Form 1I pp.27–29, Sch D |
| `ma.schd.l20` | Excess exemptions applied to Sch D | If not `mfs`: `min(l19, max(0, (l18 - l17) - ma.schb.l36))`; else `0` | dollars | Form 1I pp.12, 29 |
| `ma.schd.l21` | Taxable long-term capital gains | `max(0, ma.schd.l19 - ma.schd.l20)` | dollars | Schedule D, Line 21 |
| `ma.f1.l24` | Tax on long-term capital gains | `round_dollars(ma.schd.l21 * 0.05)` | dollars | Form 1I pp.13, 29, Line 24 |
| `ma.f1.ws.agi.l7` | Massachusetts AGI (Worksheet) | `l10 - schy_agi_ded + max(0, schb_l35) + max(0, schd_l19)` | dollars | Form 1I p.13, MA AGI WS |
| `ma.f1.l27` | No Tax Status indicator | True if not `mfs` and `ma.f1.ws.agi.l7 <= nts_threshold(status, dependents)` | bool | Form 1I pp.13–14, Line 27 |
| `ma.f1.l28a` | Income tax before 4% surtax | `0` if No Tax Status (`l27`), else `l22 + l23 + l24 + l25 + l26` | dollars | Form 1I p.14, Line 28a |
| `ma.sch4surtax.l4` | Combined taxable income for 4% surtax | `max(0, l19) + max(0, ma.schb.l37) + max(0, ma.schd.l21)` | dollars | Schedule 4% Surtax, Lines 1–4 |
| `ma.f1.l28b` | 4% Surtax | `round_dollars(max(0, ma.sch4surtax.l4 - $1,083,150) * 0.04)` | dollars | Schedule 4% Surtax, Lines 5–7; Form 1I p.14 |
| `ma.f1.l28` | Total Tax | `l28a + l28b` | dollars | Form 1I p.14, Line 28 |
| `ma.f1.l29` | Limited Income Credit | If eligible (not `mfs`, not NTS, `agi <= lic_max`): `max(0, l28 - round_dollars(0.10 * (agi - nts_threshold)))`; else `0` | dollars | Form 1I p.14, Line 29 |
| `ma.f1.l32` | Income Tax After Credits | `max(0, l28 - (l29 + l30 + l31))` | dollars | Form 1 p.3, Line 32 |
| `ma.f1.l37` | Tax after credits, use tax & HC penalty | `l32 + l33 + l34 + l35` (`l33=l34=l35=0` in Tier 1) | dollars | Form 1 p.3, Line 37 |
| `ma.f1.l38` | Total MA income tax withheld | `sum_state_w2_withholding("MA") + sum_state_1099_withholding("MA")` | dollars | Form 1I p.16, Line 38 |
| `ma.f1.l46` | Child and Family Tax Credit | If not `mfs`: `qualifying_dependents * $440`; else `0` | dollars | Form 1I p.17, Line 46; M.G.L. c. 62, § 6(x) |
| `ma.f1.l48` | Total refundable credits | `l43 + l44 + l46 + l47` | dollars | Form 1 p.4, Line 48 |
| `ma.f1.l51` | Total withholding, payments & credits | `l38 + l39 + l40 + l41 + l48 + l49 + l50` | dollars | Form 1 p.4, Line 51 |
| `ma.f1.l52` | Overpayment | `max(0, l51 - l37)` | dollars | Form 1 p.4, Line 52 |
| `ma.f1.l55` | Tax due | `max(0, l37 - l51)` | dollars | Form 1 p.4, Line 55 |
| `ma.summary.agi` | Massachusetts AGI | `ma.f1.ws.agi.l7` | dollars | Form 1I p.13 |
| `ma.summary.total_tax` | Massachusetts total tax | `ma.f1.l37` | dollars | Form 1 p.3, Line 37 |
| `ma.summary.refund_or_owed` | Massachusetts refund or amount owed | `ma.f1.l51 - ma.f1.l37` (positive = refund, negative = owed) | dollars | Form 1 p.4, Lines 52, 55 |

## Conditions and edge cases

1. **No General Standard Deduction; Personal & Additional Exemptions (`Form 1`, Lines 2a–2g):**
   - Massachusetts has no general standard deduction; taxpayers deduct personal exemptions (`$4,400` Single/MFS, `$6,800` HOH, `$8,800` MFJ), `$1,000` per dependent, `$700` per spouse age 65+ before 2026, and `$2,200` per blind spouse.
   - If exemptions exceed Part B 5.0% income after deductions (`l18 > l17`), and filing status is not `mfs`, unused exemptions reduce Schedule B (`l36`) first and Schedule D (`l20`) second (`Form 1I` p.12).
2. **Short-Term Capital Gains (`8.5%`) vs. Long-Term Capital Gains (`5%`) & Bank Interest:**
   - Under M.G.L. c. 62, § 4(a)(1), short-term capital gains on Schedule B Line 39 are taxed at **`8.5%`** (effective since TY2023), while long-term capital gains (excluding collectibles) on Schedule D Line 22 and ordinary/interest/dividend income are taxed at **`5.0%`**.
   - Up to `$2,000` of net short-term capital losses (Schedule B Line 20) and remaining net long-term capital losses (Schedule D Line 16, combined `$2,000` cap) can offset Schedule B interest and dividends (`Form 1I` pp.26–27).
   - **MA Bank Interest Exemption Repealed:** The prior `$100` (`$200` MFJ) deduction for MA bank interest (M.G.L. c. 62, § 3(B)(a)(6)) was repealed effective TY2024; 100% of Form 1 Line 5 MA bank interest is taxable (`Form 1I` p.11).
3. **4% Millionaires Surtax (`$1,083,150` TY2025 Threshold):**
   - Per `2025 Schedule 4% Surtax` and `Form 1I` pp.3, 14, taxable income combined across Form 1 Line 19 (not < 0), Schedule B Line 37 (not < 0), and Schedule D Line 21 (not < 0) exceeding **`$1,083,150`** is taxed an additional **`4%`** on Form 1 Line 28b. A negative amount in any part cannot reduce another part (`M.G.L. c. 62, § 4(d)`).
4. **Child and Family Tax Credit (`$440`, Form 1 Line 46):**
   - Refundable credit of **`$440`** per qualifying individual (child dependent under age 13 on 12/31/2025, dependent/spouse incapable of self-care living with taxpayer, or dependent age 65+/disabled). Not allowed for `mfs` (`Form 1I` p.17).
5. **Social Security, U.S. Government Obligations, and FICA/Medicare Deduction:**
   - U.S. Social Security benefits and interest on direct U.S. debt obligations (`1099-INT` Box 3) are exempt (`Form 1I` pp.6, 25).
   - Employee Social Security + Medicare (`W-2` Boxes 4 + 6), Railroad Retirement, and U.S./MA contributory retirement contributions are deductible on Form 1 Lines 11a/11b up to **`$2,000` per spouse** (`Form 1I` pp.11–12).
6. **Explicit `Unsupported` Tier 1 Boundaries:**
   - `ma.nonresident_part_year`: `ma.residency != "full_year_resident"` (Form 1-NR/PY).
   - `ma.other_state_credit`: `ma.other_state_credit_claimed == true` (Schedule OJC).
   - `ma.eitc`: `us.f1040.l27a > $0` or `ma.unsupported.eitc == true` (MA EIC at 40% of federal EIC, Form 1 Line 43).
   - `ma.senior_circuit_breaker`: `ma.unsupported.senior_circuit_breaker == true` (Schedule CB, max `$2,820`).
   - `ma.health_care_penalty`: `ma.health_coverage.mcc_full_year == false` (Schedule HC penalty, Form 1 Line 35).
   - `ma.business_income` / `ma.collectibles_gains` / `ma.use_tax`: Schedule C/E/F, 12% collectibles, Schedule D-IS, Schedule Y lines beyond Tier 1, or `ma.unsupported.*`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/ma/ma-single-w2-renter.toml` | Single full-year resident, W-2 `$80,000` (FICA+Med `$6,120` -> capped `$2,000`), MA withholding `$3,500`, rent `$24,000` (`50% = 12,000` -> capped `$4,000`) | `l2a = 4400`, `l11a = 2000`, `l14 = 4000`, `l16 = 6000`, `l17 = 74000`, `l19 = 69600`, `l21 = 69600`, `l22 = 3480`, `l28 = 3480`, `l52 = 20` |
| `fixtures/states/2025/ma/ma-mfj-dependents-cfc.toml` | MFJ, 2 children ages 8 & 10 (born 2017 & 2015, both < 13), W-2 `$110,000` (FICA+Med `$8,415` -> capped `$2,000`), MA withholding `$4,000` | `l2a = 8800`, `l2b = 2000`, `l2g = 10800`, `l11a = 2000`, `l17 = 108000`, `l19 = 97200`, `l22 = 4860`, `l46 = 880` (`2 * 440`), `l51 = 4880`, `l52 = 20` |
| `fixtures/states/2025/ma/ma-senior-ss-treasury-exempt.toml` | Single age 68 (1957), Social Security `$28,000`, private pension `$40,000`, U.S. Treasury interest `$3,000`, MA bank interest `$1,500` | `l4 = 40000`, `l5 = 1500`, `l10 = 41500`, `l2a = 4400`, `l2c = 700`, `l2g = 5100`, `l19 = 36400`, `l22 = 1820` |
| `fixtures/states/2025/ma/ma-investor-stcg-ltcg-surtax.toml` | Single, W-2 `$1,000,000` (`FICA+Med` > `$2,000` -> capped `$2,000`), STCG `$100,000` (`8.5%`), LTCG `$200,000` (`5%`), U.S. Treasury `$10,000` (exempt) | `l19 = 993600` (`1,000,000 - 2,000 - 4,400`), `schb.l39 = 100000`, `schd.l21 = 200000`, `l22 = 49680`, `l23a = 8500`, `l24 = 10000`, `l28a = 68180`, surtax base `1,293,600 - 1,083,150 = 210,450`, `l28b = 8418`, `l28 = 76598` |
| `fixtures/states/2025/ma/ma-other-state-credit-boundary.toml` | Full-year MA resident with `ma.other_state_credit_claimed = true` | Emits `expected_unsupported = ["ma.other_state_credit"]` |

## Changes from prior year

- **4% Surtax Threshold (`2025 Schedule 4% Surtax`, Line 5; `Form 1I` p.3):** Inflation-adjusted from `$1,053,750` (TY2024) to **`$1,083,150`** (TY2025).
- **Senior Circuit Breaker Credit (`Form 1I` p.3):** Maximum credit increased to **`$2,820`**, assessed value limit to **`$1,298,000`**, and income limits to `$75,000` (Single), `$94,000` (HOH), `$112,000` (MFJ).
- **Non-conformity to P.L. 119-21 (`Form 1I` pp.4–5):** Massachusetts does not adopt federal deductions for tip income (IRC § 224) or overtime pay (IRC § 225).
- **MA Bank Interest Exemption Repeal:** The `$100`/`$200` deduction (M.G.L. c. 62, § 3(B)(a)(6)) remains repealed (eliminated effective TY2024 under the FY2025 Budget Act; `Form 1I` p.11).

## Open questions

- **Federal `qss` filing status mapping:** Massachusetts Form 1 has four filing statuses (`single`, `mfj`, `mfs`, `hoh`) and no separate Qualifying Surviving Spouse checkbox (`Form 1I` p.9); federal `qss` filers generally file `hoh` (if maintaining a home for a dependent child) or `single` on Form 1 unless filing a joint return in the year of spouse's death. Tier 2 should clarify explicit `ma.filing_status` override vs. `qss` boundary.

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `ma.residency = "full_year_resident"` defaults all optional MA facts (`ma.bank_interest = $0`, `ma.interest.non_ma_muni = $0`, `ma.rent_paid = $0`, `ma.retirement.exempt_gov_pension = $0`, `ma.estimated_payments = $0`, `ma.other_state_credit_claimed = false`, `ma.health_coverage.mcc_full_year = true`, `ma.child_family_credit.qualifying_count` unset) cleanly, producing `ma.f1.l27 = true` (No Tax Status), `ma.f1.l28 = $0`, `ma.summary.total_tax = $0`, and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** On pure W-2 wage sweeps across `$0..$1M`, `ma.f1.l22` is `0` up to No Tax Status (`$8,000` Single / `$16,400` MFJ), transitions smoothly via Limited Income Credit (`10%` of MA AGI excess over NTS threshold, capped by base tax), and uses the `(lo, hi]` `$50`-bin Tax Table up to `$24,000` (`$1,199` at `$24,000` -> `$1,200` at `$24,001`) and flat `5%` above `$24,000` (with `4%` surtax only above `$1,083,150`). Z3 `[flat_tax]` proofs confirm zero discontinuities or dips across `[0, 10^9]`.
- **Check 8 (`ma.scope` export refusal readiness):** `ma.scope` reads `ma.residency` (non-`full_year_resident`), `ma.other_state_credit_claimed`, `ma.health_coverage.mcc_full_year == false`, `ma.unsupported.*`, plus computed triggers (`us.f1040.l27a > $0`, Schedule C/E/F business income, 12% collectibles/installment sales), emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

Verified (2026-11-21) by Worker W3a-Stage-B against cached primary sources (`$env:T4A_CACHE_DIR`):
- `cargo xtask fetch-sources --filter ma-2025.toml`: 11/11 MA sources SHA-256 verified (`ma-dor.form1.2025`, `ma-dor.form1i.2025`, `ma-dor.sch4surtax.2025`, `ma-dor.schb.2025`, `ma-dor.schd.2025`, `ma-dor.schy.2025`, `ma-dor.schojc.2025`, `ma-dor.form1nrpyi.2025`, `ma-leg.mgl-c62-s3.2025`, `ma-leg.mgl-c62-s4.2025`, `ma-leg.mgl-c62-s6.2025`).
- `ma-dor.form1.2025.pdf`, `ma-dor.form1i.2025.pdf` (pp.3–5, 9–17, 21–29, 38), `ma-dor.sch4surtax.2025.pdf`, `ma-dor.schb.2025.pdf`, `ma-dor.schd.2025.pdf`, `ma-dor.schy.2025.pdf` & `M.G.L. c. 62 §§ 3, 4, 6`: confirmed `5%` Part B/A/C rates, `8.5%` STCG, `12%` Collectibles, `$1,083,150` TY2025 4% Surtax threshold, repeal of `$100/$200` MA bank interest exemption, `$4,400/$6,800/$8,800` personal exemptions (`+$1,000` dependent, `+$700` age 65+ verified in Form 1I p.10 despite a stray digit artifact on Form 1 p.1, `+$2,200` blind), `$2,000` FICA/Medicare cap per spouse, `$4,000` (`$2,000` MFS) rental deduction cap, `$2,000` capital loss offset cap, No Tax Status (`$8,000`/`$16,400`/`$14,400` + `$1,000`/dep) & Limited Income Credit (`$14,000`/`$28,700`/`$25,200` + `$1,750`/dep, `10%` excess), `$440` Child & Family Tax Credit (`§ 6(x)`), MA Tax Table `(lo, hi]` `$50`-bin rule up to `$24,000` (`$1,199`), and fixed `ma.f1.l22` spec formula from `floor(l21/50)` to `floor((l21 - 1)/50)` for exact `$50`-multiple boundary accuracy.
- `crates/t4a-states-2025/params/ma.toml` & `fixtures/states/2025/ma/*.toml`: verified Python `tomllib` parse across all TOML files, Z3 `[flat_tax]` proofs (0 failures), federal-only `t4a check` across all 6 MA fixtures (0 unread facts, 100% exact `us.*` matches), and hand-verified all MA line calculations and `expected_unsupported` boundaries.

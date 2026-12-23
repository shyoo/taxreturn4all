# South Carolina Resident Individual Income Tax (Form SC1040) — TY2025

| | |
|---|---|
| Form | `sc1040` (with `sc1040tt`, `tc60`, and `sc1040tc` / `schnr` boundaries) |
| Sources | `sc-dor.sc1040.2025`, `sc-dor.sc1040-instr.2025`, `sc-dor.sc1040-tt.2025`, `sc-dor.geninfo.2025`, `sc-dor.schnr.2025`, `sc-dor.sc1040tc.2025`, `sc-dor.i319.2025`, `sc-dor.i330.2025`, `sc-dor.i335.2025`, `sc-dor.i361.2025`, `sc-dor.tc60.2025`, `sc-dor.il26-4.2025`, `sc-leg.t12c006.2025` |
| Author | Worker W3c-Stage-A (2026-11-21) |
| Verifier | Verified (2026-11-21) — Independent Stage B verification against cached SC-DOR forms, instructions, tax tables (`SC1040TT`), `IL #26-4`, and `S.C. Code Title 12 Ch. 6` |
| Scope | Tier 1 full-year resident monetary core: Federal Taxable Income starting point (`SC1040` Line 1), additions (`Line a` state tax addback when itemizing, `Line d` non-SC municipal bond interest, `Line e` Dec. 31, 2024 IRC nonconformity addbacks for QBI `§ 199A`, Federal Schedule 1-A `P.L. 119-21` / OBBBA deductions, and OBBBA basic standard deduction increment per `IL26-4`), subtractions (`Line f` state tax refund, `Line i` 44% net capital gain deduction, `Line m` U.S. government obligation interest, `Line o` 100% Social Security/railroad retirement, `Lines p-1..p-5` retirement deduction `$3,000` under 65 / `$10,000` 65+ and military retirement offset, `Lines q-1..q-2` `$15,000` age 65+ deduction offset by Lines p, `Line r` negative FTI, `Line t` `$4,930` per dependent under age 6, `Line w` `$4,930` per dependent exemption), indexed progressive 3-bracket tax (`0%` / `3%` / `6.0%` top rate; `SC1040TT` & Rate Schedule `$642` subtraction constant), nonrefundable credits (`Line 11` 7% Child & Dependent Care up to `$210`/`$420`, `Line 12` Two Wage Earner Credit `0.7%` up to `$350`, `Line 13` `TC-60` SC EITC at `125%` of federal EITC with no dollar cap for TY2025), SC withholding (`Line 16` W-2, `Line 20` 1099), estimated/extension payments (`Lines 17–18`), optional use tax (`Line 26`), summary nodes (`sc.summary.*`), and `sc.scope`. Explicit `Unsupported` boundaries: part-year/nonresident (`Schedule NR`), other-state tax credit (`SC1040TC`), `I-319` Tuition Tax Credit, `I-330` Check-Offs, `I-335` Active Trade or Business Income 3% election, `I-361` Parental Refundable Credit, `SC4972` lump-sum distributions, complex `SC1040TC` credits, and non-tier-1 additions/subtractions. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `sc.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `sc1040` (2025) p.1 |
| `sc.estimated_payments` | Money | 2025 SC estimated tax payments and 2024 applied refund (`Line 17`) | `register_tier1_resident_interview`; `sc1040` (2025) p.3, Line 17 |
| `sc.other_state_credit_claimed` | Bool | Whether claiming `SC1040TC` credit for income taxes paid to another state | `register_tier1_resident_interview`; `sc1040` (2025) p.3, Line 13 |
| `sc.extension_payment` | Money | Amount paid with SC extension (`Line 18`) | `sc1040` (2025) p.3, Line 18 |
| `sc.muni_interest_non_sc` | Money | Interest from obligations of states/subdivisions other than South Carolina (`Line d`) | `sc1040` (2025) p.2, Line d; `sc1040-instr` (2025) p.4 |
| `sc.use_tax` | Money | South Carolina consumer use tax (`Line 26`; default `$0`) | `sc1040` (2025) p.3, Line 26; `sc1040-instr` (2025) pp.19–20 |
| `sc.retirement.taxpayer_qualified` | Money | Taxpayer qualified retirement income (`IRC §§ 401/403/408/457` / public plans, non-premature, non-disability) if overriding/clarifying `1099-R` | `sc1040-instr` (2025) pp.8–9, Line p-1 |
| `sc.retirement.spouse_qualified` | Money | Spouse qualified retirement income (`Line p-2`) | `sc1040-instr` (2025) pp.8–9, Line p-2 |
| `sc.military_retirement.taxpayer` | Money | Taxpayer military retirement income included in federal taxable income (`Line p-4`) | `sc1040-instr` (2025) p.10, Line p-4 |
| `sc.military_retirement.spouse` | Money | Spouse military retirement income included in federal taxable income (`Line p-5`) | `sc1040-instr` (2025) p.10, Line p-5 |
| `sc.two_wage.taxpayer_earned` | Money | Optional override for taxpayer SC qualified earned income (`Line 12`; otherwise derived from taxpayer W-2 + Sch C less adjustments) | `sc1040-instr` (2025) pp.15–16, Line 12 |
| `sc.two_wage.spouse_earned` | Money | Optional override for spouse SC qualified earned income (`Line 12`; otherwise derived from spouse W-2 + Sch C less adjustments) | `sc1040-instr` (2025) pp.15–16, Line 12 |
| `sc.apply_to_estimated_tax` | Money | Amount of overpayment credited to 2026 SC estimated tax (`Line 27`) | `sc1040` (2025) p.3, Line 27 |
| `sc.unsupported.*` | Any | Escape-hatch marker for out-of-scope SC schedules/credits (`I-319`, `I-330`, `I-335`, `I-361`, `SC4972`, `SC1040TC`, bonus depreciation, etc.) | Engine boundary convention |
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `sc1040` (2025) p.1 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth (age 65+ as of Dec 31, 2025 if born `< 1961-01-02`) | `sc1040` (2025) p.1; `sc1040-instr` (2025) pp.8–11 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Whether taxpayer can be claimed as dependent on another's return | Federal std ded OBBBA increment check |
| `us.f1040.l11b`, `l11a`, `l12e`, `l13a`, `l13b`, `l14`, `l15` | Money | Federal AGI, std/itemized deduction, QBI (`l13a`), Sch 1-A (`l13b`), total deductions (`l14`), Federal Taxable Income (`l15`) | `sc1040` (2025) p.2, Line 1; `sc1040-instr` (2025) pp.3–5, 11; `IL26-4` |
| `us.f1040.itemizes`, `us.std_ded.basic_amount` | Bool / Money | Whether taxpayer itemizes federally and basic standard deduction (`us.f1040.ws.std_ded_dep.l4a` if claimable as a dependent) | `sc1040-instr` (2025) pp.3–4; `IL26-4` |
| `us.scha.l5a`, `l5b`, `l5c`, `l5d`, `l17` | Money | Federal Schedule A state/local income/sales taxes (`l5a`), real/personal property taxes (`l5b` + `l5c`), total SALT (`l5d`), total itemized (`l17`) | `sc1040-instr` (2025) pp.3–4, Line a Worksheet |
| `us.sch1.l1` | Money | State/local income tax refund included in federal income (`Line f`) | `sc1040-instr` (2025) p.6, Line f |
| `us.1099-int.*.box3` | Money | U.S. government obligation interest (`Line m`) | `sc1040-instr` (2025) p.7, Line m |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`Line o`) | `sc1040-instr` (2025) p.8, Line o |
| `us.schd.l7`, `us.schd.l15`, `us.1099-div.*.box2a` | Money | Net short-term CG (`l7`), net long-term CG (`l15`), cap gain distributions (`Line i`) | `sc1040-instr` (2025) pp.6–7, Line i |
| `us.1099-r.*.box2a`, `box7`, `owner` | Money / Text | Retirement distributions and distribution codes (`Line p`) | `sc1040-instr` (2025) pp.8–9 |
| `us.person.*.dob`, `us.dependents.count` | Date / Int | Dependent count (`Line w`) and dependents under age 6 (`born >= 2020-01-01`, `Line t`) | `sc1040` (2025) p.1; `sc1040-instr` (2025) pp.2, 11–12, 14 |
| `us.f2441.l6`, `us.f2441.qualifying_persons_count` | Money / Int | Federal qualifying child care expenses (`Line 11`) | `sc1040-instr` (2025) p.15, Line 11 |
| `us.f1040.l27a` (or `us.eic.credit`) | Money | Federal Earned Income Credit (`SC Sch. TC-60`) | `tc60` (2025) p.1; `S.C. Code § 12-6-3632` |
| `us.w2.*.box1`, `box15`, `box17`, `owner` | Money / Text | Wages and SC state tax withheld (`Line 16`) | `sc1040-instr` (2025) pp.15–17 |
| `us.1099-*.state` / withholding | Money / Text | Other SC withholding on Forms 1099 (`Line 20`) | `sc1040-instr` (2025) p.17, Line 20 |

## Lines

All dollar amounts are rounded to the nearest whole dollar (`< $0.50` down, `>= $0.50` up).

### Form SC1040 Header & Income / Additions (`Lines 1–3`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `sc.sc1040.header.under_6` | Dependents under age 6 on Dec 31, 2025 | Count of claimed federal dependents born on or after `2020-01-01` | integer | `sc1040` (2025) p.1; `sc1040-instr` (2025) p.2 |
| `sc.sc1040.header.age_65_plus` | Taxpayers age 65 or older on Dec 31, 2025 | Count of taxpayer (and spouse if `mfj`) born before `1961-01-02` | integer | `sc1040` (2025) p.1; `sc1040-instr` (2025) p.2 |
| `sc.sc1040.header.dependents` | Number of dependents claimed on federal return | `us.dependents.count` | integer | `sc1040` (2025) p.1; `sc1040-instr` (2025) p.2 |
| `sc.sc1040.l1` | Federal taxable income | `max(0, us.f1040.l15)` | dollars | `sc1040` (2025) p.2, Line 1; `sc1040-instr` (2025) p.3 |
| `sc.sc1040.la` | State tax addback (if itemizing federally) | If `us.f1040.itemizes`: `min(max(0, us.scha.l17 - fed_std_ded_or_0_if_mfs), us.scha.l5a, max(0, salt_limit - (us.scha.l5b + us.scha.l5c)))`; else `$0` (see Condition 4 on SALT limit) | dollars | `sc1040-instr` (2025) pp.3–4, Line a Worksheet |
| `sc.sc1040.lb` | Out-of-state losses | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `sc1040-instr` (2025) p.4, Line b |
| `sc.sc1040.lc` | Expenses related to NG/Reserve income | `$0` in Tier 1 (`Unsupported` if non-zero) | dollars | `sc1040-instr` (2025) p.4, Line c |
| `sc.sc1040.ld` | Non-SC state/local obligation interest | `round_dollars(sc.muni_interest_non_sc)` (default `$0`) | dollars | `sc1040-instr` (2025) p.4, Line d |
| `sc.sc1040.le` | Other additions to income | `us.f1040.l13a` (QBI) + `us.f1040.l13b` (OBBBA Sch 1-A) + `obbba_std_ded_increment` (if `!us.f1040.itemizes`, `min(param_inc[status], max(0, us.std_ded.basic_amount - pre_obbba_basic[status]))` when not dependent-limited, or `max(0, us.f1040.ws.std_ded_dep.l4a - pre_obbba_basic[status])` if dependent-claimed) + any `IL26-4` itemized SALT excess over `$10,000` (`$5,000` MFS) not already added back on Line a (non-tier-1 addbacks like bonus depreciation trigger `Unsupported`) | dollars | `sc1040-instr` (2025) pp.4–5, Line e; `IL26-4` (2026) pp.1–2; `S.C. Code § 12-6-40(A)(1)(a)` |
| `sc.sc1040.l2` | Total additions | `la + lb + lc + ld + le` | dollars | `sc1040` (2025) p.2, Line 2 |
| `sc.sc1040.l3` | Add Line 1 and Line 2 | `l1 + l2` | dollars | `sc1040` (2025) p.2, Line 3 |

### Subtractions from Federal Taxable Income (`Lines f–w, 4–5`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `sc.sc1040.lf` | State tax refund | `round_dollars(us.sch1.l1)` | dollars | `sc1040-instr` (2025) p.6, Line f |
| `sc.sc1040.li` | 44% of net capital gains (> 1 year) | `round_dollars(max(0, net_ltcg - max(0, -net_stcg)) * 44%)` where `net_ltcg` is `us.schd.l15` (if Sch D present) or `sum(us.1099-div.*.box2a)` | dollars | `sc1040-instr` (2025) pp.6–7, Line i; `S.C. Code § 12-6-1150` |
| `sc.sc1040.lm` | Interest from U.S. obligations | `round_dollars(sum(us.1099-int.*.box3))` | dollars | `sc1040-instr` (2025) p.7, Line m |
| `sc.sc1040.lo` | Social Security / RR benefits taxed federally | `round_dollars(us.f1040.l6b)` | dollars | `sc1040-instr` (2025) p.8, Line o |
| `sc.sc1040.lp4` | Military retirement deduction (taxpayer) | `round_dollars(sc.military_retirement.taxpayer)` (100% of taxable non-penalty military retirement) | dollars | `sc1040-instr` (2025) p.10, Line p-4 |
| `sc.sc1040.lp5` | Military retirement deduction (spouse) | `round_dollars(sc.military_retirement.spouse)` if `mfj` else `$0` | dollars | `sc1040-instr` (2025) p.10, Line p-5 |
| `sc.sc1040.lp1` | Retirement deduction (taxpayer) | `min(max(0, age_cap_tp - lp4), tp_qualified_retirement)` where `age_cap_tp` is `$10,000` if taxpayer age 65+ else `$3,000` | dollars | `sc1040-instr` (2025) pp.8–9, Line p-1; `S.C. Code § 12-6-1170(A)` |
| `sc.sc1040.lp2` | Retirement deduction (spouse) | If `mfj`: `min(max(0, age_cap_sp - lp5), sp_qualified_retirement)` where `age_cap_sp` is `$10,000` if spouse age 65+ else `$3,000`; else `$0` | dollars | `sc1040-instr` (2025) pp.8–9, Line p-2; `S.C. Code § 12-6-1170(A)` |
| `sc.sc1040.lq1` | Age 65 and older deduction (taxpayer) | If taxpayer age 65+: `max(0, $15,000 - lp1 - lp4)`; else `$0` | dollars | `sc1040-instr` (2025) pp.10–11, Line q-1; `S.C. Code § 12-6-1170(B)` |
| `sc.sc1040.lq2` | Age 65 and older deduction (spouse) | If `mfj` and spouse age 65+: `max(0, $15,000 - lp2 - lp5)`; else `$0` | dollars | `sc1040-instr` (2025) pp.10–11, Line q-2; `S.C. Code § 12-6-1170(B)` |
| `sc.sc1040.lr` | Negative amount of federal taxable income | `max(0, us.f1040.l14 - us.f1040.l11b)` | dollars | `sc1040-instr` (2025) p.11, Line r |
| `sc.sc1040.lt` | Dependents under age 6 deduction | `header.under_6 * $4,930` | dollars | `sc1040-instr` (2025) pp.11–12, Line t; `S.C. Code § 12-6-1160` |
| `sc.sc1040.lw` | South Carolina Dependent Exemption | `header.dependents * $4,930` | dollars | `sc1040-instr` (2025) p.14, Line w; `S.C. Code § 12-6-1140` |
| `sc.sc1040.l4` | Total subtractions | `lf + lg + lh + li + lj + lk + ll + lm + ln + lo + lp1 + lp2 + lp3 + lp4 + lp5 + lp6 + lq1 + lq2 + lr + ls + lt + lu + lv + lw` (unmodeled Tier 2 lines default `$0` or `Unsupported` if set) | dollars | `sc1040` (2025) p.2, Line 4 |
| `sc.sc1040.l5` | South Carolina Income Subject to Tax | `max(0, l3 - l4)` | dollars | `sc1040` (2025) p.2, Line 5 |

### Tax, Credits, Payments, and Settlement (`Lines 6–34`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `sc.sc1040.l6` | Tax on South Carolina Income Subject to Tax | Progressive brackets on `l5`: `0%` on `$0–$3,560`, `3%` on `$3,560–$17,840`, `6.0%` over `$17,840` (`SC1040TT` lookup `< $100,000`, Rate Schedule `6% * l5 - $642` `>= $100,000`) | dollars | `sc1040tt` (2025) pp.1–4; `S.C. Code § 12-6-510(B)` |
| `sc.sc1040.l10` | Total South Carolina Tax | `l6 + l7 + l8 + l9` (`l7`..`l9` are `$0` in Tier 1; `Unsupported` if non-zero) | dollars | `sc1040` (2025) p.2, Line 10 |
| `sc.sc1040.l11` | Child and Dependent Care Credit | If `us.filing_status != "mfs"`: `min(round_dollars(us.f2441.l6 * 7%), $210 if qualifying_persons == 1 else $420)`; else `$0` | dollars | `sc1040-instr` (2025) p.15, Line 11; `S.C. Code § 12-6-3380` |
| `sc.sc1040.l12` | Two Wage Earner Credit | If `us.filing_status == "mfj"` and `tp_qe > 0` and `sp_qe > 0`: `round_dollars(min($50,000, min(tp_qe, sp_qe)) * 0.7%)` (max `$350`); else `$0` | dollars | `sc1040-instr` (2025) pp.15–16, Line 12; `S.C. Code § 12-6-3330` |
| `sc.sc1040.l13` | Other nonrefundable credits (`SC1040TC`) | `SC Sch. TC-60` EITC = `round_dollars(us.f1040.l27a * 125%)` for `full_year_resident`; if `sc.other_state_credit_claimed` or other `SC1040TC` credits claimed, emit `Unsupported` | dollars | `tc60` (2025) p.1; `sc1040tc` (2025); `S.C. Code § 12-6-3632` |
| `sc.sc1040.l14` | Total nonrefundable credits | `l11 + l12 + l13` | dollars | `sc1040` (2025) p.3, Line 14 |
| `sc.sc1040.l15` | Tax after nonrefundable credits | `max(0, l10 - l14)` | dollars | `sc1040` (2025) p.3, Line 15 |
| `sc.sc1040.l16` | SC income tax withheld from wages | `round_dollars(sum_state_w2_withholding("SC"))` | dollars | `sc1040-instr` (2025) p.17, Line 16 |
| `sc.sc1040.l17` | 2025 Estimated Tax payments | `round_dollars(sc.estimated_payments)` | dollars | `sc1040-instr` (2025) p.17, Line 17 |
| `sc.sc1040.l18` | Amount paid with extension | `round_dollars(sc.extension_payment)` | dollars | `sc1040-instr` (2025) p.17, Line 18 |
| `sc.sc1040.l20` | Other SC withholding (1099) | `round_dollars(sum_state_1099_withholding("SC"))` | dollars | `sc1040-instr` (2025) p.17, Line 20 |
| `sc.sc1040.l23` | Total payments | `l16 + l17 + l18 + l19 + l20 + l21 + l22` (`l19`, `l21`, `l22` `$0` in Tier 1; `Unsupported` if claimed) | dollars | `sc1040` (2025) p.3, Line 23 |
| `sc.sc1040.l24` | Overpayment | `max(0, l23 - l15)` | dollars | `sc1040` (2025) p.3, Line 24 |
| `sc.sc1040.l25` | Amount due | `max(0, l15 - l23)` | dollars | `sc1040` (2025) p.3, Line 25 |
| `sc.sc1040.l26` | South Carolina Use Tax | `round_dollars(sc.use_tax)` (default `$0`) | dollars | `sc1040` (2025) p.3, Line 26 |
| `sc.sc1040.l27` | Applied to 2026 estimated tax | `min(l24, round_dollars(sc.apply_to_estimated_tax))` | dollars | `sc1040` (2025) p.3, Line 27 |
| `sc.sc1040.l29` | Total Use Tax, Est. Credit, Check-offs | `l26 + l27 + l28` (`l28` `$0` in Tier 1; `Unsupported` if `I-330` claimed) | dollars | `sc1040` (2025) p.3, Line 29 |
| `sc.sc1040.l30` | Refund | `max(0, l24 - l29)` if `l24 >= l29` else `$0` | dollars | `sc1040` (2025) p.3, Line 30 |
| `sc.sc1040.l31` | Tax due | `l25 + l29` if `l25 > 0` else `max(0, l29 - l24)` | dollars | `sc1040` (2025) p.3, Line 31 |
| `sc.sc1040.l34` | Balance due | `l31 + l32 + l33` (`l32`, `l33` `$0` in Tier 1) | dollars | `sc1040` (2025) p.3, Line 34 |
| `sc.summary.agi` | Summary AGI | `us.f1040.l11b` (or `us.f1040.l11a`) | dollars | Engine summary convention |
| `sc.summary.total_tax` | Summary total tax | `l15 + l26` | dollars | `sc1040` (2025) p.3, Lines 15, 26 |
| `sc.summary.refund_or_owed` | Summary refund (+) or owed (-) | `l23 - (l15 + l26)` | dollars | `sc1040` (2025) p.3, Lines 24–31 |
| `sc.scope` | Scope guard | Emits `Unsupported` for non-full-year residency (`Schedule NR`), `sc.other_state_credit_claimed`, `sc.unsupported.*`, and unmodeled forms (`I-319`, `I-330`, `I-335`, `I-361`, `SC4972`, `SC2210`, OBBBA itemized SALT > pre-OBBBA cap) | n/a | Engine Tier 1 boundary |

## Conditions and edge cases

1. **TY2025 Top Marginal Rate Reduced to 6.0% (`sc1040tt` p.4; `S.C. Code § 12-6-510(B)`):**
   - South Carolina reduced its top marginal rate from `6.2%` (TY2024) to **`6.0%`** (TY2025) under S.C. Code § 12-6-510(B)(3).
   - Indexed TY2025 brackets (identical across all 5 filing statuses): `0%` on `$0–$3,560`, `3%` on `$3,560–$17,840`, and `6.0%` over `$17,840` (which equals `6% * TI - $642`).
   - All 1,070 rows of `sc-dor.sc1040-tt.2025.pdf` (`140` `$50`-intervals `< $7,000` + `930` `$100`-intervals `$7,000–$99,999`) match exact midpoint evaluation of these brackets with zero discrepancies, while `$100,000+` uses the continuous Rate Schedule (`6% * l5 - $642`).
2. **TY2025 IRC Conformity & OBBBA (`P.L. 119-21`) Addbacks (`IL26-4` pp.1–2; `S.C. Code § 12-6-40(A)(1)(a)`):**
   - South Carolina conforms to the IRC as amended through **December 31, 2024**.
   - Under `SC Information Letter #26-4 (Revised)` (Jan. 30, 2026), taxpayers claiming 2025 federal OBBBA (`P.L. 119-21`) deductions must add them back on `SC1040 Line e` (`Other additions`):
     - OBBBA basic standard deduction increase (`$750` Single/MFS, `$1,125` HOH, `$1,500` MFJ/QSS) when claiming the federal standard deduction;
     - Federal Schedule 1-A (`us.f1040.l13b`: `$6,000` Senior Deduction, Qualified Tips, Overtime, Car Loan Interest);
     - QBI deduction (`us.f1040.l13a`, IRC § 199A per `SC1040Instr` p.5);
     - Note on `IL26-4` Item 6 (`$40,000` vs `$10,000` SALT cap): `SC1040Instr` p.3–4 (published Aug. 2025) printed `$40,000` in the Line a Worksheet, while `IL26-4` (Jan. 2026) instructs adding back OBBBA SALT above `$10,000` (`$5,000` MFS). In Tier 1, if `us.f1040.itemizes` and `us.scha.l5d > pre_obbba_salt_cap` (`$10,000` / `$5,000` MFS), emit `Unsupported` unless reconciled.
3. **Retirement Deduction (`Lines p-1..p-5`) & Age 65+ Deduction (`Lines q-1..q-2`) (`sc1040-instr` pp.8–11):**
   - Individuals under age 65 may deduct up to `$3,000` of qualified retirement income (`IRC §§ 401/403/408/457` / public plans, excluding premature distributions with penalty and total/permanent disability retirement). Individuals age 65+ (born `< 1961-01-02`) may deduct up to `$10,000`.
   - Military retirement (`Lines p-4`, `p-5`) is 100% deductible and reduces the taxpayer's/spouse's `$3,000`/`$10,000` `Line p-1`/`p-2` allowance dollar-for-dollar (`Line p-1` cap = `max(0, age_cap - lp4)`).
   - Beginning in the year a resident reaches age 65, `Line q-1`/`q-2` allows `$15,000` against *any* SC income, reduced dollar-for-dollar by `lp1 + lp4` (for taxpayer) or `lp2 + lp5` (for spouse).
4. **Dependent Exemptions (`Line w` & `Line t`) (`sc1040-instr` pp.11–12, 14):**
   - Each federal dependent gets **`$4,930`** on `Line w` (`S.C. Code § 12-6-1140`).
   - Each federal dependent who had not reached age 6 by Dec 31, 2025 (`born >= 2020-01-01`) gets an *additional* **`$4,930`** on `Line t` (`S.C. Code § 12-6-1160`), for `$9,860` total per under-6 dependent.
5. **SC EITC (`TC-60`, `S.C. Code § 12-6-3632`) & Motor Fuel Credit (`S.C. Code § 12-6-3780`):**
   - Full-year SC residents receive a **nonrefundable** EITC equal to **`125%`** of their allowed federal EITC (`us.f1040.l27a`), claimed via `SC1040TC` Code `060` (`SC1040 Line 13`). For TY2025 there is **no** dollar cap (`2026 Act No. 110`'s `$200` cap applies only to tax years beginning after Dec. 31, 2025).
   - The Motor Fuel Income Tax Credit (`S.C. Code § 12-6-3780(C)`) sunset after TY2022 (`Line 22e` is `Reserved for future use`).
6. **Two Wage Earner Credit (`Line 12`, `S.C. Code § 12-6-3330`):**
   - MFJ only (`$0` for Single, MFS, HOH, QSS). Equals `0.7%` (`.007`) of `min($50,000, min(tp_qualified_earned, sp_qualified_earned))`, maximum **`$350`**, provided both spouses have positive SC qualified earned income.
7. **Explicit `Unsupported` Boundaries:**
   - `sc.residency != "full_year_resident"` (requires `Schedule NR`).
   - `sc.other_state_credit_claimed == true` (requires `SC1040TC` worksheet + copy of other state return).
   - `I-319` Tuition Tax Credit (`Line 21`), `I-330` Check-Offs (`Line 28`), `I-335` Active Trade or Business Income (`Line 8` / `Line l`), `I-361` Parental Refundable Credit (`Line 22d`), `SC4972` (`Line 7`), `SC2210` (`Line 33`), bonus depreciation (`§ 168(k)`), and non-tier-1 additions/subtractions (`Lines b, c, g, h, j, k, n, p-3, p-6, s, u, v`).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/sc/sc-single-w2.toml` | Single SC resident, W-2 `$75,050`, SC wh `$3,000` | `l1 = 59300`, `le = 750`, `l5 = 60050`, `l6 = 2961`, `l15 = 2961`, `refund = 39` |
| `fixtures/states/2025/sc/sc-mfj-dependents.toml` | MFJ SC residents, W-2s `$60,040` + `$35,000` (SC wh `$2,700`), 2 dependents (ages 3 and 9) | `l1 = 63540`, `le = 1500`, `lt = 4930`, `lw = 9860`, `l5 = 50250`, `l6 = 2373`, `l12 = 245`, `l15 = 2128`, `refund = 572` |
| `fixtures/states/2025/sc/sc-senior-retirement.toml` | Single SC senior age 68, 1099-R `$30,000` (SC wh `$800`), SSA-1099 `$24,000` | `l1 = 17550`, `le = 6750`, `lo = 11300`, `lp1 = 10000`, `lq1 = 5000`, `l5 = 0`, `l15 = 0`, `refund = 800` |
| `fixtures/states/2025/sc/sc-investor-treasury.toml` | Single SC resident, W-2 `$60,050`, INT box1 `$1,500` + box3 `$3,500`, DIV `$2,000`, LTCG `$15,000`, `sc.muni_interest_non_sc = 1000` | `l1 = 66300`, `ld = 1000`, `le = 750`, `li = 6600`, `lm = 3500`, `l5 = 57950`, `l6 = 2835`, `tax_due = 335` |
| `fixtures/states/2025/sc/sc-high-earner-rate-schedule.toml` | MFJ SC residents, W-2 `$250,000` (SC wh `$12,000`) | `l1 = 218500`, `le = 1500`, `l5 = 220000`, `l6 = 12558`, `l15 = 12558`, `tax_due = 558` |
| `fixtures/states/2025/sc/sc-other-state-unsupported.toml` | MFJ SC residents, W-2 `$200,000`, `sc.other_state_credit_claimed = true` | `sc.summary.agi = 200000`, `expected_unsupported = ["sc.other_state_credit_claimed"]` |

## Changes from prior year

- **Top Tax Rate (`sc1040tt` p.4; `S.C. Code § 12-6-510(B)`):** Top marginal rate reduced from **`6.2%`** (TY2024) to **`6.0%`** (TY2025), and indexed bracket thresholds updated to `$3,560` and `$17,840` (subtraction constant `$642`).
- **Dependent Exemption (`sc1040-instr` pp.12, 14):** Indexed from `$4,750` (TY2024) to **`$4,930`** (TY2025) for both `Line w` and `Line t` (under age 6).
- **Motor Fuel Credit (`S.C. Code § 12-6-3780(C)`):** Remains expired (`Line 22e` reserved for future use).
- **OBBBA Nonconformity (`IL26-4`):** SC retains Dec. 31, 2024 IRC conformity; 2026 Act No. 110 (`IL26-20`, `$200` EITC cap / 2 brackets / SCIAD) takes effect starting **TY2026** only.

## Open questions

- **Itemized SALT > `$10,000` (`$5,000` MFS) under `IL26-4` vs `SC1040Instr` Line a Worksheet:** `SC1040Instr` (Aug. 2025) printed `$40,000` in Line a Step 5, whereas `IL26-4` (Jan. 2026) disallows the OBBBA `$40,000` SALT cap increase. Tier 1 handles standard-deduction filers cleanly and emits `Unsupported` if an itemizing filer exceeds the pre-OBBBA `$10,000` (`$5,000` MFS) SALT cap until reconciled or overridden.
- **Stage B Tax Table vs Bracket Schedule `< $100,000`:** `SC1040TT` evaluates `eval_brackets` at `$50` (`< $7,000`) or `$100` (`$7,000–$99,999`) interval midpoints (`<= $3` difference from exact dollar evaluation). Stage B should implement exact `SC1040TT` midpoint evaluation below `$100,000` and Rate Schedule at `$100,000+` (all Stage A fixtures below `$100,000` sit on exact interval midpoints so both agree).

## Conformance & Readiness (`t4a-testkit`)

- **Check 3 (`$0`-income full-year resident readiness):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob`, `us.spouse.dob` (for `mfj`), `us.eic.opt_out`, and `sc.residency = "full_year_resident"` defaults all optional South Carolina facts (`sc.estimated_payments`, `sc.other_state_credit_claimed`, `sc.extension_payment`, `sc.muni_interest_non_sc`, `sc.use_tax`, `sc.military_retirement.*`, `sc.apply_to_estimated_tax`) to `$0` / `false`. When `us.f1040.l11b = $0`, `l1 = $0`, `le = $750/$1,500`, and `lr = l14 - l11b = $15,750/$31,500`, so `l3 - l4 <= $0`, `l5 = $0`, producing `sc.summary.total_tax = $0` and zero `Error`/`Unsupported` diagnostics.
- **Check 6 (`$0..$1M` monotonicity readiness):** `0%` / `3%` / `6.0%` brackets are monotonically non-decreasing across `$0..$1,000,000` (Z3-verified in `formal/z3/verify_brackets.py`).
- **Check 8 (`sc.scope` export refusal readiness):** `sc.scope` reads `sc.residency` (non-`full_year_resident`), `sc.other_state_credit_claimed`, `sc.unsupported.*`, and unmodeled `SC1040` lines/schedules, emitting `Diagnostic::unsupported` so `export_pdf` refuses unsupported returns.

## Verification Log

- **2026-11-21 (Independent Stage B Verifier):**
  - Verified all `13/13` SHA-256-pinned primary sources in `research/sources/sc-2025.toml` via `cargo xtask fetch-sources --filter sc-2025.toml`.
  - Audited cached PDFs/HTMLs (`SC1040`, `SC1040Instr`, `SC1040TT`, `IL26-4`, `TC60`, `SC1040TC`, `Geninfo`, `sc-leg.t12c006.2025.html`): confirmed TY2025 `0% / 3% / 6.0%` brackets (`$0/$3,560/$17,840`, `$642` constant) across all `1,070` rows of `SC1040TT` (`0` mismatches), `IL26-4` Dec. 31, 2024 IRC nonconformity addbacks (OBBBA std ded increment `$750`/`$1,125`/`$1,500`, QBI `us.f1040.l13a`, Sch 1-A `us.f1040.l13b`), `44%` net capital gain deduction (`§ 12-6-1150`), `$4,930` dependent/under-6 exemption (`§§ 12-6-1140`, `12-6-1160`), `$3,000`/`$10,000` retirement & `$15,000` age 65+ deduction offset (`§ 12-6-1170`), `125%` `TC-60` EITC with `2026 Act No. 110 § 8` confirming the `$200` cap applies only after 2025, Two Wage Earner Credit (`0.7%` up to `$350`, `§ 12-6-3330`), 7% Child & Dependent Care Credit (`$210`/`$420`, `§ 12-6-3380`), and Motor Fuel Credit post-2022 sunset (`§ 12-6-3780(C)`).
  - Corrected federal node IDs in this spec from `us.std_deduction.basic` -> `us.std_ded.basic_amount` and `us.f1040.l27` -> `us.f1040.l27a` (verified against `crates/t4a-fed-2025/src/rules/`), and corrected the `SC1040TT` row count note from `1,071` to `1,070`.
  - Verified all 6 `sc` fixtures (`fixtures/states/2025/sc/*.toml`) for federal-only `t4a check` parity (`6/6` passed with `0` mismatches) and hand-verified every SC line calculation.
  - Confirmed `crates/t4a-states-2025/params/sc.toml` passes `tomllib` parse and `formal/z3/verify_brackets.py` (`0` failures).

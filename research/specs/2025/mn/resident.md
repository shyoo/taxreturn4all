# Minnesota Full-Year Resident Individual Income Tax (Form M1) — TY2025

| | |
|---|---|
| Form | `m1` (with `m1m`, `m1dqc`, `m1cwfc`, `niit`, `m1c`, `m1ref`, `m1w`) |
| Sources | `mn-dor.m1.2025`, `mn-dor.m1-inst.2025`, `mn-dor.m1m.2025`, `mn-dor.m1dqc.2025`, `mn-dor.m1cwfc.2025`, `mn-dor.niit.2025`, `mn-dor.m1c.2025`, `mn-dor.m1sa.2025`, `mn-dor.m1nr.2025`, `mn-dor.m1cr.2025`, `mn-dor.m1w.2025`, `mn-leg.stat-290-06.2025`, `mn-leg.stat-290-0132.2025`, `mn-leg.stat-290-033.2025` |
| Author | Worker W3b-A1, 2026-11-21 |
| Verifier | Verified (2026-11-21) — Independent Stage B verification against cached primary Minnesota sources (`Form M1`, `M1 Instructions`, `M1M`, `M1DQC`, `M1CWFC`, `NIIT`, `M1C`, `M1SA`, `M1NR`, `M1CR`, `M1W`, `Minn. Stat. §§290.06, 290.0132, 290.033`), exhaustive 869-row Tax Table verification, Z3 formal verification of `[tax_brackets]`, federal-only `t4a check` across all 6 MN fixtures, and `t4a-testkit` Check 3 / Check 8 readiness |
| Scope | Partially supported (Tier 1 full-year resident core): Federal AGI starting point (`Form M1` line 1), MN Standard Deduction (`$14,950` / `$29,900` / `$22,500`, age 65+/blind additions `$2,000` / `$1,550`, dependent standard deduction, and Worksheets A/B `3%`/`10%` phaseout up to `80%`), Dependent Exemptions (`$5,200` per dependent on `Schedule M1DQC` with AGI phaseout), `Form M1` line 6 state tax refund subtraction, `Schedule M1M` core subtractions/additions (line 12 Social Security Subtraction using Simplified & Alternative Methods; line 14 U.S. government bond interest subtraction; line 1 non-MN municipal bond interest addition), 2025 Tax Tables (`< $86,800`) and Tax Rate Schedules (`>= $86,800`; `5.35%`/`6.80%`/`7.85%`/`9.85%`), `Schedule NIIT` (`1%` Net Investment Income Tax over `$1,000,000`), `Schedule M1CWFC` (Child Tax Credit `$1,750`/child + Working Family Credit `4%` up to `$9,480` + Qualifying Older Child tiers, without advance CTC), and `Schedule M1W` withholding / estimated payments. **Explicit `Unsupported` boundaries:** Part-year/nonresident returns (`Schedule M1NR` / `mn.residency`), Credit for Income Tax Paid to Another State (`Schedule M1CR` / `M1RCR` / `mn.other_state_credit_claimed`), Minnesota Itemized Deductions (`Schedule M1SA` / `mn.itemizes`), Federal Conformity Adjustments (`Schedule M1NC`, e.g., post-May 1, 2023 federal H.R. 1 / OBBBA provisions), MN AMT (`Schedule M1MT`), Marriage Credit (`Schedule M1MA`), Renter's Credit (`Schedule M1RENT`), Advance CTC reconciliation/election, and specialized credits/subtractions (`mn.unsupported.*`). |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `Form M1` (2025) p.1; `M1 Inst.` p.6 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`l11b` if present, else `l11a`) | `Form M1` line 1; `M1 Inst.` p.11 |
| `us.f1040.l1z` | Money | Federal wages, salaries, tips (also earned income base for M1CWFC) | `Form M1` line A; `M1CWFC Inst.` p.5 |
| `us.f1040.l2a` | Money | Tax-exempt interest (checked for `mn.muni_interest` if `> 0`) | `M1M Inst.` p.3 |
| `us.f1040.l6a`, `us.f1040.l6b` | Money | Total and taxable Social Security benefits | `Form M1` lines E, F; `M1M Inst.` pp.3-4 |
| `us.f1040.l9` | Money | Federal total income (used in M1M line 12 Alternative Method) | `M1M Inst.` p.4 Step 9 |
| `us.sch1.l1` | Money | Taxable state/local income tax refunds | `Form M1` line 6; `M1 Inst.` p.14 |
| `us.sch1.l21`, `us.sch1.l26` | Money | Student loan interest deduction & total federal adjustments (for M1M line 12 Alt. Method) | `M1M Inst.` p.4 Steps 16-17 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds and Treasury obligations | `M1M Inst.` p.5 line 14; `NIIT Inst.` p.3 line 3 |
| `us.f8960.l8`, `us.f8960.l11` | Money | Federal Form 8960 total investment income and investment deductions | `Schedule NIIT` lines 1, 6 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Dates of birth (born before `1961-01-02` for age 65+ std. ded.; M1CWFC age 19-64 test) | `M1 Inst.` p.12-13; `M1CWFC Inst.` p.3 |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Bool | Blind status as of Dec. 31, 2025 | `M1 Inst.` pp.12-13 |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Whether taxpayer (or spouse on MFJ) can be claimed as a dependent | `M1 Inst.` pp.13-14 |
| `us.dependents.count` / `us.person.*` | Integer / Records | Qualifying dependents (`M1DQC` row 6), qualifying children `< 18` (`M1DQC` row 10), qualifying older children (`M1DQC` row 11) | `M1 Inst.` p.14; `M1DQC Inst.` pp.2-3 |
| `us.w2.*.box15`..`box17`, `us.1099-*.state` | Money / Text | Minnesota wages and state tax withheld (`"MN"`) | `Schedule M1W`; `M1 Inst.` p.18 |
| `mn.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `register_tier1_resident_interview`; `M1 Inst.` pp.6-7 |
| `mn.estimated_payments` | Money (opt., default `$0`) | 2025 MN estimated tax, extension payments, and 2024 applied refund | `Form M1` line 21; `M1 Inst.` p.18 |
| `mn.other_state_credit_claimed` | Bool (opt., default `false`) | Whether claiming credit for tax paid to another state (`M1CR`/`M1RCR`) | `M1C Inst.` p.2; `Schedule M1CR` |
| `mn.itemizes` | Bool (opt., default `false`) | Whether taxpayer elects Minnesota itemized deductions (`Schedule M1SA`) | `M1 Inst.` p.12; `Schedule M1SA` |
| `mn.spouse_itemizes` | Bool (opt., default `false`) | For MFS: whether spouse itemizes deductions (disallows standard deduction) | `M1 Inst.` p.13 |
| `mn.non_mn_muni_interest` | Money (opt., default `$0`) | Non-Minnesota state/local bond interest included in `us.f1040.l2a` | `Schedule M1M` lines 1-2 |
| `mn.niit.class2a_gain` / `.class2a_ded` | Money (opt., default `$0`) | Class 2a agricultural land net gain/deductions excluded from MN NIIT | `Schedule NIIT` lines 2, 7 |
| `mn.ctc_advance_received` / `mn.ctc_advance_elect` | Money / Bool (opt., default `$0` / `false`) | Advance 2025 CTC received or 2026 advance CTC election (`M1CWFC` Sec. 2/3) | `Schedule M1CWFC` pp.1-2 |
| `mn.unsupported.*` | Any | Escape-hatch marker for out-of-scope MN items (`M1NC`, `M1MT`, `M1MA`, `M1RENT`, etc.) | Engine boundary convention |

## Lines

### Schedule M1M (`mn.m1m.*`) — Additions & Subtractions

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mn.m1m.l1` | Non-MN municipal bond interest | `mn.non_mn_muni_interest` if present; `$0` if `us.f1040.l2a == 0` | whole dollars | `Sch. M1M` line 1; `M1M Inst.` p.3 |
| `mn.m1m.l10` | Total additions | `mn.m1m.l1` (Tier 1 supported additions) | whole dollars | `Sch. M1M` line 10; `Form M1` line 2 |
| `mn.m1m.l12` | Social Security benefit subtraction | Let `agi = mn.m1.l1`. If `agi <= full_thresh` (`$84,490` single/hoh, `$108,320` mfj/qss, `$54,160` mfs): `us.f1040.l6b`. Else `max(simplified, alternative)` (see Conditions §3) | whole dollars | `Sch. M1M` line 12; `M1M Inst.` pp.3-4; `Minn. Stat. §290.0132 subd. 26` |
| `mn.m1m.l14` | Net interest from U.S. bonds | `sum(us.1099-int.*.box3)` | whole dollars | `Sch. M1M` line 14; `M1M Inst.` p.5 |
| `mn.m1m.l40` | Total M1M subtractions | `mn.m1m.l12 + mn.m1m.l14` | whole dollars | `Sch. M1M` line 40; `Form M1` line 7 |

### Form M1 (`mn.m1.*`)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mn.m1.l1` | Federal adjusted gross income | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | `Form M1` line 1; `M1 Inst.` p.11 |
| `mn.m1.l2` | Additions to income | `mn.m1m.l10` | whole dollars | `Form M1` line 2; `M1 Inst.` p.12 |
| `mn.m1.l3` | Income subtotal | `l1 + l2` | whole dollars | `Form M1` line 3 |
| `mn.m1.l4` | Standard deduction | Base (`$14,950` single/mfs, `$29,900` mfj/qss, `$22,500` hoh) + age/blind boxes $\times$ (`$2,000` single/hoh, `$1,550` mfj/mfs/qss), capped by Dependent Std. Ded. Worksheet if dependent; reduced by Worksheets A/B (`3%` / `10%`, max `80%`) if `l1 > $238,950` (`$119,475` MFS); `$0` if MFS and `mn.spouse_itemizes` | whole dollars | `Form M1` line 4; `M1 Inst.` pp.4, 12-14 |
| `mn.m1.l5` | Dependent exemptions (`M1DQC`) | If claimed as dependent: `$0`. Else `dependents * $5,200`, phased out by `2%` per `$2,500` (`$1,250` MFS) over threshold (`$239,050` single, `$358,550` mfj/qss, `$298,800` hoh, `$179,275` mfs); `$0` if excess `> $122,500` (`$61,250` MFS) | whole dollars | `Form M1` line 5; `M1 Inst.` pp.4, 14 |
| `mn.m1.l6` | State income tax refund | `us.sch1.l1` | whole dollars | `Form M1` line 6; `M1 Inst.` p.14 |
| `mn.m1.l7` | Subtractions from Schedule M1M | `mn.m1m.l40` | whole dollars | `Form M1` line 7; `M1 Inst.` p.15 |
| `mn.m1.l8` | Total subtractions | `l4 + l5 + l6 + l7` | whole dollars | `Form M1` line 8 |
| `mn.m1.l9` | Minnesota taxable income | `max(0, l3 - l8)` | whole dollars | `Form M1` line 9 |
| `mn.m1.l10` | Tax from table or schedules | If `l9 < $86,800`: Tax Table (`[0, 20) -> $0`, `[20, 100) -> eval_brackets($60)`, `[100k, 100k+100) -> eval_brackets(100k + 50)`). Else: `eval_brackets(l9)` using `mn.toml` `[tax_brackets]` (`5.35%`/`6.80%`/`7.85%`/`9.85%`) | whole dollars | `Form M1` line 10; `M1 Inst.` pp.16, 32-39; `Minn. Stat. §290.06 subd. 2c` |
| `mn.m1.l11` | Alternative minimum tax | `$0` in Tier 1 (triggers `Unsupported` if `us.f6251.l11 > 0` or `mn.amt.*`) | whole dollars | `Form M1` line 11; `M1 Inst.` p.16 |
| `mn.m1.l12` | Tax plus AMT | `l10 + l11` | whole dollars | `Form M1` line 12 |
| `mn.m1.l13` | Resident tax before other taxes | `l12` for full-year residents | whole dollars | `Form M1` line 13 |
| `mn.m1.l14a` | Other taxes (Schedule NIIT) | `mn.niit.l15` | whole dollars | `Form M1` line 14a; `M1 Inst.` pp.16-17 |
| `mn.m1.l14b` | Repayment of advance CTC | `$0` in Tier 1 (advance CTC triggers `Unsupported`) | whole dollars | `Form M1` line 14b; `M1 Inst.` p.17 |
| `mn.m1.l15` | Tax before credits | `l13 + l14a + l14b` | whole dollars | `Form M1` line 15 |
| `mn.m1.l16` | Nonrefundable credits (`M1C`) | `$0` in Tier 1 (if Marriage Credit / other-state credit applies, see Boundaries) | whole dollars | `Form M1` line 16; `M1 Inst.` p.17 |
| `mn.m1.l17` | Tax after nonrefundable credits | `max(0, l15 - l16)` | whole dollars | `Form M1` line 17 |
| `mn.m1.l19` | Total tax and donations | `l17 + l18` (`l18 = 0` in Tier 1) | whole dollars | `Form M1` line 19 |
| `mn.m1.l20` | Minnesota income tax withheld | `sum_state_w2_withholding("MN") + sum_state_1099_withholding("MN")` | whole dollars | `Form M1` line 20; `Sch. M1W` |
| `mn.m1.l21` | Estimated & extension payments | `mn.estimated_payments` | whole dollars | `Form M1` line 21; `M1 Inst.` p.18 |
| `mn.m1.l22` | Refundable credits (`M1REF`) | `mn.m1cwfc.l15` (from Schedule M1CWFC line 15 -> M1REF line 2) | whole dollars | `Form M1` line 22; `M1 Inst.` pp.18-19 |
| `mn.m1.l23` | Total payments | `l20 + l21 + l22` | whole dollars | `Form M1` line 23 |
| `mn.m1.l24` | Refund | `max(0, l23 - l19)` | whole dollars | `Form M1` line 24; `M1 Inst.` p.21 |
| `mn.m1.l26` | Amount you owe | `max(0, l19 - l23)` | whole dollars | `Form M1` line 26; `M1 Inst.` p.21 |

### Schedule NIIT (`mn.niit.*`) — Net Investment Income Tax

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mn.niit.l1` | Federal Form 8960 total investment income | `us.f8960.l8` | whole dollars | `Sch. NIIT` line 1; `NIIT Inst.` p.3 |
| `mn.niit.l3` | U.S. bond interest & dividends | `sum(us.1099-int.*.box3)` | whole dollars | `Sch. NIIT` line 3; `NIIT Inst.` p.3 |
| `mn.niit.l5` | Total MN investment income | `max(0, l1 - l2 - l3)` (`l2 = 0` in Tier 1; Class 2a emits `Unsupported`) | whole dollars | `Sch. NIIT` line 5 |
| `mn.niit.l8` | Total MN investment deductions | `us.f8960.l11` | whole dollars | `Sch. NIIT` lines 6, 8 |
| `mn.niit.l9` | Minnesota net investment income | `max(0, l5 - l8)` | whole dollars | `Sch. NIIT` line 9 |
| `mn.niit.l11` | Excess over `$1,000,000` | `max(0, l9 - $1,000,000)` | whole dollars | `Sch. NIIT` line 11; `Minn. Stat. §290.033` |
| `mn.niit.l12` | Tentative 1% tax | `l11 * 1%` | whole dollars | `Sch. NIIT` line 12 |
| `mn.niit.l15` | Minnesota NIIT | `l12 * 1.00000` (full-year resident allocation = `1.00000`) | whole dollars | `Sch. NIIT` lines 13-15 |

### Schedule M1CWFC (`mn.m1cwfc.*`) — Child & Working Family Credits

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mn.m1cwfc.l1` | Adjusted gross income | `mn.m1.l1` | whole dollars | `Sch. M1CWFC` line 1 |
| `mn.m1cwfc.l2` | Earned income | `max(0, us.f1040.l1z)` (SE / combat pay triggers `Unsupported` or SE net earned income) | whole dollars | `Sch. M1CWFC` line 2; `M1CWFC Inst.` p.5 |
| `mn.m1cwfc.l3` | Capped earned income | `min(l2, $9,480)` | whole dollars | `Sch. M1CWFC` line 3 |
| `mn.m1cwfc.l4` | Basic WFC (`4%`) | `l3 * 4%` | whole dollars | `Sch. M1CWFC` line 4 |
| `mn.m1cwfc.l5` | Credit for qualifying older children | `$0` (0), `$1,000` (1), `$2,270` (2), `$2,710` (3+) | whole dollars | `Sch. M1CWFC` line 5; `M1DQC` row 11 |
| `mn.m1cwfc.l8` | Child Tax Credit (`$1,750` per `<18` child) | `qualifying_children_under_18 * $1,750` | whole dollars | `Sch. M1CWFC` lines 7-8; `M1DQC` row 10 |
| `mn.m1cwfc.l9` | Combined credit before phaseout | `l4 + l5 + l8` | whole dollars | `Sch. M1CWFC` line 9 |
| `mn.m1cwfc.l11` | Phaseout threshold | `$37,910` (MFJ) or `$31,950` (Single/HOH/QSS) | whole dollars | `Sch. M1CWFC` line 11 |
| `mn.m1cwfc.l14` | Phaseout reduction | `max(0, max(l1, l2) - l11) * rate` where `rate = 9%` if `l5 > 0 && l8 == 0`, else `12%` | whole dollars | `Sch. M1CWFC` lines 10-14 |
| `mn.m1cwfc.l15` | Net Child & Working Family Credit | `max(0, l9 - l14)` if eligible (investment income `<= $11,950`, not dependent, not MFS, age 19-64 if no children); else `$0` | whole dollars | `Sch. M1CWFC` line 15; `M1CWFC Inst.` p.3 |

### Summary Nodes (`mn.summary.*`)

| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `mn.summary.agi` | Minnesota Federal AGI reference | `mn.m1.l1` | `Form M1` line 1 |
| `mn.summary.total_tax` | Total Minnesota tax | `mn.m1.l19` | `Form M1` line 19 |
| `mn.summary.refund_or_owed` | Minnesota refund or amount owed | `mn.m1.l23 - mn.m1.l19` | `Form M1` lines 24, 26 |

## Conditions and edge cases

1. **Tax Tables (`< $86,800`) vs. Tax Rate Schedules (`>= $86,800`) (`M1 Inst.` pp.16, 32-39):**
   - For `mn.m1.l9 < $86,800`, Minnesota requires the Tax Table (`$100` intervals with `[0, 20) -> $0`, `[20, 100)` evaluated at `$60`, and `[100k, 100k+100)` evaluated at midpoint `100k + 50`, rounded to whole dollars). For `>= $86,800`, apply the exact progressive schedule (`5.35%` / `6.80%` / `7.85%` / `9.85%`) and round to whole dollars.
   - Note: Each filing status's printed base values on p.39 match the exact incremental bracket calculation rounded to the nearest cent (within `$0.005`), verified by `formal/z3/verify_brackets.py` over `[0, $10^9]`.
2. **Standard Deduction Limitation (`M1 Inst.` pp.4, 14, Worksheets A & B):**
   - When `mn.m1.l1 > $238,950` (`$119,475` MFS), reduction = `3% * min(excess, $91,350)` (`$45,675` MFS) `+ 10% * max(0, excess - $91,350)`, capped at `80%` of the standard deduction (`$1,083,150` threshold in Worksheet B).
3. **Social Security Subtraction (`M1M Inst.` pp.3-4, Worksheet for Line 12):**
   - **Full Exemption Thresholds:** `AGI <= $108,320` (MFJ/QSS), `<= $84,490` (Single/HOH), `<= $54,160` (MFS) $\Rightarrow$ subtract 100% of `us.f1040.l6b`.
   - **Above Threshold:** Greater of:
     - **Simplified Method:** `l6b - l6b * min(10, ceil((AGI - full_thresh) / $4,000)) * 10%` (`$2,000` step for MFS).
     - **Alternative Method:** `min(l6b, max(0, alt_max - 20% * max(0, provisional - alt_thresh)))` where `provisional = (us.f1040.l9 - us.f1040.l6b) + 50% * us.f1040.l6a + us.f1040.l2a - max(0, us.sch1.l26 - us.sch1.l21)`, `alt_max` = `$5,840` (MFJ/QSS), `$4,560` (Single/HOH), `$2,920` (MFS), and `alt_thresh` = `$88,630` (MFJ/QSS), `$69,250` (Single/HOH), `$44,315` (MFS).
4. **Net Investment Income Tax (`Schedule NIIT`; `Minn. Stat. §290.033`):**
   - `1%` on Minnesota net investment income exceeding `$1,000,000` (all filing statuses). Excludes U.S. government bond interest (`us.1099-int.*.box3`) and Class 2a agricultural land gains (if `mn.niit.class2a_gain` is present, emit `Unsupported`).
5. **Explicit `Unsupported` Boundaries (`mn.scope`):**
   - **Residency (`mn.residency`):** Part-year residents and nonresidents require `Schedule M1NR`; emit `Diagnostic::unsupported` (`mn.residency`).
   - **Other-State Credit (`mn.other_state_credit`):** When `mn.other_state_credit_claimed == true`, `Schedule M1CR` / `M1RCR` is required; emit `Diagnostic::unsupported` (`mn.other_state_credit`).
   - **Itemized Deductions (`mn.itemized_deductions`):** When `mn.itemizes == true`, `Schedule M1SA` is required; emit `Diagnostic::unsupported` (`mn.itemized_deductions`).
   - **Federal Conformity (`mn.m1nc`):** Minnesota conforms to IRC as of May 1, 2023; if post-May 1, 2023 / 2025 H.R. 1 federal provisions (such as OBBBA deductions) or `mn.m1nc.*` apply, emit `Diagnostic::unsupported` (`mn.m1nc`).
   - **MN AMT / Marriage Credit / Renter's Credit / Advance CTC:** If `us.f6251.l11 > 0` (`mn.amt`), MFS/MFJ Marriage Credit conditions or `mn.m1ma.*`, `mn.m1rent.*`, `mn.ctc_advance_*`, or `mn.unsupported.*` are triggered, emit `Diagnostic::unsupported`.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| `fixtures/states/2025/mn/mn-single-w2-tax-table.toml` | Single MN resident, W-2 `$75,000` (MN w/h `$3,500`) | `mn.m1.l1 = 75000`, `l4 = 14950`, `l9 = 60050`, `l10 = 3611` (`M1 Inst.` p.36 Tax Table `[60000, 60100)`), `mn.summary.refund_or_owed = -111` |
| `fixtures/states/2025/mn/mn-mfj-dependents-ctc-wfc.toml` | MFJ MN residents, W-2 `$52,000` (MN w/h `$1,500`), 2 qualifying children `< 18` | `mn.m1.l4 = 29900`, `l5 = 10400`, `l9 = 11700`, `l10 = 629` (`M1 Inst.` p.32 Tax Table `[11700, 11800)`), `mn.m1cwfc.l15 = 2188`, `mn.m1.l23 = 3688`, `mn.summary.refund_or_owed = 3059` |
| `fixtures/states/2025/mn/mn-senior-social-security-subtraction.toml` | MFJ age 67 & 66 MN residents, 1099-R `$60,000` (MN w/h `$2,000`), SSA-1099 `$36,000` (`l6b = 30,600`) | `mn.m1.l1 = 90600` (`<= $108,320`), `mn.m1m.l12 = 30600`, `mn.m1.l4 = 33000`, `l9 = 27000`, `l10 = 1447`, `mn.summary.refund_or_owed = 553` |
| `fixtures/states/2025/mn/mn-investor-treasury-interest-cg.toml` | Single MN resident, W-2 `$110,000` (MN w/h `$6,000`), 1099-INT box 3 `$12,000`, LTCG `$35,000` | `mn.m1.l1 = 157000`, `mn.m1m.l14 = 12000`, `mn.m1.l4 = 14950`, `l9 = 130050`, `l10 = 8613`, `mn.summary.refund_or_owed = -2613` |
| `fixtures/states/2025/mn/mn-high-earner-niit-phaseout.toml` | Single MN resident, W-2 `$400,000` (MN w/h `$120,000`), 1099-INT `$100,000`, 1099-DIV `$100,000`, LTCG `$1,200,000` | `mn.m1.l1 = 1800000`, `l4 = 2990` (80% phased out), `l9 = 1797010`, `l10 = 171437`, `mn.niit.l15 = 4000`, `mn.m1.l15 = 175437`, `mn.summary.refund_or_owed = -55437` |
| `fixtures/states/2025/mn/mn-itemized-m1sa-boundary.toml` | Single MN resident with `mn.itemizes = true` | `expected_unsupported = ["mn.itemized_deductions"]` |

## Changes from prior year

- **Indexed Brackets (`M1 Inst.` p.39):** Bracket thresholds indexed for TY2025 (`Single`: `$32,570` / `$106,990` / `$198,630`; `MFJ/QSS`: `$47,620` / `$189,180` / `$330,410`; `MFS`: `$23,810` / `$94,590` / `$165,205`; `HOH`: `$40,100` / `$161,130` / `$264,050`).
- **Standard Deduction & Phaseout (`M1 Inst.` p.4, 13-14):** Basic standard deduction indexed to `$14,950` (Single/MFS), `$29,900` (MFJ/QSS), `$22,500` (HOH); limitation starts at `$238,950` (`$119,475` MFS) and reaches 80% max reduction at `$1,083,150`.
- **Dependent Exemptions (`M1 Inst.` p.4, 14):** Indexed to `$5,200` per dependent; phaseout starts at `$358,550` (MFJ/QSS), `$298,800` (HOH), `$239,050` (Single), `$179,275` (MFS).
- **Social Security Subtraction (`M1M Inst.` pp.3-4):** Full subtraction threshold indexed to `$108,320` (MFJ/QSS), `$84,490` (Single/HOH), `$54,160` (MFS).
- **Child & Working Family Credits (`M1CWFC Inst.` pp.1-3):** WFC earned income cap `$9,480`; CTC remains `$1,750`/child; phaseout thresholds indexed to `$37,910` (MFJ) / `$31,950` (other); advance CTC reconciliation (`Section 2`) active for TY2025.
- **Net Investment Income Tax (`Schedule NIIT`, `Minn. Stat. §290.033`):** Continues at `1%` over `$1,000,000` (effective starting TY2024).

## Open questions

- **Stage C Verification of `M1NC` / H.R. 1 Conformity & `t4a-testkit` Readiness:** Because Minnesota conforms to the IRC as of May 1, 2023 (`M1 Inst.` p.3), any federal return claiming 2025 H.R. 1 / OBBBA deductions (e.g., senior deduction, overtime, tips, auto loan interest) should trigger an `mn.m1nc` `Unsupported` boundary in Stage C if `us.sch1a.*` or federal OBBBA deductions are non-zero. Stage C must default optional Tier 1 facts (`mn.estimated_payments`, `mn.other_state_credit_claimed`, `mn.itemizes`, `mn.spouse_itemizes`, `mn.ctc_advance_received`, `mn.ctc_advance_elect`) to `$0`/`false` for Check 3 `$0`-income readiness, and honor `mn.residency` / `mn.unsupported.*` for Check 8 refusal.

## Verification Log

- **2026-11-21 — Independent Stage B Verification (`subagent-W3b-Stage-B-OH-MN-Verifier`):**
  - **Sources (`research/sources/mn-2025.toml`):** `cargo xtask fetch-sources --filter mn-2025.toml` verified `14/14` primary Minnesota sources against SHA-256 hashes (`mn-dor.{m1,m1-inst,m1m,m1dqc,m1cwfc,niit,m1c,m1sa,m1nr,m1cr,m1w}.2025` and `mn-leg.stat-290-{06,0132,033}.2025`).
  - **Statutory & Instruction Numbers (`crates/t4a-states-2025/params/mn.toml`):** Independently checked cached `2025 Form M1`, `M1 Instructions` (pp. 3–4, 12–18, 32–39), `Schedule M1M` (pp. 1, 4–5), `Schedule M1DQC` (pp. 1–3), `Schedule M1CWFC` (pp. 1–6), `Schedule NIIT` (pp. 1–4), `M1C`, `M1SA`, `M1NR`, `M1CR`, and `Minn. Stat. §§290.06, 290.0132, 290.033`: confirmed `5.35%/6.80%/7.85%/9.85%` brackets, `$14,950/$29,900/$22,500` standard deduction + age/blind `$2,000/$1,550` + Worksheets A/B (`$238,950/$119,475`, `3%`/`10%`, `80%` max at `$1,083,150`), `$5,200` dependent exemptions + phaseout, `M1M` Line 12 Social Security subtraction (Simplified & Alternative methods), `1%` Schedule NIIT `> $1,000,000`, `M1CWFC` (`4%` up to `$9,480`, `$1,000/$2,270/$2,710` older child, `$1,750` CTC, `9%/12%` phaseout over `$37,910/$31,950`), and `M1SA`/`M1NR`/`M1CR` boundaries. Fixed two Tax Table page-number citation typos (`p.33` -> `p.32`, `p.37` -> `p.36`) in `mn/resident.md` and fixtures.
  - **Exhaustive Tax Table & Z3 Formal Verification:** Verified all `869` rows (`3,476` cells across `< $86,800` for Single, MFJ/QSS, MFS, HOH) in `M1 Instructions` pp. 32–38 against `round_half_away(eval_brackets(midpoint))` (`0` mismatches), and ran `python formal/z3/verify_brackets.py` confirming `mn.toml [tax_brackets]` passes all Z3 continuity, bounds, and monotonicity proofs across `$0..$10^9` (`[PASS]`, 0 failures).
  - **Fixtures & `t4a-testkit` Readiness:** Verified all 6 `fixtures/states/2025/mn/*.toml` calculations by hand and passed federal-only `t4a check` on `6/6` MN fixtures (`0` failures); confirmed Check 3 `$0`-income optional defaults (`mn.itemizes`, `mn.other_state_credit_claimed`, etc.) and Check 8 `mn.scope` (`mn.residency`, `mn.itemized_deductions`, `mn.unsupported.*`) refusal contract.

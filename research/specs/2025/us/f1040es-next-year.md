# 2026 Estimated Tax (Form 1040-ES) and the 2025 Overpayment Applied to 2026 — TY2025 product

| | |
|---|---|
| Form | `f1040es` (2026 edition; worksheets `us.f1040es.ws.est.*`, `us.f1040es.ws.se.*`, vouchers `us.f1040es.voucher.<n>.*`) and Form 1040 lines 34-38 |
| Sources | `irs.f1040es.2026`, `irs.p505.2026`, `irs.i1040gi.2025`, `irs.f1040es.2025` |
| Author | Claude (Opus 5.5), 2026-10-21 |
| Verifier | Gemini (2026-10-21) — verified 2026 Estimated Tax Worksheet lines 1-15, 2026 standard deduction, 2026 SS wage base ,500, 2026 tax rate schedules, and Form 1040 lines 34-38 overpayment rules against cached irs.f1040es.2026, irs.p505.2026, and irs.i1040gi.2025 |
| Scope | Supported: the 2026 Estimated Tax Worksheet (Form 1040-ES (2026) p.12 = Pub 505 (2026) Worksheet 2-1) prefilled from the 2025 return with user-editable 2026 expectations, using the regular installment method; the 2026 Self-Employment Tax and Deduction Worksheet; the Record of Estimated Tax Payments; the four payment vouchers; the 2025 overpayment applied to 2026 (Form 1040 line 36) and its interaction with the line 38 penalty. Unsupported (diagnostic): annualized income installment method; amended estimates during 2026 (Worksheet 2-12); farmers/fishers' single payment; fiscal years; Form 1040-SS / 1040-NR; capital-gain/qualified-dividend and foreign-income tax worksheets (Pub 505 Worksheets 2-7 to 2-11) — the engine falls back to the tax rate schedule and flags it. This is a planning output: nothing here changes any 2025 line except 34-38. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.refund.apply_to_estimated_tax` | Money | Part of line 34 to apply to 2026 estimated tax (irrevocable) | i1040gi (2025) p.63, Line 36 |
| `us.es2026.expected_agi` | Money | Expected 2026 AGI; default = 2025 AGI recomputed with the 2026 SE deduction from the SE worksheet | f1040es (2026) p.7-8, Line 1; Pub 505 (2026) p.22 |
| `us.es2026.expected_se_income[p]` | Money | Expected net profit subject to SE tax (default: 2025 `us.schc.*.l31` total) | f1040es (2026) p.9, SE worksheet line 1a |
| `us.es2026.expected_wages_ss[p]` | Money | Expected wages subject to social security tax | f1040es (2026) p.9, SE worksheet line 6 |
| `us.es2026.itemize` / `us.es2026.itemized_total` / `us.es2026.cash_charity` | Bool / Money / Money | Line 2a choice | f1040es (2026) p.12, line 2a |
| `us.es2026.qbi_estimate` / `us.es2026.sch1a_estimate` | Money | Lines 2b, 2c (user estimate; default 0 with a prompt) | f1040es (2026) p.12, lines 2b-2c |
| `us.es2026.credits` / `us.es2026.other_taxes` / `us.es2026.refundable_credits` | Money | Lines 7, 10, 11b | f1040es (2026) p.8, Lines 7, 10; p.12, line 11b |
| `us.es2026.expected_withholding` | Money | Line 13 | f1040es (2026) p.12, line 13 |
| `us.es2026.filing_status` | Enum | 2026 filing status (default 2025) | f1040es (2026) p.8, Line 12b |

## Lines

### Form 1040 lines 34-38 (2025 return)

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.l34` | Amount overpaid | `l33` − `l24` if positive | dollars | i1040gi (2025) p.61, Line 34 |
| `us.f1040.l36` | Applied to your 2026 estimated tax | min(`apply_to_estimated_tax`, `l34` − `l38`) | dollars | i1040gi (2025) p.63, Line 36; p.65, Line 38 Figuring the Penalty |
| `us.f1040.l35a` | Refunded | `l34` − `l36` − `l38` (≥ 0) | dollars | i1040gi (2025) p.61, Line 35a; p.65 ("Lines 35a, 36, and 38 must equal line 34") |
| `us.f1040.l37` | Amount you owe | `l24` − `l33` + `l38` if positive; if `l38` > `l34`: `l38` − `l34` with `l35a` = `l36` = 0 | dollars | i1040gi (2025) p.63-65, Lines 37-38 |
| `us.f1040.l38` | Estimated tax penalty | blank in phase 1 (f2210.md) | dollars | i1040gi (2025) p.65 |

### 2026 Self-Employment Tax and Deduction Worksheet (per person, MFJ figured separately)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040es.ws.se.<p>.l1a` | 1a Expected income and profits subject to SE tax | `expected_se_income[p]` | dollars | f1040es (2026) p.9, SE worksheet line 1a |
| `us.f1040es.ws.se.<p>.l1b` | 1b CRP payments (farm + SS benefits) | 0 (unsupported) | dollars | line 1b |
| `us.f1040es.ws.se.<p>.l2` | 2 Line 1a − 1b | | dollars | line 2 |
| `us.f1040es.ws.se.<p>.l3` | 3 Line 2 × 92.35% | `l2` × `us.param.es_2026.net_earnings_factor` | dollars | line 3; f1040es (2026) p.8, Line 9 |
| `us.f1040es.ws.se.<p>.l4` | 4 Line 3 × 2.9% | | dollars | line 4 |
| `us.f1040es.ws.se.<p>.l5` | 5 Social security tax maximum income | `us.param.es_2026.ss_wage_base` ($184,500) | dollars | line 5 |
| `us.f1040es.ws.se.<p>.l6` | 6 Expected wages subject to SS tax | `expected_wages_ss[p]` | dollars | line 6 |
| `us.f1040es.ws.se.<p>.l7` | 7 Line 5 − line 6 | if ≤ 0: `l9` = 0 | dollars | line 7 |
| `us.f1040es.ws.se.<p>.l8` | 8 Smaller of line 3 or 7 | | dollars | line 8 |
| `us.f1040es.ws.se.<p>.l9` | 9 Line 8 × 12.4% | | dollars | line 9 |
| `us.f1040es.ws.se.<p>.l10` | 10 Add 4 and 9 → worksheet line 9 | | dollars | line 10 |
| `us.f1040es.ws.se.<p>.l11` | 11 Line 10 × 50% (subtract in expected AGI) | | dollars | line 11 |

### 2026 Estimated Tax Worksheet

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040es.ws.est.l1` | 1 Expected 2026 AGI | `expected_agi` (after `ws.se.l11`) | dollars | f1040es (2026) p.12 line 1; p.7-8, Line 1 |
| `us.f1040es.ws.est.l2a` | 2a Itemized, or standard deduction + up to $1,000 ($2,000 MFJ) cash charity | itemize ? `itemized_total` : `us.param.es_2026.standard_deduction[fs]` (+ additional amounts) + min(`cash_charity`, 1,000/2,000) | dollars | f1040es (2026) p.12 line 2a; p.2 (2026 standard deduction) |
| `us.f1040es.ws.est.l2b` | 2b QBI deduction estimate | `qbi_estimate` | dollars | line 2b |
| `us.f1040es.ws.est.l2c` | 2c Schedule 1-A estimate | `sch1a_estimate` | dollars | line 2c |
| `us.f1040es.ws.est.l2d` | 2d Add 2a-2c | | dollars | line 2d |
| `us.f1040es.ws.est.l3` | 3 Line 1 − line 2d | max(0, …) | dollars | line 3 |
| `us.f1040es.ws.est.l4` | 4 Tax (2026 Tax Rate Schedules) | `us.param.es_2026.rate_schedule[fs]`(l3); qualified dividends / net capital gain → diagnostic (Pub 505 worksheet unsupported) | dollars | line 4; f1040es (2026) p.10, 2026 Tax Rate Schedules |
| `us.f1040es.ws.est.l5` | 5 AMT | 0 with diagnostic if the 2025 return had AMT | dollars | line 5 |
| `us.f1040es.ws.est.l6` | 6 Add 4 and 5 (+ other line-16 taxes) | | dollars | line 6 |
| `us.f1040es.ws.est.l7` | 7 Credits (no withholding) | `credits` (default: 2025 line 19 + Sch 3 lines 1-6z that still exist in 2026) | dollars | line 7; p.8, Line 7 |
| `us.f1040es.ws.est.l8` | 8 Line 6 − line 7 | max(0, …) | dollars | line 8 |
| `us.f1040es.ws.est.l9` | 9 Self-employment tax | Σₚ `ws.se.<p>.l10` | dollars | line 9; p.8, Line 9 |
| `us.f1040es.ws.est.l10` | 10 Other taxes | `other_taxes` (2025 Sch 2 lines 8-12, 14-17z, 19 equivalents, minus Exception 2 items) | dollars | line 10; p.8, Line 10 |
| `us.f1040es.ws.est.l11a` | 11a Add 8-10 | | dollars | line 11a |
| `us.f1040es.ws.est.l11b` | 11b EIC, ACTC, fuel, net PTC, refundable AOTC, refundable adoption, §1341 | `refundable_credits` | dollars | line 11b |
| `us.f1040es.ws.est.l11c` | 11c Total 2026 estimated tax | max(0, `l11a` − `l11b`) | dollars | line 11c |
| `us.f1040es.ws.est.l12a` | 12a Line 11c × 90% | `l11c` × `us.param.estimated_tax.current_year_pct` | dollars | line 12a |
| `us.f1040es.ws.est.l12b` | 12b Required annual payment based on prior year's tax | 2025 tax (Form 1040 line 24 − Sch 2 lines 5, 6, the excess-contribution part of line 8, the Exception 2 items, and refundable credits on lines 27a, 28, 29, 30 and Sch 3 lines 9, 12) × (110% if 2025 AGI > $150,000, or > $75,000 if MFS for 2026; else 100%); joint/separate change rules; blank if no 12-month 2025 return | dollars | line 12b; f1040es (2026) p.8, Line 12b and Figuring your 2025 tax |
| `us.f1040es.ws.est.l12c` | 12c Required annual payment to avoid a penalty | `l12b` blank ? `l12a` : min(`l12a`, `l12b`) | dollars | line 12c |
| `us.f1040es.ws.est.l13` | 13 Income tax withheld / to be withheld in 2026 | `expected_withholding` | dollars | line 13 |
| `us.f1040es.ws.est.l14a` | 14a Line 12c − line 13 | if ≤ 0: stop, no estimated payments required | dollars | line 14a |
| `us.f1040es.ws.est.l14b` | 14b Line 11c − line 13 | if < 1,000 (`us.param.estimated_tax.min_balance_due`): stop | dollars | line 14b |
| `us.f1040es.ws.est.l15` | 15 First installment (due 4/15/2026) | `l14a` × ¼ − `us.f1040.l36` (not below 0; the remaining overpayment carries to later installments) | dollars | line 15; Pub 505 (2026) p.25 |
| `us.f1040es.voucher.<n>.amount` | Vouchers 1-4 (4/15/26, 6/15/26, 9/15/26, 1/15/27) | regular installments `l14a` / 4 less overpayment credit applied in order | dollars | f1040es (2026) p.4-5, Payment Due Dates; p.13, Record of Estimated Tax Payments column (e) |

## Conditions and edge cases

- **Overpayment applied to 2026** (line 36): applied to the taxpayer's account unless a statement
  asks for the spouse's (with SSN); the election can't be changed later — i1040gi (2025) p.63. It
  is treated as a 2026 estimated payment made April 15, 2026 if the 2025 return is timely filed;
  it can't be refunded until the 2026 return is filed or used any other way — Pub 505 (2026) p.28,
  Credit an Overpayment. On the 2026 return it is included on the "estimated tax payments" line
  (the 2025 analogue: i1040gi (2025) p.39, Line 26).
- **Line 38 penalty with an overpayment:** subtract the penalty from 35a or 36 so that 35a + 36 +
  38 = 34; if the penalty exceeds 34, enter 0 on 35a and 36 and put the excess on 37 — i1040gi
  (2025) p.65. Phase 1 leaves 38 blank, so 35a = 34 − 36.
- **No estimated tax required** when 14a ≤ 0 or 14b < $1,000 — f1040es (2026) p.12.
- **Installments:** four equal amounts by 4/15/2026, 6/15/2026, 9/15/2026, 1/15/2027; the January
  payment isn't required if the 2026 return is filed by February 1, 2027 with full payment —
  f1040es (2026) p.4-5. Use the regular method only if income is basically even — Pub 505 (2026)
  p.25. Large change after March 31 → annualized method (unsupported) — f1040es (2026) p.5.
- **Joint payments** not allowed if either spouse is a nonresident alien, separated under a
  decree, or tax years differ — f1040es (2026) p.4.
- **2026 law changes** listed in f1040es (2026) p.2-4 (expired clean-vehicle and energy credits,
  CTC SSN rules, SALT cap, Schedule 1-A deductions) affect lines 2c and 7; the engine shows them as
  reminders and does not carry expired 2025 credits into line 7.
- **Rounding:** the worksheet does not specify; whole dollars per line (CONVENTIONS#money).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Pub 505 (2026) p.24, Example (110% rule) | 2025 total tax 42,581; 2026 expected tax 71,253; 2025 AGI 180,000 | `l12a` 64,128; `l12b` 46,839; `l12c` 46,839 |
| Pub 505 (2026) p.28, Credit an Overpayment Example | 2025 overpayment 750; 600 credited to 2026, 150 refunded; later 1040-X adds 250 tax | `l34` 750; `l36` 600; `l35a` 150. The 250 is billed; the 600 credit can't be used to pay it (informational) |
| Pub 505 (2026) p.25, payment-period Example | No 2026 ES paid; return filed and balance paid 1/26/2027 | 4th installment treated as timely; first three may be penalized (informational) |
| Pub 505 (2026) p.25, Amended estimated tax Example (Worksheet 2-12, unsupported) | 1,800 estimate; 450 paid 4/15 and 6/15; refigured 4,100 on 7/10 | 3rd 2,175; 4th 1,025 — diagnostic `unsupported.es.amended` |
| i1040gi (2025) p.65, line 38 rule | `l34` 1,000; `l38` 1,200 | `l35a` 0; `l36` 0; `l37` 200 |
| Synthetic, f1040es (2026) worksheets | Single; expected Sch C profit 40,000; no wages; standard deduction; `l2b` 4,215; 2025 tax 6,000, 2025 AGI 37,000; no withholding; `l36` 400 | SE: `l3` 36,940; `l4` 1,071; `l9` 4,581; `l10` 5,652; `l11` 2,826. Est: `l1` 37,174; `l2a` 16,100; `l3` 16,859; `l4` 1,775 (1,240 + 12% × 4,459); `l11c` 7,427; `l12a` 6,684; `l12b` 6,000; `l12c` 6,000; `l14a` 6,000; `l14b` 7,427; `l15` 1,100 (1,500 − 400); vouchers 1,100 / 1,500 / 1,500 / 1,500 |
| Synthetic | MFJ; `l12c` 9,000; expected withholding 9,500 | `l14a` ≤ 0 → no payments required |
| Synthetic | Single; `l12c` 5,000; withholding 4,200; `l11c` 5,100 | `l14a` 800 > 0; `l14b` 900 < 1,000 → no payments required |
| Synthetic | `l34` 2,000; user applies 2,500 | `l36` capped at 2,000; `l35a` 0 |

## Changes from prior year

- 2026 Form 1040-ES adds line 2c (Schedule 1-A deductions) and the charitable amount for
  non-itemizers on line 2a — f1040es (2026) p.12; Pub 505 (2026) p.2.
- 2026 SS wage base $184,500; 2026 standard deduction $16,100 / $32,200 / $24,150 (additional
  $1,650 married / $2,050 unmarried); 2026 tax rate schedules — f1040es (2026) p.2, p.9, p.10.
  (2025 values for comparison: `us.param.self_employment.ss_wage_base` 176,100; standard deduction
  per `us.param.standard_deduction`.)
- Pub 505 (2026) What's New (p.2) lists further 2026 changes (QBI minimum deduction, educator
  expenses on Schedule A, SSN requirement for education credits, PTC changes).

## Open questions

1. **Where 2026 parameters live.** The 2025 product needs 2026 figures (rate schedules, standard
   deduction, SS wage base, SE factor/rates) at filing time, but `t4a-fed-2026` doesn't exist yet
   and year crates are immutable once shipped. Proposed: an `[es_2026]` group in
   `crates/t4a-fed-2025/params.toml` sourced from f1040es (2026) p.2, p.9, p.10:
   `ss_wage_base = "184500"`, `net_earnings_factor = "92.35"`, `ss_rate = "12.4"`,
   `medicare_rate = "2.9"`, `deduction_rate = "50"`,
   `standard_deduction = { single = "16100", mfj = "32200", mfs = "16100", hoh = "24150", qss = "32200" }`,
   `additional_married = "1650"`, `additional_unmarried = "2050"`, `charity_non_itemizer = { mfj = "2000", other = "1000" }`,
   and `rate_schedule` (Schedules X, Y-1, Y-2, Z, f1040es (2026) p.10). Needs a decision.
2. **Default expectations.** The worksheet wants 2026 expectations; defaulting them to 2025 actuals
   is a product choice (Pub 505 (2026) p.22 says to use the 2025 return as a guide). Confirm.
3. Line 2b (QBI) and 2c (Schedule 1-A) are user estimates; the 2026 QBI rules change (Pub 505
   (2026) p.2) so we don't reuse the 2025 Form 8995 logic.
4. 2026 AMT, NIIT and Additional Medicare amounts are not provided by Form 1040-ES; line 5/10 are
   entered by the user with a diagnostic.
5. `irs.f1040es.2025` is registered only for comparison (the 2025 worksheet used for 2025
   payments); none of its numbers drive this spec.
6. **Verification audit:** Verified 2026 standard deduction (,100 / ,200 / ,150; aged/blind ,650 / ,050) on f1040es (2026) p.2; verified 2026 SS wage base (,500) on p.9; verified 2026 Rate Schedules X, Y-1, Y-2, Z on p.10.

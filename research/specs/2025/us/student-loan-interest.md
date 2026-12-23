# Student Loan Interest Deduction (Schedule 1, line 21) — TY2025

| | |
|---|---|
| Form | `sch1` line 21 and its worksheet (`us.sch1.ws.sli.*`) |
| Sources | `irs.i1040gi.2025`, `irs.p970.2025`, `irs.rp-24-40.2024`, `irs.f1040s1.2025` |
| Author | Claude (Opus 5.5), 2026-10-21 |
| Verifier | Gemini (2026-10-21) — verified lines 1-9 of the worksheet, ,500 maximum, ,000 / ,000 phaseout starts and ,000 / ,000 ranges, 3-decimal rounding on line 7, and Pub 970 worked examples against cached irs.i1040gi.2025 p.98-99, irs.p970.2025, and irs.rp-24-40.2024 §2.30 |
| Scope | Supported: the Student Loan Interest Deduction Worksheet in the Form 1040 instructions (all filing statuses but MFS). Unsupported (diagnostic): filers of Form 2555 or 4563 or who exclude Puerto Rico income (they must use Pub 970 Worksheet 4-1), and a Schedule 1 line 24z write-in that the worksheet says to figure first. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1098-e.<k>.box1` | Money | Student loan interest received by the lender (Form 1098-E) | Pub 970 (2025) p.34, Form 1098-E |
| `us.student_loan.other_interest` | Money | Qualifying interest paid but not on a 1098-E (e.g. capitalized interest / origination fees on pre-Sept-2004 loans) | Pub 970 (2025) p.34, Form 1098-E (second paragraph) |
| `us.student_loan.interest_not_deductible` | Money | Part of the above paid via tax-free QTP earnings, by an employer's educational assistance program, or deductible elsewhere (no double benefit) | i1040gi (2025) p.98, Line 21; Pub 970 (2025) p.33, No Double Benefit Allowed |
| `us.student_loan.legally_obligated` | Bool | The taxpayer (or spouse, MFJ) is legally obligated to pay the interest on a qualified student loan | Pub 970 (2025) p.33, Can You Claim the Deduction? |
| `us.taxpayer.claimed_as_dependent` / `us.spouse.claimed_as_dependent` | Bool | Can be (is) claimed as a dependent on someone else's 2025 return | i1040gi (2025) p.98, Line 21 |
| `us.filing_status` | Enum | | i1040gi (2025) p.98, Line 21 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sch1.ws.sli.l1` | 1 Interest paid in 2025 on qualified student loans (max $2,500) | min(Σ `us.1098-e.k.box1` + `other_interest` − `interest_not_deductible`, `us.param.student_loan_interest.max_deduction`) | dollars | i1040gi (2025) p.99, Student Loan Interest Deduction Worksheet line 1 |
| `us.sch1.ws.sli.l2` | 2 Form 1040, line 9 | `us.f1040.l9` (total income) | dollars | i1040gi (2025) p.99, worksheet line 2 |
| `us.sch1.ws.sli.l3` | 3 Schedule 1, lines 11-20, 23 and 25 | `us.sch1.l11` + … + `us.sch1.l20` + `us.sch1.l23` + `us.sch1.l25` | dollars | i1040gi (2025) p.99, worksheet line 3 |
| `us.sch1.ws.sli.l4` | 4 Modified AGI | `l2` − `l3` | dollars | i1040gi (2025) p.99, worksheet line 4 |
| `us.sch1.ws.sli.l5` | 5 Filing-status amount | `us.param.student_loan_interest.phaseout_start[fs]` ($85,000; $170,000 MFJ) | dollars | i1040gi (2025) p.99, worksheet line 5 |
| `us.sch1.ws.sli.l6` | 6 Line 4 − line 5 | if `l4` > `l5`: `l4` − `l5`; else skip 6-7 and `l8` = 0 | dollars | i1040gi (2025) p.99, worksheet line 6 |
| `us.sch1.ws.sli.l7` | 7 Line 6 ÷ $15,000 ($30,000 MFJ) | min(1.000, `l6` / `us.param.student_loan_interest.phaseout_range[fs]`), rounded to **three** decimal places (see Open questions) | 3 decimals | i1040gi (2025) p.99, worksheet line 7 |
| `us.sch1.ws.sli.l8` | 8 Line 1 × line 7 | `l1` × `l7` | dollars | i1040gi (2025) p.99, worksheet line 8 |
| `us.sch1.ws.sli.l9` | 9 Student loan interest deduction | `l1` − `l8` | dollars | i1040gi (2025) p.99, worksheet line 9 |
| `us.sch1.l21` | Student loan interest deduction | `ws.sli.l9` if eligible (Conditions), else 0 | dollars | f1040s1 (2025) line 21; i1040gi (2025) p.98, Line 21 |

## Conditions and edge cases

- **Eligibility** — all must hold; otherwise `l21` = 0 (with an explanation, not an error):
  interest paid in 2025 on a qualified student loan; filing status is not MFS; MAGI below
  $100,000 (single, HOH, QSS) / $200,000 (MFJ); neither the taxpayer nor (if MFJ) the spouse is
  claimed as a dependent on someone else's 2025 return — i1040gi (2025) p.98, Line 21. If the
  taxpayer is claimed as a dependent, neither the taxpayer nor the parents may deduct the interest
  — Pub 970 (2025) p.33, Example 2.
- **Qualified student loan:** taken out solely for qualified higher education expenses of the
  taxpayer, spouse, or a dependent (with the dependent-test relaxations in i1040gi (2025) p.99:
  joint return, gross income ≥ $5,200, or taxpayer claimable as a dependent); not from a related
  person or a qualified employer plan — i1040gi (2025) p.98-99; Pub 970 (2025) p.32. The engine
  asks one yes/no question ("all interest entered is on qualified student loans") and cites these.
- **Interest paid by others:** interest paid on the taxpayer's behalf (as W-2 compensation, or as a
  gift) is treated as paid by the taxpayer — Pub 970 (2025) p.33, Interest paid by others.
  Employer payments under an educational assistance program after March 27, 2020 are not
  deductible — Pub 970 (2025) p.33, No Double Benefit Allowed.
- **MAGI** for Form 1040 filers is AGI figured without line 21, plus foreign exclusions (not
  supported here) — Pub 970 (2025) p.34, MAGI when using Form 1040 or 1040-SR. The worksheet's
  line 2 − line 3 equals that for the supported population.
- **Ordering:** worksheet line 3 needs Schedule 1 lines 11-20 (incl. line 15 SE half, line 17 SE
  health insurance, line 20 IRA) first. Line 20 (IRA) does not depend on line 21 per i1040gi
  (2025) p.97 worksheet design (verify in the IRA spec), so no cycle.
- **Exception (unsupported):** Form 2555 or 4563 filers, or Puerto Rico exclusion → Pub 970
  Worksheet 4-1 — i1040gi (2025) p.98, Exception; Pub 970 (2025) p.35.
- The deduction can't also be used in any other deduction (Schedule A, C, E) — worksheet line 9
  text, i1040gi (2025) p.99.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Pub 970 (2025) p.33, Example 1 (Can you claim) | Paid $600 interest, solely obligated, not a dependent, MAGI below phaseout | `us.sch1.l21` = 600 |
| Pub 970 (2025) p.33, Example 2 (Can you claim) | Paid $1,100, claimed as a dependent by parents | `us.sch1.l21` = 0 |
| Pub 970 (2025) p.34, Example 1 (Phaseout) | MFJ, MAGI $185,000, interest $800 | `ws.sli.l7` = 0.500; `l8` = 400; `us.sch1.l21` = 400 |
| Pub 970 (2025) p.35, Example 2 (Phaseout) | Same, interest $2,750 | `ws.sli.l1` = 2,500; `l8` = 1,250; `us.sch1.l21` = 1,250 |
| Synthetic (worksheet rounding) | Single, MAGI $92,000, interest $1,800 | `l6` = 7,000; `l7` = 0.467 (7,000/15,000 = 0.4666…); `l8` = 841 (1,800 × 0.467 = 840.6); `l21` = 959 |
| Synthetic (MFS) | MFS, interest $1,000 | `l21` = 0 |

## Changes from prior year

- 2025 phaseout begins above $85,000 ($170,000 MFJ) and is complete at $100,000 ($200,000) —
  Rev. Proc. 2024-40 §2.30 (p.16); Pub 970 (2025) p.31, What's New. (2024: not re-read; see
  Open questions.) No P.L. 119-21 change to §221 was found in the 2025 instructions.

## Open questions

1. **"Rounded to at least three places."** The worksheet allows more precision. Proposed: exactly
   three decimal places, half up, because that is the minimum the form permits and the most
   common paper practice; a parity run should confirm. An exact-rational alternative changes the
   synthetic example (840.0 → 840).
2. **Params present:** `us.param.student_loan_interest.max_deduction` (2500), `.phaseout_start`
   (single/hoh/qss 85000, mfj 170000), `.phaseout_range` (15000 / 30000). QSS uses the single
   amounts, confirmed by i1040gi (2025) p.99 worksheet line 5. Nothing missing.
3. Pub 970 (2025) p.31 and p.34 print "$170,00" (typo for $170,000); the worksheet and
   Rev. Proc. 2024-40 §2.30 give $170,000.
4. Prior-year (2024) amounts were not retrieved, so "Changes from prior year" is incomplete.
5. sch1.md cites Rev. Proc. 2024-40 "§3.42" for these amounts; the correct section is §2.30.
6. **Verification audit:** Verified phaseout thresholds in Rev. Proc. 2024-40 §2.30 and Form 1040 instructions p.99; verified Pub 970 worked examples (Ex 1 , Ex 2 , Phaseout Ex 1 , Phaseout Ex 2 ,250).

# Earned Income Credit (Form 1040 line 27a, Schedule EIC) — TY2025

| | |
|---|---|
| Form | `f1040` lines 27a-27c, EIC Steps 1-6 and Worksheets A/B (`us.f1040.ws.eic_*`), `scheic` |
| Sources | `irs.i1040gi.2025`, `irs.p596.2025`, `irs.f1040sei.2025`, `irs.rp-24-40.2024`, `irs.f1040.2025` |
| Author | Claude (Opus 5.5), 2026-10-21 |
| Verifier | Claude (Opus 5.5), 2026-10-22, second agent. Checked every line, parameter, threshold, page citation and worked example below against the hash-pinned cached copies: i1040gi (2025) pp.40-60 (EIC Steps 1-6, Definitions, Worksheets A/B, EIC Table incl. all 8 terminal footnotes and the ★ MFS note), Pub 596 (2025) pp.2-23 (Rules 1-15, Worksheet 1, chapters 4-6 examples), f1040sei (2025) pp.1-2. Parameters cross-checked against `[eitc]` in params.toml. Rev. Proc. 2024-40 and IRC §32 were not re-read (the final 2025 instructions and table win). Corrections are listed under Open questions. |
| Scope | Supported: Steps 1-6 for U.S. citizens/residents with wages and/or Schedule C income; Worksheet A (no self-employment) and Worksheet B Parts 1, 2 and 4-7; qualifying-child tests and the tie-breaker when the user tells us another person may claim the same child; Schedule EIC. Also supported: Step 5 line 2 (Medicaid waiver exclusion and the election to include it) and line 4 (nontaxable combat pay election from Form 1040 line 1i). Unsupported (diagnostic): investment income > $11,950 with Form 4797, and Pub 596 Worksheet 1 cases (Schedule E, rental of personal property, Form 8814, passive activity) — Step 2 question 4; clergy / church employees (line 27b, Worksheet B Part 1 line 1b); statutory employees (Part 3); farm income (Part 2 line 2a); optional SE methods and Form 4361/4029 exemptions; inmate earnings; community-property / registered-domestic-partner splits; spouses making different Medicaid/combat-pay elections; nonresident aliens; Form 8862 required; self-only EIC with a qualifying child who lacks an SSN (see Open questions); "IRS figure the credit". |

## Inputs

Ids corrected by the verifier to reuse the engine's existing facts (Open question 7).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.taxpayer.ssn_valid_for_eic` / `us.spouse.ssn_valid_for_eic` | Bool | SSN issued by the due date (incl. extensions), not "Not Valid for Employment" (DHS-authorization cards valid only while authorized) | i1040gi (2025) p.44-45, Social security number (SSN); Pub 596 (2025) p.5, Rule 2 |
| `us.person.<n>.relationship`, `.dob`, `.is_full_time_student`, `.is_permanently_totally_disabled`, `.files_joint_return`, `.joint_return_filed_only_for_refund`, `.months_lived_with_taxpayer`, `.residency_birth_death_exception_confirmed` | | Existing dependent facts reused for Rule 8 and Schedule EIC | i1040gi (2025) p.41, Qualifying Child; p.43-44, Definitions; Pub 596 (2025) p.10-13, Rule 8 |
| `us.person.<n>.eic_home_in_us_confirmed` | Bool | Lived with the taxpayer **in the United States** more than half of 2025 (temporary absences, birth/death, adoption/foster placement, kidnapping, extended active duty) | i1040gi (2025) p.41, p.43 Exception to time lived with you, p.44-45 |
| `us.person.<n>.ssn_valid_for_eic` / `.eic_born_died_without_ssn_confirmed` | Bool | Child's SSN valid for EIC; or born and died in 2025 without one | Pub 596 (2025) p.13; f1040sei (2025) line 2 |
| `us.person.<n>.is_married` / `.married_dependency_exception_confirmed` | Bool | Married child test | i1040gi (2025) p.44, Married child |
| `us.person.<n>.has_competing_claim`, `.taxpayer_is_parent`, `.other_claimant_is_parent`, `.other_parent_claims`, `.nights_with_taxpayer`, `.nights_with_other_parent`, `.other_claimant_agi`, `.parent_can_claim`, `.max_eligible_parent_agi` | | Existing tie-breaker facts (filing status) reused for Rule 9 | i1040gi (2025) p.44, Qualifying child of more than one person; Pub 596 (2025) p.13-16, Rule 9 |
| `us.person.<n>.eic_claim_relinquished` | Bool | Parent lets a higher-AGI eligible person claim the child | Pub 596 (2025) p.14-15, Examples 1, 4, 10 |
| `us.taxpayer.dob` / `us.spouse.dob`, `us.taxpayer.date_of_death` / `us.spouse.date_of_death` (or `us.taxpayer.spouse_date_of_death`) | Date | No-child age test incl. death in 2025 | i1040gi (2025) p.41, Step 4 q.2; Pub 596 (2025) p.17, Rule 11 |
| `us.taxpayer.can_be_claimed_as_dependent` / `us.taxpayer.is_qualifying_child_of_another` | Bool | Steps 3 q.6, 4 q.5-6 (answer No when the other person files only for a refund or isn't required to file) | i1040gi (2025) p.41-42; Pub 596 (2025) p.16-19 |
| `us.main_home_in_us_over_half_year` | Bool | Step 4 q.3 (and Form 1040 checkbox) | i1040gi (2025) p.42 |
| `us.mfs.separated_spouse_rule` | Bool | Lived apart last 6 months, or legally separated and not in the same household at year end | i1040gi (2025) p.41 Step 3 q.4-5; p.44, Special rule for separated spouses |
| `us.eic.prior_disallowance` | Enum{none, 8862_required, banned_2yr, banned_10yr} | Gate; `8862_required` is unsupported | i1040gi (2025) p.43, Form 8862, who must file; Pub 596 (2025) p.21-22 |
| `us.f2555.filed`, `us.eic.nonresident_alien` | Bool | Step 1 q.3-4 | i1040gi (2025) p.40 |
| `us.eic.include_combat_pay_election` | Bool | Elect to include Form 1040 line 1i in earned income | i1040gi (2025) p.42 line 4, p.43 Combat pay; Pub 596 (2025) p.20 |
| `us.medicaid_waiver_exclusion` / `us.eic.include_medicaid_election` | Money / Bool | Step 5 line 2 | i1040gi (2025) p.42 line 2; Pub 596 (2025) p.20 |
| `us.eic.worksheet1_required`, `us.eic.clergy_or_church_employee`, `us.eic.statutory_or_exempt_earnings`, `us.eic.split_spousal_election`, `us.eic.community_property`, `us.eic.prison_or_nonqualified_deferred_pay` | Bool | Unsupported-situation gates | i1040gi (2025) pp.40, 42-43, 47; Pub 596 (2025) pp.2, 8-9, 20-21 |
| `us.eic.opt_out` | Bool | Line 27c "don't want to claim" | i1040gi (2025) p.43, Line 27c |

## Lines

### Eligibility steps

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.ws.eic.n_children` | Number of qualifying children with valid SSNs (max 3) | count of dependents passing Rule 8 tests, not lost under the tie-breaker, with `ssn_valid_for_eic` | none | i1040gi (2025) p.41, Qualifying Child; p.44-45 |
| `us.f1040.ws.eic.step1` | Step 1 — All filers | `us.f1040.l11b` < AGI limit for `n_children` and fs (`schedule[n].phaseout_end_mfj` / `_other`); taxpayer (and spouse if MFJ) `ssn_valid_for_eic`; no Form 2555; not a nonresident alien | bool | i1040gi (2025) p.40, Step 1 |
| `us.f1040.ws.eic.inv_income` | Step 2 — Investment income | `us.f1040.l2a` + `l2b` + `l3b` + max(0, `l7a`) | dollars | i1040gi (2025) p.40, Step 2 q.1 |
| `us.f1040.ws.eic.step2` | Step 2 — limit | `inv_income` ≤ `us.param.eitc.investment_income_limit` (11,950); if more → Form 4797 path (unsupported) or stop; Schedule E/8814/passive/personal-property rental → unsupported (Pub 596 Worksheet 1) | bool | i1040gi (2025) p.40, Step 2 q.2-4; Pub 596 (2025) p.6-7, Rule 6 |
| `us.f1040.ws.eic.step3` | Step 3 — Qualifying child | If ≥ 1 qualifying child: MFJ → Step 5; MFS/HOH married → separated-spouse rule else stop; taxpayer qualifying child of another → stop | bool | i1040gi (2025) p.41, Step 3 |
| `us.f1040.ws.eic.step4` | Step 4 — No qualifying child | not MFS/married HOH; taxpayer or spouse (MFJ) 25 ≤ age < 65; main home in U.S. > half year; non-MFJ: not a qualifying child of another and can't be claimed as a dependent | bool | i1040gi (2025) p.41-42, Step 4 |
| `us.f1040.ws.eic_step5.l1` | Step 5 worksheet 1 Form 1040 line 1z | `us.f1040.l1z` | dollars | i1040gi (2025) p.42, Step 5 worksheet line 1 |
| `us.f1040.ws.eic_step5.l2` | 2 Medicaid waiver payments excluded on Sch 1 line 8s (unless included) | `us.eic.include_medicaid_election` ? 0 : `us.medicaid_waiver_exclusion` | dollars | i1040gi (2025) p.42, line 2 |
| `us.f1040.ws.eic_step5.l3` | 3 Line 1 − line 2 | `l1` − `l2` | dollars | i1040gi (2025) p.42, line 3 |
| `us.f1040.ws.eic_step5.l4` | 4 Nontaxable combat pay elected | `us.eic.include_combat_pay_election` ? `us.f1040.l1i` : 0 | dollars | i1040gi (2025) p.42, line 4; p.43, Combat pay |
| `us.f1040.ws.eic_step5.l5` | 5 Earned income | `l3` + `l4` | dollars | i1040gi (2025) p.42, line 5 |
| `us.f1040.ws.eic.step5_q2` | Self-employed at any time in 2025 (or clergy/church/statutory)? | any Schedule C or SE → Worksheet B; else earned income (`step5.l5`) < AGI limit → Step 6 / Worksheet A | bool | i1040gi (2025) p.42, Step 5 q.2-3 |

### Worksheet A (no self-employment income)

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.ws.eic_a.l1` | 1 Earned income from Step 5 | `ws.eic_step5.l5` | dollars | i1040gi (2025) p.46, Worksheet A line 1 |
| `us.f1040.ws.eic_a.l2` | 2 EIC Table credit for line 1 | `eic_table(l1, fs, n_children)`; if 0 → no credit, check 27c | dollars | i1040gi (2025) p.46, line 2 |
| `us.f1040.ws.eic_a.l3` | 3 Form 1040 line 11b | `us.f1040.l11b` | dollars | i1040gi (2025) p.46, line 3 |
| `us.f1040.ws.eic_a.l4` | 4 Are lines 3 and 1 the same? | if equal → `l6` = `l2` | bool | i1040gi (2025) p.46, line 4 |
| `us.f1040.ws.eic_a.l5` | 5 If line 3 < $10,620 ($17,730 MFJ) with no QC or < $23,350 ($30,470 MFJ) with QC: blank; else EIC Table credit for line 3 | `l3` < `schedule[n].phaseout_start_*` ? blank : `eic_table(l3, fs, n)` | dollars | i1040gi (2025) p.46, line 5 |
| `us.f1040.ws.eic_a.l6` | 6 Earned income credit | `l5` blank ? `l2` : min(`l2`, `l5`) | dollars | i1040gi (2025) p.46, line 6 |

### Worksheet B (self-employed)

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.ws.eic_b.l1a` | 1a Schedule SE, Part I, line 3 | Σ `us.schse.<p>.l3` of persons filing Schedule SE (`us.schse.<p>.l6` ≠ 0; MFJ includes spouse) | dollars | i1040gi (2025) p.47, Worksheet B line 1a |
| `us.f1040.ws.eic_b.l1b` | 1b Schedule SE lines 4b and 5a | Σ `us.schse.<p>.l4b` + `l5a` (0 when optional methods/church income unsupported) | dollars | i1040gi (2025) p.47, line 1b |
| `us.f1040.ws.eic_b.l1c` | 1c Combine 1a and 1b | `l1a` + `l1b` | dollars | i1040gi (2025) p.47, line 1c |
| `us.f1040.ws.eic_b.l1d` | 1d Schedule SE, Part I, line 13 | Σ `us.schse.<p>.l13` | dollars | i1040gi (2025) p.47, line 1d |
| `us.f1040.ws.eic_b.l1e` | 1e Line 1c − line 1d | `l1c` − `l1d` | dollars | i1040gi (2025) p.47, line 1e |
| `us.f1040.ws.eic_b.l2a` | 2a Net farm profit (not required to file SE) | 0 (Schedule F out of scope) | dollars | i1040gi (2025) p.47, line 2a |
| `us.f1040.ws.eic_b.l2b` | 2b Net profit or (loss) from Schedule C line 31 for persons not required to file SE | Σ `us.schse.<p>.l3` (= that person's Σ `us.schc.<n>.l31`) for persons whose `us.schse.<p>.l6` is 0 (net earnings under $400, or a loss) | dollars | i1040gi (2025) p.47, line 2b |
| `us.f1040.ws.eic_b.l2c` | 2c Combine 2a and 2b | `l2a` + `l2b` | dollars | i1040gi (2025) p.47, line 2c |
| `us.f1040.ws.eic_b.l3` | 3 Statutory employee Schedule C line 1 | 0 (unsupported) | dollars | i1040gi (2025) p.47, line 3 |
| `us.f1040.ws.eic_b.l4a` | 4a Earned income from Step 5 | `ws.eic_step5.l5` | dollars | i1040gi (2025) p.47, line 4a |
| `us.f1040.ws.eic_b.l4b` | 4b Total earned income | `l1e` + `l2c` + `l3` + `l4a`; if ≤ 0 → no credit, check 27c | dollars | i1040gi (2025) p.47, line 4b |
| `us.f1040.ws.eic_b.l5` | 5 Line 4b < AGI limit for `n_children`? | else stop, check 27c | bool | i1040gi (2025) p.47, line 5 |
| `us.f1040.ws.eic_b.l6` | 6 Total earned income | `l4b` | dollars | i1040gi (2025) p.48, line 6 |
| `us.f1040.ws.eic_b.l7` | 7 EIC Table credit for line 6 | `eic_table(l6, fs, n)`; if 0 stop | dollars | i1040gi (2025) p.48, line 7 |
| `us.f1040.ws.eic_b.l8` | 8 Form 1040 line 11b | `us.f1040.l11b` | dollars | i1040gi (2025) p.48, line 8 |
| `us.f1040.ws.eic_b.l9` | 9 Lines 8 and 6 the same? | if equal → `l11` = `l7` | bool | i1040gi (2025) p.48, line 9 |
| `us.f1040.ws.eic_b.l10` | 10 Table credit for line 8 if line 8 ≥ $10,620/$17,730 (no QC) or $23,350/$30,470 (QC) | as Worksheet A line 5 | dollars | i1040gi (2025) p.48, line 10 |
| `us.f1040.ws.eic_b.l11` | 11 Earned income credit | `l10` blank ? `l7` : min(`l7`, `l10`) | dollars | i1040gi (2025) p.48, line 11 |

### Credit and Schedule EIC

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f1040.l27a` | 27a Earned income credit | `ws.eic_a.l6` or `ws.eic_b.l11` if all steps pass; else 0 | dollars | f1040 (2025) line 27a; i1040gi (2025) p.40-48 |
| `us.f1040.l27b` | 27b Clergy filing Schedule SE checkbox | unsupported → never checked; diagnostic if user is clergy | none | i1040gi (2025) p.43, Line 27b |
| `us.f1040.l27c` | 27c Don't want / not eligible checkbox | checked when the instructions say to (Step 1 q.2, Step 3 q.6, Step 4 q.3/q.5, worksheet "zero" stops) or the user opts out | none | i1040gi (2025) p.43, Line 27c |
| `us.scheic.l1.<c>` | 1 Child's name (first/last) | qualifying child `c` (0-2; list only three) | none | f1040sei (2025) line 1 |
| `us.scheic.l2.<c>` | 2 Child's SSN | dependent SSN (pii) | none | f1040sei (2025) line 2 |
| `us.scheic.l3.<c>` | 3 Child's year of birth | from DOB | none | f1040sei (2025) line 3 |
| `us.scheic.l4a.<c>` | 4a Under 24, student, younger than you/spouse | Yes/No; skip if born after 2006 and younger | none | f1040sei (2025) line 4a |
| `us.scheic.l4b.<c>` | 4b Permanently and totally disabled | Yes/No (if 4a No) | none | f1040sei (2025) line 4b |
| `us.scheic.l5.<c>` | 5 Relationship | enum text | none | f1040sei (2025) line 5 |
| `us.scheic.l6.<c>` | 6 Months lived with you in U.S. | months; > 6 but < 7 → 7; born/died in 2025 with home > half of life → 12; max 12 | none | f1040sei (2025) line 6 |

### EIC Table function

`eic_table(x, fs, n)` returns the credit printed in the 2025 EIC Table (i1040gi (2025) printed
pp.49-60) for amount `x` in the column for "single, HOH or QSS ★" vs "MFJ", `n` = 0, 1, 2, 3+.
The ★ note on every table page says to use the first column group when filing MFS and qualifying.
Rows are $50 bands "at least – but less than" starting 1–50 and ending 68,650–68,700. Eight
terminal cells are printed as asterisks with a footnote giving the exact cutoff and amount:
single 0 QC 19,100–19,104 → 0; MFJ 0 QC 26,200–26,214 → 1; single 1 QC 50,400–50,434 → 3;
single 2 QC 57,300–57,310 → 1; MFJ 1 QC 57,550–57,554 → 0; single 3 QC 61,550–61,555 → 1;
MFJ 2 QC 64,400–64,430 → 3; MFJ 3 QC 68,650–68,675 → 3.

Implemented as data, not a formula: `research/extract_eic_table_2025.py` reads the pinned PDF
(SHA-256 verified), extracts all 1,374 printed rows × 8 columns, reads each footnote's cutoff and
amount from the page prose, and splits those 8 rows at their cutoffs (1,382 bands) into
`crates/t4a-fed-2025/src/data/eic-table-2025.csv`, which `eic_table.rs` embeds. Income ≤ 0 or at or
above the last band returns 0. A unit test walks every band and checks both edges for all five
filing statuses and 0-4 children.

## Conditions and edge cases

- **Qualifying child** (Rule 8): relationship (son, daughter, stepchild, foster child, sibling,
  step/half sibling, or a descendant); age (under 19 at end of 2025 and younger than taxpayer or
  spouse; or under 24, full-time student, younger; or any age if permanently and totally disabled);
  not filing a joint return (except only to claim a refund); lived with the taxpayer in the U.S.
  > half of 2025 (temporary absences, birth/death, adoption/foster placement exceptions) —
  i1040gi (2025) p.41, p.43-44; Pub 596 (2025) p.10-13. A married child qualifies only if the
  taxpayer can claim the child as a dependent (or could except for the divorced-parent rule) —
  i1040gi (2025) p.44.
- **Tie-breaker** (Rule 9): only one person can use the child for CTC/ODC/ACTC, HOH, dependent care
  credit, dependent care exclusion, and EIC; parent over non-parent; parents not filing jointly →
  longer residence, then higher AGI; no parent → highest AGI; a non-parent may claim only if their
  AGI exceeds every eligible parent's — i1040gi (2025) p.44. A person who loses the child may still
  claim the no-child EIC.
- **SSN rule:** children without a valid SSN by the due date don't count in `n_children` — i1040gi
  (2025) p.45. Taxpayer/spouse without one → no EIC.
- **Earned income** = wages, salaries, tips and other taxable employee pay (Form 1040 line 1z),
  net SE earnings (Worksheet B), statutory employee gross income; excludes interest, dividends,
  pensions, social security, alimony, child support, welfare, workers' comp, unemployment,
  nontaxable foster care payments, veterans' benefits — Pub 596 (2025) p.8-9, Rule 7. Taxable
  dependent care benefits (line 1e) are earned income — Pub 596 (2025) p.8. SE losses reduce
  earned income (Worksheet B line 2c and line 1e may be negative).
- **AGI vs. earned income:** credit is the smaller of the table amount at earned income and at AGI
  once AGI reaches the phaseout start — Worksheet A lines 3-6 / B lines 8-11.
- **Self-employment tax not paid** may reduce the credit (Worksheet B note) — i1040gi (2025) p.47.
- **Refund timing note**: refunds with EIC not before mid-February 2026 — i1040gi (2025) p.40
  (informational).
- **Ordering:** needs AGI (`l11b`), line 1z, Schedule SE (schse.md), investment income lines.
  No downstream dependency except refund.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Pub 596 (2025) p.23, Detailed Example 2 (Cameron and Jordan Grey) | MFJ; 2 QC with SSNs; wages 15,000 + 18,030; interest 525; AGI 33,555 | Step 2 inv. income 525 ≤ 11,950; `eic_a.l1` 33,030; `l2` 6,614; `l3` 33,555; `l5` 6,498; `l6` = `l27a` = 6,498 |
| Pub 596 (2025) p.22-23, Detailed Example 1 (Jamie Smith) | Single, age 63, no QC; wages 17,000; pension 7,400; SS 7,000 | Publication states AGI 24,400; the engine's SS worksheet makes 1,450 of the benefits taxable, AGI 25,850 (Open question 9). Step 1 fails either way → `l27a` = 0 |
| Pub 596 (2025) p.5, Example—AGI is more than limit | Single, 1 QC, AGI 53,000 | 0 (≥ 50,434). Same facts MFJ → not excluded by Rule 1 (< 57,554) |
| Pub 596 (2025) p.18, Rule 12 Example 1 | Age 25, single, earned 7,500, not claimable | Eligible; extension: `eic_table(7,500)` = 576 (i1040gi (2025) p.50 row 7,500-7,550, 0 children) |
| Pub 596 (2025) p.18, Rule 12 Example 2 | Same, earned 2,000; parents could claim | 0 |
| Pub 596 (2025) p.17, Rule 11 Example 2 | MFJ; taxpayer 23, spouse 27, no QC | Age test met |
| Pub 596 (2025) p.14, Rule 9 Examples 1 / 2 (Examples 4-5 and 8-12 on p.15 are also tested) | Parent (AGI 9,000) and grandparent (AGI 22,000) both qualify for Sam | Ex.1: parent may claim; grandparent may claim only if parent does not and grandparent's AGI is higher. Ex.2 (parent AGI 25,000): only parent |
| Pub 596 (2025) p.14, Rule 9 Example 3 | Both claim Sam | Parent wins; grandparent (AGI 22,000 > 19,104) gets no no-child EIC |
| Pub 596 (2025) p.15, Rule 9 Example 7 | Parent earned 50,000, AGI 50,500; grandparent AGI 22,000 | Neither can claim using Sam |
| i1040gi (2025) p.49, EIC Table Example | Single, 1 QC, amount 2,455 | 842 |
| i1040gi (2025) p.49-58, table spot checks | `eic_table`: single 0 QC 10,600 → 649; 0 QC 11,700 → 564; 1 QC 12,700 → 4,328; 1 QC 30,000 → 3,261; 2 QC 30,000 → 5,746; MFJ 2 QC 33,000 → 6,614; MFJ 2 QC 33,550 → 6,498; single 0 QC 19,100-19,103 → 0 (p.52 footnote); MFJ 0 QC 26,200-26,213 → 1 (p.53); single 1 QC 50,400-50,433 → 3 (p.57); MFJ 1 QC 57,550-57,553 → 0 (p.58); single 3 QC 61,550-61,554 → 1 (p.58) | as listed |
| Synthetic, Worksheet B | Single, 1 QC; Sch C `l31` 20,000; no other income; Sch SE `l3` 20,000, `l13` 1,413; AGI 18,587 | `eic_b.l1e` 18,587; `l4b` 18,587; `l7` 4,328 (row 18,550-18,600); `l9` same → `l11` = 4,328 |
| Synthetic, Worksheet B with loss | MFJ, 0 QC; wages 9,000; spouse Sch C `l31` −2,000 (no SE) | `l2b` −2,000; `l4b` 7,000; `l7` = `eic_table(7,000)` = 537 (midpoint 7,025 × 7.65% = 537.4) |

## Changes from prior year

- 2025 amounts (max credits $649 / $4,328 / $7,152 / $8,046; investment income limit $11,950;
  phaseout figures) — Rev. Proc. 2024-40 §2.06 (p.8-9); i1040gi (2025) p.40, p.46; Pub 596 (2025)
  p.2-3. No P.L. 119-21 change to §32 amounts was found for 2025.
- Form 1040 redesign: numbered Dependents rows with residency boxes, U.S.-main-home checkbox,
  separated-spouse checkbox, new lines 27b (clergy) and 27c (opt out / not eligible) — Pub 596
  (2025) p.3, What's New.

## Implementation

`crates/t4a-fed-2025/src/rules/eic.rs` (graph nodes with citations and declared dependencies),
`src/eic_table.rs` + `src/data/eic-table-2025.csv` (the published table), `[eitc]` in params.toml
(thresholds and the no-child age range). `us.eic.credit` = Worksheet B line 11 when `us.eic.eligible`
(Worksheet B with no self-employment reduces exactly to Worksheet A); Form 1040 line 27a sums it.
`us.eic.earned_income` (= Worksheet B line 4b) and `us.eic.n_children` are exposed for other
consumers. Schedule EIC lines 3-6 are `us.scheic.l<line>.<0-2>`; names and SSNs (lines 1-2) belong
to the identity layer. Eligibility facts are asked (error diagnostic if missing) only once a return
passes the AGI and earned-income limits, so higher-income returns are not interrupted.

Tests: `tests/eic_examples.rs` (every Pub 596 (2025) example with a stated conclusion: chapter 6
Jamie and the Greys, Rule 1, Rule 8 foster/age/joint-return, Rule 9 Examples 1-12, Rules 10-13,
chapter 5 Examples 1-5; plus phase-in/plateau/phase-out edges, the $11,950 investment-income edge,
Worksheet B profit and loss, MFS separated spouse, Step 5 elections, Schedule EIC and unsupported
boundaries) and `eic_table.rs` unit tests (p.49 example, all eight footnotes, every band). Five
fixtures `fixtures/synthetic/2025/eic-*.toml` document their arithmetic in `notes`.

## Open questions

Verifier corrections (2026-10-22) and remaining items:

1. **Resolved — EIC Table formula.** The midpoint formula was not adopted. The table is extracted
   from the PDF and embedded as data; every band is tested. The table spans printed pp.49-60, not
   pp.49-58, and has eight footnoted terminal cells, not five (corrected above).
2. **Resolved — MFS.** The ★ note on each table page: "Use this column if your filing status is
   married filing separately and you qualify to claim the EIC." Step 3 q.3-5 admits MFS (and
   married HOH) only with a qualifying child and the separated-spouse rule; Step 4 q.1 stops MFS
   without one.
3. **Open — self-only EIC with a qualifying child lacking a valid SSN.** Schedule EIC p.2 and
   Pub 596 (2025) p.5 and p.13 allow it "if otherwise eligible". The flowchart (Step 3 q.1 → skip
   Step 4) and Pub 596 chapter 3 (p.17: a Rule 8 holder not claiming with a child uses chapter 3
   rules, including the age test) do not settle whether Step 4's tests apply. Kept as an
   `unsupported` diagnostic on `us.person.*.ssn_valid_for_eic`. A child born and died in 2025
   without an SSN counts as having one (Pub 596 p.13) and is supported.
4. **Corrected — combat pay and Medicaid waiver payments** are supported (Step 5 lines 2 and 4)
   rather than unsupported. Spouses' differing elections remain unsupported
   (`us.eic.split_spousal_election`).
5. **Corrected — Form 4797.** The Form 4797 question applies only when investment income exceeds
   $11,950 (Step 2 q.2-3); Pub 596 Worksheet 1 line 7 only subtracts Form 4797 gain from line 7a,
   so below the limit it cannot change the answer. Ordinary passive gains on Form 4797 line 10 fall
   under Step 2 q.4 (`us.eic.worksheet1_required`).
6. **Corrected — death in 2025.** Pub 596 (2025) p.17: a taxpayer or spouse who died in 2025 meets
   the age test if 25-64 at death; age 25 is reached the day before the 25th birthday, but 65 only
   on the 65th birthday. Implemented and tested with both p.17 examples.
7. **Corrected — input ids.** `us.dependent.<d>.*` → existing `us.person.<n>.*` facts and the
   tie-breaker facts already used by filing status; the `other_claimant` record → those facts plus
   `eic_claim_relinquished`. A separate `eic_home_in_us_confirmed` is needed because EIC residence
   must be in the United States (Pub 596 Rule 8), unlike the dependent residency test.
8. **Corrected — Worksheet B Part 1/2 split.** Line 1a takes Schedule SE line 3 only for a person
   who files Schedule SE (line 6 ≠ 0); a person with net earnings under $400 or a loss goes to
   Part 2 line 2b with Schedule C line 31 (Pub 596 (2025) p.21, When both spouses have SE income).
9. **Source discrepancy — Pub 596 Detailed Example 1.** The publication states AGI $24,400 and
   ignores taxable social security: provisional income 24,400 + 3,500 = 27,900 exceeds $25,000, so
   1,450 is taxable and AGI is $25,850. The test asserts the engine's 25,850 and the publication's
   conclusion (no EIC).
10. **Open — line 27c.** The instructions also check 27c when a taxpayer is not eligible (Step 1
    q.2, Step 3 q.6, Step 4 q.3/q.5, Worksheet "zero" stops). `us.f1040.l27c` still reflects only
    `us.eic.opt_out` because this task may not edit other f1040.rs lines; follow-up: derive it from
    `us.eic.opt_out` or an ineligible return with positive earned income.
11. Remaining unsupported situations are listed in Scope; each emits an `unsupported` diagnostic
    from `us.eic.eligible` and yields no credit. The no-child age range is stored as
    `no_child_min_age` / `no_child_max_age` in `[eitc]`.
12. Synthetic Worksheet B example assumes no SE health insurance or other adjustments.

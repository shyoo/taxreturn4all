# Schedule SE (Form 1040): Self-Employment Tax — TY2025

| | |
|---|---|
| Form | `schse` (per person: `us.schse.taxpayer.*`, `us.schse.spouse.*`) |
| Sources | `irs.f1040sse.2025`, `irs.i1040sse.2025`, `irs.p334.2025`, `irs.i1040gi.2025`, `irs.i8959.2025` |
| Author | Claude (Opus 5.5), 2026-10-21 |
| Verifier | Gemini (2026-10-21) — verified lines 1a-13, ,100 SS wage base, 92.35% factor,  threshold, 12.4% / 2.9% rates, 50% deduction to Schedule 1 line 15, and multiple business worked examples against cached irs.f1040sse.2025, irs.i1040sse.2025, and irs.p334.2025 |
| Scope | Partially supported. Supported: Part I regular method for nonfarm self-employment income from one or more Schedules C (lines 2, 3, 4a, 4c, 6-13), the W-2 social security wage interaction (lines 8a, 8d, 9, 10), the deductible half to Schedule 1 line 15, one Schedule SE per spouse on a joint return. Unsupported (diagnostic): farm income and the farm optional method (lines 1a, 1b, 14, 15), the nonfarm optional method (Part II lines 16-17, 4b), church employee income (5a, 5b), ministers / Form 4361 / Form 4029 exemptions and line A, partnership K-1 SE income, unreported tips (8b, Form 4137) and Form 8919 wages (8c), railroad retirement tier 1 compensation, community-income reallocations between spouses, notary and other exempt-income adjustments to line 3, chapter 11 debtors, 1040-SS / 1040-NR filers. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.schc.<n>.l31` | Money | Net profit or (loss) of each Schedule C whose `owner` is this person | f1040sse (2025) line 2; schc.md |
| `us.w2.<k>.box3` | Money | Social security wages on each W-2 of this person | f1040sse (2025) line 8a |
| `us.w2.<k>.box7` | Money | Social security tips on each W-2 of this person | f1040sse (2025) line 8a |
| `us.w2.<k>.owner` | Enum | taxpayer / spouse (W-2s are summed per person, never across spouses) | i1040sse (2025) p.2, More Than One Business (separate Schedule SE per spouse); f1040sse (2025) line 8a |
| `us.<person>.se.optional_method` | Bool | Person elects either optional method | f1040sse (2025) line 4b; i1040sse (2025) p.4-5, Part II |
| `us.<person>.se.exempt_4361_4029` | Bool | Has an approved Form 4361 / 4029 exemption | i1040sse (2025) p.1 |
| `us.<person>.se.church_employee_income` | Money | W-2 church employee income | f1040sse (2025) line 5a |

## Lines

Per person `<p>` ∈ {`taxpayer`, `spouse`}. All amounts in whole dollars after each line.

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.schse.<p>.la` | A Form 4361 filer with $400+ other earnings | Unsupported (blank) | none | f1040sse (2025) line A; i1040sse (2025) p.1 |
| `us.schse.<p>.l1a` | Net farm profit or (loss) | 0; any farm income → unsupported | dollars | f1040sse (2025) line 1a |
| `us.schse.<p>.l1b` | CRP payments (if receiving SS benefits) | 0; nonzero → unsupported | dollars | f1040sse (2025) line 1b; i1040sse (2025) p.3, Line 1b |
| `us.schse.<p>.l2` | Net profit or (loss) from Sch C line 31 | Σ `us.schc.<n>.l31` over Schedules C with `owner = <p>` (losses offset profits). Statutory-employee Schedules C excluded | dollars | f1040sse (2025) line 2; i1040sse (2025) p.2, More Than One Business; p.4, Statutory Employee Income |
| `us.schse.<p>.l3` | Combine lines 1a, 1b, and 2 | `l1a` + `l1b` + `l2` (line 1b printed in parentheses, i.e. subtracted) | dollars | f1040sse (2025) line 3 |
| `us.schse.<p>.l4a` | × 92.35% | if `l3` > 0: `l3` × `us.param.self_employment.net_earnings_factor`; else `l3` | dollars | f1040sse (2025) line 4a |
| `us.schse.<p>.l4b` | Optional methods (lines 15 + 17) | 0 (optional methods unsupported) | dollars | f1040sse (2025) line 4b |
| `us.schse.<p>.l4c` | Combine 4a and 4b | `l4a` + `l4b`. If < `us.param.self_employment.min_net_earnings` ($400): stop, no SE tax (lines 5a-13 = 0, schedule not required) | dollars | f1040sse (2025) line 4c; i1040sse (2025) p.1, Who Must File Schedule SE |
| `us.schse.<p>.l5a` | Church employee income | 0 (unsupported if nonzero) | dollars | f1040sse (2025) line 5a |
| `us.schse.<p>.l5b` | 5a × 92.35% (< $100 → 0) | 0 | dollars | f1040sse (2025) line 5b |
| `us.schse.<p>.l6` | Add lines 4c and 5b | `l4c` + `l5b` | dollars | f1040sse (2025) line 6 |
| `us.schse.<p>.l7` | Maximum combined wages + SE earnings subject to SS tax | `us.param.self_employment.ss_wage_base` ($176,100, preprinted) | dollars | f1040sse (2025) line 7; i1040sse (2025) p.1, What's New |
| `us.schse.<p>.l8a` | Total SS wages and tips (W-2 boxes 3 + 7) + RRTA tier 1 | Σ (`box3` + `box7`) over this person's W-2s. If ≥ `l7`: skip 8b-10 (`l9` = `l10` = 0) | dollars | f1040sse (2025) line 8a |
| `us.schse.<p>.l8b` | Unreported tips (Form 4137 line 10) | 0 (unsupported) | dollars | f1040sse (2025) line 8b |
| `us.schse.<p>.l8c` | Wages from Form 8919 line 10 | 0 (unsupported) | dollars | f1040sse (2025) line 8c |
| `us.schse.<p>.l8d` | Add 8a, 8b, 8c | `l8a` + `l8b` + `l8c` | dollars | f1040sse (2025) line 8d |
| `us.schse.<p>.l9` | Line 7 − line 8d | max(0, `l7` − `l8d`) | dollars | f1040sse (2025) line 9 |
| `us.schse.<p>.l10` | Social security part | min(`l6`, `l9`) × `us.param.self_employment.ss_rate` (12.4%) | dollars | f1040sse (2025) line 10 |
| `us.schse.<p>.l11` | Medicare part | `l6` × `us.param.self_employment.medicare_rate` (2.9%) — no wage base | dollars | f1040sse (2025) line 11 |
| `us.schse.<p>.l12` | Self-employment tax | `l10` + `l11` → Schedule 2 line 4 (Σ over both spouses on a joint return) | dollars | f1040sse (2025) line 12; Pub 334 (2025) p.47, Reporting SE Tax |
| `us.schse.<p>.l13` | Deduction for one-half of SE tax | `l12` × `us.param.self_employment.deduction_rate` (50%) → Schedule 1 line 15 (Σ over both spouses) | dollars | f1040sse (2025) line 13; i1040gi (2025) p.93, Line 15 |
| `us.schse.<p>.l14`..`l17` | Part II optional methods | Unsupported (blank) | — | f1040sse (2025) Part II |
| `us.sch2.l4` | Schedule 2 self-employment tax | Σ_p `us.schse.<p>.l12` | dollars | Pub 334 (2025) p.47; i1040sse (2025) p.2, More Than One Business |
| `us.sch1.l15` | Deductible part of self-employment tax | Σ_p `us.schse.<p>.l13` | dollars | i1040gi (2025) p.93, Line 15 |

## Conditions and edge cases

- **Who must file:** line 4c ≥ $400, or church employee income ≥ $108.28 — i1040sse (2025) p.1.
  Below $400 the schedule is not filed and no SE tax is due (f1040sse (2025) line 4c "stop").
  Net earnings of $400 or more as a self-employed person → SE tax applies at any age, even when
  already receiving social security or Medicare — i1040sse (2025) p.1.
- **Wage-base interaction:** only the 12.4% social security part is capped. The cap is
  `l7` less this person's own W-2 social security wages and tips (boxes 3 and 7); if those reach
  $176,100, line 10 is 0 and only the 2.9% Medicare part applies — f1040sse (2025) lines 7-11.
  Wages of the *other* spouse never reduce this person's cap (separate Schedule SE per spouse —
  Pub 334 (2025) p.47, Joint return).
- **Multiple businesses:** combine all Schedule C profits and losses of one person on one
  Schedule SE; a loss in one business reduces the profit of another — Pub 334 (2025) p.47;
  i1040sse (2025) p.2. Each spouse with SE income files a separate Schedule SE; there is no joint
  Schedule SE — Pub 334 (2025) p.47.
- **Net loss:** if line 3 ≤ 0, line 4a = line 3 and line 4c < $400 → no SE tax. The loss does not
  carry to the other spouse.
- **Statutory employees:** their Schedule C profit is not on line 2, but their W-2 SS wages are on
  line 8a — i1040sse (2025) p.4, Statutory Employee Income (statutory-employee Schedule C is
  unsupported in phase 1 anyway).
- **Community income (CA, MFS):** if only one spouse carried on the business, all its income is
  that spouse's SE earnings; the other spouse reports "Exempt community income" — i1040sse (2025)
  p.2, Community Income. Phase 1: the business `owner` carries all SE income; a community-property
  MFS split → unsupported.
- **Optional methods (unsupported):** nonfarm optional method only if net nonfarm profits are less
  than $7,840 and less than 72.189% of gross nonfarm income, and actual net earnings were at least
  $400 in 2 of the prior 3 years; at most five times; the amount is 2/3 of gross nonfarm income up
  to $7,240 (line 16) — f1040sse (2025) Part II; Pub 334 (2025) p.45-47. Detect: if the user
  wants the method (`optional_method`) → unsupported diagnostic. Never auto-elect.
- **Additional Medicare Tax:** line 6 feeds Form 8959 (threshold reduced by wages) —
  i1040sse (2025) p.3, Line 13, Additional Medicare Tax; see f8959.md.
- **Downstream:** line 13 → Schedule 1 line 15; it reduces earned income for EIC Worksheet B and
  the self-employed health insurance limit (f7206.md, eic.md); line 12 is in total tax for Form
  2210 and next-year estimates.
- Enter negative amounts in parentheses on this schedule — i1040sse (2025) p.3, Line Instructions
  TIP (PDF rendering concern, see HANDOFF "Negative amounts").

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Pub 334 (2025) p.47, More than one business | Restaurant Sch C `l31` = 25,000; cabinetmaking Sch C `l31` = −500; same owner | `l2` = 24,500 (one Schedule SE). Derived from the form: `l4a` = 22,626; `l10` = 2,806; `l11` = 656; `l12` = 3,462; `l13` = 1,731 (no W-2) |
| Pub 334 (2025) p.46, Nonfarm optional method Example 1 (gross ≤ $10,860) | Gross 5,400, net profit 1,200 | actual net earnings 1,108; optional method would give 3,600 → engine: unsupported diagnostic when elected; regular method `l4a` = 1,108 otherwise |
| Pub 334 (2025) p.46, Example 4 | Gross 525, net profit 175 | `l4a` = 162 < 400 → no SE tax, Schedule SE not filed |
| Pub 334 (2025) p.46, appliance repair Example 1 | Gross 12,000, net profit 1,200 | actual net earnings 1,108 (optional 7,240 → unsupported) |
| Synthetic, wage base partly used (form lines 7-11) | W-2 box 3 = 150,000, box 7 = 0; Sch C `l31` = 40,000 | `l4a` = 36,940; `l6` = 36,940; `l9` = 26,100; `l10` = 3,236; `l11` = 1,071; `l12` = 4,307; `l13` = 2,154 |
| Synthetic, wage base fully used (form line 8a skip rule) | W-2 box 3 = 180,000; Sch C `l31` = 10,000 | `l4a` = 9,235; `l9` = 0; `l10` = 0; `l11` = 268; `l12` = 268; `l13` = 134 |
| Synthetic, MFJ, other spouse's wages ignored | Taxpayer Sch C 20,000, no W-2; spouse W-2 box 3 = 200,000 | taxpayer `l9` = 176,100; `l10` = 2,290 (18,470 × 12.4%); `l11` = 536; `l12` = 2,826 |

Rounding note for the synthetic rows: each line rounded to whole dollars (half up) before the next
uses it, per docs/CONVENTIONS.md#money — e.g. 24,500 × 0.9235 = 22,625.75 → 22,626; 22,626 ×
0.124 = 2,805.62 → 2,806; 22,626 × 0.029 = 656.15 → 656; 3,462 × 0.5 = 1,731.

## Changes from prior year

- Social security wage base $176,100 for 2025 (line 7) — i1040sse (2025) p.1, What's New;
  f1040sse (2025) line 7.
- Optional-method amounts for 2025: maximum $7,240 (line 14), farm gross $10,860 / net $7,840,
  nonfarm net under $7,840 — f1040sse (2025) Part II; Pub 334 (2025) p.45-46.
- No P.L. 119-21 change to Schedule SE computation was found in the 2025 instructions.

## Open questions

1. **Optional-method parameters missing** from params.toml `[self_employment]`: `optional_max`
   ($7,240), `optional_farm_gross_max` ($10,860), `optional_net_profit_max` ($7,840),
   `optional_nonfarm_ratio` (72.189%), `church_employee_min` ($108.28),
   `church_employee_net_min` ($100). Needed only to detect / later support those paths.
2. **Existing params present:** `us.param.self_employment.net_earnings_factor` (92.35),
   `min_net_earnings` (400), `ss_wage_base` (176100), `ss_rate` (12.4), `medicare_rate` (2.9),
   `deduction_rate` (50).
3. **Rounding.** The form doesn't state rounding per line; the project elects whole-dollar rounding
   at every line (CONVENTIONS#money). A parity run should confirm whether 4a is rounded before
   lines 10-11 in practice.
4. **RRTA tier 1 compensation on line 8a.** f1040sse (2025) line 8a includes railroad retirement
   tier 1 compensation. f8959.md uses `us.w2.*.box14_rrta_compensation`; whether tier 1 is the
   same amount needs a source (not read here). Phase 1: RRTA → unsupported.
5. **Existing ids in other specs.** sch1.md / sch2.md use `us.schse.deductible_part`,
   `us.schse.tax`, `us.schse.part1_line6`; this spec defines `us.schse.<p>.l13`, `.l12`, `.l6`.
   Those specs should be updated to these line ids.
6. **Verification audit:** Verified lines 1a-13 against 2025 Form Schedule SE and instructions; confirmed ,100 wage base and 92.35% net earnings factor; verified Pub 334 multiple business example (,500 profit -> ,462 SE tax -> ,731 deduction).

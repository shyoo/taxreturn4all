# Form W-2 source-document mapping — TY2025

| | |
|---|---|
| Form | `w2` |
| Sources | `irs.i1040gi.2025`, `irs.i1040sca.2025`, `irs.i8959.2025`, `irs.fw2.2025`, `irs.f1040s2.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex implementation reviewer, 2026-10-21 — all numbered boxes, code table and recipient routing; cached 2025 W-2 pp.4-9 and existing 8959/Sch2 transfers; scope limitations below; second review Claude, 2026-10-22: box 12 code routing re-checked against cached i1040 (2025) p.24 Line 1h, elective-deferral limit added (see Open questions) |
| Scope | Partially supported; every numbered box retained; unsupported paths diagnosed |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.w2.<n>.boxa` | PII string | Employee SSN | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxb` | PII string | Employer EIN | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxc` | PII string | Employer name/address | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxd` | PII string | Control number | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxe` | PII string | Employee name | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxf` | PII string | Employee address | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box1` | Money | Wages tips other compensation | irs.fw2.2025 p.7 |
| `us.w2.<n>.box2` | Money | Federal income tax withheld | irs.fw2.2025 p.7 |
| `us.w2.<n>.box3` | Money | Social security wages | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box4` | Money | Social security tax withheld | irs.fw2.2025 PDF p.5; irs.i1040gi.2025 p.117 |
| `us.w2.<n>.box5` | Money | Medicare wages/tips | irs.fw2.2025 PDF p.7; irs.i8959.2025 pp.2–3 |
| `us.w2.<n>.box6` | Money | Medicare tax withheld | irs.fw2.2025 PDF p.7; irs.i8959.2025 pp.2–3 |
| `us.w2.<n>.box7` | Money | Social security tips | irs.fw2.2025 p.7 |
| `us.w2.<n>.box8` | Money | Allocated tips | irs.fw2.2025 p.7 |
| `us.w2.<n>.box9` | Blank | Unused | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box10` | Money | Dependent care benefits | irs.fw2.2025 p.7 |
| `us.w2.<n>.box11` | Money | Nonqualified plans | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12a.code` | Enum | Box12a code | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12a.amount` | Money | Box12a amount | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12a.year` | Optional year | Box12a make-up year | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12b.code` | Enum | Box12b code | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12b.amount` | Money | Box12b amount | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12b.year` | Optional year | Box12b make-up year | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12c.code` | Enum | Box12c code | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12c.amount` | Money | Box12c amount | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12c.year` | Optional year | Box12c make-up year | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12d.code` | Enum | Box12d code | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12d.amount` | Money | Box12d amount | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12d.year` | Optional year | Box12d make-up year | irs.fw2.2025 p.7 |
| `us.w2.<n>.box13.statutory` | Boolean | Statutory employee | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box13.retirement` | Boolean | Retirement plan | irs.fw2.2025 p.9 |
| `us.w2.<n>.box13.sick_pay` | Boolean | Third-party sick pay | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box14` | Repeated label/Money | Other | irs.fw2.2025 p.9 |
| `us.w2.<n>.box15.state` | State code | State | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box15.id` | PII string | Employer state ID | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box16` | Money | State wages tips etc | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box17` | Money | State income tax | irs.fw2.2025 PDF p.4; irs.i1040sca.2025 p.3 |
| `us.w2.<n>.box18` | Money | Local wages tips etc | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box19` | Money | Local income tax | irs.fw2.2025 PDF p.4; irs.i1040sca.2025 p.3 |
| `us.w2.<n>.box20` | String | Locality name | irs.fw2.2025 PDF p.4 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.w2.<n>.boxa` | Employee SSN | Match owner; local identity only | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxb` | Employer EIN | Issuer metadata only | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxc` | Employer name/address | Issuer metadata only | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxd` | Control number | Metadata only | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxe` | Employee name | Match owner; local identity only | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.boxf` | Employee address | Local identity only | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box1` | Wages tips other compensation | Sum us.f1040.l1a; retain per owner, do not re-add other included boxes | preserve source cents; round at destination | irs.fw2.2025 p.7 |
| `us.w2.<n>.box2` | Federal income tax withheld | Sum us.f1040.l25a | preserve source cents; round at destination | irs.fw2.2025 p.7 |
| `us.w2.<n>.box3` | Social security wages | Wage-base/excess-withholding validation and ScheduleSE; not separate1040 wages | preserve source cents; round at destination | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box4` | Social security tax withheld | Multiple-employer excess credit computation; single-employer overwithholding requires employer correction | preserve source cents; round at destination | irs.fw2.2025 PDF p.5; irs.i1040gi.2025 p.117 |
| `us.w2.<n>.box5` | Medicare wages/tips | Owner us.f8959.l1; not separate1040 wages | preserve source cents; round at destination | irs.fw2.2025 PDF p.7; irs.i8959.2025 pp.2–3 |
| `us.w2.<n>.box6` | Medicare tax withheld | Form8959 withholding reconciliation; not income-tax withholding l25a | preserve source cents; round at destination | irs.fw2.2025 PDF p.7; irs.i8959.2025 pp.2–3 |
| `us.w2.<n>.box7` | Social security tips | SS wage-base/SE computation; already included in box1; qualified-tip facts separately established | preserve source cents; round at destination | irs.fw2.2025 p.7 |
| `us.w2.<n>.box8` | Allocated tips | Form4137/wages unreported-tip review; not included in box1; unsupported without tip records and Form4137 path | preserve source cents; round at destination | irs.fw2.2025 p.7 |
| `us.w2.<n>.box9` | Unused | No value permitted; request correction/interpretation if supplied | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box10` | Dependent care benefits | Owner benefit input Form2441; taxable excess only through2441; amounts over employer plan limit may already be in box1 | preserve source cents; round at destination | irs.fw2.2025 p.7 |
| `us.w2.<n>.box11` | Nonqualified plans | Informational box1/3/5 inclusion; additional SS-benefit special-wage facts may be needed; never re-add blindly | preserve source cents; round at destination | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12a.code` | Box12a code | Apply code table below, preserving any make-up contribution year | none | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12a.amount` | Box12a amount | Route by paired code; no blanket wage inclusion | preserve source cents; round at destination | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12a.year` | Box12a make-up year | When present, allocate D–H/S/Y/AA/BB/EE to printed year rather than2025 deferral total | none | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12b.code` | Box12b code | Apply code table below, preserving any make-up contribution year | none | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12b.amount` | Box12b amount | Route by paired code; no blanket wage inclusion | preserve source cents; round at destination | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12b.year` | Box12b make-up year | When present, allocate D–H/S/Y/AA/BB/EE to printed year rather than2025 deferral total | none | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12c.code` | Box12c code | Apply code table below, preserving any make-up contribution year | none | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12c.amount` | Box12c amount | Route by paired code; no blanket wage inclusion | preserve source cents; round at destination | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12c.year` | Box12c make-up year | When present, allocate D–H/S/Y/AA/BB/EE to printed year rather than2025 deferral total | none | irs.fw2.2025 p.7 |
| `us.w2.<n>.box12d.code` | Box12d code | Apply code table below, preserving any make-up contribution year | none | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12d.amount` | Box12d amount | Route by paired code; no blanket wage inclusion | preserve source cents; round at destination | irs.fw2.2025 p.7,9 |
| `us.w2.<n>.box12d.year` | Box12d make-up year | When present, allocate D–H/S/Y/AA/BB/EE to printed year rather than2025 deferral total | none | irs.fw2.2025 p.7 |
| `us.w2.<n>.box13.statutory` | Statutory employee | ScheduleC wages; unsupported until statutory-employee expense/tax path verified | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box13.retirement` | Retirement plan | IRA deduction active-plan coverage interview; owner specific | none | irs.fw2.2025 p.9 |
| `us.w2.<n>.box13.sick_pay` | Third-party sick pay | Reconcile wage/withholding totals and duplicate statements | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box14` | Other | Retain every label and amount; classify only with documented meaning; state disability/SALT, railroad, clergy, premium and other categories must not be treated alike | none | irs.fw2.2025 p.9 |
| `us.w2.<n>.box15.state` | State | State jurisdiction for each state row | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box15.id` | Employer state ID | Local issuer metadata | none | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box16` | State wages tips etc | State wage base; not additional federal wages | preserve source cents; round at destination | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box17` | State income tax | State withholding and ScheduleA income-tax-paid if elected | preserve source cents; round at destination | irs.fw2.2025 PDF p.4; irs.i1040sca.2025 p.3 |
| `us.w2.<n>.box18` | Local wages tips etc | Local tax facts; not additional federal wages | preserve source cents; round at destination | irs.fw2.2025 PDF p.4 |
| `us.w2.<n>.box19` | Local income tax | ScheduleA income-tax-paid if elected | preserve source cents; round at destination | irs.fw2.2025 PDF p.4; irs.i1040sca.2025 p.3 |
| `us.w2.<n>.box20` | Locality name | Identify locality for matching tax/withholding | none | irs.fw2.2025 PDF p.4 |

## Conditions and edge cases

Each `<n>` records owner, year 2025 and correction status. Store identity boxes a–f and account/issuer matching information as local PII; never place them in research fixtures. Repeat state/local rows independently. All federal money amounts preserve cents until destination rounding. Blank/zero is distinct from unknown. Form W-2 Copy B attaches to paper return (irs.fw2.2025 PDF p.4).

Box12 code routing applies to any of12a–12d; codes not printed in the official 2025 list must produce unsupported. Code letters I/O/U/X/CC are not invented.

| Code | Printed meaning | Flow / supported boundary | Citation |
|---|---|---|---|
| A | Uncollected social security/RRTA on tips | us.sch2.l13 uncollected tax; RRTA unsupported | irs.fw2.2025 p.7 |
| B | Uncollected Medicare on tips | us.sch2.l13 uncollected tax | irs.fw2.2025 p.7 |
| C | Group-term life taxable cost | Already wages1/3/5; no duplicate | irs.fw2.2025 p.7 |
| D | 401(k) elective deferral | Information when the owner's D+E+AA+BB+S total is within the Line 1h limit ($23,500; $16,500 if any S); above it, unsupported (excess to 1040 l1h not computed) | irs.fw2.2025 p.7; irs.i1040gi.2025 p.24 Line 1h |
| E | 403(b) elective deferral | As code D; 403(b) 15-year rule not modeled | irs.fw2.2025 p.7; irs.i1040gi.2025 p.24 Line 1h |
| F | Salary reduction SEP elective deferral (including Roth SEP) | Retirement deferral review; SEP plan path unsupported | irs.fw2.2025 p.9 |
| G | 457(b) elective/employer contributions | Retirement contribution review; do not assume identical401(k) limit aggregation | irs.fw2.2025 p.9 |
| H | 501(c)(18)(D) elective deferral | Schedule1 deduction requires verified specific rule; unsupported until then | irs.fw2.2025 p.9 |
| J | Nontaxable sick pay | Information only; not wages1/3/5 | irs.fw2.2025 p.9 |
| K | Golden parachute excise tax | Unsupported us.sch2.l17k additional tax; never silently omit | irs.fw2.2025 p.9 |
| L | Substantiated employee expense reimbursement | Nontaxable; no duplicate deduction | irs.fw2.2025 p.9 |
| M | Former employee group-term life uncollected SS/RRTA | us.sch2.l13 uncollected tax; RRTA unsupported | irs.fw2.2025 p.9 |
| N | Former employee group-term life uncollected Medicare | us.sch2.l13 uncollected tax | irs.fw2.2025 p.9 |
| P | Armed Forces excludable moving reimbursement | Not wages1/3/5; moving-expense path unsupported | irs.fw2.2025 p.9 |
| Q | Nontaxable combat pay | Form1040 l1i and EITC election/earned-income rules; no taxable wages | irs.fw2.2025 p.9 |
| R | Employer Archer MSA contribution | Unsupported Form8853 | irs.fw2.2025 p.9 |
| S | SIMPLE salary reduction including Roth SIMPLE | As code D, using the $16,500 SIMPLE-only limit whenever any S amount is present | irs.fw2.2025 p.9; irs.i1040gi.2025 p.24 Line 1h |
| T | Adoption benefits | Unsupported Form8839; not automatically wages | irs.fw2.2025 p.9 |
| V | Nonstatutory option exercise income | Already wages1/3/5; preserve stock basis reconciliation for8949 | irs.fw2.2025 p.9 |
| W | Employer/cafeteria HSA contributions | Owner f8889 l9 with tax-year adjustments; exclude f8889 l2 | irs.fw2.2025 p.9 |
| Y | 409A deferred compensation deferrals | Information; nonqualified-plan path unsupported if tax consequence requires computation | irs.fw2.2025 p.9 |
| Z | 409A noncompliance income | Already box1; us.sch2.l17h additional20% plus interest unsupported | irs.fw2.2025 p.9 |
| AA | Designated Roth401(k) | As code D (counts toward the limit); no IRA basis | irs.fw2.2025 p.9; irs.i1040gi.2025 p.24 Line 1h |
| BB | Designated Roth403(b) | As code D (counts toward the limit); no IRA basis | irs.fw2.2025 p.9; irs.i1040gi.2025 p.24 Line 1h |
| DD | Employer health coverage cost | Information only; not taxable or deductible amount | irs.fw2.2025 p.9 |
| EE | Designated Roth governmental457(b) | Retirement contribution review | irs.fw2.2025 p.9 |
| FF | QSEHRA permitted benefits | Premium-tax-credit coordination; unsupported | irs.fw2.2025 p.9 |
| GG | Qualified equity grant83(i) income | Income review; unsupported equity deferral complexities | irs.fw2.2025 p.9 |
| HH | Aggregate83(i) deferrals | Unsupported equity deferral tracking | irs.fw2.2025 p.9 |
| II | Excluded Medicaid waiver payments | Interview Notice2014-7 eligibility and EITC/ACTC treatment; unsupported until verified | irs.fw2.2025 p.9 |

Codes A/B/M/N flow to `us.sch2.l13`; K to `us.sch2.l17k`; Z to `us.sch2.l17h` (irs.f1040s2.2025 pp.1–2).

Box14 is not standardized. Preserve labels, distinguish state disability insurance from voluntary contributions and from railroad compensation. Unknown labels require clarification or unsupported diagnosis, never a generic deduction. Qualified tips/overtime need separate employer records and Schedule1A eligibility; the 2025 W2 has no designated qualified-tip/overtime numbered box (irs.fw2.2025 pp.5,9). Unsupported special situations listed in table must block affected return computations. Retirement deferral excess detection requires all employer statements and catch-up/plan facts; code D/etc. does not itself establish an excess (irs.fw2.2025 p.7).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| irs.fw2.2025 pp.7,9 | No numerical worked example; informational codeC/V already included in wages and codeW employer HSA classified | Check no duplicate wages/HSA deduction; these are mapping invariants, not a publication example |

## Changes from prior year

Printed2025 form reviewed; recipient instructions include2025 deferral limits and age60–63 higher catch-up reference; these are not implemented from unregistered prior-year tables (irs.fw2.2025 p.7).

## Open questions

Existing parameters: `us.param.self_employment.ss_wage_base`, `us.param.additional_medicare.*`, `us.param.ira.covered_phaseout`, `us.param.hsa.*`. Missing: employee SS/Medicare rates, all employer-plan elective/catch-up limits and plan aggregation rules, special additional taxes and box14 classification rules. Route unsupported when needed; do not reuse IRA limits for employer plans. Every code above requires independent verification before implementation.

### Implementation verification, 2026-10-21

The employee SS and Medicare parameters already exist as Params.core.employee_ss_rate and employee_medicare_rate; the earlier missing-parameter note is superseded. Code B/N amounts now also enter Form 8959 line19; A/B/M/N enter Schedule2 line13, Q enters 1040 line1i, W enters owner Form8889 line9, and retirement-plan checkboxes feed owner IRA coverage. Code C/V/DD do not add wages. Employer-plan deferral-limit calculations and other specialized codes remain unsupported; allocated tips, dependent-care benefits, statutory employees and unclassified box14 amounts block filing rather than vanish.

All mappings preserve original box facts and cents; derived destination lines round to dollars. Identity/account boxes remain outside the public computation interview. Source hashes passed `cargo xtask fetch-sources` (123 sources). Five new `documents-*.toml` synthetic fixtures document their arithmetic and exercise the real CLI; mapping tests cover inclusion, withholding, basis ledgers, exceptional-code diagnostics and incremental recomputation. This signature certifies the checks stated above; it does not certify deferred upstream calculations.

Second review (Claude, 2026-10-22): the first implementation treated every code D/E/AA/BB/S amount as unsupported, which blocked any W-2 with an ordinary 401(k) deferral. irs.i1040gi.2025 p.24 (Line 1h, Excess elective deferrals) puts only the excess over $23,500 for all plans ($16,500 if only SIMPLE plans) on line 1h. The cached text was checked, and these limits are registered as `Params.elective_deferral`. Per person, a D+E+AA+BB+S total at or below the limit is now information only. A larger total emits `unsupported` on `us.documents.<person>.excess_elective_deferrals`, because catch-up contributions, the 403(b) 15-year rule and the Roth exclusion from line 1h are not computed. Codes F, G (separate 457 limit) and EE remain unsupported. Test: `elective_deferrals_are_informational_up_to_the_line_1h_limit`; fixture `documents-wages-investment` carries code D and DD.

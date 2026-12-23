# Schedule C (Form 1040): Profit or Loss From Business (Sole Proprietorship) — TY2025

| | |
|---|---|
| Form | `schc` (one instance per business: `us.schc.<n>.*`, n = 0, 1, ...) |
| Sources | `irs.blank.f1040sc.2025` (the 2025 form; same file and hash as irs-prior/f1040sc--2025.pdf), `irs.i1040sc.2025`, `irs.p334.2025`, `irs.n-25-05.2025`, `irs.i1040gi.2025`, `congress.pl119-21.2025` |
| Author | Claude (Opus 5.5), 2026-10-21 |
| Verifier | Gemini (2026-10-21) — verified lines 1-7, 8-27b, 28-32, 42-48, standard mileage rate $0.70, simplified home office worksheet lines 1-5, and worked examples against cached irs.blank.f1040sc.2025, irs.i1040sc.2025, irs.p334.2025, and irs.n-25-05.2025 |
| Scope | Partially supported. Supported: a cash-method sole proprietorship providing services (e.g. private music lessons), one or more Schedules C per person, Part I lines 1-7 with 1099-NEC / 1099-K / cash receipts, Part II lines 8-27b entered by category, standard mileage rate (line 9 + Part IV), simplified home-office method (line 30, Simplified Method Worksheet incl. part-year average), depreciation only as a carried-in amount that needs no Form 4562, Part V other expenses, net profit to Schedule 1 line 3 and Schedule SE line 2. Unsupported (diagnostic, never a silent number): accrual or other accounting method, inventory / Part III COGS other than an entered total for a small business taxpayer who keeps no inventory (see Conditions), Form 4562 depreciation / section 179 / listed property, actual-expense vehicle method, Form 8829 actual home-office expenses (incl. carryovers), daycare-facility home office, a net loss when any investment is not at risk (Form 6198), a business where line G is "No" (passive, Form 8582), excess business loss (Form 461), statutory employee Schedule C, qualified joint venture split, Form 8990 interest limitation, section 481(a) adjustments, Notice 2014-7 Medicaid waiver payments, installment sales, 1040-SS / 1041 filers. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.schc.<n>.owner` | Enum `taxpayer`/`spouse` | Whose business this is (whose Schedule SE it feeds) | i1040sc (2025) p.2-3, Business Owned and Operated by Spouses |
| `us.schc.<n>.line_a` / `.line_b` / `.line_c` | String | Principal business, 6-digit activity code, business name | i1040sc (2025) p.3-4, Lines A-C; codes p.17-19 |
| `us.schc.<n>.accounting_method` | Enum `cash`/`accrual`/`other` | Line F | f1040sc (2025) line F; i1040sc (2025) p.4, Line F |
| `us.schc.<n>.materially_participated` | Bool | Line G | i1040sc (2025) p.4-5, Line G |
| `us.schc.<n>.started_2025` | Bool | Line H | i1040sc (2025) p.5, Line H |
| `us.schc.<n>.made_1099_payments` / `.filed_1099s` | Bool | Lines I, J | i1040sc (2025) p.5, Line I |
| `us.1099-nec.<k>.box1` + `us.1099-nec.<k>.schc` | Money + instance ref | Nonemployee compensation, and which Schedule C it belongs to | i1040sc (2025) p.5, Line 1; Pub 334 (2025) p.21, Nonemployee compensation |
| `us.1099-k.<k>.box1a` + `us.1099-k.<k>.schc` | Money + instance ref | Gross amount of payment card / third-party network transactions | Pub 334 (2025) p.21, Payment card and third-party network transactions |
| `us.1099-k.<k>.not_receipts` | Money | Part of box 1a that is not gross receipts of this business (e.g. sales tax collected, refunds, personal items) | Pub 334 (2025) p.21; i1040gi (2025) p.88, Form(s) 1099-K |
| `us.schc.<n>.other_receipts` | Money | Receipts not on any 1099 (cash, checks, apps below the reporting threshold) | i1040sc (2025) p.5, Part I. Income ("report all income ... from all sources") |
| `us.schc.<n>.returns_allowances` | Money | Line 2 | i1040sc (2025) p.6, Line 2 |
| `us.schc.<n>.other_income` | Money | Line 6 items (e.g. bad debts recovered, business prizes) | i1040sc (2025) p.6, Line 6 |
| `us.schc.<n>.cogs_entered` | Money | Line 4 entered total (see Conditions) | i1040sc (2025) p.15, Part III |
| `us.schc.<n>.exp.<line>` | Money | One amount per Part II line `l8`, `l10`, `l11`, `l12`, `l14`, `l15`, `l16a`, `l16b`, `l17`, `l18`, `l19`, `l20a`, `l20b`, `l21`, `l22`, `l23`, `l24a`, `l25`, `l26`, `l27a` | f1040sc (2025) Part II; i1040sc (2025) p.6-10 |
| `us.schc.<n>.meals_actual` | Money | Business meal cost before the 50% limit | i1040sc (2025) p.9, Line 24b |
| `us.schc.<n>.depreciation_no_4562` | Money | Depreciation on property placed in service before 2025, not listed property, no section 179 (no Form 4562 needed) | i1040sc (2025) p.7, Line 13, When to attach Form 4562 |
| `us.schc.<n>.vehicle.<v>.*` | Record | Per vehicle: `placed_in_service` (date), `miles_business`, `miles_commuting`, `miles_other`, `parking_tolls` (Money), `used_actual_first_year` (Bool), `leased` (Bool), `personal_offduty` / `other_vehicle` / `evidence` / `evidence_written` (Bool) | f1040sc (2025) Part IV lines 43-47b; i1040sc (2025) p.6-7, Line 9 |
| `us.schc.<n>.other_expenses[]` | List of (String, Money) | Part V itemized other expenses | i1040sc (2025) p.16, Part V, Line 48 |
| `us.schc.<n>.home.method` | Enum `none`/`simplified`/`form8829` | Business use of home election for this home | i1040sc (2025) p.10, Line 30 |
| `us.schc.<n>.home.total_sqft` | Integer | Line 30 entry (a): total square footage of the home | f1040sc (2025) line 30 |
| `us.schc.<n>.home.monthly_sqft[1..12]` | Integer ×12 | Square feet used regularly and exclusively in each month (0 if fewer than 15 days of use in the month) | i1040sc (2025) p.13, Part-year use or area changes |
| `us.schc.<n>.home.daycare_nonexclusive` | Bool | Home used for daycare but not exclusively | i1040sc (2025) p.12, Daycare Facility Worksheet |
| `us.schc.<n>.at_risk_all` | Bool | All investment at risk (line 32a) | i1040sc (2025) p.14-15, Line 32 |

## Lines

Rounding: amounts are kept in cents and rounded to whole dollars at each printed line
(docs/CONVENTIONS.md#money). Ids below are for instance `<n>`.

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.schc.<n>.lf` | F Accounting method | `accounting_method`; anything but `cash` → unsupported | none | f1040sc (2025) line F; i1040sc (2025) p.4, Line F |
| `us.schc.<n>.lg` | G Materially participate? | `materially_participated`; "No" → unsupported (passive) | none | i1040sc (2025) p.4-5, Line G |
| `us.schc.<n>.l1` | Gross receipts or sales | Σ `us.1099-nec.k.box1` + Σ (`us.1099-k.k.box1a` − `us.1099-k.k.not_receipts`) + `other_receipts`, over 1099s assigned to this instance. Statutory-employee box stays unchecked | dollars | i1040sc (2025) p.5, Line 1; Pub 334 (2025) p.21 |
| `us.schc.<n>.l2` | Returns and allowances | `returns_allowances` (positive) | dollars | i1040sc (2025) p.6, Line 2 |
| `us.schc.<n>.l3` | Subtract line 2 from line 1 | `l1` − `l2` | dollars | f1040sc (2025) line 3 |
| `us.schc.<n>.l4` | Cost of goods sold | `l42` (0 for a services business) | dollars | f1040sc (2025) line 4 |
| `us.schc.<n>.l5` | Gross profit | `l3` − `l4` | dollars | f1040sc (2025) line 5 |
| `us.schc.<n>.l6` | Other income | `other_income` | dollars | i1040sc (2025) p.6, Line 6 |
| `us.schc.<n>.l7` | Gross income | `l5` + `l6` | dollars | f1040sc (2025) line 7 |
| `us.schc.<n>.l8` | Advertising | `exp.l8` | dollars | f1040sc (2025) line 8 |
| `us.schc.<n>.l9` | Car and truck expenses | Σ over vehicles: `miles_business` × `us.param.mileage.business` + `parking_tolls` | dollars | i1040sc (2025) p.6, Line 9 (rate 0.70, "1,250 × 0.70 = $875"); Notice 2025-5 §3 |
| `us.schc.<n>.l10` | Commissions and fees | `exp.l10` | dollars | i1040sc (2025) p.7, Line 10 |
| `us.schc.<n>.l11` | Contract labor | `exp.l11` | dollars | i1040sc (2025) p.7, Line 11 |
| `us.schc.<n>.l12` | Depletion | `exp.l12`; nonzero → unsupported | dollars | i1040sc (2025) p.7, Line 12 |
| `us.schc.<n>.l13` | Depreciation and section 179 | `depreciation_no_4562` | dollars | i1040sc (2025) p.7, Line 13 |
| `us.schc.<n>.l14` | Employee benefit programs | `exp.l14` (never the owner's own health insurance — that is Schedule 1 line 17) | dollars | i1040sc (2025) p.7, Line 14 |
| `us.schc.<n>.l15` | Insurance (other than health) | `exp.l15` (cash method: only the part of a prepaid premium that applies to 2025) | dollars | i1040sc (2025) p.8, Line 15; Pub 334 (2025) p.15, prepaid insurance example |
| `us.schc.<n>.l16a` | Interest: mortgage | `exp.l16a` | dollars | i1040sc (2025) p.8, Lines 16a and 16b |
| `us.schc.<n>.l16b` | Interest: other | `exp.l16b` | dollars | i1040sc (2025) p.8, Lines 16a and 16b |
| `us.schc.<n>.l17` | Legal and professional services | `exp.l17` | dollars | i1040sc (2025) p.8, Line 17 |
| `us.schc.<n>.l18` | Office expense | `exp.l18` (office supplies and postage) | dollars | i1040sc (2025) p.8, Line 18 |
| `us.schc.<n>.l19` | Pension and profit-sharing plans | `exp.l19` (employees only; owner's own contributions go to Schedule 1 line 16) | dollars | i1040sc (2025) p.8, Line 19 |
| `us.schc.<n>.l20a` | Rent or lease: vehicles, machinery, equipment | `exp.l20a`; must be 0 for a vehicle using the standard mileage rate | dollars | i1040sc (2025) p.6, Line 9 ("Do not deduct ... rent or lease payments"); p.8, Lines 20a and 20b |
| `us.schc.<n>.l20b` | Rent or lease: other business property | `exp.l20b` | dollars | i1040sc (2025) p.8, Lines 20a and 20b |
| `us.schc.<n>.l21` | Repairs and maintenance | `exp.l21` | dollars | i1040sc (2025) p.8, Line 21 |
| `us.schc.<n>.l22` | Supplies | `exp.l22` | dollars | i1040sc (2025) p.8-9, Line 22 |
| `us.schc.<n>.l23` | Taxes and licenses | `exp.l23` | dollars | i1040sc (2025) p.9, Line 23 |
| `us.schc.<n>.l24a` | Travel | `exp.l24a` (no meals, no entertainment) | dollars | i1040sc (2025) p.9, Line 24a |
| `us.schc.<n>.l24b` | Deductible meals | `meals_actual` × `us.param.business_meals.rate` (50%, see Open questions) | dollars | i1040sc (2025) p.9, Line 24b ("In most cases, the percentage is 50%") |
| `us.schc.<n>.l25` | Utilities | `exp.l25` | dollars | i1040sc (2025) p.10, Line 25 |
| `us.schc.<n>.l26` | Wages (less employment credits) | `exp.l26` | dollars | i1040sc (2025) p.10, Line 26 |
| `us.schc.<n>.l27a` | Energy efficient commercial bldgs deduction | `exp.l27a`; nonzero → unsupported (Form 7205) | dollars | i1040sc (2025) p.10, Line 27a |
| `us.schc.<n>.l27b` | Other expenses (from line 48) | `l48` | dollars | f1040sc (2025) line 27b |
| `us.schc.<n>.l28` | Total expenses before home | Σ `l8`..`l27b` (lines 8-27b, incl. 16a/16b, 20a/20b, 24a/24b) | dollars | f1040sc (2025) line 28 |
| `us.schc.<n>.l29` | Tentative profit or (loss) | `l7` − `l28` | dollars | f1040sc (2025) line 29 |
| `us.schc.<n>.l30.a` | Simplified method: total sq ft of home | `home.total_sqft` when `home.method = simplified`, else blank | none | f1040sc (2025) line 30; i1040sc (2025) p.10, Line 30 TIP |
| `us.schc.<n>.l30.b` | Simplified method: sq ft used for business | `ws.sm.l2` when simplified, else blank | none | f1040sc (2025) line 30; i1040sc (2025) p.14, If you used the simplified method |
| `us.schc.<n>.ws.sm.l1` | SMW 1 Gross income limitation | All gross income from home use: `l29` (+ home-use gains, − non-home business losses from Form 8949/4797: unsupported, taken as 0) | dollars | i1040sc (2025) p.11, Instructions for the Simplified Method Worksheet, Line 1 (A-E) |
| `us.schc.<n>.ws.sm.l2` | SMW 2 Allowable square footage | min(300, ⌊ Σ_{m=1..12} min(`home.monthly_sqft[m]`, 300) / 12 ⌋) — see Open questions on rounding | none | i1040sc (2025) p.12, SMW line 2; p.13, Part-year use or area changes |
| `us.schc.<n>.ws.sm.l3a` | SMW 3a Maximum allowable amount | `us.param.home_office_simplified.rate_per_sqft` ($5) | — | i1040sc (2025) p.12, SMW line 3a |
| `us.schc.<n>.ws.sm.l3b` | SMW 3b Daycare decimal | 1.0 (daycare not exclusively used → unsupported) | — | i1040sc (2025) p.12, SMW line 3b |
| `us.schc.<n>.ws.sm.l3c` | SMW 3c | `l3a` × `l3b`, to two decimal places | cents | i1040sc (2025) p.12, SMW line 3c |
| `us.schc.<n>.ws.sm.l4` | SMW 4 | `l2` × `l3c` | cents | i1040sc (2025) p.12, SMW line 4 |
| `us.schc.<n>.ws.sm.l5` | SMW 5 Allowable expenses | max(0, min(`l1`, `l4`)) | dollars | i1040sc (2025) p.12, SMW line 5 |
| `us.schc.<n>.ws.sm.l6a` / `l6b` | SMW 6a/6b Carryover of Form 8829 unallowed expenses | Informational only; not deductible while the simplified method is used. Nonzero → info diagnostic | dollars | i1040sc (2025) p.11-12, SMW lines 6a-6b; p.13, Carryover of actual expenses from Form 8829 |
| `us.schc.<n>.l30` | Expenses for business use of home | `ws.sm.l5` if simplified; 0 if `none`; `form8829` → unsupported | dollars | i1040sc (2025) p.10 and p.14, Line 30 |
| `us.schc.<n>.l31` | Net profit or (loss) | `l29` − `l30` (for a loss see Conditions) → Schedule 1 line 3 (Σ over instances) and Schedule SE line 2 of `owner` | dollars | f1040sc (2025) line 31; i1040sc (2025) p.14, Line 31, Individuals |
| `us.schc.<n>.l32` | Investment at risk (32a / 32b) | Only when `l31` < 0: 32a if `at_risk_all`, else 32b → unsupported (Form 6198) | none | i1040sc (2025) p.14-15, Line 32 |
| `us.schc.<n>.l33`..`l41` | Part III inventory lines | Unsupported (blank) | — | i1040sc (2025) p.15, Part III |
| `us.schc.<n>.l42` | Cost of goods sold | `cogs_entered` (see Conditions); 0 for services | dollars | f1040sc (2025) line 42 |
| `us.schc.<n>.l43` | Vehicle placed in service | `vehicle.0.placed_in_service` (more vehicles: attached statement with the same items) | none | f1040sc (2025) line 43; i1040sc (2025) p.7, Information on your vehicle |
| `us.schc.<n>.l44a` / `l44b` / `l44c` | Miles: business / commuting / other | `vehicle.0.miles_business` / `miles_commuting` / `miles_other` | none | f1040sc (2025) line 44; i1040sc (2025) p.15-16, Line 44b |
| `us.schc.<n>.l45`..`l47b` | Vehicle yes/no questions | from `vehicle.0.*` answers | none | f1040sc (2025) lines 45-47b; i1040sc (2025) p.16, Line 47 |
| `us.schc.<n>.l48` | Total other expenses | Σ `other_expenses[].amount`; each listed by type on the Part V rows | dollars | i1040sc (2025) p.16, Part V, Line 48 |
| `us.sch1.l3` | Schedule 1 business income or (loss) | Σ over all instances of `us.schc.<n>.l31` | dollars | i1040gi (2025) p.89, Line 3 |

## Conditions and edge cases

### Who uses this schedule
- An activity is a business if the primary purpose is income or profit and it is carried on with
  continuity and regularity; a hobby is reported on Schedule 1 line 8j instead (out of scope here)
  — i1040sc (2025) p.2, General Instructions.
- One Schedule C per business; a home used for more than one business needs a separate Schedule C
  per business — i1040sc (2025) p.3, Line A; p.13, CAUTION.
- Spouses who jointly own and run a business are partners (Form 1065) unless they elect a qualified
  joint venture or hold it as community property and treat it as a sole proprietorship —
  i1040sc (2025) p.2-3. Phase 1 supports only a business owned by one spouse; QJV → unsupported.
  Community property businesses (CA): the whole business is reported on one spouse's Schedule C
  — i1040sc (2025) p.3, Community Income.

### Income mapping (1099-NEC, 1099-K, unreported receipts)
- Line 1 must include amounts properly shown on Forms 1099-NEC; if the total of 1099-NEC box 1 is
  more than line 1, attach a statement explaining the difference — i1040sc (2025) p.5, Line 1.
  Engine: if `l1` < Σ 1099-NEC box 1 for this instance, emit a warning requiring an explanation
  statement (and do not silently reduce).
- A Form 1099-K shows total reportable payment transactions; this "may not be the amount you
  should report as income": it may omit receipts and may include non-receipts such as sales tax —
  Pub 334 (2025) p.21. Hence `not_receipts` is a separate, user-entered reduction.
- 1099-K amounts included in error or for personal items sold at a loss go in the entry space at
  the top of Schedule 1, not on Schedule C — i1040gi (2025) p.88, Form(s) 1099-K. Engine: a 1099-K
  is assigned either to a Schedule C instance or to that Schedule 1 entry, never both.
- All business income must be reported even if no Form 1099 was issued — i1040sc (2025) p.5,
  Part I; Pub 334 (2025) p.21, Kinds of Income (`other_receipts`).
- Cash method: income is reported when actually or constructively received — i1040sc (2025) p.4,
  Line F; e.g. a check received December 30, 2025 is 2025 income even if deposited in 2026 —
  Pub 334 (2025) p.15.
- 1099-K reporting threshold for 2025 is again more than $20,000 and more than 200 transactions
  (P.L. 119-21 §70432, effective for calendar years beginning after December 31, 2024;
  i1040gi (2025) p.7 and p.88). This changes who receives a 1099-K, not what is income.

### Expenses
- Car and truck (line 9). Standard mileage rate only if the vehicle is owned and the standard rate
  was used in its first year in service, or it is leased and the standard rate is used for the
  whole lease; not with five or more vehicles used simultaneously. Under the standard rate,
  depreciation, lease payments and operating costs are not deducted separately; parking and tolls
  are added — i1040sc (2025) p.6, Line 9. Engine: if `used_actual_first_year`, or 5+ vehicles,
  → unsupported (actual expenses).
- Business vehicle loan interest claimed on Schedule 1-A for personal use can't also be deducted on
  Schedule C — i1040sc (2025) p.6-7, CAUTION (cross-check with sch1a.md).
- Part IV is completed when claiming the standard mileage rate and Form 4562 is not otherwise
  required; for more than one vehicle attach a statement with the Part IV items for each additional
  vehicle — i1040sc (2025) p.7, Information on your vehicle.
- Commuting is not business mileage; travel from a home that is the principal place of business to
  another work location in the same business is not commuting — i1040sc (2025) p.15-16, Line 44b.
- Meals: deductible percentage "in most cases" 50%; entertainment is never deductible —
  i1040sc (2025) p.9, Line 24b. The exceptions to 50% are not modeled (see Open questions).
- Depreciation (line 13). Form 4562 is required for property placed in service in 2025, any
  listed property, or a section 179 deduction — i1040sc (2025) p.7, Line 13. Any of these →
  unsupported. Supported only: a carried-in depreciation figure for pre-2025, non-listed property
  (user-supplied from prior-year records; this program does not compute it). Musical instruments
  and audio equipment used for lessons may be "listed property" (photographic, phonographic,
  communication, video recording equipment) unless used exclusively in the business —
  i1040sc (2025) p.7, Listed property and Exception; the engine asks.
- Owner's own health insurance is not a Schedule C expense (Schedule 1 line 17 / f7206.md); the
  owner's own retirement contributions go to Schedule 1 line 16 — i1040sc (2025) p.7, Line 14;
  p.8, Line 19.
- Part V may not include equipment or furniture cost, improvements, personal expenses, charitable
  contributions, or government fines — i1040sc (2025) p.16, Line 48.
- Business interest limitation (Form 8990) does not apply to a small business taxpayer —
  i1040sc (2025) p.8; a small business taxpayer has average annual gross receipts of $31 million or
  less for the 3 prior years and is not a tax shelter — i1040sc (2025) p.15. Engine: assume small
  business taxpayer; if the user says otherwise → unsupported.

### Home office (simplified method)
- Rate $5 per square foot, at most 300 square feet, area used regularly and exclusively for
  business; not for rental use; election made each year on a timely original return and is
  irrevocable for that year — i1040sc (2025) p.10, Simplified method.
- Simplified method for only one home per business; another home needs Form 8829 (unsupported) —
  i1040sc (2025) p.10 and p.13.
- Part-year use or area change: average monthly allowable square footage = Σ monthly sq ft (each
  month capped at 300, and 0 if used fewer than 15 days that month) / 12 — i1040sc (2025) p.13.
- Gross income limitation: deduction can't exceed gross income from the home business use minus
  business deductions unrelated to the home; the excess is lost (no carryover) —
  i1040sc (2025) p.13, Gross income limitation. Line 5 "If zero or less, enter -0-".
- No depreciation of the home while using the simplified method (deemed zero); equipment and
  furniture depreciation still allowed — i1040sc (2025) p.13, Depreciation of home.
- If itemizing, mortgage interest and real estate taxes are deducted in full on Schedule A as if
  the home had no business use — i1040sc (2025) p.14.
- Earlier-year Form 8829 carryovers can't be used while on the simplified method —
  i1040sc (2025) p.13.
- Only some income from the home location (more than one place of business): line 1 of the
  worksheet needs an allocation of gross income by location — i1040sc (2025) p.11. Engine:
  ask "is all gross income from this business earned using the home office?"; if no → unsupported.

### Net loss
- Before entering a loss on line 31, apply the at-risk rules and passive activity loss rules —
  i1040sc (2025) p.14, Line 31. Line 32 is not needed if line 7 > line 28 + line 30 —
  i1040sc (2025) p.14, Line 32 TIP.
- Supported: loss with line G "Yes" and box 32a ("All investment is at risk"): loss is not reduced
  by either rule — i1040sc (2025) p.15, All investment is at risk.
- Unsupported: box 32b (Form 6198), line G "No" (Form 8582), prior-year unallowed passive losses
  ("PAL") — i1040sc (2025) p.14-15.
- A loss may be an excess business loss (Form 461) — i1040sc (2025) p.14, CAUTION. Unsupported
  when the combined business loss exceeds the excess business loss threshold (Rev. Proc. 2024-40
  §2.32); parameter not yet in params.toml (see Open questions).

### Inventory / COGS
- A small business taxpayer may choose not to keep an inventory and treat inventory as
  non-incidental materials and supplies (deducted when first used or consumed) — i1040sc (2025)
  p.15, Exception for small business taxpayers. Phase 1: a services business (Part III blank,
  `l4` = 0). If the user reports goods sold, Part III is unsupported; the engine emits an
  unsupported diagnostic rather than computing lines 35-41.

### Downstream
- `l31` (profit or loss) → Schedule 1 line 3 and Schedule SE line 2; is earned income for the EIC
  (use EIC Worksheet B) — i1040sc (2025) p.14, Line 31 (Individuals; Earned income credit).
- Qualified business income for Form 8995 — i1040sc (2025) p.5, TIP; see f8995.md.
- Net profit also bounds the self-employed health insurance deduction — see f7206.md.

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| i1040sc (2025) p.6, Line 9 | 1,250 business miles, standard mileage rate, no parking/tolls | `l9` = 875 |
| i1040sc (2025) p.13, Shared use | Roommates share 100 of 300 / 200 sq ft, split evenly | first claims 250 sq ft, second 150 sq ft (`ws.sm.l2`) |
| i1040sc (2025) p.13, Example 1 (Finley) | Calendar year; starts July 20 using 400 sq ft through year end (July < 15 days → 0; Aug-Dec capped at 300) | `ws.sm.l2` = 125 |
| i1040sc (2025) p.13, Example 2 (Riley) | Starts April 20 with 100 sq ft (April < 15 days → 0); from Aug 5 uses 350 sq ft | `ws.sm.l2` = 150 ((100×3 + 300×5)/12) |
| i1040sc (2025) p.13, Example 3 (Carter) | 300 sq ft Jan 1-Jul 16 in old home (July counts: ≥ 15 days), then moves | old home `ws.sm.l2` = 175 (300×7/12); new home needs Form 8829 → unsupported diagnostic |
| i1040sc (2025) p.12, Daycare Facility Worksheet example | 250 days × 12 h + 50 Saturdays × 8 h | DFW line 1 = 3,400 hours (unsupported path; keep as a parser test only) |
| Pub 334 (2025) p.15, cash-method receipts | Check received Dec 30, 2025, deposited Jan 3, 2026, $500 | included in 2025 `other_receipts` (`l1` includes 500) |
| Pub 334 (2025) p.15, prepaid insurance | $1,000 paid in 2025 for a 1-year policy beginning July 1 | 2025 deduction `l15` = 500 |
| Pub 334 (2025) p.36, vehicle business-use share | 20,000 total miles, 16,000 business | business share 80% (actual-expense method → unsupported; used only to test the business-use ratio helper) |
| Pub 334 (2025) p.40, taxes on a car | $280 of tag, sticker and property taxes, 70% business use, actual expenses | $196 deductible (actual-expense method → unsupported; ratio helper test only) |
| Synthetic (music teacher; all rules cited above) | 1099-NEC box 1 = 6,000; 1099-K box 1a = 4,250 of which 250 not receipts; cash 1,500; supplies 400; advertising 200; 1,000 business miles; home 1,500 sq ft, 120 sq ft all year | `l1` = 11,500; `l7` = 11,500; `l9` = 700; `l28` = 1,300; `l29` = 10,200; `ws.sm.l2` = 120; `ws.sm.l4` = 600; `l30` = 600; `l31` = 9,600 |

## Changes from prior year

- Business standard mileage rate 70 cents/mile for 2025 — i1040sc (2025) p.1, What's New;
  Notice 2025-5 §3.
- Energy efficient commercial buildings deduction now on line 27a; other expenses (line 48) now on
  line 27b — i1040sc (2025) p.1, What's New (the form's line 27b replaces the old line 27a).
- 100% bonus depreciation for certain property acquired and placed in service after January 19,
  2025; section 179 limit $2.5 million / $4 million phase-out; domestic R&E expensing — i1040sc
  (2025) p.1, What's New (P.L. 119-21). All Form 4562 territory → unsupported here.
- 1099-K threshold restored to more than $20,000 and 200 transactions — P.L. 119-21 §70432;
  i1040gi (2025) p.7.
- New Schedule 1-A car loan interest deduction interacts with line 9 / 16b for mixed-use
  vehicles — i1040sc (2025) p.6-8, CAUTION notes.

## Open questions

1. **Parameter `home_office_simplified.rate_per_sqft` ($5) and `max_sqft` (300)** are not in
   `crates/t4a-fed-2025/params.toml`. Source: i1040sc (2025) p.10 and p.12 SMW lines 2-3a. Add as
   `[home_office_simplified]`.
2. **Parameter `business_meals.rate` (50%)** missing from params.toml. Source: i1040sc (2025)
   p.9, Line 24b. The instructions say "In most cases"; the exceptions are in Pub 463 (not
   registered). Phase 1: 50% only; any other percentage → unsupported.
3. **Mileage rate exists**: `us.param.mileage.business` = 0.70 (params.toml `[mileage]`). Line 9
   multiplies a mile count by a dollar rate — needs a Money × integer helper; no float.
4. **Excess business loss threshold** (Form 461; Rev. Proc. 2024-40 §2.32) is not in
   params.toml. Only needed to detect the unsupported case.
5. **Rounding of average square footage.** i1040sc (2025) p.13 examples all divide evenly; the
   instructions do not say whether to round or truncate a fractional average. Proposed: keep the
   exact rational through SMW line 4 and round line 5 to dollars. Unresolved — needs a source.
6. **Fact ids for 1099 documents.** The model derives `us.<kind>.<n>.box<key>` from the document
   kind (crates/t4a-model/src/document.rs), so kinds `1099-nec` / `1099-k` give
   `us.1099-nec.0.box1`. sch1.md writes `us.1099g.*` (no hyphen). One spelling must be chosen
   repo-wide before implementation.
7. **Existing sch1.md uses non-line fact ids** (`us.schc.net_profit_loss`, `us.schse.deductible_part`)
   and cites Schedule 1 line 15 at "p.95"; the Line 15 instruction is on i1040gi (2025) p.93, and
   Line 3 on p.89. The sch1 spec should reference `us.schc.<n>.l31` and `us.schse.<owner>.l13`.
8. **Statutory employee** Schedule C (W-2 box 13 checked) must be a separate Schedule C and is
   excluded from Schedule SE — i1040sc (2025) p.5 and p.14. Left unsupported in phase 1.
9. **Verification audit:** Verified all line citations, formula logic, .70 mileage rate (Notice 2025-5 §3), and worked examples (Finley, Riley, Carter, Daycare, Pub 334 prepaid insurance and vehicle share) against cached sources.

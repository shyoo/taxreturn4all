# Source document: Form 1099-INT — TY2025

| | |
|---|---|
| Form | `doc-1099-int` |
| Sources | `irs.f1099int.2024`, `irs.i1040sb.2025`, `irs.i1040sd.2025`, `irs.i8949.2025`, `irs.p550.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex independent implementation pass, 2026-10-21: all listed boxes checked against cached January 2024 recipient instructions pp.5,7 and Schedule B 2025 pp.1–3; listed Pub 550 example pages checked. State calculations and unsupported security histories are not certified. |
| Scope | Partially supported; explicit unsupported gates below |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-int.*.box1` | Money | Interest income | irs.f1099int.2024, PDF p.5, box 1 |
| `us.1099-int.*.box2` | Money | Early withdrawal penalty | irs.f1099int.2024, PDF p.5, box 2 |
| `us.1099-int.*.box3` | Money | US Savings Bonds and Treasury interest | irs.f1099int.2024, PDF p.5, box 3 |
| `us.1099-int.*.box4` | Money | Federal income tax withheld | irs.f1099int.2024, PDF p.5, box 4 |
| `us.1099-int.*.box5` | Money | Investment expenses | irs.f1099int.2024, PDF p.5, box 5 |
| `us.1099-int.*.box6` | Money | Foreign tax paid | irs.f1099int.2024, PDF p.5, box 6 |
| `us.1099-int.*.box7` | Text | Foreign country or US territory | irs.f1099int.2024, PDF p.5, box 7 |
| `us.1099-int.*.box8` | Money | Tax-exempt interest | irs.f1099int.2024, PDF p.5, box 8 |
| `us.1099-int.*.box9` | Money | Specified private activity bond interest | irs.f1099int.2024, PDF p.5, box 9 |
| `us.1099-int.*.box10` | Money | Market discount | irs.f1099int.2024, PDF p.5, box 10 |
| `us.1099-int.*.box11` | Money | Bond premium | irs.f1099int.2024, PDF p.7, box 11 |
| `us.1099-int.*.box12` | Money | Treasury bond premium | irs.f1099int.2024, PDF p.7, box 12 |
| `us.1099-int.*.box13` | Money | Tax-exempt bond premium | irs.f1099int.2024, PDF p.7, box 13 |
| `us.1099-int.*.box14` | Text | Tax-exempt and tax credit bond CUSIP | irs.f1099int.2024, PDF p.7, box 14 |
| `us.1099-int.*.box15` | Text | State | irs.f1099int.2024, PDF p.7, box 15 |
| `us.1099-int.*.box16` | Text | State identification number | irs.f1099int.2024, PDF p.7, box 16 |
| `us.1099-int.*.box17` | Money | State tax withheld | irs.f1099int.2024, PDF p.7, box 17 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.1099-int.*.box1` | Interest income | Taxable stated interest → `us.schb.l1`; never include box 3 again | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 1 |
| `us.1099-int.*.box2` | Early withdrawal penalty | → `us.sch1.l18`, independently of interest income | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 2 |
| `us.1099-int.*.box3` | US Savings Bonds and Treasury interest | → `us.schb.l1`; retain US-government classification for state return; Form 8815 exclusion unsupported | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 3 |
| `us.1099-int.*.box4` | Federal income tax withheld | → `us.f1040.l25b` | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 4 |
| `us.1099-int.*.box5` | Investment expenses | Already included in box 1; no deduction; REMIC situation unsupported | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 5 |
| `us.1099-int.*.box6` | Foreign tax paid | → foreign-tax-credit eligibility or Schedule A foreign-income-tax deduction election; never both | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 6 |
| `us.1099-int.*.box7` | Foreign country or US territory | Metadata for foreign tax in box 6 | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 7 |
| `us.1099-int.*.box8` | Tax-exempt interest | Net after applicable premium → `us.f1040.l2a`, outside Schedule B | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 8 |
| `us.1099-int.*.box9` | Specified private activity bond interest | Subset of box 8 → `us.f6251.l2g`; do not add to box 8 | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 9 |
| `us.1099-int.*.box10` | Market discount | Current-inclusion election amount → taxable Schedule B interest, even for tax-exempt bond; require election evidence | retain cents; dollars at destination | irs.f1099int.2024, PDF p.5, box 10 |
| `us.1099-int.*.box11` | Bond premium | Offset matching taxable box 1 interest if gross-reported; no second subtraction if payer reported net | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 11 |
| `us.1099-int.*.box12` | Treasury bond premium | Offset matching gross box 3 interest, retain Treasury classification | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 12 |
| `us.1099-int.*.box13` | Tax-exempt bond premium | Offset matching gross tax-exempt interest; excess is nondeductible, not negative taxable interest | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 13 |
| `us.1099-int.*.box14` | Tax-exempt and tax credit bond CUSIP | Identification only; associate security-level premium and interest | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 14 |
| `us.1099-int.*.box15` | State | State withholding jurisdiction, repeated rows retained separately | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 15 |
| `us.1099-int.*.box16` | State identification number | Local PII metadata; no federal income line | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 16 |
| `us.1099-int.*.box17` | State tax withheld | → state payment facts and Schedule A income-tax election inputs | retain cents; dollars at destination | irs.f1099int.2024, PDF p.7, box 17 |

## Conditions and edge cases

Previously taxed savings-bond interest must be excluded from the current amount through a separately labeled U.S. Savings Bond Interest Previously Reported subtraction, supported by prior inclusion records; never remove all box 3 interest merely because some was previously taxed. Retirement-plan distributed bonds and inherited-bond determinations remain unsupported pending their history workflow (irs.p550.2025 pp.25–26).

Each document instance replaces `*` with its zero-based index `n` (e.g. `us.1099-int.0.box1`); keep taxpayer/spouse ownership. Preserve corrected status and supersede the original, never add both. Identity, payer TIN, recipient TIN, address and account data remain local PII; only synthetic data may be fixtures. Retain the calendar year, payer label, FATCA checkbox and account association as document metadata; a FATCA flag requires review for unsupported Form 8938. Consolidated statements must be split into logical INT/OID/DIV/B documents and transactions without adding summary totals again. (Forms Copy B, PDF pp.4–5.)

Taxable premium greater than interest, tax-credit bonds/Form 8912, REMICs, nominee reporting, foreign-account filings and Form 8815 are unsupported. Gross/net reporting must be explicit per security before offsetting premium (Copy B instructions PDF pp.5,7; i1040sb (2025) p.2).

## Worked examples (become tests)

Publication expected amounts below preserve cents before destination-line rounding. An example marked unsupported is a diagnostic test, not a promise of supported computation; its IRS numeric result is retained for a later implementation.

| Source | Inputs | Expected |
|---|---|---|
| irs.p550.2025 p.6, joint-account example | Spouses own joint money-market income equally under state law and file separately | Each reports half; ownership allocation must precede Schedule B totals |
| irs.p550.2025 p.8, financed-CD example | $10,000 CD funded with $5,000 borrowing; interest earned575, loan interest310; net cash265 | Report575 interest; separate310 investment-interest deduction subject to limit, never net interest income |
| irs.p550.2025 p.8, account-opening gift | Deposit800; cash interest20; calculator value15 | Form1099-INT/interest income35 |
| irs.p550.2025 p.8, frozen deposit | 100 interest credited, only80 withdrawable at year end | Taxable80 now;20 when withdrawable; unsupported frozen-deposit adjustment until withdrawal evidence workflow |
| irs.p550.2025 p.12, divorce transfer | Sole-funded SeriesEE bonds, deferred reporting, transferred to former spouse | Transferor reports accrued interest through transfer; recipient reports later accrual; unsupported divorce-bond computation |
| irs.p550.2025 p.12, reissue Example1 | Spouses equally funded1000 SeriesEE bond, reissued as separate500 bonds | Neither reports pre-reissue interest then; unsupported reissue workflow |
| irs.p550.2025 p.12, reissue Example2 | Taxpayer solely funded1000 jointly titled SeriesEE bond, reissued as separate500 bonds | Taxpayer reports half accrued interest at reissue; unsupported reissue workflow |
| irs.p550.2025 p.13, inheritance Examples1–2 | Inherited1000 bond originally500; accrued200 at death; redeemed1000 | If executor did not report200, beneficiary interest500; if executor reported200, beneficiary interest300; unsupported inheritance determination without records |
| irs.p550.2025 p.13, inheritance Example3 | Same inherited bond; beneficiary elects annual reporting | Include all previously unreported bond accrual, including200 inherited accrual; unsupported election computation |
| irs.p550.2025 p.13, inheritance Example4 | Inherited SeriesHH received in exchange for deferred-interest SeriesEE | Unreported EE interest plus unpaid accrued HH interest is income in respect of decedent; unsupported |
| irs.p550.2025 p.14, SeriesEE/HH exchange | EE original cost2200, redemption value2723, exchanged for2500 HH plus223 cash | 223 taxable at exchange;300 deferred until HH redemption/maturity; unsupported exchange-history computation |
| irs.p550.2025 p.15, education exclusion | Bond cost5000, redeemed6148 including1148 interest; qualified tuition4000 | Exclusion746.90 before whole-dollar line rounding; Form8815 unsupported |
| irs.p550.2025 pp.23–24, cash-method note | Loan2000 at4% compounded annually Aug2023–Aug2025, received2163.20 | 2025 taxable interest163.20 |
| irs.p550.2025 p.24, accrual-method alternative | Same loan but accrual method | Interest2023=26.67;2024=81.06;2025=55.47; unsupported accrual-method return |
| irs.p550.2025 pp.25–26, previously reported Example1 | Savings bond cost500, redeemed913.60; reported1099 interest413.60, prior annual inclusion406.40 | ScheduleB subtraction406.40 and taxable2025 interest7.20; require verified prior inclusion records |
| irs.p550.2025 p.26, previously reported Example2 | Inherited bond reported interest500; executor already included200; other bank interest300 | ScheduleB gross800, prior-reported adjustment200, line2=600 |
| irs.p550.2025 p.26, retirement-plan bond worksheet example | Historical2024 redemption88.16; value taxed at2021 distribution81.72;1099 interest38.16 | WorksheetA88.16,B81.72,C6.44,D38.16,E31.72; taxable6.44. Source example is2024, not a TY2025 filing fixture; retirement-bond adjustment unsupported |
| irs.p550.2025 p.27, nominee example | Joint sibling account1500 interest; sibling contributed30% | 450 nominee subtraction; taxpayer1050; nominee information-return workflow unsupported |
| irs.p550.2025 p.49, premium amortization | Taxable bond bought110000; maturity principal100000; annual stated interest10000; yield8.07439%; first period endsFeb2025 | Yield accrual8881.83; premium amortization1118.17. Accept supported broker gross/premium inputs; independent constant-yield computation unsupported |

## Changes from prior year

Form 1099-INT (Rev. January 2024) is the edition actually retrieved. Continuous-use January 2024 revision has a calendar-year field; accept only year 2025, rather than infer the tax year from the revision.

## Open questions

Verification corrections and implementation: Schedule B's cited threshold is now registered. Box 1 excludes box 3; box 9 is a subset of box 8, never extra tax-exempt income. Boxes 11/12/13 offset their associated gross interest only: `is_interest_net_of_premium` prevents a repeated subtraction and taxable offsets also require `is_amortization_elected`. Box 10 requires `is_market_discount_elected`. `previously_reported_interest` with `has_verified_prior_inclusion` handles Pub 550 pp.25–26 examples; destination lines round after subtraction. Ordinary box mappings require no additional arithmetic constants.

Remaining unsupported: box 5 REMIC; box 6 foreign credit/deduction selection; FATCA/foreign filing; accrued-interest/frozen-deposit/nominee workflows; noncovered or independent premium computation; excess taxable premium; and historical divorce, reissue, inherited-bond election and plan-distributed bond determination. The `us.investment.has_*` boundary flags in schb.md identify those situations. Tests cover the cited supported CD, gift, cash note, previously reported and broker-premium examples and diagnostics for the unsupported history classes. State boxes are retained as inputs, not computed federal income. See schb.md for aggregate normalization and remaining workflows.

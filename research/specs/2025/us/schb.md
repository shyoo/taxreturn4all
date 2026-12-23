# Schedule B — Interest and Ordinary Dividends — TY2025

| | |
|---|---|
| Form | `schb` |
| Sources | `irs.blank.f1040sb.2025`, `irs.i1040sb.2025`, `irs.p550.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex independent implementation pass, 2026-10-21: checked all monetary lines and filing triggers against cached 2025 Schedule B p.1/i1040sb pp.1–3; checked the listed Pub 550 example pages (6,8,12–15,23–29,49). Foreign legal filing determinations remain unsupported. |
| Scope | Partially supported: domestic interest/dividends; Part III line 7a/7b decided from per-account facts by [fbar.md](fbar.md) (2026-11-01); unsupported foreign trusts (line 8), FBAR Parts III-V entries, Form 8938 and specialty bond calculations |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-int.*.box1` / `.box3` | Money | Taxable interest, separate Treasury/savings-bond portion | irs.i1040sb.2025 p.1, line 1 |
| `us.1099-oid.*.box1` / `.box2` / `.box8` | Money | Taxable OID and periodic interest after supported adjustments | irs.i1040sb.2025 pp.1–2 |
| `us.1099-div.*.box1a` | Money | Ordinary dividends; qualified portion remains included | irs.i1040sb.2025 p.2, line 5 |
| `us.investment.adjustments.*` | Money + classification | Nominee, accrued-interest, OID and premium subtraction records, preserving payer gross/net reporting | irs.i1040sb.2025 pp.1–2 |
| `us.foreign_account.*.*`, `us.foreign.<person>.is_us_person`, `us.foreign.has_accounts` | Per-account facts (see fbar.md) | Financial interest/signature authority per account; the FBAR determination is computed, not entered | irs.i1040sb.2025 pp.2–3; fbar.md |
| `us.foreign.has_trust` | Boolean | Foreign trust distribution, grantor or transferor | irs.i1040sb.2025 p.3 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.schb.l1` | List name of payer | Payer-level taxable interest, including taxable market discount. List seller-financed personal-residence mortgage first; gross subtotal less documented Nominee Distribution, Accrued Interest, OID Adjustment or ABP Adjustment entries. Never subtract premium already netted by payer. Exclude tax-exempt interest. | dollars | irs.i1040sb.2025 pp.1–2, line 1 |
| `us.schb.l2` | Add line 1 | Sum line 1 amounts after supported subtractions | dollars | irs.blank.f1040sb.2025 p.1, line 2; irs.i1040sb.2025 pp.1–2 |
| `us.schb.l3` | Excludable savings bond interest | Form 8815 amount; unsupported if requested, never guess an exclusion | dollars | irs.i1040sb.2025 p.2, line 3 |
| `us.schb.l4` | Taxable interest | `us.schb.l2` − `us.schb.l3` → `us.f1040.l2b` | dollars | irs.blank.f1040sb.2025 p.1, line 4 |
| `us.schb.l5` | List ordinary dividend payers | Sum box 1a per payer, including qualified portion; nominee subtotal/subtraction only with required reporting workflow | dollars | irs.i1040sb.2025 p.2, line 5 |
| `us.schb.l6` | Ordinary dividends | Sum line 5 after nominee adjustments → `us.f1040.l3b` | dollars | irs.blank.f1040sb.2025 p.1, line 6 |
| `us.schb.l7a.account` | Line 7a Question 1 | Yes if any foreign account of a person on this return (both spouses on MFJ) exists or `us.foreign.has_accounts`, even when no FBAR is required and ignoring signature-authority exceptions. `has_accounts` with no account details is an Error asking for them | — | irs.i1040sb.2025 p.2, Question 1; fbar.md |
| `us.schb.l7a.fbar` | Line 7a Question 2 | Only after a Yes to Question 1: Yes if `us.fbar.taxpayer.required` (or, on MFJ, `us.fbar.spouse.required`); No if none is required; absent while undecided. Replaces the hand-entered `us.foreign.is_fbar_required` | — | irs.i1040sb.2025 p.3, Question 2; fbar.md |
| `us.schb.l7b` | Foreign country names | When Question 2 is Yes: country names of the reportable accounts of each required filer on this return, in account order without repeats; printed over `us.schb.l7b.countries.0/1`, and a longer list (statement) is unsupported. The FBAR is filed separately at BSA E-Filing and never attached | — | irs.i1040sb.2025 p.3, line 7b; fbar.md |
| `us.schb.l7a.yes/.no`, `us.schb.l7a.fbar.yes/.no`, `us.schb.l8.yes/.no` | Part III checkboxes | Checked only when `us.schb.part3_required` and the answer matches; Question 2 only after Question 1 is Yes | — | irs.blank.f1040sb.2025 p.1 |
| `us.schb.l8` | Foreign trust | Trust distribution/grantor/transferor answer; affirmative triggers unsupported Form 3520/3520-A review | — | irs.i1040sb.2025 p.3, line 8 |

## Conditions and edge cases

Previously taxed savings-bond interest must be excluded from the current amount through a separately labeled U.S. Savings Bond Interest Previously Reported subtraction, supported by prior inclusion records; never remove all box 3 interest merely because some was previously taxed. Retirement-plan distributed bonds and inherited-bond determinations remain unsupported pending their history workflow (irs.p550.2025 pp.25–26).

File Schedule B when taxable interest OR ordinary dividends exceed $1,500, or any other filing trigger in the instructions applies (seller financing, accrued bond interest, reduced OID/premium, savings-bond exclusion, nominee, foreign account/trust). Complete Part III if either income exceeds $1,500 or foreign account/trust applies. Never test only their combined total (irs.i1040sb.2025 p.1; irs.blank.f1040sb.2025 p.1).

Tax-exempt interest, net applicable premium, and exempt-interest dividends go directly to 1040 line 2a; private-activity component is a subset for AMT. Market discount on tax-exempt debt remains taxable (irs.i1040sb.2025 pp.1–2).

Unsupported: Form 8815, nominees requiring information returns, foreign trust filings (line 8, Forms 3520/3520-A), FBAR Parts III-V entries and the other FBAR boundaries listed in fbar.md, Form 5471, Form 8938 (screened by fbar.md; may-be-required is Unsupported `us.f8938`), REMIC, contingent-payment/stripped debt, noncovered OID calculations, excess taxable premium and unsupported debt elections. Collect rather than silently ignore such facts (irs.i1040sb.2025 pp.1–3).

## Worked examples (become tests)

Publication expected amounts below preserve cents before destination-line rounding. An example marked unsupported is a diagnostic test, not a promise of supported computation; its IRS numeric result is retained for a later implementation.

| Source | Inputs | Expected |
|---|---|---|
| irs.p550.2025 pp.28–29, qualified-dividend Examples 1–3 | See doc-1099-div.md: $500 ordinary/$500 reported qualified with short holding; long-holding alternative; $1,000 mutual-fund ordinary/$200 reported qualified with short holding | Schedule B ordinary dividends remain $500, $500 and $1,000 respectively; qualified amounts $0, $500 and $0 go separately to 1040 line 3a |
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

The retrieved form and instructions explicitly print 2025 (irs.blank.f1040sb.2025 p.1; irs.i1040sb.2025 p.1). Prior-year comparison is unverified; no invented legislative change.

## Open questions

Verification corrections: the box-aggregation shorthand must branch Form 1099-OID box 2 to tax-exempt income when box 11 is present (Copy B recipient instructions pp.5,7), and subtract acquisition premium from the associated OID rather than periodic interest. Those branches are implemented; mixed taxable/exempt securities must be split before entry. Schedule B's $1,500 test applies to each income separately, never their combined total. `Params.schedule_b.filing_threshold` now stores the cited amount.

Implementation: `schb.rs` computes lines 1–6, separate foreign-account/FBAR/trust answers, `required` and `part3_required`, and normalized exempt/qualified income for Form 1040. Per-document `is_interest_net_of_premium` and OID `is_oid_net_of_premium` prevent double subtraction. Nonnet taxable amortization requires `is_amortization_elected`; market discount requires `is_market_discount_elected`. Previously reported interest requires `has_verified_prior_inclusion`. Qualified dividends use factual `nonqualified_amount`; the engine does not infer stock holding dates. Tests retain the publication's cents until whole-dollar destination rounding.

Remaining unsupported situations: Form 8815; foreign tax credit/deduction selection; foreign trusts and their filings; the FBAR boundaries in fbar.md (Parts III-V, entities, unknown values, Form 8938); nominee and seller-financing identity/reporting workflows; accrued-interest and frozen-deposit corrections; dividend return-of-capital basis; bond divorce/reissue/inheritance/elections/retirement-distribution histories; noncovered, contingent, stripped and REMIC debt; TIPS deflation and excess taxable premium; independent constant-yield computation. Use `us.investment.has_nominee`, `.has_frozen_deposit`, `.has_bond_history`, `.has_specialty_debt`, `.has_education_exclusion`, `.has_accrued_interest_adjustment`, `.has_seller_financing`, or `us.foreign.has_trust` to obtain explicit unsupported diagnostics. `us.foreign.has_accounts` is no longer a blanket boundary: foreign accounts are entered per account and decided by fbar.md, and a bare Yes without details is an Error asking for them. Numeric publication examples for those histories remain future computation coverage; current tests assert their boundary diagnostics. Source pages contain additional examples outside these specified boxes; this review does not certify all of Pub 550.

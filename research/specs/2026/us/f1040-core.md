# Federal Form 1040 Core Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `f1040` (core return and schedules/worksheets: `sch1`, `sch1a`, `sch2`, `sch3`, `schb`, `schc`, `schd`, `schse`, `f8812`, `f8880`, `f8889`, `f6251`, `f8959`, `f8960`, `f8995`, plus `std-deduction`, `tax-computation`, `eic`, `ss-benefits`, `ira-deduction`, `student-loan-interest`, `educator-expenses`) |
| Sources | **2026 Primary:** `irs.rp-25-32.2025`, `irs.rp-25-19.2025`, `irs.n-25-67.2025`, `irs.f1040es.2026`, `irs.p505.2026`, `congress.pl119-21.2025`, `congress.usc26.2026`<br>**Structural / Unchanged-Baseline Forms (2025 forms/publications pending 2026 final releases):** `irs.f1040.2025`, `irs.i1040gi.2025`, `irs.f1040s1.2025`, `irs.f1040s1a.2025`, `irs.f1040s2.2025`, `irs.f1040s3.2025`, `irs.f1040s8.2025`, `irs.i1040s8.2025`, `irs.f1040sse.2025`, `irs.i1040sse.2025`, `irs.i1040sb.2025`, `irs.i1040sc.2025`, `irs.i1040sd.2025`, `irs.f6251.2025`, `irs.i6251.2025`, `irs.f8880.2025`, `irs.i8889.2025`, `irs.i8959.2025`, `irs.i8960.2025`, `irs.i8995.2025`, `irs.i8995a.2025`, `irs.p501.2025`, `irs.p526.2025`, `irs.p590a.2025`, `irs.p596.2025`, `irs.p915.2025`, `irs.p969.2025`, `irs.p970.2025`<br>**Unsupported-Boundary References:** `irs.i1040sca.2025`, `irs.f2441.2025`, `irs.i2441.2025`, `irs.f4562.2025`, `irs.i4562.2025`, `irs.f1040se.2025`, `irs.i1040se.2025`, `irs.f8582.2025`, `irs.i8582.2025`, `irs.f2210.2025`, `irs.i2210.2025`, `irs.f8283.2025`, `irs.i8283.2025`, `irs.f8863.2025`, `irs.i8863.2025`, `irs.i8615.2025`, `irs.n-25-05.2025` (cited only to document absence of any 2026 standard mileage notice) |
| Author | Antigravity (Subagent) |
| Verifier | verified (independent review, 2026-11-23) |
| Scope | partially supported (explicit boundaries below) |

---

## Release & Pre-Filing Readiness Note (Tax Year 2026)

1. **Primary TY2026 Authority Coverage:** All TY2026 dollar amounts, bracket boundaries, phaseout thresholds, statutory caps, and effective dates in this spec are verified directly from cached primary TY2026 documents (`irs.rp-25-32.2025`, `irs.rp-25-19.2025`, `irs.n-25-67.2025`, `irs.f1040es.2026`, `irs.p505.2026`, `congress.pl119-21.2025`, and `congress.usc26.2026`).
2. **Pre-Release IRS Form Handling:** Final 2026 `Form 1040`, `i1040gi` (which publishes the printed `$25/$50` Tax Table and printed EIC Table), and 2026 blank fillable PDFs are not yet published in `research/cache/`. Accordingly:
   - Regular tax (`us.f1040.l16`) is computed from the exact **TY2026 Rate Schedules** (`irs.rp-25-32.2025 § 4.01`, PDF pp. 10–12; `irs.f1040es.2026`, p. 10; `irs.p505.2026`, p. 31), and the engine emits a **non-blocking `Info` diagnostic** whenever `us.f1040.l15 < $100,000` (noting that final printed Tax Table bracket midpoints in `i1040gi (2026)` may differ by a few dollars).
   - EITC (`us.eic.credit` -> `us.f1040.l27a`) is computed from the exact **statutory phase-in / plateau / phaseout formula** (`congress.usc26.2026 § 32(a)` and `irs.rp-25-32.2025 § 4.06`, PDF pp. 14–15), and emits a **non-blocking `Info` diagnostic** when `us.eic.credit > $0` (pending printed 2026 EIC Table).
   - **Paper PDF export remains gated off** (`Unsupported` for PDF generation) until final 2026 IRS blank PDF forms and exact Form 1040 line numbers (including `§ 170(p)` placement) are released.
3. **Whole-Dollar Arithmetic & Rounding:** All tax computations use exact integer cents / `Decimal` / `t4a_money::Money` with `clippy::float_arithmetic` denied. Dollar amounts at form/worksheet line boundaries are rounded to the nearest whole dollar (`ROUND_HALF_UP`, `$0.50` rounds up; `docs/CONVENTIONS.md`, `irs.i1040gi.2025`).

---

## Inputs

All taxpayer, household, income-document, and election facts are evaluated as of `tax_year = 2026` (`year_end = 2026-12-31`):

### Taxpayer, Spouse, Dependents & Filing Status
- `us.filing_status`: `"single" | "mfj" | "mfs" | "hoh" | "qss"` (`IRC §§ 2, 7703`; `irs.f1040.2025`, p. 1; `t4a-fed-2025` `FilingStatus`).
- `us.taxpayer.dob`, `us.spouse.dob` (optional): `YYYY-MM-DD`.
- `us.taxpayer.date_of_death`, `us.spouse.date_of_death` / `us.taxpayer.spouse_date_of_death` (optional): `YYYY-MM-DD` if decedent died in `2026` (controls end-of-year age cutoffs for day-before-birthday rules [65+, 50+, 55+, 18+] and `Rev. Rul. 2003-72` anniversary rules [CTC under-17, EITC]).
- `us.taxpayer.is_blind`, `us.spouse.is_blind`: booleans (`§ 63(f)(2),(4)`).
- `us.taxpayer.ssn_valid_for_employment`, `us.spouse.ssn_valid_for_employment`, `us.taxpayer.ssn_valid_for_eic`, `us.spouse.ssn_valid_for_eic`: booleans; plus `us.taxpayer.has_valid_tin`, `us.spouse.has_valid_tin` (work-authorized SSN under `§ 24(h)(7)` / `§ 32(m)` vs ITIN).
- `us.taxpayer.can_be_claimed_as_dependent`, `us.spouse.can_be_claimed_as_dependent` (plus `claimed_as_dependent` / `us.taxpayer.is_qualifying_child_of_another` on Form 8880 / EIC): booleans (`us.f1040.l12a.taxpayer`, `us.f1040.l12a.spouse`).
- `us.spouse.itemizes_separate`, `us.taxpayer.is_dual_status`: booleans (`us.f1040.l12b`, `us.f1040.l12c`; `§ 63(c)(6)`).
- `us.mfs.lived_apart_last_6_months`, `us.mfs.separated_spouse_rule`, `us.married.lived_apart_all_year` / `us.spouse.lived_apart_all_year`: booleans (`§ 7703(b)`, `§ 219(g)(4)`, `§ 86(c)(1)(C)`, `§ 32(d)(2)`).
- `us.taxpayer.is_full_time_student` / `us.taxpayer.is_student_5_months`, `us.spouse.is_student_5_months`: booleans (enrolled full-time during any part of 5 calendar months of `2026`; disqualifies Saver's Credit `§ 25B(c)(2)` and informs Kiddie Tax `§ 1(g)(2)(A)(ii)(II)`).
- `us.main_home_in_us_over_half_year`, `us.eic.nonresident_alien`, `us.f2555.filed`: booleans (`§ 32(c)(1)`, `§ 911`).
- `us.person.*` (dependents / qualifying persons): `dob`, `relationship`, `months_lived_with_taxpayer`, `lived_with_taxpayer_more_than_half_year`, `ssn_valid_for_employment`, `ssn_valid_for_eic`, `has_valid_tin`, `citizenship`, `gross_income` [tested against `$5,300` under `§ 152(d)(1)(B)`, `irs.rp-25-32.2025 § 4.23`, p. 20], `provided_over_half_own_support`, `files_joint_return`, `joint_return_filed_only_for_refund`; aggregates to `us.dependents.ctc_count`, `us.dependents.odc_count`, `us.eic.qualifying_children`.

### Income, Deduction & Credit Source Inputs
- **Forms W-2 (`us.w2.*`):** per form: `owner` (`taxpayer | spouse`), `employer_key`, `box1`, `box2`, `box3`, `box4`, `box5`, `box6`, `box7_qualified_tips`, `box8`, `box10` (feeds Form 2441 per [`phase2-forms.md`](phase2-forms.md)), `box12{a..d}.{code,amount,year,saver_eligible_amount}` (`W` employer HSA, `D/E/F/G/S/AA/BB/EE` elective deferrals, `Q` nontaxable combat pay, **new 2026 code `TP`** qualified tips, **new 2026 code `TT`** qualified overtime compensation; `irs.f1040es.2026`, p. 3; `irs.p505.2026`, p. 2), `box13.retirement`, `box14.{0..n}.{label,code,amount}` / `box14{a..d}.{label,code,amount}` (California `VPDI` informational `$0` per `Rev. Rul. 81-194` / `IRC § 262` and `ftb.p540.2025`, pp. 7, 66; mandatory California `CASDI` / `CA SDI` / `CA PFL` -> `us.scha.l5a` per `irs.i1040sca.2025`, p. 3; New York `414(h)` -> `ny.it201.l21`; unrecognized non-zero items emit `Unsupported`), `box14b_treasury_tipped_occupation_code`.
- **Interest & Dividends (`us.1099-int.*`, `us.1099-div.*`):** taxable interest (`box1`), tax-exempt interest (`us.documents.tax_exempt_interest`, `§ 103`), private activity bond interest (`us.amt.private_activity_bond_interest` -> `us.f6251.l2g`, `§ 57(a)(5)`), ordinary dividends (`box1a`), qualified dividends (`box1b` / `us.documents.qualified_dividends`), capital gain distributions (`box2a`, subsets `box2b` unrecaptured `§ 1250`, `box2d` collectibles `28%`, and `box2c` `§ 1202` QSBS validated in `us.capital.distribution_review`: `$0` clean, `> $0` emits `Unsupported`), foreign tax paid, foreign account/trust flags (`us.schb.l7a..8`).
- **Capital Gains / Losses (`us.schd.*` & `t4a-import`):** 1099-B / Form 8949 short-term and long-term totals, `us.schd.l18` (`28%` collectibles / § 1202 gain), `us.schd.l19` (`25%` unrecaptured § 1250 gain); `t4a-import` prior-year carryover inputs **`us.capital_loss.prior.{taxable_income,schd_l7,schd_l15,schd_l16,schd_l21}`** computing **`us.schd.ws.next_carryover.{l8,l13}`**.
- **Retirement & Social Security (`us.1099-r.*`, `us.ssa-1099.*`):** gross & taxable IRA/pension distributions (`box1`/`box2a`, `has_qcd` exclusion up to `$111,000`, `irs.n-25-67.2025`, p. 5 -> `l4a/l4b`, `l5a/l5b`), gross Social Security benefits (`us.ssa-1099.*.box5` / `us.ssa1099.benefits` -> `l6a`).
- **Schedule C (`us.schc.*`) & Business 1099s:** `owner`, `gross_receipts`, `returns_and_allowances`, `cost_of_goods_sold`, `other_income`, `exp.*` / `other_expenses` (split-year H1/H2 mileage & Form 4562 depreciation per [`phase2-forms.md`](phase2-forms.md); undated single-total miles trigger `Unsupported`), `is_sstb`, `active` / `materially_participated` (`§ 469(h)`, required for `§ 199A(i)` active QBI minimum deduction), `excluded_section_224_qualified_tips` (`§ 199A(c)(4)(D)`), prior-year QBI loss carryforward (`us.f8995.l3`), **new 2026 1099 reporting** (`1099-NEC` 1b/1c tips, 1d overtime; `1099-MISC` 13a/13b tips, 14 overtime; `1099-K` 1c/1d tips).
- **Below-the-Line Elections & Deductions:**
  - `us.f1040.itemizes` (from `us.itemizes_deductions`, `us.scha.itemize_election`, `MFS && us.spouse.itemizes_separate`, or `us.scha.l18 > us.std_deduction.total`): boolean (`true` -> Schedule A per [`phase2-forms.md`](phase2-forms.md)).
  - `us.charity.non_itemizer_cash`: aggregate 2026 cash/check/card contributions to `§ 170(b)(1)(A)` public charities (excluding `§ 509(a)(3)` supporting organizations and `§ 4966(d)(2)` donor-advised funds).
  - `us.{taxpayer,spouse}.educator_expenses`, `us.{taxpayer,spouse}.is_eligible_educator`.
  - `us.hsa.{taxpayer,spouse}`: monthly coverage (`months.<month>.coverage`: `"none" | "self_only" | "family"`, where `"none"` includes Medicare/disqualifying months), direct cash contributions (`contributions`), employer W-2 code `W`, distributions (`us.1099-sa.*`).
  - `us.ira.{taxpayer,spouse}.*` / `us.ira_contributions.{taxpayer,spouse}`: traditional/Roth contributions, active plan coverage, spousal compensation.
  - `us.f8880.*` / Saver's Credit inputs: `us.taxpayer.able_contrib_*` (ABLE contributions under `§ 25B(d)(1)(A)`), `us.f8880.l1.{a,b}`, `us.f8880.l2.{a,b}`, `us.{taxpayer,spouse}.saver_distributions` (testing-period distribution reductions).
  - `us.1098-e.*.box1` (student loan interest paid -> `us.sch1.l21`).
  - `us.tips.*`, `us.overtime.*`, `us.car_loan.*` (VIN, U.S. final assembly, post-`2024-12-31` first-lien origination, first personal use, `< 14,000 lbs`, `§ 6050AA` `>= $600` reporting) -> `us.sch1a.{l13,l21,l30,l37,l38}`.
  - `us.amt.*` (`us.amt.iso_spread` -> `f6251.l2i`, `us.amt.private_activity_bond_interest` -> `f6251.l2g`, `us.amt.other_tax_refunds` -> `f6251.l2b`, `us.amt.adjustment2c`, `us.amt.other_adjustments`, `us.amt.foreign_tax_credit`).
  - Payments: `us.estimated_payments_made` / `us.estimated_payment.*.amount`, `us.f2210.prior_overpayment_applied`, `us.payment_with_extension`, `us.refund.apply_to_estimated_tax`.

---

## Lines

Canonical line IDs match `t4a-fed-2025` conventions (`us.<form>.<line>`, `.ws.<name>.<line>`), adding `us.f1040.charity_non_itemizer` for `§ 170(p)`.

### 1. TY2026 Tax Brackets, Caps & Threshold Parameters

#### 1A. Regular Tax Rate Schedules (`irs.rp-25-32.2025 § 4.01`, Tables 1–4, PDF pp. 10–12; `irs.f1040es.2026`, p. 10; `irs.p505.2026`, p. 31; `congress.pl119-21.2025 § 70101`, p. 88)

| Marginal Rate | Single (`Table 3`) | MFJ / QSS (`Table 1`) | HOH (`Table 2`) | MFS (`Table 4`) |
| :--- | :--- | :--- | :--- | :--- |
| **10%** | `$0 – $12,400` (`$0`) | `$0 – $24,800` (`$0`) | `$0 – $17,700` (`$0`) | `$0 – $12,400` (`$0`) |
| **12%** | `>$12,400 – $50,400` (`$1,240`) | `>$24,800 – $100,800` (`$2,480`) | `>$17,700 – $67,450` (`$1,770`) | `>$12,400 – $50,400` (`$1,240`) |
| **22%** | `>$50,400 – $105,700` (`$5,800`) | `>$100,800 – $211,400` (`$11,600`) | `>$67,450 – $105,700` (`$7,740`) | `>$50,400 – $105,700` (`$5,800`) |
| **24%** | `>$105,700 – $201,775` (`$17,966`) | `>$211,400 – $403,550` (`$35,932`) | `>$105,700 – $201,750` (`$16,155`) | `>$105,700 – $201,775` (`$17,966`) |
| **32%** | `>$201,775 – $256,225` (`$41,024`) | `>$403,550 – $512,450` (`$82,048`) | `>$201,750 – $256,200` (`$39,207`) | `>$201,775 – $256,225` (`$41,024`) |
| **35%** | `>$256,225 – $640,600` (`$58,448`) | `>$512,450 – $768,700` (`$116,896`) | `>$256,200 – $640,600` (`$56,631`) | `>$256,225 – $384,350` (`$58,448`) |
| **37%** | `>$640,600` (`$192,979.25`) | `>$768,700` (`$206,583.50`) | `>$640,600` (`$191,171`) | `>$384,350` (`$103,291.75`) |

*(Parenthetical figure is cumulative base tax at the bracket floor `lo`, i.e., `Tax = base + rate * (taxable_income - lo)`.)*

#### 1B. Capital Gains & Kiddie Tax (`irs.rp-25-32.2025 §§ 4.02–4.03`, PDF pp. 12–13; `irs.p505.2026`, pp. 23, 38–39)

| Filing Status | `0%` Ceiling | `15%` Ceiling | `20%` Floor | `Sch D Ws` Ordinary `l13b` Ceiling |
| :--- | :--- | :--- | :--- | :--- |
| Single | `$49,450` | `$545,500` | `>$545,500` | `$201,775` |
| MFJ / QSS | `$98,900` | `$613,700` | `>$613,700` | `$403,550` |
| HOH | `$66,200` | `$579,600` | `>$579,600` | `$201,750` |
| MFS | `$49,450` | `$306,850` | `>$306,850` | `$201,775` |

- Unrecaptured `§ 1250` gain rate: `25%`; Collectibles / `§ 1202` gain rate: `28%`.
- Kiddie Tax (`§ 1(g)`, `irs.rp-25-32.2025 § 4.02`, p. 12; `irs.p505.2026`, p. 23): Form 8615 triggered at unearned income `> $2,700` (with `$1,350` reduction); Form 8814 parental election range `> $1,350` and `< $13,500`. Both Form 8615 and Form 8814 are **Unsupported**.

#### 1C. EITC Statutory Parameters (`irs.rp-25-32.2025 § 4.06(1)–(2)`, PDF pp. 14–15; `congress.usc26.2026 § 32`)

- **Investment Income Limit:** **`$12,200`** (`§ 32(i)`, `irs.rp-25-32.2025 § 4.06(2)`, p. 15).

| Qualifying Children | Credit Rate | Earned Income Cap | Max Credit | Phaseout Rate | Phaseout Start (MFJ / Other) | Phaseout Complete (MFJ / Other) |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **0** | `7.65%` | `$8,680` | **`$664`** | `7.65%` | `$18,140` / `$10,860` | `$26,820` / `$19,540` |
| **1** | `34.00%` | `$13,020` | **`$4,427`** | `15.98%` | `$31,160` / `$23,890` | `$58,863` / `$51,593` |
| **2** | `40.00%` | `$18,290` | **`$7,316`** | `21.06%` | `$31,160` / `$23,890` | `$65,899` / `$58,629` |
| **3+** | `45.00%` | `$18,290` | **`$8,231`** | `21.06%` | `$31,160` / `$23,890` | `$70,244` / `$62,974` |

#### 1D. Standard Deduction, Non-Itemizer Charity, Schedule 1-A, CTC, QBI, AMT, HSA, IRA, Saver's Credit & Payroll Limits

- **Standard Deduction (`irs.rp-25-32.2025 § 4.14`, p. 18; `irs.p505.2026`, p. 35; `P.L. 119-21 § 70102`, pp. 88–89):**
  - Basic: Single/MFS `$16,100`, MFJ/QSS `$32,200`, HOH `$24,150`.
  - Additional 65+ or Blind (`dob < 1962-01-02`): `$1,650` married (`MFJ`, `MFS`, `QSS`), `$2,050` unmarried (`Single`, `HOH`).
  - Dependent (`§ 63(c)(5)`): `dep_min = $1,350`, `dep_earned_add = $450` (`$1,350` if `earned_income <= $900`, else `min(basic, earned_income + $450)`), plus applicable age/blind additions.
- **Non-Itemizer Cash Charitable Deduction (`IRC § 170(p)`, `P.L. 119-21 §§ 70424, 70425(a)(3)`, pp. 165–166; `irs.f1040es.2026`, pp. 3, 12):**
  - Dollar cap: **`$1,000`** (`Single`, `HOH`, `QSS`, **and `MFS`**) / **`$2,000`** (`MFJ`); subject to `60%` AGI limit (`§ 170(b)(1)(G)(i)`); exempt from `0.5%` AGI floor (`§ 170(b)(1)(I)`); no carryovers; no noncash gifts; only when `itemizes == false`.
- **Schedule 1-A (`P.L. 119-21 §§ 70103, 70201–70203`, pp. 89–90, 100–109; `irs.f1040es.2026`, pp. 3–4; `irs.p505.2026`, pp. 2–3):** Unindexed for 2026:
  - Seniors (`§ 151(d)(5)(C)`): `$6,000`/person (`$12,000` MFJ), `born_before = "1962-01-02"`, `6%` continuous phaseout above `$75,000` (`$150,000` MFJ), ends at `$175,000` (`$250,000` MFJ), MFJ required if married, valid SSN required (`§ 24(h)(7)`).
  - Tips (`§ 224`): `$25,000` max, `$100` per `$1,000` (`floor`) above `$150,000` (`$300,000` MFJ), MFJ required, valid SSN, excluded from QBI (`§ 199A(c)(4)(D)`). 2026 codes: W-2 box 12 `TP` + box 14b; 1099-MISC 13a/13b; 1099-NEC 1b/1c; 1099-K 1c/1d.
  - Overtime (`§ 225`): `$12,500` (`$25,000` MFJ) max, `$100` per `$1,000` (`floor`) above `$150,000` (`$300,000` MFJ), MFJ required, valid SSN. 2026 codes: W-2 box 12 `TT`; 1099-NEC 1d; 1099-MISC 14.
  - Car loan interest (`§ 163(h)(4)`): `$10,000` max, `$200` per `$1,000` (`ceil`) above `$100,000` (`$200,000` MFJ), MFS allowed, VIN + `§ 6050AA` (`>= $600`) reporting.
- **CTC / ODC / ACTC (`irs.rp-25-32.2025 § 4.05`, p. 14; `P.L. 119-21 § 70104`, pp. 90–91; `congress.usc26.2026 § 24(c)(1)`; `irs.i1040s8.2025`):** `$2,200` CTC (under 17: **`dob >= 2010-01-01`** per `Rev. Rul. 2003-72` anniversary rule — child born `2010-01-01` turns 17 on `2027-01-01`, so still under 17 at end of 2026; valid SSN for child & >= 1 spouse/taxpayer), `$500` ODC, **`$1,700`** ACTC cap (`15%` above `$2,500` earned income), phaseout `$400,000` MFJ / `$200,000` others (`$50` per `$1,000` or fraction, `ceil`). Qualifying relative gross income limit: **`$5,300`** (`irs.rp-25-32.2025 § 4.23`, p. 20).
- **QBI (`irs.rp-25-32.2025 § 4.26`, pp. 21–22; `P.L. 119-21 § 70105`, pp. 91–92):** Thresholds: MFJ **`$403,500`** (`+$150,000` to `$553,500`); MFS **`$201,775`** (`+$75,000` to `$276,775`); All Other **`$201,750`** (`+$75,000` to `$276,750`). New **`§ 199A(i)`**: **`$400`** minimum deduction if aggregate active qualified trade/business QBI (`§ 469(h)`) is **`>= $1,000`**.
- **AMT (`irs.rp-25-32.2025 §§ 4.10–4.11`, pp. 16–17; `P.L. 119-21 § 70107`, pp. 92–93; `congress.usc26.2026 § 55(d)(4)`):** Exemptions: MFJ/QSS **`$140,200`**, Single/HOH **`$90,100`**, MFS **`$70,100`**. Phaseout reset to **`$1,000,000`** (MFJ/QSS) / **`$500,000`** (Single/HOH/MFS) at **`50%`** (`§ 55(d)(4)(A)(ii)(IV)`), ending at `$1,280,400` / `$680,200` / `$640,200`. `26%/28%` breakpoint: **`$244,500`** (`$4,890` offset) / MFS **`$122,250`** (`$2,445` offset). MFS addback starts at `$640,200` (`50%` per `§ 55(d)(2)` flush text as modified by `§ 55(d)(4)(A)(ii)(IV)`, up to `$70,100`, ends at `$780,400`). *Note:* `irs.rp-25-32.2025 § 4.11` prints `§ 59(j)` `+$9,750` for kiddie AMT, but **`§ 55(d)(4)(A)(iii)`** (`"subsection (j) of section 59 shall not apply"`, permanent via `P.L. 119-21 § 70107(a)`) supersedes `§ 59(j)` on Form 6251 (and `§ 1(g)` kiddie returns are `Unsupported`).
- **HSA (`irs.rp-25-19.2025 §§ 2.01–2.02`, pp. 1–2):** **`$4,400`** self-only, **`$8,750`** family, **`$1,000`** age 55+ (`dob < 1972-01-02`, i.e., `<= 1972-01-01` under `§ 223(b)(3)` day-before-birthday attainment; *note `t4a-fed-2025` `f8889.rs` currently uses anniversary `age_on(TAX_YEAR, 12, 31)`*). HDHP min deductible `$1,700 / $3,400`; max OOP `$8,500 / $17,000`; Excepted benefit HRA `$2,200`.
- **IRA, Saver's Credit, Deferrals & Health/Education (`irs.n-25-67.2025`, pp. 1–5; `irs.rp-25-32.2025 §§ 4.12, 4.15, 4.27, 4.29`, pp. 17–23):**
  - IRA limit **`$7,500`**, age 50+ catch-up **`$1,100`** (`dob < 1977-01-02`, i.e., `<= 1977-01-01` under `§ 219(b)(5)(B)` day-before-birthday attainment; total `$8,600`; *note `t4a-fed-2025` `retirement.rs` currently uses anniversary `age_on(TAX_YEAR, 12, 31)`*).
  - Trad IRA covered MAGI phaseouts: Single/HOH **`$81,000–$91,000`**; MFJ/QSS **`$129,000–$149,000`**; MFS **`$0–$10,000`**. Non-covered spouse (spouse covered): MFJ **`$242,000–$252,000`**; MFS **`$0–$10,000`**.
  - Roth IRA MAGI phaseouts: Single/HOH **`$153,000–$168,000`**; MFJ/QSS **`$242,000–$252,000`**; MFS **`$0–$10,000`**. QCD limit: `$111,000` (split-interest `$55,000`).
  - Elective deferrals: 401(k)/403(b)/457(b)/SARSEP **`$24,500`** (`+$8,000` age 50+, **`$11,250`** ages 60–63 `1963-01-02 <= dob <= 1967-01-01`); SIMPLE **`$17,000`** (`$18,100` enhanced, `+$4,000` / `$5,250` ages 60–63 / `$3,850` certain SIMPLE); Roth catch-up wage threshold `$150,000`; `§ 415(c)` `$72,000`; Health FSA `$3,400` (`$680` carryover).
  - Saver's Credit (`§ 25B`, `irs.n-25-67.2025`, pp. 3–4; `P.L. 119-21 § 70116`, pp. 96–97): `$2,000`/person (`$2,100` delayed to 2027), `dob <= 2009-01-01` (not born after `2009-01-01`), ABLE still eligible:
    - MFJ: `50% <= $48,500`; `20% <= $52,500`; `10% <= $80,500`; `0% > $80,500`.
    - HOH: `50% <= $36,375`; `20% <= $39,375`; `10% <= $60,375`; `0% > $60,375`.
    - Other (Single/MFS/QSS): `50% <= $24,250`; `20% <= $26,250`; `10% <= $40,250`; `0% > $40,250`.
  - Educator expenses (`§ 62(a)(2)(D)`): **`$350`** (`$700` MFJ both).
  - Student loan interest (`§ 221`): `$2,500` max; phaseout Single/HOH/QSS **`$85,000–$100,000`** (`$15k`); MFJ **`$175,000–$205,000`** (`$30k`); MFS ineligible.
  - LTC premium caps (`§ 213(d)(10)`): `<=40: $500`; `41–50: $930`; `51–60: $1,860`; `61–70: $4,960`; `71+: $6,200`.
- **SE / Add'l Medicare / NIIT / SS (`irs.f1040es.2026`, pp. 2, 9; `irs.p505.2026`, pp. 2–3, 23–24, 33–34):**
  - SS wage base: **`$184,500`** (max employee 6.2% SS tax `$11,439.00` = `0.062 × $184,500` per `IRC § 3101(a)`); `92.35%`; `$400` min; `12.4%` SS + `2.9%` Med; `50%` SE ded.
  - Form 8959: `0.9%` over `$200k` Single/HOH/QSS, `$250k` MFJ, `$125k` MFS.
  - Form 8960: `3.8%` over `$200k` Single/HOH, `$250k` MFJ/QSS, `$125k` MFS.
  - SS Benefits (`§ 86`): base `$25k` / `$32k` MFJ / `$0` MFS lived together; adjusted base `$34k` / `$44k` / `$0`; `50%`/`85%`.

---

### 2. Form 1040 Core Flow (`us.f1040.*`)

| Line ID | Formula / Rule | Citation |
| :--- | :--- | :--- |
| `us.f1040.l1a..l1i` | `l1a = sum(us.w2.*.box1)`; `l1b..l1h` household/tips/other earned; `l1i` combat pay (informational only); `l1z = l1a + ... + l1h` | `irs.f1040.2025`, p. 1 |
| `us.f1040.l2a`, `l2b` | `l2a` tax-exempt interest; `l2b` taxable interest (`= us.schb.l4` when Schedule B applies) | `irs.f1040.2025`, p. 1 |
| `us.f1040.l3a`, `l3b` | `l3a` qualified dividends; `l3b` ordinary dividends (`= us.schb.l6` when Schedule B applies) | `irs.f1040.2025`, p. 1 |
| `us.f1040.l4a..l5b` | Gross and taxable IRA (`l4a/l4b`, reduced by QCD <= `$111,000`) and pension (`l5a/l5b`) distributions | `irs.f1040.2025`, p. 1; `irs.n-25-67.2025`, p. 5 |
| `us.f1040.l6a`, `l6b` | Gross (`SSA-1099`) and taxable (`us.f1040.ws.ssbenefits.l18` under `§ 86`) Social Security benefits | `irs.f1040.2025`, p. 1; `irs.p505.2026`, p. 33 |
| `us.f1040.l7a`, `l7b` | `us.schd.l16` (gain) or `us.schd.l21` (`<= 0`, loss capped at `-$3,000` / `-$1,500` MFS), or direct cap gain dist if `l7b.noschd` | `irs.f1040.2025`, p. 1 |
| `us.f1040.l8..l10` | `l8 = us.sch1.l10`; `l9 = l1z + l2b + l3b + l4b + l5b + l6b + l7a + l8`; `l10 = us.sch1.l26` | `irs.f1040.2025`, p. 1 |
| `us.f1040.l11a`, `us.f1040.l11b` | `l11a = l9 - l10` (AGI); `l11b = l11a` | `irs.f1040.2025`, pp. 1–2 |
| `us.f1040.l12a..d` | Checkboxes: `l12a.{taxpayer,spouse}` dependent, `l12b` MFS spouse itemizes, `l12c` dual-status, `l12d.{taxpayer,spouse}.{age,blind}` (65+ `dob < 1962-01-02`) | `irs.f1040.2025`, pp. 1–2; `irs.p505.2026`, p. 35 |
| `us.f1040.l12e` | `= us.std_deduction.total` if `itemizes == false`; else `us.scha.l18` (Schedule A per [`phase2-forms.md`](phase2-forms.md)) | `irs.f1040.2025`, p. 2; `irs.rp-25-32.2025 § 4.14`, p. 18; `irs.dft.f1040sa.2026` |
| `us.f1040.charity_non_itemizer` | **NEW 2026 (`§ 170(p)`):** If `!itemizes` (`!(MFS && spouse.itemizes_separate)`): `min(us.charity.non_itemizer_cash, cap[fs], round(0.60 * max(0, l11b)))`, where `cap = $2,000` (`mfj`) and `$1,000` (`single`, `hoh`, `qss`, **`mfs`**); emit `Unsupported` if `MFS && us.spouse.itemizes_separate && us.charity.non_itemizer_cash > 0` pending `i1040gi (2026)`. Separate node from `l12e` so `f6251.l2a` does NOT add it back | `P.L. 119-21 §§ 70424, 70425(a)(3)`, pp. 165–166; `congress.usc26.2026 §§ 63(b)(4), 170(p)` |
| `us.f1040.l13a`, `l13b` | `l13a = us.f8995.l15` (QBID); `l13b = us.sch1a.l38` (Schedule 1-A deductions) | `irs.f1040.2025`, p. 2 |
| `us.f1040.l14`, `l15` | `l14 = l12e + charity_non_itemizer + l13a + l13b`; `l15 = max(0, l11b - l14)` | `irs.f1040.2025`, p. 2; `irs.f1040es.2026`, p. 12 |
| `us.f1040.l16..l18` | `l16 = tax(l15)` (QDCGT/Sch D Ws or Rate Schedule + `Info` if `l15 < $100,000`); `l17 = us.sch2.l3`; `l18 = l16 + l17` | `irs.rp-25-32.2025 §§ 4.01, 4.03`; `irs.p505.2026`, pp. 31, 38–39 |
| `us.f1040.l19..l24` | `l19 = us.sch8812.l14`; `l20 = us.sch3.l8`; `l21 = l19 + l20`; `l22 = max(0, l18 - l21)`; `l23 = us.sch2.l21`; `l24 = l22 + l23` | `irs.f1040.2025`, p. 2 |
| `us.f1040.l25..l38` | `l25d = l25a + l25b + l25c`; `l26` est tax; `l27a = us.eic.credit`; `l28 = us.sch8812.l27`; `l31 = us.sch3.l15`; `l32 = l27a + l28 + l29 + l30 + l31`; `l33 = l25d + l26 + l32`; `l34 = max(0, l33 - l24)` (Overpayment); `l36 = min(us.refund.apply_to_estimated_tax, max(0, l34 - l38))`; **`l35a = max(0, l34 - l38 - l36)`** (Refund); **`l37 = max(0, l24 + l38 - l33)`** (Amount owed); `l38` penalty (if `> 0` -> `Unsupported`) | `irs.f1040.2025`, p. 2 |

---

### 3. Schedule, Worksheet & Credit Rules (2026 Formulas & Deltas)

- **`std-deduction`:** Zero if `(MFS && spouse.itemizes_separate) || is_dual_status`. Otherwise `basic_amount + additional_per_condition * count_age_blind` (or `min(basic_amount, max($1,350, earned_income + $450)) + additional` if dependent). `aged = (dob < 1962-01-02)`, subject to decedent day-before-65th-birthday rule (`irs.p505.2026`, Worksheet 2-4, p. 35; `irs.rp-25-32.2025 § 4.14`, p. 18).
- **`tax-computation`:** QDCGT Worksheet (`irs.p505.2026`, Worksheet 2-7, pp. 38–39) uses 2026 `0%/15%` caps (`$49,450 / $545,500` Single; `$98,900 / $613,700` MFJ/QSS; `$66,200 / $579,600` HOH; `$49,450 / $306,850` MFS). Schedule D Tax Worksheet applies if `schd.l18 > 0 || schd.l19 > 0` using `Pub 505` Worksheet 2-7 line 13b ceiling (`$201,775` / `$201,750` / `$403,550`). Otherwise Rate Schedules (`irs.rp-25-32.2025 § 4.01`, pp. 10–12). Emit non-blocking `Info` when `f1040.l15 < $100,000` (and tax `> 0`); emit `Unsupported` if Form 8615 Kiddie Tax (`unearned > $2,700` & age/support criteria), Form 8814, Form 2555 (`FEIE`), Schedule J, or Form 4972 applies.
- **`ss-benefits` (`IRC § 86`, `irs.p505.2026`, Worksheet 2-2, p. 33):** Iterative `MAGI = AGI_ex_SS_IRA_SLI_13b_911 + tax_exempt_interest`. Base `$25k / $32k MFJ / $0 MFS_together`, tier-1 `50%` over `$9k / $12k` (`$0` MFS_together), tier-2 `85%`, capped at `0.85 * SSA-1099` (`-> us.f1040.ws.ssbenefits.l18`).
- **`sch1`:** `l11 = min(expenses, $350)` per eligible educator (`irs.rp-25-32.2025 § 4.12`, p. 17); `l13 = f8889.*.l13`; `l15 = schse.*.l13`; `l20` IRA (`$7,500 + $1,100` age 50+ `dob < 1977-01-02 [<= 1977-01-01]`, 2026 covered/spousal phaseouts, `irs.n-25-67.2025`, pp. 4–5); `l21` SLI (`min(us.1098-e.*.box1, $2,500)` phased over `$85k–$100k` / `$175k–$205k`, `irs.rp-25-32.2025 § 4.29`, p. 23; MFS ineligible).
- **`sch1a` (`P.L. 119-21 §§ 70103, 70201–70203`, pp. 89–90, 100–109; `irs.f1040s1a.2025`, pp. 1–2):**
  - Tips (`l13`): `max(0, min(eligible_tips, $25,000) - $100 * floor(max(0, MAGI - $150k[$300k]) / $1,000))`; not MFS; valid SSN; excluded from QBI (`§ 199A(c)(4)(D)`).
  - Overtime (`l21`): `max(0, min(flsa_half_time, $12,500[$25,000]) - $100 * floor(max(0, MAGI - $150k[$300k]) / $1,000))`; not MFS; valid SSN.
  - Car loan interest (`l30`): `max(0, min(eligible_interest, $10,000) - $200 * ceil(max(0, MAGI - $100k[$200k]) / $1,000))`; MFS allowed; VIN & `§ 6050AA` required.
  - Seniors (`l37`): `count_qualified_65 * max(0, $6,000 - round(0.06 * max(0, MAGI - $75k[$150k])))`; `born_before = 1962-01-02`; not MFS; valid SSN; added back in Form 6251.
- **`f8995` (`irs.rp-25-32.2025 § 4.26`, pp. 21–22; `P.L. 119-21 § 70105`, pp. 91–92):** `TI_pre_QBI <= $403,500` (MFJ) / `$201,775` (MFS) / `$201,750` (Other); above threshold -> `Unsupported` Form 8995-A. `standard_qbid = min(20% * pos_QBI_REIT_PTP, 20% * max(0, TI_pre_QBI - net_cap_gain))`. If `sum(active_materially_participating_QBI) >= $1,000`, then `us.f8995.l15 = max(standard_qbid, $400)` (`§ 199A(i)`).
- **`f8812` (`irs.rp-25-32.2025 § 4.05`, p. 14; `P.L. 119-21 § 70104`, pp. 90–91; `congress.usc26.2026 § 24(c)(1)`; `irs.i1040s8.2025`, p. 4):** `$2,200` per qualifying child (**`dob >= 2010-01-01`** per `Rev. Rul. 2003-72` anniversary rule, valid SSN, taxpayer/one-MFJ-spouse valid SSN) + `$500` ODC; phaseout `$50` per `$1,000` (`ceil`) over `$400k` MFJ / `$200k` Other; nonrefundable `l14` capped via Credit Limit Worksheet A (`f1040.l18 - sch3.l1..l4..`); refundable ACTC `l27 = min(unused_ctc, $1,700 * num_qc, round(0.15 * max(0, earned_income - $2,500)))` (or Part II-B SS/Med alternative for 3+ QC).
- **`eic` (`irs.rp-25-32.2025 § 4.06`, pp. 14–15; `irs.p596.2025`, p. 17):** Investment limit `$12,200`; no-child age `1962-01-01 <= dob <= 2002-01-01`; `credit = max(0, min(round(credit_rate * earned), max_credit) - round(phaseout_rate * max(0, max(AGI, earned) - phaseout_start)))`. Emits `Info` diagnostic if `> 0`.
- **`f8889`, `f8880`, `schse`, `f8959`, `f8960`, `f6251`, `sch2`, `sch3`:**
  - `f8889`: `$4,400 / $8,750 / +$1,000` (`dob < 1972-01-02 [<= 1972-01-01]`, no Medicare months), `l13 -> sch1.l13`, `20%` nonqualified -> `sch2.l17c`.
  - `f8880`: `dob <= 2009-01-01`, `<= $2,000`/person (`ABLE` eligible per `P.L. 119-21 § 70116`), 2026 brackets -> `sch3.l4`.
  - `schse`: `l4a = round(0.9235 * net_profit)` (`>= $400`), `12.4%` up to `$184,500 - w2_ss_wages` + `2.9%` uncapped -> `sch2.l4`; `50%` -> `sch1.l15`.
  - `f8959`: `0.9%` over `$250k` MFJ / `$125k` MFS / `$200k` Single, HOH, QSS -> `sch2.l11`; `l24` withholding -> `f1040.l25c`.
  - `f8960`: `3.8% * min(NII, max(0, MAGI - threshold))` (`$250k` MFJ, QSS / `$125k` MFS / `$200k` Single, HOH) -> `sch2.l12`.
  - `f6251`: `l1a = f1040.l14 - sch1a.l37`, `l1b = f1040.l11b - l1a`, `l2a = f1040.l12e` (NOT `charity_non_itemizer`!), `l5` exemption `$140,200/$90,100/$70,100` phased out at **`50%`** above **`$1,000,000/$500,000`** (`§ 55(d)(4)(A)(iii)` excludes `§ 59(j)`), `26%/28%` breakpoint `$244,500/$122,250` (Part III capital gain brackets updated for 2026), `l11 -> sch2.l2`.
  - `sch3`: Clean energy/vehicle lines `l5a` (§ 25D), `l5b` (§ 25C), `l6f` (§ 30D Clean Vehicle), `l6m` (§ 25E Previously Owned Clean Vehicle), `l6j` (§ 30C Refueling Property after `2026-06-30`), plus `§ 45W` (`sch3.l6a` Form 3800) terminated (`P.L. 119-21 §§ 70501–70506`, pp. 180–181; `irs.f1040s3.2025`, p. 1); `l11 = max(0, sum(box4) - $11,439)` per person (`$11,439 = 0.062 × $184,500` per `IRC §§ 3101(a), 6413(c)` and `irs.f1040es.2026`, p. 2).

---

## Conditions and Edge Cases (Explicit `Unsupported` Boundaries)

> **Phase-2 Superseded Items:** Schedule A (`scha`), Form 2441 (`f2441`), Form 8863 (`f8863`), Split-Year Standard Mileage (`schc`, `scha`), Form 4562 (`f4562`), and Schedule E Part I / Form 8582 (`sche`, `f8582`) are specified in **[`phase2-forms.md`](phase2-forms.md)** (subject to that spec's narrower `Unsupported` sub-boundaries: undated single-total mileage, Form 4684 casualties, Form 3903 moving expenses, `§ 280F` 2026 passenger auto caps, `§ 168(n)`, and Schedule E non-residential/disposed/RE-pro/other-passive items).

Returns triggering any of the following in `t4a-fed-2026` core (or remaining outside `phase2-forms.md`) MUST emit an `Unsupported` diagnostic rather than extrapolating or guessing:

1. **Form 8283 (Noncash Charitable Contributions `> $500`):** Pending final 2026 Form 8283 (`us.f8283.*`, `us.scha.l12 > $500`, `us.charity.noncash.*`).
2. **Form 2210 (Underpayment Penalty, `f1040.l38`):** Pending 2026 quarterly `§ 6621` interest rates and 2026 Form 2210.
3. **Form 8995-A (Above-Threshold QBI):** `TI_pre_QBI > $403,500` (MFJ) / `$201,775` (MFS) / `$201,750` (Other).
4. **Form 8615 (Kiddie Tax) & Form 8814 (Parental Election):** Unearned income `> $2,700` meeting `§ 1(g)` criteria, or Form 8814 election (`$1,350 < unearned < $13,500`).
5. **Form 2555 (Foreign Earned Income Exclusion, `$132,900`):** Any `us.f2555.*` claim.
6. **Specialty Out-of-Scope Forms & Paper PDF Export:** Form 461 (`$256k/$512k`), Form 8962 (`400%` FPL cliff restored in `irs.f1040es.2026`, p. 3), Form 8839 (`$17,670 / $5,120`), Form 5329, Form 1116 (`> $300/$600`), Schedule J, Form 4972, FBAR (2026), and **Form 1040 paper PDF export** (gated off pending final 2026 IRS blank PDFs).

---

## Worked Examples (Become Tests)

All numbers below are hand-derived and verified with exact `Decimal` (`ROUND_HALF_UP`) line rounding.

### Example 1: Single W-2 + Student Loan Interest Phaseout + Taxable `< $100,000` (`Info` Note)
- **Facts:** Single, `dob = 1995-06-15`, valid SSN, no dependents, non-itemizer. W-2 wages `$94,000` (withholding `$12,000`), taxable bank interest `$1,500` (`<= $1,500`, no Schedule B), student loan interest paid `$2,400`.
- **Lines:** `l1a = $94,000`, `l2b = $1,500`, `l9 = $95,500`. SLI phaseout (`$85k–$100k`): disallowed `round($2,400 * ($95,500 - $85,000) / $15,000) = $1,680`, so `sch1.l21 = $720`, `l10 = $720`, **`l11b (AGI) = $94,780`**. `l12e = $16,100`, `charity_non_itemizer = $0`, `l14 = $16,100`, **`l15 = $78,680`** (`< $100,000` -> `Info` note). Single 22% bracket: `$5,800 + 0.22 * ($78,680 - $50,400) = $12,021.60` -> **`l16 = $12,022`**, `l24 = $12,022`, `l25d = $12,000`, **`l37 (Owed) = $22`**.

### Example 2: MFJ Family (2 CTC Children + 1 ODC Child) + Non-Itemizer Cash Charity (`$2,000` Cap) + Overtime (`Sch 1-A`) + Saver's Credit (`Form 8880`)
- **Facts:** MFJ, TP `dob = 1988-03-10`, SP `dob = 1990-09-22`, valid SSNs, non-students, non-itemizers. Dependents (valid SSNs): Child A (`dob = 2011-05-01`, CTC), Child B (`dob = 2010-01-01`, exact under-17 boundary per `Rev. Rul. 2003-72` [turns 17 on `2027-01-01`] -> CTC), Child C (`dob = 2009-12-31`, age 17 on `2026-12-31` -> ODC). W-2 box 1 `$76,000`, box 2 withholding `$3,500`, box 12 `D` (`401(k)`) `$2,000`, **box 12 `TT` (qualified overtime) `$6,000`**. Cash gifts to `§ 170(b)(1)(A)` church: `$2,500`.
- **Lines:** `l11b (AGI) = $76,000`. `l12e = $32,200`; `charity_non_itemizer = min($2,500, $2,000, 60% * $76,000) = $2,000` (0% floor); `sch1a.l21 (Overtime) = $6,000` -> `l13b = $6,000`; `l14 = $40,200`; **`l15 = $35,800`**. Regular tax (`< $100,000` -> `Info` note): `$2,480 + 0.12 * ($35,800 - $24,800) = $3,800` (`l16 = $3,800`, `l18 = $3,800`). Form 8880 (MFJ `$52,501–$80,500` `10%` tier on `$2,000`): **`f8880.l12 = $200`** -> `sch3.l4 = $200` -> `l20 = $200`. Schedule 8812 tentative `(2 * $2,200) + $500 = $4,900`; Credit Limit Ws A = `$3,800 - $200 = $3,600` -> **`sch8812.l14 = $3,600`** -> `l19 = $3,600`, `l21 = $3,800`, `l22 = $0`, `l24 = $0`. ACTC = `min($4,900 - $3,600, 2 * $1,700, 15% * ($76,000 - $2,500)) = $1,300` -> **`l28 = $1,300`**. `eic.credit = $0` (`$76,000 > $70,244`). `l33 = $4,800`, `l34 = $4,800`, **`l35a (Refund) = $4,800`**.

### Example 3: Working Senior (`65+`) + OBBBA Senior Deduction + HSA Catch-Up + Covered Traditional IRA Phaseout + AMT Check
- **Facts:** Single, `dob = 1961-07-01` (age 65, not enrolled in Medicare in 2026, self-only HDHP 12 mos), valid SSN, non-itemizer. W-2 wages `$89,000` (withholding `$8,500`, box 12 `W` employer HSA `$1,400`, box 13 checked); direct HSA `$4,000`; Traditional IRA contribution `$8,600` (`$7,500 + $1,100` catch-up).
- **Lines:** `f8889.l13 = min($4,000, $4,400 + $1,000 - $1,400) = $4,000` -> `sch1.l13 = $4,000`. Pre-IRA MAGI = `$89,000 - $4,000 = $85,000` (`$81k–$91k` Single covered phaseout): disallowed `round($8,600 * ($85,000 - $81,000) / $10,000) = $3,440`, **`sch1.l20 = $5,160`**. `l10 = $9,160`, **`l11b (AGI) = $79,840`**. `l12e = $16,100 + $2,050 = $18,150`. Schedule 1-A Senior (`MAGI $79,840 > $75,000`): reduction = `round(0.06 * $4,840) = $290`, **`sch1a.l37 = $6,000 - $290 = $5,710`** -> `l13b = $5,710`. `l14 = $23,860`, **`l15 = $55,980`**. Regular tax (`< $100,000` -> `Info` note): `$5,800 + 0.22 * ($55,980 - $50,400) = $7,027.60` -> **`l16 = $7,028`**. Form 6251 check: `l1a = $18,150`, `l1b = $61,690`, `l2a = $18,150`, `AMTI = $79,840 <= $90,100` -> `AMT = $0`. `l24 = $7,028`, `l33 = $8,500`, `l34 = $1,472`, **`l35a (Refund) = $1,472`**.

### Example 4: MFJ Self-Employed (`$184,500` SS Wage Base) + Form 8995 QBI + QDCGT (`15%`) + Additional Medicare + NIIT
- **Facts:** MFJ, under 65, non-itemizers. Spouse A W-2 `$160,000` (`box 3 SS = $160,000`, `box 5 Med = $160,000`); Spouse B W-2 `$50,000` (`box 3/5 = $50,000`); total W-2 withholding `$42,000`; Spouse A Schedule C (non-SSTB, materially participated) net profit `$48,000`; Qualified dividends `$12,000`; Net LTCG `$40,000` (`schd.l18 = l19 = $0`); non-itemizer cash charity `$1,000`.
- **Lines:** `schse.l4a = round($48,000 * 0.9235) = $44,328`; SS room = `$184,500 - $160,000 = $24,500`; `l10 = round(0.124 * $24,500) = $3,038`; `l11 = round(0.029 * $44,328) = $1,286`; **`schse.l12 = $4,324`** (`-> sch2.l4`); `schse.l13 = $2,162` (`-> sch1.l15`). `l9 = $310,000`, **`l11b (AGI) = $307,838`**, `l12e = $32,200`, `charity_non_itemizer = $1,000`, `TI_pre_QBI = $274,638` (`<= $403,500` MFJ threshold). Form 8995: QBI = `$48,000 - $2,162 = $45,838`, `l10 = round(0.20 * $45,838) = $9,168`, `l14 = round(0.20 * ($274,638 - $52,000)) = $44,528`, **`f8995.l15 = $9,168`**, **`l15 = $265,470`**. QDCGT: `l5 = $213,470` ordinary tax `$36,429`, `l17 = $52,000` at `15%` = `$7,800`, **`l16 = $44,229`**. `f8959.l18 = round(0.009 * ($160,000 + $50,000 + $44,328 - $250,000)) = $39`. `f8960.l17 = round(0.038 * min($52,000, $307,838 - $250,000)) = $1,976`. `sch2.l21 = $6,339`; **`l24 = $50,568`**; **`l37 (Owed) = $8,568`**.

### Example 5: High-Income Single AMT (`50%` Exemption Phaseout Reset to `$500,000`) + `§ 170(p)` Charity Preserved
- **Facts:** Single, under 65, non-itemizer, no QBI. W-2 wages `$540,000` (withholding `$155,000`, SS maxed at `$184,500`); ISO bargain element (`f6251.l2i`) `$120,000`; eligible non-itemizer cash charity `$1,000`.
- **Lines:** `l11b (AGI) = $540,000`, `l12e = $16,100`, `charity_non_itemizer = $1,000`, `l14 = $17,100`, **`l15 = $522,900`**. Regular tax (`35%` bracket): `$58,448 + 0.35 * ($522,900 - $256,225) = $151,784.25` -> **`l16 = $151,784`**. Form 6251: `l1a = $17,100`, `l1b = $522,900`, `l2a = $16,100` (excludes `$1,000` `§ 170(p)` deduction per `§ 56(b)(1)(D)`), `l2i = $120,000`, **`AMTI = $659,000`**. Exemption: `$90,100 - round(0.50 * ($659,000 - $500,000)) = $10,600`. `l6 = $648,400`; `TMT = 0.26 * $244,500 + 0.28 * ($648,400 - $244,500) = $176,662`; **`f6251.l11 (AMT) = $176,662 - $151,784 = $24,878`** (`-> l17`). `f8959.l18 = round(0.009 * $340,000) = $3,060`. **`l24 = $179,722`**; **`l37 (Owed) = $24,722`**.

### Example 6: Single Gig-Economy Taxpayer with `§ 199A(i)` `$400` Minimum QBID + `0%` QDCGT + 0-Child EITC
- **Facts:** Single, `dob = 1996-08-12` (age 30, U.S. abode all year, not dependent), valid SSN, no dependents, non-itemizer. W-2 `$8,500` (withholding `$0`), materially-participating Schedule C gig net profit `$2,000`, Qualified dividends `$3,000`, Net LTCG `$5,000`.
- **Lines:** `schse.l4a = round($2,000 * 0.9235) = $1,847`; `SS = $229`, `Med = $54`, **`schse.l12 = $283`**, `schse.l13 = $142`. **`l11b (AGI) = $18,358`**, `l12e = $16,100`, `TI_pre_QBI = $2,258`. Form 8995: active QBI `$2,000 - $142 = $1,858 >= $1,000`; `standard_qbid = min($372, 20% * max(0, $2,258 - $8,000)) = $0`, overridden by `§ 199A(i)` -> **`f8995.l15 = $400`**. `l15 = $1,858`; QDCGT taxes all `$1,858` at `0%` -> **`l16 = $0`**. EITC (0 QC; inv income `$8,000 <= $12,200`; earned income `$10,358`): `min(round(0.0765 * $10,358), $664) - round(0.0765 * ($18,358 - $10,860)) = $664 - $574` -> **`eic.credit = $90`** (`Info` note). **`l24 = $283`**, `l33 = $90`, **`l37 (Net Owed) = $193`**.

---

## Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| Rate Brackets | 2025 brackets | Indexed (`10%` to `$12,400 / $24,800`; permanent via `§ 70101`) | `irs.rp-25-32.2025 § 4.01`, pp. 10–12 |
| Cap Gains `0%/15%` | `$48,350/$96,700`; `$533.4k/$600.05k` | **`$49,450/$98,900`**; **`$545,500/$613,700`** | `irs.rp-25-32.2025 § 4.03`, p. 13 |
| Standard Deduction | `$15,750/$31,500/$23,625`; `+$1,600/$2,000` | **`$16,100/$32,200/$24,150`**; **`+$1,650/$2,050`** | `irs.rp-25-32.2025 § 4.14`, p. 18 |
| `§ 170(p)` Charity | None | **NEW `$1,000` (`$2,000` MFJ)** non-itemizer cash charity (exempt from `0.5%` floor) | `P.L. 119-21 §§ 70424–70425`, pp. 165–166 |
| Schedule 1-A | Same caps; no W-2 codes | Unindexed caps; **new W-2 codes `TP`/`TT`**, 1099 boxes, `born_before = 1962-01-02` | `irs.f1040es.2026`, pp. 3–4 |
| CTC / ACTC / QR | `$2,200 / $1,700`; QR `$5,200` | `$2,200 / $1,700`; QR **`$5,300`**; **`dob >= 2010-01-01`** | `irs.rp-25-32.2025 §§ 4.05, 4.23`, pp. 14, 20 |
| EITC | `$649..$8,046`; Inv `$11,950` | **`$664..$8,231`**; Inv **`$12,200`** | `irs.rp-25-32.2025 § 4.06`, pp. 14–15 |
| QBI (`§ 199A`) | `$197,300/$394,600`; `+$50k/+$100k` | **`$201,750/$201,775/$403,500`**; **`+$75k/+$150k`**; **new `$400` min (`§ 199A(i)`)** | `irs.rp-25-32.2025 § 4.26`; `P.L. 119-21 § 70105` |
| AMT (`§§ 55, 59(j)`) | `$88,100/$137k/$68.5k`; `25%` over `$626,350/$1,252,700` | **`$90,100/$140,200/$70,100`**; **`50%` over `$500k/$1M`**; brk **`$244,500/$122,250`** | `irs.rp-25-32.2025 §§ 4.10–4.11`; `P.L. 119-21 § 70107` |
| HSA / IRA / Deferrals / Saver's | `$4.3k/$8.55k`; IRA `$7k+$1k`; 401k `$23.5k`; Saver's `$79k` | **`$4,400/$8,750`**; **IRA `$7,500+$1,100`**; **401k `$24,500+$8,000`**; **Saver's `$80.5k`** | `irs.rp-25-19.2025`; `irs.n-25-67.2025` |
| Educator / SLI / SS | `$300`; `$170k–$200k`; `$176,100` | **`$350`** (`Sch A` excess); **`$175k–$205k`**; **`$184,500`** | `irs.rp-25-32.2025 §§ 4.12, 4.29`; `irs.f1040es.2026` |
| Clean Energy Credits | §§ 25C/25D (all 2025); §§ 30D/25E/45W (to `2025-09-30`) | **§§ 25C, 25D, 25E, 30D, 45W expired**; § 30C ends `2026-06-30` | `P.L. 119-21 §§ 70501–70506`, pp. 180–181 |

---

## Open Questions

1. **Form 1040 Line Number for `§ 170(p)`:** `irs.f1040es.2026` (p. 12) and `irs.p505.2026` (pp. 32, 40) combine standard deduction and non-itemizer charity on one estimated worksheet line (`2a`), whereas AMT (`§ 56(b)(1)(D)`) only adds back `§ 63(c)`. Bind `us.f1040.charity_non_itemizer` to the exact IRS line ID once final `Form 1040 (2026)` ships.
2. **MFS Non-Itemizer `§ 170(p)` Edge Case:** In `t4a-fed-2025`, `MFS && us.spouse.itemizes_separate` sets `us.f1040.itemizes = true`; however, `IRC § 63(c)(6)(A)` only zeroes `§ 63(c)` rather than executing an affirmative `§ 63(e)` election to itemize. This spec emits `Unsupported` when `MFS && us.spouse.itemizes_separate && us.charity.non_itemizer_cash > 0`, pending final `i1040gi (2026)` instructions.
3. **`§ 199A(i)` Floor When `TI_pre_QBI < $400`:** **Statute resolved:** `IRC § 199A(a)` (`"except as provided in subsection (i)"`) and `§ 199A(i)(1)` (`"the greater of (A) the amount of such deduction determined without regard to this subsection, or (B) $400"`) establish that `$400` overrides the `20% * (TI - NCG)` limit whenever active QBI `>= $1,000`, with `f1040.l15` floored at `$0` (`congress.usc26.2026 § 199A`). Only exact `Form 8995 (2026)` line placement remains to confirm upon form release.
4. **`§ 59(j)` Kiddie AMT Exemption vs `§ 55(d)(4)(A)(iii)`:** **Resolved:** `P.L. 119-21 § 70107(a)` (p. 92) made `IRC § 55(d)(4)(A)(iii)` (`"subsection (j) of section 59 shall not apply"`) permanent (`congress.usc26.2026`). Although `irs.rp-25-32.2025 § 4.11` (p. 17) publishes `+$9,750` for `§ 59(j)`, `§ 55(d)(4)(A)(iii)` governs Form 6251 (and `§ 1(g)` kiddie-tax returns are already `Unsupported`).
5. **SALT Draft Discrepancy:** `irs.f1040es.2026` (p. 4) prints `$40,000 ($20,000 MFS)`, while `congress.pl119-21.2025 § 70120(b)` (p. 99), `irs.p505.2026` (pp. 3, 27), and cached draft `Schedule A (2026)` Line 5e (`irs.dft.f1040sa.2026`) specify **`$40,400 ($20,200 MFS)`** phased down over `$505,000` (`$252,500` MFS) to a `$10,000 ($5,000 MFS)` floor. Resolved in [`phase2-forms.md`](phase2-forms.md).
6. **Pending 2026 IRS Artifacts:** Final `Form 1040`, `i1040gi` (Tax Table + EIC Table), `Pub 596`, `i1040sca`, `i4562`, 2026 `§ 280F` Rev. Proc., `Form 2210`, `Form 8283`, and `Form 8995` (note: early-release drafts for `f1040`, `f1040sa`, `f2441`, `i2441`, `f8863`, `i8863`, `f4562`, `f1040se`, `f8582`, `f6251` plus `n-26-10` & `irb-26-29` are now cached and specified in [`phase2-forms.md`](phase2-forms.md)).

---

## Verification log

- **Independent Reviewer & Date:** Second-person independent verification (`2026-11-23`) per [`docs/CONVENTIONS.md#specs`](../../docs/CONVENTIONS.md#specs).
- **Source Registry Audit:** Verified all 52 source IDs cited in `Sources` are registered in `research/sources/*.toml`.
- **Primary Source Verification:**
  - `irs.rp-25-32.2025` (PDF pp. 9–36): Verified TY2026 Rate Tables 1–4 (`§ 4.01`), Kiddie Tax `$1,350/$13,500` (`§ 4.02`), Cap Gains `0%/15%` ceilings (`§ 4.03`), CTC/ACTC `$2,200/$1,700` (`§ 4.05`), EITC table & `$12,200` investment cap (`§ 4.06`), AMT exemptions/breakpoints/phaseouts (`§§ 4.10–4.11`), Educator `$350` (`§ 4.12`), Standard Deduction `$32,200/$24,150/$16,100`, `+$1,650/$2,050`, dep `$1,350/$450` (`§ 4.14`), Health FSA `$3,400/$680` (`§ 4.15`), QR `$5,300` (`§ 4.23`), `§ 179` (`§ 4.24`), QBI thresholds `$403,500/$201,775/$201,750` & `+$150k/+$75k` (`§ 4.26`), LTC caps (`§ 4.27`), SLI `$85k–$100k`/`$175k–$205k` (`§ 4.29`), Form 461 `$256k/$512k` (`§ 4.31`), FEIE `$132,900` (`§ 4.39`).
  - `irs.rp-25-19.2025` (PDF pp. 1–2): Verified HSA `$4,400/$8,750`, HDHP min deductibles `$1,700/$3,400`, OOP max `$8,500/$17,000`, Excepted HRA `$2,200`.
  - `irs.n-25-67.2025` (PDF pp. 1–6): Verified 401(k)/403(b)/457(b) `$24,500` + `$8,000` (50+) / `$11,250` (60–63), Roth catch-up `$150,000`, SIMPLE `$17,000/$18,100` + `$4,000/$5,250/$3,850`, `§ 415(c)` `$72,000`, Saver's Credit tiers (`$48.5k/$52.5k/$80.5k`, `$36.375k/$39.375k/$60.375k`, `$24.25k/$26.25k/$40.25k`), IRA `$7,500 + $1,100` & Trad/Roth MAGI phaseouts, QCD `$111,000/$55,000`.
  - `irs.f1040es.2026` & `irs.p505.2026`: Verified Rate Schedules + `< $100,000` Tax Table note, Worksheet 2-1/2-4..2-7 (`0%`/`15%` + `13b` `$201,775/$201,750/$403,550`), SS wage base `$184,500`, W-2 codes `TP`/`TT`, SALT `$40,400/$20,200` with `$10,000/$5,000` floor, Additional Medicare (`$200k` Single/HOH/QSS) & NIIT (`$250k` MFJ/QSS), ACA `400%` FPL cliff.
  - `congress.pl119-21.2025` & `congress.usc26.2026`: Verified `P.L. 119-21 §§ 70101–70120, 70201–70203, 70405, 70424–70425, 70501–70506, 70606` and codified IRC `§§ 24, 25B, 32, 55(d)(2)&(4), 56(b)(1)(D), 63(b)(4)&(c)(6), 170(p), 199A(a)&(i), 219(b)(5), 223(b)(3)`. Specifically confirmed `§ 170(p)` allows `$1,000` for Single/HOH/QSS/MFS (`$2,000` joint) and `§ 55(d)(4)(A)(ii)(IV)` substitutes `50%` across all of `§ 55(d)(2)` (making MFS AMT addback `50%` over `$640,200` up to `$70,100`, ending at `$780,400`).
  - Baseline forms (`irs.f1040.2025`, `irs.f1040s1a.2025`, `irs.f1040s2.2025`, `irs.f1040s3.2025`, `irs.f1040s8.2025`, `irs.f6251.2025`, `irs.i6251.2025`, `irs.f8880.2025`): Verified Form 1040/Schedules line numbering, Form 6251 lines 1a–1b (`sch1a.l37` only), and Form 8880 brackets/limit worksheet.
- **Exact Computational Audit:** Recomputed in Python (`decimal.Decimal`, `ROUND_HALF_UP`) all TY2026 bracket base taxes (`Tables 1–4`), parameter identities (`0.062 × $184,500 = $11,439.00`, AMT breakpoints/phaseout endpoints), and every line of Worked Examples 1–6 (`Ex1 l37 = $22`, `Ex2 l35a = $4,800`, `Ex3 l35a = $1,472`, `Ex4 l37 = $8,568`, `Ex5 l37 = $24,722`, `Ex6 l37 = $193`) — zero numeric discrepancy.
- **Canonical Node ID Cross-Check:** Verified compatibility with `t4a-session` (`us.f1040.{l11a,l11b,l12e,l14,l15,l16,l24,l35a,l37}`), `t4a-import` (`us.capital_loss.prior.{taxable_income,schd_l7,schd_l15,schd_l16,schd_l21}`, `us.schd.ws.next_carryover.{l8,l13}`), and `t4a-fed-2025` rule modules.
- **Discrepancies Found & Fixed:**
  1. **CTC Under-17 Date Cutoff & Example 2 Child Dates:** Fixed `dob >= 2010-01-02` -> **`dob >= 2010-01-01`** per `Rev. Rul. 2003-72` anniversary rule (`§ 24(c)(1)`); updated Example 2 Child B to `2010-01-01` (CTC) and Child C to `2009-12-31` (ODC).
  2. **Schedule 3 Clean Energy Line Mapping:** Fixed `sch3.l6f` (§ 30D Clean Vehicle), `sch3.l6m` (§ 25E Previously Owned Clean Vehicle, was misattributed to § 30C), and `sch3.l6j` (§ 30C Refueling Property after `2026-06-30`), plus `§ 45W` (`sch3.l6a`).
  3. **Capital Loss Sign (`us.f1040.l7a`):** Fixed `-us.schd.l21` -> **`us.schd.l21`** (`<= 0`, matching `f1040.rs`, `capital.rs`, and `t4a-import`).
  4. **Form 1040 Refund/Penalty Lines (`l35a`, `l36`, `l38`):** Added missing `us.f1040.l35a`, `l36`, and `l38` formulas and distinguished `l34` (Overpayment) vs `l35a` (Refund) in Worked Examples 2 and 3.
  5. **SALT MFS Floor:** Added missing **`$5,000 MFS`** floor alongside `$10,000` under Boundary #1 (`irs.p505.2026`, p. 3).
  6. **IRA/HSA Age Cutoffs:** Clarified day-before-birthday statutory cutoffs (`dob < 1972-01-02 [<= 1972-01-01]` for age 55+ HSA, `dob < 1977-01-02 [<= 1977-01-01]` for age 50+ IRA) and documented `t4a-fed-2025`'s current anniversary `age_on` discrepancy.
  7. **Canonical Input & Node IDs:** Aligned `us.filing_status` enum strings (`"single" | "mfj" | "mfs" | "hoh" | "qss"`), `t4a-import` carryover IDs, `us.f1040.ws.ssbenefits.l18`, `us.hsa.*.months.*.coverage`, `us.1098-e.*.box1`, `us.amt.*`, `us.person.*`, and payment/taxpayer boolean IDs with `t4a-fed-2025` / `t4a-session` / `t4a-import`, and refined Form 8959/8960 QSS splits in Section 3.
  8. **Resolved Open Questions #3 & #4:** Marked `§ 199A(i)` `$400` statutory override and `§ 55(d)(4)(A)(iii)` suppression of `§ 59(j)` as statutorily resolved; tightened `§ 170(p)` MFS `spouse.itemizes_separate` provisional `Unsupported` guard.
- **Phase-2 Cross-Reference Sync (`2026-11-23`):** Updated `Inputs`, `us.f1040.l12e`, `Conditions and Edge Cases`, and `Open Questions #5–#6` to cross-reference [`phase2-forms.md`](phase2-forms.md) for Schedule A, Form 2441, Form 8863, Split-Year Standard Mileage, Form 4562, and Schedule E / Form 8582, while preserving Form 8283, Form 2210, Form 8995-A, Form 8615 / 8814, Form 2555, specialty forms, and Form 1040 PDF export as `Unsupported`.

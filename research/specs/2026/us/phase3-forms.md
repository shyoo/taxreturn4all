# Federal Phase-3 Forms & Rules Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `phase3-forms`: `f8283` (Noncash Charitable Contributions, Sections A & B), `f5329` (Additional Taxes on Qualified Plans, IRAs, and Other Tax-Favored Accounts, Parts I–XI), `f2210` (Underpayment of Estimated Tax — Safe Harbors & Part III Regular Method), `f1040es` (2027 Estimated Tax Boundary & Form 1040 Line 36 Overpayment Applied), and `f1116` (Foreign Tax Credit — `§ 904(j)` Direct Election & Passive/General Category Core), plus `scha` / `sch2` / `sch3` / `f1040` / `f6251` Phase-3 integration |
| Sources | **2026–2027 Primary & Draft:** `irs.f5329.2026` (final 2026), `irs.dft.i5329.2026`, `irs.dft.f2210.2026`, `irs.dft.f1116.2026`, `irs.dft.i1116.2026`, `irs.dft.f1040s2.2026`, `irs.dft.f1040s3.2026`, `irs.dft.f1040sa.2026`, `irs.dft.f1040.2026`, `irs.dft.f1040s1a.2026`, `irs.irb-26-08.2026` (Rev. Rul. 2026-5), `irs.irb-26-22.2026` (Rev. Rul. 2026-10), `irs.rr-26-15.2026` (Rev. Rul. 2026-15), `irs.rr-26-25.2026` (Rev. Rul. 2026-25), `irs.rp-26-35.2026` (Rev. Proc. 2026-35), `irs.n-26-66.2026` (Notice 2026-66), `irs.rp-25-32.2025`, `irs.rp-25-19.2025`, `irs.n-25-67.2025`, `irs.f1040es.2026`, `irs.p505.2026`, `congress.pl119-21.2025`, `congress.usc26.2026`<br>**Continuous-Use / Structural Baseline References:** `irs.f8283.2025` (Rev. Dec 2025, verified identical to live `irs.gov/pub/irs-pdf/f8283.pdf`), `irs.i8283.2025` (Rev. Dec 2025, verified identical to live `irs.gov/pub/irs-pdf/i8283.pdf`), `irs.i2210.2025` (structural Part I–III instructions; live `i2210--dft.pdf` still serves 2025), `irs.i1040sca.2025`, `irs.i1040gi.2025`, `irs.p526.2025`, `irs.p590a.2025`, `irs.p590b.2025`, `irs.i6251.2025` |
| Author | Antigravity (Subagent 1C), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | partially supported (Phase-3 Federal TY2026 rules verified against pinned 2026 final/draft forms, quarterly `IRC § 6621` Revenue Rulings through `2027-04-15`, `P.L. 119-21`, and continuous-use Form 8283; explicit `Unsupported` boundaries documented below) |

---

## Pre-Release, Numbering & Rounding Conventions

1. **Primary Authority Coverage:**
   - **Form 8283:** Live `irs.gov/pub/irs-pdf/{f8283,i8283}.pdf` remain continuous-use `Rev. December 2025` (verified SHA-256 identical to `irs.f8283.2025` and `irs.i8283.2025`), integrated here with TY2026 Schedule A (`irs.dft.f1040sa.2026`), `0.5%` AGI floor (`§ 170(b)(1)(I)`), and `§ 68` `2/37` cap.
   - **Form 5329:** Final 2026 Form 5329 (`irs.f5329.2026`, Created 11/12/26) and draft 2026 instructions (`irs.dft.i5329.2026`, Nov 6, 2026) add **Part X** and **Part XI** (`Trump accounts`, `IRC § 530A`) and route taxes to **Schedule 2 Line 5** (Parts I, II, XI) and **Schedule 2 Line 18** (Parts III–X), reflecting TY2026 Schedule 2 renumbering (`irs.dft.f1040s2.2026`).
   - **Form 2210 & `§ 6621` Rates:** All four quarterly `IRC § 6621` underpayment rates covering TY2026 payment periods (`2026-04-15..2027-04-15`) are published and SHA-256 pinned (`6%` Q2 2026, `7%` Q3 2026, `7%` Q4 2026, `8%` Q1 2027 and Apr 1–15, 2027 per `§ 6621(b)(2)(B)`). Both Safe Harbors and full Part III Regular Method (`Section A` & `Section B`) are specified.
   - **Form 1040-ES (2027):** IRS has not yet published `2027 Form 1040-ES` (`irs.gov/pub/irs-pdf/f1040es.pdf` remains 2026; `f1040es--dft.pdf` is stale 2018), nor has an IRS publication pinned the 2027 Social Security wage base. Accordingly, `us.f1040.l36` overpayment applied is supported while 2027 `Form 1040-ES` SE/estimated-tax worksheets emit a cited `Unsupported` diagnostic (documenting already-published 2027 `Rev. Proc. 2026-35` and `Notice 2026-66` parameters for readiness).
   - **Form 1116:** `irs.dft.f1116.2026` and `irs.dft.i1116.2026` incorporate `P.L. 119-21`: Line 18 adds back the Schedule 1-A senior deduction (`IRC § 904(b)(6)`), and itemized deductions in Part I scale if `§ 68` applies.
2. **Whole-Dollar & Rational Arithmetic:** All calculations use exact `t4a_money::Money` / `Rate` (`Decimal`, `ROUND_HALF_UP`, `$0.50` rounds up; `clippy::float_arithmetic` denied). Intermediate Section B Form 2210 slices are rounded to whole cents (`ROUND_HALF_UP`) and summed before rounding `us.f2210.l19` to whole dollars; Form 1116 `l3f` and `l19` ratios round to 4 decimal places (`at least four decimal places` per `irs.dft.i1116.2026`, pp. 21, 29).

---

## 1. Form 8283 — Noncash Charitable Contributions (TY2026 Sections A & B)

### 1A. Routing, Substantiation & TY2026 Schedule A Integration

Per `irs.f8283.2025`, `irs.i8283.2025`, `irs.dft.f1040sa.2026`, and `phase2-forms.md` § 2:

1. **Non-Itemizer Noncash Gate (`IRC § 170(p)`):** Non-itemizer charitable deduction (`us.f1040.charity_non_itemizer`) applies strictly to cash/check/card contributions to `§ 170(b)(1)(A)` public charities (`P.L. 119-21 § 70424`). Any non-zero `us.charity.noncash` or `us.charity.noncash.*` for a non-itemizer **MUST emit an `Unsupported` diagnostic** (`congress.usc26.2026 § 170(p)`).
2. **Form 8283 Trigger (`us.f8283.required`):** `true` iff `us.f8283.noncash_before_limits > $500` (`us.param.charity.form8283`), or any single clothing/household item not in good used condition `> $500`, or `us.f8283.l0.has_noncash_carryover == true` (`irs.i8283.2025`, pp. 1, 12). Tested **before** AGI percentage limits and **before** the `0.5%` AGI floor.
3. **Section A vs. Section B Routing (`irs.i8283.2025`, pp. 1–3, 6–9):**
   - **Similar-item grouping (`similar_group_id`):** Sum claimed deductions across all items sharing a non-empty `similar_group_id` even across multiple donees. If `group_fmv > $5,000` (and not exempt Section A property), **all** items in that group route to Section B (even items `<= $500`).
   - **Section A Exceptions Over `$5,000`:** (i) Publicly traded securities (`is_publicly_traded_security == true`, excluding crypto/digital assets) stay on Section A at any amount; (ii) Qualified vehicles `> $500` limited to gross proceeds from sale (with Form 1098-C / `§ 170(f)(12)(B)` CWA attached) stay on Section A.
   - **Section B Required:** Non-exempt items or similar-item groups `> $5,000`; single clothing/household items `> $500` not in good used condition (`§ 170(f)(16)`, requiring `p4.appraisal_attached = true`); qualified vehicles `> $5,000` not limited to gross proceeds (`vehicle_exception_applies = true`, Form 1098-C Exceptions 1/2 + appraisal).
4. **TY2026 Schedule A Integration (`us.scha.l12..l15`, `l18`):**
   - Validated Section A (`us.f8283.a.l1.<0..4>.*`) and Section B (`us.f8283.b.l3.<0..3>.*`) rows combine into `us.f8283.noncash_before_limits` and map by category (`ordinary_first`, `capital_gain_first`, `capital_gain_other`) into Schedule A worksheet buckets `us.scha.ws.charity.l9`, `l8`, and `l6`, summing to **`us.scha.l12`** (gross noncash gifts before limits).
   - Schedule A applies the Pub 526 percentage limits (`60%`/`50%`/`30%`/`20%`) and then deducts the **TY2026 `0.5%` AGI floor (`us.scha.ws.charity.floor = round(0.005 * max(0, AGI))`, `§ 170(b)(1)(I)`)** in strict statutory bucket order `(D) capital_gain_other -> (C) capital_gain_first -> (B) ordinary_other -> [(E) conservation unsupported] -> (A) ordinary_first -> (G) cash_first` to produce **`us.scha.l13`** (`phase2-forms.md` § 2C).
   - **Carryforward Interaction (`§ 170(d)(1)(C)`):** Floor amounts absorbed by a bucket are permanently disallowed **unless** that bucket has percentage-limit excess `> $0` in 2026, in which case `absorbed_floor` adds to that bucket's 5-year carryforward (`2027..=2031`, `us.scha.ws.charity_carryover.<cat>.carryforward_2027.2026`).
   - Prior-year carryovers (`2021..=2025`, **not** subject to a second `0.5%` floor) absorb in FIFO order -> **`us.scha.l14`** (`2021` unused expires after TY2026). **`us.scha.l15 = us.scha.l13 + us.scha.l14`**, feeding `us.scha.ws.pre_sec68_total` and `§ 68` `2/37` cap (`us.scha.l18`).

### 1B. Inputs & Canonical Lines (`us.f8283.*`)

Matches `crates/t4a-fed-2025/src/rules/f8283.rs` and `f8283-section-b.md`, updated to TY2026 donation dates (`2026-01-01..=2026-12-31`):

| Line / Fact ID | Label / Role | Formula / Rule & Validation | Citation |
| :--- | :--- | :--- | :--- |
| `us.f8283.l0.{family_passthrough,entity_name,entity_tin}` | Pass-through header | `Unsupported` if `true` / non-empty | `irs.f8283.2025`, p. 1 |
| `us.f8283.l0.has_noncash_carryover`, `prior_8283_copies_attached` | Prior noncash carryover | If `has_noncash_carryover && !prior_8283_copies_attached` -> `Unsupported` | `irs.i8283.2025`, p. 12 |
| `us.f8283.a.l1.<r>.*` (`r in 0..=4`) | Section A Line 1 (`A..D` + overflow `4`) | `donee`, `is_vehicle`, `vin` (17-char zero-left-padded), `description`, `date_contributed` (`2026`), `date_acquired`, `acquisition_manner`, `basis`, `fmv`, `fmv_method`, `category`, `is_publicly_traded_security`, `held_over_12_months`, `is_clothing_or_household`, `is_good_used_condition`, `similar_group_id`, `acknowledgment`, `vehicle_1098c_attached`, `vehicle_gross_proceeds_limited`. `row_count > 5` -> `Unsupported` | `irs.f8283.2025`, p. 1; `irs.i8283.2025`, pp. 2, 6–8 |
| `us.f8283.a.l1.<r>.{date_acquired,acquisition_manner,basis}` | Section A column waivers | Waived (`blank`) if item (or similar-group) `<= $500`; `basis` waived for publicly traded stock held `> 12` mos without `elects_50pct_basis` | `irs.f8283.2025`, p. 1 Note; `irs.i8283.2025`, p. 8 |
| `us.f8283.a.l1_total_claimed` | Section A claimed total | Sum of valid Section A `fmv` (`<= basis` when `!held_over_12_months` or `ordinary_first` or `elects_50pct_basis`) | `irs.f8283.2025`, p. 1 |
| `us.f8283.b.l2.property_type` | Section B Part I Line 2 | Boxes `a`–`l` (`a` Art `>= $20k`, `b`/`b(1)` Conservation, `c` Art `< $20k`, `d` Real Estate, `e` Equipment, `f` Nonpublic Securities, `g` Collectibles, `h` IP, `i` Vehicles, `j` Clothing/HH, `k` Digital Assets, `l` Other). Only 1 box (except `b + b(1)`) | `irs.f8283.2025`, p. 1, Line 2; `irs.i8283.2025`, p. 9 |
| `us.f8283.b.l3.<r>.*` (`r in 0..=3`) | Section B Line 3 (`A..C` + overflow `3`) | `description`, `condition`, `appraised_fmv`, `date_acquired`, `acquisition_manner`, `basis`, `bargain_sale_received`, `qcc_relevant_basis`, `amount_claimed`, `category`, `held_over_12_months`, `is_tangible_personal_property`, `acknowledgment`. `row_count > 4` -> `Unsupported` | `irs.f8283.2025`, p. 1, Line 3; `irs.i8283.2025`, p. 10 |
| `us.f8283.b.l3.<r>.deductible_claim` | Section B row deductible claim | If gates pass: if `!held_over_12_months || category == ordinary_first || (is_tangible_personal_property && p5.unrelated_use) || (category == capital_gain_first && elects_50pct_basis)` -> `min(appraised_fmv, basis)`; else `appraised_fmv` | `irs.i8283.2025`, pp. 3–4, 11; `irs.p526.2025`, pp. 19–20, 25 |
| `us.f8283.b.p3.{required,items,donor_signed}` | Part III Donor Statement | Required iff any Section B row has `appraised_fmv <= $500` (inside a `> $5,000` group); missing `donor_signed` -> blocking `Error` | `irs.f8283.2025`, p. 2, Part III |
| `us.f8283.b.p4.*` | Part IV Appraiser Declaration | `appraiser_name`, `title`, `identifying_number`, `business_address`, `city_state_zip`, `signed`, `date_signed` (`date_contributed - 60 days <= p4.date_signed <= return_due_date`), `appraisal_received_on_time`, `fee_not_percentage`, `appraisal_attached`, `multiple_appraisers` | `irs.f8283.2025`, p. 2, Part IV; `irs.i8283.2025`, pp. 9, 11–12; `irs.p526.2025`, pp. 32–34 |
| `us.f8283.b.p5.*` | Part V Donee Acknowledgment | `date_received` (in `2026`), `unrelated_use`, `donee_name`, `donee_ein`, `donee_address`, `donee_city_state_zip`, `authorized_title`, `signed`, `date_signed`, `impossible_explanation_attached`, `vehicle_1098c_attached`, `vehicle_exception_applies` | `irs.f8283.2025`, p. 2, Part V; `irs.i8283.2025`, pp. 7, 11 |
| `us.f8283.noncash_before_limits` | Pre-AGI noncash total | `us.f8283.a.l1_total_claimed + us.f8283.b.l3_total_claimed` -> feeds `us.scha.ws.charity.{l6,l8,l9}` -> `us.scha.l12` | `irs.dft.f1040sa.2026`, Line 12 |

### 1C. Form 8283 Validation Gates & `Unsupported` Boundaries

- **Blocking `Error` (`deductible_claim = $0`):** Missing `§ 170(f)(8)` CWA (`acknowledgment = false` on gift `>= $250`); missing `p4.signed`, `appraisal_received_on_time = false`, `fee_not_percentage = false`, or `p4.date_signed` earlier than **`60` days before contribution date**; missing `p5.signed` (without `impossible_explanation_attached`); missing `p3.donor_signed` when `p3.required = true`; clothing/household item `<= $500` not in good used condition (`§ 170(f)(16)`); vehicle `> $500` without Form 1098-C (`vehicle_1098c_attached = false`); multiple Line 2 boxes (other than `b + b(1)`).
- **Explicit `Unsupported` Boundaries:**
  1. **Art `>= $20,000`** (`l2.property_type == a`) without `p4.appraisal_attached = true` (`irs.i8283.2025`, pp. 8–9).
  2. **Deduction `> $500,000`** for any item or similar-item group without `p4.appraisal_attached = true` (`§ 170(f)(11)(D)`, `irs.i8283.2025`, pp. 9, 12).
  3. **Single clothing/household item `> $500` not in good used condition** without `p4.appraisal_attached = true` (`irs.i8283.2025`, pp. 6, 8–9).
  4. **Qualified Conservation Contributions (`l2.property_type == b` or `b(1)`, or `qcc_relevant_basis != $0`)** (`irs.i8283.2025`, pp. 1, 4–6, 9–10).
  5. **Part II Partial Interests (`l4a` / `has_partial_interest`) or Restricted Use (`l5a..l5c`)**, **Intellectual Property (`box h` / Form 8899)**, **Bargain Sales (`col (g) > $0`)**, **Pass-through K-1 (`l0.*` / `col (i)`)**, **Multiple separate Section B forms / `> 4` Section B rows / `> 5` Section A rows / multiple appraisers**, `impossible_explanation_attached`, `reasonable_cause_attached`, and **Non-itemizer noncash (`us.charity.noncash.*`, `§ 170(p)`)**.

---

## 2. Form 5329 — Additional Taxes on Qualified Plans, IRAs, and Other Tax-Favored Accounts (TY2026 Parts I–XI)

### 2A. Critical TY2026 Schedule 2 Renumbering & Form 5329 Scope

Per final **`irs.f5329.2026`** (Created 11/12/26), draft **`irs.dft.i5329.2026`**, and draft **`irs.dft.f1040s2.2026`**:
- **Schedule 2 Line 5** *(shifted from Line 8 in 2025)*: Additional tax on early distributions / certain account distributions from **Form 5329 Part I (`l4`)**, **Part II (`l8`)**, and **Part XI (`l63`)**, plus direct 10% entry (`us.early_distribution.taxable`, with double-count guard when 1099-R code `1`/`S` is also present). Feeds `us.sch2.l15`.
- **Schedule 2 Line 18** *(separated from Line 8 in 2025)*: Additional tax on excess contributions or accumulations from **Form 5329 Part III (`l17`)**, **Part IV (`l25`)**, **Part V (`l33`)**, **Part VI (`l41`)**, **Part VII (`l49`)**, **Part VIII (`l51`)**, **Part IX (`l55`)**, and **Part X (`l61`)**. Feeds `us.sch2.l20`.
- **Schedule 2 Alignment (`sch2.rs` — Non-Breaking Wave 3 Wiring):** `crates/t4a-fed-2026/src/rules/sch2.rs` currently uses **2025 Schedule 2 line IDs** (`l2`, `l3`, `l4`, `l11` [all `f8959.l18`], `l12` [NIIT `f8960.l17`], `l17c` [HSA `f8889.nonqualified_tax`], `l21`), whereas `irs.dft.f1040s2.2026` renumbers: `us.sch2.l4` = `us.schse.l12`; `us.sch2.l5` = Form 5329 Parts I + II + XI; **`us.sch2.l6` = `us.f8960.l17`** (NIIT, moved from `l12`, which becomes `§ 965`); `us.sch2.l11` = `us.f8959` SE Add'l Medicare (with `l17b` newly split out for Medicare wages/RRTA); **`us.sch2.l13c` = `us.f8889.nonqualified_tax`** (HSA 20%, moved from `l17c`, which becomes W-2 box 12 uncollected SS/Med); `us.sch2.l14 = sum(l13a..l13z)`; `us.sch2.l15 = l4 + l5 + l6 + l7 + l8 + l9 + l10 + l11 + l14` *(excludes `l12` § 965 per draft line 15)*; `us.sch2.l18` = Form 5329 Parts III–X; `us.sch2.l20 = l16c + l17d + l18 + l19c` (where `l17d = l17a + l17b + l17c`); **`us.sch2.l21 = l15 + l20`** -> `us.f1040.l23`. In Wave 3: (i) **preserve `us.sch2.l4` and `us.sch2.l21`** (asserted by `fed_2026_scenarios.rs`) and do not drop `f8959`, `f8960`, or `f8889` from `l21`; (ii) register `us.sch2.l1z` (`$0` in core scope for `f1116.l20`), `l5`, `l6`, `l13c`, `l14`, `l15`, `l18`, `l20` (keeping combined `f8959.l18` on `l11` with `l17b = $0`, or splitting SE vs wage/RRTA cleanly without double-counting); and (iii) update `f8960.rs` (`l6`) and `f8889.rs` (`l13c`) labels/comments.

### 2B. Form 5329 Lines (`us.f5329.{taxpayer,spouse}.*`, `irs.f5329.2026`)

Evaluated separately for `person in {taxpayer, spouse}` and summed into `us.sch2.l5` and `us.sch2.l18`:

| Part & Lines | Label & Statutory Rule | Formula & TY2026 Parameters | Citation |
| :--- | :--- | :--- | :--- |
| **Part I (`l1..l4`)** -> `us.sch2.l5` | Early Distributions (`10%` / `25%` SIMPLE) | `l1` = taxable early distributions from `1099-R` code `1` (IRA pro-rata taxable or pension `box2a`), code `S` (SIMPLE IRA first 2 years), or `us.retirement.<p>.{early_taxable,simple_early_taxable}` (excl. qualified disaster recovery `Form 8915-F`); `l2` = confirmed exception (`03, 10, 12, 15, 18, 21`; `01, 02, 04..09, 11, 13, 14, 16, 17, 19, 20, 22, 23, 24 [LTC Notice 2026-33]` -> `Unsupported` unless full worksheet); `l3 = max(0, l1 - l2)`; `l4 = round(0.10 * ord_rem) + round(0.25 * simple_rem)` | `irs.f5329.2026`, p. 1; `irs.dft.i5329.2026`, pp. 3–6 |
| **Part II (`l5..l8`)** -> `us.sch2.l5` | Coverdell ESA / QTP / ABLE Distributions (`10%`) | `l5` = taxable ESA/QTP (`Sch 1 l8z`) or ABLE (`Sch 1 l8q`) distributions; `l6` = confirmed exclusion (death/disability/scholarship/academy/`§ 25A` coordination); `l7 = max(0, l5 - l6)`; `l8 = round(0.10 * l7)` (`Unsupported` if `l5 > 0` without explicit exception confirmation) | `irs.f5329.2026`, p. 1; `irs.dft.i5329.2026`, p. 6 |
| **Part III (`l9..l17`)** -> `us.sch2.l18` | Traditional IRA Excess (`6%`) | Excludes Trump accounts `< age 18`. `l9` = 2025 `f5329.l16` if 2025 `l17 > 0`; `l10 = max(0, ira_cap - trad - roth)` (`$7,500` or `$8,600` if `dob < 1977-01-02`); `l11` = `f8606.l15c`; `l12` = historical returned excess (`Unsupported` without prior-year limit proof); `l13 = l10 + l11 + l12`; `l14 = max(0, l9 - l13)`; `l15` = new 2026 excess (excl. timely `§ 408(d)(4)` returns; corrective earnings taxed in 2026, Exc. `21`); `l16 = l14 + l15`; **`l17 = round(0.06 * min(l16, dec31_2026_trad_fmv))`** | `irs.f5329.2026`, p. 1; `irs.dft.i5329.2026`, pp. 6–7; `irs.n-25-67.2025`, pp. 4–5 |
| **Part IV (`l18..l25`)** -> `us.sch2.l18` | Roth IRA Excess (`6%`) | `l18` = 2025 `f5329.l24` if 2025 `l25 > 0`; `l19 = max(0, roth_cap - roth_contrib)` using 2026 MAGI phaseouts (`$153k–$168k` Single/HOH/MFS-apart; `$242k–$252k` MFJ/QSS; `$0–$10k` MFS-together); `l20` = Roth distributions (full liquidation `>= l18`); `l21 = l19 + l20`; `l22 = max(0, l18 - l21)`; `l23` = new 2026 Roth excess; `l24 = l22 + l23`; **`l25 = round(0.06 * min(l24, dec31_2026_roth_fmv))`** | `irs.f5329.2026`, p. 1; `irs.dft.i5329.2026`, pp. 7–8; `irs.n-25-67.2025`, p. 4 |
| **Part V (`l26..l33`)** -> `us.sch2.l18` | Coverdell ESA Excess (`6%`) | `$2,000` limit (`l27`), `6% * min(l32, year_end_fmv)` — **explicit `Unsupported`** if Coverdell inputs non-zero (contributor MAGI / multi-contributor allocation out of scope) | `irs.f5329.2026`, p. 2; `irs.dft.i5329.2026`, p. 8 |
| **Part VI (`l34..l41`)** -> `us.sch2.l18` | Archer MSA Excess (`6%`) | Dependent on Form 8853 — **explicit `Unsupported`** if non-zero | `irs.f5329.2026`, p. 2; `irs.dft.i5329.2026`, pp. 8–9 |
| **Part VII (`l42..l49`)** -> `us.sch2.l18` | HSA Excess (`6%`) | `l42` = 2025 `f5329.l48` if 2025 `l49 > 0`; `l43 = max(0, f8889.l12 - f8889.l2)` (`$4,400 / $8,750 / +$1,000` `dob < 1972-01-02`); `l44 = f8889.l16`; `l45 = l43 + l44`; `l46 = max(0, l42 - l45)`; `l47 = f8889.excess_contributions` (excl. timely withdrawn + employer excess); `l48 = l46 + l47`; **`l49 = round(0.06 * min(l48, dec31_2026_hsa_fmv))`** | `irs.f5329.2026`, p. 2; `irs.dft.i5329.2026`, p. 9; `irs.rp-25-19.2025` |
| **Part VIII (`l50..l51`)** -> `us.sch2.l18` | ABLE Account Excess (`6%`) | `l50` = excess over **`$20,000`** base 2026 limit (`§ 529A(b)(2)(B)(i)`) (excl. timely returned + rollovers; `Unsupported` if employed-beneficiary `§ 529A(b)(2)(B)(ii)` or QTP rollover limit claimed); **`l51 = round(0.06 * min(l50, dec31_2026_able_fmv))`** | `irs.f5329.2026`, p. 2; `irs.dft.i5329.2026`, p. 9; `irs.rp-25-32.2025` |
| **Part IX (`l52a..l55`)** -> `us.sch2.l18` | Excess Accumulation / Missed RMD (`10%` / `25%`) | `l52a/l53a` (full shortfall distributed within correction window): **`l54a = round(0.10 * max(0, l52a - l53a))`**; `l52b/l53b` (all other plans): **`l54b = round(0.25 * max(0, l52b - l53b))`**; **`l55 = l54a + l54b`**. (`Unsupported` if `"RC"` reasonable-cause waiver requested or custodian/user RMD `l52a/l52b` omitted) | `irs.f5329.2026`, p. 3; `irs.dft.i5329.2026`, pp. 9–11 |
| **Part X (`l56..l61`)** -> `us.sch2.l18` | **NEW 2026:** Trump Account Excess (`§ 530A`, `6%`) | Growth period (`beneficiary < 18` at end of 2026). `l56 = $0` for 2026; `l57` = excess over **`$5,000`** (contributions began July 4, 2026; excludes exempt rollovers / `§ 6434` pilot); `l59` = `§ 530A(d)(5)` timely distributed excess principal; **`l61 = round(0.06 * min(l60, dec31_2026_trump_fmv))`** *(FMV cap added in final `irs.f5329.2026`)* | `irs.f5329.2026`, p. 3; `irs.dft.i5329.2026`, pp. 10–11; `P.L. 119-21` |
| **Part XI (`l62..l63`)** -> `us.sch2.l5` | **NEW 2026:** Trump Account Excess Earnings (`100%`) | `l62 = 1099-R box 7d` earnings attributable to excess Trump account contributions distributed; **`l63 = l62`** (`100%` tax) | `irs.f5329.2026`, p. 3; `irs.dft.i5329.2026`, p. 11 |

### 2C. Form 5329 `Unsupported` Boundaries

- **Parts V, VI, X, & XI (`Coverdell`, `Archer MSA`, `Trump Accounts § 530A`):** Emit `Unsupported` whenever non-zero inputs (`us.f5329.<p>.l26..l41`, `l56..l63`, `1099-R` box `7d`, or `us.retirement.<p>.unsupported_parts`) are present, pending Form 8853 / Form 4547 / Trump Account eligibility rules.
- **Part II & Part IX Sub-Gates:** Emit `Unsupported` for Part II (`l5 > 0` without confirmed exclusion), Part IX `"RC"` reasonable-cause waiver requests (`i5329`, p. 11), or Part IX without explicit custodian/user RMD inputs `l52a`/`l52b`.
- **Part I Specialty Exceptions:** Exception codes `01, 02, 04..09, 11, 13, 14, 16, 17, 19, 20, 22, 23, 24` (`Notice 2026-33` LTC), mixed ordinary/SIMPLE exception allocation, early Roth conversion recapture, and historical returned excess `l12` emit `Unsupported` (`f5329.md` & `retirement.rs`).

---

## 3. Form 2210 & Form 1040-ES — Underpayment Penalty & 2027 Estimated Tax

### 3A. Form 2210 Part I Safe Harbors & Part II Filing Flags (`irs.dft.f2210.2026`)

| Line ID | Label / Role | Formula / Rule | Citation |
| :--- | :--- | :--- | :--- |
| `us.f2210.l1` | 2026 tax after credits | `us.f1040.l22` | `irs.dft.f2210.2026`, Line 1 |
| `us.f2210.l2` | Other taxes | Sum of TY2026 Schedule 2 lines (mapped from `i2210 (2025)` p. 2 pending `i2210 (2026)`): `l4` (SE) + `l5` (Form 5329 Parts I, II, XI only; excl. excess-contrib/accumulations `l18`) + `l6` (NIIT; excl. `l12` § 965) + `l7..l11` (installment interest, LIHTC/EPE recapture, Add'l Medicare SE) + `l13a, 13c..13j, 13l, 13z` + `l17a` (excl. household exception) + `l17b` (Add'l Medicare wages/RRTA) | `irs.dft.f2210.2026`, Line 2; `irs.dft.f1040s2.2026`; `irs.i2210.2025`, p. 2 |
| `us.f2210.l3` | Refundable credits (negative) | `-(us.f1040.l27a + us.f1040.l28 + us.f1040.l29 + us.f1040.l30 + us.sch3.l9 + us.sch3.l12 + us.sch3.l13b)` *(plus `75%` of `§ 1062(a)` election; `l30` Form 8839, `sch3.l9`, and `§ 1062` are `Unsupported`)* | `irs.dft.f2210.2026`, Line 3; `irs.dft.f1040.2026`, Line 30; `irs.dft.f1040s3.2026`; `irs.i2210.2025`, p. 3 |
| `us.f2210.l4` | Current year tax | `l1 + l2 + l3`. **Safe harbor:** if `< $1,000` -> `penalty = $0`, stop | `irs.dft.f2210.2026`, Line 4 |
| `us.f2210.l5` | `90%` of 2026 tax | `round(0.90 * l4)` (`66⅔%` Form 2210-F farmers/fishers `Unsupported`) | `irs.dft.f2210.2026`, Line 5 |
| `us.f2210.l6` | Withholding taxes | `us.f1040.l25d + us.sch3.l11` (no estimated payments) | `irs.dft.f2210.2026`, Line 6 |
| `us.f2210.l7` | Net tax after withholding | `l4 - l6`. **Safe harbor:** if `< $1,000` -> `penalty = $0`, stop | `irs.dft.f2210.2026`, Line 7 |
| `us.f2210.l8` | Prior-year (2025) safe harbor | `us.prior.tax_2025 * (1.10 if us.prior.agi_2025 > high_agi_thresh else 1.00)`, where `high_agi_thresh = $150,000` (`$75,000` if 2026 `MFS`). Blank if `!us.prior.return_filed_12_months` | `irs.dft.f2210.2026`, Line 8; `irs.i2210.2025`, pp. 1, 3–4 |
| `us.f2210.l9` | Required annual payment | `l5` if `l8` blank else `min(l5, l8)` | `irs.dft.f2210.2026`, Line 9 |
| **Safe Harbor Gates** | Penalty `= $0` | `penalty = $0` if `l4 < $1,000`, `l7 < $1,000`, `l6 >= l9`, or Exception 1 (`us.prior.no_tax_liability_2025 && us.prior.citizen_resident_all_2025 && us.prior.return_filed_12_months`) | `irs.dft.f2210.2026`, p. 1; `irs.i2210.2025`, p. 1 |
| `us.f2210.boxA..boxE` | Part II reasons for filing | `boxA` (full waiver), `boxB` (partial waiver), `boxC` (`Schedule AI`: 2026 Line 29 prorated SS limits `$46,125 / $76,875 / $123,000 / $184,500`), `boxD` (actual WH dates) -> `Unsupported`; `boxE` (joint status mismatch 2025 vs 2026 & `l8 < l5`) -> file Page 1 | `irs.dft.f2210.2026`, pp. 1, 3 |

### 3B. Form 2210 Part III Regular Method & Verified TY2026–2027 `§ 6621` Rates

All four quarterly `IRC § 6621` underpayment interest rates covering `2026-04-15..2027-04-15` are published and SHA-256 pinned:

| Period / Parameter | Dates / Values | Max Full Days `(a)/(b)/(c)/(d)` | Primary Source |
| :--- | :--- | :--- | :--- |
| **Installment Due Dates** | `(a) 2026-04-15`, `(b) 2026-06-15`, `(c) 2026-09-15`, `(d) 2027-01-15` *(none fall on Sat/Sun)* | `—` | `irs.dft.f2210.2026`, p. 2 |
| **Early Return Cutoff** | **`2027-02-01`** *(`2027-01-31` is Sunday -> Monday `2027-02-01` under `§ 7503`)* | `—` | `irs.f1040es.2026`, pp. 4–5; `irs.p505.2026`, p. 25 |
| **Rate Period 1 (`RP1`)** | `2026-04-16 ..= 2026-06-30`: **`6%`** (`Rate::new(6, 100)`) | `76 / 15 / — / —` | `irs.irb-26-08.2026` (`Rev. Rul. 2026-5`, p. 542) |
| **Rate Period 2 (`RP2`)** | `2026-07-01 ..= 2026-09-30`: **`7%`** (`Rate::new(7, 100)`) | `92 / 92 / 15 / —` | `irs.irb-26-22.2026` (`Rev. Rul. 2026-10`, p. 1515) |
| **Rate Period 3 (`RP3`)** | `2026-10-01 ..= 2026-12-31`: **`7%`** (`Rate::new(7, 100)`) | `92 / 92 / 92 / —` | `irs.rr-26-15.2026` (`Rev. Rul. 2026-15`, p. 2) |
| **Rate Period 4 (`RP4`)** | `2027-01-01 ..= 2027-04-15`: **`8%`** (`Rate::new(8, 100)`) | `105 / 105 / 105 / 90` | `irs.rr-26-25.2026` (`Rev. Rul. 2026-25`, p. 2; `§ 6621(b)(2)(B)`) |

- **Section A (`us.f2210.l10..l18.<a..d>`):** Identical structure to `f2210-regular.md` § 3.1 (`l10.<c> = round(0.25 * l9)`; `l11.<c> = round(0.25 * l6)` + dated `us.estimated_payment.*` + `prior_overpayment_applied` on `2026-04-15` + `return_balance_paid` in `(d)` if `return_filed_date <= 2027-02-01` and paid in full; carry forward `l18` / shortfall `l16 + l17` across columns `a -> b -> c -> d`).
- **Section B (`us.f2210.ws.b.l1a..l14` -> `us.f2210.l19` -> `us.f1040.l38`):**
  1. Chronological FIFO payment pool matches `f2210-regular.md` § 3.2 (including Q2–Q4 equal-quarter withholding `round(0.25 * l6)` on `2026-06-15`, `2026-09-15`, and `2027-01-15` per `IRC § 6654(b)(2),(g)(1)`).
  2. For each slice `(c, amount, slice_start, slice_end)` overlapping `rp in {RP1, RP2, RP3, RP4}` by `days` (`> 0`), compute cents (`ROUND_HALF_UP`): `amount.mul_rate(Rate::new(days * rate_pct, 36500))`.
  3. Sum all slice penalties in cents to `us.f2210.ws.b.l14`, round to whole dollars for `us.f2210.l19`.
  4. **Form 1040 Line 38 Wiring:** `f1040.rs` already computes `l36 = min(apply_to_estimated_tax, max(0, l34 - l38))`, `l35a = max(0, l34 - l38 - l36)`, and `l37 = max(0, l24 + l38 - l33)` (where `l24` equals draft `24a`/`24c` with `24b = $0`). In Wave 3, remove/gate the `l38 > $0` `Unsupported` guard in `f1040.rs` so when `us.f2210.compute_regular_penalty == true` (and no `Unsupported` box A/B/C/D applies), `us.f1040.l38 = us.f2210.l19`; when `false` (default Phase-1/IRS-billing mode) and `l9 > l6`, leave `us.f1040.l38 = $0` and emit an `Info` diagnostic with Section A shortfalls (`irs.dft.f2210.2026`, p. 1).

### 3C. 2027 Form 1040-ES & Next-Year Overpayment Boundary

- **Supported (`us.f1040.l36`):** Election to apply 2026 overpayment to 2027 estimated tax (`us.refund.apply_to_estimated_tax`, capped at `max(0, l34 - l38)`).
- **Published 2027 IRS Parameters (Ready for Reference):**
  - `irs.rp-26-35.2026` (`Rev. Proc. 2026-35`): 2027 Standard Deduction **`$16,600`** (`Single`/`MFS`), **`$33,200`** (`MFJ`/`QSS`), **`$24,925`** (`HOH`), `+$1,700` married / `+$2,100` unmarried 65+/blind, dependent min `$1,400` / `+$500`; 2027 Tax Rate Tables (`10%` to `$12,800 / $25,600 / $18,250`); 2027 Capital Gains, EITC (`$12,600` inv limit), CTC (`$2,300` / `$1,800`), QBI (`$416,600 / $208,325 / $208,300`; `$415` min).
  - `irs.n-26-66.2026` (`Notice 2026-66`): 2027 IRA limit `$7,500` (`+$1,100`), 401(k) `$25,500` (`+$8,500` / `$11,750` ages 60–63), Saver's Credit ABLE brackets (`$50k/$54k/$83k` MFJ).
- **Explicit `Unsupported` Boundary (`us.f1040es.*` / `us.es2027.*`):** Until IRS publishes **`2027 Form 1040-ES`** (establishing the 2027 IRS Social Security wage base and 2027 Estimated Tax Worksheet layout/§ 170(p)/Sch 1-A rules), any non-zero `us.f1040es.*` / `us.es2027.*` input **MUST emit a cited `Unsupported` diagnostic** rather than extrapolating or mixing unpinned SSA wage-base figures.

---

## 4. Form 1116 — Foreign Tax Credit (TY2026 `§ 904(j)` Election & Passive/General Core)

### 4A. `IRC § 904(j)` Direct Election Preserved (`<= $300 / $600 MFJ`)

Per `irs.dft.i1116.2026` (pp. 2–3) and `foreign_tax_credit.rs`:
- Eligible iff: (1) individual (not estate/trust), (2) all foreign-source gross income is **passive category** reported on qualified payee statements (`1099-DIV`, `1099-INT`, etc.), (3) total creditable foreign taxes paid `<= $300` (`$600` MFJ), (4) no `l12` reductions, redeterminations, or carryover claims/generation, and (5) `us.foreign_tax.is_eligible_individual = true` and `1099-div.*.foreign_tax.is_eligible = true`.
- Result: `us.sch3.l1 = min(paid, us.f1040.l16)`, and per `irs.i6251.2025` (p. 10), the same direct credit passes to `us.f6251.l8` (`us.amt.foreign_tax_credit`) when AMT is computed.

### 4B. Full Form 1116 Core (`passive` and `general` Categories, `irs.dft.f1116.2026`)

When `§ 904(j)` does not apply (e.g., creditable taxes `> $300 / $600`, or `general` category wages/active business income), compute separate Forms 1116 for `cat in {passive, general}` (`us.f1116.<cat>.*`, up to 3 country columns `A, B, C` summed to category total):

| Line ID | Part / Label | Formula / Rule | Citation |
| :--- | :--- | :--- | :--- |
| `us.f1116.<cat>.gross_foreign_income` (`l1a`) | Part I Line 1a | Sum of USD foreign-source gross income in `<cat>` across countries `A..C` (`<cat>` = `passive` or `general`) | `irs.dft.f1116.2026`, p. 1; `irs.dft.i1116.2026`, pp. 19–20 |
| `us.f1116.<cat>.l2` | Part I Line 2 | Deductions definitely related to `l1a` (excl. interest) | `irs.dft.f1116.2026`, p. 1; `irs.dft.i1116.2026`, p. 20 |
| `us.f1116.<cat>.l3a` | Part I Line 3a | If `!us.f1040.itemizes`: `us.std_deduction.total` (excl. `charity_non_itemizer`); else `us.scha.l4 + (taxes.sales if elected else 0) + taxes.real_estate + taxes.personal_property` *(note: if `§ 68` applies on `scha.l18`, `Unsupported` unless single-line exception or scaled by `1 - sec68_reduction / pre_sec68_total`)* | `irs.dft.f1116.2026`, p. 1; `irs.dft.i1116.2026`, p. 20 |
| `us.f1116.<cat>.l3b` | Part I Line 3b | Other non-definitely-related deductions (`Sch 1` adjustments excl. `l21` SLI, `Sch A` charity `l15`, etc.; **excl. `Sch 1-A` senior deduction [`us.sch1a.l37` in `sch1a.rs`, draft line 43]** and `Sch 1-A` car loan interest [`us.sch1a.l30` in `sch1a.rs`, draft line 36]) | `irs.dft.f1116.2026`, p. 1; `irs.dft.i1116.2026`, pp. 2, 19 |
| `us.f1116.<cat>.l3c..l3g` | Part I Lines 3c–3g | `l3c = l3a + l3b`; `l3d = l1a`; `l3e = gross_worldwide_income` (all sources); **`l3f = min(1, round_4_dec(l3d / l3e))`**; `l3g = round(l3c * l3f)` | `irs.dft.f1116.2026`, p. 1; `irs.dft.i1116.2026`, pp. 20–21 |
| `us.f1116.<cat>.l4a`, `l4b` | Part I Lines 4a–4b | If total gross foreign income (all baskets) `<= $5,000`: `l4a = l4b = $0`. Else `l4a = round(us.scha.l8e * l3f)` (if itemizing) and `l4b = apportioned_other_interest` (incl. asset-apportioned SLI `sch1.l21` & car loan interest `us.sch1a.l30` [draft line 36]) | `irs.dft.f1116.2026`, p. 1; `irs.dft.i1116.2026`, pp. 20–21 |
| `us.f1116.<cat>.l5..l7` | Part I Lines 5–7 | `l5 = foreign_losses` (`Unsupported` if `> 0`); `l6 = l2 + l3g + l4a + l4b + l5`; `l7 = l1a - l6` | `irs.dft.f1116.2026`, p. 1 |
| `us.f1116.<cat>.l8`, `l9..l14` | Parts II–III Foreign Taxes | `l8 = l9 = sum(creditable USD foreign taxes paid/accrued in <cat>)`; `l10 = $0` (carryovers `Unsupported`); `l11 = l9`; `l12 = tax_reductions`; `l13 = $0` (`HTKO` `Unsupported`); `l14 = max(0, l11 - l12)` | `irs.dft.f1116.2026`, pp. 2–3; `irs.dft.i1116.2026`, pp. 21–24 |
| `us.f1116.<cat>.l15..l17` | Part III Foreign Taxable | `l15 = l7`; `l16 = $0` (loss/recapture `Unsupported` if `l15 < 0` or U.S. loss); `l17 = max(0, l15 + l16)` | `irs.dft.f1116.2026`, p. 3 |
| `us.f1116.l18` | **UPDATED 2026 (`§ 904(b)(6)`)** | `max(0, (us.f1040.l11b - us.f1040.l14) + us.sch1a.l37)` (worldwide taxable income **adding back Schedule 1-A senior deduction**, where `us.sch1a.l37` in `sch1a.rs` = draft `irs.dft.f1040s1a.2026` line 43) | `irs.dft.f1116.2026`, Line 18; `irs.dft.i1116.2026`, pp. 2, 25–26 |
| `us.f1116.<cat>.l19..l24` | Part III Limitation & Credit | If `l17 <= 0 || l18 <= 0`: `l19 = 0`; else **`l19 = min(1, round_4_dec(l17 / l18))`**. `l20 = us.f1040.l16 + us.sch2.l1z` (excl. NIIT, SE, Form 4972; register `us.sch2.l1z = $0` in `sch2.rs`). `l21 = round(l20 * l19)`; `l22 = $0`; `l23 = l21`; **`l24 = min(l14, l23)`** | `irs.dft.f1116.2026`, p. 3; `irs.dft.i1116.2026`, pp. 26–29 |
| `us.f1116.l25..l35` | Part IV Summary -> `us.sch3.l1` | `l27 = passive.l24`; `l28 = general.l24`; `l25 = l26 = l29 = l30 = l31 = $0`; `l32 = l27 + l28`; `l33 = min(l20, l32)`; `l34 = $0`; **`l35 = l33`** -> **`us.sch3.l1`** | `irs.dft.f1116.2026`, p. 3; `irs.dft.f1040s3.2026`, Line 1 |

### 4C. Form 1116 Explicit `Unsupported` Boundaries

1. **`IRC § 904(b)(2)(B)` QDCG Rate-Differential Adjustment (`irs.dft.i1116.2026`, pp. 11–12, 26–27):** Whenever the taxpayer has foreign-source qualified dividends or foreign capital gains/losses AND regular tax uses QDCGT/Schedule D lower rates, emit **`Unsupported`** unless **both** adjustment-exception criteria hold: (a) foreign-source net capital gain + foreign-source qualified dividends **`< $20,000`** AND (b) QDCGT Line 5 (or Sch D Ws Line 18) `<=` `$403,550` (`MFJ`/`QSS`), `$201,775` (`Single`/`MFS`), or `$201,750` (`HOH`).
2. **Non-Core Baskets & Forms:** Category `a` (`§ 951A` NCTI/GILTI), `b` (Foreign Branch), `e` (`§ 901(j)` sanctioned countries), `f` (Treaty-resourced), `g` (Lump-sum Form 4972); **AMT Form 1116** (emit `Unsupported` if Form 1116 is filed and `us.f6251.l7 > $0`); **Schedule B** (prior-year carryovers `l10 > $0` or carrybacks); **Schedule C** (foreign tax redeterminations) & Form 7204 contested taxes; **Form 2555** exclusion interaction (`§ 911`).
3. **Loss, Special Source & Currency Rules:** `l15 < $0` or U.S. source loss (`l16 != $0`, OFL/SLL/ODL recapture); `l13` High-Tax Kickout (`HTKO`); `§ 904(b)(6)` U.S.-produced inventory foreign-source rule (`Line i`); `§ 960(c)` / `§ 962` / `§ 909` / `§ 901(m)` / boycott (`l34 > $0`); `§ 68`-reduced multi-line itemized deduction apportionment; non-USD foreign tax inputs without USD conversion; `l1b` (`>= $250,000` compensation alternative sourcing).

---

## 5. Worked Examples (Verified with Python `Decimal`, `ROUND_HALF_UP`)

### Example 1: Form 8283 Sections A & B + TY2026 Schedule A `0.5%` AGI Floor & `§ 170(d)(1)(C)` Carryover Sub-Check
- **Main Case (`AGI = $200,000`, Itemizer):**
  - Section A: Publicly traded stock held 3 years, `fmv = $10,000` (`capital_gain_first`, `acknowledgment = true`, `basis` waived).
  - Section B (`box c` Art `< $20,000`): Antique painting held 8 years, `appraised_fmv = $12,000`, `basis = $3,000`, related use (`p5.unrelated_use = false`), `p4.signed = true` (signed 10 days before gift), `p5.signed = true`, `acknowledgment = true` -> `deductible_claim = $12,000`.
  - Plus current-year `cash_first = $15,000` and 2022 `cash_first` carryover `= $4,000`.
  - **Result:** `us.f8283.required = true`, `us.f8283.noncash_before_limits = $22,000` -> **`us.scha.l12 = $22,000`**, `us.scha.l11 = $15,000`. Percentage limits (`60% = $120k`, `50% = $100k`, `30% = $60k`): tentative `cash_first = $15,000`, `capital_gain_first = $22,000`. **`0.5%` AGI floor `= round(0.005 * $200,000) = $1,000`**, absorbed by `capital_gain_first` (`(C)` before `(G)`): `capital_gain_first.after_floor = $21,000`, `cash_first.after_floor = $15,000` -> **`us.scha.l13 = $36,000`**; FIFO 2022 carryover **`us.scha.l14 = $4,000`** -> **`us.scha.l15 = $40,000`**.
- **`§ 170(d)(1)(C)` Sub-Check (`AGI = $100,000`):** Single Section B `capital_gain_first` painting `appraised_fmv = $35,000` (`30%` cap `= $30,000`; `0.5%` floor `= $500`). Tentative allowed `= $30,000` (`excess = $5,000`); after floor **`us.scha.l13 = $29,500`**, and because percentage excess `= $5,000 > $0`, `§ 170(d)(1)(C)` adds `$500` to carryforward -> **`carryforward_2027.2026 = $5,500`**.

### Example 2: Form 5329 (Parts I, III, VII, VIII, IX) -> TY2026 Schedule 2 Lines 5 & 18
- **Facts:** Single, age 40, `dob = 1986-04-10`, W-2 compensation `$60,000`.
  - **Part I:** `1099-R` code `1` early IRA distribution `$10,000` with confirmed Exception `03` (disability) `$2,000` -> `l3 = $8,000` (`10%` = `$800`); plus `1099-R` code `S` SIMPLE IRA first-2-year distribution `$4,000` (`25%` = `$1,000`) -> **`us.f5329.taxpayer.l4 = $1,800` -> `us.sch2.l5 = $1,800`**.
  - **Part III:** 2026 Traditional IRA contribution `$9,000` (`limit = $7,500`, `FMV = $20,000`) -> `l15 = $1,500`, **`l17 = round(0.06 * $1,500) = $90`**.
  - **Part VII:** 2026 HSA excess `$600` (`FMV = $5,000`) -> **`l49 = round(0.06 * $600) = $36`**.
  - **Part VIII (Sub-Check):** ABLE account contribution `$22,000` (2026 base limit `$20,000`, `FMV = $25,000`) -> `l50 = $2,000`, **`l51 = round(0.06 * $2,000) = $120`**.
  - **Part IX:** Inherited-plan missed RMDs: Plan A `$10,000` RMD, `$6,000` distributed, `$4,000` corrected in window (`10%` -> **`l54a = $400`**); Plan B `$5,000` RMD, `$3,000` distributed, uncorrected (`25%` -> **`l54b = $500`**) -> **`l55 = $900`**.
- **Schedule 2 Wiring (excluding ABLE sub-check):** **`us.sch2.l5 = $1,800`**; **`us.sch2.l18 = $90 + $36 + $900 = $1,026`**.

### Example 3: Form 2210 (TY2026 Safe Harbor + Part III Regular Method with `6% / 7% / 7% / 8%`)
- **Main Case (Part III Regular Method):** Single, pure SE taxpayer (`l6` withholding `= $0`), 2026 tax `l4 = $20,000` (`l5 = $18,000`), 2025 tax `= $16,000` (`2025 AGI <= $150,000` -> `l8 = $16,000`), so `l9 = $16,000`, **`l10.<a..d> = $4,000`** each. Estimated payments: `$2,000` (`2026-04-30`), `$3,000` (`2026-06-15`), `$4,000` (`2026-09-15`), `$4,000` (`2027-01-15`).
  - **Section A:** `(a) l11 = $0, l17 = $4,000`; `(b) l11 = $5,000, l14 = $4,000, l15 = $1,000, l17 = $3,000`; `(c) l11 = $4,000, l14 = $3,000, l15 = $1,000, l17 = $3,000`; `(d) l11 = $4,000, l14 = $3,000, l15 = $1,000, l17 = $3,000`.
  - **Section B FIFO & Slices:**
    - Col `(a)`: `04/30 $2,000` (`15` days `RP1` @ `6%` = `$4.93`); `06/15 $2,000` (`61` days `RP1` @ `6%` = `$20.05`; remaining `$1,000` discarded).
    - Col `(b)`: `09/15 $3,000` (`15` days `RP1` @ `6%` = `$7.40` + `77` days `RP2` @ `7%` = `$44.30`; `$1,000` discarded).
    - Col `(c)`: `01/15/27 $3,000` (`15` days `RP2` @ `7%` = `$8.63` + `92` days `RP3` @ `7%` = `$52.93` + `15` days `RP4` @ `8%` = `$9.86`; `$1,000` discarded).
    - Col `(d)`: Unpaid `$3,000` (`90` days `RP4` `01/16–04/15/27` @ `8%` = `$59.18`).
  - **Total:** `us.f2210.ws.b.l14 = $207.28` -> **`us.f2210.l19 = $207`** (`-> us.f1040.l38` when `compute_regular_penalty = true`).
- **Safe Harbor Sub-Check:** Single, `2025 AGI = $180,000` (`> $150,000` -> `110%`), `2025 tax = $25,000` -> `l8 = $27,500`; `2026 l4 = $35,000` (`l5 = $31,500`), `l9 = $27,500`; withholding `l6 = $27,500 >= l9` -> **`penalty = $0`**.

### Example 4: Form 1116 Core (`passive` + `general` Baskets + `§ 904(b)(6)` Senior Addback) & `§ 904(j)` Sub-Check
- **Main Case:** Single, `dob = 1960-05-01` (age 66, non-itemizer, `std_ded = $18,150`), U.S. W-2 `$50,000`, foreign `general` wages (not excluded Form 2555) `$20,000` (foreign tax paid `$5,000`), foreign `passive` non-qualified interest/dividends `$10,000` (foreign tax paid `$1,500`, `QDCG = $0`).
  - `AGI = $80,000`; Schedule 1-A Senior (`$6,000 - round(0.06 * ($80,000 - $75,000)) = $5,700`); `f1040.l14 = $18,150 + $5,700 = $23,850`; `f1040.l15 = $56,150`; regular tax **`l16 = $7,065`** (`= l20`).
  - **Form 1116 Line 18 (`§ 904(b)(6)`):** `($80,000 - $23,850) + $5,700 = $61,850`.
  - **Passive Basket:** `l1a = $10,000`; `l3a = $18,150`; `l3f = round_4($10,000 / $80,000) = 0.1250`; `l3g = round($18,150 * 0.1250) = $2,269`; `l7 = l15 = l17 = $7,731`; `l19 = round_4($7,731 / $61,850) = 0.1250`; `l21 = round($7,065 * 0.1250) = $883`; **`l24 = min($1,500, $883) = $883`**.
  - **General Basket:** `l1a = $20,000`; `l3a = $18,150`; `l3f = 0.2500`; `l3g = round($18,150 * 0.2500) = $4,538`; `l7 = l15 = l17 = $15,462`; `l19 = round_4($15,462 / $61,850) = 0.2500`; `l21 = round($7,065 * 0.2500) = $1,766`; **`l24 = min($5,000, $1,766) = $1,766`**.
  - **Part IV Summary:** `l27 = $883`, `l28 = $1,766`, `l32 = $2,649`, **`l35 = min($7,065, $2,649) = $2,649` -> `us.sch3.l1 = $2,649`**.
- **`§ 904(j)` Direct Election Sub-Check:** MFJ, `1099-DIV box 7 = $320` + `1099-INT box 6 = $180` = `$500 <= $600` (all eligible passive statements, `l16 >= $500`) -> **`us.sch3.l1 = $500`** (no Form 1116), **`us.f6251.l8 = $500`**.

---

## 6. Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| Form 8283 / Sch A | No `0.5%` AGI floor; no `§ 68`; `scha.l12` gross | Integrated with **`0.5%` AGI floor** (`§ 170(b)(1)(I)`, `(D)->(C)->(B)->(E)->(A)->(G)`), `§ 170(d)(1)(C)` floor carryover rule, and `§ 68` `2/37` cap; `§ 170(p)` noncash stays `Unsupported` | `irs.f8283.2025`; `irs.dft.f1040sa.2026`; `P.L. 119-21 §§ 70111, 70424–70425` |
| Form 5329 & Sch 2 | Parts I–IX; Sch 2 `l8` (`l12` NIIT, `l17c` HSA) | **Final 2026 Form 5329 adds Parts X–XI** (`Trump accounts § 530A`, `6%` FMV-capped & `100%` earnings); **Sch 2 renumbered**: **`l5`** (Parts I, II, XI), **`l18`** (Parts III–X), `l6` NIIT, `l13c` HSA; ABLE cap **`$20,000`**; IRA **`$7,500/$8,600`**; HSA **`$4,400/$8,750`**; Exc. **`24`** LTC | `irs.f5329.2026`; `irs.dft.i5329.2026`; `irs.dft.f1040s2.2026` |
| Form 2210 (`§ 6621`) | `7% / 7% / 7% / 7%`; `6/15/25` Sunday grace | **`6%` (`RP1`), `7%` (`RP2`), `7%` (`RP3`), `8%` (`RP4` incl. Apr 1–15, 2027)**; early-return cutoff **`2027-02-01`** (`2027-01-31` Sun); Sch AI SS cap **`$184,500`** | `irs.dft.f2210.2026`; `irs.irb-26-08.2026`; `irs.irb-26-22.2026`; `irs.rr-26-15.2026`; `irs.rr-26-25.2026` |
| Form 1040-ES (2027) | `2026 Form 1040-ES` published | `2027` `Rev. Proc. 2026-35` & `Notice 2026-66` pinned; **`2027 Form 1040-ES` & 2027 IRS SS wage base not yet published -> `Unsupported`** | `irs.rp-26-35.2026`; `irs.n-26-66.2026` |
| Form 1116 | `§ 904(j)` `$300/$600` only; no `§ 904(b)(6)` | Adds **Passive & General Core**; **Line 18 adds back Sch 1-A senior deduction (`§ 904(b)(6)`)**; `§ 68` scaling; `§ 904(b)(2)(B)` `< $20,000` (`$403,550 / $201,775 / $201,750`) gate; reformatted Part II | `irs.dft.f1116.2026`; `irs.dft.i1116.2026` |

---

## 7. Open Questions

1. **Pending Final 2026 Instructions & Forms:** Final `i5329 (2026)`, `i2210 (2026)` *(live `i2210--dft.pdf` still serves 2025)*, `i1116 (2026)`, `f1116 (2026)`, `f2210 (2026)`, `f1040s2 (2026)`, `f1040s3 (2026)`, and `2027 Form 1040-ES` (plus IRS publication of the 2027 SS wage base).
2. **Schedule 2, Schedule 1-A & Wave 3 Ungating in `t4a-fed-2026`:** When implementing Phase 3: (a) update `sch2.rs` (`l1z`, `l5`, `l6`, `l13c`, `l14`, `l15`, `l18`, `l20`, `l21`) per `irs.dft.f1040s2.2026` while preserving `us.sch2.l4` and `us.sch2.l21` totals and `f8959`/`f8960`/`f8889` contributions; (b) bind `us.f1116.l18` to `us.sch1a.l37` (`irs.dft.f1040s1a.2026` line 43 senior deduction) and `us.f1116.<cat>.l4b` car-loan apportionment to `us.sch1a.l30` (draft line 36); and (c) un-gate Phase-3 nodes in `boundaries.rs` (`us.f8283.*`, `us.f5329.*`, `us.f1116.*`), `scha.rs` (`us.scha.l12 > $500`), `f1040.rs` (`l38 > $0`), `foreign_tax_credit.rs` (`> $300/$600`), `retirement.rs` (`1099-R` code `1`/`S` & excess IRA), and `f8889.rs` (excess HSA), while retaining `Unsupported` guards on `us.f1040es.*` and non-itemizer `us.charity.noncash.*`.
3. **`§ 170(p)` & `§ 904(j)` AMT Coordination:** Confirm in final `i6251 (2026)` whether `§ 904(j)` direct credit continues to pass cleanly to Form 6251 Line 8 alongside the `§ 56(b)(1)(D)` preservation of `charity_non_itemizer`.

---

## Verification log

- **Reviewer & Date:** Subagent 2B (independent verification, `2026-11-26`), strictly independent from Subagent 1C.
- **Source Registry & SHA-256 Cache Verification (`cargo xtask fetch-sources`):**
  - Ran `cargo xtask fetch-sources` for `us-2026` (`32` sources), `us-2025-params` (`26` sources), `fed-core-2025` (`10` sources), `fed-invest-2025` (`32` sources), and `fed-se-credits-2025` (`15` sources). Confirmed all `32` source IDs cited in `phase3-forms.md` are registered in `research/sources/*.toml`, present in `research/cache/`, and pass SHA-256 verification.
- **Primary Source Text & Form/Instruction Audit:**
  - **Form 8283:** Verified `irs.f8283.2025.pdf` (Rev. Dec 2025, pp. 1–2) and `irs.i8283.2025.pdf` (pp. 1–12) for `$500` Form 8283 trigger, `$5,000` similar-item grouping & Section B routing, Section A exceptions (publicly traded securities; vehicles limited to gross proceeds), Part III `<= $500` donor statement, Part IV 60-day earliest appraiser signing window and `$20,000+` art / `> $500,000` appraisal attachment gates, Part V donee unrelated-use basis cap and Form 1098-C vehicle rules, and TY2026 Schedule A (`irs.dft.f1040sa.2026.pdf`) `l12`–`l15`/`l18` (`0.5%` AGI floor `§ 170(b)(1)(I)`, `§ 170(d)(1)(C)`, `§ 68` `2/37` cap) and `§ 170(p)` non-itemizer noncash gate (`crates/t4a-fed-2026/src/rules/{scha,f1040,boundaries}.rs`, `crates/t4a-fed-2025/src/rules/f8283.rs`).
  - **Form 5329 & Schedule 2:** Verified `irs.f5329.2026.pdf` (Created 11/12/26, pp. 1–3) and `irs.dft.i5329.2026.pdf` (Nov 6, 2026, pp. 1–11) for Parts I–XI (`10%`/`25%` early/SIMPLE, `6%` FMV-capped Trad/Roth/Coverdell/MSA/HSA/ABLE/`§ 530A` Trump Accounts, `10%`/`25%` Part IX RMD, `100%` Part XI Trump excess earnings from 1099-R box `7d`), `$20,000` ABLE limit, Exception `24` (`Notice 2026-33` LTC), and Schedule 2 renumbering (`irs.dft.f1040s2.2026.pdf` pp. 2–3: `l5` Form 5329 Parts I/II/XI, `l6` NIIT, `l11` Add'l Medicare SE, `l13c` HSA, `l15 = l4..l11 + l14` excluding `l12` § 965, `l17b` Add'l Medicare wages/RRTA, `l18` Form 5329 Parts III–X, `l20`, `l21`) against `crates/t4a-fed-2026/src/rules/{sch2,f1040,f8889,f8959,f8960}.rs`.
  - **Form 2210, `§ 6621` Rates & Form 1040-ES (2027):** Verified `irs.dft.f2210.2026.pdf` (pp. 2–4: due dates `4/15/26`, `6/15/26`, `9/15/26`, `1/15/27`, Box E, Schedule AI SS limits `$46,125 / $76,875 / $123,000 / $184,500`), `irs.i2210.2025.pdf` (pp. 1–4), `irs.f1040es.2026.pdf` (pp. 4–5), and `irs.p505.2026.pdf` (p. 25) for `2027-02-01` early-return cutoff (`2027-01-31` Sunday under `§ 7503`) and exact calendar day counts (`RP1 76/15`, `RP2 92/92/15`, `RP3 92/92/92`, `RP4 105/105/105/90`, `365`-day year, `2027-04-15` deadline). Verified all 4 quarterly `§ 6621` rates in `irs.irb-26-08.2026.html` (`Rev. Rul. 2026-5`: `6%` Q2 2026), `irs.irb-26-22.2026.html` (`Rev. Rul. 2026-10`: `7%` Q3 2026), `irs.rr-26-15.2026.pdf` (`Rev. Rul. 2026-15`: `7%` Q4 2026), and `irs.rr-26-25.2026.pdf` (`Rev. Rul. 2026-25`: `8%` Q1 2027 and Apr 1–15, 2027 under `§ 6621(b)(2)(B)`). Verified 2027 reference parameters in `irs.rp-26-35.2026.pdf` and `irs.n-26-66.2026.pdf`.
  - **Form 1116:** Verified `irs.dft.f1116.2026.pdf` (pp. 2–3) and `irs.dft.i1116.2026.pdf` (pp. 2–5, 19–29) for `§ 904(j)` `$300/$600` threshold, `§ 904(b)(6)` Line 18 addback of Schedule 1-A senior deduction (`irs.dft.f1040s1a.2026.pdf` line 43 = `us.sch1a.l37` in `sch1a.rs`), Line 4b car loan interest (`irs.dft.f1040s1a.2026.pdf` line 36 = `us.sch1a.l30` in `sch1a.rs`), 4-decimal rounding on `l3f`/`l19`, `§ 68` itemized deduction reduction rule, and `§ 904(b)(2)(B)` `< $20,000` QDCG / `$403,550 / $201,775 / $201,750` exception thresholds.
- **Independent Python `Decimal` (`ROUND_HALF_UP`) Verification:**
  - Recomputed all 4 worked examples and sub-checks in Python `decimal.Decimal`: Ex. 1 (`floor = $1,000`, `l13 = $36,000`, `l14 = $4,000`, `l15 = $40,000`; sub-check `floor = $500`, `l13 = $29,500`, `carryforward_2027.2026 = $5,500`), Ex. 2 (`Part I = $1,800 -> sch2.l5`, `Part III = $90`, `Part VII = $36`, `Part VIII sub-check = $120`, `Part IX = $400 + $500 = $900`, `sch2.l18 = $1,026`), Ex. 3 (`RP1..RP4` slice cents `$4.93 + $20.05 + $7.40 + $44.30 + $8.63 + $52.93 + $9.86 + $59.18 = $207.28 -> l19 = $207`; safe harbor `l6 = $27,500 >= l9 -> $0`), Ex. 4 (`std_ded = $18,150`, `sen_ded = $5,700`, `l14 = $23,850`, `l15 = $56,150`, `l16 = $7,065`, `l18 = $61,850`; Passive `l3f = 0.1250`, `l3g = $2,269`, `l17 = $7,731`, `l19 = 0.1250`, `l21 = $883`, `l24 = $883`; General `l3f = 0.2500`, `l3g = $4,538`, `l17 = $15,462`, `l19 = 0.2500`, `l21 = $1,766`, `l24 = $1,766`; `l35 = $2,649 -> us.sch3.l1`). All figures matched to the cent and whole dollar.
- **Discrepancies Fixed in Spec:**
  1. **Form 2210 Line 2 (`us.f2210.l2`) & Schedule 2 Line 15 (`us.sch2.l15`):** Removed `l12` (`§ 965` installment on draft 2026 Schedule 2), `l16c`, `l17c`, and `l19c` from `us.f2210.l2` (not in `irs.i2210.2025` p. 2), added **`l17b`** (Add'l Medicare Tax on Medicare wages/RRTA per `irs.dft.f1040s2.2026`), and clarified `us.sch2.l15 = l4..l11 + l14` excludes `l12`.
  2. **Form 2210 Line 3 (`us.f2210.l3`):** Added `us.f1040.l30` (refundable adoption credit from Form 8839, line 13 per `irs.dft.f1040.2026` Line 30 and `irs.i2210.2025` p. 3, `Unsupported` when non-zero).
  3. **Cross-Crate Line ID Alignment (`sch2.rs`, `sch1a.rs`, `f1040.rs`, `boundaries.rs`):** Documented exact non-breaking Wave 3 wiring for `sch2.rs` (`l1z`, `l5`, `l6`, `l13c`, `l14`, `l15`, `l18`, `l20` while preserving `l4`/`l21` and `f8959`/`f8960`/`f8889`), mapped `sch1a.rs` (`l30`/`l37`) to draft `irs.dft.f1040s1a.2026` (`l36`/`l43`), noted `f1040.rs` `l38` arithmetic is already in place behind the `Unsupported` guard, and listed all Wave 3 ungating locations.

# Indiana Resident Individual Income Tax (Form IT-40) — TY2025

| | |
|---|---|
| Form | `it40` (Form IT-40, State Form 154, R24 / 9-25) with Schedules 1, 2, 3, IN-DEP, 5, and CT-40 boundary |
| Sources | `in-dor.it40-booklet.2025`, `in-dor.it40.2025`, `in-dor.it40-sch1.2025`, `in-dor.it40-sch2.2025`, `in-dor.it40-sch3.2025`, `in-dor.it40-sch-dep.2025`, `in-dor.ct40.2025`, `in-dor.ib117.2025`, `in-leg.hb1001-2023.2023` |
| Author | Worker W2b-A1, 2026-11-21 |
| Verifier | Verification: Verified (2026-11-21) — Independent Stage B verification against cached IN DOR PDFs (`in-dor.it40.2025`, `in-dor.it40-booklet.2025`, `in-dor.it40-sch1.2025`, `in-dor.it40-sch2.2025`, `in-dor.it40-sch3.2025`, `in-dor.it40-sch-dep.2025`, `in-dor.ct40.2025`, `in-dor.ib117.2025`) and `in-leg.hb1001-2023.2023`, `crates/t4a-states-2025/params/in.toml`, Z3 `[flat_tax]`, conformance readiness, and all 5 `in` fixtures. |
| Scope | Partially supported (Tier 1 full-year Indiana residents): Form IT-40 state tax at 3.00% (`in.it40.l8`), Schedule 1 OOS municipal interest add-back (`in.sch1.l3`), Schedule 2 subtractions (`in.sch2.l1` renter's deduction, `in.sch2.l2` residential property tax deduction, `in.sch2.l3` state tax refund, `in.sch2.l4` U.S. government obligations interest, `in.sch2.l5` taxable Social Security, `in.sch2.l6` RRB Tier 1/2 benefits), Schedule 3 exemptions (`in.sch3.l1` personal `$1,000`/`$2,000`, `in.sch3.l2` dependent `$1,000`, `in.sch3.l3` additional dependent child `$1,500`/`$3,000` first-time, `in.sch3.l4` age 65+/blind `$1,000`, `in.sch3.l5` low-income 65+ `$500`), and Schedule 5 IN state withholding/estimated payments (`in.sch5.l1`, `in.sch5.l4`). Out of scope / `Unsupported`: Schedule CT-40 County Income Tax (`in.county_tax`), part-year/nonresident returns Form IT-40PNR / IT-40RNR (`in.nonresident`), Schedule 6 other-state credits (`in.other_state_credit`), Schedule 1 business/depreciation add-backs, Schedule 4 use/household/recapture taxes, and Schedule 6 nonrefundable offset credits. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (Form 1040 line 11) | Form IT-40 line 1; IT-40 Booklet p. 8 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits | Schedule 2 line 5; IT-40 Booklet p. 17 |
| `us.1099-int.*.box3` | Money | Interest on U.S. Savings Bonds & Treasury obligations | Schedule 2 line 4; IT-40 Booklet p. 17 |
| `us.filing_status` | Enum | Must match federal return (`single`, `mfj`, `mfs`, `hoh`, `qss`) | IT-40 Booklet pp. 5–6 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Dates of birth to determine age 65+ by Dec. 31, 2025 | Schedule 3 lines 4–5; IB #117 pp. 5–6 |
| `us.taxpayer.is_blind`, `us.spouse.is_blind` | Bool | Legally blind on Dec. 31, 2025 | Schedule 3 line 4; IT-40 Booklet p. 25 |
| `us.person.<n>.*` | Struct | Dependents (relationship, DOB, student status, gross income) | Schedule 3 lines 2–3; Schedule IN-DEP; IB #117 pp. 2–4 |
| `in.residency` | Enum | `full_year_resident`, `part_year_resident`, `nonresident` | IT-40 Booklet pp. 3, 6 |
| `in.local_tax_applicable` | Bool | Whether taxpayer/spouse is subject to Schedule CT-40 County Income Tax | Form IT-40 line 9; Schedule CT-40 |
| `in.other_state_credit_claimed` | Bool | Claiming Schedule 6 line 5 credit for taxes paid to another state | Schedule 6 line 5; IT-40 Booklet pp. 37–38 |
| `in.estimated_payments` | Money | 2025 estimated tax and extension payments | Schedule 5 line 4; IT-40 Booklet p. 8 |
| `in.rent_paid` | Money | Indiana principal-residence rent paid in 2025 (optional) | Schedule 2 line 1; IT-40 Booklet p. 16 |
| `in.property_tax_paid` | Money | Indiana principal-residence property tax paid in 2025 (optional) | Schedule 2 line 2; IT-40 Booklet pp. 16–17 |
| `in.oos_muni_interest` | Money | Out-of-state municipal obligation interest add-back (optional) | Schedule 1 line 3 |
| `in.dependents.<n>.first_time_child` | Bool | Child qualifies for first-time `$3,000` (vs `$1,500`) additional exemption | Schedule 3 line 3; Schedule IN-DEP Box F; IB #117 p. 4 |
| `us.w2.*.box15`, `box17`, `box19` | String/Money | Employer state (`"IN"`), IN state tax withheld (Box 17), IN county tax withheld (Box 19) | Schedule 5 lines 1–2; IT-40 Booklet p. 29 |
| `us.1099-*.state` / withholding | Money | State income tax withheld on Forms 1099 / W-2G matching `"IN"` | Schedule 5 line 1; IT-40 Booklet p. 29 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `in.it40.l1` | Federal Adjusted Gross Income | `us.f1040.l11b` if present, else `us.f1040.l11a` | whole dollars | Form IT-40 line 1; IT-40 Booklet p. 8 |
| `in.sch1.l3` | OOS municipal obligation interest add-back | `in.oos_muni_interest` (default `$0`) | whole dollars | Schedule 1 line 3 |
| `in.sch1.l7` | Total Indiana Add-Backs | `in.sch1.l3` (unsupported diagnostic if Schedule C/E/F tax, bonus dep, §179, or NOL add-backs triggered) | whole dollars | Schedule 1 line 7; Form IT-40 line 2 |
| `in.it40.l2` | Indiana Add-Backs | `in.sch1.l7` | whole dollars | Form IT-40 line 2 |
| `in.it40.l3` | Total income after add-backs | `in.it40.l1 + in.it40.l2` | whole dollars | Form IT-40 line 3 |
| `in.sch2.l1` | Renter's deduction | `min(in.rent_paid, $3,000)` (`$1,500` if `mfs`) | whole dollars | Schedule 2 line 1; IT-40 Booklet p. 16 |
| `in.sch2.l2` | Homeowner's residential property tax deduction | `min(in.property_tax_paid, $2,500)` (`$1,250` if `mfs`) | whole dollars | Schedule 2 line 2; IT-40 Booklet pp. 16–17 |
| `in.sch2.l3` | State tax refund reported on federal return | Taxable state tax refund on federal Sch. 1 line 1 | whole dollars | Schedule 2 line 3; IT-40 Booklet p. 17 |
| `in.sch2.l4` | Interest on U.S. government obligations | $\Sigma$ `us.1099-int.*.box3` (net of any federal Sch. B line 3 excluded education savings bond interest) | whole dollars | Schedule 2 line 4; IT-40 Booklet p. 17 |
| `in.sch2.l5` | Taxable Social Security benefits | `us.f1040.l6b` | whole dollars | Schedule 2 line 5; IT-40 Booklet p. 17 |
| `in.sch2.l6` | Taxable railroad retirement benefits | `in.rrb_benefits` (default `$0`; U.S. Railroad Retirement Board benefits included on federal Form 1040 line 5b) | whole dollars | Schedule 2 line 6; IT-40 Booklet p. 17 |
| `in.sch2.l12` | Total Deductions | `l1 + l2 + l3 + l4 + l5 + l6` (Tier 1 supported lines; lines 7–11 unsupported if triggered) | whole dollars | Schedule 2 line 12; Form IT-40 line 4 |
| `in.it40.l4` | Indiana Deductions | `in.sch2.l12` | whole dollars | Form IT-40 line 4 |
| `in.it40.l5` | Income after deductions | `in.it40.l3 - in.it40.l4` | whole dollars | Form IT-40 line 5 |
| `in.sch3.l1` | Personal exemption | `$2,000` if `mfj`, else `$1,000` (even if taxpayer is claimed as dependent) | whole dollars | Schedule 3 line 1; IT-40 Booklet p. 24; IB #117 p. 2 |
| `in.sch3.l2` | Dependent exemptions | `$1,000` × count of qualifying dependents (pre-2018 federal rules; qualifying relative gross income `< $4,400`) | whole dollars | Schedule 3 line 2; IT-40 Booklet pp. 24–25; IB #117 pp. 2–3 |
| `in.sch3.l3` | Additional dependent child exemption | `$1,500` × qualifying child (son/daughter/stepson/stepdaughter/foster-full-year/guardianship, under 19 or student under 24) + `$1,500` if first-time qualifying child (`$3,000` total) | whole dollars | Schedule 3 line 3; Schedule IN-DEP p. 26; IB #117 pp. 3–4 |
| `in.sch3.l4` | Age 65 or older and/or blind | `$1,000` × count of (`taxpayer >= 65`, `taxpayer blind`, `mfj && spouse >= 65`, `mfj && spouse blind`) | whole dollars | Schedule 3 line 4; IT-40 Booklet p. 25; IB #117 p. 5 |
| `in.sch3.l5` | Additional exemption for age 65+ (low income) | `$500` × count of (`taxpayer >= 65`, `mfj && spouse >= 65`) if `in.it40.l1 < $40,000` (`< $20,000` if `mfs`); else `$0` | whole dollars | Schedule 3 line 5; IT-40 Booklet p. 25; IB #117 pp. 5–6 |
| `in.sch3.l7` | Total Exemptions | `l1 + l2 + l3 + l4 + l5` (+ `l6` adopted child `$3,000` if applicable) | whole dollars | Schedule 3 line 7; Form IT-40 line 6 |
| `in.it40.l6` | Indiana Exemptions | `in.sch3.l7` | whole dollars | Form IT-40 line 6 |
| `in.it40.l7` | Indiana Adjusted Gross Income | `in.it40.l5 - in.it40.l6` | whole dollars | Form IT-40 line 7 |
| `in.it40.l8` | State adjusted gross income tax | `max(0, in.it40.l7) * 0.03` (3.00%) | whole dollars | Form IT-40 line 8; IT-40 Booklet p. 38; IC 6-3-2-1(b) |
| `in.it40.l9` | County tax (Schedule CT-40) | `$0` when `in.local_tax_applicable = false` and no IN county withholding; `Unsupported` (`in.county_tax`) otherwise | whole dollars | Form IT-40 line 9; Schedule CT-40 |
| `in.it40.l11` | Indiana Taxes | `in.it40.l8 + in.it40.l9 + in.it40.l10` | whole dollars | Form IT-40 line 11 |
| `in.sch5.l1` | Indiana state tax withheld | $\Sigma$ (`us.w2.*.box17` + `us.1099-*` withholding where state = `"IN"`) | whole dollars | Schedule 5 line 1; IT-40 Booklet p. 29 |
| `in.sch5.l4` | 2025 estimated / extension payments | `in.estimated_payments` | whole dollars | Schedule 5 line 4; IT-40 Booklet p. 8 |
| `in.it40.l14` | Indiana Credits | `in.it40.l12 + in.it40.l13` (`in.sch5.l1 + in.sch5.l4` in Tier 1) | whole dollars | Form IT-40 line 14 |
| `in.it40.l16` / `l21` | Overpayment / Your Refund | `max(0, in.it40.l14 - in.it40.l15)` (with `l15 = l11`, assuming `l17 = l19d = l20 = 0`) | whole dollars | Form IT-40 lines 16, 18, 21 |
| `in.it40.l23` / `l26` | Amount Due | `max(0, in.it40.l15 - in.it40.l14)` | whole dollars | Form IT-40 lines 23, 26 |
| `in.summary.agi` | Indiana Federal AGI summary | `in.it40.l1` | whole dollars | Tier 1 summary contract |
| `in.summary.taxable_income` | Indiana taxable AGI | `max(0, in.it40.l7)` | whole dollars | Form IT-40 line 7 |
| `in.summary.total_tax` | Indiana total tax | `in.it40.l11` | whole dollars | Form IT-40 line 11 |
| `in.summary.refund_or_owed` | Net refund (+) or amount owed (-) | `in.it40.l14 - in.it40.l15` | whole dollars | Form IT-40 lines 21, 23 |

## Conditions and edge cases

- **Rounding (IT-40 Booklet pp. 5–6):** Every Form IT-40 line prints `.00` and requires rounding to the nearest whole dollar (`< $0.50` down, `>= $0.50` up — matching `Money::round_dollars`).
- **Negative taxable AGI (Form IT-40 line 8):** *"if answer is less than zero, leave blank"* -> `in.it40.l8` is floored at `$0`.
- **Filing status conformity (IT-40 Booklet pp. 5–6):** Must match federal Form 1040 (`mfj` -> joint IT-40; `mfs` -> separate IT-40; `hoh` / `qss` / `single` -> single/non-joint IT-40 with `$1,000` personal exemption).
- **Mandatory `Unsupported` boundaries (Tier 1):**
  - `in.county_tax`: All 92 Indiana counties impose a county income tax on Schedule CT-40 (`0.5%` to `3.0%` based on Jan. 1, 2025 county of residence/work). Tier 1 does not yet implement the 92-county rate table; if `in.local_tax_applicable = true`, or if `us.w2.*.box19` has IN county withholding `> $0`, or if `in.county_code` is provided, emit `Diagnostic::unsupported` with ID `"in.county_tax"`.
  - `in.nonresident`: Part-year residents and nonresidents file Form IT-40PNR (or Form IT-40RNR for reciprocal-state wage earners from KY, MI, OH, PA, WI) with prorated exemptions (IB #117 p. 6). Emit `"in.nonresident"` when `in.residency != "full_year_resident"`.
  - `in.other_state_credit`: Schedule 6 line 5 credit for taxes paid to other states (`in.other_state_credit_claimed = true`) emits `"in.other_state_credit"`.
  - Unimplemented Schedule 1 add-backs (business tax add-back, bonus depreciation, § 179 excess), Schedule 4 taxes (use tax, household employment, credit recapture), and Schedule 6 / Schedule 5 credits (IN-EIC, Indiana529, college credit, Lake County credit) emit `Unsupported` if triggered.
- **Dependent & MFS spouse edge rules (`IT-40 Booklet` pp. 24–25; `IB #117` pp. 2–3):**
  - A taxpayer who can be claimed as a dependent on someone else's return still claims their own `$1,000` personal exemption on `in.sch3.l1`, but cannot claim any dependents on `in.sch3.l2`/`l3`.
  - Under `IB #117 p. 2`, an MFS filer may claim an additional `$1,000` exemption on `in.sch3.l2` for a spouse only if the spouse has zero federal AGI (out of scope / `Unsupported` if claimed in Tier 1).
- **Conformance & Scope Gate (`in.scope`, `t4a-testkit::conformance` Checks 3 & 8):**
  - **Clean `$0`-income resident baseline (Check 3):** Setting only `us.filing_status`, `us.taxpayer.marital_status_dec31`, `us.taxpayer.dob` (and `us.spouse.dob` for `mfj`), `us.eic.opt_out`, and `in.residency = "full_year_resident"` leaves all optional Indiana facts (`in.local_tax_applicable`, `in.other_state_credit_claimed`, `in.estimated_payments`, `in.rent_paid`, `in.property_tax_paid`, `in.oos_muni_interest`, `in.rrb_benefits`, `in.dependents.<n>.first_time_child`, `in.unsupported.*`) defaulting cleanly to `false`/`$0`, yielding `in.it40.l11 = $0` (`total_tax == $0`) and zero `Error` or `Unsupported` diagnostics.
  - **Scope gate (`in.scope`):** `in.scope` must read `in.residency` (emitting `Diagnostic::unsupported` `"in.nonresident"` when `!= "full_year_resident"`), `in.local_tax_applicable` / `us.w2.*.box19` / `in.county_code` (emitting `"in.county_tax"` when triggered), `in.other_state_credit_claimed` (emitting `"in.other_state_credit"` when `true`), and `in.unsupported.*` (including `in.unsupported.test`) so `export_pdf` refuses cleanly in Check 8 and matches `expected_unsupported = ["in.county_tax"]` in `in-high-earner-county-boundary.toml`.
- **Rust Implementation Note (`in` keyword):** Because `in` is a reserved keyword in Rust, the Indiana module file `crates/t4a-states-2025/src/in.rs` must be wired in `crates/t4a-states-2025/src/lib.rs` using raw identifier syntax: `pub mod r#in;` (and referenced as `r#in::Indiana2025`, while keeping runtime `StateMeta::code = "in"` and fact/line prefixes `"in.*"`).

## Worked examples (become tests)

| Source | Inputs | Expected |
|---|---|---|
| Hand-derived (`fixtures/states/2025/in/in-single-w2.toml`) | Single full-year IN resident (`in.local_tax_applicable = false`); W-2 wages `$75,000`, IN state withheld `$2,500` | `in.it40.l1 = $75,000`, `in.sch3.l1 = $1,000`, `in.it40.l7 = $74,000`, `in.it40.l8 = $2,220`, `in.it40.l14 = $2,500`, `in.it40.l21 = $280` |
| Hand-derived (`fixtures/states/2025/in/in-mfj-dependents.toml`) | MFJ full-year IN residents (`in.local_tax_applicable = false`); W-2 wages `$110,000`, IN withheld `$3,000`; 2 qualifying children (ages 8 and 12, not first-time) | `in.it40.l1 = $110,000`, `in.sch3.l1 = $2,000`, `in.sch3.l2 = $2,000`, `in.sch3.l3 = $3,000`, `in.sch3.l7 = $7,000`, `in.it40.l7 = $103,000`, `in.it40.l8 = $3,090`, `in.it40.l23 = $90` |
| Hand-derived (`fixtures/states/2025/in/in-senior-social-security.toml`) | Single full-year IN resident, age 68 (`dob = 1957-04-10`, `in.local_tax_applicable = false`); 1099-R pension `$24,000` (taxable in IN), SSA-1099 box 5 `$22,000` (`us.f1040.l6b = $5,350`), IN withheld `$600` | `us.f1040.l11a = $29,350`, `in.sch2.l5 = $5,350`, `in.sch3.l1 = $1,000`, `in.sch3.l4 = $1,000`, `in.sch3.l5 = $500` (AGI `< $40,000`), `in.sch3.l7 = $2,500`, `in.it40.l7 = $21,500`, `in.it40.l8 = $645`, `in.it40.l23 = $45` |
| Hand-derived (`fixtures/states/2025/in/in-investor-treasury-interest.toml`) | Single full-year IN resident (`in.local_tax_applicable = false`); W-2 wages `$80,000`, 1099-INT #0 box 1 `$6,000`, 1099-INT #1 box 3 `$4,000` (US Treasury), LTCG `$20,000`, IN withheld `$3,000` | `us.f1040.l11a = $110,000`, `in.sch2.l4 = $4,000`, `in.sch3.l1 = $1,000`, `in.it40.l7 = $105,000`, `in.it40.l8 = $3,150`, `in.it40.l23 = $150` |
| Hand-derived (`fixtures/states/2025/in/in-high-earner-county-boundary.toml`) | MFJ full-year IN resident (`in.local_tax_applicable = true`, W-2 wages `$300,000`, IN state withheld `$9,000`, IN county withheld `$4,500`) | `in.it40.l1 = $300,000`, `in.it40.l7 = $298,000`, `in.it40.l8 = $8,940`; `expected_unsupported = ["in.county_tax"]` |

## Changes from prior year

- **TY2024 -> TY2025:** The state individual adjusted gross income tax rate decreased from **3.05%** in TY2024 to **3.00%** in TY2025 (`Form IT-40 line 8`, `IT-40 Booklet p. 38`, `IC 6-3-2-1(b)`).

## Open questions

- `in-leg.hb1001-2023.2023` (2023 enacted text) originally conditioned the post-2024 rate drop on FY2024/FY2026 revenue triggers, while the official TY2025 Form IT-40 (`in-dor.it40.2025` line 8) and 2025 IT-40 Booklet (`in-dor.it40-booklet.2025` p. 38) state the enacted TY2025 rate is `3% (.03)`.
- Indiana's 2025 IT-40 Booklet p. 3 notes that Form IT-40 line 1 assumes conformity with the IRC as of Jan. 1, 2023 (pending 2026 Indiana General Assembly conformity updates). For Tier 1 scenarios, federal AGI from Form 1040 line 11 (`us.f1040.l11a` / `l11b`) is used directly unless specific Schedule 1/2 nonconformity items are added; federal Schedule 1-A deductions (`us.sch1a.l37` Senior Deduction, etc.) occur below AGI on Form 1040 line 13b and therefore do not alter `in.it40.l1`.

## Verification Log

- **Source & Hash Verification**: Verified all 9 sources in `research/sources/in-2025.toml` (`in-dor.it40-booklet.2025`, `in-dor.it40.2025`, `in-dor.it40-sch1.2025`, `in-dor.it40-sch2.2025`, `in-dor.it40-sch3.2025`, `in-dor.it40-sch-dep.2025`, `in-dor.ct40.2025`, `in-dor.ib117.2025`, `in-leg.hb1001-2023.2023`) via `cargo xtask fetch-sources --filter in-2025.toml` against `$T4A_CACHE_DIR`.
- **Primary PDF Audit (`pymupdf`)**: Independently verified from cached primary sources:
  - **Rate & Rounding**: Form IT-40 line 8 (`in-dor.it40.2025`) confirms `3% (.03)` flat rate on `in.it40.l7` (floored at `$0`); `IT-40 Booklet p. 6` confirms half-away-from-zero whole-dollar rounding (`>= $0.50` rounds up); `IC 6-3-2-1(b)` (`hb1001-2023.2023` p. 140) and `IT-40 Booklet p. 38` cross-checked.
  - **Schedule 1 & Schedule 2**: Verified Schedule 1 line 3 OOS muni add-back and Schedule 2 caps (`$3,000`/`$1,500` MFS renter's deduction, `$2,500`/`$1,250` MFS property tax, state tax refund, U.S. govt interest net of Sch. B line 3, `us.f1040.l6b` SS benefits, Form 1040 line 5b RRB benefits) against `in-dor.it40-sch1.2025`, `in-dor.it40-sch2.2025`, and `IT-40 Booklet pp. 16–18`.
  - **Schedule 3 & Schedule IN-DEP**: Verified personal exemption (`$2,000` MFJ / `$1,000` other), dependent exemption (`$1,000` per dependent; `< $4,400` qualifying relative gross income limit on `IT-40 Booklet p. 25`), additional dependent child (`$1,500` Box E, `+ $1,500` = `$3,000` first-time Box F on `Schedule IN-DEP`), adopted child (`$3,000`), age 65+ and/or blind (`$1,000` per box, stackable per `IB #117 p. 5`), and low-income 65+ (`$500` per 65+ spouse if Form IT-40 line 1 `< $40,000`, or `< $20,000` MFS).
  - **County Tax Boundary (`Schedule CT-40`)**: Verified all 92 county rates in `in-dor.ct40.2025` p. 2 range from `0.5%` (Porter County `64`) to `3.0%` (Randolph County `68`), matching `min_county_rate = "0.5"` and `max_county_rate = "3"` in `params/in.toml`.
- **Z3 Formal Schema & Param Check**: Verified `crates/t4a-states-2025/params/in.toml` parses cleanly via `tomllib` and `python formal/z3/verify_brackets.py` passes `[PASS]` for all 5 filing statuses on `[flat_tax]` (`rate = "3"`).
- **Federal & Fixture Verification**: Ran `t4a check` against `t4a-fed-2025` (`jurisdictions = ["us"]`) for all 5 `in` fixtures — all 5 passed with 0 unread facts and exact federal line matches (including `us.sch1a.l37 = 6000` on `in-senior-social-security.toml`), and independently verified all IN lines and `expected_unsupported = ["in.county_tax"]`. Added `r#in` Rust keyword note and explicit Check 3 / Check 8 conformance guarantees.

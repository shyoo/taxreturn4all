# Utah Tier 2: Form TC-40_B (Non or Part-Year Resident Schedule) & Form TC-40_S (Credit for Income Tax Paid to Another State, NN008PT) — TY2026

| | |
|---|---|
| Form | `ut.tc40b` (`Form TC-40_B` Non and Part-Year Resident Schedule), `ut.tc40s` (`Form TC-40_S` Credit for Income Tax Paid to Another State / `TC-40_A Part 3 NN008PT`) |
| Sources | **2026 Primary:** `ut-stc.tc40.2026` (`FINAL 11/24/26`: `TC-40`, `TC-40_A`, `TC-40_B`, `TC-40_S`), `ut-stc.tc40inst.2026` (`Draft 11/17/26`: pp. 10, 18–19, 26–28), `ut-stc.tc150.2026` (`FINAL 11/24/26`), `ut-leg.sb60.2026` (`4.45%` flat rate)<br>**Baseline Statutory / 2025 Cross-Check:** `ut-stc.tc40b.2025`, `ut-stc.tc40s.2025` |
| Author | Antigravity, 2026-11-30 |
| Verifier | verified (independent review, 2026-11-30) |
| Scope | Tier 2 expansion of [`research/specs/2026/ut/resident.md`](resident.md): **2026 Form TC-40_B** (`Part-Year Resident` & `Nonresident` tax apportionment computing 4-decimal ratio `Line 39 = UT Col A Line 38 / Total Col B Line 38` clamped `[0, 1.0000]` applied to `Line 40 = max(0, TC-40 Line 20 - Line 21)` -> `Line 41` carried to `TC-40 Line 22`; `TC-40_A Part 2` apportionable refundable credits `AR001PT` / `TC-40 Line 34` remain guarded until modeled) and **2026 Form TC-40_S / Code NN008PT** (Full-Year Resident and qualifying Part-Year Resident nonapportionable nonrefundable credit carried to `TC-40 Line 23`; 4-decimal ratio capped at `1.0000`; Nonresidents excluded). Preserves Tier 1 `ut.scope` gates (`ut.pte_withholding`, `ut.tc40a.other_additions`, `ut.tc40a.other_subtractions`, `ut.tc40a.other_credits`, `ut.married_couple_split`, `ut.nr.mixed_spousal_residency`, `ut.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ut.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ut-stc.tc40.2026` TC-40_B; `ut-stc.tc40inst.2026` p. 26 |
| `ut.tc40b.ut_wages` | Money | Override for Utah-sourced wages (`TC-40_B Line 1 Col A`). Defaults to `sum_state_w2_wages("UT")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("UT")` (or `us.f1040.l1z` if no W-2 state codes present). | `ut-stc.tc40inst.2026` pp. 26–27 |
| `ut.tc40b.ut_other_income` | Money | Override for UT-sourced non-wage income net of UT-allocated adjustments and UT subtractions plus UT additions (`TC-40_B Lines 2–15, 19–36 Col A`; defaults `$0` for NR; for PY reflects UT-resident-period + NR UT-source net taxable income). | `ut-stc.tc40inst.2026` pp. 26–28 |
| `ut.other_state_credit_claimed` | Bool | Claiming Form TC-40_S Credit for Income Tax Paid to Another State (`NN008PT`) | `ut-stc.tc40.2026` TC-40_S; `ut-stc.tc40inst.2026` p. 18 |
| `ut.ostc.other_state` | Text | Other U.S. state, D.C., or U.S. possession USPS code (UT has no wage reciprocity agreements) | `ut-stc.tc40inst.2026` p. 18 |
| `ut.ostc.qualifying_income` | Money | Federal AGI taxed by both Utah and the other state (`TC-40_S Line 1`; must be included in Utah Col A income for PY) | `ut-stc.tc40.2026` TC-40_S Line 1; `ut-stc.tc40inst.2026` p. 18 |
| `ut.ostc.tax_paid` | Money | Actual income tax paid to the other state on Line 1 income (prorated for PY; `TC-40_S Line 6`) | `ut-stc.tc40.2026` TC-40_S Line 6; `ut-stc.tc40inst.2026` p. 18 |
| `ut.ostc.is_local_or_foreign` | Bool | True if tax was local/sales or paid to a foreign country (`Error` & `$0` because `TC-40_S` allows state/DC/U.S. possession income tax only) | `ut-stc.tc40inst.2026` p. 18 |
| `ut.nr.mixed_spousal_residency` | Bool | True if MFJ spouses have differing Utah residency status (`Unsupported`) | `ut-stc.tc40.2026` TC-40_B |

## Lines

### 1. 2026 Form TC-40_B Non or Part-Year Resident Apportionment

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ut.tc40b.l38a` | Utah Total Income (`TC-40_B Line 38 Col A`) | For PY/NR: `round_dollars(ut.tc40b.ut_wages + ut.tc40b.ut_other_income)` (`0` for FY). | dollars | `ut-stc.tc40.2026` TC-40_B Line 38 Col A |
| `ut.tc40b.l38b` | Total Income (`TC-40_B Line 38 Col B`) | `ut.tc40.l7` (`Utah taxable income`: FAGI + additions - subtractions, pre-credit base) | dollars | `ut-stc.tc40.2026` TC-40_B Line 38 Col B; `ut-stc.tc40inst.2026` p. 28 |
| `ut.tc40b.l39` | Utah Apportionment Decimal (`TC-40_B Line 39`) | For PY/NR: `0.0000` if `l38a <= 0 || l38b <= 0`, `1.0000` if `l38a >= l38b > 0`, else `round_4(l38a / l38b)`. (`1.0000` for FY.) | 4 dec (`0.0000`–`1.0000`) | `ut-stc.tc40inst.2026` p. 28 Line 39 |
| `ut.tc40b.l40` | Net tax before apportionment (`TC-40_B Line 40`) | `max(0, ut.tc40.l20 - ut.tc40.l21)` (`TC-40` `4.45%` tax minus Taxpayer Tax Credit/Qualified Exempt Credit `l18..l19` minus TC-40_A Part 1 apportionable credits `l21`) | dollars | `ut-stc.tc40.2026` TC-40 Line 22, TC-40_B Line 40; `ut-stc.tc40inst.2026` p. 10 |
| `ut.tc40b.l41` | Apportioned Utah tax (`TC-40_B Line 41`) | For PY/NR: `round_dollars(ut.tc40b.l40 * ut.tc40b.l39)` (`$0` for FY). | dollars | `ut-stc.tc40.2026` TC-40_B Line 41 |
| `ut.tc40.l22` | Utah tax before nonapportionable credits | Resident: `max(0, ut.tc40.l20 - ut.tc40.l21)`. PY/NR: `ut.tc40b.l41`. | dollars | `ut-stc.tc40.2026` TC-40 Line 22 |

### 2. 2026 Form TC-40_S Credit for Income Tax Paid to Another State (`NN008PT`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ut.tc40s.l1` | FAGI taxed by both UT and other state (`TC-40_S Line 1`) | Eligible FY/PY `min(max(0, ut.ostc.qualifying_income), max(0, ut.tc40s.l2))` (`$0` if NR or ineligible) | dollars | `ut-stc.tc40.2026` TC-40_S Line 1 |
| `ut.tc40s.l2` | Federal adjusted gross income (`TC-40_S Line 2`) | `max(0, ut.tc40.l2)` (`Form TC-40 Line 2` Federal AGI) | dollars | `ut-stc.tc40.2026` TC-40_S Line 2 |
| `ut.tc40s.l3` | Other-state ratio (`TC-40_S Line 3`) | `clamp_unit(round_4(ut.tc40s.l1 / ut.tc40s.l2))` (`0.0000` if `l1 == 0 || l2 == 0`) | 4 dec (`0.0000`–`1.0000`) | `ut-stc.tc40.2026` TC-40_S Line 3 |
| `ut.tc40s.l4` | Utah income tax base (`TC-40_S Line 4`) | FY: `ut.tc40.l20` (per `TC-40_S Line 4`: *"Utah income tax from TC-40, line 20"*); PY: `ut.tc40b.l41` (apportioned Utah tax on `TC-40 Line 22`, per *"Part-year residents, see instructions"*). (`$0` for NR.) | dollars | `ut-stc.tc40.2026` TC-40_S Line 4 |
| `ut.tc40s.l5` | Credit limitation (`TC-40_S Line 5`) | `round_dollars(ut.tc40s.l4 * ut.tc40s.l3)` | dollars | `ut-stc.tc40.2026` TC-40_S Line 5 |
| `ut.tc40s.l7` | Allowable TC-40_S credit (`NN008PT`) | `min(ut.tc40s.l5, max(0, ut.ostc.tax_paid), ut.tc40.l22)` (`$0` if Nonresident) | dollars | `ut-stc.tc40.2026` TC-40_S Lines 6–7; `ut-stc.tc40inst.2026` p. 18 |
| `ut.tc40.l23` | Nonapportionable nonrefundable credits (`TC-40_A Part 3`) | `ut.tc40s.l7` (reduces `ut.tc40.l24 = max(0, l22 - l23)` -> `l29` -> `ut.summary.total_tax`) | dollars | `ut-stc.tc40.2026` TC-40 Lines 23–24 |

## Conditions and edge cases

1. **TY2026 TC-40 Line Ordering & Rate (`4.45%`):**
   - Unlike TY2025 (`4.5%`, where `TC-40` placed Utah tax at `Line 22`, `TC-40A Part 3` apportionable credits at `Line 24`, `TC-40B Line 41` at `TC-40 Line 25`, and `TC-40A Part 4` nonapportionable credits at `Line 26`), **2026 Final Form TC-40** (`ut-stc.tc40.2026` FINAL `11/24/26`) uses **4.45%** (`S.B. 60`), places `Taxpayer Tax Credit` at `Lines 9–18`, `Qualified Exempt Taxpayer` at `Line 19`, `TC-40 Line 20 = max(0, l8 - l18)` (`$0` if `l19`), `TC-40_A Part 1 apportionable credits` at `Line 21`, `TC-40 Line 22 = Resident max(0, l20 - l21) / PY&NR TC-40_B Line 41`, `TC-40_S` (`NN008PT`, `TC-40_A Part 3`) at `TC-40 Line 23`, and `TC-40 Line 24 = max(0, l22 - l23)`.
   - Notice `ut.tc40a.an001` (`Utah EITC`) in `ut.rs` already caps at `UT W-2 wages`; keep existing `TC-40_A Part 1` credits flowing through `ut.tc40.l21`, which `TC-40_B Line 40` subtracts **before** multiplying by `TC-40_B Line 39`!
2. **Form TC-40_S Part-Year & Nonresident Eligibility (`ut-stc.tc40inst.2026` p. 18; `ut-stc.tc40.2026` TC-40_S):**
   - Nonresidents **do not qualify** for `TC-40_S` (`Error` diagnostic + `$0` credit if `ut.other_state_credit_claimed = true`).
   - Full-Year Residents and Part-Year Residents qualify for `TC-40_S` (no reciprocity agreements: `is_wage_reciprocal("ut", _) == false`).
   - Note: `TC-40_S Line 4` literally reads `TC-40, line 20` (for FY) and apportioned `TC-40_B Line 41` (`TC-40 Line 22`) for PY, with the final credit capped at `TC-40 Line 22` so Line 24 cannot go negative (`"cannot result in a refund"`, `ut-stc.tc40inst.2026` p. 10).
3. **Preserved Tier 1 Scope Gates:** `ut.pte_withholding`, `ut.tc40a.other_additions`, `ut.tc40a.other_subtractions`, `ut.tc40a.other_credits`, `ut.married_couple_split`, `ut.nr.mixed_spousal_residency`, and `ut.unsupported.*` remain active in `ut.scope`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `4.45%` flat rate, Single `$18,696` Taxpayer Tax Credit base phase-out, `$16,100` federal standard deduction -> `TTC = $0` at `$100,000`):

| Scenario | Inputs | Expected |
|---|---|---|
| **UT Nonresident (zero UT source)** | Single, `ut.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ut.tc40b.l38a = 0`, `ut.tc40b.l38b = 100000`, `ut.tc40b.l39 = 0.0000`, `ut.tc40.l22 = 0`, `ut.summary.total_tax = 0` |
| **UT Nonresident (`$40k` UT + `$60k` TX)** | Single, `ut.residency = "nonresident"`, UT W-2 `$40,000` (`box15="UT"`, `$1,800` WH) + TX W-2 `$60,000` | `ut.tc40.l8 = 4450`, `ut.tc40.l18 = 0`, `ut.tc40b.l38a = 40000`, `ut.tc40b.l39 = 0.4000`, `ut.tc40b.l41 = 1780`, `ut.tc40.l22 = 1780`, `ut.summary.total_tax = 1780`, `ut.summary.refund_or_owed = 20` |
| **UT Part-Year Resident (`$40k` UT incl. `$15k` taxed by CO)** | Single, `ut.residency = "part_year_resident"`, UT W-2 `$25,000` + CO W-2 `$15,000` + AZ W-2 `$60,000` (`ut.tc40b.ut_wages = 40000`), `ut.other_state_credit_claimed = true`, `ut.ostc.other_state = "CO"`, `ut.ostc.qualifying_income = 15000`, `ut.ostc.tax_paid = 700` | `ut.tc40b.l39 = 0.4000`, `ut.tc40b.l41 = 1780`, `ut.tc40s.l3 = 0.1500` (`15k/100k`), `ut.tc40s.l4 = 1780`, `ut.tc40s.l5 = 267`, `ut.tc40.l23 = 267`, `ut.tc40.l24 = 1513`, `ut.summary.total_tax = 1513` |
| **UT Full-Year Resident TC-40_S (`NY` `$40k`, `$3k` paid)** | Single, `ut.residency = "full_year_resident"`, UT W-2 `$60,000` + NY W-2 `$40,000`, `ut.other_state_credit_claimed = true`, `ut.ostc.other_state = "NY"`, `ut.ostc.qualifying_income = 40000`, `ut.ostc.tax_paid = 3000` | `ut.tc40.l7 = 100000`, `ut.tc40.l20 = 4450`, `ut.tc40s.l3 = 0.4000`, `ut.tc40s.l5 = 1780`, `ut.tc40.l23 = 1780`, `ut.tc40.l24 = 2670`, `ut.summary.total_tax = 2670` |

## Verification log

- **2026-11-30 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/ut-stc.tc40.2026.pdf` (`FINAL 11/24/26`: `TC-40` pp. 1–3 Lines 1–39, `TC-40_A` pp. 5–7 Parts 1–6, `TC-40_B` pp. 8–9 Lines 1–41, `TC-40_S` p. 10 Lines 1–7 / `NN008PT`), `research/cache/ut-stc.tc40inst.2026.pdf` (`DRAFT 11/17/26`: pp. 10, 18–19 `NN008PT`, pp. 26–28 `TC-40_B`), `research/cache/ut-stc.tc150.2026.pdf` (`FINAL 11/24/26`: `AN001PT`–`AN005PT`), `research/cache/ut-stc.tc40b.2025.pdf` (`Line 41 -> TC-40 Line 25`), `research/cache/ut-stc.tc40s.2025.pdf`, and `research/cache/ut-stc.tc40inst.2025.pdf` (pp. 9, 24–26). Cross-checked node IDs in `crates/t4a-states-2026/src/ut.rs` and `params/ut.toml`.
  - **Corrections made:** (1) fixed the TY2025 historical comparison in Condition 1 (`2025 TC-40B` ended at `Line 41 -> TC-40 Line 25`, not `Line 40 -> Line 20`); (2) replaced nonexistent `ut.unmodeled_tc40a` with actual `ut.rs` `ut.scope` node IDs (`ut.tc40a.other_additions`, `ut.tc40a.other_subtractions`, `ut.tc40a.other_credits`, `ut.married_couple_split`), and noted `TC-40_A Part 2` (`AR001PT`) remains guarded until modeled; (3) cleaned up the draft question in `ut.tc40s.l4` into an explicit FY/PY rule.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`, `4.45%` flat rate, Single `$18,696` TTC phase-out base, `$16,100` federal standard deduction): exact match (`total_tax` = `0`, `1780`, `1513`, `2670`; `refund_or_owed` = `20` in Ex 2).

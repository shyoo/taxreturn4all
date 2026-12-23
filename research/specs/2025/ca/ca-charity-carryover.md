# California Schedule CA (540 & 540NR) Charitable Contributions & Carryover Ledger — TY2025

| | |
|---|---|
| Form | `schca` (Part II Lines 11–14) / `schcanr` (Part III Lines 11–14, Part IV Lines 2–4) |
| Sources | `ftb.p540.2025`, `ftb.blank.schca.2025`, `ftb.p1001.2025`, `ftb.b540nr.2025`, `ftb.schcanr.2025`, `ftb.ischcanr.2025`, `irs.p526.2025` |
| Author | Track A Spec Author, 2026-11-20 |
| Verifier | Track A Spec Verifier (2026-11-19 — independently verified against `ftb.p540.2025.pdf`, `ftb.p1001.2025.pdf`, `ftb.b540nr.2025.pdf`, `ftb.blank.schca.2025.pdf`, `ftb.blank.schcanr.2025.pdf`, `ftb.ischcanr.2025.html`, and `irs.p526.2025.pdf`) |
| Scope | Extends [`schca.md`](schca.md) and [`f540nr.md`](f540nr.md) for California Schedule CA (540) Part II and Schedule CA (540NR) Part III Lines 11–14 (`Gifts to Charity`): California nonconformity with the federal 60% cash AGI limit (`50%` California cap on **federal AGI**), California `50%` / `30%` / `20%` percentage limits, Column B subtractions and Column C additions relative to federal Schedule A Lines 11–14, California 5-year oldest-year-first (FIFO) charitable carryover ledger (`ca.schca.ws.charity_carryover.*`), Form 540NR Part IV itemized deduction proration, and explicit `Unsupported` boundaries for qualified conservation contributions (QCCs), College Access Tax Credit, college athletic seating rights, R&TC § 17275.4 disallowances, and pre-2002 private operating foundation stock carryovers. |

---

## Key Conformity & AGI-Base Findings (Verified Against Cached FTB Sources)

1. **AGI Percentage Base (`Form 540, line 13` / `Form 540NR, line 13` = Federal AGI, NOT California AGI):**
   - Cached FTB instructions explicitly state for both residents and nonresidents/part-year residents:
     - *"California itemized deductions may be limited based on federal AGI."* (`ftb.p540.2025` p. 13)
     - *"Your California deduction may be different from your federal deduction. California limits the amount of your deduction to **50% of your federal AGI**. Figure the difference between the amount allowed using federal law and the amount allowed using California law. Enter the difference on line 11, column B."* (`ftb.p540.2025` p. 66, Line 11; repeated verbatim for Line 12, p. 66; `ftb.p1001.2025` p. 24, `Gifts` item 1; `ftb.b540nr.2025` p. 65).
     - *"Under federal law, the amount of qualified conservation contribution deductions allowed is no more than 50% of federal AGI. California law limits the amount of qualified conservation contribution deductions to no more than **30% of federal AGI**."* (`ftb.p540.2025` p. 67, Line 12; `ftb.p1001.2025` p. 24).
   - Accordingly, all California Schedule CA charitable percentage ceilings (`50%`, `30%`, `20%`) use **`ca_limit_agi = max(0, us.f1040.l11b)`** (`ca.f540.l13` / `ca.f540nr.l13`), matching California's use of federal AGI for the 7.5% medical floor (Line 2–3), 2% miscellaneous floor (Line 23–24), and Pease limitation (Line 29). *(For RDPs, FTB requires combined federal AGI per `ftb.p540.2025` p. 57 / `ftb.b540nr.2025` p. 53 — marked `Unsupported` in current scope.)*
2. **Nonconformity with Federal `60%` Cash AGI Limit (`50%` California Cap):**
   - Federal law (TCJA, extended under P.L. 119-21) allows up to **`60%`** of AGI for cash contributions to 50%-limit organizations (`irs.p526.2025` p. 23).
   - **California does not conform** (`ftb.p540.2025` pp. 57, 66; `ftb.p1001.2025` p. 24; `ftb.b540nr.2025` p. 65): California caps `cash_first` deductions (and aggregate 50%-limit organization deductions) at **`50%` of federal AGI**.
   - **Downstream consequences:**
     - Any current-year `cash_first` contribution exceeding `50%` of federal AGI is subtracted in **Line 11, Column B** and enters California's separate carryforward ledger (`2025` `cash_first` → `2026`).
     - Because California's overall `50%` cap is tighter than federal's `60%` cash cap, California can absorb **fewer** prior-year cash carryovers on Line 13 (producing a **Line 13, Column B subtraction**), OR — in a subsequent year when California has an unabsorbed prior-year carryover created by an earlier year's `50%` cap that federal already deducted under `60%` — California's carryover can exceed federal's, producing a **Line 13, Column C addition** (`ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24).
3. **Other Conformed Percentage Limits & 5-Year FIFO Carryover (`irs.p526.2025` pp. 24–29; `ftb.p540.2025` pp. 66–67):**
   - Within the general IRC § 170 structure conformed by California (absent specific R&TC modifications), California applies:
     - **`50%` of federal AGI**: `cash_first` and `ordinary_first` (combined cap `50%`, with `cash_first` deducted first).
     - **`30%` of federal AGI**: `ordinary_other` (non-50%-limit organizations, capped at `min(30%, 50% - all_50pct_orgs)`), and `capital_gain_first` (30% capital gain property to 50%-limit organizations, capped at `min(30%, 50% - (cash + ordinary_first + ordinary_other))`).
     - **`20%` of federal AGI**: `capital_gain_other` (capital gain property to non-50%-limit organizations or "for the use of", capped at `min(20%, 30% - d_cg30, 30% - d_other30, 50% - (d_cash50 + d_ord50 + d_other30 + d_cg30))`).
     - **5-year FIFO carryover:** Excess contributions carry forward up to **5 years** (`2020..=2024` entering TY2025; unabsorbed `2020` carryovers expire permanently after TY2025). Within each category, current-year TY2025 contributions are deducted before prior-year carryovers, and prior-year carryovers are absorbed oldest-year-first (`2020 -> 2021 -> 2022 -> 2023 -> 2024`). Unlike federal (where `2021` cash carryovers use a `60%` limit per `irs.i1040sca.2025` p. 11), `2021` cash carryovers in California remain subject to California's **`50%`** limit (`ftb.p540.2025` p. 66).
4. **Form 8283 Substantiation Conformity:**
   - California conforms to federal Form 8283 / § 170(f)(8) CWA / § 170(f)(11) qualified appraisal / § 170(f)(12) Form 1098-C substantiation rules (`ftb.p540.2025` p. 66 references federal Schedule A amounts in Column A). Any gift disallowed federally (missing CWA `>= $250`, missing Form 8283 Section B Parts IV/V signatures, etc.) is likewise disallowed for California.

---

## Inputs

In addition to federal Form 1040 / Schedule A / Form 8283 facts (`us.f1040.l11b`, `us.scha.l11..l14`, `us.scha.charity.*`, `us.f8283.*`):

| Fact id | Type | Meaning | Default / Constraint | Source |
|---|---|---|---|---|
| `ca.f540.l13` / `ca.f540nr.l13` | Money | Federal AGI (`us.f1040.l11b`) used as percentage limit base | `>= 0` for cap calculation | `ftb.p540.2025` pp. 13, 66; `ftb.p1001.2025` p. 24 |
| `ca.charity.carryover.<i>.year` | Integer | Origin tax year of California opening carryover (`2020..=2024`) | Defaults to federal `us.scha.charity.carryover.<i>.*` only if `ca.charity.carryover_same_as_federal = true` | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| `ca.charity.carryover.<i>.category` | Enum | Category retained from origin year (`cash_first`, `ordinary_first`, `ordinary_other`, `capital_gain_first`, `capital_gain_other`) | Matches federal categories | `irs.p526.2025` pp. 28–29 |
| `ca.charity.carryover.<i>.amount` | Money | Opening TY2025 California charitable carryover balance | `>= 0` | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| `ca.charity.carryover_same_as_federal` | Bool | Taxpayer confirms opening TY2025 CA carryover ledger equals federal opening carryover ledger | `false`; if federal `us.scha.l13 > 0` or federal carryovers exist and neither `ca.charity.carryover.*` nor `carryover_same_as_federal = true` is supplied → `Unsupported` | `ftb.p1001.2025` p. 24 |
| `ca.charity.college_access_credit_amount` | Money | Contribution to College Access Tax Credit Fund deducted on federal Schedule A when claiming CA credit | `$0`; `> $0` → `Unsupported` (or explicit Line 11 Col B subtraction) | `ftb.p540.2025` p. 66; `ftb.p1001.2025` p. 24 |
| `ca.charity.athletic_seating_rights` | Money | Amount paid for college athletic seating rights (80% CA deduction under pre-TCJA IRC § 170(l)) | `$0`; `> $0` → `Unsupported` | `ftb.b540nr.2025` p. 65 |
| `ca.charity.rt_c_17275_4_disallowance` | Money | Disallowed contributions to postsecondary institution / Key Worldwide Foundation under R&TC § 17275.4 | `$0`; `> $0` → `Unsupported` | `ftb.p540.2025` pp. 66–67; `ftb.p1001.2025` p. 24 |
| `ca.charity.pre2002_foundation_stock_diff` | Money | Pre-2002 private operating foundation appreciated stock FMV-vs-basis carryover difference | `$0`; `> $0` → `Unsupported` | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| `ca.charity.qcc_carryover_expired_amount` | Money | Federal QCC carryover (`> 5` yrs up to `15` yrs) whose 5-year CA carryover period expired | `$0`; `> $0` → `Unsupported` | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |

**California Parameters (`crates/t4a-ca-2025/params.toml` `[charity]`):**
- `ca.param.charity.cash_rate = 50%` (`ftb.p540.2025` p. 66; `ftb.p1001.2025` p. 24 — nonconformity with federal 60%)
- `ca.param.charity.ordinary_rate = 50%` (`ftb.p540.2025` p. 66; `irs.p526.2025` p. 24)
- `ca.param.charity.other_rate = 30%` (`irs.p526.2025` pp. 24–25)
- `ca.param.charity.capital_gain_other_rate = 20%` (`irs.p526.2025` p. 25)
- `ca.param.charity.qcc_rate = 30%` (`ftb.p540.2025` p. 67 — `Unsupported` QCC boundary)
- `ca.param.charity.carryover_years = 5` (`ftb.p540.2025` p. 67; `irs.p526.2025` p. 29)

---

## Lines

### Part A — California Charitable Ordering & FIFO Carryover Ledger (`ca.schca.ws.charity_carryover.*`)

Let `agi_ca_lim = max(0, us.f1040.l11b)` (`ca.f540.l13` / `ca.f540nr.l13`), and let `cap50 = 0.50 * agi_ca_lim`, `cap30 = 0.30 * agi_ca_lim`, `cap20 = 0.20 * agi_ca_lim` (rounded per `Money::round_dollars` at line/cap boundaries).

Within each category `cat in [cash_first, ordinary_first, ordinary_other, capital_gain_first, capital_gain_other]` in strict Worksheet 2 precedence:
1. **`cash_first` (`50%` CA limit):** `limit_ca(cash_first) = cap50`.
   - Deduct current-year 2025 `cash_first`: `ca_cur_ded(cash_first) = min(current_2025(cash_first), cap50)`.
   - Absorb CA opening `cash_first` carryovers `y = 2020..=2024` in FIFO order up to `avail_cap = cap50 - ca_cur_ded(cash_first)`.
   - Let `d_ca_cash50 = ca_cur_ded(cash_first) + ca_absorbed(cash_first)`.
2. **`ordinary_first` (`50%` CA limit):** `limit_ca(ordinary_first) = max(0, cap50 - d_ca_cash50)`.
   - Deduct current-year `ordinary_first`, then FIFO absorb CA `ordinary_first` carryovers `2020..=2024`.
   - Let `d_ca_ord50 = ca_cur_ded(ordinary_first) + ca_absorbed(ordinary_first)`.
3. **`ordinary_other` (`30%` CA limit):**
   - `all_ca_50pct_orgs = (current_2025(cash_first) + sum_y ca_opening(cash_first, y)) + (current_2025(ordinary_first) + sum_y ca_opening(ordinary_first, y)) + (current_2025(capital_gain_first) + sum_y ca_opening(capital_gain_first, y))`.
   - `limit_ca(ordinary_other) = min(cap30, max(0, cap50 - all_ca_50pct_orgs))`.
   - Deduct current-year `ordinary_other`, then FIFO absorb CA `ordinary_other` carryovers `2020..=2024`.
   - Let `d_ca_other30 = ca_cur_ded(ordinary_other) + ca_absorbed(ordinary_other)`.
4. **`capital_gain_first` (`30%` CA limit):**
   - `limit_ca(capital_gain_first) = min(cap30, max(0, cap50 - (d_ca_cash50 + d_ca_ord50 + d_ca_other30)))`.
   - Deduct current-year `capital_gain_first`, then FIFO absorb CA `capital_gain_first` carryovers `2020..=2024`.
   - Let `d_ca_cg30 = ca_cur_ded(capital_gain_first) + ca_absorbed(capital_gain_first)`.
5. **`capital_gain_other` (`20%` CA limit):**
   - `limit_ca(capital_gain_other) = min(cap20, max(0, cap30 - d_ca_cg30), max(0, cap30 - d_ca_other30), max(0, cap50 - (d_ca_cash50 + d_ca_ord50 + d_ca_other30 + d_ca_cg30)))`.
   - Deduct current-year `capital_gain_other`, then FIFO absorb CA `capital_gain_other` carryovers `2020..=2024`.

| Line id | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.schca.ws.charity_carryover.<cat>.<y>.opening` | CA opening TY2025 carryover (`y in 2020..=2024`) | Sum of `ca.charity.carryover.<i>.amount` (or federal opening if `carryover_same_as_federal = true`) | dollars | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| `ca.schca.ws.charity_carryover.<cat>.<y>.absorbed` | CA FIFO absorbed amount (`y = 2020..=2024`) | `min(opening(cat, y), avail_cap_ca(cat) - sum_{p < y} absorbed(cat, p))` | dollars | `irs.p526.2025` p. 29; `ftb.p540.2025` p. 67 |
| `ca.schca.ws.charity_carryover.<cat>.2020.expired` | CA unabsorbed `2020` carryover expiring after TY2025 | `opening(cat, 2020) - absorbed(cat, 2020)` | dollars | `ftb.p540.2025` p. 67; `irs.p526.2025` p. 29 |
| `ca.schca.ws.charity_carryover.<cat>.carryforward_2026.<y>` | CA TY2026 carryforward (`y in 2021..=2024`) | `opening(cat, y) - absorbed(cat, y)` | dollars | `ftb.p1001.2025` p. 24; `irs.p526.2025` pp. 28–29 |
| `ca.schca.ws.charity_carryover.<cat>.carryforward_2026.2025` | CA TY2026 carryforward from TY2025 excess | `max(0, current_2025(cat) - ca_cur_ded(cat))` | dollars | `ftb.p1001.2025` p. 24; `irs.p526.2025` pp. 25, 28 |
| `ca.schca.ws.charity_carryover.carryforward_2026.total` | Total CA TY2026 charitable carryforward | `sum_{cat, y in 2021..=2025} carryforward_2026.<cat>.<y>` | dollars | `ftb.p1001.2025` p. 24 |

### Part B — Schedule CA (540) Part II & Schedule CA (540NR) Part III Lines 11–14

*(For Form 540NR, replace `ca.schca.s2.*` with `ca.schcanr.s2.*`; see Reconciliation Note below on `ca.schcanr.s2.l14` vs. `.a` in `schcanr.fields.toml`.)*

| Line id | Label (as printed) | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.schca.s2.l11.a` | Line 11 Col A — Gifts by cash or check (Federal) | `us.scha.l11` | dollars | `ftb.p540.2025` p. 66; `ftb.blank.schca.2025` Side 6 |
| `ca.schca.s2.l11.ca` *(ws)* | CA allowed current-year cash gifts | `ca_cur_ded(cash_first) + ca_cur_ded(ordinary_other_cash)` *(where `ordinary_other_cash` is the cash portion of `ordinary_other`; `ordinary_other` noncash remains `Unsupported` per [`f8283-charity-carryover.md`](../us/f8283-charity-carryover.md))* | dollars | `ftb.p540.2025` p. 66; `ftb.p1001.2025` p. 24 |
| `ca.schca.s2.l11.b` | Line 11 Col B — Cash subtractions | `max(0, ca.schca.s2.l11.a - ca.schca.s2.l11.ca)` | dollars | `ftb.p540.2025` p. 66; `ftb.p1001.2025` p. 24 |
| `ca.schca.s2.l11.c` | Line 11 Col C — Cash additions | `max(0, ca.schca.s2.l11.ca - ca.schca.s2.l11.a)` | dollars | `ftb.b540nr.2025` p. 65 |
| `ca.schca.s2.l12.a` | Line 12 Col A — Other than by cash or check (Federal) | `us.scha.l12` | dollars | `ftb.p540.2025` p. 66; `ftb.blank.schca.2025` Side 6 |
| `ca.schca.s2.l12.ca` *(ws)* | CA allowed current-year noncash gifts | `ca_cur_ded(ordinary_first) + ca_cur_ded(capital_gain_first) + ca_cur_ded(capital_gain_other)` | dollars | `ftb.p540.2025` pp. 66–67; `ftb.p1001.2025` p. 24 |
| `ca.schca.s2.l12.b` | Line 12 Col B — Noncash subtractions | `max(0, ca.schca.s2.l12.a - ca.schca.s2.l12.ca)` | dollars | `ftb.p540.2025` pp. 66–67 |
| `ca.schca.s2.l12.c` | Line 12 Col C — Noncash additions | `max(0, ca.schca.s2.l12.ca - ca.schca.s2.l12.a)` | dollars | `ftb.p540.2025` p. 66 |
| `ca.schca.s2.l13.a` | Line 13 Col A — Carryover from prior year (Federal) | `us.scha.l13` | dollars | `ftb.p540.2025` p. 67; `ftb.blank.schca.2025` Side 6 |
| `ca.schca.s2.l13.ca` *(ws)* | CA allowed prior-year carryover | `sum_{cat, y in 2020..=2024} ca.schca.ws.charity_carryover.<cat>.<y>.absorbed` | dollars | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| `ca.schca.s2.l13.b` | Line 13 Col B — Carryover subtractions | `max(0, ca.schca.s2.l13.a - ca.schca.s2.l13.ca)` | dollars | `ftb.p540.2025` p. 67 |
| `ca.schca.s2.l13.c` | Line 13 Col C — Carryover additions | `max(0, ca.schca.s2.l13.ca - ca.schca.s2.l13.a)` | dollars | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| `ca.schca.s2.l14.a` | Line 14 Col A — Add lines 11–13 (Federal) | `l11.a + l12.a + l13.a` (equals `us.scha.l14`) | dollars | `ftb.blank.schca.2025` Side 6; `ftb.blank.schcanr.2025` Side 4 |
| `ca.schca.s2.l14.b` | Line 14 Col B — Total charity subtractions | `l11.b + l12.b + l13.b` | dollars | `ftb.blank.schca.2025` Side 6 |
| `ca.schca.s2.l14.c` | Line 14 Col C — Total charity additions | `l11.c + l12.c + l13.c` | dollars | `ftb.blank.schca.2025` Side 6 |
| `ca.schca.s2.l14` | Net California charitable deduction (feeds Line 18) | `l14.a - l14.b + l14.c` (equals `l11.ca + l12.ca + l13.ca`) | dollars | `ftb.p540.2025` pp. 66–67; `ftb.blank.schca.2025` Side 6 |

*(Form 540NR Part IV Proration: `ca.schcanr.s2.l14` enters `ca.schcanr.s2.l18` -> `l29` -> `l30` -> `ca.schcanr.l2`, and is multiplied by the 4-decimal Deduction Percentage `ca.schcanr.l3 = min(1.0000, max(0, CA_AGI / Total_CA_law_AGI))` on `ca.schcanr.l4`, where `CA_AGI = ca.schcanr.l1` (`ca.schcanr.s1.l27.e`) and `Total_CA_law_AGI = ca.schcanr.s1.l27.d`, per `ftb.b540nr.2025` pp. 66–67 and `ftb.ischcanr.2025.html`.)*

---

## Conditions, Edge Cases, and Explicit `Unsupported` Boundaries

| Condition | Outcome | Citation |
|---|---|---|
| **Taxpayer takes Federal Standard Deduction, itemizes for California** | Taxpayer completes pro-forma Federal Schedule A (`us.scha.l11..l14` populated), checks Schedule CA Part II/III top box, and applies CA `50%/30%/20%` rules on `ca.schca.s2.*` / `ca.schcanr.s2.*`. | `ftb.p540.2025` p. 66; `ftb.b540nr.2025` p. 13 |
| **California Pease Itemized Limitation (`Line 29`)** | Charitable deductions on Line 14 are **not** protected on Line 2 of the Itemized Deductions Worksheet (only Medical, Investment Interest, Casualty/Theft, and Gambling Losses are protected), so Line 14 enters the 80% reducible base when Federal AGI exceeds `$252,203` / `$378,310` / `$504,411`. | `ftb.p540.2025` p. 68 |
| **Qualified Conservation Contributions (QCCs)** | **`Unsupported` diagnostic**: CA caps QCCs at `30%` of federal AGI (vs. `50%`/`100%` federal) and limits carryovers to `5` years (vs. `15` years federal). Any QCC or `qcc_carryover_expired_amount > $0` emits `Unsupported`. | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| **College Access Tax Credit fund contribution (`ca.charity.college_access_credit_amount > $0`)** | **`Unsupported` diagnostic**: Amount used to calculate CA College Access Tax Credit must be subtracted on Line 11 Col B (double-benefit disallowance). | `ftb.p540.2025` p. 66; `ftb.p1001.2025` p. 24 |
| **College athletic seating rights (`ca.charity.athletic_seating_rights > $0`)** | **`Unsupported` diagnostic**: California nonconformity with TCJA repeal of IRC § 170(l) 80% deduction (`Line 11 Col C`). | `ftb.b540nr.2025` p. 65 |
| **R&TC § 17275.4 criminal disallowance (`rt_c_17275_4_disallowance > $0`)** | **`Unsupported` diagnostic**: Disallowance of postsecondary institution / Key Worldwide Foundation gifts (`Lines 11–12 Col B`). | `ftb.p540.2025` pp. 66–67; `ftb.p1001.2025` p. 24 |
| **Pre-2002 private operating foundation stock carryover (`pre2002_foundation_stock_diff > $0`)** | **`Unsupported` diagnostic**: FMV vs. basis carryover difference on `Line 13 Col B`. | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| **Unconfirmed opening CA carryover balance** (when federal `us.scha.l13 > $0` or carryovers exist, and neither `ca.charity.carryover.*` nor `ca.charity.carryover_same_as_federal = true` is provided) | **`Unsupported` diagnostic**: Prior-year CA carryovers can diverge from federal carryovers due to the `50%` vs. `60%` cash cap (`ftb.p1001.2025` p. 24). | `ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24 |
| **RDP combined federal AGI, Form 540NR nonresident alien worldwide-AGI adjustment, or nonresident military pay exclusion from federal AGI** | **`Unsupported` diagnostic**: Special AGI base rules apply (including `ftb.b540nr.2025` p. 67 Line 29 Note 3 subtracting military pay of a nonresident-domiciled servicemember from federal AGI). | `ftb.p540.2025` p. 57; `ftb.b540nr.2025` pp. 53, 67; `ftb.ischcanr.2025.html` |

---

## Worked Examples

1. **Cash Gift `55%` of Federal AGI + Prior Carryover + Noncash (`CB3` Pattern, `ftb.p540.2025` pp. 66–67; `ftb.p1001.2025` p. 24):**
   - `us.f1040.l11b = $100,000` (Federal AGI), `ca.f540.l17 = $96,000` (CA AGI after `$4,000` U.S. Treasury interest subtraction).
   - Current TY2025 `cash_first = $55,000` (`55%` of `$100,000`), current TY2025 `ordinary_first` noncash = `$2,000`, `2023` `cash_first` opening carryover = `$3,000` (same for Fed and CA).
   - **Federal:** `cash_first` cap = `60% * $100,000 = $60,000` → `us.scha.l11 = $55,000`, `us.scha.l13 = $3,000` (`2023` absorbed), `us.scha.l12 = $0` (`50% * $100,000 - $58,000 <= 0`), `us.scha.l14 = $58,000`, Fed 2026 carryforward = `$2,000` (`2025` `ordinary_first`).
   - **California:** `cash_first` cap = **`50% * $100,000 (Fed AGI) = $50,000`** → CA allows `$50,000` on Line 11, `$0` on Line 12, `$0` on Line 13.
   - **Schedule CA Part II:** Line 11 Col A = `$55,000`, Col B = `$5,000`; Line 12 Col A/B/C = `$0`; Line 13 Col A = `$3,000`, Col B = `$3,000`; Line 14 Col A = `$58,000`, Col B = `$8,000`, Col C = `$0` → Net CA charitable deduction = **`$50,000`**.
   - **California 2026 Carryforward Ledger:** `$3,000` (`2023` `cash_first`) + `$5,000` (`2025` `cash_first`) + `$2,000` (`2025` `ordinary_first`) = **`$10,000`**.
2. **Prior-Year CA `50%` Cap Creating Line 13 Column C Addition (`ftb.p540.2025` p. 67; `ftb.p1001.2025` p. 24):**
   - Suppose in TY2024, `Fed AGI = $100,000` and taxpayer gave `$55,000` cash (no other gifts). Federal deducted `$55,000` (`$0` fed carryover to 2025); California capped TY2024 at `$50,000` and created a `$5,000` `2024` `cash_first` CA carryover.
   - In TY2025, `Fed AGI = $100,000` and taxpayer gives `$20,000` cash. Federal Line 13 Col A = `$0`; California absorbs the `$5,000` `2024` CA carryover (`$20,000 + $5,000 <= $50,000`), entering **`$5,000` on Line 13, Column C** (and Line 14 Col C = `$5,000`, total CA charitable deduction = `$25,000`).

*(See [`F8283B-CA-CHARITY-SCENARIOS-2025.md`](../../../F8283B-CA-CHARITY-SCENARIOS-2025.md) Scenario `CB3` for full Form 1040, Schedule A, Schedule CA Part II, and Form 540 line-by-line numbers.)*

---

## Changes from Prior Year

- **Schedule CA (540) / (540NR) (2025):** Retains California nonconformity with the TCJA/OBBBA `60%` cash charitable limit (`50%` of federal AGI cap), `50%` QCC limit (`30%` of federal AGI cap, `5`-year carryover), and R&TC § 17275.4 disallowance (`ftb.p540.2025` pp. 6, 57, 66–67; `ftb.p1001.2025` p. 24).
- **Federal SALT cap update in TY2025 (`$40,000` / `$20,000` MFS on Line 5e):** Noted on Schedule CA Part II Line 5e (`ftb.p540.2025` p. 66); does not alter Lines 11–14 charitable math except insofar as total itemized deductions exceed California's standard deduction.

---

## Open Questions

1. **Discrepancy Note on AGI Base (`Federal AGI` vs. `California AGI`):** Initial Wave 1 scoping notes asked whether California uses California AGI (`Form 540, line 17`) for charitable limits. Direct inspection of all cached TY2025 FTB sources (`ftb.p540.2025` pp. 13, 66–67; `ftb.p1001.2025` p. 24; `ftb.b540nr.2025` pp. 65–66) confirms California explicitly uses **federal AGI (`Form 540, line 13` / `Form 540NR, line 13`)** (`"California limits the amount of your deduction to 50% of your federal AGI"`).
2. **Existing Code Reconciliation (`rules.rs`, `f540nr.rs`, `schca.fields.toml`, `schcanr.fields.toml`):**
   - `crates/t4a-ca-2025/src/rules.rs` (`ca.schca.s2.l14`) currently accepts `ca.itemized.charity` or `us.scha.l11 + l12 + l13` and emits `Unsupported` if `gifts > 50% * ca.f540.l13` or `us.scha.l12 != 0` or `us.scha.l13 != 0`. Wave 3 should replace that blanket `Unsupported` gate with the exact Lines 11–14 Col A/B/C rules and `ca.schca.ws.charity_carryover.*` ledger above, and map Schedule CA Page 6 widgets verified on `ftb.blank.schca.2025.pdf` Side 6 (`540ca_form - 6001..6003` = Line 11 Cols A/B/C, `6004..6006` = Line 12 Cols A/B/C, `6007..6009` = Line 13 Cols A/B/C, `6010..6012` = Line 14 Cols A/B/C) in `forms/2025/schca.fields.toml` (currently ending at `4034`).
   - Verified on `ftb.blank.schcanr.2025.pdf` Page 4: `540NR CA - 4066..4068` = Line 11 Cols A/B/C, `4069..4071` = Line 12 Cols A/B/C, `4072..4074` = Line 13 Cols A/B/C, and `4075..4077` = Line 14 Cols A/B/C (`4075` has `rect=[372.2, 717.4, 431.9, 730.4]`, which is Column A). In `forms/2025/schcanr.fields.toml`, `540NR CA - 4075` is currently mapped to `ca.schcanr.s2.l14`, while `crates/t4a-ca-2025/src/f540nr.rs` uses `ca.schcanr.s2.l14` as the net CA amount feeding Line 18 (and line 1836 also adds `ca.schcanr.s2.l14` into `ca.schcanr.s2.l17.a`). Wave 3 should remap `540NR CA - 4075` to `ca.schcanr.s2.l14.a`, feed `ca.schcanr.s2.l14.a` into `ca.schcanr.s2.l17.a`, and keep `ca.schcanr.s2.l14` as the net CA charitable deduction feeding Line 18.
3. **College athletic seating rights on `ftb.p540.2025` vs. `ftb.b540nr.2025`:** `ftb.b540nr.2025` p. 65 explicitly prints the `College athletic seating rights` Line 11 Column C instruction, whereas `ftb.p540.2025` p. 66 omits that paragraph (though `R&TC § 17201` applies identically to residents). Keeping `ca.charity.athletic_seating_rights > $0` as an `Unsupported` boundary in Wave 3 avoids silent divergence.

---

## Verification Log

- **Verifier:** Track A Spec Verifier (two-person rule)
- **Date:** `2026-11-19`
- **Cached Sources & Code Checked:**
  - `ftb.p540.2025.pdf` (pp. 11, 13–14, 57, 59, 65–68, 71)
  - `ftb.p1001.2025.pdf` (pp. 23–25)
  - `ftb.b540nr.2025.pdf` (pp. 13–14, 53, 64–67)
  - `ftb.blank.schca.2025.pdf` (Side 6 text & AcroForm widgets `540ca_form - 6001..6012`)
  - `ftb.blank.schcanr.2025.pdf` (Side 4 text & AcroForm widgets `540NR CA - 4066..4077`)
  - `ftb.ischcanr.2025.html` (Part III Lines 11–14, Part IV Lines 1, 3, 5)
  - `irs.p526.2025.pdf` (pp. 23–29)
  - `forms/2025/schca.fields.toml`, `forms/2025/schcanr.fields.toml`, `crates/t4a-ca-2025/src/rules.rs`, `crates/t4a-ca-2025/src/f540nr.rs`
- **Checks Performed & Passed:**
  - Confirmed California uses **federal AGI (`Form 540, line 13` / `Form 540NR, line 13`)** as the charitable percentage-limit base (`ftb.p540.2025.pdf` pp. 13, 66–67; `ftb.p1001.2025.pdf` p. 24; `ftb.b540nr.2025.pdf` p. 65).
  - Confirmed California's **`50%` of federal AGI** cap on qualified charitable contributions (nonconforming with federal `60%` cash limit), **`30%` of federal AGI** cap on QCCs with **`5`-year** carryover (vs. federal `50%`/`15`-yr), and Line 11/12 Col B subtractions + Line 13 Col B/C carryover adjustments (`ftb.p540.2025.pdf` pp. 66–67; `ftb.p1001.2025.pdf` p. 24; `ftb.b540nr.2025.pdf` pp. 65–66).
  - Confirmed `Unsupported` boundaries for College Access Tax Credit (Line 11 Col B), R&TC § 17275.4 criminal disallowance (Lines 11–12 Col B), college athletic seating rights (`ftb.b540nr.2025` p. 65 Line 11 Col C), pre-2002 private operating foundation appreciated stock carryover (Line 13 Col B), and QCCs / expired QCC carryovers.
  - Confirmed Schedule CA (540) Pease limitation (`Line 29`: thresholds `$252,203` / `$378,310` / `$504,411`, protected categories excluding charity) and California Standard Deduction (`$5,706` / `$11,412`) on `ftb.p540.2025.pdf` p. 68 and `ftb.blank.schca.2025.pdf` Side 6.
  - Verified exact AcroForm widget coordinates on `ftb.blank.schca.2025.pdf` Side 6 (`540ca_form - 6001..6012`) and `ftb.blank.schcanr.2025.pdf` Side 4 (`540NR CA - 4066..4077`).
- **Corrections Made:**
  1. Fixed Form 540NR Part IV line IDs in the proration note from `ca.schcanr.p4.l2..l4` to `ca.schcanr.l2`, `ca.schcanr.l3` (`ca.schcanr.l3.int`/`.dec`), and `ca.schcanr.l4`, matching `forms/2025/schcanr.fields.toml` and `crates/t4a-ca-2025/src/f540nr.rs`.
  2. Clarified `ca_cur_ded(ordinary_other_cash)` on `ca.schca.s2.l11.ca` as the cash portion of `ordinary_other` (while `ordinary_other` noncash remains `Unsupported`).
  3. Added the `ftb.b540nr.2025` p. 67 nonresident military pay exclusion from federal AGI to the `Unsupported` AGI-base boundary row.
  4. Updated Open Question 2 with exact verified widget IDs (`540ca_form - 6001..6012`, `540NR CA - 4066..4077`) and noted the `f540nr.rs` line 1836 `l14` vs `l14.a` reconciliation needed in Wave 3.

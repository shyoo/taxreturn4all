# Form 8283 (Section A) & Schedule A Line 13 Charity Carryover Ledger (2025) — Spec

**Author:** Agent
**Verifier:** `t1338.6-wave2-f8283` (2026-11-15 — independently verified against `irs.f8283.2025`, `irs.i8283.2025`, `irs.p526.2025`, `irs.i1040sca.2025`, and `crates/t4a-fed-2025/src/rules/scha.rs`)
**Sources:** `irs.f8283.2025` (Rev. December 2025), `irs.i8283.2025` (Rev. December 2025), `irs.p526.2025` (2025), `irs.i1040sca.2025` (2025), `irs.i1040gi.2025` (2025)

---

## Scope

This spec extends [`scha.md`](scha.md) and [`DONATION-PARITY-READINESS.md`](../../../DONATION-PARITY-READINESS.md) for TY2025 federal Schedule A charitable deductions in two areas:

1. **Form 8283, Section A (`us.f8283.*`):** Complete specification of Form 8283 filing trigger (`us.f8283.required`), Section A Part I / Line 1 item/group rows `0..5` (zero-based indices `0..=4`), item-level `$500` column waivers, reduced-FMV reporting, publicly traded securities basis omission, and explicit `Unsupported` boundaries for Section B (`> $5,000` qualified appraisal), vehicles `> $500` (Form 1098-C), and clothing/household items not in good used condition.
2. **Schedule A Line 13 FIFO Charity Carryover Ledger (`us.scha.charity.carryover.*` and `us.scha.ws.charity_carryover.*`):** Full source-year (`2020..=2024`) oldest-year-first (FIFO) absorption ledger across the five supported percentage-limit categories, permanent expiration of unabsorbed `2020` carryovers after TY2025, `2021` cash `60%` AGI carryover handling, transfer to `us.scha.l13`, and per-source-year `2026` carryforward ledger (`2021..=2025`).

**Out of scope / `Unsupported` boundaries covered explicitly below:**
- Form 8283 Section B (items or groups of similar items with claimed deduction `> $5,000`, qualified appraisals, Part IV Appraiser Declaration, Part V Donee Acknowledgment).
- Qualified vehicles with claimed deduction `> $500` (requiring Form 1098-C or § 170(f)(12) written acknowledgment and gross-proceeds / Exception 1 / Exception 2 verification).
- Clothing or household items not in good used condition or better (`$0` / disallowed for `<= $500`; `Unsupported` appraisal exception for a single item `> $500`).
- Pass-through entity K-1 noncash contributions (`us.f8283.l0.*`), qualified conservation contributions (QCCs), partial interests / restricted-use gifts, intellectual property (Form 8899), bargain sales, inventory COGS-difference rules, claiming prior-year noncash carryovers without attached prior-year Form 8283 copies, and complex carryover adjustments (marital/filing-status switches, NOLs, prior standard deduction years, surviving spouse).

**Line ID note (Section A Part I vs Line 1):** On official `irs.f8283.2025` p. 1, Section A contains only **Line 1** (printed rows `A`–`D`), while the `Part I` heading sits under Section B. To preserve exact form mapping while maintaining uniform hierarchical IDs, this spec uses `us.f8283.a.l1.<r>.<col>` for Section A Line 1 rows `r in 0..5` (`0..=4`). Rows `0..=3` populate Form 8283 Page 1 Line 1 rows `A..D`; row `4` (`r = 4`) maps to the attached continuation statement per `irs.i8283.2025 p. 2`; `row_count > 5` emits `Unsupported`.

---

## Inputs

### Form 8283 Section A & Noncash Item Inputs

For each donated noncash item or group of similar items `r in 0..5` (zero-based index `r in 0..=4`; extends `us.scha.charity.<category>.<i >.*` from [`scha.md`](scha.md) and [`DONATION-PARITY-READINESS.md`](../../../DONATION-PARITY-READINESS.md)):

| Input Line ID | Description | Type | Unit / Format | Default / Constraint | Source |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `us.f8283.l0.family_passthrough` | Family pass-through entity made the noncash contribution | bool | — | `false`; `true` → `Unsupported` | `irs.f8283.2025` p. 1 |
| `us.f8283.l0.entity_name` | Originating pass-through entity name (if different) | string | — | `""`; non-empty → `Unsupported` | `irs.f8283.2025` p. 1 |
| `us.f8283.l0.entity_tin` | Originating pass-through entity identifying number | string | — | `""`; non-empty → `Unsupported` | `irs.f8283.2025` p. 1 |
| `us.f8283.l0.has_noncash_carryover` | Claiming a prior-year noncash carryover requiring attached prior Form 8283 | bool | — | `false`; `true` → `Unsupported` (copy attachment required) | `irs.i8283.2025` p. 12 |
| `us.f8283.a.l1.<r>.donee` | Col (a): Name and address of the donee organization | string | — | Required if `us.f8283.required` | `irs.f8283.2025` p. 1, col. (a); `irs.i8283.2025` p. 6 |
| `us.f8283.a.l1.<r>.is_vehicle` | Col (b): Property is a qualified vehicle | bool | — | `false` | `irs.f8283.2025` p. 1, col. (b); `irs.i8283.2025` p. 6 |
| `us.f8283.a.l1.<r>.vin` | Col (b): 17-character Vehicle Identification Number | string | 17 chars | Required if `is_vehicle = true` and no Form 1098-C (left-pad `< 17` chars with `'0'`) | `irs.i8283.2025` p. 7 |
| `us.f8283.a.l1.<r>.description` | Col (c): Description and condition (or vehicle year/make/model/mileage; or security issuer/shares/exchange) | string | — | Required if `us.f8283.required` | `irs.f8283.2025` p. 1, col. (c); `irs.i8283.2025` p. 7 |
| `us.f8283.a.l1.<r>.date_contributed` | Col (d): Date of the contribution | date | `YYYY-MM-DD` | Required; must be in TY2025 | `irs.f8283.2025` p. 1, col. (d); `irs.i8283.2025` p. 7 |
| `us.f8283.a.l1.<r>.date_acquired` | Col (e): Date acquired by donor | string | `YYYY-MM` (mo., yr.) | Waived if item claimed deduction `<= $500` or security held `<= 12` mos | `irs.f8283.2025` p. 1, col. (e); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.acquisition_manner` | Col (f): How acquired by donor | enum | `purchase` / `gift` / `inheritance` / `exchange` / `various` | Waived if item claimed deduction `<= $500` | `irs.f8283.2025` p. 1, col. (f); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.basis` | Col (g): Donor's cost or adjusted basis | money | dollars | `>= 0`; waived if claimed deduction `<= $500` or publicly traded stock held `> 12` mos without 50% election | `irs.f8283.2025` p. 1, col. (g); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.fmv` | Col (h): Fair market value (or reduced deduction amount before AGI limits) | money | dollars | `>= 0` | `irs.f8283.2025` p. 1, col. (h); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.fmv_method` | Col (i): Method used to determine FMV | enum | `appraisal` / `thrift_shop_value` / `comparable_sales` / `catalog` / `public_exchange_quote` | Required if `us.f8283.required` | `irs.f8283.2025` p. 1, col. (i); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.category` | Schedule A percentage-limit category of this noncash gift | enum | `ordinary_first` / `capital_gain_first` / `capital_gain_other` | Feeds Worksheet 2 and `us.scha.l12`; `ordinary_other` noncash is `Unsupported` | `irs.p526.2025` pp. 24–25 |
| `us.f8283.a.l1.<r>.is_publicly_traded_security` | Publicly traded security per `i8283 p. 3` | bool | — | `false`; determines Col (e)/(g) & `> $5,000` Section A exception | `irs.i8283.2025` pp. 3, 8 |
| `us.f8283.a.l1.<r>.is_clothing_or_household` | Item is clothing or a household item under § 170(f)(16) | bool | — | `false` | `irs.i8283.2025` p. 6; `irs.p526.2025` p. 11 |
| `us.f8283.a.l1.<r>.is_good_used_condition` | Clothing/household item is in good used condition or better | bool | — | `true` (default when `is_clothing_or_household = true`; `false` triggers § 170(f)(16) disallowance / `> $500` appraisal boundary) | `irs.i8283.2025` pp. 6, 8–9; `irs.p526.2025` pp. 11, 33 |
| `us.f8283.a.l1.<r>.similar_group_id` | Optional identifier linking items in a group of similar items | string | — | `""`; items sharing non-empty `similar_group_id` are aggregated for `$500` and `$5,000` tests even across different donees | `irs.i8283.2025` p. 2 |
| `us.f8283.a.l1.<r>.acknowledgment` | Contemporaneous written acknowledgment (CWA) obtained by filing deadline (required if gift `>= $250`; synchronizes with `us.scha.charity.<cat>.<idx>.has_acknowledgment`) | bool | — | `false` when `fmv >= 250` → disallowed / `Error` per [`scha.md`](scha.md) | `irs.i1040sca.2025` pp. 9–11; `irs.p526.2025` p. 30 |

*Reconciliation to [`DONATION-PARITY-READINESS.md`](../../../DONATION-PARITY-READINESS.md), [`scha.md`](scha.md), & `crates/t4a-fed-2025/src/rules/scha.rs`:* When Form 8283 Section A rows `us.f8283.a.l1.<r>.*` are supplied, they correspond 1-to-1 with current-year noncash gift inputs (`us.scha.charity.<cat>.<idx>.*`) and supply the substantive Section A columns `(a)`–`(i)`. Specifically, `us.f8283.a.l1.<r>.acknowledgment` maps to `us.scha.charity.<cat>.<idx>.has_acknowledgment` in `scha.rs` (with `is_eligible = true` and `benefits = $0` when net claimed `fmv` is already reduced for any quid-pro-quo benefit). If aggregate noncash totals are supplied only on `us.scha.charity.<cat>.*` without Section A row details when `us.f8283.required = true`, the engine emits `Unsupported` until `us.f8283.a.l1.*` rows are populated.

### Schedule A Line 13 FIFO Carryover Inputs

For each carryover entry `i` (`0, 1, 2, ...`, unordered input rows aggregated by `(category, year)`):

| Input Line ID | Description | Type | Unit / Format | Default / Constraint | Source |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `us.scha.charity.carryover.<i>.year` | Origin tax year of the carried-over contribution | integer | `YYYY` | Valid TY2025 carryover window: `2020..=2024`; `< 2020` → expired (`0` deductible + diagnostic); `>= 2025` → invalid/`Unsupported` | `irs.p526.2025` p. 29; `irs.i1040sca.2025` p. 11 |
| `us.scha.charity.carryover.<i>.category` | Charitable limit category retained from origin year | enum | `cash_first` / `ordinary_first` / `ordinary_other` / `capital_gain_first` / `capital_gain_other` | Non-cash categories with `has_noncash_carryover` require Form 8283 copy check (`i8283 p. 12`) | `irs.p526.2025` pp. 28–29; `irs.i1040sca.2025` p. 11 |
| `us.scha.charity.carryover.<i>.amount` | Unabsorbed carryover entering TY2025 from prior return | money | dollars | `>= 0` | `irs.p526.2025` pp. 28–29 |
| `us.scha.charity.has_complex_carryover` | Complex carryover rule applies (marital/filing-status switch MFS↔MFJ, NOL, prior standard deduction year, surviving spouse) | bool | — | `false`; `true` → `Unsupported` | `irs.p526.2025` p. 29 |
| `us.scha.charity.elects_50pct_basis` | Taxpayer elects 50% cost-basis limit for 30% capital gain property | bool | — | `false`; `true` with existing `capital_gain_first` carryover → `Unsupported` (refigured carryover rule) | `irs.p526.2025` pp. 25, 29 |

**Workspace parameters (`crates/t4a-fed-2025/itemized-params.toml` `[charity]`):**
- `us.param.charity.cash_rate = 60%` (`irs.p526.2025` p. 23)
- `us.param.charity.ordinary_rate = 50%` (`irs.p526.2025` p. 24)
- `us.param.charity.other_rate = 30%` (`irs.p526.2025` pp. 24–25)
- `us.param.charity.capital_gain_other_rate = 20%` (`irs.p526.2025` p. 25)
- `us.param.charity.acknowledgment = $250` (`irs.p526.2025` p. 30; `irs.i1040sca.2025` pp. 9–11)
- `us.param.charity.form8283 = $500` (`irs.f8283.2025` p. 1; `irs.i8283.2025` p. 1; `irs.i1040sca.2025` p. 10)
- `us.param.charity.appraisal = $5,000` (`irs.f8283.2025` p. 1; `irs.i8283.2025` pp. 2–3)
- `us.param.charity.carryover_years = 5` (`irs.p526.2025` p. 29; `irs.i1040sca.2025` p. 11)

---

## Lines

### Part A — Form 8283 Section A (`us.f8283.*`)

| Line ID | Description | Formula | Unit | Source |
| :--- | :--- | :--- | :--- | :--- |
| `us.f8283.noncash_before_limits` | Total TY2025 noncash deduction before AGI percentage limits | `us.scha.ws.charity.l6 + us.scha.ws.charity.l8 + us.scha.ws.charity.l9` (equals sum of valid noncash gift claims `us.f8283.a.l1.<r>.fmv`) | dollars | `irs.i1040sca.2025` p. 10; `irs.f8283.2025` p. 1 Note |
| `us.f8283.required` | Form 8283 attachment required | `true` iff `us.f8283.noncash_before_limits > us.param.charity.form8283` (`$500`), or `us.f8283.l0.has_noncash_carryover = true`. When current noncash gifts are not AGI-limited, `us.f8283.noncash_before_limits == us.scha.l12`, so `us.scha.l12 > $500` also triggers Form 8283; when AGI limits reduce `us.scha.l12` to `<= $500`, pre-limit total `> $500` still requires Form 8283. | bool | `irs.i1040sca.2025` p. 10; `irs.i8283.2025` pp. 1, 12; `irs.f8283.2025` p. 1 |
| `us.f8283.a.row_count` | Count of Section A Line 1 items/groups reported (`0..=5`) | Count of active rows `r` (`0..5`, i.e., `0..=4`) when `us.f8283.required = true`; `> 5` → `Unsupported` | count | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 2 |
| `us.f8283.a.has_overflow_statement` | Continuation statement needed beyond printed Page 1 rows `A..D` | `us.f8283.a.row_count == 5` (row `r = 4` overflows Page 1 printed rows `0..=3` / `A..D`) | bool | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 2 |
| `us.f8283.a.l1.<r>.donee` | Section A Line 1, Row `r` (`A..D` for `0..=3`, statement for `4`), Col (a) | Passthrough `us.f8283.a.l1.<r>.donee` when `us.f8283.required` | string | `irs.f8283.2025` p. 1, line 1(a) |
| `us.f8283.a.l1.<r>.is_vehicle` | Section A Line 1, Row `r`, Col (b) vehicle checkbox | Passthrough `is_vehicle` (any `true` with `fmv > $500` → `Unsupported` Form 1098-C boundary) | bool | `irs.f8283.2025` p. 1, line 1(b); `irs.i8283.2025` pp. 6–7 |
| `us.f8283.a.l1.<r>.vin` | Section A Line 1, Row `r`, Col (b) VIN | Passthrough `vin` (left-padded with leading `'0'` to 17 chars if `< 17` and `is_vehicle = true`) | string | `irs.i8283.2025` p. 7 |
| `us.f8283.a.l1.<r>.description` | Section A Line 1, Row `r`, Col (c) description & condition | Passthrough `description` | string | `irs.f8283.2025` p. 1, line 1(c); `irs.i8283.2025` p. 7 |
| `us.f8283.a.l1.<r>.date_contributed` | Section A Line 1, Row `r`, Col (d) date of contribution | Passthrough `date_contributed` | date | `irs.f8283.2025` p. 1, line 1(d); `irs.i8283.2025` p. 7 |
| `us.f8283.a.l1.<r>.date_acquired` | Section A Line 1, Row `r`, Col (e) date acquired | Waived (blank) if `fmv <= $500` (after similar-item grouping) or security held `<= 12` mos; else passthrough `date_acquired` | string | `irs.f8283.2025` p. 1, Note & line 1(e); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.acquisition_manner` | Section A Line 1, Row `r`, Col (f) how acquired | Waived (blank) if `fmv <= $500` (after similar-item grouping); else passthrough `acquisition_manner` | string | `irs.f8283.2025` p. 1, Note & line 1(f); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.basis` | Section A Line 1, Row `r`, Col (g) donor cost/adjusted basis | Waived (blank/`none`) if `fmv <= $500` (after similar-item grouping) OR `is_publicly_traded_security` held `> 12` mos (without 50% election); else passthrough `basis` | dollars | `irs.f8283.2025` p. 1, Note & line 1(g); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.fmv` | Section A Line 1, Row `r`, Col (h) FMV / reduced deduction | Passthrough `fmv` (already reduced if ordinary/ST gain/unrelated-use/50% election reduction applies) | dollars | `irs.f8283.2025` p. 1, line 1(h); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1.<r>.fmv_method` | Section A Line 1, Row `r`, Col (i) FMV method | Passthrough `fmv_method` | string | `irs.f8283.2025` p. 1, line 1(i); `irs.i8283.2025` p. 8 |
| `us.f8283.a.l1_total_claimed` | Sum of Section A Line 1 Col (h) claimed amounts | `sum_{r in 0..row_count} us.f8283.a.l1.<r>.fmv` | dollars | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 8 |

---

### Part B — Schedule A Line 13 FIFO Carryover Ledger (`us.scha.ws.charity_carryover.*`)

Let the five supported categories in Pub 526 Worksheet 2 deduction order be:
`cat in [cash_first, ordinary_first, ordinary_other, capital_gain_first, capital_gain_other]`.
For each `(cat, y)` with `y in 2020..=2024`:

| Line ID | Description | Formula | Unit | Source |
| :--- | :--- | :--- | :--- | :--- |
| `us.scha.ws.charity_carryover.<cat>.<y>.opening` | Opening TY2025 carryover for `(cat, y)` | Sum of `us.scha.charity.carryover.<i>.amount` where `category == cat` and `year == y` | dollars | `irs.p526.2025` pp. 28–29 |
| `us.scha.ws.charity_carryover.<cat>.avail_cap` | Category-specific AGI ceiling remaining after current-year 2025 contributions of `<cat>` and all prior categories | See **Ordering & Category Ceiling Algorithm** below | dollars | `irs.p526.2025` pp. 25, 28–29 |
| `us.scha.ws.charity_carryover.<cat>.<y>.absorbed` | FIFO absorbed amount from `(cat, y)` in TY2025 | Sequential for `y = 2020, 2021, 2022, 2023, 2024`: `min(opening(cat, y), avail_cap - sum_{p < y} absorbed(cat, p))` | dollars | `irs.p526.2025` p. 29 ("use the carryover from the earlier year first") |
| `us.scha.ws.charity_carryover.<cat>.<y>.remaining` | Remaining unabsorbed `(cat, y)` balance after TY2025 | `opening(cat, y) - absorbed(cat, y)` | dollars | `irs.p526.2025` pp. 28–29 |
| `us.scha.ws.charity_carryover.<cat>.2020.expired` | Expired `2020` balance for `<cat>` after 5-year window ends in TY2025 | `remaining(cat, 2020)` (permanently expires; `$0` carried to TY2026) | dollars | `irs.p526.2025` p. 29; `irs.i1040sca.2025` p. 11 |
| `us.scha.ws.charity_carryover.<cat>.carryforward_2026.<y>` | TY2026 carryforward from origin year `y in 2021..=2024` for `<cat>` | `remaining(cat, y)` | dollars | `irs.p526.2025` pp. 28–29 |
| `us.scha.ws.charity_carryover.<cat>.carryforward_2026.2025` | TY2026 carryforward from unabsorbed TY2025 contributions of `<cat>` | `max(0, current_2025(<cat>) - current_2025_deducted(<cat>))` | dollars | `irs.p526.2025` pp. 25, 27–28 (Worksheet 2 carryover col.) |
| `us.scha.ws.charity_carryover.<y>.opening` | Aggregate opening TY2025 carryover from source year `y in 2020..=2024` | `sum_{cat} opening(cat, y)` | dollars | `irs.p526.2025` p. 29 |
| `us.scha.ws.charity_carryover.<y>.absorbed` | Aggregate FIFO carryover absorbed in TY2025 from source year `y in 2020..=2024` | `sum_{cat} absorbed(cat, y)` | dollars | `irs.p526.2025` p. 29 |
| `us.scha.ws.charity_carryover.2020.expired` | Total `2020` carryover permanently expiring after TY2025 | `opening(2020) - absorbed(2020)` | dollars | `irs.p526.2025` p. 29; `irs.i1040sca.2025` p. 11 |
| `us.scha.ws.charity_carryover.carryforward_2026.<y>` | Total TY2026 carryforward from source year `y in 2021..=2025` | `sum_{cat} carryforward_2026.<cat>.<y>` | dollars | `irs.p526.2025` pp. 28–29 |
| `us.scha.ws.charity_carryover.carryforward_2026.total` | Grand total TY2026 charitable carryforward ledger balance | `sum_{y in 2021..=2025} carryforward_2026.<y>` | dollars | `irs.p526.2025` pp. 25, 28–29 |
| `us.scha.l11` | Schedule A Line 11 (TY2025 deductible cash gifts) | `current_2025_deducted(cash_first) + current_2025_deducted(ordinary_other_cash)` | dollars | `irs.i1040sca.2025` p. 10; `irs.p526.2025` p. 28, line 52 |
| `us.scha.l12` | Schedule A Line 12 (TY2025 deductible noncash gifts) | `current_2025_deducted(ordinary_first) + current_2025_deducted(capital_gain_first) + current_2025_deducted(capital_gain_other)` | dollars | `irs.i1040sca.2025` pp. 10–11; `irs.p526.2025` p. 28, line 52 |
| `us.scha.l13` | Schedule A Line 13 (Prior-year carryover deducted in TY2025) | `sum_{y in 2020..=2024} us.scha.ws.charity_carryover.<y>.absorbed` | dollars | `irs.i1040sca.2025` p. 11; `irs.p526.2025` p. 29 |
| `us.scha.l14` | Total charitable contribution deduction | `us.scha.l11 + us.scha.l12 + us.scha.l13` | dollars | `irs.i1040sca.2025` pp. 10–11 |

---

## Ordering & Category Ceiling Algorithm (Pub 526 Worksheet 2 + FIFO)

Per `irs.p526.2025` pp. 25–29 ("How To Figure Your Deduction When Limits Apply", Worksheet 2, and "Carryovers"), deductions and carryovers use the following exact precedence using `agi = us.f1040.l11b` (floored at `0`, rounded per `Money::round_dollars`):

Let `cap60 = 0.60 * agi`, `cap50 = 0.50 * agi`, `cap30 = 0.30 * agi`, `cap20 = 0.20 * agi`.
Within **each** category `cat`:
1. Compute total allowed ceiling `limit(cat)`.
2. Deduct **current-year TY2025 contributions** first: `current_deducted(cat) = min(current_2025(cat), limit(cat))`. Any excess `current_2025(cat) - current_deducted(cat)` enters `carryforward_2026.<cat>.2025`.
3. Set `avail_cap(cat) = max(0, limit(cat) - current_deducted(cat))`.
4. Absorb prior-year carryovers in `cat` in strict oldest-year-first (FIFO) order `y = 2020, 2021, 2022, 2023, 2024`.

Category ceilings `limit(cat)` in strict Pub 526 Worksheet 2 order:

1. **`cash_first` (`60%` AGI — Worksheet 2 lines 12–14):**
   - `limit(cash_first) = cap60`.
   - Deduct current-year `cash_first`, then FIFO absorb `cash_first` carryovers `2020..=2024` (note `irs.i1040sca.2025` p. 11: `2021` cash carryovers remain subject to the `60%` AGI limit in 2025).
   - Let `d_cash60 = current_deducted(cash_first) + absorbed(cash_first)`.
2. **`ordinary_first` (`50%` AGI — Worksheet 2 lines 15–18):**
   - `limit(ordinary_first) = max(0, cap50 - d_cash60)`.
   - Deduct current-year `ordinary_first`, then FIFO absorb `ordinary_first` carryovers `2020..=2024`.
   - Let `d_ord50 = current_deducted(ordinary_first) + absorbed(ordinary_first)`.
3. **`ordinary_other` (`30%` AGI — Worksheet 2 lines 19–25, pp. 27–28 + `p526 pp. 28–29` Note & Example 2):**
   - Total 50%-limit org claims (current + carryovers) across 50%-limit org categories =
     `all_50pct_orgs = (current_2025(cash_first) + sum_y opening(cash_first, y)) + (current_2025(ordinary_first) + sum_y opening(ordinary_first, y)) + (current_2025(capital_gain_first) + sum_y opening(capital_gain_first, y))` (`irs.p526.2025` p. 27 Worksheet 2 line 20 & pp. 28–29 Note/Example 2: carryovers to 50%-limit orgs count before current-year non-50%-limit `30%` gifts).
   - `limit(ordinary_other) = min(cap30, max(0, cap50 - all_50pct_orgs))`.
   - Deduct current-year `ordinary_other`, then FIFO absorb `ordinary_other` carryovers `2020..=2024`.
   - Let `d_other30 = current_deducted(ordinary_other) + absorbed(ordinary_other)`.
4. **`capital_gain_first` (`30%` AGI — Worksheet 2 lines 26–31):**
   - `limit(capital_gain_first) = min(cap30, max(0, cap50 - (d_cash60 + d_ord50 + d_other30)))`.
   - Deduct current-year `capital_gain_first`, then FIFO absorb `capital_gain_first` carryovers `2020..=2024`.
   - Let `d_cg30 = current_deducted(capital_gain_first) + absorbed(capital_gain_first)`.
5. **`capital_gain_other` (`20%` AGI — Worksheet 2 lines 32–41):**
   - `limit(capital_gain_other) = min(cap20, max(0, cap30 - d_cg30), max(0, cap30 - d_other30), max(0, cap50 - (d_cash60 + d_ord50 + d_other30 + d_cg30)))`.
   - Deduct current-year `capital_gain_other`, then FIFO absorb `capital_gain_other` carryovers `2020..=2024`.

*(Note on `cash_first + ordinary_other` current cash split to `us.scha.l11`: per `irs.p526.2025` p. 28 Worksheet 2 line 52 and existing `scha.rs`, current-year deductible `cash_first` + `ordinary_other` cash flows to `us.scha.l11`, current-year deductible noncash `ordinary_first` + `capital_gain_first` + `capital_gain_other` flows to `us.scha.l12`, and all absorbed prior-year carryovers flow to `us.scha.l13`.)*

---

## Conditions and Edge Cases

### Form 8283 Section A Conditions & Unsupported Boundaries

| Condition | Outcome | Source Citation |
| :--- | :--- | :--- |
| **Noncash before AGI limits `<= $500`** (and no noncash carryover) | Form 8283 not required (`us.f8283.required = false`). `scha.l12` still deducted subject to CWA (`>= $250`) and condition rules. | `irs.i1040sca.2025` p. 10; `irs.i8283.2025` p. 1 |
| **Pre-limit noncash `> $500` even if `scha.l12 <= $500`** | `us.f8283.required = true` (tested BEFORE AGI percentage limits that defer deduction to carryover). | `irs.i1040sca.2025` p. 10; `irs.f8283.2025` p. 1 Note |
| **Item (after similar-item grouping) `<= $500`** | Form 8283 Columns `(e)` date acquired, `(f)` how acquired, and `(g)` cost/basis are waived (optional/blank). | `irs.f8283.2025` p. 1 Note; `irs.i8283.2025` p. 8 |
| **Publicly traded securities held `> 12` months** (without 50% election) | Section A applies **even if claimed deduction `> $5,000`** (`is_publicly_traded_security = true`); Column `(g)` donor basis is **omitted/waived**. If held `<= 12` months, Column `(e)` is blank unless held `> 12` mos, and deduction is limited to basis (`Col (h) <= Col (g)`). | `irs.i8283.2025` pp. 3, 8 |
| **Reduced-FMV property** (ordinary income property, ST capital gain, unrelated-use tangible personal property, 50% election) | Enter the **reduced** contribution deduction in Column `(h)` (`<= basis` where required) and note that Form 8283 requires an attached reduction statement (`i8283 p. 8`). | `irs.i8283.2025` p. 8 |
| **Section B / Over `$5,000` Appraisal Boundary** (`fmv > $5,000` for any item or sum of same `similar_group_id` across all donees, when `is_publicly_traded_security = false`) | **`Unsupported` diagnostic** (`Section B + qualified appraisal required`). Cannot be reported on Section A alone; requires Section B Parts I–V, qualified appraiser declaration, and donee acknowledgment. | `irs.f8283.2025` pp. 1–2; `irs.i8283.2025` pp. 2–3, 8–11; `irs.p526.2025` pp. 32–34 |
| **Vehicle Over `$500` Boundary** (`is_vehicle = true` and `fmv > $500`) | **`Unsupported` diagnostic** (`Form 1098-C required`). Qualified vehicle (motor vehicle for public roads, boat, airplane) over `$500` requires Form 1098-C (or § 170(f)(12) CWA) and gross-proceeds / Exception 1 / Exception 2 determination. Vehicles `<= $500` stay in Section A with `is_vehicle = true`, 17-char VIN, and year/make/model/condition/mileage in Col `(c)`. | `irs.i8283.2025` pp. 6–7; `irs.p526.2025` pp. 11–12, 33 |
| **Clothing & Household Items Not in Good Used Condition** (`is_clothing_or_household = true` and `is_good_used_condition = false`) | If claimed `<= $500`: **Disallowed (`$0` deduction; blocking `Error` if non-zero claim submitted)** per IRC § 170(f)(16). If single item claimed `> $500`: **`Unsupported` diagnostic** (requires qualified appraisal + Section B exception per `i8283 p. 8`). | `irs.i8283.2025` pp. 6, 8–9; `irs.p526.2025` pp. 11, 33; `irs.i1040sca.2025` p. 11 |
| **Gift `>= $250` without CWA** (`acknowledgment = false`) | Disallowed (`$0` deduction / blocking `Error`); note Form 8283 itself does not substitute for a contemporaneous written acknowledgment. | `irs.i1040sca.2025` pp. 9–11; `irs.p526.2025` p. 30 |
| **Pass-through K-1 / Conservation / Partial interest / IP / Bargain sale / `row_count > 5`** | **`Unsupported` diagnostic** (out of TY2025 Section A engine scope). | `irs.f8283.2025` pp. 1–2; `irs.i8283.2025` pp. 1–4, 9–10 |

### Schedule A Line 13 Carryover Ledger Conditions

| Condition | Outcome | Source Citation |
| :--- | :--- | :--- |
| **`2020` unabsorbed carryover remaining after TY2025** | Reported on `us.scha.ws.charity_carryover.2020.expired`; permanently expires (`$0` in `carryforward_2026`). | `irs.p526.2025` p. 29; `irs.i1040sca.2025` p. 11 |
| **Carryover entry with `year < 2020`** | Already expired prior to TY2025 (`$0` deductible in TY2025; emit `Error` or warning diagnostic if entered). | `irs.p526.2025` p. 29 |
| **Carryover entry with `year >= 2025`** | Invalid origin year for a prior-year carryover → **`Unsupported` / `Error`**. | `irs.i1040sca.2025` p. 11 |
| **`2021` cash carryover in `cash_first`** | Explicitly subject to the `60%` of AGI limit when deducted in TY2025. | `irs.i1040sca.2025` p. 11 |
| **Multiple carryover rows with same `(category, year)`** | Summed into a single `opening(category, year)` bucket before FIFO absorption. | `irs.p526.2025` pp. 28–29 |
| **Prior-year noncash carryover claimed** (`us.f8283.l0.has_noncash_carryover = true` or noncash carryover `opening > 0`) | Requires attaching a copy of the prior year's Form 8283 for each carried-over noncash gift → emit **`Unsupported` attachment boundary** unless waived/deferred by caller. | `irs.i8283.2025` p. 12 |
| **Complex carryover (`has_complex_carryover = true`) or 50% election with existing `capital_gain_first` carryover** | **`Unsupported` diagnostic** (`p526 p. 29` special marital/NOL/standard-deduction/refigured carryover rules). | `irs.p526.2025` p. 29 |
| **California conformity boundary** | Per [`DONATION-PARITY-READINESS.md`](../../../DONATION-PARITY-READINESS.md), California `ca.schca.s2.l14` maintains separate 50% AGI noncash rules and Form 8283 conformity checks; nonzero federal noncash/carryover retains California `Unsupported` boundary until CA charity spec lands. | [`DONATION-PARITY-READINESS.md`](../../../DONATION-PARITY-READINESS.md) |

---

## Worked Examples

1. **Pub 526 Carryover Example 1 (`irs.p526.2025` pp. 28–29):**
   - Inputs: `agi = $20,000`, current 2025 `cash_first = $9,500`, `2024` `cash_first` carryover = `$1,000`.
   - Calculation: `60% * $20,000 = $12,000`. Deduct current 2025 `$9,500` first (`l11 = $9,500`), leaving `$2,500` capacity; absorb `$1,000` of `2024` carryover (`absorbed.cash_first.2024 = $1,000`, `l13 = $1,000`). Total `l14 = $10,500`; `carryforward_2026.total = $0`.

2. **Pub 526 Carryover Example 2 (`irs.p526.2025` pp. 28–29):**
   - Inputs: `agi = $24,000`, current 2025 `cash_first = $6,000`, current 2025 `ordinary_other = $3,000`, `2024` `capital_gain_first` carryover = `$5,000`.
   - Calculation:
     - `cash_first`: `60% * $24,000 = $14,400` → current `$6,000` allowed (`l11 = $6,000`).
     - `ordinary_other` (`30%` non-50% org): `all_50pct_orgs = $6,000 (cash_first) + $5,000 (capital_gain_first carryover) = $11,000`. `limit = min(30% * $24,000 = $7,200, 50% * $24,000 - $11,000 = $1,000) = $1,000`. So `$1,000` deducted now on `l11` (`$6,000 + $1,000 = $7,000`) and `carryforward_2026.ordinary_other.2025 = $2,000`.
     - `capital_gain_first`: `limit = min($7,200, $12,000 - $6,000 - $1,000 = $5,000) = $5,000`. Absorbs full `$5,000` carryover on `l13` (`absorbed.capital_gain_first.2024 = $5,000`).
     - Total `l14 = $12,000` (`l11 = $7,000`, `l12 = $0`, `l13 = $5,000`); `carryforward_2026.2025 = $2,000`.

3. **Vehicle `<= $500` vs `> $500` (`irs.i8283.2025` pp. 6–7):**
   - A taxpayer donates a 2010 sedan claimed at `$450` (not `> $500`, total return noncash `> $500` from another gift): stays in Section A with `is_vehicle = true`, 17-char `vin` in Col `(b)`, year/make/model/condition/mileage in Col `(c)`, and Columns `(e)`–`(g)` waived because claimed amount is `<= $500`.
   - Had the vehicle been claimed at `$2,800` (`> $500`), Form 1098-C verification applies → `Unsupported`.

*(For end-to-end TY2025 scenarios `CC1`–`CC4` with full Form 1040, Schedule A, Form 8283 Section A rows, and 2026 FIFO ledger verification, see [`F8283-CHARITY-SCENARIOS-2025.md`](../../../F8283-CHARITY-SCENARIOS-2025.md).)*

---

## Changes from Prior Year

- **TY2024 → TY2025 carryover window shift:** The 5-year carryover window shifts forward to source years **`2020..=2024`**. Unabsorbed **`2020`** carryovers expire permanently after TY2025 (`irs.p526.2025` p. 29; `irs.i1040sca.2025` p. 11).
- **2021 cash carryover `60%` rule retained:** `irs.i1040sca.2025` p. 11 explicitly specifies that carryover amounts from contributions made in **2021** remain subject to the `60%` AGI limitation when deducted in 2025.
- **Form 8283 (Rev. December 2025):** Page 1 header retains the family pass-through checkbox (`us.f8283.l0.family_passthrough`) and entity name/identifying number lines (`irs.f8283.2025` p. 1).

---

## Open Questions

1. **Relationship to existing `scha.rs` Phase 1 implementation:** Current `crates/t4a-fed-2025/src/rules/scha.rs` computes only aggregate `cash_first` carryovers (`2020..=2024` summed into one bucket), rejects non-`cash_first` carryovers as `Unsupported`, and emits `Unsupported` on `us.scha.l12` whenever `before_income_limits > $500`. Wave 3 implementation should reconcile `scha.rs` with this spec by: (a) routing Form 8283 Section A rows `us.f8283.a.l1.<r>.*` when pre-limit noncash is `> $500` and all Section A checks pass (replacing the blanket `$500` `Unsupported` stop), (b) populating `forms/2025/f8283.fields.toml` for Section A Page 1 rows `A..D` (`0..=3`), and (c) implementing per-category FIFO absorption and the `us.scha.ws.charity_carryover.*` ledger.
2. **`ordinary_other` noncash gifts:** Existing `scha.rs` treats noncash gifts to 30%-limit (non-50%-limit) organizations as `Unsupported` (noting `irs.p526.2025` pp. 24–25 capital-gain property vs ordinary-income "for the use of" nuances). Keep `ordinary_other` noncash `Unsupported` unless a future wave adds explicit "for the use of" / second-category noncash ordinary-income validation; `ordinary_other` **cash** gifts and `ordinary_other` carryovers are supported in Worksheet 2 Step 3 above.
3. **Prior-year Form 8283 PDF copy attachment (`i8283 p. 12`):** Decide in Wave 3 whether an explicit boolean attestation `us.f8283.l0.prior_8283_copies_attached` unblocks noncash carryover absorption (`cash_first` vs `capital_gain_first` / `ordinary_first` carryovers) during PDF export/assembly, or keeps noncash carryovers blocked as `Unsupported` until document-bundling lands.

---

## Wave 2 Verification Log (`t1338.6-wave2-f8283`)

- **Verifier:** `t1338.6-wave2-f8283` (Independent Second-Agent Verification per `docs/PLAN.md` §4.3)
- **Date:** `2026-11-15`
- **Primary Sources & Code Checked:**
  - `research/cache/irs.f8283.2025.pdf` (2025 Form 8283, Rev. December 2025, 2 pp.)
  - `research/cache/irs.i8283.2025.pdf` (2025 Instructions for Form 8283, Rev. December 2025, 12 pp.)
  - `research/cache/irs.p526.2025.pdf` (2025 Publication 526, Charitable Contributions, 40 pp.)
  - `research/cache/irs.i1040sca.2025.pdf` (2025 Instructions for Schedule A, 18 pp.)
  - `crates/t4a-fed-2025/src/rules/scha.rs`, `crates/t4a-fed-2025/itemized-params.toml`, `crates/t4a-fed-2025/params.toml`
- **Verification Findings:**
  1. **Form 8283 Section A Layout & Line IDs (`us.f8283.*`):** Confirmed against `irs.f8283.2025.pdf` p. 1 and `irs.i8283.2025.pdf` pp. 1–2, 6–8. Section A on Form 8283 Page 1 has Line 1 with four printed rows `A`–`D` (mapped to `us.f8283.a.l1.<r>.*` for `r in 0..=3`, with `r = 4` as the 5th-row continuation statement per `i8283 p. 2`). Confirmed that `Part I` sits under Section B on Page 1.
  2. **Filing Trigger & Waivers:** Confirmed `us.f8283.required` triggers when total noncash deduction **before** AGI percentage limits exceeds `$500` (`irs.i1040sca.2025` p. 10; `irs.f8283.2025` p. 1 Note) or when a prior-year noncash carryover is claimed (`irs.i8283.2025` p. 12). Confirmed item-level `<= $500` waiver for Columns `(e)`, `(f)`, and `(g)` (`irs.f8283.2025` p. 1 Note; `irs.i8283.2025` p. 8) and publicly traded securities held `> 12` months exemption from Section B (`> $5,000` allowed in Section A) and from Column `(g)` basis reporting unless a 50% basis election applies (`irs.i8283.2025` pp. 3, 8).
  3. **`Unsupported` Boundaries:** Confirmed Section B over-`$5,000` item/similar-item-group boundary (`irs.f8283.2025` pp. 1–2; `irs.i8283.2025` pp. 2–3, 8–11), qualified vehicle over-`$500` Form 1098-C boundary (`irs.i8283.2025` pp. 6–7; `irs.p526.2025` pp. 11–12, 33), and clothing/household item not-in-good-used-condition rules (`<= $500` disallowed / `> $500` single-item appraisal `Unsupported` per `irs.i8283.2025` pp. 6, 8–9; `irs.p526.2025` pp. 11, 33; `irs.i1040sca.2025` p. 11).
  4. **AGI Bucket Interaction & FIFO Carryover Ledger (`us.scha.ws.charity_carryover.*`):** Confirmed against `irs.p526.2025` pp. 23–29 (including Worksheet 2 on pp. 27–28 and Carryover Examples 1 & 2 on pp. 28–29) and `irs.i1040sca.2025` p. 11:
     - Category precedence (`60%` `cash_first` → `50%` `ordinary_first` → `30%` `ordinary_other` → `30%` `capital_gain_first` → `20%` `capital_gain_other`).
     - Within each category, current-year 2025 contributions are deducted before prior-year carryovers, and prior-year carryovers are absorbed oldest-year-first (`2020, 2021, 2022, 2023, 2024`).
     - In Step 3 (`ordinary_other`), carryovers to 50%-limit organizations (`cash_first`, `ordinary_first`, `capital_gain_first`) reduce the 50% aggregate cap before current-year non-50%-limit (`ordinary_other`) gifts (`irs.p526.2025` p. 27 line 20 & pp. 28–29 Note/Example 2).
     - `2020` carryovers are in their 5th and final carryover year in TY2025; any unabsorbed `2020` balance expires permanently on `us.scha.ws.charity_carryover.2020.expired` and does not carry forward to `2026`. `2021` cash carryovers remain subject to the `60%` AGI limit in TY2025 (`irs.i1040sca.2025` p. 11).
  5. **Corrections / Refinements Applied During Verification:**
     - Updated Pub 526 Worksheet 2 page citations from `p. 26 line 20` / `p. 28 Note/Example 2` to exact pages in `irs.p526.2025.pdf` (`p. 27 Worksheet 2 line 20`, `pp. 27–28 Worksheet 2`, and `pp. 28–29 Note & Example 2`).
     - Clarified the fact-ID mapping between `us.f8283.a.l1.<r>.acknowledgment` and `us.scha.charity.<cat>.<idx>.has_acknowledgment` (along with `is_eligible` and `benefits`) in `crates/t4a-fed-2025/src/rules/scha.rs`.

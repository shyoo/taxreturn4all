# TY2025 Form 8283 & Schedule A Charity Carryover Scenarios (`CC1`–`CC4`)

**Author:** Agent
**Verifier:** `t1338.6-wave2-f8283` (2026-11-15 — independently recomputed and verified against `irs.f8283.2025`, `irs.i8283.2025`, `irs.p526.2025`, `irs.i1040sca.2025`, `irs.i1040gi.2025`, `params.toml`, `itemized-params.toml`, and `crates/t4a-fed-2025/src/rules/scha.rs`)
**Purpose:** Hand-derived synthetic TY2025 federal test scenarios for Form 8283 Section A (`us.f8283.*`) and the Schedule A Line 13 FIFO Charity Carryover Ledger (`us.scha.ws.charity_carryover.*`), paired with [`research/specs/2025/us/f8283-charity-carryover.md`](specs/2025/us/f8283-charity-carryover.md).

**Sources:** `irs.f8283.2025` (Rev. Dec 2025), `irs.i8283.2025` (Rev. Dec 2025), `irs.p526.2025` (2025), `irs.i1040sca.2025` (2025), `irs.i1040gi.2025` (2025); TY2025 parameters in `crates/t4a-fed-2025/params.toml` and `crates/t4a-fed-2025/itemized-params.toml` (`Single` standard deduction `$15,750`; SALT cap `$40,000` below `$500,000` MAGI; Form 8283 threshold `$500`; appraisal threshold `$5,000`).

> **Note:** All taxpayers, addresses, dates, VINs, and dollar amounts below are purely synthetic test data. In the scenario inputs below, `acknowledgment = true` denotes both `us.scha.charity.<cat>.<idx>.has_acknowledgment = true` (with `is_eligible = true` and `benefits = $0` in `scha.rs`) and `us.f8283.a.l1.<r>.acknowledgment = true` for Form 8283 Section A items.

---

## Scenario Overview

| ID | Summary | Form 8283 | Schedule A Charity (`l11` / `l12` / `l13` / `l14`) | 2026 Carryforward | Expected Outcome |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`CC1`** | Form 8283 Section A: two noncash gifts totaling `$2,400` (`$1,600` furniture + `$800` clothing) | Required (`2` rows: `A`, `B`) | `$1,500` / `$2,400` / `$0` / `$3,900` | `$0` | Valid return; Form 8283 Section A populated; tax `$14,082` |
| **`CC2`** | Multi-year `2020`/`2022`/`2024` FIFO carryover absorption (`$23k` current + `$21k` carryovers, `$60k` AGI); includes `CC2-B` `2020` expiration check | Not required (`$0` noncash) | `$23,000` / `$0` / `$13,000` / `$36,000` | `$8,000` (`2022`: `$3k`, `2024`: `$5k`) | Valid return; FIFO absorbs `2020` first (`$6k`) then `$7k` of `2022`; tax `$2,645` (`CC2-B`: `$2,000` of `2020` expires) |
| **`CC3`** | Combined cash (`$17,000`) + Form 8283 `30%` capital-gain stock (`$4,500` FMV, `$40k` AGI `50%` headroom cap) | Required (`1` row: `A`, Col `(g)` omitted) | `$17,000` / `$3,000` / `$0` / `$20,000` | `$1,500` (`2025` 30% CG) | Valid return; AGI headroom limits `l12` to `$3,000`; `$1,500` carries to 2026; tax `$1,805` |
| **`CC4`** | `Unsupported` boundaries: `CC4-A` `> $5,000` Section B appraisal; `CC4-B` vehicle `> $500` (1098-C); `CC4-C` not-good-used-condition item | Boundary check | Stopped / `Unsupported` (or disallowed for `<= $500` poor condition) | — | Explicit `Unsupported` (or `Error` on `<= $500` poor-condition claim) |

---

## `CC1` — Form 8283 Section A (`$2,400` Noncash Gifts)

### Facts & Synthetic Inputs

- **Taxpayer:** Jordan Lee (synthetic), Filing Status: `Single`, Age 38, no dependents.
- **Income:** Form W-2 wages `us.f1040.l1a = $115,000`; Federal income tax withheld `us.f1040.l25a = $18,000`; AGI `us.f1040.l11b = $115,000`.
- **Other Itemized Deductions:**
  - State & local taxes: state income tax withheld `$7,800` + real estate taxes `$7,200` = `$15,000` (`<= $40,000` TY2025 SALT cap; AGI `< $500,000`).
  - Home mortgage interest (`Form 1098`): `$9,000`.
- **Charitable Contributions (TY2025):**
  - Cash (`cash_first`): `$1,500` (`acknowledgment = true`).
  - Noncash Row `0` (Page 1 Row `A`): Living room furniture set (`ordinary_first`), `is_clothing_or_household = true`, `is_good_used_condition = true`, `acknowledgment = true`, donated `2025-05-14` to `Harbor Community Thrift, 100 Bay St, Tacoma, WA 98402`, acquired `2021-06` via `purchase`, donor basis `$4,200`, FMV `$1,600`, FMV method `thrift_shop_value`.
  - Noncash Row `1` (Page 1 Row `B`): Professional suits and coats (`ordinary_first`), `is_clothing_or_household = true`, `is_good_used_condition = true`, `acknowledgment = true`, donated `2025-09-20` to `Cascade Career Wardrobe, 220 Pine Ave, Tacoma, WA 98403`, acquired `2023-03` via `purchase`, donor basis `$2,500`, FMV `$800`, FMV method `thrift_shop_value`.
  - Prior-year carryovers: none (`$0`).

### Form 8283 Section A Derivation (`irs.f8283.2025` p. 1, `irs.i8283.2025` pp. 6–8)

1. `us.f8283.noncash_before_limits = $1,600 + $800 = $2,400 > $500` (`us.param.charity.form8283`) → **`us.f8283.required = true`**.
2. Neither item exceeds `$5,000`, neither shares a `similar_group_id` summing `> $5,000`, both are in good used condition, neither is a vehicle, and both have CWA `>= $250`. Both exceed `$500` individually, so Columns `(e)`, `(f)`, and `(g)` are **required** (`irs.f8283.2025` p. 1 Note).

| Row (`A..B`) | Col (a) Donee | Col (b) Veh | Col (c) Description | Col (d) Date Contr. | Col (e) Acq. | Col (f) How | Col (g) Basis | Col (h) FMV | Col (i) Method |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`0` (`A`)** | `Harbor Community Thrift, 100 Bay St, Tacoma, WA 98402` | `false` / `""` | `Living room furniture set, good used condition` | `2025-05-14` | `2021-06` | `purchase` | `$4,200` | `$1,600` | `thrift_shop_value` |
| **`1` (`B`)** | `Cascade Career Wardrobe, 220 Pine Ave, Tacoma, WA 98403` | `false` / `""` | `Professional suits and coats, good used condition` | `2025-09-20` | `2023-03` | `purchase` | `$2,500` | `$800` | `thrift_shop_value` |

### Schedule A & Form 1040 Summary

| Line ID | Description | Calculation | Amount | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.scha.l5e` / `l7` | SALT deduction | `$7,800 + $7,200` (`<= $40,000` cap) | `$15,000` | `irs.i1040sca.2025` p. 5 |
| `us.scha.l10` | Total interest paid | Mortgage interest `$9,000` | `$9,000` | `irs.i1040sca.2025` p. 8 |
| `us.scha.l11` | Gifts by cash or check | `min($1,500, 60% * $115,000 = $69,000)` | `$1,500` | `irs.p526.2025` p. 25 |
| `us.scha.l12` | Other than by cash or check | `min($2,400, 50% * $115,000 - $1,500 = $56,000)` | `$2,400` | `irs.p526.2025` p. 25 |
| `us.scha.l13` | Carryover from prior year | No carryovers | `$0` | `irs.i1040sca.2025` p. 11 |
| `us.scha.l14` | Total charitable deduction | `$1,500 + $2,400 + $0` | `$3,900` | `irs.i1040sca.2025` pp. 10–11 |
| `us.scha.l17` | Total itemized deductions | `$15,000 + $9,000 + $3,900` (`> $15,750` std ded) | `$27,900` | `irs.i1040sca.2025` p. 12 |
| `us.f1040.l15` | Taxable income | `$115,000 - $27,900` | `$87,100` | `irs.i1040gi.2025` |
| `us.f1040.l16` | Tax (2025 Tax Table, Single) | Row `87,100`–`87,150`, Single | `$14,082` | `irs.i1040gi.2025` p. 78 |
| `us.f1040.l34` | Overpaid / Refund | `$18,000 - $14,082` | `$3,918` | `irs.i1040gi.2025` |

---

## `CC2` — Multi-Year `2020`/`2022`/`2024` FIFO Carryover & 2026 Ledger

### Facts & Synthetic Inputs

- **Taxpayer:** Morgan Sato (synthetic), Filing Status: `Single`, Age 44, no dependents.
- **Income:** Form W-2 wages `us.f1040.l1a = $60,000`; Federal income tax withheld `us.f1040.l25a = $3,000`; AGI `us.f1040.l11b = $60,000`.
- **Other Itemized Deductions:** `$0` SALT, `$0` interest, `$0` current noncash (`us.f8283.required = false`).
- **Current 2025 Cash Gifts (`cash_first`):** `$23,000` (`acknowledgment = true`).
- **Prior-Year `cash_first` Carryover Entries:**
  - `carryover.0`: `year = 2020`, `category = cash_first`, `amount = $6,000`
  - `carryover.1`: `year = 2022`, `category = cash_first`, `amount = $10,000`
  - `carryover.2`: `year = 2024`, `category = cash_first`, `amount = $5,000`
  - `has_complex_carryover = false`

### FIFO Carryover Ledger & Absorption Derivation (`irs.p526.2025` pp. 28–29)

1. **Overall `60%` AGI limit:** `0.60 * $60,000 = $36,000`.
2. **Current-year 2025 cash deducted first (`us.scha.l11`):** `min($23,000, $36,000) = $23,000`.
3. **Remaining carryover absorption capacity (`avail_cap`):** `$36,000 - $23,000 = $13,000`.
4. **Oldest-year-first (FIFO) absorption across `2020..=2024`:**

| Source Year | Opening Balance | Available Cap Before Year | Absorbed in TY2025 | Remaining After TY2025 | Expired (`2020` Only) | 2026 Carryforward |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`2020`** | `$6,000` | `$13,000` | `$6,000` | `$0` | **`$0`** | `$0` (window ends) |
| **`2021`** | `$0` | `$7,000` | `$0` | `$0` | — | `$0` |
| **`2022`** | `$10,000` | `$7,000` | `$7,000` | `$3,000` | — | **`$3,000`** |
| **`2023`** | `$0` | `$0` | `$0` | `$0` | — | `$0` |
| **`2024`** | `$5,000` | `$0` | `$0` | `$5,000` | — | **`$5,000`** |
| **`2025` (current)** | `$23,000` | — | `$23,000` (on `l11`) | `$0` | — | **`$0`** |
| **Totals** | `$21,000` carryovers | — | **`$13,000`** (`l13`) | `$8,000` | **`$0`** | **`$8,000`** |

### Schedule A & Form 1040 Summary (`CC2`)

| Line ID | Description | Calculation | Amount | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.scha.l11` | Current TY2025 cash gifts | `min($23,000, $36,000)` | `$23,000` | `irs.p526.2025` p. 29 |
| `us.scha.l12` | Current noncash gifts | None (`us.f8283.required = false`) | `$0` | `irs.i1040sca.2025` p. 10 |
| `us.scha.l13` | Carryover from prior year | `$6,000 (2020) + $7,000 (2022)` | `$13,000` | `irs.p526.2025` p. 29 |
| `us.scha.l14` / `l17` | Total itemized deductions | `$23,000 + $13,000` (`> $15,750` std ded) | `$36,000` | `irs.i1040sca.2025` pp. 11–12 |
| `us.scha.ws.charity_carryover.carryforward_2026.total` | Total 2026 carryforward | `$3,000 (2022) + $5,000 (2024)` | `$8,000` | `irs.p526.2025` p. 29 |
| `us.f1040.l15` | Taxable income | `$60,000 - $36,000` | `$24,000` | `irs.i1040gi.2025` |
| `us.f1040.l16` | Tax (2025 Tax Table, Single) | Row `24,000`–`24,050`, Single | `$2,645` | `irs.i1040gi.2025` p. 71 |
| `us.f1040.l34` | Overpaid / Refund | `$3,000 - $2,645` | `$355` | `irs.i1040gi.2025` |

### Sub-Case `CC2-B` — `2020` Unabsorbed Expiration Check

Same facts as `CC2`, except current 2025 `cash_first = $32,000`:
- `us.scha.l11 = $32,000`; remaining `60%` capacity `avail_cap = $36,000 - $32,000 = $4,000`.
- `2020` absorbs `min($6,000, $4,000) = $4,000` (`us.scha.l13 = $4,000`), leaving `$2,000` unabsorbed from `2020`.
- Because `2020` is at the end of its 5-year carryover window (`2021, 2022, 2023, 2024, 2025`), **`us.scha.ws.charity_carryover.2020.expired = $2,000`** expires permanently (`$0` transferred to 2026).
- **`2026` Carryforward Ledger (`CC2-B`):** `2022 = $10,000`, `2024 = $5,000`, `carryforward_2026.total = $15,000`.
- Total itemized deduction stays `$36,000` (`us.f1040.l15 = $24,000`, `us.f1040.l16 = $2,645`).

---

## `CC3` — Combined Cash + Form 8283 `30%` Capital-Gain Property

### Facts & Synthetic Inputs

- **Taxpayer:** Avery Patel (synthetic), Filing Status: `Single`, Age 51, no dependents.
- **Income:** Form W-2 wages `us.f1040.l1a = $40,000`; Federal income tax withheld `us.f1040.l25a = $2,200`; AGI `us.f1040.l11b = $40,000`.
- **Other Itemized Deductions:** SALT `$3,000` (`us.scha.l5e = $3,000`, `<= $40,000` cap).
- **Charitable Contributions (TY2025):**
  - Current 2025 cash (`cash_first`): `$17,000` (`acknowledgment = true`).
  - Current 2025 noncash Row `0` (Form 8283 Section A Row `A`, `capital_gain_first`): `15` shares of publicly traded stock (`Northwind Utilities Corp., NYSE:NWU`), `is_publicly_traded_security = true`, donated `2025-08-12` to `Puget Sound Science Museum, 500 Cedar St, Seattle, WA 98109`, acquired `2019-04` (`> 12` months) via `purchase`, donor basis `$1,500`, FMV `$4,500`, FMV method `public_exchange_quote`, `acknowledgment = true`, `elects_50pct_basis = false`.
  - Prior-year carryovers: none (`$0`).

### Combined AGI Limit & Form 8283 Derivation (`irs.p526.2025` p. 25, `irs.i8283.2025` pp. 3, 8)

1. **`cash_first` (`60%` AGI):** `limit = 0.60 * $40,000 = $24,000`. Cash gift `$17,000 <= $24,000` → **`us.scha.l11 = $17,000`**.
2. **`capital_gain_first` (`30%` AGI & `50%` combined headroom):**
   - Pre-limit noncash deduction = `$4,500` (`> $500` → **`us.f8283.required = true`**; `<= $5,000` and publicly traded security → **Section A**).
   - `limit(capital_gain_first) = min(30% * $40,000 = $12,000, max(0, 50% * $40,000 - $17,000) = $20,000 - $17,000 = $3,000) = $3,000` (`irs.p526.2025` p. 25, Step 4).
   - Deductible in TY2025: **`us.scha.l12 = $3,000`**.
   - **Carryforward to 2026 (`2025` origin year, `capital_gain_first`):** `$4,500 - $3,000 = $1,500` (`us.scha.ws.charity_carryover.capital_gain_first.carryforward_2026.2025 = $1,500`).
3. **Form 8283 Section A Column (g) & (h) Note:** Because `Northwind Utilities Corp.` is publicly traded stock held `> 12` months and `elects_50pct_basis = false`, Column `(g)` donor basis (`$1,500`) is **omitted/waived** on Form 8283 (`irs.i8283.2025` p. 8), while Column `(h)` still reports the full **`$4,500`** before AGI percentage limits (`irs.f8283.2025` p. 1 Note; `irs.i1040sca.2025` p. 10).

### Schedule A & Form 1040 Summary (`CC3`)

| Line ID | Description | Calculation | Amount | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.scha.l5e` / `l7` | SALT deduction | `$3,000` (`<= $40,000` cap) | `$3,000` | `irs.i1040sca.2025` p. 5 |
| `us.scha.l11` | Gifts by cash or check | `$17,000` | `$17,000` | `irs.p526.2025` p. 25 |
| `us.scha.l12` | Other than by cash or check | `min($4,500, $12,000, $20,000 - $17,000)` | `$3,000` | `irs.p526.2025` p. 25 |
| `us.scha.l14` | Total charitable deduction | `$17,000 + $3,000` | `$20,000` | `irs.i1040sca.2025` pp. 10–11 |
| `us.scha.ws.charity_carryover.carryforward_2026.2025` | 2026 carryforward (`capital_gain_first`) | `$4,500 - $3,000` | `$1,500` | `irs.p526.2025` p. 25 |
| `us.scha.l17` | Total itemized deductions | `$3,000 + $20,000` (`> $15,750` std ded) | `$23,000` | `irs.i1040sca.2025` p. 12 |
| `us.f1040.l15` | Taxable income | `$40,000 - $23,000` | `$17,000` | `irs.i1040gi.2025` |
| `us.f1040.l16` | Tax (2025 Tax Table, Single) | Row `17,000`–`17,050`, Single | `$1,805` | `irs.i1040gi.2025` p. 70 |
| `us.f1040.l34` | Overpaid / Refund | `$2,200 - $1,805` | `$395` | `irs.i1040gi.2025` |

---

## `CC4` — `Unsupported` Boundary Scenarios

Synthetic Single taxpayer (Casey Rivera, AGI `$95,000`, `acknowledgment = true`) triggers explicit `Unsupported` (or blocking disallowance) diagnostics rather than silently computing Section A or Schedule A Line 12:

### `CC4-A` — Noncash Gift Over `$5,000` (Form 8283 Section B / Qualified Appraisal)

- **Input:** Donates a non-publicly-traded vintage concert violin (`capital_gain_first`, `is_publicly_traded_security = false`, `is_vehicle = false`, `fmv = $6,500`, `basis = $2,000`, `fmv_method = appraisal`).
- **Trigger:** `fmv = $6,500 > $5,000` (`us.param.charity.appraisal`) for a non-publicly-traded item (or two `$3,000` paintings sharing `similar_group_id = "art-1"` totaling `$6,000 > $5,000`, even if donated to two different charities).
- **Expected Outcome:** Emit **`Unsupported`** (`Section B and qualified appraisal required for noncash item or similar-item group over $5,000`; `irs.f8283.2025` pp. 1–2; `irs.i8283.2025` pp. 2–3, 8–11). Do not emit a completed Section A return.

### `CC4-B` — Qualified Vehicle Over `$500` (Form 1098-C Boundary)

- **Input:** Donates a 2016 Honda Civic (`ordinary_first`, `is_vehicle = true`, `vin = "2HGFC2F59GH501234"`, `description = "2016 Honda Civic LX sedan, good condition, 94,000 miles"`, `fmv = $2,800`, `basis = $18,500`, `fmv_method = comparable_sales`).
- **Trigger:** `is_vehicle = true` and `fmv = $2,800 > $500` (`us.param.charity.form8283`).
- **Expected Outcome:** Emit **`Unsupported`** (`Form 1098-C written acknowledgment and gross-proceeds / Exception 1 / Exception 2 verification required for qualified vehicle over $500`; `irs.i8283.2025` pp. 6–7; `irs.p526.2025` pp. 11–12, 33).

### `CC4-C` — Household Item Not in Good Used Condition (IRC § 170(f)(16) Boundary)

- **Case 1 (`<= $500`):** Donates a torn sofa claimed at `$350` (`is_clothing_or_household = true`, `is_good_used_condition = false`) → **Disallowed (`$0` deductible; blocking `Error` if claimed)** per `irs.i8283.2025` p. 6 and `irs.i1040sca.2025` p. 11.
- **Case 2 (`> $500`):** Donates a damaged antique dining table as a single item claimed at `$800` (`is_clothing_or_household = true`, `is_good_used_condition = false`) → **`Unsupported`** (`Single clothing/household item over $500 not in good used condition requires qualified appraisal and Form 8283 Section B`; `irs.i8283.2025` pp. 6, 8–9).

---

## Wave 2 Verification Log (`t1338.6-wave2-f8283`)

- **Verifier:** `t1338.6-wave2-f8283` (Independent Second-Agent Verification per `docs/PLAN.md` §4.3)
- **Date:** `2026-11-15`
- **Primary Sources & Parameters Verified Against:**
  - `research/cache/irs.f8283.2025.pdf` & `research/cache/irs.i8283.2025.pdf` (2025 Form 8283 & Instructions)
  - `research/cache/irs.p526.2025.pdf` (2025 Pub. 526, pp. 11–12, 23–34)
  - `research/cache/irs.i1040sca.2025.pdf` (2025 Schedule A Instructions, pp. 5, 8, 9–12)
  - `crates/t4a-fed-2025/params.toml` (2025 Single brackets: `10%` to `$11,925`; `12%` to `$48,475`; `22%` to `$103,350`; Single standard deduction `$15,750`) and `crates/t4a-fed-2025/itemized-params.toml` (SALT cap `$40,000` below `$500,000` MAGI; charity rates `60%`/`50%`/`30%`/`20%`; thresholds `$250`/`$500`/`$5,000`; `carryover_years = 5`)
  - `crates/t4a-fed-2025/src/tax_computation.rs` (`tax_table_amount` `$50` bucket midpoint rule for taxable income `< $100,000`)
- **Independent Line-by-Line Recomputation Summary:**
  1. **`CC1` (Form 8283 Section A — `$2,400` Noncash Gifts, AGI `$115,000`):**
     - `us.f8283.noncash_before_limits = $1,600 + $800 = $2,400 > $500` → `us.f8283.required = true`, `us.f8283.a.row_count = 2`, `us.f8283.a.has_overflow_statement = false`. Both items are `> $500` and `<= $5,000` in good used condition with CWA, so Section A Rows `0` (`A`) and `1` (`B`) require all columns `(a)`–`(i)` including `(e)`–`(g)`; `us.f8283.a.l1_total_claimed = $2,400`.
     - `cash_first` limit = `60% * $115,000 = $69,000` → `us.scha.l11 = min($1,500, $69,000) = $1,500`.
     - `ordinary_first` limit = `50% * $115,000 - $1,500 = $57,500 - $1,500 = $56,000` → `us.scha.l12 = min($2,400, $56,000) = $2,400`; `us.scha.l13 = $0`; `us.scha.l14 = $3,900`.
     - Itemized total `us.scha.l17 = $15,000 (SALT) + $9,000 (interest) + $3,900 (charity) = $27,900 > $15,750` (Single std ded).
     - Taxable income `us.f1040.l15 = $115,000 - $27,900 = $87,100`.
     - 2025 Tax Table (`$87,100`–`$87,150` midpoint `$87,125`, Single): `$1,192.50 + 0.12 * ($48,475 - $11,925) + 0.22 * ($87,125 - $48,475) = $1,192.50 + $4,386.00 + $8,503.00 = $14,081.50` → rounds half-up to **`$14,082`** (`us.f1040.l16 = $14,082`).
     - Refund `us.f1040.l34 = $18,000 - $14,082 = $3,918`. **Verified exact match.**
  2. **`CC2` & `CC2-B` (Multi-Year `2020`/`2022`/`2024` FIFO Carryover, AGI `$60,000`):**
     - `60%` AGI cap = `0.60 * $60,000 = $36,000`.
     - **`CC2`:** Current 2025 cash `us.scha.l11 = $23,000`; `avail_cap = $36,000 - $23,000 = $13,000`. Oldest-year-first FIFO absorbs `2020` (`min($6,000, $13,000) = $6,000`, remaining `$0`, `2020.expired = $0`), then `2022` (`min($10,000, $7,000) = $7,000`, remaining `$3,000`), then `2024` (`min($5,000, $0) = $0`, remaining `$5,000`). Total `us.scha.l13 = $6,000 + $7,000 = $13,000`; `us.scha.l14 = us.scha.l17 = $36,000`; `carryforward_2026.2022 = $3,000`, `carryforward_2026.2024 = $5,000`, `carryforward_2026.total = $8,000`.
     - Taxable income `us.f1040.l15 = $60,000 - $36,000 = $24,000`. 2025 Tax Table (`$24,000`–`$24,050` midpoint `$24,025`, Single): `$1,192.50 + 0.12 * ($24,025 - $11,925) = $1,192.50 + $1,452.00 = $2,644.50` → rounds half-up to **`$2,645`** (`us.f1040.l16 = $2,645`). Refund `us.f1040.l34 = $3,000 - $2,645 = $355`. **Verified exact match.**
     - **`CC2-B` (`2020` Expiration):** Current 2025 cash `us.scha.l11 = $32,000`; `avail_cap = $36,000 - $32,000 = $4,000`. `2020` absorbs `$4,000` (`us.scha.l13 = $4,000`), leaving `$2,000` unabsorbed in its 5th carryover year → `us.scha.ws.charity_carryover.2020.expired = $2,000` (permanently expires). `carryforward_2026.total = $10,000 (2022) + $5,000 (2024) = $15,000`. **Verified exact match.**
  3. **`CC3` (Combined Cash + Form 8283 `30%` Capital-Gain Stock, AGI `$40,000`):**
     - `cash_first` cap = `60% * $40,000 = $24,000` → `us.scha.l11 = min($17,000, $24,000) = $17,000`.
     - `capital_gain_first` (`15` shares publicly traded stock held `> 12` mos, FMV `$4,500`, basis `$1,500`): `us.f8283.noncash_before_limits = $4,500 > $500` → `us.f8283.required = true`. Col `(g)` basis is waived (`is_publicly_traded_security = true`, held `> 12` mos, no 50% election); Col `(h)` reports pre-limit FMV `$4,500`.
     - `limit(capital_gain_first) = min(30% * $40,000 = $12,000, max(0, 50% * $40,000 - $17,000) = $3,000) = $3,000` → `us.scha.l12 = $3,000`; `carryforward_2026.capital_gain_first.2025 = $4,500 - $3,000 = $1,500`.
     - `us.scha.l14 = $17,000 + $3,000 = $20,000`; `us.scha.l17 = $3,000 (SALT) + $20,000 = $23,000 > $15,750`.
     - Taxable income `us.f1040.l15 = $40,000 - $23,000 = $17,000`. 2025 Tax Table (`$17,000`–`$17,050` midpoint `$17,025`, Single): `$1,192.50 + 0.12 * ($17,025 - $11,925) = $1,192.50 + $612.00 = $1,804.50` → rounds half-up to **`$1,805`** (`us.f1040.l16 = $1,805`). Refund `us.f1040.l34 = $2,200 - $1,805 = $395`. **Verified exact match.**
  4. **`CC4` (`CC4-A`, `CC4-B`, `CC4-C` Boundary Cases):**
     - `CC4-A` (`$6,500` vintage violin or `$6,000` similar-item group `> $5,000`, non-publicly-traded) → `Unsupported` (Form 8283 Section B & qualified appraisal required).
     - `CC4-B` (`$2,800` 2016 Honda Civic `> $500`, `is_vehicle = true`) → `Unsupported` (Form 1098-C & § 170(f)(12) verification required).
     - `CC4-C` (not in good used condition: `<= $500` torn sofa disallowed / `Error`; `> $500` single item damaged antique dining table `Unsupported` requiring Section B & appraisal). **Verified exact match.**

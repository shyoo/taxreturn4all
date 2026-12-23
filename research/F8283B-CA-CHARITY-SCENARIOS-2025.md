# TY2025 Form 8283 Section B & California Charity Carryover Scenarios (`CB1`–`CB4`)

**Author:** Track A Spec Author (2026-11-20)
**Verifier:** Track A Spec Verifier (2026-11-19 — independently verified against all 10 cached IRS/FTB PDFs)
**Purpose:** Hand-derived synthetic TY2025 test scenarios for Form 8283 Section B (`us.f8283.b.*`) and California Schedule CA (540) charitable limitation & carryover rules (`ca.schca.s2.l11..l14`), paired with [`research/specs/2025/us/f8283-section-b.md`](specs/2025/us/f8283-section-b.md) and [`research/specs/2025/ca/ca-charity-carryover.md`](specs/2025/ca/ca-charity-carryover.md).

**Sources:** `irs.f8283.2025` (Rev. Dec 2025), `irs.i8283.2025` (Rev. Dec 2025), `irs.p526.2025` (2025), `irs.i1040sca.2025` (2025), `irs.i1040gi.2025` (2025), `ftb.p540.2025` (2025), `ftb.p1001.2025` (2025), `ftb.blank.schca.2025` (2025); TY2025 parameters in `crates/t4a-fed-2025/params.toml`, `crates/t4a-fed-2025/itemized-params.toml`, and `crates/t4a-ca-2025/params.toml`.

> **Note:** All taxpayers, organizations, EINs, addresses, dates, and dollar amounts below are purely synthetic test data.

---

## Scenario Overview

| ID | Summary | Form 8283 Scope | Charitable Lines | 2026 Carryforward | Expected Outcome |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`CB1`** | Form 8283 Section B `$12,000` appraised decorative art/silver gift (Parts I, IV, V complete) + Schedule A 30% capital-gain limit (`$30k` AGI) | Section B (`1` row `A`, Box `c`) | Fed `l12 = $9,000`, `l14 = $9,000` | `$3,000` (`2025` 30% CG) | Valid return; 30% cap limits `l12` to `$9,000`; Fed tax `$1,103` |
| **`CB2`** | Rare-books similar-item group (`$6,600 > $5,000`) including a `$400` (`<= $500`) book triggering Part III + Section A coexistence (`$7,500` stock + `$450` desk) | Section A (`2` rows `A..B`) + Section B (`3` rows `A..C`, Part III signed) | Fed `l12 = $14,550`, `l14 = $14,550` | `$0` | Valid return; Part III triggered for Row `C`; publicly traded stock stays on Section A; Fed tax `$9,319` |
| **`CB3`** | California Form 540 high cash gift (`$55k = 55%` of `$100k` Fed AGI) + `$2k` Section A noncash + `$3k` `2023` cash carryover (`$96k` CA AGI) | Section A (`1` row `A`) | Fed `l14 = $58,000` (`l11=$55k, l13=$3k`); CA `l14 = $50,000` (`Col B = $8,000`) | Fed `$2,000`; CA **`$10,000`** | Valid Fed + CA return; CA 50%-of-Fed-AGI cap drives Col B subtractions on Lines 11 & 13; CA tax `$932` |
| **`CB4`** | Boundary checks: `CB4-A` missing Part IV/V signatures; `CB4-B` vehicle `> $500` missing 1098-C; `CB4-C` conservation easement; `CB4-D` `$25k` art without attached appraisal | Section B / Boundary checks | Disallowed / `Unsupported` | — | Blocking `Error` (`CB4-A`, `CB4-B`) and `Unsupported` (`CB4-C`, `CB4-D`) |

---

## `CB1` — Form 8283 Section B `$12,000` Appraised Gift + 30% Capital-Gain Limit

### Facts & Synthetic Inputs

- **Taxpayer:** Taylor Chen (synthetic), Filing Status: `Single`, Age 40, no dependents.
- **Income:** Form W-2 wages `us.f1040.l1a = $30,000`; Federal income tax withheld `us.f1040.l25a = $1,500`; AGI `us.f1040.l11b = $30,000`.
- **Other Itemized Deductions:**
  - SALT: state income tax withheld `$1,200` + real estate taxes `$3,800` = `$5,000` (`<= $40,000` cap).
  - Home mortgage interest (`Form 1098`): `$5,000`.
- **Charitable Contribution (TY2025 Noncash, Section B):**
  - Property: Antique 19th-century sterling silver tea service (`capital_gain_first`, `is_tangible_personal_property = true`, `held_over_12_months = true`), donated `2025-07-10` (`acknowledgment = true`, `elects_50pct_basis = false`).
  - Part I Line 2: `property_type = c` (`Art (contribution of less than $20,000)` — per `irs.i8283.2025` p. 9, antiques, decorative arts, and silver are classified under Art rather than Collectibles; `< $20,000` so no mandatory appraisal PDF attachment).
  - Part I Line 3 Row `0` (`A`):
    - `description`: `Antique 19th-century 5-piece sterling silver tea service, hallmark Sheffield 1885`
    - `condition`: `Very good (minor surface tarnish, no dents)`
    - `appraised_fmv`: `$12,000`
    - `date_acquired`: `2016-08`
    - `acquisition_manner`: `inheritance`
    - `basis`: `$3,500`
    - `bargain_sale_received`: `$0`
  - Part III: Not triggered (`$12,000 > $500` → `us.f8283.b.p3.required = false`).
  - Part IV (Declaration of Appraiser): `appraiser_name = "Evelyn Brooks, ISA"`, `title = "Senior Personal Property Appraiser"`, `identifying_number = "00-0001234"`, `business_address = "400 Market St, Suite 210"`, `city_state_zip = "Portland, OR 97201"`, `signed = true`, `date_signed = "2025-07-02"`, `appraisal_received_on_time = true`, `fee_not_percentage = true`. <!-- pii-ok: synthetic test fixture -->
  - Part V (Donee Acknowledgment): `donee_name = "Willamette Decorative Arts Museum"`, `donee_ein = "93-0001234"`, `donee_address = "810 Park Ave"`, `donee_city_state_zip = "Portland, OR 97205"`, `date_received = "2025-07-10"`, `unrelated_use = false` (displayed in permanent collection), `authorized_title = "Director of Finance"`, `signed = true`, `date_signed = "2025-07-18"`. <!-- pii-ok: synthetic test fixture -->

### Form 8283 Section B & Schedule A Derivation

1. **Routing & Gates (`irs.i8283.2025` pp. 2–3, 8–11):** `$12,000 > $5,000` non-exempt collectible → routes to **Section B** (`us.f8283.b.required = true`, `us.f8283.required = true`). Parts I, IV, and V are complete and signed, `p5.unrelated_use = false`, and `acknowledgment = true`, so `deductible_claim = $12,000` (`us.f8283.b.l3_total_claimed = $12,000`).
2. **Schedule A 30% Capital-Gain Limit (`irs.p526.2025` pp. 24–25):**
   - `limit(capital_gain_first) = min(30% * $30,000 = $9,000, 50% * $30,000 = $15,000) = $9,000`.
   - Deductible in TY2025: **`us.scha.l12 = $9,000`**, **`us.scha.l14 = $9,000`**.
   - Excess carried to TY2026 (`us.scha.ws.charity_carryover.capital_gain_first.carryforward_2026.2025`): `$12,000 - $9,000 = $3,000`.

| Line ID | Description | Calculation | Amount | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f8283.b.l3.0.appraised_fmv` | Section B Line 3 Row A Col (c) | Appraised FMV | `$12,000` | `irs.f8283.2025` p. 1 |
| `us.f8283.b.l3_total_claimed` | Pre-limit Section B claim | Unrelated use `No` → full FMV | `$12,000` | `irs.i8283.2025` p. 11 |
| `us.scha.l12` / `l14` | Noncash / Total charity | `min($12,000, 30% * $30,000)` | `$9,000` | `irs.p526.2025` pp. 24–25 |
| `us.scha.ws.charity_carryover.carryforward_2026.2025` | 2026 Carryforward (`capital_gain_first`) | `$12,000 - $9,000` | `$3,000` | `irs.p526.2025` pp. 25, 28 |
| `us.scha.l17` | Total itemized deductions | `$5,000 + $5,000 + $9,000` (`> $15,750`) | `$19,000` | `irs.i1040sca.2025` p. 12 |
| `us.f1040.l15` | Taxable income | `$30,000 - $19,000` | `$11,000` | `irs.i1040gi.2025` |
| `us.f1040.l16` | Tax (2025 Tax Table, Single) | Row `11,000`–`11,050`, Single | `$1,103` | `irs.i1040gi.2025` p. 69 |
| `us.f1040.l34` | Overpaid / Refund | `$1,500 - $1,103` | `$397` | `irs.i1040gi.2025` |

---

## `CB2` — Similar-Item Group Over `$5,000` (With `<= $500` Item in Part III) + Section A/B Coexistence

### Facts & Synthetic Inputs

- **Taxpayer:** Casey Rivera (synthetic), Filing Status: `Single`, Age 45, no dependents.
- **Income:** Form W-2 wages `us.f1040.l1a = $100,000`; Federal income tax withheld `us.f1040.l25a = $11,000`; AGI `us.f1040.l11b = $100,000`.
- **Other Itemized Deductions:** SALT `$12,000` (`$7,000` income tax + `$5,000` real estate tax) + Mortgage interest `$8,000` = `$20,000`.
- **Charitable Contributions (TY2025):**
  1. **Rare Books Similar-Item Group (`similar_group_id = "rare_books_2025"`) donated `2025-06-15` to `Bayview Public Library Foundation` (`EIN 94-0000123`, `acknowledgment = true`):** <!-- pii-ok: synthetic test fixture -->
     - Item 1 (`r = 0`, Row `A`): `First-edition maritime atlas (1842)`, `Very good`, acquired `2015-03` (`purchase`), basis `$1,200`, appraised FMV **`$3,800`** (`capital_gain_first`, `> 12` mos).
     - Item 2 (`r = 1`, Row `B`): `Illustrated botanical folio set (1890)`, `Good`, acquired `2018-11` (`purchase`), basis `$900`, appraised FMV **`$2,400`** (`capital_gain_first`, `> 12` mos).
     - Item 3 (`r = 2`, Row `C`): `Victorian coastal field guide (1875)`, `Fair`, acquired `2020-02` (`purchase`), basis `$150`, appraised FMV **`$400`** (`capital_gain_first`, `> 12` mos).
     - Section B Line 2: `property_type = g` (`Collectibles`). Part IV Appraiser Declaration signed (`2025-06-10`); Part V Donee Acknowledgment signed (`2025-06-20`, `unrelated_use = false`). Part III Taxpayer Statement signed (`p3.donor_signed = true`, `date_signed = "2025-06-15"`).
  2. **Publicly Traded Stock (`is_publicly_traded_security = true`) donated `2025-08-05` to `Bayview Public Library Foundation` (`acknowledgment = true`):**
     - `20` shares `Pacific Grid Corp. (NYSE:PGR)`, acquired `2019-06` (`> 12` mos) via `purchase`, basis `$2,100`, FMV **`$7,500`**, method `public_exchange_quote` (`capital_gain_first`, `elects_50pct_basis = false`).
  3. **Office Desk (`is_clothing_or_household = true`, `is_good_used_condition = true`) donated `2025-10-01` to `Harbor Community Thrift` (`acknowledgment = true`):**
     - `Solid oak office desk, good used condition`, acquired `2022-04` (`purchase`), basis `$1,100`, FMV **`$450`**, method `thrift_shop_value` (`ordinary_first`).

### Routing, Part III, and Schedule A Derivation (`irs.i8283.2025` pp. 2–3, 8–11)

1. **Similar-Item Group Routing:** `rare_books_2025` group total = `$3,800 + $2,400 + $400 = $6,600 > $5,000`. All three books route to **Section B** (even though each individual book is `< $5,000` and Book C is `<= $500`).
2. **Part III Trigger (`irs.i8283.2025` pp. 10–11):** Book C (`Row C`, `$400 <= $500`) triggers **`us.f8283.b.p3.required = true`** (`p3.items = "Property C: Victorian coastal field guide (1875)"`), with `p3.donor_signed = true` (exempting donee from Form 8282 for Book C). Books A (`$3,800`) and B (`$2,400`) are `> $500` and are omitted from Part III.
3. **Section A Coexistence (`irs.i8283.2025` pp. 3, 8):**
   - `20` shares `NYSE:PGR` (`$7,500 > $5,000`) **remains in Section A** (`Row A`, `r = 0`) because it is a publicly traded security; because held `> 12` months without 50% election, Section A Col `(g)` basis is **omitted**.
   - Solid oak desk (`$450 <= $500`) appears on **Section A** (`Row B`, `r = 1`), with Cols `(e)`, `(f)`, `(g)` **waived** (`<= $500`).
4. **Schedule A (`AGI = $100,000`):**
   - `ordinary_first = $450 <= 50% ($50,000)`.
   - `capital_gain_first = $6,600 + $7,500 = $14,100 <= min(30% * $100,000 = $30,000, 50% * $100,000 - $450 = $49,550)`.
   - **`us.scha.l12 = $14,550`**, **`us.scha.l14 = $14,550`**, `carryforward_2026.total = $0`.

| Line ID | Description | Calculation | Amount | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f8283.a.l1_total_claimed` | Section A Row A (`$7,500`) + Row B (`$450`) | `$7,500 + $450` | `$7,950` | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 3 |
| `us.f8283.b.l3_total_claimed` | Section B Rows A–C (`$3,800 + $2,400 + $400`) | `$6,600` | `$6,600` | `irs.f8283.2025` p. 1; `irs.i8283.2025` p. 11 |
| `us.f8283.b.p3.required` | Part III triggered (`Row C <= $500`) | `true` (`Property C`) | `true` | `irs.i8283.2025` p. 11 |
| `us.scha.l12` / `l14` | Noncash / Total charity | `$7,950 + $6,600` | `$14,550` | `irs.p526.2025` pp. 24–25 |
| `us.scha.l17` | Total itemized deductions | `$20,000 + $14,550` | `$34,550` | `irs.i1040sca.2025` p. 12 |
| `us.f1040.l15` | Taxable income | `$100,000 - $34,550` | `$65,450` | `irs.i1040gi.2025` |
| `us.f1040.l16` | Tax (2025 Tax Table, Single) | Row `65,450`–`65,500`, Single | `$9,319` | `irs.i1040gi.2025` p. 75 |
| `us.f1040.l34` | Overpaid / Refund | `$11,000 - $9,319` | `$1,681` | `irs.i1040gi.2025` |

---

## `CB3` — California Form 540 High Cash Gift (`55%` Fed AGI) + Noncash + Prior Carryover

### Facts & Synthetic Inputs

- **Taxpayer:** Devon Park (synthetic), Filing Status: `Single`, Age 36, full-year California resident (`Form 540`), no dependents.
- **Income:**
  - Form W-2 wages `us.w2.0.box1 = $96,000`; Federal income tax withheld `$6,000`; California income tax withheld `us.w2.0.box17 = $6,500`.
  - Form 1099-INT Box 3 U.S. Treasury bond interest: `$4,000` (taxable federally, exempt in California).
  - **Federal AGI (`us.f1040.l11b` / `ca.f540.l13`) = `$100,000`**.
  - **California AGI (`ca.f540.l17`) = `$96,000`** (`$100,000 - $4,000` Treasury subtraction on `ca.schca.l2b.b`).
- **Other Itemized Deductions:**
  - SALT: `$6,500` CA withholding + `$3,500` real estate taxes = `$10,000` Federal (`us.scha.l5e`); CA disallows `$6,500` (`ca.schca.s2.l5a.b`), leaving **`$3,500`** CA deductible taxes (`ca.schca.s2.l7`).
- **Charitable Contributions & Carryovers:**
  - Current TY2025 cash (`cash_first`): **`$55,000`** (`55%` of `$100,000` Fed AGI; `acknowledgment = true`).
  - Current TY2025 noncash (`ordinary_first`, Form 8283 Section A Row `A`): Dining table & 6 chairs in good used condition, acquired `2025-02` (`purchase`, `<= 12` mos), basis `$4,500`, FMV **`$2,000`**, `acknowledgment = true` (triggers `us.f8283.required = true` since pre-limit noncash `$2,000 > $500` even though `us.scha.l12 = $0` after AGI limits per `irs.i1040sca.2025` p. 10).
  - Prior-year `2023` `cash_first` carryover: **`$3,000`** (`ca.charity.carryover_same_as_federal = true`).

### Federal vs. California Charitable Derivation (`irs.p526.2025` pp. 24–29; `ftb.p540.2025` pp. 66–67; `ftb.p1001.2025` p. 24)

1. **Federal (`us.scha.*`, `60%` Cash Cap on `$100,000` AGI):**
   - `cash_first` limit = `60% * $100,000 = $60,000`.
   - Deduct current `cash_first = $55,000` (`us.scha.l11 = $55,000`), leaving `$5,000` capacity.
   - Absorb `2023` `cash_first` carryover = `min($3,000, $5,000) = $3,000` (`us.scha.l13 = $3,000`). Total `d_cash60 = $58,000`.
   - `ordinary_first` limit = `max(0, 50% * $100,000 - $58,000) = $0` → **`us.scha.l12 = $0`** (`$2,000` carries to 2026 as `2025` `ordinary_first`).
   - **`us.scha.l14 = $58,000`**; Federal 2026 carryforward = **`$2,000`**.
2. **California (`ca.schca.s2.*`, `50%` Cap on Federal AGI `$100,000`):**
   - California percentage limit base is **Federal AGI (`ca.f540.l13 = $100,000`)**, NOT CA AGI (`$96,000`), and California caps cash gifts at **`50%` (`$50,000`)** (`ftb.p540.2025` p. 66; `ftb.p1001.2025` p. 24).
   - CA deducts current `cash_first = min($55,000, $50,000) = $50,000`; remaining `$5,000` enters California `2025` `cash_first` carryforward to 2026.
   - CA remaining `cash_first` capacity = `$0` → `2023` `cash_first` carryover absorbed in CA = **`$0`** (`$3,000` remains in California `2023` `cash_first` carryforward to 2026).
   - CA `ordinary_first` limit = `max(0, $50,000 - $50,000) = $0` → CA noncash = **`$0`** (`$2,000` enters California `2025` `ordinary_first` carryforward to 2026).
   - **California 2026 Carryforward Ledger Total:** `$3,000 (2023 cash) + $5,000 (2025 cash) + $2,000 (2025 ordinary_first) = $10,000`.

### Line-by-Line Federal & California Summary (`CB3`)

| Line ID | Description | Col A (Fed) | Col B (Sub) | Col C (Add) | Net / Amount | Citation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `us.scha.l14` / `l17` | Fed Charity / Total Itemized | — | — | — | `$58,000` / `$68,000` | `irs.p526.2025` pp. 25, 29 |
| `us.f1040.l15` / `l16` | Fed Taxable Income / Tax | — | — | — | `$32,000` / `$3,605` | `irs.i1040gi.2025` p. 72 |
| `us.f1040.l34` | Fed Refund (`$6,000 - $3,605`) | — | — | — | `$2,395` | `irs.i1040gi.2025` |
| `ca.f540.l13` / `l14` / `l17` | Fed AGI / CA Sub / **CA AGI** | — | — | — | `$100,000` / `$4,000` / `$96,000` | `ftb.p540.2025` p. 59 |
| `ca.schca.s2.l11.{a,b,c}` | Line 11: Gifts by cash or check | `$55,000` | **`$5,000`** | `$0` | CA allowed: `$50,000` | `ftb.p540.2025` p. 66 |
| `ca.schca.s2.l12.{a,b,c}` | Line 12: Noncash gifts | `$0` | `$0` | `$0` | CA allowed: `$0` | `ftb.p540.2025` p. 66 |
| `ca.schca.s2.l13.{a,b,c}` | Line 13: Carryover from prior year | `$3,000` | **`$3,000`** | `$0` | CA allowed: `$0` | `ftb.p540.2025` p. 67 |
| `ca.schca.s2.l14.{a,b,c}` / `l14` | Line 14: Total charity | `$58,000` | **`$8,000`** | `$0` | **`$50,000`** | `ftb.p540.2025` pp. 66–67 |
| `ca.schca.s2.l29` / `l30` | CA Itemized Deductions (`$3,500 + $50,000`) | — | — | — | `$53,500` (`> $5,706`) | `ftb.p540.2025` p. 68 |
| `ca.f540.l19` | CA Taxable Income (`$96,000 - $53,500`) | — | — | — | `$42,500` | `ftb.p540.2025` |
| `ca.f540.l31` | CA Tax (Tax Table `42,451`–`42,550`, Single) | — | — | — | `$1,085` | `ftb.p540.2025` p. 71 |
| `ca.f540.l32` / `l35` / `l64` | Exemption credit (`$153`) / Total CA tax | — | — | — | `$153` / `$932` | `ftb.p540.2025` p. 11 |
| `ca.f540.l97` | CA Overpaid / Refund (`$6,500 - $932`) | — | — | — | **`$5,568`** | `ftb.p540.2025` |
| `ca.schca.ws.charity_carryover.carryforward_2026.total` | CA 2026 Carryforward (`2023` `$3k` + `2025` cash `$5k` + `2025` noncash `$2k`) | — | — | — | **`$10,000`** | `ftb.p1001.2025` p. 24 |

---

## `CB4` — Section B & Conservation Boundary Checks (`CB4-A` through `CB4-D`)

| Sub-Case | Synthetic Inputs | Expected Diagnostic & Outcome | Source Citation |
| :--- | :--- | :--- | :--- |
| **`CB4-A`: Missing Part IV / Part V Signatures** | Single taxpayer donates `$12,000` collectible (same as `CB1`), EXCEPT `us.f8283.b.p4.signed = false` (or `us.f8283.b.p5.signed = false` with `impossible_explanation_attached = false`). | **Blocking `Error`** (`deductible_claim = $0`, `us.scha.l12 = $0`). Incomplete Section B without required Appraiser Declaration (Part IV) or Donee Acknowledgment (Part V) disallows the deduction. | `irs.f8283.2025` p. 2; `irs.i8283.2025` pp. 1, 11–12 |
| **`CB4-B`: Vehicle `> $500` Without Form 1098-C** | Taxpayer donates a 2019 SUV (`is_vehicle = true`, claimed value `$6,500 > $500`), with `us.f8283.b.vehicle_1098c_attached = false` (or no Form 1098-C / § 170(f)(12)(B) CWA). | **Blocking `Error`** (`deductible_claim = $0`; or `Unsupported` if Form 1098-C verification status is absent). Qualified vehicles `> $500` require Copy B of Form 1098-C (or § 170(f)(12)(B) CWA) attached to Form 8283. | `irs.i8283.2025` pp. 7, 9; `irs.p526.2025` pp. 11–12, 33 |
| **`CB4-C`: Qualified Conservation Contribution** | Taxpayer donates a perpetual land conservation easement (`us.f8283.b.l2.property_type = b`, `appraised_fmv = $45,000`, `AGI = $100,000`). | **`Unsupported` diagnostic** on Federal (`us.f8283.b.l2.property_type`) and California (`ca.schca.s2.l12.b`). Conservation easements require before-and-after valuation statements, easement deeds, § 170(h)(7) pass-through 2.5× basis checks (`Col (h)`), and CA 30% / 5-yr vs. Federal 50% / 15-yr divergence handling. | `irs.i8283.2025` pp. 1, 4–6, 9–10; `ftb.p540.2025` p. 67 |
| **`CB4-D`: Art `>= $20,000` Without Attached Appraisal** | Taxpayer donates an oil painting (`us.f8283.b.l2.property_type = a`, `appraised_fmv = $25,000`), `p4.signed = true`, `p5.signed = true`, EXCEPT `us.f8283.b.p4.appraisal_attached = false`. | **`Unsupported` diagnostic** (`us.f8283.b.p4.appraisal_attached`). Art contributions of `$20,000` or more require attaching a complete signed copy of the qualified appraisal to the return (and providing a high-resolution photograph upon request). | `irs.i8283.2025` pp. 8–9, 12 |

---

## Verification Log

- **Verifier:** Track A Spec Verifier (two-person rule)
- **Date:** `2026-11-19`
- **Cached Sources Checked:**
  - `irs.f8283.2025.pdf` (pp. 1–2), `irs.i8283.2025.pdf` (pp. 1–12), `irs.p526.2025.pdf` (pp. 11–16, 19–35), `irs.i1040sca.2025.pdf` (pp. 9–12), `irs.i1040gi.2025.pdf` (pp. 69, 72, 75 Tax Table), `ftb.p540.2025.pdf` (pp. 11, 13–14, 57, 59, 65–68, 71), `ftb.p1001.2025.pdf` (pp. 23–25), `ftb.b540nr.2025.pdf` (pp. 13–14, 53, 64–67), `ftb.blank.schca.2025.pdf` (Side 6), `ftb.blank.schcanr.2025.pdf` (Side 4).
- **Scenario Checks Passed:**
  - **`CB1`:** Verified `$12,000 > $5,000` routes to Section B (`p4.date_signed = 2025-07-02` is within 60 days before `2025-07-10`), `30% * $30,000 = $9,000` limit (`us.scha.l12 = $9,000`, `$3,000` carryforward to 2026), `us.scha.l17 = $19,000 > $15,750` Single standard deduction, `us.f1040.l15 = $11,000`, `irs.i1040gi.2025.pdf` p. 69 Tax Table row `11,000–11,050` Single = **`$1,103`**, refund = `$1,500 - $1,103 = $397`.
  - **`CB2`:** Verified rare-books similar-item group total `$3,800 + $2,400 + $400 = $6,600 > $5,000` routes all 3 rows to Section B Rows `A`–`C`, Row `C` (`$400 <= $500`) triggers Part III (`us.f8283.b.p3.required = true`), `NYSE:PGR` (`$7,500`) remains in Section A (`is_publicly_traded_security = true`, Col `(g)` omitted since `> 12` mos), oak desk (`$450 <= $500`) stays in Section A with Cols `(e)`–`(g)` waived, `us.scha.l12 = $14,550` (`<= $30,000` / `$50,000` limits), `us.scha.l17 = $34,550`, `us.f1040.l15 = $65,450`, `irs.i1040gi.2025.pdf` p. 75 Tax Table row `65,450–65,500` Single = **`$9,319`**, refund = `$11,000 - $9,319 = $1,681`.
  - **`CB3`:** Verified Federal `60% * $100,000 = $60,000` absorbs `$55,000` current cash (`l11`) + `$3,000` `2023` cash carryover (`l13`), leaving `$0` `50%` capacity for `$2,000` noncash (`l12 = $0`, `$2,000` Fed carryforward); `us.f1040.l15 = $32,000`, `irs.i1040gi.2025.pdf` p. 72 Tax Table row `32,000–32,050` Single = **`$3,605`**, Fed refund = `$6,000 - $3,605 = $2,395`. Verified CA uses **Federal AGI `$100,000`** (`ca.f540.l13`) at **`50%` = `$50,000`** (`ftb.p540.2025` p. 66), producing Line 11 Col B = `$5,000`, Line 13 Col B = `$3,000`, Line 14 Col B = `$8,000`, net CA charity = `$50,000`, CA `2026` carryforward = `$10,000` (`$3,000` `2023` cash + `$5,000` `2025` cash + `$2,000` `2025` `ordinary_first`), `ca.schca.s2.l30 = $53,500 > $5,706`, `ca.f540.l19 = $42,500`, `ftb.p540.2025.pdf` p. 71 Tax Table row `42,451–42,550` Single = **`$1,085`**, less `$153` Single exemption credit = **`$932`** (`l35`/`l64`), overpaid tax = `$6,500 - $932 = $5,568` (`l97`).
  - **`CB4`:** Verified `CB4-A` through `CB4-D` `Error` and `Unsupported` outcomes against `irs.f8283.2025.pdf` p. 2, `irs.i8283.2025.pdf` pp. 1, 4–12, `irs.p526.2025.pdf` pp. 11–12, 33, and `ftb.p540.2025.pdf` p. 67.
- **Corrections Made:**
  1. **`CB1` Line 2 box:** Corrected `property_type = g` (`Collectibles`) to **`c` (`Art (contribution of less than $20,000)`)** per `irs.i8283.2025.pdf` p. 9 ("Art includes ... antiques, decorative arts, ... silver").
  2. **`CB3` noncash holding period & Form 8283 trigger:** Added `acquired 2025-02 (purchase, <= 12 mos)` to the dining table & chairs item to make `ordinary_first` unambiguous under `irs.p526.2025` p. 19, and noted `us.f8283.required = true` (`$2,000 > $500` pre-limit) despite `us.scha.l12 = $0` (`irs.i1040sca.2025` p. 10).

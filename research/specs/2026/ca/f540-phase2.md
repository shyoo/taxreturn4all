# California Form 540 / Schedule CA (540) Phase-2 Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `schca` Part II (Itemized Deductions & Charitable Carryover Ledger) and `f540` Line 18 / Line 30 integration (`ca.schca.s2.*`, `ca.f540.l18`) |
| Sources | **2026 Primary:** `ftb.taxnews-2026-10.2026`, `ftb.whats-new.2026`, `ftb.i540es.2026`<br>**Conformity & Statutory Analysis:** `ftb.sb711-final.2025` (`SB 711`, Ch. 231, Stats. 2025; `SB 1435`, Ch. 233, Stats. 2026)<br>**Structural / Unchanged-Baseline Forms (2025 FTB booklets/forms pending late-December 2026 FTB 540 Booklet & Schedule CA 2026):** `ftb.p540.2025`, `ftb.p1001.2025`, `ftb.blank.schca.2025`, `irs.p526.2025`, `irs.p936.2025`<br>**Federal Cross-References:** `irs.dft.f1040sa.2026`, `irs.p505.2026`, `irs.n-26-10.2026`, `irs.irb-26-29.2026`, `congress.pl119-21.2025`, [`f540-core.md`](f540-core.md), [`phase2-forms.md`](../us/phase2-forms.md) |
| Author | Antigravity (Subagent 1D), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year California resident (`ca.residency = "full_year_resident"`) Schedule CA (540) Part II Federal-to-CA Itemized Reconciliation for TY2026, covering both federal itemizers (`us.f1040.itemizes == true`) and CA-only itemizers (`us.f1040.itemizes == false`), including OBBBA (`P.L. 119-21`) nonconformity and TY2026 federal Schedule A line shifts (`us.scha.l8d`, `l11..l15`, `l16`, `l17a..l17k`, `l18`, `l19`). Retains explicit `Unsupported` boundary above TY2025 itemized deduction AGI phaseout thresholds (`$252,203 / $378,310 / $504,411`) pending late-December 2026 FTB indexing. |

---

## Release & Pre-Filing Readiness Note (Tax Year 2026)

1. **Conformity Baseline (`Jan 1, 2025` IRC Cutoff — `ftb.taxnews-2026-10.2026`; `ftb.whats-new.2026`; `ftb.sb711-final.2025`):**
   - `SB 711` (Ch. 231, Stats. 2025) and `SB 1435` (Ch. 233, Stats. 2026) updated California's specified IRC conformity date to **January 1, 2025** while preserving selective nonconformity to TCJA itemized deduction rules (`§ 11042(a)` SALT cap, `§ 11043` `$750k` mortgage debt limit / home equity suspension, `§ 11044(a)` personal casualty limitation, `§ 11045` `2%` miscellaneous deduction suspension, `§ 11050` wagering loss expansion, `§ 11023(a)` `60%` cash charitable limit; `ftb.sb711-final.2025`, pp. 7–9).
   - **Nonconformity to OBBBA (`P.L. 119-21`, enacted July 4, 2025):** Because `P.L. 119-21` was enacted after January 1, 2025, California does **not** conform to any OBBBA Schedule A itemized deduction changes:
     1. Federal TY2026 SALT cap (`$40,400 / $20,200` MFS phased down over `$505,000 / $252,500` MAGI to `$10,000 / $5,000`, `P.L. 119-21 § 70120`) — California excludes state/local income & sales taxes and allows uncapped real/personal/foreign property taxes.
     2. Permanent Mortgage Insurance Premiums (`us.scha.l8d`, `P.L. 119-21 § 70108`) — disallowed in full on Schedule CA Part II Line 8d Column B.
     3. `0.5%` AGI charitable floor (`IRC § 170(b)(1)(I)`, `P.L. 119-21 § 70425`) — not applicable in California (California tests `100%` of eligible current-year gifts against `50%/30%/20%` of federal AGI).
     4. `90%` wagering loss cap (`IRC § 165(d)(1)`, `P.L. 119-21 § 70114`) — California retains `100%` deductibility of non-CA-lottery wagering losses up to gambling winnings (`ftb.p1001.2025`, p. 25).
     5. Unfloored excess educator expenses (`us.scha.l17k`, `IRC § 67(b)(13),(g)`, `P.L. 119-21 § 70110(b)`) — disallowed from unfloored Line 16 (`Line 16, Column B`); qualifying employee educator expenses enter `2%`-floored miscellaneous deductions on Schedule CA Part II Line 19.
     6. `2/37` overall itemized limitation (`IRC § 68`, `P.L. 119-21 § 70111`, `us.scha.l18`) — excluded from Schedule CA Part II Columns A, which reconcile pre-`§ 68` federal Schedule A lines (`us.scha.l4, l7, l10, l15, l16, l17z`).
2. **Pre-Release 2026 FTB Booklet & `Info` / `Unsupported` Gates:**
   - **Structural Form Alignment (`Info` diagnostic):** Emit a non-blocking `Info` diagnostic whenever Schedule CA Part II is computed for TY2026, noting that Schedule CA (540) Part II line layout (`l1..l30`) is mapped from `ftb.blank.schca.2025` / `ftb.p540.2025` / `ftb.p1001.2025` pending late-December 2026 release of the 2026 `Form 540 Booklet` and `Schedule CA (540) (2026)`.
   - **Unpublished 2026 Phaseout Thresholds (`Unsupported` boundary):** `ftb.taxnews-2026-10.2026` does not yet publish the 2026 CCPI-indexed AGI phaseout thresholds for Schedule CA Part II Line 29 (`R&TC § 17077`). The engine **MUST emit `Unsupported`** whenever `ca.f540.l13` (`us.f1040.l11b`) exceeds the conservative TY2025 floor (`$252,203` single/mfs, `$378,310` hoh, `$504,411` mfj/qss; `ftb.p540.2025`, p. 68).
3. **Whole-Dollar Arithmetic:** All computations use `t4a_money::Money` / `Rate` (`Decimal` `ROUND_HALF_UP`, `$0.50` rounds up; `clippy::float_arithmetic` denied). Ratio in mortgage debt limit (`Pub 936 Table 1`) rounds to 3 decimal places (`us.scha.ws.mortgage.l14` pattern).

---

## Inputs

Consumes all [`f540-core.md`](f540-core.md) inputs plus TY2026 Federal Schedule A (`us.scha.*`) and California-specific itemized facts (`ca.itemized.*`, `ca.charity.*`):

### Federal Schedule A Nodes Consumed (`phase2-forms.md § 2`; `irs.dft.f1040sa.2026`)
- **Medical:** `us.scha.l1` (includes split-year `$0.205` H1 / `$0.235` H2 medical mileage), `us.scha.l2` (`= us.f1040.l11b`), `us.scha.l3`, `us.scha.l4`.
- **Taxes:** `us.scha.l5a` (state/local income or sales tax), `us.scha.l5b` (real estate tax), `us.scha.l5c` (personal property tax), `us.scha.l5d`, `us.scha.l5e` (capped at TY2026 `$40,400 / $20,200` phased down), `us.scha.l6` (foreign income / other tax), `us.scha.l7` (`l5e + l6`).
- **Interest:** `us.scha.l8a`, `us.scha.l8b`, `us.scha.l8c`, **`us.scha.l8d` (2026 MIP)**, `us.scha.l8e` (`l8a + l8b + l8c + l8d`), `us.scha.l9`, `us.scha.l10`; plus `us.scha.mortgage.{grandfathered_average,older_acquisition_average,newer_acquisition_average,interest_not_reported,points.*,is_eligible,has_nonacquisition_proceeds}` and `us.1098.*.box1`, `box6` for CA `$1,000,000 / $100,000` recomputation.
- **Charity (Shifted 2026 Lines):**
  - `us.scha.l11` (gross cash gifts), `us.scha.l12` (gross noncash gifts), **`us.scha.l13`** (current-year allowable after `0.5%` floor), **`us.scha.l14`** (prior-year carryover), **`us.scha.l15`** (total charity `l13 + l14`).
  - Per-bucket current-year gifts, floor, & federal allowed amounts (`scha.rs`): `us.scha.charity.<cat>.*.amount`, `*.benefits`, `*.is_noncash`, `us.scha.ws.charity.floor`, `us.scha.ws.charity.l6..l10` (gross buckets), and **`us.scha.ws.charity.<cat>.after_floor`** (for `<cat>` in `{cash_first, ordinary_first, ordinary_other, capital_gain_first, capital_gain_other}`, where `ordinary_other` is cash-only).
  - Prior-year federal carryovers (`2021..=2025` entering TY2026): `us.scha.charity.carryover.<n>.{amount,year,category}` / `us.scha.ws.charity_carryover.<cat>.<2021..=2025>.opening`.
- **Casualties & Other (Shifted 2026 Lines):**
  - **`us.scha.l16`** (disaster casualties — shifted from `l15`), **`us.scha.l17a`** (`90%` wagering losses), `us.scha.gambling_losses`, `us.scha.gambling_winnings`, `us.scha.l17b..l17j`, **`us.scha.l17k`** (excess educator expenses), **`us.scha.l17z`** (`sum(l17a..l17k)` — shifted from `l16`), **`us.scha.l18`** (post-`§ 68` federal total — excluded from Schedule CA Col A).

### California Itemized & Carryover Inputs (`t4a-ca-2025` `rules.rs`, `charity.rs`)
- `ca.itemized.medical_expenses`, `ca.hsa.medical_expenses`, `ca.itemized.property_taxes`, `ca.itemized.foreign_property_taxes`, `ca.itemized.mortgage_interest`, `ca.itemized.mortgage_eligibility_confirmed`, `ca.itemized.mortgage_interest_credit`, `ca.itemized.investment_interest`, `ca.itemized.investment_interest_difference`.
- `ca.itemized.employee_expenses`, `ca.itemized.tax_preparation_fees`, `ca.itemized.investment_fees`, `ca.itemized.gambling_losses`, `ca.itemized.ca_lottery_losses`, `ca.itemized.other_difference`, `ca.itemized.casualty_difference`, `ca.itemized.other_adjustments`.
- `ca.charity.carryover.<0..9>.{amount,year,category}` (`year in 2021..=2025`), `ca.charity.carryover.<cat>.<2021..=2025>`, `ca.charity.carryover_same_as_federal`, plus boundary flags `ca.charity.{college_access_credit_amount,athletic_seating_rights,rt_c_17275_4_disallowance,pre2002_foundation_stock_diff,qcc_carryover_expired_amount}`.
- `ca.spouse.itemizes`: Boolean (if `MFS` and spouse itemizes, `ca.schca.s2.l30 = ca.schca.s2.l29` even if `< $5,900`).

---

## Lines

### 1. TY2026 Federal Schedule A -> California Schedule CA (540) Part II Mapping

| Fed 2026 Line | CA Sch CA Line | Label | Column A (Federal) | Column B (Subtraction) | Column C (Addition) | Net CA / Citation |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `us.scha.l1..l4` | `ca.schca.s2.l1..l4` | Medical & dental | `us.scha.l1..l4` | `$0` | `max(0, ca.l4 - us.scha.l4)` | `ca.l4 = max(0, (ca_med ?? us.scha.l1) + hsa_med - round(0.075 * max(0, ca.f540.l13)))` (`ftb.p540.2025`, p. 66) |
| `us.scha.l5a` | `ca.schca.s2.l5a` | State/local income or sales tax | `us.scha.l5a` | **`us.scha.l5a`** | `$0` | `100%` disallowed (`R&TC § 17220`; `ftb.p540.2025`, p. 66) |
| `us.scha.l5b..l5d` | `ca.schca.s2.l5b..l5d` | Real estate / personal prop tax | `us.scha.l5b..l5d` | — | — | Transfers (`ftb.blank.schca.2025`, Side 5) |
| `us.scha.l5e` | `ca.schca.s2.l5e` | SALT cap reconciliation | `us.scha.l5e` | **`ca.schca.s2.l5a.b`** | **`max(0, us.scha.l5d - us.scha.l5e)`** | Net `l5e.a - l5e.b + l5e.c == us.scha.l5b + us.scha.l5c` (uncapped CA property tax; `ftb.p540.2025`, p. 66) |
| `us.scha.l6` | `ca.schca.s2.l6` | Other taxes | `us.scha.l6` | `us.scha.l6` (foreign inc / GST) | `ca.itemized.foreign_property_taxes` | `ca.l7 = (ca.itemized.property_taxes ?? (l5b + l5c)) + foreign_property_taxes` (`ftb.p540.2025`, p. 66) |
| `us.scha.l7` | `ca.schca.s2.l7` | Total taxes paid | `us.scha.l7` | `l5e.b + l6.b` | `l5e.c + l6.c` | Feeds `l17.{a,b,c}` (`ftb.blank.schca.2025`, Side 5) |
| `us.scha.l8a..l8c` | `ca.schca.s2.l8a..l8c` | Mortgage interest & points | `us.scha.l8a..l8c` | `max(0, fed_ex_mip - ca_mort)` | `max(0, ca_mort - fed_ex_mip) + mtg_credit` | CA `$1,000,000` acq + `$100,000` home equity (`$500k/$50k` MFS; `ftb.sb711-final.2025`, p. 8; `ftb.p540.2025`, p. 66) |
| **`us.scha.l8d`** | `ca.schca.s2.l8d` | **Mortgage insurance premiums (NEW 2026)** | **`us.scha.l8d`** | **`us.scha.l8d`** | `$0` | `100%` disallowed (`P.L. 119-21 § 70108` post-`2025-01-01` nonconformity; `ftb.taxnews-2026-10.2026`) |
| `us.scha.l8e` | `ca.schca.s2.l8e` | Total mortgage interest | `us.scha.l8e` | `l8d.b + l8abc.b` | `l8abc.c` | Net CA mortgage interest (`ftb.p540.2025`, p. 66) |
| `us.scha.l9` | `ca.schca.s2.l9` | Investment interest | `us.scha.l9` | `$0` | `$0` | `ca.itemized.investment_interest ?? us.scha.l9` (`Unsupported` if `investment_interest_difference`) |
| `us.scha.l10` | `ca.schca.s2.l10` | Total interest paid | `us.scha.l10` | `l8e.b` | `l8e.c` | Feeds `l17.{a,b,c}` (`ftb.blank.schca.2025`, Side 5) |
| `us.scha.l11` / `ws` | `ca.schca.s2.l11` | Cash charity (allowed fed vs CA) | `fed_cur_cash` *(see § 2)* | `max(0, l11.a - l11.ca)` | `max(0, l11.ca - l11.a)` | Removes `0.5%` floor (`§ 70425`); enforces `50%` CA cap (`ftb.p540.2025`, p. 66) |
| `us.scha.l12` / `ws` | `ca.schca.s2.l12` | Noncash charity (allowed fed vs CA) | `fed_cur_noncash` *(see § 2)* | `max(0, l12.a - l12.ca)` | `max(0, l12.ca - l12.a)` | Removes `0.5%` floor (`§ 70425`); `50%/30%/20%` CA caps (`ftb.p540.2025`, pp. 66–67) |
| **`us.scha.l14`** | `ca.schca.s2.l13` | Prior-year carryover *(shifted)* | **`us.scha.l14`** | `max(0, l13.a - l13.ca)` | `max(0, l13.ca - l13.a)` | CA 5-year FIFO ledger (`2021..=2025` into `2026`, `2021` expires; `ftb.p1001.2025`, p. 24) |
| **`us.scha.l15`** | `ca.schca.s2.l14` | Total charity *(shifted)* | **`us.scha.l15`** | `l11.b + l12.b + l13.b` | `l11.c + l12.c + l13.c` | Net `l14.a - l14.b + l14.c == l11.ca + l12.ca + l13.ca` |
| **`us.scha.l16`** | `ca.schca.s2.l15` | Casualty & theft losses *(shifted)* | **`us.scha.l16`** | `$0` | `$0` | `Unsupported` if `us.scha.l16 > $0` or `ca.itemized.casualty_difference != $0` (Form 4684) |
| **`us.scha.l17z`** | `ca.schca.s2.l16` | Other itemized *(shifted)* | **`us.scha.l17z`** | `us.scha.l17k + ca_lottery_losses` | `max(0, ca_gambling - us.scha.l17a)` | Restores `100%` non-lottery wagering (`§ 70114` nonconf.); removes `l17k` (`§ 70110(b)` nonconf.) |
| *(pre-`§ 68`)* | `ca.schca.s2.l17..l18` | Subtotal (pre-`§ 68` federal) | `l4.a + l7.a + l10.a + l14.a + l15.a + l16.a` | `sum(b)` | `sum(c)` | `l18 = l17.a - l17.b + l17.c` (automatically excludes `§ 68` `2/37` on `us.scha.l18`) |
| *(none)* | `ca.schca.s2.l19..l25` | `2%` Miscellaneous Deductions | — | — | — | `l22 = employee_expenses + tax_prep + investment_fees`; `l25 = max(0, l22 - round(0.02 * l13))` |
| *(none)* | `ca.schca.s2.l26..l28` | Total CA itemized pre-phaseout | — | — | — | `l28 = l18 + l25 + l27` (`Unsupported` if `ca.itemized.other_adjustments != 0`) |
| *(none)* | `ca.schca.s2.l29` | CA itemized limitation | — | — | — | `l28` if `ca.f540.l13 <= TY2025 floor`; **`Unsupported`** if above TY2025 floor |
| *(none)* | `ca.schca.s2.l30` | Allowable CA deduction -> `f540.l18` | — | — | — | `l29` if `MFS && ca.spouse.itemizes`; else `max(l29, ca.standard_deduction)` |

---

### 2. Detailed TY2026 Reconciliation Rules

#### 2A. Mortgage Interest (`$1,000,000 / $100,000`) and MIP (`Line 8d`) Disallowance
1. **MIP (`us.scha.l8d`):** California never conformed to `IRC § 163(h)(3)(E)` mortgage insurance premium deductions, and `P.L. 119-21 § 70108` (making MIP permanent starting TY2026) post-dates California's January 1, 2025 IRC conformity cutoff (`ftb.taxnews-2026-10.2026`). Therefore `ca.schca.s2.l8d.b = us.scha.l8d`.
2. **Acquisition & Home Equity Debt (`ca.schca.s2.l8a..l8c`):**
   - If `ca.itemized.mortgage_interest` is supplied directly, require `ca.itemized.mortgage_eligibility_confirmed == true` (else `Unsupported`) and set `ca_mort = ca.itemized.mortgage_interest`.
   - Otherwise, compute `ca_mort` from `us.scha.mortgage.*` / `us.1098.*` using California's pre-TCJA Pub 936 Table 1 debt limits (`ftb.sb711-final.2025`, p. 8; `ftb.p540.2025`, p. 66):
     - **Qualified Acquisition Debt Limit (`ca_acq_limit`):** **`$1,000,000`** (`$500,000` if `MFS`), covering both `older_acquisition_average` and `newer_acquisition_average` (plus `grandfathered_average`).
     - **Home Equity Debt Limit (`ca_he_limit`):** **`$100,000`** (`$50,000` if `MFS`) for non-acquisition home equity debt (which is `$0` federally under `IRC § 163(h)(3)(F)(i)(I)`). *(Implementation note: `t4a-fed-2026/src/rules/scha.rs` currently defines acquisition/grandfathered mortgage inputs plus `has_nonacquisition_proceeds`, not standalone `home_equity_average` / `home_equity_interest` inputs; Wave 3C must add CA/shared inputs `ca.itemized.home_equity_average` and `ca.itemized.home_equity_interest` or rely on `ca.itemized.mortgage_interest` + `mortgage_eligibility_confirmed`.)*
     - When average debt exceeds the CA limit, apply the Pub 936 Table 1 ratio rounded to 3 decimal places (`round3((grandfathered + min(acq_avg, max(0, ca_acq_limit - grandfathered)) + min(he_avg, ca_he_limit)) / total_avg)`).
     - Let `fed_mort_ex_mip = us.scha.l8a + us.scha.l8b + us.scha.l8c`. Then `ca.schca.s2.l8e.b = us.scha.l8d + max(0, fed_mort_ex_mip - ca_mort)` and `ca.schca.s2.l8e.c = max(0, ca_mort - fed_mort_ex_mip) + ca.itemized.mortgage_interest_credit`.

#### 2B. Charitable Gifts (`0.5%` Floor Removal, `50%` Cash Cap & `2021..=2025` -> `2026` FIFO Ledger)
1. **Federal Column A Alignment (`us.scha.l11..l15` Shift):**
   - Because TY2026 Federal Schedule A places **gross** cash/noncash gifts on `us.scha.l11`/`l12`, current-year allowable (after `0.5%` AGI floor and percentage limits) on `us.scha.l13`, prior-year carryover on `us.scha.l14`, and total charity on `us.scha.l15`:
     - `ca.schca.s2.l11.a = fed_cur_cash` (`us.scha.ws.charity.cash_first.after_floor + us.scha.ws.charity.ordinary_other.after_floor`, or `us.scha.l11` when federal `0.5%` floor `us.scha.ws.charity.floor` and percentage caps did not reduce `l11`/`l12`; note `l11.a + l12.a == us.scha.l13`).
     - `ca.schca.s2.l12.a = fed_cur_noncash` (`us.scha.ws.charity.ordinary_first.after_floor + us.scha.ws.charity.capital_gain_first.after_floor + us.scha.ws.charity.capital_gain_other.after_floor`).
     - `ca.schca.s2.l13.a = us.scha.l14` (prior-year federal carryover).
     - `ca.schca.s2.l14.a = l11.a + l12.a + l13.a` (equals `us.scha.l15`).
2. **California Current-Year & 5-Year FIFO Carryover (`2021..=2025` -> `2026` -> `2022..=2026`):**
   - California percentage caps use **`agi_ca_lim = max(0, ca.f540.l13)`** (`us.f1040.l11b`, federal AGI; `ftb.p540.2025`, p. 66; `ftb.p1001.2025`, p. 24):
     - `cap50 = round(0.50 * agi_ca_lim)`, `cap30 = round(0.30 * agi_ca_lim)`, `cap20 = round(0.20 * agi_ca_lim)`.
   - **No `0.5%` AGI floor:** Each bucket's current-year California contribution (`current_2026(cat)`) equals `100%` of eligible net gifts (`amount - benefits`), without subtracting `0.005 * AGI`.
   - Deduct current-year gifts before carryovers and absorb California opening carryovers **`2021..=2025`** oldest-year-first (FIFO) in strict category precedence: `cash_first (50%) -> ordinary_first (50%) -> ordinary_other (30%/50%) -> capital_gain_first (30%/50%) -> capital_gain_other (20%/30%/50%)` (identical to [`ca-charity-carryover.md`](../../2025/ca/ca-charity-carryover.md)).
   - Unabsorbed `2021` California carryovers expire permanently after TY2026 (`ca.schca.ws.charity_carryover.2021.expired`). Unabsorbed `2022..=2025` balances and any TY2026 California excess carry forward into TY2027 (`ca.schca.ws.charity_carryover.<cat>.carryforward_2027.<2022..=2026>`).
   - **Opening Balance Confirmation Guard:** If `us.scha.l14 > $0` (or federal carryovers `2021..=2025` exist) and neither `ca.charity.carryover.*` nor `ca.charity.carryover_same_as_federal == true` is supplied, emit **`Unsupported`** (prior `50%` vs `60%` cash cap can cause CA carryovers to diverge from federal).

#### 2C. Wagering Losses (`100%` vs. `90%`) & Excess Educator Expenses (`l17k`)
1. **Wagering Losses (`us.scha.l17a`):**
   - Federally, `us.scha.l17a = min(round(0.90 * us.scha.gambling_losses), us.scha.gambling_winnings)` (`P.L. 119-21 § 70114`).
   - California does **not** conform (`Jan 1, 2025` conformity cutoff; `ftb.sb711-final.2025`, p. 9; `ftb.p1001.2025`, p. 25): California allows **`100%`** of non-CA-lottery wagering losses up to gambling winnings (`ca_gambling = min(max(0, gross_losses - ca_lottery_losses), us.scha.gambling_winnings)`).
   - If `ca_gambling > us.scha.l17a`, enter `ca_gambling - us.scha.l17a` in `ca.schca.s2.l16.c`. Any `ca_lottery_losses` included in `us.scha.l17a` (or `ca_gambling < us.scha.l17a`) enters `ca.schca.s2.l16.b`.
2. **Excess Educator Expenses (`us.scha.l17k`):**
   - California does not conform to `P.L. 119-21 § 70110(b)` (`IRC § 67(b)(13),(g)`), nor to above-the-line educator expenses (`ftb.p1001.2025`, p. 21).
   - Enter **`us.scha.l17k` in `ca.schca.s2.l16.b`** (`100%` subtraction from unfloored Line 16). Qualifying unreimbursed employee educator expenses may be entered in `ca.itemized.employee_expenses` on Schedule CA Part II Line 19, subject to the `2%` federal-AGI floor (`ca.schca.s2.l24`).

#### 2D. `§ 68` Exclusion & Line 29 Phaseout Boundary
- Because Schedule CA Part II Columns A transfer `us.scha.l4, l7, l10, l15, l16, l17z` (before `us.scha.ws.sec68.reduction`), the federal `2/37` `§ 68` reduction never reduces California itemized deductions.
- **Line 29 (`ca.schca.s2.l29`) Conservative `Unsupported` Guard:**
  - If `ca.f540.l13 <= $252,203` (`single`/`mfs`), `$378,310` (`hoh`), or `$504,411` (`mfj`/`qss`): `ca.schca.s2.l29 = ca.schca.s2.l28`.
  - If `ca.f540.l13` exceeds the TY2025 threshold above: **emit `Unsupported`** pending late-December 2026 FTB publication of the 2026 CCPI-indexed `R&TC § 17077` itemized deduction phaseout thresholds (`ftb.taxnews-2026-10.2026`). *(Note: Once 2026 thresholds are published, protected Line 2 deductions in the Itemized Deductions Worksheet are `us.scha.l4 + ca.schca.s2.l9 + ca.schca.s2.l15 + ca_gambling`.)*

---

## Conditions and Edge Cases (Explicit `Unsupported` Boundaries)

1. **Federal AGI Above TY2025 Itemized Phaseout Floor (`ca.f540.l13 > $252,203 / $378,310 / $504,411`):** Emits `Unsupported` pending late-December 2026 FTB 2026 threshold publication.
2. **Unconfirmed Opening CA Charitable Carryover or Special Charity Regimes:** Unconfirmed opening carryover when `us.scha.l14 > $0`; QCCs / `qcc_carryover_expired_amount > $0`; `ca.charity.college_access_credit_amount > $0`; `ca.charity.athletic_seating_rights > $0`; `ca.charity.rt_c_17275_4_disallowance > $0`; `ca.charity.pre2002_foundation_stock_diff > $0`; noncash gifts `> $500` (Form 8283).
3. **Unresolved Federal/CA Itemized Differences:** `us.scha.l16 > $0` or `ca.itemized.casualty_difference != 0` (Form 4684); `us.scha.l17b..l17j > $0` (unless explicitly scoped); `us.scha.l17a > $0` without `us.scha.gambling_losses` / `gambling_winnings`; `ca.itemized.mortgage_interest` without `mortgage_eligibility_confirmed == true`; `ca.itemized.investment_interest_difference != 0` (FTB 3526); `ca.itemized.other_difference != 0`; `ca.itemized.other_adjustments != 0`; plus all [`f540-core.md`](f540-core.md) core boundaries (dependent std ded, `< $100k` Tax Table `Info` note, FTB 3514, FTB 3506, Form 540NR, Schedule P AMT, CA PDF export).

---

## Worked Examples (Become Tests)

All arithmetic below is verified using Python `Decimal` (`ROUND_HALF_UP`).

### Example 1: High-SALT Single Homeowner + `0.5%` Charity Floor + `90%` Wagering Cap + `l17k` Educator Move (`FAGI <= $252,203`)
- **Facts:** Single, age 40, full-year CA resident, not dependent, full-year health coverage. W-2 `$215,000` (`"CA"` `$12,000`), taxable interest `$5,000`, gambling winnings `$10,000` -> **`us.f1040.l11b (ca.f540.l13) = $230,000`** (`<= $252,203`). Federal itemizes (`us.f1040.itemizes = true`):
  - Medical `$8,000` (`7.5%` floor `$17,250` -> `us.scha.l4 = $0`).
  - Taxes: state income (`l5a`) `$12,000`, real estate (`l5b`) `$30,000`, personal property (`l5c`) `$1,500` -> `l5d = $43,500`, TY2026 SALT cap **`us.scha.l5e = $40,400`**.
  - Mortgage interest (`$600,000` acquisition loan): `us.scha.l8a = $24,000`, `l8d = $0` (`$230k` AGI phased out).
  - Cash charity: `$10,000` (`0.5%` floor `= $1,150` -> **`us.scha.l13 = us.scha.l15 = $8,850`**).
  - Gambling losses `$10,000` (`90%` cap -> **`us.scha.l17a = $9,000`**); excess educator expenses **`us.scha.l17k = $500`** (`us.scha.l17z = $9,500`; `ca.itemized.employee_expenses = $500`).
  - Federal pre-`§ 68` total `= $82,750` (`<= $640,600` -> `us.scha.l18 = $82,750`).
- **Schedule CA Part II & Form 540:**
  - `ca.schca.s2.l5a.b = $12,000`; `l5e.a = $40,400`, `l5e.b = $12,000`, `l5e.c = $3,100` -> `ca.schca.s2.l7 = $31,500`.
  - `ca.schca.s2.l10 = $24,000`.
  - `ca.schca.s2.l11.a = $8,850`, `l11.ca = $10,000`, **`l11.c = $1,150`** (`0.5%` floor restored) -> `ca.schca.s2.l14 = $10,000`.
  - `ca.schca.s2.l16.a = $9,500`, **`l16.b = $500`** (`l17k` removed), **`l16.c = $1,000`** (`100%` wagering restored) -> `ca.schca.s2.l16 = $10,000`.
  - `l17.a = $82,750`, `l17.b = $12,500`, `l17.c = $5,250` -> **`ca.schca.s2.l18 = $75,500`**.
  - `ca.schca.s2.l19 = $500`, `l24 = round(0.02 * $230,000) = $4,600` -> `l25 = $0`.
  - `l28 = $75,500`; `$230,000 <= $252,203` -> **`l29 = $75,500`**; `l30 = max($75,500, $5,900) = $75,500` -> **`ca.f540.l18 = $75,500`**.
  - **`ca.f540.l17 = $230,000`**, **`ca.f540.l19 = $154,500`**. Schedule X (`$75,197–$384,109`, `9.3%`): `$3,310.88 + 0.093 * ($154,500 - $75,197) = $10,686.059` -> **`ca.f540.l31 = $10,686`**. `l32 = $158`, `l33 = l64 = $10,528`. `l71 = $12,000`, **`ca.f540.l115 (Refund) = $1,472`** *(emits non-blocking `Info` note for TY2026 Schedule CA structure)*.

### Example 2: MFJ Homeowner with MIP (`l8d`) Nonconformity + `$1M / $100k` Mortgage Limits + HSA + Treasury Interest (`FAGI = $105,000`)
- **Facts:** MFJ, under 65, full-year health coverage. W-2 `$100,000` (box 12 `W` `$3,000`, `"CA"` `$4,500`), 1099-INT `$5,000` (box 3 Treasury `$1,000`) -> **`us.f1040.l11b (l13) = $105,000`**.
  - Federal Schedule A: medical `$10,000` (`7.5%` floor `$7,875` -> **`us.scha.l4 = $2,125`**); `ca.hsa.medical_expenses = $2,000`. Taxes: `l5a = $4,500`, `l5b = $12,000` -> `l5d = l5e = $16,500`.
  - Mortgage: post-2017 `$900,000` acquisition loan (`$45,000` interest; Fed `Pub 936` ratio `round3($750k/$900k) = 0.833` -> **`us.scha.l8a = $37,485`**); `$80,000` non-acquisition home equity loan (`$5,600` interest -> Fed `$0`); qualified MIP `$2,000` (`$105k - $100k = $5k` -> `5` steps $\times$ `10%` = `50%` phased out -> **`us.scha.l8d = $1,000`**) -> **`us.scha.l8e = $38,485`**.
- **Schedule CA & Form 540:**
  - Part I: `l1h.c = $3,000`, `l2b.b = $1,000` -> **`ca.f540.l17 (CA AGI) = $107,000`**.
  - Part II: **`l4 = $4,125`** (`l4.c = $2,000`); **`l7 = $12,000`** (`l5e.b = $4,500`); **`l8d.b = $1,000`** (MIP disallowed), CA mortgage (`$900k <= $1M` acq and `$80k <= $100k` home equity) `= $45,000 + $5,600 = $50,600` (`l8abc.c = $50,600 - $37,485 = $13,115`) -> **`ca.schca.s2.l10 = $50,600`**.
  - **`ca.schca.s2.l18 = l28 = l29 = l30 = $66,725`** (`> $11,800`; `$105k <= $504,411`). **`ca.f540.l19 = $107,000 - $66,725 = $40,275`** (`<= $100k` -> `Info` note). Schedule Y (`$22,912–$54,314`, `2.0%`): `$229.12 + 0.02 * ($40,275 - $22,912) = $576.38` -> **`l31 = $576`**, `l32 = $316`, **`l33 = l64 = $260`**. With `$1,500` `"CA"` withholding, `l115 = $1,240`.

### Example 3: Charitable `50%` Cash Cap + `2021` FIFO Expiration (Part 3A) and `§ 68` / TY2025 Phaseout `Unsupported` Boundary (Part 3B)
- **Part 3A (`Single`, `FAGI = CA AGI = $200,000 <= $252,203`):**
  - Current-year 2026 `cash_first = $110,000` (`55%` of `$200,000`), plus `2021` `cash_first` carryover `$4,000` (`carryover_same_as_federal = true`).
  - **Federal:** `0.5%` floor `= $1,000`; `60%` cap `= $120,000` -> `us.scha.l13 = $109,000`, `us.scha.l14 = $4,000` (`2021` absorbed), `us.scha.l15 = $113,000`.
  - **California:** `50%` cap `= $100,000` -> `l11.a = $109,000`, `l11.ca = $100,000`, **`l11.b = $9,000`**; `l13.a = $4,000`, `l13.ca = $0`, **`l13.b = $4,000`**; **`ca.schca.s2.l14 = $100,000`**. **`ca.schca.ws.charity_carryover.2021.expired = $4,000`** (unabsorbed `2021` expires after TY2026), and **`ca.schca.ws.charity_carryover.cash_first.carryforward_2027.2026 = $10,000`**.
- **Part 3B (`Single`, `FAGI = $745,000 > $252,203`, from [`phase2-forms.md`](../us/phase2-forms.md) Ex 2A):**
  - Federal Schedule A has `pre_sec68_total = $55,275`, `§ 68` reduction `= $2,988`, `us.scha.l18 = $52,287`.
  - Schedule CA Part II transfers pre-`§ 68` columns (`l17.a = $55,275`), adjusts `l5e.b = $48,000` (say `$48k` income tax, `$14k` real estate tax -> `l5e.a = $10k`, `l5e.b = $48k`, `l5e.c = $52k` -> `ca.l7 = $14,000`), restores `$3,725` `0.5%` charity floor (`l14 = $18,000`) and `$1,000` `90%` wagering cap (`l16 = $10,000`) -> `ca.schca.s2.l28 = $64,000` (excluding `§ 68`).
  - Because `ca.f540.l13 = $745,000 > $252,203` (TY2025 Single floor), **`ca.schca.s2.l29` emits `Unsupported`** pending late-December 2026 FTB 2026 indexed phaseout thresholds.

---

## Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| Federal Schedule A Inputs | `l8d` reserved; `l11..l14` charity; `l15` casualty; `l16` other; `l17` total | **`l8d` MIP; `l11..l15` charity (`0.5%` floor); `l16` casualty; `l17a..l17k/17z` other; `l18` (`§ 68` `2/37`)** | `irs.dft.f1040sa.2026`; `P.L. 119-21` |
| CA Conformity to OBBBA Itemized | SALT cap `$40k/$20k` | **Nonconforming to all OBBBA itemized changes** (`§ 70120` `$40,400/$20,200` SALT, `§ 70108` MIP, `§ 70425` `0.5%` floor, `§ 70114` `90%` wagering, `§ 70110` `l17k` educator, `§ 70111` `§ 68`) | `ftb.taxnews-2026-10.2026`; `ftb.sb711-final.2025` |
| CA 5-Year Charity FIFO Window | `2020..=2024` (`2020` expired) | **`2021..=2025` (`2021` expires)** -> `2022..=2026` to TY2027 | `ftb.p1001.2025`, p. 24; `charity.rs` |
| CA Itemized Phaseout Floor | `$252,203 / $378,310 / $504,411` | **`Unsupported` above TY2025 floor** pending late-Dec 2026 FTB indexing | `ftb.taxnews-2026-10.2026`; `ftb.p540.2025`, p. 68 |

---

## Open Questions

1. **Late-December 2026 FTB Release:** Confirm 2026 CCPI-indexed Schedule CA Part II Line 29 phaseout thresholds (`+3.4%` CCPI expected to raise `$252,203 / $378,310 / $504,411`, once published in late December 2026) and verify 2026 `Schedule CA (540)` line numbering against `irs.dft.f1040sa.2026` (`l8d`, `l11..l15`, `l16`, `l17a..l17z`).

---

## Verification log

- **Independent Verifier & Date:** Independent review (Subagent 2C, `2026-11-26`).
- **Source Cache & Registry Verification:** Ran `cargo xtask fetch-sources --filter ca-2026` (`5 source(s) verified`: `ftb.taxnews-2026-10.2026`, `ftb.f540es.2026`, `ftb.i540es.2026`, `ftb.whats-new.2026`, `ftb.sb711-final.2025`); cross-checked cached PDFs/HTMLs (`ftb.sb711-final.2025` pp. 7–9, `ftb.taxnews-2026-10.2026`, `ftb.whats-new.2026`, `ftb.p540.2025` pp. 66–68, `ftb.p1001.2025` pp. 21–25, `ftb.blank.schca.2025` Sides 5–6).
- **Cross-Crate Node ID Audit (`t4a-fed-2026` `scha.rs`, `t4a-ca-2026`, `t4a-ca-2025`):**
  - Verified exact Schedule A node IDs (`us.scha.l5e`, `l8d`, `l11..l15`, `l16`, `l17a`, `l17b..l17j`, `l17k`, `l17z`, `l18`, `us.scha.ws.pre_sec68_total`, `us.scha.ws.sec68.reduction`, `us.scha.ws.charity.floor`, `us.scha.ws.charity_carryover.<cat>.<y>.opening`).
  - **Discrepancies Found & Fixed:**
    1. Corrected non-existent `us.scha.ws.charity.<cat>.allowed` / `ordinary_other_cash.allowed` references in `Inputs` and `§ 2B` to the actual `crates/t4a-fed-2026/src/rules/scha.rs` nodes `us.scha.ws.charity.<cat>.after_floor` (`ordinary_other` is already cash-only).
    2. Flagged that `us.scha.mortgage.home_equity_average` and `home_equity_interest` do not yet exist in `t4a-fed-2026/src/rules/scha.rs`, instructing Wave 3C to add `ca.itemized.home_equity_average` / `home_equity_interest` (alongside `ca.itemized.mortgage_interest` + `mortgage_eligibility_confirmed`).
- **Arithmetic Verification:** Independently recomputed all 3 worked examples (`Example 1`, `Example 2`, `Example 3A`, `Example 3B`) using Python `Decimal` (`ROUND_HALF_UP`) against `crates/t4a-ca-2026/params.toml` and `phase2-forms.md` Example 2A — every figure verified exact.

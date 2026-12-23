# New York Form IT-201 Phase-2 Specification (IT-196, IT-225, IT-213, IT-215) — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Forms | `it196` (Itemized Deductions -> `ny.it201.l34`), `it225` (NYS Modifications -> `ny.it201.l23`, `l31`), `it213` (Empire State Child Credit -> `ny.it201.l63`), `it215` (NYS & NYC Earned Income Credit -> `ny.it201.l65`, `l70`) |
| Sources | **2026 Primary:** `nys.it2105i.2026`, `nys.escc.2026`, `nys.eic.2026`, `nys.eitc-params.2026`, `nys.n-26-1.2026`, `nys.itemized-info.2026`<br>**Structural / Unchanged-Baseline Forms (2025 NYS-DTF forms/instructions & statutory Tax Law pending 2026 IT-196/IT-225/IT-213/IT-215 releases):** `nys.it201i.2025`, `nys.blank.it196.2025`, `nys.it196i.2025`, `nys.blank.it225.2025`, `nys.it225i.2025`, `nys.blank.it213.2025`, `nys.it213i.2025`, `nys.blank.it215.2025`, `nys.it215i.2025`, `NY Tax Law §§ 606(c-1), 606(d), 612, 615, 1310(f)`<br>**Federal Cross-References:** `irs.dft.f1040sa.2026`, `congress.pl119-21.2025`, [`it201-core.md`](it201-core.md), [`phase2-forms.md`](../us/phase2-forms.md) |
| Author | Antigravity (Subagent 1D), 2026-11-26 |
| Verifier | verified (independent review, 2026-11-26) |
| Scope | Full-year New York State resident (`ny.residency = "full_year_resident"`) Form IT-201 Phase-2 extensions for TY2026: Form IT-196 itemized deductions (`NY Tax Law § 615`), Form IT-225 resident addition/subtraction modifications (including `nys.n-26-1.2026` OBBBA `§ 168(n)` & `§§ 174/174A` decoupling), Form IT-213 Empire State Child Credit (`$1,000` < age 4 / `$500` ages 4–16 for TY2026 under `nys.escc.2026`), and Form IT-215 NYS/NYC Earned Income Credit (`30%` rate & `$12,200` investment income cap under `nys.eitc-params.2026`). Retains explicit `Unsupported` guard on Form IT-196 when FAGI exceeds TY2025 Table 1 Pease thresholds (`$204,400 / $340,700 / $374,800 / $408,850`) and `NYAGI <= $1,000,000`, and retains `it201-core.md` boundaries for IT-214, IT-216, IT-272, IT-209, IT-203, IT-360.1, Y-203, MCTMT, and NY paper PDF export. |

---

## Release & Pre-Filing Readiness Note (Tax Year 2026)

1. **TY2026 Primary Source Updates Verified:**
   - **Empire State Child Credit (`Form IT-213`, `nys.escc.2026`, updated March 10, 2026):** Under `NY Tax Law § 606(c-1)` (L. 2025 ch. 59 Part C), the credit for qualifying children ages 4 through 16 steps up from `$330` in TY2025 to **`$500` in TY2026 and TY2027**, while children under age 4 remain **`$1,000`**. Phaseout thresholds (`$110,000` MFJ; `$75,000` Single/HOH/QSS; `$55,000` MFS) and rate (`$16.50` per `$1,000` = `1.65%`) are unchanged.
   - **Earned Income Credit (`Form IT-215`, `nys.eic.2026`, `nys.eitc-params.2026`, updated Sept. 24, 2026):** Confirms TY2026 NYS EIC remains **`30%`** of allowable federal EITC (`NY Tax Law § 606(d)`), reduced by household credit (`Worksheet B` + `l15`), and publishes the TY2026 investment income cap of **`$12,200`** (up from `$11,950` in TY2025).
   - **OBBBA (`P.L. 119-21`) Decoupling (`Form IT-225`, `nys.n-26-1.2026`, updated Aug. 3, 2026):** 2026–2027 NYS Budget decoupled NYS from federal `IRC § 168(n)` Qualified Production Property (`Form IT-398` + `Form IT-225` codes **`A-209` / `S-213`**) and `IRC §§ 174 / 174A` R&E expenditures (`Form IT-225` codes **`A-225`** and **`S-221` / `S-222`**), effective for tax years beginning on or after January 1, 2025.
   - **Itemized Deduction Decoupling (`Form IT-196`, `nys.itemized-info.2026`, updated March 20, 2026):** Confirms NYS retains pre-TCJA itemized rules (`10%` medical floor, no SALT cap, foreign real estate taxes, `$1M/$100k` mortgage limits, `2%` misc deductions, `100%` wagering losses up to winnings).
2. **Pre-Release `Info` & `Unsupported` Boundaries:**
   - **Non-blocking `Info` Diagnostic (`Form IT-196`, `Form IT-225`, `Form IT-213`, `Form IT-215`):** Emit an `Info` diagnostic whenever Phase-2 NY forms run prior to release of final 2026 NYS-DTF instructions (`IT-196-I (2026)`, `IT-225-I (2026)`, `IT-213-I (2026)`, `IT-215-I (2026)`).
   - **Unpublished 2026 Table 1 Pease Threshold Guard (`Form IT-196`, Line 40):** Because `IT-196-I` indexes the `Line 40` Table 1 Pease FAGI threshold annually (`$408,850` MFJ/QSS, `$374,800` HOH, `$340,700` Single, `$204,400` MFS in TY2025; `nys.it196i.2025`, p. 18), if `ny.it201.l19` exceeds the TY2025 Table 1 threshold AND `ny.it196.ws_l40.l3 > $0` AND `ny.it201.l33 <= $1,000,000`, the engine **MUST emit `Unsupported`** pending `IT-196-I (2026)`. *(When `NYAGI > $1,000,000`, `NY Tax Law § 615(g)(3)–(4)` Line 47 computes `50%` / `25%` of `ny.it196.l19` directly without using Line 40).*
   - **TY2026 Federal `0.5%` Charity Floor on `IT-196`:** `nys.itemized-info.2026` notes NY charity follows TY2025 federal rules; emit `Info` (or `Unsupported` if `us.scha.ws.charity.floor > $0` when claiming IT-196) pending `IT-196-I (2026)` confirmation — see § 1B below.
3. **Whole-Dollar Arithmetic:** Dollar lines round `ROUND_HALF_UP`; worksheet ratios (`ws_l40` Pease proration, Union Dues Addition K, Line 46 Worksheets 3–4, NYC EIC Rate Worksheet) round to **4 decimal places** (`ROUND_HALF_UP`).

---

## 1. Form IT-196 — New York Itemized Deductions (`NY Tax Law § 615`)

### 1A. Starting from TY2026 Federal Schedule A (`us.scha.*`)
Per `NY Tax Law § 615(a)` and `nys.itemized-info.2026`, New York allows itemization regardless of federal itemizing (`ny.deduction_choice == "itemized"` or `ny.it196.*` > NY standard deduction). Map TY2026 federal Schedule A inputs (`phase2-forms.md § 2`; `irs.dft.f1040sa.2026`) into Form IT-196 (`nys.it196i.2025`, pp. 2–21):

| IT-196 Line | Federal 2026 Source / Override | TY2026 NY Rule | Citation |
| :--- | :--- | :--- | :--- |
| `ny.it196.l1..l4` | `ny.it196.l1 ?? us.scha.l1`; `l2 = ny.it201.l19` | **`10%` FAGI floor:** `l3 = round(0.10 * max(0, l2))`; `l4 = max(0, l1 - l3)` (vs. fed `7.5%`) | `nys.it196i.2025`, p. 2; `NY Tax Law § 615` |
| `ny.it196.l5..l9` | `l5 = ny.it196.l5 ?? us.scha.l5a`; `l6 = ny.it196.l6 ?? us.scha.l5b`; `l7 = ny.it196.l7 ?? us.scha.l5c`; `l8 = foreign_re + foreign_inc + other` | **No SALT cap** (removes `$40,400 / $20,200` fed cap); foreign real estate tax allowed on `l8`; `l5` & `foreign_inc` subtracted back on **`l41` Sub A** | `nys.itemized-info.2026`; `nys.it196i.2025`, pp. 2, 19 |
| `ny.it196.l10..l15` | `l10..l12` from `us.scha.l8a..l8c` (recomputed under `$1M/$100k` pre-TCJA limits via `ny.it196.l10..l12` overrides or Wave 3C NY home-equity inputs, since `scha.rs` lacks standalone `home_equity_*` inputs); `l13` reserved; `l14 = us.scha.l9` | **`$1,000,000` acq + `$100,000` home equity** (`$500k/$50k` MFS). **Excludes `us.scha.l8d` MIP** (`P.L. 119-21 § 70108` not allowed) | `nys.itemized-info.2026`; `nys.it196i.2025`, pp. 2–3 |
| `ny.it196.l16..l19` | `l16 = ny.it196.l16 ?? fed_cash` (`us.scha.ws.charity.{cash_first,ordinary_other}.after_floor` / pre-floor `l10 + l7`); `l17 = ny.it196.l17 ?? fed_noncash` (`{ordinary_first,capital_gain_first,capital_gain_other}.after_floor` / `l9 + l8 + l6`); `l18 = ny.it196.l18 ?? us.scha.l14` | `l19 = l16 + l17 + l18`. See § 1B for `0.5%` floor handling | `nys.itemized-info.2026`; `nys.it196i.2025`, p. 3 |
| `ny.it196.l20` | `ny.it196.l20` | Non-disaster personal casualty/theft (`$100`/event + `10%` FAGI floor) | `nys.it196i.2025`, pp. 3–4 |
| `ny.it196.l21..l28` | `l21..l24` (`l21` includes unreimbursed employee expenses, e.g., union dues & educator expenses removed from `us.scha.l17k`); `l26 = l2` | **`2%` FAGI floor:** `l27 = round(0.02 * max(0, l26))`; `l28 = max(0, l25 - l27)`. Excludes unfloored `us.scha.l17k` | `nys.itemized-info.2026`; `nys.it196i.2025`, pp. 10–16 |
| `ny.it196.l29..l39` | `l29 = ny.it196.l29 ?? min(us.scha.gambling_losses, us.scha.gambling_winnings)`; `l31 = us.scha.l17e`; `l32 = us.scha.l17f`; `l34 = us.scha.l17h`; `l36 = us.scha.l17j` *(note: non-zero `us.scha.l17b..l17j` also trigger fed `Unsupported` in `scha.rs`; direct `ny.it196.l29..l38` inputs supported)* | **Restores `100%` wagering losses up to winnings** (`nys.itemized-info.2026`, overriding `90%` `§ 70114` cap on `us.scha.l17a`). `l39 = sum(l29..l38)` | `nys.itemized-info.2026`; `nys.it196i.2025`, pp. 16–18 |

### 1B. Adjustments, `§ 615(f)` Pease, and `§ 615(g)` High-Income Reductions (Lines 40–49)
1. **Federal `§ 68` Excluded & `0.5%` Charity Floor Note:**
   - Form IT-196 computes its own totals from `l4 + l9 + l15 + l19 + l20 + l28 + l39` (`ny.it196.ws_l40.l1`), so federal `§ 68` `2/37` cap (`us.scha.l18`) never affects NY itemized deductions.
   - For Gifts to Charity (`l16..l18`), `nys.itemized-info.2026` explicitly states *"computed using the federal rules that applied to tax year 2025"* (before `P.L. 119-21 § 70425` `0.5%` floor). Therefore, when deriving `ny.it196.l16..l18` from `us.scha.*`, compute using pre-`0.5%`-floor federal TY2025 rules (i.e., `60%` cash / `50% / 30% / 20%` limits without `0.5%` floor reduction), and emit a non-blocking `Info` note (or `Unsupported` if `us.scha.ws.charity.floor > $0` and NY statutory conformity is uncertain) pending `IT-196-I (2026)` confirmation.
2. **Line 40 (Pease Limitation, `NY Tax Law § 615(f)`):**
   - Protected deductions: `ws_l40.l2 = l4 + l14 + l16a + l20 + l29 + l30 + l37`; reducible `ws_l40.l3 = max(0, ws_l40.l1 - ws_l40.l2)`.
   - If `ny.it201.l19 <= TY2025 Table 1 floor` (`$204,400` MFS, `$340,700` Single, `$374,800` HOH, `$408,850` MFJ/QSS) or `ws_l40.l3 == $0`: **`ny.it196.l40 = ws_l40.l1`**.
   - If `ny.it201.l19 > TY2025 Table 1 floor` and `ws_l40.l3 > $0` and `ny.it201.l33 <= $1,000,000`: **emit `Unsupported`** pending `IT-196-I (2026)` Table 1 threshold indexing.
3. **Line 41 (Subtractions A–F) & Line 44 (Additions H–K):**
   - `Sub A = ny.it196.l5 + ny.it196.l8.foreign_income_taxes` (prorated via Worksheet 2 if Pease applied); `Sub B..F` (LTC premiums `sub.f_ltc_premiums` via Worksheet 1). `l42 = max(0, l40 - l41)`. `l43 = $0` (IT-203 only).
   - `Add K` (disallowed union dues addback under `§ 615(d)(5)`): if `l25 > 0`, `round(union_dues * (1 - round4(l28 / l25)))`; `l44 = add_h + add_i + add_j + add_k`; **`l45 = l42 + l43 + l44`**.
4. **Line 46 & Line 47 (`NY Tax Law § 615(g)` High-Income Itemized Reductions — Fixed Statutory Thresholds):**
   Let `NYAGI = ny.it201.l33` (`nys.it196i.2025`, pp. 20–21; `t4a-ny-2025/src/itemized.rs`):
   - **`NYAGI <= $100,000` (all statuses), or `<= $150,000` (`hoh`), or `<= $200,000` (`mfj`/`qss`):** `l46 = $0`, **`l47 = l45`**.
   - **Worksheet 3 (`base < NYAGI <= $475,000`, where `base = $100,000` `single`/`mfs`, `$150,000` `hoh`, `$200,000` `mfj`/`qss`):**
     `factor = round4(min(NYAGI - base, $50,000) / $50,000)`; `l46 = round(round(0.25 * l45) * factor)`; **`l47 = max(0, l45 - l46)`** *(reaches `25%` reduction by `$150k / $200k / $250k` through `$475k`)*.
   - **Worksheet 4 (`$475,000 < NYAGI <= $525,000`):**
     `factor = round4(min(NYAGI - $475,000, $50,000) / $50,000)`; `base25 = round(0.25 * l45)`; `l46 = base25 + round(base25 * factor)`; **`l47 = max(0, l45 - l46)`** *(phases from `25%` to `50%`)*.
   - **Flat `50%` (`$525,000 < NYAGI <= $1,000,000`):** `l46 = round(0.50 * l45)`; **`l47 = max(0, l45 - l46)`**.
   - **Millionaire Tier 1 (`$1,000,000 < NYAGI <= $10,000,000`):** `l46 = $0`; **`l47 = round(0.50 * ny.it196.l19)`** *(100% of non-charitable itemized deductions disallowed; independent of Line 40 Pease)*.
   - **Millionaire Tier 2 (`NYAGI > $10,000,000`):** `l46 = $0`; **`l47 = round(0.25 * ny.it196.l19)`**.
5. **Line 48 & Line 49 -> Form IT-201 Line 34 (`ny.it201.l34`):**
   - `ny.it196.l49 = ny.it196.l47 + ny.it196.l48` (college tuition itemized deduction `l48 = $0`; `Unsupported` if `> $0` pending `IT-272 (2026)`).
   - **Selection Rule (`NY Tax Law § 615` / `nys.it201i.2025`, p. 11):** If `mfs && ny.mfs_spouse_itemizes`: **`ny.it201.l34 = ny.it196.l49`** (mandatory itemization, even if `< $8,000`). Else if `ny.deduction_choice == "standard"` (`ny.it196.*` not elected): `ny.it201.l34 = std_ded` (`$3,100/$8,000/$16,050/$11,200`). Else: **`ny.it201.l34 = max(ny.it196.l49, std_ded)`**.

---

## 2. Form IT-225 — New York State Modifications (`NY Tax Law § 612`)

1. **Schedules A & B Line Flow (`nys.it225i.2025`, pp. 1–2; `t4a-ny-2025/src/modifications.rs`):**
   - **Schedule A Additions:** Part 1 individual (`l1a..l1g`, codes `A-###`, sum `l2` + `l3` = `l4`) + Part 2 entity (`l5a..l5g`, codes `EA-###`, sum `l6` + `l7` = `l8`) -> **`ny.it225.l9 = l4 + l8` -> `ny.it201.l23`**.
   - **Schedule B Subtractions:** Part 1 individual (`l10a..l10g`, codes `S-###`, sum `l11` + `l12` = `l13`) + Part 2 entity (`l14a..l14g`, codes `ES-###`, sum `l15` + `l16` = `l17`) -> **`ny.it225.l18 = l13 + l17` -> `ny.it201.l31`**.
   - **Dedicated IT-201 Line Exclusions (Error if entered on IT-225):** `A-103` (`l22`), `A-104` (`l21`), `A-113`/`EA-113` (`l20`), `S-103`/`S-104` (`l30`), `S-106`/`ES-106` (`l29`), `S-107`/`ES-107` (`l26`), `S-125`/`ES-125` (`l28`).
2. **TY2026 OBBBA (`P.L. 119-21`) Decoupling Additions & Subtractions (`nys.n-26-1.2026`):**
   - **Qualified Production Property Depreciation (`IRC § 168(n)`, `P.L. 119-21 § 70307`):**
     - NY does **not** conform (`nys.n-26-1.2026`). Add back 100% of federal `§ 168(n)` accelerated depreciation (`us.f4562.l14d`, `us.f4562.{schc,sche}.{0..2}.l14d`, `us.f4562.direct.l14d` and corresponding `.l19k`) via **`A-209`** (computed on Form IT-398 Part 1) and subtract regular `IRC § 167` depreciation via **`S-213`** (auto-triggering `Unsupported` if any `us.f4562.*.l14d > 0 || l19k > 0` without explicit `A-209`/`S-213` values).
   - **Research & Experimental (R&E) Expenditures (`IRC §§ 174, 174A`, `P.L. 119-21 § 70302`):**
     - NY decoupled under the 2026–2027 NYS Budget (`nys.n-26-1.2026`). Add back full federal R&E deduction via NEW addition code **`A-225`** (`"A-225"` / `"EA-225"` added to valid code catalog), and subtract 60-month NY amortization for post-`2024-12-31` expenditures via NEW subtraction code **`S-221`** (`"S-221"` / `"ES-221"`), or pre-`2025` `§ 174` amortization via **`S-222`** (`"S-222"` / `"ES-222"`).
   - **Below-AGI OBBBA Deductions (`§ 170(p)`, Schedule 1-A, `§ 199A` QBID):** Deducted below `us.f1040.l11b` (`ny.it201.l19`), so they never reduce NYAGI (`it201-core.md`) and require no IT-225 addback (note `A-120` applies only if pass-through/fiduciary QBI reduced FAGI).
   - **Common Resident Codes Supported:** All 112 distinct TY2025 modification numbers in `t4a-ny-2025/modifications_params.toml` (`nys.it225i.2025`, pp. 4–7: `48` individual `A-###` + `EA-901` = `49` additions; `62` individual `S-###` + `ES-901` = `63` subtractions, plus entity `EA-###`/`ES-###`) **plus** `A-225`, `S-221`, `S-222` (`nys.n-26-1.2026`), including `A-101` (`§ 125` NYC flex), `A-102`, `A-209`/`S-213` (`§ 168(k)` / `§ 168(n)` bonus/QPP), `S-118`/`S-119` (military pay), `S-136` (post-2018 alimony), `S-142`/`S-144` (student loan forgiveness), `S-210` (MACRS), etc.

---

## 3. Form IT-213 — 2026 Empire State Child Credit (`NY Tax Law § 606(c-1)` -> `ny.it201.l63`)

Per **`nys.escc.2026`** (NYS-DTF, updated March 10, 2026; L. 2025 ch. 59 Part C, `NY Tax Law § 606(c-1)`):

| Line ID | Label | TY2026 Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `ny.it213.l1` | Qualifying children under age 4 | Count of qualifying children with `age_dec31 < 4` (as of `2026-12-31`; valid SSN or ITIN required for filer & child) | integer | `nys.escc.2026`; `nys.it213i.2025`, p. 1 |
| `ny.it213.l2` | Under-4 tentative credit | `ny.it213.l1 * $1,000` | dollars | `nys.escc.2026` |
| `ny.it213.l3` | Qualifying children ages 4–16 | Count of qualifying children with `4 <= age_dec31 <= 16` | integer | `nys.escc.2026`; `nys.it213i.2025`, p. 1 |
| `ny.it213.l4` | **UPDATED 2026:** Ages 4–16 credit | **`ny.it213.l3 * $500`** *(stepped up from `$330` in TY2025 to **`$500`** for TY2026 & TY2027)* | dollars | `nys.escc.2026`; `NY Tax Law § 606(c-1)` |
| `ny.it213.l5` | Tentative credit | `ny.it213.l2 + ny.it213.l4` | dollars | `nys.it213i.2025`, p. 1 |
| `ny.it213.l6` | Rounded-down FAGI | `0` if `ny.it201.l19 <= 0`; else `floor(ny.it201.l19 / 1,000) * 1,000` | dollars | `nys.it213i.2025`, p. 1 |
| `ny.it213.l7` | Excess over threshold | `max(0, l6 - thresh)`, where `thresh = $110,000` (`mfj`), `$75,000` (`single`/`hoh`/`qss`), `$55,000` (`mfs`) | dollars | `nys.escc.2026`; `nys.it213i.2025`, p. 1 |
| `ny.it213.l8` | Phaseout reduction | `round(l7 * 0.0165)` (`$16.50` per `$1,000` excess) | dollars | `nys.escc.2026`; `nys.it213i.2025`, p. 1 |
| `ny.it213.l9` | **Empire State child credit** | `max(0, l5 - l8)` (fully refundable; `-> ny.it201.l63`) | dollars | `nys.escc.2026`; `nys.it201i.2025`, p. 19 |

---

## 4. Form IT-215 — 2026 NYS & NYC Earned Income Credit (`NY Tax Law §§ 606(d), 1310(f)` -> `ny.it201.l65`, `l70`)

Per **`nys.eic.2026`**, **`nys.eitc-params.2026`** (updated Sept. 24, 2026), and `nys.it215i.2025`:

1. **Eligibility & TY2026 Investment Income Cap (`ny.it215.l1`, `l2`):**
   - Must claim federal EIC (`us.f1040.l27a > $0`), have valid SSNs by due date (incl. extensions), and **NOT** claim Noncustodial Parent EIC (Form IT-209 `ny.it201.l66` remains `Unsupported`).
   - **UPDATED 2026 Investment Income Cap (`nys.eitc-params.2026`):** `ny.it215.l2 = true` (disqualified) if federal investment income (`us.eic.investment_income`, or `us.f1040.l2a + l2b + l3b + max(0, l7a)`) exceeds **`$12,200`** (up from `$11,950` in TY2025).
2. **NYS Earned Income Credit (`ny.it215.l10..l16 -> ny.it201.l65`, `NY Tax Law § 606(d)`):**
   - `ny.it215.l10 = us.f1040.l27a` (2026 federal EITC maxes: `$664` / `$4,427` / `$7,316` / `$8,231` for `0/1/2/3+` children; `nys.eitc-params.2026`).
   - `ny.it215.l11 = 0.30` (**`30%`**); **`ny.it215.l12 = round(0.30 * l10)`** (2026 maxes: `$199` / `$1,328` / `$2,195` / `$2,469`).
   - **Household Credit Reduction (`Worksheet B` & `Lines 13–15`):** Under `NY Tax Law § 606(d)(2)` (`nys.it215i.2025`, pp. 1–2), the EIC is reduced only by the portion of the NYS Household Credit (`ny.it201.l40`) actually used against NYS tax before credits:
     - `ny.it215.wsb.l5 = ny.it215.l13 = max(0, ny.it201.l39 - (it112r + accum_dist_credit))` *(where `it112r = $0` in full-year core; `Unsupported` if `> 0`)*.
     - `ny.it215.l14 = ny.it201.l40`.
     - `ny.it215.l15 = min(ny.it215.l13, ny.it215.l14)`.
     - **`ny.it215.l16 = max(0, ny.it215.l12 - ny.it215.l15)` -> `ny.it201.l65`** (100% refundable for full-year residents; `nys.eic.2026`).
3. **NYC Earned Income Credit (`ny.it215.l27 -> ny.it201.l70`, `NY Tax Law § 1310(f)`):**
   - Full-year NYC residents (`ny.nyc.full_year_resident == true`) compute **`round(us.f1040.l27a * nyc_rate)`** via Worksheet C (`nys.it215i.2025`, pp. 2–3), where `nyc_rate` phases from **`30%`** (`NYAGI < $5,000`) down to **`10%`** (`NYAGI >= $42,500`) in `$2,500` transition bands (`$4,999`, `$14,999`, `$19,999`, `$39,999` subtrahends, slope `0.00002`, rounded to 4 decimal places). Flows to **`ny.it201.l70`**.

---

## Conditions and Edge Cases (Explicit `Unsupported` Boundaries)

1. **Unpublished 2026 `IT-196-I` Table 1 Pease Threshold (`Line 40`):** Whenever `ny.it201.l19` exceeds the TY2025 Table 1 threshold (`$204,400` MFS, `$340,700` Single, `$374,800` HOH, `$408,850` MFJ/QSS) AND `ws_l40.l3 > $0` AND `ny.it201.l33 <= $1,000,000`, emit **`Unsupported`**.
2. **TY2026 Federal `0.5%` Charity Floor Uncertainty:** If `us.scha.ws.charity.floor > $0` when electing Form IT-196, emit an `Info` (or `Unsupported` if NY statutory conformity is challenged) pending `IT-196-I (2026)`.
3. **Form IT-225 & IT-215/213 Out-of-Scope Items:** `ny.it196.l48 > $0` (IT-272 college tuition itemized deduction), `ny.it215.wsb.resident_credit > $0` (IT-112-R), Form IT-209 noncustodial parent EIC (`l66`), Form IT-398 auto-computation when `us.f4562.*.l14d / l19k > $0` without explicit `A-209`/`S-213`, plus all [`it201-core.md`](it201-core.md) core boundaries (IT-214, IT-216, IT-272, IT-203, IT-360.1, Y-203, MCTMT, NY paper PDF export).

---

## Worked Examples (Become Tests)

All arithmetic below is verified using Python `Decimal` (`ROUND_HALF_UP`).

### Example 1: Form IT-196 (`25%` `§ 615(g)` Phase-In) + Form IT-225 (`A-225` / `S-221` R&E Decoupling) + IT-213 Phaseout (`$0`)
- **Facts:** MFJ, 1 qualifying child (age 6 -> `l36 = $1,000`), outside NYC/Yonkers. `ny.it201.l19 (FAGI) = $210,000` (`<= $408,850` Pease floor), `"NY"` withholding `$9,500`.
  - **IT-225:** R&E federal deduction addback **`A-225` = `$20,000`** (`ny.it201.l23`), 60-month NY R&E subtraction **`S-221` = `$2,000`** (`ny.it201.l31`) -> **`ny.it201.l33 (NYAGI) = $228,000`**.
  - **IT-196:** Medical `$25,000` (`10%` floor `$21,000` -> `l4 = $4,000`); Taxes: state income (`l5a`) `$11,000`, real estate (`l6`) `$18,000` (`l9 = $29,000`); Mortgage (`$800k` loan `<= $1M`, `l10`) `$32,000`; Cash charity (`l16`) `$6,000` -> `l40 = $71,000`. Subtraction A (`l41`) `= $11,000` -> `l42 = l45 = $60,000`.
- **Lines:**
  - **IT-196 `Line 46` Worksheet 3 (`NYAGI = $228,000`, `MFJ` base `$200,000`):** `factor = round4(($228,000 - $200,000) / $50,000) = 0.5600`; `25% * $60,000 = $15,000`; **`l46 = round($15,000 * 0.5600) = $8,400`** -> **`l47 = l49 = $51,600`** (`> $16,050` std ded -> **`ny.it201.l34 = $51,600`**, `Info` note).
  - **`ny.it201.l38 (TI) = $228,000 - $51,600 - $1,000 = $175,400`**.
  - **2026 Worksheet 2 (`NYAGI = $228,000`, `TI = $175,400`):** `l3 = $8,391 + 0.0590 * ($175,400 - $161,550) = $9,208.15`; `ratio = round4(min($66,450, $50,000) / $50,000) = 1.0000`; **`ny.it201.l39 = l46 = l62 = round($9,208.15 + $333 + $807) = $10,348`**.
  - **Form IT-213:** Child age 6 -> `$500`; phaseout `round(($210,000 - $110,000) * 0.0165) = $1,650` -> **`ny.it201.l63 = $0`**. `l76 = $9,500`, **`ny.it201.l80 (Owed) = $848`**.

### Example 2: Form IT-196 Millionaire Rule (`NYAGI > $1,000,000` -> `50%` of Charity; `> $10,000,000` -> `25%` of Charity)
- **Facts:** Single, `FAGI = NYAGI = $2,500,000`. Real estate tax (`l6`) `$45,000`, mortgage interest (`l10`) `$30,000`, cash charity (`l16 = l19`) `$80,000`.
- **Lines:** Under `NY Tax Law § 615(g)(3)`, `NYAGI in ($1,000,000, $10,000,000]` -> `ny.it196.l46 = $0`, **`ny.it196.l47 = l49 = round(0.50 * $80,000) = $40,000`** (all `$75,000` of real estate tax & mortgage interest disallowed; independent of `Line 40` Pease).
- **Sub-Check (`NYAGI = $12,000,000 > $10,000,000`):** Under `NY Tax Law § 615(g)(4)`, **`ny.it196.l47 = l49 = round(0.25 * $80,000) = $20,000`**.

### Example 3: Full-Year NYC Family — Form IT-213 (`$1,000` + `$500` TY2026) & Form IT-215 (`30%` NYS EIC - Household Credit + `15%` NYC EIC)
- **Facts:** MFJ, full-year NYC resident, 2 qualifying children (ages 2 and 8 on `2026-12-31`), standard deduction (`$16,050`), dependent exemptions (`$2,000`). W-2 wages `$28,000` (`"NY"` `$400`, `"NYC"` `$200`), federal EIC (`us.f1040.l27a`) `$5,900`, investment income `$200` (`<= $12,200`).
- **IT-201 & Credits:**
  - `l19 = l33 = $28,000`; `l34 = $16,050`, `l36 = $2,000`, **`l38 = l47 = $9,950`** (`< $65k` -> `Info` note).
  - **NYS Tax (`l39`):** `round($9,950 * 0.0390) = $388`. **NYS Household Credit (`l40`, Table 2, 4 indiv, `$28k`):** `$40 + $5 * 3 = $55` (`Info` note). `l44 = l46 = $333`.
  - **NYC Tax (`l47a`):** `round($9,950 * 0.03078) = $306`; `l48 = $0` (`$28k > $22.5k`); `l49 = l58 = $306`. **`l61 = l62 = $639`**.
  - **NYC School Tax Credits:** **`l69 = $125`**, **`l69a = round($9,950 * 0.00171) = $17`**.
  - **Form IT-213 (`l63`):** `1 * $1,000` (age 2) + **`1 * $500`** (age 8, TY2026 rate!) = **`$1,500`** (`$28k <= $110k` -> `$0` phaseout) -> **`ny.it201.l63 = $1,500`**.
  - **Form IT-215 (`l65` & `l70`):**
    - Tentative NYS EIC (`l12`): `round(0.30 * $5,900) = $1,770`.
    - Household credit reduction (`l15`): `min(wsb.l5=$388, l40=$55) = $55`.
    - Allowable NYS EIC (`l16`): `$1,770 - $55 = $1,715` -> **`ny.it201.l65 = $1,715`**.
    - NYC EIC (`l27`, `NYAGI = $28,000` in `[$22,500, $40,000)` -> `15%`): `round(0.15 * $5,900) = $885` -> **`ny.it201.l70 = $885`**.
  - **Total Payments & Credits (`l76`):** `$1,500 + $1,715 + $125 + $17 + $885 + $400 + $200 = $4,842`. **`ny.it201.l78b (Refund) = $4,842 - $639 = $4,203`**.

### Example 4: Form IT-196 Pease `Unsupported` Boundary (`FAGI = $360,000`) & Form IT-213 Phaseout (`FAGI = $95,400`)
- **Part 4A (`IT-196` Pease Boundary):** Single, `FAGI = NYAGI = $360,000` (`> $340,700` TY2025 Single Table 1 floor and `<= $1,000,000`), real estate tax `$15,000` (`ws_l40.l3 > $0`). **`ny.it196.l40` emits `Unsupported`** pending `IT-196-I (2026)` Table 1 Pease threshold indexing.
- **Part 4B (`IT-213` Phaseout):** Single, 1 child age 2, `FAGI = $95,400`. `l5 = $1,000`, `l6 = $95,000`, `l7 = $95,000 - $75,000 = $20,000`, `l8 = round($20,000 * 0.0165) = $330` -> **`ny.it213.l9 = $670` (`-> ny.it201.l63`)**.

---

## Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| Empire State Child Credit (Ages 4–16) | `$330` (`$1,000` < age 4) | **`$500`** (`$1,000` < age 4; L. 2025 ch. 59 Part C) | `nys.escc.2026`; `NY Tax Law § 606(c-1)` |
| EITC Investment Income Cap | `$11,950` | **`$12,200`** (`30%` NYS EIC rate unchanged) | `nys.eitc-params.2026`; `nys.eic.2026` |
| Form IT-225 OBBBA Decoupling | Added in 2026–27 Budget retroactively | **`A-209`/`S-213` (`§ 168(n)` QPP via IT-398); `A-225`/`S-221`/`S-222` (`§§ 174/174A` R&E)** | `nys.n-26-1.2026` |
| Form IT-196 Federal Schedule A Mapping | 2025 Schedule A | **Adapts shifted `l11..l15`, `l16`, `l17a..l17z`; excludes `l8d` MIP, `l17k`, `§ 68`, `90%` wagering** | `nys.itemized-info.2026`; `irs.dft.f1040sa.2026` |

---

## Open Questions

1. **Pending 2026 NYS-DTF Forms & Instructions:** `Form IT-196 (2026)` / `IT-196-I (2026)` (confirming indexed Table 1 Pease thresholds and explicit treatment of federal `0.5%` charity floor), `Form IT-225 (2026)` / `IT-225-I (2026)` (confirming whether any enacted 2026–27 NY budget tipped-wage or overtime subtraction applies), `Form IT-213 (2026)`, and `Form IT-215 (2026)`.

---

## Verification log

- **Independent Verifier & Date:** Independent review (Subagent 2C, `2026-11-26`).
- **Source Cache & Registry Verification:** Ran `cargo xtask fetch-sources --filter ny-2026` (`9 source(s) verified`: `nys.it2105i.2026`, `nys.nys50-nys.2026`, `nys.nys50-nyc.2026`, `nys.nys50-y.2026`, `nys.escc.2026`, `nys.eic.2026`, `nys.eitc-params.2026`, `nys.n-26-1.2026`, `nys.itemized-info.2026`); cross-checked cached HTMLs/PDFs (`nys.escc.2026`, `nys.eic.2026`, `nys.eitc-params.2026`, `nys.n-26-1.2026`, `nys.itemized-info.2026`, `nys.it196i.2025` pp. 2–3, 18–21, `nys.it213i.2025` pp. 1–2, `nys.it215i.2025` pp. 1–3).
- **Cross-Crate Node ID Audit (`t4a-fed-2026`, `t4a-ny-2026`, `t4a-ny-2025`):**
  - Confirmed `us.f1040.l27a` (`crates/t4a-fed-2026/src/rules/f1040.rs:726`), `us.eic.investment_income`, `us.f4562.*.l14d` / `.l19k` (`f4562.rs`), `us.scha.l17e..l17j` / `l17k` (`scha.rs`), `ny.it196.*`, `ny.it213.*`, and `ny.it215.*`.
  - **Clarifications & Fixes Applied:**
    1. Added explicit `t4a-fed-2026/src/rules/scha.rs` charity node IDs (`us.scha.ws.charity.<cat>.after_floor` and pre-floor `l6..l10`) to `ny.it196.l16..l18`, and noted Wave 3C's need for NY home-equity debt inputs (or `ny.it196.l10..l12` overrides) since `scha.rs` lacks standalone `home_equity_*` inputs.
    2. Noted `us.scha.l17b..l17j` emit federal `Unsupported` in `scha.rs` if non-zero (`ny.it196.l29..l38` accept direct NY inputs), expanded exact `us.f4562.<prefix>.{l14d,l19k}` node paths for `§ 168(n)` (`A-209`/`S-213`), and documented exact IT-225 code counts (`48` individual `A-###` + `EA-901`, `62` individual `S-###` + `ES-901` = `112` distinct modification numbers).
- **Arithmetic Verification:** Independently recomputed all 4 worked examples (`Example 1`, `Example 2`, `Example 3`, `Example 4A`, `Example 4B`) using Python `Decimal` (`ROUND_HALF_UP`) against `crates/t4a-ny-2026/params.toml` (including Worksheet 2, Household Credit Table 2, NYC Tax, and NYC School Tax Credit) — every figure verified exact.

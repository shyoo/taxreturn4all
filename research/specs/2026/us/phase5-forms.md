# Federal Phase-5 Forms & Rules Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `phase5-forms`: `f1116` Multi-Basket (`section_951a`, `branch`) & AMT Foreign Tax Credit (`f1116.amt.*` -> `f6251` Line 8 / `IRC § 59(a)`), and `f4797` (Sales of Business Property, Parts I–III core -> `us.schd.l11`, `us.schd.l19` Unrecaptured `§ 1250` Gain, and `us.sch1.l4`) |
| Sources | **2026 Drafts & Statutes:** `irs.dft.f1116.2026`, `irs.dft.i1116.2026`, `irs.dft.f6251.2026`, `irs.dft.i6251.2026`, `irs.dft.f4797.2026`, `irs.dft.f1040sd.2026`, `irs.dft.f1040s1.2026`, `irs.dft.f1040s3.2026`, `irs.rp-25-32.2025`, `congress.pl119-21.2025`, `congress.usc26.2026`<br>**2025 Structural Baseline References:** `irs.f4797.2025`, `irs.i4797.2025` (live `i4797--dft.pdf` still serves 2025), `irs.i1040sd.2025` (live `i1040sd--dft.pdf` still serves 2025), `irs.i6251.2025`, `irs.p514.2025`, `irs.p544.2025` |
| Author | Antigravity (Subagent), 2026-11-26 |
| Verifier | Antigravity (Independent Verifier), 2026-11-26 |
| Status | **Status**: verified (independent review, 2026-11-26) |
| Scope | partially supported (Phase-5 Federal TY2026 rules specified against pinned 2026 drafts, `P.L. 119-21`, `IRC`, and 2025 baseline instructions; explicit `Unsupported` boundaries documented below) |

---

## Pre-Release, Numbering & Rounding Conventions

1. **Primary Authority Coverage:**
   - **Form 1116 Multi-Basket (`section_951a`, `branch`):** Draft **`irs.dft.f1116.2026`** (Created 7/1/26) and draft **`irs.dft.i1116.2026`** (Sep 28, 2026) reflect `P.L. 119-21` renaming of `§ 951A` from GILTI to **Net CFC Tested Income (`NCTI`)** (`§ 70323`, repealing QBAI/NDTIR), the new **`10%` disallowance (`IRC § 960(d)(4)`)** on foreign withholding taxes paid on distributions of previously taxed `§ 951A` earnings (`Part II` columns `(p)(1)/(u)(1)` & PTEP group codes, `§ 70312`), and **`IRC § 904(b)(5)`** (`§ 70311`), which prohibits allocating interest expense, R&E expenditures, or non-directly-allocable deductions to `§ 951A` NCTI.
   - **AMT Form 1116 & Form 6251 Line 8:** Draft **`irs.dft.f6251.2026`** (Created 5/26/26) and draft **`irs.dft.i6251.2026`** (Nov 19, 2026) update `Form 6251` for `P.L. 119-21 § 70107` (`$90,100 / $140,200 / $70,100` exemptions, `50%` phaseout above `$500k / $1M`, `26%/28%` breakpoint `$244,500 / $122,250 MFS`) and Line 8 AMTFTC (`IRC § 59(a)(1)–(3)`).
   - **Form 4797 & Schedule D:** **CRITICAL TY2026 RENUMBERING:** Draft **`irs.dft.f4797.2026`** (Created 10/1/26) inserts new livestock lines **Line 7** (Part I) and **Line 18** (Part II) and a **Line 27 Qualified Production Property (`§ 168(n)(5)`) checkbox** (Part III). As a result, compared to `irs.f4797.2025` / `irs.i4797.2025`, **all downstream Form 4797 line numbers shift in TY2026**: `l7..l9 -> l8..l10` (Part I), `l10..l17 -> l11..l19` & `l18a/l18b -> l20a/l20b` (Part II), `l19..l32 -> l21..l34` (Part III), and `l33..l35 -> l35..l37` (Part IV). Because `i4797--dft.pdf` and `i1040sd--dft.pdf` still serve 2025 text, structural rules cite `irs.i4797.2025` and `irs.i1040sd.2025` mapped to `irs.dft.f4797.2026` line IDs.
2. **Whole-Dollar & Rational Arithmetic:** All computations use exact `t4a_money::Money` / `Rate` (`Decimal`, `ROUND_HALF_UP`, `$0.50` rounds up; `clippy::float_arithmetic` denied). Form 1116 `l3f` and `l19` ratios round to **4 decimal places** (`ROUND_HALF_UP`, clamped to `[0, 1]`, per `irs.dft.i1116.2026`, pp. 21, 29).

---

## 1. Form 1116 Multi-Basket (`section_951a`, `branch`) & AMT FTC (`f6251.l8`)

### 1A. Category `section_951a` (`§ 904(d)(1)(A)`) & Category `branch` (`§ 904(d)(1)(B)`)

Extends `crates/t4a-fed-2026/src/rules/f1116.rs` (`CATS` expanded from `["passive", "general"]` to `["section_951a", "branch", "passive", "general"]`, preserving existing `passive` and `general` node IDs and logic).

#### Inputs (`us.f1116.<cat>.*` for `cat in {section_951a, branch}`)

Same per-basket & per-country (`A, B, C`) input pattern as `passive` / `general` (`f1116.rs` lines 171–208), replacing the wildcard `Unsupported` guards on `us.f1116.section_951a.*` and `us.f1116.branch.*`:
- `us.f1116.<cat>.{gross_foreign_income, l1a_input, l1b, l2_input, l3a_override, l3b_override, other_deductions_3b, l4b_input, apportioned_other_interest, interest_asset_ratio, l5_input, foreign_losses, tax_paid, l8_input, l10_input, l12_input, tax_reductions, l13_input, l16_input, foreign_qualified_dividends, foreign_capital_gain_net, foreign_qdcg_confirmed_zero}`
- `us.f1116.<cat>.country.{A,B,C}.{name, gross_income, tax_paid, definitely_related_deductions}`
- Additional `section_951a` PTEP / `§ 962` / `§ 250` inputs:
  - `us.f1116.section_951a.ptep_post_062825_tax_paid` (`Money`, gross foreign withholding tax paid/accrued on distributions of post-June 28, 2025 `§ 951A(a)` PTEP in Part II cols `(p)(1)/(u)(1)` with group code `PO951A` / `RPO951A`, subject to `10%` disallowance under `IRC § 960(d)(4)`)
  - `us.f1116.section_951a.elects_sec962` (`Bool`, `§ 962` corporate-rate election -> Form 1118 `Unsupported`)
  - `us.f1116.section_951a.sec250_deduction` (`Money`, `§ 250(a)(1)(B)` deduction -> `Unsupported` unless `§ 962` / Form 1118)
  - `us.sch1.l8o` (`Money`, optional Form 8992 `§ 951A(a)` NCTI inclusion reported on Schedule 1 Line 8o; if `us.f1116.section_951a` gross inputs are `$0`, `us.sch1.l8o > $0` should populate or validate against `section_951a.l1a`)

#### Statutory & Form Rules by Basket

| Basket | Line / Rule | TY2026 Formula / Rule | Rounding | Primary Citation |
| :--- | :--- | :--- | :--- | :--- |
| **`§ 904(j)` Gate** | `us.f1116.direct_election_applied` | **`false`** whenever `has_category_activity(c, "section_951a")` OR `has_category_activity(c, "branch")` (in addition to existing `general` / `passive` / `elect_full_form` checks). Direct election applies strictly to passive qualified statement income | bool | `irs.dft.i1116.2026`, pp. 2–3; `congress.usc26.2026 § 904(j)` |
| **`section_951a` (`a`)** | `us.f1116.section_951a.l1a` | `gross_foreign_income + l1a_input + sum(country.{A..C}.gross_income)`. Represents `§ 951A(a)` Net CFC Tested Income (`NCTI`, QBAI/NDTIR repealed). Country-by-country breakdown not required (`Line i = "951A"` per `i1116` p. 19; `country.A` or basket-level accepted) | dollars | `irs.dft.f1116.2026`, Box a, Line 1a; `irs.dft.i1116.2026`, pp. 2, 7, 19; `P.L. 119-21 § 70323`; `IRC § 951A` |
| **`section_951a` (`a`)** | `us.f1116.section_951a.l2` | `l2_input + sum(country.{A..C}.definitely_related_deductions)`. Only deductions **directly allocable** to `section_951a` income (`§ 904(b)(5)(C)`). (`sec250_deduction > $0` or `elects_sec962 == true` -> `Unsupported`) | dollars | `congress.pl119-21.2025 § 70311`, p. 132; `congress.usc26.2026 § 904(b)(5)(A),(C)` |
| **`section_951a` (`a`)** | `us.f1116.section_951a.l3a..l3g` | **`l3g = $0`** (`l3a = l3b = l3c = $0`, `l3d = l1a`, `l3e = worldwide gross`, `l3f = min(1, round_4(l3d / l3e))`). Under `IRC § 904(b)(5)(C)`, non-directly-allocable deductions (standard deduction / itemized deductions / Sch 1 adjustments) are allocated **exclusively to U.S.-source income**, never to `section_951a` | dollars | `congress.pl119-21.2025 § 70311`, p. 132; `congress.usc26.2026 § 904(b)(5)(C)` |
| **`section_951a` (`a`)** | `us.f1116.section_951a.l4a`, `l4b` | **`l4a = $0`**, **`l4b = $0`** regardless of whether `total_gross_foreign_income > $5,000`. Under `IRC § 904(b)(5)(B)`, **no** interest expense (or R&E expenditure) is allocated or apportioned to `section_951a` income *(if `l4b_input > $0` or `apportioned_other_interest > $0`, emit blocking **`Error`**)* | dollars | `congress.pl119-21.2025 § 70311`, p. 132; `congress.usc26.2026 § 904(b)(5)(B)` |
| **`section_951a` (`a`)** | `us.f1116.section_951a.l8`, `l9` | `(tax_paid + l8_input + sum(country.{A..C}.tax_paid)).non_negative() + round(0.90 * ptep_post_062825_tax_paid)`. Under `IRC § 960(d)(4)` (`P.L. 119-21 § 70312(b)`), **`10%`** of withholding taxes on distributions of post-6/28/2025 `§ 951A` PTEP is **disallowed** (`90%` creditable in cols `(p)(1)/(u)(1)`). Individual `§ 962` deemed-paid taxes require Form 1118 (`Unsupported`) | dollars | `irs.dft.f1116.2026`, p. 2 Part II; `irs.dft.i1116.2026`, pp. 4, 22; `P.L. 119-21 § 70312(b)`; `IRC § 960(d)(4)` |
| **`section_951a` (`a`)** | **`us.f1116.section_951a.l10`** | **`$0` always** (`No foreign tax carryovers or carrybacks are allowed` under `IRC § 904(c)` last sentence). If `section_951a.l10_input > $0`, emit blocking `Error` (`§ 904(c)` prohibits carrybacks/carryovers for `§ 951A` income). Any unused excess `max(0, l14 - l23)` expires unused (carryforward = `$0`) | dollars | `irs.dft.f1116.2026`, p. 2 Line 10; `irs.dft.i1116.2026`, p. 21; `congress.usc26.2026 § 904(c)` |
| **`section_951a` (`a`)** | `us.f1116.section_951a.l11..l24` | Standard Part III: `l11 = l9`, `l14 = max(0, l11 - l12)`, `l15 = l7`, `l17 = max(0, l15 + l16)`, `l19 = min(1, round_4(l17 / l18))`, `l21 = round(l20 * l19)`, `l23 = l21` (`l22 = $0`), **`l24 = min(l14, l23)`** -> **`us.f1116.l25`** | dollars | `irs.dft.f1116.2026`, pp. 2–3 |
| **`branch` (`b`)** | `us.f1116.branch.l1a..l24` | Business profits attributable to foreign QBUs (`§ 989(a)`), excl. passive category income. Uses **standard** Form 1116 Parts I–III rules (same formula structure as `general`/`passive`: `l2`, `l3a..l3g` with `§ 68` scaling if applicable, `l4a`/`l4b` interest apportionment when `total_gross_foreign_income > $5,000`, `l8..l14`, `l15..l24`), and **allows** standard `1-yr back / 10-yr forward` `§ 904(c)` carryovers (`l10_input > $0` remains `Unsupported` in core scope). **`l24` -> `us.f1116.l26`** | dollars | `irs.dft.f1116.2026`, Box b, Lines 1a–26; `irs.dft.i1116.2026`, pp. 7, 19–28; `IRC § 904(d)(1)(B),(d)(2)(J)` |
| **Total Gross Foreign** | `us.f1116.total_gross_foreign_income` | Sum of `l1a` across **all four** active baskets: `section_951a + branch + passive + general` (`$5,000` interest exemption test on `l4a`/`l4b` applies to total foreign gross income across all baskets; when `> $5,000`, `branch`, `passive`, and `general` apportion interest, while `section_951a` stays `$0` under `§ 904(b)(5)(B)`) | dollars | `irs.dft.i1116.2026`, p. 21; `IRC § 904(b)(5)(B)` |
| **Part IV Summary** | `us.f1116.l25..l35` | **`l25 = section_951a.l24`**; **`l26 = branch.l24`**; **`l27 = passive.l24`**; **`l28 = general.l24`**; `l29 = l30 = l31 = $0`; `l32 = sum(l25..l31)`; `l33 = min(l20, l32)`; `l34 = $0`; **`l35 = l33`** -> **`us.sch3.l1`** | dollars | `irs.dft.f1116.2026`, p. 3, Lines 25–35; `irs.dft.i1116.2026`, p. 28 |

---

### 1B. AMT Form 1116 (`us.f1116.amt.*`) & Form 6251 Line 8 (`IRC § 59(a)`)

Per `congress.usc26.2026 § 59(a)(1)–(3)` and `irs.dft.i6251.2026` (pp. 10–12, *Line 8—Alternative Minimum Tax Foreign Tax Credit (AMTFTC)*):

#### Pre-FTC Gate, `§ 904(j)` Pass-Through, and Former `§ 59(a)(2)` Note
1. **No 90% AMTFTC Cap:** Former `IRC § 59(a)(2)` (which capped AMTFTC at 90% of pre-credit TMT) was repealed by the American Jobs Creation Act of 2004 (`P.L. 108-357 § 421`). Current **`IRC § 59(a)(2)`** defines `"pre-credit tentative minimum tax"` (`us.f6251.l7`). Thus AMTFTC may offset up to **100%** of `us.f6251.l7`, limited only by `IRC § 904` (applied using AMT amounts or the `§ 59(a)(3)` simplified election).
2. **Threshold Gate (`irs.dft.i6251.2026`, p. 10):** Compute regular tax FTC (`us.sch3.l1`) and `us.f6251.l10` (`max(0, f1040.l16 + sch2.l1z - sch3.l1)`).
   - If **`us.f6251.l10 >= us.f6251.l7`** (no AMT before FTC): set **`us.f6251.l8 = $0`** (`l9 = l7`, `l11 = $0`), unless `us.amt.track_unused_amtftc == true` (unsupported carryover tracking).
   - If **`us.f6251.l10 < us.f6251.l7`**:
     - **If `us.f1116.direct_election_applied == true` (`§ 904(j)`):** Per `irs.dft.i6251.2026` pp. 10–11, **`us.f6251.l8 = us.sch3.l1`** (unless explicit `us.amt.foreign_tax_credit` override is supplied). No AMTFTC carryback or carryforward is permitted (`i6251` p. 12).
     - **Otherwise (Full AMT Form 1116 or `§ 59(a)(3)` Simplified Election):** Evaluate `us.f1116.amt.*` across active baskets `cat in {section_951a, branch, passive, general}` and set **`us.f6251.l8 = us.f1116.amt.l35`** (or explicit `us.amt.foreign_tax_credit` if explicitly supplied by the user).

#### Inputs (`us.f6251.*`, `us.f1116.amt.*`)
- `us.f6251.amt_ftc_simplified` (`Bool`, default `false`): Elects **`IRC § 59(a)(3)` Simplified Limitation Election** (must be elected in first post-1997 AMTFTC year; irrevocable without IRS consent).
- `us.f1116.amt.gross_worldwide_income` (`Money`, optional AMT worldwide gross income override for `amt.<cat>.l3e`).
- `us.f1116.amt.<cat>.{gross_foreign_income, l1a_input, l2_input, l3a_override, l3b_override, l4b_input, l8_input, l10_input, l12_input, l13_input, l16_input, foreign_qualified_dividends, foreign_capital_gain_net}` (all optional; default from regular Form 1116 / AMT rules below).

#### AMT Form 1116 Lines (`us.f1116.amt.<cat>.*` and Summary `us.f1116.amt.*`)

| Line ID | Label / Role | Formula / Rule (`§ 59(a)(1)` Full vs `§ 59(a)(3)` Simplified) | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- |
| `us.f1116.amt.<cat>.l1a` | AMT foreign gross income | If `amt_ftc_simplified`: skipped (`$0`). Else defaults to `us.f1116.<cat>.l1a` (or explicit `amt.<cat>.gross_foreign_income + amt.<cat>.l1a_input` when AMT basis/depreciation differs) | dollars | `irs.dft.i6251.2026`, p. 11 Step 2 |
| `us.f1116.amt.<cat>.l2` | AMT definitely related deductions | If `amt_ftc_simplified`: skipped. Else defaults to `us.f1116.<cat>.l2` (or `amt.<cat>.l2_input` override) | dollars | `irs.dft.i6251.2026`, p. 11 Step 2 |
| `us.f1116.amt.<cat>.l3a` | AMT certain itemized deductions | If `amt_ftc_simplified` OR `cat == section_951a`: **`$0`**. Else if `!us.f1040.itemizes`: **`$0`** (`§ 56(b)(1)(D)` standard deduction disallowed for AMT). Else: **`us.scha.l4`** (medical expenses **only**; state/local sales, real estate, and personal property taxes are disallowed for AMT under `§ 56(b)(1)(A)(ii)`, and **no `§ 68` scaling** applies under `§ 56(b)(1)(E)`) | dollars | `irs.dft.i6251.2026`, p. 11 Step 2; `congress.usc26.2026 §§ 56(b)(1)(A)(ii),(D),(E), 59(a)(1)(B)` |
| `us.f1116.amt.<cat>.l3b` | AMT other deductions | If `amt_ftc_simplified` OR `cat == section_951a`: **`$0`**. Else: `(us.sch1.l26 - us.sch1.l21).non_negative() + (us.scha.l15 + us.scha.l17z if itemizes else us.f1040.charity_non_itemizer) + extra_3b`, with **no `§ 68` scaling** (`§ 56(b)(1)(E)`; `§ 170(p)` non-itemizer charity is allowed in `f6251.l1b` and not added back) | dollars | `irs.dft.i6251.2026`, pp. 2–3, 11 Step 2; `congress.usc26.2026 § 56(b)(1)(D),(E)` |
| `us.f1116.amt.<cat>.l3e` | AMT worldwide gross income | If `!amt.gross_worldwide_income.is_absent()`: override; else `(regular.l3e + us.f6251.l2b + us.f6251.l2g + us.f6251.l2i).non_negative()` (excludes taxable tax refunds included in `f1040.l9` via negative `l2b`, and adds PAB tax-exempt interest `l2g` and ISO bargain element `l2i`; non-zero `us.amt.adjustment2c` or `us.amt.other_adjustments` -> `Unsupported` without override) | dollars | `irs.dft.i6251.2026`, pp. 2, 11 Step 2; `congress.usc26.2026 § 59(a)(1)(B)` |
| `us.f1116.amt.<cat>.l3f`, `l3g` | AMT gross ratio & apportioned deductions | If `amt_ftc_simplified` OR `cat == section_951a`: `l3g = $0`. Else `l3f = min(1, round_4(l3d / l3e))`, `l3g = round((l3a + l3b) * l3f)` | exact / dollars | `irs.dft.i6251.2026`, p. 11 Step 2; `IRC § 904(b)(5)(C)` |
| `us.f1116.amt.<cat>.l4a`, `l4b` | AMT interest apportionment | If `amt_ftc_simplified` OR `cat == section_951a` OR `amt_total_gross_foreign <= $5,000`: **`$0`**. Else `l4a = round(us.scha.l8e * l3f)` (unscaled by `§ 68` if itemizing); `l4b` uses AMT investment interest (`us.scha.l9 + us.amt.adjustment2c`) + `us.sch1.l21` + `us.sch1a.l30` apportioned by `interest_asset_ratio` (or `amt.<cat>.l4b_input`) | dollars | `irs.dft.i6251.2026`, p. 11 Step 2; `IRC § 904(b)(5)(B)` |
| `us.f1116.amt.<cat>.l6`, `l7` | AMT deductions & foreign taxable | `l6 = l2 + l3g + l4a + l4b + l5`; `l7 = l1a - l6` (skipped if `amt_ftc_simplified`) | dollars | `irs.dft.i6251.2026`, p. 11 Step 2 |
| `us.f1116.amt.<cat>.l8..l14` | AMT creditable taxes | Defaults to regular `us.f1116.<cat>.l8` (or `amt.<cat>.l8_input` override); `l10 = $0` (`section_951a` prohibited; other baskets `Unsupported` if `amt.<cat>.l10_input > 0`); `l12 = amt.<cat>.l12_input` (defaults to regular `l12`); `l14 = max(0, l11 - l12)` | dollars | `irs.dft.i6251.2026`, p. 12 Step 3 |
| `us.f1116.amt.<cat>.l15..l17` | AMT net foreign taxable income | **If `amt_ftc_simplified == true` (`§ 59(a)(3)`):** skip `l15..l16`, set **`l17 = us.f1116.<cat>.l17`** (regular Form 1116 Line 17). **Else:** `l15 = l7` (`Unsupported` if `< 0`), `l16 = amt.<cat>.l16_input` (`Unsupported` if `!= 0`), `l17 = max(0, l15 + l16)` | dollars | `irs.dft.i6251.2026`, p. 12 Step 3 & Simplified Limitation Election; `IRC § 59(a)(3)(A)` |
| **`us.f1116.amt.l18`** | **AMT worldwide taxable income** | **`us.f6251.l4.non_negative()`** (AMTI, incl. `§ 55(d)(2)` MFS addback; `AMT Worksheet for Line 18` required if `f6251 Part III` lowers tax and AMT QDCG exception does not apply -> `Unsupported` gate) | dollars | `irs.dft.i6251.2026`, p. 12 Step 4 |
| `us.f1116.amt.<cat>.l19` | AMT foreign-to-AMTI ratio | If `l17 <= $0 || amt.l18 <= $0`: `0`; else **`min(1, round_4(l17 / amt.l18))`** *(automatically enforces `IRC § 59(a)(3)(A)(ii)(I)` cap at entire AMTI)* | 4-dec rate | `irs.dft.i6251.2026`, p. 12 Step 5; `IRC § 59(a)(3)(A)(ii)` |
| **`us.f1116.amt.l20`** | **Pre-credit tentative minimum tax** | **`us.f6251.l7`** (`IRC § 59(a)(1)(A), (a)(2)`) | dollars | `irs.dft.i6251.2026`, p. 12 Step 5; `IRC § 59(a)(1)(A),(a)(2)` |
| `us.f1116.amt.<cat>.l21..l24` | AMT basket limitation & credit | `l21 = round(amt.l20 * l19)`; `l22 = $0`; `l23 = l21`; **`l24 = min(l14, l23)`** | dollars | `irs.dft.i6251.2026`, p. 12 Step 5 |
| **`us.f1116.amt.l25..l35`** | **AMT Part IV summary -> `us.f6251.l8`** | `l25 = amt.section_951a.l24`, `l26 = amt.branch.l24`, `l27 = amt.passive.l24`, `l28 = amt.general.l24`, `l32 = l25 + l26 + l27 + l28`, `l33 = min(amt.l20, l32)`, `amt.l34 = us.f1116.l34` (`Unsupported` if `> $0`), **`l35 = max(0, l33 - amt.l34)`** -> **`us.f6251.l8`** (when `f6251.l10 < f6251.l7` and not `§ 904(j)`) | dollars | `irs.dft.i6251.2026`, p. 12 Step 6; `irs.dft.f6251.2026`, Line 8 |

#### Cycle-Free Graph / DAG Verification (`f1116` vs `f6251`)

In `crates/t4a-fed-2026/src/rules/f1116.rs` (line 352, 424), `us.f1116.supported_scope` currently reads `us.f6251.l7` to emit `Unsupported` when `l7 > $0`. To avoid any dependency cycle when implementing Phase 5:
1. **Remove `us.f6251.l7` from `us.f1116.supported_scope`** (regular `f1116` no longer rejects AMT; AMT FTC is now computed!).
2. **Keep regular Form 1116 strictly independent of `f6251.l8..l11` and `sch2.l2`:** `us.f1116.l20` reads `us.f1040.l16 + us.sch2.l1z` (never `us.sch2.l2` or `us.f1040.l17`).
3. **Keep `f6251.l1a..l7` strictly independent of `sch3.l1` and `f1116.*`:** `us.f6251.l7` depends only on `f6251.l6`, `f1040.l3a`, `schd.l15/16/19`, `qdcgt`, and `schd.ws.tax`.
4. **Move AMT-FTC unsupported checks to `us.f6251.amt_ftc_supported_scope`**, read solely by `us.f6251.l8`.
5. **Resulting Strict Topological Order (Acyclic):**
   `f1040.l16` -> `f1116.*` (regular) -> `us.sch3.l1` -> `us.f6251.l10` -> `us.f1116.amt.*` (reads `f6251.l4`, `f6251.l7`, and if simplified `f1116.<cat>.l17`) -> `us.f6251.l8` -> `us.f6251.l9` -> `us.f6251.l11` -> `us.sch2.l2` -> `us.sch2.l3` -> `us.f1040.l17` -> `us.f1040.l18` -> `us.f1040.l22`.

---

### 1C. Form 1116 Multi-Basket & AMTFTC `Unsupported` Boundaries

1. **`IRC § 962` Corporate-Rate Election / `§ 250` Deduction / `§ 960(c)`:** Any `us.f1116.section_951a.elects_sec962 == true`, `sec250_deduction > $0`, or `§ 960(c)` `l22 > $0` requires Form 1118 / specialized `§ 960` schedules (`Unsupported`).
2. **Remaining Non-Core Baskets & Schedules:** Categories `e` (`§ 901(j)` sanctioned), `f` (treaty-resourced), `g` (lump-sum Form 4972); Schedule B carryovers/carrybacks (`l10 > $0` on `branch`/`passive`/`general`/AMT, while `section_951a.l10_input > $0` emits a statutory **`Error`**); Schedule C redeterminations; Form 7204 contested taxes; `HTKO` (`l13 != $0`, including AMT `28%` high-taxed re-testing); `§ 904(b)(6)` inventory rule (`line_i_inventory_sourcing`); Form 2555 interaction; `l15 < $0` or `l16 != $0` (OFL/SLL/ODL/U.S. loss recapture); `§ 909` / `§ 901(m)` / `l34 > $0` boycott.
3. **AMT QDCG Differential (`IRC § 59(a)(1)(B)` & `§ 904(b)(2)(B)`, `irs.dft.i6251.2026`, pp. 11–12):** When `f6251.l10 < f6251.l7`, Form 6251 Part III reduced TMT (`l38 < l39`), `f6251.l17 > $0`, and the taxpayer has AMT foreign qualified dividends or AMT foreign capital gains/losses (`amt.<cat>.foreign_*` or regular `foreign_*`), emit **`Unsupported`** unless **both** AMT adjustment-exception tests hold: (a) AMT `foreign_qualified_dividends + foreign_capital_gain_net < $20,000` AND (b) `us.f6251.l17 <= $244,500` (`$122,250` if `MFS`). *(Note: `us.f6251.l17` should be exposed as a derived node in `f6251.rs` for this check!)*
4. **AMT Adjustments Affecting `amt.l3e` or Asset Basis (`us.amt.adjustment2c`, `us.amt.other_adjustments`):** If `f6251` has non-zero `us.amt.adjustment2c` (without `amt.<cat>.l4b_input`) or non-zero `us.amt.other_adjustments` (representing depreciation, property-disposition, ATNOL, passive, or other AMT adjustments) without explicit `amt.gross_worldwide_income` / `amt.<cat>.l1a_input` overrides, emit `Unsupported` in `us.f6251.amt_ftc_supported_scope` when `l10 < l7` and foreign taxes are claimed.
5. **Regular Form 1116 `§ 68` Multi-Line Apportionment:** Existing `f1116.rs` gate (`nonzero_lines > 1` on `scha.ws.sec68.reduction`) applies to regular `branch`, `passive`, `general` (NOT to `section_951a` where `l3g = l4a = $0`, and NOT to AMT Form 1116 where `§ 68` is inapplicable).

---

## 2. Form 4797 — Sales of Business Property (Parts I–III Core)

### 2A. Inputs, Asset Classification & TY2026 Renumbering (`irs.dft.f4797.2026`)

#### Inputs (`us.f4797.*`)
- Return-level:
  - `us.f4797.nonrecaptured_1231_prior_5yr` (`Money >= $0`, Form 4797 Line 9; net `§ 1231` losses deducted in the 5 preceding tax years `2021..=2025` not yet recaptured)
  - `us.f4797.l1a_1099_proceeds` (`Money`, optional 1099-B/1099-S proceeds override), `us.f4797.l1b_partial_macrs_gain`, `us.f4797.l1c_partial_macrs_loss`
  - Out-of-scope pass-ins (for explicit `Unsupported` guards): `us.f4797.l3_input` (Form 4684 Part I), `us.f4797.l4_input` (Form 6252 Part I), `us.f4797.l5_input` (Form 8824 Part I), `us.f4797.l7_input` (livestock Part I), `us.f4797.l15_input` (Form 4684 Part II), `us.f4797.l16_input` (Form 6252 Part II), `us.f4797.l17_input` (Form 8824 Part II), `us.f4797.l18_input` (livestock Part II), `us.f4797.l20a_input` (Form 4684 l35(b)(ii)), `us.f4797.has_k1_1231_or_179` (`Bool`), `us.f4797.has_mtm_475f` (`Bool`), `us.f4797.part4.*` (`§§ 179/280F(b)(2)` drop `<= 50%`).
- Per-property sale records **`us.f4797.sale.<n>.*`** (`n = 0, 1, ...`, sorted numerically):
  - `description` (`Text`)
  - `date_acquired` (`Date` or text `"INHERITED"`), `date_sold` (`Date`, in TY2026)
  - `held_over_1_year` (`Bool`; if absent and valid `date_acquired` & `date_sold` given, derived as `date_sold > date_acquired + 1 year` per `i4797` p. 6; `"INHERITED"` defaults to `true` under `§ 1223(9)`)
  - `property_type` (`Enum`: `sec1245` | `sec1250` | `nondepreciable_1231` | `ordinary` | `sec1252` | `sec1254` | `sec1255`; defaults to `sec1245` if depreciation `> 0` and not real property, or `nondepreciable_1231` if depreciation `== 0` and `held_over_1_year`)
  - `gross_sales_price` (`Money`)
  - `cost_basis` (`Money`), `improvements` (`Money`, default `$0`), `expense_of_sale` (`Money`, default `$0`) — note `cost_or_other_basis_plus_expense = cost_basis + improvements + expense_of_sale`
  - `depreciation_allowed` (`Money`, depreciation/amortization/§ 179/bonus allowed or allowable since acquisition, default `$0`)
  - `additional_depreciation_post1975` (`Money`, `l28a` for `sec1250`; `$0` for post-1986 MACRS straight-line `27.5`/`39`-yr realty)
  - `sec1250_applicable_pct` (`Rate`, default `100%` per `§ 1250(a)(1)(B)(v)` / `i4797` p. 11)
  - `additional_depreciation_1970_1975` (`Money`, `l28d`, default `$0`)
  - `is_qpp_change_in_use` (`Bool`, `§ 168(n)(5)` / Line 27 checkbox, default `false`)
  - `is_1099s_or_1099b` (`Bool`), `is_partial_macrs_disposition` (`Bool`), `is_home_business_part` (`Bool`), `is_passive_activity_loss` (`Bool`), `is_qof_deferred` (`Bool`), `is_casualty_or_theft` (`Bool`), `is_de_minimis_safe_harbor` (`Bool`)

#### Routing Rule (`irs.i4797.2025`, p. 1 *Where To Make First Entry*; `irs.dft.f4797.2026`)
For each `sale.<n>`, compute `total_cost = cost_basis + improvements + expense_of_sale`, `adj_basis = total_cost - depreciation_allowed`, and **`gain_or_loss = gross_sales_price - adj_basis`** *(equivalently `gross_sales_price + depreciation_allowed - total_cost`)*.
1. **Short-term (`held_over_1_year == false`) OR `property_type == ordinary` OR `is_de_minimis_safe_harbor == true`:** Route to **Part II Line 11** (`us.f4797.l11`).
2. **Held `> 1` year AND `gain_or_loss > $0` AND `property_type in {sec1245, sec1250}`:** Route to **Part III (`l21..l34`)**:
   - `sec1245` (`l27`): `l27a = depreciation_allowed`, **`l27b = min(gain_or_loss, l27a)`** (ordinary recapture), remaining `gain_or_loss - l27b` flows via `l34 -> l6` (`Part I`).
   - `sec1250` (`l28`): `l28a = additional_depreciation_post1975`, `l28b = round(sec1250_applicable_pct * min(gain_or_loss, l28a))`, `l28c = max(0, gain_or_loss - l28a)`. If residential rental property or `gain_or_loss <= l28a`, skip `l28d`/`l28e` (`$0`); else `l28d = additional_depreciation_1970_1975` and `l28e = min(l28c, l28d)` (`100%` post-200 mo; `< 100%` `Unsupported`). `l28f = $0` (`§ 291` corporations only), **`l28g = l28b + l28e + l28f`** (ordinary recapture), remaining `gain_or_loss - l28g` flows via `l34 -> l6` (`Part I`), and **`min(depreciation_allowed, gain_or_loss) - l28g`** feeds **`Unrecaptured § 1250 Gain Worksheet` Lines 1–3**!
3. **Held `> 1` year AND (`gain_or_loss <= $0` OR `property_type == nondepreciable_1231`):** Route to **Part I Line 2** (`us.f4797.l2`).
4. **Unsupported property types (`sec1252`, `sec1254`, `sec1255`):** Emit `Unsupported`!

---

### 2B. Form 4797 Lines (`irs.dft.f4797.2026`) & Schedule D / Schedule 1 Integration

| Line ID (TY2026) | 2025 Equiv. | Part & Label (abbreviated) | Formula / Rule | Rounding | Citation |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `us.f4797.l1a` | `l1a` | Header: 1099-B/1099-S proceeds | `l1a_1099_proceeds` if present else `sum_{s where is_1099s_or_1099b} s.gross_sales_price` | dollars | `irs.dft.f4797.2026`, Line 1a |
| `us.f4797.l1b`, `l1c` | `l1b`, `l1c` | Header: Partial MACRS dispositions | Gain (`l1b`) / loss (`l1c`) from `partial_macrs_disposition` sales (plus explicit overrides) | dollars | `irs.dft.f4797.2026`, Lines 1b–1c |
| `us.f4797.l2` | `l2` | Part I: `§ 1231` property sales | `sum_{s in Part I} (s.gross_sales_price + s.depreciation_allowed - s.total_cost)` | dollars | `irs.dft.f4797.2026`, Line 2; `IRC § 1231(a)` |
| `us.f4797.l3..l5`, `l7` | `l3..l5` *(l7 new)* | Part I: 4684/6252/8824/Livestock | `l3..l5, l7` inputs (`$0` in core scope; non-zero emits `Unsupported`) | dollars | `irs.dft.f4797.2026`, Lines 3–5, 7 |
| `us.f4797.l6` | `l6` | Part I: Gain from Part III `l34` | `us.f4797.l34` (non-casualty/theft portion) | dollars | `irs.dft.f4797.2026`, Line 6 |
| **`us.f4797.l8`** | `l7` | **Part I: Net `§ 1231` gain or (loss)** | `l2 + l3 + l4 + l5 + l6 + l7` *(signed)* | dollars | `irs.dft.f4797.2026`, Line 8; `IRC § 1231(a)(1)–(2)` |
| `us.f4797.l9` | `l8` | Part I: Prior 5-yr `§ 1231` losses | If `l8 > $0`: `us.f4797.nonrecaptured_1231_prior_5yr.non_negative()`; else `$0` (skipped) | dollars | `irs.dft.f4797.2026`, Line 9; `IRC § 1231(c)` |
| `us.f4797.l10` | `l9` | Part I: Net `§ 1231` gain after lookback | If `l8 > $0 && l9 > $0`: `max(0, l8 - l9)`; else `$0` | dollars | `irs.dft.f4797.2026`, Line 10; `IRC § 1231(c)` |
| **`us.f4797.schd_l11_gain`** | — | **Part I LTCG -> `us.schd.l11`** | If `l8 <= $0`: `$0`. Else if `l9 == $0`: `l8`. Else: `l10` (`max(0, l8 - l9)`) | dollars | `irs.dft.f4797.2026`, Lines 8–10; `irs.dft.f1040sd.2026`, Line 11 |
| `us.f4797.l11` | `l10` | Part II: Ordinary gains/(losses) | `sum_{s in Part II} (s.gross_sales_price + s.depreciation_allowed - s.total_cost)` | dollars | `irs.dft.f4797.2026`, Line 11 |
| `us.f4797.l12` | `l11` | Part II: Loss from Part I `l8` | If `l8 < $0`: `l8` (negative); else `$0` | dollars | `irs.dft.f4797.2026`, Line 12 |
| `us.f4797.l13` | `l12` | Part II: `§ 1231(c)` lookback recapture | If `l8 > $0 && l9 > $0`: `min(l8, l9)` (`l8` if `l10 == 0` else `l9`); else `$0` | dollars | `irs.dft.f4797.2026`, Line 13; `IRC § 1231(c)(1)` |
| `us.f4797.l14` | `l13` | Part II: Gain from Part III `l33` | `us.f4797.l33` (total `§§ 1245/1250` ordinary recapture) | dollars | `irs.dft.f4797.2026`, Line 14 |
| `us.f4797.l15..l18` | `l14..l16` *(l18 new)* | Part II: 4684/6252/8824/Livestock | `l15..l18` inputs (`$0` in core scope; non-zero emits `Unsupported`) | dollars | `irs.dft.f4797.2026`, Lines 15–18 |
| `us.f4797.l19` | `l17` | Part II: Combined ordinary gain/(loss) | `l11 + l12 + l13 + l14 + l15 + l16 + l17 + l18` *(signed)* | dollars | `irs.dft.f4797.2026`, Line 19 |
| `us.f4797.l20a` | `l18a` | Part II: Income-prop Form 4684 loss | `l20a_input` (`$0` in core scope; non-zero emits `Unsupported`) | dollars | `irs.dft.f4797.2026`, Line 20a |
| **`us.f4797.l20b`** | `l18b` | **Part II: Net ordinary -> `us.sch1.l4`** | `l19 - l20a` -> **`us.sch1.l4`** | dollars | `irs.dft.f4797.2026`, Line 20b; `irs.dft.f1040s1.2026`, Line 4 |
| `us.f4797.l32` | `l30` | Part III: Total Part III gains | `sum_{s in Part III} (s.gross_sales_price - (s.total_cost - s.depreciation_allowed))` | dollars | `irs.dft.f4797.2026`, Line 32 |
| `us.f4797.l33` | `l31` | Part III: Total ordinary recapture | `sum_{s in Part III} (l27b(s) + l28g(s))` -> `us.f4797.l14` | dollars | `irs.dft.f4797.2026`, Line 33; `IRC §§ 1245, 1250` |
| `us.f4797.l34` | `l32` | Part III: Remaining `§ 1231` gain | `max(0, l32 - l33)` -> `us.f4797.l6` | dollars | `irs.dft.f4797.2026`, Line 34 |
| `us.schd.ws.unrecaptured1250.l1..l3` | — | Unrecaptured `§ 1250` WS Lines 1–3 | For each `sec1250` Part III sale `s` contributing to Part I (`gain(s) - l28g(s) > $0`): `l1(s) = min(s.depreciation_allowed, gain(s))`, `l2(s) = l28g(s)`, `l3 = sum_s max(0, l1(s) - l2(s))` | dollars | `irs.i1040sd.2025`, pp. 12–13, WS Lines 1–3 |
| `us.schd.ws.unrecaptured1250.l6..l9` | — | Unrecaptured `§ 1250` WS Lines 6–9 | If `f4797.l8 <= $0`: `$0`. Else `l6 = l3 + l4 + l5` (`l4=l5=$0`), `l7 = min(l6, f4797.l8)`, `l8 = f4797.l9`, **`l9 = max(0, l7 - l8)`** | dollars | `irs.i1040sd.2025`, p. 13, WS Lines 6–9 |
| `us.schd.ws.unrecaptured1250.l13..l18` | — | Unrecaptured `§ 1250` WS Lines 13–18 | `l13 = l9 + sum(1099-div.*.box2b)`; `l14 = sum(28% Rate Gain WS lines 1–4)`; `l15 = min(0, schd.l7)`; `l16 = schd.l14`; `l17 = max(0, -(l14 + l15 + l16))`; **`l18 = max(0, l13 - l17)`** -> **`us.schd.l19`** *(when `schd.l15 > 0 && schd.l16 > 0`)* | dollars | `irs.i1040sd.2025`, p. 13, WS Lines 13–18 |
| **`us.schd.l11`** | `l11` | **Schedule D Line 11** | `us.f4797.schd_l11_gain + us.schd.l11_input` *(non-zero `l11_input` remains `Unsupported`)* | dollars | `irs.dft.f1040sd.2026`, Line 11 |
| **`us.sch1.l4`** | `l4` | **Schedule 1 Line 4 -> `us.sch1.l10`** | `us.f4797.l20b` *(added into `us.sch1.l10` sum in `sch1.rs`)* | dollars | `irs.dft.f1040s1.2026`, Line 4 |

- **Critical Wiring Notes for `capital.rs` & `sch1.rs`:**
  1. **`capital.rs` `has_capital_transactions`:** Must check `us.schd.l11 != Money::ZERO` (or `us.f4797.schd_l11_gain > Money::ZERO`) so a Form 4797 `§ 1231` LTCG triggers `us.capital.schedule_required = true`!
  2. **`capital.rs` `us.schd.l11`:** Convert `us.schd.l11` from an input to a derived node (`us.f4797.schd_l11_gain + us.schd.l11_input`), emitting `Unsupported` only when `us.schd.l11_input != $0` (Forms 2439/6252/4684/6781/8824), NOT when Form 4797 Part I supplies `schd_l11_gain`!
  3. **`capital.rs` `us.schd.ws.unrecaptured1250.l18`:** Currently reads only `1099-div.*.box2b` and `1099-div.*.box2d`; update to include `WS l1..l9` from Form 4797 and lot collectibles (`rate28` lines 1–4) in `l14`.
  4. **`sch1.rs` & `f8582.rs`:** Register `us.sch1.l4` (`copy(g, "us.sch1.l4", "us.f4797.l20b", ...)`) and `us.sch1.l8o` (Form 8992 `§ 951A(a)` NCTI inclusion, if wired via Sch 1), add `"us.sch1.l4"` (and `"us.sch1.l8o"`) to `us.sch1.l10`, and add `"us.sch1.l4"` (and `"us.sch1.l8o"`) to `us.f8582.l6` MAGI (note `us.sch1.l21` already reads `us.sch1.l10`).

---

### 2C. Form 4797 `Unsupported` Boundaries

1. **Part III Specialty Recapture (`§§ 1252, 1254, 1255`):** Any `sale.<n>` with `property_type in {sec1252, sec1254, sec1255}` (`l29, l30, l31`), or `sec1250` pre-1976 / low-income housing `< 100%` phaseout without explicit `sec1250_applicable_pct`.
2. **Pass-In Forms & Pass-Through K-1s:** Any non-zero `Form 4684` casualty/theft (`l3, l15, l20a` or `is_casualty_or_theft`), `Form 6252` installment sale (`l4, l16`), `Form 8824` like-kind exchange (`l5, l17`), or `Schedule K-1` `§ 1231` / `§ 179` disposition (`has_k1_1231_or_179`).
3. **Mark-to-Market & Specialty Elections:** `IRC § 475(f)` securities/commodities trader mark-to-market (`has_mtm_475f`); `§ 168(n)(5)` Qualified Production Property change-in-use (`is_qpp_change_in_use == true`, Line 27 checkbox, `P.L. 119-21 § 70307`); `Part IV` `§§ 179 / 280F(b)(2)` business-use drop `<= 50%` (`l35..l37`); `§ 1244` / `§ 1242` small business stock ordinary losses; `§ 1400Z-2` QOF `§ 1231` gain deferral (`is_qof_deferred`); `§ 121` home-used-for-business exclusion (`is_home_business_part`); livestock (`l7, l18`); `Form 8582` passive-disposition loss release (`is_passive_activity_loss` — note `f8582.rs` / `sche.rs` must coordinate if passive property sold at a loss); and `§ 197(f)(9)(B)(ii)` election.

---

## 3. Worked Examples (Verified with Python `Decimal`, `ROUND_HALF_UP`)

### Example 1: Form 1116 Multi-Basket (`section_951a` + `branch` + `passive`)
- **Facts:** Single, under 65, non-itemizer (`std_ded = $16,100`), U.S. W-2 `$100,000`.
  - **`section_951a` (`§ 951A(a)` NCTI):** `$30,000` gross inclusion (`l1a = $30,000`), direct `l2 = $0`, post-6/28/2025 PTEP distribution foreign withholding tax `$4,000` -> `10%` disallowed under `IRC § 960(d)(4)` -> **`l8 = $3,600`**.
  - **`branch` (Foreign QBU on Sch C):** `$40,000` gross receipts (`l1a = $40,000`), `$10,000` direct branch expenses (`l2 = $10,000`, Sch C net `$30,000`, QBI `$0` foreign), `$6,000` foreign tax paid (`l8 = $6,000`).
  - **`passive`:** `$10,000` foreign non-qualified interest (`l1a = $10,000`, `QDCG = $0`), `$1,500` foreign tax paid (`l8 = $1,500`).
- **Base Tax:** `AGI = $170,000`, `l3e = $180,000`, `f1040.l15 = $153,900` (`= f1116.l18`), TY2026 Single regular tax **`f1040.l16 = $29,534`** (`= f1116.l20`).
- **Basket Calculations:**
  - **`section_951a` (`§ 904(b)(5)` & `§ 904(c)`):** `l3g = $0`, `l4a = $0`, `l4b = $0`, `l7 = l15 = l17 = $30,000`, `l10 = $0` (carryover prohibited), `l19 = round_4($30,000 / $153,900) = 0.1949`, `l21 = round($29,534 * 0.1949) = $5,756`, **`l24 = min($3,600, $5,756) = $3,600`** -> **`l25 = $3,600`**.
  - **`branch`:** `l3a = $16,100`, `l3f = round_4($40,000 / $180,000) = 0.2222`, `l3g = round($16,100 * 0.2222) = $3,577`, `l7 = $40,000 - $10,000 - $3,577 = $26,423`, `l19 = round_4($26,423 / $153,900) = 0.1717`, `l21 = round($29,534 * 0.1717) = $5,071`, **`l24 = min($6,000, $5,071) = $5,071`** -> **`l26 = $5,071`** (`$929` excess carries back 1 yr / forward 10 yrs under `§ 904(c)`).
  - **`passive`:** `l3a = $16,100`, `l3f = round_4($10,000 / $180,000) = 0.0556`, `l3g = round($16,100 * 0.0556) = $895`, `l7 = $9,105`, `l19 = round_4($9,105 / $153,900) = 0.0592`, `l21 = round($29,534 * 0.0592) = $1,748`, **`l24 = min($1,500, $1,748) = $1,500`** -> **`l27 = $1,500`**.
- **Part IV Summary:** `l32 = $3,600 + $5,071 + $1,500 = $10,171`, **`us.f1116.l35 = min($29,534, $10,171) = $10,171` -> `us.sch3.l1 = $10,171`**.

### Example 2: AMT Form 1116 & Form 6251 Line 8 (`IRC § 59(a)(1)` Full vs `§ 59(a)(3)` Simplified)
- **Facts:** Single, `AGI = $200,000` (`$150,000` U.S. wages + `$50,000` foreign `general` wages, `l3e = $200,000`, foreign tax paid `$12,000`, `QDCG = $0`). Itemizes: `$12,000` state sales tax (`scha.sales_tax_election = true`) + `$10,000` home real estate tax (`Sch A l5e/l7 = $22,000`) + `$8,000` charity (`Sch A l15` after `$1,000` `0.5%` floor) = `Sch A l18 = $30,000`. ISO bargain element `us.amt.iso_spread = $120,000` (`f6251.l2i`).
- **Regular Tax & Form 1116:** `f1040.l15 = $170,000`, **`f1040.l16 = $33,398`**. `general`: `l3a = $22,000`, `l3b = $8,000`, `l3f = 0.2500`, `l3g = $7,500`, `l17 = $42,500`, `l18 = $170,000`, `l19 = 0.2500`, `l21 = $8,350`, **`l24 = $8,350` -> `us.sch3.l1 = $8,350`**. Form 6251 `l10 = $33,398 - $8,350 = $25,048`.
- **Form 6251 Pre-FTC:** `l4 = $170,000 + $22,000 + $120,000 = $312,000`, `l5 = $90,100`, `l6 = $221,900`, **`l7 = round(0.26 * $221,900) = $57,694`** (`> l10`).
- **Full AMT Form 1116 (`§ 59(a)(1)`, `amt_ftc_simplified = false`):**
  - `amt.general.l1a = $50,000`; **`amt.general.l3a = $0`** (SALT `$22,000` disallowed for AMT); `amt.general.l3b = $8,000`; `amt.l3e = $200,000 + $120,000 = $320,000`; `l3f = round_4($50,000 / $320,000) = 0.1563`; `l3g = round($8,000 * 0.1563) = $1,250`; `l17 = $48,750`; `amt.l18 = $312,000`; `l19 = round_4($48,750 / $312,000) = 0.1563`; `amt.l20 = $57,694`; `l21 = round($57,694 * 0.1563) = $9,018`; **`us.f6251.l8 = $9,018`** -> `l9 = $48,676`, **`us.f6251.l11 = $23,628` -> `us.sch2.l2 = $23,628`**.
- **Simplified Election Sub-Check (`§ 59(a)(3)`, `amt_ftc_simplified = true`):**
  - `amt.general.l17 = regular.general.l17 = $42,500`; `l19 = round_4($42,500 / $312,000) = 0.1362`; `l21 = round($57,694 * 0.1362) = $7,858`; **`us.f6251.l8 = $7,858`** -> `l9 = $49,836`, **`us.f6251.l11 = $24,788`**.

### Example 3: Form 4797 (`§ 1245` + `§ 1250` Straight-Line + `§ 1231(c)` Lookback + Unrecaptured `§ 1250` Gain)
- **Facts:**
  - `sale.0` (`sec1245` equipment held 3 yrs): `gross_sales_price = $30,000`, `cost_basis + expense = $25,000`, `depreciation_allowed = $15,000` -> `adj_basis = $10,000`, `total_gain = $20,000` -> `l27b = $15,000` (ordinary), remaining `§ 1231` gain `= $5,000`.
  - `sale.1` (`sec1250` 27.5-yr rental building held 6 yrs, straight-line): `gross_sales_price = $350,000`, `cost_basis + expense = $280,000`, `depreciation_allowed = $40,000`, `l28a = $0` -> `adj_basis = $240,000`, `total_gain = $110,000` -> `l28g = $0`, remaining `§ 1231` gain `= $110,000`; unrecaptured `§ 1250` potential `= min($40,000, $110,000) = $40,000`.
  - `sale.2` (short-term business laptop held 8 mos, Part II `l11`): `gross_sales_price = $1,500`, `cost_basis = $2,500`, `depreciation_allowed = $500` -> `adj_basis = $2,000`, ordinary loss `= -$500`.
  - `us.f4797.nonrecaptured_1231_prior_5yr = $12,000` (`l9`).
- **Part III (`l32..l34`):** `l32 = $130,000`, **`l33 = $15,000` -> `l14`**, **`l34 = $115,000` -> `l6`**.
- **Part I (`l6..l10`):** `l6 = $115,000`, **`l8 = $115,000`**, `l9 = $12,000`, **`l10 = $103,000` -> `us.schd.l11 = $103,000`**.
- **Part II (`l11..l20b`):** `l11 = -$500`, `l12 = $0`, `l13 = $12,000`, `l14 = $15,000` -> `l19 = $26,500`, **`l20b = $26,500` -> `us.sch1.l4 = $26,500`**.
- **Unrecaptured `§ 1250` Gain WS (`i1040sd` p. 13):** `WS l1 = $40,000`, `l2 = $0`, `l3 = l6 = $40,000`, `l7 = min($40,000, $115,000) = $40,000`, `l8 = $12,000`, **`l9 = $40,000 - $12,000 = $28,000` -> `us.schd.l19 = $28,000`** (with `$0` capital loss carryovers).
- **Loss Sub-Check:** Adding `sale.3` (`nondepreciable_1231` business land held 4 yrs sold at `-$130,000` loss on `l2`) yields `l8 = -$15,000 <= $0`: `l12 = -$15,000`, `l13 = $0`, **`us.schd.l11 = $0`**, **`us.schd.l19 = $0`**, **`l20b = -$500 - $15,000 + $15,000 = -$500 -> us.sch1.l4 = -$500`**.

---

## 4. Changes from Prior Year (TY2025 -> TY2026)

| Area | TY2025 | TY2026 | Source |
| :--- | :--- | :--- | :--- |
| **Form 1116 (`§ 951A` / Branch)** | `§ 951A` called GILTI with 10% QBAI NDTIR; `§ 960(d)` `80%`; indirect deductions apportioned to `§ 951A` | `§ 951A` renamed **Net CFC Tested Income (`NCTI`)** (`QBAI/NDTIR` repealed, `§ 70323`); **`IRC § 904(b)(5)`** (`§ 70311`) bars interest, R&E, and indirect deductions from `§ 951A`; **`IRC § 960(d)(4)`** (`§ 70312`) disallows `10%` of PTEP distribution withholding tax; `§ 904(c)` bars `§ 951A` carryovers; `§ 904(b)(6)` inventory rule | `irs.dft.f1116.2026`; `irs.dft.i1116.2026`; `P.L. 119-21 §§ 70311–70313, 70323` |
| **Form 6251 Line 8 (`AMTFTC`)** | `25%` AMT phaseout; no Sch 1-A `l1a`/`l1b` split | **`50%` AMT phaseout** (`$90,100 / $140,200 / $70,100`, `§ 70107`); Sch 1-A `l43` senior addback (`l1a`/`l1b`); full AMT Form 1116 & `§ 59(a)(3)` simplified election (`l8`) wired cleanly without cycle | `irs.dft.f6251.2026`; `irs.dft.i6251.2026`; `P.L. 119-21 § 70107`; `IRC § 59(a)` |
| **Form 4797** | Lines `1..35` (`l7` net 1231, `l17` Part II total, `l18b -> Sch 1 l4`, `l19..l32` Part III, `l33..l35` Part IV) | **Renumbered `1..37`:** livestock lines added at **Line 7** (Part I) and **Line 18** (Part II), shifting `l7..l9 -> l8..l10`, `l10..l17 -> l11..l19`, `l18b -> l20b`, `l19..l32 -> l21..l34`, `l33..l35 -> l35..l37`; **Line 27 QPP (`§ 168(n)(5)`) checkbox** added | `irs.dft.f4797.2026`; `irs.f4797.2025`; `P.L. 119-21 § 70307` |

---

## 5. Open Questions & Phase-5 Implementation Notes

1. **Pending Final 2026 Forms & Instructions:** Final `f1116 (2026)`, `i1116 (2026)`, `f6251 (2026)`, `i6251 (2026)`, `f4797 (2026)`, `i4797 (2026)` *(live `i4797--dft.pdf` still serves 2025)*, `f1040sd (2026)`, and `i1040sd (2026)` *(live `i1040sd--dft.pdf` still serves 2025 — note its Unrecaptured `§ 1250` Gain Worksheet lines 1–8 will update its Form 4797 line references from `7/8/22/24/26g` to `8/9/24/26/28g`)*.
2. **Draft `i1116 (2026)` vs Enacted `IRC § 904(b)(5)`:** Draft `irs.dft.i1116.2026` (Sep 28, 2026) updated Category `a` for `NCTI` and Part II for `§ 960(d)(4)` PTEP taxes, but has not yet added explicit `§ 904(b)(5)` text to Lines 3–4. Because `P.L. 119-21 § 70311` (`IRC § 904(b)(5)`) is enacted law effective after Dec 31, 2025, this spec enforces `l3g = l4a = l4b = $0` for `section_951a` and flags final `i1116 (2026)` confirmation.
3. **Codebase Wiring Checklist (for Phase-5 Implementation):**
   - `f1116.rs`: Expand `CATS` to `["section_951a", "branch", "passive", "general"]`; enforce `§ 904(b)(5)` (`l3g=l4a=l4b=$0`) & `§ 904(c)` (`l10=$0`, `Error` on `l10_input > 0`) & `§ 960(d)(4)` `90%` PTEP credit on `section_951a`; map `l25 = section_951a.l24`, `l26 = branch.l24`; remove `us.f6251.l7` block from `us.f1116.supported_scope`; register `us.f1116.amt.*` (`section_951a, branch, passive, general` + Part IV).
   - `f6251.rs`: Expose `us.f6251.l17` (from `tentative_minimum_tax`), add `us.f6251.amt_ftc_supported_scope`, and wire `us.f6251.l8` (`$0` if `l10 >= l7`; `sch3.l1` if `§ 904(j)`; `us.f1116.amt.l35` otherwise, with `us.amt.foreign_tax_credit` override).
   - `f4797.rs` (new), `capital.rs`, `sch1.rs`, `mod.rs`: Implement `f4797` (`l1a..l34`) with TY2026 numbering; wire `us.f4797.schd_l11_gain -> us.schd.l11` (updating `has_capital_transactions`), `Unrecaptured § 1250` WS `l1..l9 -> us.schd.ws.unrecaptured1250.l18 -> us.schd.l19`, and `us.f4797.l20b -> us.sch1.l4 -> us.sch1.l10`.

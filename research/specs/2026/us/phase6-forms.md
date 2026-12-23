# Federal Phase-6 Forms & Rules Specification — Tax Year 2026

| Field | Value |
| :--- | :--- |
| Form | `phase6-forms`: `f8839` (Qualified Adoption Expenses — Refundable Credit, Nonrefundable Credit, Carryforward & Employer Exclusion), `f461` (Limitation on Business Losses — IRC § 461(l)), and `f8814` (Parents' Election To Report Child's Interest and Dividends — IRC § 1(g)(7)) |
| Sources | `irs.dft.f8839.2026`, `irs.dft.i8839.2026`, `irs.dft.f461.2026`, `irs.dft.i461.2026`, `irs.dft.f8814.2026`, `irs.dft.i8814.2026`, `irs.dft.f1040s3a.2026`, `irs.dft.f1040.2026`, `irs.dft.f1040s1.2026`, `irs.dft.f1040s3.2026`, `irs.rp-25-32.2025`, `congress.pl119-21.2025`, `congress.usc26.2026` |
| Author | Antigravity, 2026-11-27 |
| Verifier | Antigravity (Independent Verifier), 2026-11-27 |
| Status | **Status**: verified (independent review, 2026-11-27) |
| Scope | partially supported (TY2026 rules grounded in 2026 IRS drafts, `Rev. Proc. 2025-32`, `P.L. 119-21`, and `IRC`; explicit `Unsupported` boundaries documented per form) |

---

## General Arithmetic & Rounding Conventions

- **No floats:** All currency values use integer-cent `t4a_money::Money` and all ratios/rates use exact rational `t4a_money::Rate` (`clippy::float_arithmetic` denied).
- **Whole-dollar rounding:** Line outputs round half-away-from-zero (`Money::round_dollars()`) to whole dollars per Form 1040 instructions unless specified as decimal ratios.
- **Decimal ratios (`Form 8839 l9/l27`, `Form 8814 l7/l8`):** IRS instructions state *"Enter the result as a decimal (rounded to at least three places)"*; this spec rounds ratios half-away-from-zero to **4 decimal places** (`0.0001` units), clamped to `[0, 1]`.

---

## 1. Form 8839 — Qualified Adoption Expenses (`IRC §§ 23, 137`; `P.L. 119-21 §§ 70402–70403`)

### 1.1 TY2026 Parameters (`params-phase6.toml`)

| Parameter | Value | Primary Citation |
| :--- | :--- | :--- |
| `f8839.max_credit_per_child` | `$17,670` | `irs.rp-25-32.2025 § 4.04(1)–(2)`; `irs.dft.f8839.2026` Line 2 |
| `f8839.max_exclusion_per_child` | `$17,670` | `irs.rp-25-32.2025 § 4.18`; `irs.dft.f8839.2026` Line 19 |
| `f8839.refundable_cap_per_child` | `$5,120` | `irs.rp-25-32.2025 § 4.04(3)`; `congress.pl119-21.2025 § 70402`; `IRC § 23(a)(4),(h)(3)`; `irs.dft.f8839.2026` Line 11b; `irs.dft.i8839.2026` p. 2 |
| `f8839.magi_phaseout_start` | `$265,080` | `irs.rp-25-32.2025 §§ 4.04(2), 4.18`; `irs.dft.f8839.2026` Lines 8, 26 |
| `f8839.magi_phaseout_span` | `$40,000` | `IRC §§ 23(b)(2)(A), 137(b)(2)(A)`; `irs.dft.f8839.2026` Lines 9, 27 (`$305,080` complete elimination) |

### 1.2 Scope & Eligibility Gates

1. **Up to 3 children (`child.0..child.2`):** Matches the 3 child columns on `Form 8839`. Setting `us.f8839.more_than_three_children = true` emits an `Unsupported` diagnostic (`irs.dft.i8839.2026` p. 5 multi-form attachment).
2. **Filing status (`Who Can Take...`, `i8839` pp. 3–4):** Single, MFJ, HoH, QSS are eligible. If `status == Mfs` and `us.f8839.mfs_considered_unmarried != true`, current-year Part II expenses and Part III exclusions are disallowed (`$0` credit in Part II current-year lines, `$0` exclusion in Part III so any W-2 code T benefits are taxable on `l31`), and an `Error` diagnostic is emitted if current-year expenses/benefits are claimed (prior-year joint carryforward `l15` remains nonrefundable carryforward-only per `i8839` p. 4).
3. **S corporation `> 2%` shareholder (`i8839` p. 2):** When `us.f8839.scorp_over_2pct_owner == true`, Part III exclusion is `$0` (`l24 = $0`).
4. **Special needs tribal & state parity (`P.L. 119-21 § 70403`, `i8839` p. 5):** Both U.S. state/DC and Indian tribal government special-needs determinations qualify (`child.{i}.special_needs == true`, provided `!foreign_child`).
5. **Foreign child (`col (e)` / `col (g)`, `i8839` pp. 4–7):**
   - If `foreign_child == true` and `final_2026_or_earlier == false`, neither current credit (`Part II`) nor current exclusion (`Part III`) is allowed (`l5_eff = $0`, `l24 = $0`; any 2026 employer benefits are taxable on `l31 -> 1040 l1f`).
   - If `child.{i}.prior_year_foreign_benefits > $0`, emit `Unsupported` (`Exclusion of Prior Year Benefits Worksheet`, `i8839` PDF p. 7 / printed p. 6).
6. **W-2 Box 12 Code T (`document_fields.rs`, `documents.rs`):** Enable code `"T"` in `W2_SUPPORTED_OTHER_CODES` and compute `us.documents.adoption_benefits`. When per-child `us.f8839.child.{0..2}.l22` inputs are all absent and `us.documents.adoption_benefits > $0`, `child.0.l22` defaults to `us.documents.adoption_benefits`.

### 1.3 Part III — Employer-Provided Adoption Benefits (`l19..l31`, completed before Part II)

For each child `i in 0..3` (when `l22 > 0 || l20 > 0 || (special_needs && final_2026 && employer_has_qualified_plan)`):
- `us.f8839.child.{i}.l19` = `shared_exclusion_limit` if set (`<= $17,670`) else `$17,670`
- `us.f8839.child.{i}.l20` = prior-year employer benefits (`l20 + l24` of prior Form 8839, default `$0`)
- `us.f8839.child.{i}.l21` = `max(0, l19 - l20)`
- `us.f8839.child.{i}.l22` = 2026 W-2 Box 12 code T benefits for child `i`
- `us.f8839.l23` = `sum_{i=0..2} child.{i}.l22` (2026 total taxable-before-exclusion benefits)
- `us.f8839.child.{i}.l24`:
  - `$0` if MFS (not considered unmarried) OR `scorp_over_2pct_owner` OR `(foreign_child && !final_2026_or_earlier)`
  - else if `special_needs && final_2026 && !foreign_child && employer_has_qualified_plan`: `l21`
  - else: `min(l21, l22)`
- **`us.f8839.l25` (Part III MAGI, `i8839` p. 11 Worksheet, acyclic):**
  - Sum pre-`l1f` wages (`l1a + l1b + l1c + l1d + l1e + l1g + l1h + f8839.l23`) + `f1040.{l2b, l3b, l4b, l5b, l7a}` + `sch1.{l1, l2a, l3, l4, l7, l8o, l8z}` - `sch1.{l11, l13, l15, l17, l18, l19a, l24z}` + `f8839.foreign_magi_addback` (nonnegative).
  - *Acyclicity & interaction check:* `l25` avoids reading `us.f1040.l1z`, `us.f1040.l11b`, `us.sch1.l5`, `us.sch1.l8p`, `us.f1040.l6b`, `us.sch1.l20`, or `us.sch1.l21` (`l21` is excluded by the worksheet; `l20` depends on `sch1.l10`). A separate leaf diagnostic node `us.f8839.part3_interaction_check` (not depended on by `l25`/`l31`/`1040.l1f`) emits a cited `Unsupported` diagnostic whenever Part III is active (`us.f8839.l23 > $0 || us.f8839.l30 > $0`) simultaneously with `us.sch1.l5 != $0 || us.f1040.l6a > $0 || us.sch1.l8p != $0 || us.sch1.l20 > $0` (simultaneous MAGI interdependence).
- `us.f8839.l26` = `max(0, l25 - $265,080)`
- `us.f8839.l27` = `min(1.000, round_4(l26 / $40,000))`
- `us.f8839.child.{i}.l28` = `round_dollars(l24 * l27)`
- `us.f8839.child.{i}.l29` = `max(0, l24 - l28)`
- `us.f8839.l30` = `sum_{i=0..2} child.{i}.l29` (total excluded benefits)
- **`us.f8839.l31`** = `l23 - l30` (**signed**! Negative when `l30 > l23`, e.g., special needs finalized in 2026 under written plan without matching code T) -> **`us.f1040.l1f`**.

### 1.4 Part II — Adoption Credit (`l2..l18b`)

For each child `i in 0..3`:
- `us.f8839.child.{i}.l2` = `shared_credit_limit` if set (`<= $17,670`) else `$17,670`
- `us.f8839.child.{i}.l3` = prior-year `l3 + l6` (default `$0`)
- `us.f8839.child.{i}.l4` = `max(0, l2 - l3)`
- `us.f8839.child.{i}.l5`:
  - If `foreign_child && !final_2026_or_earlier`: `$0`
  - else if `special_needs && final_2026 && !foreign_child`: `max(0, $17,670 - l3)` (`i8839` p. 8)
  - else if explicit `child.{i}.qualified_expenses` provided: that nonnegative amount (unreimbursed by employer under a qualified adoption assistance program, `i8839` pp. 3, 8)
  - else from `expenses_paid_2025` / `expenses_paid_2026` / `expenses_paid_prior_foreign` (unreimbursed) per timing table (`not_final`: `expenses_paid_2025`; `final_2026`: `expenses_paid_2025 + expenses_paid_2026 + (expenses_paid_prior_foreign if foreign_child)`; `final_before_2026`: `expenses_paid_2026`).
- `us.f8839.child.{i}.l6` = `min(l4, l5)` (or `$0` if MFS not considered unmarried)
- `us.f8839.l7` = `us.f1040.l11b + us.f8839.foreign_magi_addback`
- `us.f8839.l8` = `max(0, l7 - $265,080)`
- `us.f8839.l9` = `min(1.000, round_4(l8 / $40,000))`
- `us.f8839.child.{i}.l10` = `round_dollars(l6 * l9)`
- `us.f8839.child.{i}.l11a` = `max(0, l6 - l10)`
- **`us.f8839.child.{i}.l11b`** = `min(l11a, $5,120)` (`refundable_cap_per_child`)
- `us.f8839.l11c` = `sum_{i=0..2} child.{i}.l11b`
- `us.f8839.l12` = `sum_{i=0..2} child.{i}.l11a`
- **`us.f8839.l13`** = `l11c` -> **`us.f1040.l30`** (triggers Schedule 3-A check, `irs.dft.f1040s3a.2026` / `irs.dft.f1040.2026` Lines 30 & 32a–32c / `8 U.S.C. § 1611`)
- `us.f8839.l14` = `max(0, l12 - l13)` (current-year nonrefundable credit portion)
- `us.f8839.l15` = `us.f8839.l15_input` (prior-year nonrefundable carryforward, or `sum(cf_2021..cf_2025)` if bucket inputs given)
- `us.f8839.l16` = `l14 + l15`
- `us.f8839.l17` (Credit Limit Worksheet, `i8839` p. 9):
  - `tax_limit = max(0, us.f1040.l18 - (us.f1040.l19 + us.sch3.{l1 + l2 + l3 + l4 + l6d + l6f + l6g + l6l + l6m}))` (`6f/6g/6m` are `$0` in current `sch3.rs` scope; acyclic with `us.sch8812.l13`, which excludes `us.sch3.l6c`).
  - If `us.sch8812.l8 > $0 && us.f8839.l16 > $0`, emit cited `Unsupported` diagnostic noting Schedule 8812 Credit Limit Worksheet B interaction (`i8839` p. 9 note). If `us.f5695.l1 > $0 && us.f8839.l16 > $0`, `f5695.ws.limit.l2` (`f5695.rs`) must include `us.sch3.l6c` (or emit `Unsupported`).
  - `l17 = min(l16, tax_limit)`
- **`us.f8839.l18a`** = `min(l16, l17)` -> **`us.sch3.l6c`** -> **`us.sch3.l8`** -> **`us.f1040.l20`**
- **`us.f8839.l18b`** = `max(0, l16 - l18a - expiring_2021_unused)` where `expiring_2021_unused = max(0, cf_2021 - l18a)` per Nonrefundable Adoption Credit Carryforward Worksheet (`i8839` p. 9 FIFO consumption: 2021 -> 2022 -> 2023 -> 2024 -> 2025 -> 2026; unused 2021 carryforward expires after 5 years).

### 1.5 Schedule 3-A (`irs.dft.f1040s3a.2026`; `8 U.S.C. § 1611`)
- Whenever `us.f8839.l13 > $0` (Form 1040 line 30), Schedule 3-A (`irs.dft.f1040s3a.2026`, *Federal Public Benefit*, implementing PRWORA `8 U.S.C. § 1611` / `P.L. 104-193 § 401`, `irs.dft.f1040.2026` Lines 30 & 32a–32c, `irs.dft.i8839.2026` p. 2) computes the net refunded federal public benefit `l6 = max(0, (l32a - l31) - (l24a - sch2.l20))`. Register `us.sch3a.ssn_citizenship_verified` (`Bool`, default `true` unless explicitly `false`, representing Schedule 3-A line 8 U.S. citizen / U.S. national / qualified alien verification) — if `false` (and `l6 > $0`), emit a cited notice/check referencing `Schedule 3-A` (`irs.dft.f1040s3a.2026`, Line 8 -> Form 1040 line 32b).

### 1.6 Worked Example (`Form 8839`, derived from `i8839--dft.pdf` p. 10 & Form 8839)
- Single filer, MAGI `$200,000 <= $265,080`, 1 non-special-needs U.S. child finalized in 2026, `$20,000` qualified adoption expenses, `$0` employer benefits, `$0` prior carryforward, `$10,000` tax liability (`l18 = $10,000`, no CTC/Sch 3):
  - `l6 = $17,670`, `l9 = 0`, `l11a = $17,670`, **`l11b = l13 = $5,120`** (`1040 l30`).
  - `l14 = l16 = $17,670 - $5,120 = $12,550`.
  - `l17 = min($12,550, $10,000) = $10,000` -> **`l18a = $10,000`** (`Sch 3 l6c`).
  - **`l18b = $12,550 - $10,000 = $2,550`** carryforward to 2027.
  - Remaining `$20,000 - $17,670 = $2,330` above statutory cap never claimed.

---

## 2. Form 461 — Limitation on Business Losses (`IRC § 461(l)`; `P.L. 119-21 § 70601`)

### 2.1 TY2026 Parameters (`params-phase6.toml`)

| Parameter | Value | Primary Citation |
| :--- | :--- | :--- |
| `f461.ebl_threshold_mfj` | `$512,000` | `irs.rp-25-32.2025 § 4.31`; `irs.dft.f461.2026` Line 15 |
| `f461.ebl_threshold_other` | `$256,000` | `irs.rp-25-32.2025 § 4.31`; `irs.dft.f461.2026` Line 15 |
| `f461.single_line_trigger` | `$128,000` | `irs.dft.i461.2026` p. 2 ("Who Must File") |

### 2.2 Line-by-Line Formulas (`irs.dft.f461.2026`, `irs.dft.i461.2026`)

- **Part I — Total Income/Loss Items:**
  - `us.f461.l1` = `$0` (Reserved)
  - `us.f461.l2` = `us.sch1.l3` (Schedule C business income/loss)
  - `us.f461.l3` = `us.f1040.l7a` (Form 1040 capital gain or loss)
  - `us.f461.l4` = `us.sch1.l4` (Form 4797 / 4684 gains/losses)
  - `us.f461.l5` = `us.sch1.l5` (Schedule E supplemental income/loss, post-Form 8582)
  - `us.f461.l6` = `us.f461.l6_farm` (Schedule F farm income/loss; Schedule 1 line 6 currently unsupported outside `f461.l6_farm`, default `$0`)
  - `us.f461.l7` = `$0` (Reserved)
  - `us.f461.l8` = `us.f461.l8_other` (Other trade/business income, gain, or loss)
  - `us.f461.l9` = `l1 + l2 + l3 + l4 + l5 + l6 + l7 + l8`
- **Part II — Adjustment for Amounts Not Attributable to Trade or Business:**
  - *Capital gain/loss statutory rule (`i461--dft.pdf` pp. 2–3):*
    - Capital losses in `l3` are **never** business deductions and are automatically added back on `l11` (`max(0, -l3)`).
    - Business capital gain net income cannot exceed `min(l3.non_negative(), business_capital_gain.non_negative())`; the remaining non-business capital gain `l3.non_negative() - allowed_business_cap_gain` is automatically removed on `l10`.
  - `us.f461.l10` = `(l3.non_negative() - allowed_business_cap_gain) + us.f461.nonbusiness_income.non_negative()`
  - `us.f461.l11` = `(-l3).non_negative() + us.f461.nonbusiness_losses.non_negative()` (entered positive per `f461` caution)
  - `us.f461.l12` = `l10 - l11`
- **Part III — Limitation on Losses:**
  - `us.f461.l13` = `-l12`
  - `us.f461.l14` = `l9 + l13` (net aggregate trade/business income or loss)
  - `us.f461.l15` = `$512,000` if `MFJ` else `$256,000`
  - `us.f461.l16` = `l14 + l15` (signed; if `< $0`, entered as a positive number on Schedule 1 line 8p per `f461` line 16)
  - **`us.f461.excess_business_loss`** = `max(0, -l16)` -> **`us.sch1.l8p`** (`-> us.sch1.l10 -> us.f1040.l8 -> us.f1040.l9`)
  - **Filing indicator & NOL note (`i461--dft.pdf` pp. 2, 4):**
    - `us.f461.required`: true when `l14 < -l15` OR any line in `l2..l8` `< -$128,000`.
    - When `us.f461.excess_business_loss > $0`, emit an `Info` diagnostic citing `IRC § 461(l)(2)` / `i461--dft.pdf` p. 4 noting the disallowed amount becomes an NOL carryover to TY2027 (Form 172).
  - **Boundary cleanup:** Remove the TY2026 blanket `us.f461.*` and `us.schc.total_net_profit < -threshold` `Unsupported` guards in `boundaries.rs`. If farming loss `us.f461.l6_farm < $0` occurs with `excess_business_loss > $0` and nonfarm losses also exist, emit an `Info` notice noting the threshold allocates first to farming losses for Form 172 purposes (`i461` p. 3).
- **Acyclicity:** `us.f8582.l6` and `us.f8839.l25` do not depend on `us.sch1.l8p` or `us.sch1.l10`, so `Sch C / Form 4797 / Form 8582 Sch E -> Form 461 -> Sch 1 l8p -> Sch 1 l10 -> Form 1040` is strictly acyclic.

### 2.3 Worked Example (`Form 461`, derived from `i461--dft.pdf` p. 2)
- Single filer with `-$400,000` Schedule C business loss and `$50,000` other trade/business gain (`l8 = $50,000`), plus `$10,000` non-business stock capital gain (`l3 = $10,000`):
  - `l2 = -$400,000`, `l3 = $10,000`, `l8 = $50,000` -> `l9 = -$340,000`.
  - `l10 = $10,000`, `l11 = $0`, `l12 = $10,000`, `l13 = -$10,000`.
  - `l14 = -$340,000 + (-$10,000) = -$350,000`.
  - `l15 = $256,000` -> `l16 = -$350,000 + $256,000 = -$94,000` -> **`us.sch1.l8p = $94,000`** NOL carryforward to TY2027!

---

## 3. Form 8814 — Parents' Election To Report Child's Interest and Dividends (`IRC § 1(g)(7)`)

### 3.1 TY2026 Parameters (`params-phase6.toml`)

| Parameter | Value | Primary Citation |
| :--- | :--- | :--- |
| `f8814.unearned_threshold` | `$1,350` | `irs.rp-25-32.2025 § 4.02`; `irs.dft.f8814.2026` Line 13 |
| `f8814.base_amount` | `$2,700` | `irs.rp-25-32.2025 § 4.02`; `irs.dft.f8814.2026` Line 5 (`2 × $1,350`) |
| `f8814.max_tax_per_child` | `$135` | `irs.rp-25-32.2025 § 4.02`; `irs.dft.f8814.2026` Line 15 (`10% × $1,350`) |
| `f8814.gross_income_ceiling` | `$13,500` | `irs.rp-25-32.2025 § 4.02`; `irs.dft.f8814.2026` Line 4 (`10 × $1,350`) |
| `f8814.child_rate` | `0.10` (`1/10`) | `IRC § 1(g)(7)(B)(ii)`; `irs.dft.f8814.2026` Line 15 |

### 3.2 Per-Child Calculation (`us.f8814.child.{0..2}.*`, up to 3 children)

- **Inputs per child `i in 0..3`:**
  - `l1a` (taxable interest), `l1b` (tax-exempt interest), `l2a` (ordinary dividends incl. Alaska PFD), `l2b` (qualified dividends in `l2a`), `l3` (capital gain distributions), `alaska_pfd` (optional APFD included in `l2a` for NIIT exclusion, `i8814` p. 3), `special_cap_gain_dist` (`Money`/`Bool`: collectibles 28% / unrecaptured § 1250 / § 1202 -> `Unsupported`), `private_activity_bond_amt` (`Money`: child's AMT 1099-INT box 9 / 1099-DIV box 13 -> summed into `us.f8814.total_pab_interest` -> `us.f6251.l2g`, `i8814` p. 3).
  - Eligibility booleans (`parent_qualifies` default `true` per `i8814` pp. 2–3, `age_eligible` default `true`, `not_joint_return` default `true`, `no_withholding_or_est_tax` default `true`, `child_has_foreign_account_or_trust` `Bool` -> `Unsupported` if true per `i8814` p. 3 Schedule B Part III / Form 8938 note). Note `l4 <= $1,350` yields `$0` across `l9, l10, l12, l15` (`i8814` p. 2).
- **Line formulas (when child `i` active and eligible):**
  - `us.f8814.child.{i}.l4` = `l1a + l2a + l3`
  - **Ceiling check:** If `l4 >= $13,500`, emit **`Error`** diagnostic (*"Child's gross income is $13,500 or more; Form 8814 cannot be filed — child must file a separate return / Form 8615"*) and set transferred outputs (`l9, l10, l12, l15`) to `$0`.
  - If `l2b > l2a`, emit **`Error`** (*"Qualified dividends (line 2b) cannot exceed ordinary dividends (line 2a)"*).
  - `us.f8814.child.{i}.l5` = `$2,700`
  - `us.f8814.child.{i}.l6` = `max(0, l4 - $2,700)`
  - If `l6 == $0` OR (`l2b == $0 && l3 == $0`):
    - `l7 = 0`, `l8 = 0`, `l9 = $0`, `l10 = $0`, `l11 = $0`, `l12 = l6`.
  - Else:
    - `l7` = `round_4(l2b / l4)`
    - `l8` = `round_4(l3 / l4)`
    - `l9` = `round_dollars(l6 * l7)` (child's qualified dividends included on parents' return)
    - `l10` = `round_dollars(l6 * l8)` (child's capital gain distributions)
    - `l11` = `l9 + l10`
    - `l12` = `max(0, l6 - l11)` (child's other interest/ordinary dividends -> `Schedule 1 line 8z`)
  - **Part II:**
    - `l13` = `$1,350`
    - `l14` = `max(0, l4 - $1,350)`
    - `l15` = `round_dollars(min(l14, $1,350) * 0.10)` (capped at `$135`)

### 3.3 Parent Return Routing & Integration (`irs.dft.i8814.2026` pp. 3–5)

- **Totals across `i in 0..3`:** `us.f8814.total_l9`, `us.f8814.total_l10`, `us.f8814.total_l12`, `us.f8814.total_l15`, `us.f8814.line_c_multiple` (`>= 2` active children), `us.f8814.total_pab_interest`.
- **No double-counting routing:**
  1. **Form 1040 Lines 3a, 3b, Schedule B:**
     - `us.schb.l5` adds `us.f8814.total_l9` -> flows through `us.schb.l6` -> **`us.f1040.l3b`** AND triggers `us.schb.required` if `us.schb.l6 > $1,500` (`i8814` p. 5).
     - **`us.f1040.l3a`** adds `us.f8814.total_l9`.
     - Checkbox `us.f1040.l3c.form8814` (`Bool`): true when `us.f8814.total_l9 > $0` (covers `irs.dft.f1040.2026` Line 3c boxes `1 Line 3a` and `2 Line 3b`).
  2. **Schedule D Line 13 / Form 1040 Lines 7a, 7b:**
     - `us.schd.l13` (`capital.rs`): when `us.capital.schedule_required`, equals `us.documents.capital_gain_distributions + us.f8814.total_l10`.
     - **`us.f1040.l7a`** (`f1040.rs`): when `us.capital.schedule_required`, reads `us.schd.l16`/`l21` (already containing `us.f8814.total_l10`); otherwise equals `us.documents.capital_gain_distributions + us.f8814.total_l10`.
     - `us.f1040.l7b.noschd`: true when `!schedule_required && l7a > $0`; new `us.f1040.l7b.child` bool: true when `us.f8814.total_l10 > $0`.
     - `f6251.rs` Line 48: check `us.f1040.l7a > $0` when `!schedule_required`.
  3. **Schedule 1 Line 8z & EIC Investment Income:**
     - `us.sch1.l8z` adds `us.f8814.total_l12`.
     - `us.eic.investment_income` (`eic.rs`) adds `us.f8814.total_l12` (Pub 596 Worksheet 1; `total_l9` and `total_l10` already flow via `1040 l3b` and `l7a`).
  4. **Form 1040 Line 16 & Box 1 ("8814"):**
     - `us.f1040.l16` adds `us.f8814.total_l15` to computed regular/QDCGT/Schedule D tax.
     - New `us.f1040.l16.box1_8814` bool: true when `us.f8814.total_l15 > $0`.
  5. **NIIT (`Form 8960 Line 12`):** `f8960.l12` already sees `l3b` (`total_l9`), `l7a` (`total_l10`), and MAGI (`l11b`); add non-Alaska-PFD `l12` (`us.f8814.total_l12_nii`, where for each child with `non_pref = l1a + (l2a - l2b) > $0`, `l12_nii = max(0, l12 - round_dollars(l12 * min(alaska_pfd, l2a - l2b) / non_pref))`) to `f8960.l12` (`i8814` p. 3).
  6. **AMT (`Form 6251 Line 2g`):** `f6251.l2g` includes `us.f8814.total_pab_interest` (`i8814` p. 3).
- **Boundary cleanup:** Remove `us.f8814.*` wildcard `Unsupported` guard from `boundaries.rs`.

### 3.4 Worked Example (`Form 8814`, verified against `i8814--dft.pdf` pp. 4–5 Example)
- Child age 6, `$2,190` qualified dividends (`l2a = l2b = $2,190`), `$610` capital gain distribution (`l3 = $610`), `$0` interest:
  - `l4 = $2,800`, `l5 = $2,700`, `l6 = $100`.
  - Exact 4-decimal ratios: `l7 = 2190/2800 = 0.7821`, `l8 = 610/2800 = 0.2179`.
  - `l9 = round_dollars($100 * 0.7821) = $78` (parents' `1040 l3a/l3b`), `l10 = round_dollars($100 * 0.2179) = $22` (parents' `Sch D l13` / `1040 l7a`), `l11 = $100`, `l12 = $0` (`Sch 1 l8z`).
  - Part II: `l13 = $1,350`, `l14 = $2,800 - $1,350 = $1,450 >= $1,350` -> **`l15 = $135`** (`1040 l16`).

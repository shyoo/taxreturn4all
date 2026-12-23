# Form 2210 Part III Regular Method (Section A & Section B Penalty Worksheet) — TY2025

| | |
|---|---|
| Form | `f2210` (Part III — Regular Method: Section A Lines 10–18 & Section B Penalty Worksheet Lines 1a–14 → Line 19 → `us.f1040.l38`) |
| Sources | `irs.blank.f2210.2025`, `irs.f2210.2025`, `irs.i2210.2025`, `irs.i1040gi.2025` |
| Author | Track B Spec Author, 2026-11-20 |
| Verifier | Track B Spec Verifier (Wave 2, 2026-11-19) |
| Scope | Extends [`f2210.md`](f2210.md) (Flowchart, Part I Lines 1–9, Part II Boxes A–E). **Supported:** Part III Section A (`l10`–`l18` across Columns `(a)` `4/15/25`, `(b)` `6/15/25`, `(c)` `9/15/25`, `(d)` `1/15/26`) with equal quarterly installments and default 1/4 withholding allocation, plus **Part III Section B (`Worksheet for Form 2210, Part III, Section B—Figure the Penalty`, Lines 1a–14)** using exact 2025–2026 statutory quarterly IRS underpayment interest rates (`7%`), `Table 2` full-period day counts, `Table 4-1` calendar day differences, FIFO chronological payment allocation across columns, `us.f2210.l19` whole-dollar penalty, and transfer to Form 1040 Line 38 (`us.f1040.l38`) when Regular Method penalty computation is enabled. **Unsupported:** `Schedule AI` (Annualized Income Installment Method, `Box C`), penalty waiver codes and requests (`Box A` full waiver, `Box B` partial waiver, and federally declared disaster relief), actual-date withholding election (`Box D`), Form 2210-F (farmers and fishers), Form 1040-NR, Form 1041 (estates and trusts), and IRC § 965 / § 1062 elections. |

---

## 1. Statutory Architecture & Filing / Computation Rules

Under IRC § 6654 and `irs.i2210.2025` p. 1, Part I (Lines 1–9) establishes whether any underpayment penalty may apply (`f2210.md`). There is **no short method** on the 2025 Form 2210 (`f2210.md`, Open Questions).

### 1.1 Part I Gates & Flowchart Outcomes (`irs.f2210.2025` p. 1; `irs.i2210.2025` pp. 1, 4)
1. **No penalty (`l19 = $0`, `us.f1040.l38 = $0`, don't file Form 2210):**
   - `us.f2210.l4 < $1,000` or `us.f2210.l7 < $1,000`; OR
   - Exception 1 (`us.prior.no_tax_liability_2024 = true`, U.S. citizen/resident alien all of 2024, 12-month 2024 tax year); OR
   - `us.f2210.l6 >= us.f2210.l9` (file Page 1 only if `Box E` applies).
2. **Penalty may apply (`l9 > l6`):**
   - **No Part II box applies (`Box A–E` all false):** Taxpayer is **not required** to figure the penalty or file Form 2210 (IRS will figure and bill), **OR** taxpayer may use Part III as a worksheet, compute `l19`, and enter the penalty on `us.f1040.l38` without filing Form 2210 (`irs.f2210.2025` p. 1; `irs.i2210.2025` p. 1 *"Other Methods of Figuring the Penalty"*).
   - **`Box E` applies (and not `B`, `C`, `D`):** File Page 1 of Form 2210; taxpayer may leave `l38` blank for IRS billing or compute Part III as a worksheet and enter `l19` on `us.f1040.l38`.
   - **`Box A`, `B`, `C`, or `D` applies:** Explicitly **`Unsupported`** in this specification (see § 4).

---

## 2. Inputs

Extends Part I & Part II inputs in [`f2210.md`](f2210.md#inputs):

| Fact id | Type | Meaning | Constraint / Default | Source |
|---|---|---|---|---|
| `us.f2210.compute_regular_penalty` | Bool | Compute Part III Regular Method penalty and populate `us.f1040.l38` (vs. Phase-1 "leave blank / IRS bills") | `false` (Phase 1 default) or `true` when Regular Method is active | `irs.f2210.2025` p. 1; `irs.i2210.2025` p. 1 |
| `us.f2210.prior_overpayment_applied` | Money | 2024 overpayment applied to 2025 estimated tax | `>= 0`; treated as paid on `2025-04-15` if 2024 return fully paid by `4/15/25`, else on payment date | `irs.i2210.2025` p. 4, Line 11 |
| `us.f2210.prior_overpayment_date` | Date | Effective date of applied 2024 overpayment if generated from a payment after `4/15/25` | Default `2025-04-15` | `irs.i2210.2025` p. 4, Line 11 |
| `us.estimated_payment.<i>.date` | Date | Date of 2025 estimated tax payment `i` (postmark date if mailed) | `2025-01-01..=2026-04-15` | `irs.i2210.2025` p. 4, Table 1 |
| `us.estimated_payment.<i>.amount` | Money | Amount of 2025 estimated tax payment `i` | `>= 0` | `irs.i2210.2025` p. 4, Table 1 |
| `us.f2210.return_filed_date` | Date | Date 2025 return is filed (or planned filing date); capped at `2026-04-15` | Default `2026-04-15` | `irs.i2210.2025` p. 4, Table 1 & Line 11 |
| `us.f2210.return_balance_paid` | Money | Balance due paid with the 2025 return | `>= 0` | `irs.i2210.2025` p. 4, Table 1 & Line 11 |

### 2.1 Statutory Parameters (TY2025–2026)

To be registered under `[estimated_tax.penalty]` in `crates/t4a-fed-2025/params.toml` (zero floats in computation — use exact rational `t4a_money::Rate`):

| Parameter | Value | Exact `Rate` / Value | Citation |
|---|---|---|---|
| Installment fraction | `25%` (`1/4`) | `Rate::new(1, 4)` | `irs.f2210.2025` p. 2, Line 10 |
| Payment due dates (`(a)–(d)`) | `2025-04-15`, `2025-06-15`, `2025-09-15`, `2026-01-15` | Calendar dates (`2025-06-15` was Sunday → `2025-06-16` timely for Line 11) | `irs.f2210.2025` p. 2; `irs.i2210.2025` pp. 1, 4 |
| Early return / full-pay cutoff | `2026-01-31` | Calendar date | `irs.i2210.2025` p. 4, Line 11 |
| Day-count denominator | `365` | `365` | `irs.i2210.2025` p. 7, Penalty Worksheet |
| Rate Period 1 (`04/16/25–06/30/25`) | `7%` (`0.07`), starts `(a) 04/15/25`, `(b) 06/15/25`; full days `76`, `15` | `Rate::new(7, 100)` | `irs.i2210.2025` pp. 5, 7, Table 2 & Lines 2–4 |
| Rate Period 2 (`07/01/25–09/30/25`) | `7%` (`0.07`), starts `(a) 06/30/25`, `(b) 06/30/25`, `(c) 09/15/25`; full days `92`, `92`, `15` | `Rate::new(7, 100)` | `irs.i2210.2025` pp. 5, 7, Table 2 & Lines 5–7 |
| Rate Period 3 (`10/01/25–12/31/25`) | `7%` (`0.07`), starts `(a) 09/30/25`, `(b) 09/30/25`, `(c) 09/30/25`; full days `92`, `92`, `92` | `Rate::new(7, 100)` | `irs.i2210.2025` pp. 5, 7, Table 2 & Lines 8–10 |
| Rate Period 4 (`01/01/26–04/15/26`) | `7%` (`0.07`), starts `(a) 12/31/25`, `(b) 12/31/25`, `(c) 12/31/25`, `(d) 01/15/26`; full days `105`, `105`, `105`, `90` | `Rate::new(7, 100)` | `irs.i2210.2025` pp. 5, 7, Table 2 & Lines 11–13 |

---

## 3. Lines & Exact Computation Rules

Columns are indexed `<c> ∈ {a, b, c, d}` for due dates `(a) 04/15/25`, `(b) 06/15/25`, `(c) 09/15/25`, and `(d) 01/15/26`.

### 3.1 Part III, Section A — Figure Your Underpayment (Lines 10–18)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f2210.l10.<c>` | 10 Required installments | `us.f2210.l9.mul_rate(Rate::new(1, 4)).round_dollars()` in each column `(a)`–`(d)` (`Box C` / Schedule AI → `Unsupported`) | whole dollars | `irs.f2210.2025` p. 2, Line 10; `irs.i2210.2025` p. 4 |
| `us.f2210.l11.<c>` | 11 Estimated tax paid and tax withheld | `us.f2210.l6.mul_rate(Rate::new(1, 4)).round_dollars()` (equal-quarters withholding; `Box D` → `Unsupported`) PLUS dated estimated tax payments (and `prior_overpayment_applied`) whose effective payment date falls in `<c>`'s window: `(a)` `<= 2025-04-15`; `(b)` `(2025-04-15, 2025-06-15]` (including Monday `2025-06-16` per Sunday rule); `(c)` `(2025-06-15, 2025-09-15]`; `(d)` `(2025-09-15, 2026-01-15]`, PLUS `return_balance_paid` in `(d)` ONLY if `return_filed_date <= 2026-01-31` and tax is paid in full by `2026-01-31`. Stop if `l11.<c> >= l10.<c>` for all `<c>`. | whole dollars | `irs.f2210.2025` p. 2, Line 11; `irs.i2210.2025` pp. 1, 4 |
| `us.f2210.l12.<c>` | 12 Previous column overpayment | `(a)`: `$0` (blank). `(b)–(d)`: `l18.<prev>` | whole dollars | `irs.f2210.2025` p. 2, Line 12 |
| `us.f2210.l13.<c>` | 13 Add lines 11 and 12 | `(a)`: `$0` (unused). `(b)–(d)`: `l11.<c> + l12.<c>` | whole dollars | `irs.f2210.2025` p. 2, Line 13 |
| `us.f2210.l14.<c>` | 14 Prior column lines 16 + 17 | `(a)`: `$0` (unused). `(b)–(d)`: `l16.<prev> + l17.<prev>` | whole dollars | `irs.f2210.2025` p. 2, Line 14 |
| `us.f2210.l15.<c>` | 15 Net available payment | `(a)`: `l11.a`. `(b)–(d)`: `max(0, l13.<c> - l14.<c>)` | whole dollars | `irs.f2210.2025` p. 2, Line 15 |
| `us.f2210.l16.<c>` | 16 Unabsorbed prior shortfall | `(a)`: `$0` (unused). `(b)–(d)`: if `l15.<c> == 0` then `l14.<c> - l13.<c>` else `$0` | whole dollars | `irs.f2210.2025` p. 2, Line 16 |
| `us.f2210.l17.<c>` | 17 Underpayment | If `l10.<c> >= l15.<c>`: `l10.<c> - l15.<c>` else `$0` | whole dollars | `irs.f2210.2025` p. 2, Line 17 |
| `us.f2210.l18.<c>` | 18 Overpayment | If `l15.<c> > l10.<c>`: `l15.<c> - l10.<c>` else `$0` | whole dollars | `irs.f2210.2025` p. 2, Line 18 |

*(Weekend/Holiday Normalization Rule, `irs.i2210.2025` pp. 1, 4: For `2025-06-15` [Sunday], a payment made on `2025-06-16` is normalized to effective date `2025-06-15` for Line 11 and Line 1b placement; Table 2 and Table 4-1 day counts always measure from the printed due date `06/15/25`.)*

### 3.2 Part III, Section B — Penalty Worksheet (`irs.i2210.2025` pp. 4–8)

#### Chronological FIFO Payment Allocation (`Line 1a` & `Line 1b`, `irs.i2210.2025` pp. 4, 6–8)
Let due dates be `d_0 = 2025-04-15`, `d_1 = 2025-06-15`, `d_2 = 2025-09-15`, `d_3 = 2026-01-15`, and final cutoff `d_4 = 2026-04-15`.
1. Initialize `rem[c] = l17.<c>` for `c ∈ {0, 1, 2, 3}` (`Line 1a`).
2. Collect all payments made **strictly after `2025-04-15`** through `2026-04-15`, sorted chronologically by effective payment date `t` (weekend-normalized):
   - All `us.estimated_payment.*` (and any post-`4/15/25` `prior_overpayment_applied`) with `t > 2025-04-15`;
   - Equal-quarter Q2–Q4 withholding (`wh_q = us.f2210.l6.mul_rate(Rate::new(1, 4)).round_dollars()`) on effective dates `2025-06-15`, `2025-09-15`, and `2026-01-15` (if `wh_q > $0`) per **IRC § 6654(b)(2) & (g)(1)**, `irs.i2210.2025` p. 4 (`Table 1`), and `irs.i2210.2025` p. 1 (*"Other Methods of Figuring the Penalty"*) — see § 7 Decision 1;
   - `us.f2210.return_balance_paid` with effective date `min(return_filed_date, 2026-04-15)` (if `return_filed_date > 2026-01-15`; if `return_filed_date <= 2026-01-31` and paid in full, it was already placed in `l11.d`, so its date falls in `(d_3, 2026-01-31]` only for any unpaid earlier-column underpayments `c < 3` if applicable; see § 4).
3. For each payment `(t, amt)` in chronological order:
   - Determine the Section A column index `k ∈ {1, 2, 3, 4}` whose window contains `t`: `k = 1` if `t <= d_1`, `k = 2` if `d_1 < t <= d_2`, `k = 3` if `d_2 < t <= d_3`, `k = 4` if `t > d_3`.
   - Apply `amt` sequentially to columns `c = 0, 1, ..., k - 1` (`t > d_c` strictly):
     - If `rem[c] > $0` and `amt > $0`: let `take = min(rem[c], amt)`. Record slice `(column = c, amount = take, start = d_c, end = min(t, 2026-04-15))` on Line 1b of column `c`; decrement `rem[c] -= take` and `amt -= take`.
   - Once `c == k` is reached, **discard any remaining `amt`** from the Line 1b pool because `t <= d_k` means Section A `l11[k]` already credited that excess against column `k` (or carried it forward via `l18[k]`) (`irs.i2210.2025` p. 6 Example 3 & p. 8).
4. After all payments are processed, for any column `c ∈ {0, 1, 2, 3}` with `rem[c] > $0`, record an unpaid slice `(column = c, amount = rem[c], start = d_c, end = 2026-04-15)`.

#### Rate-Period Slice Penalty Calculation (Lines 2–14)
Define the four statutory 2025–2026 rate periods `(rp_start, rp_end, rate_num = 7, rate_den = 100)`:
- **Rate Period 1 (`Lines 2–4`):** `(2025-04-15, 2025-06-30)` — applies to columns `(a)` (`start >= 2025-04-15`, max `76` days) and `(b)` (`start >= 2025-06-15`, max `15` days).
- **Rate Period 2 (`Lines 5–7`):** `(2025-06-30, 2025-09-30)` — applies to columns `(a)`, `(b)` (`max 92` days), and `(c)` (`start >= 2025-09-15`, max `15` days).
- **Rate Period 3 (`Lines 8–10`):** `(2025-09-30, 2025-12-31)` — applies to columns `(a)`, `(b)`, `(c)` (`max 92` days).
- **Rate Period 4 (`Lines 11–13`):** `(2025-12-31, 2026-04-15)` — applies to columns `(a)`, `(b)`, `(c)` (`max 105` days), and `(d)` (`start >= 2026-01-15`, max `90` days).

For each slice `(c, amount, slice_start, slice_end)` and each rate period `rp ∈ {1, 2, 3, 4}`:
- `eff_start = max(slice_start, rp_start)`
- `eff_end = min(slice_end, rp_end)`
- If `eff_end > eff_start`:
  - `days = (eff_end - eff_start).days`
  - Exact rational multiplier (zero floats):
    $$\text{rate} = \text{Rate::new}(\text{days} \times 7, \, 365 \times 100) = \text{Rate::new}(\text{days} \times 7, \, 36500)$$
  - Slice rate-period penalty (in cents, rounded half away from zero to the cent):
    $$\text{pen}_{c, \text{rp}} = \text{amount.mul\_rate}(\text{rate})$$

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f2210.ws.b.l1a.<c>` | Worksheet 1a Underpayment | `us.f2210.l17.<c>` | whole dollars | `irs.i2210.2025` p. 7, Line 1a |
| `us.f2210.ws.b.l3.<c>` | Worksheet 3 RP1 days (`04/16–06/30/25`) | Days from `04/15/25` (`(a)`) or `06/15/25` (`(b)`) to payment or `06/30/25` (max `76` / `15`) | integer days | `irs.i2210.2025` pp. 5, 7, Line 3 & Table 2 |
| `us.f2210.ws.b.l4.<c>` | Worksheet 4 RP1 penalty (`7%`) | `Σ_slices slice.mul_rate(Rate::new(days * 7, 36500))` | cents | `irs.i2210.2025` p. 7, Line 4 |
| `us.f2210.ws.b.l6.<c>` | Worksheet 6 RP2 days (`07/01–09/30/25`) | Days from `06/30/25` (`(a),(b)`) or `09/15/25` (`(c)`) to payment or `09/30/25` (max `92` / `92` / `15`) | integer days | `irs.i2210.2025` pp. 5, 7, Line 6 & Table 2 |
| `us.f2210.ws.b.l7.<c>` | Worksheet 7 RP2 penalty (`7%`) | `Σ_slices slice.mul_rate(Rate::new(days * 7, 36500))` | cents | `irs.i2210.2025` p. 7, Line 7 |
| `us.f2210.ws.b.l9.<c>` | Worksheet 9 RP3 days (`10/01–12/31/25`) | Days from `09/30/25` (`(a)–(c)`) to payment or `12/31/25` (max `92`) | integer days | `irs.i2210.2025` pp. 5, 7, Line 9 & Table 2 |
| `us.f2210.ws.b.l10.<c>` | Worksheet 10 RP3 penalty (`7%`) | `Σ_slices slice.mul_rate(Rate::new(days * 7, 36500))` | cents | `irs.i2210.2025` p. 7, Line 10 |
| `us.f2210.ws.b.l12.<c>` | Worksheet 12 RP4 days (`01/01–04/15/26`) | Days from `12/31/25` (`(a)–(c)`) or `01/15/26` (`(d)`) to payment or `04/15/26` (max `105` / `90`) | integer days | `irs.i2210.2025` pp. 5, 7, Line 12 & Table 2 |
| `us.f2210.ws.b.l13.<c>` | Worksheet 13 RP4 penalty (`7%`) | `Σ_slices slice.mul_rate(Rate::new(days * 7, 36500))` | cents | `irs.i2210.2025` p. 7, Line 13 |
| `us.f2210.ws.b.l14` | Worksheet 14 Total penalty | Sum of `l4.<c> + l7.<c> + l10.<c> + l13.<c>` across all columns `(a)–(d)` | cents | `irs.i2210.2025` p. 7, Line 14 |
| `us.f2210.l19` | 19 Penalty | `us.f2210.ws.b.l14.round_dollars()` (whole-dollar election at form line boundary) | whole dollars | `irs.f2210.2025` p. 2, Line 19; `irs.i1040gi.2025` |
| `us.f1040.l38` | 38 Estimated tax penalty | `us.f2210.l19` when `compute_regular_penalty = true` (else `$0` / blank if leaving to IRS billing). `l34 = max(0, l33 - l24)` is unchanged; `l37 = max(0, l24 + l38 - l33)`; `l36` capped at `max(0, l34 - l38)`; and `l35a = max(0, l34 - l38 - l36)` so `l35a + l36 + l38 = l34` when `l38 <= l34`, and `l35a = l36 = $0, l37 = l38 - l34` if `l38 > l34` | whole dollars | `irs.f2210.2025` p. 2, Line 19; `irs.i1040gi.2025` p. 65 |

---

## 4. Conditions, Edge Cases & `Unsupported` Boundaries

1. **`Schedule AI` Annualized Income Installment Method (`Box C` — Explicitly `Unsupported`):**
   - When `us.f2210.boxC = true` or `us.f2210.uneven_income = true`, emit `unsupported.f2210.annualized` (`irs.f2210.2025` p. 3; `irs.i2210.2025` pp. 8–10).
2. **Waiver Codes & Requests (`Box A` / `Box B` / Disaster Relief — Explicitly `Unsupported`):**
   - `us.f2210.boxA` / `us.f2210.request_full_waiver` (waiver of entire penalty due to retirement after age 62, disability, or casualty/disaster; `irs.f2210.2025` Box A; `irs.i2210.2025` p. 2) → emit `unsupported.f2210.full_waiver`.
   - `us.f2210.boxB` (partial waiver request; `irs.f2210.2025` Box B; `irs.i2210.2025` p. 2) → emit `unsupported.f2210.partial_waiver`.
   - Federally declared disaster postponement relief (`irs.i2210.2025` p. 2) → `Unsupported`.
3. **Actual Withholding Dates (`Box D` — `Unsupported`):**
   - `us.f2210.boxD` / `us.f2210.actual_withholding_dates` → emit `unsupported.f2210.actual_withholding` (`irs.f2210.2025` Box D; `irs.i2210.2025` p. 4).
4. **Other Explicit `Unsupported` Boundaries:**
   - Form 2210-F (`us.farm_fish_two_thirds = true`), Form 1040-NR, Form 1041 (estates and trusts), and IRC § 965 / § 1062 (`Notice 2026-3`) elections (`irs.i2210.2025` pp. 1–4).
5. **Early Return & Full Payment by January 31, 2026 (`irs.i2210.2025` p. 4, Line 11):**
   - Including `return_balance_paid` in `l11.d` eliminates any penalty on the January 15, 2026 installment (`l17.d = $0`). Any unpaid underpayment from Columns `(a)`–`(c)` stops accruing interest on `return_filed_date` via `Line 1b`.

---

## 5. Worked Examples from Sources (`irs.i2210.2025` pp. 4–8)

| Source | Inputs | Expected |
|---|---|---|
| `i2210 (2025) p. 4`, Ex. 1 | 2024 overpayment `$1,000` (filed `4/1/25`); WH `$4,000`; ES `$500` on `9/15/25` and `1/15/26` | `l11`: `(a) $2,000`, `(b) $1,000`, `(c) $1,500`, `(d) $1,500` |
| `i2210 (2025) p. 4`, Ex. 2 | `$500` underpayment after `4/15/25`; `$1,200` paid `6/10/25` for `6/15` installment | `$500` applied to April (`56` days: `4/15` to `6/10`); `$700` remaining for June |
| `i2210 (2025) pp. 6, 8`, Ex. 3 & Ex. 4 | `l10 = $4,000` each; ES payments `04/30 $2,000`, `06/15 $3,000`, `09/15 $4,000`, `01/15 $4,000` | Section A `l17` (`Line 1a`): `(a) $4,000`, `(b) $3,000`, `(c) $3,000`, `(d) $3,000`. Section B `Line 1b`: `(a) 04/30 $2,000, 06/15 $2,000` (`15` and `61` days on Line 3); `(b) 09/15 $3,000`; `(c) 01/15 $3,000`; `(d) none` |
| `i2210 (2025) p. 6`, Table 4-1 Ex. | Due `June 15` (`61`), paid `Nov 4` (`203`) | `203 - 61 = 142` days late (`15` RP1 + `92` RP2 + `35` RP3) |

---

## 6. Changes from Prior Spec (`f2210.md`)

- `f2210.md` specified Part I, Part II, and Part III Section A while leaving Section B (`us.f2210.l19`) and `us.f1040.l38` computation as `Unsupported` in Phase 1.
- This spec adds the complete **Part III Section B Penalty Worksheet** (`Lines 1a–14`), `Table 2` / `Table 4-1` day counts, `7%` quarterly statutory rate periods, and `us.f2210.l19` → `us.f1040.l38` computation, while explicitly keeping `Schedule AI` (`Box C`), waiver codes (`Box A` and `Box B`), and `Box D` `Unsupported`.

---

## 7. Resolved Wave 3 Design Decisions & AcroForm Mapping

1. **Section B Chronological Withholding Treatment (Resolved — IRC § 6654(g)(1) & `Table 1` Rule):**
   - **Rule:** Include Q2–Q4 equal-quarter withholding (`wh_q = us.f2210.l6.mul_rate(Rate::new(1, 4)).round_dollars()`) in the Section B FIFO chronological payment pool on effective dates `2025-06-15`, `2025-09-15`, and `2026-01-15` (consistent with `Table 1` on `irs.i2210.2025` p. 4, Section A `l11.<c>`, and NY `IT-2105.9-I` p. 3 Rule 1). Q1 withholding (`4/15/25`) is never added to the Section B pool because it already reduced `l17.a` via `l11.a`.
   - **Legal & Mathematical Basis:** Under **IRC § 6654(g)(1)**, equal quarters of withholding are deemed paid on each installment due date, and under **IRC § 6654(b)(2)**, underpayment interest stops on *"the date on which such portion is paid."* Because Section A `Lines 11–17` already apply Q2–Q4 withholding against prior `l14` (`l16 + l17`) and push the remaining shortfall into later columns' `l17`, omitting Q2–Q4 withholding from Section B (per the literal text of `irs.i2210.2025` p. 6 Line 1b) would charge interest on **both** the earlier column's `l17` through `4/15/26` **and** the later column's `l17`, double-counting principal whenever `1/4 * l6 < l10` without intervening cash estimated payments. Including `wh_q` on `6/15`, `9/15`, and `1/15` is expressly authorized by `irs.i2210.2025` p. 1 (*"Other Methods of Figuring the Penalty"*: *"You don't have to use the method used on Form 2210 as long as you enter the correct penalty amount"*), leaves cases with `l6 == $0` (`PR3`) or early cash payments (`PR4`) completely unchanged, and matches IRS billing under IRC § 6654.
2. **`us.f1040.l34` / `l35a` / `l36` / `l37` / `l38` Wiring in `f1040.rs` (Resolved):**
   - In `crates/t4a-fed-2025/src/rules/f1040.rs` lines 496–521, `us.f1040.l34` (`max(0, l33 - l24)`) is already exact and **must not change**. However, `l37` (`max(0, l24 - l33)`), `l35a` (`max(0, l34 - l36)`), and `l36` (`min(requested, l34)`) currently ignore `us.f1040.l38`.
   - In Wave 3, update `f1040.rs` per `irs.i1040gi.2025` p. 65 (*"Figuring the Penalty"*) to:
     - `us.f1040.l36`: cap at `net_overpayment = (l34 - l38).non_negative()` (emits error if `requested > net_overpayment`);
     - `us.f1040.l35a`: `(l34 - l38 - l36).non_negative()`;
     - `us.f1040.l37`: `(l24 + l38 - l33).non_negative()` (handles both regular balance due and the `l38 > l34` overpayment-exhausted case `l37 = l38 - l34`).
   - Because `us.f2210.compute_regular_penalty` defaults to `false` (keeping `l38 = $0` unless opted in or `entered_penalty > $0`), this Wave 3 update preserves **100%** of existing ATS and parity test expectations.
3. **Verified AcroForm Widget Names (`irs.blank.f2210.2025.pdf` Pages 1–2 for `forms/2025/f2210.fields.toml`):**
   - *(Note: `forms/2025/f2210.fields.toml` currently points `pdf` at `forms/official/2025/f2210.pdf` and covers only Page 1 Lines 1–9; `irs.blank.f2210.2025.pdf` uses identical `topmostSubform[0].PageN[0].*` XFA widget paths.)*
   - **Page 1 Checkboxes (Flowchart & Part II):**
     - Flowchart *"Is line 9 more than line 6?"*: `topmostSubform[0].Page1[0].c1_1[0]` (`No`), `c1_1[1]` (`Yes`)
     - Part II Boxes `A`–`E`: `c1_2[0]` (`Box A`), `c1_3[0]` (`Box B`), `c1_4[0]` (`Box C`), `c1_5[0]` (`Box D`), `c1_6[0]` (`Box E`)
   - **Page 2 (Part III Section A Lines 10–18, Columns `(a)`–`(d)`, & Section B Line 19):**
     - Line 10 `(a)–(d)`: `topmostSubform[0].Page2[0].f2_1[0]`, `f2_2[0]`, `f2_3[0]`, `f2_4[0]`
     - Line 11 `(a)–(d)`: `f2_5[0]`, `f2_6[0]`, `f2_7[0]`, `f2_8[0]`
     - Line 12 `(a)–(d)`: `f2_9[0]` *(col `(a)` unused/blank)*, `f2_10[0]`, `f2_11[0]`, `f2_12[0]`
     - Line 13 `(a)–(d)`: `f2_13[0]` *(col `(a)` unused/blank)*, `f2_14[0]`, `f2_15[0]`, `f2_16[0]`
     - Line 14 `(a)–(d)`: `f2_17[0]` *(col `(a)` unused/blank)*, `f2_18[0]`, `f2_19[0]`, `f2_20[0]`
     - Line 15 `(a)–(d)`: `f2_21[0]`, `f2_22[0]`, `f2_23[0]`, `f2_24[0]`
     - Line 16 `(a)–(d)`: `f2_25[0]` *(col `(a)` unused/blank)*, `f2_26[0]`, `f2_27[0]`, `f2_28[0]`
     - Line 17 `(a)–(d)`: `f2_29[0]`, `f2_30[0]`, `f2_31[0]`, `f2_32[0]`
     - Line 18 `(a)–(d)`: `f2_33[0]`, `f2_34[0]`, `f2_35[0]`, `f2_36[0]`
     - Line 19 (Penalty): `topmostSubform[0].Page2[0].f2_37[0]` (`rect=[504.0, 299.97, 576.0, 311.97]`)
   - **Page 3 (`Schedule AI`, `f3_1[0]`–`f3_144[0]`):** All Page 3 widgets belong to `Schedule AI` (`Box C`), which remains explicitly `Unsupported`.

---

## Verification Log

- **Verifier:** Track B Spec Verifier (Wave 2, 2026-11-19) against cached official PDFs (`irs.blank.f2210.2025.pdf` pp. 1–3, `irs.f2210.2025.pdf` pp. 1–3, `irs.i2210.2025.pdf` pp. 1–11, `irs.f1040.2025.pdf` p. 2, `irs.i1040gi.2025.pdf` p. 65) and codebase (`crates/t4a-fed-2025/src/rules/f1040.rs`, `crates/t4a-fed-2025/src/rules/f2210.rs`, `forms/2025/f2210.fields.toml`).
- **Checks Passed:**
  - Verified Part I flowchart/safe-harbor gates and Part II `Box A`–`E` rules (`irs.f2210.2025` p. 1; `irs.i2210.2025` pp. 1–4).
  - Verified Section A (`Lines 10–18`, `f2210.2025` p. 2) including `2025-06-15` Sunday normalization (`irs.i2210.2025` pp. 1, 4) and `1/31/26` early-return rule (`irs.i2210.2025` p. 4).
  - Verified Section B Penalty Worksheet (`Lines 1a–14`, `irs.i2210.2025` pp. 5–8): `7%` interest rate across all 4 rate periods (`04/16–06/30/25`, `07/01–09/30/25`, `10/01–12/31/25`, `01/01–04/15/26`), `365`-day denominator, `Table 2` full-period day counts (`76/15`, `92/92/15`, `92/92/92`, `105/105/105/90`), `Table 4-1` calendar day indices, and instruction examples (`Ex. 1–4` and `Table 4-1 Ex.`).
  - Verified `Unsupported` boundaries (`Schedule AI` / `Box C`, `Box A` / `Box B` / disaster relief, `Box D`, Form 2210-F, 1040-NR, 1041, § 965 / § 1062).
- **Resolutions & Updates Applied:**
  - Resolved Open Question 1: Section B FIFO payment pool includes Q2–Q4 equal-quarter withholding (`round_dollars(l6 * 1/4)`) on `2025-06-15`, `2025-09-15`, and `2026-01-15` per IRC § 6654(b)(2) & (g)(1), `irs.i2210.2025` p. 1 (*"Other Methods"*), and `Table 1`, preventing principal double-counting.
  - Resolved Open Question 2: Specified exact Wave 3 `f1040.rs` wiring (`l34` unchanged; `l36` capped at `max(0, l34 - l38)`; `l35a = max(0, l34 - l38 - l36)`; `l37 = max(0, l24 + l38 - l33)`) and confirmed zero impact on existing ATS/parity tests while `compute_regular_penalty` defaults to `false`.
  - Recorded complete verified Page 1–2 AcroForm widget names (`c1_1`–`c1_6`, `f2_1[0]`–`f2_37[0]`) for Wave 3 `f2210.fields.toml` completion.

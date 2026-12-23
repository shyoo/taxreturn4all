# Form IT-2105.9 Part 3 Regular Method (Schedule A & Schedule B) — TY2025

| | |
|---|---|
| Form | `it2105_9` (Part 3 — Regular Method: Schedule A Lines 25–29 & Schedule B Lines 30–39 → `ny.it201.l81` / `ny.it203.l71`) |
| Sources | `nys.blank.it2105-9.2025`, `nys.it2105-9i.2025`, `nys.blank.it201.2025`, `nys.it201i.2025`, `nys.blank.it203.2025`, `nys.it203i.2025` |
| Author | Track B Spec Author, 2026-11-20 |
| Verifier | Track B Spec Verifier (Wave 2, 2026-11-19) |
| Scope | Extends [`ny7-it2105_9-it209-it227.md`](ny7-it2105_9-it209-it227.md) (Part 1 Lines 1–17 and Part 2 Short Method Lines 18–24). **Supported:** Part 3 Regular Method across Columns A–D (`4/15/25`, `6/15/25`, `9/15/25`, `1/15/26`), including Schedule A quarterly required installments (`l25`), equal-quarter vs. actual-date withholding allocation (`l26`), dated estimated payments and 2024 overpayment carryforwards (`l26`), period-to-period overpayment/underpayment carryforward (`l27`–`l29`), Schedule B (`l30`–`l39`) with statutory 2025–2026 9.5% interest rate periods, `Tables 1–4` chronological payment application, exact two-step 4-decimal / 5-decimal rational truncation multipliers, and transfer of Line 39 penalty to `ny.it201.l81` or `ny.it203.l71`. **Unsupported:** Annualized Income Installment Method (`Worksheet 1` NYS, `Worksheet 2` NYC, `Worksheet 3` Yonkers, `Worksheets 4a/4b/4c` MCTMT, and `Income percentage worksheet A`), farmers/fishermen (`Form 2210F`), estates/trusts (`Form IT-205` / `IT-205-A`), penalty waivers / Exceptions 3 & 4 (death, retirement after age 62 / disability), 90-day surviving spouse first-installment extension, and MFS separate-form penalty splitting. |

---

## 1. Statutory Architecture & Selection Between Part 2 and Part 3

Under New York Tax Law § 685(c) and Administrative Code of the City of New York § 11-1785(c) (`nys.it2105-9i.2025` p. 1), Part 1 (Lines 1–17) determines whether any penalty gate applies and computes `Line 17` (Required Annual Payment = smaller of 90% of current-year tax on Line 13 or 100%/110% of prior-year 12-month tax on Line 16; `ny7-it2105_9-it209-it227.md § 1.1`).

### 1.1 Part 1 Gates (Preconditions to Part 3)
No penalty is owed (stop; `ny.it2105_9.l39 = $0`, `ny.it201.l81` / `ny.it203.l71 = $0`) if any of the following Part 1 conditions hold (`nys.it2105-9i.2025` pp. 1–2):
1. `ny.it2105_9.l15 < $300`, or when subject to more than one tax (`NYS`, `NYC`, `Yonkers`), `ny.it2105_9.l15 < ny.it2105_9.ws_l15.f` (`e * $300`, where MCTMT entry `d = 0`).
2. Prior-year zero-tax exception: taxpayer had $0 NY tax liability in 2024, filed (or would have filed) a full 12-month 2024 return, and was a NYS resident all of 2024 or a nonresident/part-year resident with NY source income (`nys.it2105-9i.2025` p. 1 Exception 2).
3. `ny.it2105_9.l14 >= ny.it2105_9.l17` (withholding alone covers Required Annual Payment).

### 1.2 Eligibility for Part 2 Short Method vs. Required Part 3 Regular Method
- **Part 2 Short Method (Lines 18–24)** is allowed **only** if the taxpayer (`nys.blank.it2105-9.2025` p. 1; `nys.it2105-9i.2025` p. 2):
  - Paid withholding tax and/or paid four equal estimated tax installments on or before the due dates (`4/15/25`, `6/15/25`, `9/15/25`, `1/15/26`), or made no estimated tax payments; AND
  - Made **no** late estimated tax payments; AND
  - Does **not** elect actual-date withholding proof (`ny.it2105_9.actual_withholding_dates = false`); AND
  - Does **not** use the annualized income installment method.
- **Part 3 Regular Method (Lines 25–39)** is **mandatory** whenever any estimated tax payment was made late, estimated tax installments were unequal, or the taxpayer proves actual withholding dates (`nys.it2105-9i.2025` pp. 1–3). It may also be elected voluntarily when early payments make Regular Method more favorable than Short Method (`nys.it2105-9i.2025` p. 2 Note).
- When Part 3 Regular Method is active (`uses_regular_method` is true or Short Method eligibility fails due to unequal/late payments or actual-date withholding), `ny.it2105_9.l24` (Short Method) is left blank / `$0` and `ny.it2105_9.l39` transfers to Form IT-201 Line 81 (`ny.it201.l81`) or Form IT-203 Line 71 (`ny.it203.l71`).

---

## 2. Inputs

Extends Part 1 inputs in [`ny7-it2105_9-it209-it227.md § 2.1`](ny7-it2105_9-it209-it227.md#21-form-it-21059-facts):

| Fact id | Type | Meaning | Constraint / Default | Source |
|---|---|---|---|---|
| `ny.it2105_9.uses_regular_method` | Bool | Force Part 3 Regular Method (also auto-selected if payments are unequal/late or actual-date withholding is elected) | `false` | `nys.blank.it2105-9.2025` p. 1; `nys.it2105-9i.2025` p. 2 |
| `ny.it2105_9.actual_withholding_dates` | Bool | Taxpayer proves actual dates NY tax was withheld rather than 1/4 equal quarters | `false` (default 1/4 per due date) | `nys.it2105-9i.2025` pp. 1, 3 |
| `ny.it2105_9.withholding_event.<i>.date` | Date | Actual date of withholding event `i` (`YYYY-MM-DD`, within TY2025) | Required if `actual_withholding_dates = true`; sum must equal `ny.it2105_9.l14` | `nys.it2105-9i.2025` pp. 1, 3 |
| `ny.it2105_9.withholding_event.<i>.amount` | Money | Amount of NYS/NYC/Yonkers tax withheld on `withholding_event.<i>.date` | `>= 0` | `nys.it2105-9i.2025` pp. 1, 3 |
| `ny.it2105_9.prior_overpayment_applied` | Money | 2024 NY overpayment applied to 2025 estimated tax | `>= 0`; treated as paid on `2025-04-15` unless generated after `4/15/25` | `nys.it2105-9i.2025` p. 3; `ny.it201.l75` / `ny.it203.l65` |
| `ny.it2105_9.estimated_payment.<i>.date` | Date | Date of 2025 estimated tax payment `i` (`YYYY-MM-DD`, up to `2026-04-15`) | `>= 2025-01-01` and `<= 2026-04-15` | `nys.it2105-9i.2025` p. 3, Tables 1–4 |
| `ny.it2105_9.estimated_payment.<i>.amount` | Money | Amount of 2025 estimated tax payment `i` (NYS + NYC + Yonkers + MCTMT; excludes IT-370 extension payment) | `>= 0` | `nys.it2105-9i.2025` pp. 2–3 |
| `ny.it2105_9.return_filed_date` | Date | Date 2025 NY return is filed (or `2026-04-15` if filed after due date) | Default `2026-04-15`; used for `1/31/26` early-return rule & Table 4 balance-due payment date | `nys.it2105-9i.2025` p. 3, Line 26 & Table 4 Rule 2 |
| `ny.it2105_9.return_balance_paid` | Money | Balance due paid with the 2025 NY return | `>= 0` | `nys.it2105-9i.2025` p. 3, Line 26 & Table 4 Rule 2 |
| `ny.it2105_9.annualized` | Bool | Taxpayer uses Annualized Income Installment Method (`Worksheets 1–4c`) | `false`; `true` → `Unsupported` | `nys.it2105-9i.2025` pp. 2, 4–8 |
| `ny.it2105_9.spouse_died_extension` | Bool | Surviving spouse 90-day extension for first installment | `false`; `true` → `Unsupported` (or deem timely if modeled) | `nys.it2105-9i.2025` pp. 1, 3 |

### 2.1 Statutory Parameters (TY2025–2026)

To be registered under `[it2105_9.regular]` in `crates/t4a-ny-2025/params.toml` (zero floats in computation — use exact integer numerators/denominators via `t4a_money::Rate`):

| Parameter | Value | Exact `Rate` / Value | Citation |
|---|---|---|---|
| Installment fraction | `1/4` (`25%`) | `Rate::new(1, 4)` | `nys.blank.it2105-9.2025` p. 1, Line 25 |
| Due dates (`A, B, C, D`) | `2025-04-15`, `2025-06-15`, `2025-09-15`, `2026-01-15` | Calendar dates | `nys.blank.it2105-9.2025` p. 1, Schedule A |
| Return due date (end of Period 4) | `2026-04-15` | Calendar date | `nys.blank.it2105-9.2025` p. 2, Line 37 |
| Early return / full-pay cutoff | `2026-01-31` | Calendar date | `nys.it2105-9i.2025` p. 3, Line 26 |
| Rate period 1 (`4/15/25–6/30/25`) interest rate | `9.5%` | `Rate::new(95, 1000)` | `nys.it2105-9i.2025` p. 1 |
| Rate period 2 (`7/1/25–9/30/25`) interest rate | `9.5%` | `Rate::new(95, 1000)` | `nys.it2105-9i.2025` p. 1 |
| Rate period 3 (`10/1/25–12/31/25`) interest rate | `9.5%` | `Rate::new(95, 1000)` | `nys.it2105-9i.2025` p. 1 |
| Rate period 4 (`1/1/26–4/15/26`) interest rate | `9.5%` | `Rate::new(95, 1000)` | `nys.it2105-9i.2025` p. 1 |
| Day-count denominator (2025 & 2026) | `365` days (non-leap years) | `365` | `nys.blank.it2105-9.2025` p. 2, Lines 31, 33, 35, 37 |
| Full-period factor Line 31 (`61` days: `4/15–6/15/25`) | `.01587` | `Rate::new(1587, 100_000)` | `nys.blank.it2105-9.2025` p. 2, Line 31 |
| Full-period factor Line 33 (`92` days: `6/15–9/15/25`) | `.02394` | `Rate::new(2394, 100_000)` | `nys.blank.it2105-9.2025` p. 2, Line 33 |
| Full-period factor Line 35a (`107` days: `9/15–12/31/25`) | `.02784` | `Rate::new(2784, 100_000)` | `nys.blank.it2105-9.2025` p. 2, Line 35 |
| Full-period factor Line 35b (`15` days: `1/1–1/15/26`) | `.00389` | `Rate::new(389, 100_000)` | `nys.blank.it2105-9.2025` p. 2, Line 35 |
| Full-period factor Line 35 Total (`9/15/25–1/15/26`) | `.03173` | `Rate::new(3173, 100_000)` | `nys.blank.it2105-9.2025` p. 2, Line 35 |
| Full-period factor Line 37 (`90` days: `1/15–4/15/26`) | `.02341` | `Rate::new(2341, 100_000)` | `nys.blank.it2105-9.2025` p. 2, Line 37 |

---

## 3. Lines & Exact Computation Rules

Columns are indexed `<col> ∈ {a, b, c, d}` corresponding to Form IT-2105.9 Columns `A (4/15/25)`, `B (6/15/25)`, `C (9/15/25)`, and `D (1/15/26)`.

### 3.1 Part 3 — Schedule A — Computing Your Underpayment (Lines 25–29)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it2105_9.l25.<col>` | 25 Required installments | `ny.it2105_9.l17.mul_rate(Rate::new(1, 4)).round_dollars()` in each column `a..d` (if annualized method → `Unsupported`) | whole dollars | `nys.blank.it2105-9.2025` p. 1, Line 25; `nys.it2105-9i.2025` p. 3 |
| `ny.it2105_9.l26.<col>` | 26 Estimated tax paid and tax withheld | Sum of (1) withholding allocated to `<col>` (`l14.mul_rate(Rate::new(1, 4)).round_dollars()` per column unless `actual_withholding_dates = true`, in which case sum of `withholding_event.*.amount` dated in `<col>`'s window), PLUS (2) `estimated_payment.*.amount` dated in `<col>`'s window (plus `prior_overpayment_applied` in col `a`), PLUS (3) `return_balance_paid` in col `d` ONLY if return is filed and all tax is paid in full by `2026-01-31`. Window boundaries: `a`: `<= 2025-04-15`; `b`: `(2025-04-15, 2025-06-15]`; `c`: `(2025-06-15, 2025-09-15]`; `d`: `(2025-09-15, 2026-01-15]` (with weekend/holiday rule: `2025-06-15` was Sunday, so a payment on Monday `2025-06-16` is timely in col `b`). | whole dollars | `nys.blank.it2105-9.2025` p. 1, Line 26; `nys.it2105-9i.2025` p. 3 |
| `ny.it2105_9.l27.<col>` | 27 Overpayment or underpayment from prior period | Blank/`$0` in col `a`. For `<col> ∈ {b, c, d}`: prior column's `l29` signed value (`+overpayment` or `-underpayment`). (Tracked in signed representation or paired `l27.<col>.overpayment` / `l27.<col>.underpayment`.) | whole dollars | `nys.blank.it2105-9.2025` p. 1, Line 27; `nys.it2105-9i.2025` p. 3 |
| `ny.it2105_9.l28.<col>` | 28 Net available payment for period | Col `a`: `l26.a`. Cols `b..d`: if `l27.<col>` is an overpayment, `l26.<col> + l27.<col>`; if `l27.<col>` is an underpayment, `l26.<col> - |l27.<col>|`. Note: `l28.<col>` **may be negative** when `l26.<col> < |l27.<col>|`. | whole dollars (signed) | `nys.blank.it2105-9.2025` p. 1, Line 28; `nys.it2105-9i.2025` p. 3 |
| `ny.it2105_9.l29.<col>.underpayment` | 29 Underpayment | If `l25.<col> >= l28.<col>`: `l25.<col> - l28.<col>` (note: when `l28.<col> < 0`, `l25.<col> - l28.<col> = l25.<col> + |l28.<col>|`, matching the instruction verbatim: *"your total underpayment at line 29 is the installment due at line 25 plus the line 28 amount"*). Else `$0`. | whole dollars | `nys.blank.it2105-9.2025` p. 1, Line 29; `nys.it2105-9i.2025` p. 3 |
| `ny.it2105_9.l29.<col>.overpayment` | 29 Overpayment | If `l28.<col> > l25.<col>`: `l28.<col> - l25.<col>`. Else `$0`. (Carried to next column's `l27` for `a, b, c`; col `d` overpayment has no further carryforward.) | whole dollars | `nys.blank.it2105-9.2025` p. 1, Line 29; `nys.it2105-9i.2025` p. 3 |

### 3.2 Part 3 — Schedule B — Computing the Penalty (Lines 30–39)

#### Payment Organization (`Tables 1–4`, `nys.it2105-9i.2025` p. 3)
Before evaluating Lines 31–38, payments are grouped into four chronological tables (`Table k` for Period `k ∈ {1, 2, 3, 4}` corresponding to columns `{a, b, c, d}`):
- **Table 1 (`Period 1: after 4/15/25 through 6/15/25`):** All estimated payments made in `(2025-04-15, 2025-06-15]` (with `2025-06-16` treated as `2025-06-15`), PLUS withholding:
  - Default equal quarters: `round_dollars(l14 * 1/4)` listed with date `2025-06-15`.
  - Actual-date withholding election: all `withholding_event` items dated in `(2025-04-15, 2025-06-15]` on their actual dates.
- **Table 2 (`Period 2: after 6/15/25 through 9/15/25`):** All estimated payments made in `(2025-06-15, 2025-09-15]`, PLUS `1/4` withholding on `2025-09-15` (or actual-date withholding events in `(2025-06-15, 2025-09-15]`).
- **Table 3 (`Period 3: after 9/15/25 through 1/15/26`):** All estimated payments made in `(2025-09-15, 2026-01-15]`, PLUS `1/4` withholding on `2026-01-15` (or actual-date withholding events in `(2025-09-15, 2026-01-15]`).
- **Table 4 (`Period 4: after 1/15/26 through 4/15/26`):** All estimated payments made in `(2026-01-15, 2026-04-15]`, PLUS `return_balance_paid` with date `min(return_filed_date, 2026-04-15)` (if `return_filed_date > 2026-01-15` and `<= 2026-04-15`; if filed after `2026-04-15`, use `2026-04-15` per `nys.it2105-9i.2025` p. 3 Table 4 Rule 2).

*(Note: Withholding attributable to `4/15/25` is NEVER listed in Tables 1–4 because it already reduced `l30.a` via `l26.a`. Also, if a taxpayer relies on the equal-quarter withholding rule, listing `1/4` of `l14` on `6/15`, `9/15`, and `1/15` produces the exact full-period factor `.01587`, `.02394`, `.03173` on those due dates, while allowing any earlier mid-period estimated payment to precede the due-date withholding chronologically.)*

#### Exact Two-Step Factor Truncation Function (`nys.it2105-9i.2025` p. 3 Note)
For any `days >= 0` within a single calendar year (365 days in both 2025 and 2026) and statutory annual rate `9.5%` (`95 / 1000`):
1. **Step 1 (4-decimal truncation of `days ÷ 365`, no rounding):**
   $$\text{ratio}_4 = \left\lfloor \frac{\text{days} \times 10{,}000}{365} \right\rfloor \quad \left(\text{represents } \frac{\text{ratio}_4}{10{,}000}\right)$$
2. **Step 2 (5-decimal truncation of `ratio_4 × 9.5%`, no rounding):**
   $$\text{factor}_5 = \left\lfloor \frac{\text{ratio}_4 \times 95}{100} \right\rfloor \quad \left(\text{exact `t4a_money::Rate` } = \text{Rate::new}(\text{factor}_5, \, 100{,}000)\right)$$

Check against every value printed on Form IT-2105.9 Page 2 and IT-2105.9-I pp. 3–4:
- `61` days: `floor(610_000 / 365) = 1671` (`.1671`) → `floor(1671 * 95 / 100) = 1587` (**`.01587`**, Line 31).
- `92` days: `floor(920_000 / 365) = 2520` (`.2520`) → `floor(2520 * 95 / 100) = 2394` (**`.02394`**, Line 33).
- `107` days: `floor(1_070_000 / 365) = 2931` (`.2931`) → `floor(2931 * 95 / 100) = 2784` (**`.02784`**, Line 35 part 1).
- `15` days: `floor(150_000 / 365) = 410` (`.0410`) → `floor(410 * 95 / 100) = 389` (**`.00389`**, Line 35 part 2; `.02784 + .00389 = .03173`, Line 35 total).
- `90` days: `floor(900_000 / 365) = 2465` (`.2465`) → `floor(2465 * 95 / 100) = 2341` (**`.02341`**, Line 37).
- `85` days (`IT-2105.9-I p. 3` Note): `floor(850_000 / 365) = 2328` (`.2328`) → `floor(2328 * 95 / 100) = 2211` (**`.02211`**).
- `21` days (`IT-2105.9-I p. 4` Ex. 2): `floor(210_000 / 365) = 575` (`.0575`) → `floor(575 * 95 / 100) = 546` (**`.00546`**).
- `11` days (`IT-2105.9-I p. 4` Ex. 3): `floor(110_000 / 365) = 301` (`.0301`) → `floor(301 * 95 / 100) = 285` (**`.00285`**).

#### Period Slice Algorithm for Lines 31–38
For each penalty period `k ∈ {1, 2, 3, 4}` (column `col ∈ {a, b, c, d}`, starting date `start_k`, ending date `end_k`):
- If `l30.<col> == $0`, skip Lines for period `k` (penalty = `$0`).
- Otherwise, let `rem = l30.<col>`. Sort all payments in `Table k` chronologically by `pay_date`.
- For each payment `(pay_date, pay_amt)` in `Table k` while `rem > $0`:
  - `applied = min(rem, pay_amt)`.
  - Compute factor `f` for `(start_k, min(pay_date, end_k))`:
    - For Periods `1, 2, 4`: `days = (min(pay_date, end_k) - start_k).days`; `f = nys_factor(days)`.
    - For **Period 3 (`9/15/25–1/15/26`, Line 35)** across the calendar year boundary (`nys.blank.it2105-9.2025` p. 2; `nys.it2105-9i.2025` p. 4):
      - If `pay_date <= 2025-12-31`: `days_2025 = (pay_date - 2025-09-15).days`; `f = nys_factor(days_2025)`.
      - If `2026-01-01 <= pay_date <= 2026-01-15`: `f_2025 = Rate::new(2784, 100_000)` (`107` days `9/15–12/31`), `days_2026 = (pay_date - 2025-12-31).days` (where Jan 1 = 1 day, ..., Jan 15 = 15 days), `f_2026 = nys_factor(days_2026)`, and total factor `f = f_2025 + f_2026`.
  - Accumulate slice penalty in cents: `period_cents += applied.mul_rate(f)`.
  - `rem -= applied`.
- If `rem > $0` after exhausting `Table k`, apply the full-period factor `full_f` (`0.01587`, `0.02394`, `0.03173`, or `0.02341`) to `rem`:
  - `period_cents += rem.mul_rate(full_f)`.
- Round `period_cents` to whole dollars at the line boundary (`period_cents.round_dollars()`) per `IT-2105.9-I p. 4 Example 3` (`$8.55 + $31.74 = $40.29 → $40`).

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ny.it2105_9.l30.<col>` | 30 Amount of underpayment (from line 29) | `ny.it2105_9.l29.<col>.underpayment` | whole dollars | `nys.blank.it2105-9.2025` p. 2, Line 30 |
| `ny.it2105_9.l31` | 31 Period 1 factor (`4/15/25–6/15/25`) | `.01587` if no Table 1 payments before `6/15/25`; else per-slice factor(s) `(days ÷ 365) × 9.5%` (5-decimal truncated) | 5-decimal `Rate` | `nys.blank.it2105-9.2025` p. 2, Line 31; `nys.it2105-9i.2025` pp. 3–4 |
| `ny.it2105_9.l32` | 32 Period 1 penalty | `round_dollars(Σ slice_i * factor_i)` on `l30.a` for `4/15/25–6/15/25` | whole dollars | `nys.blank.it2105-9.2025` p. 2, Line 32; `nys.it2105-9i.2025` pp. 3–4 |
| `ny.it2105_9.l33` | 33 Period 2 factor (`6/15/25–9/15/25`) | `.02394` if no Table 2 payments before `9/15/25`; else per-slice factor(s) `(days ÷ 365) × 9.5%` (5-decimal truncated) | 5-decimal `Rate` | `nys.blank.it2105-9.2025` p. 2, Line 33; `nys.it2105-9i.2025` p. 4 |
| `ny.it2105_9.l34` | 34 Period 2 penalty | `round_dollars(Σ slice_i * factor_i)` on `l30.b` for `6/15/25–9/15/25` | whole dollars | `nys.blank.it2105-9.2025` p. 2, Line 34; `nys.it2105-9i.2025` p. 4 |
| `ny.it2105_9.l35` | 35 Period 3 factor (`9/15/25–1/15/26`) | `.03173` (`.02784 + .00389`) if no Table 3 payments before `1/15/26`; else split `9/15–12/31` + `1/1–1/15` 5-decimal truncated sum | 5-decimal `Rate` | `nys.blank.it2105-9.2025` p. 2, Line 35; `nys.it2105-9i.2025` p. 4 |
| `ny.it2105_9.l36` | 36 Period 3 penalty | `round_dollars(Σ slice_i * factor_i)` on `l30.c` for `9/15/25–1/15/26` | whole dollars | `nys.blank.it2105-9.2025` p. 2, Line 36; `nys.it2105-9i.2025` p. 4 |
| `ny.it2105_9.l37` | 37 Period 4 factor (`1/15/26–4/15/26`) | `.02341` if no Table 4 payments before `4/15/26`; else per-slice factor(s) `(days ÷ 365) × 9.5%` (5-decimal truncated) | 5-decimal `Rate` | `nys.blank.it2105-9.2025` p. 2, Line 37; `nys.it2105-9i.2025` p. 4 |
| `ny.it2105_9.l38` | 38 Period 4 penalty | `round_dollars(Σ slice_i * factor_i)` on `l30.d` for `1/15/26–4/15/26` | whole dollars | `nys.blank.it2105-9.2025` p. 2, Line 38; `nys.it2105-9i.2025` p. 4 |
| `ny.it2105_9.l39` | 39 Total penalty (Regular Method) | `l32 + l34 + l36 + l38`. Flows to `ny.it201.l81` (Form IT-201 Line 81) or `ny.it203.l71` (Form IT-203 Line 71) when Regular Method is active | whole dollars | `nys.blank.it2105-9.2025` p. 2, Line 39 |

### 3.3 Base Return Integration (`ny.it201.l81` / `ny.it203.l71`)
- Define `ny.it2105_9.penalty`: if Part 1 gates pass (`l15 >= threshold` and `l14 < l17` and not prior-year zero tax):
  - If Part 3 Regular Method is active → `ny.it2105_9.l39` (and `ny.it2105_9.l24 = $0` / blank).
  - Else (Part 2 Short Method eligible and active) → `ny.it2105_9.l24` (and `ny.it2105_9.l39 = $0` / blank).
- `ny.estimated_tax_penalty_it2105_9` reads `ny.it2105_9.penalty`, flowing directly to `ny.it201.l81` (`IT-201-I p. 23`) and `ny.it203.l71` (`IT-203-I p. 28`), increasing amount owed or reducing overpayment dollar-for-dollar.

---

## 4. Conditions, Edge Cases & `Unsupported` Boundaries

1. **Annualized Income Installment Method (`Unsupported`):**
   - `Worksheet 1` (NYS), `Worksheet 2` (NYC), `Worksheet 3` (Yonkers), `Worksheets 4a/4b/4c` (MCTMT), and `Income percentage worksheet A` (`nys.it2105-9i.2025` pp. 2, 4–8) are **explicitly `Unsupported`**.
   - If `ny.it2105_9.annualized` (or `ny.it2105_9.uses_annualized_method`) is true, emit `Unsupported` diagnostic on `ny.it2105_9.l25` (`"Form IT-2105.9 Annualized Income Installment Method (Worksheets 1–4c) is not supported"`).
2. **Actual-Date Withholding Validation (`Error`):**
   - When `ny.it2105_9.actual_withholding_dates = true`, the sum of `ny.it2105_9.withholding_event.*.amount` must equal `ny.it2105_9.l14` (within whole-dollar rounding tolerance if applicable, otherwise exact match), and all dates must fall within `2025-01-01..=2025-12-31`; otherwise emit an `Error` diagnostic.
3. **2024 Overpayment Applied to 2025 Estimated Tax (`nys.it2105-9i.2025` p. 3; `nys.it201.l75` / `ny.it203.l65`):**
   - Treated as an estimated payment made on `2025-04-15` (Column A `l26.a`) when the 2024 return was paid by `4/15/25`.
4. **Early Return & Full Payment by January 31, 2026 (`nys.it2105-9i.2025` p. 3, Line 26):**
   - If `return_filed_date <= 2026-01-31` and full balance due is paid by `2026-01-31`, `return_balance_paid` is entered on `Line 26, Column D` (`l26.d`), reducing `l30.d` to `$0` and eliminating Period 4 (`1/15/26–4/15/26`) penalty; earlier-period underpayments in Columns A–C still accrue penalty across Periods 1–3 (`4/15/25–1/15/26`) via Schedule A and Tables 1–3.
5. **Weekend / Legal Holiday Due Date Rule:**
   - `2025-06-15` fell on a Sunday; an estimated tax payment made on Monday `2025-06-16` is treated as timely for Column B (`Line 26, Column B`), while Period 2 day-counting continues to start from `2025-06-15` (`92` days to `2025-09-15` = `.02394`) per Form IT-2105.9 Page 2 Line 33.
6. **Other Explicit `Unsupported` Boundaries:**
   - Farmers and fishermen (`>= 2/3` gross income from farming/fishing → must use federal Form 2210F).
   - Estates and trusts (`Form IT-205` / `IT-205-A`).
   - Penalty waivers / Exceptions 3 & 4 (death of taxpayer, retirement after age 62 or disability with reasonable cause) and 90-day surviving spouse first-installment extension.
   - MFS separate Form IT-2105.9 penalty splitting.

---

## 5. Worked Examples from Sources (`nys.it2105-9i.2025` pp. 3–4)

| Source | Inputs | Expected |
|---|---|---|
| `IT-2105.9-I p. 3`, Example 1 | `l30.a = $5,000`; no payments in Table 1 (`4/15–6/15`, 61 days) | `l31 = .01587`; `$5,000 × .01587 = $79.35` → **`l32 = $79`** |
| `IT-2105.9-I p. 4`, Example 2 | `l30.a = $5,000`; Table 1 payment of `$5,000` on `5/6/25` (`21` days from `4/15`) | `21 ÷ 365 = .0575 × 9.5% = .00546` → `l31 = .00546`; `$5,000 × .00546 = $27.30` → **`l32 = $27`** |
| `IT-2105.9-I p. 4`, Example 3 | `l30.a = $5,000`; Table 1 payment of `$3,000` on `4/26/25` (`11` days from `4/15`); remaining `$2,000` unpaid through `6/15/25` (`61` days) | Slice 1: `11 ÷ 365 = .0301 × 9.5% = .00285`, `$3,000 × .00285 = $8.55`. Slice 2: `.01587`, `$2,000 × .01587 = $31.74`. Sum `$8.55 + $31.74 = $40.29` → **`l32 = $40`** |
| `IT-2105.9-I p. 3`, Note | `85` days late in 2025 | `85 ÷ 365 = .2328 × 9.5% = .02211` |

---

## 6. Changes from Prior Spec (`ny7-it2105_9-it209-it227.md`)

- `ny7-it2105_9-it209-it227.md` (`t1385` / `t1338.6-wave2-ny7`) implemented Part 1 (Lines 1–17) and Part 2 Short Method (Lines 18–24) while marking all of Part 3 (`ny.it2105_9.part3`) as `Unsupported`.
- This spec enables **Part 3 Regular Method (Schedule A Lines 25–29 & Schedule B Lines 30–39)** using exact 2025–2026 statutory `9.5%` rates and two-step truncation arithmetic, while keeping the **Annualized Income Installment Method (`Worksheets 1–4c`)** explicitly `Unsupported`.

---

## 7. Resolved Wave 3 Design Decisions & AcroForm Mapping

1. **Line 25 `1/4` Rounding Rule (Resolved):** When `ny.it2105_9.l17` is not divisible by 4, compute `ny.it2105_9.l17.mul_rate(Rate::new(1, 4)).round_dollars()` uniformly in each of Columns A–D (`l25.a..l25.d`). This follows `nys.blank.it2105-9.2025` p. 1 (*"Enter ¼ of line 17 in each column"* on `.00` whole-dollar boxes) and `nys.it2105-9i.2025` p. 3 (*"the amount shown on line 17 divided by four"*), matches `f1040es.rs` (`l14a.mul_rate(Rate::new(1, 4)).round_dollars()`) and `f2210-regular.md` Line 10, and avoids undocumented Column D residual adjustments. Apply the same uniform `l14.mul_rate(Rate::new(1, 4)).round_dollars()` per column for equal-quarter withholding on `l26.a..l26.d`.
2. **Existing Diagnostic Separation in `ny7.rs` (Resolved):** In `crates/t4a-ny-2025/src/ny7.rs` lines 2019–2029, `ny.it2105_9.part3` and `ny.it2105_9.uses_regular_method` currently emit `Unsupported`. In Wave 3, narrow that `Unsupported` gate exclusively to `ny.it2105_9.annualized` (Annualized Income Installment Worksheets `1–4c`), `ny.it2105_9.farmers_fishermen`, `ny.it2105_9.waiver_requested`, and `ny.it2105_9.spouse_died_extension`.
3. **Verified AcroForm Widget Names (`nys.blank.it2105-9.2025.pdf` Pages 1–2 for `forms/2025/it2105_9.fields.toml`):**
   - **Page 1 (Schedule A, Lines 25–29):**
     - Line 25 (`ny.it2105_9.l25.<col>`): `25ad`, `25bd`, `25cd`, `25dd`
     - Line 26 (`ny.it2105_9.l26.<col>`): `26ad`, `26bd`, `26cd`, `26dd`
     - Line 27 (`ny.it2105_9.l27.<col>`): `27bd`, `27cd`, `27dd` (no Column A widget)
     - Line 28 (`ny.it2105_9.l28.<col>`): `28ad`, `28bd`, `28cd`, `28dd`
     - Line 29 (`ny.it2105_9.l29.<col>`): `29ad`, `29bd`, `29cd`, `29dd` (single widget per column for underpayment or overpayment)
   - **Page 2 (Schedule B, Lines 30–39):**
     - Line 30 (`ny.it2105_9.l30.<col>`): `30ad`, `30bd`, `30cd`, `30dd`
     - Line 31 (`ny.it2105_9.l31`): `31` (main Column A factor box, `rect=[240.5, 588.47, 324.0, 598.47]`); optional `- or -` breakdown widgets: `31 1` (end date), `31 2` (days), `31 3` (factor)
     - Line 32 (`ny.it2105_9.l32`): `32`
     - Line 33 (`ny.it2105_9.l33`): `33` (main Column B factor box, `rect=[324.06, 479.59, 407.56, 489.59]`); optional `- or -` breakdown widgets: `33 1` (end date), `33 2` (days), `33 3` (factor)
     - Line 34 (`ny.it2105_9.l34`): `34`
     - Line 35 (`ny.it2105_9.l35`): `35` (main Column C factor box, `rect=[408.5, 330.0, 492.0, 340.0]`); optional `- or -` breakdown widgets: `35 oct` (2025 end date), `1` (`rect=[189.0, 361.3, 213.35, 373.0]`, 2025 days), `35 oct total`, `35 jan` (2026 end date), `1` (`rect=[188.58, 347.0, 212.58, 358.0]`, 2026 days — **note duplicate `/T "1"` in official PDF**), `35 jan total`, `35 total`
     - Line 36 (`ny.it2105_9.l36`): `36`
     - Line 37 (`ny.it2105_9.l37`): `37` (main Column D factor box, `rect=[492.5, 250.0, 576.0, 260.0]`); optional `- or -` breakdown widgets: `37 1` (end date), `jan 15 1` (days), `jan 15 2` (factor)
     - Line 38 (`ny.it2105_9.l38`): **`38dd`** (note `dd` suffix)
     - Line 39 (`ny.it2105_9.l39`): **`39dd`** (note `dd` suffix)

---

## Verification Log

- **Verifier:** Track B Spec Verifier (Wave 2, 2026-11-19) against cached official PDFs (`nys.blank.it2105-9.2025.pdf` pp. 1–2, `nys.it2105-9i.2025.pdf` pp. 1–8, `nys.blank.it201.2025.pdf` pp. 3–4, `nys.it201i.2025.pdf` p. 23, `nys.blank.it203.2025.pdf` pp. 3–4, `nys.it203i.2025.pdf` p. 28) and codebase (`crates/t4a-ny-2025/src/ny7.rs`, `forms/2025/it2105_9.fields.toml`).
- **Checks Passed:**
  - Verified all Part 1 gates (`$300` single / `e * $300` multiple-tax threshold with MCTMT `d = 0`, 2024 zero-tax exception, `l14 >= l17`).
  - Verified Part 2 Short Method eligibility boundary (`nys.blank.it2105-9.2025` p. 1; `nys.it2105-9i.2025` p. 2).
  - Verified 2025–2026 statutory interest rate (`9.5%` across all 4 rate periods `4/15/25–4/15/26`, `nys.it2105-9i.2025` p. 1), `365`-day denominator, two-step 4-decimal / 5-decimal truncation rule (`nys.it2105-9i.2025` p. 3 Note), and all printed factors on `nys.blank.it2105-9.2025` p. 2 (`.01587`, `.02394`, `.02784 + .00389 = .03173`, `.02341`) and instruction examples (`.02211`, `.00546`, `.00285`, `$79`, `$27`, `$40`).
  - Verified Schedule A (`Lines 25–29` signed `Line 28` carryover) and Schedule B (`Tables 1–4`, `Lines 30–39`, Period 3 `12/31/25` year-boundary split, and `2025-06-15` Sunday rule).
  - Verified `Unsupported` boundary for `Worksheets 1–4c`, `Income percentage worksheet A`, farmers/fishermen, estates/trusts, waivers, and surviving spouse extension.
- **Corrections & Resolutions Applied:**
  - Corrected `IT-203-I` page citation for Form IT-203 Line 71 from `p. 25` to **`p. 28`** (`nys.it203i.2025.pdf` p. 28).
  - Clarified equal-quarter withholding rounding on `l26` (`l14.mul_rate(Rate::new(1, 4)).round_dollars()`) and clarified `1/31/26` early-return behavior across Periods 1–3 vs Period 4.
  - Resolved Wave 3 Line 25 `1/4` rounding decision and recorded the complete, PDF-verified Page 1–2 AcroForm widget map (including `38dd`/`39dd` and the duplicate `/T "1"` widget on Line 35).

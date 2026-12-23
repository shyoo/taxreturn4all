# Missouri Tier 2: Form MO-NRI (Missouri Income Percentage) & Form MO-CR (Credit for Income Taxes Paid to Other States or Political Subdivisions) — TY2026

| | |
|---|---|
| Form | `mo.monri` (`Form MO-NRI`), `mo.mocr` (`Form MO-CR`) on `Form MO-1040` Lines `31Y/31S`, `32Y/32S`, `33Y/33S` |
| Sources | **2026 Primary:** `modor.mo1040es.2026`, `modor.whformula.2026`, `modor.leg_changes.2026`, `modor.pension_faq.2026`<br>**Baseline Structural Reference (pending 2026 MO-NRI / MO-CR / MO-1040):** `modor.monri.2025`, `modor.mocr.2025`, `modor.f1040.2025`, `modor.i1040.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/mo/resident.md`](resident.md): **Form MO-NRI** (`Part-Year Resident` & `Nonresident` Missouri income percentage on `MO-1040 Lines 32Y/32S` and `Line 33Y/33S`, with whole-percent rounding `90.5% -> 91%` except exact percentage `< 0.5%`, capped at `100%`) and **Form MO-CR** (Full-Year Resident & electing Part-Year Resident credit for income tax paid to another U.S. state, DC, or political subdivision on `MO-1040 Lines 31Y/31S` with whole-percent / `< 0.5%` exact rule, capped at `100%`; enforcing mutual exclusivity of `MO-NRI` vs `MO-CR` and blocking nonresidents & foreign national taxes). Preserves Tier 1 gates (`mo.local_tax` St. Louis / Kansas City earnings tax, `mo.itemized_2026_pending`, `mo.mowftc_2026_cap_pending`, `mo.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mo.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `modor.monri.2025` Part A; `modor.i1040.2025` p. 5 |
| `mo.monri.mo_wages_y` | Money | Override for Taxpayer Missouri-source wages (`MO-NRI Part B Line A (Y)`). Defaults to `sum_state_w2_wages_for("MO", "taxpayer")` (or `sum_state_w2_wages("MO")` for single filers). | `modor.monri.2025` Part B Line A |
| `mo.monri.mo_wages_s` | Money | Override for Spouse Missouri-source wages on MFC (`MO-NRI Part B Line A (S)`). Defaults to `sum_state_w2_wages_for("MO", "spouse")`. | `modor.monri.2025` Part B Line A |
| `mo.monri.mo_other_income_y` | Money | Net MO-sourced non-wage income, federal adjustments, and MO modifications for Taxpayer (`MO-NRI Part B Lines B–O - Q + S - T -> U (Y)`, defaults `$0`) | `modor.monri.2025` Part B Lines B–U |
| `mo.monri.mo_other_income_s` | Money | Net MO-sourced non-wage income, federal adjustments, and MO modifications for Spouse (`MO-NRI Part B Lines B–O - Q + S - T -> U (S)`, defaults `$0`) | `modor.monri.2025` Part B Lines B–U |
| `mo.other_state_credit_claimed` | Bool | Claiming Resident Credit (`Form MO-CR`) | `modor.mocr.2025` p. 1, p. 3 |
| `mo.ostc.other_state` | Text | Other U.S. state USPS code, `"DC"`, or local political subdivision | `modor.mocr.2025` p. 3 |
| `mo.ostc.qualifying_income` | Money | Total Missouri AGI derived from sources in the other state (`MO-CR Line 7 (Y)` for single/combined primary; `mo.ostc.qualifying_income_s` optional for spouse) | `modor.mocr.2025` Lines 3–7 |
| `mo.ostc.qualifying_income_s` | Money | Optional Spouse `MO-CR Line 7 (S)` override on Married Filing Combined (`defaults $0` unless split) | `modor.mocr.2025` Line 7S |
| `mo.ostc.tax_paid` | Money | Tax imposed by the other state / political subdivision reduced by credits except withholding/estimated tax (`MO-CR Line 10 (Y)`, `mo.ostc.tax_paid_s` optional for spouse) | `modor.mocr.2025` Line 10 |
| `mo.ostc.tax_paid_s` | Money | Optional Spouse `MO-CR Line 10 (S)` override | `modor.mocr.2025` Line 10S |
| `mo.ostc.is_local_tax` | Bool | True if tax paid to a political subdivision of another U.S. state — **ALLOWED on `Form MO-CR`** (`modor.mocr.2025` p. 3) | `modor.mocr.2025` p. 3 |
| `mo.ostc.is_foreign` | Bool | True if tax paid to a foreign country or U.S. territory outside U.S. states/DC (`Error` & `$0`) | `modor.mocr.2025` p. 3 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mo.monri.l1y` / `l1s` | Missouri Income (`MO-NRI Part C Line 1Y/1S`) | `round_dollars((mo.monri.mo_wages_{y,s} + mo.monri.mo_other_income_{y,s}).non_negative())` (for PY/NR) | dollars | `modor.monri.2025` Part B Line U, Part C Line 1 |
| `mo.monri.l2y` / `l2s` | Taxpayer's total MO AGI (`MO-NRI Part C Line 2Y/2S`) | Copy `mo.f1040.l5y` / `mo.f1040.l5s` | dollars | `modor.monri.2025` Part C Line 2 |
| `mo.monri.l3y` / `l3s` / `mo.f1040.l32y` / `l32s` | Missouri income percentage (`MO-1040 Line 32Y/32S`) | Full-year (or PY electing `MO-CR`): `100%` (`1.00`). PY/NR using `MO-NRI`: `mo_pct_round(l1 / l2)` = `0` if `l1 <= 0` or `l2 <= 0`; `1.00` if `l1 >= l2`; if `0 < ratio < 0.005` (`< 0.5%`), preserve 6-decimal exact `Rate` (`round_6`); else round to whole percent (`decimal_places = 2`, `ROUND_HALF_UP`). | whole % (`<0.5%` exact) | `modor.monri.2025` Part C Line 3; `modor.f1040.2025` Line 32 |
| `mo.mocr.l8y` / `l8s` | MO-CR other-state percentage (`Line 8Y/8S`) | `mo_pct_round(qualifying_income / mo.f1040.l5{y,s})` (`0` if `<= 0`; `1.00` if `>= 100%`; `< 0.5%` exact `round_6`; else whole percent `ROUND_HALF_UP`) | whole % (`<0.5%` exact) | `modor.mocr.2025` Line 8 |
| `mo.mocr.l9y` / `l9s` | MO-CR maximum credit (`Line 9Y/9S`) | `round_dollars(mo.f1040.l30{y,s} * mo.mocr.l8{y,s})` | dollars | `modor.mocr.2025` Line 9 |
| `mo.mocr.l11y` / `l11s` / `mo.f1040.l31y` / `l31s` | Resident credit (`Form MO-CR Line 11` / `MO-1040 Line 31Y/31S`) | When `mo.other_state_credit_claimed = true` and eligible (`full_year_resident` or electing `part_year_resident` with `MO-1040 Line 32 = 100%`): `min(mo.mocr.l9{y,s}, tax_paid, mo.f1040.l30{y,s})`. `$0` for nonresidents or when `MO-NRI` is active. | dollars | `modor.mocr.2025` Line 11; `modor.f1040.2025` Line 31 |
| `mo.f1040.l33y` / `l33s` | Balance (`MO-1040 Line 33Y/33S`) | If `MO-NRI` applied (`residency == "nonresident"`, or `residency == "part_year_resident"` and `!mo.other_state_credit_claimed`): `round_dollars(mo.f1040.l30{y,s} * mo.f1040.l32{y,s})`. Otherwise: `(mo.f1040.l30{y,s} - mo.f1040.l31{y,s}).non_negative()`. Flows to `l35y/s` -> `l36` -> `mo.summary.total_tax`. | dollars | `modor.f1040.2025` Lines 31–33 |

## Conditions and edge cases

1. **Missouri Special Whole-Percent Rounding with `< 0.5%` Exact Rule (`MO-NRI Part C Line 3` & `MO-CR Line 8`):**
   - Both `MO-NRI` and `MO-CR` specify: *"If greater than 100%, enter 100%. Round to a whole percent such as 91% instead of 90.5% and 90% instead of 90.4%. However, if percentage is less than 0.5%, use exact percentage."*
   - Implementation: compute exact `raw = num / den`; if `raw >= 1` -> `Rate::ONE`; if `raw < Rate::new(5, 1000)` (`0.5%`) -> `raw.round_places(6)`; else -> `raw.round_places(2)` (`ROUND_HALF_UP`). Zero floats.
2. **Part-Year Resident Election & `MO-NRI` / `MO-CR` Mutual Exclusivity (`modor.i1040.2025` p. 5; `modor.f1040.2025` Line 33):**
   - Notice `MO-1040 Line 33` wording: *"Subtract Line 31 from Line 30; **OR** multiply Line 30 by percentage on Line 32."*
   - **Full-Year Resident:** Cannot use `MO-NRI` (`Line 32 = 100%`), MAY claim `MO-CR` on `Line 31`.
   - **Nonresident:** Must use `MO-NRI` (`Line 32`, `Line 31 = $0`). Claiming `mo.other_state_credit_claimed = true` as a nonresident emits `Error` & `$0`.
   - **Part-Year Resident:** Default is `MO-NRI` (`Line 32 * Line 30`). If `mo.other_state_credit_claimed = true`, per `MO-CR` p. 3 & `MO-1040` p. 5, the part-year resident elects resident taxation (`Line 32 = 100%`) and takes `MO-CR` on `Line 31` (`Line 30 - Line 31`). On a Married Filing Combined return (`Y`/`S`), mutual exclusivity applies per spouse: one spouse may use `MO-NRI` while the other elects `MO-CR` (`modor.i1040.2025` p. 9).
3. **Married Filing Combined (`Y`/`S` Columns) Split:**
   - `mo.rs` already defines `mo.f1040.l5y`/`l5s`, `mo.f1040.l29y`/`l29s`, `mo.f1040.l30y`/`l30s`, `mo.f1040.l31y`/`l31s`, `mo.f1040.l32y`/`l32s` (and `.pct`), and `mo.f1040.l33y`/`l33s` separately. Note `mo.ostc.qualifying_income` allocates up to `l5y` on `Y` (and any remainder or `mo.ostc.qualifying_income_s` override on `S` if MFC has spouse income), while `MO-NRI` allocates taxpayer vs spouse W-2 wages independently using W-2 `owner` (`taxpayer` vs `spouse`).
4. **No Reciprocity & Political Subdivision Allowance:**
   - Missouri has **no** interstate wage reciprocity agreements. `Form MO-CR` explicitly covers other U.S. states, DC, **and political subdivisions** (local city/county income taxes in another state), while excluding foreign countries (`mo.ostc.is_foreign -> Error`).
5. **Preserved Tier 1 Scope Gates & Conformance:**
   - `mo.local_tax`, `mo.itemized_2026_pending`, `mo.mowftc_2026_cap_pending`, and `mo.unsupported.*` remain active. Replace/update `fixtures/states/2026/mo/mo-nonresident-unsupported.toml` since nonresidents (`MO-NRI`) are now Tier-2 supported.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, Single TY2026 MO Std Ded `$16,100`, progressive brackets up to `4.7%` over `$9,436` = `$262.86 + 4.7% * (ti - 9436)`). At `$130,000` and `$251,000` FAGI (`> $125,000`), the MO federal tax deduction is `$0` (`modor.f1040.2025` Line 12):

| Scenario | Inputs | Expected |
|---|---|---|
| **MO Nonresident (zero MO source)** | Single, `mo.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `mo.monri.l1y = 0`, `mo.f1040.l32y = 0.00`, `mo.f1040.l33y = 0`, `mo.summary.total_tax = 0` |
| **MO Nonresident (mixed TX + MO W-2s)** | Single, `mo.residency = "nonresident"`, TX W-2 `$78,000` (`box15="TX"`), MO W-2 `$52,000` (`box15="MO"`, `$2,000` withheld) | `mo.f1040.l6 = 130000`, `mo.f1040.l29y = 113900`, `mo.f1040.l30y = 5173`, `mo.monri.l1y = 52000`, `mo.f1040.l32y = 0.40` (`40%`), `mo.f1040.l33y = 2069`, `mo.summary.total_tax = 2069`, `mo.summary.refund_or_owed = -69` |
| **MO Nonresident Sub-0.5% Exact Percentage** | Single, `mo.residency = "nonresident"`, TX W-2 `$250,000`, MO W-2 `$1,000` (`1000/251000 = 0.003984 < 0.005`) | `mo.f1040.l29y = 234900`, `mo.f1040.l30y = 10860`, `mo.f1040.l32y = 0.003984` (not rounded to `0%`), `mo.f1040.l33y = 43`, `mo.summary.total_tax = 43` |
| **MO Resident Form MO-CR (`NY`)** | Single, `mo.residency = "full_year_resident"`, MO W-2 `$78,000` + NY W-2 `$52,000` (`FAGI = $130,000`), `mo.other_state_credit_claimed = true`, `mo.ostc.other_state = "NY"`, `mo.ostc.qualifying_income = 52000`, `mo.ostc.tax_paid = 3000` | `mo.f1040.l30y = 5173`, `mo.mocr.l8y = 0.40`, `mo.mocr.l9y = 2069`, `mo.f1040.l31y = 2069`, `mo.f1040.l33y = 3104`, `mo.summary.total_tax = 3104` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly in `research/cache/`: `modor.monri.2025.pdf`, `modor.mocr.2025.pdf`, `modor.f1040.2025.pdf`, `modor.i1040.2025.pdf` (pp. 3–5, 9–10, 35–41), and `modor.mo1040es.2026.pdf`; cross-checked `crates/t4a-states-2026/{params/mo.toml,src/mo.rs}` (`mo.f1040.l29y`/`l30y`/`l31y`/`l32y`/`l33y` node IDs exact match).
  - **Corrections made:**
    1. Clarified `MO-NRI Part B` input mapping (`Lines B–O - Q + S - T -> U`), noted per-spouse `MO-NRI`/`MO-CR` mutual exclusivity on MFC (`modor.i1040.2025` p. 9), and confirmed no MO interstate wage reciprocity (`MO-CR` covers other U.S. states, DC, and political subdivisions, excluding foreign taxes).
    2. Removed scratch-pad drafting prose from Worked Examples and populated exact Python `Decimal` outputs for Worked Example #3 (`l29y = 234900`, `l30y = 10860`, `l32y = 0.003984`, `l33y = 43`).
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): all outputs (`0`, `5173`/`0.40`/`2069`/`-69`, `10860`/`0.003984`/`43`, `5173`/`0.40`/`2069`/`3104`) exact match.

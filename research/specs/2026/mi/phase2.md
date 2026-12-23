# Michigan Tier 2: Schedule NR (Part-Year / Nonresident) & MI-1040 Line 18 (OSTC) — TY2026

| | |
|---|---|
| Form | `mi.schnr` (`Schedule NR`) and `MI-1040 Line 18` on `Form MI-1040` / `Schedule 1` |
| Sources | **2026 Primary:** `mi-treasury.f446.2026`, `mi-treasury.mi1040es.2026`, `mi-treasury.rab2026-1.2026`, `mi-leg.mcl206-51.2026`, `mi-leg.mcl206-30.2026`<br>**Baseline Structural Reference (pending 2026 MI-1040 / Schedule NR release):** `mi-treasury.mi1040.2025`, `mi-treasury.mi1040-book.2025`, `mi-treasury.schedule1.2025`, `mi-treasury.schedule1-instr.2025`, `mi-treasury.schedule-nr.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/mi/resident.md`](resident.md): **Schedule NR** (`Part-Year Resident` & `Nonresident` Col A/B/C allocation, positive/negative out-of-state income routing to `Schedule 1 Lines 13 / 4`, exemption proration rounded to whole percent on `Line 18` -> `MI-1040 Line 15`, `IL / IN / KY / MN / OH / WI` wage reciprocity, and `Schedule 1` non-double-subtraction rule) and **MI-1040 Line 18** (`Income Tax Imposed by Government Units Outside Michigan` for full-year & part-year residents, whole-percent ratio over `MI-1040 Line 14`, local government exception even in reciprocal states, Canadian Form 777 boundary). Existing boundaries (`mi.local_tax` City of Detroit, `mi.retirement_2026_cap_pending`, `mi.tips_overtime_subtraction_2026`, `mi.special_exemption_2026_pending`, `mi.disabled_veteran_2026_pending`, `mi.stillbirth_2026_pending`, `us.sch1.l15`, `mi.use_tax`, and `mi.unsupported.*`) remain guarded `Unsupported`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mi.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `mi-treasury.schedule-nr.2025` Line 4 |
| `mi.nr.domicile_state` | Text | Nonresident domicile USPS code (triggers `IL`/`IN`/`KY`/`MN`/`OH`/`WI` wage reciprocity when set) | `mi-treasury.schedule-nr.2025` p. 2; `mi-treasury.mi1040-book.2025` p. 7 |
| `mi.nr.mixed_residency_joint` | Bool | True when MFJ return has one full-year resident spouse and one PY/NR spouse (requires Worksheet 6 -> emits `Unsupported`) | `mi-treasury.schedule-nr.2025` p. 2 |
| `mi.schnr.mi_wages` | Money | Override for MI-attributable wages (`Schedule NR Line 5 Col B`). Defaults to `sum_state_w2_wages("MI")` for NR (zeroed if reciprocal domicile) or `sum_state_w2_wages("MI")` for PY | `mi-treasury.schedule-nr.2025` Line 5 |
| `mi.schnr.mi_other_income` | Money | MI-attributable non-wage income minus MI-attributable federal Schedule 1 adjustments (`Schedule NR Lines 6–13 Col B` net; defaults `$0` so NR intangibles stay `$0`) | `mi-treasury.schedule-nr.2025` Lines 6–13 |
| `mi.schnr.mi_us_interest` | Money | MI-attributable portion of U.S. government bond interest not already excluded on `Schedule 1 Line 13` (PY/NR `Schedule 1` note p. 14; defaults `$0` for PY/NR) | `mi-treasury.schedule1-instr.2025` p. 14 |
| `mi.schnr.mi_social_security` | Money | MI-attributable portion of taxable Social Security not already excluded on `Schedule 1 Line 13` (PY/NR `Schedule 1` note p. 14; defaults `$0` for PY/NR) | `mi-treasury.schedule1-instr.2025` p. 14 |
| `mi.other_state_credit_claimed` | Bool | Claiming MI-1040 Line 18 credit (`Income Tax Imposed by Government Units Outside Michigan`) | `mi-treasury.mi1040-book.2025` pp. 10–11 |
| `mi.ostc.other_state` | Text | Other state USPS code or `"DC"` (`IL`/`IN`/`KY`/`MN`/`OH`/`WI` wage reciprocity check unless local) | `mi-treasury.mi1040-book.2025` pp. 7, 10 |
| `mi.ostc.qualifying_income` | Money | Out-of-state income subject to tax in both MI (while MI resident) and the other government unit (`MI-1040 Line 18 Step 1`) | `mi-treasury.mi1040-book.2025` p. 11 |
| `mi.ostc.tax_paid` | Money | Net income tax imposed by the other government unit (`MI-1040 Line 18a`) | `mi-treasury.mi1040-book.2025` p. 11 |
| `mi.ostc.non_wage_income` | Bool | True if income in reciprocal state is non-wage (business/rental) exempt from wage reciprocity block | `mi-treasury.mi1040-book.2025` p. 10 |
| `mi.ostc.is_local_tax` | Bool | True if tax was paid to a local government unit outside Michigan (allowed even when located in a reciprocal state) | `mi-treasury.mi1040-book.2025` p. 10 |
| `mi.ostc.is_canadian_province` | Bool | True if claiming credit for a Canadian province (`Form 777` + federal Form 1116 coordination -> emits `Unsupported`) | `mi-treasury.mi1040-book.2025` p. 11 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mi.schnr.l14_a` / `l17` | Schedule NR Total Income Col A | `mi.mi1040.l10` (FAGI) | dollars | `mi-treasury.schedule-nr.2025` Lines 14, 17 |
| `mi.schnr.l14_b` / `l16` | Schedule NR Michigan Income Col B | `mi_wages + mi.schnr.mi_other_income` (`mi_wages = $0` if NR from `IL/IN/KY/MN/OH/WI` without `mi.schnr.mi_wages` override; `$0` if full-year resident) | dollars | `mi-treasury.schedule-nr.2025` Lines 5–16 |
| `mi.schnr.l14_c` | Schedule NR Other State(s) Income Col C | `mi.schnr.l14_a - mi.schnr.l14_b` (`$0` if full-year resident) | dollars | `mi-treasury.schedule-nr.2025` Line 14 |
| `mi.sch1.l4` | Losses attributable to other states | For PY/NR: `(-mi.schnr.l14_c).non_negative()` when `l14_c < 0`, else `$0` -> feeds `mi.sch1.l9` -> `mi.mi1040.l11` | dollars | `mi-treasury.schedule-nr.2025` p. 2 Line 14; `mi-treasury.schedule1.2025` Line 4 |
| `mi.sch1.l13` | Income attributable to another state | For PY/NR: `mi.schnr.l14_c.non_negative()` when `l14_c > 0`, else `$0` -> feeds `mi.sch1.l31` | dollars | `mi-treasury.schedule-nr.2025` p. 2 Line 14; `mi-treasury.schedule1.2025` Line 13 |
| `mi.sch1.l10` / `l14` | U.S. gov interest / SS subtraction | Full-year: full FAGI amounts; PY/NR: `mi.schnr.mi_us_interest` / `mi.schnr.mi_social_security` (default `$0` for PY/NR so items already removed in `l13` are not double-subtracted) | dollars | `mi-treasury.schedule1-instr.2025` p. 14 |
| `mi.schnr.l15` | Full exemption allowance | Copy `mi.mi1040.l9f` | dollars | `mi-treasury.schedule-nr.2025` Line 15 |
| `mi.schnr.l18` | Schedule NR exemption percentage | For PY/NR: `0.00` if `l16 <= 0`; else `1.00` (`100%`) if `l16 >= l17` (including `l17 <= 0`); else `round_places(l16 / l17, 2)` | whole % (`2` dec) | `mi-treasury.schedule-nr.2025` Line 18 |
| `mi.schnr.l19` / `mi.mi1040.l15` | Prorated exemption allowance | Full-Year: `mi.mi1040.l9f`; PY/NR: `round_dollars(mi.schnr.l15 * mi.schnr.l18)` | dollars | `mi-treasury.schedule-nr.2025` Line 19 |
| `mi.mi1040.l18a` | Tax imposed by government units outside MI | `max(0, mi.ostc.tax_paid)` (`$0` if full-year nonresident or disallowed) | dollars | `mi-treasury.mi1040-book.2025` p. 11 |
| `mi.mi1040.l18b` | Allowable OSTC credit | Full-Year / Part-Year only: `ratio = clamp_unit(round_places(qualifying_income / mi.mi1040.l14, 2))` (`Step 1` whole percent); `limit = round_dollars(mi.mi1040.l17 * ratio)` (`Step 2`); `min(l18a, limit, mi.mi1040.l17)` (`Step 3`) -> reduces `mi.mi1040.l21` -> `mi.mi1040.l25` -> `mi.summary.total_tax` | dollars (ratio whole %) | `mi-treasury.mi1040-book.2025` pp. 10–11 |

## Conditions and edge cases

1. **Whole-Percent Rounding on `Schedule NR Line 18` & `MI-1040 Line 18 Step 1` (`decimal_places = 2` on decimal fraction):**
   - `MI-1040 Booklet p. 11 Example`: `$10,000 / $53,000 = 19%` (`0.188679... -> 0.19`), `$2,006 * 19% = $381.14 -> $381`. `Schedule NR Line 18` displays `"%"` and caps at `100%` (`"if line 16 is greater than line 17, enter 100%"`, so when `l16 > 0` and `l17 <= 0`, `l18 = 1.00`; when `l16 <= 0`, `l18 = 0.00`). Use `decimal_places = 2, cap_at_one = true` in `compute_apportionment_ratio` (with the `l16 > 0 && l16 >= l17 -> 1.00` guard on `Schedule NR Line 18`) and `eval_proportional_ostc`.
2. **Schedule NR Negative Column C Adds Back Out-of-State Losses (`mi.sch1.l4`):**
   - Per `Schedule NR` Line 14: *"If column C is greater than zero, enter it on Schedule 1, line 13. If column C is less than zero, enter it as a positive number on Schedule 1, line 4. Out-of-state losses cannot reduce Michigan taxable income."*
3. **Schedule 1 Non-Double-Subtraction Rule & Tier 3 Exemption Interaction (`mi-treasury.schedule1-instr.2025` pp. 14, 18):**
   - *"Nonresidents and part-year residents, subtract only income attributable to Michigan (Schedule NR, column B) that is not included on line 13."* Therefore, when `mi.residency != "full_year_resident"`, `mi.sch1.l10` and `mi.sch1.l14` use `mi.schnr.mi_us_interest` and `mi.schnr.mi_social_security` (default `$0` for both PY and NR), avoiding double subtraction of income already removed via `mi.sch1.l13`.
   - Per `Worksheet 2 Line 9` (`schedule1-instr.2025` p. 18), for nonresidents and part-year residents claiming the Tier 3 Michigan Standard Deduction (`mi.sch1.l26`), the `MI-1040 lines 9a + 9d` reduction is multiplied by `mi.schnr.l18` (while `Worksheet 2` Lines 4–5 continue to use total military/RR amounts).
4. **Interstate Wage Reciprocity (`IL, IN, KY, MN, OH, WI` — `mi-treasury.mi1040-book.2025` pp. 7, 10):**
   - **Nonresident working in MI:** MI W-2 wages received while domiciled in `IL, IN, KY, MN, OH, WI` are excluded from `Schedule NR Col B` (`$0`), so only non-wage MI income (e.g., MI lottery/rental) is taxed.
   - **Resident / Part-Year claiming `Line 18` OSTC:** No credit is allowed for *state*-level tax on wages earned in `IL, IN, KY, MN, OH, WI` -> if `mi.ostc.other_state` is reciprocal and `!mi.ostc.non_wage_income && !mi.ostc.is_local_tax`, emit `Error` and return `$0`. However, per p. 10, **local government unit** income taxes outside Michigan (even in reciprocal states, `mi.ostc.is_local_tax = true`) DO qualify!
5. **Nonresident OSTC & Canadian Province / EITC:**
   - Nonresidents cannot claim `MI-1040 Line 18` (`Error` if `mi.other_state_credit_claimed = true`).
   - Canadian provincial tax (`mi.ostc.is_canadian_province = true`) emits `Unsupported` (`Form 777` + `Form 1116` excess rule).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP` at 2 decimals for whole percentages, whole dollars for tax/credit):

| Scenario | Inputs | Expected |
|---|---|---|
| **MI Nonresident (zero MI source)** | Single, `mi.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`) | `mi.schnr.l14_b = 0`, `l14_c = 60000`, `mi.sch1.l13 = 60000`, `mi.schnr.l18 = 0%`, `mi.mi1040.l15 = 0`, `mi.mi1040.l16 = 0`, `mi.summary.total_tax = 0` |
| **MI Nonresident (mixed TX + MI)** | Single, `mi.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), MI W-2 `$40,000` (`box15="MI"`) | `mi.mi1040.l9f = 5900`, `mi.schnr.l14_b = 40000`, `l14_c = 60000`, `mi.sch1.l13 = 60000`, `mi.mi1040.l14 = 40000`, `l18 = 40%` (`0.40`), `l15 = 2360`, `l16 = 37640`, `l17 = 1600` (`37640 * 0.0425 = 1599.70`), `mi.summary.total_tax = 1600` |
| **MI Nonresident Reciprocity (`OH`)** | Single, `mi.residency = "nonresident"`, `mi.nr.domicile_state = "OH"`, MI W-2 `$45,000` (`box15="MI"`) | `mi.schnr.l14_b = 0`, `mi.sch1.l13 = 45000`, `mi.mi1040.l16 = 0`, `mi.summary.total_tax = 0` |
| **MI Resident OSTC (adapted Booklet p. 11 Example w/ TY2026 `$5,900` ex.)** | Single, `mi.residency = "full_year_resident"`, MI W-2 `$40,000` + NY W-2 `$10,000` + `$3,000` interest (`FAGI = $53,000`), `mi.other_state_credit_claimed = true`, `mi.ostc.other_state = "NY"`, `mi.ostc.qualifying_income = 10000`, `mi.ostc.tax_paid = 700` | `mi.mi1040.l14 = 53000`, `l9f = 5900`, `l16 = 47100`, `l17 = 2002` (`47100 * 0.0425 = 2001.75`), `ratio = 19%` (`10000/53000 = 0.1887 -> 0.19`), `limit = 380` (`2002 * 0.19 = 380.38`), `mi.mi1040.l18b = 380`, `mi.summary.total_tax = 1622` |
| **MI Nonresident Negative Col C Loss Addback (`sch1.l4`)** | Single, `mi.residency = "nonresident"`, MI W-2 `$50,000` (`box15="MI"`) + `-$10,000` out-of-state rental loss (`FAGI = $40,000`) | `mi.schnr.l14_a = 40000`, `l14_b = 50000`, `l14_c = -10000`, `mi.sch1.l4 = 10000`, `mi.sch1.l13 = 0`, `mi.mi1040.l14 = 50000`, `mi.schnr.l18 = 100%` (`1.00`), `l15 = 5900`, `l16 = 44100`, `l17 = 1874` (`44100 * 0.0425 = 1874.25`) |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/mi-treasury.schedule-nr.2025.pdf` (pp. 1–2), `research/cache/mi-treasury.schedule1.2025.pdf` (pp. 1–2), `research/cache/mi-treasury.schedule1-instr.2025.pdf` (pp. 13–18), `research/cache/mi-treasury.mi1040.2025.pdf` (pp. 1–3), and `research/cache/mi-treasury.mi1040-book.2025.pdf` (pp. 6–7, 10–11, 35). Cross-checked `crates/t4a-states-2026/{params/mi.toml,src/mi.rs}` (`4.25%` flat rate, `$5,900` personal exemption, `$1,500` dependent exemption, Tier 2/Tier 3 `Worksheet 2` logic, `mi.sch1.l10`/`l14`) and `crates/t4a-states-common/src/{apportionment.rs,ostc.rs}`.
  - Confirmed whole-percent (`decimal_places = 2`) rounding on `Schedule NR Line 18` and `MI-1040 Line 18 Step 1` (`10000/53000 -> 19%`), negative Col C routing to `Schedule 1 Line 4`, `Schedule 1` non-double-subtraction rule (`schedule1-instr` p. 14), `IL / IN / KY / MN / OH / WI` reciprocity (`mi1040-book` pp. 7, 10), local government unit outside MI exception even in reciprocal states (`mi1040-book` p. 10), and Canadian Form 777 / mixed-residency `Worksheet 6` `Unsupported` boundaries.
  - **Corrections made:**
    1. Added explicit `l16 > 0 && l16 >= l17 -> 1.00` rule on `mi.schnr.l18` so out-of-state losses driving `l17 <= 0` still grant `100%` exemption allowance per `Schedule NR Line 18` (`"if line 16 is greater than line 17, enter 100%"`).
    2. Clarified `$0` default for `mi.schnr.mi_us_interest` and `mi.schnr.mi_social_security` on both PY and NR returns to match `mi.schnr.mi_other_income` and prevent double subtraction.
    3. Documented `Worksheet 2 Line 9` (`schedule1-instr.2025` p. 18) prorating `MI-1040 lines 9a + 9d` by `mi.schnr.l18` for PY/NR Tier 3 Standard Deduction filers, and added a negative Col C loss addback (`mi.sch1.l4`) worked example.
  - Recomputed all 5 worked examples in Python `Decimal` (`ROUND_HALF_UP` at 2 decimals for whole percentages and whole dollars): exact match (`0`, `1600`, `0`, `380`/`1622`, `1874`).

# Minnesota Tier 2: Schedule M1NR (Nonresidents / Part-Year Residents) & Schedule M1CR (Credit for Income Tax Paid to Another State) — TY2026

| | |
|---|---|
| Form | `mn.m1nr` (`2026 Schedule M1NR`), `mn.m1cr` (`2026 Schedule M1CR`) on `2026 Form M1` & `2026 Schedule M1C` |
| Sources | **2026 Primary:** `mn-dor.m1nr.2026`, `mn-dor.m1cr.2026`, `mn-dor.m1.2026`, `mn-dor.m1-inst.2026`, `mn-dor.m1c.2026`, `mn-dor.m1m.2026`, `mn-leg.stat-290-06.2026` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/mn/resident.md`](resident.md): **2026 Schedule M1NR** (`Part-Year Resident` & `Nonresident` tax proration on `mn.m1.l13` using 5-decimal ratio capped at `1.00000`, `$15,300` minimum MN gross income threshold, and `MI`/`ND` wage reciprocity exclusion; **no** MN–WI wage reciprocity) and **2026 Schedule M1CR** (Full-Year & Part-Year Resident credit for tax paid to another U.S. state or DC on `mn.m1c.l3` / `mn.m1c.l19` / `mn.m1.l16` with 5-decimal ratios; Wisconsin `Schedule M1RCR`, Canadian provinces `Form 1116` worksheet, local/national taxes, nonresidents, and existing Tier-1 boundaries `mn.m1sa`, `mn.m1nc`, `mn.amt`, `mn.m1c` other lines, `mn.m1ref` remain guarded). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `mn.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `mn-dor.m1nr.2026` p. 3 |
| `mn.nr.domicile_state` | Text | Nonresident domicile USPS code (triggers `MI`/`ND` wage reciprocity on `mn.m1nr` Line 1 Col B when set to `"MI"` or `"ND"`) | `mn-dor.m1nr.2026` p. 4 |
| `mn.nr.joint_mixed_residency` | Bool | True when MFJ has mixed residency / allocation ambiguity requiring manual split override not provided (`Unsupported` if true) | `mn-dor.m1nr.2026` p. 3 |
| `mn.m1nr.mn_wages` | Money | Override for `M1NR Line 1 Col B` (MN-allocated wages). For NR defaults to `$0` if `mn.nr.domicile_state` is `"MI"` or `"ND"`, else `sum_state_w2_wages("MN")`; for PY defaults to `sum_state_w2_wages("MN")` (fallback `us.f1040.l1z` if no W-2 state codes). | `mn-dor.m1nr.2026` p. 4 |
| `mn.m1nr.mn_other_income` | Money | Gross MN non-wage income + M1NR Lines 9–14 additions allocated to MN (`M1NR Lines 2–14 Col B`, before `Line 27` adjustments/subtractions; defaults `$0` unless entered) | `mn-dor.m1nr.2026` pp. 1, 4–5 |
| `mn.m1nr.mn_subtractions` | Money | `M1NR Line 27 Col B` federal adjustments & subtractions (`Lines 16–26 Col B`, excluding nonresident U.S. bond interest and nonresident active military pay already excluded from Col B; defaults `$0`) | `mn-dor.m1nr.2026` pp. 2, 5–6 |
| `mn.other_state_credit_claimed` | Bool | Claiming Credit for Income Tax Paid to Another State (`Schedule M1CR`) | `mn-dor.m1cr.2026` p. 1 |
| `mn.ostc.other_state` | Text | Other U.S. state USPS code or `"DC"` (`"WI"` emits `Unsupported` directing to `Schedule M1RCR`; `"MI"`/`"ND"` wages blocked) | `mn-dor.m1cr.2026` pp. 1–2 |
| `mn.ostc.qualifying_income` | Money | AGI received while an MN resident that was taxed by the other state (`M1CR Line 1`) | `mn-dor.m1cr.2026` Lines 1, 3 |
| `mn.ostc.other_state_total_income` | Money | Part-year only: total income taxed by the other state before deductions/exemptions (`M1CR Line 8`; defaults to `qualifying_income` if omitted/zero for exact single-source PY double-taxed income) | `mn-dor.m1cr.2026` Line 8 |
| `mn.ostc.tax_paid` | Money | Tax from other state's return before withholding/estimated payments (`M1CR Line 6`) | `mn-dor.m1cr.2026` Line 6 |
| `mn.ostc.non_wage_income` | Bool | True if qualifying income in `"MI"` or `"ND"` is non-wage income exempt from reciprocity | `mn-dor.m1nr.2026` p. 4; `mn-dor.m1cr.2026` p. 2 |
| `mn.ostc.is_canadian_province` | Bool | True if tax was paid to a Canadian province or territory requiring the `Form 1116` Line 6 worksheet (`Unsupported`) | `mn-dor.m1cr.2026` pp. 2–3 |
| `mn.ostc.is_local_or_foreign` | Bool | True if tax was paid to a local government, national government (incl. Canada national), or U.S. territory (`Error` & `$0`) | `mn-dor.m1cr.2026` p. 2 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `mn.m1nr.l15_a` | Total income Column A (`M1NR Line 15A`) | `round_dollars(us.f1040.l9 + mn.m1m.l1 + mn.m1m.l2)` (= Federal total income `M1NR Lines 1–8A` + non-MN muni bond interest/dividends `Line 9A`, before federal adjustments `M1NR Lines 16–26`) | dollars | `mn-dor.m1nr.2026` pp. 1, 3 |
| `mn.m1nr.l15_b` | Minnesota gross income Column B (`M1NR Line 15B`) | `(mn.m1nr.mn_wages + mn.m1nr.mn_other_income).non_negative()` (if below `$15,300`, `l28 = $0` per `M1NR Line 28`) | dollars | `mn-dor.m1nr.2026` pp. 1–3 |
| `mn.m1nr.l28` | Minnesota portion (`M1NR Line 28` / `M1 Line 13a`) | If `mn.m1nr.l15_b < $15,300`, `$0`; else `max(0, mn.m1nr.l15_b - mn.m1nr.mn_subtractions)` | dollars | `mn-dor.m1nr.2026` p. 2 Line 28 |
| `mn.m1nr.l29` | Adjusted total income (`M1NR Line 29` / `M1 Line 13b`) | If `mn.m1nr.l15_b < $15,300`, `mn.m1nr.l15_a` (per `M1NR` p. 3 skip Lines 16–26); else `max(0, mn.m1.l1 + mn.m1m.l1 + mn.m1m.l2 - mn.m1m.l16)` (= M1 Line 1 + non-MN muni interest/dividends - U.S. bond interest on `M1M Line 16`) | dollars | `mn-dor.m1nr.2026` pp. 2–4 |
| `mn.m1nr.l30` | Minnesota allocation decimal (`M1NR Line 30`) | `clamp_unit(round_5(l28 / l29))` (`0.00000` if `l28 <= 0`; `1.00000` if `l28 >= l29 && l28 > 0`) | 5 dec (`0.00000`) | `mn-dor.m1nr.2026` p. 2 Line 30 |
| `mn.m1nr.l31` | Unapportioned MN tax (`M1NR Line 31`) | Copy `mn.m1.l12` (`mn.m1.l10 + mn.m1.l11` AMT) | dollars | `mn-dor.m1nr.2026` p. 2 Line 31 |
| `mn.m1nr.l32` | Apportioned Minnesota tax (`M1NR Line 32`) | `round_dollars(mn.m1nr.l31 * mn.m1nr.l30)` (`$0` for full-year residents) | dollars | `mn-dor.m1nr.2026` p. 2 Line 32 |
| `mn.m1.l13` | Tax (Form M1 Line 13) | Full-year resident: `mn.m1.l12`. Part-year / Nonresident: `mn.m1nr.l32`. | dollars | `mn-dor.m1.2026` Line 13 |
| `mn.m1.l13a` | MN portion of income (`M1 Line 13a`) | PY/NR: `mn.m1nr.l28`; FY: `$0` | dollars | `mn-dor.m1.2026` Line 13a |
| `mn.m1.l13b` | Total income (`M1 Line 13b`) | PY/NR: `mn.m1nr.l29`; FY: `$0` | dollars | `mn-dor.m1.2026` Line 13b |
| `mn.m1cr.l1` | MN-resident income taxed by other state | Eligible `mn.ostc.qualifying_income` capped to `mn.m1cr.l2` (`$0` if ineligible or blocked) | dollars | `mn-dor.m1cr.2026` Line 1 |
| `mn.m1cr.l2` | MN OSTC income denominator | Full-year: `max(0, mn.m1.l1 + mn.m1m.l1 + mn.m1m.l2 - mn.m1m.l16)`. Part-year: `mn.m1nr.l28 + M1NR Lines 22 & 24 Col B - M1NR Lines 10–14 Col B` (`mn.m1nr.l28` in Tier 2 where `M1MB`/`M1NC`/`M1AR` lines = `$0`). | dollars | `mn-dor.m1cr.2026` p. 3 Line 2 |
| `mn.m1cr.l3` | MN OSTC ratio (`M1CR Line 3`) | `clamp_unit(round_5(mn.m1cr.l1 / mn.m1cr.l2))` | 5 dec (`0.00000`) | `mn-dor.m1cr.2026` Line 3 |
| `mn.m1cr.l4` | MN tax after prior credits | `max(0, mn.m1.l13 - mn.m1c.l1_l2_l4_to_l9)` (`mn.m1.l13` in Tier 2) | dollars | `mn-dor.m1cr.2026` Line 4 |
| `mn.m1cr.l5` | MN proportional OSTC cap | `round_dollars(mn.m1cr.l4 * mn.m1cr.l3)` | dollars | `mn-dor.m1cr.2026` Line 5 |
| `mn.m1cr.l6` | Other state tax paid (`M1CR Line 6`) | `max(0, mn.ostc.tax_paid)` | dollars | `mn-dor.m1cr.2026` Line 6 |
| `mn.m1cr.l7` / `mn.m1cr.l11` | Allowable MN OSTC (`Schedule M1C Line 3`) | Full-Year: `min(l5, l6, l4)`. Part-Year: `l9 = clamp_unit(round_5(l1 / l8))`, `l10 = round_dollars(l6 * l9)`, `credit = min(l5, l10, l4)`. `$0` for nonresidents. Flows to `mn.m1c.l3` -> `mn.m1c.l19` -> `mn.m1.l16` (reducing `mn.m1.l15` to `mn.m1.l17`). | dollars | `mn-dor.m1cr.2026` Lines 7–11; `mn-dor.m1c.2026` Lines 3, 19; `mn-dor.m1.2026` Line 16 |

## Conditions and edge cases

1. **Five-Decimal Precision (`Schedule M1NR Line 30` & `Schedule M1CR Lines 3 & 9`):**
   - Both `M1NR Line 30` and `M1CR Lines 3 & 9` state: *"carry to five decimal places. If line 28 is more than line 29 [line 1 > line 2/8], enter 1.0 [1.00000]."*
2. **`$15,300` Minimum Minnesota Gross Income Threshold (`Schedule M1NR Line 28` & p. 3):**
   - For PY/NR, if `M1NR Line 15 Col B` (`mn.m1nr.l15_b`) is below `$15,300` (`$5` for federal nonresident aliens via `us.eic.nonresident_alien`, though NR aliens are outside US Tier 1), `Line 28` is set to `$0` so `Line 30 = 0.00000` and MN tax = `$0`, refunding any MN tax withheld.
3. **Minnesota Reciprocity (`MI` and `ND` ONLY — `mn-dor.m1nr.2026` p. 4; `mn-dor.m1cr.2026` p. 2):**
   - Minnesota has wage reciprocity **ONLY** with **Michigan (`MI`)** and **North Dakota (`ND`)**. (Minnesota–Wisconsin reciprocity terminated in 2010.)
   - **Nonresident from `MI`/`ND`:** Exclude MN W-2 employee wages from `mn.m1nr` Col B (`mn.m1nr.mn_wages = $0`). Note that on paper forms, full-year `MI`/`ND` residents whose *only* MN income is reciprocal personal service income file `Form M1` with `Schedule M1M Line 20` instead of `Schedule M1NR` (`mn-dor.m1-inst.2026` p. 8; `mn-dor.m1nr.2026` p. 3); both paths yield `$0` MN tax and full withholding refund.
   - **Resident / Part-Year claiming `M1CR` on `MI`/`ND` wages (`!mn.ostc.non_wage_income`):** Emit `Error` and set `mn.m1cr = $0` (taxpayer must claim refund from MI/ND instead).
   - **Resident / Part-Year claiming `M1CR` for Wisconsin (`"WI"`):** `Schedule M1CR` p. 2 states *"Do not use Schedule M1CR. Use Schedule M1RCR to determine whether you qualify"*; emit `Unsupported` (`mn.m1rcr_wi`) when `mn.ostc.other_state == "WI"`.
   - **Canadian Provinces / Territories vs National/Local:** `M1CR` excludes local/national/territory taxes (`Error` & `$0`), and Canadian provincial tax requiring Form 1116 Worksheet (`mn.ostc.is_canadian_province = true`) emits `Unsupported`. Nonresidents claiming `M1CR` emit `Error` & `$0`.
4. **Tier 1 Scope Gates Preserved:** Keep `mn.m1sa`, `mn.m1nc`, `mn.amt`, `mn.niit.class2a`, `mn.m1m`, `mn.m1c` other credits, `mn.m1ref`, `mn.ctc_advance` intact. Note `M1CWFC` (`mn-dor.m1cwfc.2026` pp. 1–2, 5–6): nonresidents are ineligible (`Line 16 = $0`, not `Unsupported`), and when `mn.m1cwfc.l15 = $0` no proration applies; for part-year residents with `mn.m1cwfc.l15 > $0` and `M1NR Line 30 < 1.00000`, emit `Unsupported` (`mn.m1cwfc_pynr`) pending the `M1CWFC` Part-Year worksheet (the `$100k` conformance cases have `mn.m1cwfc.l15 = $0`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 Single Std Ded `$15,300`, MN `< $90k` `$100` midpoint bin):

| Scenario | Inputs | Expected |
|---|---|---|
| **MN Nonresident (zero MN source)** | Single, `mn.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `mn.m1.l9 = 84700`, `mn.m1.l12 = 5280`, `mn.m1nr.l28 = 0`, `mn.m1nr.l30 = 0.00000`, `mn.m1.l13 = 0`, `mn.summary.total_tax = 0` |
| **MN Nonresident (mixed TX + MN W-2s)** | Single, `mn.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), MN W-2 `$40,000` (`box15="MN"`, `$1,500` withheld) | `mn.m1.l9 = 84700` (bin midpoint `$84,750`), `mn.m1.l12 = 5280`, `mn.m1nr.l28 = 40000`, `mn.m1nr.l29 = 100000`, `mn.m1nr.l30 = 0.40000`, `mn.m1.l13 = 2112`, `mn.summary.total_tax = 2112`, `mn.summary.refund_or_owed = -612` |
| **MN Nonresident Reciprocity (`MI`)** | Single, `mn.residency = "nonresident"`, `mn.nr.domicile_state = "MI"`, MN W-2 `$40,000` (`box15="MN"`, `$1,200` withheld), MI W-2 `$25,000` (`box15="MI"`) | `mn.m1nr.l15_b = 0` (MN wages excluded under MI reciprocity), `mn.m1nr.l28 = 0`, `mn.m1nr.l30 = 0.00000`, `mn.m1.l13 = 0`, `mn.summary.total_tax = 0`, `mn.summary.refund_or_owed = 1200` |
| **MN Resident Schedule M1CR (`NY`)** | Single, `mn.residency = "full_year_resident"`, MN W-2 `$60,000` + NY W-2 `$40,000` (`FAGI = $100,000`), `mn.other_state_credit_claimed = true`, `mn.ostc.other_state = "NY"`, `mn.ostc.qualifying_income = 40000`, `mn.ostc.tax_paid = 2500` | `mn.m1.l13 = 5280`, `mn.m1cr.l3 = 0.40000`, `mn.m1cr.l5 = 2112`, `mn.m1cr.l7 = 2112`, `mn.m1c.l3 = 2112`, `mn.summary.total_tax = 3168` |

## Verification log

- **2026-11-28 (independent two-person review):** Checked `research/cache/mn-dor.m1nr.2026.pdf`, `mn-dor.m1cr.2026.pdf`, `mn-dor.m1.2026.pdf`, `mn-dor.m1-inst.2026.pdf`, `mn-dor.m1c.2026.pdf`, `mn-dor.m1cwfc.2026.pdf`, `mn-dor.m1m.2026.pdf`, and `crates/t4a-states-2026/src/mn.rs`; recomputed all four worked examples in Python `Decimal` (`ROUND_HALF_UP`). Confirmed `$15,300` MN gross income floor, `M1-Inst` p. 38 `$5,280` tax table row at `$84,700`, `MI`/`ND`-only reciprocity (`NO` MN–WI reciprocity), `Schedule M1CR` p. 2 `M1RCR` guard for `WI`, and all worked-example outputs (`$0`, `$2,112` / `-$612`, `$0` / `+$1,200`, `$2,112` / `$3,168`). Corrections made: (1) fixed `mn.m1cr.l7/l11` target flow from `mn.m1c.l16 -> mn.m1.l15` to `mn.m1c.l3 -> mn.m1c.l19 -> mn.m1.l16` (reducing `mn.m1.l15` to `mn.m1.l17`); (2) fixed `mn.m1cr.l2` part-year formula to reference `Schedule M1NR` Lines `22, 24, 10–14` Col B (not `M1M`), fixed `mn.m1cr.l4` prior credits to `M1C lines 1–2 and 4–9`, and fixed `mn-dor.m1cr.l5` citation typo to `mn-dor.m1cr.2026`; (3) aligned `mn.m1nr.mn_other_income` (gross before `Line 27`), `mn.m1nr.l15_a` (`us.f1040.l9`), and `mn.m1nr.l29` (`< $15,300` skip rule), added `mn.ostc.is_canadian_province` to Inputs, noted `M1M Line 20` paper reciprocity path, and fixed `mn.m1cwfc.l13` -> `mn.m1cwfc.l15` (plus NR `$0` vs PY `Unsupported`).

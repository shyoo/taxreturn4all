# Iowa Tier 2: Schedule IA 126 (Nonresident / Part-Year Resident Credit) & Schedule IA 130 (Out-of-State Tax Credit) — TY2026

| | |
|---|---|
| Form | `ia.ia126` (`Schedule IA 126` Nonresident and Part-Year Resident Credit Schedule, `41-126`), `ia.ia130` (`Schedule IA 130` Out-of-State Tax Credit Schedule, `41-130`) on `Form IA 1040` Lines `13–16` |
| Sources | **2026 Primary:** `ia-leg.code-422-5.2026`, `ia-leg.code-422-7.2026`, `ia-leg.code-422-12.2026`, `ia-dor.wh-formula.2026`, `ia-dor.ia1040es.2026`, `ia-dor.iaw4.2026`, `ia-dor.obbba-withholding.2026`<br>**Baseline Structural Reference (pending 2026 IA 126 / IA 130 / IA 1040 release):** `ia-dor.ia126.2025`, `ia-dor.ia130.2025`, `ia-dor.ia1040.2025`, `ia-dor.ia1040-instructions.2025` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Tier 2 expansion of [`research/specs/2026/ia/resident.md`](resident.md): **Schedule IA 126** (`Part-Year Resident` & `Nonresident` credit on `ia.ia1040.l13` using `ROUND_HALF_UP` 4-decimal-percent = 6-decimal-ratio `IA 126 Line 29` capped at `100.0000%`, `$1,000` Iowa-source net income exemption threshold, full unprorated Step 3 exemption credits on `IA 1040 Line 8` prior to credit proration per `Iowa Code § 422.5(1)(b)(1)`, and **Iowa–Illinois wage reciprocity**) and **Schedule IA 130** (`Out-of-State Tax Credit` on `ia.ia1040.l15` for Full-Year Residents via `Lines 13–23` and Part-Year Residents via `Lines 13–22, 24–27`, including out-of-state local jurisdictions and direct foreign income taxes while blocking nonresidents, no-income-tax states, S-corp `IA 134` double-dipping, and `IL` reciprocal employee wages). Preserves Tier 1 gates (`ia.school_district_surtax` when applicable, `ia.alternate_tax` boundary, `ia.nr.joint_mixed_residency`, `ia.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`, `ia-dor.ia1040-instructions.2025` p. 3).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ia.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ia-dor.ia126.2025` p. 1; `ia-dor.ia1040-instructions.2025` pp. 18–19 |
| `ia.nr.domicile_state` | Text | Two-letter USPS code of nonresident's domicile state (`"IL"` triggers Iowa–Illinois wage reciprocity exemption on `IA 126 Line 1` Col B) | `ia-dor.ia126.2025` Line 1; `ia-dor.ia1040-instructions.2025` pp. 19, 87–88 |
| `ia.ia126.ia_wages` | Money | Override for Iowa-source W-2 wages (`IA 126 Line 1` Col B). Defaults to `$0` if `nonresident` domiciled in `"IL"` (reciprocity); else `sum_state_w2_wages("IA")` for `nonresident`; for `part_year_resident`, defaults to `sum_state_w2_wages("IA")` (fallback `us.f1040.l1z` when no W-2 state codes are present). | `ia-dor.ia1040-instructions.2025` pp. 19–20, 87–88 |
| `ia.ia126.ia_other_income` | Money | Override for Iowa-source non-wage gross income (`IA 126 Lines 2–12` Col B, net of applicable `Schedule 1 Lines 1–11` Iowa-exempt exclusions such as active-duty military pay, Social Security, and qualifying retirement income; defaults `$0` for NR; for PY includes all non-exempt income received while an IA resident plus NR IA-source non-wage income). | `ia-dor.ia126.2025` Lines 2–13; `ia-dor.ia1040-instructions.2025` pp. 19–22, 96 |
| `ia.ia126.ia_adjustments` | Money | Override for Iowa-source adjustments (`IA 126 Line 26` Col B, covering `Lines 17–25` Col B; excludes federal `Schedule 1-A` deductions per instructions p. 23; defaults `$0`). | `ia-dor.ia126.2025` Lines 17–26; `ia-dor.ia1040-instructions.2025` pp. 22–23 |
| `ia.nr.joint_mixed_residency` | Bool | True when filing MFJ and spouses have different Iowa residency statuses requiring per-spouse `IA 126` residency/income split; emits `Unsupported` if true | `ia-dor.ia126.2025` p. 1; `ia-dor.ia1040-instructions.2025` p. 19 |
| `ia.other_state_credit_claimed` | Bool | Claiming Schedule IA 130 Out-of-State Tax Credit (`IA 1040 Line 15`) | `ia-dor.ia130.2025` p. 1; `ia-dor.ia1040-instructions.2025` p. 24 |
| `ia.ostc.other_state` | Text | Other U.S. state / D.C. USPS code (or foreign/local label when `ia.ostc.is_local_or_foreign = true`); `"IL"` wages barred under reciprocity | `ia-dor.ia130.2025` p. 1; `ia-dor.ia1040-instructions.2025` pp. 24–25, 87 |
| `ia.ostc.qualifying_income` | Money | Iowa gross income taxed by the other jurisdiction (`IA 130 Line 13`; for part-year residents, limited to income earned while an IA resident and included on `IA 126 Line 13`) | `ia-dor.ia130.2025` Lines 1–13; `ia-dor.ia1040-instructions.2025` pp. 24–27 |
| `ia.ostc.other_state_total_income` | Money | Total gross income taxed by the other jurisdiction (`IA 130 Line 24`, required for Part-Year Resident proration; defaults to `ia.ostc.qualifying_income` if omitted) | `ia-dor.ia130.2025` Line 24; `ia-dor.ia1040-instructions.2025` pp. 28, 30 |
| `ia.ostc.tax_paid` | Money | Income tax imposed by the other jurisdiction and paid by taxpayer, net of nonrefundable credits and entity-level refundable credits (`IA 130 Line 20`) | `ia-dor.ia130.2025` Line 20; `ia-dor.ia1040-instructions.2025` pp. 27–30 |
| `ia.ostc.pte_tax_paid` | Money | Income tax imposed by the other jurisdiction and paid by taxpayer's pass-through entity or mutual fund (`IA 130 Line 21`, defaults `$0`) | `ia-dor.ia130.2025` Line 21; `ia-dor.ia1040-instructions.2025` pp. 27–28 |
| `ia.ostc.non_wage_income` | Bool | True if qualifying income from `"IL"` is non-wage income (e.g., business, rental, gambling) eligible for `IA 130` despite IA/IL wage reciprocity | `ia-dor.ia1040-instructions.2025` pp. 25, 87 |
| `ia.ostc.is_local_or_foreign` | Bool | True if tax was paid to a local jurisdiction outside Iowa or a foreign country (direct tax, not IRC § 902/960 deemed-paid); **allowed** on `IA 130` | `ia-dor.ia130.2025` p. 1; `ia-dor.ia1040-instructions.2025` pp. 24, 27 |
| `ia.ostc.s_corp_ia134_claimed` | Bool | True if taxpayer claimed `IA 134` S Corporation Apportionment Tax Credit on the same S-corp income (`Error` & `$0` on `IA 130` per Caution p. 25) | `ia-dor.ia1040-instructions.2025` pp. 25, 27–28 |

## Lines

### 1. Nonresident & Part-Year Resident Credit (`Schedule IA 126`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ia.sch1.l13` | Net modifications to federal total income | `-(ia.sch1.l1b + ia.sch1.l5b + ia.sch1.l7b)` (Schedule 1 Lines 1–11 net additions minus subtractions; equals `ia.sch1.l21` when Sch 1 Lines 14–19 are `$0`) | dollars | `ia-dor.ia1040.2025` Sch 1 Line 13; `ia-leg.code-422-7.2026` |
| `ia.ia126.l13` | Iowa-source gross income (`IA 126 Line 13`) | PY/NR: `round_dollars(effective_ia_wages + ia.ia126.ia_other_income)` where NR domiciled in `"IL"` excludes `sum_state_w2_wages("IA")` (`$0` unless overridden). FY: `$0`. | dollars | `ia-dor.ia126.2025` Lines 1–13; `ia-dor.ia1040-instructions.2025` pp. 19–22, 87–88 |
| `ia.ia126.l14` | Federal total income (`IA 126 Line 14`) | `ia.ia1040.l1a` (`us.f1040.l9`) | dollars | `ia-dor.ia126.2025` Line 14 |
| `ia.ia126.l15` | Iowa modifications to FTI (`IA 126 Line 15`) | `ia.sch1.l13` (Schedule 1 Line 13 less Schedule 1 Line 10 pre-2023 federal NOL, `$0` in scope) | dollars | `ia-dor.ia126.2025` Line 15 |
| `ia.ia126.l16` | All-source modified total income (`IA 126 Line 16`) | `ia.ia126.l14 + ia.ia126.l15` | dollars | `ia-dor.ia126.2025` Line 16 |
| `ia.ia126.l26a` | All-source adjustments (`IA 126 Line 26 Col A`) | `ia.ia1040.l1b` (`us.f1040.l10`, plus Sch 1 Lines 14–16, 18–19 when present; excludes Sch 1-A) | dollars | `ia-dor.ia126.2025` Lines 17–26; `ia-dor.ia1040-instructions.2025` pp. 22–23 |
| `ia.ia126.l26b` | Iowa-source adjustments (`IA 126 Line 26 Col B`) | `round_dollars(max(0, ia.ia126.ia_adjustments))` | dollars | `ia-dor.ia126.2025` Lines 17–26 |
| `ia.ia126.l27` | Iowa-source net income (`IA 126 Line 27`) | `round_dollars(ia.ia126.l13 - ia.ia126.l26b)` (signed; `< $1,000` exempts NR/PY when `ia.ia1040.l6 == $0`) | dollars | `ia-dor.ia126.2025` Line 27; `ia-dor.ia1040-instructions.2025` p. 23 |
| `ia.ia126.l28` | All-source net income (`IA 126 Line 28`) | `round_dollars(ia.ia126.l16 - ia.ia126.l26a)` | dollars | `ia-dor.ia126.2025` Line 28 |
| `ia.ia126.l29` | Iowa income percentage (`IA 126 Line 29`) | FY: `1.000000`. PY/NR: `0.000000` if `l27 <= 0` or (`l27 < $1,000` and `ia.ia1040.l6 == $0` and not MFS combined `>= $1,000`); `1.000000` if `l27 > 0 && l28 <= 0` or `l27 >= l28`; else `clamp_unit(round_6(l27 / l28))` (`12.3456%` = `0.123456`). | 6 dec (`xxx.xxxx %`) | `ia-dor.ia126.2025` Line 29; `ia-dor.ia1040-instructions.2025` pp. 18, 23–24; `IAC 701—304.5` |
| `ia.ia126.l30` | Nonresident / part-year credit percentage (`IA 126 Line 30`) | FY: `0.000000`. PY/NR: `1.000000 - ia.ia126.l29` (`1.000000` when `< $1,000` exempt rule applies). | 6 dec (`xxx.xxxx %`) | `ia-dor.ia126.2025` Line 30 |
| `ia.ia126.l31` | Iowa tax on total income (`IA 126 Line 31`) | `ia.ia1040.l5` (`round_dollars(max(0, ia.ia1040.l4) * 3.8%)`) | dollars | `ia-dor.ia126.2025` Line 31; `ia-leg.code-422-5.2026` |
| `ia.ia126.l32` | Total credits (`IA 126 Line 32`) | `ia.ia1040.l11` (full unprorated Step 3 exemption credits + `l9` + `l10`) | dollars | `ia-dor.ia126.2025` Line 32; `ia-leg.code-422-5.2026` (`§ 422.5(1)(b)(1)`) |
| `ia.ia126.l33` | Tax after credits (`IA 126 Line 33`) | `max(0, ia.ia126.l31 - ia.ia126.l32)` | dollars | `ia-dor.ia126.2025` Line 33; `ia-dor.ia1040-instructions.2025` p. 24 |
| `ia.ia126.l34` | Nonresident or part-year resident credit (`IA 126 Line 34`) | PY/NR: `round_dollars(ia.ia126.l33 * ia.ia126.l30)` (`$0` for FY). Flows to `ia.ia1040.l13`. | dollars | `ia-dor.ia126.2025` Line 34 |
| `ia.ia1040.l13` | Nonresident or part-year resident credit | `ia.ia126.l34` | dollars | `ia-dor.ia1040.2025` Line 13 |
| `ia.ia1040.l14` | Balance after NR/PY credit | `max(0, ia.ia1040.l12 - ia.ia1040.l13)` | dollars | `ia-dor.ia1040.2025` Line 14 |

### 2. Out-of-State Tax Credit (`Schedule IA 130`)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ia.ia130.l13` | Iowa gross income taxed by other jurisdiction (`IA 130 Line 13`) | If eligible (`full_year_resident` or `part_year_resident`, `ia.other_state_credit_claimed`, valid jurisdiction, `!s_corp_ia134_claimed`, not blocked IL wages): `min(max(0, ia.ostc.qualifying_income), max(0, ia.ia130.l16))`; else `$0`. | dollars | `ia-dor.ia130.2025` Line 13; `ia-dor.ia1040-instructions.2025` pp. 24–27 |
| `ia.ia130.l14` | Federal total income (`IA 130 Line 14`) | `ia.ia1040.l1a` | dollars | `ia-dor.ia130.2025` Line 14 |
| `ia.ia130.l15` | Iowa modifications to FTI (`IA 130 Line 15`) | `ia.sch1.l13` (less Sch 1 Line 10 pre-2023 federal NOL) | dollars | `ia-dor.ia130.2025` Line 15 |
| `ia.ia130.l16` | Total Iowa income (`IA 130 Line 16`) | Full-year resident: `ia.ia130.l14 + ia.ia130.l15`. Part-year resident: **`ia.ia126.l13`**. Nonresident: `$0`. | dollars | `ia-dor.ia130.2025` Line 16; `ia-dor.ia1040-instructions.2025` pp. 27, 30 |
| `ia.ia130.l17` | Iowa share percentage (`IA 130 Line 17`) | `clamp_unit(round_6(ia.ia130.l13 / ia.ia130.l16))` (`0.000000` if `l13 <= 0` or `l16 <= 0`) | 6 dec (`xxx.xxxx %`) | `ia-dor.ia130.2025` Line 17 |
| `ia.ia130.l18` | Iowa tax after NR/PY credit (`IA 130 Line 18`) | `ia.ia1040.l14` (less lump-sum tax if applicable; `l6 = $0` in scope) | dollars | `ia-dor.ia130.2025` Line 18; `ia-dor.ia1040-instructions.2025` pp. 27, 29–30 |
| `ia.ia130.l19` | Iowa proportional tax limit (`IA 130 Line 19`) | `round_dollars(ia.ia130.l18 * ia.ia130.l17)` | dollars | `ia-dor.ia130.2025` Line 19 |
| `ia.ia130.l20`..`l22` | Other-jurisdiction tax paid (`IA 130 Lines 20–22`) | Eligible `max(0, ia.ostc.tax_paid) + max(0, ia.ostc.pte_tax_paid)` (`$0` if ineligible) | dollars | `ia-dor.ia130.2025` Lines 20–22 |
| `ia.ia130.l23` | Out-of-State Tax Credit — Full-Year (`IA 130 Line 23`) | Full-year resident: `min(ia.ia130.l19, ia.ia130.l22)` (`$0` for PY/NR) | dollars | `ia-dor.ia130.2025` Line 23 |
| `ia.ia130.l24` | Total gross income taxed by other jurisdiction (`IA 130 Line 24`) | Part-year resident: `max(0, ia.ostc.other_state_total_income)` (defaults to `ia.ia130.l13` if omitted) | dollars | `ia-dor.ia130.2025` Line 24; `ia-dor.ia1040-instructions.2025` pp. 28, 30 |
| `ia.ia130.l25` | Other-jurisdiction residency overlap % (`IA 130 Line 25`) | Part-year resident: `clamp_unit(round_6(ia.ia130.l13 / ia.ia130.l24))` (`0.000000` if `l13 <= 0` or `l24 <= 0`) | 6 dec (`xxx.xxxx %`) | `ia-dor.ia130.2025` Line 25 |
| `ia.ia130.l26` | Prorated other-jurisdiction tax (`IA 130 Line 26`) | Part-year resident: `round_dollars(ia.ia130.l22 * ia.ia130.l25)` | dollars | `ia-dor.ia130.2025` Line 26 |
| `ia.ia130.l27` | Out-of-State Tax Credit — Part-Year (`IA 130 Line 27`) | Part-year resident: `min(ia.ia130.l19, ia.ia130.l26)` (`$0` for FY/NR) | dollars | `ia-dor.ia130.2025` Line 27; `ia-dor.ia1040-instructions.2025` p. 30 |
| `ia.ia1040.l15` | Out-of-State Tax Credit | Full-year: `ia.ia130.l23`. Part-year: `ia.ia130.l27`. Nonresident: `$0`. | dollars | `ia-dor.ia1040.2025` Line 15 |
| `ia.ia1040.l16` / `l18` | Balance after Out-of-State & IA 148 credits | `l16 = max(0, ia.ia1040.l14 - ia.ia1040.l15)`; `l18 = max(0, l16 - l17)` (`l17 = $0` in scope) -> feeds `l20 -> ia.summary.total_tax` | dollars | `ia-dor.ia1040.2025` Lines 16–20 |

## Conditions and edge cases

1. **Iowa–Illinois Reciprocal Agreement (`ia-dor.ia1040-instructions.2025` pp. 19, 87–88):**
   - Iowa's **only** reciprocal income tax agreement is with **Illinois (`IL`)** (`is_wage_reciprocal("ia", "il") == true`). It applies **strictly to W-2 wages and salaries**, not to gambling winnings, unemployment compensation, business/farm income, rents, or capital gains.
   - **Illinois nonresident working in Iowa:** Wages/salaries earned in Iowa are excluded from `IA 126 Line 1` Col B (`$0` default unless overridden); Iowa tax withheld in error on Line 28 is refunded when there is no other Iowa-source income (`Line 13 = Line 12`, `Line 14 = $0`).
   - **Iowa resident or part-year resident earning W-2 wages in Illinois:** Illinois tax paid on wages earned while an Iowa resident does **not** qualify for `IA 130` (`Error` diagnostic and `$0` credit when `ia.ostc.other_state == "IL"` and `!ia.ostc.non_wage_income`). Non-wage IL income taxed while an IA resident qualifies when `ia.ostc.non_wage_income = true`.
2. **IA 126 Percentage Precision, `$1,000` Threshold & Credit Ordering (`ia-dor.ia126.2025` Lines 27–34; `ia-dor.ia1040-instructions.2025` pp. 18, 23–24):**
   - `IA 126 Line 29` rounds to the nearest ten-thousandth of a percent (`12.3456%` = `6` decimal places on fractional `Rate`, `ROUND_HALF_UP`) and is clamped to `[0.000000, 1.000000]`.
   - Under `ia-dor.ia1040-instructions.2025` p. 23, if `IA 126 Line 27 < $1,000` (and not subject to Iowa lump-sum tax, and not MFS with combined IA income `>= $1,000`), the NR/PY taxpayer is exempt from Iowa tax and enters `100.0000%` (`1.000000`) on `IA 126 Line 30`, zeroing `IA 1040 Line 14`.
   - Nonresidents and part-year residents receive the **full unprorated** Step 3 personal/dependent/65+/blind exemption credits on `IA 1040 Line 8` before `IA 126` (`Line 32`) computes `Line 33` and multiplies by `Line 30` (`Iowa Code § 422.5(1)(b)(1)`).
   - Note that `IA 126` Line 13 and `IA 130` Line 16 use **gross** income (`IA 1040 Line 1a + Sch 1 Line 13`), while `IA 126` Lines 27–28 use **net** income (after federal/Iowa adjustments excluding `Schedule 1-A`), and `IA 1040 Line 4` starts from FTI (after `Schedule 1-A` and standard/itemized deductions).
3. **IA 130 Eligibility, Local/Foreign Inclusion & Exclusions (`ia-dor.ia1040-instructions.2025` pp. 24–28):**
   - **Nonresidents** may never claim `IA 130` (`Error` diagnostic and `$0` if `ia.other_state_credit_claimed = true`).
   - **Part-Year Residents** may claim `IA 130` **only** on income earned while an Iowa resident that was included on `IA 126 Line 13` and also taxed by another jurisdiction, using `IA 130 Line 16 = IA 126 Line 13` and `Lines 24–27` (`Line 25` prorates the other jurisdiction's tax by `Line 13 / Line 24`).
   - **Local jurisdictions outside Iowa** and **direct foreign income taxes** (not IRC § 902/960 deemed-paid taxes) are **allowed** on `IA 130` (`ia.ostc.is_local_or_foreign = true`). Claiming a no-income-tax state (`AK, FL, NV, NH, SD, TN, TX, WA, WY` with `!is_local_or_foreign`) or claiming `IA 130` on S-corp income apportioned via `IA 134` (`ia.ostc.s_corp_ia134_claimed = true`) emits `Error` and `$0`.
4. **Preserved Tier 1 Scope Gates & Conformance:**
   - `ia.school_district_surtax` remains `Unsupported` when `ia.local_tax_applicable = true` for full-year residents or part-year residents living in Iowa on Dec 31 (nonresidents and move-out part-year residents owe `$0` Line 19 surtax per instructions p. 5).
   - `ia.alternate_tax` remains `Unsupported` when `ia.ia1040.l14 > $0` (for PY/NR, or `l12 > $0` for FY) and statutory all-source net income (`§ 422.5(2)–(3)`) compared against `ia.ia1040.l12` (since the Single Tax Reduction Worksheet reduces `IA 1040 Line 12` before `IA 126 Line 33` per instructions p. 24, and alternate tax reduces `Line 5` before `IA 126`) falls in the low-income / `4.3%` alternate-tax benefit zone (when `IA 126` reduces `l14` to `$0`, `ia.alternate_tax` is not triggered). `ia.nr.joint_mixed_residency` and `ia.unsupported.*` remain active.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `3.8%` flat rate and `$16,100` federal Single standard deduction). Note: `Rate` nodes (`ia.ia126.l29`, `ia.ia126.l30`, `ia.ia130.l17`, `ia.ia130.l25`) are verified in Python and asserted in Rust unit tests rather than TOML `[expected]` fixtures.

| Scenario | Inputs | Expected |
|---|---|---|
| **IA Nonresident (zero IA source)** | Single, `ia.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ia.ia1040.l2 = 83900`, `ia.ia1040.l5 = 3188`, `ia.ia1040.l12 = 3148`, `ia.ia126.l27 = 0`, `ia.ia126.l29 = 0.000000`, `ia.ia126.l30 = 1.000000`, `ia.ia1040.l13 = 3148`, `ia.ia1040.l14 = 0`, `ia.summary.total_tax = 0` |
| **IA Nonresident (`IL` Reciprocity Exemption)** | Single, `ia.residency = "nonresident"`, `ia.nr.domicile_state = "IL"`, IA W-2 `$60,000` (`box15="IA"`, `$2,200` withheld) | `ia.ia1040.l2 = 43900`, `ia.ia1040.l5 = 1668`, `ia.ia1040.l12 = 1628`, `ia.ia126.l13 = 0`, `ia.ia126.l29 = 0.000000`, `ia.ia1040.l13 = 1628`, `ia.ia1040.l14 = 0`, `ia.summary.total_tax = 0`, `ia.summary.refund_or_owed = 2200` |
| **IA Nonresident (mixed TX + IA W-2s)** | Single, `ia.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), IA W-2 `$40,000` (`box15="IA"`, `$1,200` withheld) | `ia.ia1040.l5 = 3188`, `ia.ia1040.l12 = 3148`, `ia.ia126.l27 = 40000`, `ia.ia126.l28 = 100000`, `ia.ia126.l29 = 0.400000`, `ia.ia126.l30 = 0.600000`, `ia.ia126.l34 = 1889`, `ia.ia1040.l14 = 1259`, `ia.summary.total_tax = 1259`, `ia.summary.refund_or_owed = -59` |
| **IA Part-Year Resident + IA 130 (`MO`)** | Single, `ia.residency = "part_year_resident"`, MO W-2 `$60,000` (`$30k` while IA res, `$30k` while MO res) + `$20,000` IA farm rental (`ia.ia126.ia_wages = 30000`, `ia.ia126.ia_other_income = 20000`, `FAGI = $80,000`), `ia.other_state_credit_claimed = true`, `ia.ostc.other_state = "MO"`, `ia.ostc.qualifying_income = 30000`, `ia.ostc.other_state_total_income = 60000`, `ia.ostc.tax_paid = 2000` | `ia.ia1040.l2 = 63900`, `l5 = 2428`, `l12 = 2388`, `ia.ia126.l13 = 50000`, `l29 = 0.625000`, `l30 = 0.375000`, `ia.ia1040.l13 = 896`, `l14 = 1492`, `ia.ia130.l16 = 50000`, `l17 = 0.600000`, `l19 = 895`, `l25 = 0.500000`, `l26 = 1000`, `ia.ia1040.l15 = 895`, `ia.summary.total_tax = 597` |
| **IA Full-Year Resident IA 130 (`NE`)** | Single, `ia.residency = "full_year_resident"`, IA W-2 `$60,000` + NE W-2 `$40,000` (`FAGI = $100,000`), `ia.other_state_credit_claimed = true`, `ia.ostc.other_state = "NE"`, `ia.ostc.qualifying_income = 40000`, `ia.ostc.tax_paid = 2500` | `ia.ia1040.l12 = 3148`, `ia.ia1040.l14 = 3148`, `ia.ia130.l16 = 100000`, `ia.ia130.l17 = 0.400000`, `ia.ia130.l19 = 1259`, `ia.ia130.l23 = 1259`, `ia.ia1040.l15 = 1259`, `ia.summary.total_tax = 1889` |

## Verification log

- **2026-12-02 (author self-check):**
  - Inspected cached primary PDFs via `pymupdf`: `ia-dor.ia126.2025.pdf` (Lines 1–34), `ia-dor.ia130.2025.pdf` (Lines 1–27), `ia-dor.ia1040.2025.pdf` (Steps 3–6, Schedule 1), `ia-dor.ia1040-instructions.2025.pdf` (pp. 3, 5–6, 18–30, 87–88, 96), and `ia-leg.code-422-5.2026.pdf` (`§ 422.5(1)(b)(1)`).
  - Cross-checked existing node IDs and `ia.scope` gates in `crates/t4a-states-2026/src/ia.rs` and `params/ia.toml`.
  - Recomputed all 5 worked examples in Python `Decimal` (`ROUND_HALF_UP`): NR zero (`0`), NR IL reciprocity (`0`, refund `2200`), NR mixed (`1889` credit, `1259` tax, `-59`), PY + IA 130 (`896` NR/PY credit, `1492` balance, `895` IA 130 credit, `597` total tax), and FY IA 130 (`1259` credit, `1889` total tax).
- **2026-12-02 (independent two-person audit):**
  - Independently opened and verified `ia-dor.ia126.2025.pdf` (Lines 1–34), `ia-dor.ia130.2025.pdf` (Lines 1–27), `ia-dor.ia1040.2025.pdf` (Steps 3–8 & Schedule 1), `ia-dor.ia1040-instructions.2025.pdf` (pp. 3, 5–6, 18–30, 87–88, 96), and `ia-leg.code-422-5.2026.pdf` (`§ 422.5(1)(a), (1)(b)(1), (2), (3), (11)`) via `pymupdf`.
  - Confirmed credit ordering (`IA 1040 Line 8` full unprorated Step 3 exemption credits -> `Line 11` -> `Line 12` -> `IA 126 Lines 31–34` -> `IA 1040 Line 13` -> `Line 14` -> `IA 130` -> `Line 15`), `IA 126 Lines 29–30` and `IA 130 Lines 17, 25` 4-decimal-percent (`6`-decimal `Rate`) precision, `< $1,000` NR/PY net income exemption (`IA 126 Line 27` / MFS combined rule), `IA–IL` strict W-2 wage reciprocity, `IA 130` local/foreign allowance vs. NR/`IA 134` bars, and `IA 1040 Line 19` school surtax residency rules.
  - Clarified `ia.alternate_tax` boundary in Condition 4 (`ia.ia1040.l12` comparison when `l14 > $0`, matching `ia-dor.ia1040-instructions.2025.pdf` p. 24 Tax Reduction Worksheet flow into `IA 126 Line 33`).
  - Cross-checked all referenced Tier-1 nodes (`ia.ia1040.l1a..l12`, `l18..l37`, `ia.sch1.l1b/l5b/l7b/l21`, `ia.step3.a..c`, `ia.summary.*`, `ia.scope`) in `crates/t4a-states-2026/src/ia.rs` (noting `ia.ia1040.l17` will be added alongside `l13..l16` in Tier 2) with zero broken references or DAG cycles, and independently recomputed all 5 worked examples in Python `Decimal` (`ROUND_HALF_UP`): exact match.

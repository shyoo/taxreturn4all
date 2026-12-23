# West Virginia Tier 2: Schedule A (Nonresidents / Part-Year Residents & 5-State Reciprocity) and Schedule E (Other-State Tax Credit) — TY2026

| | |
|---|---|
| Form | `wv.f_it140` (`Form IT-140`), `wv.sch_a` (`Schedule A` Part I & Part II Special Nonresident), `wv.sch_e` (`Schedule E` Credit for Income Tax Paid to Another State), `wv.ftc1` (`Schedule FTC-1`) |
| Sources | **2026 Primary:** `wv-tax.sb392-rate-cut.2026` (`2.11%–4.58%` brackets, `W. Va. Code § 11-21-4j`), `wv-tax.ss-mod.2026` (`100%` Social Security subtraction), `wv-tax.it100_2a.2026`, `wv-tax.it100_2b.2026`, `wv-tax.tsd411.2026` (`2026` HHS Poverty Guidelines), `wv-tax.tsd413.2026`, `wv-tax.tsd418.2026`, `wv-tax.it140esi.2026`<br>**Baseline Structural Reference (pending 2026 Form IT-140 Booklet / Schedule A / Schedule E release):** `wv-tax.i_it140.2025`, `wv-tax.sch_a.2025`, `wv-tax.sch_e.2025`, `wv-tax.ftc1.2025`, `wv-tax.sch_m.2025`, `wv-tax.tax_rate_schedules.2025` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Tier 2 expansion of [`research/specs/2026/wv/resident.md`](resident.md): **Schedule A** (`Part-Year Resident` & `Nonresident` tax calculation via `Line 26 / IT-140 Line 1` 4-decimal ratio applied to Rate Schedule I/II Tentative Tax on unprorated `IT-140 Line 7` after full personal exemptions `l6`, full low-income exclusion `l5`, and unprorated Schedule FTC-1 `wv.ftc1.l8` applied against apportioned `IT-140 Line 8`, plus `Part II` 5-state wage reciprocity with `KY, MD, OH, PA, VA`) and **Schedule E** (`Credit for Income Tax Paid to Another State`, available to Full-Year Residents and Part-Year Residents on income earned while a WV resident and included on `Schedule A`, bounded by the smallest of Lines 1, 2, 5 proportional limit, 8 incremental limit, and 9 RECAP residual, barring nonresidents, local/foreign taxes, and reciprocal-state wage/UI income). Preserves Tier 1 `wv.scope` gates (`wv.sctc_claimed`, `wv.heptc_claimed`, `wv.use_tax_applicable`, `wv.other_recap_credits_claimed`, unclassified `us.1099-int.*.box8`, `wv.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `wv.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `wv-tax.i_it140.2025` p. 17; `wv-tax.sch_a.2025` |
| `wv.nr.domicile_state` | Text | Two-letter USPS code of nonresident's domicile state (`KY, MD, OH, PA, VA` trigger 5-state wage reciprocity; per `Schedule A Part II` & `i_it140` pp. 17, 30, non-military PA/VA domiciliaries spending `> 183` days in WV are statutory WV residents) | `wv-tax.sch_a.2025` p. 2 (`Part II`); `wv-tax.i_it140.2025` pp. 17, 30 |
| `wv.nr.more_than_183_days` | Bool | True if nonresident maintained a physical presence in WV for `> 183` days (`i_it140` p. 17 statutory residency / `Part II` PA & VA bar; negates reciprocal wage exemption) | `wv-tax.i_it140.2025` pp. 17, 30; `wv-tax.sch_a.2025` p. 2 |
| `wv.nr.active_military_non_domicile` | Bool | True if active-duty military (or SCRA spouse) stationed in WV with non-WV domicile claiming `Schedule A Part II` Box 6 (`DD Form 2058` required; emits `Unsupported` if true) | `wv-tax.sch_a.2025` p. 2; `wv-tax.i_it140.2025` pp. 20, 30 |
| `wv.nr.joint_mixed_residency` | Bool | True when married filing jointly with mixed residency where spouses cannot file a single PY/NR Schedule A return (`i_it140` p. 19: one spouse changed residence while the other did not; emits `Unsupported` if true) | `wv-tax.i_it140.2025` p. 19 |
| `wv.sch_a.wv_wages` | Money | Override for WV-period + NR WV-source W-2 wages (`Schedule A Line 1 Col B + Col C`). Defaults to `$0` for nonresidents domiciled in a reciprocal state (`KY, MD, OH, PA, VA`) when `!wv.nr.more_than_183_days`; else `sum_state_w2_wages("WV")` (or `us.f1040.l1z` for PY when no W-2 state codes present). | `wv-tax.sch_a.2025` Line 1; `wv-tax.i_it140.2025` pp. 30, 32 |
| `wv.sch_a.wv_other_income` | Money | Override for WV-period + NR WV-source non-wage income net of WV-allocated federal adjustments (`Schedule A Lines 2–13` minus `Lines 15–21` for `Col B + Col C`; defaults `$0` for NR; excludes NR interest/dividends/pensions/SS/RRB/refunds/alimony not tied to a WV trade or business) | `wv-tax.sch_a.2025` Lines 2–24; `wv-tax.i_it140.2025` pp. 18, 30–32 |
| `wv.sch_a.wv_exempt_fed_additions` | Money | Income subject to WV tax while a WV resident but exempt from federal tax (`Schedule A Line 25`, e.g. non-WV municipal bond interest from `wv.sch_m.l52` received during WV residency; defaults to `wv.sch_m.l52` for PY when unset—override if full-year muni interest differs from WV-residency-period portion—and `$0` for NR) | `wv-tax.sch_a.2025` Line 25; `wv-tax.i_it140.2025` p. 32 |
| `wv.other_state_credit_claimed` | Bool | Claiming Schedule E Credit for Income Tax Paid to Another State (`RECAP Line 1` -> `IT-140 Line 9`) | `wv-tax.sch_e.2025`; `wv-tax.i_it140.2025` pp. 5, 33 |
| `wv.ostc.other_state` | Text | Other U.S. state / D.C. / U.S. territory USPS code (`KY, MD, OH, PA, VA` wage & UI income barred under reciprocity) | `wv-tax.sch_e.2025`; `wv-tax.i_it140.2025` p. 33 |
| `wv.ostc.qualifying_income` | Money | Net income derived from the other state included in WV total income (`Schedule E Line 3`) | `wv-tax.sch_e.2025` Line 3; `wv-tax.i_it140.2025` p. 33 |
| `wv.ostc.tax_paid` | Money | Income tax computed on the other state's return (`Schedule E Line 1`; excludes withholding, interest, and penalties) | `wv-tax.sch_e.2025` Line 1; `wv-tax.i_it140.2025` p. 33 |
| `wv.ostc.non_wage_income` | Bool | True if WV resident/PY resident's income taxed by `KY, MD, OH, PA, VA` is from non-wage/non-unemployment sources (business, rental, capital gain) eligible for Schedule E despite wage reciprocity | `wv-tax.i_it140.2025` p. 33 |
| `wv.ostc.pa_va_statutory_resident` | Bool | True if WV resident spent `> 183` days in `PA` or `VA` and was taxed as an actual statutory resident on wages there, permitting Schedule E under `i_it140` p. 33 special instructions | `wv-tax.i_it140.2025` p. 33 |
| `wv.ostc.is_local_or_foreign` | Bool | True if tax paid to a city, township, borough, county, political subdivision, or foreign country (`Error` & `$0` per `Schedule E`) | `wv-tax.sch_e.2025`; `wv-tax.i_it140.2025` p. 33 |

## Lines

### 1. Schedule A (Nonresident / Part-Year Resident Allocation & Reciprocity)

Nonresidents and part-year residents first complete `Form IT-140` Lines 1–7 on an everywhere basis (`wv.f_it140.l1` FAGI, `l2` Schedule M additions, `l3` Schedule M subtractions, `l4` WV AGI, `l5` unprorated Low-Income Earned Income Exclusion, `l6` unprorated `$2,000` / `$500` exemptions, `l7` Taxable Income) before computing `Schedule A`.

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wv.sch_a.l24` | West Virginia income (`Col B + Col C` Line 23) | `round_dollars(effective_wv_wages + wv.sch_a.wv_other_income)` where reciprocal nonresidents (`KY/MD/OH/PA/VA` and `!wv.nr.more_than_183_days`) automatically have `sum_state_w2_wages("WV")` excluded (`$0`) | dollars | `wv-tax.sch_a.2025` Lines 1–24; `wv-tax.i_it140.2025` pp. 30–32 |
| `wv.sch_a.l25` | Income subject to WV tax but exempt from federal tax | `round_dollars(wv.sch_a.wv_exempt_fed_additions.non_negative())` (`$0` for NR) | dollars | `wv-tax.sch_a.2025` Line 25; `wv-tax.i_it140.2025` p. 32 |
| `wv.sch_a.l26` | Total West Virginia income (`Schedule A Line 26`) | `wv.sch_a.l24 + wv.sch_a.l25` (`Part I Line 2`) | dollars | `wv-tax.sch_a.2025` Line 26, Part I Line 2 |
| `wv.sch_a.part1.l1` | Tentative Tax (`Part I Line 1`) | `round_dollars(eval_brackets(wv.f_it140.l7, sb392_rate_schedule(FS)))` (always uses Rate Schedule I or II, not Tax Table, per `Schedule A Part I Line 1`) | dollars | `wv-tax.sch_a.2025` p. 2 Part I Line 1; `wv-tax.sb392-rate-cut.2026` |
| `wv.sch_a.part1.ratio` | WV income apportionment ratio (`Line 2 / Line 3`) | For PY/NR: `0.0000` if `wv.sch_a.l26 <= 0`; else if `wv.f_it140.l1 <= 0` emit `Unsupported` (`wv.sch_a.negative_fagi`) and `1.0000`; else `round_4(wv.sch_a.l26 / wv.f_it140.l1)` (**uncapped** per `Schedule A Part I Line 4`). Full-year: `1.0000`. | 4 dec (`ROUND_HALF_UP`) | `wv-tax.sch_a.2025` p. 2 Part I Lines 2–4; `wv-tax.i_it140.2025` p. 32 |
| `wv.sch_a.part1.l4` | Apportioned WV income tax (`Part I Line 4`) | `round_dollars(wv.sch_a.part1.l1 * wv.sch_a.part1.ratio)` (`$0` for Special Nonresidents under `Part II` and full-year residents) | dollars | `wv-tax.sch_a.2025` p. 2 Part I Line 4 |
| `wv.f_it140.l8` | West Virginia Income Tax | Full-year resident: `eval_brackets(wv.f_it140.l7, sb392_rate_schedule(FS)).round_dollars()`. Part-year / Nonresident: `wv.sch_a.part1.l4`. | dollars | `wv-tax.i_it140.2025` pp. 24–25; `wv-tax.sch_a.2025` p. 2 |
| `wv.ftc1.l8` | Family Tax Credit (`RECAP Line 2`) | Preserves Tier 1 `2026` FPL tables against `wv.ftc1.l4` (Modified FAGI) and `wv.ftc1.l5` (family size `boxes a + b + c`), multiplied by `wv.f_it140.l8` (which is already apportioned for PY/NR) | dollars | `wv-tax.ftc1.2025`; `wv-tax.tsd411.2026` |

### 2. Schedule E (Credit for Income Tax Paid to Another State)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `wv.sch_e.l1` | Income tax computed on other state's return | `max(0, wv.ostc.tax_paid)` (`$0` if ineligible) | dollars | `wv-tax.sch_e.2025` Line 1; `wv-tax.i_it140.2025` p. 33 |
| `wv.sch_e.l2` | WV total income tax due (`IT-140 Line 8`) | `wv.f_it140.l8` | dollars | `wv-tax.sch_e.2025` Line 2 |
| `wv.sch_e.l3` | Net income from other state included in WV income | Eligible `min(max(0, wv.ostc.qualifying_income), wv.sch_e.l4)` (`$0` if NR, local/foreign, no-tax state, or barred reciprocal wage state) | dollars | `wv-tax.sch_e.2025` Line 3; `wv-tax.i_it140.2025` p. 33 |
| `wv.sch_e.l4` | Total WV Adjusted Gross Income | Full-year resident: `max(0, wv.f_it140.l4)`. Part-year resident: `max(0, wv.sch_a.l26)`. (`$0` for NR) | dollars | `wv-tax.sch_e.2025` Line 4; `wv-tax.i_it140.2025` p. 33 |
| `wv.sch_e.l5` | Proportional limitation (`Line 2 * Line 3 / Line 4`) | `$0` if `wv.sch_e.l4 <= 0` or `l3 <= 0`; else `round_dollars(wv.sch_e.l2 * min(1, wv.sch_e.l3 / wv.sch_e.l4))` | dollars | `wv-tax.sch_e.2025` Line 5 |
| `wv.sch_e.l6` | Alternative WV taxable income | Full-year resident: `max(0, wv.f_it140.l7 - wv.sch_e.l3)`. Part-year resident: `max(0, wv.sch_e.l4 - wv.sch_e.l3)`. | dollars | `wv-tax.sch_e.2025` Line 6; `wv-tax.i_it140.2025` p. 33 |
| `wv.sch_e.l7` | Alternative WV income tax | `round_dollars(eval_brackets(wv.sch_e.l6, sb392_rate_schedule(FS)))` (`$0` if `l3 == 0`) | dollars | `wv-tax.sch_e.2025` Line 7; `wv-tax.sb392-rate-cut.2026` |
| `wv.sch_e.l8` | Incremental limitation (`Line 2 - Line 7`) | `max(0, wv.sch_e.l2 - wv.sch_e.l7)` (`$0` if `l3 == 0`) | dollars | `wv-tax.sch_e.2025` Line 8 |
| `wv.sch_e.l9` | Maximum credit (`Line 2 - RECAP Lines 2..26`) | `max(0, wv.sch_e.l2 - wv.ftc1.l8)` | dollars | `wv-tax.sch_e.2025` Line 9 |
| `wv.sch_e.l10` | Allowable Schedule E credit (`RECAP Line 1`) | `min(wv.sch_e.l1, wv.sch_e.l2, wv.sch_e.l5, wv.sch_e.l8, wv.sch_e.l9)` (`$0` if ineligible) | dollars | `wv-tax.sch_e.2025` Line 10; `wv-tax.i_it140.2025` p. 5 |
| `wv.f_it140.l9` | Credits from Tax Credit Recap Schedule | `min(wv.f_it140.l8, wv.sch_e.l10 + wv.ftc1.l8)` (flows to `wv.f_it140.l10 = max(0, l8 - l9)` -> `wv.f_it140.l14` -> `wv.summary.total_tax`) | dollars | `wv-tax.i_it140.2025` pp. 5–6, 25 |

## Conditions and edge cases

1. **Unprorated Exemptions, Low-Income Exclusion, and FTC-1 on Schedule A (`wv-tax.i_it140.2025` pp. 24–25, 32; `wv-tax.sch_a.2025` p. 2; `wv-tax.ftc1.2025`):**
   - Nonresidents and part-year residents complete `Form IT-140` Lines 1–7 using full worldwide income, Schedule M modifications, unprorated Low-Income Earned Income Exclusion (`l5`, if FAGI `<= $10,000` / `$5,000` MFS), and unprorated personal exemptions (`l6`, `$2,000` per exemption or `$500` if zero). `Schedule A Part I` computes `Tentative Tax` on `Line 7` using Rate Schedule I or II and multiplies it by `round_4(Line 26 / FAGI)`.
   - `Schedule FTC-1` is not disallowed or separately prorated for NR/PY; `wv.ftc1.l6` looks up the 2026 FPL percentage using worldwide Modified FAGI (`wv.ftc1.l4`) and multiplies by `wv.f_it140.l8` (which is already apportioned for NR/PY).
   - `Schedule A Part I Line 4` specifies no `1.0000` cap when `Schedule A Line 26 > FAGI > 0`; if `wv.sch_a.l26 > 0` and `wv.f_it140.l1 <= 0`, emit `Unsupported` (`wv.sch_a.negative_fagi`).
2. **5-State Wage Reciprocity & Special Nonresident Filing (`wv-tax.sch_a.2025` p. 2 `Part II`; `wv-tax.i_it140.2025` pp. 17, 30, 33):**
   - West Virginia has reciprocal wage agreements with **5 states**: `KY`, `MD`, `OH`, `PA`, and `VA`.
   - Full-year nonresidents domiciled in `KY, MD, OH, PA, or VA` who do not maintain a WV physical presence `> 183` days are **exempt from WV tax on WV W-2 wages** (`wv.sch_a.l24` excludes `sum_state_w2_wages("WV")` unless overridden via `wv.sch_a.wv_wages`). If their only WV source income is wages/salaries with WV tax withheld (`wv.sch_a.wv_other_income == $0`), they file as a **Special Nonresident** (`Schedule A Part II` Lines 5–7), reporting `wv.f_it140.l8 = $0` and `wv.f_it140.l15 = sum_state_w2_withholding("WV")` (+ any `1099` WV withholding) for a full refund. If they also have non-wage WV source income (`wv.sch_a.wv_other_income != $0`), they file `Schedule A Part I`, where reciprocal WV wages remain `$0` in Column C.
   - Spending `> 183` days in WV (`wv.nr.more_than_183_days = true`) negates the reciprocal exemption (`i_it140` p. 17 statutory residency; specifically `Schedule A Part II` & p. 30 require PA/VA non-military domiciliaries present `> 183` days to file as WV residents).
   - **Schedule E Reciprocity Bar (`i_it140` p. 33):** WV residents and part-year residents **cannot** claim `Schedule E` for taxes paid on wages, salaries, or unemployment compensation earned in `KY, MD, OH, PA, or VA` (`Error` diagnostic + `$0` credit unless `wv.ostc.non_wage_income = true` or `wv.ostc.pa_va_statutory_resident = true` for PA/VA `> 183`-day dual statutory residency).
3. **Schedule E Residency, Local/Foreign, and No-Tax State Rules (`wv-tax.sch_e.2025`; `wv-tax.i_it140.2025` p. 33):**
   - **Nonresidents** are barred from `Schedule E` under all circumstances (`Error` + `$0` credit; WV has no reverse credit).
   - **Part-Year Residents** may claim `Schedule E` only on income earned while a WV resident and included in `Schedule A Line 26`; `Schedule E Line 6` uses `Line 4 - Line 3` (`wv.sch_a.l26 - wv.sch_e.l3`).
   - Taxes paid to a city, township, borough, county, or foreign country (`wv.ostc.is_local_or_foreign = true`) or a no-income-tax state emit `Error` and compute `$0`.
4. **Preserved Tier 1 Scope Gates & Mixed-Residency Guard:** `wv.sctc_claimed` (`wv.sctc`), `wv.heptc_claimed` (`wv.heptc1`), `wv.use_tax_applicable` (`wv.schedule_ut`), `wv.other_recap_credits_claimed` (`wv.recap_credits`), unclassified `us.1099-int.*.box8` (`wv.non_wv_muni_interest`), `wv.nr.joint_mixed_residency`, `wv.nr.active_military_non_domicile`, and `wv.unsupported.*` remain gated `Unsupported`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 SB 392 Rate Schedule I `2.11% / 2.81% / 3.16% / 4.22% / 4.58%`, `$2,000` personal exemption):

| Scenario | Inputs | Expected |
|---|---|---|
| **WV Nonresident (zero WV source)** | Single, `wv.residency = "nonresident"`, `wv.nr.domicile_state = "TX"`, TX W-2 `$100,000` (`box15="TX"`) | `wv.f_it140.l7 = 98000`, `wv.sch_a.part1.l1 = 3691`, `wv.sch_a.l26 = 0`, `wv.sch_a.part1.ratio = 0.0000`, `wv.f_it140.l8 = 0`, `wv.summary.total_tax = 0` |
| **WV Nonresident (`OH` Reciprocity / Special Nonresident)** | Single, `wv.residency = "nonresident"`, `wv.nr.domicile_state = "OH"`, WV W-2 `$60,000` (`box15="WV"`, `$2,400` WH) | `wv.f_it140.l7 = 58000`, `wv.sch_a.l26 = 0`, `wv.sch_a.part1.ratio = 0.0000`, `wv.f_it140.l8 = 0`, `wv.f_it140.l15 = 2400`, `wv.summary.total_tax = 0`, `wv.summary.refund_or_owed = 2400` |
| **WV Part-Year Resident (`$40k` WV + `$60k` out-of-state)** | Single, `wv.residency = "part_year_resident"`, WV W-2 `$40,000` (`box15="WV"`, `wv_wages = 40000`) + TX W-2 `$60,000` (`box15="TX"`) | `wv.f_it140.l7 = 98000`, `wv.sch_a.part1.l1 = 3691`, `wv.sch_a.l26 = 40000`, `wv.sch_a.part1.ratio = 0.4000`, `wv.f_it140.l8 = 1476`, `wv.summary.total_tax = 1476` |
| **WV Resident Schedule E (`NY` `$40k`, `$3k` paid)** | Single, `wv.residency = "full_year_resident"`, WV W-2 `$60,000` + NY W-2 `$40,000`, `wv.other_state_credit_claimed = true`, `wv.ostc.other_state = "NY"`, `wv.ostc.qualifying_income = 40000`, `wv.ostc.tax_paid = 3000` | `wv.f_it140.l7 = 98000`, `wv.f_it140.l8 = 3691`, `wv.sch_e.l5 = 1476`, `wv.sch_e.l6 = 58000`, `wv.sch_e.l7 = 1866`, `wv.sch_e.l8 = 1825`, `wv.sch_e.l10 = 1476`, `wv.f_it140.l9 = 1476`, `wv.summary.total_tax = 2215` |

## Verification log

- **2026-12-02 (independent review):**
  - Inspected cached official PDFs/HTML directly via `pymupdf` in `research/cache/`: `wv-tax.sch_a.2025.pdf` (pp. 1–2, Lines 1–26, Part I Lines 1–4, Part II Lines 5–7 & Boxes 1–6), `wv-tax.sch_e.2025.pdf` (Lines 1–10), `wv-tax.ftc1.2025.pdf` (Lines 1–8), `wv-tax.i_it140.2025.pdf` (Form IT-140, RECAP Lines 1–27, and printed pp. 17–20, 24–25, 30–33), and `wv-tax.sb392-rate-cut.2026.html` (`W. Va. Code § 11-21-4j` Rate Schedules I & II).
  - Verified uncapped 4-decimal `Schedule A Part I` apportionment (`round_4(Line 26 / IT-140 Line 1)` applied to Rate Schedule Tentative Tax on unprorated `IT-140 Line 7`), unprorated `FTC-1` applied to apportioned `IT-140 Line 8`, 5-state reciprocity (`KY, MD, OH, PA, VA`) with `> 183`-day statutory-residency / PA-VA bar & `DD Form 2058` military guard, and `Schedule E` Lines 1–10 (`min(l1, l2, l5, l8, l9)`, PY `l6 = l4 - l3`, reciprocal wage/UI bar with PA/VA `> 183`-day dual-resident exception).
  - Fixed `wv.sch_a.wv_exempt_fed_additions` default wording from `FY` to `PY` (since full-year residents do not file `Schedule A`) and clarified `Part II` Lines 5–7 reference.
  - Cross-checked all referenced node IDs (`wv.f_it140.*`, `wv.sch_m.l52`, `wv.ftc1.*`, `wv.summary.*`) and preserved Tier 1 `wv.scope` gates in `crates/t4a-states-2026/src/wv.rs`: zero broken references or DAG cycles.
  - Re-computed all 4 worked examples in Python `decimal.Decimal` (`ROUND_HALF_UP`): exact match (`98000 / 3691 / 0 / 0.0000 / 0`; `58000 / 0 / 2400 / 2400`; `98000 / 3691 / 40000 / 0.4000 / 1476`; `98000 / 3691 / 1476 / 58000 / 1866 / 1825 / 1476 / 2215`).

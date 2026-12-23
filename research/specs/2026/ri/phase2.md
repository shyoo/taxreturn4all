# Rhode Island Tier 2: Form RI-1040NR (Schedule II Nonresident & Schedule III Part-Year Resident) and Schedule II Resident OSTC — TY2026

| | |
|---|---|
| Form | `ri.ri1040nr` (`Form RI-1040NR`, `Schedule II` Full-Year Nonresident, `Schedule III` Part-Year Resident, `Schedule I`, `Schedule EIC`), `ri.ri1040` `Schedule II` (`Credit for Income Taxes Paid to Another State`) |
| Sources | **2026 Primary:** `ri-dot.adv-2026-24.2026`, `ri-dot.ri1040es.2026`, `ri-dot.withholding-booklet.2026`, `ri-dot.legislative-summary.2026`, `ri-dot.adv-2026-02.2026`, `ri-dot.pub-2026-01.2026`<br>**Baseline Structural Reference (pending TY2026 Form RI-1040 / RI-1040NR PDF release):** `ri-dot.ri1040nr.2025`, `ri-dot.i1040nr.2025`, `ri-dot.ri1040nr-sch2.2025`, `ri-dot.ri1040nr-sch3.2025`, `ri-dot.ri1040.2025`, `ri-dot.i1040.2025`, `ri-dot.tax-tables.2025`, `ri-dot.sch-m.2025`, `ri-dot.ss-ws.2025`, `ri-dot.ind-health.2025` |
| Author | Antigravity, 2026-12-02 |
| Verifier | verified (independent review, 2026-12-02) |
| Scope | Tier 2 expansion of [`research/specs/2026/ri/resident.md`](resident.md): **Form RI-1040NR** (`Nonresident` via `RI Schedule II` and `Part-Year Resident` via `RI Schedule III` using 4-decimal-place `0.0000`–`1.0000` `ROUND_HALF_UP` Modified RI Income / Modified Federal AGI ratio applied to RI tax after `Schedule I` Child & Dependent Care Credit, plus proportional `Schedule EIC` proration on `Line 39` -> `Line 17d`), **RI-1040NR Schedule III Part 2** (`Part-Year Resident` credit for income taxes paid to another state while a RI resident), and **RI-1040 Schedule II** (`Full-Year Resident` OSTC on `ri.ri1040.l9b` after `ri.ri1040.l9a` Child & Dependent Care Credit, barring nonresidents and local/foreign/no-tax jurisdictions). Preserves Tier 1 `ri.scope` gates (`ri.health_mandate_penalty` when `ri.health_coverage.full_year == false` for full-year and part-year residents—exempt for nonresidents—plus `ri.schm.l2_hr1_174a`, `ri.non_ri_muni_interest`, `ri.unsupported.*`) and adds `ri.nr.joint_mixed_residency`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ri.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ri-dot.i1040nr.2025` p. I-1; `ri-dot.ri1040nr.2025` p. 1 |
| `ri.ri1040nr.ri_wages` | Money | Override for Rhode Island wages (`RI-1040NR Sch II Line 1 Col A` / `Sch III Line 1 Col B + Col D`). Defaults to `sum_state_w2_wages("RI")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("RI")` (or `us.f1040.l1z` if no W-2 state codes present). | `ri-dot.ri1040nr-sch2.2025` Line 1, Part 2; `ri-dot.ri1040nr-sch3.2025` Line 1; `ri-dot.i1040nr.2025` pp. I-6, I-8..I-9 |
| `ri.ri1040nr.ri_other_income` | Money | Override for RI-sourced non-wage federal income net of RI-allocated federal Form 1040 Line 10 adjustments (`Sch II Lines 2–7 minus Line 9 Col A` for NR; `Sch III` resident-period non-wage income + nonresident-period RI-source non-wage income net of period/RI adjustments for PY; defaults `$0`). | `ri-dot.ri1040nr-sch2.2025` Lines 2–10; `ri-dot.ri1040nr-sch3.2025` Lines 2–10; `ri-dot.i1040nr.2025` pp. I-6..I-9 |
| `ri.ri1040nr.ri_modifications` | Money | Override for net Schedule M modifications attributable to RI income (`Sch II Line 11 Col A` for NR; `Sch III Line 11 Col B + Col D` for PY; signed, defaults `$0`). | `ri-dot.ri1040nr-sch2.2025` Line 11; `ri-dot.ri1040nr-sch3.2025` Line 11; `ri-dot.i1040nr.2025` pp. I-7, I-9 |
| `ri.other_state_credit_claimed` | Bool | Claiming Credit for Income Taxes Paid to Another State (`RI-1040 Schedule II` for FY; `RI-1040NR Schedule III Part 2` for PY) | `ri-dot.ri1040.2025` p. 3; `ri-dot.ri1040nr-sch3.2025` p. 2 |
| `ri.ostc.other_state` | Text | Other U.S. state / D.C. two-letter USPS code (`RI` has no wage reciprocity agreements) | `ri-dot.i1040.2025` p. I-6; `ri-dot.i1040nr.2025` p. I-9 |
| `ri.ostc.qualifying_income` | Money | Income derived from and taxed by the other state (`RI-1040 Sch II Line 24` for FY; income taxed by other state while a RI resident included on `RI-1040NR Sch III Line 10 Col B` -> `Line 18` for PY) | `ri-dot.ri1040.2025` p. 3 Line 24; `ri-dot.ri1040nr-sch3.2025` p. 2 Line 18 |
| `ri.ostc.tax_paid` | Money | Net income tax due and paid to the other state (`RI-1040 Sch II Line 28`; `RI-1040NR Sch III Line 22`; `$0` if all withholding refunded) | `ri-dot.i1040.2025` p. I-6 Line 28; `ri-dot.i1040nr.2025` p. I-9 Line 22 |
| `ri.ostc.other_state_agi` | Money | Part-Year Residents only (`RI-1040NR Sch III Line 24`): Total AGI from the other state's income tax return (defaults to `ri.ostc.qualifying_income` when omitted so `Line 25 = 1.0000`) | `ri-dot.ri1040nr-sch3.2025` p. 2 Lines 23–25; `ri-dot.i1040nr.2025` p. I-9 |
| `ri.ostc.is_local_or_foreign` | Bool | True if tax was paid to a foreign country/province, U.S. territory, or local city/county (`Error` & `$0` since `R.I. Gen. Laws § 44-30-18` applies to another U.S. state / D.C. only) | `ri-dot.i1040.2025` p. I-6; `R.I. Gen. Laws § 44-30-18` |
| `ri.nr.joint_mixed_residency` | Bool | True when married filing jointly federally with one RI resident spouse and one nonresident spouse not electing joint full-year resident filing (`Unsupported`) | `ri-dot.i1040nr.2025` p. I-2 |

## Lines

### 1. Nonresident / Part-Year Return (`Form RI-1040NR`, `Schedule II`, `Schedule III`, `Schedule I`, `Schedule EIC`)

`Form RI-1040NR` Lines `1–8` compute everywhere Modified Federal AGI (`l3`), TY2026 Standard Deduction (`l4`: `$11,200` / `$22,400` / `$16,800`, phased out over `$261,000–$290,800`), Exemptions (`l6`: `$5,250` per exemption, same phaseout), RI Taxable Income (`l7`), and RI Income Tax (`l8`: `< $100,000` `$50`-bucket Tax Table; `>= $100,000` uniform `3.75% / 4.75% / 5.99%` schedule) identically to `Form RI-1040` Lines `1–8`.

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ri.ri1040nr.l1..l8` | Base computation lines (`RI-1040NR` L1–L8) | Identical to `ri.ri1040.l1..l8` (everywhere Modified Federal AGI, full RI standard deduction/exemptions, `< $100k` Tax Table / `>= $100k` Rate Schedule). | dollars | `ri-dot.ri1040nr.2025` p. 1; `ri-dot.adv-2026-24.2026` pp. 1–2 |
| `ri.ri1040nr.l9` | RI percentage of allowable federal credit (`Sch I Line 25`) | `min(ri.ri1040nr.l8, round_dollars(us.f2441.l11 * 25%))` (same as `ri.schi.l22`; subtracted **before** allocation) | dollars | `ri-dot.ri1040nr.2025` pp. 1, 3 Lines 22–25; `ri-dot.i1040nr.2025` pp. I-5..I-6 |
| `ri.ri1040nr.l10` | RI tax after federal credit, before allocation | `max(0, ri.ri1040nr.l8 - ri.ri1040nr.l9)` | dollars | `ri-dot.ri1040nr.2025` p. 1 Line 10 |
| `ri.ri1040nr.sch2.l12a` | Modified RI Source Income (`Sch II Line 12 Col A`) | For `nonresident`: `round_dollars(effective_ri_wages + ri.ri1040nr.ri_other_income + ri.ri1040nr.ri_modifications)`. (`$0` otherwise.) | dollars | `ri-dot.ri1040nr-sch2.2025` p. 1 Lines 1–12 |
| `ri.ri1040nr.sch3.l13` | Total RI Income (`Sch III Part 1 Line 13`) | For `part_year_resident`: `round_dollars(effective_ri_wages + ri.ri1040nr.ri_other_income + ri.ri1040nr.ri_modifications)` (`Line 12 Col B + Line 12 Col D`). (`$0` otherwise.) | dollars | `ri-dot.ri1040nr-sch3.2025` p. 1 Lines 1–13 |
| `ri.ri1040nr.alloc_pct` | RI allocation percentage (`Sch II Line 13` / `Sch III Line 14`) | Let `ri_inc` = `sch2.l12a` (NR) or `sch3.l13` (PY), `fed_mod` = `ri.ri1040.l3`. For PY/NR: `0.0000` if `ri_inc <= 0`; `1.0000` if `ri_inc >= fed_mod` (including `fed_mod <= 0 < ri_inc`); else `round_4(ri_inc / fed_mod)`. For FY: `1.0000`. | 4 dec (`0.0000`–`1.0000`) | `ri-dot.ri1040nr-sch2.2025` Line 13; `ri-dot.ri1040nr-sch3.2025` Line 14; `ri-dot.i1040nr.2025` pp. I-8..I-9 |
| `ri.ri1040nr.sch2.l15` | Nonresident RI Income Tax (`Sch II Line 15`) | For `nonresident`: `round_dollars(ri.ri1040nr.l10 * ri.ri1040nr.alloc_pct)` (`$0` otherwise) | dollars | `ri-dot.ri1040nr-sch2.2025` Lines 14–15 |
| `ri.ri1040nr.sch3.l16` | Part-Year RI Tax before OSTC (`Sch III Line 16`) | For `part_year_resident`: `round_dollars(ri.ri1040nr.l10 * ri.ri1040nr.alloc_pct)` (`$0` otherwise) | dollars | `ri-dot.ri1040nr-sch3.2025` Lines 15–16 |
| `ri.ri1040nr.l11` | Rhode Island Allocated Income Tax (`RI-1040NR` L11) | Nonresident: `ri.ri1040nr.sch2.l15`. Part-Year Resident: `ri.ri1040nr.sch3.l28` (`max(0, sch3.l16 - sch3.l27)`). | dollars | `ri-dot.ri1040nr.2025` p. 1 Line 11; `ri-dot.i1040nr.2025` p. I-5 |
| `ri.ri1040nr.l13a`, `l15a`, `l15b`, `l16b` | Tax After RI Credits, Use Tax, Mandate & Total Tax | `l13a = max(0, l11 - l12)` (`l12 = $0` Sch CR); `l15a = ri.use_tax` (fallback `ri.use_tax_due`); `l15b = $0` (`nonresident` exempt; `part_year_resident` gated `Unsupported` if `ri.health_coverage.full_year == false`); `l16a = l16b = l13a + l13b + l14 + l15a + l15b`. | dollars | `ri-dot.ri1040nr.2025` p. 1 Lines 12–16b; `ri-dot.i1040nr.2025` p. I-5 |
| `ri.ri1040nr.scheic.l39` / `l17d` | Prorated RI Earned Income Credit (`Sch EIC Line 39`) | `l37 = round_dollars(us.f1040.l27a * 16%)` (unless `us.eic.opt_out`); `l39 = round_dollars(l37 * ri.ri1040nr.alloc_pct)` -> `l17d` -> `l17f` / `l17h` -> `l18a`/`l18c` or `l19`/`l20` (`FY` uses `ri.scheic.l41` -> `ri.ri1040.l14d`) | dollars | `ri-dot.ri1040nr.2025` pp. 2–3 Lines 35–39, 17d; `ri-dot.i1040nr.2025` p. I-9 |

### 2. Credit for Income Taxes Paid to Another State (`RI-1040 Schedule II` Full-Year & `RI-1040NR Schedule III Part 2` Part-Year)

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ri.sch2.l23` | FY RI tax base after federal credit (`RI-1040` Sch II L23) | `max(0, ri.ri1040.l8 - ri.ri1040.l9a)` | dollars | `ri-dot.ri1040.2025` p. 3 Line 23; `ri-dot.i1040.2025` p. I-6 |
| `ri.sch2.l24` | FY Income derived from other state (`Sch II L24`) | Eligible `min(max(0, ri.ostc.qualifying_income), max(0, ri.ri1040.l3))` (`$0` if not FY or ineligible) | dollars | `ri-dot.ri1040.2025` p. 3 Line 24 |
| `ri.sch2.l26` | FY Other-state ratio (`Sch II L26`) | `clamp_unit(round_4(ri.sch2.l24 / max(0, ri.ri1040.l3)))` (`0.0000` if denominator `<= 0`) | 4 dec (`0.0000`–`1.0000`) | `ri-dot.ri1040.2025` p. 3 Line 26; `ri-dot.i1040.2025` p. I-6 |
| `ri.sch2.l27` | FY Tentative credit (`Sch II L27`) | `round_dollars(ri.sch2.l23 * ri.sch2.l26)` | dollars | `ri-dot.ri1040.2025` p. 3 Line 27 |
| `ri.sch2.l29` / `ri.ri1040.l9b` | FY Maximum OSTC (`Sch II L29` -> `RI-1040 L9b`) | For FY when eligible: `min(ri.sch2.l23, ri.sch2.l27, max(0, ri.ostc.tax_paid))` (`$0` otherwise). Flows to `l9d = l9a + l9b + l9c` -> `l10a`. | dollars | `ri-dot.ri1040.2025` p. 3 Lines 28–29, p. 1 Line 9b |
| `ri.ri1040nr.sch3.l18` | PY Income taxed by other state while RI resident (`Sch III L18`) | Eligible `min(max(0, ri.ostc.qualifying_income), max(0, ri.ri1040nr.sch3.l13))` (`$0` if not PY or ineligible) | dollars | `ri-dot.ri1040nr-sch3.2025` p. 2 Lines 18–19; `ri-dot.i1040nr.2025` p. I-9 |
| `ri.ri1040nr.sch3.l20` | PY RI-portion share (`Sch III L20`) | `clamp_unit(round_4(ri.ri1040nr.sch3.l18 / max(0, ri.ri1040nr.sch3.l13)))` (`0.0000` if `l13 <= 0`) | 4 dec (`0.0000`–`1.0000`) | `ri-dot.ri1040nr-sch3.2025` p. 2 Line 20 |
| `ri.ri1040nr.sch3.l21` | PY RI tax attributable to other-state income (`Sch III L21`) | `round_dollars(ri.ri1040nr.sch3.l16 * ri.ri1040nr.sch3.l20)` | dollars | `ri-dot.ri1040nr-sch3.2025` p. 2 Line 21 |
| `ri.ri1040nr.sch3.l25` | PY Other-state return share (`Sch III L25`) | `0.0000` if `l18 <= 0`; `1.0000` if `effective_other_state_agi <= 0` or `l18 >= effective_other_state_agi`; else `round_4(l18 / effective_other_state_agi)` where `effective_other_state_agi` defaults to `l18` when `ri.ostc.other_state_agi` is absent (`1.0000`) | 4 dec (`0.0000`–`1.0000`) | `ri-dot.ri1040nr-sch3.2025` p. 2 Lines 23–25; `ri-dot.i1040nr.2025` p. I-9 |
| `ri.ri1040nr.sch3.l26` | PY Pro-rated other-state tax paid (`Sch III L26`) | `round_dollars(max(0, ri.ostc.tax_paid) * ri.ri1040nr.sch3.l25)` | dollars | `ri-dot.ri1040nr-sch3.2025` p. 2 Line 26 |
| `ri.ri1040nr.sch3.l27` | PY Maximum OSTC (`Sch III L27`) | `min(ri.ri1040nr.sch3.l16, ri.ri1040nr.sch3.l21, ri.ri1040nr.sch3.l26)` | dollars | `ri-dot.ri1040nr-sch3.2025` p. 2 Line 27 |
| `ri.ri1040nr.sch3.l28` | PY RI Income Tax after OSTC (`Sch III L28` -> `RI-1040NR L11`) | `max(0, ri.ri1040nr.sch3.l16 - ri.ri1040nr.sch3.l27)` | dollars | `ri-dot.ri1040nr-sch3.2025` p. 2 Line 28 |
| `ri.summary.*` | Summary adapters (`agi`, `taxable_income`, `total_tax`, `refund_or_owed`) | `agi = ri.ri1040.l3`; `taxable_income = ri.ri1040.l7`; `total_tax = ri.ri1040nr.l16b` if PY/NR else `ri.ri1040.l13b`; `refund_or_owed = net_payments - total_tax`. | dollars | `ri-dot.ri1040.2025` p. 1; `ri-dot.ri1040nr.2025` pp. 1–2 |

## Conditions and edge cases

1. **Schedule I vs. Schedule EIC Ordering on `Form RI-1040NR` (`ri-dot.ri1040nr.2025` pp. 1, 3):**
   - `Schedule I` Child & Dependent Care Credit (`25%` of `us.f2441.l11`, capped at `Line 8`) is subtracted on `Line 9` **before** `Line 11` apportionment (`Line 10 = Line 8 - Line 9`; `Line 11 = Line 10 * alloc_pct`).
   - By contrast, `Schedule EIC` (`16%` of `us.f1040.l27a` on `Line 37`) is multiplied on `Line 38–39` by the RI allocation percentage (`Schedule II Line 13` or `Schedule III Line 14`, or `1.0000` if all income is from RI).
2. **OSTC Eligibility, No Reciprocity & Multiple States (`ri-dot.i1040.2025` p. I-6; `ri-dot.i1040nr.2025` p. I-9; `R.I. Gen. Laws § 44-30-18`):**
   - Rhode Island has **no** interstate wage reciprocity agreements (`is_wage_reciprocal("ri", _) == false`).
   - Full-year **nonresidents** do not qualify for OSTC (`RI-1040NR` provides OSTC only on `Schedule III Part 2` for part-year residents' RI-resident-period income). Claiming `ri.other_state_credit_claimed = true` as a `nonresident` emits an `Error` diagnostic and computes `$0`.
   - `R.I. Gen. Laws § 44-30-18` allows credit for income taxes paid to another U.S. state (including D.C.). Entering `ri.ostc.is_local_or_foreign = true`, a foreign/territory code, `"RI"`, or a no-income-tax state (`AK, FL, NV, NH, SD, TN, TX, WA, WY`) emits `Error` and computes `$0`. Multi-state credits (`Form RI-1040MU` / `Form RI-1040NR-MU`) trigger `Unsupported` if flagged (`ri.unsupported.ri1040mu`).
3. **Individual Mandate Exemption for Nonresidents (`ri-dot.i1040nr.2025` p. I-5 Line 15b):**
   - Full-year nonresidents are not subject to the Rhode Island Individual Health Insurance Mandate (`ri.ri1040nr.l15b = $0` regardless of `ri.health_coverage.full_year`). Part-year residents and full-year residents with `ri.health_coverage.full_year == false` still trigger `Unsupported` (`ri.health_mandate_penalty`) pending TY2026 `Form IND-HEALTH` parameters.
4. **Preserved Tier 1 Scope Gates & Mixed-Residency Joint Returns:**
   - `ri.schm.l2_hr1_174a` (OBBBA `IRC § 174A`), `ri.non_ri_muni_interest`, `ri.unsupported.*` (`RI-1040H`, `Schedule CR`, `RI-6238`, `RI-2210`, `RI-1040MU`), and new `ri.nr.joint_mixed_residency` (`ri-dot.i1040nr.2025` p. I-2) emit `Unsupported`. Note also that federal `Form 1040NR` nonresident aliens receive `$0` RI standard deduction (`ri-dot.i1040nr.2025` p. I-5).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 Single `$11,200` standard deduction, `$5,250` exemption, `< $100,000` `$50`-bucket Tax Table, `>= $100,000` Rate Schedule):

| Scenario | Inputs | Expected |
|---|---|---|
| **RI Nonresident (zero RI source)** | Single, `ri.residency = "nonresident"`, MA W-2 `$100,000` (`box15="MA"`) | `ri.ri1040.l7 = 83550`, `ri.ri1040.l8 = 3149`, `ri.ri1040nr.sch2.l12a = 0`, `ri.ri1040nr.alloc_pct = 0.0000`, `ri.ri1040nr.l11 = 0`, `ri.summary.total_tax = 0` |
| **RI Nonresident (`$40k` RI + `$60k` MA + Sch I)** | Single, `ri.residency = "nonresident"`, RI W-2 `$40,000` (`box15="RI"`, `$1,500` WH) + MA W-2 `$60,000`, `us.f2441.l11 = 800` | `ri.ri1040.l8 = 3149`, `ri.ri1040nr.l9 = 200`, `ri.ri1040nr.l10 = 2949`, `ri.ri1040nr.alloc_pct = 0.4000`, `ri.ri1040nr.l11 = 1180`, `ri.summary.total_tax = 1180`, `ri.summary.refund_or_owed = 320` |
| **RI Part-Year (`$60k` RI period, `$20k` taxed by MA)** | Single, `ri.residency = "part_year_resident"`, `ri.ri1040nr.ri_wages = 60000`, non-RI W-2 `$40,000` (`FAGI = $100,000`), `ri.other_state_credit_claimed = true`, `ri.ostc.other_state = "MA"`, `ri.ostc.qualifying_income = 20000`, `ri.ostc.tax_paid = 1000` | `ri.ri1040nr.alloc_pct = 0.6000`, `ri.ri1040nr.sch3.l16 = 1889`, `ri.ri1040nr.sch3.l20 = 0.3333`, `ri.ri1040nr.sch3.l21 = 630`, `ri.ri1040nr.sch3.l27 = 630`, `ri.ri1040nr.l11 = 1259`, `ri.summary.total_tax = 1259` |
| **RI Full-Year Resident `Schedule II` OSTC (`MA`)** | Single, `ri.residency = "full_year_resident"`, RI W-2 `$80,000` + MA W-2 `$40,000` (`FAGI = $120,000`), `us.f2441.l11 = 1000`, `ri.other_state_credit_claimed = true`, `ri.ostc.other_state = "MA"`, `ri.ostc.qualifying_income = 40000`, `ri.ostc.tax_paid = 2000` | `ri.ri1040.l7 = 103550`, `ri.ri1040.l8 = 4098`, `ri.ri1040.l9a = 250`, `ri.sch2.l23 = 3848`, `ri.sch2.l26 = 0.3333`, `ri.sch2.l27 = 1283`, `ri.ri1040.l9b = 1283`, `ri.ri1040.l10a = 2565`, `ri.summary.total_tax = 2565` |

## Verification log

- **2026-12-02 (Independent Review):**
  - **Source Registry & Official PDFs (`research/cache/`):** Verified all `16/16` cited `ri-dot.*` source IDs against `research/sources/ri-2026.toml` and `ri-2025.toml` (`0` missing). Inspected `ri-dot.ri1040nr.2025.pdf` (pp. 1–5), `ri-dot.i1040nr.2025.pdf` (pp. I-1..I-16), `ri-dot.ri1040nr-sch2.2025.pdf` (pp. 1–2), `ri-dot.ri1040nr-sch3.2025.pdf` (pp. 1–2), `ri-dot.ri1040.2025.pdf` (pp. 1–5), and `ri-dot.i1040.2025.pdf` (pp. I-5..I-7) via PyMuPDF.
  - **Rule & Form Checks:** Confirmed 4-decimal (`0.0000`–`1.0000`) ratios on `Schedule II Line 13`, `Schedule III Lines 14, 20, 25`, `Schedule EIC Line 38` (`RIAllocation` maxlen `6`), and `RI-1040 Schedule II Line 26`; confirmed `Schedule I` Child & Dependent Care Credit (`Line 9`) is subtracted before `Line 11` allocation (`Line 10 = Line 8 - Line 9`), whereas `Schedule EIC` (`Lines 35–39 -> Line 17d`) is prorated by `alloc_pct` after the `16%` rate; confirmed `Schedule II` (FY) and `Schedule III Part 2` (PY) OSTC formulas, nonresident OSTC bar, and `Line 15b` Health Mandate exemption for full-year nonresidents (`i1040nr` p. I-5).
  - **Worked Examples & Code Cross-Check:** Recomputed all 4 scenarios in Python `Decimal` (`ROUND_HALF_UP`) with exact agreement. Verified Tier-1 node IDs (`ri.ri1040.l1..l10a`, `ri.ri1040.l13b`, `ri.ri1040.l9b`, `ri.schi.l22`, `ri.summary.*`) and `ri.scope` gates (`ri.health_mandate_penalty`, `ri.schm.l2_hr1_174a`, `ri.non_ri_muni_interest`, `ri.unsupported.*`) against `crates/t4a-states-2026/src/ri.rs` and `t4a-fed-2026` (`0` broken refs, acyclic DAG). Clarified `ri.use_tax` fallback (`ri.use_tax_due`), `Schedule EIC Line 37` intermediate, and `Sch III Line 25` `<= 0` denominator guard.

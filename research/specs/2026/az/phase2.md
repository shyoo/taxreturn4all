# Arizona Tier 2: Form 140PY (Part-Year Resident), Form 140NR (Nonresident) & Form 309 (Credit for Taxes Paid to Another State) — TY2026

| | |
|---|---|
| Form | `az.f140py` (`Form 140PY`), `az.f140nr` (`Form 140NR`), `az.f309` (`Form 309`) |
| Sources | **2026 Primary:** `azdor.f140es.2026`, `azleg.hb4168.2026`, `azleg.ars43_1011.2026`, `azleg.ars43_1023.2026`, `azleg.ars43_1041.2026`, `azleg.ars43_1073.2026`, `azleg.ars43_1073_01.2026`<br>**Baseline Structural Reference (pending 2026 Forms 140PY / 140NR / 309):** `azdor.f140py.2025`, `azdor.i140py.2025`, `azdor.f140nr.2025`, `azdor.i140nr.2025`, `azdor.f309.2025`, `azdor.i309.2025`, `azleg.ars43_1071.2025`, `azleg.ars43_1091.2025`, `azleg.ars43_1094.2025`, `azleg.ars43_1095.2025`, `azleg.ars43_1096.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/az/resident.md`](resident.md): **Form 140PY** (`Part-Year Resident`: 3-decimal `Line 27` AZ income ratio capped at `1.000`, prorated exemptions & Dependent Tax Credit, **UNPRORATED** TY2026 standard deduction `$16,100/$24,150/$32,200`), **Form 140NR** (`Nonresident`: 3-decimal `Line 27` ratio capped at `1.000`, **PRORATED** TY2026 standard deduction, prorated exemptions & Dependent Tax Credit, no Family Income Tax Credit or Increased Excise Tax Credit), and **Form 309** (`Credit for Taxes Paid to Another State or Country`: 4-decimal Lines `10` & `15` capped at `1.0000`, applied after all other credits; AZ residents blocked on reverse-credit states `CA, IN, OR, VA` & no-tax states; nonresidents of `CA, IN, OR, VA` allowed reverse credit on `140NR`; city/county taxes & interest/penalties blocked). Preserves Tier 1 gates (`az.itemized_salt_cap_2026`, `az.sch1a_subtractions_2026`, `az.hoh_charitable_std_ded_2026`, `az.sbi_elected`, `az.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `az.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `azdor.f140py.2025`; `azdor.f140nr.2025` |
| `az.nr.domicile_state` | Text | Nonresident domicile USPS code (for `Form 309` nonresident reverse-credit eligibility: `"CA"`, `"IN"`, `"OR"`, `"VA"`) | `azdor.i309.2025` p. 2; `A.R.S. § 43-1096` |
| `az.nr.az_wages` | Money | Override for AZ-allocated wages (`140PY/140NR Line 15`). Defaults to `sum_state_w2_wages("AZ")` (or `us.f1040.l1z` for PY when no W-2 state codes are present). | `azdor.i140py.2025`; `azdor.i140nr.2025` |
| `az.nr.az_other_income` | Money | Net non-wage income allocated to AZ (`140PY/140NR` net `Line 26` minus `az_wages`, defaults `$0`) | `azdor.f140nr.2025` Lines 16–26 |
| `az.nr.az_subtractions` | Money | AZ subtractions attributable to AZ-sourced / resident-period income (e.g. U.S. interest included in `Line 26`; defaults `$0`) | `azdor.f140nr.2025` Lines 43–45 |
| `az.other_state_credit_claimed` | Bool | Claiming Credit for Taxes Paid to Another State (`Form 309`) | `azdor.f309.2025` |
| `az.ostc.other_state` | Text | Other state USPS code (`"DC"` `D-30` allowed per `i309` p. 2 if `non_wage_income`; `"CA"/"IN"/"OR"/"VA"` blocked for AZ residents on Form 309, allowed for NR reverse credit) | `azdor.i309.2025` p. 2 |
| `az.ostc.qualifying_income` | Money | Income subject to tax by both AZ and the other jurisdiction (`Form 309 Part 1 Line 6` = `Part 2 Lines 8 & 13`) | `azdor.f309.2025` Lines 5–8 |
| `az.ostc.other_state_total_income` | Money | Entire income upon which other state's income tax is imposed (`Form 309 Line 14`; defaults to `az.nr.l25` (`FAGI`) when omitted/zero for a `140NR` reverse-credit return, or `qualifying_income` when omitted/zero for resident/PY) | `azdor.f309.2025` Line 14; `azdor.i309.2025` p. 7 |
| `az.ostc.tax_paid` | Money | Net income tax paid to the other state/country (`Form 309 Line 12b`) | `azdor.f309.2025` Line 12b |
| `az.ostc.non_wage_income` | Bool | True if `"DC"` tax is individual `D-30` Unincorporated Business Franchise Tax (`azdor.i309.2025` p. 2) | `azdor.i309.2025` p. 2 |
| `az.ostc.is_local_tax` | Bool | True if tax was paid to a city or county (disallowed on Form 309 -> `Error` & `$0`) | `azdor.i309.2025` p. 1 |
| `az.ostc.is_foreign` | Bool | True if tax paid to a foreign country (supported via Form 309 unless `is_local_tax = true`) | `azdor.i309.2025` p. 1 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `az.nr.l25` | Federal AGI (`140PY/140NR Line 25`) | Copy `az.f140.l12` (`us.f1040.l11b`) | dollars | `azdor.i140py.2025`; `azdor.i140nr.2025` Line 25 |
| `az.nr.l26` | Arizona Gross Income (`140PY/140NR Line 26`) | `az.nr.az_wages + az.nr.az_other_income` | dollars | `azdor.i140nr.2025` Line 26 |
| `az.nr.l27` | Arizona Income Ratio (`140PY/140NR Line 27`) | Follow exact `i140nr` p. 9 / `i140py` p. 10 sign table: if `l26 == 0 && l25 == 0` -> `1.000`; if `l26 > 0 && l25 <= 0` -> `1.000`; if `l26 <= 0 && l25 > 0` -> `0.000`; if `l26 == 0 && l25 < 0` -> `0.000`; if `l26 < 0 && l25 < 0` -> `clamp_unit(round_3(abs(l26) / abs(l25)))`; else `clamp_unit(round_3(l26 / l25))`. | 3 dec (`0.000`) | `azdor.i140nr.2025` p. 9; `azdor.i140py.2025` p. 10 |
| `az.f140.l42` | Arizona Adjusted Gross Income (`140PY/NR Line 52`) | Full-year: `(l24 - l37 - l41).non_negative()`. PY/NR: `(az.nr.l26 + py_additions - py_subtractions - prorated_exemptions).non_negative()`, where `prorated_exemptions = round_dollars(raw_exemptions * az.nr.l27)`. | dollars | `azdor.f140py.2025` Lines 50–52; `azdor.f140nr.2025` Lines 50–52 |
| `az.f140.l43` | Allowable Deduction (`140PY/NR Line 53`) | **Full-Year & `140PY`:** Full TY2026 Standard Deduction (`$16,100/$24,150/$32,200`) **NOT prorated** (or itemized). **`140NR`:** `round_dollars(std_ded * az.nr.l27)` (**prorated by `Line 27`**!). | dollars | `azdor.i140py.2025` p. 24; `azdor.i140nr.2025` pp. 19–20 |
| `az.f140.l44` | Increased Charitable Std Ded (`Line 54`) | `100%` up to `$1,000`/`$2,000` (`A.R.S. § 43-1041(I)(2)` when `l43` is std ded): `140PY` unprorated (`140PY` p. 3); `140NR` **prorated by `az.nr.l27`** (`round_dollars(charitable_increase * az.nr.l27)` per `140NR` p. 3 Lines 8C–9C); `hoh/qss > 0` kept `Unsupported`. | dollars | `azdor.f140py.2025` p. 3; `azdor.f140nr.2025` p. 3; `azdor.i140nr.2025` p. 20; `H.B. 4168 § 16` |
| `az.f140.l45` | Arizona Taxable Income (`Line 55`) | `(az.f140.l42 - az.f140.l43 - az.f140.l44).non_negative()` | dollars | `azdor.i140nr.2025` Line 55 |
| `az.f140.l46` | Tax (`2.5%`, `Line 56`) | `round_dollars(az.f140.l45 * 2.5%)` | dollars | `azdor.f140es.2026`; `A.R.S. § 43-1011` |
| `az.f140.l49` | Dependent Tax Credit (`Line 59`) | Compute raw credit (`$125` `<17`, `$25` `>=17`), for PY/NR multiply by `az.nr.l27` (`Table I Line 5`), then apply FAGI `$200k/$400k` phaseout (`Tables II–V`). | dollars | `azdor.i140py.2025` p. 25; `azdor.i140nr.2025` p. 20; `H.B. 4168 § 18` |
| `az.f140.l50` | Family Income Tax Credit (`140PY Line 60` / `$0` NR) | Full-Year & `140PY` qualify if income <= threshold; **`140NR` Nonresidents = `$0`** (form omits Line 60). | dollars | `azdor.f140py.2025` Line 60; `azdor.f140nr.2025` |
| `az.f309.l7` | AZ tax after all other credits (`309 Line 7`) | `(az.f140.l48 - az.f140.l49 - az.f140.l50 - az.f140.l56 - other_credits).non_negative()` (after all nonrefundable & refundable credits except Form 309) | dollars | `azdor.f309.2025` Line 7; `azdor.i309.2025` pp. 2, 6 |
| `az.f309.l9` | Entire income upon which AZ tax imposed (`309 Line 9`) | Full-Year (`140`): `(az.f140.l42 + exemptions).non_negative()` (`Line 42 + Lines 38..41`). PY (`140PY`) & NR (`140NR`): `(az.f140.l42 + prorated_exemptions).non_negative()` (`Form 140PY/140NR Line 52 + Line 51`; note `140NR` omits parent/grandparent exemption `Line 49`). | dollars | `azdor.i309.2025` p. 6 Line 9 |
| `az.f309.l10` | AZ share decimal (`Form 309 Line 10`) | `clamp_unit(round_4(l8 / l9))` | 4 dec (`0.0000`) | `azdor.f309.2025` Line 10 |
| `az.f309.l11` | AZ credit limit (`Form 309 Line 11`) | `round_dollars(l7 * l10)` | dollars | `azdor.f309.2025` Line 11 |
| `az.f309.l15` | Other state share decimal (`Form 309 Line 15`) | `clamp_unit(round_4(l13 / l14))` | 4 dec (`0.0000`) | `azdor.f309.2025` Line 15 |
| `az.f309.l16` | Other state attributable limit (`309 Line 16`) | `round_dollars(l12b * l15)` | dollars | `azdor.f309.2025` Line 16 |
| `az.f309.l17` | Allowable Form 309 Credit (`Form 301` / `140 Line 51` / `140PY Line 61` / `140NR Line 60`) | `min(l11, l16, l7)` when eligible (`0` if AZ resident claiming `CA/IN/OR/VA` or no-tax state; allowed for NR only if domiciled in `CA/IN/OR/VA`). Feeds into `az.f140.l51` (`+`), reducing `az.f140.l52` -> `az.summary.total_tax`. | dollars | `azdor.f309.2025` Line 17; `azdor.i309.2025` p. 2 |

## Conditions and edge cases

1. **`Form 140PY` vs `Form 140NR` Standard Deduction Asymmetry (`azdor.i140py.2025` p. 24 vs `azdor.i140nr.2025` pp. 19–20):**
   - **Part-Year (`140PY`):** Exemptions (`Lines 46–51`) and Dependent Tax Credit (`Line 59`) ARE prorated by `Line 27`, but **"The standard deduction is not prorated"** (`$16,100`/`$24,150`/`$32,200` in full!). Family Income Tax Credit (`Line 60`) IS available on `140PY`.
   - **Nonresident (`140NR`):** Standard deduction (`Line 53`), exemptions (`Lines 47–51`), and Dependent Tax Credit (`Line 59`) MUST ALL be prorated by `Line 27` (3 decimals, capped at `1.000`). Both Family Income Tax Credit and Increased Excise Tax Credit (`A.R.S. § 43-1072.01` requires residency) are `$0` for nonresidents.
2. **Form 309 Double-Ratio & Reverse-Credit Symmetry (`CA, IN, OR, VA` — `azdor.i309.2025` p. 2):**
   - Arizona computes **two** 4-decimal ratios capped at `1.0000`: `Line 10 = double_taxed / AZ_entire_income` (`Line 11 = AZ_tax * Line 10`) AND `Line 15 = double_taxed / other_state_entire_income` (`Line 16 = other_tax * Line 15`), taking `min(Line 11, Line 16, AZ_tax)`.
   - **Arizona Resident / Part-Year:** Blocked (`Error` & `$0`) if `other_state` is one of the reverse-credit states **`CA`, `IN`, `OR`, `VA`**, or a no-income-tax state (`AK, FL, NV, NH, SD, TN, TX, WA, WY`), or `"DC"` D-40 (unless `DC` D-30 UBFT).
   - **Arizona Nonresident (`140NR`):** Eligible for Form 309 reverse credit **ONLY** if domiciled in **`CA`, `IN`, `OR`, or `VA`** (`is_az_reverse_credit_state`); any other nonresident OSTC claim emits `Error` & `$0`.
   - City/county taxes (`az.ostc.is_local_tax = true`) always emit `Error` & `$0`.
3. **Form 309 Ordering After All Other Credits:**
   - Per `A.R.S. § 43-1071` & `i309` p. 2, `Form 309 Line 7` equals AZ tax **after** Dependent Tax Credit, Family Income Tax Credit, and refundable Increased Excise Tax Credit (here nonrefundable credits reduce `Line 58` to `Line 7`, and if refundable Excise Tax Credit also applies per `i309` p. 2 bullet 3 — though practically individuals paying out-of-state tax over `$12,500` FAGI aren't eligible for Excise Credit).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 `2.5%` rate and HB 4168 `$16,100` Single standard deduction):

| Scenario | Inputs | Expected |
|---|---|---|
| **AZ Nonresident (zero AZ source)** | Single, `az.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `az.nr.l26 = 0`, `az.nr.l27 = 0.000`, `az.f140.l42 = 0`, `az.f140.l46 = 0`, `az.summary.total_tax = 0` |
| **AZ Nonresident `140NR` (mixed TX + AZ W-2s, prorated std ded)** | Single, `az.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), AZ W-2 `$40,000` (`box15="AZ"`, `$900` withheld) | `az.nr.l25 = 100000`, `l26 = 40000`, `l27 = 0.400`, `az.f140.l43 = 6440` (`16100 * 0.400`), `az.f140.l45 = 33560`, `az.f140.l46 = 839`, `az.summary.total_tax = 839`, `az.summary.refund_or_owed = 61` |
| **AZ Part-Year `140PY` (UNPRORATED std ded)** | Single, `az.residency = "part_year_resident"`, TX W-2 `$60,000` (`box15="TX"`), AZ W-2 `$40,000` (`box15="AZ"`) | `az.nr.l27 = 0.400`, `az.f140.l42 = 40000`, `az.f140.l43 = 16100` (**unprorated**!), `az.f140.l45 = 23900`, `az.f140.l46 = 598`, `az.summary.total_tax = 598` |
| **AZ Resident Form 309 (`NY`)** | Single, `az.residency = "full_year_resident"`, AZ W-2 `$60,000` + NY W-2 `$40,000` (`FAGI = $100,000`), `az.other_state_credit_claimed = true`, `az.ostc.other_state = "NY"`, `az.ostc.qualifying_income = 40000`, `az.ostc.tax_paid = 2500` | `az.f140.l45 = 83900`, `az.f140.l46 = 2098`, `az.f309.l10 = 0.4000`, `az.f309.l11 = 839`, `az.f309.l15 = 1.0000`, `az.f309.l16 = 2500`, `az.f309.l17 = 839`, `az.summary.total_tax = 1259` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly in `research/cache/`: `azdor.f140py.2025.pdf`, `azdor.i140py.2025.pdf` (pp. 10, 23–26, 28–29), `azdor.f140nr.2025.pdf`, `azdor.i140nr.2025.pdf` (pp. 9, 19–21), `azdor.f309.2025.pdf`, `azdor.i309.2025.pdf` (pp. 1–7, 12), and `azleg.hb4168.2026.pdf` (pp. 29–33); cross-checked `crates/t4a-states-2026/{params/az.toml,src/az.rs}` node IDs.
  - **Corrections made:**
    1. Fixed `az.f309.l9` (`Form 309 Line 9`): per `azdor.i309.2025` p. 6, **both** `Form 140PY` and `Form 140NR` add `Line 52 + Line 51` (`prorated_exemptions`, NOT full exemptions on `140PY` and NOT unprorated `Lines 47..49` on `140NR`).
    2. Added `- az.f140.l56` (refundable Increased Excise Tax Credit) to `az.f309.l7` per `azdor.i309.2025` pp. 2, 6; fixed `az.f309.l17` -> `az.f140.l51` flow wording (feeds into `l51` / `140PY Line 61` / `140NR Line 60`, reducing `az.f140.l52`); added `az.ostc.non_wage_income` to Inputs; corrected `az.ostc.other_state_total_income` reverse-credit fallback to `az.nr.l25` (`FAGI`); and explicitly noted `az.nr.l27` proration of `az.f140.l44` on `140NR` (`azdor.f140nr.2025` p. 3 Lines 8C–9C).
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`): all outputs (`0`, `0.400`/`6440`/`33560`/`839`/`61`, `0.400`/`16100`/`23900`/`598`, `83900`/`2098`/`0.4000`/`839`/`1.0000`/`2500`/`839`/`1259`) exact match.

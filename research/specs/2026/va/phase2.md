# Virginia Tier 2: Schedule A, Form 763, Form 760PY & Schedule OSC — TY2026

| | |
|---|---|
| Form | `va.scha` (`Schedule A`), `va.f763` (`Form 763`), `va.f760py` (`Form 760PY`), `va.schosc` (`Schedule OSC`) |
| Sources | **2026 Primary:** `va-tax.f760es.2026`, `va-tax.leg-summary.2026`, `va-tax.deductions.2026`, `va-leg.vacode-58-1-320.2026`, `va-leg.vacode-58-1-322-02.2026`, `va-leg.vacode-58-1-322-03.2026`, `va-leg.vacode-58-1-339-8.2026`<br>**Baseline Structural Reference (pending 2026 Forms 760/760PY/763 release):** `va-tax.f760.2025`, `va-tax.i760.2025`, `va-tax.sch_a.2025`, `va-tax.i_sch_a.2025`, `va-tax.sch_osc.2025`, `va-tax.f760py.2025`, `va-tax.i760py.2025`, `va-tax.f763.2025`, `va-tax.i763.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/va/resident.md`](resident.md): **Virginia Schedule A** (10% medical floor, H.R. 1 Dec. 31, 2025 SALT cap conformity for general sales tax on Line 5a, uncapped RE/personal property taxes + state/foreign income tax removal on Line 18, VA Pease limitation guarded `Unsupported` ONLY above 2025 floor `$332,700` Single / `$399,200` MFJ-QSS / `$365,950` HoH / `$199,600` MFS), **Form 763 Nonresident** (3-decimal Allocation Percentage capped `[0, 1]`, `Line 17 = round_dollars(l15 * l16)`, progressive brackets, `DC / KY / MD / PA / WV` wage reciprocity), **Form 760PY Part-Year** (`Line 7` outside-VA income subtraction, `Line 12` Standard Deduction prorated by VA-period FAGI / total FAGI, `Line 13` Exemptions and `Line 4` Age Deduction prorated by `days_in_va / 365` unless 100% FAGI earned in VA), and **Schedule OSC** (`3-decimal` proportional credit on `760`/`760PY`, blocking `AZ/CA/OR/DC` & `KY/MD/PA/WV` wages; reverse credit on `Form 763` for `AZ/CA/DC/OR`). Existing boundaries (`va.low_income_credit`, `va.schedule_cr`, `va.educator_expenses`, ambiguous box 8 muni interest, MFS age-deduction missing spouse AFAGI, ambiguous joint STA, `va.unsupported.*`) remain guarded `Unsupported`. |

## Inputs

All Virginia return dollar amounts round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `va.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `va-tax.i760py.2025`; `va-tax.i763.2025` |
| `va.nr.domicile_state` | Text | Nonresident domicile USPS code (`DC / KY / MD / PA / WV` triggers wage reciprocity) | `va-tax.i763.2025` p. 22 |
| `va.nr.va_source_income` | Money | Override for VA-source total income (`Form 763 Allocation Table Line 14`); defaults to `sum_state_w2_wages("VA")` (`$0` if reciprocal domicile) | `va-tax.f763.2025`; `va-tax.i763.2025` pp. 20, 22 |
| `va.py.days_in_va` | Int | Days resided in Virginia during 2026 (`1..=365`; defaults `365` when omitted) | `va-tax.i760py.2025` pp. 19, 39 |
| `va.py.va_period_fagi` | Money | Override for FAGI attributable to period of VA residence (`Schedule of Income Part 1 Line 9 Col 2`); defaults to `sum_state_w2_wages("VA")` when non-VA W-2 present, else full FAGI | `va-tax.i760py.2025` pp. 13, 19 |
| `va.py.va_resident_itemized` | Money | Optional override for VA Schedule A itemized expenses paid while a VA resident (defaults to full Schedule A when omitted) | `va-tax.i_sch_a.2025` p. 1; `va-tax.i760py.2025` p. 13 |
| `va.other_state_credit_claimed` | Bool | Claiming Schedule OSC credit (`Line 24` on `760`/`763`/`760PY`) | `va-tax.sch_osc.2025` |
| `va.ostc.other_state` | Text | Other state USPS code | `va-tax.i760.2025` pp. 32–33 |
| `va.ostc.qualifying_income` | Money | Qualifying taxable income taxed by both VA and the other state (`Schedule OSC Line 3`) | `va-tax.sch_osc.2025` Line 3 |
| `va.ostc.other_state_taxable_income` | Money | Optional total qualifying taxable income on other state's return (used as denominator for Form 763 reverse credit; defaults to `va.ostc.qualifying_income`) | `va-tax.i760.2025` p. 33; `va-tax.sch_osc.2025` Line 3 |
| `va.ostc.tax_paid` | Money | Net income tax liability owed to the other state (`Schedule OSC Line 5`) | `va-tax.sch_osc.2025` Line 5 |
| `va.ostc.non_wage_income` | Bool | True if income in reciprocal state (`KY`/`MD`/`PA`/`WV`) is non-wage | `va-tax.i760.2025` p. 32 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `va.scha.l4` | VA Medical Deduction (10% floor) | `max(0, us.scha.l1 - round_dollars(max(0, FAGI) * 10%))` | dollars | `va-tax.i_sch_a.2025` p. 1; `va-tax.sch_a.2025` Line 4 |
| `va.scha.l17` | VA Itemized Subtotal | If `us.f1040.itemizes`: `us.scha.ws.pre_sec68_total - us.scha.l4 + va.scha.l4 - us.scha.l5e + va_5a + us.scha.l5b + us.scha.l5c`, where `va_5a = min(us.scha.l5a, us.scha.ws.salt.l9 / (2 if MFS else 1))` when `us.scha.sales_tax_election`, else `us.scha.l5a` (so `5b + 5c` are always uncapped while sales tax `5a` respects the OBBBA SALT cap). Emits `Unsupported` (`va.schedule_a.pease_above_2025_floor`) if `FAGI > 2025 Pease floor` | dollars | `va-tax.sch_a.2025` Lines 4–17; `va-tax.i_sch_a.2025` pp. 1–2; `va-tax.leg-summary.2026` p. 8 |
| `va.scha.l18` | VA Line 18 Tax Modification | `(if !us.scha.sales_tax_election { us.scha.l5a } else { 0 }) + us.scha.l6` | dollars | `va-tax.sch_a.2025` Line 18; `va-tax.i_sch_a.2025` p. 2 |
| `va.scha.l19` / `va.f760.l10` | Virginia Itemized Deductions | `max(0, va.scha.l17 - va.scha.l18)` (or `va.py.va_resident_itemized` for PY if set; `$0` if not itemizing) | dollars | `va-tax.sch_a.2025` Line 19 |
| `va.f760py.l4` | Prorated Age Deduction (PY) | `round_dollars(full_age_deduction * clamp_unit(round_places(days_in_va / 365, 3)))` (`$0` if VA EIC elected) | dollars | `va-tax.i760py.2025` pp. 33–34, 39 |
| `va.f760py.l7` | Income outside VA (PY) | `FAGI - va_period_fagi` | dollars | `va-tax.f760py.2025` Line 7 |
| `va.f760py.std_ded` | Prorated Standard Deduction (PY) | `round_dollars(dep_capped_std_ded * clamp_unit(round_places(va_period_fagi / FAGI, 3)))`, where `dep_capped_std_ded = min(earned_income, base_std_ded)` if dependent (`$0` if itemizing or `FAGI <= 0`) | dollars | `va-tax.i760py.2025` pp. 13–14 |
| `va.f760py.exemptions` | Prorated Exemptions (PY) | If `va_period_fagi >= FAGI` and `FAGI > 0`, full exemptions; else `round_dollars(full_exemptions * clamp_unit(round_places(days_in_va / 365, 3)))` | dollars | `va-tax.i760py.2025` p. 19 |
| `va.f763.l16` | Nonresident Allocation Percentage | `clamp_unit(round_places(va_source_income / FAGI, 3))` (`0.000` if `va_source <= 0` or `FAGI <= 0`) | 3 dec | `va-tax.f763.2025` Line 16; `va-tax.i763.2025` p. 14 |
| `va.f763.l17` | Nonresident Taxable Income | `round_dollars(resident_taxable_income * l16)` -> bracket tax `l18` (`$0` if all-source VAGI `< $11,950 / $23,900`) | dollars | `va-tax.i763.2025` pp. 13–14 |
| `va.schosc.l8` / `l9` / `l10` | Schedule OSC Credit (`va.f760.l24`) | **Resident/PY:** `ratio = clamp_unit(round_places(qual / va_taxable, 3))` (`0.001` min when `qual > 0` per `i760` p. 33; `1.000` Border State option for `KY/MD/NC/WV`), `credit = min(other_tax, round_dollars(va_tax * ratio), va_tax)` (blocks `AZ/CA/OR/DC` & `KY/MD/PA/WV` wages). **Nonresident (763):** only for `AZ/CA/DC/OR`: `ratio = clamp_unit(round_places(va_taxable / other_taxable, 3))`, `credit = min(va_tax, round_dollars(other_tax * ratio))` | 3 dec / dollars | `va-tax.sch_osc.2025`; `va-tax.i760.2025` pp. 32–33; `va-tax.i760py.2025` pp. 35–36; `va-tax.i763.2025` pp. 14, 34–35 |
| `va.summary.total_tax` | Virginia net tax after OSC/CR | `max(0, l18 - l24 - l25)` (`l24 = Schedule OSC`, `l25 = $0` Tier 2) | dollars | `StateSummaryConfig` |

## Conditions and edge cases

1. **VA Schedule A Pease Floor Guard (`va-tax.sch_a.2025` p. 2):** The 2025 Virginia Pease thresholds are `$332,700` (Single), `$399,200` (MFJ / QSS), `$365,950` (HoH), `$199,600` (MFS). Because Virginia indexes Pease thresholds annually, when `us.f1040.itemizes = true` and `FAGI > 2025_floor`, emit `Unsupported` (`va.schedule_a.pease_above_2025_floor`). Below/at the floor, federal `IRC § 68` (`$640,600` / `$768,700` / `$384,350`) is also `$0` (`us.scha.ws.pre_sec68_total == us.scha.l18`), so Schedule A computes cleanly without `Unsupported`.
2. **TY2026 H.R. 1 Fixed Conformity (`va-tax.leg-summary.2026` p. 8; `va-tax.i_sch_a.2025` pp. 1–2):** Virginia conforms to H.R. 1 individual FAGI/itemized provisions (including OBBBA `$40,400`/`$20,200` SALT cap for general sales tax on Line 5a, restored Line 8d MIP, 0.5% AGI charitable floor, and 90% gambling loss limit), while keeping Virginia's 10% medical floor (`va.scha.l4`), uncapped real/personal property taxes (`Lines 5b–5c`), Pease limitation above threshold, and Line 18 state/foreign income tax removal.
3. **Reciprocity & Reverse Credit (`va-tax.i760.2025` p. 32; `va-tax.i763.2025` pp. 14, 22, 34):**
   - **Nonresidents of `DC, KY, MD, PA, WV`:** W-2 wages earned in Virginia are exempt on `Form 763` (`l16 = 0.000` when only wages, refunding any VA Box 17 withholding; `DC`/`KY` require daily commuting with no VA abode).
   - **Residents / Part-Year claiming `DC` or reciprocal wages (`KY, MD, PA, WV`):** Schedule OSC credit disallowed (`Error`, `$0`).
   - **Residents / Part-Year claiming `AZ, CA, OR`:** Credit must be claimed on the other state's nonresident return (`Error`, `$0`). Conversely, **Nonresidents residing in `AZ, CA, DC, OR`** CAN claim the Schedule OSC **reverse credit** on Form 763 (`va-tax.i763.2025` pp. 14, 34; e.g., DC domiciliary resident with non-wage VA-source income).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Scenario | Inputs | Expected |
|---|---|---|
| **VA Schedule A Single** | Single resident, FAGI `$100,000`, `us.f1040.itemizes = true`, medical `$12,000`, state income tax `$5,000`, RE tax `$6,000`, mortgage interest `$12,000`, cash charity `$3,000` (`us.scha.l15 = 2500` after TY2026 0.5% AGI floor `$500`) | `va.scha.l4 = 2000`, `va.scha.l17 = 27500`, `va.scha.l18 = 5000`, `va.scha.l19 = 22500`, `va.f760.l15 = 76570`, `va.f760.l18 = 4145` |
| **VA 763 Nonresident (TX)** | Single, `va.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `va.f763.l16 = 0.000`, `va.f763.l17 = 0`, `va.f760.l18 = 0` |
| **VA 763 Nonresident (`$40k/$100k`)** | Single, `va.residency = "nonresident"`, TX W-2 `$60,000`, VA W-2 `$40,000` (`box15="VA"`) | `l15 = 90320`, `va.f763.l16 = 0.400`, `va.f763.l17 = 36128`, `va.f760.l18 = 1820` |
| **VA 760PY Part-Year (July 1, 184d)** | Single, `va.residency = "part_year_resident"`, `va.py.days_in_va = 184`, W-2 `$100,000`, `va.py.va_period_fagi = 45000` | `l9 = 45000`, `va.f760py.std_ded = 3938`, `va.f760py.exemptions = 469`, `l15 = 40593`, `l18 = 2077` |
| **VA Schedule OSC (Resident, `NC`)** | Single resident, W-2 `$100,000`, `va.other_state_credit_claimed = true`, `va.ostc.other_state = "NC"`, `va.ostc.qualifying_income = 30000`, `va.ostc.tax_paid = 1400` | `l15 = 90320`, `l18 = 4936`, `va.schosc.l8 = 0.332`, `va.schosc.l9 = 1639`, `va.f760.l24 = 1400`, `va.summary.total_tax = 3536` |
| **VA 763 Reverse OSC (`CA`)** | Single nonresident, `va.nr.domicile_state = "CA"`, TX/CA W-2 `$60,000`, VA W-2 `$40,000`, `va.other_state_credit_claimed = true`, `va.ostc.other_state = "CA"`, `va.ostc.qualifying_income = 36128`, `va.ostc.other_state_taxable_income = 90000`, `va.ostc.tax_paid = 4500` | `va.f763.l17 = 36128`, `l18 = 1820`, reverse ratio `0.401`, limit `1805`, `va.f760.l24 = 1805`, `va.summary.total_tax = 15` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly in `research/cache/`: `va-tax.sch_a.2025.pdf`, `va-tax.i_sch_a.2025.pdf`, `va-tax.sch_osc.2025.pdf`, `va-tax.i760.2025.pdf` (pp. 32–33), `va-tax.f760py.2025.pdf`, `va-tax.i760py.2025.pdf` (pp. 13–14, 19, 33–36, 39), `va-tax.f763.2025.pdf`, `va-tax.i763.2025.pdf` (pp. 6, 13–14, 18, 34–35), and `va-tax.leg-summary.2026.pdf` (pp. 8–10); cross-checked `crates/t4a-states-2026/{params/va.toml,src/va.rs}` and `crates/t4a-fed-2026/src/rules/scha.rs`.
  - **Corrections made:**
    1. Fixed `va.scha.l17` when `us.scha.sales_tax_election = true`: Virginia caps only Line 5a general sales tax at the VA/federal SALT cap (`us.scha.ws.salt.l9 / (2 if MFS else 1)`) while keeping `5b` (real estate) and `5c` (personal property) uncapped (`va-tax.i_sch_a.2025` pp. 1–2).
    2. Added `DC` to Form 763 reverse-credit states (`AZ/CA/DC/OR` per `va-tax.i763.2025` pp. 14, 34), added `va.f760py.l4` Age Deduction proration (`va-tax.i760py.2025` pp. 33–34), and clarified dependent-capped `std_ded` on `Form 760PY` (`i760py` pp. 13–14) and all-source VAGI filing threshold on `Form 763` (`i763` p. 13).
    3. Fixed Worked Example #1 (**VA Schedule A Single**) for TY2026 `P.L. 119-21 § 70425` 0.5% AGI charitable floor (`$3,000 - $500 = $2,500` on `us.scha.l15`): `va.scha.l17` `28000` -> `27500`, `va.scha.l19` `23000` -> `22500`, `va.f760.l15` `76070` -> `76570`, `va.f760.l18` `4117` -> `4145`.
  - Recomputed all 6 worked examples in Python `Decimal` (`ROUND_HALF_UP`): all outputs (`4145`, `0`, `0.400`/`36128`/`1820`, `3938`/`469`/`40593`/`2077`, `0.332`/`1639`/`1400`/`3536`, `0.401`/`1805`/`1805`/`15`) exact match.

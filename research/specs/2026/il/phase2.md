# Illinois Tier 2: Schedule NR (Part-Year / Nonresident) & Schedule CR (Other-State Credit) — TY2026

| | |
|---|---|
| Form | `il.schnr` (`Schedule NR`), `il.schcr` (`Schedule CR`) on `Form IL-1040` |
| Sources | **2026 Primary:** `il-dor.il1040es.2026`, `il-dor.il700t.2026`, `il-dor.qa-exemption.2026`<br>**Baseline Structural Reference (pending 2026 Schedule NR / CR release):** `ildor.il1040.2025`, `ildor.il1040i.2025`, `ildor.schnr.2025`, `ildor.schnri.2025`, `ildor.schcr.2025`, `ildor.schcri.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/il/resident.md`](resident.md): **Schedule NR** (`Part-Year Resident` & `Nonresident` base income allocation, 3-decimal apportionment ratio, prorated Line 10 exemption allowance, 4.95% tax on `Line 52` -> `IL-1040 Line 12`, and `IA / KY / MI / WI` wage reciprocity) and **Schedule CR** (Full-Year & Part-Year Resident credit for income tax paid to other states on `Line 55` -> `IL-1040 Line 15`, 3-decimal ratio, reciprocity block on `IA / KY / MI / WI` wages). Existing boundaries (`Schedule ICR`, `Schedule IL-E/EITC`, `use_tax = "table"`, `IL-2210`, `Form 4255`, `Schedule 1299-C`, household tax, `il.unsupported.*`) remain guarded `Unsupported`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `il.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ildor.il1040i.2025` p. 3; `ildor.schnr.2025` |
| `il.nr.domicile_state` | Text | Nonresident domicile USPS code (triggers `IA`/`KY`/`MI`/`WI` wage reciprocity when set) | `ildor.schnr.2025` Line 3; `ildor.schnri.2025` p. 7 |
| `il.schnr.il_wages` | Money | Override for IL-portion W-2 wages (`Schedule NR Line 5 Col B`); defaults to `sum_state_w2_wages("IL")` for NR (zeroed if reciprocal domicile) or `sum_state_w2_wages("IL")` for PY (fallback `l1` when no state W-2 split is present) | `ildor.schnri.2025` p. 7 |
| `il.schnr.il_other_income` | Money | Net IL-portion non-wage income & Schedule 1 adjustments (`Lines 6–36 Col B`) | `ildor.schnr.2025` pp. 1–2 |
| `il.schnr.il_additions` | Money | IL-portion federally tax-exempt interest and Schedule M additions (`Lines 39–40 Col B`) | `ildor.schnr.2025` p. 2 |
| `il.schnr.il_subtractions` | Money | IL-portion Social Security/retirement, IL refund recovery, and Schedule M subtractions (`Lines 42–44 Col B`; defaults to `$0` when omitted) | `ildor.schnr.2025` p. 2 |
| `il.other_state_credit_claimed` | Bool | Claiming Schedule CR credit (`IL-1040 Line 15`) | `ildor.il1040i.2025` p. 9 |
| `il.ostc.other_state` | Text | Other state USPS code (`IA`/`KY`/`MI`/`WI` wage reciprocity check) | `ildor.schcr.2025` Step 6 Line 50 |
| `il.ostc.qualifying_income` | Money | Non-Illinois portion of base income taxed by the other state while an IL resident (`Schedule CR Line 42 Col B`) | `ildor.schcr.2025` Line 42 Col B; `ildor.schcri.2025` pp. 3–5 |
| `il.ostc.tax_paid` | Money | Net income tax paid to the other state(s) on IL-resident base income (`Schedule CR Line 51`) | `ildor.schcr.2025` Line 51; `ildor.schcri.2025` p. 5 |
| `il.ostc.non_wage_income` | Bool | True if Schedule CR income from `IA`/`KY`/`MI`/`WI` is non-wage (e.g., business/rental), exempting it from the wage-reciprocity block | `ildor.il1040i.2025` p. 3 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `il.schnr.l38` | IL portion of FAGI | Nonresident: `wages_il + il_other_income` (`wages_il = $0` if `il.nr.domicile_state` is `IA`/`KY`/`MI`/`WI` and `il.schnr.il_wages` absent); Part-Year: `il.schnr.il_wages` (or `sum_state_w2_wages("IL")`, fallback `l1` when no non-IL split given) `+ il_other_income` | dollars | `ildor.schnr.2025` Lines 5–38; `ildor.schnri.2025` p. 7 |
| `il.schnr.l46` | Illinois base income | `max(0, l38 + il_additions - il_subtractions)` | dollars | `ildor.schnr.2025` Line 46 |
| `il.schnr.l47` | Total base income | Copy `il.il1040.l9` | dollars | `ildor.schnr.2025` Line 47 |
| `il.schnr.l48` | Schedule NR apportionment ratio | `clamp_unit(round_places(l46 / l47, 3))` (`0.000` if `l46 == 0` or `l47 <= 0`) | 3 dec | `ildor.schnr.2025` Line 48 |
| `il.schnr.l50` | Prorated Illinois exemption | `round_dollars(il.il1040.l10 * l48)` (`$0` if `l46 == 0`) | dollars | `ildor.schnr.2025` Lines 49–50 |
| `il.schnr.l51` | Illinois net income (PY/NR) | `max(0, l46 - l50)` -> feeds `il.il1040.l11` when PY/NR | dollars | `ildor.schnr.2025` Line 51 |
| `il.schnr.l52` | Illinois tax (PY/NR) | `round_dollars(l51 * 4.95%)` -> feeds `il.il1040.l12` when PY/NR | dollars | `ildor.schnr.2025` Line 52; `il-dor.il1040es.2026` |
| `il.schcr.l42a` | CR Illinois base income base | Full-year: `il.il1040.l9`; Part-year: `il.schnr.l46`; Nonresident: `$0` (ineligible) | dollars | `ildor.schcr.2025` Line 42 Col A; `ildor.il1040i.2025` p. 9 |
| `il.schcr.l42b` | CR non-Illinois taxed income | `min(l42a, max(0, il.ostc.qualifying_income))` (`$0` if reciprocal wage state blocked) | dollars | `ildor.schcr.2025` Line 42 Col B |
| `il.schcr.l43` | Schedule CR decimal | `clamp_unit(round_places(l42b / l42a, 3))` (`0.000` if `l42a <= 0`) | 3 dec | `ildor.schcr.2025` Line 43 |
| `il.schcr.l52` | Schedule CR IL tax limit base | Full-year: `il.il1040.l12`; Part-year: `round_dollars((l42a - round_dollars(l10 * clamp_unit(round_places(l42a / l9, 3)))).non_negative() * 4.95%)` (`0.000` ratio if `l9 <= 0`; equals `il.schnr.l52` when `l42a == il.schnr.l46`) | dollars | `ildor.schcr.2025` Step 5 & Line 52 |
| `il.schcr.l54` | Schedule CR proportional IL tax limit | `round_dollars(l52 * l43)` | dollars | `ildor.schcr.2025` Line 54 |
| `il.schcr.l55` / `il.il1040.l15` | Credit for tax paid to other states | Schedule CR Line 55 = `min(il.ostc.tax_paid, l54)`, capped at `il.il1040.l14` (`min(il.ostc.tax_paid, l54, il.il1040.l14)`) via `IL-1040 Line 18` (`$0` for nonresidents or reciprocal wages) | dollars | `ildor.schcr.2025` Line 55; `ildor.il1040.2025` Lines 15, 18 |

## Conditions and edge cases

1. **Interstate Wage Reciprocity (`IA, KY, MI, WI` — `ildor.il1040i.2025` p. 3; `ildor.schnri.2025` p. 7):**
   - **Nonresident working in IL:** Compensation received while a resident of `IA`, `KY`, `MI`, or `WI` is exempt from Illinois tax on Schedule NR Line 5 Col B unless explicitly overridden via `il.schnr.il_wages` (and lottery/gambling/business income remains taxable).
   - **Resident / Part-Year working in `IA, KY, MI, WI`:** Schedule CR does NOT allow a credit on `IL-1040 Line 15` for state income taxes withheld/paid on employee compensation to `IA`, `KY`, `MI`, or `WI` (though city/county local taxes in those states may qualify per `ildor.schcri.2025` p. 1). When `il.other_state_credit_claimed = true` and `il.ostc.other_state` is in `{"IA", "KY", "MI", "WI"}` with `!il.ostc.non_wage_income`, emit an `Error` diagnostic and return `$0` on `il.schcr.l55`.
2. **Part-Year Resident Baseline Fallback:** If `il.residency == "part_year_resident"` and `il.schnr.il_wages` is absent, wages default to `sum_state_w2_wages("IL")` (so out-of-state W-2s do not get taxed as IL-source wages when toggling residency in conformance checks). If `il.schnr.il_subtractions` is absent for part-year residents, default to `$0`.
3. **Nonresident Ineligibility for Schedule CR (`ildor.il1040i.2025` p. 9):** Schedule CR applies only to Illinois residents and part-year residents (for income taxed while an IL resident). If a nonresident claims `il.other_state_credit_claimed`, emit an `Error` diagnostic and compute `$0`.
4. **Exemption AGI Cliff Continuity:** `IL-1040 Line 10` enforces the `$250,000` / `$500,000` AGI statutory cliff before Schedule NR prorates `Line 10 * Line 48`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Scenario | Inputs | Expected |
|---|---|---|
| **IL Nonresident (zero IL source)** | Single, `il.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `il.schnr.l46 = 0`, `il.schnr.l51 = 0`, `il.il1040.l12 = 0` |
| **IL Nonresident (mixed TX + IL)** | Single, `il.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), IL W-2 `$40,000` (`box15="IL"`) | `l9 = 100000`, `l10 = 2925`, `il.schnr.l46 = 40000`, `il.schnr.l48 = 0.400`, `il.schnr.l50 = 1170`, `il.schnr.l51 = 38830`, `il.il1040.l12 = 1922` |
| **IL Resident Schedule CR (NY)** | Single, `il.residency = "full_year_resident"`, W-2 `$100,000`, `il.other_state_credit_claimed = true`, `il.ostc.other_state = "NY"`, `il.ostc.qualifying_income = 40000`, `il.ostc.tax_paid = 2500` | `il.il1040.l11 = 97075`, `l12 = 4805`, `il.schcr.l43 = 0.400`, `il.schcr.l54 = 1922`, `il.il1040.l15 = 1922`, `il.summary.total_tax = 2883` |
| **IL Part-Year + Schedule CR (MO)** | Single, `il.residency = "part_year_resident"`, W-2 `$100,000`, `il.schnr.il_wages = 70000`, `il.other_state_credit_claimed = true`, `il.ostc.other_state = "MO"`, `il.ostc.qualifying_income = 20000`, `il.ostc.tax_paid = 1500` | `il.schnr.l48 = 0.700`, `il.schnr.l50 = 2048`, `il.schnr.l51 = 67952`, `il.schnr.l52 = 3364`, `il.schcr.l43 = 0.286`, `il.schcr.l54 = 962`, `il.il1040.l15 = 962`, `il.summary.total_tax = 2402` |
| **IL Reciprocity Credit Block (`WI`)** | Single resident, `il.other_state_credit_claimed = true`, `il.ostc.other_state = "WI"`, `il.ostc.qualifying_income = 40000`, `il.ostc.tax_paid = 1800` | Emits `Error` diagnostic for WI wage reciprocity; `il.il1040.l15 = 0` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/ildor.schnr.2025.pdf` (Lines 3, 5–52), `research/cache/ildor.schnri.2025.pdf` (pp. 1–9), `research/cache/ildor.schcr.2025.pdf` (Lines 1–55), `research/cache/ildor.schcri.2025.pdf` (pp. 1–5), and `research/cache/ildor.il1040i.2025.pdf` (pp. 3–4, 8–9).
  - Cross-checked against `crates/t4a-states-2026/params/il.toml` (`4.95%` rate, `$2,925` personal/dependent allowance, `$250,000` / `$500,000` AGI cliff) and `crates/t4a-states-2026/src/il.rs` (`il.il1040.l1..l18`, `over_exemption_agi_limit`).
  - Confirmed 3-decimal capped (`clamp_unit`, `1.000` max) ratios on `Schedule NR Line 48` and `Schedule CR Lines 43, 45`, `IA / KY / MI / WI` wage reciprocity, nonresident Schedule CR ineligibility, and `ROUND_HALF_UP` whole-dollar rounding (`il1040i` p. 4). Aligned `il.schnr.il_wages` / `il.schnr.il_subtractions` default descriptions with Condition 2 and clarified zero-denominator guards and `IL-1040 Line 18` cap interaction.
  - Recomputed all numeric worked examples with Python `Decimal` (`ROUND_HALF_UP`):
    - **IL Nonresident (zero IL source):** `l46 = 0`, `l51 = 0`, `l12 = 0`.
    - **IL Nonresident (mixed TX + IL):** `l9 = 100000`, `l10 = 2925`, `l46 = 40000`, `l48 = 0.400`, `l50 = 1170`, `l51 = 38830`, `l12 = 1922` (`38830 * 0.0495 = 1922.085`).
    - **IL Resident Schedule CR (NY):** `l11 = 97075`, `l12 = 4805` (`4805.2125`), `cr43 = 0.400`, `cr54 = 1922`, `l15 = 1922`, `total_tax = 2883`.
    - **IL Part-Year + Schedule CR (MO):** `l48 = 0.700`, `l50 = 2048` (`2925 * 0.700 = 2047.5`), `l51 = 67952`, `l52 = 3364` (`67952 * 0.0495 = 3363.624`), `cr43 = 0.286` (`20000 / 70000 = 0.285714...`), `cr54 = 962` (`3364 * 0.286 = 962.104`), `l15 = 962`, `total_tax = 2402`.

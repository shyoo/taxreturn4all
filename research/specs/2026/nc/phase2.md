# North Carolina Tier 2: Schedule PN (Part-Year / Nonresident) & Form D-400TC (Out-of-State Tax Credit) — TY2026

| | |
|---|---|
| Form | `nc.d400schpn` (`Form D-400 Schedule PN`), `nc.d400tc` (`Form D-400TC`) on `Form D-400` |
| Sources | **2026 Primary:** `nc-dor.nc30.2026`, `nc-dor.std-itemized.2026`, `nc-leg.gs105-153-7.2026`, `nc-leg.gs105-153-5.2026`<br>**Baseline Structural Reference (pending 2026 D-400 / Schedule PN / D-401 release):** `nc-dor.d401.2025`, `nc-dor.d400.2025`, `nc-dor.d400-schs.2025`, `nc-dor.d400-schpn.2025`, `nc-dor.d400tc.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/nc/resident.md`](resident.md): **Form D-400 Schedule PN** (`Part-Year Resident` & `Nonresident` income allocation, 4-decimal **uncapped** taxable percentage on `nc.d400.l13`, prorated NC taxable income on `nc.d400.l14`, flat `3.99%` TY2026 tax on `nc.d400.l15`) and **Form D-400TC Part 1** (Full-Year & Part-Year Resident Out-of-State Tax Credit on `nc.d400tc.l7a` -> `nc.d400.l16` using 4-decimal ratio). **NC Schedule A itemized deductions (`nc.itemized_deductions`) remain explicitly `Unsupported`** per `nc-leg.gs105-153-5.2026` static `2023-01-01` IRC conformity pending `D-401 (2026)`, along with Bailey/Uniformed Services retirement, bonus depreciation, `IRC § 179`, NOL, taxed PTE, and `nc.unsupported.*`. |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `nc.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `nc-dor.d400-schpn.2025` Part A |
| `nc.pn.nc_wages` | Money | Override for NC-sourced / NC-resident-period wages (`Schedule PN Line 1 Col B`). Defaults to `sum_state_w2_wages("NC")` for PY/NR so multi-state W-2 splits work automatically without override. | `nc-dor.d400-schpn.2025` Line 1; `nc-dor.d401.2025` p. 21 |
| `nc.pn.nc_other_income` | Money | Other NC-sourced or NC-resident-period gross income (`Schedule PN Lines 2–15 Col B`; defaults to `$0` when omitted, so NR intangibles default `$0`) | `nc-dor.d400-schpn.2025` Lines 2–15 |
| `nc.pn.nc_additions` | Money | NC portion of Schedule S additions (`Schedule PN Lines 17a–17e Col B`; defaults to `$0` when omitted) | `nc-dor.d400-schpn.2025` Lines 17–18 |
| `nc.pn.nc_deductions` | Money | NC portion of Schedule S deductions (`Schedule PN Lines 19a–19h Col B`; defaults to `$0` when omitted) | `nc-dor.d400-schpn.2025` Lines 19–20 |
| `nc.other_state_credit_claimed` | Bool | Claiming Form D-400TC Part 1 credit (`D-400 Line 16`) | `nc-dor.d400tc.2025`; `nc-dor.d401.2025` p. 22 |
| `nc.ostc.other_state` | Text | Other state or country USPS code/name (note: NC has NO wage-reciprocity agreements with any state) | `nc-dor.d401.2025` p. 22 |
| `nc.ostc.qualifying_income` | Money | Portion of NC resident modified income taxed by the other state or country (`D-400TC Line 2`) | `nc-dor.d401.2025` pp. 22–23 |
| `nc.ostc.tax_paid` | Money | Net income tax paid to the other state or country on that income (`D-400TC Line 6`) | `nc-dor.d401.2025` p. 23 |
| `nc.ostc.resident_modified_income` | Money | Optional Part-Year override for `D-400TC Line 1` (total income from all sources *while a resident of NC*, modified by NC adjustments); defaults to `nc.schpn.l22` for part-year residents and `nc.d400.l8 - nc.d400.l9` for full-year residents | `nc-dor.d401.2025` p. 22 Line 1 |
| `nc.ostc.is_local_tax` | Bool | True if tax was paid to a city, county, or political subdivision rather than a state/country (`D-401` p. 22 disallows local taxes -> emits `Error` & `$0`) | `nc-dor.d401.2025` p. 22 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `nc.schpn.l16_a` | Schedule PN Total Income Col A | `nc.d400.l6` (Total FAGI before Schedule S adjustments) | dollars | `nc-dor.d400-schpn.2025` Line 16 |
| `nc.schpn.l16_b` | Schedule PN Total Income Col B (NC) | `nc_wages + nc.pn.nc_other_income` (`$0` if full-year resident) | dollars | `nc-dor.d400-schpn.2025` Line 16 |
| `nc.schpn.l18_a` / `l18_b` | Schedule PN Total Additions Col A / B | Col A = `nc.d400.l7`; Col B = `nc.pn.nc_additions` (for PY/NR, `$0` default unless explicitly supplied) | dollars | `nc-dor.d400-schpn.2025` Line 18 |
| `nc.schpn.l20_a` / `l20_b` | Schedule PN Total Deductions Col A / B | Col A = `nc.d400.l9`; Col B = `nc.pn.nc_deductions` (`$0` default unless explicitly supplied) | dollars | `nc-dor.d400-schpn.2025` Line 20 |
| `nc.schpn.l21_a` / `nc.schpn.l23` | Total Income Modified by NC Adj. (Col A) | `l16_a + l18_a - l20_a` (`= nc.d400.l8 - nc.d400.l9`) | dollars | `nc-dor.d400-schpn.2025` Lines 21, 23 |
| `nc.schpn.l21_b` / `nc.schpn.l22` | NC Income Modified by NC Adj. (Col B) | `l16_b + l18_b - l20_b` (`$0` for full-year residents) | dollars | `nc-dor.d400-schpn.2025` Lines 21, 22 |
| `nc.schpn.l24` / `nc.d400.l13` | Taxable percentage | Full-Year: `1.0000`; PY/NR: `round_places(l22 / l23, 4)` **uncapped above `1.0000`** (`0.0000` if `l22 <= 0` or `l23 <= 0`) | 4 dec (uncapped) | `nc-dor.d400-schpn.2025` Line 24; `nc-dor.d401.2025` p. 21 |
| `nc.d400.l14` | North Carolina taxable income | Full-Year: `nc.d400.l12b`; PY/NR: `round_dollars(nc.d400.l12b * nc.d400.l13)` | dollars | `nc-dor.d401.2025` p. 14 |
| `nc.d400.l15` | North Carolina income tax | `round_dollars(max(0, nc.d400.l14) * 3.99%)` | dollars | `nc-leg.gs105-153-7.2026` |
| `nc.d400tc.l1` | NC resident modified income | Full-Year: `nc.d400.l8 - nc.d400.l9`; Part-Year: `nc.ostc.resident_modified_income` (fallback `nc.schpn.l22`); Nonresident: `$0` | dollars | `nc-dor.d401.2025` pp. 22–23 |
| `nc.d400tc.l2` | Portion of Line 1 taxed by other state | `min(l1, max(0, nc.ostc.qualifying_income))` (`$0` if ineligible) | dollars | `nc-dor.d401.2025` pp. 22–23 |
| `nc.d400tc.l3` | Out-of-state credit ratio | `clamp_unit(round_places(l2 / l1, 4))` (`0.0000` if `l1 <= 0` or `l2 <= 0`) | 4 dec (capped) | `nc-dor.d401.2025` p. 22–23 Line 3 |
| `nc.d400tc.l4` | Total NC income tax | Copy `nc.d400.l15` | dollars | `nc-dor.d401.2025` p. 22–23 Line 4 |
| `nc.d400tc.l5` | Tax limit (`Line 4 * Line 3`) | `round_dollars(l4 * l3)` | dollars | `nc-dor.d401.2025` p. 23 Line 5 |
| `nc.d400tc.l6` | Net tax paid to other state/country | `max(0, nc.ostc.tax_paid)` (`$0` if ineligible) | dollars | `nc-dor.d401.2025` p. 23 Line 6 |
| `nc.d400tc.l7a` / `nc.d400.l16` | Credit for income tax paid to other state | `min(l5, l6, nc.d400.l15)` -> reduces `nc.d400.l17` -> `nc.d400.l19` -> `nc.summary.total_tax` (`$0` for nonresidents or local/subdivision tax) | dollars | `nc-dor.d401.2025` p. 23 Line 7; `nc-dor.d400.2025` |

## Conditions and edge cases

1. **Schedule PN Line 24 Uncapped Above 100% (`nc-dor.d401.2025` p. 21):**
   - *"The resulting percentage may be greater than 100%. Enter the result as a decimal amount; round to four decimal places on Form D-400, Line 13."* Use `compute_apportionment_ratio` with `decimal_places = 4, cap_at_one = false`. If `l22 <= 0` or `l23 <= 0`, return `0.0000` so taxable income stays `$0`.
2. **No Wage Reciprocity Agreements:** North Carolina has **no** reciprocal income tax agreements with any state; a Virginia or South Carolina resident with North Carolina W-2 wages is taxed via Schedule PN on their NC-sourced ratio (`RECIPROCITY_RULES` intentionally omits `"nc"`).
3. **Form D-400TC Nonresident & Local-Tax Exclusions (`nc-dor.d401.2025` p. 22):**
   - *"Nonresidents are not entitled to this tax credit."* Claiming `nc.other_state_credit_claimed = true` when `nc.residency == "nonresident"` emits an `Error` diagnostic and computes `$0`.
   - *"No credit is allowed for income taxes paid to a city, county, or other political subdivision of a state or country or to the federal government."* Setting `nc.ostc.is_local_tax = true` emits an `Error` diagnostic and computes `$0`.
4. **Itemized Deductions Remain Unsupported (`nc.itemized_deductions`):**
   - Per `nc-leg.gs105-153-5.2026` (`N.C.G.S. § 105-153.5(a)(2)`, pre-OBBBA `2023-01-01` static conformity) and pending `D-401 (2026)` guidance on post-2025 federal IRC § 164 SALT cap expiration/interaction, `nc.itemized.*` continues to emit `Unsupported` (`nc.itemized_deductions`).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP` at 4 decimals for ratios and `3.99%` flat tax):

| Scenario | Inputs | Expected |
|---|---|---|
| **NC Nonresident (zero NC source)** | Single, `nc.residency = "nonresident"`, TX W-2 `$80,000` (`box15="TX"`) | `nc.schpn.l22 = 0`, `nc.d400.l13 = 0.0000`, `nc.d400.l14 = 0`, `nc.d400.l15 = 0` |
| **NC Nonresident (mixed TX + NC)** | Single, `nc.residency = "nonresident"`, TX W-2 `$60,000` (`box15="TX"`), NC W-2 `$40,000` (`box15="NC"`) | `l12b = 87250` (`100000 - 12750`), `nc.schpn.l22 = 40000`, `l23 = 100000`, `nc.d400.l13 = 0.4000`, `nc.d400.l14 = 34900`, `nc.d400.l15 = 1393` (`34900 * 0.0399 = 1392.51`) |
| **NC Part-Year Resident (60% split)** | Single, `nc.residency = "part_year_resident"`, total FAGI `$75,000`, `nc.pn.nc_wages = 45000` | `l12b = 62250` (`75000 - 12750`), `nc.d400.l13 = 0.6000`, `nc.d400.l14 = 37350`, `nc.d400.l15 = 1490` (`37350 * 0.0399 = 1490.265`) |
| **NC Nonresident (>100% uncapped ratio)** | Single, `nc.residency = "nonresident"`, FAGI `$40,000` (`$50,000` NC W-2 + `-$10,000` non-NC loss), `nc.pn.nc_wages = 50000` | `l12b = 27250` (`40000 - 12750`), `nc.schpn.l22 = 50000`, `l23 = 40000`, `nc.d400.l13 = 1.2500`, `nc.d400.l14 = 34063` (`27250 * 1.2500 = 34062.5`), `nc.d400.l15 = 1359` (`34063 * 0.0399 = 1359.1137`) |
| **NC Resident Form D-400TC (VA)** | Single, `nc.residency = "full_year_resident"`, NC W-2 `$70,000` + VA W-2 `$30,000` (`FAGI = $100,000`), `nc.other_state_credit_claimed = true`, `nc.ostc.other_state = "VA"`, `nc.ostc.qualifying_income = 30000`, `nc.ostc.tax_paid = 1500` | `nc.d400.l14 = 87250`, `nc.d400.l15 = 3481` (`87250 * 0.0399 = 3481.275`), `nc.d400tc.l3 = 0.3000`, `nc.d400tc.l5 = 1044` (`3481 * 0.3000 = 1044.3`), `nc.d400.l16 = 1044`, `nc.summary.total_tax = 2437` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/nc-dor.d400-schpn.2025.pdf` (Lines 1–24), `research/cache/nc-dor.d400tc.2025.pdf` (Part 1 Lines 1–7b, Part 3 Lines 16–20), `research/cache/nc-dor.d400.2025.pdf` (Lines 6–19), and `research/cache/nc-dor.d401.2025.pdf` (pp. 14, 21–24). Cross-checked `crates/t4a-states-2026/{params/nc.toml,src/nc.rs}` (`3.99%` TY2026 flat rate, `$12,750/$19,125/$25,500` standard deduction, `nc.d400.l12b` flooring, `nc.itemized_deductions` boundary) and `crates/t4a-states-common/src/{apportionment.rs,ostc.rs}`.
  - Confirmed 4-decimal `ROUND_HALF_UP` uncapped `> 100%` taxable percentage on `Schedule PN Line 24` / `D-400 Line 13` (`D-401` pp. 14, 21), 4-decimal capped `D-400TC Line 3`, zero/negative guards (`0.0000` when `l22 <= 0` or `l23 <= 0`), absence of NC wage-reciprocity agreements, and nonresident / local-tax exclusions on `D-400TC` (`D-401` p. 22).
  - **Corrections made:**
    1. Removed draft question in `nc.pn.nc_wages` and aligned `nc.pn.nc_additions` default (`$0` when omitted) between the `Inputs` and `Lines` tables.
    2. Renamed Example 3 to `(60% split)` and added an explicit `NC Nonresident (>100% uncapped ratio)` worked example (`1.2500`, `l14 = 34063`, `l15 = 1359`).
  - Recomputed all 5 worked examples in Python `Decimal` (`ROUND_HALF_UP`): exact match (`0`, `1393`, `1490`, `1359`, `1044`/`2437`).

# Georgia Tier 2: Itemized Deductions, Line 19 Credit, Schedule 3 (PY/NR) & Line 18 OSTC — TY2026

| | |
|---|---|
| Form | `ga.f500` (`Lines 12a–12c, 18, 19`) and `ga.f500.sch3` (`Schedule 3 — Part-Year and Nonresidents`) |
| Sources | **2026 Primary:** `ga-leg.hb463.2026`, `ga-dor.emp-guide.2026`, `ga-dor.f500es.2026`, `ga-dor.tax-updates.2026`<br>**Baseline Structural Reference (pending 2026 Form 500 / IT-511 release):** `gador.it511.2025`, `gador.f500.2025`, `gador.f500_fillable.2025` |
| Author | Antigravity, 2026-11-28 |
| Verifier | verified (independent review, 2026-11-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/ga/resident.md`](resident.md): **Georgia Itemized Deductions** (`Form 500 Lines 12a–12c`: federal `us.scha.l18` minus proportional disallowed non-GA income tax `other_state_tax * (us.scha.l5e / us.scha.l5d)` + non-GA investment interest), **Line 19 Georgia Eligible Itemizer Tax Credit** (up to `$300` per taxpayer for full-year or `>= 183`-day / Dec. 31 part-year itemizers, capped at Line 16 tax), **Form 500 Schedule 3** (Part-Year & Nonresident Col A/B/C AGI, 4-decimal `Line 9` ratio with GA zero/negative rules, prorated `$15k/$30k` standard or GA itemized + `$5,000` dependent exemptions -> `Line 14 -> Line 15a -> Line 16` at 4.99%), and **Form 500 Line 18 Other State(s) Tax Credit** (Full-Year 11-line & Part-Year 9-line worksheets from `gador.it511.2025` p. 34). Existing boundaries (`ga.overtime_exclusion`, `ga.cash_tips_exclusion`, `ga.low_income_credit` AGI < `$20k`, `Schedule 4` NOL, `IND-CR` / `Schedule 2`, `ga.unsupported.*`) remain guarded `Unsupported`. |

## Inputs

All Georgia return amounts round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ga.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `gador.it511.2025` p. 15; `gador.f500.2025` Line 4 |
| `ga.f500.l12b.other_state_tax` | Money | State/local income taxes **other than Georgia** included on federal Schedule A Line 5a (used in proportional SALT-cap disallowance; `$0` if `us.scha.sales_tax_election = true`) | `gador.it511.2025` p. 17 |
| `ga.f500.l12b.non_ga_inv_interest` | Money | Investment interest expense for production of income exempt from Georgia tax | `gador.it511.2025` p. 17 |
| `ga.f500.l19.lived_183_or_dec31` | Bool | For part-year itemizers: true if taxpayer lived in GA `>= 183` days or on Dec. 31 (allows Line 19 credit; full-year itemizers always eligible; nonresidents ineligible) | `gador.it511.2025` p. 18 |
| `ga.sch3.ga_agi` | Money | Override for GA-portion AGI (`Schedule 3 Line 8 Col C`); when omitted: Nonresident defaults to `sum_state_w2_wages("GA")`, Part-Year defaults to `sum_state_w2_wages("GA")` if non-GA W-2 present else full `ga.f500.l10` | `gador.it511.2025` pp. 26–28 |
| `ga.other_state_credit_claimed` | Bool | Claiming Other State(s) Tax Credit (`Form 500 Line 18`) | `gador.it511.2025` pp. 18, 34 |
| `ga.ostc.other_state` | Text | Other U.S. state / DC / local taxing jurisdiction USPS code (foreign/U.S. possession taxes ineligible) | `gador.it511.2025` p. 34 |
| `ga.ostc.qualifying_income` | Money | Other state(s) adjusted gross income taxed by both GA and the other state (`OSTC Worksheet Line 1`) | `gador.it511.2025` p. 34 |
| `ga.ostc.tax_paid` | Money | Net income tax shown on return(s) filed with other state(s) (`OSTC Worksheet Line 10 FYR / Line 8 PY`) | `gador.it511.2025` p. 34 |

## Lines

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ga.f500.l12a` | Federal Itemized Deductions | `us.scha.l18` when federally itemizing (or `Mfs` spouse itemizing), else `$0` | dollars | `ga-leg.hb463.2026` § 2-3; `gador.it511.2025` p. 17 |
| `ga.f500.l12b` | GA Itemized Adjustments | `disallowed_salt_income_tax(ga.f500.l12b.other_state_tax, us.scha.l5d, us.scha.l5e, ProportionalToCappedSalt, true) + non_ga_inv_interest` | dollars | `gador.it511.2025` p. 17 |
| `ga.f500.l12c` | Georgia Itemized Deductions | `max(0, l12a - l12b)` | dollars | `gador.it511.2025` p. 17 |
| `ga.sch3.l8a` / `l8c` | Schedule 3 Total & GA AGI | `l8a = ga.f500.l10` (Total GA-adjusted AGI); `l8c = ga_agi` (`Line 8 Col C`) | dollars | `gador.it511.2025` p. 26 |
| `ga.sch3.l9` | Schedule 3 Income Ratio | If `l8a <= 0`: `1.0000` (including when both `l8a <= 0` and `l8c <= 0`); else if `l8c <= 0`: `0.0000`; else `clamp_unit(round_places(l8c / l8a, 4))` | 4 dec | `gador.it511.2025` pp. 26–27 |
| `ga.sch3.l12` / `l13` / `l14` | Prorated Deductions/Exemp & GA Taxable (PY/NR) | `l12 = (std_ded or l12c) + (l7c * $5,000)`; `l13 = round_dollars(l12 * l9)`; `l14 = max(0, l8c - l13)` -> feeds `ga.f500.l15a` for PY/NR | dollars | `gador.it511.2025` p. 28; `ga-leg.hb463.2026` §§ 2-2, 2-3 |
| `ga.f500.l16` | Tax (4.99% flat rate) | `round_dollars(max(0, ga.f500.l15c) * 4.99%)` | dollars | `ga-leg.hb463.2026` § 2-1 |
| `ga.f500.l18` | Other State(s) Tax Credit | Full-Year: `ratio = clamp_unit(round_places(qual / l10, 4))`, `credit_income = max(0, qual - round_dollars((std_or_itemized + l14) * ratio))`, `ga_equiv_tax = round_dollars(credit_income * 4.99%)`, `l18 = min(tax_paid, ga_equiv_tax, l16)`. Part-Year: uses `sch3.l8c` and `sch3.l13` in Lines 2 & 4 (`p. 34`). Nonresident: `$0` (`Error` if claimed). | 4 dec / dollars | `gador.it511.2025` pp. 18, 34 |
| `ga.f500.l19` | Eligible Itemizer Tax Credit | If itemizing AND (`full_year_resident` OR (`part_year_resident` && `lived_183_or_dec31`)): `min($300 * (2 if MFJ else 1), max(0, l16 - l17 - l18))`; else `$0` | dollars | `gador.it511.2025` pp. 9, 18; `params/ga.toml` |
| `ga.f500.l22` / `l23` | Total Credits Used & Balance | `l22 = min(l16, l17 + l18 + l19 + l20 + l21)`; `l23 = max(0, l16 - l22)` | dollars | `gador.f500.2025` Lines 22–23 |

## Conditions and edge cases

1. **Georgia Negative/Zero Schedule 3 Ratio (`gador.it511.2025` p. 26):** When `Col A <= 0` (including when both `Col A <= 0` and `Col C <= 0`), `Line 9 = 1.0000` (`100%`, granting full deductions/exemptions); when `Col A > 0` and `Col C <= 0`, `Line 9 = 0.0000` (`0%`). Otherwise `Line 9` is clamped `[0, 1]`.
2. **Schedule A Tax-State Disallowance (`gador.it511.2025` p. 17):** Note that Georgia does NOT disallow Georgia's own income tax on `Line 12b` — only *"income taxes other than Georgia"* (plus proportional SALT cap adjustment when `us.scha.l5d > us.scha.l5e`), alongside `non_ga_inv_interest`. Also note `HB 463` § 2-3 ties Georgia itemized deductions to itemized deductions *"used in computing such taxpayer's federal taxable income"* (`us.scha.l18`).
3. **Line 19 Eligible Itemizer Tax Credit (`gador.it511.2025` pp. 9, 18):** Available up to `$300` per taxpayer (`$600` MFJ) to full-year itemizers and part-year itemizers meeting the `183`-day / Dec. 31 residence test; disallowed for nonresidents. Combined Lines 17–21 cannot exceed `Line 16`.
4. **Nonresident Other State Credit (`gador.it511.2025` p. 34):** Only full-year and part-year worksheets exist; nonresidents are ineligible for Line 18 (`Error`, `$0` if claimed).

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`):

| Scenario | Inputs | Expected |
|---|---|---|
| **GA Itemized + Line 19 Credit (FYR)** | Single resident, FAGI `$100,000`, `us.f1040.itemizes = true`, non-GA state tax `$2,000`, GA tax `$4,000`, RE tax `$6,000`, total SALT `$12,000` (uncapped vs `$40.4k`), `us.scha.l18 = 25000`, `ga.f500.l12b.other_state_tax = 2000` | `ga.f500.l12a = 25000`, `l12b = 2000`, `l12c = 23000`, `l15c = 77000`, `l16 = 3842`, `l19 = 300`, `l23 = 3542` |
| **GA Schedule 3 Nonresident (TX)** | Single, `ga.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ga.sch3.l8c = 0`, `l9 = 0.0000`, `l14 = 0`, `ga.f500.l16 = 0` |
| **GA Schedule 3 Nonresident (`$40k/$100k` + 1 Dep)** | Single, `ga.residency = "nonresident"`, TX W-2 `$60,000`, GA W-2 `$40,000` (`box15="GA"`), `us.dependents.count = 1` | `ga.sch3.l8a = 100000`, `l8c = 40000`, `l9 = 0.4000`, `l12 = 20000` (`$15k std + $5k dep`), `l13 = 8000`, `l14 = 32000`, `ga.f500.l16 = 1597` |
| **GA Full-Year OSTC (`NC`)** | Single resident, W-2 `$100,000`, `ga.other_state_credit_claimed = true`, `ga.ostc.other_state = "NC"`, `ga.ostc.qualifying_income = 40000`, `ga.ostc.tax_paid = 1500` | `l10 = 100000`, `l15c = 85000`, `l16 = 4242`, OSTC `wksht_l3 = 0.4000`, `wksht_l7 = 6000`, `wksht_l8 = 34000`, `wksht_l9 = 1697`, `ga.f500.l18 = 1500`, `l23 = 2742` |

## Verification log

- **2026-11-28 (independent review):**
  - Audited cached primary sources directly: `gador.it511.2025.pdf` (pp. 9, 15–18, 26–28, 34), `gador.f500.2025.pdf` (pp. 1–3, Schedule 3), `ga-leg.hb463.2026.pdf` (§§ 2-1..2-4), and `ga_it511_p34.png`; cross-checked `crates/t4a-states-2026/{params/ga.toml,src/ga.rs}` and `crates/t4a-fed-2026/src/rules/scha.rs`.
  - **Corrections made:**
    1. Fixed fact IDs `ga.sch1.l12b.other_state_tax` / `ga.sch1.l12b.non_ga_inv_interest` -> `ga.f500.l12b.other_state_tax` / `ga.f500.l12b.non_ga_inv_interest` (Lines 12a–12c are on Form 500, not Schedule 1).
    2. Fixed `ga.sch3.l9` zero/negative rule order (`gador.it511.2025` p. 26: `Line 9` is `1.0000` whenever `Col A <= 0`, including when both `Col A <= 0` and `Col C <= 0`, and `0.0000` when `Col A > 0` and `Col C <= 0`), and aligned `ga.f500.l22` (`l17 + l18 + l19 + l20 + l21`) with Form 500 Line 22.
  - Recomputed all 4 worked examples (and `it511` p. 27 Schedule 3 reference example: `39093 / 49500 = 0.7898`, `16000 * 0.7898 = 12637`, `39093 - 12637 = 26456`) in Python `Decimal` (`ROUND_HALF_UP`): exact match (`3842`/`300`/`3542`, `0`, `0.4000`/`8000`/`32000`/`1597`, `4242`/`0.4000`/`6000`/`34000`/`1697`/`1500`/`2742`).

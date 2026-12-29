# Oklahoma Tier 2: Form 511-NR (Nonresident / Part-Year Resident) & Form 511-TX (Credit for Tax Paid to Another State) — TY2026

| | |
|---|---|
| Form | `ok.f511nr` (`Form 511-NR` Nonresident / Part-Year Income Tax Return & `Schedule 511-NR-1`), `ok.f511tx` (`Form 511-TX` Credit for Tax Paid to Another State) |
| Sources | **2026 Primary:** `ok-leg.hb2764.2025` (`68 O.S. § 2355(D)` 0%/2.5%/3.5%/4.5% TY2026 brackets), `ok-otc.whtables.2026`, `ok-otc.f511.2026`, `ok-otc.f511-pkt.2026`, `ok-otc.f511nr.2026`, `ok-otc.f511nr-pkt.2026`, `ok-otc.f511tx.2026`, `ok-otc.f511-eic.2026`, `ok-otc.f538-s.2026` |
| Author | Antigravity, 2026-11-30 |
| Verifier | verified (independent review, 2026-11-30; updated 2026-12-28 for published 2026 Form 511 / 511-NR / 511-TX — verified by independent TY2026 Spec Verifier, 2026-12-28) |
| Scope | Tier 2 expansion of [`research/specs/2026/ok/resident.md`](resident.md): **Form 511-NR** (`Part-Year Resident` & `Nonresident` computation calculating HB 2764 TY2026 Base Tax on all-source Taxable Income and multiplying by `Line 17 = OK AGI / All-Source AGI` capped at `100%`) and **Form 511-TX** (Personal-service other-state tax credit for Full-Year Residents and Part-Year Residents with Oklahoma-included personal service income; Nonresidents barred; non-personal-service investment/rental/royalty income excluded). Preserves Tier 1 `ok.scope` gates (`ok.out_of_state_income` for Form 511 Line 4 / Sch 511-E property/business exclusion, `ok.non_ok_muni_interest` when `us.f1040.l2a > 0`, `ok.eic.2020_fed_eic`, `ok.f511.l17` Form 511-CR, and `ok.unsupported.*`). |

## Inputs

All dollar inputs round to whole dollars (`ROUND_HALF_UP`).

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ok.residency` | Enum | `"full_year_resident"`, `"part_year_resident"`, or `"nonresident"` | `ok-otc.f511nr-pkt.2025` p. 45 |
| `ok.f511nr.ok_wages` | Money | Override for Oklahoma-sourced wages (`Schedule 511-NR-1 Line 1`). Defaults to `sum_state_w2_wages("OK")` for nonresidents; for part-year residents defaults to `sum_state_w2_wages("OK")` (or `us.f1040.l1z` if no W-2 state codes present). | `ok-otc.f511nr-pkt.2025` pp. 10, 47 |
| `ok.f511nr.ok_other_income` | Money | Override for OK-sourced non-wage income net of OK-sourced federal adjustments and Schedule 511-NR-A/B modifications (`Form 511-NR Lines 1–5` OK column; defaults `$0` for NR; for PY reflects OK-resident-period + NR OK-source net income/modifications). | `ok-otc.f511nr-pkt.2025` pp. 11–13, 45 |
| `ok.other_state_credit_claimed` | Bool | Claiming Form 511-TX Credit for Tax Paid to Another State | `ok-otc.f511tx.2025` p. 1; `ok-otc.f511nr-pkt.2025` p. 14 Line 19 |
| `ok.ostc.other_state` | Text | Other U.S. state USPS code (OK has no wage reciprocity agreements) | `ok-otc.f511tx.2025` p. 1 |
| `ok.ostc.qualifying_income` | Money | Personal service income (wages, salaries, commissions, gambling winnings — NOT interest/dividends/rents/royalties/IRAs) included in `ok.f511.l7` OK AGI and taxed by the other state (`Form 511-TX Line 1`) | `ok-otc.f511tx.2025` p. 2 Line 1 |
| `ok.ostc.tax_paid` | Money | Net tax liability paid to the other state attributable to Line 1 personal service income (`Form 511-TX Line 6`, not W-2 withholding) | `ok-otc.f511tx.2025` pp. 1–2 Line 6 |
| `ok.ostc.non_personal_service` | Bool | True if income taxed by the other state is non-personal-service income (e.g., rental, interest, capital gain), which does not qualify for Form 511-TX (`Error` & `$0`) | `ok-otc.f511tx.2025` p. 2 |
| `ok.ostc.is_local_or_foreign` | Bool | True if tax was paid to a foreign country or local government (not another U.S. state; `Error` & `$0`) | `ok-otc.f511tx.2025` p. 1 |

## Lines

### 1. Form 511-NR Nonresident / Part-Year Return

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ok.f511nr.l6` | Oklahoma Adjusted Gross Income (`511-NR Line 6`) | For PY/NR: `max(0, round_dollars(ok.f511nr.ok_wages + ok.f511nr.ok_other_income))` (`0` for FY). | dollars | `ok-otc.f511nr-pkt.2025` p. 45 Line 6 |
| `ok.f511nr.l7` | Adjusted Gross Income: All Sources (`511-NR Line 7`) | Everywhere FAGI + Oklahoma additions - Oklahoma subtractions (`max(0, ok.f511.l1 + ok.f511.l6 - ok.f511.l2)`). | dollars | `ok-otc.f511nr-pkt.2025` p. 45 Line 7 |
| `ok.f511nr.l16` | Oklahoma Tax Base before proration (`511-NR Line 16`) | `max(0, ok.f511.l14 - ok.f511.l15)` (note: on `511-NR Line 15` / `Schedule 511-NR-E`, non-military nonresidents do not qualify (`$0`), and part-year residents prorate by `ok.f511nr.l7 / ok.f511.l1`) | dollars | `ok-otc.f511nr-pkt.2025` pp. 13, 46 Lines 14–16, p. 51 |
| `ok.f511nr.l17` | Oklahoma Tax Percentage (`511-NR Line 17`) | For PY/NR: `0.0000` if `l6 <= 0`, `1.0000` if `l6 >= l7` (including `l7 <= 0 < l6`), else `clamp_unit(round_4(l6 / l7))`. `1.0000` for FY. | 4 dec (`0.0000`–`1.0000`) | `ok-otc.f511nr-pkt.2025` p. 14 Line 17, p. 46 |
| `ok.f511nr.l18` | Prorated Oklahoma Income Tax (`511-NR Line 18`) | `round_dollars(ok.f511nr.l16 * ok.f511nr.l17)` for PY/NR (`$0` for FY) | dollars | `ok-otc.f511nr-pkt.2025` p. 14 Line 18 |
| `ok.f511.l7` | Oklahoma Adjusted Gross Income | FY: `ok.f511.l5 + ok.f511.l6` (`Fed AGI - Sch 511-A - Line 4 + Sch 511-B`). PY/NR: `ok.f511nr.l6`. | dollars | `ok-otc.f511-pkt.2025`; `ok-otc.f511nr-pkt.2025` |
| `ok.f511.l14` | Oklahoma Income Tax (all-source table / pre-511-NR proration) | HB 2764 TY2026 4-bracket evaluation on `ok.f511.l13` (`$50`-band midpoint `< $95k`; `$4,060/$3,845 + 4.5%` `>= $95k`) | dollars | `ok-leg.hb2764.2025`; `ok-otc.f511-pkt.2026` pp. 25, 35 |

### 2. Form 511-TX Credit for Tax Paid to Another State

| Line id | Label (abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ok.f511tx.l1` | Out-of-state personal service income (`511-TX Line 1`) | Eligible FY/PY `min(max(0, ok.ostc.qualifying_income), ok.f511tx.l2)` (`$0` if NR or ineligible) | dollars | `ok-otc.f511tx.2025` p. 1 Line 1 |
| `ok.f511tx.l2` | Oklahoma Adjusted Gross Income (`511-TX Line 2`) | `max(0, ok.f511.l7)` (`Form 511 Line 7` for FY; `Form 511-NR Line 6` for PY) | dollars | `ok-otc.f511tx.2025` p. 1 Line 2 |
| `ok.f511tx.l3` | Percentage limitation (`511-TX Line 3`) | `clamp_unit(round_4(ok.f511tx.l1 / ok.f511tx.l2))` (`0.0000` if `l1 == 0 || l2 == 0`) | 4 dec (`0.0000`–`1.0000`) | `ok-otc.f511tx.2025` p. 1 Line 3 |
| `ok.f511tx.l4` | Oklahoma Income Tax (`511-TX Line 4`) | FY: `ok.f511.l14`. PY: `ok.f511nr.l18`. (`$0` for NR.) | dollars | `ok-otc.f511tx.2025` p. 1 Line 4 |
| `ok.f511tx.l5` | Limitation amount (`511-TX Line 5`) | `round_dollars(ok.f511tx.l4 * ok.f511tx.l3)` | dollars | `ok-otc.f511tx.2025` p. 1 Line 5 |
| `ok.f511tx.l7` | Other State Tax Credit (`511-TX Line 7`) | `min(ok.f511tx.l5, max(0, ok.ostc.tax_paid))` (`$0` for Nonresidents) | dollars | `ok-otc.f511tx.2025` p. 1 Lines 6–7 |
| `ok.f511.l16` | Credit for taxes paid to another state (`511 L16` / `511-NR L19`) | `ok.f511tx.l7` | dollars | `ok-otc.f511-pkt.2025` Line 16; `ok-otc.f511nr-pkt.2025` Line 19 |
| `ok.f511.l18` | Income tax after nonrefundable credits | FY: `max(0, ok.f511.l14 - ok.f511.l15 - ok.f511.l16)`. PY/NR: `max(0, ok.f511nr.l18 - ok.f511.l16)`. (Flows to `ok.f511.l20` -> `ok.summary.total_tax`.) | dollars | `ok-otc.f511-pkt.2025` Line 18; `ok-otc.f511nr-pkt.2025` Line 21 |

## Conditions and edge cases

1. **Form 511-NR Credits Ordering (`ok-otc.f511nr-pkt.2025` pp. 13, 18, 28, 46, 51):**
   - **Nonresidents** do NOT qualify for Form 511-TX (`"Nonresidents do not qualify"` on `511-NR Line 19` and `511-TX p. 1`), nor for Oklahoma EIC (`Schedule 511-NR-F` / `Line 28`, `"Nonresidents do not qualify"` -> enforce `ok.f511.l28 = $0`), nor for `Schedule 511-NR-E` Child Care / Child Tax Credit (`511-NR Line 15`, `"resident, part-year resident, or nonresident military"` only -> enforce `$0` for non-military nonresidents), nor for `Schedule 511-NR-C` Disability Deduction (`"residents and part-year residents only"`).
   - **Part-Year Residents** DO qualify for Form 511-TX (`511-NR Line 19`) on personal service income earned while an Oklahoma resident and included in `Form 511-NR Line 6` (Oklahoma Amount), using `Line 18` prorated OK tax as `511-TX Line 4`, DO qualify for `Schedule 511-NR-E` Child Care / Child Tax Credit (`511-NR Line 15`) prorated by `All-Source AGI (511-NR Line 7) / Federal AGI (511-NR Line 2)` before `Line 17` proration, and DO qualify for Oklahoma EIC (`ok.f511.l28`) prorated by `OK AGI / Fed AGI` (`Schedule 511-NR-F Line 3`).
2. **Form 511-TX Personal-Service Income Restriction (`ok-otc.f511tx.2025` pp. 1–2):**
   - Form 511-TX covers **personal service income** (wages, salaries, commissions, gambling winnings) only. If `ok.ostc.non_personal_service = true`, emit `Error` and compute `$0`.
   - Nonresidents claiming `ok.other_state_credit_claimed = true` or taxpayers entering `ok.ostc.is_local_or_foreign = true` / a no-income-tax state receive an `Error` diagnostic and `$0` credit.
   - Note: Out-of-state W-2 wages are **valid and supported** in Tier 2 for both PY/NR `Form 511-NR` allocation and Residents/Part-Year Residents claiming `Form 511-TX` (or Residents whose out-of-state wages are taxed in full by Oklahoma), whereas `ok.out_of_state_income > $0` (`Form 511 Line 4` / `Schedule 511-E` out-of-state property/business income exclusion) remains guarded `Unsupported` in `ok.scope`.
3. **Preserved Tier 1 Scope Gates & Form 538-S Full-Year Rule:** `ok.out_of_state_income`, `ok.non_ok_muni_interest` (when `us.f1040.l2a > 0`), `ok.eic.2020_fed_eic`, `ok.f511.l17` (`Form 511-CR` = `$0`), and `ok.unsupported.*` remain active. Under `Form 538-S` Page 3 Step 1 (*"Were you a resident of Oklahoma for the entire year? ... No - you do not qualify to file this form"*) and `Form 511-NR` (which omits Sales Tax Relief), **neither Nonresidents nor Part-Year Residents** qualify for `Form 538-S` — enforce `ok.f511.l25 = $0` whenever `ok.residency != "full_year_resident"`.

## Worked examples (become tests)

Checked with Python `Decimal` (`ROUND_HALF_UP`, TY2026 HB 2764 4-bracket schedule, Single `$6,350` std ded + `$1,000` exemption = `$7,350`):

| Scenario | Inputs | Expected |
|---|---|---|
| **OK Nonresident (zero OK source)** | Single, `ok.residency = "nonresident"`, TX W-2 `$100,000` (`box15="TX"`) | `ok.f511nr.l7 = 100000`, `ok.f511nr.l6 = 0`, `ok.f511nr.l17 = 0.0000`, `ok.f511nr.l18 = 0`, `ok.f511.l18 = 0`, `ok.summary.total_tax = 0` |
| **OK Nonresident (`$40k` OK + `$60k` TX)** | Single, `ok.residency = "nonresident"`, OK W-2 `$40,000` (`box15="OK"`, `$1,600` WH) + TX W-2 `$60,000` | `ok.f511.l13 = 92650`, `ok.f511.l14 = 3956` (`$50`-band midpoint `$92,675`), `ok.f511nr.l17 = 0.4000`, `ok.f511nr.l18 = 1582`, `ok.f511.l18 = 1582`, `ok.summary.total_tax = 1582`, `ok.summary.refund_or_owed = 18` |
| **OK Part-Year Resident (`$40k` OK incl. `$15k` taxed by CO)** | Single, `ok.residency = "part_year_resident"`, OK W-2 `$25,000` + CO W-2 `$15,000` (residency period) + AZ W-2 `$60,000` (`ok.f511nr.ok_wages = 40000`), `ok.other_state_credit_claimed = true`, `ok.ostc.other_state = "CO"`, `ok.ostc.qualifying_income = 15000`, `ok.ostc.tax_paid = 700` | `ok.f511nr.l6 = 40000`, `ok.f511nr.l17 = 0.4000`, `ok.f511nr.l18 = 1582`, `ok.f511tx.l3 = 0.3750` (`15k/40k`), `ok.f511tx.l5 = 593` (`round(1582 * 0.3750)`), `ok.f511.l16 = 593`, `ok.f511.l18 = 989`, `ok.summary.total_tax = 989` |
| **OK Full-Year Resident Form 511-TX (`NY` `$40k`, `$3k` paid)** | Single, `ok.residency = "full_year_resident"`, OK W-2 `$60,000` + NY W-2 `$40,000`, `ok.other_state_credit_claimed = true`, `ok.ostc.other_state = "NY"`, `ok.ostc.qualifying_income = 40000`, `ok.ostc.tax_paid = 3000` | `ok.f511.l7 = 100000`, `ok.f511.l13 = 92650`, `ok.f511.l14 = 3956`, `ok.f511tx.l3 = 0.4000`, `ok.f511tx.l5 = 1582`, `ok.f511.l16 = 1582`, `ok.f511.l18 = 2374`, `ok.summary.total_tax = 2374` |

## Verification log

- **2026-11-30 (independent review):**
  - Audited cached primary PDFs directly: `research/cache/ok-leg.hb2764.2025.pdf` (pp. 11–12: `68 O.S. § 2355(D)` TY2026 `0%/2.5%/3.5%/4.5%` brackets), `research/cache/ok-otc.whtables.2026.pdf` (pp. 6–10: `4.5%` top rate, `$28.75/$109.25` Single and `$57.50/$218.50` Married offsets, `$1,000` allowance), `research/cache/ok-otc.f511nr-pkt.2025.pdf` (pp. 3–6, 10–18, 28–29, 41, 45–52: `511-NR` Lines 1–31, `$50`-band Tax Table & `$100k+` worksheet, `Schedule 511-NR-E` Line 6 all-sources/FAGI proration and non-military nonresident exclusion, `Schedule 511-NR-F` EIC nonresident exclusion), `research/cache/ok-otc.f511tx.2025.pdf` (pp. 1–2: Lines 1–7, personal-service restriction, PY/NR rules), and `research/cache/ok-otc.f538-s.2025.pdf` (pp. 1–3: Step 1 full-year residency requirement). Cross-checked node IDs in `crates/t4a-states-2026/src/ok.rs` and `params/ok.toml`.
  - **Corrections made:** (1) corrected `Form 538-S` eligibility to exclude **both** Nonresidents and Part-Year Residents (`ok.f511.l25 = $0` unless `full_year_resident`, per `Form 538-S` Step 1 and `Form 511-NR` omitting Sales Tax Relief); (2) documented `Schedule 511-NR-E` (`511-NR Line 15` / `ok.f511.l15`) rules accurately (`$0` for non-military nonresidents; `ok.f511nr.l7 / ok.f511.l1` proration for part-year residents rather than `ok.f511nr.l6 / ok.f511.l1`); (3) fixed `ok.f511.l7` FY formula description (`ok.f511.l5 + ok.f511.l6`) and `ok.f511nr.l17` negative/zero guard wording; (4) replaced nonexistent `ok.credits_511cr` / mischaracterized W-2 `out_of_state_income` prose with actual `ok.rs` `ok.scope` nodes.
  - Recomputed all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`, HB 2764 `$50`-band midpoint `$92,675` -> `$3,956`): exact match (`total_tax` = `0`, `1582`, `989`, `2374`; `refund_or_owed` = `18` in Ex 2).

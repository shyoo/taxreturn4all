# Form PIT-1, Schedule PIT-ADJ & Schedule PIT-RC (Partial): New Mexico Resident Personal Income Tax — TY2026

| | |
|---|---|
| Form | `nm.pit1`, `nm.pitadj`, `nm.pitrc` (partial) — full-year resident |
| Sources | **2026 Primary:** `nm-trd.child-tax-credit.2026` (CPI-indexed TY2026 Child Income Tax Credit published 2026-12-21)<br>**Statutory & Structural Baselines (`nm-2025.toml`):** `nm-leg.hb252.2024`, `nm-leg.hb163.2022`, `nm-trd.pit1.2025`, `nm-trd.pit1-ins.2025`, `nm-trd.pit-adj.2025`, `nm-trd.pit-adj-ins.2025`, `nm-trd.pit-trt.2025`, `nm-trd.pit-rc.2025`, `nm-trd.pit-rc-ins.2025`, `nm-trd.pit-cr.2025`, `nm-trd.pit-b.2025` |
| Author | Antigravity, 2026-12-28 |
| Verifier | verified (independent TY2026 Spec Verifier, 2026-12-28) |
| Scope | Tier 1 full-year New Mexico resident monetary core (`nm.residency == "full_year_resident"`): Federal AGI starting point (`nm.pit1.l9 = us.f1040.l11b`), Line 10 itemized SALT addback worksheet, Line 12 conforming federal standard/itemized deduction, Line 13 Deduction for Certain Dependents (`$4,000 * max(0, dependents - 1)` for MFJ/HoH), Line 14 Low- and Middle-Income Tax Exemption (up to `$2,500` per exemption, phased out by AGI), Schedule PIT-ADJ subtractions (`l9` U.S. obligation interest, `l10` RRB benefits, `l13` Age 65+/Blind Table 1 exemption up to `$8,000`, `l16` HB 252 general net capital gains deduction up to `$2,500` / `$1,250` MFS, `l18` `$3,000` 65+ medical care expense exemption, `l21` taxable state/local tax refund subtraction, `l25` HB 163 Social Security income exemption with `$100k/$150k/$75k` AGI cliffs), HB 252 six-bracket progressive tax (`1.5% / 3.2% / 4.3% / 4.7% / 4.9% / 5.9%`), **TY2026 CPI-indexed refundable Child Income Tax Credit (`nm.pitrc.l25`: `$656 / $437 / $218 / $109 / $82 / $54 / $27` per qualifying child)**, `$2,800` (`$1,400` MFS) 65+ Medical Care Credit (`nm.pitrc.l23`), `25%` Working Families Tax Credit (`nm.pit1.l25`), NM withholding (`l27`), estimated/other payments (`l30`, `l31`), and tax due/overpayment/refund/carryforward. **Explicit `Unsupported` boundaries:** `nm.obbba_2026_pending` (`us.f1040.l13b > $0 || us.f1040.charity_non_itemizer > $0` pending official 2026 Form PIT-1 / PIT-ADJ conformity instructions), first-year/part-year/nonresident (`Schedule PIT-B`), credit for taxes paid to another state (`PIT-1` Line 20), `Schedule PIT-CR`, `PIT-RC` Sections 2–5 rebates/credits, business-sale 40% capital gain exclusion, centenarian exemption, Native American reservation income, NM NOL, municipal bond additions (`us.f1040.l2a > $0`), Form 4972 (`us.f4972.l30 > $0`), and TY2026 paper PDF export (`form_required -> Some(false)`) pending 2026 Form PIT-1 release. |

## TY2026 vs TY2025 Changes

Every statutory rate, bracket, exemption, deduction, Social Security threshold, medical care credit/exemption, capital gains cap, and WFTC rate is unindexed and unchanged from TY2025 (`2024 HB 252` & `2022 HB 163`; 2026 legislative session bills HB 296, HB 106, SB 117 did not enact). Only two items changed for TY2026:

1. **CPI-Indexed Child Income Tax Credit (`nm-trd.child-tax-credit.2026`, `NMSA § 7-2-18.34`, published `2026-12-21`):**

| Federal AGI | TY2025 per child | TY2026 per child |
|---|---|---|
| `$0 – $25,000` | `$637` | **`$656`** |
| `$25,001 – $50,000` | `$424` | **`$437`** |
| `$50,001 – $75,000` | `$212` | **`$218`** |
| `$75,001 – $100,000` | `$106` | **`$109`** |
| `$100,001 – $200,000` | `$79` | **`$82`** |
| `$200,001 – $350,000` | `$53` | **`$54`** |
| Over `$350,000` | `$26` | **`$27`** |

   MFS claims half of the joint amount per qualifying child under IRC § 152(c).

2. **OBBBA Conformity Guard (`nm.obbba_2026_pending`):** Pending release of the official 2026 Form PIT-1 / PIT-ADJ instructions, `nm.scope` emits `Diagnostic::unsupported` (`nm.obbba_2026_pending`) whenever `us.f1040.l13b > $0` (Schedule 1-A deductions) or `us.f1040.charity_non_itemizer > $0` (non-itemizer charitable deduction). Note: in `t4a-fed-2026`, `us.f1040.l12b` is a `Bool` (MFS spouse itemizes), so the guard correctly watches `us.f1040.charity_non_itemizer`.

## Age Cutoffs (TY2026)

- Computed dynamically via `dob.age_on(2026, 12, 31)`:
  - Age 65+: born on or before `1961-12-31`.
  - Age 100+ (centenarian boundary): born on or before `1926-12-31`.

## Worked Examples (Synthetic Fixtures in `fixtures/states/2026/nm/`)

| Fixture | Scenario | Key Expected Values |
|---|---|---|
| `nm-single-w2.toml` | Single W-2 (`$60,000`, NM wh `$2,000`) | `l9 = 60000`, `l12 = 16100`, `l17 = 43900`, `l18 = 1654`, `l39 = 346` |
| `nm-mfj-ctc-wftc.toml` | MFJ + 2 qualifying children (`$45,030` W-2, NM wh `$500`) | `l5 = 4`, `l13 = 4000`, `pitrc.l25 = 874` (`2 × $437` TY2026 CTC!) |
| `nm-senior-ss-exempt.toml` | Single age 67 + SS + 65+ medical (`$22,000` AGI) | `pitadj.l18 = 3000`, `pitadj.l25 = 2000`, `pitrc.l23 = 2800` (emits `nm.obbba_2026_pending` due to Sch 1-A senior deduction) |
| `nm-cap-gains-muni.toml` | Single investor + Treasury + LTCG (`$68,000` AGI) | `pitadj.l9 = 4000`, `pitadj.l16 = 2500`, `l17 = 45400`, `l18 = 1725`, `l39 = 275` |
| `nm-obbba-unsupported.toml` | Single with Schedule 1-A / non-itemizer charity | Emits `Diagnostic::unsupported` (`nm.obbba_2026_pending`) |

## Verification Log

- **Verifier:** verified (independent TY2026 Spec Verifier, 2026-12-28): confirmed `nm-trd.child-tax-credit.2026` 7-tier table verbatim (`$656/$437/$218/$109/$82/$54/$27`), `TAX_YEAR = 2026`, `nm.obbba_2026_pending` guard, `form_required -> Some(false)`, citations, and all 5 synthetic fixtures. Note: MFS half-rule retains TY2025 `nm-trd.pit-rc-ins.2025` baseline under `NMSA § 7-2-18.34`.

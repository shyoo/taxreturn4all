# Michigan Full-Year Resident Individual Income Tax (MI-1040) — Tax Year 2026

| Field | Value |
|---|---|
| Jurisdiction | `mi` (State of Michigan) |
| Form | Michigan Form MI-1040 (Individual Income Tax Return), Schedule 1, Schedule W, Form 4884 |
| Tax year | 2026 |
| Author | Antigravity |
| Verifier | verified (independent review, 2026-11-26) |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `mi-treasury.f446.2026` | 2026 Michigan Income Tax Withholding Guide (`Form 446, Rev. 02-26`) | Confirms TY2026 **`4.25%`** flat rate and **`$5,900`** indexed personal exemption |
| 2026 Primary | `mi-treasury.mi1040es.2026` | 2026 Michigan Estimated Income Tax (`Form MI-1040ES`) | Confirms TY2026 **`4.25%` (`0.0425`)** tax rate on estimated tax worksheet |
| 2026 Primary | `mi-treasury.rab2026-1.2026` | Michigan Revenue Administrative Bulletin `RAB 2026-1` (Jan. 8, 2026) | Explains full **100%** phase-in of PA 4 of 2023 retirement deduction in TY2026+ and 2025 PA 24 rule removing Social Security subtraction from Tier 3 standard deduction reduction in TY2026–2028 |
| 2026 Primary | `mi-leg.mcl206-51.2026` | `MCL § 206.51` | Enacted `4.25%` individual income tax rate |
| 2026 Primary | `mi-leg.mcl206-30.2026` | `MCL § 206.30` (amended through 2025 PA 24 & 2026 PA 39) | Personal/dependent exemptions, 100% retirement phase-in (`§ 206.30(10)(d)`), Tier 3 standard deduction SS non-reduction (`§ 206.30(9)(e)`), TY2026–2028 tips (`IRC § 224`) & overtime (`IRC § 225`) subtraction (`§ 206.30(1)(ee)`), and federal business addbacks (`§ 206.30(1)(ff)-(gg)`) |
| Baseline Structural Reference | `mi-treasury.mi1040.2025` | 2025 Form MI-1040 | Baseline MI-1040 line layout |
| Baseline Structural Reference | `mi-treasury.mi1040-book.2025` | 2025 MI-1040 Booklet | Baseline line instructions, `30%` Michigan EITC rule, dependent-filer `$1,500` exemption, and city/other-state rules |
| Baseline Structural Reference | `mi-treasury.schedule1.2025` / `schedule1-instr.2025` | 2025 Schedule 1 & Instructions | Baseline Schedule 1 additions/subtractions layout and Tier 2/Tier 3 standard deduction (`$20,000 / $40,000`) |
| Baseline Structural Reference | `mi-treasury.f4884.2025` / `f4884-instr.2025` | 2025 Form 4884 & Instructions | Baseline retirement/pension subtraction mechanics (pre-100% 2025 75% phase-in) |

## Scope

Covers **Tier 1** calculation of Michigan **Form MI-1040** for **full-year Michigan residents** for **tax year 2026**, using published 2026 MI-Treasury guidance (`Form 446`, `MI-1040ES`, `RAB 2026-1`) and enacted statutes (`MCL §§ 206.30, 206.51`) alongside 2025 form structural baselines. As of November 2026, MI-Treasury has **not yet published** the `2026 MI-1040` return PDFs or the CPI-indexed 2026 dollar caps for special exemptions (`§ 206.30(3)`), Form 4884 private/public pension caps (`§ 206.30(1)(f)(iv)`), and pre-1946 investment income cap (`§ 206.30(1)(p)`).

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs` (`hoh`/`qss` file as Single on MI-1040 per `mi-treasury.mi1040-book.2025` p. 7).
  - Federal AGI (`us.f1040.l11b`, fallback `us.f1040.l11a`).
  - Core Schedule 1 subtractions: U.S. government obligations (`mi.sch1.l10`), Social Security benefits (`mi.sch1.l14`), Tier 2 Michigan Standard Deduction (`$20,000` single/MFS, `$40,000` MFJ, in addition to personal exemptions & SS), and Tier 3 Michigan Standard Deduction (`$20,000` single/MFS, `$40,000` MFJ reduced by `MI-1040 lines 9a + 9d` exemptions at `$5,900` each — and for TY2026–2028 Tier 3 per `2025 PA 24` & `RAB 2026-1` Issue 11, **NOT reduced by Social Security income**).
  - Personal exemptions (`$5,900` per taxpayer/spouse/dependent per `446 (2026)` p. 1) and dependent-filer `$1,500` exemption (`MCL § 206.30(4)`).
  - Flat **`4.25%`** income tax (`mi.mi1040.l17`).
  - Refundable Michigan EITC (`30%` of federal EITC `us.f1040.l27a`, `mi.mi1040.l28b`), Michigan withholding (`Schedule W` / `mi.mi1040.l31`), and estimated payments (`mi.mi1040.l32`).
- **Out of scope / guarded pending 2026 MI-1040 release (`Unsupported`):**
  - Nonresidents and part-year residents (`mi.residency != "full_year_resident"` -> `mi.nonresident`).
  - Michigan city income taxes (`mi.local_tax_applicable = true` or `W-2 Box 18–20` MI local withholding -> `mi.local_tax`).
  - Credit for income tax imposed by government units outside Michigan -> `mi.other_state_credit`.
  - **2026 CPI-indexed values not yet published by MI-Treasury (`mi.pdf_2026_unavailable` boundaries):**
    - Special exemptions (`deaf/blind/disabled`, `mi.special_exemption_count > 0` -> `mi.special_exemption_2026_pending`; `$3,400` in 2025, indexed annually under `MCL § 206.30(3)(a)`).
    - Qualified disabled veterans (`mi.disabled_veteran_count > 0` -> `mi.disabled_veteran_2026_pending`; `$500` in 2025, indexed under `MCL § 206.30(3)(b)`).
    - Certificate of Stillbirth (`mi.stillbirth_cert_count > 0` -> `mi.stillbirth_2026_pending`; ties to personal exemption under `MCL § 206.30(2)(c)`, guarded pending 2026 MI-1040 form confirmation).
    - Form 4884 retirement/pension subtraction (`qualifying retirement benefits > 0` or `born < 1946` dividend/interest/capital gains deduction -> `mi.retirement_2026_cap_pending`): `MCL § 206.30(10)(d)` phases in **100%** of the `MCL § 206.30(1)(f)(iv)` cap for all birth years in TY2026 (`RAB 2026-1` Issue 2), AND `RAB 2026-1` Example C notes exact 2026 inflation-adjusted dollar caps are not yet published in an official MI-Treasury 2026 PDF/bulletin.
  - **NEW TY2026–2028 Tips & Overtime subtraction (`MCL § 206.30(1)(ee)`):** If `us.sch1a.l13 > 0` or `us.sch1a.l21 > 0`, emit `Diagnostic::unsupported` (`mi.tips_overtime_subtraction_2026`) pending 2026 Schedule 1 instructions confirming exact line number and non-double-deduction interaction with FAGI.
  - **NEW P.L. 119-21 Business Addbacks (`MCL § 206.30(1)(ff)-(gg)`):** Decoupling from federal `§§ 168(n), 174A, 163(j), 168(k), 174, 179` -> guard any non-zero business/Schedule C/E/F decoupling adjustment via `mi.unsupported.*`.

## Inputs

| Input Node | Type | Description | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` (MI maps `hoh`/`qss` to Single) | `mi-treasury.mi1040-book.2025` p. 7 |
| `us.taxpayer.dob`, `us.spouse.dob` | Date | Birth dates for birth-year tier rules (Tier 2: `1946`–`1952`; Tier 3: after `1952`, age `>= 67` in 2026 means `1953-01-01`..`1960-01-01` under Michigan's Jan. 1 attainment rule) and pre-1946 check | `mi-treasury.rab2026-1.2026`; `mi-leg.mcl206-30.2026` |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Determines `$1,500` dependent filer exemption (`MCL § 206.30(4)`) | `mi-leg.mcl206-30.2026` `(4)` |
| `us.dependents.count` | Integer | Qualifying dependents claimed | `mi-treasury.mi1040-book.2025` p. 8 |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal Adjusted Gross Income (`l11b` preferred, fallback `l11a`) | `mi-treasury.mi1040-book.2025` line 10 |
| `us.f1040.l6b` | Money | Taxable Social Security benefits in FAGI | `mi-treasury.schedule1-instr.2025` line 14 |
| `us.f1040.l27a` | Money | Federal Earned Income Credit | `mi-treasury.mi1040-book.2025` line 28a |
| `us.sch1a.l13`, `us.sch1a.l21` | Money | Federal qualified tips (`§ 224`) and overtime (`§ 225`) — triggers `mi.tips_overtime_subtraction_2026` if `> 0` | `mi-leg.mcl206-30.2026` `(1)(ee)` |
| `us.1099-int.*.box3` | Money | Interest on U.S. government obligations | `mi-treasury.schedule1-instr.2025` line 10 |
| `us.1099-r.*.{owner,box2a,box7}` | Money | Taxable retirement/pension distributions (triggers `mi.retirement_2026_cap_pending` if `> 0`) | `mi-treasury.rab2026-1.2026` |
| `us.w2.*.box15`, `us.w2.*.box17` | Text / Money | Michigan wages & state withholding (`"MI"`) | `mi-treasury.schedulew.2025` |
| `us.1099-*.state` / withholding | Text / Money | Michigan 1099 withholding (`"MI"`) | `mi-treasury.schedulew.2025` |
| `mi.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `mi-treasury.mi1040-book.2025` |
| `mi.estimated_payments` | Money (opt.) | 2026 MI estimated, extension, and prior-year credit carryforward payments | `mi-treasury.mi1040es.2026` |
| `mi.other_state_credit_claimed` | Bool (opt.) | Whether claiming MI-1040 line 18 credit for income tax paid outside Michigan | `mi-treasury.mi1040-book.2025` |
| `mi.local_tax_applicable` | Bool (opt.) | Whether subject to Michigan city income tax | `mi-treasury.mi1040-book.2025` |
| `mi.special_exemption_count` | Integer (opt.) | Deaf/blind/disability special exemptions (guarded `Unsupported` if `> 0`) | `mi-leg.mcl206-30.2026` `(3)(a)` |
| `mi.disabled_veteran_count` | Integer (opt.) | Qualified disabled veteran exemptions (guarded `Unsupported` if `> 0`) | `mi-leg.mcl206-30.2026` `(3)(b)` |
| `mi.stillbirth_cert_count` | Integer (opt.) | Certificates of stillbirth (guarded `Unsupported` if `> 0`) | `mi-leg.mcl206-30.2026` `(2)(c)` |
| `mi.retirement.*` | Money / Bool (opt.) | Public benefits, SSA-exempt, retired-by-2013, police/fire/corrections flags | `mi-treasury.rab2026-1.2026` |
| `mi.unsupported.*` | Any | Escape hatch for unmodeled additions/subtractions/credits (e.g., PA 24 federal business nonconformity) | Engine convention |

## Lines

### Schedule 1 Subtractions & MI-1040 Main Return

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `mi.sch1.l9` | Total additions | `$0` in Tier 1 (`Unsupported` if non-Tier-1 additions exist) | whole dollars | `mi-treasury.schedule1.2025` line 9 |
| `mi.sch1.l10` | Income from U.S. government obligations | `round_dollars(sum(us.1099-int.*.box3))` | whole dollars | `mi-treasury.schedule1-instr.2025` line 10; `mi-leg.mcl206-30.2026` |
| `mi.sch1.l14` | Taxable Social Security benefits / active military | `round_dollars(us.f1040.l6b)` (active-duty military unsupported if flagged) | whole dollars | `mi-treasury.schedule1-instr.2025` line 14 |
| `mi.sch1.l25` | Tier 2 Michigan Standard Deduction | If older spouse (MFJ) or filer was born `1946`–`1952` (or `1953`–`1960-01-01` retired by `2013-01-01` with SSA-exempt benefits), and not choosing Form 4884: `max(0, base_std + ssa_addon - mil_rr)` where `base_std` is `$40,000` (MFJ) or `$20,000` (Single/MFS), capped by `mi.mi1040.l12 - l10 - l14` (Tier 2 is **NOT** reduced by personal exemptions or Social Security per `Worksheet 2 Line 7a`) | whole dollars | `mi-leg.mcl206-30.2026` `(9)(b)`; `mi-treasury.schedule1-instr.2025` p. 18; `mi-treasury.rab2026-1.2026` |
| `mi.sch1.l26` | Tier 3 Michigan Standard Deduction | If older spouse (MFJ) or filer was born **after 1952** and **age >= 67 in 2026** (`1953-01-01`..`1960-01-01`, non-Tier-2): **`max(0, base_std + ssa_addon - mil_rr - (mi.mi1040.l9a + mi.mi1040.l9d))`** where `base_std` is `$40,000` (MFJ) or `$20,000` (Single/MFS). **Per 2025 PA 24 (`MCL § 206.30(9)(e)`) and `RAB 2026-1` Issue 11, for TY2026–2028 do NOT reduce by Social Security (`mi.sch1.l14`)!** | whole dollars | `mi-leg.mcl206-30.2026` `(9)(e)`; `mi-treasury.rab2026-1.2026` Issue 11; `mi-treasury.schedule1-instr.2025` p. 18 |
| `mi.f4884.l16..l19` / `mi.sch1.l27` | Retirement / pension benefits subtraction | `$0` when qualifying retirement benefits `== $0`; **`Unsupported` (`mi.retirement_2026_cap_pending`) if qualifying retirement benefits `> $0`** until MI-Treasury publishes 2026 CPI-indexed `MCL § 206.30(1)(f)(iv)` caps | whole dollars | `mi-treasury.rab2026-1.2026` Issue 2–3, Example C |
| `mi.sch1.l28` | Pre-1946 dividend/interest/capital gains deduction | `$0` when `dob >= 1946-01-01` or `$0` investment income; **`Unsupported` (`mi.retirement_2026_cap_pending`) if `dob < 1946-01-01` and investment income `> $0`** pending 2026 CPI cap | whole dollars | `mi-leg.mcl206-30.2026` `(1)(p)`; `mi-treasury.schedule1-instr.2025` |
| `mi.sch1.l31` | Total Subtractions | `l10 + l14 + l25 + l26 + l27 + l28` (mutually exclusive standard deduction vs retirement subtraction per statute) | whole dollars | `mi-treasury.schedule1.2025` line 31 |
| `mi.mi1040.l7` | Filing Status | Maps `hoh`/`qss` -> `single`; else `single`/`mfj`/`mfs` | enum | `mi-treasury.mi1040-book.2025` p. 7 |
| `mi.mi1040.l9a` | Personal exemptions | If `us.taxpayer.can_be_claimed_as_dependent` and `!mfj`: `$0` (uses `l9e`). Else `(1 + (1 if mfj else 0) + us.dependents.count) * $5,900` | whole dollars | `mi-treasury.f446.2026` p. 1 (`$5,900`) |
| `mi.mi1040.l9b` | Special exemptions | `$0` when `mi.special_exemption_count == 0`; `Unsupported` (`mi.special_exemption_2026_pending`) if `> 0` | whole dollars | `mi-leg.mcl206-30.2026` `(3)(a)` |
| `mi.mi1040.l9c` | Qualified disabled veterans | `$0` when `mi.disabled_veteran_count == 0`; `Unsupported` (`mi.disabled_veteran_2026_pending`) if `> 0` | whole dollars | `mi-leg.mcl206-30.2026` `(3)(b)` |
| `mi.mi1040.l9d` | Certificates of stillbirth | `$0` when `mi.stillbirth_cert_count == 0`; `Unsupported` (`mi.stillbirth_2026_pending`) if `> 0` | whole dollars | `mi-leg.mcl206-30.2026` `(2)(c)` |
| `mi.mi1040.l9e` | Claimed as dependent | `$1,500` if `us.taxpayer.can_be_claimed_as_dependent = true`; else `$0` | whole dollars | `mi-leg.mcl206-30.2026` `(4)` |
| `mi.mi1040.l9f` | Total exemption allowance | `l9a + l9b + l9c + l9d + l9e` | whole dollars | `mi-treasury.mi1040.2025` line 9f |
| `mi.mi1040.l10` | Federal Adjusted Gross Income | `us.f1040.l11b` (fallback `us.f1040.l11a`) | whole dollars | `mi-treasury.mi1040.2025` line 10 |
| `mi.mi1040.l11` | Additions | `mi.sch1.l9` | whole dollars | `mi-treasury.mi1040.2025` line 11 |
| `mi.mi1040.l12` | Total | `l10 + l11` | whole dollars | `mi-treasury.mi1040.2025` line 12 |
| `mi.mi1040.l13` | Subtractions | `mi.sch1.l31` | whole dollars | `mi-treasury.mi1040.2025` line 13 |
| `mi.mi1040.l14` | Income subject to tax | `max(0, l12 - l13)` | whole dollars | `mi-treasury.mi1040.2025` line 14 |
| `mi.mi1040.l15` | Exemption allowance | `mi.mi1040.l9f` | whole dollars | `mi-treasury.mi1040.2025` line 15 |
| `mi.mi1040.l16` | Taxable income | `max(0, l14 - l15)` | whole dollars | `mi-treasury.mi1040.2025` line 16 |
| `mi.mi1040.l17` | Income tax | `round_dollars(l16 * 4.25%)` | whole dollars | `mi-treasury.f446.2026` p. 1; `mi-treasury.mi1040es.2026` p. 3; `mi-leg.mcl206-51.2026` |
| `mi.mi1040.l21` / `l25` | Tax after credits / Total Tax Liability | `l17` in Tier 1 (assuming `$0` nonrefundable credits, voluntary contributions, use tax) | whole dollars | `mi-treasury.mi1040.2025` lines 21, 25 |
| `mi.mi1040.l28a` | Federal Earned Income Tax Credit | `us.f1040.l27a` | whole dollars | `mi-treasury.mi1040-book.2025` line 28a |
| `mi.mi1040.l28b` | Michigan Earned Income Tax Credit | `round_dollars(l28a * 30%)` (not allowed for dependent-claimed taxpayers if disallowed federally) | whole dollars | `mi-treasury.mi1040-book.2025` line 28b |
| `mi.mi1040.l31` | Michigan tax withheld (Schedule W) | `sum(MI W-2 Box 17 + MI 1099 withholding)` | whole dollars | `mi-treasury.schedulew.2025` |
| `mi.mi1040.l32` | Estimated tax / extension payments | `mi.estimated_payments` | whole dollars | `mi-treasury.mi1040es.2026` |
| `mi.mi1040.l34` | Total refundable credits and payments | `l28b + l31 + l32` | whole dollars | `mi-treasury.mi1040.2025` line 34 |
| `mi.mi1040.l36` / `l37` / `l39` | You Owe / Overpayment / Refund | `l36 = max(0, l25 - l34)`; `l37 = l39 = max(0, l34 - l25)` | whole dollars | `mi-treasury.mi1040.2025` lines 36–39 |

### Summary Contract

| Line ID | Description | Formula | Source |
|---|---|---|---|
| `mi.summary.agi` | Michigan AGI summary | `mi.mi1040.l10` | `mi.mi1040.l10` |
| `mi.summary.total_tax` | Michigan Total Tax summary | `mi.mi1040.l25` | `mi.mi1040.l25` |
| `mi.summary.refund_or_owed` | Refund (`+`) or Owed (`-`) | `mi.mi1040.l34 - mi.mi1040.l25` | `mi.mi1040.l34`, `l25` |

## Conditions and edge cases

- **`mi.nonresident`:** Emit `Diagnostic::unsupported` if `mi.residency != "full_year_resident"`.
- **`mi.local_tax`:** Emit `Diagnostic::unsupported` if `mi.local_tax_applicable = true` or `W-2 Box 18–20` reports MI city withholding.
- **`mi.other_state_credit`:** Emit `Diagnostic::unsupported` if `mi.other_state_credit_claimed = true`.
- **`mi.retirement_2026_cap_pending`:** Under Lowering MI Costs Act (`PA 4 of 2023`, `MCL § 206.30(10)(d)`, `RAB 2026-1` Issues 2–3), TY2026 reaches **100%** phase-in for all birth years; however, MI-Treasury has not yet released the 2026 Form 4884 or the 2026 CPI-indexed `MCL § 206.30(1)(f)(iv)` private retirement cap or pre-1946 investment cap. Emit `Diagnostic::unsupported` (`mi.retirement_2026_cap_pending`) if qualifying retirement distributions `> $0` (requiring Form 4884 / `mi.sch1.l27`) or if `dob < 1946-01-01` with investment income `> $0` (`mi.sch1.l28`).
- **`mi.special_exemption_2026_pending` / `mi.disabled_veteran_2026_pending` / `mi.stillbirth_2026_pending`:** Emit `Diagnostic::unsupported` if respective counts `> 0` pending 2026 MI-1040 indexed dollar table publication.
- **`mi.tips_overtime_subtraction_2026`:** `MCL § 206.30(1)(ee)` allows TY2026–2028 subtraction of federal `IRC § 224` tips (`us.sch1a.l13`) and `IRC § 225` overtime (`us.sch1a.l21`). Emit `Diagnostic::unsupported` if `us.sch1a.l13 > 0` or `us.sch1a.l21 > 0` pending 2026 Schedule 1 form line placement.
- **`mi.unsupported.*`:** Also trigger for `2025 PA 24` federal business nonconformity addbacks (`MCL § 206.30(1)(ff)-(gg)` for `§§ 168(n), 174A, 163(j), 168(k), 174, 179`), Homestead Property Tax Credit (`MI-1040CR`), or Home Heating Credit (`MI-1040CR-7`).

## Worked examples (verified with Python `Decimal`, `ROUND_HALF_UP`)

1. **Single filer, W-2 wages `$65,000`, MI withholding `$2,600`:**
   - `mi.mi1040.l10` = `mi.mi1040.l14` = `$65,000`; `mi.mi1040.l9a` = `$5,900` (2026 personal exemption).
   - `mi.mi1040.l16` = `$65,000 - $5,900` = `$59,100`.
   - `mi.mi1040.l17` = `round($59,100 * 4.25%)` = `round($2,511.75)` = **`$2,512`**.
   - `mi.summary.refund_or_owed` = `$2,600 - $2,512` = `+$88`.

2. **MFJ, wages `$90,000`, 2 dependents, MI withholding `$2,800`:**
   - `mi.mi1040.l9a` = `4 * $5,900` = `$23,600`.
   - `mi.mi1040.l16` = `$90,000 - $23,600` = `$66,400`.
   - `mi.mi1040.l17` = `round($66,400 * 4.25%)` = **`$2,822`**.
   - `mi.summary.refund_or_owed` = `-$22` (amount due).

3. **Dependent Single filer (`us.taxpayer.can_be_claimed_as_dependent = true`), wages `$12,000`, MI withholding `$500`:**
   - `mi.mi1040.l9a` = `$0`, `mi.mi1040.l9e` = `$1,500` (`MCL § 206.30(4)` fixed dependent exemption).
   - `mi.mi1040.l16` = `$12,000 - $1,500` = `$10,500`.
   - `mi.mi1040.l17` = `round($10,500 * 4.25%)` = `round($446.25)` = **`$446`**.
   - `mi.summary.refund_or_owed` = `+$54`.

4. **Tier 3 Senior MFJ (`dob = 1958-04-10`, age 68), FAGI `$65,000` (`$20,000` taxable Social Security + `$45,000` wages/interest, `$0` pension) — tests 2025 PA 24 Social Security non-reduction (`RAB 2026-1` Issue 11):**
   - `mi.sch1.l14` = `$20,000` (Social Security subtraction).
   - `mi.sch1.l26` (Tier 3 Standard Deduction) = `max(0, $40,000 - 2 * $5,900)` = **`$28,200`** (under TY2025 law, this would have been reduced by `$20,000` SS; under 2025 PA 24 for TY2026–2028, SS does NOT reduce Tier 3 std deduction!).
   - `mi.mi1040.l14` = `$65,000 - $20,000 - $28,200` = `$16,800`; `mi.mi1040.l15` = `2 * $5,900` = `$11,800`.
   - `mi.mi1040.l16` = `$16,800 - $11,800` = **`$5,000`**; `mi.mi1040.l17` = `round($5,000 * 4.25%)` = `round($212.50)` = **`$213`**.

## Changes from prior year

1. **Personal exemption indexed (`$5,800 -> $5,900`):** Verified via `Form 446 (Rev. 02-26)` p. 1. Dependent-filer exemption remains `$1,500` (`MCL § 206.30(4)`).
2. **Tier 3 Michigan Standard Deduction no longer reduced by Social Security (`MCL § 206.30(9)(e)`, `2025 PA 24`, `RAB 2026-1` Issue 11):** Applies for TY2026–2028; Tier 3 filers reduce `$20,000 / $40,000` only by personal exemptions (and military/RR), allowing full Social Security subtraction alongside the standard deduction.
3. **100% Lowering MI Costs Act retirement phase-in (`MCL § 206.30(10)(d)`, `RAB 2026-1` Issue 2):** All birth years reach 100% of the inflation-adjusted `MCL § 206.30(1)(f)(iv)` private retirement cap in TY2026+ (guarded pending MI-Treasury publication of 2026 CPI-indexed dollar limits).
4. **New TY2026–2028 tips & overtime subtraction (`MCL § 206.30(1)(ee)`):** Qualified `IRC § 224` tips and `IRC § 225` overtime deducted on Michigan return if not already excluded from FAGI (guarded pending 2026 Schedule 1).
5. **P.L. 119-21 decoupling (`MCL § 206.30(1)(ff)-(gg)`):** Michigan decouples from federal `§§ 168(n), 174A, 163(j)` etc.

## Open questions

- **2026 `MI-1040`, `Schedule 1`, and `Form 4884` release (`mi.pdf_2026_unavailable`):** Await MI-Treasury's 2026 forms package to pin exact 2026 CPI-indexed values for `special_disability`, `disabled_veteran`, Form 4884 Section A/D private retirement cap, and pre-1946 investment income cap, plus exact Schedule 1 line placement for `MCL § 206.30(1)(ee)` tips/overtime.

## Verification Log

| Date | Check | Outcome |
|---|---|---|
| 2026-11-26 | `cargo xtask fetch-sources --update --filter mi-2026.toml` | 5 primary sources verified & SHA-256 pinned |
| 2026-11-26 | Python `Decimal` (`ROUND_HALF_UP`) example verification | All 4 TY2026 worked examples (`$2,512`, `$2,822`, `$446`, `$213`) verified |
| 2026-11-26 | Independent two-person review (`**verified**`) | Audited all 5 cached `mi-2026` sources (`Form 446 Rev. 02-26`, `MI-1040ES`, `RAB 2026-1`, `MCL §§ 206.51, 206.30`) and 2025 `Schedule 1` Worksheet 2. Fixed `mi.sch1.l25` Tier 2 standard deduction (not reduced by personal exemptions or Social Security per `Worksheet 2 Line 7a` & `MCL § 206.30(9)(b)`) and clarified `mi.sch1.l26` Tier 3 deduction reduction by `MI-1040 lines 9a + 9d` (all personal/dependent exemptions) and Jan. 1 age-67 attainment (`1960-01-01`). Re-verified all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`). |

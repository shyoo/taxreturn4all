# Arizona Full-Year Resident Individual Income Tax (Form 140) — Tax Year 2026

| Field | Value |
|---|---|
| Jurisdiction | `az` (State of Arizona) |
| Form | Arizona Form 140 (Resident Personal Income Tax Return) |
| Tax year | 2026 |
| Author | Antigravity |
| Verifier | verified (independent review, 2026-11-26; updated 2026-12-28 for published 2026 Form 140 — verified by independent TY2026 Spec Verifier, 2026-12-28) |

## Primary sources

| Role | Source ID | Title / Scope | Notes |
|---|---|---|---|
| 2026 Primary | `azleg.hb4168.2026` | Arizona House Bill 4168 (Laws 2026, Ch. 140, 57th Leg. 2R) | Enacts TY2026 IRC conformity (`Jan. 1, 2026`), std deduction inflation indexing under `IRC § 63`, charitable std-ded increase (`100%` up to `$1,000`/`$2,000`), **`$125`** Dependent Tax Credit (`< 17`), `$10,000` AZ SALT itemized cap, and `A.R.S. § 43-1022(31)-(35)` subtractions |
| 2026 Primary | `azdor.f140es.2026` | 2026 Arizona Form `140ES` Individual Estimated Tax Booklet | Confirms **`2.5%` (`.025`)** flat rate for TY2026 |
| 2026 Primary | `azdor.a4i.2026` / `azdor.a4.2026` | 2026 Form A-4 Instructions & Election | Official TY2026 withholding election forms |
| 2026 Primary | `azleg.ars43_1001.2026` | `A.R.S. § 43-1001` | Definitions (HOH, surviving spouse) |
| 2026 Primary | `azleg.ars43_1011.2026` | `A.R.S. § 43-1011` | `2.5%` flat individual income tax rate |
| 2026 Primary | `azleg.ars43_1021.2026` | `A.R.S. § 43-1021` | Additions to AZ gross income (incl. `§ 168(n)` addback) |
| 2026 Primary | `azleg.ars43_1022.2026` | `A.R.S. § 43-1022` | Subtractions (U.S. obligation interest, SS, 25% post-2011 LTCG, pensions, TY2026+ `(31)–(35)`) |
| 2026 Primary | `azleg.ars43_1023.2026` | `A.R.S. § 43-1023` | Exemptions (`$1,500` blind, `$2,100` age 65+, `$2,300` other/stillborn, `$10,000` parent/grandparent) |
| 2026 Primary | `azleg.ars43_1041.2026` | `A.R.S. § 43-1041` | Optional standard deduction (`IRC § 63` inflation adjustment + `100%` charitable increase capped at `$1,000`/`$2,000`) |
| 2026 Primary | `azleg.ars43_1042.2026` | `A.R.S. § 43-1042` | Itemized deductions (`$10,000` SALT cap in TY2026+) |
| 2026 Primary | `azleg.ars43_1073.2026` | `A.R.S. § 43-1073` | Family Income Tax Credit (`$40`/person, `$120`/`$240` cap) |
| 2026 Primary | `azleg.ars43_1073_01.2026` | `A.R.S. § 43-1073.01` | Dependent Tax Credit (`$125` age `< 17`, `$25` age `17+`, `$200k`/`$400k` phaseout) |
| 2026 Primary | `azleg.ars43_1072_01.2026` | `A.R.S. § 43-1072.01` | Increased Excise Tax Credit (`$25`/person, `$100` cap, FAGI `<= $12,500` / `$25,000`) |
| Baseline Structural Reference | `azdor.b140.2025`, `f140.2025`, `i140.2025` | 2025 Arizona Form 140 Booklet, Form, and Instructions | Superseded by pinned 2026 forms `azdor.f140.2026`, `azdor.i140.2026`, `azdor.f140py.2026`, `azdor.f140nr.2026` (2026 Form 140 Instructions p. 21 Line 44 confirms `$1,000` HOH/Single/MFS charitable std-ded cap) |

## Scope

Covers **Tier 1** calculation of Arizona **Form 140** for **full-year Arizona residents** for **tax year 2026**, using enacted H.B. 4168 (Laws 2026, Ch. 140), A.R.S. Title 43 sections, 2026 `Form 140ES`, and 2025 Form 140 structural layout (the 2026 Form 140 PDF and instructions have not yet been released by AZDOR).

- **In scope (Tier 1):**
  - Filing statuses: `single`, `mfj`, `mfs`, `hoh`, `qss` (`qss` uses the `hoh` `$24,150` standard deduction and `hoh` credit/phaseout baseline per `azdor.i140.2025`).
  - Core Form 140 additions (`l15` non-AZ muni interest) and subtractions (`l24` 25% post-2011 LTCG, `l28` U.S. govt interest, `l29a` public pension up to `$2,500`/person, `l29b` 100% military retirement, `l30` Social Security).
  - Exemptions (`l38` age 65+ `$2,100` for `dob <= 1962-01-01` / `dob < 1962-01-02`, `l39` blind `$1,500`, `l41` qualifying parents/grandparents `$10,000` if applicable).
  - **TY2026 Standard Deduction (`l43`, `A.R.S. § 43-1041(A),(H)`):** Adjusted for inflation under `IRC § 63(c)` (`irs.rp-25-32.2025 § 4.14`): **`$16,100`** (`single`/`mfs`), **`$24,150`** (`hoh`/`qss`), **`$32,200`** (`mfj`).
  - **TY2026 Charitable Standard Deduction Increase (`l44`, `A.R.S. § 43-1041(I)(2)`, H.B. 4168 § 16, `azdor.i140.2026` p. 21 Line 44):** **`100%`** of `IRC § 170(c)` charitable contributions, capped at **`$1,000`** (`single`/`hoh`/`mfs`; `qss` maps to `$1,000`) or **`$2,000`** (`mfj`) — HOH unblocked 2026-12-28 per published 2026 Form 140 Instructions p. 21!
  - **`2.5%`** flat rate (`l46`, `azdor.f140es.2026`).
  - **TY2026 Dependent Tax Credit (`l49`, `A.R.S. § 43-1073.01`, H.B. 4168 § 18):** **`$125`** per dependent under age 17 (up from `$100`), `$25` per dependent age `17+`, phased out by 5% per `$1,000` (or fraction) above `$200,000` (`single`/`hoh`/`mfs`) or `$400,000` (`mfj`).
  - Family Income Tax Credit (`l50`, `A.R.S. § 43-1073`) and Increased Excise Tax Credit (`l56`, `A.R.S. § 43-1072.01`).
  - Arizona withholding (`l53`), estimated/extension payments (`l54a`, `l55`).
- **Out of scope / guarded (`Unsupported`):**
  - Part-year residents (`140PY`) and nonresidents (`140NR`) -> `az.nonresident`.
  - Small Business Income election (`Form 140-SBI`, `l13`) -> `az.sbi_elected`.
  - Credit for income taxes paid to another state (`Form 309`, `az.other_state_credit_claimed`) -> `az.other_state_credit`.
  - **TY2026 AZ Itemized Deductions (`l43`, `A.R.S. § 43-1042(D)`, H.B. 4168 § 17):** AZ caps itemized SALT at **`$10,000`** for TY2026+ (diverging from federal `$40,000` cap) -> emit `Diagnostic::unsupported` (`az.itemized_salt_cap_2026`) when taxpayer itemizes with `us.scha.l5d > $10,000` (or medical/credit adjustments).
  - **New TY2026 Subtractions (`A.R.S. § 43-1022(31)–(35)`, H.B. 4168 § 15):** Qualified tips (`us.sch1a.l13`), qualified overtime (`us.sch1a.l21`), `§ 530A` distributions, `§ 21` child/dependent care excess, and senior deduction (`us.sch1a.l37`) do NOT yet have assigned 2026 Form 140 line numbers (`az.pdf_2026_unavailable`) -> emit `Diagnostic::unsupported` (`az.sch1a_subtractions_2026`) when triggered (`us.sch1a.l13 > 0`, `l21 > 0`, `l37 > 0`, etc.) pending `2026 Form 140` release! Note `§ 43-1022(36)` passenger vehicle loan interest (`us.sch1a.l30`) expired Dec. 31, 2025 and does **not** apply to TY2026.
  - **`§ 168(n)` addback (`A.R.S. § 43-1021(17)`):** Guarded via `az.unsupported.*`.

## Inputs

| Input Node | Type | Description | Citation |
|---|---|---|---|
| `us.filing_status` | Enum | `single` \| `mfj` \| `mfs` \| `hoh` \| `qss` | `azleg.ars43_1001.2026`; `azdor.i140.2025` |
| `us.f1040.l11b` / `us.f1040.l11a` | Money | Federal AGI (`l11b` preferred, fallback `l11a`) | `azdor.i140.2025` line 12 |
| `us.taxpayer.dob` / `us.spouse.dob` | Date | Birth dates (`dob <= 1962-01-01` / `dob < 1962-01-02` for age 65+ exemption per Jan. 1 federal/AZ attainment rule) | `azleg.ars43_1023.2026`; `azdor.i140.2025` p. 6 (+1 yr for TY2026) |
| `us.taxpayer.is_blind` / `us.spouse.is_blind` | Bool | Legally blind (`$1,500` each) | `azleg.ars43_1023.2026` |
| `us.taxpayer.can_be_claimed_as_dependent` | Bool | Disqualifies Excise/Family Tax Credits if true | `azleg.ars43_1072_01.2026` |
| `us.dependents.*` (`dob` / age under 17 vs `17+`) | Struct | Dependent counts for `$125` (`< 17`) vs `$25` (`17+`) Dependent Tax Credit and household credit caps | `azleg.ars43_1073_01.2026`; `azleg.hb4168.2026` § 18 |
| `us.1099-int.*.box3` | Money | U.S. government obligation interest (`l28`) | `azleg.ars43_1022.2026` |
| `us.f1040.l6b` | Money | Taxable Social Security benefits (`l30`) | `azleg.ars43_1022.2026` |
| `us.sch1a.l13`, `l21`, `l37` | Money | P.L. 119-21 tips, overtime, senior deductions (trigger `az.sch1a_subtractions_2026` if `> 0`) | `azleg.hb4168.2026` § 15 (`§ 43-1022(31),(32),(35)`) |
| `us.scha.*` / charitable gifts | Money | Federal itemized / `IRC § 170(c)` charitable gifts for `l43` / `l44` | `azleg.ars43_1041.2026`; `azleg.ars43_1042.2026` |
| `us.w2.*.box15`, `box17`, `us.1099-*` | Text / Money | Arizona income tax withheld (`"AZ"`) | `azdor.i140.2025` line 53 |
| `az.residency` | Enum | `full_year_resident` \| `part_year_resident` \| `nonresident` | `azdor.i140.2025` |
| `az.estimated_payments`, `az.extension_payment` | Money (opt.) | 2026 AZ estimated (`140ES`) and extension payments | `azdor.f140es.2026` |
| `az.other_state_credit_claimed` | Bool (opt.) | Claiming `Form 309` credit | `azdor.i140.2025` |
| `az.f140.l15.non_az_muni_interest`, `l23`, `l29a`, `l29b` | Money (opt.) | Non-AZ muni interest, post-2011 LTCG, public pension, military retirement | `azdor.i140.2025` lines 15, 23, 29a, 29b |
| `az.unsupported.*` | Any | Escape hatch for unmodeled additions/subtractions/credits | Engine convention |

## Lines

### Arizona Form 140 Main Return (Baseline Line Structure + H.B. 4168 TY2026 Updates)

| Line ID | Description | Formula / Rule | Rounding | Citation |
|---|---|---|---|---|
| `az.f140.l12` | Federal adjusted gross income | `us.f1040.l11b` (fallback `us.f1040.l11a`) | whole dollars | `azdor.i140.2025` line 12 |
| `az.f140.l13` | Small Business Income (`Form 140-SBI`) | `$0` in Tier 1 (`Unsupported` `az.sbi_elected` if non-zero) | whole dollars | `azdor.i140.2025` line 13 |
| `az.f140.l14` | Modified federal adjusted gross income | `l12 - l13` | whole dollars | `azdor.i140.2025` line 14 |
| `az.f140.l15` | Non-Arizona municipal interest | `round_dollars(az.f140.l15.non_az_muni_interest)` | whole dollars | `azdor.i140.2025` line 15; `azleg.ars43_1021.2026` |
| `az.f140.l16`..`l18` | Other additions | `$0` in Tier 1 (`Unsupported` if non-zero, incl. `§ 168(n)` addback) | whole dollars | `azleg.ars43_1021.2026` |
| `az.f140.l19` | Subtotal | `l14 + l15 + l16 + l17 + l18` | whole dollars | `azdor.i140.2025` line 19 |
| `az.f140.l23`..`l24` | 25% Post-2011 Net LTCG exclusion | `round_dollars(max(0, post2011_net_ltcg) * 25%)` | whole dollars | `azleg.ars43_1022.2026`; `azdor.i140.2025` lines 23–24 |
| `az.f140.l28` | Interest on U.S. obligations | `round_dollars(sum(us.1099-int.*.box3))` | whole dollars | `azleg.ars43_1022.2026`; `azdor.i140.2025` line 28 |
| `az.f140.l29a` | Fed/AZ/local govt pension exclusion | `min(tp_pension, $2,500) + (min(sp_pension, $2,500) if mfj else $0)` | whole dollars | `azleg.ars43_1022.2026`; `azdor.i140.2025` line 29a |
| `az.f140.l29b` | Uniformed services retired pay | `round_dollars(az.f140.l29b.military_retirement)` (`100%`) | whole dollars | `azleg.ars43_1022.2026`; `azdor.i140.2025` line 29b |
| `az.f140.l30` | Taxable U.S. Social Security / RR benefits | `round_dollars(us.f1040.l6b)` | whole dollars | `azleg.ars43_1022.2026`; `azdor.i140.2025` line 30 |
| `az.f140.l35`..`l37` | Subtotal after subtractions | `l19 - (l24 + l28 + l29a + l29b + l30)` (with `l25..l27, l31..l34c, l36 = $0` in Tier 1; new `§ 43-1022(31)–(35)` subtractions guarded `Unsupported` if non-zero) | whole dollars | `azleg.hb4168.2026` § 15; `azdor.i140.2025` lines 35–37 |
| `az.f140.l38` | Age 65 or over exemption | `$2,100` × count of taxpayer (`dob <= 1962-01-01`, not dep.), spouse (`mfj` & `dob <= 1962-01-01`, not dep.) | whole dollars | `azleg.ars43_1023.2026` `(E)`; `azdor.i140.2025` p. 6 (+1 yr for TY2026) |
| `az.f140.l39` | Blind exemption | `$1,500` × count of blind taxpayer / spouse (`mfj`) | whole dollars | `azleg.ars43_1023.2026` |
| `az.f140.l40`..`l41` | Other / Qualifying parent exemptions | `$0` in Tier 1 (`Unsupported` if `box40E > 0` or `l41 > 0`) | whole dollars | `azleg.ars43_1023.2026` |
| `az.f140.l42` | Arizona Adjusted Gross Income | `max(0, l37 - (l38 + l39 + l40 + l41))` | whole dollars | `azdor.i140.2025` line 42 |
| `az.f140.l43` | Standard or itemized deduction | Larger of Standard Deduction (**`$16,100`** single/mfs; **`$32,200`** mfj; **`$24,150`** hoh/qss; `$0` if MFS spouse itemizes) or AZ Itemized Deductions (guarded `Unsupported` if `us.scha.l5d > $10,000` per H.B. 4168 `$10,000` SALT cap or medical/credit adj.) | whole dollars | `azleg.ars43_1041.2026` `(A),(H)`; `azleg.hb4168.2026` § 16–17; `irs.rp-25-32.2025` § 4.14 |
| `az.f140.l44` | Increased std deduction for charitable gifts | If Standard Deduction (`43S`) and eligible `IRC § 170(c)` gifts (net of gifts claimed for AZ tax credits) `> 0`: for `single`/`hoh`/`mfs`/`qss`: `min($1,000, gifts)`; for `mfj`: `min($2,000, gifts)`. Else `$0`. | whole dollars | `azleg.ars43_1041.2026` `(I)(2)`; `azleg.hb4168.2026` § 16 p. 30; `azdor.i140.2026` p. 21 Line 44 |
| `az.f140.l45` | Arizona Taxable Income | `max(0, l42 - l43 - l44)` | whole dollars | `azdor.i140.2025` line 45 |
| `az.f140.l46` | Tax (`2.5%` flat rate) | `round_dollars(l45 * 2.5%)` | whole dollars | `azdor.f140es.2026`; `azleg.ars43_1011.2026` |
| `az.f140.l47`..`l48` | Recapture / Subtotal of tax | `l46` (`l47 = $0` in Tier 1) | whole dollars | `azdor.i140.2025` lines 47–48 |
| `az.f140.l49` | Dependent Tax Credit | `min(l48, round_dollars((dep_under_17 * $125 + dep_17_plus * $25) * phaseout_factor(l12, filing_status)))` where phaseout starts at `$200,000` (`single`/`hoh`/`mfs`) or `$400,000` (`mfj`), reduced by `5%` per `$1,000` or fraction (`0` if excess `> $19,000`) | whole dollars | `azleg.ars43_1073_01.2026`; `azleg.hb4168.2026` § 18 pp. 31–32 (`$125` per dep `< 17`) |
| `az.f140.l50` | Family income tax credit | Nonrefundable `$40`/resident person (`$120` single/mfs cap; `$240` mfj/hoh cap) if `l42 + l38 + l39 + l40 + l41 <= statutory_threshold` (`$10k` single/mfs; `$20k` mfj/hoh <=1 dep; `$23.6k/$27.3k/$31k` MFJ 2/3/4+; `$20,135/$23.8k/$25.2k/$26,575` HOH 2/3/4/5+) | whole dollars | `azleg.ars43_1073.2026` |
| `az.f140.l51`..`l52` | Nonrefundable Credits / Balance of tax | `max(0, l48 - (l49 + l50))` (`l51 = $0` in Tier 1) | whole dollars | `azdor.i140.2025` lines 51–52 |
| `az.f140.l53`..`l55` | AZ withholding, estimated, extension payments | `sum(AZ W-2/1099 withholding) + az.estimated_payments + az.extension_payment` | whole dollars | `azdor.i140.2025` lines 53–55 |
| `az.f140.l56` | Increased Excise Tax Credit | Refundable `min($100, $25 * eligible_persons)` if not dependent-claimed and `l12 <= $12,500` (`single`/`mfs`) or `<= $25,000` (`mfj`/`hoh`) | whole dollars | `azleg.ars43_1072_01.2026` |
| `az.f140.l59` | Total payments and refundable credits | `l53 + l54c + l55 + l56` | whole dollars | `azdor.i140.2025` line 59 |
| `az.f140.l60` / `l61` / `l79` / `l80` | Tax Due / Overpayment / Refund / Amount Owed | `l80 = l60 = max(0, l52 - l59)`; `l79 = l61 = max(0, l59 - l52)` | whole dollars | `azdor.i140.2025` lines 60–80 |

### Summary Contract

| Line ID | Description | Formula | Source |
|---|---|---|---|
| `az.summary.agi` | Arizona adjusted gross income | `az.f140.l42` | `az.f140.l42` |
| `az.summary.taxable_income` | Arizona taxable income | `az.f140.l45` | `az.f140.l45` |
| `az.summary.total_tax` | Balance of tax | `az.f140.l52` | `az.f140.l52` |
| `az.summary.refund_or_owed` | Refund (`+`) or Amount Owed (`-`) | `az.f140.l59 - az.f140.l52` | `az.f140.l59`, `l52` |

## Conditions and edge cases

- **`az.nonresident`:** Emit `Diagnostic::unsupported` if `az.residency != "full_year_resident"`.
- **`az.sbi_elected`:** Emit `Diagnostic::unsupported` if Form 140-SBI is elected.
- **`az.other_state_credit`:** Emit `Diagnostic::unsupported` if `az.other_state_credit_claimed = true`.
- **`az.itemized_salt_cap_2026`:** Under H.B. 4168 (`A.R.S. § 43-1042(D)`), Arizona caps itemized SALT at **`$10,000`** for TY2026+, diverging from the federal `$40,000` cap (`P.L. 119-21`). Emit `Diagnostic::unsupported` if itemizing with `us.scha.l5d > $10,000` (or medical/AZ-credit adjustments).
- **`az.hoh_charitable_std_ded_2026`:** Enacted `A.R.S. § 43-1041(I)(2)` (H.B. 4168 § 16) specifies `$1,000` (Single/MFS) and `$2,000` (MFJ) for the TY2026+ `100%` charitable standard-deduction increase without an explicit `head of household` clause. Emit `Diagnostic::unsupported` if `hoh`/`qss` takes the standard deduction with charitable contributions `> $0`, pending `2026 Form 140` instructions.
- **`az.sch1a_subtractions_2026`:** H.B. 4168 § 15 enacts `A.R.S. § 43-1022(31)–(35)` subtractions for TY2026+ (`IRC § 224` tips `us.sch1a.l13`, `IRC § 225` overtime `us.sch1a.l21`, `§ 530A` accounts, `§ 21` excess child care, `IRC § 151(d)(5)(C)` senior deduction `us.sch1a.l37`). Emit `Diagnostic::unsupported` when triggered (`us.sch1a.l13 > 0`, `l21 > 0`, `l37 > 0`, etc.) pending `2026 Form 140` line placement (`az.pdf_2026_unavailable`). Note `§ 43-1022(36)` vehicle loan interest (`us.sch1a.l30`) expired after Dec. 31, 2025.

## Worked examples (verified with Python `Decimal`, `ROUND_HALF_UP`)

1. **Single filer, FAGI `$65,000`, charitable gifts `$600`, AZ withholding `$1,300`:**
   - `az.f140.l43` = `$16,100` (2026 inflated std deduction); `az.f140.l44` = `min($1,000, $600)` = **`$600`** (`100%` per H.B. 4168).
   - `az.f140.l45` = `$65,000 - $16,700` = `$48,300`.
   - `az.f140.l46` = `az.summary.total_tax` = `round($48,300 * 2.5%)` = `round($1,207.50)` = **`$1,208`**.
   - `az.summary.refund_or_owed` = `+$92`.

2. **MFJ, FAGI `$110,000`, 2 children under age 17, charitable gifts `$2,500`, AZ withholding `$1,800`:**
   - `az.f140.l43` = `$32,200`; `az.f140.l44` = `min($2,000, $2,500)` = **`$2,000`** (`$2,000` MFJ cap).
   - `az.f140.l45` = `$110,000 - $34,200` = `$75,800`.
   - `az.f140.l46` = `round($75,800 * 2.5%)` = **`$1,895`**.
   - `az.f140.l49` (Dependent Tax Credit) = `2 * $125` = **`$250`** (raised from `$100` to `$125` per H.B. 4168 § 18).
   - `az.f140.l52` = `az.summary.total_tax` = `$1,895 - $250` = **`$1,645`**; `az.summary.refund_or_owed` = `+$155`.

3. **High-income MFJ, FAGI `$412,000`, 2 children under age 17, `$0` charitable, AZ withholding `$9,500`:**
   - `az.f140.l43` = `$32,200`; `az.f140.l45` = `$379,800`; `az.f140.l46` = `round($379,800 * 2.5%)` = **`$9,495`**.
   - `az.f140.l49`: excess over `$400,000` is `$12,000` -> `12` steps -> `60%` reduction -> `40%` of `$250` = **`$100`**.
   - `az.f140.l52` = `az.summary.total_tax` = `$9,495 - $100` = **`$9,395`**; `az.summary.refund_or_owed` = `+$105`.

4. **Low-income Single filer, FAGI `$12,000`, `$0` withholding:**
   - `az.f140.l43` = `$16,100` -> `az.f140.l45` = `$0` -> `az.f140.l46` = `$0` -> `l52` = **`$0`**.
   - `az.f140.l56` (Excise Credit, FAGI `<= $12,500`): **`$25`** refundable -> `az.summary.refund_or_owed` = `+$25`.

## Changes from prior year

1. **Standard Deduction indexed (`A.R.S. § 43-1041(H)`, H.B. 4168 § 16):** Adjusted with federal `IRC § 63` inflation (`$15,750 -> $16,100` Single/MFS, `$23,625 -> $24,150` HOH/QSS, `$31,500 -> $32,200` MFJ).
2. **Charitable Standard Deduction Increase (`A.R.S. § 43-1041(I)(2)`, H.B. 4168 § 16):** Replaced TY2025 `34%` uncapped increase with **`100%` capped at `$1,000` (Single/MFS) / `$2,000` (MFJ)**.
3. **Dependent Tax Credit increased (`A.R.S. § 43-1073.01`, H.B. 4168 § 18):** Raised from `$100` to **`$125`** per dependent under age 17 (age 17+ remains `$25`).
4. **SALT Itemized Cap (`A.R.S. § 43-1042(D)`, H.B. 4168 § 17):** Enacts a `$10,000` cap on the Arizona itemized SALT deduction (`up to $10,000` statutory text; MFS guidance awaits `2026 Form 140` instructions).
5. **IRC Conformity (`Jan. 1, 2026`) & New Subtractions (`A.R.S. § 43-1022(31)–(35)`):** Enacts subtractions for tips, overtime, `§ 530A`, excess child care, and seniors (guarded pending `2026 Form 140`); vehicle loan interest (`(36)`) expired after 2025.

## Open questions

- **2026 `Form 140` & Instructions release (`az.pdf_2026_unavailable`):** Verify exact AZDOR-published standard deduction rounding, line numbers for new `§ 43-1022(31)–(35)` subtractions, `hoh` treatment under `§ 43-1041(I)(2)` charitable increase, and MFS SALT cap details under `§ 43-1042(D)`.

## Verification Log

| Date | Check | Outcome |
|---|---|---|
| 2026-11-26 | `cargo xtask fetch-sources --update --filter az-2026.toml` | 14 primary sources verified & SHA-256 pinned |
| 2026-11-26 | Python `Decimal` (`ROUND_HALF_UP`) example verification | All 4 TY2026 worked examples (`$1,208`, `$1,645`, `$9,395`, `+$25`) verified |
| 2026-11-26 | Independent two-person review (`**verified**`) | Audited all 14 cached `az-2026` sources (`H.B. 4168` Ch. 140 §§ 14–18 & 35, `140ES (2026)`, `A-4`, `A.R.S. §§ 43-1001..1073.01`), `irs.rp-25-32.2025` § 4.14 (`$16,100`/`$24,150`/`$32,200`), and 2025 `Form 140` baseline. Fixed `az.f140.l38` age-65+ DOB cutoff to `dob <= 1962-01-01` (`dob < 1962-01-02`, matching `azdor.i140.2025` p. 6 Jan. 1 attainment rule) and noted AZ charitable credit exclusion on `l44`. Re-verified all 4 worked examples in Python `Decimal` (`ROUND_HALF_UP`). |

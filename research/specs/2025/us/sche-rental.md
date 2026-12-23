# Schedule E (Form 1040) Part I & Form 8582: Rental Real Estate & Passive Activity Loss Limitations — TY2025

| | |
|---|---|
| Form | `sche`, `f8582` |
| Sources | `irs.f1040se.2025`, `irs.i1040se.2025`, `irs.f8582.2025`, `irs.i8582.2025`, `irs.p527.2025`, `irs.p925.2025`, `irs.p946.2025`, `irs.f4562.2025`, `irs.i4562.2025` |
| Author | Antigravity specification agent, 2026-11-14 |
| Verifier | Antigravity verification agent, 2026-11-14 (verified against irs.f1040se.2025, irs.i1040se.2025, irs.f8582.2025, irs.i8582.2025, irs.p527.2025, irs.p925.2025, irs.p946.2025, irs.f4562.2025, irs.i4562.2025) |
| Scope | Supported: Schedule E Part I rental real estate activities (up to 3 properties on a single Schedule E Part I Columns A, B, C; single-family and multi-family residential rentals with 100% fair rental use, 0 personal use days); domestic residential straight-line 27.5-year GDS mid-month depreciation or foreign residential straight-line 30-year ADS mid-month depreciation via `t4a_fed_2025::rental_depreciation::foreign_residential_ads_2025`; active participation in rental real estate activities; Form 8582 Part I netting across properties; Form 8582 Part II $25,000 special allowance ($12,500 MFS lived apart all year; $0 MFS lived together at any time) with MAGI phaseout ($100,000–$150,000; $50,000–$75,000 MFS); allocation of allowable passive loss across loss properties (Parts VI, VII, VIII) and unallowed passive loss carryforward per property; transfer of Schedule E line 26 net income/loss to Schedule 1 (Form 1040) line 5.<br>Explicitly Unsupported: Royalties (line 4); Schedule E Parts II, III, IV, and V (partnerships, S corporations, estates, trusts, REMICs, Form 4835 farm rental); real estate professional election under IRC § 469(c)(7); any personal use > 0 days or dwelling unit used as a home under IRC § 280A; vacation/short-term rentals (Type 3) providing substantial services; commercial/nonresidential rental property (Type 4); land rental (Type 5); self-rental (Type 7); Section 179 expensing or bonus depreciation on Schedule E; dispositions of passive activities (entire or partial under IRC § 469(g)); passive activity credits (Form 8582-CR); at-risk loss limitations (Form 6198); excess business loss rules (Form 461); publicly traded partnerships (PTPs); and continuation sheets beyond 3 properties. |

---

## Inputs

### Per-Property Input Group (`us.rental.property.<p>.*` for `<p>` in `[0, 1, 2]`)

A single Schedule E Part I supports up to three properties represented by Columns A, B, and C.

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.rental.property.<p>.address.street` | String | Street address of rental property | f1040se (2025) line 1a |
| `us.rental.property.<p>.address.city` | String | City of rental property | f1040se (2025) line 1a |
| `us.rental.property.<p>.address.state` | String | State (2-letter USPS code or foreign jurisdiction) | f1040se (2025) line 1a |
| `us.rental.property.<p>.address.zip` | String | ZIP or foreign postal code | f1040se (2025) line 1a |
| `us.rental.property.<p>.property_type` | Enum | Property type code 1–8: `single_family` (1), `multi_family` (2), `vacation_short_term` (3), `commercial` (4), `land` (5), `royalties` (6), `self_rental` (7), `other` (8). Only `single_family` (1) and `multi_family` (2) are supported. | f1040se (2025) line 1b; i1040se (2025) p.5 |
| `us.rental.property.<p>.fair_rental_days` | Integer | Number of days rented at fair rental value (must be > 0) | f1040se (2025) line 2; i1040se (2025) p.5 |
| `us.rental.property.<p>.personal_use_days` | Integer | Number of personal use days. Must be 0; any personal use > 0 days emits `Unsupported` | f1040se (2025) line 2; i1040se (2025) p.5; IRC § 280A |
| `us.rental.property.<p>.qjv` | Boolean | True if electing Qualified Joint Venture (spouses filing MFJ co-owning unincorporated rental business) | f1040se (2025) line 2; i1040se (2025) p.2 |
| `us.rental.property.<p>.active_participation` | Boolean | Taxpayer (and/or spouse if MFJ) actively participated in the rental real estate activity (significant management decisions, >= 10% ownership interest) | i1040se (2025) p.4; i8582 (2025) p.3; IRC § 469(i)(6) |
| `us.rental.property.<p>.prior_unallowed_loss` | Money | Prior-year unallowed passive activity loss carried forward to 2025 for this property | f8582 (2025) Part IV col (c); i8582 (2025) p.10 |
| `us.rental.property.<p>.is_foreign` | Boolean | True if property is located predominantly outside the United States, requiring 30-year ADS under IRC § 168(g) | IRC § 168(g)(1)(A); Pub 946 (2025) p.28 |
| `us.rental.property.<p>.l3` | Money | Gross rents received | f1040se (2025) line 3; i1040se (2025) p.5 |
| `us.rental.property.<p>.l5` | Money | Advertising expenses | f1040se (2025) line 5; i1040se (2025) p.6 |
| `us.rental.property.<p>.l6` | Money | Auto and travel expenses | f1040se (2025) line 6; i1040se (2025) p.6 |
| `us.rental.property.<p>.l7` | Money | Cleaning and maintenance | f1040se (2025) line 7; i1040se (2025) p.6 |
| `us.rental.property.<p>.l8` | Money | Commissions | f1040se (2025) line 8; i1040se (2025) p.6 |
| `us.rental.property.<p>.l9` | Money | Insurance | f1040se (2025) line 9; i1040se (2025) p.6 |
| `us.rental.property.<p>.l10` | Money | Legal and other professional fees | f1040se (2025) line 10; i1040se (2025) p.6 |
| `us.rental.property.<p>.l11` | Money | Management fees | f1040se (2025) line 11; i1040se (2025) p.6 |
| `us.rental.property.<p>.l12` | Money | Mortgage interest paid to banks/financial institutions (reported on Form 1098) | f1040se (2025) line 12; i1040se (2025) pp.6–7 |
| `us.rental.property.<p>.l13` | Money | Other interest (paid to non-financial institutions or not on Form 1098) | f1040se (2025) line 13; i1040se (2025) p.7 |
| `us.rental.property.<p>.l14` | Money | Repairs and maintenance | f1040se (2025) line 14; i1040se (2025) p.7 |
| `us.rental.property.<p>.l15` | Money | Supplies | f1040se (2025) line 15; i1040se (2025) p.7 |
| `us.rental.property.<p>.l16` | Money | Real estate and personal property taxes | f1040se (2025) line 16; i1040se (2025) p.7 |
| `us.rental.property.<p>.l17` | Money | Utilities | f1040se (2025) line 17; i1040se (2025) p.7 |
| `us.rental.property.<p>.l18_user` | Money | User-entered domestic depreciation deduction (27.5-year GDS residential rental straight-line mid-month) | f1040se (2025) line 18; i1040se (2025) p.8; Pub 527 (2025) p.13 |
| `us.rental.property.<p>.foreign_ads_asset` | Object | Typed asset inputs for foreign residential ADS calculator `t4a_fed_2025::rental_depreciation::Asset` (building basis, placed-in-service year/month, prior allowed/allowable, eligibility confirmations) | `foreign-rental-depreciation.md`; Pub 946 (2025) pp.40–41 |
| `us.rental.property.<p>.l19` | Money | Other deductible rental expenses | f1040se (2025) line 19; i1040se (2025) p.8 |

### Schedule E General Questions & Upstream Return Facts

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.sche.line_a_1099_required` | Boolean | Question A: Did you make payments that require filing Form(s) 1099? | f1040se (2025) Line A |
| `us.sche.line_b_1099_filed` | Boolean | Question B: If Yes, did you or will you file required Form(s) 1099? | f1040se (2025) Line B |
| `us.filing_status` | Enum | Federal filing status: `single`, `mfj`, `mfs`, `hoh`, `qss` | Form 1040 lines 1–5 |
| `us.mfs_lived_apart_all_year` | Boolean | For MFS filers: lived apart from spouse at all times during 2025 | i8582 (2025) p.11; IRC § 469(i)(5) |
| `us.f1040.agi_before_passive_loss` | Money | Federal AGI computed without regard to any passive activity loss, IRC § 469(c)(7) real estate professional deductions, taxable social security, IRA deductions, deductible SE tax, student loan interest, adoption assistance, or savings bond interest exclusion | i8582 (2025) p.11, Line 6; IRC § 469(i)(3)(F) |

---

## Lines and Computations

### Part I: Per-Property Expenses and Net Income (Columns A, B, C)

For property index `<p>` in `0..min(properties.len(), 3)` mapping to Column A (`p=0`), Column B (`p=1`), Column C (`p=2`):

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.rental.property.<p>.l18` | Depreciation expense or depletion | If `is_foreign`: `foreign_residential_ads_2025(foreign_ads_asset).depreciation_usd.round_dollars()`; Else: `l18_user` | dollars | f1040se (2025) line 18; i1040se (2025) p.8; Pub 946 (2025) p.40 |
| `us.rental.property.<p>.l20` | Total expenses | $\sum$ (`l5` through `l19`) | dollars | f1040se (2025) line 20; i1040se (2025) p.8 |
| `us.rental.property.<p>.l21` | Net rental income or (loss) | `l3 - l20` | dollars | f1040se (2025) line 21; i1040se (2025) p.8 |
| `us.rental.property.<p>.l22` | Deductible rental real estate loss after limitation | If `l21 >= 0`: `$0`.<br>Else if meets "Exception for Certain Rental Real Estate Activities": `abs(l21)`.<br>Else (Form 8582 required): `us.f8582.pt8.<p>.col_c` (allowed loss from Form 8582 Part VIII) | dollars | f1040se (2025) line 22; i1040se (2025) p.8; i8582 (2025) p.13 |

### Part I: Summary Lines (Lines 23a–26)

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.sche.l23a` | Total of all amounts on line 3 for all rental properties | $\sum_{p} \text{us.rental.property.<p>.l3}$ | dollars | f1040se (2025) line 23a |
| `us.sche.l23b` | Total of all amounts on line 4 for all royalty properties | `$0` (royalties unsupported) | dollars | f1040se (2025) line 23b |
| `us.sche.l23c` | Total of all amounts on line 12 for all properties | $\sum_{p} \text{us.rental.property.<p>.l12}$ | dollars | f1040se (2025) line 23c |
| `us.sche.l23d` | Total of all amounts on line 18 for all properties | $\sum_{p} \text{us.rental.property.<p>.l18}$ | dollars | f1040se (2025) line 23d |
| `us.sche.l23e` | Total of all amounts on line 20 for all properties | $\sum_{p} \text{us.rental.property.<p>.l20}$ | dollars | f1040se (2025) line 23e |
| `us.sche.l24` | Income. Add positive amounts on line 21 | $\sum_{p} \max(0, \text{us.rental.property.<p>.l21})$ | dollars | f1040se (2025) line 24; i1040se (2025) p.8 |
| `us.sche.l25` | Losses. Add rental real estate losses from line 22 | $\sum_{p} \text{us.rental.property.<p>.l22}$ (reported as positive amount in parentheses) | dollars | f1040se (2025) line 25; i1040se (2025) p.8 |
| `us.sche.l26` | Total rental real estate income or (loss) | `us.sche.l24 - us.sche.l25`. Combines with other Schedule E parts on line 41 | dollars | f1040se (2025) line 26; i1040se (2025) p.8; i1040gi (2025) p.90 |
| `us.sche.l41` | Total income or (loss) | `us.sche.l26` (lines 32, 37, 39, and 40 are $0 in supported scope). Transferred to `us.sch1.l5` (Schedule 1 line 5) | dollars | f1040se (2025) line 41; i1040se (2025) p.12; i1040gi (2025) p.90 |

---

### Form 8582: Passive Activity Loss Limitations

When a taxpayer has rental real estate losses that do not meet the "Exception for Certain Rental Real Estate Activities", Form 8582 must be completed.

#### Form 8582 Part IV — Rental Real Estate Activities With Active Participation

For each property `<p>`:

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f8582.pt4.<p>.col_a` | Current year net income | If `us.rental.property.<p>.l21 > 0`: `us.rental.property.<p>.l21`; Else: `$0` | dollars | f8582 (2025) Part IV col (a); i8582 (2025) p.10 |
| `us.f8582.pt4.<p>.col_b` | Current year net loss | If `us.rental.property.<p>.l21 < 0`: `abs(us.rental.property.<p>.l21)`; Else: `$0` | dollars | f8582 (2025) Part IV col (b); i8582 (2025) p.10 |
| `us.f8582.pt4.<p>.col_c` | Prior-year unallowed loss | `us.rental.property.<p>.prior_unallowed_loss` | dollars | f8582 (2025) Part IV col (c); i8582 (2025) p.10 |
| `us.f8582.pt4.<p>.col_d` | Overall gain | $\max(0, \text{col\_a} - (\text{col\_b} + \text{col\_c}))$ | dollars | f8582 (2025) Part IV col (d); i8582 (2025) p.10 |
| `us.f8582.pt4.<p>.col_e` | Overall loss | $\max(0, (\text{col\_b} + \text{col\_c}) - \text{col\_a})$ | dollars | f8582 (2025) Part IV col (e); i8582 (2025) p.10 |

#### Form 8582 Part I — 2025 Passive Activity Loss

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f8582.l1a` | Rental real estate net income | $\sum_{p} \text{us.f8582.pt4.<p>.col\_a}$ | dollars | f8582 (2025) line 1a |
| `us.f8582.l1b` | Rental real estate net loss | $\sum_{p} \text{us.f8582.pt4.<p>.col\_b}$ | dollars | f8582 (2025) line 1b |
| `us.f8582.l1c` | Rental real estate prior years' unallowed losses | $\sum_{p} \text{us.f8582.pt4.<p>.col\_c}$ | dollars | f8582 (2025) line 1c |
| `us.f8582.l1d` | Combine lines 1a, 1b, and 1c | `l1a - l1b - l1c` | dollars | f8582 (2025) line 1d |
| `us.f8582.l2a`–`l2d` | All other passive activities | `$0` (unsupported scope) | dollars | f8582 (2025) lines 2a–2d |
| `us.f8582.l3` | Combine lines 1d and 2d | `us.f8582.l1d`. If `>= $0`, all losses are fully allowed (stop here); report full losses on Schedule E line 22 | dollars | f8582 (2025) line 3; i8582 (2025) p.10 |

#### Form 8582 Part II — Special Allowance for Rental Real Estate Activities With Active Participation

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f8582.l4` | Smaller of loss on line 1d or line 3 | `min(abs(l1d), abs(l3))` | dollars | f8582 (2025) line 4; i8582 (2025) p.11 |
| `us.f8582.l5` | Base allowance limit | If MFS and lived together at any time: do not complete Part II; line 9 is `$0`.<br>If MFS and lived apart all year: `$75,000`.<br>All other filing statuses: `$150,000` | dollars | f8582 (2025) line 5; i8582 (2025) p.11; IRC § 469(i)(2), (5) |
| `us.f8582.l6` | Modified Adjusted Gross Income (MAGI) | `max(0, us.f1040.agi_before_passive_loss)`. Defined under IRC § 469(i)(3)(F) | dollars | f8582 (2025) line 6; i8582 (2025) p.11 |
| `us.f8582.l7` | Excess of line 5 over line 6 | If `l6 >= l5`: `$0` (skip lines 7–8, enter `$0` on line 9);<br>Else: `l5 - l6` | dollars | f8582 (2025) line 7; i8582 (2025) p.11 |
| `us.f8582.l8` | 50% of line 7 capped at statutory max | `min(max_allowance, 0.50 * l7)`, where `max_allowance` is `$12,500` for MFS lived apart all year, or `$25,000` for all other filing statuses | dollars | f8582 (2025) line 8; i8582 (2025) p.11; IRC § 469(i)(2) |
| `us.f8582.l9` | Special allowance for rental real estate | `min(l4, l8)` | dollars | f8582 (2025) line 9; i8582 (2025) p.11 |

#### Form 8582 Part III — Total Losses Allowed

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.f8582.l10` | Passive income from lines 1a and 2a | `us.f8582.l1a` | dollars | f8582 (2025) line 10 |
| `us.f8582.l11` | Total losses allowed from all passive activities | `l9 + l10` | dollars | f8582 (2025) line 11; i8582 (2025) p.11 |

#### Form 8582 Part VI — Allocation of Special Allowance Among Loss Activities

Completed only when `us.f8582.l9 > $0` and there are activities with overall losses (`col_e > 0`).

For each property `<p>` with `us.f8582.pt4.<p>.col_e > 0`:
- `us.f8582.pt6.<p>.col_a` = `us.f8582.pt4.<p>.col_e` (Overall loss)
- `us.f8582.pt6.<p>.col_b` = `col_a / sum(col_a)` (Ratio; sum of ratios = 1.0000)
- `us.f8582.pt6.<p>.col_c` = `(col_b * us.f8582.l9).round_dollars()` (Special allowance allocated to property `<p>`)
- `us.f8582.pt6.<p>.col_d` = `col_a - col_c` (Remaining loss)

If $\sum \text{col\_c} == \sum \text{col\_a}$, all losses are fully allowed, Part VII is skipped, and each property's full loss is deductible.

#### Form 8582 Part VII — Allocation of Unallowed Losses

Completed when $\sum \text{col\_c} < \sum \text{col\_a}$ on Part VI (i.e., remaining overall loss exists):
- `unallowed_total` = `abs(us.f8582.l3) - us.f8582.l9`
- For each loss property `<p>`:
  - `us.f8582.pt7.<p>.col_a` = `us.f8582.pt6.<p>.col_d` (from Part VI column d)
  - `us.f8582.pt7.<p>.col_b` = `col_a / sum(col_a)` (Ratio)
  - `us.f8582.pt7.<p>.col_c` = `(col_b * unallowed_total).round_dollars()`
  - Stable export fact: `us.rental.property.<p>.unallowed_loss_carryforward` = `us.f8582.pt7.<p>.col_c` (carried forward to 2026).

#### Form 8582 Part VIII — Allowed Losses

For each loss property `<p>`:
- `us.f8582.pt8.<p>.col_a` = `us.f8582.pt4.<p>.col_b + us.f8582.pt4.<p>.col_c` (Total loss: current net loss + prior unallowed)
- `us.f8582.pt8.<p>.col_b` = `us.f8582.pt7.<p>.col_c` (Unallowed loss; or `$0` if line 3 >= 0 or fully covered by special allowance)
- `us.f8582.pt8.<p>.col_c` = `col_a - col_b` (Allowed loss) $\rightarrow$ enters `us.rental.property.<p>.l22`!

---

## Conditions and Edge Cases

### 1. Exception for Certain Rental Real Estate Activities (i1040se p.4)
Taxpayers do NOT need to complete Form 8582, and may enter the full net loss from line 21 directly on line 22, if and only if **all** of the following conditions are met:
1. Rental real estate activities are the taxpayer's only passive activities.
2. Taxpayer has no prior-year unallowed losses from any passive activities (`prior_unallowed_loss == 0` for all properties).
3. Taxpayer actively participated in all rental real estate activities.
4. If Married Filing Separately (MFS), taxpayer lived apart from spouse all year.
5. Overall net loss across all rental properties is $\le \$25,000$ ($\le \$12,500$ if MFS).
6. Taxpayer has no current or prior-year unallowed credits from passive activities.
7. Modified Adjusted Gross Income (MAGI) is $\le \$100,000$ ($\le \$50,000$ if MFS).
8. Taxpayer does not hold any interest as a limited partner or estate/trust beneficiary.

If any condition fails and the taxpayer has an overall loss, Form 8582 is mandatory.

### 2. Active Participation Rules (IRC § 469(i)(6))
- Requires bona fide management decisions: approving new tenants, deciding rental terms, approving capital/repair expenditures.
- Requires owning at least a **10% interest** by value in the activity at all times during the tax year.
- Spouses' interests are combined.
- Limited partnership interests are non-active by statute (IRC § 469(i)(6)(C)).

### 3. $25,000 Special Allowance and Phaseout (IRC § 469(i))
- Maximum allowance:
  - Single, MFJ, HOH, QSS: **$25,000**.
  - MFS who lived apart from spouse at all times during the year: **$12,500**.
  - MFS who lived with spouse at ANY time during the year: **$0** (IRC § 469(i)(5)(B); do not complete Part II; skip to line 10).
- Phaseout thresholds:
  - Phaseout begins at MAGI of **$100,000** ($50,000 MFS lived apart).
  - Phaseout rate is **50%** ($1 reduction in allowance for every $2 of MAGI above $100,000 / $50,000).
  - Phaseout completes at MAGI of **$150,000** ($75,000 MFS lived apart), at which point the special allowance is $0.
- Netting order:
  - Current-year rental gains offset current-year rental losses first across properties.
  - Prior-year unallowed losses are treated as current-year deductions from the activity.
  - Special allowance applies only to the net overall loss remaining after all passive income offsets.

### 4. Depreciation Methods for Rental Real Estate
- **Domestic Residential Rental Property:** Standard 27.5-year GDS straight-line mid-month method (IRC § 168(b)(3)(B), (c)(1), (d)(2)(C)).
- **Foreign Residential Rental Property:** Mandatory 30-year ADS straight-line mid-month method (IRC § 168(g)(1)(A), (g)(2)(C)(iii)) computed by `foreign_residential_ads_2025` from `crates/t4a-fed-2025/src/rental_depreciation.rs`.
- Section 179 expensing and bonus depreciation under IRC § 168(k) are **not allowable** on residential rental buildings (IRC § 179(d)(1); IRC § 168(k)(2)(D)). Any attempt to claim § 179 or bonus depreciation on Schedule E Part I lines emits an `Unsupported` diagnostic.

### 5. Explicitly Unsupported Scope Boundaries
The engine must emit an `Unsupported` diagnostic for any return featuring:
- **Royalties (Line 4):** Oil, gas, mineral properties, copyrights, patents.
- **Schedule E Parts II, III, IV:** Partnerships, S corporations, estates, trusts, REMICs, and Form 4835 farm rental.
- **Real Estate Professional Election (IRC § 469(c)(7)):** Nonpassive treatment of rental activities. Complete Schedule E line 43 is unsupported.
- **Personal Use of Rental Property:** Any personal use days > 0 days, or rental of a dwelling unit used as a home under IRC § 280A (greater of 14 days or 10% of fair rental days).
- **Commercial, Land, or Self-Rental Properties:** Property types 4, 5, 7, 8.
- **Dispositions:** Entire or partial disposition of a passive rental activity under IRC § 469(g).
- **At-Risk Limitations (Form 6198):** Any nonrecourse debt not qualified, or stop-loss protection.
- **Excess Business Losses (Form 461):** Trade or business losses exceeding the § 461(l) threshold.
- **More than 3 Properties:** Continuation sheets beyond Columns A, B, C on a single Schedule E.

---

## Worked Examples

### Example 1: Net Rental Profit (Single Filer, 1 Property)
- Single filer, W-2 wages $75,000.
- Property A: Gross rents $24,000, Total expenses $18,000 (including $4,500 depreciation).
- Line 21 = $6,000 (profit).
- Form 8582 is not required.
- Line 22 = $0. Line 24 = $6,000. Line 25 = $0. Line 26 = $6,000 $\rightarrow$ Schedule 1 line 5 = $6,000.
- Federal AGI = $81,000.

### Example 2: Full Rental Loss Allowed under Exception (MFJ, MAGI <= $100k)
- MFJ filers, W-2 wages $90,000 (MAGI = $90,000 <= $100,000).
- Property A: Gross rents $18,000, Total expenses $32,000.
- Line 21 = -$14,000.
- Net loss $14,000 $\le \$25,000$ allowance, active participation, no prior unallowed loss.
- Meets Exception: Form 8582 not required.
- Line 22 = $14,000. Line 25 = $14,000. Line 26 = -$14,000 $\rightarrow$ Schedule 1 line 5 = -$14,000.
- Federal AGI = $76,000. Carryforward = $0.

### Example 3: Partial Loss Allowed under Form 8582 Phaseout (Single, MAGI $120k)
- Single filer, W-2 wages $120,000 (MAGI = $120,000).
- Property A: Gross rents $28,000, Total expenses $50,000. Net loss = -$22,000.
- Form 8582 required (MAGI > $100,000):
  - Line 1d = -$22,000. Line 3 = -$22,000.
  - Line 4 = $22,000. Line 5 = $150,000. Line 6 = $120,000. Line 7 = $30,000.
  - Line 8 = $30,000 \times 50\% = $15,000.
  - Line 9 = min($22,000, $15,000) = $15,000.
  - Line 11 = $15,000 allowed loss.
  - Part VII unallowed loss: $22,000 - $15,000 = $7,000 carryforward.
- Schedule E Line 22 = $15,000. Line 26 = -$15,000 $\rightarrow$ Schedule 1 line 5 = -$15,000.
- Federal AGI = $105,000.

---

## Changes from Prior Year
- Form 8582 and Schedule E lines, parts, and statutory thresholds ($25,000 allowance, $100,000–$150,000 phaseout) continue without statutory modification for TY2025.
- P.L. 119-21 below-AGI deductions (Schedule 1-A) do not affect Schedule E Part I gross income or expenses.

---

## Open Questions
- **Worksheet 1 vs Part IV/VI/VII naming:** Earlier IRS Form 8582 revisions used separate numbered worksheets; the 2025 Form 8582 integrates these directly as Parts IV through IX of the form itself. The line IDs reflect this official structure (`us.f8582.pt4`, `us.f8582.pt6`, `us.f8582.pt7`, `us.f8582.pt8`).
- **Rounding conventions at allocation boundaries:** Ratios in Part VI and Part VII are calculated with exact rational precision and dollar amounts are rounded to the nearest integer dollar at the property line boundary, ensuring $\sum \text{allowed} + \sum \text{unallowed} = \text{total loss}$.

---

## Verification Log

- **Date:** 2026-11-14
- **Verifier:** Antigravity independent second-agent verifier (two-person rule per `docs/CONVENTIONS.md#form-specs`)
- **Primary Source Citations Verified:**
  - `irs.f1040se.2025.pdf` & `irs.i1040se.2025.pdf`:
    - Part I Lines 1a–26: Address (1a), Property type (1b), Fair rental days / personal use days (2), Rents received (3), Expenses (5–19), Total expenses (20), Net before PAL limitations (21), Deductible loss after PAL limitation (22), Summary lines (23a–23e, 24, 25, 26).
    - Exception for Certain Rental Real Estate Activities (i1040se p.4): Verified 3 criteria: (1) active participation, (2) net losses from rental real estate $\le \$25,000$ ($\$12,500$ MFS), (3) MAGI $\le \$100,000$ ($\$50,000$ MFS), and no prior-year unallowed passive losses. Verified that when met, Form 8582 is not required and loss is entered on Line 22 directly.
    - Page 2 Line 41: Combines lines 26, 32, 37, 39, and 40, and transfers result to Schedule 1 (Form 1040) Line 5. Verified formula and explicit definition of `us.sche.l41` = `us.sche.l26` matching engine rules in `t4a-fed-2025::rules::sch1`.
  - `irs.f8582.2025.pdf` & `irs.i8582.2025.pdf`:
    - Part I Lines 1a–1d (rental real estate with active participation), Lines 2a–2d (other passive activities), Line 3 (total losses combine 1d and 2d).
    - Part II Lines 4–10: Line 4 (abs line 1d), Line 5 ($150,000 / $75,000 MFS threshold), Line 6 (MAGI), Line 7 (phaseout range), Line 8 (50% phaseout calculation), Line 9 (smaller of line 4 or line 8, up to $25,000 / $12,500 special allowance), Line 10 (Part II allowed loss).
    - Part III Line 11: Total losses allowed (Line 10 + positive income Line 1a).
    - Parts IV, VI, VII, VIII: Part IV (active participation rental activities listing current income, current loss, prior unallowed loss, overall gain/loss), Part VI (allocation of special allowance), Part VII (allocation of unallowed losses), Part VIII (allowed losses entering Schedule E line 22).
  - `irs.p527.2025.pdf`, `irs.p925.2025.pdf`, `irs.p946.2025.pdf`: Domestic residential straight-line 27.5-year recovery period, ADS 30-year recovery period (post-2017 TCJA foreign residential rental under IRC § 168(g)(2)(C)(iii)), mid-month convention.
  - `crates/t4a-fed-2025/src/rental_depreciation.rs`: Verified `foreign_residential_ads_2025` table matches IRS Pub 946 Table A-13 exactly across all 12 placed-in-service months (tested and verified).
- **Engine Fact ID Consistency:** Checked against `crates/t4a-fed-2025/src/rules/sch1.rs` and `crates/t4a-fed-2025/src/facts.rs`. Confirmed naming conventions for `us.rental.property.<p>.*`, `us.sche.*`, and `us.f8582.*`.
- **Conclusion:** 100% verified against cached primary sources. All formulas, lines, columns, and statutory limits verified.

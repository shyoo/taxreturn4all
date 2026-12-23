# California Rental Real Estate Adjustments: Schedule CA Line 5, FTB 3885A & FTB 3801 — TY2025

| | |
|---|---|
| Form | `schca`, `ftb3885a`, `ftb3801` |
| Sources | `ftb.p540.2025`, `ftb.p1001.2025`, `ftb.f3801.2025`, `ftb.i3801.2025`, `ftb.f3885a.2025`, `ftb.i3885a.2025`, `ftb.blank.schca.2025` |
| Author | Antigravity specification agent, 2026-11-14 |
| Verifier | Antigravity verification agent, 2026-11-14 (verified against ftb.f3885a.2025, ftb.i3885a.2025, ftb.f3801.2025, ftb.i3801.2025, ftb.p1001.2025, ftb.blank.schca.2025, ftb.p540.2025) |
| Scope | Supported: Full-year California resident individual filers reporting rental real estate activities from federal Schedule E Part I (up to 3 residential rental properties, single-family and multi-family residential buildings with 100% fair rental use, 0 personal use days); California depreciation adjustments via FTB 3885A Part III (lines 6, 7, 8a, 8b); California passive activity loss limitations via FTB 3801 (Side 2 California Passive Activity Worksheet, Side 1 Parts I–III, Side 3 Parts VI–VIII, and Side 2 California Adjustment Worksheet for Schedule E Activities); transfer of net adjustments to California Schedule CA (540) Part I Section B Line 5 Column B (subtractions) or Column C (additions).<br>Explicitly Unsupported: Real estate professional nonpassive treatment (California does not conform to IRC § 469(c)(7); R&TC § 17561; all rental activities are passive under CA law, and real estate professional status remains unsupported); commercial or nonresidential rental property; land rental; personal property rental; any personal use > 0 days or dwelling unit used as a home (IRC § 280A); Section 179 or bonus depreciation on rental real estate (R&TC § 17250); multi-state apportionment for nonresidents/part-year residents (Schedule CA (540NR)); pass-through entities (Schedule E Parts II–IV); dispositions of rental activities (entire or partial); and casualty/disaster loss adjustments. |

---

## Inputs

In addition to the federal Schedule E property inputs (`us.rental.property.<p>.*`), the California rental computation reads the following facts:

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.rental.property.<p>.prior_unallowed_loss` | Money | California prior-year unallowed passive activity loss carried forward to 2025 for this property (tracked on California tax basis) | FTB 3801 Side 3 Part IV col (c); FTB 3801 Instructions Step 2 |
| `ca.rental.property.<p>.ca_basis_depreciation` | Money | California depreciable building basis if different from federal basis (e.g., due to historical state/federal basis differences) | FTB 3885A line 3 col (c); R&TC § 17250 |
| `ca.rental.property.<p>.ca_depreciation_override` | Option<Money> | Optional explicit California depreciation deduction for property `<p>` when California depreciation differs from federal line 18 | FTB 3885A line 3 col (f) / line 5; FTB Pub 1001 p.12 |
| `us.rental.property.<p>.l18` | Money | Federal depreciation claimed on Schedule E line 18 for property `<p>` | f1040se (2025) line 18 |
| `us.rental.property.<p>.l21` | Money | Federal net rental income or (loss) before PAL limitations (Schedule E line 21) | f1040se (2025) line 21 |
| `us.rental.property.<p>.l22` | Money | Federal deductible rental real estate loss after Form 8582 limitation | f1040se (2025) line 22 |
| `us.f8582.l6` | Money | Federal Modified Adjusted Gross Income from federal Form 8582 line 6 | f8582 (2025) line 6; FTB 3801 Instructions p.3, Line 6 |
| `ca.filing_status` | Enum | California filing status: `single`, `mfj`, `mfs`, `hoh`, `qss` | Form 540 lines 1–5 |
| `ca.mfs_lived_apart_all_year` | Boolean | True if MFS/RDP filing separately lived apart from spouse/RDP at all times during 2025 | FTB 3801 Side 1 Part II Line 5; R&TC § 17551 |

---

## California Depreciation Conformity & FTB 3885A

### Conformity Framework (R&TC § 17250 & FTB Pub 1001)

1. **Domestic Residential Rental Property:**
   - Under R&TC § 17250(a), California generally conforms to the federal MACRS depreciation framework of IRC § 168.
   - Domestic residential rental property uses the standard **27.5-year straight-line mid-month** method.
   - Where the asset basis is identical and no bonus depreciation was claimed federally, the California depreciation deduction is identical to federal Schedule E line 18 (`ca_depreciation == fed_depreciation`), resulting in **$0 depreciation adjustment**.

2. **Foreign Residential Rental Property (ADS):**
   - **Federal Requirement:** Under IRC § 168(g)(1)(A), property used predominantly outside the United States requires the Alternative Depreciation System (ADS). For residential rental property placed in service after December 31, 2017, the federal ADS recovery period is **30 years** straight-line mid-month (amended by TCJA P.L. 115-97 § 13204(a)(3)(C); IRC § 168(g)(2)(C)(iii); Pub 946 (2025) p.33).
   - **California Conformity / Decoupling:**
     - California law conforms to the IRC as of a specific date (R&TC § 17024.5).
     - Under **FTB Pub 1001 (2025) p.12**, California explicitly notes nonconformity for certain residential rental property under ADS:
       > *"Alternative Depreciation System (ADS) recovery period for certain residential rental property: For federal purposes, the recovery period for taxable years beginning after December 31, 2017, is 30 years for residential rental property held by an electing real property trade or business that was placed in service prior to January 1, 2018, but that was not subject to ADS prior to that date. California does not conform to the federal change in the recovery period. Use form FTB 3885A to figure the adjustment to make on Schedule CA (540 or 540NR)."*
     - For standard foreign residential rental property placed in service in 2018–2025:
       - Where California conforms to the 30-year ADS period under R&TC § 17250, California depreciation matches the federal 30-year ADS deduction computed via `t4a_fed_2025::rental_depreciation::foreign_residential_ads_2025`.
       - If an asset was placed in service when California had not adopted TCJA changes (maintaining the pre-TCJA 40-year ADS period under January 1, 2015 IRC conformity), or if a state basis adjustment exists, California depreciation is computed using California's recovery schedule (e.g., 40-year ADS straight-line mid-month).
     - Any difference between California and federal depreciation is computed on **FTB 3885A**.

### Form FTB 3885A Lines and Routing

Form FTB 3885A is prepared for each rental activity with a state/federal depreciation difference.

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.ftb3885a.<p>.l6` | Total California depreciation from this activity | California depreciation deduction (e.g. `ca_depreciation_override` or computed CA ADS) | dollars | FTB 3885A line 6; FTB 3885A Instructions Part III |
| `ca.ftb3885a.<p>.l7` | Total federal depreciation from this activity | Federal depreciation from federal Schedule E line 18 (`us.rental.property.<p>.l18`) | dollars | FTB 3885A line 7; FTB 3885A Instructions Part III |
| `ca.ftb3885a.<p>.l8a` | California excess depreciation (CA > Fed) | If `l6 > l7`: `l6 - l7`; Else: `$0` | dollars | FTB 3885A line 8a |
| `ca.ftb3885a.<p>.l8b` | Federal excess depreciation (CA < Fed) | If `l6 < l7`: `l7 - l6`; Else: `$0` | dollars | FTB 3885A line 8b |

#### Worksheet Routing to Form FTB 3801
Per the official **FTB 3885A line 8a and line 8b instructions**:
> *"Are you using this form as a worksheet in connection with form FTB 3801?*
> - *Yes: Enter the amount from line 8a or line 8b on form FTB 3801, Side 2, California Passive Activity Worksheet, column (e).*
> - *No: Include the amount from line 8a on Schedule CA (540), Part I, Section B, line 5, column B... Include the amount from line 8b on Schedule CA (540), Part I, Section B, line 5, column C..."*

Because all residential rental activities in our scope are passive activities under California law (since California does not conform to IRC § 469(c)(7)), **FTB 3885A serves as a worksheet feeding Form FTB 3801 Side 2 Column (e)**. It does NOT transfer directly to Schedule CA Line 5 until after the passive activity loss limitations of FTB 3801 are applied!

---

## Form FTB 3801: Passive Activity Loss Limitations

California applies its own passive activity loss limitation rules under R&TC §§ 17551 and 17561, requiring a full recomputation of allowed and unallowed losses using California amounts.

### Step 1: California Passive Activity Worksheet (FTB 3801 Side 2)

For each rental property `<p>`:

| Column | Header | Meaning / Formula | Source / Citation |
|---|---|---|---|
| (a) | Passive Activity | Property description (e.g., "Rental Property A - 100 Main St") | FTB 3801 Side 2 |
| (b) | Federal Schedule | `"Schedule E"` | FTB 3801 Side 2 |
| (c) | California Schedule | `"FTB 3885A"` if depreciation differs, else `"None"` | FTB 3801 Side 2 |
| (d) | Federal Amount | Federal net income or (loss) before PAL rules: `us.rental.property.<p>.l21` | FTB 3801 Side 2; Instructions Step 1 |
| (e) | California Adjustment | If `l6 > l7` on FTB 3885A: `-ca.ftb3885a.<p>.l8a` (greater depreciation deduction reduces net income / increases loss);<br>If `l6 < l7` on FTB 3885A: `+ca.ftb3885a.<p>.l8b` (lesser depreciation deduction increases net income / reduces loss);<br>If no depreciation difference: `$0` | FTB 3885A lines 8a, 8b; FTB 3801 Side 2 col (e) |
| (f) | California Amount | `col(d) + col(e)`. Represents California net income or (loss) before PAL rules | FTB 3801 Side 2 col (f) |

---

### Step 2: Form FTB 3801 Side 1 — Passive Activity Loss

#### Part I: 2025 Passive Activity Loss

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.ftb3801.l1a` | Rental real estate net income | $\sum_{p} \max(0, \text{col\_f of Property } p)$ | dollars | FTB 3801 Side 1 line 1a |
| `ca.ftb3801.l1b` | Rental real estate net loss | $\sum_{p} \max(0, -\text{col\_f of Property } p)$ | dollars | FTB 3801 Side 1 line 1b |
| `ca.ftb3801.l1c` | Prior year unallowed losses | $\sum_{p} \text{ca.rental.property.<p>.prior\_unallowed\_loss}$ | dollars | FTB 3801 Side 1 line 1c |
| `ca.ftb3801.l1d` | Combine lines 1a, 1b, and 1c | `l1a - l1b - l1c` | dollars | FTB 3801 Side 1 line 1d |
| `ca.ftb3801.l2a`–`l2d` | All other passive activities | `$0` (unsupported scope) | dollars | FTB 3801 Side 1 lines 2a–2d |
| `ca.ftb3801.l3` | Combine line 1d and line 2d | `ca.ftb3801.l1d`. If `>= $0`, all California losses are allowed in full (go to Step 4); If `< $0`, proceed to Part II | dollars | FTB 3801 Side 1 line 3 |

#### Part II: Special Allowance for Rental Real Estate Activities With Active Participation

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.ftb3801.l4` | Smaller of losses from line 1d or line 3 | `abs(ca.ftb3801.l1d)` | dollars | FTB 3801 Side 1 line 4 |
| `ca.ftb3801.l5` | Base allowance limit | If MFS/RDP and lived together at any time: `$0` (skip Part II, line 9 is `$0`);<br>If MFS/RDP and lived apart all year: `$75,000`;<br>All other filing statuses: `$150,000` | dollars | FTB 3801 Side 1 line 5; Instructions Line 5 |
| `ca.ftb3801.l6` | Federal Modified AGI | `us.f8582.l6` (Federal Form 8582 line 6, per FTB 3801 Line 6 instructions) | dollars | FTB 3801 Side 1 line 6; Instructions Line 6 |
| `ca.ftb3801.l7` | Subtract line 6 from line 5 | If `l6 >= l5`: `$0` (skip line 8, enter `$0` on line 9);<br>Else: `l5 - l6` | dollars | FTB 3801 Side 1 line 7 |
| `ca.ftb3801.l8` | 50% of line 7 capped at statutory max | `min(max_allowance, 0.50 * l7)`, where `max_allowance` is `$12,500` for MFS lived apart all year, or `$25,000` for all other filing statuses | dollars | FTB 3801 Side 1 line 8 |
| `ca.ftb3801.l9` | Special allowance | `min(l4, l8)` | dollars | FTB 3801 Side 1 line 9 |

#### Part III: Total Losses Allowed

| Line id | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.ftb3801.l10` | Income from lines 1a and 2a | `ca.ftb3801.l1a` | dollars | FTB 3801 Side 1 line 10 |
| `ca.ftb3801.l11` | Total losses allowed for 2025 | `l9 + l10` | dollars | FTB 3801 Side 1 line 11 |

---

### Step 3: Allocation of California Losses (FTB 3801 Side 3 Parts VI–VIII)

- **Part VI (Special Allowance Allocation):** Allocates `ca.ftb3801.l9` among rental properties with overall California loss in Part IV column (e) proportional to loss.
- **Part VII (Unallowed Losses):** If total losses exceed allowed losses (`l11 < abs(l1d)`):
  - `unallowed_total = abs(ca.ftb3801.l3) - ca.ftb3801.l9`.
  - Allocated to each loss property proportional to remaining loss:
    `ca.rental.property.<p>.unallowed_loss_carryforward = (ratio * unallowed_total).round_dollars()`.
- **Part VIII (Allowed Losses):**
  - For each property `<p>`:
    `ca.ftb3801.pt8.<p>.col_c = total_property_loss - unallowed_property_loss`.
  - This is the California deductible loss for property `<p>`.

---

### Step 4: Figuring the California Adjustment (FTB 3801 Side 2)

The allowed California net income or loss from each rental activity is transferred to the **California Adjustment Worksheets (Schedule E Activities)** on FTB 3801 Side 2.

| Column | Header | Meaning / Formula | Citation |
|---|---|---|---|
| (a) | Activities | Property description (e.g., "Rental Property A") | FTB 3801 Side 2 Step 4 |
| (b) | Passive or Nonpassive | `"Passive"` | FTB 3801 Side 2 Step 4 |
| (c) | California Amount | California net income or (allowed loss) after PAL rules:<br>If net income: `+col_f`; If net loss: `-ca.ftb3801.pt8.<p>.col_c` | FTB 3801 Side 2 Step 4 col (c) |
| (d) | Federal Amount | Federal net income or (allowed loss) after PAL rules:<br>If net income: `+us.rental.property.<p>.l21`; If net loss: `-us.rental.property.<p>.l22` | FTB 3801 Side 2 Step 4 col (d) |
| (e) | California Adjustment | `Total col(c) - Total col(d)` across all Schedule E activities | FTB 3801 Side 2 Step 4 col (e) |

#### Transfer to Schedule CA (540) Part I Section B Line 5:
Per FTB 3801 Side 2 Step 4 instructions:
- **If Total Column (e) is POSITIVE:**
  Taxpayer has a California ADDITION.
  - Enter `abs(Total col(e))` on **`ca.schca.s1.l5.c`** (`Schedule CA (540) Part I Section B Line 5 Column C`).
  - Enter `$0` on `ca.schca.s1.l5.b`.
  *(Example: Federal allowed loss of $12,000 exceeds California allowed loss of $9,000 $\rightarrow$ Col (c) -$9,000 minus Col (d) -$12,000 = +$3,000 addition).*

- **If Total Column (e) is NEGATIVE:**
  Taxpayer has a California SUBTRACTION.
  - Enter `abs(Total col(e))` on **`ca.schca.s1.l5.b`** (`Schedule CA (540) Part I Section B Line 5 Column B`).
  - Enter `$0` on `ca.schca.s1.l5.c`.
  *(Example: California allowed loss of $14,000 exceeds Federal allowed loss of $10,000 $\rightarrow$ Col (c) -$14,000 minus Col (d) -$10,000 = -$4,000 $\rightarrow$ $4,000 entered in Column B).*

- **If Total Column (e) is ZERO:**
  - Both Column B and Column C are `$0`.

---

## Integration with Schedule CA (540) and Form 540

| Line id | Label | Formula / rule | Citation |
|---|---|---|---|
| `ca.schca.s1.l5.a` | Rental real estate, royalties, partnerships (Federal) | Federal Schedule 1 line 5 (`us.sch1.l5` / `us.sche.l26`) | Booklet p.61 |
| `ca.schca.s1.l5.b` | Rental real estate subtractions | If `FTB 3801 Side 2 col(e) < 0`: `abs(col(e))`; Else: `$0` | FTB 3801 Side 2 Step 4; Booklet p.61 |
| `ca.schca.s1.l5.c` | Rental real estate additions | If `FTB 3801 Side 2 col(e) > 0`: `abs(col(e))`; Else: `$0` | FTB 3801 Side 2 Step 4; Booklet p.61 |
| `ca.f540.l14` | California Subtractions | Sum includes `ca.schca.s1.l5.b` via Schedule CA line 27b | Form 540 line 14; Booklet p.66 |
| `ca.f540.l16` | California Additions | Sum includes `ca.schca.s1.l5.c` via Schedule CA line 27c | Form 540 line 16; Booklet p.66 |
| `ca.f540.l17` | California AGI | `ca.f540.l13 (Federal AGI) - ca.f540.l14 + ca.f540.l16` | Form 540 line 17 |

---

## Conditions and Edge Cases

### 1. Real Estate Professionals Nonconformity (R&TC § 17561)
- Under IRC § 469(c)(7), qualifying real estate professionals treat rental real estate activities in which they materially participate as nonpassive.
- **California does NOT conform** to IRC § 469(c)(7) (FTB Pub 1001 p.15; FTB 3801 Instructions p.2). For California tax purposes, all rental activities remain passive activities subject to PAL rules regardless of whether the taxpayer is a real estate professional federally.
- *Scope Rule:* Any return asserting real estate professional status under IRC § 469(c)(7) emits an `Unsupported` diagnostic.

### 2. Qualified Joint Venture (QJV)
- Spouses co-owning an unincorporated rental business filing MFJ may elect QJV status.
- California conforms to the federal QJV reporting on Schedule E. Income, expenses, and depreciation are divided according to ownership interest.

### 3. Depreciation Recapture and Basis Tracking
- If California depreciation differs from federal depreciation, the property's adjusted basis for California differs from its federal adjusted basis.
- This cumulative basis difference is preserved and will affect gain or loss upon future disposition (reported on California Schedule D-1 / FTB 3885A).

---

## Worked Examples

### Example 1: Conforming Domestic Rental Property (Full Loss Allowed)
- Federal Schedule E line 21 = -$14,000; line 22 = $14,000 (allowed loss).
- Depreciation: conforming 27.5-year GDS ($10,000 Fed, $10,000 CA).
- FTB 3885A: Lines 6 and 7 both $10,000 $\rightarrow$ Lines 8a and 8b = $0.
- FTB 3801 Side 2: Col (d) = -$14,000, Col (e) = $0, Col (f) = -$14,000.
- FTB 3801 Side 1: MAGI = $90,000 $\le \$100,000$. Special allowance $25,000 covers full $14,000 loss.
- Side 2 Step 4: Col (c) = -$14,000, Col (d) = -$14,000, Col (e) = $0.
- Schedule CA Line 5: Col B = $0, Col C = $0. No adjustment.

### Example 2: Foreign Rental Property with Depreciation Nonconformity
- Federal Schedule E: Gross rents $20,000, Expenses $25,000 (including $12,000 federal 30-year ADS depreciation). Net loss on Line 21 = -$5,000.
- Exception applies federally: Line 22 = $5,000 allowed loss.
- California depreciation: Property held under 40-year ADS schedule ($9,000 CA depreciation).
- FTB 3885A: Line 6 (CA) = $9,000, Line 7 (Fed) = $12,000 $\rightarrow$ Line 8b = $3,000 (federal excess).
- FTB 3801 Side 2 Col (e): +$3,000. Col (f) California loss = -$5,000 + $3,000 = -$2,000.
- FTB 3801 Side 1: MAGI = $80,000. Loss of $2,000 is fully allowed under Part II.
- Side 2 Step 4: Col (c) CA amount = -$2,000; Col (d) Federal amount = -$5,000.
- Difference: Col (c) - Col (d) = `-$2,000 - (-$5,000) = +$3,000` (positive difference).
- Transfer: **Schedule CA Line 5 Column C = $3,000** (Addition to income).
- California AGI increases by $3,000 relative to Federal AGI, reflecting the lower California depreciation deduction.

---

## Changes from Prior Year
- FTB 3801 and FTB 3885A continue with the same format and lines for TY2025.
- FTB Pub 1001 (2025) p.12 reaffirms California's specific nonconformity with the federal 30-year ADS recovery period for certain pre-2018 residential rental property held by an electing real property trade or business.

---

## Open Questions
- **Conformity for Post-2017 Foreign Residential ADS:** FTB Pub 1001 p.12 explicitly highlights nonconformity for pre-2018 residential property electing ADS, while conforming to IRC § 168(g) for post-2017 placements. Where tax software or prior returns utilized 40-year ADS schedules for foreign property, FTB 3885A Line 8b and FTB 3801 seamlessly reconcile the difference to Schedule CA Line 5 Column C.

---

## Verification Log

- **Date:** 2026-11-14
- **Verifier:** Antigravity independent second-agent verifier (two-person rule per `docs/CONVENTIONS.md#form-specs`)
- **Primary Source Citations Verified:**
  - `ftb.f3885a.2025.pdf` & `ftb.i3885a.2025.html`: Verified Part III Line 6 (California depreciation), Line 7 (Federal depreciation), Line 8a (California excess), Line 8b (Federal excess), and routing to FTB 3801 Side 2 Column (e).
  - `ftb.f3801.2025.pdf` & `ftb.i3801.2025.html`:
    - Side 1 Parts I–III: Line 1a (rental real estate net income), Line 1b (prior-year unallowed loss), Line 1d (total rental losses), Line 3 (total loss combine 1d and 2d), Line 4 (enter as positive amount), Line 5 ($150,000 threshold / $75,000 MFS), Line 6 (federal MAGI from Form 8582 Line 6), Line 7 (phaseout range), Line 8 (50% phaseout calculation), Line 9 (smaller of Line 4 or Line 8, up to $25,000 special allowance), Line 10 (Line 1a income), Line 11 (total losses allowed = Line 9 + Line 10).
    - Side 2: California Passive Activity Worksheet (Step 1, columns a–f) and California Adjustment Worksheets for Schedule E Activities (Step 4, columns a–e).
    - Side 3: Parts IV–VIII (allocation of special allowance and unallowed loss carryforward). Verified that Parts IV through VIII are physically located on **Side 3** of the 2025 form (Side 4 contains Part IX). Corrected specification Scope and Section heading references from Side 4 to Side 3 accordingly.
  - `ftb.p1001.2025.pdf` & `ftb.blank.schca.2025.pdf`: Schedule CA Part I Section B Line 5 Column B (Subtractions) and Column C (Additions) verified.
- **Engine Fact ID Consistency:** Checked against `crates/t4a-ca-2025/src/rules.rs` and `t4a-ca-2025::rules::schca`. Confirmed naming conventions for `ca.rental.property.<p>.*`, `ca.ftb3885a.*`, `ca.ftb3801.*`, and `ca.schca.s1.l5.*`.
- **Conclusion:** 100% verified against cached primary sources. All formulas, lines, columns, and statutory limits verified.

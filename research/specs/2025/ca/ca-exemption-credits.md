# California Exemption Credits and AGI Phase-Out — TY2025

| | |
|---|---|
| Form | `ca-exemption-credits` |
| Sources | `ftb.p540.2025`, `ftb.blank.f540.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | Personal, blind, senior and dependent exemption amounts and federal-AGI ceiling-step phaseout, excluding claimable persons from personal/blind/senior counts; spouse blind/senior counts only on joint returns. Unsupported: 540NR proration, FTB3568 and unusual claimable-QSS exceptions. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | Form 540 lines 1–5; FTB 540 Booklet p.4–5 |
| `ca.taxpayer.can_be_claimed_as_dependent` | Boolean | Taxpayer can be claimed as dependent on another return | Form 540 line 6; FTB 540 Booklet p.11 |
| `ca.spouse.can_be_claimed_as_dependent` | Boolean | Spouse/RDP can be claimed as dependent on another return | Form 540 line 6; FTB 540 Booklet p.11 |
| `ca.taxpayer.is_blind` | Boolean | Taxpayer is visually impaired on Dec 31, 2025 | Form 540 line 8; FTB 540 Booklet p.11 |
| `ca.spouse.is_blind` | Boolean | Spouse/RDP is visually impaired on Dec 31, 2025 | Form 540 line 8; FTB 540 Booklet p.11 |
| `ca.taxpayer.is_senior` | Boolean | Taxpayer 65 or older on Dec 31, 2025 (born before Jan 2, 1961) | Form 540 line 9; FTB 540 Booklet p.11 |
| `ca.spouse.is_senior` | Boolean | Spouse/RDP 65 or older on Dec 31, 2025 (born before Jan 2, 1961) | Form 540 line 9; FTB 540 Booklet p.11 |
| `ca.dependents.count` | Integer | Number of qualifying dependents claimed | Form 540 line 10; FTB 540 Booklet p.11 |
| `ca.f540.l13` | Money | Federal adjusted gross income (AGI) | Form 540 line 13; FTB 540 Booklet p.12 |

## Lines

### 1. Form 540 Lines 7 through 11 (Exemptions)

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.f540.l6` | Can be claimed as dependent checkbox | True if taxpayer (or spouse if joint) can be claimed as dependent | boolean | Form 540 line 6; FTB 540 Booklet p.11 |
| `ca.f540.l7.count` | Personal exemptions count | If `l6`: 0 (or 1 if joint and one spouse cannot be claimed); Else if `single`, `mfs`, or `hoh`: 1; Else if `mfj` or `qss`: 2 | integer | Form 540 line 7; FTB 540 Booklet p.11 |
| `ca.f540.l7` | Personal exemption amount | `ca.f540.l7.count` $\times \$153$ | whole dollars | Form 540 line 7; FTB 540 Booklet p.11 |
| `ca.f540.l8.count` | Blind exemptions count | Number of blind individuals (taxpayer + spouse, up to 2) | integer | Form 540 line 8; FTB 540 Booklet p.11 |
| `ca.f540.l8` | Blind exemption amount | `ca.f540.l8.count` $\times \$153$ | whole dollars | Form 540 line 8; FTB 540 Booklet p.11 |
| `ca.f540.l9.count` | Senior exemptions count | Number of individuals age 65+ (taxpayer + spouse, up to 2) | integer | Form 540 line 9; FTB 540 Booklet p.11 |
| `ca.f540.l9` | Senior exemption amount | `ca.f540.l9.count` $\times \$153$ | whole dollars | Form 540 line 9; FTB 540 Booklet p.11 |
| `ca.f540.l10.count`| Dependent exemptions count | `ca.dependents.count` | integer | Form 540 line 10; FTB 540 Booklet p.11 |
| `ca.f540.l10` | Dependent exemption amount | `ca.f540.l10.count` $\times \$475$ | whole dollars | Form 540 line 10; FTB 540 Booklet p.11 |
| `ca.f540.l11` | Total exemption amount | `ca.f540.l7` + `ca.f540.l8` + `ca.f540.l9` + `ca.f540.l10` | whole dollars | Form 540 line 11; FTB 540 Booklet p.11 |

### 2. AGI Limitation Worksheet (FTB 540 Booklet p.14)
If federal AGI on line 13 exceeds the threshold for the taxpayer's filing status, complete this worksheet:
- **Threshold**:
  - Single or Married/RDP filing separately: **$252,203**
  - Head of household: **$378,310**
  - Married/RDP filing jointly or Qualifying surviving spouse/RDP: **$504,411**

| Worksheet Line | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.f540.ws.exemption.la` | Federal AGI | `ca.f540.l13` | dollars | FTB 540 Booklet p.14, Line a |
| `ca.f540.ws.exemption.lb` | Filing status threshold | Single/MFS: $252,203; HOH: $378,310; MFJ/QSS: $504,411 | dollars | FTB 540 Booklet p.14, Line b |
| `ca.f540.ws.exemption.lc` | Excess AGI | `la` - `lb` (if $\le 0$, stop; full credit allowed) | dollars | FTB 540 Booklet p.14, Line c |
| `ca.f540.ws.exemption.ld` | Number of steps | `ceil(lc / $2,500)` (or `ceil(lc / $1,250)` if `mfs`) | integer | FTB 540 Booklet p.14, Line d |
| `ca.f540.ws.exemption.le` | Reduction per exemption | `ld` $\times \$6$ | dollars | FTB 540 Booklet p.14, Line e |
| `ca.f540.ws.exemption.lf` | Personal/Blind/Senior count | `ca.f540.l7.count` + `ca.f540.l8.count` + `ca.f540.l9.count` | integer | FTB 540 Booklet p.14, Line f |
| `ca.f540.ws.exemption.lg` | Reduction for lines 7, 8, 9 | `le` $\times$ `lf` | dollars | FTB 540 Booklet p.14, Line g |
| `ca.f540.ws.exemption.lh` | Total dollar amount lines 7, 8, 9 | `ca.f540.l7` + `ca.f540.l8` + `ca.f540.l9` | dollars | FTB 540 Booklet p.14, Line h |
| `ca.f540.ws.exemption.li` | Net lines 7, 8, 9 credit | $\max(0, \text{lh} - \text{lg})$ | dollars | FTB 540 Booklet p.14, Line i |
| `ca.f540.ws.exemption.lj` | Dependent count | `ca.f540.l10.count` | integer | FTB 540 Booklet p.14, Line j |
| `ca.f540.ws.exemption.lk` | Reduction for line 10 | `le` $\times$ `lj` | dollars | FTB 540 Booklet p.14, Line k |
| `ca.f540.ws.exemption.ll` | Total dollar amount line 10 | `ca.f540.l10` | dollars | FTB 540 Booklet p.14, Line l |
| `ca.f540.ws.exemption.lm` | Net line 10 credit | $\max(0, \text{ll} - \text{lk})$ | dollars | FTB 540 Booklet p.14, Line m |
| `ca.f540.l32` | Allowable exemption credits | If `ca.f540.l13 <= threshold`: `ca.f540.l11`; Else: `li` + `lm` | whole dollars | Form 540 line 32; FTB 540 Booklet p.14 |

## Conditions and edge cases

1. **Rounding of Steps (Line d)**: The instructions explicitly state: *"Divide line c by $2,500 ($1,250 if married/RDP filing separately). If the result is not a whole number, round it to the next higher whole number."* (Ceiling function).
2. **Floor at Zero**: Lines i and m cannot be less than zero. If the reduction exceeds the credit, enter -0-.
3. **MFS Rules**: A taxpayer filing MFS has a step divisor of $1,250 instead of $2,500.
4. **Nonrefundable**: Line 33 computes $\max(0, \text{Line 31} - \text{Line 32})$. Exemption credits cannot reduce tax below zero and cannot create a refund.

## Worked examples (become tests)

### Example 1: Full Exemption Credits (Under Threshold)
- **Filing status**: Married/RDP filing jointly (`mfj`)
- **Taxpayer age 66, spouse age 64, not blind**
- **Dependents**: 2 children
- **Federal AGI (`ca.f540.l13`)**: $150,000 (well below $504,411)
- **Line 7 (Personal)**: $2 \times \$153 = \$306$
- **Line 8 (Blind)**: $0 \times \$153 = \$0$
- **Line 9 (Senior)**: $1 \times \$153 = \$153$
- **Line 10 (Dependents)**: $2 \times \$475 = \$950$
- **Line 11**: $\$306 + \$0 + \$153 + \$950 = \$1,409$.
- **Line 32**: $1,409 (no phase-out).

### Example 2: Partial Phase-Out (Single, High AGI)
- **Filing status**: Single (`single`)
- **Age 40, not blind, no dependents**
- **Federal AGI (`ca.f540.l13`)**: $260,000 (exceeds $252,203)
- **Line 7**: $1 \times \$153 = \$153$.
- **Worksheet line c (Excess)**: $\$260,000 - \$252,203 = \$7,797$.
- **Line d (Steps)**: $\$7,797 / 2,500 = 3.1188 \rightarrow 4$ steps (rounded up to next whole number).
- **Line e (Reduction per exemption)**: $4 \times \$6 = \$24$.
- **Line g (Reduction for line 7)**: $1 \times \$24 = \$24$.
- **Line i**: $\$153 - \$24 = \$129$.
- **Line 32**: $129.

## Changes from prior year

- Credit amounts indexed: Personal, Blind, and Senior increased from $149 to $153; Dependent increased from $461 to $475.
- Phase-out thresholds increased by 3.0%: Single/MFS from $244,857 to $252,203; MFJ/QSS from $489,719 to $504,411; HOH from $367,291 to $378,310.

## Open questions

- Verification corrections and supported boundary: Verified cached ftb.p540.2025 pp.12,14 and blank Form540. Corrected blind and senior counts: exclude persons claimable by another taxpayer, and include spouse only on a joint return. January 1, 1961 birth qualifies for senior credit. Phaseout uses FEDERAL AGI and ceiling $2,500/$1,250 steps, $6 per exemption, with separate zero floors for personal/blind/senior versus dependent credits. TY2025 amounts and thresholds independently matched. Examples are synthetic arithmetic regression tests. Alternative dependent identification FTB3568 and special QSS/claimable exceptions remain unsupported.

# California Behavioral Health Services Tax (Mental Health Services Tax) — TY2025

| | |
|---|---|
| Form | `ca-mental-health-tax` |
| Sources | `ftb.p540.2025`, `ftb.blank.f540.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | Full-year resident 1% Behavioral Health Services Tax on taxable income above $1,000,000, after nonrefundable credits. AMT and estimated-tax penalties are separate calculations. No 540NR. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.f540.l19` | Money | California taxable income | Form 540 line 19; FTB 540 Booklet p.13 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.mental_health.excess` | Taxable income over $1,000,000 | $\max(0, \text{ca.f540.l19} - \$1,000,000)$ | dollars | FTB 540 Booklet (2025) p.16, Line 62 |
| `ca.f540.l62` | Behavioral Health Services Tax | `ca.mental_health.excess` $\times 1\%$ (0.01) | whole dollars | Form 540 line 62; FTB 540 Booklet p.16 |

## Computation Steps (FTB 540 Booklet p.16, Line 62 Instructions)
If taxable income on Form 540 line 19 is more than $1,000,000, compute the tax as follows:
1. Taxable income from Form 540, line 19.
2. Less: $(\$1,000,000)$.
3. Subtotal (Line 1 minus Line 2).
4. Tax rate: 1% (.01).
5. Behavioral Health Services Tax: Multiply Line 3 by Line 4. Enter here and on Form 540, line 62.

## Conditions and edge cases

1. **Threshold**: Exactly **$1,000,000** of California taxable income (Form 540 line 19). Taxable income of $1,000,000 or less results in $0 tax.
2. **Not Subject to Credits**: The Behavioral Health Services Tax is added on Form 540 line 62 under "Other Taxes" after special credits are subtracted on line 48. Credits cannot reduce this tax.
3. **Combined Top Marginal Rate**: When combined with the top California bracket of 12.30% (for taxable income over $742,953 single / $1,485,906 joint), the effective top marginal tax rate in California is **13.30%**.
4. **Estimated Tax Payments**: Taxpayers with California AGI $\ge \$1,000,000$ ($500,000 MFS) cannot use the 100%/110% prior-year safe harbor for estimated tax; they must pay 90% of their current-year tax (Form FTB 5805 Side 1).

## Worked examples (become tests)

### Example 1: Taxable Income $1,500,000
- **Taxable income (`ca.f540.l19`)**: $1,500,000
- **Line 1**: $1,500,000
- **Line 2**: $1,000,000
- **Line 3 (Subtotal)**: $500,000
- **Line 4**: 1% (0.01)
- **Line 5 (Tax)**: $\$500,000 \times 0.01 = \mathbf{\$5,000}$.
- **Expected line 62**: $5,000.

### Example 2: Taxable Income $950,000
- **Taxable income (`ca.f540.l19`)**: $950,000
- **Excess over $1,000,000**: $0.
- **Expected line 62**: $0.

## Changes from prior year

- Form label updated from "Mental Health Services Tax" to "Behavioral Health Services Tax" reflecting Proposition 1 (March 2024 ballot measure, effective for 2025). The statutory 1% rate and $1,000,000 threshold under R&TC §17043 remain unchanged.

## Open questions

- Verification corrections and supported boundary: Verified cached ftb.p540.2025 p.16 line62 and blank Form540: 1% on taxable income over $1,000,000, added after nonrefundable credits. Spec examples are synthetic. Tests cover threshold and $1,500,000 taxable income. Statutory background R&TC17043 not independently statute-verified; operative authority is registered FTB instruction. ScheduleP AMT is a separate computation and cannot be assumed zero merely because income is wage income.

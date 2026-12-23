# California Use Tax — TY2025

| | |
|---|---|
| Form | `ca-use-tax` |
| Sources | `ftb.p540.2025`, `ftb.blank.f540.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | Lookup table and worksheet using verified locality rate, actual taxable purchase total, optional small-item estimate and capped other-state credit. Unsupported: excluded registered-business/vehicle/vessel/aircraft/mobile-home items, automated foreign-traveler exemption and item allocation; normalized purchase totals must already reflect those rules. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.f540.l17` | Money | California adjusted gross income (AGI) | Form 540 line 17; FTB 540 Booklet p.12 |
| `ca.use_tax.method` | Enum | `none`, `lookup_table`, `worksheet` | FTB 540 Booklet p.17–18 |
| `ca.use_tax.paid_directly_to_cdtfa`| Boolean | Paid use tax directly to CDTFA or owe no use tax | Form 540 line 91 checkbox |
| `ca.use_tax.purchases_under_1000` | Boolean | Non-business items purchased for less than $1,000 each | FTB 540 Booklet p.18 |
| `ca.use_tax.purchases_1000_or_more`| Money | Total purchases of items costing $1,000 or more | FTB 540 Booklet p.18, Worksheet line 1 |
| `ca.use_tax.local_rate` | Rate | Local California sales and use tax rate (from CDTFA) | FTB 540 Booklet p.18, Worksheet line 2 |
| `ca.use_tax.other_state_tax_paid` | Money | Sales or use tax paid to another state on line 1 purchases | FTB 540 Booklet p.18, Worksheet line 6 |

## Computation Methods

### 1. Mandatory Entry Requirement
Taxpayers are required to enter a number on Form 540 line 91. If the amount due is zero, the taxpayer must check the applicable box indicating that either they owe no use tax, or they paid their use tax directly to the California Department of Tax and Fee Administration (CDTFA).

### 2. Method A: Estimated Use Tax Lookup Table (FTB 540 Booklet p.18)
Available for non-business purchases where individual items cost **less than $1,000 each**:

| California AGI Range (Line 17) | Estimated Use Tax Liability |
|---|---|
| Less Than $10,000 | $1 |
| $10,000 to $19,999 | $1 |
| $20,000 to $29,999 | $2 |
| $30,000 to $39,999 | $3 |
| $40,000 to $49,999 | $4 |
| $50,000 to $59,999 | $5 |
| $60,000 to $69,999 | $6 |
| $70,000 to $79,999 | $7 |
| $80,000 to $89,999 | $8 |
| $90,000 to $99,999 | $9 |
| $100,000 to $124,999 | $11 |
| $125,000 to $149,999 | $14 |
| $150,000 to $174,999 | $16 |
| $175,000 to $199,999 | $19 |
| More than $199,999 | Multiply California AGI by 0.010% ($\times 0.0001$) |

### 3. Method B: Use Tax Worksheet (FTB 540 Booklet p.18)
Required for purchases of $1,000 or more, or business purchases:
1. **Line 1**: Enter out-of-state purchases of items of $1,000 or more (plus any items under $1,000 not estimated via lookup table). Foreign traveler exemption: goods listed on US Customs declaration receive an $800 per-person exemption if hand-carried.
2. **Line 2**: Enter applicable sales and use tax rate for the California locality where property is used (typically 7.25% to 10.75%).
3. **Line 3**: Multiply Line 1 by Line 2.
4. **Line 4**: Enter lookup table amount for items under $1,000 (if estimating).
5. **Line 5**: Add Line 3 and Line 4.
6. **Line 6**: Enter sales/use tax paid to another state on Line 1 purchases (capped at California tax on that item).
7. **Line 7**: Total use tax due = $\max(0, \text{Line 5} - \text{Line 6})$.

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.f540.l91.no_tax_checkbox` | No use tax / paid directly checkbox | True if zero tax owed or paid directly to CDTFA | boolean | Form 540 line 91; FTB 540 Booklet p.17 |
| `ca.f540.l91` | Use tax | If `method == none`: $0; Else if `method == lookup_table`: lookup in table; Else: Worksheet line 7 | whole dollars | Form 540 line 91; FTB 540 Booklet p.18 |

## Conditions and edge cases

1. **Items Excluded from Income Tax Return**: Cannot report use tax on Form 540 for vehicles, vessels, aircraft, mobile homes, or commercial coaches (must be registered with DMV/CDTFA).
2. **Married Filing Separately**: MFS spouses may each report one-half of the use tax due or one spouse may report the entire amount.
3. **Payments Balance (Line 93 vs Line 94)**: On Form 540 Side 3, Use Tax (line 91) is offset against Total Payments (line 78):
   - If line 78 > line 91: enter difference on line 93 (Payments balance).
   - If line 91 > line 78: enter difference on line 94 (Use Tax balance).

## Worked examples (become tests)

### Example 1: Lookup Table ($65,000 CA AGI)
- **California AGI (`ca.f540.l17`)**: $65,000
- **Range in Lookup Table**: $60,000 to $69,999.
- **Estimated Use Tax**: **$6**.
- **Expected line 91**: $6.

### Example 2: Lookup Table Over $199,999 ($350,000 CA AGI)
- **California AGI (`ca.f540.l17`)**: $350,000
- **Computation**: $\$350,000 \times 0.0001 = \$35.00$.
- **Expected line 91**: $35.

### Example 3: Worksheet Method (Computer Purchase of $2,000 at 9.25% Tax Rate)
- **Purchases of $1,000 or more**: $2,000
- **Local tax rate**: 9.25% (0.0925)
- **Tax on line 1 purchases**: $\$2,000 \times 0.0925 = \$185.00$.
- **Lookup table amount on under-$1,000 items**: $0.
- **Out-of-state tax paid**: $0.
- **Line 7 (Total use tax due)**: **$185**.
- **Expected line 91**: $185.

## Changes from prior year

- None. Table amounts and 0.010% rate remain fixed under R&TC §6225.

## Open questions

- Verification corrections and supported boundary: Verified cached ftb.p540.2025 pp.17-18, including all lookup table rows and three purchase-method examples. Corrected credit for tax paid elsewhere: capped by CA tax on the actual purchases, never offsets the lookup-table estimate for other items. Negative/zero AGI belongs in the less-than-$10,000 row ($1), not automatically zero, when lookup is elected. Worksheet supports verified locality rate and actual-purchase tax plus optional small-item lookup. Supplied excluded vehicles/vessels/aircraft/registered-business items emit unsupported. Foreign-traveler exemption and individual item other-state-credit allocations require separately verified input totals; automatic per-item/import computation is unsupported. R&TC6225 not independently statute-verified; operative authority is cached FTB instruction.

- Final review: nonzero W-2 box 17 without a state identifier is unsupported.
  Untaxed purchases contradicting use-tax method none, negative purchase/credit amounts,
  and invalid locality percentages produce errors.

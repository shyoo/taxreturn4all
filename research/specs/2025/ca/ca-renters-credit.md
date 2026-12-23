# California Nonrefundable Renter's Credit — TY2025

| | |
|---|---|
| Form | `ca-renters-credit` |
| Sources | `ftb.p540.2025`, `ftb.blank.f540.2025` |
| Author | Antigravity, 2026-10-21 |
| Verifier | Codex (second agent), 2026-10-22; cached FTB computation instructions checked; boundaries below |
| Scope | Ordinary full-year resident renter qualification, inclusive AGI limits, standard status amounts, confirmed shared-rental MFS full-credit election and spouse-homeowner/living-apart exception. No 540NR. Identity/rental record fields are retained outside computation. |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `ca.filing_status` | Enum | `single`, `mfj`, `mfs`, `hoh`, `qss` | Form 540 lines 1–5; FTB 540 Booklet p.4–5 |
| `ca.f540.l17` | Money | California adjusted gross income (AGI) | Form 540 line 17; FTB 540 Booklet p.12 |
| `ca.renters.is_full_year_resident` | Boolean | Taxpayer was a CA resident for the entire year 2025 | FTB 540 Booklet p.25, Q1 |
| `ca.renters.paid_rent_half_year` | Boolean | Paid rent for at least half of 2025 on CA principal residence | FTB 540 Booklet p.25, Q3 |
| `ca.renters.lived_with_claiming_person` | Boolean | If claimed as dependent, lived in home of person claiming for > 1/2 year | FTB 540 Booklet p.25, Q4–5 |
| `ca.renters.property_tax_exempt` | Boolean | Rented property was exempt from property taxes without possessory interest tax | FTB 540 Booklet p.25, Q6 |
| `ca.renters.claimed_homeowners_exemption` | Boolean | Taxpayer (or spouse) claimed homeowner's property tax exemption in 2025 | FTB 540 Booklet p.25, Q7 |
| `ca.renters.mfs_lived_together` | Boolean | If MFS, lived in same rental residence as spouse all year | FTB 540 Booklet p.26, Q11 |
| `ca.renters.mfs_claim_full` | Boolean | If MFS and lived together, electing to take the full $120 credit | FTB 540 Booklet p.26, Q11 |
| `ca.renters.landlord_name` | String | Name of landlord or person to whom rent was paid | FTB 540 Booklet p.26 |
| `ca.renters.landlord_address` | String | Street address, city, state, ZIP of landlord | FTB 540 Booklet p.26 |
| `ca.renters.rental_address` | String | Street address, city, state, ZIP of rental property | FTB 540 Booklet p.26 |
| `ca.renters.dates_rented` | String | Dates rented in 2025 (from / to) | FTB 540 Booklet p.26 |

## Eligibility and Credit Determination

### 1. California AGI Limit (FTB 540 Booklet p.25, Q2)
- **Single or Married/RDP filing separately**: California AGI on line 17 must be **$53,994 or less**.
- **Married/RDP filing jointly, Head of household, or Qualifying surviving spouse/RDP**: California AGI on line 17 must be **$107,988 or less**.

### 2. Qualification Checklist
Taxpayer qualifies if:
1. `ca.renters.is_full_year_resident == true`
2. `ca.f540.l17 <= AGI limit`
3. `ca.renters.paid_rent_half_year == true`
4. `ca.renters.lived_with_claiming_person == false`
5. `ca.renters.property_tax_exempt == false`
6. `ca.renters.claimed_homeowners_exemption == false` (or spouses lived apart all year)

### 3. Credit Amount (FTB 540 Booklet p.26, Q11)
- **Single**: **$60**
- **Head of household or Qualifying surviving spouse/RDP**: **$120**
- **Married/RDP filing jointly**: **$120** (or $60 if one spouse claimed homeowner's property tax exemption and spouses lived apart for the entire year)
- **Married/RDP filing separately**:
  - If spouses lived apart the entire year: **$60** each.
  - If spouses lived in the same rental property: one spouse may claim **$120** (with spouse claiming $0), or each spouse claims **$60**.

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `ca.renters.eligible` | Eligible for renter's credit | `is_full_year_resident` and (`l17 <= agi_limit`) and `paid_rent_half_year` and `!lived_with_claiming_person` and `!property_tax_exempt` and `!claimed_homeowners_exemption` | boolean | FTB 540 Booklet (2025) p.25 |
| `ca.f540.l46` | Nonrefundable Renter's Credit | If `!eligible`: $0; Else if `single`: $60; Else if `mfj` or `hoh` or `qss`: $120; Else if `mfs`: If `mfs_claim_full`: $120, Else: $60 | whole dollars | Form 540 line 46; FTB 540 Booklet p.25–26 |

## Conditions and edge cases

1. **Nonrefundable**: Renter's credit is a nonrefundable special credit that enters line 46 and is added into line 47 (Total Credits). It reduces tax on line 35, but line 48 cannot be reduced below zero ($\max(0, \text{line 35} - \text{line 47})$). Any excess credit cannot be carried forward and does not result in a refund.
2. **Exempt Property**: No credit is allowed if the rental property was exempt from property taxes (e.g. government housing, college dorms, church parsonages), unless possessory interest taxes were paid by the tenant or landlord.
3. **Record Keeping**: The Qualification Record (p.25–26) is kept with taxpayer records and not mailed, but landlord name, rental address, and rental dates must be retained.

## Worked examples (become tests)

### Example 1: Single Renter Under Limit
- **Filing status**: Single (`single`)
- **California AGI (`ca.f540.l17`)**: $42,000 (below $53,994 limit)
- **Paid rent full year in San Francisco, CA**
- **Homeowner exemption**: None
- **Allowable Credit**: **$60** on Form 540 line 46.

### Example 2: Married Filing Jointly Over Limit
- **Filing status**: Married/RDP filing jointly (`mfj`)
- **California AGI (`ca.f540.l17`)**: $115,000 (exceeds $107,988 limit)
- **Allowable Credit**: **$0** (ineligible due to AGI).

## Changes from prior year

- AGI limits indexed upward by 3.0%:
  - Single / MFS increased from $52,421 to $53,994.
  - MFJ / HOH / QSS increased from $104,842 to $107,988.
- Credit amounts remain fixed by statute ($60 single, $120 joint).

## Open questions

- Verification corrections and supported boundary: Verified cached ftb.p540.2025 pp.25-26 qualification record. Corrected full $120 MFS election: shared rental, BOTH spouses qualify, and other spouse claims zero are required. Spouse homeowner exemption exception requires living apart all year; MFJ amount then $60. Standard single credit $60 with inclusive AGI $53,994 edge, joint/HOH/QSS $120 with inclusive $107,988 edge. Names and rental addresses are recordkeeping/PDF fields, not computation facts. R&TC17053.5 not independently statute-verified; registered FTB qualification record supplies operative authority. Synthetic examples distinguished from FTB examples.

# Foreign residential rental ADS depreciation helper — TY2025

| | |
|---|---|
| Form | Pure asset calculator; no form id or graph fact inputs |
| Sources | `irs.p527.2025`, `irs.p946.2025`, `irs.i1040gi.2025` |
| Author | Codex specification agent, 2026-10-28 |
| Verifier | Codex coordinator, 2026-10-28 — independently checked pinned Pub 527 pp.8–9, 11, 13–14, Pub 946 pp.28–29, 33–37, 40–41 and i1040gi p.23; remaining-basis formula, table/lease exclusions and cents boundary verified before implementation |
| Scope | One owned residential rental building, continuously rental-only and used predominantly outside the United States, originally placed in service in 1987–2025; full calendar tax year 2025; mandatory ADS from inception, non-table straight line, 40 years (1987–2017) or 30 years (2018–2025), mid-month; explicit USD building basis excluding land and separately identified assets; no tax-exempt use/bond financing or lease-based minimum period |

This is an arithmetic building block, not Schedule E support, Form 4562 support,
passive-loss eligibility, a history reconstruction tool, or a return-parity claim.
Eligibility and input evidence must be established by the caller. No source
document, ownership identity, address, foreign-currency amount, or exchange rate
belongs in this API.

All page numbers below are **printed page numbers**; these pinned PDFs' PDF page
numbers are the same (zero-based PDF index is printed page minus one).

## Inputs

Reusable API contract: `foreign_residential_ads_2025(input) -> Result<output, error>`.
Names below are Rust argument/field concepts, not proposed interview facts.

| Input | Type | Meaning | Source |
|---|---|---|---|
| `building_basis_usd` (`B`) | `Money` | Positive depreciable building basis at original rental placement; excludes land, later improvements, appliances and other separately classified assets; no subsequent basis changes | Pub 527 (2025) pp.9–11, Land and Basis of Depreciable Property; Pub 946 (2025) p.32, What Is the Basis for Depreciation? |
| `placed_in_service_year` (`y`) | `i32` | 2018 through 2025, inclusive; ready and available for rental, rather than first rent receipt or first tax reporting | Pub 527 (2025) p.9, Placed in Service; Pub 946 (2025) p.32, What Is the Placed in Service Date? |
| `placed_in_service_month` (`m`) | `u8` | 1 through 12; day is immaterial under mid-month convention | Pub 946 (2025) p.34, The mid-month convention |
| `prior_allowed_or_allowable_usd` (`P`) | `Money` | Nonnegative cumulative depreciation allowed or allowable before 2025; zero when placement is in 2025; caller must reconcile it, not merely transcribe a claimed return total | Pub 946 (2025) p.40, Straight Line Method; Pub 527 (2025) p.9, Cost or Other Basis Fully Recovered |
| `eligibility` | typed caller confirmations | Caller confirms all conditions below, including ownership, residential classification, mandatory foreign ADS from inception, rental-only history, no IRS percentage-table history, no tax-exempt use or tax-exempt bond-financed property, no applicable lease-based minimum recovery period, and no other excluded events | Pub 527 (2025) pp.8–9, What Rental Property Can Be Depreciated?; p.13, Residential rental property; Pub 946 (2025) pp.28–29, Which Depreciation System (GDS or ADS) Applies?; p.33, Tax-exempt use property subject to a lease; p.37, Rules Covering the Use of the Tables, rule 3 |

Tax year is fixed by the helper name/crate at 2025; there is no arbitrary tax-year
argument. A missing basis, service month/year, prior depreciation, or confirmation
is an error, never an inferred zero or a method chosen from a prior printed amount.
The helper does not determine whether supplied basis or history is evidentially
valid. A future caller must preserve that distinction in its diagnostics.
Typed confirmations record caller assertions; they do not assert that this
calculator or its author independently validated private input evidence.

The required input struct has the four numeric fields above and an `Eligibility`
struct with the following ten `Option<bool>` fields. Every field is required to
be `Some(true)`: `None` returns `MissingConfirmation`, while `Some(false)` returns
`UnsupportedScope`. Neither struct provides `Default`; absence cannot silently
opt into scope.

| Confirmation | Caller assertion |
|---|---|
| `owned_residential_building` | Owned and classified as qualifying residential rental building |
| `rental_only_from_placement` | No personal use or conversion from personal use in the asset history |
| `mandatory_foreign_ads_from_placement` | Foreign-property mandatory ADS applied from original placement |
| `no_tax_exempt_use` | No excluded tax-exempt use property classification |
| `no_tax_exempt_bond_financing` | No excluded tax-exempt bond financing |
| `no_lease_based_minimum` | No applicable special lease-based minimum recovery period |
| `unchanged_separate_building_cost_basis` | Original USD building cost basis is explicit, separate from land and other assets, and has no later adjustments |
| `full_calendar_years_without_disposition` | Full calendar tax years throughout, without disposition or permanent retirement; this does not require 12 months of asset use in its placement year |
| `non_table_sl_from_placement` | Non-table straight line from placement, without method/system transitions |
| `reconciled_allowed_or_allowable_history` | Caller reconciled prior allowed-or-allowable depreciation and excluded corrections/catch-up paths |

These confirmations implement the conditions and citations in the input table
and exclusions below; they do not replace the four required numeric fields.
Recovery years (30) and earliest supported placement year (2018) come from a
cited rental-depreciation group in the federal year crate's `params.toml`, not
uncited numeric literals.

## Lines / arithmetic stages

There are no printed form lines implemented by this helper. These local stage
names are explanatory, not new stable line ids.

| Stage | Label | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| System | Required ADS | Tangible property used predominantly outside the United States during the tax year requires ADS; scope requires this treatment from inception | None | Pub 946 (2025) pp.28–29, Which Depreciation System (GDS or ADS) Applies? |
| Period | ADS recovery period | 30 years for residential rental property placed in service after 2017; older property excluded | None | Pub 946 (2025) p.33, Recovery Periods Under ADS, residential rental property row and footnote 1; Pub 527 (2025) p.14, Table 2-1 |
| Method | ADS straight line | Use straight line; calculation is without IRS percentage tables | None | Pub 946 (2025) pp.34–36, Which Depreciation Method Applies? and Table 4-1; pp.40–41, Figuring the Deduction Without Using the Tables |
| `remaining_basis` (`A`) | Opening unrecovered basis | `B - P`; reject `P < 0` or `P > B` | Exact cents subtraction | Pub 946 (2025) p.40, Straight Line Method, subsequent-year step 1; Pub 527 (2025) p.9, Cost or Other Basis Fully Recovered |
| `first_year_half_months` (`h`) | Fractional first calendar year | `h = 2*(12-m)+1 = 25-2*m`; fraction of a year is `h/24` | Integer/rational | Pub 946 (2025) p.41, Mid-month convention |
| First year (`y = 2025`) | Current depreciation | `B * (1/30) * (h/24) = B*h/720`; require `P = 0` | One rational product, then cents | Pub 946 (2025) p.40, Straight Line Method, first-year steps 1–2; p.41, Mid-month convention |
| Prior placement (`2018 <= y < 2025`) | Remaining recovery period | At January 1, 2025, elapsed half-months are `h + 24*(2025-y-1)`; remaining half-months `R = 720 - h - 24*(2025-y-1)` | Integer/rational | Derived directly from 30-year period and mid-month convention; Pub 946 (2025) pp.33–34, pp.40–41 |
| Prior placement | Current depreciation | `A * 24/R`; this is opening adjusted basis times reciprocal remaining recovery years, as directed by the non-table SL method | One rational product, then cents | Pub 946 (2025) p.40, Straight Line Method, subsequent-year steps 1–3 and Straight line rate |
| Cap | Limit to unrecovered basis | `depreciation_usd = min(A, rounded_cent_result)`; `closing_basis_usd = A - depreciation_usd` | Cents | Pub 527 (2025) p.9, Cost or Other Basis Fully Recovered |

Use `Rate::new` exact ratios and `Money::mul_rate` once. Never first round an
annual deduction or a decimal percentage and then prorate it. Integer cents
rounded half away from zero are this project's Money arithmetic policy; the IRS
does not prescribe that cent policy in these depreciation passages.

Return opening remaining basis, `depreciation_usd`, and `closing_basis_usd` in
cents, plus the exact applied `Rate` and static source citations. The rate is
`h/720` for first-year placement or `24/R` for prior placement. Do **not**
whole-dollar-round either asset output inside this helper. The caller must add
unrounded asset amounts, then apply `Money::round_dollars` once at a printed line
boundary, following i1040 (2025) p.23, Rounding Off to Whole Dollars, and
docs/CONVENTIONS.md. The helper makes no claim about a particular commercial
product's rounding choices or internal depreciation ledger.

For supported service years `R` is always greater than 24: the final recovery
year cannot occur by 2025. Final-year, disposition-year and exhausted-recovery
period algorithms are deliberately excluded. A zero opening remaining basis may
return zero under the cap; this is an arithmetic result, not certification that
premature full recovery was permissible. An irregular earlier depreciation
method, omitted deductions, catch-up adjustment or required method change remains
outside scope even when its amounts satisfy the numeric validation.

## Conditions and edge cases

The caller must explicitly establish ownership and a qualifying residential
rental building. Pub 527 (2025) p.8 lists depreciation eligibility; p.13 defines
residential rental property using the dwelling-unit gross-rental-income test and
excludes certain transient accommodations. The helper must not infer this status
from a filename, foreign address or the word "house."

Unsupported scope (typed refusal, never fallback to 27.5 or 40 years):

- Tax-exempt use property, tax-exempt bond-financed property, or an applicable
  lease-based minimum recovery period. These must have separate explicit caller
  confirmations of absence; an unknown status is an unresolved scope boundary.
  Pub 946 (2025) p.28 lists the two tax-exempt categories as ADS cases, and p.33,
  Tax-exempt use property subject to a lease, gives a minimum recovery period of
  125% of the lease term for the covered leases. This helper neither classifies
  tax-exempt use nor computes a lease term, renewal options, statutory exceptions
  or the longer minimum; it supports only an established ordinary 30-year period.
  A foreign property's location or a tenant's nationality alone is not a
  classification algorithm. Do not infer that every foreign tenant triggers the
  minimum, or that a building used abroad is automatically free of it. Any needed
  determination of that special rule remains with the caller; if unresolved,
  refuse calculation instead of defaulting the confirmations.
- Placement before 2018 or after 2025; missing placement evidence; first reporting
  year supplied in place of actual ready-and-available date.
- GDS history, voluntary ADS elections, a system/method change, catch-up
  depreciation, amended-year corrections, short/fiscal tax years or pre-2018
  special transitional provisions. The older ADS period footnote in Pub 946
  (2025) p.33 does not authorize selecting 30 years for all older property.
- Prior use of IRS MACRS percentage tables, or unknown table/non-table history.
  Pub 946 (2025) p.37, Rules Covering the Use of the Tables, rule 3, generally
  requires continued table use once started. The caller must explicitly confirm
  no percentage-table history; supplying prior depreciation alone cannot
  authorize switching to this helper's non-table formula. Rule 4 and its
  basis-adjustment exceptions do not enlarge this scope, which excludes such
  adjustments and method transitions.
- Personal-use conversion at any time, mixed personal/rental use, changing
  ownership shares, a partial-business-use allocation, a non-cost initial basis
  requiring special treatment, or uncertainty about the appropriate original
  depreciable basis. Supplied USD basis alone does not expand these boundaries.
- Land and land allocation, foreign-currency conversion, purchase-price
  reconstruction, later basis adjustments, casualty, sale, exchange, permanent
  retirement or other disposition. Basis division is explained in Pub 527 (2025)
  p.11, Separating cost of land and buildings; the helper accepts its result.
- Furniture, equipment, appliances, land improvements, nonresidential property,
  cooperative interests or other asset classes. Do not apply building life to a
  whole acquisition package (Pub 527 (2025) pp.13–14, property classes/Table 2-1).
- Improvements embedded in the original asset basis. Separate improvement assets
  require separate classification and service dates; do not reset the original
  building's start date. Pub 527 (2025) p.13, Additions or improvements to property.
  This version calculates the original building only.
- Section 179, bonus depreciation or other credit/deduction basis reductions. Pub
  946 (2025) p.29 expressly bars special depreciation when ADS is required.
- Schedule E transfers/aggregation, Form 4562 printing, passive/at-risk loss
  limits, carryovers, NIIT, foreign tax credits and California conformity. No
  full-return unsupported marker is removed by adding this helper.

Numeric invalid inputs (typed error): negative/zero `B`, negative `P`, `P > B`,
month outside 1–12 or nonzero `P` for a 2025 placement. Scope violations and
invalid numbers must produce distinguishable errors; an integrating graph caller
must surface an appropriate Error/Unsupported diagnostic. Error messages must not
interpolate asset identities or private amounts.

## Worked examples (become tests)

There is no cited IRS worked example of a post-2017 foreign rental building using
30-year ADS in this narrow specification. Do not label invented values as an IRS
example or use a GDS 27.5-year example as a 30-year dollar oracle.

| Source | Inputs | Expected |
|---|---|---|
| Pub 946 (2025) p.41, Mid-month convention example (fraction only) | Calendar-year placement in August; source's asset is nonresidential real property | `4.5/12 = 9/24 = 3/8`; test only shared mid-month fraction, not residential classification or dollar depreciation |

Synthetic regression expectations below are independently hand-derived from the
rules above; every amount is invented and has no private-case provenance.

| Synthetic case | Inputs | Expected |
|---|---|---|
| January first year | `B=360000.00`, `P=0`, `y=2025`, `m=1` | `h=23`; depreciation `11500.00`; closing basis `348500.00` |
| June first year | Same basis, `y=2025`, `m=6` | `h=13`; depreciation `6500.00` |
| August first year | Same basis, `y=2025`, `m=8` | `h=9`; depreciation `4500.00` |
| December first year | Same basis, `y=2025`, `m=12` | `h=1`; depreciation `500.00` |
| First subsequent full year | `B=360000.00`, `P=4500.00`, `y=2024`, `m=8` | `R=711`; `355500*24/711 = 12000.00`; closing basis `343500.00` |
| Earlier placement | `B=360000.00`, `P=28500.00`, `y=2022`, `m=8` | `R=663`; `331500*24/663 = 12000.00` |
| Cent tie in one product | `B=3.60`, `P=0`, `y=2025`, `m=12` | Exact result `0.005`, rounded cents `0.01`; no earlier rounded annual amount |
| Exhausted opening basis arithmetic | `B=100.00`, `P=100.00`, `y=2024`, `m=8` | Depreciation `0.00`; caller still must reject an impermissible depreciation history |

Also test all 12 placement months (strictly descending first-year fraction),
service-year boundaries, all refusals above, `P>B`, negative money, nonzero
first-year `P`, and invariants `0 <= depreciation <= opening remaining basis` and
`closing basis + depreciation = opening remaining basis`. Huge Money values must
not overflow: use i128 intermediates and checked boundary operations.

## Changes from prior year

This is new project scope, not a claim of a TY2025 statutory change to building
ADS. The pinned 2025 sources continue the 30-year ADS rule with the pre-2018
footnote (Pub 946 (2025) p.33). The 2025 bonus-depreciation changes do not extend
to property for which ADS is required (Pub 946 (2025) p.29).

## Open questions

- **Resolved — later-year formula.** Pub 946 (2025) p.40 directs
  adjusted basis divided by remaining years. `B/30` is algebraically equivalent
  only when prior depreciation is exact and follows the same schedule. Do not
  silently substitute `B/30` when imported history has been rounded. This helper
  uses the explicit adjusted-basis formula and does not repair a wrong method.
- **Resolved — rounding/API boundary.** The source permits non-table
  computation and whole-dollar line reporting; cent rounding is a documented
  project policy. This spec returns cents to preserve later aggregation. There
  is no independently verified commercial rounding oracle.
- **Resolved — eligibility enforcement.** Numeric arguments cannot prove
  ownership, mandatory ADS or evidence quality. An explicit checked scope token
  or confirmation is required; adding a default `true` is forbidden. This helper
  must remain disconnected from a full return until those gates are designed.
- **Lease minimum boundary:** the fixed 30-year computation must refuse confirmed
  tax-exempt use/bond financing or an applicable lease-based minimum. Pub 946
  (2025) p.33 qualifies the ADS table with its lease paragraph. The helper does
  not interpret a tenant's citizenship or decide special-rule exceptions; its
  typed confirmations must make this excluded treatment explicit.
- **Table continuity boundary:** Pub 946 (2025) p.37, Rules Covering the Use of
  the Tables, rule 3, requires a separate no-prior-table-use confirmation. The
  adjusted-basis calculation here is not permission to change an existing asset
  from table percentages to non-table depreciation.
- Public source hashes were independently rechecked by the coordinator. Repository checks are recorded in HANDOFF.md once implementation is validated.

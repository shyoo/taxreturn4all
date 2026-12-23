# Source document: Form 1099-OID — TY2025

| | |
|---|---|
| Form | `doc-1099-oid` |
| Sources | `irs.f1099oid.2024`, `irs.i1040sb.2025`, `irs.i1040sd.2025`, `irs.i8949.2025`, `irs.p550.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex independent implementation pass, 2026-10-21: all listed boxes checked against cached January 2024 recipient instructions pp.5,7; Pub 550 pp.19,49 examples and Schedule B 2025 interest instructions checked. Pub 1212 recomputations/state calculations remain unsupported. |
| Scope | Partially supported; explicit unsupported gates below |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-oid.*.box1` | Money | Original issue discount | irs.f1099oid.2024, PDF p.5, box 1 |
| `us.1099-oid.*.box2` | Money | Other periodic interest | irs.f1099oid.2024, PDF p.5, box 2 |
| `us.1099-oid.*.box3` | Money | Early withdrawal penalty | irs.f1099oid.2024, PDF p.5, box 3 |
| `us.1099-oid.*.box4` | Money | Federal withholding | irs.f1099oid.2024, PDF p.5, box 4 |
| `us.1099-oid.*.box5` | Money | Market discount | irs.f1099oid.2024, PDF p.5, box 5 |
| `us.1099-oid.*.box6` | Money | Acquisition premium | irs.f1099oid.2024, PDF p.7, box 6 |
| `us.1099-oid.*.box7` | Text | Description | irs.f1099oid.2024, PDF p.7, box 7 |
| `us.1099-oid.*.box8` | Money | Treasury OID | irs.f1099oid.2024, PDF p.7, box 8 |
| `us.1099-oid.*.box9` | Money | Investment expenses | irs.f1099oid.2024, PDF p.7, box 9 |
| `us.1099-oid.*.box10` | Money | Bond premium | irs.f1099oid.2024, PDF p.7, box 10 |
| `us.1099-oid.*.box11` | Money | Tax-exempt OID | irs.f1099oid.2024, PDF p.7, box 11 |
| `us.1099-oid.*.box12` | Text | State | irs.f1099oid.2024, PDF p.7, box 12 |
| `us.1099-oid.*.box13` | Text | State identification number | irs.f1099oid.2024, PDF p.7, box 13 |
| `us.1099-oid.*.box14` | Money | State withholding | irs.f1099oid.2024, PDF p.7, box 14 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.1099-oid.*.box1` | Original issue discount | Adjusted taxable OID → `us.schb.l1`; reported value may require correction | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.5, box 1 |
| `us.1099-oid.*.box2` | Other periodic interest | Taxable → `us.schb.l1`; with box 8 retain Treasury classification; with box 11 tax-exempt → `us.f1040.l2a` | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.5, box 2 |
| `us.1099-oid.*.box3` | Early withdrawal penalty | → `us.sch1.l18` | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.5, box 3 |
| `us.1099-oid.*.box4` | Federal withholding | → `us.f1040.l25b` | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.5, box 4 |
| `us.1099-oid.*.box5` | Market discount | Taxable current inclusion where election/reporting applies, including tax-exempt debt → Schedule B | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.5, box 5 |
| `us.1099-oid.*.box6` | Acquisition premium | Offset associated gross OID in box 1/8 or tax-exempt OID in box 11; never subtract again from net-reported OID | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 6 |
| `us.1099-oid.*.box7` | Description | Security identification/CUSIP; associate premium and Treasury/tax-exempt treatment | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 7 |
| `us.1099-oid.*.box8` | Treasury OID | Taxable OID → Schedule B; distinct from box 1; negative deflation adjustment requires separate unsupported computation | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 8 |
| `us.1099-oid.*.box9` | Investment expenses | Included in box 2; not deductible; REMIC unsupported | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 9 |
| `us.1099-oid.*.box10` | Bond premium | Offset associated gross periodic interest in box 2; tax-exempt treatment if box 11 present | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 10 |
| `us.1099-oid.*.box11` | Tax-exempt OID | Net after applicable acquisition premium → `us.f1040.l2a` | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 11 |
| `us.1099-oid.*.box12` | State | State jurisdiction | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 12 |
| `us.1099-oid.*.box13` | State identification number | Local PII metadata only | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 13 |
| `us.1099-oid.*.box14` | State withholding | State payment and Schedule A income-tax election facts | retain cents; dollars at destination | irs.f1099oid.2024, PDF p.7, box 14 |

## Conditions and edge cases

Each document instance replaces `*` with its zero-based index `n` (e.g. `us.1099-int.0.box1`); keep taxpayer/spouse ownership. Preserve corrected status and supersede the original, never add both. Identity, payer TIN, recipient TIN, address and account data remain local PII; only synthetic data may be fixtures. Retain the calendar year, payer label, FATCA checkbox and account association as document metadata; a FATCA flag requires review for unsupported Form 8938. Consolidated statements must be split into logical INT/OID/DIV/B documents and transactions without adding summary totals again. (Forms Copy B, PDF pp.4–5.)

Stripped bonds, noncovered-security recomputation, TIPS deflation, premium exceeding periodic interest, contingent-payment debt, REMICs and all cases requiring Pub 1212 computation are unsupported until that calculation is separately specified. Never treat a missing premium box as permission to subtract an estimated amount (Copy B instructions PDF pp.5,7).

## Worked examples (become tests)

Publication expected amounts below preserve cents before destination-line rounding. An example marked unsupported is a diagnostic test, not a promise of supported computation; its IRS numeric result is retained for a later implementation.

| Source | Inputs | Expected |
|---|---|---|
| irs.p550.2025 p.19, de-minimis Example1 | 10-year bond redemption1000, issue980, discount20 | De-minimis threshold25; current OID treated zero; maturity capital gain20; independent OID computation unsupported |
| irs.p550.2025 p.19, de-minimis Example2 | Same bond issue950, discount50 | Discount50 exceeds25; include OID as accrues; no numeric annual accrual supplied by example, do not invent one |
| irs.p550.2025 p.49, amortizable premium example | Bond110000, principal100000, annual interest10000, yield8.07439% | Premium amortization1118.17, net interest8881.83; independently computing constant-yield amortization unsupported |

## Changes from prior year

Form 1099-OID (Rev. January 2024) is the edition actually retrieved. Continuous-use January 2024 revision has a calendar-year field; accept only year 2025, rather than infer the tax year from the revision.

## Open questions

Verification corrections and implementation: box 2 follows box 11 into tax-exempt interest; box 8 is separate from box 1. Box 6 offsets OID, while box 10 offsets periodic interest. Covered-security gross/net confirmations `is_oid_net_of_premium`/`is_interest_net_of_premium` prevent double offsets. `is_tax_exempt` also permits correctly classified zero-OID exempt securities. A document mixing taxable and exempt securities requires splitting and an unsupported diagnostic. Box 5 market discount requires `is_market_discount_elected`, even for tax-exempt debt. Destination lines round only after premium arithmetic.

Remaining unsupported: negative box 8/TIPS deflation, box 9 REMIC, specialty/noncovered/stripped/contingent debt, independent de-minimis or constant-yield computation and excess premium. Set `has_specialty_debt` or `us.investment.has_specialty_debt` to surface those cases. Pub 550 p.19 supplies no annual OID in Example 2; no annual amount is invented. The p.49 example tests transfer of broker-reported $1,118.17 amortization to $8,881.83 net interest, rather than computing yield. Pub 1212 was not registered/read for this implementation, so recomputing OID remains unsupported. State fields are retained without federal-income effect.

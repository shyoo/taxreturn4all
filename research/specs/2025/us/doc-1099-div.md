# Source document: Form 1099-DIV — TY2025

| | |
|---|---|
| Form | `doc-1099-div` |
| Sources | `irs.f1099div.2024`, `irs.i1040sb.2025`, `irs.i1040sd.2025`, `irs.i8949.2025`, `irs.p550.2025` |
| Author | Codex, 2026-10-21 |
| Verifier | Codex independent implementation pass, 2026-10-21: all listed boxes checked against cached January 2024 recipient instructions p.5; Schedule B 2025 ordinary/exempt mapping and Pub 550 pp.28–29,31 examples checked. Downstream Schedule D/8995 worksheets and state rules remain outside this verification. |
| Scope | Partially supported; explicit unsupported gates below |

## Inputs

| Fact id | Type | Meaning | Source |
|---|---|---|---|
| `us.1099-div.*.box1a` | Money | Ordinary dividends | irs.f1099div.2024, PDF p.5, box 1a |
| `us.1099-div.*.box1b` | Money | Qualified dividends | irs.f1099div.2024, PDF p.5, box 1b |
| `us.1099-div.*.box2a` | Money | Total capital gain distributions | irs.f1099div.2024, PDF p.5, box 2a |
| `us.1099-div.*.box2b` | Money | Unrecaptured section 1250 gain | irs.f1099div.2024, PDF p.5, box 2b |
| `us.1099-div.*.box2c` | Money | Section 1202 gain | irs.f1099div.2024, PDF p.5, box 2c |
| `us.1099-div.*.box2d` | Money | Collectibles gain | irs.f1099div.2024, PDF p.5, box 2d |
| `us.1099-div.*.box2e` | Money | Section 897 ordinary dividends | irs.f1099div.2024, PDF p.5, box 2e |
| `us.1099-div.*.box2f` | Money | Section 897 capital gain | irs.f1099div.2024, PDF p.5, box 2f |
| `us.1099-div.*.box3` | Money | Nondividend distributions | irs.f1099div.2024, PDF p.5, box 3 |
| `us.1099-div.*.box4` | Money | Federal withholding | irs.f1099div.2024, PDF p.5, box 4 |
| `us.1099-div.*.box5` | Money | Section 199A dividends | irs.f1099div.2024, PDF p.5, box 5 |
| `us.1099-div.*.box6` | Money | Investment expenses | irs.f1099div.2024, PDF p.5, box 6 |
| `us.1099-div.*.box7` | Money | Foreign tax paid | irs.f1099div.2024, PDF p.5, box 7 |
| `us.1099-div.*.box8` | Text | Foreign country or possession | irs.f1099div.2024, PDF p.5, box 8 |
| `us.1099-div.*.box9` | Money | Cash liquidation distributions | irs.f1099div.2024, PDF p.5, box 9 |
| `us.1099-div.*.box10` | Money | Noncash liquidation distributions | irs.f1099div.2024, PDF p.5, box 10 |
| `us.1099-div.*.box11` | Boolean | FATCA filing requirement | irs.f1099div.2024, PDF p.5, box 11 |
| `us.1099-div.*.box12` | Money | Exempt-interest dividends | irs.f1099div.2024, PDF p.5, box 12 |
| `us.1099-div.*.box13` | Money | Private activity bond dividends | irs.f1099div.2024, PDF p.5, box 13 |
| `us.1099-div.*.box14` | Text | State | irs.f1099div.2024, PDF p.5, box 14 |
| `us.1099-div.*.box15` | Text | State identification number | irs.f1099div.2024, PDF p.5, box 15 |
| `us.1099-div.*.box16` | Money | State withholding | irs.f1099div.2024, PDF p.5, box 16 |

## Lines

| Line id | Label (as printed, abbreviated) | Formula / rule | Rounding | Citation |
|---|---|---|---|---|
| `us.1099-div.*.box1a` | Ordinary dividends | → `us.schb.l5` and `us.f1040.l3b` | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 1a |
| `us.1099-div.*.box1b` | Qualified dividends | Eligible portion, after holding-period checks → `us.f1040.l3a`; subset of box 1a | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 1b |
| `us.1099-div.*.box2a` | Total capital gain distributions | → `us.schd.l13` or eligible direct `us.f1040.l7a`; do not add boxes 2b–2f again | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 2a |
| `us.1099-div.*.box2b` | Unrecaptured section 1250 gain | Subset of box 2a → `us.schd.ws.unrecaptured1250.l11` | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 2b |
| `us.1099-div.*.box2c` | Section 1202 gain | Subset of box 2a; unsupported QSB exclusion, require diagnostic | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 2c |
| `us.1099-div.*.box2d` | Collectibles gain | Subset of box 2a → `us.schd.ws.rate28.l4` | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 2d |
| `us.1099-div.*.box2e` | Section 897 ordinary dividends | Subset of box 1a, applies to foreign persons; unsupported | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 2e |
| `us.1099-div.*.box2f` | Section 897 capital gain | Subset of box 2a, foreign-person treatment unsupported | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 2f |
| `us.1099-div.*.box3` | Nondividend distributions | Reduce security basis to zero; excess → Form 8949 capital gain using holding period | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 3 |
| `us.1099-div.*.box4` | Federal withholding | → `us.f1040.l25b` | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 4 |
| `us.1099-div.*.box5` | Section 199A dividends | Subset of box 1a → Form 8995 qualified REIT dividend input | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 5 |
| `us.1099-div.*.box6` | Investment expenses | Already included in box 1a; no second addition; nonpublic RIC expense treatment unsupported | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 6 |
| `us.1099-div.*.box7` | Foreign tax paid | → foreign-tax-credit eligibility or Schedule A tax deduction election | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 7 |
| `us.1099-div.*.box8` | Foreign country or possession | Foreign-tax metadata; RIC may leave blank | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 8 |
| `us.1099-div.*.box9` | Cash liquidation distributions | Liquidation/basis review; unsupported until separately specified | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 9 |
| `us.1099-div.*.box10` | Noncash liquidation distributions | Liquidation/basis review; unsupported until separately specified | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 10 |
| `us.1099-div.*.box11` | FATCA filing requirement | Boolean metadata; Form 8938 review unsupported | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 11 |
| `us.1099-div.*.box12` | Exempt-interest dividends | → `us.f1040.l2a` | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 12 |
| `us.1099-div.*.box13` | Private activity bond dividends | Subset of box 12 → `us.f6251.l2g` | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 13 |
| `us.1099-div.*.box14` | State | State withholding jurisdiction | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 14 |
| `us.1099-div.*.box15` | State identification number | Local PII metadata only | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 15 |
| `us.1099-div.*.box16` | State withholding | State payment/Schedule A input | retain cents; dollars at destination | irs.f1099div.2024, PDF p.5, box 16 |

## Conditions and edge cases

Each document instance replaces `*` with its zero-based index `n` (e.g. `us.1099-int.0.box1`); keep taxpayer/spouse ownership. Preserve corrected status and supersede the original, never add both. Identity, payer TIN, recipient TIN, address and account data remain local PII; only synthetic data may be fixtures. Retain the calendar year, payer label, FATCA checkbox and account association as document metadata; a FATCA flag requires review for unsupported Form 8938. Consolidated statements must be split into logical INT/OID/DIV/B documents and transactions without adding summary totals again. (Forms Copy B, PDF pp.4–5.)

Box 1b is not automatically qualified: ordinary common stock requires more than 60 days in the 121-day period; certain preferred dividends use more than 90 days in 181 days, excluding days of diminished risk. ESOP dividends are not qualified. Unsupported: PFIC/CFC filings, nominees, liquidations, section 1202 and section 897 situations, complex hedged holding periods (Pub 550 (2025) pp.28–30; Copy B instructions PDF p.5).

## Worked examples (become tests)

Publication expected amounts below preserve cents before destination-line rounding. An example marked unsupported is a diagnostic test, not a promise of supported computation; its IRS numeric result is retained for a later implementation.

| Source | Inputs | Expected |
|---|---|---|
| irs.p550.2025 pp.28–29, qualified-dividend Examples 1–3 | 5,000 shares; dividend $500; acquired July 7, sold August 8; second case held 63 days; mutual fund 10,000 shares/$1,000 ordinary/$200 reported qualified held less than 61 days | First: $0 qualified/$500 ordinary; second: $500 qualified; third: $0 qualified/$1,000 ordinary |
| irs.p550.2025 p.31, nondividend Example1 | Stock basis100; prior return of capital80;2025 return of capital30 | Prior basis20;2025 basis0 and long-term capital gain10 |
| irs.p550.2025 p.31, nondividend Example2 | Fund basis12/share; prior nondividend distributions5,1,2;2025 distribution5/share | Entering2025 basis4/share; ending basis0; gain1/share |

## Changes from prior year

Form 1099-DIV (Rev. January 2024) is the edition actually retrieved. Continuous-use January 2024 revision has a calendar-year field; accept only year 2025, rather than infer the tax year from the revision.

## Open questions

Verification correction: box 1b is a subset of box 1a; ordinary income is unchanged when its qualified portion fails the holding test. Pub 550 p.28 Example 2 calls July 11 the day before the inherited July 14 ex-date; preserve the publication's explicitly stated $500 qualification result instead of inventing a corrected date. Engine tests cover all three qualified-dividend examples using factual `nonqualified_amount` adjustments, and verify that qualified income never exceeds ordinary income. The engine does not calculate stock holding periods, so no holding-day constants are introduced.

Implemented: boxes 1a/1b/12 to Schedule B ordinary, normalized qualified and exempt income; federal withholding and eligible direct capital-gain transfers are wired by the document rules. Boxes 2b–2f, 3, 5–11 and liquidation/basis/foreign/nonpublic-RIC/ESOP cases require their separate downstream rule or explicit unsupported review. Pub 550 p.31 basis examples ($10 and $1/share gain) remain unsupported computation: no untracked security basis is inferred from box 3. Hedged/preferred holding periods and PFIC/CFC filings remain unsupported; use the investment specialty/nominee flags when such facts exist. State fields are retained without a federal-income computation.

# TY2025 independent review: dependent care, education, and federal paper filing

Reviewer: Codex (GPT-6; non-Gemini), 2026-10-23. This reviewer did not author the
three specs. This is a source review and implementation audit, not a claim that
these returns are ready to file.

## Evidence and method

Read the registered, cached editions below and verified each PDF's SHA-256 against
`research/sources/*.toml`. All nine matched. Compared form lines and instructions
with the specs, Rust rules, existing examples, PDF field maps, and session export.
No real returns or commercial software were accessed.

| Registered source | Pages reviewed / purpose |
|---|---|
| `irs.f2441.2025` | Both pages: credit, benefits, checkboxes, attachment number 21 |
| `irs.i2441.2025` | pp.1-6: eligibility, expenses, earned income, credit limit and benefits; p.7: unsupported prior-year worksheet |
| `irs.p503.2025` | pp.6, 10-13: work-related expenses, earned-income limit and worked examples |
| `irs.f8863.2025` | Both pages: phaseouts, refundable/nonrefundable split, per-student eligibility, attachment number 50 |
| `irs.i8863.2025` | pp.1-9: credit eligibility, expenses, refundability, worksheets and student pages |
| `irs.p970.2025` | Chapters 2-3: AOTC/LLC expenses, examples, support and recapture |
| `irs.i1040gi.2025` | pp.8-11: filing charts; pp.12, 65-67: death, signatures and assembly; p.126: mailing |
| `irs.f1040v.2025` | Both pages: payment amount, check instructions, loose enclosure and addresses |
| `irs.p501.2025` | Filing requirements and signatures, including deceased taxpayers |

Online reference copies: [2441 instructions](https://www.irs.gov/pub/irs-prior/i2441--2025.pdf),
[8863 instructions](https://www.irs.gov/pub/irs-prior/i8863--2025.pdf),
[1040 instructions](https://www.irs.gov/pub/irs-prior/i1040gi--2025.pdf).
The cached, hash-checked editions are the reproducible evidence for this review.

## Source conclusions

- Form 2441's credit rate table, $3,000/$6,000 expense limit, $5,000/$2,500
  benefit limit (including the line 19 MFS distinction), Parts II/III arithmetic,
  and credit-limit ordering agree with the forms. Line 14 is a positive amount
  subtracted on line 15, not a negative input. Taxable benefits feed 1040 line 1e.
- The education-credit parameters, per-student two-tier AOTC formula, return-wide
  LLC expense ceiling, three-decimal phaseout election, 40% refundable split,
  and credit-limit ordering agree with Form 8863. The under-24 restriction tests
  the filer, including when a dependent is the student; earned income exactly
  half of support does not meet the less-than-half condition (i8863 pp.6-7).
  Passing student questions 23-26 alone does not establish overall eligibility.
- California's federal mailing addresses in the spec are correct. The address
  column depends on a check or money order being enclosed, including when tax
  owed was paid electronically. Handwritten signatures, both spouses signing a
  joint return, attachment sequence order, supporting statements last, and the
  loose payment/voucher instruction agree with i1040gi pp.65-67,126 and f1040v.
- Filing-chart amounts agree with i1040gi pp.9-11. These charts describe desired
  behavior; the exporter does not implement a complete filing-requirement test.

## Corrections made with this review

1. **2441 self-employment losses:** removed the zero floor on the SE component.
   Each spouse's Schedule SE line 3 less that spouse's line 13 deduction now
   reduces that person's wages, as i2441 p.4 requires. The final expense limit
   still floors at zero. Regression covers both spouses and a loss exceeding wages.
2. **2441 carryover-only benefits:** Part II line 3 now uses Part III line 31
   when line 13 is positive even without new benefits on line 12. Regression
   verifies the reduced credit expense ceiling (f2441 lines 13,28-31).
3. **Required benefit form:** export includes Form 2441 for benefits on line 12
   or 13 even if Schedule 3 line 2 is zero (i2441 p.1, Purpose of Form).
4. **Mailing address:** an explicit enclosed-payment amount selects the appropriate
   California address. If payment method is unknown and tax is owed, the cover
   prints both conditional addresses instead of assuming a check. Other states
   retain the pointer to the source table. Added W-2c, W-2G and 2439 reminders.
   Registered `us.payment.amount_enclosed` for app entry and wired it to 1040-V
   line 3. An explicit zero omits the voucher, as f1040v p.1 directs for online payment.
5. **Spec accuracy:** corrected stale implementation notes and unsupported claims
   about general 1099 attachments and the source of amended thresholds; changed
   the postage statement to the conditional guidance actually printed on p.126.

## Follow-through on the review (2026-10-23)

The high-priority findings now have implementations or explicit blocked paths:

| Finding | Current behavior and limits |
|---|---|
| 2441 monthly deemed income | Mixed actual earnings or ambiguous spouse overlap emits `us.dcare.monthly_earned_income` Unsupported. A zero-earnings individual and the fully determined Pub 503 p.12 Example 2 remain supported. Full monthly entry is deferred. |
| 2441 ownership and other wages | Taxable benefits go to the identified recipient. Taxable benefits involving both recipients or a carryover emit `us.dcare.taxable_benefit_allocation` Unsupported. Other unallocated 1040 line-1 income emits `us.dcare.other_earned_income` Unsupported. |
| Benefits already in wages | Each recipient must enter `benefits_in_box1`, including zero. Line 12 subtracts it; negative or excessive values are Error. The synthetic over-limit example is re-derived: 75,000 wages already include 2,000 of 7,000 box-10 benefits; line 12 and exclusion are 5,000, taxable line 26 is zero, wages/AGI remain 75,000. |
| 2441 eligibility and rows | Qualifying-person, provider-relationship and work-related-expense confirmations are required. Missing evidence is Error; a requirement the user cannot confirm is Unsupported. Export requires the provider rows and, for credit claims, qualifying-person identities, disability answers and per-person expenses matching the aggregate. Up to three rows of each kind are supported; statement exceptions are blocked. |
| 8863 eligibility | Explicit filer/student confirmations cover dependency, residency/election, TIN timing, institution and 1098-T evidence, plus EIN for AOTC. Both final credit transfers require all relevant confirmations. Failure of an AOTC-only requirement does not silently authorize LLC. Missing/false evidence blocks export, even when final credits are zero. |
| Credit PDF facts | All 77 Form 8863 widgets are mapped. Session fills split identifiers, ratios, line-7 restriction and per-student checkboxes, prints one summary and repeats official page 2 per student. Form 2441 rows, boxes A/B, rate and line-22 Yes/No now bind to engine facts. Identity strings retain leading zeroes at API entry. |

Synthetic fixtures state their eligibility assumptions explicitly. ATS S05 retains
provisional numeric lines before AGI/MAGI and now declares the exact additional
Unsupported evidence boundaries, rather than inventing confirmations from a printed
claim. It remains a partial oracle.

Validation includes source-based loss/benefit examples, missing/false confirmation
and diagnostic-clearing tests, typed interview questions, actual AcroForm round trips
for split identifiers/ratios/checkboxes, complete care rows and an exported two-student
package with exactly one additional page. The public fixture corpus remains gated.

## What remains

- Implement monthly earnings/month identities and benefit allocation to expand the
  explicitly unsupported care paths. Add additional-row, no-provider and identifier/
  due-diligence statement exceptions as separate cited features.
- Education AQEE remains a user-supplied aggregate. Help covers per-period treatment
  and assistance/refunds through filing; a structured per-period worksheet is still
  needed. More than two institutions needs extra page-2 statement handling.
- Filing charts are source specifications rather than a complete implemented filing-
  requirement module; non-CA routing, PDS and deceased-taxpayer exceptions remain open.
- Map coverage does not expand the extractor's supported-form list: Form 8863
  extraction remains outside that tool's current scope.
- Repeatable interview groups still need the planned “add another” UI. Full monthly
  care entry, institutional statements and private parity are separate follow-ups.

This closes the high-priority silent-assumption findings for the supported paths;
it is not a filing-readiness sign-off for every return the engine can represent.

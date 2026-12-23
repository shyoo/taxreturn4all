# Public Form 1040 datasets for regression tests

Reviewed 2026-10-24 against primary publishers. This replaces the initial delegated report:
its fictitious education example, invented fact IDs and blanket availability claims are withdrawn.
No new fixtures or expected tax amounts are introduced here. Existing coverage is 45 synthetic
returns and eight resident IRS ATS cases; see [the ATS audit](ats-2025.md).

## Findings and ranked pilot

Public synthetic inputs exist. A ready-to-import, independently verified **final TY2025 full-return
answer key was not established by this review**. That is a search result, not a claim that none exists.

| Rank | Candidate | Format and inspected scope | Expected results | TY2025 use |
|---|---|---|---|---|
| 1 | IRS Direct File, pinned historical repository | JSON facts plus PDF-field YAML; one matched scenario pair downloaded and inspected structurally | Publisher-maintained software expectations, not a statutory oracle | Adapt one EIC case; independently derive final-year expectations |
| 2 | IRS VITA/TCE training, Form 6744 and Link & Learn | Synthetic PDF intake/source-document packets and online lessons | Questions and practice exercises; no full line-by-line TY2025 answer key verified here | Obtain a pinned TY2025 packet and supplement before selecting cases |
| Existing | IRS MeF ATS | Eight resident 1040 PDF scenarios already in this repo | Partial source values and independently derived assertions, with exact Unsupported boundaries | Improve existing partial oracles as support expands; do not count as new data |

### 1. IRS Direct File: concrete downloadable candidate

The [publisher README](https://github.com/IRS-Public/direct-file/blob/e365f9f43446010af36cccf7edecc52953c00fe9/README.md)
identifies this archived release as a TY2024 reference and describes associated scenarios and tests.
The [pinned LICENSE](https://github.com/IRS-Public/direct-file/blob/e365f9f43446010af36cccf7edecc52953c00fe9/LICENSE)
provides a US public-domain statement and worldwide CC0 dedication. Check any separately licensed
component before reuse. The publisher says PII/FTI are excluded; still inspect candidate fixtures
for synthetic provenance and omit identity data rather than importing a repository wholesale.

One matched pair was downloaded from this exact commit to gitignored `research/cache/`:

- [Input JSON: single-eitc-agi-exceeds-earned-income](https://raw.githubusercontent.com/IRS-Public/direct-file/e365f9f43446010af36cccf7edecc52953c00fe9/direct-file/backend/src/test/resources/scenarios/single-eitc-agi-exceeds-earned-income.json)
  — 17,422 bytes; SHA-256 `5cec34947ffa9cdb7534e22e875c714e2ef897457e51fce33b008a8ef6eda872`.
- [Expected PDF-field YAML](https://raw.githubusercontent.com/IRS-Public/direct-file/e365f9f43446010af36cccf7edecc52953c00fe9/direct-file/backend/src/test/resources/pdf-expected/en/olf-single-eitc-agi-exceeds-earned-income.yml)
  — 12,358 bytes; SHA-256 `cd833abac6c2e9850581aaca643d0a88e8a00dfd9cc253ce745833156b861c80`.

The JSON contains a `facts` object; YAML keys are AcroForm field names. A filename match does not
prove a complete runnable pair: the pilot must verify the upstream test loader, defaults, tax-year
context and form edition before interpreting field values. No total repository scenario count was
audited. Prior-year outputs must not be relabeled as TY2025 answers. Existing simple wage/EIC tests
overlap; the particular AGI-versus-earned-income distinction is the proposed pilot focus.

### 2. IRS VITA/TCE: useful inputs, edition and answer-key restrictions

The [IRS Link & Learn portal](https://apps.irs.gov/app/vita/) identifies its online course as 2025
training. Its [Practice Lab explanation](https://apps.irs.gov/app/vita/content/00/00_02_005.jsp)
describes password-mediated software practice. Agents must not log in to or operate commercial
Practice Lab; [CLEANROOM.md](../docs/CLEANROOM.md) applies even when the IRS links to it.

The live [Form 6744 PDF](https://www.irs.gov/pub/irs-pdf/f6744.pdf) currently identifies itself as
**2026 returns, revision 10-2026, 210 PDF pages**. The proposed prior-edition URL
`https://www.irs.gov/pub/irs-prior/f6744--2025.pdf` returned HTTP 404 in a direct download check.
The `eitc.irs.gov` live alias also returned the 2026 edition. Therefore the previous report's
specific TY2025 Basic/Advanced scenario numbers and document lists are unverified and removed.
Do not use the newest URL as an implicit year pin.

The [IRS 2025 training supplement, Pub 4491-X (rev. 1-2026)](https://www.irs.gov/pub/irs-pdf/p4491x.pdf)
cover and introduction identify corrections to the October 2025 training materials; its contents
include corrections to Form 6744. Any future TY2025 training pilot must pin both the packet and
its applicable corrections. Government-authored facts can be used, but the supplement explicitly
identifies third-party copyrighted TaxSlayer screenshots: do not copy those or tutorial UI content.
No complete public TY2025 line-by-line answer key was verified in this review.

The live [Pub 4491 download](https://www.irs.gov/pub/irs-pdf/p4491.pdf) is linked by the portal;
its edition and individual exercises still need inspection before pilot selection. Historical
[IRS teacher materials](https://apps.irs.gov/app/vita/21_teacher.jsp?level=) reference Pub 4491-W.
A current workbook download, edition, case count and answer key were not verified; no unsupported
claim about a discontinuation date is retained.

### Existing IRS ATS coverage

The [official TY2025 ATS index](https://www.irs.gov/e-file-providers/tax-year-2025-form-1040-series-and-extensions-modernized-e-file-mef-assurance-testing-system-ats-information)
links eight resident Form 1040 cases: S01–S05, S08, S12 and S13, plus other return types.
This is not a new dataset for this project: these eight are already pinned in
[sources/ats-2025.toml](sources/ats-2025.toml). The [local source audit](ats-2025.md) explains blank
1040 pages, draft computations and source omissions. Preserve its limitations; software expected
values or draft totals do not establish final-law correctness.

## Other leads and why they are outside this pilot

| Candidate and primary evidence | Availability, privacy and reuse | Value and limit |
|---|---|---|
| [IRS SOI microdata page](https://www.irs.gov/statistics/soi-tax-stats-individual-public-use-microdata-files) | IRS says TY2012–15 traditional files are unavailable and a synthetic replacement is forthcoming; this page supplies no replacement download. No individual records downloaded. | Traditional deidentified real returns are excluded by project policy. Do not claim a released synthetic PUF, license, record count or final-law answer key without inspecting one. |
| [NBER TAXSIM35](https://taxsim.nber.org/taxsim35/) and [test version documentation](https://taxsim.nber.org/taxsimtest/) | Public documentation gives numeric input/output schemas and sample input links. Dataset redistribution terms and sample provenance were not verified; no service invocation or records imported. | Liability and intermediate variables can support selected comparisons. They are not a full paper-return package. Version 35 documents federal law through 2023; final TY2025 conformity was not established. |
| [PSL Tax-Calculator](https://github.com/PSLmodels/Tax-Calculator), [LICENSE](https://github.com/PSLmodels/Tax-Calculator/blob/master/LICENSE) | Project license is CC0. That alone does not establish synthetic status or reuse terms for every external input dataset. No CPS/PUF records downloaded. | A potential source of separately reviewed synthetic unit cases. Neither a selected compatible fixture nor a full TY2025 form oracle was verified; do not categorically dismiss every test as an aggregate. |
| [PolicyEngine US LICENSE](https://github.com/PolicyEngine/policyengine-us/blob/master/LICENSE) | AGPL-3.0; no compatible separate fixture license established. No code or test fixtures copied. | Excluded from reuse under this repository's clean-room rules. |
| [OpenTaxSolver publisher listing](https://sourceforge.net/projects/opentaxsolver/) | Listing identifies GPLv2. No separately compatible data license established; no code/tables/fixtures copied. | Excluded from this pilot under repository policy. |
| [FTB 2025 Pub 1345](https://www.ftb.ca.gov/forms/2025/2025-1345.pdf), section 3.1 | Describes PATS participation and references Pub 1436X. No public 540 test packet was located or verified here; no registration attempted. | Do not state that no public scenario can exist. Continue cited FTB examples and owner-run synthetic parity until a usable packet is verified. |
| SOI aggregate tables; OCR/layout collections | Aggregates do not define an individual return. No specific synthetic, permissively licensed OCR corpus verified. | Useful for distributions or extraction geometry only after separate review; neither establishes calculation correctness. |

## Concrete source-to-fixture plan

Pilot one Direct File EIC case first; reserve a second slot for a **verified TY2025** training packet.
This is an implementation plan, not an executable fixture or a set of tax answers.

1. Pin the exact source revision, license, byte hash, case identifier and form year. Verify the
   upstream loader/defaults for the JSON/YAML pair. Read only public synthetic cases, never real
   taxpayer microdata. Downloaded artifacts remain in `research/cache/` and are not committed.
2. Record only necessary synthetic input facts and source document boxes. Omit names, SSNs,
   addresses, EINs and bank information from calculation fixtures, including fictitious source
   identities. Source validity confirmations are booleans; they are not replaced with invented
   identifier strings. Use `provenance = "synthetic"`, identify the public source explicitly, and
   explain every adaptation rather than claiming IRS certification of our result.
3. Map wage documents to `[[documents]] kind = "w2"`, `owner = "taxpayer"`, `boxes` using the actual
   schema. Map filing status to `us.filing_status`; required household/EIC facts must be checked
   against `crates/t4a-fed-2025/src/rules/eic.rs` and the live interview registry. Compare with
   existing fixtures first to identify the new edge being exercised; never derive expectations
   by running our engine and copying its output.
4. For a later education case, use existing `federal-f8863-aotc.toml` and `f8863.rs` as the schema
   reference. Expense inputs are `us.edu.student.0.qee_paid_2025` and
   `us.edu.student.0.tax_free_assistance_2025`; eligibility facts use that same student prefix.
   Refundable credit output is `us.f8863.l8`; nonrefundable education credit is `us.f8863.l19`.
   `us.f8863.l27` is not the refundable-credit node. A 1098-T does not substitute for all credit
   confirmations. Do not invent a document kind, person owner or fact alias absent from the model.
5. Independently derive each asserted final TY2025 line from registered IRS forms/instructions,
   with exact pages and arithmetic notes. Register new primary artifacts in `research/sources/`
   before they support tax rules or values. Older-year expected YAML remains comparative evidence,
   not authority for year-specific amounts. No numerical expectations are supplied by this report.
6. Preserve real unsupported boundaries. If, for example, the packet actually requires EIC
   recertification, check the existing S05 fixture's `expected_unsupported` entry and current rule
   diagnostic; never assume a form prefix equals a diagnostic ID. Do not add unsupported forms
   merely to silence errors or manufacture missing eligibility evidence.
7. Gate the new TOML with `t4a check` and `fixture_corpus.rs`; all Errors and unexpected Unsupported
   diagnostics must fail. For UI coverage, use `add_group_instance("us.edu.student")` before
   student answers (when applicable), enter W-2 boxes through the UI, and compare meter, form
   lines and exported PDF fields against the independently reviewed fixture. Extend the existing
   real-engine Playwright harness; browser evidence does not establish native dialogs.

No pilot was imported in this research task. Acceptance of an actual case still requires the
source/defaults/year mapping and independent arithmetic review above.

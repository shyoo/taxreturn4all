# Public EIC pilot: Direct File case with AGI above earned income (implementation)

Worker implementation record for the single pilot planned in
[PUBLIC-1040-DATASETS.md](PUBLIC-1040-DATASETS.md). The independent reviewer's record is
`PUBLIC-EIC-PILOT-2025-REVIEW.md`; this file neither uses nor edits it. The TY2025 oracle
below was derived from IRS sources **before** the engine was run on the fixture; the engine
was then checked against it, not the reverse.

- Fixture: [`fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml`](../fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml)
  (`provenance = "synthetic"`, `expected_unsupported = []`, 28 asserted lines).
- Gates: `fixture_corpus.rs` (every synthetic TOML; no corpus change needed),
  `crates/t4a-session/tests/eic_agi_pilot.rs`, and the browser scenario
  "Direct File EIC pilot" in `app/e2e/scenarios.spec.ts`.

## 1. Upstream source verification

Downloaded 2026-10-25 from `raw.githubusercontent.com/IRS-Public/direct-file/e365f9f43446010af36cccf7edecc52953c00fe9/`
into gitignored `research/cache/direct-file-e365f9f/` (not committed).

| Artifact (path at that commit) | Bytes | SHA-256 | Matches dataset report |
|---|---|---|---|
| `direct-file/backend/src/test/resources/scenarios/single-eitc-agi-exceeds-earned-income.json` | 17,422 | `5cec34947ffa9cdb7534e22e875c714e2ef897457e51fce33b008a8ef6eda872` | yes |
| `direct-file/backend/src/test/resources/pdf-expected/en/olf-single-eitc-agi-exceeds-earned-income.yml` | 12,358 | `cd833abac6c2e9850581aaca643d0a88e8a00dfd9cc253ce745833156b861c80` | yes |
| `LICENSE` | 1,368 | `8a2c197266fcf7dbf4af0138ecea6cdf97f7b430e0428523d8f41fbf1b29bc1b` | — |
| `README.md` | 4,673 | `689c5cc2fdf0a2f37615fb230b1d6021abfafdc64c332d1326e01a5bbcf11caa` | — |
| `direct-file/backend/src/test/resources/application-default.yaml` | — | `7fa383bdc4555e9100357ffe072e295b7850c24343458841d73d7da133ba7e73` | — |
| `direct-file/scripts/run-scenario-tests-and-replace-xml.sh` | 90 | `dd2b2a942425e199319dcc3bcc29c228c314bf25e67ecb2f13cf88e4501a4610` | — |

- **License:** LICENSE states US public domain plus a worldwide CC0 1.0 dedication; compatible
  with `Apache-2.0`. Only facts (amounts, booleans) are reused; no code.
- **Year:** README describes the release as a reference for "Tax Year 2024". The backend test
  `application-default.yaml` configures every PDF with `year: 2024`; the YAML prints the TY2024
  standard deduction 14,600. **The YAML is a TY2024 software expectation, not a TY2025 oracle**
  and no value from it is asserted.
- **Loader/defaults (missing evidence):** the only runner named for these snapshots is
  `mvn test -Dtest=FactGraphServiceScenarioTest` (the script above), but no such test class is in
  the commit's tree (the 54 backend test sources were listed via the GitHub tree API; only
  `FactGraphService.java` in `src/main` exists). The `pdf-to-yaml` README says PDF scenario tests
  write these snapshots. So the exact loader and the defaults applied to facts absent from the
  JSON could not be inspected. Consequence: no fact is inferred from an upstream default; every
  fact not stated in the JSON is either omitted or labelled as an adaptation below.
- **Synthetic provenance:** the publisher README says PII/FTI are excluded; the record is
  visibly fictional (filer "Mr Potato", employer "Happy Tuber Farms", `example.com` email, area
  "500" TIN). It is internally inconsistent in ways that do not affect the calculation:
  `/hohQualifyingPerson` points at an id absent from the empty `/familyAndHousehold`, and the
  last name reads "Head of Household" while `/filingStatus` is `single`.

## 2. Fact mapping (actual schema, no invented ids)

Every id below is registered: `us.filing_status`, `us.taxpayer.marital_status_dec31`,
`us.taxpayer.dob` (generic inputs, `rules/mod.rs`), `us.taxpayer.can_be_claimed_as_dependent`
(read by `eic.rs` `eligibility`), and `eic.rs` `OWNED` questions. Document boxes use the
`w2` and `1099-g` kinds (`rules/document_fields.rs`; Schedule 1 line 7 reads `us.1099-g.*.box1`,
line 25b reads `us.1099-g.*.box4`).

| Upstream fact | Fixture input | Status |
|---|---|---|
| `/filingStatus` = single | `us.filing_status = "single"` | kept |
| `/maritalStatus` = single | `us.taxpayer.marital_status_dec31 = "unmarried"` | kept; Pub 501 (2025) p.6 term |
| filer `dateOfBirth` 1985-01-23 | `us.taxpayer.dob` | kept (synthetic; age 40 at end of 2025) |
| filer `canBeClaimed` false | `us.taxpayer.can_be_claimed_as_dependent = false` | kept |
| `/eitcQcOfAnother` false | `us.taxpayer.is_qualifying_child_of_another = false` | kept |
| `/eitcHadImproperClaims` false | `us.eic.prior_disallowance = "none"` | kept |
| W-2 `writableWages` 7300, `writableFederalWithholding` 300 | `w2` boxes 1, 2 | kept |
| 1099-G `amount` 8502, `writableFederalTaxWithheld` 920 | `1099-g` boxes 1, 4 | kept |
| (none) | `us.taxpayer.ssn_valid_for_eic = true` | **SYNTHETIC ADAPTATION** — upstream has only a fictional TIN, no validity statement |
| (none) | `us.main_home_in_us_over_half_year = true` | **SYNTHETIC ADAPTATION** — upstream has a US address and `isUsCitizenFullYear`, not a >½-year main-home statement |

Omitted: all names, addresses, TIN/EIN, payer/employer names and state ids, phone, email,
PIN, bank fields, prior-year AGI, W-2 boxes 3–6 (no asserted TY2025 line reads them), 1099-G
state boxes, and every Direct File flow/UI flag. No dependent or HOH person is imported. Removing
either adaptation leaves EIC unresolved: the engine emits an Error on that id, and export refuses
(regression below), rather than guessing.

## 3. Independent TY2025 derivation

Registered sources (hashes verified against `research/sources/*.toml` before use):
`irs.f1040.2025` (`3d31c226…`), `irs.f1040s1.2025` (`8dafec71…`), `irs.i1040gi.2025`
(`482e9c48…`; PDF page = printed page), `irs.p596.2025` (`29e8c669…`), `irs.f1040sei.2025`
(`b6dab525…`), `irs.p501.2025` (`288b62a4…`). Amounts are whole dollars; the inputs are whole
dollars, so no rounding step changes any value.

| Line | Value | Source and arithmetic |
|---|---|---|
| 1040 l1a, l1z | 7,300 | W-2 box 1; f1040 (2025) p.1 line 1z adds 1a–1h |
| Sch 1 l7 | 8,502 | i1040gi p.89 "Line 7 Unemployment Compensation": report 1099-G box 1; no repayment |
| Sch 1 l10; 1040 l8 | 8,502 | f1040s1 (2025) line 10 = lines 1–7 + 9; f1040 line 8 |
| 1040 l9 | 15,802 | 7,300 + 8,502 (f1040 line 9) |
| l10 | 0 | no Schedule 1 Part II adjustment |
| l11a, l11b | 15,802 | f1040 (2025) lines 11a and 11b |
| l12e | 15,750 | f1040 (2025) p.2 margin "Single … $15,750"; i1040gi p.34 line 12e: no 12a–12d box applies |
| l13a, l13b, l14 | 0, 0, 15,750 | no QBI, no Schedule 1-A item (age 40) |
| l15 | 52 | 15,802 − 15,750 |
| l16 | 6 | i1040gi p.68 Tax Table row "50 – 75", Single column = 6 |
| l18, l22, l24 | 6 | no Schedule 2/3 amounts, no credits on line 19 |
| l25a | 300 | i1040gi p.39 line 25a: W-2 box 2 |
| l25b | 920 | i1040gi p.39 line 25b: federal tax withheld on unemployment, 1099 box 4 |
| l25d | 1,220 | 300 + 920 |

EIC (i1040gi pp.40–47; Pub 596 (2025) p.9):

| Step | Branch |
|---|---|
| Step 1 q.1 (p.40) | no qualifying child: is line 11b 15,802 < 19,104? **Yes** |
| Step 1 q.2–4 | SSN valid for EIC (adaptation); no Form 2555; not a nonresident alien (upstream full-year citizen) |
| Step 2 (p.40) | investment income = 2a 0 + 2b 0 + 3b 0 + 7a 0 = 0 ≤ 11,950; no Sch E/8814/passive (q.4) |
| Step 3 (p.41) | no child meets the conditions (no household members) → Step 4 |
| Step 4 (pp.41–42) | q.1 single, not MFS/HOH; q.2 born 1985-01-23, after Dec 31 1960 and before Jan 2 2001 → Yes; q.3 main home (adaptation) Yes; q.5 not a qualifying child of another; q.6 cannot be claimed |
| Step 5 (p.42) | q.1 no clergy/church SE; worksheet: l1 = 1040 l1z 7,300; l2 0; l3 7,300; l4 0; **l5 earned income 7,300**. Unemployment is not earned income (Pub 596 (2025) p.9 "Income That Is Not Earned Income"; it is on Sch 1, not line 1z). q.2 not self-employed → Worksheet A; q.3 7,300 < 19,104 |
| Worksheet A (p.46) | l1 7,300; **l2 560** = EIC Table p.50 row "7,300 – 7,350", Single/0 children; l3 = 1040 l11b 15,802; l4 lines 3 and 1 differ → line 5; l5 no qualifying child and 15,802 is **not** < 10,620 → **251** = EIC Table p.51 row "15,800 – 15,850", Single/0 children; **l6 = min(560, 251) = 251** |

| Line | Value | Arithmetic |
|---|---|---|
| l27a, l32 | 251 | Worksheet A line 6; no ACTC/AOTC/adoption/Sch 3 |
| l33 | 1,471 | 25d 1,220 + 26 0 + 32 251 |
| l34, l35a | 1,465 | 1,471 − 24 6; whole overpayment refunded |
| Schedule EIC | not attached | f1040sei (2025) p.1: "Complete and attach … only if you have a qualifying child" |

The pilot's distinct edge is Worksheet A Part 2: AGI exceeds earned income only because of
non-earned unemployment, so the AGI table row (251) is below the earned-income row (560). The
existing EIC fixtures have AGI equal to earned income or no 1099-G income.

Comparison with upstream TY2024 YAML (not an oracle): tax 121, EIC 212, refund 1,311 there vs
6, 251, 1,465 here. The differences follow from TY2025's 15,750 standard deduction and the TY2025
EIC Table; they were not reconciled further.

## 4. Engine and package results; defects found

`t4a check` matched all 28 derived lines with no Error or Unsupported diagnostic. Engine output
was not copied into the fixture. Three genuine defects were found while exercising the pilot and
fixed minimally, each with a regression:

1. **Export ignored unresolved EIC diagnostics.** With the SSN or main-home confirmation absent
   the engine correctly emits an Error and leaves line 27a at zero, but `export_pdf` still wrote a
   filing package. `validate_credit_export` now also refuses Error/Unsupported diagnostics on EIC
   ids (`us.eic.*`, `*ssn_valid_for_eic`, `*eic_home_in_us_confirmed`,
   `*eic_born_died_without_ssn_confirmed`, `us.main_home_in_us_over_half_year`,
   `us.mfs.separated_spouse_rule`), citing i1040gi pp.40–43. Opting out (line 27c) still exports.
   (Extended to shared ids by emitting rule in t1253; see §5.)
2. **Schedule EIC was attached without a qualifying child** whenever line 27a > 0. It is now
   attached only when `us.eic.qualifying_children > 0` (f1040sei (2025) p.1).
3. **The UI could not enter this return or show a refusal.** The required
   `us.taxpayer.marital_status_dec31` question was a choice with no choices; it now offers
   `married` / `unmarried` (Pub 501 (2025) p.6; the rules distinguish only `married`, and
   both values were already used by fixtures). The Tax Documents view gained
   "+ Add 1099-G (Unemployment)" with boxes 1 and 4 only (no payer field is registered for
   1099-G). The Export view swallowed failures in `console.error` and left an earlier success
   on screen; it now clears the previous result and shows the refusal in an alert.

Regressions: `crates/t4a-session/tests/eic_agi_pilot.rs` (package forms `f1040`, `sch1`;
extractor read-back of printed lines; refusal on missing SSN/main-home evidence and on Form 8862;
opt-out exports; registered questions/choices); `tauri.spec.ts` (1099-G box mapping); the
browser scenario (all inputs through UI controls, three refusals with no file written, meter,
Forms View including Worksheet A lines 2 and 5, actual export read back with `t4a extract`).

## 5. Limitations and open items

- The SSN and main-home confirmations are adaptations, not upstream statements; the upstream
  loader/defaults could not be inspected (§1).
- **Shared-id EIC boundaries are export-blocking (follow-up t1253).** The EIC rule reports some
  boundaries on facts other rules also use, so the id test above missed them. Export now also
  refuses every Error/Unsupported diagnostic *emitted by an EIC rule node*
  (`t4a_fed_2025::is_eic_node`: `us.eic.*`, `us.scheic.*`, `us.f1040.ws.eic_*`; the graph keeps
  diagnostics per emitting node, `Graph::diagnostics_by_node`), whatever ids it names and without
  reading message text. A unit test checks those prefixes match exactly the nodes `eic.rs`
  registers. An audit of every emission site in `eic.rs` found these shared ids (all now
  covered) besides the EIC-specific ones already handled:

  | Diagnostic id | Raised when (actual rule) | Source checked (cached, hash = registry) |
  |---|---|---|
  | `us.sch1.l5` | Schedule E amount nonzero | i1040gi (2025) p.40 Step 2 q.4 → Pub 596 Worksheet 1 |
  | `us.sch1.l8l` | personal-property rental income nonzero | same, "rental of personal property not used in a trade or business" |
  | `us.f8814.l12` | Form 8814 amount nonzero | same, Form 8814 bullet |
  | `us.schf.l34` | farm profit/loss nonzero | p.47 Worksheet B line 2a (Schedule F line 34) |
  | `us.f4797.l7` | Form 4797 amount nonzero **and** investment income > $11,950 | p.40 Step 2 q.2–3; p.43 "Form 4797 filers" |
  | `us.w2.*.box13.statutory` | any W-2 box 13 statutory employee checked | p.42 Step 5 q.2; p.47 Worksheet B line 3 |
  | `us.person.N.relationship` (Error) | competing claim without `taxpayer_is_parent`/`other_claimant_is_parent` | p.41 Step 3; p.44 "Qualifying child of more than one person" |

  No formula, eligibility test or opt-out rule changed; the boundaries stay Unsupported. Zero or
  removed amounts, an unchecked statutory box, a 4797 amount at or under the investment limit, and
  answered parent facts raise nothing, so they do not block. Electing out (line 27c) stops the
  eligibility rule raising its diagnostics, so its boundaries no longer block; the competing-claim
  Error is raised by the child-count rules regardless and still blocks, because the dependency
  rules (`filing_status.rs`) raise the same missing-facts Error independently. An opt-out also
  leaves independent credit blockers in force (tested with the Schedule 8812 excluded-income
  addback). Regressions: `crates/t4a-session/tests/eic_shared_boundaries.rs` (each boundary from
  real synthetic inputs on this pilot; asserts severity, ids and the EIC emitting node, refusal
  naming the id, and that an existing file at the destination is left byte-for-byte unchanged)
  and the browser scenario "EIC boundary on a shared line" (Schedule E entered in the interview).
- **Browser coverage is Schedule E only.** Schedule F and Schedule 1 line 8l amounts are interview
  money questions too, but one shared-line scenario covers the export path. The statutory box 13
  is not in the W-2 document editor; Form 4797 line 7 and Form 8814 line 12 have no interview
  question; and person facts (`us.person.*`) appear only as unexpanded `*` templates with no way
  to add a person. Those boundaries rely on the Session tests; no UI was added for testing.
  The money control cannot clear an answer (blank saves 0.00).
- **Non-EIC boundaries (original audit; refusal gap resolved by t1317):** Schedule E, Form 8814 and Schedule F inputs
  are also unimplemented-form boundaries in their own rules (`us.sch1.l5`, `us.f1040.l16`,
  `us.sch1.l6` nodes report the input whenever it is supplied, even 0), and a statutory W-2 is a
  document-rule boundary on `us.w2.N.box13.statutory`. The t1317 common filing gate now
  refuses these even after EIC opt-out, along with the dependency rules' competing-claim
  Error and every other current Error/Unsupported. The calculations and their diagnostics
  are unchanged. See `docs/ENGINE_API.md` and `crates/t4a-session/tests/filing_export.rs`.
- The browser test reads the flattened package with the project's own extractor; it checks
  values by official field rectangle but cannot see Schedule EIC pages (unclassified by the
  extractor), so Schedule EIC absence is asserted by page count (5) and by the Rust test.
- Only W-2 boxes 1–6/15–17 and 1099-G boxes 1/4 are editable in the documents UI.
- Installed-package and human screen-reader acceptance remain open (docs/DESKTOP_VALIDATION.md).
- This is one case. The coordinator reviewed it directly against the IRS pages and merged it
  (0629118, acceptance recorded in 1b941c9, on local `main` before t1253). The independent
  second derivation (t1251) was set aside, not merged, and is not an oracle.

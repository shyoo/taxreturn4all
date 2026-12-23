# Synthetic parity runs

These made-up returns exercise the engine and its official-form PDF output.
`t4a parity` can also read official-form lines from a supplied synthetic comparison PDF
(the *oracle*) and compare them with our engine and our own printed return. The owner
or an agent can obtain that PDF through a licensed program's ordinary user interface,
under [docs/CLEANROOM.md](../../docs/CLEANROOM.md).

Nobody reverse engineers the oracle, and nobody files or pays anything with it.
Disagreements are resolved from IRS/FTB sources.

## Scenarios (TY2025)

| Scenario | Covers | Forms we print |
|---|---|---|
| `parity-2025-p01-single-w2` | Single, W-2 and interest, standard deduction, CA | 1040, 540 |
| `parity-2025-p02-mfj-investor` | MFJ, two W-2s over the Additional Medicare threshold, interest, dividends, two 1099-B sales, itemized (SALT, charity), NIIT, CA standard deduction | 1040, Sch 2, A, B, D, 8959, 8960, 1040-V, 540 |
| `parity-2025-p03-hoh-children` | HOH, two children, EIC, child tax credit, CalEITC and young child credit | 1040, Sch EIC, 8812, 540, 3514, 3532 |
| `parity-2025-p04-self-employed` | Single sole proprietor, SE tax, QBI deduction; **federal only** | 1040, Sch 1, 2, C, SE, 8995, 1040-V |
| `parity-2025-p05-retirees` | MFJ over 65, Social Security, pension, IRA distribution, senior deduction, CA | 1040, Sch 1-A, B, 540, Sch CA, 5805 |
| `parity-2025-p06-foreign-accounts` | Single, Korean financial-interest accounts, Schedule B Part III; federal only | 1040, Sch B |
| `parity-2025-p07-hoh-divorced-student` | HOH after final divorce before 2025, adult full-time student and younger child; 3532 marital/student questions | 1040, Sch EIC, 8812, 540, 3514, 3532 |
| `parity-2025-p08-hoh-dependent-parent` | HOH surviving spouse (spouse died before 2025), dependent parent qualifying relative, ODC on Sch 8812, CA dependent exemption, 3532 lines 1b/2d/3a-3b/4/5 | 1040, Sch 8812, 540, 3532 |
| `parity-2025-p09-dependent-care` | MFJ, two children, Form 2441 monthly earned-income/student deemed income & employer dependent care benefits, Sch 3 line 2, Sch 8812 CTC, CA FTB 3506 | 1040, Sch 3, 2441, Sch 8812, 540, 3506 |
| `parity-2025-p10-education-8863` | MFJ, two students on Form 8863 (per-period AOTC with excess scholarship + LLC), Sch 3 line 3, Form 1040 lines 20/29, CA 540 | 1040, Sch 3, 8863, 540 |

Every scenario runs with no Error or Unsupported diagnostic, and round-trips through our
own printout with every compared line matching (`crates/t4a-cli/tests/parity.rs`).
That checks internal consistency, not independent tax correctness. P07–P10's source-derived
lines have not yet been compared with an independently supplied printout.
P07–P10 also assert independently source-derived Federal and California totals;
see [P07](../../research/P07-HOUSEHOLD-2025.md), [P08](../../research/P08-DEPENDENT-PARENT-2025.md),
[P09](../../research/P09-DEPENDENT-CARE-2025.md), and [P10](../../research/P10-EDUCATION-8863-2025.md).
External run provenance is kept privately.

## Running one

Keep every file below **outside the repository**: entry sheets, the identity file, the
oracle's PDF and the report. None of them is committed.

1. **Entry sheet.**
   `cargo run -q -p t4a-cli -- entry-sheet fixtures/parity/2025/<id>.toml > <outside>/<id>.md`.
   It gives the situation in words, every answer the engine uses, and each source document
   box by box. Where the oracle asks something the sheet does not cover, choose the answer
   that adds nothing (no, none, zero) and write it down in the run record. A scenario that
   opts out of a credit (`us.eic.opt_out`, `ca.ftb3514.opt_out`) has income above that credit's
   limit, so the oracle should compute zero for it. If it computes a credit, that is a real
   difference.
2. **Identity file.** Use a made-up name, address and SSN in the oracle, and enter the same
   ones in a small TOML file, so that our printout can include forms that need them:

   ```toml
   "id.taxpayer.name" = "Pat Example"
   "id.taxpayer.ssn" = "<the nine digits you typed>"
   "id.spouse.name" = "Sam Example"
   "id.spouse.ssn" = "<the nine digits you typed>"
   ```

   Only `id.*` keys are accepted; tax facts belong in the scenario.
3. **Oracle.** Start a new return, enter the sheet, and do not e-file or mail it. Save the
   complete return, with every form and schedule, as one PDF. Note the software name and
   exact version.
4. **Compare.**
   `cargo run -q -p t4a-cli -- parity fixtures/parity/2025/<id>.toml --oracle <pdf> --identity <identity.toml> --out <outside>/<id>-report.md`.
   The report path must not exist yet. The command never overwrites a file and refuses
   paths inside the repository. To look at both returns side by side,
   `t4a pdf <scenario> --identity <identity.toml> --out <outside>/<id>-ours.pdf` prints ours.
5. Keep any run provenance privately.

## Reading the report

Line statuses:

- `match`: the oracle prints what we print. Blank, zero and an unchecked box read the same.
- `DIFFER`: the oracle prints a different value. Resolve it from the IRS/FTB sources, not by
  copying the oracle. If the sources support the oracle, fix our rule and cite the source.
  If they support us, document the source-backed discrepancy privately.
- `NO RULE`: the oracle fills a line our engine never computes, which is a coverage gap.
- `RENDER`: the oracle agrees with our printout, but our printout disagrees with our engine.
  That is a bug in our PDF export, not a tax question.

Verdicts:

- **NOT COMPARABLE**: the engine reported an Error or Unsupported diagnostic. No line is
  trusted, because a line downstream of an unsupported path can look right by accident.
- **DIFFERENCES**: some line or form differs. Forms filed by only one side are listed.
- **MATCH ON COMPARED LINES**: every compared line matches. This is *not* a claim that the
  returns are identical. The report's "Not compared" list must still be checked by eye:
  - oracle pages that were not read (its worksheets and statements, and any official form
    the reader has no field map for);
  - forms in our printout the reader cannot read (today 1040-V, Schedule EIC, FTB 5805,
    and others without a field map in `crates/t4a-extract`);
  - identity, address, date and free-text fields, which are never read.

The scenario's `[expected]` table is never consulted. A line matches only when the oracle's
printed value equals ours.

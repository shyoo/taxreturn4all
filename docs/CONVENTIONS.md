# Conventions

These conventions bind every crate, spec, and fixture. Change them deliberately and update every user
in the same commit.

## Workspace layout

```
crates/
  t4a-money/         exact Money (integer cents) + Rate (rational); no floats anywhere
  t4a-graph/         fact-graph engine: nodes, dependencies, recompute, explanation trace
  t4a-model/         taxpayer input model (people, filing status, source documents), save-file schema
  t4a-fed-2025/      federal rules + parameters for tax year 2025 (immutable)
  t4a-fed-2026/      federal rules + parameters for tax year 2026
  t4a-state/         StateModule trait + registry
  t4a-ca-2025/       California rules + parameters for tax year 2025 (immutable)
  t4a-ca-2026/       California rules + parameters for tax year 2026
  t4a-ny-2025/       New York rules + parameters for tax year 2025 (immutable)
  t4a-ny-2026/       New York rules + parameters for tax year 2026
  t4a-states-common/ shared helpers for sub-federal state modules
  t4a-states-2025/   50 remaining sub-federal jurisdictions for TY2025 (immutable math)
  t4a-states-2026/   Wave-1 TY2026 sub-federal jurisdictions
  t4a-pdf/           official-PDF filling, field maps, package assembly
  t4a-extract/       redacting text-layer extractor for official 2025 US/CA/NY PDFs
  t4a-import/        1099-B CSV, prior-year .t4a YoY/carryovers, offline W-2/1099 PDF scan
  t4a-session/       stateful session API, encryption, filing gate, and UI stdio test driver
  t4a-cli/           headless CLI: check, pdf, parity, entry-sheet, extract, import-pdf
  t4a-testkit/       cross-state 8-check conformance harness and repo checks
app/                 Tauri 2 desktop app (src-tauri/ + SvelteKit 5 frontend)
formal/              Z3 bracket/invariant proofs, TLA+ TLC specs, and Lean 4 proofs
forms/official/      official blank IRS/FTB PDFs committed in git; copyright-restricted state
                     DOR blanks (NYS-DTF and others) live in research/cache/ (or $T4A_CACHE_DIR)
forms/<year>/        field maps: <form>.fields.toml
research/
  sources/*.toml     registry of every IRS/FTB/state DOR document relied on (URL, revision, sha256)
  cache/             downloaded copies (gitignored; `cargo xtask fetch-sources`)
  specs/<year>/<jur>/ per-form and per-state specs, written from official instructions
fixtures/            scenarios: ats/<year>/, ftb/<year>/, parity/<year>/, states/<year>/,
                     synthetic/<year>/; never real taxpayer data
scripts/             Windows desktop build and packaging helpers (deploy.ps1)
xtask/               repo tasks (pii-scan, fetch-sources, pdf-fields, coverage-report, verify-formal)
```

## Line identifiers

Every form line, worksheet line, and derived fact has a stable string id:

```
<jurisdiction>.<form>.<line>      us.f1040.l1z   us.sch1.l8z   us.f8949.a.l1   ca.f540.l17
<jurisdiction>.<form>.ws.<name>.<line>    us.f1040.ws.qdcgt.l25   (worksheet lines)
<jurisdiction>.param.<name>       us.param.std_deduction.mfj  (parameters)
```

- Jurisdiction: `us` or the lowercase USPS state code (`ca`, `ny`, ...).
- Form: lowercase, no punctuation: `f1040`, `sch1`, `scha`, `schd`, `f8949`, `f8889`, `f540`, `schca`.
- Line: `l` + the line number exactly as printed, lowercased (`l1a`, `l1z`, `l25d`). Sub-columns
  append `.<col>` (`us.schd.l1a.d`). Per-person or per-copy forms add an instance segment after the
  form: `us.f8889.taxpayer.l13`, `us.schc.0.l31`.
- The tax year is not in the id; it is implied by the crate (`t4a-fed-2025`).
- PDF maps reserve `l0` for unnumbered headers/checkboxes. Repeated table rows append a
  zero-based row segment after the line (`us.schb.l1.0.payer`); repeated numbered parts
  add a part segment before the line (`us.f8949.short.l1.0.d`). Identity fragments use
  `id.taxpayer.name.first`, `id.taxpayer.ssn`, etc., and always have `pii = true`.
  See [PDF.md](PDF.md) for map coverage, rectangles and rendering limitations.

## Source registry

One TOML file per topic or jurisdiction under `research/sources/` (several files so parallel work
does not collide). Ids are unique across all files. `cargo xtask fetch-sources` downloads into
`research/cache/` (or `$T4A_CACHE_DIR`) and verifies the hashes across `us` and all 52 sub-federal
jurisdictions.

```toml
[[source]]
id = "irs.i1040gi.2025"            # <publisher>.<document>.<edition year>
title = "2025 Instructions for Form 1040"
publisher = "IRS"                  # IRS | FTB | NYS-DTF | State DOR | Congress | Treasury | FinCEN
url = "https://www.irs.gov/pub/irs-prior/i1040gi--2025.pdf"
revision = "2025"                  # the edition printed on the document itself
retrieved = "2026-10-21"
sha256 = "<hex of the exact file read; HTML is hashed without its <script> elements>"
```

irs.gov/pub/irs-pdf/ always serves the newest edition; once a newer one appears, the prior edition
moves to irs.gov/pub/irs-prior/<name>--<year>.pdf. Always check the edition printed on the document.

## Citations

Every parameter value and every line computation carries at least one citation string:

```
"i1040 (2025) p.34, Line 16"            form instructions: page + line
"f1040 (2025) line 11"                   the form itself
"IRC §1(j)(2)"                           statute
"Rev. Proc. 2024-40 §2.01"               inflation adjustments (adjusted items are in §2)
"P.L. 119-21 §70104"                     legislation
"Pub 590-B (2025) Worksheet 1-1"         publication
"FTB 540 Booklet (2025) p.12, Line 18"   California
"R&TC §17052"                            California statute
```

Citations are checked against the cached source in review. "From memory" is never a citation.

## Parameters

Yearly numbers live in `crates/t4a-<jur>-<year>/params.toml` (and `phase*-params.toml`), or
`crates/t4a-states-<year>/params/<st>.toml`, never as literals in code:

```toml
# illustrative shape only — values must come from the cited source
[std_deduction]
source = "Rev. Proc. 2024-40 §3.15; as amended by <law> §<sec>"
single = "0"
mfj = "0"
```

Amounts are strings (parsed into `Money`); rates are percent strings (`"22"`, `"15.3"`).

## Scenario files

Tests, the CLI, the ATS corpus and the parity harness all use one scenario format
(`fixtures/**/<id>.toml`). Identity fields (names, SSNs, addresses) are never included; they do not
affect computation.

```toml
[meta]
id = "ats-2025-s01"
tax_year = 2025
jurisdictions = ["us", "ca"]
provenance = "irs-ats"             # irs-ats | ftb-test | synthetic | parity-oracle
source = "irs.p1436.2025 Scenario 1"
notes = ""

[facts]                            # taxpayer answers, by fact id
"us.filing_status" = "mfj"         # single | mfj | mfs | hoh | qss
"us.taxpayer.dob" = "1960-05-01"
"us.spouse.dob" = "1962-03-15"
"us.dependents.0.relationship" = "son"

[[documents]]                      # source documents; boxes become facts us.<kind>.<n>.box<box>
kind = "w2"                        # w2 | 1099-int | 1099-div | 1099-b | 1099-r | 1099-sa | 5498-sa | 1098 | ...
owner = "taxpayer"                 # taxpayer | spouse
boxes = { "1" = "50000.00", "2" = "4000.00", "12a.code" = "W", "12a.amount" = "1200.00" }

[expected]                         # line id -> value; only lines the source actually states
"us.f1040.l1a" = "50000"
"us.f1040.l11" = "48000"
```

For partial source packages, `[meta]` may additionally contain:

```toml
required_forms = ["us.f8911"]
expected_unsupported = ["us.f8911"]
```

`required_forms` contains form prefixes, not individual line IDs. The CLI emits a
source-cited Unsupported diagnostic if a required prefix has no registered derived
rules. This is a presence check; existing engine diagnostics still check partial
form coverage. `expected_unsupported` must match specific Unsupported diagnostic
IDs: missing expectations, unexpected boundaries, and all Error diagnostics fail
`t4a check`. Notes must explain every boundary. A matching partial oracle is not a
filing-ready return. Raw source entries for unimplemented forms may be preserved as
`us.<form>.input.*`; never override a computed line or treat an unsupported zero as
an expected return amount. When a boundary becomes supported, rebuild the oracle
independently before removing that expectation.

## Money

- Use `t4a_money::Money` / `Rate`. Floats are a compile error (`clippy::float_arithmetic = deny`).
- Lines are computed in cents and rounded where the form says to; this project follows the IRS
  "round off to whole dollars" election for every line, where the election applies. Round with
  `Money::round_dollars` at the line boundary, not inside intermediate arithmetic, unless a
  worksheet says otherwise.

## Specs

One file per form or worksheet, `research/specs/<year>/<jur>/<form>.md`, following
`research/specs/TEMPLATE.md`. A spec is written by one agent and verified line-by-line by another
before implementation; the verifier signs the header.

## PII

- No real names, SSNs/ITINs, EINs, addresses, account numbers, or real amounts from a real return ever
  enter the repo, a commit message, an issue, a task instruction, or a log.
- The `pre-commit` hook (`git config core.hooksPath .githooks`) runs `cargo xtask pii-scan --staged`.
  It matches SSN/EIN shapes and terms from a local denylist kept *outside* the repo
  (`~/.taxreturn4all/pii-denylist.txt` or `$T4A_PII_DENYLIST`).
- Private regression data (line values extracted from the owner's real returns, identity stripped)
  lives outside the repo; tests reach it through `$T4A_PRIVATE_FIXTURES` and skip when it is unset.
- Delegated agents never read any local folder holding real taxpayer returns or any real return.

## Tests

- Unit tests next to the code (`#[cfg(test)]`); scenario tests in `crates/<crate>/tests/`.
- Every worked example in a publication or instruction booklet that a spec cites becomes a test,
  named after its source (`pub590b_2025_worksheet_1_1_example`).
- Required before any commit: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace`, `cargo xtask pii-scan`.

# Test Fixture Corpus

This directory houses test scenario files in the standard TOML format described in
[`docs/CONVENTIONS.md`](../docs/CONVENTIONS.md#scenario-files).

## Directory Organization

```
fixtures/
  ats/<year>/       IRS Modernized e-File (MeF) Assurance Testing System (ATS) scenarios
  ftb/<year>/       California Franchise Tax Board (FTB) PATS / developer test scenarios
  parity/<year>/    Synthetic scenarios for official-form comparison and regression tests
  states/<year>/    Per-state scenarios across TY2025 (`52` jurisdictions) and TY2026
  synthetic/<year>/ Handcrafted test scenarios targeting specific rules, limits, or edge cases
```

`ats/2025/` fixtures are **partial answer keys**: their printed PDFs follow a draft form with
pre-P.L. 119-21 amounts and omit lines behind engine boundaries. Values unaffected by P.L. 119-21
(or explicitly re-derived under enacted TY2025 law) are verified by `t4a check` alongside declared
`expected_unsupported` boundaries; unsupported downstream totals are omitted. See
[research/ats-2025.md](../research/ats-2025.md) and [`docs/PLAN.md`](../docs/PLAN.md) §4.4.

## No-PII Rule (Hard Invariant)

- **No real taxpayer data.** Never commit real taxpayer data, names, real SSNs/ITINs, real EINs,
  or real addresses.
- **Fictitious data scrubbing.** Even for official government test packages (IRS ATS or FTB PATS)
  which use fictitious taxpayer identities, **all names, SSNs/ITINs, EINs, and street addresses
  must be omitted**. They do not affect tax calculations.
- Only dates of birth, relationships, filing statuses, and other computation-relevant facts are kept.
- Every commit is guarded by `cargo xtask pii-scan`, which checks staged changes against denylists
  and SSN/EIN format patterns.

## Scenario Format

Each fixture is a `.toml` file with the following sections:
- `[meta]`: metadata including `id`, `tax_year`, `jurisdictions`, `provenance`, `source`, `notes`
- `[facts]`: taxpayer inputs using stable fact IDs (`us.filing_status`, `us.taxpayer.dob`, etc.)
- `[[documents]]`: source documents (`w2`, `1099-int`, `1099-div`, `1099-r`, etc.) and their box amounts
- `[expected]`: expected line values using line IDs (`us.f1040.l1a`, etc.) for values explicitly stated or verified

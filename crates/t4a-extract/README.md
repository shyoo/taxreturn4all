# `t4a-extract`

Redacting extractor for official 2025 US, California, and New York individual income tax return printouts.

This crate extracts line values and monetary amounts from flattened PDF return printouts (including long printouts) where AcroForm fields have been stripped into static text layers. It produces a redacted JSON seed file or scenario TOML table suitable for test verification and engine parity testing without exposing taxpayer PII.

Extraction is a candidate transcription, not a verified answer key. Check form/page recognition,
line associations and missing values before using `[expected]`. Missing lines are not inferred
zeros. Extracted final totals are not independent inputs with which to test the calculation.

Whole-dollar tokens ending with a decimal point (for example, the invented `24,680.`) normalize
to whole dollars. A worksheet mentioning a form title is excluded unless its header/footer also
has that form's official edition marker or OMB heading; California pages use their printed
form/page barcodes or an edition-and-side marker in the header/footer (for example,
`Schedule CA (540) 2025 Side 1`). Both printed side/edition orders are recognized for every
supported FTB side, including when a barcode is rendered as an image. Body-only references,
prior-year footers and incomplete side/edition markers do not establish recognition.
This is a recognition guard, not proof of arbitrary print-layout compatibility.

Exact reprints of singleton summary-form pages are excluded from instance numbering only when
their content bytes, resource bindings and positioned text agree. `duplicate_pages_skipped`
reports how many were skipped; `pages_recognised` and `per_form_page_counts` still count physical
pages. Different copies keep separate instance IDs. Repeatable business, transaction and
per-person forms are never deduplicated. Identity text participates in the comparison in memory
only and is never written. Differently encoded reprints may remain separate; do not merge them
just because totals match.

---

## Privacy by Construction

The extractor is designed so that no PII can pass through the output, logs, or error diagnostics:

1. **Strict Non-PII Allowlist**:
   Only fields with `pii = false` and kind `MoneyDollars`, `MoneyCents` or `Checkbox` are candidates for value matching. A token whose centre lies inside any other field's rectangle (identity, SSN, bank, date or free-text boxes) is discarded before the matching tolerance is applied, so a short account number or a date can never be carried into a neighbouring money box. All identity names, SSNs, ITINs, EINs, addresses, phone numbers, bank accounts, and free-form text are dropped unconditionally.

2. **Strict Amount Token Validation**:
   - Accepts only tokens matching strict amount syntax: optional leading minus sign or enclosing parentheses, optional `$`, digits with optional standard commas, and optional decimal cents or a final whole-dollar decimal point.
   - Rejects any token containing any alphabetic characters (except valid checkbox tokens `"X"`, `"✓"`, `"1"` inside mapped checkbox rectangles).
   - Rejects any 9-digit run (`\d{9}`) to prevent bank routing numbers, SSNs, or unformatted EINs from being captured as numbers.
   - Rejects tokens matching SSN (`\d{3}-\d{2}-\d{4}`), EIN (`\d{2}-\d{7}`), or phone number (`\d{3}-\d{3}-\d{4}`) formats.

3. **No Token Text in Logs or Errors**:
   Error messages, logs, and console output report only page numbers, form identifiers, and counts (total pages, recognized pages, matched values, unmatched amount counts). Raw token text is never printed or logged.

4. **Working Tree Safety Guard**:
   The extractor strictly refuses to write output files inside the repository working tree. Output must be directed to an external path (e.g. `%TEMP%` or a caller-controlled private directory outside git).

---

## Coordinator Instructions: Running on Private Returns

The coordinator can run extraction on a private return using the `t4a` CLI.

### 1. Extract to JSON

Extract line values to an external JSON file:

```bash
cargo run --release -p t4a-cli -- extract "C:\path\to\private_2025_return.pdf" --out "C:\path\to\output\seed_2025.json"
```

Output JSON format:
```json
{
  "tax_year": 2025,
  "pages_total": 227,
  "pages_recognised": 34,
  "per_form_page_counts": {
    "f1040": 2,
    "f540": 6,
    "f8949": 4,
    "sch1": 2,
    "schc": 4,
    "schca": 6,
    "schd": 2
  },
  "values": {
    "us.f1040.l1a": "55000",
    "us.f1040.l7a": "-1500",
    "us.schc.0.l31": "50000",
    "us.schc.1.l31": "20000",
    "us.f8949.0.short.l1.0.d": "4200",
    "ca.f540.l12": "55000"
  },
  "unmatched_amount_count": 82
}
```

### 2. Extract as Scenario Expected Table (`--as-scenario`)

Extract values directly formatted as a scenario file with an `[expected]` table:

```bash
cargo run --release -p t4a-cli -- extract "C:\path\to\private_2025_return.pdf" --out "C:\path\to\output\seed_2025.toml" --as-scenario
```

The resulting file can be inspected or diffed against `t4a check`:
```bash
cargo run --release -p t4a-cli -- check "C:\path\to\output\seed_2025.toml"
```

---

## Form Coverage

The extractor embeds `62` official 2025 form field maps (`EMBEDDED_MAPS` in `src/extract.rs`), covering 100% of mapped US, California, and New York forms:
- **Federal (`31`):** `f1040`, `f1040sr`, `f1040v`, `sch1`, `sch1a`, `sch2`, `sch3`, `scha`, `schb`, `schc`, `schd`, `sche`, `scheic`, `schse`, `sch8812`, `f2210`, `f2441`, `f4562`, `f5329`, `f6251`, `f7206`, `f8283`, `f8582`, `f8606`, `f8863`, `f8880`, `f8889`, `f8949`, `f8959`, `f8960`, `f8995`.
- **California (`10`):** `f540`, `f540nr`, `schca`, `schcanr`, `f3506`, `f3514`, `f3532`, `f3801`, `f3885a`, `f5805`.
- **New York (`21`):** `it201`, `it201att`, `it201v`, `it203`, `it203att`, `it203b`, `it2`, `it1099r`, `it112r`, `it196`, `it209`, `it213`, `it214`, `it215`, `it216`, `it225`, `it227`, `it272`, `it360_1`, `it2105_9`, `y203`.

Multi-instance pages (e.g. multiple Schedule C businesses or Form 8949 continuation pages) are assigned instance indices according to `docs/CONVENTIONS.md` (`us.schc.0.l31`, `us.schc.1.l31`, `us.f8949.1.short.l1.0.d`). Schedule C and Form 8949 always carry the index; every other form writes its first copy under the plain engine line id (`us.f1040.l11`) and only later copies get an index.

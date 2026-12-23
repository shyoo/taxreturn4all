"""Extract published FTB cells, never compute expected tax from our rules.

Requires PyMuPDF. Run `cargo xtask fetch-sources`, then
`python research/extract_ca_tax_table_2025.py`. The output is an intentionally
tracked primary-source test corpus, not a build artifact.
"""
import hashlib
from pathlib import Path
import re
import tomllib

import pymupdf

ROOT = Path(__file__).resolve().parents[1]
PDF = ROOT / "research/cache/ftb.p540.2025.pdf"
source = next(s for f in (ROOT / "research/sources").glob("*.toml")
              for s in tomllib.loads(f.read_text(encoding="utf-8"))["source"]
              if s["id"] == "ftb.p540.2025")
assert hashlib.sha256(PDF.read_bytes()).hexdigest() == source["sha256"]
rows = {}
with pymupdf.open(PDF) as doc:
    for page in doc[68:73]:  # printed pp.69-73; p.74 is intentionally blank
        words = page.get_text("words")
        for left, right in [(30, 216), (216, 396), (396, 590)]:
            numeric = [w for w in words if left <= (w[0]+w[2])/2 < right
                       and (160 if page.number == 68 else 117) < w[1] < 740
                       and re.fullmatch(r"\$?[\d,]+", w[4])]
            while numeric:
                baseline = min(w[1] for w in numeric)
                band = [w for w in numeric if abs(w[1] - baseline) < 0.6]
                numeric = [w for w in numeric if w not in band]
                cells = [int(w[4].replace("$", "").replace(",", ""))
                         for w in sorted(band)]
                if page.number == 72 and cells == [100000]:
                    continue  # "OVER $100,000 YOU MUST COMPUTE ..." below last row
                assert len(cells) == 5, (page.number + 1, baseline, cells)
                low, high, *taxes = cells
                assert 0 < high-low <= 100, cells
                assert low not in rows, low
                rows[low] = (high, taxes)
assert len(rows) == 1001, len(rows)
previous = 0
for low, (high, _) in sorted(rows.items()):
    assert low == previous + 1, (previous, low)
    previous = high
assert previous == 100000
out = ROOT / "crates/t4a-ca-2025/tests/data/tax-table-2025.csv"
out.parent.mkdir(parents=True, exist_ok=True)
header = "# FTB 540 Booklet (2025), printed pp.69-73; SHA-256 " + source["sha256"] + "\n"
header += "# Published inclusive whole-dollar bounds. Single=MFS; MFJ=QSS.\n"
header += "at_least,not_over,single,mfj,hoh\n"
out.write_text(header + "".join(
    ",".join(map(str, [low, high, *taxes])) + "\n"
    for low, (high, taxes) in sorted(rows.items())), encoding="utf-8")
print(f"Extracted {len(rows)} contiguous rows to {out.relative_to(ROOT)}")

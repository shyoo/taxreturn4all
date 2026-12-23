"""One-off extraction of public IRS data, never calculated expected tax values.

Requires PyMuPDF (python -m pip install pymupdf). Run after cargo xtask fetch-sources:
    python research/extract_tax_table_2025.py
Reads only the hash-pinned registry PDF; writes the explicitly requested test fixture.
"""
import hashlib
from pathlib import Path
import re
import tomllib

import pymupdf

ROOT = Path(__file__).resolve().parents[1]
PDF = ROOT / "research/cache/irs.i1040gi.2025.pdf"
source = next(s for f in (ROOT / "research/sources").glob("*.toml")
              for s in tomllib.loads(f.read_text(encoding="utf-8"))["source"]
              if s["id"] == "irs.i1040gi.2025")
assert hashlib.sha256(PDF.read_bytes()).hexdigest() == source["sha256"]
rows = {}
with pymupdf.open(PDF) as doc:
    for page in doc[67:79]:
        # The printed table is three panels; each row is six numeric cells.
        for left, right in [(35, 216), (216, 393), (393, 580)]:
            bands = {}
            for x0, y0, x1, y1, text, *_ in page.get_text("words"):
                if not left <= (x0+x1)/2 < right or not 100 < y0 < 750:
                    continue
                if page.number == 67 and y0 < 260:
                    continue
                if not re.fullmatch(r"[\d,]+", text):
                    continue
                ykey = round(y0)  # all six cells share an integer baseline
                bands.setdefault(ykey, []).append((x0, int(text.replace(",", ""))))
            for band in bands.values():
                cells = [v for _, v in sorted(band)]
                if len(cells) != 6:
                    continue
                low, high, *taxes = cells
                if high <= low or high-low > 50:
                    continue
                assert low not in rows, (low, page.number)
                rows[low] = (high, taxes)
assert len(rows) == 2062, len(rows)
previous = 0
for low, (high, _) in sorted(rows.items()):
    assert low == previous, (previous, low)
    previous = high
assert previous == 100000
out = ROOT / "crates/t4a-fed-2025/tests/data/tax-table-2025.csv"
out.parent.mkdir(parents=True, exist_ok=True)
header = "# IRS i1040gi (2025), printed pp.68-79; SHA-256 " + source["sha256"] + "\n"
header += "# Extracted cell values; QSS uses MFJ column. Public-domain IRS data.\n"
header += "at_least,less_than,single,mfj,mfs,hoh\n"
out.write_text(header + "".join(
    ",".join(map(str, [low, high, *taxes])) + "\n"
    for low, (high, taxes) in sorted(rows.items())), encoding="utf-8")
print(f"Extracted {len(rows)} contiguous rows to {out.relative_to(ROOT)}")

"""Extract all published CalEITC rows from the SHA-256-pinned FTB booklet.

Run after cargo xtask fetch-sources, with PyMuPDF installed:
    python research/extract_caleitc_2025.py
The output contains source cells, never calculated credit expectations.
"""
import hashlib
from pathlib import Path
import re
import tomllib

import pymupdf

ROOT = Path(__file__).resolve().parents[1]
PDF = ROOT / "research/cache/ftb.b3514.2025.pdf"
source = next(s for f in (ROOT / "research/sources").glob("*.toml")
              for s in tomllib.loads(f.read_text(encoding="utf-8"))["source"]
              if s["id"] == "ftb.b3514.2025")
assert hashlib.sha256(PDF.read_bytes()).hexdigest() == source["sha256"]
rows = {}
with pymupdf.open(PDF) as doc:
    for page in doc[21:30]:
        for left, right in [(35, 307), (307, 580)]:
            bands = {}
            for x0, y0, x1, y1, text, *_ in page.get_text("words"):
                if not left <= (x0 + x1) / 2 < right or not 150 < y0 < 738:
                    continue
                if not re.fullmatch(r"\$?[\d,]+", text):
                    continue
                bands.setdefault(round(y0), []).append((x0, int(text.replace(",", "").replace("$", ""))))
            for band in bands.values():
                cells = [v for _, v in sorted(band)]
                if len(cells) != 6:
                    continue
                low, high, *credits = cells
                if high - low != 49:
                    continue
                assert low not in rows, (low, page.number)
                rows[low] = (high, credits)
assert len(rows) == 658, len(rows)
previous = 0
for low, (high, _) in sorted(rows.items()):
    assert low == previous + 1, (previous, low)
    previous = high
assert previous == 32900
out = ROOT / "crates/t4a-ca-2025/tests/data/caleitc-2025.csv"
out.parent.mkdir(parents=True, exist_ok=True)
header = "# FTB 3514 Booklet (2025), printed pp.22-30; SHA-256 " + source["sha256"] + "\n"
header += "# Inclusive income endpoints; public FTB table cell values.\n"
header += "at_least,not_over,children_0,children_1,children_2,children_3_plus\n"
out.write_text(header + "".join(
    ",".join(map(str, [low, high, *credits])) + "\n"
    for low, (high, credits) in sorted(rows.items())), encoding="utf-8")
print(f"Extracted {len(rows)} contiguous rows to {out.relative_to(ROOT)}")

"""Extract all eight columns of the official 2025 EIC Table, including footnotes.

Requires PyMuPDF. Run after cargo xtask fetch-sources:
    python research/extract_eic_table_2025.py
The output is public-domain IRS data, not calculated expected credit values.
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
footnotes = []
with pymupdf.open(PDF) as doc:
    for page in doc[48:60]:
        assert "Earned Income Credit (EIC) Table" in page.get_text()
        # Two panels. Ten cells share a baseline; asterisks are cells too.
        for left, right in [(35, 305), (305, 580)]:
            bands = {}
            for x0, y0, x1, y1, text, *_ in page.get_text("words"):
                if not left <= (x0 + x1) / 2 < right:
                    continue
                if page.number == 48 and y0 < 200:
                    continue  # the introductory miniature example is not data
                if not re.fullmatch(r"[\d,]+|\*{1,3}", text):
                    continue
                bands.setdefault(round(y0), []).append((x0, text))
            for band in bands.values():
                cells = [v for _, v in sorted(band)]
                if len(cells) != 10 or not all(re.fullmatch(r"[\d,]+", v) for v in cells[:2]):
                    continue
                low, high = [int(v.replace(",", "")) for v in cells[:2]]
                if not 0 < high - low <= 50:
                    continue
                assert low not in rows, (low, page.number)
                credits = []
                for column, cell in enumerate(cells[2:]):
                    if cell.startswith("*"):
                        # Read the value and exact cutoff from the page's prose,
                        # rather than transcribing the unusual terminal bands.
                        prose = " ".join(page.get_text().split())
                        pattern = (r"at least \$" + f"{low:,}" +
                                   r" but less than \$([\d,]+),.*?your credit is \$(\d+)\.")
                        matches = re.findall(pattern, prose)
                        assert len(matches) == 1, (page.number, low, matches)
                        cutoff, credit = [int(v.replace(",", "")) for v in matches[0]]
                        assert low < cutoff < high
                        footnotes.append((low, cutoff, column, credit))
                        credits.append(credit)
                    else:
                        credits.append(int(cell.replace(",", "")))
                rows[low] = (high, credits)

assert len(rows) == 1374, len(rows)
assert len(footnotes) == 8, footnotes
previous = 1
for low, (high, _) in sorted(rows.items()):
    assert low == previous, (previous, low)
    previous = high
assert previous == 68700

# Split terminal rows at the exact footnote cutoff; the other seven cells are
# unchanged. At and above a column's cutoff it cannot claim any credit.
for low, cutoff, column, credit in footnotes:
    high, credits = rows[low]
    assert credits[column] == credit
    rows[low] = (cutoff, credits)
    remaining = credits.copy()
    remaining[column] = 0
    rows[cutoff] = (high, remaining)

out = ROOT / "crates/t4a-fed-2025/src/data/eic-table-2025.csv"
out.parent.mkdir(parents=True, exist_ok=True)
header = "# IRS i1040gi (2025), printed pp.49-60; SHA-256 " + source["sha256"] + "\n"
header += "# Public-domain extracted cells; terminal footnotes split into exact bands.\n"
header += "# Other includes eligible MFS per the star footnote on each page.\n"
header += "at_least,less_than,other_0,other_1,other_2,other_3,mfj_0,mfj_1,mfj_2,mfj_3\n"
out.write_text(header + "".join(
    ",".join(map(str, [low, high, *credits])) + "\n"
    for low, (high, credits) in sorted(rows.items())), encoding="utf-8")
print(f"Extracted {len(rows)} bands from 1374 rows and {len(footnotes)} footnotes to {out.relative_to(ROOT)}")

#!/usr/bin/env python3
"""Universal Z3 / exact-Fraction verification across 100% of parameter files.

Auto-discovers every parameter TOML under `crates/` (glob `*param*.toml`
recursively plus `crates/t4a-states-2025/params/*.toml` and
`crates/t4a-states-2026/params/*.toml`) AND all inline Rust `PARAMS_TOML`
files (`crates/t4a-states-2026/src/{mn,pr,ri,vt}.rs`).

Usage:
  python formal/z3/verify_all_params.py                 # verify + diff against param_coverage.json
  python formal/z3/verify_all_params.py --write-coverage  # verify + write param_coverage.json
"""

from __future__ import annotations

import argparse
from fractions import Fraction
import json
from pathlib import Path
import re
import sys
import time
import tomllib
from typing import Any
import z3


REPO_ROOT = Path(__file__).resolve().parents[2]
COVERAGE_PATH = Path(__file__).resolve().parent / "param_coverage.json"
INLINE_RUST_FILES = (
    "crates/t4a-states-2026/src/mn.rs",
    "crates/t4a-states-2026/src/pr.rs",
    "crates/t4a-states-2026/src/ri.rs",
    "crates/t4a-states-2026/src/vt.rs",
)
PARAMS_TOML_RE = re.compile(r'const\s+PARAMS_TOML\s*:\s*&str\s*=\s*r(#*)"(.*?)"\1;', re.S)
MAX_INCOME = 1_000_000_000

# Genuine statutory exceptions where `mfj < single` in the same TOML dict:
# Minnesota encodes the additional age/blind deduction *per spouse* for MFJ
# (2 * 1550 = 3100 > 2000 in 2025; 2 * 1600 = 3200 > 2000 in 2026).
MFJ_LT_SINGLE_ALLOWLIST: dict[tuple[str, str], str] = {
    (
        "crates/t4a-states-2025/params/mn.toml",
        "standard_deduction.additional_age_or_blind",
    ): "mn-dor.m1-inst.2025 pp.4, 13-14: MFJ additional age/blind amount is per spouse (2x $1,550 = $3,100 > $2,000 single)",
    (
        "crates/t4a-states-2026/src/mn.rs",
        "standard_deduction.additional_age_or_blind",
    ): "mn-dor.m1-inst.2026 pp.3, 12-14; mn-leg.stat-290-0123.2026: MFJ additional age/blind amount is per spouse (2x $1,600 = $3,200 > $2,000 single)",
}

# Rate/pct-named keys that genuinely represent non-[0,100] values (FPL percentages,
# dollar amounts containing "pct" in the label, or >100% federal credit match rates).
RATE_BOUND_ALLOWLIST: dict[tuple[str, str], str] = {
    (
        "crates/t4a-fed-2025/params-f8962.toml",
        "f8962.table2_start_pct",
    ): "FPL percentage (151% of Federal Poverty Line)",
    (
        "crates/t4a-fed-2025/params-f8962.toml",
        "f8962.table2_end_pct",
    ): "FPL percentage (399% of Federal Poverty Line)",
    (
        "crates/t4a-fed-2026/params-f8962.toml",
        "f8962.table2_start_pct",
    ): "FPL percentage (133% of Federal Poverty Line)",
    (
        "crates/t4a-fed-2026/params-f8962.toml",
        "f8962.max_fpl_pct",
    ): "FPL percentage (400% of Federal Poverty Line)",
    (
        "crates/t4a-fed-2026/params-f8962.toml",
        "f8962.ineligible_cliff_pct",
    ): "FPL percentage (401% of Federal Poverty Line)",
    (
        "crates/t4a-states-2025/params/pa.toml",
        "tax_forgiveness.unmarried_base_100_pct",
    ): "Dollar income base for 100% PA Schedule SP tax forgiveness",
    (
        "crates/t4a-states-2025/params/pa.toml",
        "tax_forgiveness.married_base_100_pct",
    ): "Dollar income base for 100% PA Schedule SP tax forgiveness",
    (
        "crates/t4a-states-2025/params/sc.toml",
        "credits.eitc_rate",
    ): "S.C. Code § 12-6-3632: SC EITC is 125% of federal EITC",
    (
        "crates/t4a-states-2025/params/vt.toml",
        "modifications.capital_gains_percentage_cap",
    ): "Dollar cap ($350,000) for Vermont capital gains percentage exclusion",
    (
        "crates/t4a-states-2026/params/pa.toml",
        "tax_forgiveness.unmarried_base_100_pct",
    ): "Dollar income base for 100% PA Schedule SP tax forgiveness",
    (
        "crates/t4a-states-2026/params/pa.toml",
        "tax_forgiveness.married_base_100_pct",
    ): "Dollar income base for 100% PA Schedule SP tax forgiveness",
    (
        "crates/t4a-states-2026/src/vt.rs",
        "modifications.capital_gains_percentage_cap",
    ): "Dollar cap ($350,000) for Vermont capital gains percentage exclusion",
}

METADATA_KEYS = frozenset({"source", "citation", "sources"})
NUMERIC_KEY_TOKENS = (
    "threshold",
    "deduction",
    "exemption",
    "cap",
    "limit",
    "amount",
)
ORDER_KEYS = ("over", "threshold", "up_to", "agi_up_to", "max_agi")
EXCLUDED_FACTOR_TOKENS = ("count", "divisor", "places", "num", "den", "years", "months", "days", "age", "length", "width", "max_sqft")


def discover_param_files() -> list[tuple[str, str]]:
    """Return sorted, deduplicated list of (posix_rel_path, kind)."""
    found: dict[str, str] = {}
    for p in (REPO_ROOT / "crates").rglob("*param*.toml"):
        if p.is_file():
            found[p.relative_to(REPO_ROOT).as_posix()] = "toml"
    for state_dir in ("crates/t4a-states-2025/params", "crates/t4a-states-2026/params"):
        for p in (REPO_ROOT / state_dir).glob("*.toml"):
            if p.is_file():
                found[p.relative_to(REPO_ROOT).as_posix()] = "toml"
    for rel in INLINE_RUST_FILES:
        p = REPO_ROOT / rel
        assert p.is_file(), f"Missing expected inline Rust parameter file: {rel}"
        found[rel] = "inline_rust"
    items = sorted(found.items(), key=lambda kv: kv[0])
    assert len(items) >= 130, f"Expected >= 130 parameter files, discovered {len(items)}"
    return items


def load_param_file(rel: str, kind: str) -> dict[str, Any]:
    path = REPO_ROOT / rel
    if kind == "inline_rust":
        text = path.read_text(encoding="utf-8")
        m = PARAMS_TOML_RE.search(text)
        assert m is not None, f"{rel}: could not locate `const PARAMS_TOML: &str = r#\"...\"#;`"
        return tomllib.loads(m.group(2))
    with path.open("rb") as f:
        return tomllib.load(f)


def parse_number(value: Any) -> Fraction | None:
    if isinstance(value, bool) or value is None:
        return None
    if isinstance(value, int):
        return Fraction(value)
    if isinstance(value, float):
        return Fraction(str(value))
    if isinstance(value, str):
        s = value.strip().replace(",", "").replace("_", "")
        if not s:
            return None
        # Skip ISO dates (YYYY-MM-DD) and modification codes (A-101, EA-201, etc.)
        if re.match(r"^\d{4}-\d{2}-\d{2}$", s):
            return None
        try:
            return Fraction(s)
        except (ValueError, ZeroDivisionError):
            return None
    return None


def is_rate_like_key(key: str) -> bool:
    kl = key.lower()
    if any(tok in kl for tok in EXCLUDED_FACTOR_TOKENS):
        return False
    return (
        kl == "rate"
        or kl.endswith("_rate")
        or kl.endswith("_pct")
        or "percent" in kl
        or kl == "factor"
        or kl.endswith("_factor")
    )


def is_amount_like_key(key: str) -> bool:
    kl = key.lower()
    return any(tok in kl for tok in NUMERIC_KEY_TOKENS)


def z3_min(a: z3.ArithRef, b: z3.ArithRef) -> z3.ArithRef:
    return z3.If(a <= b, a, b)


def z3_max(a: z3.ArithRef, b: z3.ArithRef) -> z3.ArithRef:
    return z3.If(a >= b, a, b)


def prove_linear_phaseout(rel: str, trail: str, lo: Fraction, hi: Fraction) -> None:
    scale = lo.denominator if lo.denominator == hi.denominator else (lo.denominator * hi.denominator)
    lo_s = int(lo * scale)
    hi_s = int(hi * scale)
    span_s = hi_s - lo_s
    assert lo_s >= 0 and span_s > 0, f"{rel} {trail}: invalid phaseout bounds [{lo}, {hi}]"

    x1, x2 = z3.Ints("p_x1 p_x2")
    def frac(x: z3.ArithRef) -> z3.ArithRef:
        return z3_min(z3.IntVal(span_s), z3_max(z3.IntVal(0), x - lo_s))

    f1, f2 = frac(x1), frac(x2)
    s = z3.Solver()
    s.set("timeout", 5000)
    s.add(x1 >= 0, x1 <= x2, x2 <= MAX_INCOME * scale)
    s.add(z3.Not(z3.And(f1 >= 0, f1 <= span_s, f1 <= f2)))
    res = s.check()
    assert res == z3.unsat, f"{rel} {trail}: Z3 linear phaseout proof failed ({res})"


def check_rate_value(rel: str, trail: str, key: str, value: Any) -> int:
    fr = parse_number(value)
    if fr is None:
        return 0
    if (rel, trail) in RATE_BOUND_ALLOWLIST:
        assert fr >= 0, f"{rel} {trail}: allowlisted key is negative ({value!r})"
        return 1
    assert Fraction(0) <= fr <= Fraction(100), (
        f"{rel} {trail}: rate-like value {value!r} out of [0, 100]"
    )
    if "decimal" in key.lower():
        # NY child-care enhanced limitation table peaks at 1.162 (116.2%)
        upper = Fraction(12, 10) if "nys_limitation_table" in trail else Fraction(1)
        assert fr <= upper, f"{rel} {trail}: decimal rate {value!r} exceeds {upper}"
    return 1


def verify_dict_list_table(rel: str, trail: str, items: list[Any]) -> int:
    if not items or not all(isinstance(x, dict) for x in items):
        return 0
    order_key = next((k for k in ORDER_KEYS if k in items[0]), None)
    if order_key is None:
        return 0

    checks = 0
    prev_val: Fraction | None = None
    for i, row in enumerate(items):
        row_trail = f"{trail}[{i}]"
        if order_key in row:
            cur = parse_number(row[order_key])
            if cur is not None:
                assert cur >= 0, f"{rel} {row_trail}.{order_key}: negative value {cur}"
                if prev_val is not None:
                    assert cur >= prev_val, (
                        f"{rel} {row_trail}.{order_key}: order decreased {prev_val} -> {cur}"
                    )
                prev_val = cur
                checks += 1
        elif i != len(items) - 1:
            raise AssertionError(
                f"{rel} {row_trail}: missing {order_key} on non-final row"
            )
        if "rate" in row:
            checks += check_rate_value(rel, f"{row_trail}.rate", "rate", row["rate"])
    return checks


def verify_file(rel: str, kind: str) -> dict[str, Any]:
    data = load_param_file(rel, kind)
    checks_run = 0
    z3_proofs = 0
    sections = sum(1 for v in data.values() if isinstance(v, dict))
    if sections == 0:
        sections = 1  # flat top-level parameter file

    # Baseline structural check: non-empty parsed mapping
    assert isinstance(data, dict) and len(data) > 0, f"{rel}: empty TOML mapping"
    checks_run += 1

    def walk(obj: Any, trail: str) -> None:
        nonlocal checks_run, z3_proofs
        if isinstance(obj, dict):
            # 1. Non-empty metadata source/citation/sources checks
            for mk in METADATA_KEYS:
                if mk in obj:
                    mv = obj[mk]
                    if isinstance(mv, str):
                        assert mv.strip(), f"{rel} {trail}.{mk}: empty metadata string"
                        checks_run += 1
                    elif isinstance(mv, list):
                        assert len(mv) > 0 and all(isinstance(s, str) and s.strip() for s in mv), (
                            f"{rel} {trail}.{mk}: empty metadata list entry"
                        )
                        checks_run += 1

            # 2. mfj >= single check on numeric scalars in the same dict
            if "mfj" in obj and "single" in obj:
                mfj_v = parse_number(obj["mfj"])
                s_v = parse_number(obj["single"])
                if mfj_v is not None and s_v is not None:
                    if (rel, trail) not in MFJ_LT_SINGLE_ALLOWLIST:
                        assert mfj_v >= s_v, (
                            f"{rel} {trail}: mfj ({obj['mfj']!r}) < single ({obj['single']!r})"
                        )
                    checks_run += 1

            # 3. phaseout_start / phaseout_end scalar pair Z3 proof
            if "phaseout_start" in obj and "phaseout_end" in obj:
                lo = parse_number(obj["phaseout_start"])
                hi = parse_number(obj["phaseout_end"])
                if lo is not None and hi is not None:
                    assert Fraction(0) <= lo < hi, (
                        f"{rel} {trail}: invalid phaseout_start/end ({lo}, {hi})"
                    )
                    prove_linear_phaseout(rel, f"{trail}.phaseout_start_end", lo, hi)
                    checks_run += 1
                    z3_proofs += 1

            # 4. start / end scalar pair inside phaseout dicts (e.g. IRA covered_phaseout)
            if "start" in obj and "end" in obj and "phaseout" in trail.lower():
                lo = parse_number(obj["start"])
                hi = parse_number(obj["end"])
                if lo is not None and hi is not None:
                    assert Fraction(0) <= lo < hi, (
                        f"{rel} {trail}: invalid start/end ({lo}, {hi})"
                    )
                    prove_linear_phaseout(rel, f"{trail}.start_end", lo, hi)
                    checks_run += 1
                    z3_proofs += 1

            for k, v in obj.items():
                nt = f"{trail}.{k}" if trail else k

                # 5. Rate-like keys
                if is_rate_like_key(k):
                    checks_run += check_rate_value(rel, nt, k, v)

                # 6. Threshold/deduction/exemption/cap/limit/amount non-negative checks
                if is_amount_like_key(k):
                    nv = parse_number(v)
                    if nv is not None:
                        assert nv >= 0, f"{rel} {nt}: negative amount-like value {v!r}"
                        checks_run += 1

                # 7. Two-element numeric list [lo, hi] -> Z3 linear phaseout proof
                if isinstance(v, list) and len(v) == 2:
                    lo = parse_number(v[0])
                    hi = parse_number(v[1])
                    if lo is not None and hi is not None:
                        assert Fraction(0) <= lo < hi, (
                            f"{rel} {nt}: invalid 2-element range [{lo}, {hi}]"
                        )
                        prove_linear_phaseout(rel, nt, lo, hi)
                        checks_run += 1
                        z3_proofs += 1

                # 8. List-of-dicts table ordering and rate checks
                if isinstance(v, list) and v and isinstance(v[0], dict):
                    checks_run += verify_dict_list_table(rel, nt, v)

                walk(v, nt)
        elif isinstance(obj, list):
            for i, item in enumerate(obj):
                walk(item, f"{trail}[{i}]")

    walk(data, "")
    assert checks_run >= 1, f"{rel}: zero checks executed"
    return {
        "checks_run": checks_run,
        "kind": kind,
        "path": rel,
        "sections": sections,
        "z3_proofs": z3_proofs,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description="Verify 100% of parameter TOMLs and inline Rust PARAMS_TOML files.")
    parser.add_argument(
        "--write-coverage",
        action="store_true",
        help="Write live coverage report to formal/z3/param_coverage.json",
    )
    args = parser.parse_args()

    t0 = time.perf_counter()
    discovered = discover_param_files()
    entries = [verify_file(rel, kind) for rel, kind in discovered]
    total = len(entries)
    verified = len(entries)
    coverage_pct = round(100.0 * verified / total, 2) if total else 0.0

    report = {
        "coverage_pct": coverage_pct,
        "files": entries,
        "total_files": total,
        "verified_files": verified,
    }
    rendered = json.dumps(report, indent=2, sort_keys=True) + "\n"

    total_checks = sum(e["checks_run"] for e in entries)
    total_z3 = sum(e["z3_proofs"] for e in entries)
    elapsed = time.perf_counter() - t0

    if args.write_coverage:
        COVERAGE_PATH.write_text(rendered, encoding="utf-8")
        print(
            f"WROTE {COVERAGE_PATH.relative_to(REPO_ROOT).as_posix()}: "
            f"{verified}/{total} files ({coverage_pct:.1f}%), "
            f"{total_checks} checks, {total_z3} Z3 proofs in {elapsed:.2f}s"
        )
        return

    if not COVERAGE_PATH.is_file():
        print(f"ERROR: missing {COVERAGE_PATH}; run with --write-coverage first", file=sys.stderr)
        sys.exit(1)
    committed = COVERAGE_PATH.read_text(encoding="utf-8")
    if committed != rendered:
        print(
            "ERROR: live parameter verification report differs from committed "
            "formal/z3/param_coverage.json. Re-run with --write-coverage.",
            file=sys.stderr,
        )
        sys.exit(1)

    print(
        f"ALL {verified}/{total} PARAMETER FILES VERIFIED ({coverage_pct:.1f}%): "
        f"{total_checks} checks, {total_z3} Z3 proofs, matches param_coverage.json in {elapsed:.2f}s"
    )


if __name__ == "__main__":
    main()

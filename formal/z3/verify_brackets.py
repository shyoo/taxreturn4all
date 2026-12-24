#!/usr/bin/env python3
"""Z3 SMT verification of all tax bracket, flat-tax, surcharge, and recapture schedules.

Parses parameter TOMLs via stdlib `tomllib`:
  - crates/t4a-fed-2025/params.toml ([tax_brackets], [es_2026.rate_schedule])
  - crates/t4a-ca-2025/params.toml ([tax_brackets], [mental_health_tax])
  - crates/t4a-ny-2025/params.toml ([tax_brackets], [tax_computation_worksheets])
  - crates/t4a-ny-2025/nyc_params.toml ([tax_brackets])
  - crates/t4a-ny-2025/it360_1_params.toml ([tax_brackets])
  - Glob crates/t4a-states-2025/params/*.toml ([tax_brackets], [nonbusiness_tax_brackets], and/or [flat_tax])

Uses formal/z3/known_cliffs.toml for explicitly documented statutory tax cliffs and
printed whole-dollar schedule rounding anomalies. Any undocumented discontinuity or
non-monotonicity fails verification.
"""

from __future__ import annotations

from fractions import Fraction
import glob
import json
import math
from pathlib import Path
import re
import sys
import time
import tomllib
import z3


REPO_ROOT = Path(__file__).resolve().parents[2]
KNOWN_CLIFFS_PATH = Path(__file__).resolve().parent / "known_cliffs.toml"
MAX_INCOME_DOLLARS = 1_000_000_000
FILING_STATUSES = ("single", "mfj", "mfs", "hoh", "qss")


def prove(name: str, claim: z3.BoolRef, assumptions: list[z3.BoolRef] | None = None, timeout_ms: int = 10000) -> None:
    t0 = time.perf_counter()
    s = z3.Solver()
    s.set("timeout", timeout_ms)
    if assumptions:
        for a in assumptions:
            s.add(a)
    s.add(z3.Not(claim))
    res = s.check()
    dt_ms = (time.perf_counter() - t0) * 1000.0
    if res == z3.unsat:
        print(f"    [PASS] {name} ({dt_ms:.1f} ms)")
    elif res == z3.sat:
        print(f"    [FAIL] {name} ({dt_ms:.1f} ms)")
        print(f"           Counterexample: {s.model()}")
        sys.exit(1)
    else:
        print(f"    [UNKNOWN] {name} ({dt_ms:.1f} ms): {s.reason_unknown()}")
        sys.exit(1)


def find_counterexamples(
    claim: z3.BoolRef,
    assumptions: list[z3.BoolRef],
    vars_to_extract: list[z3.ArithRef],
    max_models: int = 16,
    timeout_ms: int = 10000,
) -> list[dict[str, int]]:
    """Collect counterexamples where `claim` fails under `assumptions`."""
    s = z3.Solver()
    s.set("timeout", timeout_ms)
    for a in assumptions:
        s.add(a)
    s.add(z3.Not(claim))
    found: list[dict[str, int]] = []
    while len(found) < max_models:
        res = s.check()
        if res == z3.unsat:
            break
        if res != z3.sat:
            raise RuntimeError(f"Z3 returned {res}: {s.reason_unknown()}")
        m = s.model()
        vals = {str(v): m.evaluate(v, model_completion=True).as_long() for v in vars_to_extract}
        found.append(vals)
        # Block this exact y1 (and y2) assignment to inspect other boundaries
        s.add(z3.Or(*(v != vals[str(v)] for v in vars_to_extract)))
    return found


def load_known_cliffs() -> dict:
    if not KNOWN_CLIFFS_PATH.exists():
        return {}
    with KNOWN_CLIFFS_PATH.open("rb") as f:
        return tomllib.load(f)


def relpath_posix(p: Path) -> str:
    return p.relative_to(REPO_ROOT).as_posix()


def parse_frac(s: str) -> Fraction:
    return Fraction(s.strip())


def parse_percent(s: str) -> Fraction:
    return Fraction(s.strip()) / 100


DECIMAL_RATE_FILES = {"crates/t4a-fed-2026/params.toml"}


def parse_schedule_rate(s: str, rate_is_decimal: bool = False) -> Fraction:
    return parse_frac(s) if rate_is_decimal else parse_percent(s)


def compute_scale(rows: list[dict], extra_fracs: list[Fraction] | None = None, rate_is_decimal: bool = False) -> int:
    denoms = [100]  # at least cents
    for r in rows:
        denoms.append(parse_frac(r["over"]).denominator)
        denoms.append(parse_schedule_rate(r["rate"], rate_is_decimal).denominator)
        if "base" in r:
            denoms.append(parse_frac(r["base"]).denominator)
    if extra_fracs:
        for fr in extra_fracs:
            denoms.append(fr.denominator)
    return math.lcm(*denoms)


def build_bracket_expr(
    y: z3.ArithRef,
    rows: list[dict],
    scale: int,
    rate_is_decimal: bool = False,
) -> z3.ArithRef:
    """Build exact Z3 Int expression (in units of 1/scale dollars) matching Rust `bracket_tax`.

    Matches `crates/t4a-fed-2025/src/lib.rs`, `crates/t4a-fed-2026/src/lib.rs`,
    `crates/t4a-ca-2025/src/lib.rs`, and `crates/t4a-ny-2025/src/lib.rs`:
      find last row with y > row.over; return row.base + (y - row.over) * row.rate
      (or cumulative incremental sum when `base` is absent).
    """
    has_base = any("base" in r for r in rows)
    cum_scaled = 0
    pieces: list[tuple[int, int, int]] = []  # (over_dollars, base_scaled, rate_scaled)
    for i, r in enumerate(rows):
        over_f = parse_frac(r["over"])
        if over_f.denominator != 1:
            raise ValueError(f"Non-integer dollar bracket threshold {r['over']}")
        over = int(over_f)
        rate_f = parse_schedule_rate(r["rate"], rate_is_decimal)
        rate_scaled = int(rate_f * scale)
        if has_base:
            base_scaled = int(parse_frac(r.get("base", "0")) * scale)
        else:
            if i == 0:
                base_scaled = 0
            else:
                prev_over, prev_base, prev_rate = pieces[-1]
                base_scaled = prev_base + (over - prev_over) * prev_rate
        pieces.append((over, base_scaled, rate_scaled))

    # Evaluate piecewise from top bracket down (matching `.rev().find(|row| y > row.over)`):
    # iterating forward wraps each higher threshold around the lower ones.
    expr: z3.ArithRef = z3.IntVal(0)
    for over, base_scaled, rate_scaled in pieces:
        branch = base_scaled + (y - over) * rate_scaled
        expr = z3.If(y > over, branch, expr)
    return expr


def round_dollars_expr(tax_scaled: z3.ArithRef, scale: int) -> z3.ArithRef:
    """Exact whole-dollar half-away-from-zero rounding for non-negative `tax_scaled`."""
    return (2 * tax_scaled + scale) / (2 * scale)


def verify_progressive_schedule(
    file_rel: str,
    section: str,
    status: str,
    rows: list[dict],
    cliffs: dict,
    extra_surcharge: tuple[int, Fraction] | None = None,
    rate_is_decimal: bool = False,
) -> None:
    """Verify structure, continuity, monotonicity, and bounds for one filing-status bracket table."""
    assert len(rows) >= 1, f"{file_rel} [{section}].{status} is empty"
    has_base = any("base" in r for r in rows)
    extra_fracs = [extra_surcharge[1]] if extra_surcharge else []
    scale = compute_scale(rows, extra_fracs, rate_is_decimal=rate_is_decimal)

    # 1. Thresholds strictly increasing starting at 0, zero gaps, rates in [0, 1]
    overs = [parse_frac(r["over"]) for r in rows]
    rates = [parse_schedule_rate(r["rate"], rate_is_decimal) for r in rows]
    if overs[0] != 0:
        raise AssertionError(f"{file_rel} [{section}].{status}: first bracket must start at 0, got {overs[0]}")
    for i in range(len(rows)):
        if not (Fraction(0) <= rates[i] <= Fraction(1)):
            raise AssertionError(f"{file_rel} [{section}].{status}: rate[{i}]={rates[i]} outside [0,1]")
        if i > 0:
            if not (overs[i - 1] < overs[i]):
                raise AssertionError(f"{file_rel} [{section}].{status}: thresholds not strictly increasing at {i}")
            if rates[i] < rates[i - 1]:
                raise AssertionError(f"{file_rel} [{section}].{status}: rate decreases at {i}: {rates[i-1]} -> {rates[i]}")
    print(f"    [PASS] {status}: {len(rows)} brackets start at 0, strictly ascending, rates in [0, 1] (non-decreasing)")

    # Check matching known_cliffs entry for printed_base_rounding
    rounding_doc = None
    for entry in cliffs.get("printed_base_rounding", []):
        if entry.get("file") == file_rel and entry.get("section") == section:
            rounding_doc = entry
            break

    # 2. Boundary continuity check
    if not has_base:
        # Incremental schedule: exact continuity at every boundary
        y = z3.Int("y_cont")
        tax = build_bracket_expr(y, rows, scale, rate_is_decimal=rate_is_decimal)
        # Left limit at over_i equals right limit at over_i
        prev_cum = Fraction(0)
        for i in range(1, len(rows)):
            o_prev = overs[i - 1]
            o_cur = overs[i]
            prev_cum += (o_cur - o_prev) * rates[i - 1]
            # At y = o_cur (top of bracket i-1) vs y = o_cur + 1 (first dollar of bracket i)
            prove(
                f"{status}: exact boundary continuity at over={int(o_cur)}",
                z3.And(
                    z3.substitute(tax, (y, z3.IntVal(int(o_cur)))) == int(prev_cum * scale),
                    z3.substitute(tax, (y, z3.IntVal(int(o_cur) + 1))) - int(rates[i] * scale) == int(prev_cum * scale),
                ),
            )
    else:
        max_gap = Fraction(0)
        cum = Fraction(0)
        for i in range(1, len(rows)):
            prev_base = parse_frac(rows[i - 1].get("base", "0"))
            prev_end = prev_base + (overs[i] - overs[i - 1]) * rates[i - 1]
            cur_base = parse_frac(rows[i]["base"])
            gap = abs(cur_base - prev_end)
            if gap > max_gap:
                max_gap = gap
            if gap > Fraction(1):
                raise AssertionError(
                    f"{file_rel} [{section}].{status}: boundary jump ${float(gap):.4f} > $1 at over={overs[i]}"
                )
            if gap > Fraction(1, 100) and rounding_doc is None:
                raise AssertionError(
                    f"{file_rel} [{section}].{status}: un-cited >$0.01 boundary gap ${gap} at over={overs[i]} (not in known_cliffs.toml)"
                )
            if rounding_doc is not None and gap > Fraction(rounding_doc["max_boundary_gap_dollars"]):
                raise AssertionError(
                    f"{file_rel} [{section}].{status}: boundary gap ${gap} exceeds documented max ${rounding_doc['max_boundary_gap_dollars']}"
                )
            cum = cur_base
        print(f"    [PASS] {status}: boundary continuity within ${float(max_gap):.4f} (<= $1 rounding tolerance)")

    # 3. Z3 Int Monotonicity & Bounds over ALL 0 <= y <= 1_000_000_000
    y = z3.Int("y")
    y1 = z3.Int("y1")
    y2 = z3.Int("y2")

    def total_tax_scaled(yv: z3.ArithRef) -> z3.ArithRef:
        t = build_bracket_expr(yv, rows, scale, rate_is_decimal=rate_is_decimal)
        if extra_surcharge is not None:
            thresh, s_rate = extra_surcharge
            s_scaled = int(s_rate * scale)
            t = t + z3.If(yv > thresh, (yv - thresh) * s_scaled, z3.IntVal(0))
        return t

    tax_y = total_tax_scaled(y)
    tax_y1 = total_tax_scaled(y1)
    tax_y2 = total_tax_scaled(y2)
    rd_y = round_dollars_expr(tax_y, scale)
    rd_y1 = round_dollars_expr(tax_y1, scale)
    rd_y2 = round_dollars_expr(tax_y2, scale)

    max_rate = rates[-1] + (extra_surcharge[1] if extra_surcharge else Fraction(0))
    max_rate_scaled = int(max_rate * scale)

    # Upper/lower bounds: 0 <= tax(y) <= max_rate * y (exact) and 0 <= round_dollars(tax(y))
    prove(
        f"{status}: exact bounds 0 <= tax(y) <= max_rate*y for 0 <= y <= 10^9",
        z3.And(tax_y >= 0, tax_y <= max_rate_scaled * y),
        [y >= 0, y <= MAX_INCOME_DOLLARS],
    )
    prove(
        f"{status}: rounded bounds 0 <= round_dollars(tax(y)) <= max_rate*y + 1 for 0 <= y <= 10^9",
        z3.And(rd_y >= 0, rd_y * scale <= max_rate_scaled * y + scale),
        [y >= 0, y <= MAX_INCOME_DOLLARS],
    )

    # Monotonicity on whole-dollar rounded tax
    mono_assump = [y1 >= 0, y1 <= y2, y2 <= MAX_INCOME_DOLLARS]
    documented_rd_dips = []
    if rounding_doc is not None:
        documented_rd_dips = [d for d in rounding_doc.get("rounded_dips", []) if d["status"] == status]

    if not documented_rd_dips:
        prove(
            f"{status}: whole-dollar monotonicity tax_rd(y1) <= tax_rd(y2) for 0 <= y1 <= y2 <= 10^9",
            rd_y1 <= rd_y2,
            mono_assump,
        )
    else:
        # Verify counterexamples match documented dips in known_cliffs.toml, and nowhere else
        exclusions = [
            z3.Not(z3.And(y1 == d["at_over"], y2 > d["at_over"], y2 <= d["at_over"] + d["max_span_dollars"]))
            for d in documented_rd_dips
        ]
        prove(
            f"{status}: whole-dollar monotonicity everywhere except {len(documented_rd_dips)} cited printed-base dip(s)",
            rd_y1 <= rd_y2,
            mono_assump + exclusions,
        )
        for d in documented_rd_dips:
            prove(
                f"{status}: cited printed-base dip at over={d['at_over']}..+{d['max_span_dollars']} bounded by ${d['max_dip_dollars']}",
                z3.And(rd_y1 > rd_y2, rd_y1 - rd_y2 <= d["max_dip_dollars"]),
                [y1 == d["at_over"], y2 > d["at_over"], y2 <= d["at_over"] + d["max_span_dollars"]],
            )

    # Monotonicity on unrounded exact tax
    if not has_base or rounding_doc is None:
        prove(
            f"{status}: exact unrounded monotonicity tax(y1) <= tax(y2) for 0 <= y1 <= y2 <= 10^9",
            tax_y1 <= tax_y2,
            mono_assump,
        )
    else:
        # Collect boundary transition thresholds where printed whole-dollar `base` can cause <$1 dip.
        # Outside a narrow straddling window around printed-base boundaries (same bracket or span >= 15 dollars),
        # exact tax is strictly/weakly monotone; anywhere in [0, 10^9], any dip is < max_unrounded_dip_dollars.
        boundary_overs = [int(overs[i]) for i in range(1, len(rows))]
        dip_bound = int(rounding_doc["max_unrounded_dip_dollars"]) * scale
        not_straddling_near_boundary = [
            z3.Not(z3.And(y1 <= ov, ov < y2, (y2 - y1) < 15))
            for ov in boundary_overs
        ]
        prove(
            f"{status}: exact unrounded monotonicity within brackets and for spans >= $15 across printed-base boundaries",
            tax_y1 <= tax_y2,
            mono_assump + not_straddling_near_boundary,
        )
        prove(
            f"{status}: exact unrounded dip at printed whole-dollar boundaries <= ${rounding_doc['max_unrounded_dip_dollars']}",
            tax_y1 - tax_y2 <= dip_bound,
            mono_assump,
        )


def verify_ny_recapture_worksheets(data: dict, cliffs: dict, file_rel: str) -> None:
    """Verify NY IT-201-I Tax Computation Worksheets 1-16 consistency and documented $25M cliff."""
    print(f"  -- {file_rel} [tax_computation_worksheets] --")
    ws = data["tax_computation_worksheets"]
    tb = data["tax_brackets"]
    divisor = int(parse_frac(ws["phase_in_divisor"]))
    assert divisor == 50_000
    super_thresh = int(parse_frac(ws["super_rich_threshold"]))
    super_rate = parse_percent(ws["super_rich_rate"])

    # Verify documented cliff at $25M matches known_cliffs.toml
    cliff_doc = next(
        (c for c in cliffs.get("statutory_cliff", []) if c.get("file") == file_rel and c.get("section") == "tax_computation_worksheets"),
        None,
    )
    if cliff_doc is None:
        raise AssertionError(f"{file_rel} [tax_computation_worksheets]: missing known_cliffs.toml entry for $25M cliff")

    groups = [
        ("mfj", [
            ("ws2", ws["mfj_ws2_phase_in_base"], ws["mfj_ws2_ti_limit"], ws["mfj_ws2_recapture_base"], ws["mfj_ws2_incremental_benefit"], ws.get("mfj_ws2_rate", "6.00")),
            ("ws3", ws["mfj_ws3_phase_in_base"], ws["mfj_ws3_ti_limit"], ws["mfj_ws3_recapture_base"], ws["mfj_ws3_incremental_benefit"], "6.85"),
            ("ws4", ws["mfj_ws4_phase_in_base"], ws["mfj_ws4_ti_limit"], ws["mfj_ws4_recapture_base"], ws["mfj_ws4_incremental_benefit"], "9.65"),
            ("ws5", ws["mfj_ws5_phase_in_base"], str(super_thresh), ws["mfj_ws5_recapture_base"], ws["mfj_ws5_incremental_benefit"], "10.30"),
        ]),
        ("single", [
            ("ws8", ws["single_ws8_phase_in_base"], ws["single_ws8_ti_limit"], ws["single_ws8_recapture_base"], ws["single_ws8_incremental_benefit"], "6.85"),
            ("ws9", ws["single_ws9_phase_in_base"], ws["single_ws9_ti_limit"], ws["single_ws9_recapture_base"], ws["single_ws9_incremental_benefit"], "9.65"),
            ("ws10", ws["single_ws10_phase_in_base"], str(super_thresh), ws["single_ws10_recapture_base"], ws["single_ws10_incremental_benefit"], "10.30"),
        ]),
        ("hoh", [
            ("ws13", ws["hoh_ws13_phase_in_base"], ws["hoh_ws13_ti_limit"], ws["hoh_ws13_recapture_base"], ws["hoh_ws13_incremental_benefit"], "6.85"),
            ("ws14", ws["hoh_ws14_phase_in_base"], ws["hoh_ws14_ti_limit"], ws["hoh_ws14_recapture_base"], ws["hoh_ws14_incremental_benefit"], "9.65"),
            ("ws15", ws["hoh_ws15_phase_in_base"], str(super_thresh), ws["hoh_ws15_recapture_base"], ws["hoh_ws15_incremental_benefit"], "10.30"),
        ]),
    ]

    for status, items in groups:
        rows = tb[status]
        scale = compute_scale(rows, [super_rate])
        ti = z3.Int("ti")
        bt = build_bracket_expr(ti, rows, scale)
        prev_total_recap = None
        for name, lo_s, hi_s, rb_s, ib_s, rate_s in items:
            lo = int(parse_frac(lo_s))
            hi = int(parse_frac(hi_s))
            rb = int(parse_frac(rb_s))
            ib = int(parse_frac(ib_s))
            rate = parse_percent(rate_s)
            assert lo < hi, f"{status} {name}: {lo} < {hi}"
            # Verify recapture_base + incremental_benefit == flat_rate*lo - bracket_tax(lo) within $1
            bt_at_lo = z3.substitute(bt, (ti, z3.IntVal(lo)))
            flat_at_lo = lo * int(rate * scale)
            total_recap_scaled = (rb + ib) * scale
            prove(
                f"{status} {name}: recapture_base + inc_benefit matches flat({rate_s}%) - bracket({lo}) within $1",
                z3.And(
                    total_recap_scaled - (flat_at_lo - bt_at_lo) <= scale,
                    (flat_at_lo - bt_at_lo) - total_recap_scaled <= scale,
                ),
            )
            if prev_total_recap is not None:
                assert rb == prev_total_recap, f"{status} {name}: recapture_base {rb} != prev total {prev_total_recap}"
            prev_total_recap = rb + ib

        # Check $25M super-rich jump matches documented cliff bound
        bt_at_25m = z3.substitute(bt, (ti, z3.IntVal(super_thresh)))
        ws_top_25m = bt_at_25m + prev_total_recap * scale
        super_25m = super_thresh * int(super_rate * scale)
        jump = super_25m - ws_top_25m
        prove(
            f"{status}: $25M super-rich cliff equals documented ${cliff_doc['max_jump_at_25m_dollars']} jump",
            jump == cliff_doc["max_jump_at_25m_dollars"] * scale,
        )


def verify_nonbusiness_tax_brackets(file_rel: str, section: str, table: dict, cliffs: dict) -> None:
    """Verify [nonbusiness_tax_brackets] (e.g., Ohio ORC §5747.02(A)(3)(b) with explicit statutory cliffs)."""
    rows = table["schedule"]
    assert len(rows) >= 1, f"{file_rel} [{section}].schedule is empty"

    overs = [parse_frac(r["over"]) for r in rows]
    rates = [parse_percent(r["rate"]) for r in rows]
    bases = [parse_frac(r["base"]) for r in rows]
    assert overs[0] == 0, f"{file_rel} [{section}]: first bracket must start at 0, got {overs[0]}"
    assert bases[0] == 0, f"{file_rel} [{section}]: first bracket base must be 0, got {bases[0]}"
    if "zero_threshold" in table and len(overs) > 1 and rates[0] == 0:
        zt = parse_frac(table["zero_threshold"])
        assert zt == overs[1], f"{file_rel} [{section}]: zero_threshold {zt} != schedule[1].over {overs[1]}"

    for i in range(len(rows)):
        assert Fraction(0) <= rates[i] <= Fraction(1), f"{file_rel} [{section}]: rate[{i}]={rates[i]} outside [0,1]"
        if i > 0:
            assert overs[i - 1] < overs[i], f"{file_rel} [{section}]: thresholds not strictly increasing at {i}"
            assert rates[i] >= rates[i - 1], f"{file_rel} [{section}]: rate decreases at {i}"
            if "up_to" in rows[i - 1]:
                assert parse_frac(rows[i - 1]["up_to"]) == overs[i], (
                    f"{file_rel} [{section}]: gap/overlap at {i}: up_to={rows[i-1]['up_to']} != over={overs[i]}"
                )
    print(f"    [PASS] schedule: {len(rows)} contiguous brackets start at 0, strictly ascending, rates in [0, 1] (non-decreasing)")

    cliff_doc = next(
        (c for c in cliffs.get("statutory_cliff", []) if c.get("file") == file_rel and c.get("section") == section),
        None,
    )
    if cliff_doc is None:
        raise AssertionError(f"{file_rel} [{section}]: missing known_cliffs.toml entry for statutory jumps")

    doc_cliffs = {int(parse_frac(c["at_over"])): parse_frac(c["jump"]) for c in cliff_doc.get("cliffs", [])}
    expected_overs = {int(ov) for ov in overs[1:]}
    if set(doc_cliffs.keys()) != expected_overs:
        raise AssertionError(
            f"{file_rel} [{section}]: documented cliff thresholds {sorted(doc_cliffs)} != schedule thresholds {sorted(expected_overs)}"
        )

    scale = compute_scale(rows, list(doc_cliffs.values()))
    y = z3.Int("y")
    y1 = z3.Int("y1")
    y2 = z3.Int("y2")
    tax_y = build_bracket_expr(y, rows, scale)
    tax_y1 = build_bracket_expr(y1, rows, scale)
    tax_y2 = build_bracket_expr(y2, rows, scale)
    rd_y = round_dollars_expr(tax_y, scale)
    rd_y1 = round_dollars_expr(tax_y1, scale)
    rd_y2 = round_dollars_expr(tax_y2, scale)

    # Piecewise linearity & exact formula per bracket over [0, 10^9]
    prove(
        "schedule: tax(0) == 0",
        z3.substitute(tax_y, (y, z3.IntVal(0))) == 0,
    )
    for i in range(len(rows)):
        lo = int(overs[i])
        base_s = int(bases[i] * scale)
        rate_s = int(rates[i] * scale)
        assump = [y > lo, y <= MAX_INCOME_DOLLARS]
        if i + 1 < len(rows):
            assump.append(y <= int(overs[i + 1]))
        prove(
            f"schedule: piecewise linear on ({lo}, {int(overs[i+1]) if i+1 < len(rows) else '10^9'}]",
            tax_y == base_s + (y - lo) * rate_s,
            assump,
        )

    # Exact positive statutory jumps at every bracket threshold
    for i in range(1, len(rows)):
        ov = int(overs[i])
        jump_f = doc_cliffs[ov]
        assert jump_f >= 0, f"{file_rel} [{section}]: negative statutory jump {jump_f} at {ov}"
        jump_s = int(jump_f * scale)
        rate_s = int(rates[i] * scale)
        left_val = z3.substitute(tax_y, (y, z3.IntVal(ov)))
        right_limit = z3.substitute(tax_y, (y, z3.IntVal(ov + 1))) - rate_s
        prove(
            f"schedule: exact statutory jump +${jump_f} (>= 0) at over={ov}",
            z3.And(right_limit - left_val == jump_s, right_limit - left_val >= 0),
        )

    # Upper/lower bounds and full monotonicity across [0, 10^9]
    max_rate_scaled = int(rates[-1] * scale)
    prove(
        "schedule: exact bounds 0 <= tax(y) <= max_rate*y for 0 <= y <= 10^9",
        z3.And(tax_y >= 0, tax_y <= max_rate_scaled * y),
        [y >= 0, y <= MAX_INCOME_DOLLARS],
    )
    prove(
        "schedule: rounded bounds 0 <= round_dollars(tax(y)) <= max_rate*y + 1 for 0 <= y <= 10^9",
        z3.And(rd_y >= 0, rd_y * scale <= max_rate_scaled * y + scale),
        [y >= 0, y <= MAX_INCOME_DOLLARS],
    )
    mono_assump = [y1 >= 0, y1 <= y2, y2 <= MAX_INCOME_DOLLARS]
    prove(
        "schedule: exact unrounded monotonicity tax(y1) <= tax(y2) for 0 <= y1 <= y2 <= 10^9",
        tax_y1 <= tax_y2,
        mono_assump,
    )
    prove(
        "schedule: whole-dollar monotonicity tax_rd(y1) <= tax_rd(y2) for 0 <= y1 <= y2 <= 10^9",
        rd_y1 <= rd_y2,
        mono_assump,
    )


def verify_flat_tax(file_rel: str, section: str, table: dict) -> None:
    """Verify [flat_tax] parameter table (single rate or per-status rates, optional exemption)."""
    print(f"  -- {file_rel} [{section}] (flat_tax) --")
    exemption_val = table.get("exemption", table.get("over", "0"))
    rate_field = table["rate"]
    status_rates: dict[str, str] = (
        {st: str(rate_field) for st in FILING_STATUSES}
        if not isinstance(rate_field, dict)
        else {st: str(rate_field[st]) for st in FILING_STATUSES if st in rate_field}
    )
    for st, r_str in status_rates.items():
        ex_str = str(exemption_val[st]) if isinstance(exemption_val, dict) else str(exemption_val)
        rate_f = parse_percent(r_str)
        ex_f = parse_frac(ex_str)
        assert Fraction(0) <= rate_f <= Fraction(1), f"{file_rel} [{section}].{st}: rate {rate_f} out of [0,1]"
        assert ex_f >= 0, f"{file_rel} [{section}].{st}: negative exemption {ex_f}"
        scale = math.lcm(100, rate_f.denominator, ex_f.denominator)
        y = z3.Int("y")
        y1 = z3.Int("y1")
        y2 = z3.Int("y2")
        ex_s = int(ex_f * scale)
        r_s = int(rate_f * scale)
        tax_fn = lambda yv: z3.If(yv * scale > ex_s, (yv * scale - ex_s) * r_s / scale, z3.IntVal(0))
        prove(
            f"{st}: flat tax monotonic and bounded 0 <= tax(y) <= rate*y",
            z3.And(
                tax_fn(y) >= 0,
                tax_fn(y) <= r_s * y,
                z3.Implies(y1 <= y2, tax_fn(y1) <= tax_fn(y2)),
            ),
            [y >= 0, y <= MAX_INCOME_DOLLARS, y1 >= 0, y2 >= 0, y2 <= MAX_INCOME_DOLLARS],
        )


def round_frac_half_away(val: Fraction) -> int:
    """Exact half-away-from-zero rounding of a Fraction to the nearest integer."""
    if val >= 0:
        return int((2 * val.numerator + val.denominator) // (2 * val.denominator))
    pos = -val
    return -int((2 * pos.numerator + pos.denominator) // (2 * pos.denominator))


def eval_rows_exact(rows: list[dict], y_dollars: int, rate_is_decimal: bool = False) -> tuple[Fraction, int]:
    """Evaluate bracket rows in exact rationals and whole-dollar IRS half-away rounding."""
    if y_dollars <= 0:
        return Fraction(0), 0
    has_base = any("base" in r for r in rows)
    overs = [parse_frac(r["over"]) for r in rows]
    rates = [parse_schedule_rate(r["rate"], rate_is_decimal) for r in rows]
    y = Fraction(y_dollars)
    if has_base:
        idx = 0
        for i, ov in enumerate(overs):
            if y > ov:
                idx = i
        base = parse_frac(rows[idx].get("base", "0"))
        exact = base + (y - overs[idx]) * rates[idx]
    else:
        exact = Fraction(0)
        for i, ov in enumerate(overs):
            if y <= ov:
                break
            hi = overs[i + 1] if i + 1 < len(overs) else y
            top = y if y < hi else hi
            if top > ov:
                exact += (top - ov) * rates[i]
    rounded = round_frac_half_away(exact)
    return exact, rounded


def eval_rows_slice_rounded_cents(rows: list[dict], y_dollars: int, rate_is_decimal: bool = False) -> int:
    """Mirror Rust `eval_brackets` / `bracket_tax` cent rounding per slice."""
    if y_dollars <= 0:
        return 0
    has_base = any("base" in r for r in rows)
    overs = [parse_frac(r["over"]) for r in rows]
    rates = [parse_schedule_rate(r["rate"], rate_is_decimal) for r in rows]
    y = Fraction(y_dollars)
    if has_base:
        idx = 0
        for i, ov in enumerate(overs):
            if y > ov:
                idx = i
        base_cents = round_frac_half_away(parse_frac(rows[idx].get("base", "0")) * 100)
        slice_cents = round_frac_half_away((y - overs[idx]) * 100 * rates[idx])
        return base_cents + slice_cents
    total_cents = 0
    for i, ov in enumerate(overs):
        if y <= ov:
            break
        hi = overs[i + 1] if i + 1 < len(overs) else y
        top = y if y < hi else hi
        if top > ov:
            total_cents += round_frac_half_away((top - ov) * 100 * rates[i])
    return total_cents


def build_reference_vectors(loaded_sources: list[tuple[str, dict]]) -> dict:
    """Build deterministic exact boundary/interior tax vectors across verified schedules."""
    by_rel = {rel: data for rel, data in loaded_sources}
    vector_targets = [
        ("crates/t4a-fed-2025/params.toml", "tax_brackets", "progressive", ["single", "mfj", "mfs", "hoh", "qss"]),
        ("crates/t4a-fed-2026/params.toml", "tax_brackets", "progressive", ["single", "mfj", "mfs", "hoh", "qss"]),
        ("crates/t4a-ca-2025/params.toml", "tax_brackets", "progressive", ["single", "mfj", "hoh"]),
        ("crates/t4a-ca-2026/params.toml", "tax_brackets", "progressive", ["single", "mfj", "hoh"]),
        ("crates/t4a-ny-2025/params.toml", "tax_brackets", "progressive", ["single", "mfj", "mfs", "hoh"]),
        ("crates/t4a-ny-2026/params.toml", "tax_brackets", "progressive", ["single", "mfj", "mfs", "hoh"]),
        ("crates/t4a-ny-2026/it360_1_params.toml", "tax_brackets", "progressive", ["single", "mfj", "hoh"]),
        ("crates/t4a-states-2026/src/mn.rs", "tax_brackets", "progressive", ["single", "mfj"]),
        ("crates/t4a-states-2026/src/pr.rs", "tax_brackets", "progressive", ["single", "mfj"]),
        ("crates/t4a-states-2026/src/ri.rs", "tax_brackets", "progressive", ["single", "mfj"]),
        ("crates/t4a-states-2026/src/vt.rs", "tax_brackets", "progressive", ["single", "mfj"]),
        ("crates/t4a-states-2026/params/oh.toml", "nonbusiness_tax_brackets", "oh_schedule", ["schedule"]),
        ("crates/t4a-states-2025/params/co.toml", "flat_tax", "flat", ["single"]),
        ("crates/t4a-states-2026/params/co.toml", "flat_tax", "flat", ["single"]),
        ("crates/t4a-states-2026/params/il.toml", "flat_tax", "flat", ["single"]),
        ("crates/t4a-states-2026/params/pa.toml", "flat_tax", "flat", ["single"]),
    ]
    out_entries = []
    for rel, section, kind, keys in vector_targets:
        data = by_rel[rel]
        sec = data[section]
        rate_is_decimal = rel in DECIMAL_RATE_FILES
        for key in keys:
            if kind == "flat":
                rate_f = parse_schedule_rate(str(sec["rate"]), rate_is_decimal)
                ex_val = sec.get("exemption", sec.get("over", "0"))
                ex_dollars = int(parse_frac(str(ex_val)))
                rows = [{"over": str(ex_dollars), "rate": str(sec["rate"])}]
                sample_points = sorted({0, ex_dollars, ex_dollars + 1, 25_000, 100_000, 500_000})
                cases = []
                for y in sample_points:
                    exact = Fraction(max(0, y - ex_dollars)) * rate_f
                    rounded = round_frac_half_away(exact)
                    exact_cents = round_frac_half_away(exact * 100)
                    slice_rounded_cents = exact_cents
                    assert abs(slice_rounded_cents - exact_cents) <= 1
                    cases.append({
                        "taxable_dollars": y,
                        "exact_cents": exact_cents,
                        "slice_rounded_cents": slice_rounded_cents,
                        "rounded_dollars": rounded,
                    })
            else:
                rows = sec[key] if kind == "progressive" else sec["schedule"]
                overs = [int(parse_frac(r["over"])) for r in rows]
                pts = {0}
                for ov in overs:
                    pts.update([ov, ov + 1, ov + 500])
                pts.update([50_000, 250_000, 1_000_000])
                max_drift = max(1, (len(rows) + 1) // 2)
                cases = []
                for y in sorted(pts):
                    exact, rounded = eval_rows_exact(rows, y, rate_is_decimal=rate_is_decimal)
                    exact_cents = round_frac_half_away(exact * 100)
                    slice_rounded_cents = eval_rows_slice_rounded_cents(rows, y, rate_is_decimal=rate_is_decimal)
                    assert abs(slice_rounded_cents - exact_cents) <= max_drift, (
                        f"{rel} [{section}].{key} y={y}: slice_rounded_cents={slice_rounded_cents} "
                        f"vs exact_cents={exact_cents} exceeds max drift {max_drift}"
                    )
                    cases.append({
                        "taxable_dollars": y,
                        "exact_cents": exact_cents,
                        "slice_rounded_cents": slice_rounded_cents,
                        "rounded_dollars": rounded,
                    })
            out_entries.append({
                "file": rel,
                "section": section,
                "kind": kind,
                "rate_unit": "decimal" if rate_is_decimal else "percent",
                "status": key,
                "brackets": rows,
                "cases": cases,
            })
    return {"entries": out_entries}


def load_inline_params_toml(rs_path: Path) -> dict:
    """Extract `pub const PARAMS_TOML: &str = r#\"...\"#;` from a Rust module."""
    src = rs_path.read_text(encoding="utf-8")
    m = re.search(r'pub const PARAMS_TOML:\s*&str\s*=\s*r#"([\s\S]*?)"#;', src)
    if not m:
        raise AssertionError(f"Could not find inline PARAMS_TOML in {relpath_posix(rs_path)}")
    return tomllib.loads(m.group(1))


def main() -> None:
    t0 = time.perf_counter()
    cliffs = load_known_cliffs()
    write_vectors = "--write-vectors" in sys.argv[1:]

    targets: list[Path] = [
        REPO_ROOT / "crates/t4a-fed-2025/params.toml",
        REPO_ROOT / "crates/t4a-fed-2026/params.toml",
        REPO_ROOT / "crates/t4a-ca-2025/params.toml",
        REPO_ROOT / "crates/t4a-ca-2026/params.toml",
        REPO_ROOT / "crates/t4a-ny-2025/params.toml",
        REPO_ROOT / "crates/t4a-ny-2025/nyc_params.toml",
        REPO_ROOT / "crates/t4a-ny-2025/it360_1_params.toml",
        REPO_ROOT / "crates/t4a-ny-2026/params.toml",
        REPO_ROOT / "crates/t4a-ny-2026/it360_1_params.toml",
    ]
    state_glob = sorted(Path(p) for p in glob.glob(str(REPO_ROOT / "crates/t4a-states-2025/params/*.toml")))
    state_2026_glob = sorted(Path(p) for p in glob.glob(str(REPO_ROOT / "crates/t4a-states-2026/params/*.toml")))
    inline_2026_rs = [
        REPO_ROOT / "crates/t4a-states-2026/src/mn.rs",
        REPO_ROOT / "crates/t4a-states-2026/src/pr.rs",
        REPO_ROOT / "crates/t4a-states-2026/src/ri.rs",
        REPO_ROOT / "crates/t4a-states-2026/src/vt.rs",
    ]
    targets.extend(state_glob)
    targets.extend(state_2026_glob)

    print(
        f"Found {len(targets)} parameter TOML file(s) + {len(inline_2026_rs)} inline Rust PARAMS_TOML "
        f"({len(state_glob)} in t4a-states-2025/params/, {len(state_2026_glob)} in t4a-states-2026/params/):"
    )
    loaded_sources: list[tuple[str, dict]] = []
    for path in targets:
        file_rel = relpath_posix(path)
        with path.open("rb") as f:
            loaded_sources.append((file_rel, tomllib.load(f)))
    for rs_path in inline_2026_rs:
        loaded_sources.append((relpath_posix(rs_path), load_inline_params_toml(rs_path)))

    for file_rel, data in loaded_sources:
        rate_is_decimal = file_rel in DECIMAL_RATE_FILES

        # California mental health surcharge
        ca_surcharge = None
        if "mental_health_tax" in data:
            mh = data["mental_health_tax"]
            ca_surcharge = (int(parse_frac(mh["threshold"])), parse_percent(mh["rate"]))

        if "tax_brackets" in data:
            print(f"\n== {file_rel} [tax_brackets] ==")
            tb = data["tax_brackets"]
            for st in FILING_STATUSES:
                if st in tb:
                    verify_progressive_schedule(
                        file_rel,
                        "tax_brackets",
                        st,
                        tb[st],
                        cliffs,
                        extra_surcharge=None,
                        rate_is_decimal=rate_is_decimal,
                    )
            if ca_surcharge is not None:
                print(f"\n== {file_rel} [tax_brackets + mental_health_tax] ==")
                for st in FILING_STATUSES:
                    if st in tb:
                        verify_progressive_schedule(
                            file_rel,
                            "tax_brackets",
                            st,
                            tb[st],
                            cliffs,
                            extra_surcharge=ca_surcharge,
                            rate_is_decimal=rate_is_decimal,
                        )

        if "es_2026" in data and "rate_schedule" in data["es_2026"]:
            print(f"\n== {file_rel} [es_2026.rate_schedule] ==")
            rs = data["es_2026"]["rate_schedule"]
            for st in FILING_STATUSES:
                if st in rs:
                    verify_progressive_schedule(file_rel, "es_2026.rate_schedule", st, rs[st], cliffs)

        if "tax_computation_worksheets" in data:
            print()
            verify_ny_recapture_worksheets(data, cliffs, file_rel)

        if "nyc_tax_brackets" in data:
            print(f"\n== {file_rel} [nyc_tax_brackets] ==")
            nycb = data["nyc_tax_brackets"]
            for st in FILING_STATUSES:
                if st in nycb:
                    verify_progressive_schedule(file_rel, "nyc_tax_brackets", st, nycb[st], cliffs)

        if "nonbusiness_tax_brackets" in data:
            print(f"\n== {file_rel} [nonbusiness_tax_brackets] ==")
            verify_nonbusiness_tax_brackets(file_rel, "nonbusiness_tax_brackets", data["nonbusiness_tax_brackets"], cliffs)

        if "flat_tax" in data:
            print()
            verify_flat_tax(file_rel, "flat_tax", data["flat_tax"])

    vectors_path = Path(__file__).resolve().parent / "bracket_vectors.json"
    vectors_payload = build_reference_vectors(loaded_sources)
    rendered_vectors = json.dumps(vectors_payload, indent=2) + "\n"
    if write_vectors or not vectors_path.exists():
        vectors_path.write_text(rendered_vectors, encoding="utf-8")
        print(f"\nWrote {len(vectors_payload['entries'])} Z3 reference bracket tables to {relpath_posix(vectors_path)}")
    else:
        existing = vectors_path.read_text(encoding="utf-8").replace("\r\n", "\n")
        if existing != rendered_vectors:
            raise AssertionError(
                f"{relpath_posix(vectors_path)} is stale; re-run `python formal/z3/verify_brackets.py --write-vectors`"
            )
        print(f"\n[PASS] {relpath_posix(vectors_path)} matches live Z3/TOML parameters ({len(vectors_payload['entries'])} schedules)")

    print(f"\nALL BRACKET & TAX SCHEDULE PROOFS PASSED in {time.perf_counter() - t0:.2f}s")


if __name__ == "__main__":
    main()

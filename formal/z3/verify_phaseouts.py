#!/usr/bin/env python3
"""Z3 SMT verification of live tax phase-out, FPL, credit, AMT, and rate-table parameters.

Parses live TY2025 & TY2026 parameter TOMLs via stdlib `tomllib`:
  - crates/t4a-fed-2025/params-f8962.toml (FPL tables, 249 Table 2 entries, repayment caps)
  - crates/t4a-fed-2026/params-f8962.toml (FPL tables, 167 Table 2 entries)
  - crates/t4a-fed-2025/params.toml (SALT, EITC, CTC, Sch 1-A, QBI, AMT, Dep Care, Ed, SLI, IRA)
  - crates/t4a-fed-2026/params.toml (EITC, CTC, Sch 1-A, QBI, AMT, IRA, SLI)
  - crates/t4a-fed-2026/phase2-params.toml (SALT, Dep Care, Education, Rental PAL)
  - crates/t4a-fed-2026/params-phase6.toml (Form 8839)
  - crates/t4a-fed-2026/params-phase7.toml (Form 8995-A consistency with [qbi])
  - crates/t4a-ca-2025/params.toml (exemptions, itemized, YCTC, FYTC, Dep Care, renter's, AMT)
  - crates/t4a-ca-2026/params.toml (exemptions, renter's, Dep Care, AMT 2025 floor)

Note on rate units:
  - TY2025 fed/ca TOMLs encode rates as percentages (e.g. "30" = 30%).
  - TY2026 fed TOMLs encode rates as decimals (e.g. "0.30" = 30%).
  - TY2026 ca TOML encodes rates as percentages (matching TY2025 ca).
"""

from __future__ import annotations

from datetime import date
from fractions import Fraction
import math
from pathlib import Path
import sys
import time
import tomllib
import z3


REPO_ROOT = Path(__file__).resolve().parents[2]
MAX_INCOME = 1_000_000_000


def prove(
    name: str,
    claim: z3.BoolRef,
    assumptions: list[z3.BoolRef] | None = None,
    timeout_ms: int = 10000,
) -> None:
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


def load_toml(rel: str) -> dict:
    with (REPO_ROOT / rel).open("rb") as f:
        return tomllib.load(f)


def parse_frac(s: str | int) -> Fraction:
    return Fraction(str(s).strip())


def parse_dollars(s: str | int) -> int:
    fr = parse_frac(s)
    assert fr.denominator == 1, f"Expected integer dollars, got {s!r}"
    return int(fr)


def parse_rate(s: str, is_decimal: bool) -> Fraction:
    fr = parse_frac(s)
    return fr if is_decimal else fr / 100


def z3_min(a: z3.ArithRef, b: z3.ArithRef) -> z3.ArithRef:
    return z3.If(a <= b, a, b)


def z3_max(a: z3.ArithRef, b: z3.ArithRef) -> z3.ArithRef:
    return z3.If(a >= b, a, b)


def z3_ceil_div(num: z3.ArithRef, den: int) -> z3.ArithRef:
    """Exact ceil(num / den) for num >= 0 and den > 0."""
    return (num + den - 1) / den


# ---------------------------------------------------------------------------
# 1. Form 8962 FPL & Table 2 Applicable Figures
# ---------------------------------------------------------------------------

def verify_f8962(rel: str, year: int) -> None:
    print(f"\n== {rel} [f8962] ==")
    data = load_toml(rel)["f8962"]

    regions = ("fpl_contiguous", "fpl_hawaii", "fpl_alaska")
    fpl_params: dict[str, tuple[int, int]] = {}
    for reg in regions:
        tbl = data[reg]
        base = [parse_dollars(x) for x in tbl["base"]]
        add = parse_dollars(tbl["additional_per_person"])
        assert len(base) == 8, f"{rel} {reg}: expected 8 base entries, got {len(base)}"
        assert add > 0, f"{rel} {reg}: additional_per_person must be > 0"
        for i in range(1, len(base)):
            assert base[i] - base[i - 1] == add, (
                f"{rel} {reg}: non-constant step at index {i}: {base[i]} - {base[i - 1]} != {add}"
            )
        fpl_params[reg] = (base[0], add)
    print("    [PASS] FPL base[0..7] has length 8 and exact constant additional_per_person step")

    n = z3.Int("hh_size")
    c_b, c_s = fpl_params["fpl_contiguous"]
    h_b, h_s = fpl_params["fpl_hawaii"]
    a_b, a_s = fpl_params["fpl_alaska"]
    fpl_c = c_b + (n - 1) * c_s
    fpl_h = h_b + (n - 1) * h_s
    fpl_a = a_b + (n - 1) * a_s
    prove(
        "FPL strict ordering 0 < Contiguous(n) < Hawaii(n) < Alaska(n) for 1 <= n <= 100",
        z3.And(0 < fpl_c, fpl_c < fpl_h, fpl_h < fpl_a),
        [n >= 1, n <= 100],
    )

    figs = [parse_frac(x) for x in data["table2"]["figures"]]
    if year == 2025:
        expected_len = 249
        start_pct = int(data["table2_start_pct"])
        end_pct = int(data["table2_end_pct"])
        lo_fig = parse_frac(data["below_150_figure"])
        hi_fig = parse_frac(data["at_or_above_400_figure"])
        assert (start_pct, end_pct) == (151, 399)
        lo_cutoff = 150
        hi_cutoff = 400

        # Repayment cap checks
        u200_s = parse_dollars(data["repay_cap_under_200_single"])
        u200_o = parse_dollars(data["repay_cap_under_200_other"])
        m200_s = parse_dollars(data["repay_cap_200_to_299_single"])
        m200_o = parse_dollars(data["repay_cap_200_to_299_other"])
        u400_s = parse_dollars(data["repay_cap_300_to_399_single"])
        u400_o = parse_dollars(data["repay_cap_300_to_399_other"])
        assert u200_s * 2 == u200_o and m200_s * 2 == m200_o and u400_s * 2 == u400_o
        assert 0 < u200_s < m200_s < u400_s
        print("    [PASS] TY2025 repayment caps: other == 2*single and strictly increasing across tiers")
    else:
        expected_len = 167
        start_pct = int(data["table2_start_pct"])
        max_pct = int(data["max_fpl_pct"])
        lo_fig = parse_frac(data["below_133_figure"])
        hi_fig = parse_frac(data["ceiling_300_to_400_figure"])
        assert (start_pct, max_pct) == (133, 400)
        lo_cutoff = 132
        hi_cutoff = 300

    assert len(figs) == expected_len, f"{rel}: expected {expected_len} Table 2 entries, got {len(figs)}"
    assert Fraction(0) <= lo_fig <= figs[0]
    assert figs[-1] <= hi_fig <= Fraction(1)
    for i in range(1, len(figs)):
        assert Fraction(0) <= figs[i] <= Fraction(1)
        assert figs[i] >= figs[i - 1], f"{rel}: Table 2 decreases at idx {i}: {figs[i-1]} -> {figs[i]}"

    scale = math.lcm(lo_fig.denominator, hi_fig.denominator, *(f.denominator for f in figs))
    lo_s = int(lo_fig * scale)
    hi_s = int(hi_fig * scale)
    scaled_figs = [int(f * scale) for f in figs]

    def table2_expr(pv: z3.ArithRef) -> z3.ArithRef:
        expr: z3.ArithRef = z3.IntVal(hi_s)
        for offset in range(len(scaled_figs) - 1, -1, -1):
            pct = start_pct + offset
            expr = z3.If(pv == pct, z3.IntVal(scaled_figs[offset]), expr)
        return z3.If(pv <= lo_cutoff, z3.IntVal(lo_s), z3.If(pv >= hi_cutoff, z3.IntVal(hi_s), expr))

    p1, p2 = z3.Ints("fpl_p1 fpl_p2")
    e1, e2 = table2_expr(p1), table2_expr(p2)
    prove(
        f"Table 2 ({len(figs)} entries) bounded in [0, 1] and monotone on FPL% 0..=400",
        z3.And(e1 >= 0, e1 <= scale, e1 <= e2),
        [p1 >= 0, p1 <= p2, p2 <= 400],
    )


# ---------------------------------------------------------------------------
# 2. Federal SALT Cap & OBBBA Phase-Down
# ---------------------------------------------------------------------------

def verify_salt(rel: str, is_decimal: bool, is_2026: bool) -> None:
    print(f"\n== {rel} [salt] ==")
    salt = load_toml(rel)["salt"]
    cap = parse_dollars(salt["cap"])
    floor = parse_dollars(salt["floor"])
    mfs_div = int(salt["mfs_divisor"])
    rate = parse_rate(salt["phase_down_rate"], is_decimal)
    if is_2026:
        thresh_other = parse_dollars(salt["threshold_other"])
        thresh_mfs = parse_dollars(salt["threshold_mfs"])
    else:
        thresh_other = parse_dollars(salt["phase_down_threshold"]["single"])
        assert parse_dollars(salt["phase_down_threshold"]["mfj"]) == thresh_other
        assert parse_dollars(salt["phase_down_threshold"]["hoh"]) == thresh_other
        assert parse_dollars(salt["phase_down_threshold"]["qss"]) == thresh_other
        thresh_mfs = parse_dollars(salt["phase_down_threshold"]["mfs"])

    assert 0 < floor < cap
    assert mfs_div == 2
    assert thresh_mfs * mfs_div == thresh_other
    assert Fraction(0) < rate <= Fraction(1)

    scale = rate.denominator
    r_s = int(rate * scale)

    def salt_limit(magi: z3.ArithRef, t: int, c: int, f: int) -> z3.ArithRef:
        excess = z3_max(z3.IntVal(0), magi - t)
        reduced = c * scale - excess * r_s
        return z3_max(z3.IntVal(f * scale), reduced)

    m1, m2 = z3.Ints("magi1 magi2")
    lim1 = salt_limit(m1, thresh_other, cap, floor)
    lim2 = salt_limit(m2, thresh_other, cap, floor)
    prove(
        "SALT limit_other bounded in [floor, cap], continuous at threshold, monotonically non-increasing",
        z3.And(
            lim1 >= floor * scale,
            lim1 <= cap * scale,
            lim1 >= lim2,
            z3.substitute(lim1, (m1, z3.IntVal(thresh_other))) == cap * scale,
        ),
        [m1 >= 0, m1 <= m2, m2 <= MAX_INCOME],
    )

    mfs_cap = cap // mfs_div
    mfs_floor = floor // mfs_div
    assert mfs_cap * mfs_div == cap and mfs_floor * mfs_div == floor
    ml1 = salt_limit(m1, thresh_mfs, mfs_cap, mfs_floor)
    ml2 = salt_limit(m2, thresh_mfs, mfs_cap, mfs_floor)
    prove(
        "SALT limit_mfs exact half symmetry: bounded in [floor/2, cap/2] and monotonically non-increasing",
        z3.And(
            ml1 >= mfs_floor * scale,
            ml1 <= mfs_cap * scale,
            ml1 >= ml2,
            z3.substitute(ml1, (m1, z3.IntVal(thresh_mfs))) == mfs_cap * scale,
        ),
        [m1 >= 0, m1 <= m2, m2 <= MAX_INCOME],
    )


# ---------------------------------------------------------------------------
# 3. Federal EITC Schedule
# ---------------------------------------------------------------------------

def verify_eitc(rel: str, is_2026: bool) -> None:
    print(f"\n== {rel} [eitc] ==")
    eitc = load_toml(rel)["eitc"]
    rows = []
    if is_2026:
        for ch in range(4):
            k = f"children_{ch}"
            rows.append({
                "children": ch,
                "eia": parse_dollars(eitc["earned_income_amount"][k]),
                "max_c": parse_dollars(eitc["max_credit"][k]),
                "cr": parse_rate(eitc["credit_rate"][k], True),
                "pr": parse_rate(eitc["phaseout_rate"][k], True),
                "start_other": parse_dollars(eitc["phaseout_start_other"][k]),
                "end_other": parse_dollars(eitc["phaseout_complete_other"][k]),
                "start_mfj": parse_dollars(eitc["phaseout_start_mfj"][k]),
                "end_mfj": parse_dollars(eitc["phaseout_complete_mfj"][k]),
            })
    else:
        for r in eitc["schedule"]:
            rows.append({
                "children": int(r["children"]),
                "eia": parse_dollars(r["earned_income_amount"]),
                "max_c": parse_dollars(r["max_credit"]),
                "cr": parse_rate(r["credit_rate"], False),
                "pr": parse_rate(r["phaseout_rate"], False),
                "start_other": parse_dollars(r["phaseout_start_other"]),
                "end_other": parse_dollars(r["phaseout_end_other"]),
                "start_mfj": parse_dollars(r["phaseout_start_mfj"]),
                "end_mfj": parse_dollars(r["phaseout_end_mfj"]),
            })

    assert [r["children"] for r in rows] == [0, 1, 2, 3]
    for r in rows:
        ch = r["children"]
        assert 0 < r["eia"] <= r["start_other"] < r["start_mfj"]
        assert r["start_other"] < r["end_other"]
        assert r["start_mfj"] < r["end_mfj"]
        assert abs(r["eia"] * r["cr"] - r["max_c"]) <= Fraction(1), (
            f"{rel} eitc ch={ch}: eia*cr={r['eia']*r['cr']} vs max_credit={r['max_c']}"
        )
        scale = math.lcm(r["cr"].denominator, r["pr"].denominator)
        cr_s = int(r["cr"] * scale)
        pr_s = int(r["pr"] * scale)
        max_s = r["max_c"] * scale

        for label, start, end in (
            ("other", r["start_other"], r["end_other"]),
            ("mfj", r["start_mfj"], r["end_mfj"]),
        ):
            def eitc_expr(e: z3.ArithRef, agi: z3.ArithRef) -> z3.ArithRef:
                base = z3_min(e * cr_s, z3.IntVal(max_s))
                inc = z3_max(e, agi)
                red = z3_max(z3.IntVal(0), inc - start) * pr_s
                return z3_max(z3.IntVal(0), base - red)

            e1, e2, agi1, agi2 = z3.Ints("e1 e2 agi1 agi2")
            c_gen = eitc_expr(e1, agi1)
            c_diag1 = eitc_expr(e1, e1)
            c_diag2 = eitc_expr(e2, e2)
            c_end = eitc_expr(z3.IntVal(r["eia"]), z3.IntVal(end))
            prove(
                f"ch={ch} {label}: bounds [0, max], phase-in mono, plateau (within $1), phase-out mono, end<=$1",
                z3.And(
                    c_gen >= 0,
                    c_gen <= max_s,
                    z3.Implies(z3.And(e1 <= e2, e2 <= r["eia"]), c_diag1 <= c_diag2),
                    z3.Implies(
                        z3.And(e1 >= r["eia"], e1 <= start),
                        z3.And(c_diag1 >= max_s - scale, c_diag1 <= max_s),
                    ),
                    z3.Implies(
                        z3.And(start <= agi1, agi1 <= agi2, e1 <= agi1),
                        eitc_expr(e1, agi1) >= eitc_expr(e1, agi2),
                    ),
                    c_end <= scale,
                ),
                [e1 >= 0, e1 <= 1_000_000, e2 >= 0, e2 <= 1_000_000, agi1 >= 0, agi1 <= 1_000_000, agi2 >= 0, agi2 <= 1_000_000],
            )


# ---------------------------------------------------------------------------
# 4. Child Tax Credit & OBBBA Schedule 1-A Deductions
# ---------------------------------------------------------------------------

def verify_ctc_and_sch1a(rel: str, is_2026: bool) -> None:
    data = load_toml(rel)
    print(f"\n== {rel} [child_tax_credit] ==")
    ctc = data["child_tax_credit"]
    if is_2026:
        per_child = parse_dollars(ctc["amount_per_child"])
        actc_max = parse_dollars(ctc["actc_max_per_child"])
        start_other = parse_dollars(ctc["phaseout_threshold_other"])
        start_mfj = parse_dollars(ctc["phaseout_threshold_mfj"])
        step = parse_dollars(ctc["phaseout_step"])
        reduction = parse_dollars(ctc["phaseout_reduction"])
    else:
        per_child = parse_dollars(ctc["per_child"])
        actc_max = parse_dollars(ctc["actc_max_per_child"])
        start_other = parse_dollars(ctc["phaseout_start"]["single"])
        start_mfj = parse_dollars(ctc["phaseout_start"]["mfj"])
        step = parse_dollars(ctc["phaseout_step"])
        pr = parse_rate(ctc["phaseout_rate"], False)
        reduction_f = pr * step
        assert reduction_f.denominator == 1
        reduction = int(reduction_f)

    assert 0 < actc_max <= per_child
    assert start_mfj == 2 * start_other
    assert step > 0 and reduction > 0

    k, m1, m2 = z3.Ints("ctc_k ctc_m1 ctc_m2")
    for label, start in (("other", start_other), ("mfj", start_mfj)):
        def ctc_expr(magi: z3.ArithRef) -> z3.ArithRef:
            excess = z3_max(z3.IntVal(0), magi - start)
            steps = z3.If(excess > 0, z3_ceil_div(excess, step), z3.IntVal(0))
            return z3_max(z3.IntVal(0), k * per_child - steps * reduction)

        v1, v2 = ctc_expr(m1), ctc_expr(m2)
        prove(
            f"CTC {label}: bounds [0, k*per_child] and monotonically non-increasing for k in 1..=10",
            z3.And(v1 >= 0, v1 <= k * per_child, v1 >= v2),
            [k >= 1, k <= 10, m1 >= 0, m1 <= m2, m2 <= MAX_INCOME],
        )

    print(f"\n== {rel} [Schedule 1-A OBBBA deductions] ==")
    sen = data["senior_deduction"]
    sen_amt = parse_dollars(sen["amount"])
    sen_rate = parse_rate(sen["phaseout_rate"], is_2026)
    sen_start = parse_dollars(sen["phaseout_single"] if is_2026 else sen["phaseout_start"]["single"])
    sen_mfj = parse_dollars(sen["phaseout_mfj"] if is_2026 else sen["phaseout_start"]["mfj"])
    assert sen_mfj == 2 * sen_start
    sr_den = sen_rate.denominator
    sr_num = int(sen_rate * sr_den)
    ms1, ms2 = z3.Ints("s1a_m1 s1a_m2")
    sen_v1 = z3_max(z3.IntVal(0), sen_amt * sr_den - z3_max(z3.IntVal(0), ms1 - sen_start) * sr_num)
    sen_v2 = z3_max(z3.IntVal(0), sen_amt * sr_den - z3_max(z3.IntVal(0), ms2 - sen_start) * sr_num)
    prove(
        "senior_deduction bounded [0, max] and monotonically non-increasing",
        z3.And(sen_v1 >= 0, sen_v1 <= sen_amt * sr_den, sen_v1 >= sen_v2),
        [ms1 >= 0, ms1 <= ms2, ms2 <= MAX_INCOME],
    )

    step_specs = [
        ("qualified_tips" if is_2026 else "tips_deduction", "floor", "single"),
        ("qualified_overtime" if is_2026 else "overtime_deduction", "floor", "single"),
        ("car_loan_interest" if is_2026 else "car_loan_interest_deduction", "ceil", "single"),
    ]
    for sec_name, rounding, _ in step_specs:
        sec = data[sec_name]
        if is_2026:
            max_d = parse_dollars(sec["max_single"] if "max_single" in sec else sec["max_deduction"])
            p_start = parse_dollars(sec["phaseout_single"])
            p_mfj = parse_dollars(sec["phaseout_mfj"])
            red = parse_dollars(sec["reduction_per_thousand"])
            st = parse_dollars(sec["step"])
        else:
            raw_max = sec["max_deduction"]
            max_d = parse_dollars(raw_max["single"] if isinstance(raw_max, dict) else raw_max)
            p_start = parse_dollars(sec["phaseout_start"]["single"])
            p_mfj = parse_dollars(sec["phaseout_start"]["mfj"])
            red = parse_dollars(sec["reduction_per_step"])
            st = parse_dollars(sec["step"])
        assert p_mfj == 2 * p_start and max_d > 0 and red > 0 and st > 0

        def ded_expr(magi: z3.ArithRef, s_start: int = p_start, s_step: int = st, s_red: int = red, s_max: int = max_d, mode: str = rounding) -> z3.ArithRef:
            excess = z3_max(z3.IntVal(0), magi - s_start)
            if mode == "ceil":
                n_steps = z3.If(excess > 0, z3_ceil_div(excess, s_step), z3.IntVal(0))
            else:
                n_steps = excess / s_step
            return z3_max(z3.IntVal(0), s_max - n_steps * s_red)

        d1, d2 = ded_expr(ms1), ded_expr(ms2)
        prove(
            f"{sec_name} ({rounding}-step) bounded [0, {max_d}] and monotonically non-increasing",
            z3.And(d1 >= 0, d1 <= max_d, d1 >= d2),
            [ms1 >= 0, ms1 <= ms2, ms2 <= MAX_INCOME],
        )


# ---------------------------------------------------------------------------
# 5. QBI, AMT, Dependent Care, Education, SLI, IRA, Form 8839, Rental PAL
# ---------------------------------------------------------------------------

def prove_linear_phaseout(label: str, start: int, span: int) -> None:
    assert start >= 0 and span > 0, f"{label}: invalid range start={start} span={span}"
    x1, x2 = z3.Ints("po_x1 po_x2")

    def frac(x: z3.ArithRef) -> z3.ArithRef:
        return z3_min(z3.IntVal(span), z3_max(z3.IntVal(0), x - start))

    f1, f2 = frac(x1), frac(x2)
    prove(
        f"{label}: phase-out numerator in [0, {span}] and monotonically non-decreasing",
        z3.And(f1 >= 0, f1 <= span, f1 <= f2),
        [x1 >= 0, x1 <= x2, x2 <= MAX_INCOME],
    )


def verify_rate_table(label: str, rows: list[dict], is_decimal: bool) -> None:
    prev_agi = -1
    prev_rate: Fraction | None = None
    for i, r in enumerate(rows):
        rate = parse_rate(r["rate"], is_decimal)
        assert Fraction(0) <= rate <= Fraction(1), f"{label}[{i}]: rate {rate} out of [0,1]"
        if prev_rate is not None:
            assert rate <= prev_rate, f"{label}[{i}]: rate increased {prev_rate} -> {rate}"
        prev_rate = rate
        if "agi_up_to" in r:
            agi = parse_dollars(r["agi_up_to"])
            assert agi > prev_agi, f"{label}[{i}]: agi_up_to {agi} not strictly ascending"
            prev_agi = agi
        else:
            assert i == len(rows) - 1, f"{label}[{i}]: open-ended row must be last"
    print(f"    [PASS] {label}: {len(rows)} rows strictly ascending, rates in [0,1] non-increasing")


def verify_fed_other_phaseouts() -> None:
    fed25 = load_toml("crates/t4a-fed-2025/params.toml")
    fed26 = load_toml("crates/t4a-fed-2026/params.toml")
    p2_26 = load_toml("crates/t4a-fed-2026/phase2-params.toml")
    p6_26 = load_toml("crates/t4a-fed-2026/params-phase6.toml")
    p7_26 = load_toml("crates/t4a-fed-2026/params-phase7.toml")

    print("\n== Federal QBI ([qbi] & [f8995a]) ==")
    for st in ("single", "mfj", "mfs", "hoh", "qss"):
        t = parse_dollars(fed25["qbi"]["threshold"][st])
        end = parse_dollars(fed25["qbi"]["phase_in_end"][st])
        prove_linear_phaseout(f"TY2025 QBI {st}", t, end - t)

    q26 = fed26["qbi"]
    f8995a = p7_26["f8995a"]
    for key in ("threshold_mfj", "threshold_mfs", "threshold_other", "phasein_range_mfj", "phasein_range_other"):
        assert parse_dollars(q26[key]) == parse_dollars(f8995a[key]), f"TY2026 [qbi].{key} != [f8995a].{key}"
    print("    [PASS] TY2026 [qbi] and [f8995a] thresholds/ranges match identically")
    prove_linear_phaseout("TY2026 QBI other", parse_dollars(q26["threshold_other"]), parse_dollars(q26["phasein_range_other"]))
    prove_linear_phaseout("TY2026 QBI mfj", parse_dollars(q26["threshold_mfj"]), parse_dollars(q26["phasein_range_mfj"]))
    prove_linear_phaseout("TY2026 QBI mfs", parse_dollars(q26["threshold_mfs"]), parse_dollars(q26["phasein_range_other"]))

    print("\n== Federal AMT ([amt]) ==")
    for label, amt, is_dec in (("TY2025", fed25["amt"], False), ("TY2026", fed26["amt"], True)):
        p_rate = parse_rate(amt["phaseout_rate"], is_dec)
        assert Fraction(0) < p_rate <= Fraction(1)
        pr_d = p_rate.denominator
        pr_n = int(p_rate * pr_d)
        for st in ("single", "mfj", "mfs"):
            if is_dec:
                ex = parse_dollars(amt[f"exemption_{st}"])
                ps = parse_dollars(amt[f"phaseout_start_{st}"])
            else:
                ex = parse_dollars(amt["exemption"][st])
                ps = parse_dollars(amt["phaseout_start"][st])
            a1, a2 = z3.Ints("amti1 amti2")
            e1 = z3_max(z3.IntVal(0), ex * pr_d - z3_max(z3.IntVal(0), a1 - ps) * pr_n)
            e2 = z3_max(z3.IntVal(0), ex * pr_d - z3_max(z3.IntVal(0), a2 - ps) * pr_n)
            prove(
                f"{label} AMT exemption {st}: bounded [0, {ex}] and monotonically non-increasing",
                z3.And(e1 >= 0, e1 <= ex * pr_d, e1 >= e2),
                [a1 >= 0, a1 <= a2, a2 <= MAX_INCOME],
            )
    amt26 = fed26["amt"]
    r26 = parse_rate(amt26["rate_26"], True)
    r28 = parse_rate(amt26["rate_28"], True)
    assert parse_dollars(amt26["breakpoint_other"]) * (r28 - r26) == parse_dollars(amt26["breakpoint_offset_other"])
    assert parse_dollars(amt26["breakpoint_mfs"]) * (r28 - r26) == parse_dollars(amt26["breakpoint_offset_mfs"])
    print("    [PASS] TY2026 AMT 26%/28% breakpoint offsets ensure exact continuity")

    print("\n== Federal Dependent Care Rate Tables ==")
    verify_rate_table("TY2025 dependent_care.rate_table", fed25["dependent_care"]["rate_table"], False)
    verify_rate_table("TY2026 dependent_care.tier1_table", p2_26["dependent_care"]["tier1_table"], True)
    verify_rate_table("TY2026 dependent_care.mfj_tier2_table", p2_26["dependent_care"]["mfj_tier2_table"], True)
    verify_rate_table("TY2026 dependent_care.other_tier2_table", p2_26["dependent_care"]["other_tier2_table"], True)

    print("\n== Federal IRA/Roth, SLI, Education, Form 8839, Rental PAL ==")
    for name, rng in fed25["ira"]["covered_phaseout"].items():
        prove_linear_phaseout(f"TY2025 IRA covered {name}", parse_dollars(rng["start"]), parse_dollars(rng["end"]) - parse_dollars(rng["start"]))
    for name, rng in fed25["ira"]["roth_phaseout"].items():
        prove_linear_phaseout(f"TY2025 Roth {name}", parse_dollars(rng["start"]), parse_dollars(rng["end"]) - parse_dollars(rng["start"]))
    for key in ("trad_covered_single", "trad_covered_mfj", "trad_covered_mfs", "trad_spouse_covered_mfj", "roth_single", "roth_mfj", "roth_mfs"):
        lo, hi = [parse_dollars(x) for x in fed26["ira"][key]]
        prove_linear_phaseout(f"TY2026 IRA {key}", lo, hi - lo)
    for st in ("single", "mfj"):
        prove_linear_phaseout(
            f"TY2025 SLI {st}",
            parse_dollars(fed25["student_loan_interest"]["phaseout_start"][st]),
            parse_dollars(fed25["student_loan_interest"]["phaseout_range"][st]),
        )
        lo, hi = [parse_dollars(x) for x in fed26["adjustments"][f"sli_phaseout_{st}"]]
        prove_linear_phaseout(f"TY2026 SLI {st}", lo, hi - lo)
    for st in ("single", "mfj"):
        rng = parse_dollars(fed25["education_credits"]["phaseout_range"][st])
        lim = parse_dollars(fed25["education_credits"]["magi_limit"][st])
        prove_linear_phaseout(f"TY2025 Education {st}", lim - rng, rng)
    for st in ("other", "mfj"):
        rng = parse_dollars(p2_26["education_credits"][f"phaseout_range_{st}"])
        lim = parse_dollars(p2_26["education_credits"][f"magi_limit_{st}"])
        prove_linear_phaseout(f"TY2026 Education {st}", lim - rng, rng)
    f8839 = p6_26["f8839"]
    prove_linear_phaseout("TY2026 Form 8839", parse_dollars(f8839["magi_phaseout_start"]), parse_dollars(f8839["magi_phaseout_span"]))
    pal = p2_26["rental_passive_loss"]
    prove_linear_phaseout("TY2026 Rental PAL other", parse_dollars(pal["phaseout_start"]), parse_dollars(pal["phaseout_ceiling"]) - parse_dollars(pal["phaseout_start"]))
    prove_linear_phaseout("TY2026 Rental PAL mfs_apart", parse_dollars(pal["phaseout_start_mfs_apart"]), parse_dollars(pal["phaseout_ceiling_mfs_apart"]) - parse_dollars(pal["phaseout_start_mfs_apart"]))


# ---------------------------------------------------------------------------
# 6. California Phase-Outs & Credits
# ---------------------------------------------------------------------------

def verify_california() -> None:
    ca25 = load_toml("crates/t4a-ca-2025/params.toml")
    ca26 = load_toml("crates/t4a-ca-2026/params.toml")

    print("\n== California TY2025 & TY2026 Phase-Outs & Credits ==")
    # Exemption credits step phaseout (TY2025)
    ex25 = ca25["exemption_credits"]
    step_s = parse_dollars(ex25["phaseout_step_single"])
    step_m = parse_dollars(ex25["phaseout_step_mfs"])
    red = parse_dollars(ex25["reduction_per_step"])
    assert step_m * 2 == step_s and red > 0
    credit_base = parse_dollars(ex25["personal"])
    m1, m2 = z3.Ints("ca_ex_m1 ca_ex_m2")
    for st, st_step in (("single", step_s), ("mfj", step_s), ("mfs", step_m)):
        th = parse_dollars(ex25["phaseout_threshold"][st])
        def ex_expr(agi: z3.ArithRef) -> z3.ArithRef:
            excess = z3_max(z3.IntVal(0), agi - th)
            steps = z3.If(excess > 0, z3_ceil_div(excess, st_step), z3.IntVal(0))
            return z3_max(z3.IntVal(0), credit_base - steps * red)
        prove(
            f"CA25 exemption_credits {st}: bounded [0, {credit_base}] and monotonically non-increasing",
            z3.And(ex_expr(m1) >= 0, ex_expr(m1) <= credit_base, ex_expr(m1) >= ex_expr(m2)),
            [m1 >= 0, m1 <= m2, m2 <= MAX_INCOME],
        )

    # Itemized deduction limitation (TY2025: 6% / 80% Pease)
    it25 = ca25["itemized_deductions_limitation"]
    it_r = parse_rate(it25["reduction_rate"], False)
    it_cap = parse_rate(it25["max_reduction_rate"], False)
    assert Fraction(0) < it_r < it_cap <= Fraction(1)
    assert parse_dollars(it25["threshold"]["single"]) < parse_dollars(it25["threshold"]["hoh"]) < parse_dollars(it25["threshold"]["mfj"])
    print("    [PASS] CA25 itemized Pease 6%/80% rates valid and thresholds strictly ordered")

    # YCTC & FYTC complete phaseout
    for sec_name, rate_key, max_key in (
        ("yctc", "reduction_rate_cents", "max_credit"),
        ("fytc", "reduction_rate_single_cents", "max_credit_single"),
        ("fytc", "reduction_rate_both_cents", "max_credit_both"),
    ):
        sec = ca25[sec_name]
        max_c = parse_dollars(sec[max_key])
        th = parse_dollars(sec["phaseout_threshold"])
        complete = parse_dollars(sec["complete_phaseout"])
        red_per_100 = parse_frac(sec[rate_key])  # dollars per $100 (e.g. "21.71" = $21.71 per $100)
        # Compute credit at complete_phaseout: max_c - ceil((complete - th)/100) * red_per_100
        steps_at_end = math.ceil((complete - th) / 100)
        rem = max_c - steps_at_end * red_per_100
        assert rem <= Fraction(1), f"CA25 {sec_name}.{max_key}: remaining ${float(rem):.2f} at complete_phaseout={complete}"
        print(f"    [PASS] CA25 {sec_name}.{max_key}: phases out completely by ${complete} (residual ${float(rem):.2f})")

    # Dependent care & renter's credit
    for label, tbl in (
        ("CA25 dependent_care.rate_table_line7", ca25["dependent_care"]["rate_table_line7"]),
        ("CA25 dependent_care.rate_table_line9", ca25["dependent_care"]["rate_table_line9"]),
        ("CA26 dependent_care.rate_table_line7", ca26["dependent_care"]["rate_table_line7"]),
        ("CA26 dependent_care.rate_table_line9", ca26["dependent_care"]["rate_table_line9"]),
    ):
        verify_rate_table(label, tbl, False)

    for label, rc in (("CA25", ca25["renters_credit"]), ("CA26", ca26["renters_credit"])):
        assert parse_dollars(rc["amount_mfj"]) == 2 * parse_dollars(rc["amount_single"])
        assert parse_dollars(rc["agi_limit_mfj"]) == 2 * parse_dollars(rc["agi_limit_single"])
    print("    [PASS] CA25 & CA26 renters_credit: MFJ amount and AGI limit are exact 2x single")

    # CA AMT (TY2025 & TY2026 floor)
    for label, amt in (("CA25 amt", ca25["amt"]), ("CA26 amt_floor_2025", ca26["amt_floor_2025"])):
        p_rate = parse_rate(amt["phaseout_rate"], False)
        pr_d = p_rate.denominator
        pr_n = int(p_rate * pr_d)
        for st in ("single", "mfj", "mfs"):
            ex = parse_dollars(amt["exemption"][st])
            ps = parse_dollars(amt["phaseout_start"][st])
            zero_at = parse_dollars(amt["zero_exemption_at"][st])
            at_zero = ex - (zero_at - ps) * p_rate
            assert abs(at_zero) <= Fraction(2), f"{label} {st}: exemption at {zero_at} is ${float(at_zero):.2f}"
            a1, a2 = z3.Ints("ca_amti1 ca_amti2")
            e1 = z3_max(z3.IntVal(0), ex * pr_d - z3_max(z3.IntVal(0), a1 - ps) * pr_n)
            e2 = z3_max(z3.IntVal(0), ex * pr_d - z3_max(z3.IntVal(0), a2 - ps) * pr_n)
            prove(
                f"{label} {st}: exemption in [0, {ex}], zeroes by {zero_at}, monotonically non-increasing",
                z3.And(e1 >= 0, e1 <= ex * pr_d, e1 >= e2),
                [a1 >= 0, a1 <= a2, a2 <= MAX_INCOME],
            )


# ---------------------------------------------------------------------------
# 7. Remaining Federal 2026 Parameter TOMLs
# ---------------------------------------------------------------------------

def _assert_dates_ascending(label: str, dates: list[str]) -> None:
    parsed = [date.fromisoformat(d) for d in dates]
    for i in range(1, len(parsed)):
        assert parsed[i] > parsed[i - 1], f"{label}: date {parsed[i]} not after {parsed[i - 1]}"


def _trunc_decimal(fr: Fraction, places: int) -> Fraction:
    scale = 10 ** places
    return Fraction(int(fr * scale), scale)


def verify_fed_2026_remaining() -> None:
    print("\n== Federal TY2026 Remaining Parameter TOMLs ==")

    # capital-params.toml
    cap = load_toml("crates/t4a-fed-2026/capital-params.toml")
    assert cap["source"].strip()
    ll = parse_dollars(cap["loss_limit"])
    ll_mfs = parse_dollars(cap["loss_limit_mfs"])
    assert ll == 3000 and ll_mfs * 2 == ll
    oc_s = parse_dollars(cap["ordinary_ceiling_single"])
    oc_m = parse_dollars(cap["ordinary_ceiling_mfj"])
    oc_mfs = parse_dollars(cap["ordinary_ceiling_mfs"])
    oc_hoh = parse_dollars(cap["ordinary_ceiling_hoh"])
    oc_qss = parse_dollars(cap["ordinary_ceiling_qss"])
    assert oc_s == oc_mfs and oc_s * 2 == oc_m and oc_qss == oc_m and 0 < oc_hoh <= oc_m
    print("    [PASS] TY2026 capital-params.toml: loss limits & ordinary ceilings symmetric")

    # params-retirement.toml
    ret = load_toml("crates/t4a-fed-2026/params-retirement.toml")
    assert ret["source"].strip()
    assert 0 < parse_dollars(ret["elective_deferral_limit"]) < parse_dollars(ret["section_415c_limit"])
    assert 0 < parse_dollars(ret["catch_up_50_plus"]) < parse_dollars(ret["catch_up_60_63"])
    assert 0 < parse_dollars(ret["simple_limit"]) < parse_dollars(ret["simple_enhanced_limit"])
    assert 0 < parse_dollars(ret["qcd_split_interest_limit"]) < parse_dollars(ret["qcd_limit"])
    assert parse_dollars(ret["roth_catchup_wage_threshold"]) > 0
    _assert_dates_ascending("TY2026 retirement catch_up_60_63 DOB", [ret["catch_up_60_63_min_dob"], ret["catch_up_60_63_max_dob"]])
    er = parse_rate(ret["early_distribution_penalty_rate"], True)
    sr = parse_rate(ret["early_distribution_simple_penalty_rate"], True)
    assert Fraction(0) < er < sr <= Fraction(1)
    assert parse_frac(ret["early_distribution_min_age"]) == Fraction(119, 2)
    print("    [PASS] TY2026 params-retirement.toml: deferral/QCD/catch-up/penalty bounds")

    # foreign-tax-params.toml
    ftc = load_toml("crates/t4a-fed-2026/foreign-tax-params.toml")
    assert ftc["source"].strip()
    assert parse_dollars(ftc["direct_credit_limit_mfj"]) == 2 * parse_dollars(ftc["direct_credit_limit_single"]) > 0
    print("    [PASS] TY2026 foreign-tax-params.toml: MFJ == 2*single > 0")

    # fbar-params.toml
    fbar = load_toml("crates/t4a-fed-2026/fbar-params.toml")
    _verify_fbar_file("TY2026 fbar-params.toml", fbar, 2026)

    # phase3-params.toml
    p3 = load_toml("crates/t4a-fed-2026/phase3-params.toml")
    f8283 = p3["f8283"]
    assert f8283["source"].strip()
    t_seq = [
        parse_dollars(f8283[k])
        for k in ("acknowledgment", "form8283", "appraisal", "art_appraisal_attach", "general_appraisal_attach")
    ]
    assert all(t_seq[i] < t_seq[i + 1] for i in range(len(t_seq) - 1)) and t_seq[0] > 0
    assert parse_dollars(f8283["historic_easement_fee_threshold"]) > 0
    assert f8283["earliest_appraisal_days_before"] > 0 and f8283["max_section_a_rows"] > 0 and f8283["max_section_b_rows"] > 0
    assert f8283["long_term_holding_months"] == 12 and f8283["vin_length"] == 17
    _assert_dates_ascending("TY2026 f8283", [f8283["tax_year_start"], f8283["tax_year_end"], f8283["return_due_date"]])

    f5329 = p3["f5329"]
    assert f5329["source"].strip()
    for rk in ("early_rate", "simple_early_rate", "excess_rate", "rmd_corrected_rate", "rmd_uncorrected_rate", "trump_earnings_rate"):
        rv = parse_rate(f5329[rk], True)
        assert Fraction(0) < rv <= Fraction(1), f"f5329.{rk}={rv}"
    assert parse_rate(f5329["early_rate"], True) < parse_rate(f5329["simple_early_rate"], True)
    assert parse_rate(f5329["rmd_corrected_rate"], True) < parse_rate(f5329["rmd_uncorrected_rate"], True)
    assert 0 < parse_dollars(f5329["coverdell_limit"]) < parse_dollars(f5329["trump_limit"]) < parse_dollars(f5329["able_limit"])
    assert 0 < parse_dollars(f5329["ira_round_step"]) < parse_dollars(f5329["ira_minimum"])
    assert f5329["ratio_places"] >= 3

    f2210 = p3["f2210"]
    assert f2210["source"].strip()
    assert parse_dollars(f2210["min_balance_due"]) > 0
    assert Fraction(0) < parse_rate(f2210["current_year_pct"], True) <= parse_rate(f2210["prior_year_pct"], True) < parse_rate(f2210["prior_year_pct_high_agi"], True)
    assert parse_dollars(f2210["high_agi_other"]) == 2 * parse_dollars(f2210["high_agi_mfs"])
    assert Fraction(f2210["installment_fraction_num"], f2210["installment_fraction_den"]) == Fraction(1, 4)
    _assert_dates_ascending("TY2026 f2210 due_dates", [*f2210["due_dates"], f2210["return_due_date"]])
    _assert_dates_ascending("TY2026 f2210 window", [f2210["earliest_payment_date"], f2210["early_return_cutoff"], f2210["return_due_date"]])
    assert f2210["denominator_days"] == 365
    ss_p3 = [parse_dollars(x) for x in f2210["sch_ai_ss_limits"]]
    assert all(ss_p3[i] < ss_p3[i + 1] for i in range(len(ss_p3) - 1)) and ss_p3[-1] == 4 * ss_p3[0]
    _verify_f2210_rate_periods("TY2026 f2210", f2210["rate_periods"], f2210["denominator_days"])

    f1116 = p3["f1116"]
    assert f1116["source"].strip()
    assert parse_dollars(f1116["direct_credit_limit_mfj"]) == 2 * parse_dollars(f1116["direct_credit_limit_single"]) > 0
    assert parse_dollars(f1116["direct_credit_limit_single"]) == parse_dollars(ftc["direct_credit_limit_single"])
    assert parse_dollars(f1116["gross_foreign_income_interest_exempt_threshold"]) > 0
    assert parse_dollars(f1116["qdcg_exception_foreign_gain_limit"]) > 0
    assert parse_dollars(f1116["alt_comp_sourcing_threshold"]) > 0
    for st in ("single", "mfj", "mfs", "hoh", "qss"):
        assert parse_dollars(f1116[f"qdcg_exception_ordinary_{st}"]) == parse_dollars(cap[f"ordinary_ceiling_{st}"])
    print("    [PASS] TY2026 phase3-params.toml: f8283, f5329, f2210, f1116")

    # params-phase4.toml
    p4 = load_toml("crates/t4a-fed-2026/params-phase4.toml")
    hos = p4["home_office_simplified"]
    assert hos["source"].strip()
    assert parse_dollars(hos["rate_per_sqft"]) * hos["max_sqft"] == 1500
    assert hos["months_per_year"] == 12 and 0 < hos["min_days_in_month"] <= 31

    f8829 = p4["f8829"]
    _verify_f8829("TY2026 f8829", f8829)

    schh = p4["schh"]
    _verify_schh("TY2026 schh", schh)

    f5695 = p4["f5695"]
    assert f5695["source"].strip()
    assert f5695["sec25c_termination_date"] == "2025-12-31"
    assert f5695["sec25d_termination_date"] == "2025-12-31"

    sch_ai = p4["sch_ai"]
    assert sch_ai["source"].strip()
    months = sch_ai["period_months"]
    nums = sch_ai["annualization_factors_num"]
    dens = sch_ai["annualization_factors_den"]
    pcts = [parse_rate(x, True) for x in sch_ai["applicable_pcts"]]
    ss_lims = [parse_dollars(x) for x in sch_ai["ss_limits"]]
    se_ss = [parse_rate(x, True) for x in sch_ai["se_ss_rates"]]
    se_med = [parse_rate(x, True) for x in sch_ai["se_medicare_rates"]]
    assert len(months) == len(nums) == len(dens) == len(pcts) == len(ss_lims) == len(se_ss) == len(se_med) == 4
    ss_base = parse_dollars(schh["ss_wage_base"])
    ss_r = parse_rate(schh["ss_rate"], True)
    med_r = parse_rate(schh["medicare_rate"], True)
    for i in range(4):
        fac = Fraction(nums[i], dens[i])
        assert months[i] * fac == Fraction(12), f"sch_ai[{i}]: months*factor != 12"
        assert Fraction(0) < pcts[i] <= Fraction(1)
        assert ss_lims[i] * 12 == ss_base * months[i], f"sch_ai[{i}]: ss_limit mismatch"
        assert se_ss[i] == ss_r * fac, f"sch_ai[{i}]: se_ss_rate mismatch"
        assert se_med[i] == med_r * fac, f"sch_ai[{i}]: se_medicare_rate mismatch"
        if i > 0:
            assert months[i] > months[i - 1]
            assert pcts[i] > pcts[i - 1]
            assert ss_lims[i] > ss_lims[i - 1]
            assert se_ss[i] < se_ss[i - 1]
            assert se_med[i] < se_med[i - 1]
    assert pcts[-1] == Fraction(9, 10)
    assert ss_lims == ss_p3
    assert parse_rate(sch_ai["regular_installment_pct"], True) == Fraction(1, 4)
    print("    [PASS] TY2026 params-phase4.toml: home_office_simplified, f8829, schh, f5695, sch_ai")

    # params-phase5.toml
    p5 = load_toml("crates/t4a-fed-2026/params-phase5.toml")
    fp5 = p5["f1116_phase5"]
    assert fp5["source"].strip()
    d_r = parse_rate(fp5["ptep_disallowance_rate"], True)
    c_r = parse_rate(fp5["ptep_creditable_rate"], True)
    assert Fraction(0) < d_r < Fraction(1) and Fraction(0) < c_r < Fraction(1) and d_r + c_r == Fraction(1)
    # Z3 partition proof: disallowance + creditable == 100%
    amt_x = z3.Int("ptep_x")
    sc = math.lcm(d_r.denominator, c_r.denominator)
    prove(
        "TY2026 f1116_phase5: ptep_disallowance + ptep_creditable == 1 exact partition",
        amt_x * int(d_r * sc) + amt_x * int(c_r * sc) == amt_x * sc,
        [amt_x >= 0, amt_x <= MAX_INCOME],
    )
    amt_ftc = p5["amt_ftc"]
    assert amt_ftc["source"].strip()
    assert parse_dollars(amt_ftc["qdcg_exception_foreign_gain_limit"]) > 0
    assert 2 * parse_dollars(amt_ftc["qdcg_exception_mfs"]) == parse_dollars(amt_ftc["qdcg_exception_other"])
    _verify_f4797("TY2026 f4797", p5["f4797"])
    print("    [PASS] TY2026 params-phase5.toml: f1116_phase5, amt_ftc, f4797")


def _verify_fbar_file(label: str, data: dict, expected_year: int) -> None:
    fb = data["fbar"]
    due = fb["due"]
    f8 = data["f8938"]
    assert fb["source"].strip() and due["source"].strip() and f8["source"].strip()
    assert parse_dollars(fb["threshold"]) > 0 and fb["many_accounts"] > 0
    assert fb["calendar_year"] == expected_year
    _assert_dates_ascending(f"{label} due dates", [due["due_date"], due["extended_due_date"]])
    for loc in ("us", "abroad"):
        ul = parse_dollars(f8[f"{loc}_unmarried_last_day"])
        ua = parse_dollars(f8[f"{loc}_unmarried_any_time"])
        ml = parse_dollars(f8[f"{loc}_mfj_last_day"])
        ma = parse_dollars(f8[f"{loc}_mfj_any_time"])
        sl = parse_dollars(f8[f"{loc}_mfs_last_day"])
        sa = parse_dollars(f8[f"{loc}_mfs_any_time"])
        assert 0 < ul < ua and 0 < ml < ma
        assert ul == sl and ua == sa and ml == 2 * ul and ma == 2 * ua
    assert parse_dollars(f8["abroad_unmarried_last_day"]) > parse_dollars(f8["us_unmarried_last_day"])
    assert parse_dollars(f8["abroad_mfj_last_day"]) > parse_dollars(f8["us_mfj_last_day"])
    print(f"    [PASS] {label}: FBAR & Form 8938 thresholds/dates symmetric")


def _verify_f2210_rate_periods(label: str, rps: list[dict], denom_days: int) -> None:
    assert len(rps) == 4
    prev_end: date | None = None
    col_sums = [0, 0, 0, 0]
    for rp in rps:
        s = date.fromisoformat(rp["start"])
        e = date.fromisoformat(rp["end"])
        assert e > s
        if prev_end is not None:
            assert s == prev_end, f"{label}: rate_period gap {prev_end} -> {s}"
        prev_end = e
        rate_pct = parse_frac(rp["rate_pct"])
        assert Fraction(0) < rate_pct <= Fraction(100)
        fd = rp["full_days"]
        assert len(fd) == 4
        assert all(fd[i] >= 0 for i in range(4))
        assert all(fd[i] >= fd[i + 1] for i in range(3))
        assert fd[0] == (e - s).days
        for i in range(4):
            col_sums[i] += fd[i]
    assert col_sums[0] == denom_days, f"{label}: col 0 days sum {col_sums[0]} != {denom_days}"
    assert all(col_sums[i] > col_sums[i + 1] for i in range(3))


def _verify_f8829(label: str, sec: dict) -> None:
    assert sec["source"].strip()
    assert sec["hours_per_day"] * sec["days_in_year"] == sec["hours_in_year"]
    prior = parse_rate(sec["prior_year_39yr_rate"], True)
    rates = [parse_rate(x, True) for x in sec["macrs_39yr_y1_rates"]]
    assert len(rates) == 12
    assert Fraction(0) < prior < Fraction(1)
    assert all(Fraction(0) < r < prior for r in rates)
    assert all(rates[i] > rates[i + 1] for i in range(11))
    assert parse_dollars(sec["iteration_tolerance"]) > 0 and sec["max_iterations"] > 0

    scale = math.lcm(*(r.denominator for r in rates))
    scaled = [int(r * scale) for r in rates]

    def macrs_expr(m: z3.ArithRef) -> z3.ArithRef:
        expr: z3.ArithRef = z3.IntVal(scaled[-1])
        for idx in range(10, -1, -1):
            expr = z3.If(m == idx + 1, z3.IntVal(scaled[idx]), expr)
        return expr

    m1, m2 = z3.Ints("macrs_m1 macrs_m2")
    r1, r2 = macrs_expr(m1), macrs_expr(m2)
    prove(
        f"{label}: 12-month MACRS 39-yr Year 1 rates strictly decreasing in (0, 1)",
        z3.And(r1 > 0, r1 < scale, z3.Implies(m1 < m2, r1 > r2)),
        [m1 >= 1, m1 <= m2, m2 <= 12],
    )


def _verify_schh(label: str, sec: dict) -> None:
    assert sec["source"].strip()
    fg = parse_rate(sec["futa_gross_rate"], True)
    fc = parse_rate(sec["futa_max_credit_rate"], True)
    fn = parse_rate(sec["futa_net_rate"], True)
    assert Fraction(0) < fn < fc < fg <= Fraction(1)
    assert fg - fc == fn, f"{label}: FUTA gross {fg} - max_credit {fc} != net {fn}"
    for rk in ("ss_rate", "medicare_rate", "addl_medicare_rate"):
        rv = parse_rate(sec[rk], True)
        assert Fraction(0) < rv < Fraction(1)
    assert 0 < parse_dollars(sec["cash_wage_threshold"]) < parse_dollars(sec["ss_wage_base"])
    assert parse_dollars(sec["addl_medicare_threshold"]) > 0
    assert 0 < parse_dollars(sec["futa_quarterly_threshold"]) < parse_dollars(sec["futa_wage_base"])
    assert parse_dollars(sec["transit_parking_monthly_limit"]) > 0
    assert 0 < sec["household_minor_under_age"] < sec["household_child_under_age"]
    if "ca_credit_reduction_rate" in sec:
        assert Fraction(0) < parse_rate(sec["ca_credit_reduction_rate"], True) < fc


def _verify_f4797(label: str, sec: dict) -> None:
    assert sec["source"].strip()
    assert sec["lookback_years"] == 5 and sec["long_term_holding_years"] == 1
    pct = parse_rate(sec["sec1250_default_applicable_pct"], True)
    assert Fraction(0) < pct <= Fraction(1)


# ---------------------------------------------------------------------------
# 8. Remaining Federal 2025 Parameter TOMLs
# ---------------------------------------------------------------------------

def verify_fed_2025_remaining() -> None:
    print("\n== Federal TY2025 Remaining Parameter TOMLs ==")

    # capital-params.toml
    cap = load_toml("crates/t4a-fed-2025/capital-params.toml")
    assert cap["source"].strip()
    cr = parse_rate(cap["collectibles_rate"], False)
    assert Fraction(0) < cr <= Fraction(1)
    oc = cap["ordinary_ceiling"]
    assert parse_dollars(oc["single"]) == parse_dollars(oc["mfs"])
    assert 2 * parse_dollars(oc["single"]) == parse_dollars(oc["mfj"]) == parse_dollars(oc["qss"])
    assert 0 < parse_dollars(oc["hoh"]) <= parse_dollars(oc["mfj"])
    print("    [PASS] TY2025 capital-params.toml: collectibles rate & ordinary ceilings")

    # itemized-params.toml
    it = load_toml("crates/t4a-fed-2025/itemized-params.toml")
    mort = it["mortgage"]
    assert mort["source"].strip()
    assert 0 < parse_dollars(mort["newer_cap"]) < parse_dollars(mort["older_cap"])
    assert mort["mfs_divisor"] == 2 and mort["months_per_year"] == 12
    ch = it["charity"]
    assert ch["source"].strip()
    c_rates = [parse_rate(ch[k], False) for k in ("capital_gain_other_rate", "other_rate", "ordinary_rate", "cash_rate")]
    assert all(c_rates[i] < c_rates[i + 1] for i in range(3)) and Fraction(0) < c_rates[0] and c_rates[-1] <= Fraction(1)
    assert 0 < parse_dollars(ch["acknowledgment"]) < parse_dollars(ch["form8283"]) < parse_dollars(ch["appraisal"])
    assert ch["carryover_years"] == 5
    print("    [PASS] TY2025 itemized-params.toml: mortgage & charity")

    # params-retirement.toml
    ret = load_toml("crates/t4a-fed-2025/params-retirement.toml")
    assert ret["source"].strip()
    assert Fraction(0) < parse_rate(ret["excess_rate"], False) < parse_rate(ret["simple_early_rate"], False) <= Fraction(1)
    assert ret["ratio_places"] >= 3 and parse_frac(ret["qcd_limit"]) > 0
    print("    [PASS] TY2025 params-retirement.toml: rates, ratio_places, qcd_limit")

    # foreign-tax-params.toml
    ftc = load_toml("crates/t4a-fed-2025/foreign-tax-params.toml")
    assert ftc["source"].strip()
    assert parse_dollars(ftc["joint_limit"]) == 2 * parse_dollars(ftc["single_limit"]) > 0
    print("    [PASS] TY2025 foreign-tax-params.toml: joint == 2*single > 0")

    # fbar-params.toml
    _verify_fbar_file("TY2025 fbar-params.toml", load_toml("crates/t4a-fed-2025/fbar-params.toml"), 2025)

    # f2210-regular-params.toml
    f2210 = load_toml("crates/t4a-fed-2025/f2210-regular-params.toml")["regular"]
    assert f2210["source"].strip()
    assert parse_frac(f2210["installment_fraction"]) == Fraction(1, 4)
    _assert_dates_ascending("TY2025 f2210 due_dates", [*f2210["due_dates"], f2210["return_due_date"]])
    _assert_dates_ascending("TY2025 f2210 grace", [f2210["due_dates"][1], f2210["june_sunday_grace_date"], f2210["due_dates"][2]])
    _assert_dates_ascending("TY2025 f2210 early", [f2210["early_return_cutoff"], f2210["return_due_date"]])
    assert f2210["denominator_days"] == 365
    _verify_f2210_rate_periods("TY2025 f2210", f2210["rate_periods"], f2210["denominator_days"])
    print("    [PASS] TY2025 f2210-regular-params.toml: rate periods & day sums")

    # f8283-params.toml
    th = load_toml("crates/t4a-fed-2025/f8283-params.toml")["thresholds"]
    assert th["source"].strip()
    t_seq = [
        parse_dollars(th[k])
        for k in ("acknowledgment", "form8283", "appraisal", "art_appraisal_attach", "general_appraisal_attach")
    ]
    assert all(t_seq[i] < t_seq[i + 1] for i in range(len(t_seq) - 1)) and t_seq[0] > 0
    assert parse_dollars(th["historic_easement_fee_threshold"]) > 0
    assert th["earliest_appraisal_days_before"] > 0 and th["max_section_a_rows"] > 0 and th["max_section_b_rows"] > 0
    assert th["long_term_holding_months"] == 12 and th["vin_length"] == 17
    print("    [PASS] TY2025 f8283-params.toml: ascending thresholds & limits")

    # params-batch3.toml
    b3 = load_toml("crates/t4a-fed-2025/params-batch3.toml")
    _verify_f4797("TY2025 f4797", b3["f4797"])
    _verify_f8829("TY2025 f8829", b3["f8829"])
    f461 = b3["f461"]
    assert f461["source"].strip()
    assert 2 * parse_dollars(f461["single_line_trigger"]) == parse_dollars(f461["ebl_threshold_other"])
    assert 2 * parse_dollars(f461["ebl_threshold_other"]) == parse_dollars(f461["ebl_threshold_mfj"]) > 0
    _verify_schh("TY2025 schh", b3["schh"])
    print("    [PASS] TY2025 params-batch3.toml: f4797, f8829, f461, schh")

    # params-batch4.toml
    b4 = load_toml("crates/t4a-fed-2025/params-batch4.toml")
    f5695 = b4["f5695"]
    assert f5695["source"].strip()
    assert parse_rate(f5695["credit_rate"], False) == Fraction(3, 10)
    assert parse_frac(f5695["fuel_cell_per_half_kw"]) > 0
    assert 0 < parse_frac(f5695["sec25c_door_per_item_cap"]) < parse_frac(f5695["sec25c_doors_aggregate_cap"]) < parse_frac(f5695["sec25c_general_annual_cap"]) < parse_frac(f5695["sec25c_heat_pump_biomass_cap"])
    assert 0 < parse_frac(f5695["sec25c_home_energy_audit_cap"]) < parse_frac(f5695["sec25c_general_annual_cap"])
    assert 0 < parse_frac(f5695["sec25c_windows_cap"]) <= parse_frac(f5695["sec25c_energy_property_item_cap"]) < parse_frac(f5695["sec25c_general_annual_cap"])

    f8839 = b4["f8839"]
    assert f8839["source"].strip()
    assert 0 < parse_frac(f8839["refundable_cap_per_child"]) <= parse_frac(f8839["max_credit_per_child"]) == parse_frac(f8839["max_exclusion_per_child"])
    prove_linear_phaseout("TY2025 Form 8839", parse_dollars(f8839["magi_phaseout_start"]), parse_dollars(f8839["magi_phaseout_span"]))

    f8814 = b4["f8814"]
    assert f8814["source"].strip()
    u8814 = parse_frac(f8814["unearned_threshold"])
    assert parse_frac(f8814["base_amount"]) == 2 * u8814
    assert parse_frac(f8814["gross_income_ceiling"]) == 10 * u8814
    assert u8814 * parse_rate(f8814["child_rate"], False) == parse_frac(f8814["max_tax_per_child"])

    f8615 = b4["f8615"]
    assert f8615["source"].strip()
    assert parse_frac(f8615["unearned_threshold"]) == 2 * parse_frac(f8615["dep_min_std_deduction"])
    assert parse_frac(f8615["dep_min_std_deduction"]) == u8814

    f2555 = b4["f2555"]
    assert f2555["source"].strip()
    assert parse_frac(f2555["max_exclusion"]) > 0
    assert Fraction(0) < parse_rate(f2555["housing_base_rate"], False) < parse_rate(f2555["housing_limit_rate"], False) <= Fraction(1)
    assert f2555["days_in_year"] == 365
    print("    [PASS] TY2025 params-batch4.toml: f5695, f8839, f8814, f8615, f2555")


# ---------------------------------------------------------------------------
# 9. Remaining California Parameter TOMLs
# ---------------------------------------------------------------------------

def verify_california_remaining() -> None:
    print("\n== California Remaining Parameter TOMLs ==")
    ca25_ch = load_toml("crates/t4a-ca-2025/charity-params.toml")["charity"]
    assert ca25_ch["source"].strip()
    c_rates = [parse_rate(ca25_ch[k], False) for k in ("capital_gain_other_rate", "other_rate", "qcc_rate", "ordinary_rate", "cash_rate")]
    assert Fraction(0) < c_rates[0] < c_rates[1] <= c_rates[2] <= c_rates[3] <= c_rates[4] <= Fraction(1)
    assert ca25_ch["carryover_years"] == 5
    print("    [PASS] CA25 charity-params.toml: rate ordering & carryover_years")

    ca26_p2 = load_toml("crates/t4a-ca-2026/phase2-params.toml")
    assert ca26_p2["medical"]["source"].strip() and ca26_p2["misc"]["source"].strip()
    med_r = parse_rate(ca26_p2["medical"]["agi_floor_rate"], False)
    misc_r = parse_rate(ca26_p2["misc"]["agi_floor_rate"], False)
    assert Fraction(0) < misc_r < med_r <= Fraction(1)
    mort = ca26_p2["mortgage"]
    assert mort["source"].strip()
    assert 0 < parse_dollars(mort["he_limit"]) < parse_dollars(mort["acq_limit"])
    assert mort["mfs_divisor"] == 2
    assert ca26_p2["charity_phase2"]["source"].strip() and parse_dollars(ca26_p2["charity_phase2"]["form8283"]) > 0
    print("    [PASS] CA26 phase2-params.toml: medical/misc floors, mortgage, charity_phase2")


# ---------------------------------------------------------------------------
# 10. New York 2025 & 2026 Parameter TOMLs
# ---------------------------------------------------------------------------

def _verify_contiguous_table(label: str, rows: list[dict], rate_key: str, max_rate: Fraction, non_increasing: bool) -> None:
    prev_end: int | None = None
    prev_val: Fraction | None = None
    for i, r in enumerate(rows):
        over = parse_dollars(r["over"])
        if prev_end is not None:
            assert over == prev_end, f"{label}[{i}]: gap {prev_end} -> {over}"
        if "up_to" in r:
            up_to = parse_dollars(r["up_to"])
            assert up_to > over, f"{label}[{i}]: up_to {up_to} <= over {over}"
            prev_end = up_to
        else:
            assert i == len(rows) - 1, f"{label}[{i}]: open-ended row must be last"
            prev_end = None
        val = parse_frac(r[rate_key])
        assert Fraction(0) <= val <= max_rate, f"{label}[{i}]: {rate_key}={val} out of [0, {max_rate}]"
        if prev_val is not None:
            if non_increasing:
                assert val <= prev_val, f"{label}[{i}]: increased {prev_val} -> {val}"
        prev_val = val


def _verify_ny_credits(rel: str, is_2025: bool) -> None:
    data = load_toml(rel)
    print(f"\n== {rel} ==")
    # Empire State Child Credit
    escc = data["empire_state_child_credit"]
    assert escc["source"].strip()
    c_u4 = parse_dollars(escc["credit_per_child_under_4"])
    c_4_16 = parse_dollars(escc["credit_per_child_age_4_to_16"])
    assert 0 < c_4_16 <= c_u4
    pr = parse_rate(escc["phaseout_rate"], True)
    div = parse_dollars(escc["fagi_rounding_divisor"])
    assert Fraction(0) < pr < Fraction(1) and div > 0
    th = escc["thresholds"]
    t_mfs = parse_dollars(th["mfs"])
    t_s = parse_dollars(th["single"])
    t_hoh = parse_dollars(th["hoh"])
    t_qss = parse_dollars(th["qss"])
    t_mfj = parse_dollars(th["mfj"])
    assert 0 < t_mfs < t_s < t_mfj and t_s == t_hoh == t_qss and 2 * t_mfs == t_mfj
    pr_d = pr.denominator
    pr_n = int(pr * pr_d)
    f1, f2 = z3.Ints("escc_fagi1 escc_fagi2")
    for label, start in (("mfs", t_mfs), ("single", t_s), ("mfj", t_mfj)):
        def escc_expr(fagi: z3.ArithRef) -> z3.ArithRef:
            excess = z3_max(z3.IntVal(0), fagi - start)
            # Round excess up to nearest divisor (per IT-213 instructions)
            rounded = z3.If(excess > 0, z3_ceil_div(excess, div) * div, z3.IntVal(0))
            return z3_max(z3.IntVal(0), c_u4 * pr_d - rounded * pr_n)
        v1, v2 = escc_expr(f1), escc_expr(f2)
        prove(
            f"ESCC {label}: bounded [0, {c_u4}] and monotonically non-increasing",
            z3.And(v1 >= 0, v1 <= c_u4 * pr_d, v1 >= v2),
            [f1 >= 0, f1 <= f2, f2 <= MAX_INCOME],
        )

    # Earned Income Credit & NYC 9-row transition table
    eic = data["earned_income_credit"]
    assert eic["source"].strip()
    assert parse_dollars(eic["max_investment_income"]) > 0
    assert Fraction(0) < parse_rate(eic["nys_eic_rate"], True) < Fraction(1)
    slope = parse_frac(eic["nyc_eic_slope"])
    assert slope > Fraction(0)
    tbl = eic["nyc_rate_table"]
    assert len(tbl) == 9
    scale = math.lcm(
        slope.denominator,
        *(parse_frac(r["base_rate"]).denominator for r in tbl),
        *(parse_frac(r["rate"]).denominator for r in tbl),
    )
    slope_s = int(slope * scale)
    prev_under: int | None = None
    prev_base: Fraction | None = None
    for i, r in enumerate(tbl):
        over = parse_dollars(r["over"])
        if prev_under is not None:
            assert over == prev_under, f"{rel} nyc_rate_table[{i}]: gap {prev_under} -> {over}"
        is_tr = bool(r["is_transition"])
        assert is_tr == (i % 2 == 1), f"{rel} nyc_rate_table[{i}]: unexpected is_transition={is_tr}"
        base = parse_frac(r["base_rate"])
        assert Fraction(0) < base <= Fraction(1)
        if prev_base is not None:
            assert base <= prev_base, f"{rel} nyc_rate_table[{i}]: base_rate increased {prev_base} -> {base}"
        prev_base = base
        if "under" in r:
            under = parse_dollars(r["under"])
            assert under > over
            prev_under = under
            if is_tr:
                sub = parse_dollars(r["subtrahend"])
                assert sub == over - 1
                next_base = parse_frac(tbl[i + 1]["base_rate"])
                end_rate = base - slope * (under - 1 - sub)
                assert end_rate == next_base, (
                    f"{rel} nyc_rate_table[{i}]: transition end {end_rate} != next base {next_base}"
                )
        else:
            assert i == len(tbl) - 1
            prev_under = None

    def nyc_rate_expr(agi: z3.ArithRef) -> z3.ArithRef:
        expr: z3.ArithRef = z3.IntVal(int(parse_frac(tbl[-1]["base_rate"]) * scale))
        for r in reversed(tbl[:-1]):
            over = parse_dollars(r["over"])
            under = parse_dollars(r["under"])
            base_s = int(parse_frac(r["base_rate"]) * scale)
            if r["is_transition"]:
                sub = parse_dollars(r["subtrahend"])
                val = base_s - slope_s * (agi - sub)
            else:
                val = z3.IntVal(base_s)
            expr = z3.If(z3.And(agi >= over, agi < under), val, expr)
        return expr

    min_r_s = int(parse_frac(tbl[-1]["base_rate"]) * scale)
    max_r_s = int(parse_frac(tbl[0]["base_rate"]) * scale)
    a1, a2 = z3.Ints("nyc_eic_a1 nyc_eic_a2")
    nr1, nr2 = nyc_rate_expr(a1), nyc_rate_expr(a2)
    prove(
        "NYC EIC 9-row table: bounded in [min, max], transition-continuous, monotonically non-increasing",
        z3.And(nr1 >= min_r_s, nr1 <= max_r_s, nr1 >= nr2),
        [a1 >= 0, a1 <= a2, a2 <= 200_000],
    )

    if is_2025:
        cc = data["child_care_credit"]
        assert cc["source"].strip()
        exps = [parse_dollars(cc[k]) for k in ("max_expenses_1_person", "max_expenses_2_persons", "max_expenses_3_persons", "max_expenses_4_persons", "max_expenses_5_plus_persons")]
        assert all(exps[i] < exps[i + 1] for i in range(4)) and exps[0] > 0
        assert parse_dollars(cc["employer_plan_max_exclusion_single_mfj_hoh"]) == 2 * parse_dollars(cc["employer_plan_max_exclusion_mfs"])
        _verify_contiguous_table("NY25 child_care.line_10_table", cc["line_10_table"], "decimal", Fraction(1), True)
        # Statutory NY enhanced limitation table peaks at 1.162 (116.2%) before phasing down to 0.200
        _verify_contiguous_table("NY25 child_care.nys_limitation_table", cc["nys_limitation_table"], "decimal", Fraction(12, 10), False)
        _verify_contiguous_table("NY25 child_care.nyc_limitation_table", cc["nyc_limitation_table"], "decimal", Fraction(1), True)

        rp = data["real_property_tax_credit"]
        assert rp["source"].strip()
        ufs = [parse_frac(rp[k]) for k in ("utility_factor_none", "utility_factor_heat_only", "utility_factor_heat_gas_electric", "utility_factor_heat_gas_electric_furnishings", "utility_factor_all_including_board")]
        assert ufs[0] == Fraction(1) and all(ufs[i] > ufs[i + 1] for i in range(4)) and ufs[-1] > Fraction(0)
        _verify_contiguous_table("NY25 real_property_tax.table_1", rp["table_1"], "rate", Fraction(1), False)
        _verify_contiguous_table("NY25 real_property_tax.table_a", rp["table_a"], "credit", Fraction(10000), True)
        _verify_contiguous_table("NY25 real_property_tax.table_b", rp["table_b"], "credit", Fraction(10000), True)

        ct = data["college_tuition_credit"]
        assert ct["source"].strip()
        p3r = parse_rate(ct["part3_credit_rate"], True)
        assert parse_dollars(ct["part2_low_tuition_threshold"]) * p3r == parse_dollars(ct["part2_fixed_credit_limit"])
        assert parse_dollars(ct["max_tuition_per_student"]) * p3r == parse_dollars(ct["max_credit_per_student"])
        print("    [PASS] NY25 child_care_credit, real_property_tax_credit, college_tuition_credit tables")


def _verify_ny_itemized(rel: str) -> None:
    data = load_toml(rel)
    print(f"\n== {rel} ==")
    fl = data["floors"]
    assert fl["source"].strip()
    med_r = parse_rate(fl["medical_rate"], False)
    misc_r = parse_rate(fl["misc_rate"], False)
    assert Fraction(0) < misc_r < med_r <= Fraction(1)

    if "mortgage" in data:
        mort = data["mortgage"]
        assert mort["source"].strip()
        assert 0 < parse_dollars(mort["he_limit"]) < parse_dollars(mort["acq_limit"])
        assert mort["mfs_divisor"] == 2

    pease = data["pease"]
    assert pease["source"].strip()
    ex_r = parse_rate(pease["excess_rate"], False)
    cap_r = parse_rate(pease["cap_rate"], False)
    assert Fraction(0) < ex_r < cap_r <= Fraction(1)
    p_mfs = parse_dollars(pease["mfs"])
    p_s = parse_dollars(pease["single"])
    p_hoh = parse_dollars(pease["hoh"])
    p_mfj = parse_dollars(pease["mfj"])
    p_qss = parse_dollars(pease["qss"])
    assert parse_dollars(pease["fagi_check_threshold"]) == p_mfs
    assert 0 < p_mfs < p_s < p_hoh < p_mfj == p_qss
    sc = math.lcm(ex_r.denominator, cap_r.denominator)
    ex_s, cap_s = int(ex_r * sc), int(cap_r * sc)
    a1, a2, ded = z3.Ints("ny_p_a1 ny_p_a2 ny_p_ded")
    def pease_red(agi: z3.ArithRef, th: int) -> z3.ArithRef:
        return z3_min(ded * cap_s, z3_max(z3.IntVal(0), agi - th) * ex_s)
    r1, r2 = pease_red(a1, p_mfj), pease_red(a2, p_mfj)
    prove(
        f"{rel} pease: reduction bounded in [0, {pease['cap_rate']}%*ded] and non-decreasing",
        z3.And(r1 >= 0, r1 <= ded * cap_s, r1 <= r2),
        [ded >= 0, ded <= 10_000_000, a1 >= 0, a1 <= a2, a2 <= MAX_INCOME],
    )

    l46 = data["line_46_adjustment"]
    assert l46["source"].strip()
    sm = parse_dollars(l46["single_mfs"])
    hoh = parse_dollars(l46["hoh"])
    mj = parse_dollars(l46["mfj_qss"])
    win = parse_dollars(l46["phase_in_window"])
    w4_s = parse_dollars(l46["worksheet_4_start"])
    w4_e = parse_dollars(l46["worksheet_4_end"])
    flat_lim = parse_dollars(l46["flat_cap_limit"])
    w3_r = parse_rate(l46["max_worksheet_3_rate"], False)
    flat_r = parse_rate(l46["flat_cap_rate"], False)
    assert 0 < sm < hoh < mj < w4_s < w4_e < flat_lim
    assert w4_e - w4_s == win and win > 0
    assert Fraction(0) < w3_r < flat_r <= Fraction(1)
    prove_linear_phaseout(f"{rel} line_46 worksheet_4", w4_s, w4_e - w4_s)

    l47 = data["line_47_millionaire"]
    assert l47["source"].strip()
    t1 = parse_dollars(l47["tier1_threshold"])
    t2 = parse_dollars(l47["tier2_threshold"])
    tr1 = parse_rate(l47["tier1_rate"], False)
    tr2 = parse_rate(l47["tier2_rate"], False)
    assert t1 == flat_lim and 0 < t1 < t2
    assert Fraction(0) < tr2 < tr1 == flat_r <= Fraction(1)
    sc47 = math.lcm(tr1.denominator, tr2.denominator)
    tr1_s, tr2_s = int(tr1 * sc47), int(tr2 * sc47)
    def allow_rate(agi: z3.ArithRef) -> z3.ArithRef:
        return z3.If(agi <= t1, z3.IntVal(sc47), z3.If(agi <= t2, z3.IntVal(tr1_s), z3.IntVal(tr2_s)))
    m1, m2 = z3.Ints("ny_l47_a1 ny_l47_a2")
    ar1, ar2 = allow_rate(m1), allow_rate(m2)
    prove(
        f"{rel} line_47_millionaire: allowable rate in (0, 1] and monotonically non-increasing",
        z3.And(ar1 > 0, ar1 <= sc47, ar1 >= ar2),
        [m1 >= 0, m1 <= m2, m2 <= MAX_INCOME],
    )


def _verify_ny_modifications(rel: str) -> None:
    data = load_toml(rel)
    sa = data["schedule_a"]
    sb = data["schedule_b"]
    ex = data["it201_exclusions"]
    assert sa["source"].strip() and sb["source"].strip() and ex["source"].strip()
    for codes, prefix in (
        (sa["individual_codes"], "A-"),
        (sa["entity_codes"], "EA-"),
        (sb["individual_codes"], "S-"),
        (sb["entity_codes"], "ES-"),
    ):
        assert len(codes) > 0 and len(codes) == len(set(codes)), f"{rel}: duplicate codes for {prefix}"
        assert all(c.startswith(prefix) and c[len(prefix):].isdigit() for c in codes), f"{rel}: bad code format for {prefix}"
    all_codes = set(sa["individual_codes"]) | set(sa["entity_codes"]) | set(sb["individual_codes"]) | set(sb["entity_codes"])
    for entry in ex["entries"]:
        assert entry["code"] in all_codes, f"{rel}: excluded code {entry['code']} missing from schedules"
        assert entry["dedicated_line"].strip() and entry["description"].strip()
    print(f"    [PASS] {rel}: {len(all_codes)} unique codes, {len(ex['entries'])} IT-201 exclusions valid")


def verify_ny() -> None:
    print("\n== New York TY2025 & TY2026 Parameter TOMLs ==")
    _verify_ny_credits("crates/t4a-ny-2025/credits_params.toml", is_2025=True)
    _verify_ny_credits("crates/t4a-ny-2026/credits_params.toml", is_2025=False)
    _verify_ny_itemized("crates/t4a-ny-2025/itemized_params.toml")
    _verify_ny_itemized("crates/t4a-ny-2026/itemized_params.toml")
    _verify_ny_modifications("crates/t4a-ny-2025/modifications_params.toml")
    _verify_ny_modifications("crates/t4a-ny-2026/modifications_params.toml")

    ym_path = REPO_ROOT / "crates/t4a-ny-2025/yonkers_mctmt_params.toml"
    if ym_path.exists():
        ym = load_toml("crates/t4a-ny-2025/yonkers_mctmt_params.toml")
        yr = ym["yonkers_resident"]
        yn = ym["yonkers_nonresident"]
        mc = ym["mctmt"]
        assert yr["source"].strip() and yn["source"].strip() and mc["source"].strip()
        assert Fraction(0) < parse_rate(yr["rate"], False) <= Fraction(1)
        assert Fraction(0) < parse_rate(yn["rate"], False) <= Fraction(1)
        assert 0 < parse_dollars(yn["tier1_limit"]) < parse_dollars(yn["tier2_limit"]) < parse_dollars(yn["tier3_limit"])
        et = yn["exclusion_table"]
        assert [r["months"] for r in et] == list(range(1, 13))
        for i, r in enumerate(et):
            t1, t2, t3 = parse_dollars(r["tier1"]), parse_dollars(r["tier2"]), parse_dollars(r["tier3"])
            assert 0 < t3 < t2 < t1
            if i > 0:
                assert t1 > parse_dollars(et[i - 1]["tier1"])
                assert t2 > parse_dollars(et[i - 1]["tier2"])
                assert t3 > parse_dollars(et[i - 1]["tier3"])
        full_t1, full_t2, full_t3 = parse_dollars(et[-1]["tier1"]), parse_dollars(et[-1]["tier2"]), parse_dollars(et[-1]["tier3"])
        for r in et:
            m = r["months"]
            assert abs(parse_dollars(r["tier1"]) - Fraction(m * full_t1, 12)) <= 1
            assert abs(parse_dollars(r["tier2"]) - Fraction(m * full_t2, 12)) <= 1
            assert abs(parse_dollars(r["tier3"]) - Fraction(m * full_t3, 12)) <= 1
        assert parse_dollars(mc["net_earnings_threshold"]) > 0
        assert Fraction(0) < parse_rate(mc["zone2_rate"], False) < parse_rate(mc["zone1_rate"], False) <= Fraction(1)
        print("    [PASS] NY25 yonkers_mctmt_params.toml: Yonkers rates, 36-cell Y-203 table, MCTMT")

    it_path = REPO_ROOT / "crates/t4a-ny-2025/it2105_9-regular-params.toml"
    if it_path.exists():
        reg = load_toml("crates/t4a-ny-2025/it2105_9-regular-params.toml")["regular"]
        assert reg["source"].strip()
        assert parse_frac(reg["installment_fraction"]) == Fraction(1, 4)
        _assert_dates_ascending("NY25 it2105_9 due_dates", [*reg["due_dates"], reg["return_due_date"]])
        _assert_dates_ascending("NY25 it2105_9 grace", [reg["due_dates"][1], reg["june_sunday_grace_date"], reg["due_dates"][2]])
        _assert_dates_ascending("NY25 it2105_9 early", [reg["early_return_cutoff"], reg["return_due_date"]])
        assert reg["denominator_days"] == 365
        rps = reg["rate_periods"]
        assert len(rps) == 4
        r0 = parse_rate(rps[0]["rate_pct"], False)
        assert Fraction(0) < r0 <= Fraction(1)
        for rp in rps:
            assert parse_rate(rp["rate_pct"], False) == r0
        for fk, dk in (
            ("period1_factor", "period1_days"),
            ("period2_factor", "period2_days"),
            ("period3_2025_factor", "period3_2025_days"),
            ("period3_2026_factor", "period3_2026_days"),
            ("period4_factor", "period4_days"),
        ):
            days = reg[dk]
            expected = _trunc_decimal(_trunc_decimal(Fraction(days, 365), 4) * r0, 5)
            actual = parse_frac(reg[fk])
            assert actual == expected, f"NY25 it2105_9 {fk}: {actual} != {expected}"
        assert parse_frac(reg["period3_2025_factor"]) + parse_frac(reg["period3_2026_factor"]) == parse_frac(reg["period3_total_factor"])
        print("    [PASS] NY25 it2105_9-regular-params.toml: 2-step 4-dec/5-dec truncated factors verified")


def main() -> None:
    t0 = time.perf_counter()
    verify_f8962("crates/t4a-fed-2025/params-f8962.toml", 2025)
    verify_f8962("crates/t4a-fed-2026/params-f8962.toml", 2026)
    verify_salt("crates/t4a-fed-2025/params.toml", is_decimal=False, is_2026=False)
    verify_salt("crates/t4a-fed-2026/phase2-params.toml", is_decimal=True, is_2026=True)
    verify_eitc("crates/t4a-fed-2025/params.toml", is_2026=False)
    verify_eitc("crates/t4a-fed-2026/params.toml", is_2026=True)
    verify_ctc_and_sch1a("crates/t4a-fed-2025/params.toml", is_2026=False)
    verify_ctc_and_sch1a("crates/t4a-fed-2026/params.toml", is_2026=True)
    verify_fed_other_phaseouts()
    verify_california()
    verify_fed_2026_remaining()
    verify_fed_2025_remaining()
    verify_california_remaining()
    verify_ny()
    print(f"\nALL PHASE-OUT, FPL & CREDIT PROOFS PASSED in {time.perf_counter() - t0:.2f}s")


if __name__ == "__main__":
    main()

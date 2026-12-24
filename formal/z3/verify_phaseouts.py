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
    print(f"\nALL PHASE-OUT, FPL & CREDIT PROOFS PASSED in {time.perf_counter() - t0:.2f}s")


if __name__ == "__main__":
    main()

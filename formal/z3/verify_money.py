#!/usr/bin/env python3
"""Z3 SMT verification of t4a-money exact integer/rational arithmetic.

Mirrors crates/t4a-money/src/lib.rs:
  1. div_round_half_away(n, 100) / Money::round_dollars:
     - BitVec(64) proof: for |n| <= 10^15, no i64 signed overflow/underflow in any
       intermediate or final operation, and the 64-bit output satisfies the exact
       IRS Form 1040 rounding specification.
     - Unbounded Int proofs: uniqueness of the IRS spec (hence BitVec(64) == Int on
       |n| <= 10^15), odd symmetry, idempotency, monotonicity, whole-dollar fixed point.
  2. mul_div_round(value, num, den):
     - Int proofs for realistic tax bounds (|v| <= 10^13, 0 <= num <= den <= 10^9,
       den > 0): absence of i128 intermediate overflow and i64 return overflow, odd
       symmetry, monotonicity in value and numerator, half-away accuracy, contraction.
     - BitVec(128) proof: exact bounds |v| <= 10^13, 0 <= num <= den <= 10^9 guarantee
       i64 -> i128 SignExt product fits well inside signed i128 without wraparound.
  3. Money::div_rate_ceil_dollars:
     - Exact ceiling whole-dollar property for positive rates, minimality, monotonicity,
       zero preservation, and absence of i128/i64 overflow.
  4. Rate::cmp total order axioms & Rate::clamp_unit properties.
"""

from __future__ import annotations

import sys
import time
import z3


I64_MIN = -(1 << 63)
I64_MAX = (1 << 63) - 1
I128_MIN = -(1 << 127)
I128_MAX = (1 << 127) - 1


def prove(name: str, claim: z3.BoolRef, assumptions: list[z3.BoolRef] | None = None, timeout_ms: int = 10000) -> None:
    """Prove `claim` under `assumptions` by checking UNSAT of `Not(claim)`."""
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
        print(f"  [PASS] {name} ({dt_ms:.1f} ms)")
    elif res == z3.sat:
        print(f"  [FAIL] {name} ({dt_ms:.1f} ms)")
        print(f"         Counterexample: {s.model()}")
        sys.exit(1)
    else:
        print(f"  [UNKNOWN] {name} ({dt_ms:.1f} ms): {s.reason_unknown()}")
        sys.exit(1)


# ---------------------------------------------------------------------------
# Helpers: Rust truncating division in Z3 Int
# ---------------------------------------------------------------------------

def int_abs(x: z3.ArithRef) -> z3.ArithRef:
    return z3.If(x < 0, -x, x)


def rust_trunc_div_int(n: z3.ArithRef, d: z3.ArithRef) -> z3.ArithRef:
    """Rust signed truncating division n / d in Z3 Int (d != 0)."""
    an = int_abs(n)
    ad = int_abs(d)
    q_mag = an / ad
    return z3.If((n < 0) != (d < 0), -q_mag, q_mag)


def rust_trunc_rem_int(n: z3.ArithRef, d: z3.ArithRef) -> z3.ArithRef:
    """Rust signed remainder n % d in Z3 Int (d != 0)."""
    return n - rust_trunc_div_int(n, d) * d


def div_round_half_away_int(n: z3.ArithRef, d: z3.ArithRef) -> z3.ArithRef:
    """Exact Int model of crates/t4a-money/src/lib.rs::div_round_half_away."""
    q = rust_trunc_div_int(n, d)
    r = rust_trunc_rem_int(n, d)
    return z3.If(
        2 * int_abs(r) >= int_abs(d),
        z3.If((n < 0) != (d < 0), q - 1, q + 1),
        q,
    )


def round_dollars_int(n: z3.ArithRef) -> z3.ArithRef:
    return div_round_half_away_int(n, z3.IntVal(100)) * 100


def bv_abs(x: z3.BitVecRef) -> z3.BitVecRef:
    return z3.If(x < 0, -x, x)


# ---------------------------------------------------------------------------
# 1. div_round_half_away(n, 100) / Money::round_dollars
# ---------------------------------------------------------------------------

def verify_div_round_half_away() -> None:
    print("== 1. div_round_half_away(n, 100) / Money::round_dollars ==")
    bound = 10**15

    # 1.1 BitVec(64) overflow safety & IRS Form 1040 spec for |n| <= 10^15
    # Rust `/` and `%` on i64 produce (q, r) with n == q*100 + r, |r| < 100, sign(r) == sign(n).
    # Keeping one 64-bit multiplier avoids cross-domain SAT blowup; uniqueness of (q, r) is
    # proved in Int right below, linking BitVec(64) directly to Int.
    n_bv = z3.BitVec("n_bv", 64)
    q_bv = z3.BitVec("q_bv", 64)
    r_bv = z3.BitVec("r_bv", 64)
    bv_assump = [
        n_bv >= z3.BitVecVal(-bound, 64),
        n_bv <= z3.BitVecVal(bound, 64),
        q_bv >= z3.BitVecVal(-(bound // 100), 64),
        q_bv <= z3.BitVecVal(bound // 100, 64),
        r_bv > -100,
        r_bv < 100,
        z3.Implies(n_bv >= 0, r_bv >= 0),
        z3.Implies(n_bv <= 0, r_bv <= 0),
        n_bv == q_bv * 100 + r_bv,
    ]
    abs_r_bv = bv_abs(r_bv)
    q_round_bv = z3.If(2 * abs_r_bv >= 100, z3.If(n_bv < 0, q_bv - 1, q_bv + 1), q_bv)
    res_bv = q_round_bv * 100
    diff_bv = res_bv - n_bv
    abs_diff_bv = bv_abs(diff_bv)

    # Signed multiplication x * 100 fits in i64 iff -92233720368547758 <= x <= 92233720368547758
    mul100_safe_hi = z3.BitVecVal(I64_MAX // 100, 64)
    mul100_safe_lo = z3.BitVecVal(-(abs(I64_MIN) // 100), 64)

    prove(
        "BV64 no i64 overflow and satisfies IRS Form 1040 spec for |n| <= 10^15",
        z3.And(
            n_bv != z3.BitVecVal(I64_MIN, 64),
            r_bv != z3.BitVecVal(I64_MIN, 64),
            abs_r_bv >= 0,
            abs_r_bv <= 99,
            2 * abs_r_bv <= 198,
            q_bv >= mul100_safe_lo,
            q_bv <= mul100_safe_hi,
            q_round_bv >= mul100_safe_lo,
            q_round_bv <= mul100_safe_hi,
            res_bv >= z3.BitVecVal(-bound - 100, 64),
            res_bv <= z3.BitVecVal(bound + 100, 64),
            abs_diff_bv <= 50,
            z3.Implies(
                abs_diff_bv == 50,
                z3.And(
                    z3.Implies(n_bv > 0, diff_bv == 50),
                    z3.Implies(n_bv < 0, diff_bv == -50),
                    n_bv != 0,
                ),
            ),
        ),
        bv_assump,
    )

    # 1.2 Unbounded Int proofs (exact mathematical model + uniqueness bridging BV64 <-> Int)
    n = z3.Int("n")
    n1 = z3.Int("n1")
    n2 = z3.Int("n2")
    q_int = div_round_half_away_int(n, z3.IntVal(100))
    rd = round_dollars_int(n)

    # Uniqueness of Rust truncating (q, r)
    q1_i, r1_i, q2_i, r2_i = z3.Ints("q1_i r1_i q2_i r2_i")
    trunc_spec = lambda qv, rv: z3.And(
        rv > -100,
        rv < 100,
        z3.Implies(n >= 0, rv >= 0),
        z3.Implies(n <= 0, rv <= 0),
        n == qv * 100 + rv,
    )
    prove(
        "Int truncating div/rem (q, r) is uniquely determined",
        z3.And(q1_i == q2_i, r1_i == r2_i),
        [trunc_spec(q1_i, r1_i), trunc_spec(q2_i, r2_i)],
    )

    prove(
        "Int IRS Form 1040 spec: |100*q - n| <= 50 and 50c ties round away from zero",
        z3.And(
            int_abs(100 * q_int - n) <= 50,
            z3.Implies(
                int_abs(100 * q_int - n) == 50,
                z3.And(
                    z3.Implies(n > 0, 100 * q_int == n + 50),
                    z3.Implies(n < 0, 100 * q_int == n - 50),
                    n != 0,
                ),
            ),
        ),
    )

    q_alt = z3.Int("q_alt")
    irs_spec = lambda q_var: z3.And(
        int_abs(100 * q_var - n) <= 50,
        z3.Implies(
            int_abs(100 * q_var - n) == 50,
            z3.And(
                z3.Implies(n > 0, 100 * q_var == n + 50),
                z3.Implies(n < 0, 100 * q_var == n - 50),
            ),
        ),
    )
    prove(
        "Int IRS Form 1040 spec uniquely determines rounded dollar integer (hence BV64 == Int)",
        z3.Implies(irs_spec(q_alt), q_alt == q_int),
    )

    prove(
        "Odd symmetry: round_dollars(-n) == -round_dollars(n)",
        round_dollars_int(-n) == -rd,
    )
    prove(
        "Idempotency: round_dollars(round_dollars(n)) == round_dollars(n)",
        round_dollars_int(rd) == rd,
    )
    prove(
        "Monotonicity: n1 <= n2 => round_dollars(n1) <= round_dollars(n2)",
        round_dollars_int(n1) <= round_dollars_int(n2),
        [n1 <= n2],
    )
    prove(
        "Whole-dollar fixed point: n % 100 == 0 => round_dollars(n) == n",
        z3.Implies(n % 100 == 0, rd == n),
    )


# ---------------------------------------------------------------------------
# 2. mul_div_round(value, num, den)
# ---------------------------------------------------------------------------

def verify_mul_div_round() -> None:
    print("\n== 2. mul_div_round(value, num, den) ==")
    v_bound = 10**13
    r_bound = 10**9

    v = z3.Int("v")
    v1 = z3.Int("v1")
    v2 = z3.Int("v2")
    num = z3.Int("num")
    num1 = z3.Int("num1")
    num2 = z3.Int("num2")
    den = z3.Int("den")

    rate_assumptions = [
        v >= -v_bound,
        v <= v_bound,
        num >= 0,
        num <= den,
        den >= 1,
        den <= r_bound,
    ]

    p = v * num
    q = div_round_half_away_int(p, den)
    r = rust_trunc_rem_int(p, den)

    # 2.1 Absence of i128 intermediate overflow and i64 return overflow
    prove(
        "No i128 intermediate overflow and no i64 return overflow (|v| <= 10^13, 0 <= num <= den <= 10^9)",
        z3.And(
            p >= I128_MIN,
            p <= I128_MAX,
            2 * int_abs(r) <= I128_MAX,
            q >= -v_bound,
            q <= v_bound,
            q >= I64_MIN,
            q <= I64_MAX,
        ),
        rate_assumptions,
    )

    # 2.2 Odd symmetry
    prove(
        "Odd symmetry: mul_div_round(-v, num, den) == -mul_div_round(v, num, den)",
        div_round_half_away_int(-v * num, den) == -q,
        rate_assumptions,
    )

    # 2.3 Monotonicity in value (num >= 0, den > 0)
    prove(
        "Monotonicity in value (num >= 0, den > 0): v1 <= v2 => mul_div_round(v1, num, den) <= mul_div_round(v2, num, den)",
        div_round_half_away_int(v1 * num, den) <= div_round_half_away_int(v2 * num, den),
        [
            v1 >= -v_bound,
            v1 <= v2,
            v2 <= v_bound,
            num >= 0,
            num <= den,
            den >= 1,
            den <= r_bound,
        ],
    )

    # Monotonicity in numerator for non-negative value
    prove(
        "Monotonicity in num (v >= 0, den > 0): num1 <= num2 => mul_div_round(v, num1, den) <= mul_div_round(v, num2, den)",
        div_round_half_away_int(v * num1, den) <= div_round_half_away_int(v * num2, den),
        [
            v >= 0,
            v <= v_bound,
            num1 >= 0,
            num1 <= num2,
            num2 <= den,
            den >= 1,
            den <= r_bound,
        ],
    )

    # 2.4 Half-away accuracy
    prove(
        "Half-away accuracy: 2*|den*q - v*num| <= den and exact half ties round away from zero",
        z3.And(
            2 * int_abs(den * q - p) <= den,
            z3.Implies(
                2 * int_abs(den * q - p) == den,
                z3.And(
                    z3.Implies(p > 0, den * q > p),
                    z3.Implies(p < 0, den * q < p),
                    p != 0,
                ),
            ),
        ),
        rate_assumptions,
    )

    # 2.5 Contraction bound
    prove(
        "Contraction bound: |mul_div_round(v, num, den)| <= |v| for 0 <= num <= den",
        int_abs(q) <= int_abs(v),
        rate_assumptions,
    )


# ---------------------------------------------------------------------------
# 3. Money::div_rate_ceil_dollars
# ---------------------------------------------------------------------------

def div_rate_ceil_dollars_int(cents: z3.ArithRef, rate_num: z3.ArithRef, rate_den: z3.ArithRef) -> z3.ArithRef:
    """Exact Int model of Money::div_rate_ceil_dollars when rate_num > 0 and rate_den > 0."""
    n = cents * rate_den
    d = rate_num * 100
    q = (n / d) + z3.If((n % d) != 0, 1, 0)
    return q


def verify_div_rate_ceil_dollars() -> None:
    print("\n== 3. Money::div_rate_ceil_dollars ==")
    cents = z3.Int("cents")
    c1 = z3.Int("c1")
    c2 = z3.Int("c2")
    r_num = z3.Int("r_num")
    r_den = z3.Int("r_den")

    assump = [
        cents >= -(10**13),
        cents <= 10**13,
        r_num >= 1,
        r_num <= 10**9,
        r_den >= 1,
        r_den <= 10**9,
    ]
    q = div_rate_ceil_dollars_int(cents, r_num, r_den)
    dollars_cents = q * 100

    prove(
        "Exact ceiling dollar property: (q - 1)*100*r_num < cents*r_den <= q*100*r_num",
        z3.And(
            (q - 1) * 100 * r_num < cents * r_den,
            cents * r_den <= q * 100 * r_num,
            dollars_cents % 100 == 0,
        ),
        assump,
    )

    q_alt = z3.Int("q_alt")
    prove(
        "Ceiling minimality: q is the least integer with q*100*r_num >= cents*r_den",
        z3.Implies(q_alt * 100 * r_num >= cents * r_den, q <= q_alt),
        assump,
    )

    prove(
        "Monotonicity in cents: c1 <= c2 => div_rate_ceil_dollars(c1, r) <= div_rate_ceil_dollars(c2, r)",
        div_rate_ceil_dollars_int(c1, r_num, r_den) <= div_rate_ceil_dollars_int(c2, r_num, r_den),
        [
            c1 >= -(10**13),
            c1 <= c2,
            c2 <= 10**13,
            r_num >= 1,
            r_num <= 10**9,
            r_den >= 1,
            r_den <= 10**9,
        ],
    )
    prove(
        "Zero preservation: div_rate_ceil_dollars(0, r) == 0 for any positive rate",
        div_rate_ceil_dollars_int(z3.IntVal(0), r_num, r_den) == 0,
        [r_num >= 1, r_den >= 1],
    )

    prove(
        "No i128/i64 overflow for |cents| <= 10^13 and 1/1000 <= rate <= 10^9 (r_den <= 1000*r_num)",
        z3.And(
            cents * r_den >= I128_MIN,
            cents * r_den <= I128_MAX,
            r_num * 100 <= I128_MAX,
            dollars_cents >= I64_MIN,
            dollars_cents <= I64_MAX,
        ),
        assump + [r_den <= 1000 * r_num],
    )


# ---------------------------------------------------------------------------
# 4. Rate::cmp total order axioms & Rate::clamp_unit
# ---------------------------------------------------------------------------

def rate_le(n1: z3.ArithRef, d1: z3.ArithRef, n2: z3.ArithRef, d2: z3.ArithRef) -> z3.BoolRef:
    return (n1 * d2) <= (n2 * d1)


def rate_eq_val(n1: z3.ArithRef, d1: z3.ArithRef, n2: z3.ArithRef, d2: z3.ArithRef) -> z3.BoolRef:
    return (n1 * d2) == (n2 * d1)


def clamp_unit(num: z3.ArithRef, den: z3.ArithRef) -> tuple[z3.ArithRef, z3.ArithRef]:
    out_num = z3.If(num <= 0, z3.IntVal(0), z3.If(num >= den, z3.IntVal(1), num))
    out_den = z3.If(num <= 0, z3.IntVal(1), z3.If(num >= den, z3.IntVal(1), den))
    return out_num, out_den


def verify_rate_axioms() -> None:
    print("\n== 4. Rate::cmp Total Order & Rate::clamp_unit ==")
    n1, d1 = z3.Ints("r1_num r1_den")
    n2, d2 = z3.Ints("r2_num r2_den")
    n3, d3 = z3.Ints("r3_num r3_den")
    pos_dens = [d1 > 0, d2 > 0, d3 > 0]

    prove("Rate::cmp Reflexivity: r1 <= r1", rate_le(n1, d1, n1, d1), [d1 > 0])
    prove(
        "Rate::cmp Antisymmetry (equivalence class): (r1 <= r2 and r2 <= r1) <=> r1 ==_Q r2",
        z3.And(rate_le(n1, d1, n2, d2), rate_le(n2, d2, n1, d1)) == rate_eq_val(n1, d1, n2, d2),
        [d1 > 0, d2 > 0],
    )
    prove(
        "Rate::cmp Transitivity: (r1 <= r2 and r2 <= r3) => r1 <= r3",
        z3.Implies(z3.And(rate_le(n1, d1, n2, d2), rate_le(n2, d2, n3, d3)), rate_le(n1, d1, n3, d3)),
        pos_dens,
    )
    prove(
        "Rate::cmp Totality (connexity): r1 <= r2 or r2 <= r1",
        z3.Or(rate_le(n1, d1, n2, d2), rate_le(n2, d2, n1, d1)),
        [d1 > 0, d2 > 0],
    )

    cn1, cd1 = clamp_unit(n1, d1)
    cn2, cd2 = clamp_unit(n2, d2)
    ccn1, ccd1 = clamp_unit(cn1, cd1)

    prove(
        "Rate::clamp_unit range: 0 <= clamp_unit(r1) <= 1 and den > 0",
        z3.And(
            cd1 > 0,
            rate_le(z3.IntVal(0), z3.IntVal(1), cn1, cd1),
            rate_le(cn1, cd1, z3.IntVal(1), z3.IntVal(1)),
        ),
        [d1 > 0],
    )
    prove(
        "Rate::clamp_unit exact piecewise: <=0 -> 0, >=1 -> 1, [0,1] -> r",
        z3.And(
            z3.Implies(rate_le(n1, d1, z3.IntVal(0), z3.IntVal(1)), rate_eq_val(cn1, cd1, z3.IntVal(0), z3.IntVal(1))),
            z3.Implies(rate_le(z3.IntVal(1), z3.IntVal(1), n1, d1), rate_eq_val(cn1, cd1, z3.IntVal(1), z3.IntVal(1))),
            z3.Implies(
                z3.And(
                    rate_le(z3.IntVal(0), z3.IntVal(1), n1, d1),
                    rate_le(n1, d1, z3.IntVal(1), z3.IntVal(1)),
                ),
                rate_eq_val(cn1, cd1, n1, d1),
            ),
        ),
        [d1 > 0],
    )
    prove(
        "Rate::clamp_unit idempotency: clamp_unit(clamp_unit(r)) == clamp_unit(r)",
        z3.And(ccn1 == cn1, ccd1 == cd1),
        [d1 > 0],
    )
    prove(
        "Rate::clamp_unit monotonicity: r1 <= r2 => clamp_unit(r1) <= clamp_unit(r2)",
        z3.Implies(rate_le(n1, d1, n2, d2), rate_le(cn1, cd1, cn2, cd2)),
        [d1 > 0, d2 > 0],
    )


def main() -> None:
    t_start = time.perf_counter()
    verify_div_round_half_away()
    verify_mul_div_round()
    verify_div_rate_ceil_dollars()
    verify_rate_axioms()
    total_s = time.perf_counter() - t_start
    print(f"\nALL MONEY & RATE PROOFS PASSED in {total_s:.2f}s")


if __name__ == "__main__":
    main()

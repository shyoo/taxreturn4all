#!/usr/bin/env python3
"""Z3 SMT verification of structural tax return invariants.

Proves four core invariants matching taxreturn4all's form graph rules:
  1. FIFO charitable carryover conservation & oldest-year-first ordering
     (Schedule A Line 13 / Pub 526 Worksheet 2 / CA Schedule CA charity ledger).
  2. Nonrefundable credit cap invariant (0 <= applied <= pre_credit_tax, final_tax >= 0,
     equivalence of sequential vs aggregate capping, order invariance).
  3. Withholding linearity (refund(w + dw) - refund(w) == dw on net refund/balance-due,
     refund/owed mutual exclusion, monotonicity).
  4. W-2 Box 15 disjoint state isolation (sum_for_state(A, docs) + sum_for_state(B, docs)
     <= sum_all(docs) for A != B, non-interference, partition completeness).
"""

from __future__ import annotations

import sys
import time
import z3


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


def z3_min(a: z3.ArithRef, b: z3.ArithRef) -> z3.ArithRef:
    return z3.If(a <= b, a, b)


def z3_max(a: z3.ArithRef, b: z3.ArithRef) -> z3.ArithRef:
    return z3.If(a >= b, a, b)


# ---------------------------------------------------------------------------
# 1. FIFO Charitable Carryover Conservation
# ---------------------------------------------------------------------------

def verify_fifo_charitable_carryover() -> None:
    print("== 1. FIFO Charitable Carryover Conservation ==")
    num_years = 5  # 2020..=2024 (5-year carryforward window)
    init = [z3.Int(f"init_{i}") for i in range(num_years)]
    cap = z3.Int("avail_cap")
    curr_excess = z3.Int("curr_excess")

    assump = [x >= 0 for x in init] + [cap >= 0, curr_excess >= 0]

    # Exact model of crates/t4a-fed-2025/src/rules/scha.rs (and t4a-ca-2025/src/charity.rs)
    used: list[z3.ArithRef] = []
    remaining: list[z3.ArithRef] = []
    for i in range(num_years):
        used_before = z3.Sum(used) if used else z3.IntVal(0)
        rem_cap = z3_max(z3.IntVal(0), cap - used_before)
        u_i = z3_min(init[i], rem_cap)
        r_i = init[i] - u_i
        used.append(u_i)
        remaining.append(r_i)

    total_init = z3.Sum(init)
    total_used = z3.Sum(used)
    total_rem = z3.Sum(remaining)

    prove(
        "Conservation: sum(used) + sum(remaining) == sum(initial)",
        total_used + total_rem == total_init,
        assump,
    )
    prove(
        "Non-negativity: all used[i] >= 0 and remaining[i] >= 0",
        z3.And(*(u >= 0 for u in used), *(r >= 0 for r in remaining)),
        assump,
    )
    prove(
        "Exact capacity saturation: sum(used) == min(sum(initial), avail_cap)",
        total_used == z3_min(total_init, cap),
        assump,
    )
    prove(
        "FIFO order preservation: remaining[i] > 0 => used[j] == 0 for all i < j",
        z3.And(*(
            z3.Implies(remaining[i] > 0, used[j] == 0)
            for i in range(num_years)
            for j in range(i + 1, num_years)
        )),
        assump,
    )

    # Year-end 5-year expiration (bucket 0 = 2020 expires) + rollforward to TY2026
    expired_oldest = remaining[0]
    next_carryforward = z3.Sum(remaining[1:]) + curr_excess
    prove(
        "5-year expiration & rollforward conservation: sum(used) + expired + next_carryforward == sum(initial) + curr_excess",
        total_used + expired_oldest + next_carryforward == total_init + curr_excess,
        assump,
    )


# ---------------------------------------------------------------------------
# 2. Nonrefundable Credit Cap Invariant
# ---------------------------------------------------------------------------

def apply_credits_sequential(pre_tax: z3.ArithRef, credits: list[z3.ArithRef]) -> tuple[list[z3.ArithRef], z3.ArithRef]:
    rem = pre_tax
    applied: list[z3.ArithRef] = []
    for c in credits:
        a = z3_min(c, rem)
        applied.append(a)
        rem = rem - a
    return applied, rem


def verify_nonrefundable_credit_cap() -> None:
    print("\n== 2. Nonrefundable Credit Cap Invariant ==")
    num_credits = 6
    pre_tax = z3.Int("pre_credit_tax")
    credits = [z3.Int(f"credit_{i}") for i in range(num_credits)]
    assump = [pre_tax >= 0] + [c >= 0 for c in credits]

    applied, final_tax = apply_credits_sequential(pre_tax, credits)
    total_applied = z3.Sum(applied)
    total_credits = z3.Sum(credits)

    prove(
        "Nonrefundable credit bounds: 0 <= total_applied <= pre_credit_tax and final_tax >= 0",
        z3.And(
            total_applied >= 0,
            total_applied <= pre_tax,
            total_applied <= total_credits,
            final_tax >= 0,
            total_applied + final_tax == pre_tax,
        ),
        assump,
    )
    prove(
        "Sequential capping equals aggregate min(pre_credit_tax, sum(credits))",
        z3.And(
            total_applied == z3_min(pre_tax, total_credits),
            final_tax == z3_max(z3.IntVal(0), pre_tax - total_credits),
        ),
        assump,
    )

    # Order invariance (swapping any two credits preserves total_applied and final_tax)
    swapped = [credits[1], credits[0]] + credits[2:]
    applied_swapped, final_swapped = apply_credits_sequential(pre_tax, swapped)
    prove(
        "Order invariance: swapping credits preserves total_applied and final_tax",
        z3.And(z3.Sum(applied_swapped) == total_applied, final_swapped == final_tax),
        assump,
    )


# ---------------------------------------------------------------------------
# 3. Withholding Linearity
# ---------------------------------------------------------------------------

def verify_withholding_linearity() -> None:
    print("\n== 3. Withholding Linearity ==")
    total_tax = z3.Int("total_tax")
    other_payments = z3.Int("other_payments")
    refundable_credits = z3.Int("refundable_credits")
    w = z3.Int("w")
    dw = z3.Int("dw")

    assump = [
        total_tax >= 0,
        other_payments >= 0,
        refundable_credits >= 0,
        w >= 0,
        w + dw >= 0,
    ]

    def net_refund(wh: z3.ArithRef) -> z3.ArithRef:
        return (wh + other_payments + refundable_credits) - total_tax

    def refund(wh: z3.ArithRef) -> z3.ArithRef:
        return z3_max(z3.IntVal(0), net_refund(wh))

    def owed(wh: z3.ArithRef) -> z3.ArithRef:
        return z3_max(z3.IntVal(0), -net_refund(wh))

    prove(
        "Exact net refund linearity: net_refund(w + dw) - net_refund(w) == dw",
        net_refund(w + dw) - net_refund(w) == dw,
        assump,
    )
    prove(
        "Refund/owed decomposition linearity: (refund(w+dw) - owed(w+dw)) - (refund(w) - owed(w)) == dw",
        (refund(w + dw) - owed(w + dw)) - (refund(w) - owed(w)) == dw,
        assump,
    )
    prove(
        "Refund/owed mutual exclusion and non-negativity",
        z3.And(
            refund(w) >= 0,
            owed(w) >= 0,
            z3.Or(refund(w) == 0, owed(w) == 0),
        ),
        assump,
    )
    prove(
        "Withholding monotonicity: dw >= 0 => refund(w+dw) >= refund(w) and owed(w+dw) <= owed(w)",
        z3.Implies(
            dw >= 0,
            z3.And(refund(w + dw) >= refund(w), owed(w + dw) <= owed(w)),
        ),
        assump,
    )


# ---------------------------------------------------------------------------
# 4. W-2 Box 15 Disjoint State Isolation
# ---------------------------------------------------------------------------

def verify_w2_state_isolation() -> None:
    print("\n== 4. W-2 Box 15 Disjoint State Isolation ==")
    num_docs = 8
    box15 = [z3.String(f"w2_{i}_box15") for i in range(num_docs)]
    box17 = [z3.Int(f"w2_{i}_box17") for i in range(num_docs)]
    state_a = z3.String("state_A")
    state_b = z3.String("state_B")
    state_c = z3.String("state_C")

    assump = [amt >= 0 for amt in box17]

    def sum_for_state(st: z3.SeqRef, amounts: list[z3.ArithRef] = box17) -> z3.ArithRef:
        return z3.Sum([z3.If(box15[i] == st, amounts[i], z3.IntVal(0)) for i in range(num_docs)])

    sum_all = z3.Sum(box17)

    prove(
        "Disjoint state isolation: A != B => sum_for_state(A, docs) + sum_for_state(B, docs) <= sum_all(docs)",
        sum_for_state(state_a) + sum_for_state(state_b) <= sum_all,
        assump + [state_a != state_b],
    )

    # Non-interference: editing withholding on doc 0 when box15[0] != A leaves sum_for_state(A) invariant
    new_amt_0 = z3.Int("new_amt_0")
    edited_box17 = [new_amt_0] + box17[1:]
    prove(
        "Non-interference: changing W-2 doc with box15 != A preserves sum_for_state(A)",
        z3.Implies(box15[0] != state_a, sum_for_state(state_a, edited_box17) == sum_for_state(state_a, box17)),
        assump + [new_amt_0 >= 0],
    )

    # Partition completeness across pairwise distinct states {A, B, C}
    all_in_abc = z3.And(*(z3.Or(st == state_a, st == state_b, st == state_c) for st in box15))
    prove(
        "Partition completeness: distinct states covering all W-2s partition sum_all(docs)",
        sum_for_state(state_a) + sum_for_state(state_b) + sum_for_state(state_c) == sum_all,
        assump + [state_a != state_b, state_a != state_c, state_b != state_c, all_in_abc],
    )


def main() -> None:
    t0 = time.perf_counter()
    verify_fifo_charitable_carryover()
    verify_nonrefundable_credit_cap()
    verify_withholding_linearity()
    verify_w2_state_isolation()
    print(f"\nALL INVARIANT PROOFS PASSED in {time.perf_counter() - t0:.2f}s")


if __name__ == "__main__":
    main()

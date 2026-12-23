//! Golden cross-check verifying that Rust money, rounding, bracket, and FIFO carryover
//! implementations match the Lean 4 verified executable model (`formal/lean/T4A/Vectors.lean`)
//! bit-for-bit.

use serde::Deserialize;
use t4a_money::{Money, Rate};
use t4a_states_common::{Bracket, apply_fifo_carryover, eval_brackets};

const LEAN_VECTORS_JSON: &str = include_str!("lean_vectors.json");

#[derive(Debug, Deserialize)]
struct LeanVectors {
    div_round_half_away: Vec<DivRoundCase>,
    round_dollars: Vec<RoundDollarsCase>,
    eval_brackets: Vec<BracketCase>,
    apply_fifo: Vec<FifoCase>,
}

#[derive(Debug, Deserialize)]
struct DivRoundCase {
    n: i64,
    d: i64,
    result: i64,
}

#[derive(Debug, Deserialize)]
struct RoundDollarsCase {
    cents: i64,
    result: i64,
}

#[derive(Debug, Deserialize)]
struct LeanBracket {
    over: i64,
    rate_num: i128,
    rate_den: i128,
}

#[derive(Debug, Deserialize)]
struct BracketCase {
    table: String,
    brackets: Vec<LeanBracket>,
    taxable: i64,
    tax: i64,
}

#[derive(Debug, Deserialize)]
struct FifoCase {
    buckets: Vec<i64>,
    cap: i64,
    used: Vec<i64>,
    remaining: Vec<i64>,
}

#[test]
fn lean_golden_vectors_match_rust_bit_for_bit() {
    let vectors: LeanVectors =
        serde_json::from_str(LEAN_VECTORS_JSON).expect("valid lean_vectors.json");

    assert!(!vectors.div_round_half_away.is_empty());
    for case in &vectors.div_round_half_away {
        // Exercise `div_round_half_away` through public `Money::mul_rate` + `Rate::new(1, d)`.
        // Since gcd(1, |d|) == 1, no denominator reduction occurs; only sign normalization.
        let actual = Money::from_cents(case.n)
            .mul_rate(Rate::new(1, i128::from(case.d)))
            .cents();
        assert_eq!(
            actual, case.result,
            "div_round_half_away({}, {}) mismatch",
            case.n, case.d
        );
    }

    assert!(!vectors.round_dollars.is_empty());
    for case in &vectors.round_dollars {
        let actual = Money::from_cents(case.cents).round_dollars().cents();
        assert_eq!(
            actual, case.result,
            "round_dollars({}) mismatch",
            case.cents
        );
    }

    assert!(!vectors.eval_brackets.is_empty());
    for case in &vectors.eval_brackets {
        let brackets: Vec<Bracket> = case
            .brackets
            .iter()
            .map(|b| Bracket {
                over: Money::from_cents(b.over),
                rate: Rate::new(b.rate_num, b.rate_den),
            })
            .collect();
        let actual = eval_brackets(Money::from_cents(case.taxable), &brackets).cents();
        assert_eq!(
            actual, case.tax,
            "eval_brackets(table={}, taxable={}) mismatch",
            case.table, case.taxable
        );
    }

    assert!(!vectors.apply_fifo.is_empty());
    for case in &vectors.apply_fifo {
        let buckets: Vec<Money> = case
            .buckets
            .iter()
            .copied()
            .map(Money::from_cents)
            .collect();
        let (used, remaining) = apply_fifo_carryover(&buckets, Money::from_cents(case.cap));
        let used_cents: Vec<i64> = used.into_iter().map(Money::cents).collect();
        let remaining_cents: Vec<i64> = remaining.into_iter().map(Money::cents).collect();
        assert_eq!(
            used_cents, case.used,
            "apply_fifo used mismatch for buckets={:?}, cap={}",
            case.buckets, case.cap
        );
        assert_eq!(
            remaining_cents, case.remaining,
            "apply_fifo remaining mismatch for buckets={:?}, cap={}",
            case.buckets, case.cap
        );
    }
}

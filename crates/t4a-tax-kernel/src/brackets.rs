//! Exact progressive bracket and flat-rate tax evaluation (Wave 2A).

use t4a_money_core::{ExactRate, mul_rate_cents, non_negative_cents};

use crate::min_i64;

/// A marginal tax bracket row: taxable income strictly over `over_cents` (up to the next row's
/// `over_cents`) is taxed at `rate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BracketRow {
    pub over_cents: i64,
    pub rate: ExactRate,
}

/// Evaluates a piecewise progressive rate schedule on `taxable_cents` assuming `brackets` is
/// sorted in ascending order of `over_cents`.
///
/// Each slice `(min(taxable_cents, next_over) - over_cents)` (clamped to `>= 0`) is multiplied
/// by `rate` via [`mul_rate_cents`] (rounded half away from zero to the cent). Stops once
/// `taxable_cents <= bracket.over_cents` and floors the total at `0`.
pub fn eval_brackets_sorted(taxable_cents: i64, brackets: &[BracketRow]) -> i64 {
    if taxable_cents <= 0 || brackets.is_empty() {
        return 0;
    }
    let len = brackets.len();
    let mut total: i64 = 0;
    let mut i: usize = 0;
    while i < len {
        let row = brackets[i];
        if taxable_cents <= row.over_cents {
            break;
        }
        let ceiling = if i + 1 < len {
            min_i64(taxable_cents, brackets[i + 1].over_cents)
        } else {
            taxable_cents
        };
        let slice = non_negative_cents(ceiling - row.over_cents);
        if slice > 0 {
            total += mul_rate_cents(slice, row.rate);
        }
        i += 1;
    }
    non_negative_cents(total)
}

/// Evaluates a flat-rate tax on `taxable_cents`, floored at `0`.
pub fn eval_flat_tax(taxable_cents: i64, rate: ExactRate) -> i64 {
    non_negative_cents(mul_rate_cents(non_negative_cents(taxable_cents), rate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_money_core::normalize_rate;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    fn pct(num: i128, den: i128) -> ExactRate {
        normalize_rate(num, den * 100)
    }

    #[test]
    fn flat_tax_floors_negative_and_rounds_cents() {
        assert_eq!(eval_flat_tax(d(-5_000), pct(5, 1)), 0);
        assert_eq!(eval_flat_tax(0, pct(5, 1)), 0);
        assert_eq!(eval_flat_tax(d(100_000), pct(495, 100)), d(4_950));
        // $100.50 * 5% = $5.025 -> $5.03 half away from zero
        assert_eq!(eval_flat_tax(10_050, pct(5, 1)), 503);
    }

    #[test]
    fn progressive_brackets_piecewise_and_edges() {
        let brackets = [
            BracketRow {
                over_cents: 0,
                rate: pct(2, 1),
            },
            BracketRow {
                over_cents: d(10_000),
                rate: pct(4, 1),
            },
            BracketRow {
                over_cents: d(50_000),
                rate: pct(6, 1),
            },
        ];

        assert_eq!(eval_brackets_sorted(d(-100), &brackets), 0);
        assert_eq!(eval_brackets_sorted(0, &brackets), 0);
        assert_eq!(eval_brackets_sorted(d(10_000), &brackets), d(200));
        // $10,000 * 2% + $15,000 * 4% = $200 + $600 = $800
        assert_eq!(eval_brackets_sorted(d(25_000), &brackets), d(800));
        // $10,000 * 2% + $40,000 * 4% + $50,000 * 6% = $200 + $1,600 + $3,000 = $4,800
        assert_eq!(eval_brackets_sorted(d(100_000), &brackets), d(4_800));
        // Fractional dollars: $10,000 * 2% + $0.50 * 4% = $200.02
        assert_eq!(eval_brackets_sorted(1_000_050, &brackets), 20_002);
        // Empty brackets -> 0
        assert_eq!(eval_brackets_sorted(d(50_000), &[]), 0);
    }
}

//! Exact progressive bracket and flat-rate tax evaluation without floating-point arithmetic.

use serde::{Deserialize, Deserializer};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::brackets::{
    BracketRow, eval_brackets_sorted, eval_flat_tax as eval_flat_kernel,
};

/// Deserializes a percent string (`"4.95"` = 4.95%) into an exact [`Rate`].
pub fn deserialize_percent_rate<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

/// A marginal tax bracket: taxable income strictly over `over` (up to the next bracket's `over`)
/// is taxed at `rate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bracket {
    pub over: Money,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub rate: Rate,
}

/// Evaluates a piecewise progressive rate schedule on `taxable` using exact [`Rate`] math and a
/// [`Money::ZERO`] floor.
///
/// Brackets are processed in ascending order of `over` (sorting a local copy if the input slice is
/// unsorted). Each slice `(min(taxable, next_over) - bracket.over).non_negative()` is multiplied
/// by `bracket.rate` via [`Money::mul_rate`].
pub fn eval_brackets(taxable: Money, brackets: &[Bracket]) -> Money {
    if taxable <= Money::ZERO || brackets.is_empty() {
        return Money::ZERO;
    }
    let mut rows: Vec<BracketRow> = brackets
        .iter()
        .map(|b| BracketRow {
            over_cents: b.over.cents(),
            rate: ExactRate {
                num: b.rate.numerator(),
                den: b.rate.denominator(),
            },
        })
        .collect();
    rows.sort_by_key(|r| r.over_cents);
    Money::from_cents(eval_brackets_sorted(taxable.cents(), &rows))
}

/// Evaluates a flat-rate tax on `taxable`, floored at [`Money::ZERO`].
pub fn eval_flat_tax(taxable: Money, rate: Rate) -> Money {
    Money::from_cents(eval_flat_kernel(
        taxable.cents(),
        ExactRate {
            num: rate.numerator(),
            den: rate.denominator(),
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    fn pct(s: &str) -> Rate {
        Rate::percent(s).unwrap()
    }

    #[test]
    fn flat_tax_floors_negative_and_computes_exact_cents() {
        assert_eq!(eval_flat_tax(d(-5_000), pct("5")), Money::ZERO);
        assert_eq!(eval_flat_tax(Money::ZERO, pct("5")), Money::ZERO);
        assert_eq!(eval_flat_tax(d(100_000), pct("4.95")), d(4_950));
        assert_eq!(
            eval_flat_tax(Money::from_cents(10_050), pct("5")),
            Money::from_cents(503) // $100.50 * 5% = $5.025 -> $5.03 half away from zero
        );
    }

    #[test]
    fn progressive_brackets_piecewise_and_boundary_behavior() {
        let brackets = [
            Bracket {
                over: Money::ZERO,
                rate: pct("2"),
            },
            Bracket {
                over: d(10_000),
                rate: pct("4"),
            },
            Bracket {
                over: d(50_000),
                rate: pct("6"),
            },
        ];

        assert_eq!(eval_brackets(d(-100), &brackets), Money::ZERO);
        assert_eq!(eval_brackets(Money::ZERO, &brackets), Money::ZERO);
        assert_eq!(eval_brackets(d(10_000), &brackets), d(200));
        // $10,000 * 2% + $15,000 * 4% = $200 + $600 = $800
        assert_eq!(eval_brackets(d(25_000), &brackets), d(800));
        // $10,000 * 2% + $40,000 * 4% + $50,000 * 6% = $200 + $1,600 + $3,000 = $4,800
        assert_eq!(eval_brackets(d(100_000), &brackets), d(4_800));
        // Fractional dollars: $10,000 * 2% + $0.50 * 4% = $200.02
        assert_eq!(
            eval_brackets(Money::from_cents(1_000_050), &brackets),
            Money::from_cents(20_002)
        );
        // Empty brackets -> zero
        assert_eq!(eval_brackets(d(50_000), &[]), Money::ZERO);
    }

    #[test]
    fn brackets_work_even_if_provided_unsorted() {
        let unsorted = [
            Bracket {
                over: d(10_000),
                rate: pct("5"),
            },
            Bracket {
                over: Money::ZERO,
                rate: pct("2"),
            },
        ];
        // $10,000 * 2% + $10,000 * 5% = $200 + $500 = $700
        assert_eq!(eval_brackets(d(20_000), &unsorted), d(700));
    }
}

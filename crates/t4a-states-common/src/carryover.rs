//! Strict FIFO carryover allocation across ordered vintage buckets.

use t4a_money::Money;
use t4a_tax_kernel::carryover::apply_fifo_carryover_slices;

/// Allocates up to `cap.non_negative()` strictly from the oldest bucket (`buckets[0]`) to the
/// newest (`buckets[n - 1]`).
///
/// Returns `(used, remaining)` where both vectors have the same length as `buckets`:
/// - `used[i]` is the amount consumed from bucket `i`
/// - `remaining[i]` is the unused portion of `buckets[i].non_negative()`
pub fn apply_fifo_carryover(buckets: &[Money], cap: Money) -> (Vec<Money>, Vec<Money>) {
    let raw: Vec<i64> = buckets.iter().map(|m| m.cents()).collect();
    let mut used_cents = vec![0i64; raw.len()];
    let mut rem_cents = vec![0i64; raw.len()];
    apply_fifo_carryover_slices(&raw, cap.cents(), &mut used_cents, &mut rem_cents);
    (
        used_cents.into_iter().map(Money::from_cents).collect(),
        rem_cents.into_iter().map(Money::from_cents).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn fifo_consumes_oldest_buckets_first_and_clamps_negative_inputs() {
        let buckets = [d(1_000), d(2_500), d(3_000)];
        let (used, rem) = apply_fifo_carryover(&buckets, d(2_200));
        assert_eq!(used, vec![d(1_000), d(1_200), Money::ZERO]);
        assert_eq!(rem, vec![Money::ZERO, d(1_300), d(3_000)]);

        // Cap exceeding total available uses everything
        let (used_all, rem_all) = apply_fifo_carryover(&buckets, d(10_000));
        assert_eq!(used_all, vec![d(1_000), d(2_500), d(3_000)]);
        assert_eq!(rem_all, vec![Money::ZERO, Money::ZERO, Money::ZERO]);

        // Zero or negative cap uses nothing
        let (used_none, rem_none) = apply_fifo_carryover(&buckets, d(-50));
        assert_eq!(used_none, vec![Money::ZERO, Money::ZERO, Money::ZERO]);
        assert_eq!(rem_none, buckets);

        // Negative bucket treated as zero
        let (u, r) = apply_fifo_carryover(&[d(-100), d(500)], d(200));
        assert_eq!(u, vec![Money::ZERO, d(200)]);
        assert_eq!(r, vec![Money::ZERO, d(300)]);
    }
}

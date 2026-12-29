//! Strict FIFO carryover allocation across ordered vintage buckets (Wave 2A).

use t4a_money_core::non_negative_cents;

use crate::min_i64;

/// Allocates up to `max(cap_cents, 0)` strictly from the oldest bucket (`buckets[0]`) to the
/// newest (`buckets[buckets.len() - 1]`), writing results into `used_out` and `rem_out`.
///
/// Panics if `used_out.len() < buckets.len()` or `rem_out.len() < buckets.len()`.
pub fn apply_fifo_carryover_slices(
    buckets: &[i64],
    cap_cents: i64,
    used_out: &mut [i64],
    rem_out: &mut [i64],
) {
    let len = buckets.len();
    assert!(used_out.len() >= len, "used_out slice too short");
    assert!(rem_out.len() >= len, "rem_out slice too short");

    let mut remaining_cap = non_negative_cents(cap_cents);
    let mut i: usize = 0;
    while i < len {
        let available = non_negative_cents(buckets[i]);
        let take = min_i64(available, remaining_cap);
        used_out[i] = take;
        rem_out[i] = available - take;
        remaining_cap -= take;
        i += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> i64 {
        dollars * 100
    }

    #[test]
    fn fifo_consumes_oldest_first_and_conserves_amounts() {
        let buckets = [d(1_000), d(2_500), d(3_000)];
        let mut used = [0i64; 3];
        let mut rem = [0i64; 3];

        apply_fifo_carryover_slices(&buckets, d(2_200), &mut used, &mut rem);
        assert_eq!(used, [d(1_000), d(1_200), 0]);
        assert_eq!(rem, [0, d(1_300), d(3_000)]);
        for i in 0..buckets.len() {
            assert_eq!(used[i] + rem[i], buckets[i]);
        }

        // Cap exceeding total available uses everything
        apply_fifo_carryover_slices(&buckets, d(10_000), &mut used, &mut rem);
        assert_eq!(used, buckets);
        assert_eq!(rem, [0, 0, 0]);

        // Negative cap uses nothing
        apply_fifo_carryover_slices(&buckets, d(-50), &mut used, &mut rem);
        assert_eq!(used, [0, 0, 0]);
        assert_eq!(rem, buckets);

        // Negative bucket treated as zero; oversized output slices accepted
        let neg_buckets = [d(-100), d(500)];
        let mut big_used = [999i64; 4];
        let mut big_rem = [999i64; 4];
        apply_fifo_carryover_slices(&neg_buckets, d(200), &mut big_used, &mut big_rem);
        assert_eq!(big_used[0], 0);
        assert_eq!(big_used[1], d(200));
        assert_eq!(big_rem[0], 0);
        assert_eq!(big_rem[1], d(300));
        assert_eq!(big_used[2], 999);
        assert_eq!(big_rem[2], 999);
    }

    #[test]
    #[should_panic(expected = "used_out slice too short")]
    fn panics_if_used_out_too_short() {
        let mut used = [0i64; 1];
        let mut rem = [0i64; 2];
        apply_fifo_carryover_slices(&[100, 200], 50, &mut used, &mut rem);
    }
}

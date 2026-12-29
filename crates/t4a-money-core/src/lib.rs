#![no_std]

//! Pure `#![no_std]` exact integer/rational arithmetic kernel for Tax Return 4 All.
//!
//! Designed as a zero-dependency **Charon / Aeneas → Lean 4** extraction target:
//! - Uses only primitive integer arithmetic, conditionals, `while` loops, and `Option`.
//! - Avoids opaque `core` helpers (`div_euclid`, `rem_euclid`, `unsigned_abs`, `pow`,
//!   `try_from`, `checked_mul`, tuple-destructuring swaps) so generated Lean 4 code
//!   stays direct and self-contained.
//! - Forbids `unsafe` and denies floating-point arithmetic via workspace lints.

/// Exact rational multiplier stored in lowest terms with a positive denominator.
///
/// Omits `Hash` because Aeneas's Lean stdlib does not provide a builtin `Hash<i128>` impl;
/// `t4a_money::Rate` keeps its own `Hash` derive outside the extraction kernel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactRate {
    pub num: i128,
    pub den: i128,
}

impl ExactRate {
    pub const ZERO: ExactRate = ExactRate { num: 0, den: 1 };
    pub const ONE: ExactRate = ExactRate { num: 1, den: 1 };
}

/// Absolute value of an `i64` (panics on `i64::MIN` overflow, matching Rust semantics).
pub const fn abs_i64(x: i64) -> i64 {
    if x < 0 { -x } else { x }
}

/// Absolute value of an `i128` (panics on `i128::MIN` overflow, matching Rust semantics).
pub const fn abs_i128(x: i128) -> i128 {
    if x < 0 { -x } else { x }
}

/// Total magnitude `|x|` as `u128`, handling `i128::MIN` without signed overflow.
pub const fn abs_to_u128(x: i128) -> u128 {
    if x == i128::MIN {
        (i128::MAX as u128) + 1
    } else if x < 0 {
        (-x) as u128
    } else {
        x as u128
    }
}

/// `max(cents, 0)` — the "if zero or less, enter -0-" floor used throughout tax forms.
pub const fn non_negative_cents(cents: i64) -> i64 {
    if cents < 0 { 0 } else { cents }
}

/// Integer division `n / d` rounded half away from zero (`i64`).
pub const fn div_round_half_away(n: i64, d: i64) -> i64 {
    let q = n / d;
    let r = n % d;
    let abs_r = abs_i64(r);
    let abs_d = abs_i64(d);
    if 2 * abs_r >= abs_d {
        if (n < 0) != (d < 0) { q - 1 } else { q + 1 }
    } else {
        q
    }
}

/// Integer division `n / d` rounded half away from zero (`i128`).
pub const fn div_round_half_away_i128(n: i128, d: i128) -> i128 {
    let q = n / d;
    let r = n % d;
    let abs_r = abs_i128(r);
    let abs_d = abs_i128(d);
    if 2 * abs_r >= abs_d {
        if (n < 0) != (d < 0) { q - 1 } else { q + 1 }
    } else {
        q
    }
}

/// Whole-dollar rounding per Form 1040 instructions: `< 50c` rounds toward zero, `>= 50c` rounds
/// away from zero.
pub const fn round_dollars_cents(cents: i64) -> i64 {
    div_round_half_away(cents, 100) * 100
}

/// Truncates cents to whole dollars toward zero.
pub const fn truncate_dollars_cents(cents: i64) -> i64 {
    (cents / 100) * 100
}

/// Computes `round_half_away((value as i128) * num / den)`, asserting the result fits in `i64`.
pub const fn mul_div_round(value: i64, num: i128, den: i128) -> i64 {
    let rounded = div_round_half_away_i128((value as i128) * num, den);
    assert!(
        rounded >= i64::MIN as i128 && rounded <= i64::MAX as i128,
        "money product out of range"
    );
    rounded as i64
}

/// `cents * rate`, rounded half away from zero to the cent.
pub const fn mul_rate_cents(cents: i64, rate: ExactRate) -> i64 {
    mul_div_round(cents, rate.num, rate.den)
}

/// `cents * rate`, rounded half away from zero to the whole dollar (returned in cents).
pub const fn mul_rate_dollars_cents(cents: i64, rate: ExactRate) -> i64 {
    mul_div_round(cents, rate.num, rate.den * 100) * 100
}

/// `cents / rate`, rounded up (toward `+∞`) to the next whole dollar (returned in cents).
///
/// Returns `None` when `rate.num <= 0`, `rate.den <= 0`, or the result would overflow `i64`.
pub const fn div_rate_ceil_dollars_cents(cents: i64, rate: ExactRate) -> Option<i64> {
    if rate.num <= 0 || rate.den <= 0 {
        return None;
    }
    let n = (cents as i128) * rate.den;
    let d = rate.num * 100;
    // Since d > 0: truncating q0 = n / d and remainder r0 = n % d satisfies n = q0 * d + r0
    // with r0 > 0 iff n > q0 * d (for negative n, r0 <= 0 so ceil(n/d) == q0).
    let q0 = n / d;
    let r0 = n % d;
    let q = if r0 > 0 { q0 + 1 } else { q0 };
    const MIN_Q: i128 = (i64::MIN as i128) / 100;
    const MAX_Q: i128 = (i64::MAX as i128) / 100;
    if q < MIN_Q || q > MAX_Q {
        None
    } else {
        Some((q * 100) as i64)
    }
}

/// Euclidean greatest common divisor over `u128`.
pub const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Normalizes `num / den` into lowest terms with a positive denominator.
/// Panics if `den == 0`.
pub const fn normalize_rate(num: i128, den: i128) -> ExactRate {
    assert!(den != 0, "Rate denominator must be non-zero");
    let sign: i128 = if den < 0 { -1 } else { 1 };
    let g_raw = gcd_u128(abs_to_u128(num), abs_to_u128(den)) as i128;
    let g = if g_raw == 0 { 1 } else { g_raw };
    ExactRate {
        num: (sign * num) / g,
        den: (sign * den) / g,
    }
}

/// Exact integer power `10^places` in `i128`.
pub const fn pow10_i128(places: u32) -> i128 {
    let mut acc: i128 = 1;
    let mut i: u32 = 0;
    while i < places {
        acc *= 10;
        i += 1;
    }
    acc
}

/// Rounds `rate` to `places` decimal places, half away from zero.
pub const fn round_rate_places(rate: ExactRate, places: u32) -> ExactRate {
    let scale = pow10_i128(places);
    normalize_rate(div_round_half_away_i128(rate.num * scale, rate.den), scale)
}

/// Clamps `rate` into `[0, 1]`. Assumes `rate.den > 0`.
pub const fn clamp_unit_rate(rate: ExactRate) -> ExactRate {
    if rate.num <= 0 {
        ExactRate::ZERO
    } else if rate.num >= rate.den {
        ExactRate::ONE
    } else {
        rate
    }
}

/// Multiplies two normalized exact rates.
pub const fn mul_rates(a: ExactRate, b: ExactRate) -> ExactRate {
    normalize_rate(a.num * b.num, a.den * b.den)
}

/// Total order comparison on rates with positive denominators: `-1`, `0`, or `1`.
pub const fn cmp_rates(a: ExactRate, b: ExactRate) -> i8 {
    let lhs = a.num * b.den;
    let rhs = b.num * a.den;
    if lhs < rhs {
        -1
    } else if lhs > rhs {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_half_away_ties_symmetry_and_idempotency() {
        assert_eq!(abs_i64(-5), 5);
        assert_eq!(abs_i64(5), 5);
        assert_eq!(abs_i64(0), 0);
        assert_eq!(abs_i128(-5), 5);
        assert_eq!(abs_i128(5), 5);
        assert_eq!(abs_i128(0), 0);

        assert_eq!(div_round_half_away(0, 100), 0);
        assert_eq!(div_round_half_away(49, 100), 0);
        assert_eq!(div_round_half_away(50, 100), 1);
        assert_eq!(div_round_half_away(-49, 100), 0);
        assert_eq!(div_round_half_away(-50, 100), -1);
        assert_eq!(div_round_half_away(250, -100), -3);
        assert_eq!(div_round_half_away(-250, -100), 3);

        assert_eq!(div_round_half_away_i128(0, 100), 0);
        assert_eq!(div_round_half_away_i128(49, 100), 0);
        assert_eq!(div_round_half_away_i128(50, 100), 1);
        assert_eq!(div_round_half_away_i128(-49, 100), 0);
        assert_eq!(div_round_half_away_i128(-50, 100), -1);
        assert_eq!(div_round_half_away_i128(250, -100), -3);
        assert_eq!(div_round_half_away_i128(-250, -100), 3);
        assert_eq!(div_round_half_away_i128(1, -2), -1);
        assert_eq!(div_round_half_away_i128(-1, -2), 1);

        assert_eq!(round_dollars_cents(49), 0);
        assert_eq!(round_dollars_cents(50), 100);
        assert_eq!(round_dollars_cents(-50), -100);
        assert_eq!(round_dollars_cents(250), 300);
        assert_eq!(round_dollars_cents(-250), -300);

        for c in [
            -123_450, -299, -250, -249, -51, -50, -49, 0, 49, 50, 51, 249, 250, 299, 123_450,
        ] {
            let r = round_dollars_cents(c);
            assert_eq!(round_dollars_cents(-c), -r);
            assert_eq!(round_dollars_cents(r), r);
            assert_eq!(r % 100, 0);
        }
        assert_eq!(truncate_dollars_cents(299), 200);
        assert_eq!(truncate_dollars_cents(-299), -200);
        assert_eq!(non_negative_cents(-1), 0);
        assert_eq!(non_negative_cents(42), 42);
    }

    #[test]
    fn div_rate_ceil_matches_euclid_across_signs_and_edges() {
        let rates = [
            ExactRate::ONE,
            normalize_rate(1, 2),
            normalize_rate(3, 7),
            normalize_rate(144_375, 100),
            normalize_rate(1, 1000),
        ];
        let amounts = [
            -1_526_525,
            -10_001,
            -10_000,
            -150,
            -101,
            -100,
            -99,
            -1,
            0,
            1,
            99,
            100,
            101,
            150,
            1_526_525,
            1_443_750_000,
            1_443_750_100,
        ];
        for r in rates {
            for cents in amounts {
                let n = (cents as i128) * r.den;
                let d = r.num * 100;
                let q = n.div_euclid(d) + i128::from(n.rem_euclid(d) != 0);
                let expected = i64::try_from(q.checked_mul(100).unwrap()).ok();
                assert_eq!(
                    div_rate_ceil_dollars_cents(cents, r),
                    expected,
                    "mismatch for cents={cents}, rate={}/{}",
                    r.num,
                    r.den
                );
            }
        }
        assert_eq!(div_rate_ceil_dollars_cents(100, ExactRate::ZERO), None);
        assert_eq!(
            div_rate_ceil_dollars_cents(100, ExactRate { num: -1, den: 2 }),
            None
        );
        assert_eq!(
            div_rate_ceil_dollars_cents(100, ExactRate { num: 1, den: -2 }),
            None
        );
        let min_q: i128 = (i64::MIN as i128) / 100;
        let max_q: i128 = (i64::MAX as i128) / 100;
        assert_eq!(
            div_rate_ceil_dollars_cents((min_q * 100) as i64, ExactRate::ONE),
            Some((min_q * 100) as i64)
        );
        assert_eq!(
            div_rate_ceil_dollars_cents(i64::MIN, ExactRate { num: 1, den: 2 }),
            None
        );
        assert_eq!(
            div_rate_ceil_dollars_cents((max_q * 100) as i64, ExactRate::ONE),
            Some((max_q * 100) as i64)
        );
        assert_eq!(
            div_rate_ceil_dollars_cents((max_q * 100 + 1) as i64, ExactRate::ONE),
            None
        );
        assert_eq!(
            div_rate_ceil_dollars_cents(
                i64::MAX,
                ExactRate {
                    num: 1,
                    den: 1_000_000
                }
            ),
            None
        );
    }

    #[test]
    fn abs_gcd_normalize_and_rate_ops() {
        assert_eq!(abs_to_u128(0), 0);
        assert_eq!(abs_to_u128(-42), 42);
        assert_eq!(abs_to_u128(i128::MIN), (i128::MAX as u128) + 1);
        assert_eq!(gcd_u128(0, 0), 0);
        assert_eq!(gcd_u128(0, 15), 15);
        assert_eq!(gcd_u128(48, 18), 6);

        assert_eq!(normalize_rate(0, -5), ExactRate::ZERO);
        assert_eq!(normalize_rate(22, 100), ExactRate { num: 11, den: 50 });
        assert_eq!(normalize_rate(6, -9), ExactRate { num: -2, den: 3 });
        assert_eq!(normalize_rate(-6, -9), ExactRate { num: 2, den: 3 });

        assert_eq!(pow10_i128(0), 1);
        assert_eq!(pow10_i128(3), 1000);
        assert_eq!(
            round_rate_places(normalize_rate(1, 3), 3),
            ExactRate {
                num: 333,
                den: 1000
            }
        );
        assert_eq!(
            round_rate_places(normalize_rate(2, 3), 3),
            ExactRate {
                num: 667,
                den: 1000
            }
        );

        assert_eq!(clamp_unit_rate(normalize_rate(-5, 4)), ExactRate::ZERO);
        assert_eq!(clamp_unit_rate(normalize_rate(5, 4)), ExactRate::ONE);
        assert_eq!(clamp_unit_rate(normalize_rate(1, 2)), normalize_rate(1, 2));

        assert_eq!(
            mul_rates(normalize_rate(2, 3), normalize_rate(3, 5)),
            normalize_rate(2, 5)
        );
        assert_eq!(cmp_rates(normalize_rate(1, 3), normalize_rate(1, 2)), -1);
        assert_eq!(cmp_rates(normalize_rate(2, 4), normalize_rate(1, 2)), 0);
        assert_eq!(cmp_rates(normalize_rate(3, 4), normalize_rate(2, 3)), 1);
    }

    #[test]
    fn mul_rate_and_dollars() {
        let se = normalize_rate(9235, 10_000);
        assert_eq!(mul_rate_cents(1_000_000, se), 923_500);
        let pct = normalize_rate(153, 1000);
        assert_eq!(mul_rate_cents(923_500, pct), 141_296);
        assert_eq!(mul_rate_dollars_cents(923_500, pct), 141_300);
    }
}

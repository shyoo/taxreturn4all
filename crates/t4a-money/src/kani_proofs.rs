//! Bounded Kani model-checking harnesses for `t4a-money`.

use std::str::FromStr;

use crate::{Money, Rate, parse_scaled};

#[kani::proof]
fn round_dollars_idempotent_and_non_panicking() {
    let cents: i64 = kani::any();
    kani::assume((-1_000_000_000_000..=1_000_000_000_000).contains(&cents));

    let m = Money::from_cents(cents);
    let rounded = m.round_dollars();

    assert!(rounded.is_whole_dollars());
    assert_eq!(rounded.round_dollars(), rounded);
    assert_eq!((-m).round_dollars(), -rounded);
    let diff = (rounded.cents() - m.cents()).abs();
    assert!(diff <= 50);
}

#[kani::proof]
#[kani::unwind(16)]
fn mul_rate_sign_and_identity_invariants() {
    let cents: i64 = kani::any();
    let num: i128 = kani::any();
    let den: i128 = kani::any();
    kani::assume((-100_000_000..=100_000_000).contains(&cents));
    kani::assume((-100..=100).contains(&num));
    kani::assume((1..=100).contains(&den));

    let m = Money::from_cents(cents);
    let r = Rate::new(num, den);
    let prod = m.mul_rate(r);

    assert_eq!(Money::ZERO.mul_rate(r), Money::ZERO);
    assert_eq!(m.mul_rate(Rate::ZERO), Money::ZERO);
    assert_eq!(m.mul_rate(Rate::ONE), m);
    assert_eq!((-m).mul_rate(r), -prod);

    if cents >= 0 && num >= 0 {
        assert!(prod.cents() >= 0);
    } else if cents <= 0 && num >= 0 {
        assert!(prod.cents() <= 0);
    } else if cents >= 0 && num < 0 {
        assert!(prod.cents() <= 0);
    } else {
        assert!(prod.cents() >= 0);
    }
}

#[kani::proof]
fn div_round_half_away_sign_and_rounding_invariants() {
    let n: i64 = kani::any();
    let d: i64 = kani::any();
    kani::assume((-100_000..=100_000).contains(&n));
    kani::assume((-1_000..=1_000).contains(&d) && d != 0);

    let q = t4a_money_core::div_round_half_away(n, d);

    assert_eq!(t4a_money_core::div_round_half_away(0, d), 0);
    assert_eq!(t4a_money_core::div_round_half_away(-n, d), -q);
    assert_eq!(t4a_money_core::div_round_half_away(n, -d), -q);

    if n % d == 0 {
        assert_eq!(q, n / d);
    }

    let rem = n - q * d;
    assert!(2 * rem.unsigned_abs() <= d.unsigned_abs());
    if 2 * (n % d).unsigned_abs() == d.unsigned_abs() {
        assert!(q.unsigned_abs() > (n / d).unsigned_abs());
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn rate_new_normalizes_positive_den_and_lowest_terms() {
    let num: i128 = kani::any();
    let den: i128 = kani::any();
    kani::assume((-100..=100).contains(&num));
    kani::assume((-100..=100).contains(&den) && den != 0);

    let r = Rate::new(num, den);

    assert!(r.denominator() > 0);
    assert_eq!(
        t4a_money_core::gcd_u128(r.numerator().unsigned_abs(), r.denominator().unsigned_abs()),
        1
    );
    assert_eq!(r.numerator() * den, num * r.denominator());
    if num == 0 {
        assert_eq!(r, Rate::ZERO);
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn clamp_unit_rate_bounds_and_idempotence() {
    let num: i128 = kani::any();
    let den: i128 = kani::any();
    kani::assume((-100..=100).contains(&num));
    kani::assume((1..=100).contains(&den));

    let r = Rate::new(num, den);
    let clamped = r.clamp_unit();

    assert!(clamped >= Rate::ZERO);
    assert!(clamped <= Rate::ONE);
    assert_eq!(clamped.clamp_unit(), clamped);

    if num <= 0 {
        assert_eq!(clamped, Rate::ZERO);
    } else if num >= den {
        assert_eq!(clamped, Rate::ONE);
    } else {
        assert_eq!(clamped, r);
    }
}

#[kani::proof]
#[kani::unwind(12)]
fn from_str_and_parse_scaled_panic_free_on_bounded_bytes() {
    let buf: [u8; 8] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    kani::assume(buf[..len].iter().all(u8::is_ascii));

    if let Ok(s) = std::str::from_utf8(&buf[..len]) {
        let _ = Money::from_str(s);
        let _ = parse_scaled(s, 2);
    }
}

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
#[kani::unwind(12)]
fn mul_rate_sign_and_identity_invariants() {
    const RATES: [(i128, i128); 8] = [
        (0, 1),
        (1, 1),
        (-1, 2),
        (1, 3),
        (9, 1000),
        (145, 10_000),
        (9235, 10_000),
        (37, 100),
    ];
    let cents: i64 = kani::any();
    let rate_idx: usize = kani::any();
    kani::assume((-100_000_000..=100_000_000).contains(&cents));
    kani::assume(rate_idx < RATES.len());

    let (num, den) = RATES[rate_idx];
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
    const DENS: [i64; 8] = [-100, -7, -2, -1, 1, 2, 7, 100];
    let n: i64 = kani::any();
    let den_idx: usize = kani::any();
    kani::assume((-100_000_000..=100_000_000).contains(&n));
    kani::assume(den_idx < DENS.len());
    let d = DENS[den_idx];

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
#[kani::unwind(12)]
fn rate_new_normalizes_positive_den_and_lowest_terms() {
    const PAIRS: [(i128, i128); 16] = [
        (0, -5),
        (0, 5),
        (6, -9),
        (-6, -9),
        (-6, 9),
        (6, 9),
        (1, 1),
        (-1, 1),
        (5, 4),
        (-5, 4),
        (100, 100),
        (22, 100),
        (145, 10_000),
        (-145, -10_000),
        (7, -3),
        (13, 8),
    ];
    let idx: usize = kani::any();
    kani::assume(idx < PAIRS.len());
    let (num, den) = PAIRS[idx];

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
#[kani::unwind(12)]
fn clamp_unit_rate_bounds_and_idempotence() {
    const PAIRS: [(i128, i128); 12] = [
        (-5, 4),
        (-1, 2),
        (0, 1),
        (0, 7),
        (1, 3),
        (1, 2),
        (2, 3),
        (1, 1),
        (5, 4),
        (100, 100),
        (145, 100),
        (13, 8),
    ];
    let idx: usize = kani::any();
    kani::assume(idx < PAIRS.len());
    let (num, den) = PAIRS[idx];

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
#[kani::unwind(8)]
fn parse_scaled_panic_free_on_bounded_bytes() {
    let buf: [u8; 3] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    kani::assume(buf[..len].iter().all(u8::is_ascii));

    if let Ok(s) = std::str::from_utf8(&buf[..len]) {
        let _ = parse_scaled(s, 2);
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn money_from_str_wrapper_formats_match_exact_cents() {
    const CASES: [(&str, Option<i64>); 16] = [
        ("0", Some(0)),
        ("0.00", Some(0)),
        ("12.34", Some(1_234)),
        ("-12.34", Some(-1_234)),
        ("$12.34", Some(1_234)),
        ("-$12.34", Some(-1_234)),
        ("($12.34)", Some(-1_234)),
        ("(1,234.56)", Some(-123_456)),
        ("$1,234.5", Some(123_450)),
        (" 42 ", Some(4_200)),
        ("", None),
        ("-", None),
        (".", None),
        ("abc", None),
        ("1.234", None),
        ("$,", None),
    ];
    let idx: usize = kani::any();
    kani::assume(idx < CASES.len());
    let (input, expected) = CASES[idx];

    match expected {
        Some(cents) => assert_eq!(Money::from_str(input), Ok(Money::from_cents(cents))),
        None => assert!(Money::from_str(input).is_err()),
    }
}

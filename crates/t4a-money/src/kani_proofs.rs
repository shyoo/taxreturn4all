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
#[kani::unwind(8)]
fn mul_rate_sign_and_identity_invariants() {
    let cents: i32 = kani::any();
    let num: i8 = kani::any();
    let den: u8 = kani::any();
    kani::assume((-16..=16).contains(&num));
    kani::assume((1..=16).contains(&den));

    let cents = cents as i64;
    let num = num as i128;
    let den = den as i128;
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
    let n: i16 = kani::any();
    let d: i8 = kani::any();
    kani::assume(d != 0);
    let n = n as i64;
    let d = d as i64;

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
#[kani::unwind(8)]
fn rate_new_normalizes_positive_den_and_lowest_terms() {
    let num: i8 = kani::any();
    let den: i8 = kani::any();
    kani::assume((-16..=16).contains(&num));
    kani::assume((-16..=16).contains(&den) && den != 0);

    let num = num as i128;
    let den = den as i128;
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
#[kani::unwind(8)]
fn clamp_unit_rate_bounds_and_idempotence() {
    let num: i8 = kani::any();
    let den: u8 = kani::any();
    kani::assume((-16..=16).contains(&num));
    kani::assume((1..=16).contains(&den));

    let num = num as i128;
    let den = den as i128;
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
#[kani::unwind(12)]
fn money_from_str_wrapper_formats_match_exact_cents() {
    let d0: u8 = kani::any();
    let c0: u8 = kani::any();
    let c1: u8 = kani::any();
    let style: u8 = kani::any();
    kani::assume(d0 <= 9 && c0 <= 9 && c1 <= 9 && style < 4);

    let magnitude = (d0 as i64) * 100 + (c0 as i64) * 10 + (c1 as i64);
    let mut buf = [0u8; 7];
    let (len, expected) = match style {
        0 => {
            buf[..4].copy_from_slice(&[b'0' + d0, b'.', b'0' + c0, b'0' + c1]);
            (4, magnitude)
        }
        1 => {
            buf[..5].copy_from_slice(&[b'-', b'0' + d0, b'.', b'0' + c0, b'0' + c1]);
            (5, -magnitude)
        }
        2 => {
            buf[..5].copy_from_slice(&[b'$', b'0' + d0, b'.', b'0' + c0, b'0' + c1]);
            (5, magnitude)
        }
        _ => {
            buf[..7].copy_from_slice(&[b'(', b'$', b'0' + d0, b'.', b'0' + c0, b'0' + c1, b')']);
            (7, -magnitude)
        }
    };
    let s = std::str::from_utf8(&buf[..len]).expect("ASCII digits and money punctuation");
    assert_eq!(Money::from_str(s), Ok(Money::from_cents(expected)));
}

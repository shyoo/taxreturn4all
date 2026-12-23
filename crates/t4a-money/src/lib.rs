//! Exact money and rate arithmetic for tax computation.
//!
//! All amounts are integer cents ([`Money`]); all multipliers are exact decimal fractions
//! ([`Rate`]). Floats are banned in this workspace (`clippy::float_arithmetic = deny`) because a
//! one-cent drift changes a rounded line, and a rounded line changes the return.
//!
//! Rounding is always explicit. The IRS whole-dollar convention ("drop amounts under 50 cents and
//! increase amounts from 50 to 99 cents to the next dollar", Form 1040 instructions, *Rounding Off
//! to Whole Dollars*) is [`Money::round_dollars`]. Products with a rate round half away from zero
//! to the cent unless a caller asks for something else.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("empty amount")]
    Empty,
    #[error("invalid amount {0:?}")]
    Invalid(String),
    #[error("amount {0:?} has more than {1} decimal places")]
    TooPrecise(String, u32),
    #[error("amount {0:?} is out of range")]
    Overflow(String),
}

/// A signed amount of US dollars, stored as integer cents.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub const fn from_cents(cents: i64) -> Self {
        Money(cents)
    }

    pub const fn from_dollars(dollars: i64) -> Self {
        Money(dollars * 100)
    }

    pub const fn cents(self) -> i64 {
        self.0
    }

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub const fn is_negative(self) -> bool {
        self.0 < 0
    }

    pub const fn is_whole_dollars(self) -> bool {
        self.0 % 100 == 0
    }

    pub const fn abs(self) -> Self {
        Money(self.0.abs())
    }

    /// `max(self, 0)` — the "if zero or less, enter -0-" pattern used throughout the forms.
    pub fn non_negative(self) -> Self {
        self.max(Money::ZERO)
    }

    /// Whole-dollar rounding per the Form 1040 instructions: under 50 cents rounds down, 50 to 99
    /// cents rounds up. Negative amounts round symmetrically (half away from zero).
    pub const fn round_dollars(self) -> Self {
        Money(div_round_half_away(self.0, 100) * 100)
    }

    /// Whole dollars, truncating any cents toward zero.
    pub const fn truncate_dollars(self) -> Self {
        Money(self.0 / 100 * 100)
    }

    /// Whole dollars of a whole-dollar amount; `None` if cents are present.
    pub const fn whole_dollars(self) -> Option<i64> {
        if self.is_whole_dollars() {
            Some(self.0 / 100)
        } else {
            None
        }
    }

    /// `self × rate`, rounded half away from zero to the cent.
    pub fn mul_rate(self, rate: Rate) -> Self {
        Money(mul_div_round(self.0, rate.num, rate.den))
    }

    /// `self × rate`, rounded half away from zero to the whole dollar.
    pub fn mul_rate_dollars(self, rate: Rate) -> Self {
        Money(mul_div_round(self.0, rate.num, rate.den * 100) * 100)
    }

    /// `self ÷ other` as an exact [`Rate`] (e.g. a ratio a worksheet then rounds), or `None` when
    /// `other` is zero.
    pub fn ratio(self, other: Money) -> Option<Rate> {
        if other.0 == 0 {
            None
        } else {
            Some(Rate::new(self.0 as i128, other.0 as i128))
        }
    }

    /// `self ÷ rate`, exactly, then rounded up (toward positive infinity) to the next whole
    /// dollar, as for converting a foreign-currency amount at a rate quoted in currency units
    /// per dollar. `None` when `rate` is zero or negative, or the result is out of range.
    pub fn div_rate_ceil_dollars(self, rate: Rate) -> Option<Money> {
        if rate.num <= 0 {
            return None;
        }
        let n = self.0 as i128 * rate.den;
        let d = rate.num * 100;
        let q = n.div_euclid(d) + i128::from(n.rem_euclid(d) != 0);
        i64::try_from(q.checked_mul(100)?).ok().map(Money)
    }

    pub fn checked_add(self, rhs: Money) -> Option<Money> {
        self.0.checked_add(rhs.0).map(Money)
    }

    pub fn checked_sub(self, rhs: Money) -> Option<Money> {
        self.0.checked_sub(rhs.0).map(Money)
    }
}

impl Add for Money {
    type Output = Money;
    fn add(self, rhs: Money) -> Money {
        Money(self.0 + rhs.0)
    }
}

impl AddAssign for Money {
    fn add_assign(&mut self, rhs: Money) {
        self.0 += rhs.0;
    }
}

impl Sub for Money {
    type Output = Money;
    fn sub(self, rhs: Money) -> Money {
        Money(self.0 - rhs.0)
    }
}

impl SubAssign for Money {
    fn sub_assign(&mut self, rhs: Money) {
        self.0 -= rhs.0;
    }
}

impl Neg for Money {
    type Output = Money;
    fn neg(self) -> Money {
        Money(-self.0)
    }
}

impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        iter.fold(Money::ZERO, Add::add)
    }
}

impl<'a> Sum<&'a Money> for Money {
    fn sum<I: Iterator<Item = &'a Money>>(iter: I) -> Money {
        iter.copied().sum()
    }
}

/// Plain decimal: `-1234.56`. Use [`Money::display_us`] for `$1,234.56`.
impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        write!(f, "{sign}{}.{:02}", abs / 100, abs % 100)
    }
}

impl Money {
    /// `$1,234.56` / `-$1,234.56`.
    pub fn display_us(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let abs = self.0.unsigned_abs();
        format!("{sign}${}.{:02}", group_thousands(abs / 100), abs % 100)
    }
}

/// Accepts `1234`, `1234.5`, `-1,234.56`, `$1,234.56`, `(1,234.56)` (parenthesised negative).
impl FromStr for Money {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, ParseError> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(ParseError::Empty);
        }
        let (negative, body) =
            if let Some(inner) = trimmed.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
                (true, inner.trim())
            } else if let Some(rest) = trimmed.strip_prefix('-') {
                (true, rest.trim())
            } else {
                (false, trimmed)
            };
        let body = body.strip_prefix('$').unwrap_or(body);
        let cleaned: String = body.chars().filter(|c| *c != ',').collect();
        let cents = parse_scaled(&cleaned, 2).map_err(|e| e.with_input(s))?;
        Ok(Money(if negative { -cents } else { cents }))
    }
}

impl Serialize for Money {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// Deserializes from a decimal string (`"1234.56"`) or an integer number of dollars. Fractional
/// JSON numbers are rejected: they would have passed through a float.
impl<'de> Deserialize<'de> for Money {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Str(String),
            Int(i64),
        }
        match Repr::deserialize(deserializer)? {
            Repr::Str(s) => s.parse().map_err(serde::de::Error::custom),
            Repr::Int(d) => d
                .checked_mul(100)
                .map(Money)
                .ok_or_else(|| serde::de::Error::custom("amount out of range")),
        }
    }
}

/// An exact rational multiplier, e.g. a tax rate (`22%`), a phase-out fraction, or a worksheet
/// ratio. Always kept in lowest terms with a positive denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rate {
    num: i128,
    den: i128,
}

impl Rate {
    pub const ZERO: Rate = Rate { num: 0, den: 1 };
    pub const ONE: Rate = Rate { num: 1, den: 1 };

    /// `num / den`. Panics if `den` is zero.
    pub fn new(num: i128, den: i128) -> Self {
        assert!(den != 0, "Rate denominator must be non-zero");
        let sign = if den < 0 { -1 } else { 1 };
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()) as i128;
        let g = if g == 0 { 1 } else { g };
        Rate {
            num: sign * num / g,
            den: sign * den / g,
        }
    }

    /// Parses a percentage such as `"22"`, `"15.3"` or `"2.9"` (meaning 22%, 15.3%, 2.9%).
    pub fn percent(s: &str) -> Result<Self, ParseError> {
        let scaled = parse_scaled(s.trim(), 6).map_err(|e| e.with_input(s))?;
        Ok(Rate::new(scaled as i128, 100_000_000))
    }

    /// Parses a decimal fraction such as `"0.9235"` or `"0.5"`.
    pub fn decimal(s: &str) -> Result<Self, ParseError> {
        let scaled = parse_scaled(s.trim(), 9).map_err(|e| e.with_input(s))?;
        Ok(Rate::new(scaled as i128, 1_000_000_000))
    }

    pub const fn numerator(self) -> i128 {
        self.num
    }

    pub const fn denominator(self) -> i128 {
        self.den
    }

    /// Rounds to `places` decimal places, half away from zero — e.g. Form 8606's "round to at
    /// least 3 places" ratios.
    pub fn round_places(self, places: u32) -> Rate {
        let scale = 10i128.pow(places);
        Rate::new(div_round_half_away_i128(self.num * scale, self.den), scale)
    }

    /// Clamps into `[0, 1]`, for "but not more than 1.000" worksheet ratios.
    pub fn clamp_unit(self) -> Rate {
        if self.num <= 0 {
            Rate::ZERO
        } else if self.num >= self.den {
            Rate::ONE
        } else {
            self
        }
    }
}

impl Mul for Rate {
    type Output = Rate;
    fn mul(self, other: Rate) -> Rate {
        Rate::new(self.num * other.num, self.den * other.den)
    }
}

impl PartialOrd for Rate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Rate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.num * other.den).cmp(&(other.num * self.den))
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.num, self.den)
    }
}

impl ParseError {
    fn with_input(self, input: &str) -> Self {
        match self {
            ParseError::Invalid(_) => ParseError::Invalid(input.to_string()),
            ParseError::TooPrecise(_, p) => ParseError::TooPrecise(input.to_string(), p),
            ParseError::Overflow(_) => ParseError::Overflow(input.to_string()),
            ParseError::Empty => ParseError::Empty,
        }
    }
}

/// Parses an unsigned-or-signed decimal string into an integer scaled by `10^places`.
fn parse_scaled(s: &str, places: u32) -> Result<i64, ParseError> {
    let (negative, body) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    if body.is_empty() {
        return Err(ParseError::Empty);
    }
    let (int_part, frac_part) = match body.split_once('.') {
        Some((i, f)) => (i, f),
        None => (body, ""),
    };
    let digits_ok = |p: &str| p.chars().all(|c| c.is_ascii_digit());
    if (int_part.is_empty() && frac_part.is_empty())
        || !digits_ok(int_part)
        || !digits_ok(frac_part)
    {
        return Err(ParseError::Invalid(String::new()));
    }
    if frac_part.len() > places as usize {
        return Err(ParseError::TooPrecise(String::new(), places));
    }
    let overflow = || ParseError::Overflow(String::new());
    let int_val: i64 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().map_err(|_| overflow())?
    };
    let mut frac_val: i64 = if frac_part.is_empty() {
        0
    } else {
        frac_part.parse().map_err(|_| overflow())?
    };
    frac_val *= 10i64.pow(places - frac_part.len() as u32);
    let scaled = int_val
        .checked_mul(10i64.pow(places))
        .and_then(|v| v.checked_add(frac_val))
        .ok_or_else(overflow)?;
    Ok(if negative { -scaled } else { scaled })
}

const fn div_round_half_away(n: i64, d: i64) -> i64 {
    let q = n / d;
    let r = n % d;
    if 2 * r.abs() >= d.abs() {
        if (n < 0) != (d < 0) { q - 1 } else { q + 1 }
    } else {
        q
    }
}

fn div_round_half_away_i128(n: i128, d: i128) -> i128 {
    let q = n / d;
    let r = n % d;
    if 2 * r.abs() >= d.abs() {
        if (n < 0) != (d < 0) { q - 1 } else { q + 1 }
    } else {
        q
    }
}

fn mul_div_round(value: i64, num: i128, den: i128) -> i64 {
    let rounded = div_round_half_away_i128(value as i128 * num, den);
    i64::try_from(rounded).expect("money product out of range")
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn group_thousands(mut n: u64) -> String {
    let mut groups = Vec::new();
    loop {
        if n < 1000 {
            groups.push(n.to_string());
            break;
        }
        groups.push(format!("{:03}", n % 1000));
        n /= 1000;
    }
    groups.reverse();
    groups.join(",")
}

#[cfg(test)]
mod tests {
    #[test]
    fn div_rate_ceil_dollars_rounds_up_exactly() {
        // FinCEN FBAR instructions (v1.4) p.10, Monetary amounts: $15,265.25 is recorded as
        // $15,266; a whole-dollar amount stays as it is.
        let one = Rate::ONE;
        assert_eq!(
            Money::from_cents(1_526_525).div_rate_ceil_dollars(one),
            Some(Money::from_dollars(15_266))
        );
        assert_eq!(
            Money::from_dollars(15_265).div_rate_ceil_dollars(one),
            Some(Money::from_dollars(15_265))
        );
        // 14,437,500 units at 1,443.75 units per dollar is exactly 10,000 dollars; one more
        // unit is 10,000.0006... and rounds up.
        let krw = Rate::decimal("1443.75").unwrap();
        assert_eq!(
            Money::from_dollars(14_437_500).div_rate_ceil_dollars(krw),
            Some(Money::from_dollars(10_000))
        );
        assert_eq!(
            Money::from_dollars(14_437_501).div_rate_ceil_dollars(krw),
            Some(Money::from_dollars(10_001))
        );
        assert_eq!(Money::ZERO.div_rate_ceil_dollars(krw), Some(Money::ZERO));
        assert_eq!(
            Money::from_dollars(1).div_rate_ceil_dollars(Rate::ZERO),
            None
        );
    }

    use super::*;

    fn m(s: &str) -> Money {
        s.parse().unwrap()
    }

    #[test]
    fn parses_common_forms() {
        assert_eq!(m("1234"), Money::from_cents(123_400));
        assert_eq!(m("1234.5"), Money::from_cents(123_450));
        assert_eq!(m("$1,234.56"), Money::from_cents(123_456));
        assert_eq!(m("-1,234.56"), Money::from_cents(-123_456));
        assert_eq!(m("(1,234.56)"), Money::from_cents(-123_456));
        assert_eq!(m(".07"), Money::from_cents(7));
        assert!("1.234".parse::<Money>().is_err());
        assert!("12a".parse::<Money>().is_err());
        assert!("".parse::<Money>().is_err());
    }

    #[test]
    fn whole_dollar_rounding_follows_1040_instructions() {
        assert_eq!(m("2.49").round_dollars(), m("2"));
        assert_eq!(m("2.50").round_dollars(), m("3"));
        assert_eq!(m("2.99").round_dollars(), m("3"));
        assert_eq!(m("-2.50").round_dollars(), m("-3"));
        assert_eq!(m("-2.49").round_dollars(), m("-2"));
        assert_eq!(m("2.99").truncate_dollars(), m("2"));
    }

    #[test]
    fn rate_products_are_exact() {
        let se = Rate::decimal("0.9235").unwrap();
        assert_eq!(m("10000").mul_rate(se), m("9235"));
        let pct = Rate::percent("15.3").unwrap();
        assert_eq!(m("9235").mul_rate(pct), m("1412.96")); // 1412.955 rounds half away
        assert_eq!(m("9235").mul_rate_dollars(pct), m("1413"));
        assert_eq!(Rate::percent("22").unwrap(), Rate::new(11, 50));
    }

    #[test]
    fn ratios_round_and_clamp() {
        let r = m("1").ratio(m("3")).unwrap().round_places(3);
        assert_eq!(r, Rate::new(333, 1000));
        assert_eq!(m("5").ratio(m("4")).unwrap().clamp_unit(), Rate::ONE);
        assert_eq!(m("-5").ratio(m("4")).unwrap().clamp_unit(), Rate::ZERO);
        assert!(m("1").ratio(Money::ZERO).is_none());
    }

    #[test]
    fn display_and_serde_round_trip() {
        assert_eq!(m("-1234567.8").to_string(), "-1234567.80");
        assert_eq!(m("1234567.8").display_us(), "$1,234,567.80");
        assert_eq!(m("0.05").display_us(), "$0.05");
        let json = serde_json::to_string(&m("12.34")).unwrap();
        assert_eq!(json, "\"12.34\"");
        assert_eq!(serde_json::from_str::<Money>(&json).unwrap(), m("12.34"));
        assert_eq!(serde_json::from_str::<Money>("150").unwrap(), m("150"));
        assert!(serde_json::from_str::<Money>("1.5").is_err());
    }

    #[test]
    fn non_negative_floor() {
        assert_eq!(m("-3").non_negative(), Money::ZERO);
        assert_eq!(m("3").non_negative(), m("3"));
    }
}

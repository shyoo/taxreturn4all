//! Typed values for the fact-graph engine.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use t4a_money::{Money, Rate};

/// A calendar date (year, month, day), without time or timezone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DateParseError {
    #[error("empty date string")]
    Empty,
    #[error("invalid date format {0:?}, expected YYYY-MM-DD")]
    InvalidFormat(String),
    #[error("date component out of range in {0:?}")]
    OutOfRange(String),
}

/// Returns the number of days in `month` for Gregorian `year`, or `None` outside `1..=12`.
pub(crate) const fn days_in_month(year: i32, month: u8) -> Option<u8> {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => Some(31),
        4 | 6 | 9 | 11 => Some(30),
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            Some(if leap { 29 } else { 28 })
        }
        _ => None,
    }
}

impl Date {
    pub const fn new(year: i32, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }

    pub fn from_ymd(year: i32, month: u8, day: u8) -> Result<Self, DateParseError> {
        let Some(max_days) = days_in_month(year, month) else {
            return Err(DateParseError::OutOfRange(format!("{year}-{month}-{day}")));
        };
        if day < 1 || day > max_days {
            return Err(DateParseError::OutOfRange(format!("{year}-{month}-{day}")));
        }
        Ok(Self { year, month, day })
    }

    /// Calculates whole years of age on a given tax-year end date (usually Dec 31 of tax_year).
    pub fn age_on(&self, on_year: i32, on_month: u8, on_day: u8) -> i32 {
        let mut age = on_year - self.year;
        if (on_month, on_day) < (self.month, self.day) {
            age -= 1;
        }
        age
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = DateParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(DateParseError::Empty);
        }
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 3 {
            return Err(DateParseError::InvalidFormat(trimmed.to_string()));
        }
        let year: i32 = parts[0]
            .parse()
            .map_err(|_| DateParseError::InvalidFormat(trimmed.to_string()))?;
        let month: u8 = parts[1]
            .parse()
            .map_err(|_| DateParseError::InvalidFormat(trimmed.to_string()))?;
        let day: u8 = parts[2]
            .parse()
            .map_err(|_| DateParseError::InvalidFormat(trimmed.to_string()))?;
        Self::from_ymd(year, month, day)
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Str(String),
            Obj { date: String },
            Parts { year: i32, month: u8, day: u8 },
        }
        match Repr::deserialize(deserializer)? {
            Repr::Str(s) => s.parse().map_err(serde::de::Error::custom),
            Repr::Obj { date } => date.parse().map_err(serde::de::Error::custom),
            Repr::Parts { year, month, day } => {
                Date::from_ymd(year, month, day).map_err(serde::de::Error::custom)
            }
        }
    }
}

/// A typed value in the fact graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Money(Money),
    Rate(Rate),
    Bool(bool),
    Integer(i64),
    Date(Date),
    Enum(String),
    Text(String),
    Absent,
}

impl Value {
    pub fn is_absent(&self) -> bool {
        matches!(self, Value::Absent)
    }

    pub fn as_money(&self) -> Option<Money> {
        match self {
            Value::Money(m) => Some(*m),
            _ => None,
        }
    }

    pub fn as_rate(&self) -> Option<Rate> {
        match self {
            Value::Rate(r) => Some(*r),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i64> {
        match self {
            Value::Integer(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_date(&self) -> Option<Date> {
        match self {
            Value::Date(d) => Some(*d),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Enum(s) | Value::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Formats the value for display or serialization in APIs.
    /// Returns `None` if `Absent`.
    pub fn to_display_string(&self) -> Option<String> {
        match self {
            Value::Money(m) => Some(m.to_string()),
            Value::Rate(r) => Some(r.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            Value::Integer(i) => Some(i.to_string()),
            Value::Date(d) => Some(d.to_string()),
            Value::Enum(s) => Some(s.clone()),
            Value::Text(s) => Some(s.clone()),
            Value::Absent => None,
        }
    }

    /// Whole-dollar integer representation if value is whole dollars, or decimal string.
    pub fn to_scenario_string(&self) -> Option<String> {
        match self {
            Value::Money(m) => {
                if let Some(wd) = m.whole_dollars() {
                    Some(wd.to_string())
                } else {
                    Some(m.to_string())
                }
            }
            other => other.to_display_string(),
        }
    }
}

impl From<Money> for Value {
    fn from(m: Money) -> Self {
        Value::Money(m)
    }
}

impl From<Rate> for Value {
    fn from(r: Rate) -> Self {
        Value::Rate(r)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}

impl From<i64> for Value {
    fn from(i: i64) -> Self {
        Value::Integer(i)
    }
}

impl From<i32> for Value {
    fn from(i: i32) -> Self {
        Value::Integer(i as i64)
    }
}

impl From<usize> for Value {
    fn from(u: usize) -> Self {
        Value::Integer(u as i64)
    }
}

impl From<Date> for Value {
    fn from(d: Date) -> Self {
        Value::Date(d)
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Text(s)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Text(s.to_string())
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.to_display_string() {
            Some(s) => write!(f, "{s}"),
            None => write!(f, "<absent>"),
        }
    }
}

impl Serialize for Value {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(tag = "type", content = "value", rename_all = "snake_case")]
        enum Repr<'a> {
            Money(String),
            Rate(String),
            Bool(bool),
            Integer(i64),
            Date(String),
            Enum(&'a str),
            Text(&'a str),
            Absent,
        }

        match self {
            Value::Money(m) => Repr::Money(m.to_string()).serialize(serializer),
            Value::Rate(r) => Repr::Rate(r.to_string()).serialize(serializer),
            Value::Bool(b) => Repr::Bool(*b).serialize(serializer),
            Value::Integer(i) => Repr::Integer(*i).serialize(serializer),
            Value::Date(d) => Repr::Date(d.to_string()).serialize(serializer),
            Value::Enum(s) => Repr::Enum(s).serialize(serializer),
            Value::Text(s) => Repr::Text(s).serialize(serializer),
            Value::Absent => Repr::Absent.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Tagged(TaggedRepr),
            Untagged(UntaggedRepr),
        }

        #[derive(Deserialize)]
        #[serde(tag = "type", content = "value", rename_all = "snake_case")]
        enum TaggedRepr {
            Money(String),
            Rate(String),
            Bool(bool),
            Integer(i64),
            Date(String),
            Enum(String),
            Text(String),
            Absent,
        }

        #[derive(Deserialize)]
        #[serde(untagged)]
        enum UntaggedRepr {
            Null,
            Bool(bool),
            Int(i64),
            DateObj { date: String },
            Str(String),
        }

        match Raw::deserialize(deserializer)? {
            Raw::Tagged(t) => match t {
                TaggedRepr::Money(s) => {
                    let m: Money = s.parse().map_err(serde::de::Error::custom)?;
                    Ok(Value::Money(m))
                }
                TaggedRepr::Rate(s) => {
                    let r = if s.contains('/') {
                        let parts: Vec<&str> = s.split('/').collect();
                        if parts.len() == 2 {
                            let n: i128 = parts[0].parse().map_err(serde::de::Error::custom)?;
                            let d: i128 = parts[1].parse().map_err(serde::de::Error::custom)?;
                            Rate::new(n, d)
                        } else {
                            Rate::percent(&s).map_err(serde::de::Error::custom)?
                        }
                    } else if s.contains('%') {
                        Rate::percent(s.trim_end_matches('%')).map_err(serde::de::Error::custom)?
                    } else {
                        Rate::decimal(&s).map_err(serde::de::Error::custom)?
                    };
                    Ok(Value::Rate(r))
                }
                TaggedRepr::Bool(b) => Ok(Value::Bool(b)),
                TaggedRepr::Integer(i) => Ok(Value::Integer(i)),
                TaggedRepr::Date(s) => {
                    let d: Date = s.parse().map_err(serde::de::Error::custom)?;
                    Ok(Value::Date(d))
                }
                TaggedRepr::Enum(s) => Ok(Value::Enum(s)),
                TaggedRepr::Text(s) => Ok(Value::Text(s)),
                TaggedRepr::Absent => Ok(Value::Absent),
            },
            Raw::Untagged(u) => match u {
                UntaggedRepr::Null => Ok(Value::Absent),
                UntaggedRepr::Bool(b) => Ok(Value::Bool(b)),
                UntaggedRepr::Int(i) => Ok(Value::Integer(i)),
                UntaggedRepr::DateObj { date } => {
                    let d: Date = date.parse().map_err(serde::de::Error::custom)?;
                    Ok(Value::Date(d))
                }
                UntaggedRepr::Str(s) => {
                    // Try parsing as date first if format matches YYYY-MM-DD
                    if s.len() == 10
                        && s.chars().nth(4) == Some('-')
                        && s.chars().nth(7) == Some('-')
                    {
                        if let Ok(d) = s.parse::<Date>() {
                            return Ok(Value::Date(d));
                        }
                    }
                    Ok(Value::Text(s))
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_date_and_age() {
        let dob = Date::from_ymd(1960, 5, 1).unwrap();
        assert_eq!(dob.to_string(), "1960-05-01");
        assert_eq!(dob.age_on(2025, 12, 31), 65);
        assert_eq!(dob.age_on(2025, 4, 30), 64);
        assert_eq!(dob.age_on(2025, 5, 1), 65);
    }

    #[test]
    fn test_value_display_and_conversions() {
        let m = Value::Money(Money::from_cents(5000000));
        assert_eq!(m.to_display_string(), Some("50000.00".to_string()));
        assert_eq!(m.to_scenario_string(), Some("50000".to_string()));

        let b = Value::Bool(true);
        assert_eq!(b.as_bool(), Some(true));

        let absent = Value::Absent;
        assert!(absent.is_absent());
        assert_eq!(absent.to_display_string(), None);
    }

    #[test]
    fn test_value_serde_round_trip() {
        let v = Value::Money(Money::from_cents(123456));
        let json = serde_json::to_string(&v).unwrap();
        let de: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(v, de);

        let d = Value::Date(Date::new(2025, 1, 15));
        let json = serde_json::to_string(&d).unwrap();
        let de: Value = serde_json::from_str(&json).unwrap();
        assert_eq!(d, de);
    }
}

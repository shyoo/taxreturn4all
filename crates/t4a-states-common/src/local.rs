//! Reusable TOML-driven county, municipal, and school-district rate table primitive.
//!
//! Zero floating-point arithmetic: all rates deserialize via [`deserialize_percent_rate`].

use serde::{Deserialize, Deserializer};
use t4a_money::{Money, Rate};

use crate::tax::deserialize_percent_rate;

fn deserialize_optional_percent_rate<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Rate>, D::Error> {
    let opt = Option::<String>::deserialize(d)?;
    opt.map(|s| Rate::percent(&s).map_err(serde::de::Error::custom))
        .transpose()
}

/// A single local taxing jurisdiction entry (county, city, or school district).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalityRateEntry {
    pub code: String,
    pub name: String,
    #[serde(deserialize_with = "deserialize_percent_rate")]
    pub resident_rate: Rate,
    #[serde(default, deserialize_with = "deserialize_optional_percent_rate")]
    pub nonresident_rate: Option<Rate>,
}

/// Collection of locality tax rates deserializable directly from a state's `params/*.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalityRateTable {
    #[serde(default)]
    pub entries: Vec<LocalityRateEntry>,
}

impl LocalityRateTable {
    /// Looks up a locality by code (case-insensitive, trimmed).
    pub fn find_by_code(&self, code: &str) -> Option<&LocalityRateEntry> {
        let needle = code.trim();
        self.entries
            .iter()
            .find(|e| e.code.trim().eq_ignore_ascii_case(needle))
    }

    /// Evaluates local tax for `code` and `taxable` income, returning `None` if `code` is unknown
    /// or if a nonresident rate is required and absent.
    pub fn eval_local_tax(
        &self,
        code: &str,
        taxable: Money,
        is_resident: bool,
        round_dollars: bool,
    ) -> Option<Money> {
        let entry = self.find_by_code(code)?;
        let rate = if is_resident {
            entry.resident_rate
        } else {
            entry.nonresident_rate?
        };
        let base = taxable.non_negative();
        Some(if round_dollars {
            base.mul_rate_dollars(rate).non_negative()
        } else {
            base.mul_rate(rate).non_negative()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locality_table_evaluates_resident_and_nonresident_rates() {
        let table = LocalityRateTable {
            entries: vec![LocalityRateEntry {
                code: "2601".into(),
                name: "Detroit".into(),
                resident_rate: Rate::percent("2.40").unwrap(),
                nonresident_rate: Some(Rate::percent("1.20").unwrap()),
            }],
        };

        assert!(table.find_by_code(" 2601 ").is_some());
        assert_eq!(
            table.eval_local_tax("2601", Money::from_dollars(100_000), true, true),
            Some(Money::from_dollars(2_400))
        );
        assert_eq!(
            table.eval_local_tax("2601", Money::from_dollars(100_000), false, true),
            Some(Money::from_dollars(1_200))
        );
        assert_eq!(
            table.eval_local_tax("9999", Money::from_dollars(100_000), true, true),
            None
        );
    }
}

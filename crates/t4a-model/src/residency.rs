//! State residency definitions.

use serde::{Deserialize, Serialize};
use t4a_graph::Date;

/// The nature of residency in a state for a tax year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResidencyKind {
    FullYearResident,
    PartYearResident,
    Nonresident,
}

/// A residency period in a jurisdiction during a tax year.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResidencyPeriod {
    pub state: String,
    pub kind: ResidencyKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_date: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_date: Option<Date>,
}

impl ResidencyPeriod {
    pub fn full_year(state: impl Into<String>) -> Self {
        Self {
            state: state.into(),
            kind: ResidencyKind::FullYearResident,
            start_date: None,
            end_date: None,
        }
    }

    pub fn part_year(state: impl Into<String>, start: Date, end: Date) -> Self {
        Self {
            state: state.into(),
            kind: ResidencyKind::PartYearResident,
            start_date: Some(start),
            end_date: Some(end),
        }
    }

    pub fn nonresident(state: impl Into<String>) -> Self {
        Self {
            state: state.into(),
            kind: ResidencyKind::Nonresident,
            start_date: None,
            end_date: None,
        }
    }
}

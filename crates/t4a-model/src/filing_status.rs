//! US filing statuses.

use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilingStatus {
    Single,
    Mfj,
    Mfs,
    Hoh,
    Qss,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown filing status: {0:?}")]
pub struct ParseFilingStatusError(pub String);

impl FilingStatus {
    pub const fn as_str(&self) -> &'static str {
        match self {
            FilingStatus::Single => "single",
            FilingStatus::Mfj => "mfj",
            FilingStatus::Mfs => "mfs",
            FilingStatus::Hoh => "hoh",
            FilingStatus::Qss => "qss",
        }
    }

    pub const fn label(&self) -> &'static str {
        match self {
            FilingStatus::Single => "Single",
            FilingStatus::Mfj => "Married Filing Jointly",
            FilingStatus::Mfs => "Married Filing Separately",
            FilingStatus::Hoh => "Head of Household",
            FilingStatus::Qss => "Qualifying Surviving Spouse",
        }
    }

    pub const fn is_married(&self) -> bool {
        matches!(self, FilingStatus::Mfj | FilingStatus::Mfs)
    }
}

impl fmt::Display for FilingStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for FilingStatus {
    type Err = ParseFilingStatusError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "single" => Ok(FilingStatus::Single),
            "mfj" => Ok(FilingStatus::Mfj),
            "mfs" => Ok(FilingStatus::Mfs),
            "hoh" => Ok(FilingStatus::Hoh),
            "qss" => Ok(FilingStatus::Qss),
            other => Err(ParseFilingStatusError(other.to_string())),
        }
    }
}

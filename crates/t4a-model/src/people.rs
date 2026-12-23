//! Taxpayer, spouse, and dependent models.

use serde::{Deserialize, Serialize};
use std::fmt;
use t4a_graph::Date;

/// Identity fields for a person.
///
/// Implements redacting `Debug` and `Display` to guarantee no PII is ever written
/// to console logs or error traces.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonIdentity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub middle_initial: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ssn_or_itin: Option<String>,
}

impl fmt::Debug for PersonIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[REDACTED IDENTITY]")
    }
}

impl fmt::Display for PersonIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[REDACTED IDENTITY]")
    }
}

/// Computation-relevant facts for the primary taxpayer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taxpayer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dob: Option<Date>,
    #[serde(default)]
    pub is_blind: bool,
    #[serde(default)]
    pub is_student: bool,
    #[serde(default)]
    pub is_disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<PersonIdentity>,
}

/// Computation-relevant facts for a spouse (in MFJ or MFS returns).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spouse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dob: Option<Date>,
    #[serde(default)]
    pub is_blind: bool,
    #[serde(default)]
    pub is_student: bool,
    #[serde(default)]
    pub is_disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<PersonIdentity>,
}

/// Computation-relevant facts for a dependent.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dob: Option<Date>,
    #[serde(default)]
    pub relationship: String,
    #[serde(default)]
    pub months_in_home: u8,
    #[serde(default)]
    pub is_student: bool,
    #[serde(default)]
    pub is_disabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<PersonIdentity>,
}

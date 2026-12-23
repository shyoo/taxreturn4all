//! Diagnostics, citations, and explanation structures.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl Citation {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            url: None,
        }
    }

    pub fn with_url(text: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            url: Some(url.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub message: String,
    pub ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub citation: Option<String>,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>, ids: Vec<String>, citation: Option<String>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            ids,
            citation,
        }
    }

    pub fn warning(message: impl Into<String>, ids: Vec<String>, citation: Option<String>) -> Self {
        Self {
            severity: Severity::Warning,
            message: message.into(),
            ids,
            citation,
        }
    }

    pub fn info(message: impl Into<String>, ids: Vec<String>, citation: Option<String>) -> Self {
        Self {
            severity: Severity::Info,
            message: message.into(),
            ids,
            citation,
        }
    }

    pub fn unsupported(
        message: impl Into<String>,
        ids: Vec<String>,
        citation: Option<String>,
    ) -> Self {
        Self {
            severity: Severity::Unsupported,
            message: message.into(),
            ids,
            citation,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplanationInput {
    pub id: String,
    pub label: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Explanation {
    pub id: String,
    pub label: String,
    pub value: Option<String>,
    pub formula: String,
    pub inputs: Vec<ExplanationInput>,
    pub citations: Vec<Citation>,
}

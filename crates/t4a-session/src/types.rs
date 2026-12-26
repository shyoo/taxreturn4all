//! API request and response shapes matching `docs/ENGINE_API.md`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use t4a_graph::{Citation, Diagnostic, ExplanationInput};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewReturnRequest {
    pub tax_year: u32,
    #[serde(default)]
    pub states: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenReturnRequest {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveReturnRequest {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passphrase: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnHandle {
    pub id: String,
    pub tax_year: u32,
    pub states: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<t4a_model::ResumeState>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetFactRequest {
    pub id: String,
    pub value: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddDocumentRequest {
    pub kind: String,
    #[serde(default = "default_owner")]
    pub owner: String,
    #[serde(default, rename = "data", alias = "boxes")]
    pub boxes: BTreeMap<String, String>,
}

fn default_owner() -> String {
    "taxpayer".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveDocumentRequest {
    pub doc_id: String,
}

/// `group` is a concrete path from `InterviewPage.groups[].group`, e.g. `us.schc.1.vehicle`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddGroupInstanceRequest {
    pub group: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveGroupInstanceRequest {
    pub group: String,
    pub index: usize,
}

/// Result of adding (`index` = the new entry) or removing (`index` = the removed entry).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupChange {
    pub group: String,
    pub index: usize,
    pub delta: Delta,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetInterviewRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetFormRequest {
    pub form: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ListJurisdictionsRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_year: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplainRequest {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPdfRequest {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportPdfResponse {
    pub pages: u32,
    pub forms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangedLine {
    pub id: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JurisdictionSummary {
    pub id: String,
    pub label: String,
    pub refund_or_owed: String,
    pub total_tax: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agi: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub jurisdictions: Vec<JurisdictionSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Delta {
    pub changed: Vec<ChangedLine>,
    pub summary: Summary,
    pub diagnostics_changed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormLineView {
    pub id: String,
    pub label: String,
    pub value: Option<String>,
    pub computed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormView {
    pub form: String,
    pub title: String,
    pub lines: Vec<FormLineView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplanationResponse {
    pub id: String,
    pub label: String,
    pub value: Option<String>,
    pub formula: String,
    pub inputs: Vec<ExplanationInput>,
    pub citations: Vec<Citation>,
}

pub type DiagnosticsResponse = Vec<Diagnostic>;

/// Source document boxes as decimal strings, for editing and reopening in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportFormPreview {
    pub jurisdiction: String,
    pub form: String,
    pub code: String,
    pub name: String,
    pub copies: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentView {
    pub id: String,
    pub kind: String,
    pub owner: String,
    pub data: BTreeMap<String, String>,
}

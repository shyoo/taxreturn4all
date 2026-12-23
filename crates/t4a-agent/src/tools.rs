//! Canonical AI assistant tool definitions and dispatcher shared by `t4a mcp` and `t4a tool`.
//!
//! All outputs are privacy-safe: SSNs, EINs, real names, street addresses, and `id.*` fields are
//! never emitted. `stage_intake` writes a validated draft file to the staging directory rather than
//! mutating the live return without human confirmation.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Value, json};
use t4a_session::Session;

use crate::privacy::{Pseudonymizer, strip_ssn_and_ein};
use crate::staged::{StagedIntake, intake_json_schema, validate_staged_intake};

#[derive(Debug, Clone, Serialize)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    #[serde(rename = "inputSchema")]
    pub input_schema: Value,
    #[serde(rename = "readOnlyHint")]
    pub read_only: bool,
}

#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct ToolError(pub String);

/// Execution context for tool calls.
pub struct ToolContext<'a> {
    pub session: Option<&'a Session>,
    pub staging_dir: PathBuf,
    pub pseudonymizer: Pseudonymizer,
}

impl<'a> ToolContext<'a> {
    pub fn new(session: Option<&'a Session>, staging_dir: PathBuf) -> Self {
        Self {
            session,
            staging_dir,
            pseudonymizer: Pseudonymizer::default(),
        }
    }

    pub fn with_pseudonymizer(mut self, pseudonymizer: Pseudonymizer) -> Self {
        self.pseudonymizer = pseudonymizer;
        self
    }
}

/// Returns the canonical list of assistant tools.
pub fn tool_definitions() -> Vec<ToolDef> {
    vec![
        ToolDef {
            name: "get_intake_schema",
            description: "Return the strict JSON Schema for StagedIntake drafts (W-2, 1099-INT/DIV/NEC/MISC/R/G/SA/K, SSA-1099, 5498-SA, 1098/1098-E/1098-T, W-2G, 1099-B, K-1, and 1095-A facts).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            read_only: true,
        },
        ToolDef {
            name: "validate_staged_intake",
            description: "Validate a candidate StagedIntake JSON payload against exact monetary rules, known input facts, and PII stripping rules without mutating the return.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "intake": {
                        "type": "object",
                        "description": "StagedIntake object matching get_intake_schema."
                    }
                },
                "required": ["intake"],
                "additionalProperties": false
            }),
            read_only: true,
        },
        ToolDef {
            name: "stage_intake",
            description: "Validate and write a sanitized StagedIntake draft JSON file to the local staging directory for human review before applying to the return.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "intake": {
                        "type": "object",
                        "description": "StagedIntake object matching get_intake_schema."
                    },
                    "name": {
                        "type": "string",
                        "description": "Optional draft filename prefix (alphanumeric/dash/underscore)."
                    }
                },
                "required": ["intake"],
                "additionalProperties": false
            }),
            read_only: false,
        },
        ToolDef {
            name: "get_return_summary",
            description: "Return a privacy-safe summary of the active tax return (tax year, states, jurisdiction totals, and document counts; never exposes SSNs, EINs, names, or addresses).",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            read_only: true,
        },
        ToolDef {
            name: "list_diagnostics",
            description: "List current rule diagnostics (errors, warnings, info, unsupported notices) on the active return, with PII redacted.",
            input_schema: json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
            read_only: true,
        },
        ToolDef {
            name: "explain_line",
            description: "Explain how a tax form line or fact was computed, including its formula, inputs, and statutory citations.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "line_id": {
                        "type": "string",
                        "description": "Line or fact identifier (for example us.f1040.l15)."
                    }
                },
                "required": ["line_id"],
                "additionalProperties": false
            }),
            read_only: true,
        },
    ]
}

fn require_session<'a>(ctx: &'a ToolContext<'_>) -> Result<&'a Session, ToolError> {
    ctx.session.ok_or_else(|| {
        ToolError("No active return is loaded. Pass --return <path.t4a> first.".into())
    })
}

fn mask_text(ctx: &ToolContext<'_>, text: &str) -> String {
    let masked = ctx.pseudonymizer.mask(text);
    let (clean, _) = strip_ssn_and_ein(&masked);
    clean
}

fn sanitize_name_prefix(raw: Option<&str>) -> String {
    let cleaned: String = raw
        .unwrap_or("draft")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    if cleaned.is_empty() {
        "draft".to_string()
    } else {
        cleaned
    }
}

/// Dispatches one canonical tool call and returns a JSON value.
pub fn call_tool(name: &str, args: &Value, ctx: &mut ToolContext<'_>) -> Result<Value, ToolError> {
    let obj = args
        .as_object()
        .ok_or_else(|| ToolError("tool arguments must be a JSON object".into()))?;

    match name {
        "get_intake_schema" => Ok(intake_json_schema()),
        "validate_staged_intake" => {
            let intake_val = obj
                .get("intake")
                .ok_or_else(|| ToolError("'intake' argument is required".into()))?;
            let intake: StagedIntake = serde_json::from_value(intake_val.clone())
                .map_err(|e| ToolError(format!("invalid StagedIntake payload: {e}")))?;
            let session = require_session(ctx)?;
            let report = validate_staged_intake(&intake, session);
            serde_json::to_value(report).map_err(|e| ToolError(e.to_string()))
        }
        "stage_intake" => {
            let intake_val = obj
                .get("intake")
                .ok_or_else(|| ToolError("'intake' argument is required".into()))?;
            let intake: StagedIntake = serde_json::from_value(intake_val.clone())
                .map_err(|e| ToolError(format!("invalid StagedIntake payload: {e}")))?;
            let session = require_session(ctx)?;
            let report = validate_staged_intake(&intake, session);
            if !report.valid {
                return Err(ToolError(format!(
                    "staged intake failed validation: {}",
                    serde_json::to_string(&report.issues).unwrap_or_default()
                )));
            }
            fs::create_dir_all(&ctx.staging_dir)
                .map_err(|e| ToolError(format!("failed to create staging dir: {e}")))?;
            let prefix = sanitize_name_prefix(obj.get("name").and_then(|v| v.as_str()));
            let mut idx = 0usize;
            let staged_path = loop {
                let candidate = ctx.staging_dir.join(format!("{prefix}-{idx}.staged.json"));
                if !candidate.exists() {
                    break candidate;
                }
                idx += 1;
            };
            let json_bytes = serde_json::to_vec_pretty(&report.sanitized)
                .map_err(|e| ToolError(e.to_string()))?;
            fs::write(&staged_path, json_bytes)
                .map_err(|e| ToolError(format!("failed to write staged file: {e}")))?;

            Ok(json!({
                "staged_path": staged_path.display().to_string(),
                "valid": report.valid,
                "documents_count": report.accepted_documents.len(),
                "facts_count": report.accepted_facts.len(),
                "warnings": report.warnings,
                "issues": report.issues,
            }))
        }
        "get_return_summary" => {
            let session = require_session(ctx)?;
            let handle = session.handle();
            let summary = session
                .get_summary()
                .map_err(|e| ToolError(e.to_string()))?;
            let docs = session.get_documents();
            let mut docs_by_kind: BTreeMap<String, usize> = BTreeMap::new();
            for doc in &docs {
                *docs_by_kind.entry(doc.kind.clone()).or_insert(0) += 1;
            }
            Ok(json!({
                "tax_year": handle.tax_year,
                "states": handle.states,
                "jurisdictions": summary.jurisdictions,
                "document_count": docs.len(),
                "documents_by_kind": docs_by_kind,
            }))
        }
        "list_diagnostics" => {
            let session = require_session(ctx)?;
            let diags = session
                .get_diagnostics()
                .map_err(|e| ToolError(e.to_string()))?;
            let safe: Vec<Value> = diags
                .into_iter()
                .map(|d| {
                    json!({
                        "severity": d.severity,
                        "message": mask_text(ctx, &d.message),
                        "ids": d.ids,
                        "citation": d.citation,
                    })
                })
                .collect();
            Ok(json!({ "diagnostics": safe }))
        }
        "explain_line" => {
            let session = require_session(ctx)?;
            let line_id = obj
                .get("line_id")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| ToolError("'line_id' string argument is required".into()))?;
            if line_id.starts_with("id.") {
                return Err(ToolError(
                    "identity fields (id.*) are private and cannot be read by AI tools".into(),
                ));
            }
            let exp = session
                .explain(line_id)
                .map_err(|e| ToolError(e.to_string()))?;
            let inputs: Vec<Value> = exp
                .inputs
                .into_iter()
                .filter(|i| !i.id.starts_with("id."))
                .map(|i| {
                    json!({
                        "id": i.id,
                        "label": mask_text(ctx, &i.label),
                        "value": i.value.map(|v| mask_text(ctx, &v)),
                    })
                })
                .collect();
            Ok(json!({
                "id": exp.id,
                "label": mask_text(ctx, &exp.label),
                "value": exp.value.map(|v| mask_text(ctx, &v)),
                "formula": exp.formula,
                "inputs": inputs,
                "citations": exp.citations,
            }))
        }
        other => Err(ToolError(format!("unknown tool: {other}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use t4a_session::{NewReturnRequest, SetFactRequest};

    static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_staging_dir(name: &str) -> PathBuf {
        let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("t4a-tools-test-{}-{n}-{name}", std::process::id()))
    }

    #[test]
    fn return_summary_and_explain_never_leak_identity_fields() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", json!("single")),
            ("id.taxpayer.first_name", json!("Alice")),
            ("id.taxpayer.ssn", json!("900-12-3456")), // pii-ok: synthetic test SSN
            ("us.w2.0.box1", json!("50000")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }

        let staging = temp_staging_dir("summary");
        let mut ctx = ToolContext::new(Some(&session), staging.clone());
        let summary = call_tool("get_return_summary", &json!({}), &mut ctx).unwrap();
        let serialized = serde_json::to_string(&summary).unwrap();
        assert!(!serialized.contains("Alice"));
        assert!(!serialized.contains("900-12-3456")); // pii-ok: synthetic SSN assertion
        assert!(!serialized.contains("id.taxpayer"));

        let id_err = call_tool(
            "explain_line",
            &json!({ "line_id": "id.taxpayer.ssn" }),
            &mut ctx,
        )
        .unwrap_err();
        assert!(id_err.to_string().contains("private"));

        let _ = fs::remove_dir_all(&staging);
    }

    #[test]
    fn stage_intake_writes_sanitized_draft_without_mutating_session() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        let staging = temp_staging_dir("stage");
        let mut ctx = ToolContext::new(Some(&session), staging.clone());

        let args = json!({
            "name": "w2-draft",
            "intake": {
                "schema_version": 1,
                "tax_year": 2025,
                "source_provider": "free:chatgpt",
                "documents": [{
                    "kind": "w2",
                    "owner": "taxpayer",
                    "boxes": { "1": "40000.00" }
                }],
                "facts": {}
            }
        });
        let res = call_tool("stage_intake", &args, &mut ctx).unwrap();
        let staged_path = res.get("staged_path").unwrap().as_str().unwrap();
        assert!(PathBuf::from(staged_path).exists());
        assert_eq!(session.get_documents().len(), 0);

        let _ = fs::remove_dir_all(&staging);
    }
}

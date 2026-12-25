//! Scenario loader for TOML fixtures following `docs/CONVENTIONS.md#scenario-files`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use t4a_graph::{Date, Graph, Value};
use t4a_money::Money;

use crate::document::{Document, populate_documents_graph_facts};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioMeta {
    pub id: String,
    pub tax_year: u32,
    #[serde(default)]
    pub jurisdictions: Vec<String>,
    #[serde(default)]
    pub provenance: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub notes: String,
    /// Form prefixes required by the source package, including informational attachments.
    #[serde(default)]
    pub required_forms: Vec<String>,
    /// Exact diagnostic IDs whose Unsupported severity is part of this oracle.
    #[serde(default)]
    pub expected_unsupported: Vec<String>,
    /// Source-package facts kept verbatim although no rule reads them yet. Each must stay
    /// unread; once a rule reads one, the entry is stale and the oracle fails.
    #[serde(default)]
    pub recorded_only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentEntry {
    pub kind: String,
    #[serde(default = "default_owner")]
    pub owner: String,
    #[serde(default)]
    pub boxes: BTreeMap<String, String>,
}

fn default_owner() -> String {
    "taxpayer".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scenario {
    pub meta: ScenarioMeta,
    #[serde(default)]
    pub facts: BTreeMap<String, toml::Value>,
    #[serde(default)]
    pub documents: Vec<DocumentEntry>,
    #[serde(default)]
    pub expected: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScenarioError {
    #[error("failed to read scenario file {0}: {1}")]
    Io(String, String),
    #[error("failed to parse TOML scenario: {0}")]
    Toml(String),
}

impl FromStr for Scenario {
    type Err = ScenarioError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        toml::from_str(s).map_err(|e| ScenarioError::Toml(e.to_string()))
    }
}

impl Scenario {
    pub fn from_toml_str(s: &str) -> Result<Self, ScenarioError> {
        s.parse()
    }

    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, ScenarioError> {
        let p = path.as_ref();
        let content = fs::read_to_string(p)
            .map_err(|e| ScenarioError::Io(p.display().to_string(), e.to_string()))?;
        content.parse()
    }

    /// Converts scenario facts and documents into a map of graph-ready `Value`s.
    pub fn to_graph_facts(&self) -> BTreeMap<String, Value> {
        // 1. Convert explicit [facts]
        let explicit_facts: BTreeMap<String, Value> = self
            .facts
            .iter()
            .map(|(key, val)| (key.clone(), toml_to_value(val)))
            .collect();

        // 2. Convert [[documents]] with TY2025/TY2026 Box 12 & employer_key projection
        let docs = self.to_documents();
        let mut facts = BTreeMap::new();
        let kind_counts =
            populate_documents_graph_facts(&docs, self.meta.tax_year, &explicit_facts, &mut facts);

        // Explicit [facts] take precedence over document-derived defaults.
        for (key, val) in explicit_facts {
            facts.insert(key, val);
        }

        // Record counts for each document kind
        for (kind, count) in kind_counts {
            facts.insert(format!("us.{kind}.count"), Value::Integer(count as i64));
        }

        facts
    }

    /// Returns converted documents as typed `Document` structs.
    pub fn to_documents(&self) -> Vec<Document> {
        let mut result = Vec::new();
        for (i, doc) in self.documents.iter().enumerate() {
            let mut d = Document::new(format!("doc-{}", i), doc.kind.clone(), doc.owner.clone());
            let is_w2 = doc.kind.eq_ignore_ascii_case("w2");
            for (box_key, box_val_str) in &doc.boxes {
                let value = if is_w2
                    && (box_key == "b"
                        || crate::document::parse_w2_box14_key(box_key)
                            .is_some_and(|(_, field)| matches!(field, "label" | "code")))
                {
                    Value::Text(box_val_str.trim().to_string())
                } else {
                    parse_string_to_value(box_val_str)
                };
                d = d.with_box(box_key.clone(), value);
            }
            result.push(d);
        }
        result
    }

    /// Populates an existing `Graph` with all facts from this scenario.
    pub fn populate_graph(&self, graph: &mut Graph) {
        let facts = self.to_graph_facts();
        let mut changed_inputs = Vec::new();
        let incremental = graph.is_evaluated();
        for (id, val) in facts {
            if !graph.values().contains_key(&id) {
                graph.register_input(id.clone(), id.clone());
            }
            if graph.set_input_deferred(id.clone(), val) && incremental {
                changed_inputs.push(id);
            }
        }
        if incremental {
            graph.propagate_inputs(&changed_inputs);
        } else {
            graph.recompute_all();
        }
    }
}

fn toml_to_value(v: &toml::Value) -> Value {
    match v {
        toml::Value::Boolean(b) => Value::Bool(*b),
        toml::Value::Integer(i) => Value::Integer(*i),
        toml::Value::String(s) => parse_string_to_value(s),
        toml::Value::Float(_) => {
            // Floats are denied in tax math; convert through string parsing if encountered in TOML
            let s = v.to_string();
            parse_string_to_value(&s)
        }
        _ => Value::Absent,
    }
}

fn parse_string_to_value(s: &str) -> Value {
    let trimmed = s.trim();

    // Check date YYYY-MM-DD
    if trimmed.len() == 10
        && trimmed.chars().nth(4) == Some('-')
        && trimmed.chars().nth(7) == Some('-')
    {
        if let Ok(d) = trimmed.parse::<Date>() {
            return Value::Date(d);
        }
    }

    // Check boolean
    if trimmed == "true" {
        return Value::Bool(true);
    }
    if trimmed == "false" {
        return Value::Bool(false);
    }

    // Check money
    if let Ok(m) = trimmed.parse::<Money>() {
        // The contract uses strings for money and TOML integers for counts.
        return Value::Money(m);
    }

    // Otherwise text / enum
    Value::Enum(trimmed.to_string())
}

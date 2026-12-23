//! Owner-facing data-entry sheet for a synthetic parity scenario (docs/CLEANROOM.md).
//!
//! The sheet restates the scenario in plain terms (situation, answers, and source documents
//! box by box) so the owner can enter it into the oracle by hand. It describes the taxpayer,
//! never the oracle's screens.

use t4a_graph::matches_pattern;
use t4a_model::{InterviewRegistry, QuestionDef, Scenario};

use crate::CliError;

/// Display name of a document kind: `w2` → `Form W-2`, `1099-int` → `Form 1099-INT`.
pub fn document_title(kind: &str) -> String {
    match kind {
        "w2" => "Form W-2".to_string(),
        other => format!("Form {}", other.to_uppercase()),
    }
}

fn question<'a>(interview: &'a InterviewRegistry, fact: &str) -> Option<&'a QuestionDef> {
    let questions = interview.questions();
    questions
        .iter()
        .find(|q| q.fact == fact)
        .or_else(|| questions.iter().find(|q| matches_pattern(&q.fact, fact)))
}

fn answer(q: Option<&QuestionDef>, value: &toml::Value) -> String {
    match value {
        toml::Value::Boolean(true) => "Yes".to_string(),
        toml::Value::Boolean(false) => "No".to_string(),
        toml::Value::String(s) => q
            .and_then(|q| q.choices.as_ref())
            .and_then(|choices| choices.iter().find(|c| &c.value == s))
            .map_or_else(|| s.clone(), |c| format!("{} (`{s}`)", c.label)),
        other => other.to_string(),
    }
}

/// Fills a pattern label's `*` with the 1-based instance number from the fact id, so
/// `person * dob` for `us.person.1.dob` reads `person 2 dob`.
fn label_for(q: &QuestionDef, fact: &str) -> String {
    if !q.label.contains('*') {
        return q.label.clone();
    }
    let mut label = q.label.clone();
    for (pattern, actual) in q.fact.split('.').zip(fact.split('.')) {
        if pattern == "*" {
            let shown = actual
                .parse::<usize>()
                .map_or_else(|_| actual.to_string(), |n| (n + 1).to_string());
            label = label.replacen('*', &shown, 1);
        }
    }
    label
}

/// Orders document boxes as printed: `1, 2, 2a, 10, 12a.code`, not `1, 10, 12a.code, 2`.
fn box_order(b: &str) -> (u32, String) {
    let digits: String = b.chars().take_while(char::is_ascii_digit).collect();
    (
        digits.parse().unwrap_or(u32::MAX),
        b[digits.len()..].to_string(),
    )
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

/// Renders the entry sheet for a scenario as Markdown.
pub fn entry_sheet(scenario: &Scenario) -> Result<String, CliError> {
    let (_, interview) = crate::register_rules(scenario)?;
    let state_reg = t4a_session::state_registry();
    let meta = &scenario.meta;
    let mut s = format!("# Entry sheet: {}\n\n", meta.id);
    let jurisdictions: Vec<String> = meta
        .jurisdictions
        .iter()
        .map(|j| match j.as_str() {
            "us" => "Federal".to_string(),
            code => state_reg
                .get(code, meta.tax_year)
                .map(|m| m.display_name().to_string())
                .unwrap_or_else(|| code.to_string()),
        })
        .collect();
    s.push_str(&format!(
        "Tax year {} · {}\n\n",
        meta.tax_year,
        jurisdictions.join(" + ")
    ));
    s.push_str(
        "> Synthetic return. Use a made-up name, address and SSN, and record them in an identity \
         file outside the repository (see fixtures/parity/README.md). Never e-file or mail this \
         return. Enter only what is below; where software asks something not listed here, choose \
         the answer that adds nothing (no, none, zero) and note it in the run record.\n\n",
    );
    if !meta.notes.is_empty() {
        s.push_str(&format!("## Situation\n\n{}\n\n", meta.notes));
    }

    let mut sections = vec![("us.".to_string(), "Federal answers".to_string())];
    for j in &meta.jurisdictions {
        if j != "us" {
            let title = if let Some(m) = state_reg.get(j, meta.tax_year) {
                format!("{} answers", m.display_name())
            } else {
                format!("{j} answers")
            };
            sections.push((format!("{j}."), title));
        }
    }

    let mut unlabeled = Vec::new();
    for (prefix, title) in sections {
        let facts: Vec<_> = scenario
            .facts
            .iter()
            .filter(|(id, _)| id.starts_with(&prefix))
            .collect();
        if facts.is_empty() {
            continue;
        }
        s.push_str(&format!(
            "## {title}\n\n| Question | Answer | Fact |\n|---|---|---|\n"
        ));
        for (id, value) in facts {
            let q = question(&interview, id);
            if q.is_none() {
                unlabeled.push(id.clone());
            }
            let label = q.map_or_else(
                || "(no interview question; see Situation)".to_string(),
                |q| label_for(q, id),
            );
            s.push_str(&format!(
                "| {} | {} | `{id}` |\n",
                cell(&label),
                cell(&answer(q, value))
            ));
        }
        s.push('\n');
    }

    if !scenario.documents.is_empty() {
        s.push_str(
            "## Documents\n\nEnter each document box by box. Boxes not listed are blank.\n\n",
        );
        for (i, doc) in scenario.documents.iter().enumerate() {
            s.push_str(&format!(
                "### {}. {} ({})\n\n| Box | Value |\n|---|---|\n",
                i + 1,
                document_title(&doc.kind),
                doc.owner
            ));
            let mut boxes: Vec<_> = doc.boxes.iter().collect();
            boxes.sort_by_key(|(b, _)| box_order(b));
            for (b, v) in boxes {
                s.push_str(&format!(
                    "| {} | {} |\n",
                    cell(&b.replace('.', " ")),
                    cell(v)
                ));
            }
            s.push('\n');
        }
    }

    s.push_str(&format!(
        "## After entering\n\n\
         1. Save the complete return, every form and schedule, as one PDF outside the repository.\n\
         2. Run `t4a parity fixtures/parity/{year}/{id}.toml --oracle <pdf> --identity <identity.toml> --out <report.md>`.\n\
         3. Keep comparison provenance privately, separate from source-derived answer keys.\n",
        year = meta.tax_year,
        id = meta.id
    ));
    if !unlabeled.is_empty() {
        s.push_str(&format!(
            "\n<!-- facts without an interview label: {} -->\n",
            unlabeled.join(", ")
        ));
    }
    Ok(s)
}

/// Renders the scenario's metadata, facts, documents, and optional fictitious identity as JSON
/// for synthetic scenario entry.
pub fn entry_sheet_json(
    scenario: &Scenario,
    identity: &std::collections::BTreeMap<String, String>,
) -> Result<String, CliError> {
    let _ = crate::register_rules(scenario)?;
    let out = serde_json::json!({
        "meta": &scenario.meta,
        "facts": &scenario.facts,
        "documents": &scenario.documents,
        "identity": identity,
    });
    serde_json::to_string_pretty(&out).map_err(|e| CliError::Graph(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    #[test]
    fn json_entry_sheet_includes_facts_documents_and_identity() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sc =
            Scenario::from_file(root.join("fixtures/parity/2025/parity-2025-p01-single-w2.toml"))
                .unwrap();
        let mut id = BTreeMap::new();
        id.insert("id.taxpayer.name".into(), "Pat Example".into());
        let raw = entry_sheet_json(&sc, &id).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["meta"]["id"], "parity-2025-p01-single-w2");
        assert_eq!(parsed["facts"]["us.filing_status"], "single");
        assert_eq!(parsed["documents"][0]["kind"], "w2");
        assert_eq!(parsed["identity"]["id.taxpayer.name"], "Pat Example");
    }
}

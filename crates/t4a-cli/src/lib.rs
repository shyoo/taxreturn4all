//! Library utilities for the `t4a` CLI tool.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use t4a_graph::{Diagnostic, Explanation, Graph, Severity, Value};
use t4a_model::{InterviewRegistry, Scenario, ScenarioError};
use t4a_money::Money;

pub mod entry_sheet;
pub mod fbar;
pub mod parity;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CliError {
    #[error("no implemented rule set for {jurisdiction} tax year {tax_year}")]
    UnsupportedJurisdiction { jurisdiction: String, tax_year: u32 },
    #[error("scenario error: {0}")]
    Scenario(#[from] ScenarioError),
    #[error("graph registration error: {0}")]
    Graph(String),
    #[error("line {0:?} not found in graph")]
    LineNotFound(String),
    #[error("check failed with {0} mismatch(es)")]
    CheckFailed(usize),
}

fn register_rules_arc(scenario: &Scenario) -> Result<(Graph, Arc<InterviewRegistry>), CliError> {
    if !scenario.meta.jurisdictions.iter().any(|j| j == "us") {
        return Err(CliError::UnsupportedJurisdiction {
            jurisdiction: "us".into(),
            tax_year: scenario.meta.tax_year,
        });
    }
    let states: Vec<String> = scenario
        .meta
        .jurisdictions
        .iter()
        .filter(|j| j.as_str() != "us")
        .cloned()
        .collect();
    t4a_session::cached_base_graph_and_interview_arc(scenario.meta.tax_year, &states).map_err(
        |err| match err {
            t4a_session::SessionError::UnsupportedJurisdiction {
                jurisdiction,
                tax_year,
            } => CliError::UnsupportedJurisdiction {
                jurisdiction,
                tax_year,
            },
            other => CliError::Graph(other.to_string()),
        },
    )
}

/// Registers the federal and state rules and interview for a scenario's year and jurisdictions.
pub fn register_rules(scenario: &Scenario) -> Result<(Graph, InterviewRegistry), CliError> {
    let (graph, interview) = register_rules_arc(scenario)?;
    Ok((graph, (*interview).clone()))
}

/// Runs a scenario file and returns the loaded scenario and evaluated graph.
pub fn run_scenario(
    path: impl AsRef<Path>,
) -> Result<(Scenario, Graph, Vec<Diagnostic>), CliError> {
    let scenario = Scenario::from_file(path)?;
    let (mut graph, interview) = register_rules_arc(&scenario)?;

    // 3. Populate facts and recompute
    for id in scenario.facts.keys() {
        if graph.derived_defs().contains_key(id) {
            return Err(CliError::Graph(format!(
                "{id} is a computed line, not an input fact"
            )));
        }
    }
    scenario.populate_graph(&mut graph);
    let mut diags = graph.get_diagnostics();
    // Facts for a form behind an expected boundary are read by no rule by design.
    let behind_boundary = |id: &str| {
        scenario
            .meta
            .expected_unsupported
            .iter()
            .any(|e| id.starts_with(&format!("{e}.")))
    };
    let facts = scenario.to_graph_facts();
    diags.extend(
        interview.unread_fact_errors(
            &graph,
            facts
                .keys()
                .filter(|id| !behind_boundary(id) && !scenario.meta.recorded_only.contains(id)),
        ),
    );
    for id in &scenario.meta.recorded_only {
        if !facts.contains_key(id) || interview.is_known_fact(&graph, id) {
            diags.push(Diagnostic::error(
                format!("recorded_only lists {id}, but it is not an unread fact"),
                vec![id.clone()],
                None,
            ));
        }
    }
    for form in &scenario.meta.required_forms {
        let prefix = format!("{form}.");
        if !graph
            .derived_defs()
            .keys()
            .any(|id| id.starts_with(&prefix))
        {
            diags.push(Diagnostic::unsupported(
                format!("Source package requires {form}; no rules registered for this form"),
                vec![form.clone()],
                Some(scenario.meta.source.clone()),
            ));
        }
    }

    Ok((scenario, graph, diags))
}

/// Matches specific unsupported boundaries while keeping errors and unexpected
/// unsupported diagnostics fatal. A vanished expected boundary also fails.
pub fn check_diagnostics(scenario: &Scenario, diagnostics: &[Diagnostic]) -> Vec<String> {
    let expected: std::collections::BTreeSet<_> =
        scenario.meta.expected_unsupported.iter().collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    for diagnostic in diagnostics {
        match diagnostic.severity {
            Severity::Error => failures.push(format!("[Error] {}", diagnostic.message)),
            Severity::Unsupported => {
                if diagnostic.ids.is_empty()
                    || diagnostic.ids.iter().any(|id| !expected.contains(id))
                {
                    failures.push(format!("[Unsupported] {}", diagnostic.message));
                }
                seen.extend(diagnostic.ids.iter());
            }
            Severity::Warning | Severity::Info => {}
        }
    }
    for id in expected.difference(&seen) {
        failures.push(format!(
            "Expected unsupported diagnostic for {id} was not emitted"
        ));
    }
    failures
}

/// Computes all derived lines for a scenario and returns them as a map.
pub fn compute_lines(graph: &Graph) -> BTreeMap<String, String> {
    let mut lines = BTreeMap::new();
    for id in graph.derived_defs().keys() {
        let val = graph.get_value(id);
        if let Some(s) = val.to_display_string() {
            lines.insert(id.clone(), s);
        }
    }
    lines
}

/// Checks computed lines against `[expected]` in the scenario.
/// Returns a list of mismatch descriptions.
pub fn check_expected(scenario: &Scenario, graph: &Graph) -> Vec<String> {
    let mut mismatches = Vec::new();

    for (line_id, expected_str) in &scenario.expected {
        let actual_val = graph.get_value(line_id);
        if !matches_expected(actual_val, expected_str) {
            let actual_str = actual_val
                .to_display_string()
                .unwrap_or_else(|| "<absent>".to_string());
            mismatches.push(format!(
                "{}: expected {:?}, got {:?}",
                line_id, expected_str, actual_str
            ));
        }
    }

    mismatches
}

fn matches_expected(val: &Value, expected: &str) -> bool {
    let exp_trimmed = expected.trim();

    if val.to_scenario_string().as_deref() == Some(exp_trimmed) {
        return true;
    }
    if val.to_display_string().as_deref() == Some(exp_trimmed) {
        return true;
    }
    if let (Some(actual_m), Ok(exp_m)) = (val.as_money(), exp_trimmed.parse::<Money>()) {
        if actual_m == exp_m {
            return true;
        }
    }
    if let (Some(actual_i), Ok(exp_i)) = (val.as_integer(), exp_trimmed.parse::<i64>()) {
        if actual_i == exp_i {
            return true;
        }
    }

    false
}

/// Explains a line in the evaluated graph.
pub fn explain_line(graph: &Graph, line_id: &str) -> Result<Explanation, CliError> {
    graph
        .explain(line_id)
        .ok_or_else(|| CliError::LineNotFound(line_id.to_string()))
}

//! Interview metadata and guided question flow.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use t4a_graph::{Diagnostic, Graph, Value};

use crate::repeat::{GroupCounts, RepeatGroup, RepeatGroupDef};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuestionKind {
    Money,
    Bool,
    Choice,
    Text,
    Date,
    Count,
    Document,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

impl Choice {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// A serialized question presented to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub fact: String,
    pub kind: QuestionKind,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choices: Option<Vec<Choice>>,
    pub value: Option<serde_json::Value>,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub citation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
    #[serde(default)]
    pub order: u32,
    #[serde(default)]
    pub advanced: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterviewPage {
    pub section: String,
    pub title: String,
    pub progress: Progress,
    pub questions: Vec<Question>,
    /// Repeatable lists in this section; their questions are not in `questions`.
    #[serde(default)]
    pub groups: Vec<RepeatGroup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev: Option<String>,
}

pub type ConditionFn = Arc<dyn Fn(&Graph) -> bool + Send + Sync>;

/// Metadata definition of an input question.
#[derive(Clone)]
pub struct QuestionDef {
    pub fact: String,
    pub kind: QuestionKind,
    pub section: String,
    pub label: String,
    pub help: Option<String>,
    pub choices: Option<Vec<Choice>>,
    pub required: bool,
    pub citation: Option<String>,
    pub condition: Option<ConditionFn>,
    pub stage: Option<String>,
    pub topic: Option<String>,
    pub order: u32,
    pub advanced: bool,
    pub min: Option<i64>,
    pub max: Option<i64>,
}

impl QuestionDef {
    pub fn new(
        fact: impl Into<String>,
        kind: QuestionKind,
        section: impl Into<String>,
        label: impl Into<String>,
    ) -> Self {
        Self {
            fact: fact.into(),
            kind,
            section: section.into(),
            label: label.into(),
            help: None,
            choices: None,
            required: false,
            citation: None,
            condition: None,
            stage: None,
            topic: None,
            order: 1000,
            advanced: false,
            min: None,
            max: None,
        }
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn with_choices(mut self, choices: Vec<Choice>) -> Self {
        self.choices = Some(choices);
        self
    }

    pub fn with_required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn with_citation(mut self, citation: impl Into<String>) -> Self {
        self.citation = Some(citation.into());
        self
    }

    pub fn with_condition(mut self, cond: impl Fn(&Graph) -> bool + Send + Sync + 'static) -> Self {
        self.condition = Some(Arc::new(cond));
        self
    }

    pub fn with_stage(mut self, stage: impl Into<String>) -> Self {
        self.stage = Some(stage.into());
        self
    }

    pub fn with_topic(mut self, topic: impl Into<String>) -> Self {
        self.topic = Some(topic.into());
        self
    }

    pub fn with_order(mut self, order: u32) -> Self {
        self.order = order;
        self
    }

    pub fn with_advanced(mut self, advanced: bool) -> Self {
        self.advanced = advanced;
        self
    }

    pub fn with_bounds(mut self, min: Option<i64>, max: Option<i64>) -> Self {
        self.min = min;
        self.max = max;
        self
    }
}

/// Canonical inclusive `(min, max)` bounds for integer `QuestionKind::Count` inputs when
/// explicit per-question bounds are not set on the `QuestionDef`.
pub fn default_count_bounds(fact: &str, label: &str) -> (Option<i64>, Option<i64>) {
    let fact_lower = fact.to_ascii_lowercase();
    let label_lower = label.to_ascii_lowercase();
    if fact_lower.ends_with("term_months")
        || (fact_lower.contains(".amort.") && fact_lower.ends_with(".months"))
    {
        return (Some(0), None);
    }
    if fact_lower.contains("month")
        || matches!(
            fact_lower.as_str(),
            "ny.it203.item_d2_2" | "ny.it203.item_d2_3" | "ny.it203.item_e_1" | "ny.it203.item_e_2"
        )
        || label_lower.contains("number of months")
        || label_lower.contains("how many months")
        || label_lower.contains("full months")
    {
        return (Some(0), Some(12));
    }
    if fact_lower.contains("days")
        || fact_lower.contains("nights_with_")
        || fact_lower.ends_with(".days")
    {
        return (Some(0), Some(366));
    }
    if fact_lower.ends_with(".age_dec31") || fact_lower == "age_dec31" {
        return (Some(0), Some(150));
    }
    (Some(0), None)
}

/// Returns true for unexpanded source-document wildcard templates (`us.w2.*`, `us.1099-div.*`,
/// etc.) that should stay registered for `asks()`/`is_known_fact()` validation but never render as
/// raw `*` controls in the guided interview.
pub fn is_document_wildcard(fact: &str) -> bool {
    fact.contains('*')
        && [
            "us.w2.",
            "us.1099-",
            "us.1098.",
            "us.1098-",
            "us.5498.",
            "us.5498-",
            "us.ssa-1099.",
            "us.w2g.",
        ]
        .iter()
        .any(|prefix| fact.starts_with(prefix))
}

/// Converts a dotted technical fact identifier into a readable sentence-case prompt when a more
/// specific plain-English label is not configured.
pub fn humanize_fact_label(id: &str) -> String {
    let trimmed = id
        .split_once('.')
        .and_then(|(prefix, rest)| {
            if prefix.len() == 2 && prefix.chars().all(|c| c.is_ascii_lowercase()) {
                Some(rest)
            } else {
                None
            }
        })
        .unwrap_or(id);
    let cleaned = trimmed.replace(['.', '_'], " ");
    let words: Vec<String> = cleaned
        .split_whitespace()
        .enumerate()
        .map(|(idx, word)| match word {
            "agi" => "AGI".into(),
            "magi" => "MAGI".into(),
            "hsa" => "HSA".into(),
            "ira" => "IRA".into(),
            "ss" => "Social Security".into(),
            "eic" => "EIC".into(),
            "eitc" => "EITC".into(),
            "ctc" => "Child Tax Credit".into(),
            "odc" => "Credit for Other Dependents".into(),
            "aotc" => "AOTC".into(),
            "llc" => "LLC".into(),
            "amt" => "AMT".into(),
            "niit" => "Net Investment Income Tax".into(),
            "qbi" | "qbid" => "Qualified Business Income deduction".into(),
            "fbar" => "FBAR".into(),
            "tin" => "TIN".into(),
            "ssn" => "SSN".into(),
            "itin" => "ITIN".into(),
            "ein" => "EIN".into(),
            "vin" => "VIN".into(),
            "mfj" => "Married Filing Jointly".into(),
            "mfs" => "Married Filing Separately".into(),
            "hoh" => "Head of Household".into(),
            "qss" => "Qualifying Surviving Spouse".into(),
            "ca" => "California".into(),
            "ny" => "New York".into(),
            "nyc" => "New York City".into(),
            "mctmt" => "MCTMT".into(),
            "scha" => "Schedule A".into(),
            "schb" => "Schedule B".into(),
            "schc" => "Schedule C".into(),
            "schd" => "Schedule D".into(),
            "sche" => "Schedule E".into(),
            "schca" => "Schedule CA".into(),
            "schcanr" => "Schedule CA (540NR)".into(),
            "dob" => "date of birth".into(),
            "fmv" => "fair market value".into(),
            other => {
                if idx == 0 {
                    let mut chars = other.chars();
                    match chars.next() {
                        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                        None => String::new(),
                    }
                } else {
                    other.to_string()
                }
            }
        })
        .collect();
    words.join(" ")
}

#[derive(Clone)]
pub struct SectionDef {
    pub id: String,
    pub title: String,
}

/// Registry of interview sections and question definitions.
#[derive(Clone, Default)]
pub struct InterviewRegistry {
    sections: Vec<SectionDef>,
    questions: Vec<QuestionDef>,
    groups: Vec<RepeatGroupDef>,
    question_index: BTreeMap<String, usize>,
    wildcard_facts: Vec<String>,
}

impl InterviewRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_section(&mut self, id: impl Into<String>, title: impl Into<String>) {
        self.sections.push(SectionDef {
            id: id.into(),
            title: title.into(),
        });
    }

    pub fn register_question(&mut self, q: QuestionDef) {
        if let Some(&idx) = self.question_index.get(&q.fact) {
            self.questions[idx] = q;
        } else {
            let idx = self.questions.len();
            self.question_index.insert(q.fact.clone(), idx);
            if q.fact.contains('*') {
                self.wildcard_facts.push(q.fact.clone());
            }
            self.questions.push(q);
        }
    }

    /// Replace an indexed template with actual inputs, including initially unanswered ones.
    /// The caller supplies the source-document count, so removed documents leave no controls.
    pub fn expand_question_instances(&mut self, pattern: &str, count: usize) {
        self.expand_many_question_instances(&[(pattern, count)]);
    }

    /// Replace multiple indexed templates in one pass and rebuild indexes once.
    pub fn expand_many_question_instances(&mut self, expansions: &[(&str, usize)]) {
        if expansions.is_empty() {
            return;
        }
        let targets: BTreeMap<&str, usize> = expansions.iter().copied().collect();
        if !targets
            .keys()
            .any(|pat| self.question_index.contains_key(*pat))
        {
            return;
        }

        let mut expanded = Vec::with_capacity(self.questions.len());
        for question in self.questions.drain(..) {
            if let Some(&count) = targets.get(question.fact.as_str()) {
                for index in 0..count {
                    let mut instance = question.clone();
                    instance.fact = question.fact.replacen('*', &index.to_string(), 1);
                    instance.label = question.label.replacen('*', &index.to_string(), 1);
                    expanded.push(instance);
                }
            } else {
                expanded.push(question);
            }
        }
        self.questions = expanded;

        self.question_index.clear();
        self.wildcard_facts.clear();
        for (idx, q) in self.questions.iter().enumerate() {
            self.question_index.insert(q.fact.clone(), idx);
            if q.fact.contains('*') {
                self.wildcard_facts.push(q.fact.clone());
            }
        }
    }

    pub fn questions(&self) -> &[QuestionDef] {
        &self.questions
    }

    pub fn questions_mut(&mut self) -> &mut [QuestionDef] {
        &mut self.questions
    }

    pub fn get_question_mut(&mut self, fact: &str) -> Option<&mut QuestionDef> {
        let idx = *self.question_index.get(fact)?;
        self.questions.get_mut(idx)
    }

    /// Keeps only questions matching `predicate` and rebuilds the lookup index.
    pub fn retain_questions(&mut self, mut predicate: impl FnMut(&QuestionDef) -> bool) {
        self.questions.retain(|q| predicate(q));
        self.question_index.clear();
        self.wildcard_facts.clear();
        for (idx, q) in self.questions.iter().enumerate() {
            self.question_index.insert(q.fact.clone(), idx);
            if q.fact.contains('*') {
                self.wildcard_facts.push(q.fact.clone());
            }
        }
    }

    /// Registers a repeatable group. A nested group's parent must already be registered
    /// and must itself be top-level.
    pub fn register_group(&mut self, group: RepeatGroupDef) {
        if let Some(parent) = &group.parent {
            assert!(
                self.groups
                    .iter()
                    .any(|g| &g.kind == parent && g.parent.is_none()),
                "repeat group {} needs top-level parent {parent}",
                group.kind
            );
        }
        self.groups.push(group);
    }

    pub fn groups(&self) -> &[RepeatGroupDef] {
        &self.groups
    }

    pub fn get_group_mut(&mut self, kind: &str) -> Option<&mut RepeatGroupDef> {
        self.groups.iter_mut().find(|g| g.kind == kind)
    }

    /// Whether `fact` is a registered choice question whose valid choices include `value`.
    pub fn is_choice_value(&self, fact: &str, value: &str) -> bool {
        let Some(&idx) = self.question_index.get(fact) else {
            return false;
        };
        let q = &self.questions[idx];
        q.kind == QuestionKind::Choice
            && q.choices
                .as_ref()
                .is_some_and(|cs| cs.iter().any(|c| c.value == value))
    }

    /// Whether `fact` is a registered free-text question (`QuestionKind::Text`), directly or via a wildcard template.
    pub fn is_text_question(&self, fact: &str) -> bool {
        if let Some(&idx) = self.question_index.get(fact) {
            return self.questions[idx].kind == QuestionKind::Text;
        }
        self.wildcard_facts.iter().any(|pat| {
            t4a_graph::matches_pattern(pat, fact)
                && self
                    .question_index
                    .get(pat)
                    .is_some_and(|&idx| self.questions[idx].kind == QuestionKind::Text)
        })
    }

    /// Whether some question collects `id`, directly or through a repeatable pattern.
    pub fn asks(&self, id: &str) -> bool {
        self.question_index.contains_key(id)
            || self
                .wildcard_facts
                .iter()
                .any(|pat| t4a_graph::matches_pattern(pat, id))
    }

    fn find_question(&self, fact: &str) -> Option<&QuestionDef> {
        if let Some(&idx) = self.question_index.get(fact) {
            return self.questions.get(idx);
        }
        self.questions
            .iter()
            .find(|q| q.fact.contains('*') && t4a_graph::matches_pattern(&q.fact, fact))
    }

    /// Inclusive `(min, max)` bounds for a `QuestionKind::Count` fact, if applicable.
    pub fn question_bounds(&self, fact: &str) -> Option<(Option<i64>, Option<i64>)> {
        let q = self.find_question(fact)?;
        if q.kind != QuestionKind::Count {
            return None;
        }
        let (def_min, def_max) = default_count_bounds(&q.fact, &q.label);
        Some((q.min.or(def_min), q.max.or(def_max)))
    }

    /// Validates an input value against any domain bounds defined for `fact`.
    pub fn validate_fact_value(&self, fact: &str, val: &Value) -> Result<(), String> {
        if let Value::Integer(n) = val
            && let Some((min, max)) = self.question_bounds(fact)
        {
            match (min, max) {
                (Some(lo), Some(hi)) if *n < lo || *n > hi => {
                    return Err(format!("{fact} must be between {lo} and {hi} (got {n})"));
                }
                (Some(lo), None) if *n < lo => {
                    return Err(format!("{fact} must be at least {lo} (got {n})"));
                }
                (None, Some(hi)) if *n > hi => {
                    return Err(format!("{fact} must be at most {hi} (got {n})"));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Whether a supplied fact can affect the return: some rule reads it, some question
    /// collects it, or it is an `id.*` identity field the paper-return exporter prints.
    /// Anything else is almost always a misspelled or retired id.
    pub fn is_known_fact(&self, graph: &Graph, id: &str) -> bool {
        id.starts_with("id.") || graph.reads(id) || self.asks(id)
    }

    /// One error per supplied fact that nothing reads, so a typo is never silently ignored.
    pub fn unread_fact_errors<'a>(
        &self,
        graph: &Graph,
        ids: impl IntoIterator<Item = &'a String>,
    ) -> Vec<Diagnostic> {
        ids.into_iter()
            .filter(|id| !self.is_known_fact(graph, id))
            .map(|id| {
                Diagnostic::error(
                    format!("No rule reads {id}, so it cannot change this return; check the name"),
                    vec![id.clone()],
                    None,
                )
            })
            .collect()
    }

    /// Page with group counts implied by the graph's facts alone.
    pub fn get_page(&self, section_id: Option<&str>, graph: &Graph) -> Option<InterviewPage> {
        let counts = self.active_groups(&GroupCounts::new(), graph);
        self.get_page_with_groups(section_id, graph, &counts)
    }

    /// Page for `section_id`. Questions owned by an instance that is not active are
    /// omitted and do not count toward progress; active ones are grouped per instance.
    pub fn get_page_with_groups(
        &self,
        section_id: Option<&str>,
        graph: &Graph,
        counts: &GroupCounts,
    ) -> Option<InterviewPage> {
        if self.sections.is_empty() {
            return None;
        }

        let current_idx = match section_id {
            Some(id) => self.sections.iter().position(|s| s.id == id).unwrap_or(0),
            None => 0,
        };

        let current_section = &self.sections[current_idx];
        let prev = if current_idx > 0 {
            Some(self.sections[current_idx - 1].id.clone())
        } else {
            None
        };
        let next = if current_idx + 1 < self.sections.len() {
            Some(self.sections[current_idx + 1].id.clone())
        } else {
            None
        };

        // Determine relevant questions in the current section
        let mut section_questions = Vec::new();
        let mut instance_questions = std::collections::BTreeMap::new();
        let mut done_count = 0;
        let mut total_count = 0;

        for q_def in &self.questions {
            if is_document_wildcard(&q_def.fact) {
                continue;
            }
            let Ok(instance) = self.question_instance(&q_def.fact, counts) else {
                continue;
            };
            // Check relevance condition
            let is_relevant = match &q_def.condition {
                Some(cond) => (cond)(graph),
                None => true,
            };

            if !is_relevant {
                continue;
            }

            let val = graph.get_value(&q_def.fact);
            let is_answered = !val.is_absent();

            total_count += 1;
            if is_answered {
                done_count += 1;
            }

            // Questions owned by a group live on that group's page, even when a
            // state module supplies them (for example a person's FTB 3532 days).
            let section = instance
                .as_ref()
                .and_then(|(path, _)| self.resolve_group(path).ok())
                .map_or(q_def.section.as_str(), |(def, _)| def.section.as_str());
            if section == current_section.id {
                let json_val = match val {
                    Value::Absent => None,
                    Value::Money(m) => Some(serde_json::Value::String(m.to_string())),
                    Value::Rate(r) => Some(serde_json::Value::String(r.to_string())),
                    Value::Bool(b) => Some(serde_json::Value::Bool(*b)),
                    Value::Integer(i) => Some(serde_json::json!(*i)),
                    Value::Date(d) => Some(serde_json::json!({ "date": d.to_string() })),
                    Value::Enum(s) | Value::Text(s) => Some(serde_json::Value::String(s.clone())),
                };

                let stage = q_def.stage.clone().or_else(|| {
                    if section != "federal" {
                        Some("state".to_string())
                    } else {
                        None
                    }
                });
                let topic = q_def.topic.clone().or_else(|| {
                    if section != "federal" {
                        Some(if q_def.fact.ends_with("residency") {
                            "state_residency".to_string()
                        } else {
                            "state_core".to_string()
                        })
                    } else {
                        None
                    }
                });

                let (min, max) = if q_def.kind == QuestionKind::Count {
                    let (def_min, def_max) = default_count_bounds(&q_def.fact, &q_def.label);
                    (q_def.min.or(def_min), q_def.max.or(def_max))
                } else {
                    (q_def.min, q_def.max)
                };

                let question = Question {
                    fact: q_def.fact.clone(),
                    kind: q_def.kind,
                    label: q_def.label.clone(),
                    help: q_def.help.clone(),
                    choices: q_def.choices.clone(),
                    value: json_val,
                    required: q_def.required,
                    citation: q_def.citation.clone(),
                    stage,
                    topic,
                    order: q_def.order,
                    advanced: q_def.advanced,
                    min,
                    max,
                };
                match instance {
                    Some(key) => instance_questions
                        .entry(key)
                        .or_insert_with(Vec::new)
                        .push(question),
                    None => section_questions.push(question),
                }
            }
        }
        section_questions.sort_by_key(|q| q.order);
        for questions in instance_questions.values_mut() {
            questions.sort_by_key(|q| q.order);
        }
        let groups = self.group_views(&current_section.id, counts, &mut instance_questions, graph);

        Some(InterviewPage {
            section: current_section.id.clone(),
            title: current_section.title.clone(),
            progress: Progress {
                done: done_count,
                total: total_count,
            },
            questions: section_questions,
            groups,
            next,
            prev,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_wildcards_excluded_from_page_while_known_for_validation() {
        let mut reg = InterviewRegistry::new();
        reg.add_section("federal", "Federal");
        reg.register_question(
            QuestionDef::new("us.w2.*.box1", QuestionKind::Money, "federal", "W-2 Box 1")
                .with_order(20),
        );
        reg.register_question(
            QuestionDef::new(
                "us.taxpayer.dob",
                QuestionKind::Date,
                "federal",
                "Date of birth",
            )
            .with_stage("personal")
            .with_topic("about_you")
            .with_order(5),
        );
        reg.register_question(
            QuestionDef::new(
                "us.filing_status",
                QuestionKind::Choice,
                "federal",
                "Status",
            )
            .with_stage("personal")
            .with_topic("filing_status")
            .with_order(10),
        );

        let graph = Graph::new();
        assert!(reg.asks("us.w2.0.box1"));
        assert!(reg.is_known_fact(&graph, "us.w2.0.box1"));

        let page = reg.get_page(Some("federal"), &graph).unwrap();
        assert_eq!(page.progress.total, 2);
        assert_eq!(
            page.questions
                .iter()
                .map(|q| q.fact.as_str())
                .collect::<Vec<_>>(),
            vec!["us.taxpayer.dob", "us.filing_status"]
        );
        assert_eq!(page.questions[0].stage.as_deref(), Some("personal"));
        assert_eq!(page.questions[0].topic.as_deref(), Some("about_you"));
    }

    #[test]
    fn state_questions_default_to_state_stage_and_residency_topic() {
        let mut reg = InterviewRegistry::new();
        reg.add_section("texas", "Texas");
        reg.register_question(QuestionDef::new(
            "tx.residency",
            QuestionKind::Choice,
            "texas",
            "Texas residency",
        ));
        reg.register_question(QuestionDef::new(
            "tx.other_flag",
            QuestionKind::Bool,
            "texas",
            "Other flag",
        ));
        let page = reg.get_page(Some("texas"), &Graph::new()).unwrap();
        assert_eq!(page.questions[0].stage.as_deref(), Some("state"));
        assert_eq!(page.questions[0].topic.as_deref(), Some("state_residency"));
        assert_eq!(page.questions[1].stage.as_deref(), Some("state"));
        assert_eq!(page.questions[1].topic.as_deref(), Some("state_core"));
    }

    #[test]
    fn humanize_fact_label_formats_acronyms_cleanly() {
        assert_eq!(
            humanize_fact_label("us.hsa.excess_contrib_prior_year"),
            "HSA excess contrib prior year"
        );
        assert_eq!(
            humanize_fact_label("ca.schcanr.l1a.ca_source"),
            "Schedule CA (540NR) l1a California source"
        );
    }

    #[test]
    fn count_questions_enforce_and_serialize_domain_bounds() {
        let mut reg = InterviewRegistry::new();
        reg.add_section("federal", "Federal");
        reg.register_question(QuestionDef::new(
            "us.person.*.months_lived_with_taxpayer",
            QuestionKind::Count,
            "federal",
            "How many months did they live with you in 2025?",
        ));
        reg.expand_question_instances("us.person.*.months_lived_with_taxpayer", 1);

        assert_eq!(
            reg.question_bounds("us.person.0.months_lived_with_taxpayer"),
            Some((Some(0), Some(12)))
        );
        assert!(
            reg.validate_fact_value(
                "us.person.0.months_lived_with_taxpayer",
                &Value::Integer(12)
            )
            .is_ok()
        );
        let err = reg
            .validate_fact_value(
                "us.person.0.months_lived_with_taxpayer",
                &Value::Integer(13),
            )
            .unwrap_err();
        assert!(err.contains("between 0 and 12"), "{err}");
        assert!(
            reg.validate_fact_value(
                "us.person.0.months_lived_with_taxpayer",
                &Value::Integer(-1)
            )
            .is_err()
        );

        let page = reg.get_page(Some("federal"), &Graph::new()).unwrap();
        assert_eq!(page.questions[0].min, Some(0));
        assert_eq!(page.questions[0].max, Some(12));

        reg.register_question(QuestionDef::new(
            "us.f4562.sche.0.amort.0.months",
            QuestionKind::Count,
            "federal",
            "Amortization period (months)",
        ));
        reg.register_question(QuestionDef::new(
            "us.f4562.sche.0.amort.0.current_year_months",
            QuestionKind::Count,
            "federal",
            "Months in current tax year",
        ));
        reg.register_question(QuestionDef::new(
            "us.scha.mortgage.points.0.term_months",
            QuestionKind::Count,
            "federal",
            "Loan term (months)",
        ));

        assert_eq!(
            reg.question_bounds("us.f4562.sche.0.amort.0.months"),
            Some((Some(0), None))
        );
        assert!(
            reg.validate_fact_value("us.f4562.sche.0.amort.0.months", &Value::Integer(180))
                .is_ok()
        );
        assert!(
            reg.validate_fact_value("us.f4562.sche.0.amort.0.months", &Value::Integer(-1))
                .is_err()
        );
        assert_eq!(
            reg.question_bounds("us.scha.mortgage.points.0.term_months"),
            Some((Some(0), None))
        );
        assert!(
            reg.validate_fact_value(
                "us.scha.mortgage.points.0.term_months",
                &Value::Integer(360)
            )
            .is_ok()
        );
        assert_eq!(
            reg.question_bounds("us.f4562.sche.0.amort.0.current_year_months"),
            Some((Some(0), Some(12)))
        );
        assert!(
            reg.validate_fact_value(
                "us.f4562.sche.0.amort.0.current_year_months",
                &Value::Integer(13)
            )
            .is_err()
        );
    }
}

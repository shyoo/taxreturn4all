//! Synthetic parity runs against an oracle printout (docs/CLEANROOM.md).
//!
//! The owner enters a synthetic `fixtures/parity/` scenario into commercial software by hand and
//! saves the printed return as a PDF. This module reads only official-form lines from that PDF
//! and compares them with our engine and with our own printed return, line by line.
//!
//! Ground rules, from the review of the earlier comparison tool
//! (research/PRIVATE-PARITY-TOOLING-REVIEW.md):
//! - A line matches only when the oracle's printed value equals ours. A scenario's `[expected]`
//!   table is never consulted.
//! - Any Error or Unsupported engine diagnostic makes the whole run not comparable: a line
//!   downstream of an unsupported path can look right by accident.
//! - The report is written only to a new file; an existing path (including either input) is
//!   never overwritten.
//! - Matching lines are reported as matching *compared* lines, with everything not compared
//!   listed. A match is never a claim that the return is complete or filing-ready.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io::Write;
use std::path::{Path, PathBuf};

use t4a_extract::{ExtractOutput, extract_file, is_inside_repo, readable_line_ids};
use t4a_graph::{Graph, Severity, Value};
use t4a_model::Scenario;
use t4a_money::Money;

/// Copies of one form page the comparison considers (Schedule C businesses, 8949 pages).
const READABLE_INSTANCES: u32 = 8;

#[derive(Debug, thiserror::Error)]
pub enum ParityError {
    #[error(
        "parity runs only on synthetic scenarios (meta.provenance \"synthetic\" or \"parity-oracle\"), found {0:?}"
    )]
    NotSynthetic(String),
    #[error("{0}")]
    Engine(#[from] crate::CliError),
    #[error("could not read the oracle PDF: {0}")]
    Oracle(String),
    #[error("identity file: {0}")]
    Identity(String),
    #[error("refusing to write the report inside a repository working tree")]
    ReportInRepo,
    #[error("refusing to overwrite an existing file; choose a new report path")]
    ReportExists,
    #[error("could not write the report: {0}")]
    ReportIo(String),
}

/// A value as it reads on a printed form. Blank, zero and an unchecked box read the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Printed {
    Blank,
    Amount(Money),
    Checked,
    Other(String),
}

impl Printed {
    pub fn from_extracted(raw: &str) -> Self {
        if raw == "true" {
            return Printed::Checked;
        }
        match raw.parse::<Money>() {
            Ok(m) if m.is_zero() => Printed::Blank,
            Ok(m) => Printed::Amount(m),
            Err(_) => Printed::Other(raw.to_string()),
        }
    }

    pub fn from_engine(value: &Value) -> Self {
        match value {
            Value::Absent | Value::Bool(false) => Printed::Blank,
            Value::Bool(true) => Printed::Checked,
            Value::Money(m) if m.is_zero() => Printed::Blank,
            Value::Money(m) => Printed::Amount(*m),
            Value::Integer(0) => Printed::Blank,
            Value::Integer(i) => Printed::Amount(Money::from_dollars(*i)),
            other => Printed::Other(other.to_display_string().unwrap_or_default()),
        }
    }

    fn is_blank(&self) -> bool {
        *self == Printed::Blank
    }
}

impl fmt::Display for Printed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Printed::Blank => f.write_str("blank"),
            Printed::Amount(m) if m.is_whole_dollars() => write!(f, "{}", m.cents() / 100),
            Printed::Amount(m) => write!(f, "{m}"),
            Printed::Checked => f.write_str("[x]"),
            Printed::Other(s) => f.write_str(s),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStatus {
    /// The oracle prints what we print.
    Match,
    /// The oracle prints a different value from ours.
    Differ,
    /// The oracle prints a value on a line our engine has no rule for.
    NoRule,
    /// The oracle agrees with our printout, but our printout disagrees with our engine:
    /// a defect in our PDF export, not a tax-rule question.
    Render,
}

impl fmt::Display for LineStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            LineStatus::Match => "match",
            LineStatus::Differ => "DIFFER",
            LineStatus::NoRule => "NO RULE",
            LineStatus::Render => "RENDER",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRow {
    pub id: String,
    pub form: String,
    /// `None`: no engine rule produces this line.
    pub engine: Option<Printed>,
    /// `None`: our printout was not produced, so the engine stands in for it.
    pub ours: Option<Printed>,
    pub oracle: Printed,
    pub status: LineStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The engine reported errors or unsupported paths; no line comparison is meaningful.
    NotComparable,
    Differences,
    /// Every compared line matches. Items under "Not compared" still need checking by eye.
    MatchOnComparedLines,
}

/// Our side of the comparison: either our own printout or the reason it is missing.
pub type OursSide = Result<(ExtractOutput, Vec<String>), String>;

#[derive(Debug, Clone)]
pub struct ParityReport {
    pub scenario_id: String,
    pub oracle_name: String,
    pub blockers: Vec<String>,
    pub ours_unavailable: Option<String>,
    pub oracle_pages_total: usize,
    pub oracle_pages_unread: usize,
    pub oracle_forms: BTreeMap<String, u32>,
    pub ours_forms: Option<BTreeMap<String, u32>>,
    /// Forms in our printout that the reader has no field map for.
    pub unreadable_forms: Vec<String>,
    pub rows: Vec<LineRow>,
}

/// Compares the three sides. `engine` holds every line the engine registers (absent values
/// included); `readable` maps each readable line id to its form.
pub fn compare(
    scenario_id: &str,
    oracle_name: &str,
    blockers: Vec<String>,
    engine: &BTreeMap<String, Value>,
    readable: &BTreeMap<String, String>,
    oracle: &ExtractOutput,
    ours: &OursSide,
) -> ParityReport {
    let (ours_out, ours_unavailable, unreadable_forms) = match ours {
        Ok((out, exported_forms)) => {
            let readable_forms: BTreeSet<_> = readable.values().collect();
            let unreadable = exported_forms
                .iter()
                .filter(|f| !readable_forms.contains(f))
                .cloned()
                .collect();
            (Some(out), None, unreadable)
        }
        Err(reason) => (None, Some(reason.clone()), Vec::new()),
    };

    // The engine computes worksheets for forms a return does not file (Schedule 1-A when no
    // deduction applies, for instance). Its lines count only on forms one side printed; which
    // forms are filed at all is compared at form level.
    let mut printed_forms: BTreeSet<&String> = oracle.per_form_page_counts.keys().collect();
    let mut ids: BTreeSet<&String> = oracle.values.keys().collect();
    if let Some(out) = ours_out {
        ids.extend(out.values.keys());
        printed_forms.extend(out.per_form_page_counts.keys());
    }
    ids.extend(
        engine
            .iter()
            .filter(|(id, v)| {
                readable.get(*id).is_some_and(|form| {
                    printed_forms.contains(form)
                        || (form == "f1040" && printed_forms.contains(&"f1040sr".to_string()))
                }) && !Printed::from_engine(v).is_blank()
            })
            .map(|(id, _)| id),
    );

    let mut rows = Vec::new();
    for id in ids {
        let printed = |out: &ExtractOutput| {
            out.values
                .get(id)
                .map_or(Printed::Blank, |v| Printed::from_extracted(v))
        };
        let engine_value = engine.get(id).map(Printed::from_engine);
        let ours_value = ours_out.map(printed);
        let oracle_value = printed(oracle);
        let reference = ours_value
            .clone()
            .or_else(|| engine_value.clone())
            .unwrap_or(Printed::Blank);
        let status = if oracle_value != reference {
            if engine_value.is_none() && ours_value.as_ref().is_none_or(Printed::is_blank) {
                LineStatus::NoRule
            } else {
                LineStatus::Differ
            }
        } else if ours_value.is_some() && engine_value.is_some() && ours_value != engine_value {
            LineStatus::Render
        } else {
            LineStatus::Match
        };
        let form = readable
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.split('.').nth(1).unwrap_or_default().to_string());
        rows.push(LineRow {
            id: id.clone(),
            form,
            engine: engine_value,
            ours: ours_value,
            oracle: oracle_value,
            status,
        });
    }

    ParityReport {
        scenario_id: scenario_id.to_string(),
        oracle_name: oracle_name.to_string(),
        blockers,
        ours_unavailable,
        oracle_pages_total: oracle.pages_total,
        oracle_pages_unread: oracle
            .pages_total
            .saturating_sub(oracle.pages_recognised + oracle.duplicate_pages_skipped),
        oracle_forms: oracle.per_form_page_counts.clone(),
        ours_forms: ours_out.map(|o| o.per_form_page_counts.clone()),
        unreadable_forms,
        rows,
    }
}

impl ParityReport {
    pub fn count(&self, status: LineStatus) -> usize {
        self.rows.iter().filter(|r| r.status == status).count()
    }

    fn form_matches(a: &str, b: &str) -> bool {
        a == b || (a == "f1040" && b == "f1040sr") || (a == "f1040sr" && b == "f1040")
    }

    /// Forms printed on only one side, as (form, side) pairs.
    pub fn form_differences(&self) -> Vec<(String, &'static str)> {
        let Some(ours) = &self.ours_forms else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for form in self.oracle_forms.keys() {
            if !ours.keys().any(|f| Self::form_matches(form, f)) {
                out.push((form.clone(), "oracle only"));
            }
        }
        for form in ours.keys() {
            if !self
                .oracle_forms
                .keys()
                .any(|f| Self::form_matches(form, f))
            {
                out.push((form.clone(), "ours only"));
            }
        }
        out
    }

    pub fn verdict(&self) -> Verdict {
        if !self.blockers.is_empty() {
            Verdict::NotComparable
        } else if self.rows.iter().any(|r| r.status != LineStatus::Match)
            || !self.form_differences().is_empty()
        {
            Verdict::Differences
        } else {
            Verdict::MatchOnComparedLines
        }
    }

    fn not_compared(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if self.oracle_pages_unread > 0 {
            notes.push(format!(
                "{} of {} oracle pages were not read: worksheets, statements, or forms the reader \
                 has no field map for. Check any official form among them by eye.",
                self.oracle_pages_unread, self.oracle_pages_total
            ));
        }
        if !self.unreadable_forms.is_empty() {
            notes.push(format!(
                "Our printout includes forms the reader cannot read, so they were not compared: {}.",
                self.unreadable_forms.join(", ")
            ));
        }
        if let Some(reason) = &self.ours_unavailable {
            notes.push(format!(
                "Our printout was not produced ({reason}); the oracle was compared with engine \
                 values instead, and form sets were not compared."
            ));
        }
        notes.push(
            "Identity, address, date and free-text fields are never read; only official form \
             line amounts and checkboxes are compared."
                .to_string(),
        );
        notes
    }

    fn verdict_line(&self) -> String {
        let compared = self.rows.len();
        match self.verdict() {
            Verdict::NotComparable => format!(
                "NOT COMPARABLE: the engine reported {} error/unsupported diagnostic(s).",
                self.blockers.len()
            ),
            Verdict::Differences => format!(
                "DIFFERENCES: {} differ, {} no rule, {} render, {} form-set difference(s); \
                 {} of {compared} compared lines match.",
                self.count(LineStatus::Differ),
                self.count(LineStatus::NoRule),
                self.count(LineStatus::Render),
                self.form_differences().len(),
                self.count(LineStatus::Match),
            ),
            Verdict::MatchOnComparedLines => format!(
                "MATCH ON COMPARED LINES: all {compared} compared lines match. This is not a claim \
                 of full parity; see \"Not compared\"."
            ),
        }
    }

    /// One-screen summary: verdict, blockers, form-set and line differences.
    pub fn summary(&self) -> String {
        let mut s = format!("{}: {}\n", self.scenario_id, self.verdict_line());
        for b in &self.blockers {
            s.push_str(&format!("  blocker: {b}\n"));
        }
        for (form, side) in self.form_differences() {
            s.push_str(&format!("  form {form}: {side}\n"));
        }
        for r in self.rows.iter().filter(|r| r.status != LineStatus::Match) {
            s.push_str(&format!(
                "  {:<8} {}: ours {} / oracle {}{}\n",
                r.status.to_string(),
                r.id,
                r.ours
                    .as_ref()
                    .or(r.engine.as_ref())
                    .map_or_else(|| "no rule".to_string(), ToString::to_string),
                r.oracle,
                match (&r.engine, &r.ours) {
                    (Some(e), Some(o)) if e != o => format!(" (engine {e})"),
                    _ => String::new(),
                }
            ));
        }
        for note in self.not_compared() {
            s.push_str(&format!("  not compared: {note}\n"));
        }
        s
    }

    pub fn to_markdown(&self) -> String {
        let cell = |p: &Option<Printed>, missing: &str| {
            p.as_ref()
                .map_or_else(|| missing.to_string(), ToString::to_string)
        };
        let mut s = format!("# Parity report: {}\n\n", self.scenario_id);
        s.push_str(&format!("Oracle printout: `{}`\n\n", self.oracle_name));
        s.push_str(&format!("**{}**\n\n", self.verdict_line()));
        s.push_str(
            "Disagreements are resolved from IRS/FTB sources, never by matching the oracle \
             (docs/CLEANROOM.md).\n\n",
        );
        if !self.blockers.is_empty() {
            s.push_str("## Engine diagnostics blocking comparison\n\n");
            for b in &self.blockers {
                s.push_str(&format!("- {b}\n"));
            }
            s.push('\n');
        }
        s.push_str("## Not compared\n\n");
        for note in self.not_compared() {
            s.push_str(&format!("- {note}\n"));
        }
        s.push_str("\n## Forms\n\n| Form | Oracle pages | Our pages |\n|---|---|---|\n");
        let mut forms: BTreeSet<&String> = self.oracle_forms.keys().collect();
        if let Some(ours) = &self.ours_forms {
            forms.extend(ours.keys());
        }
        for form in forms {
            let ours = self.ours_forms.as_ref().map_or("n/a".to_string(), |o| {
                o.get(form).copied().unwrap_or(0).to_string()
            });
            s.push_str(&format!(
                "| {form} | {} | {ours} |\n",
                self.oracle_forms.get(form).copied().unwrap_or(0)
            ));
        }
        s.push_str(
            "\n## Lines\n\n| Status | Line | Engine | Our PDF | Oracle |\n|---|---|---|---|---|\n",
        );
        let mut rows: Vec<&LineRow> = self.rows.iter().collect();
        rows.sort_by_key(|r| (r.status == LineStatus::Match, r.form.clone(), r.id.clone()));
        for r in rows {
            s.push_str(&format!(
                "| {} | `{}` | {} | {} | {} |\n",
                r.status,
                r.id,
                cell(&r.engine, "no rule"),
                cell(&r.ours, "n/a"),
                r.oracle
            ));
        }
        s
    }
}

/// Reads `"id.*" = "text"` entries: the fictitious identity typed into the oracle, so our
/// printout can include forms that require names and SSNs. Kept outside the repository.
pub fn load_identity(path: &Path) -> Result<BTreeMap<String, String>, ParityError> {
    let text = std::fs::read_to_string(path).map_err(|e| ParityError::Identity(e.to_string()))?;
    let table: toml::Table =
        toml::from_str(&text).map_err(|e| ParityError::Identity(e.to_string()))?;
    let mut out = BTreeMap::new();
    for (key, value) in table {
        let Some(value) = value.as_str() else {
            return Err(ParityError::Identity(format!("{key} must be a string")));
        };
        if !key.starts_with("id.") {
            return Err(ParityError::Identity(format!(
                "{key} is not an identity field (id.*); tax facts belong in the scenario"
            )));
        }
        out.insert(key, value.to_string());
    }
    Ok(out)
}

/// Official FTB Schedule CA (540) instructions leave Part II Lines 23–24 blank
/// when Line 22 is zero and leave Line 30 blank when neither return itemizes.
fn is_suppressed_schca_part2_line(graph: &Graph, id: &str) -> bool {
    match id {
        "ca.schca.s2.l23" | "ca.schca.s2.l24" => graph
            .get_value("ca.schca.s2.l22")
            .as_money()
            .unwrap_or(Money::ZERO)
            .is_zero(),
        "ca.schca.s2.l30" => {
            let status = graph
                .get_value("ca.filing_status")
                .as_str()
                .or_else(|| graph.get_value("us.filing_status").as_str())
                .unwrap_or("");
            let is_mfs = status.eq_ignore_ascii_case("mfs");
            let us_itemizes = graph
                .get_value("us.f1040.itemizes")
                .as_bool()
                .unwrap_or(false);
            let ca_l29 = graph
                .get_value("ca.schca.s2.l29")
                .as_money()
                .unwrap_or(Money::ZERO);
            let ca_std = graph
                .get_value("ca.standard_deduction")
                .as_money()
                .unwrap_or(Money::ZERO);
            let ca_spouse_itemizes = graph
                .get_value("ca.spouse.itemizes")
                .as_bool()
                .unwrap_or(false);
            let ca_itemizes = ca_l29 > ca_std || (is_mfs && ca_spouse_itemizes);
            let ca_l28 = graph
                .get_value("ca.schca.s2.l28")
                .as_money()
                .unwrap_or(Money::ZERO);
            !us_itemizes && !ca_itemizes && ca_l28.is_zero() && ca_l29.is_zero()
        }
        _ => false,
    }
}

/// Every line the engine registers that the reader can read, absent values included.
fn engine_lines(graph: &Graph, readable: &BTreeMap<String, String>) -> BTreeMap<String, Value> {
    readable
        .keys()
        .filter(|id| graph.derived_defs().contains_key(*id) || graph.values().contains_key(*id))
        .map(|id| {
            let value = if is_suppressed_schca_part2_line(graph, id) {
                Value::Absent
            } else {
                graph.get_value(id).clone()
            };
            (id.clone(), value)
        })
        .collect()
}

/// Loads a scenario into an app session and sets the fictitious identity through the session,
/// so all-digit identifiers stay text, as the app enters them.
pub fn session_with_identity(
    scenario: &Scenario,
    identity: &BTreeMap<String, String>,
) -> Result<t4a_session::Session, String> {
    let mut session = t4a_session::Session::new();
    session.load_scenario(scenario).map_err(|e| e.to_string())?;
    for i in 0..4 {
        let prefix = format!("us.person.{i}.");
        if scenario.facts.keys().any(|k| k.starts_with(&prefix)) {
            for (suffix, default) in [
                ("name.first", "Synthetic"),
                ("name.last", "Dependent"),
                ("ssn", "000000000"), /* pii-ok: synthetic test fixture fake ssn */
            ] {
                let key = format!("id.dependent.{i}.{suffix}");
                if !identity.contains_key(&key) {
                    session
                        .set_fact(t4a_session::SetFactRequest {
                            id: key.clone(),
                            value: Some(serde_json::Value::String(default.to_string())),
                        })
                        .map_err(|e| format!("identity field {key}: {e}"))?;
                }
            }
        }
    }
    let has_care = scenario.facts.keys().any(|k| k.starts_with("us.dcare."));
    let has_edu = scenario
        .facts
        .keys()
        .any(|k| k.starts_with("us.edu.student."));
    if has_care || has_edu {
        for (key, default) in [
            ("id.taxpayer.name.first", "Synthetic"),
            ("id.taxpayer.name.last", "Taxpayer"),
            (
                "id.taxpayer.ssn",
                "000000000", /* pii-ok: synthetic test fixture fake ssn */
            ),
        ] {
            if !identity.contains_key(key) {
                session
                    .set_fact(t4a_session::SetFactRequest {
                        id: key.to_string(),
                        value: Some(serde_json::Value::String(default.to_string())),
                    })
                    .map_err(|e| format!("identity field {key}: {e}"))?;
            }
        }
    }
    if has_care {
        for i in 0..3 {
            let p_prefix = format!("us.dcare.provider.{i}.");
            if scenario.facts.keys().any(|k| k.starts_with(&p_prefix)) {
                for (suffix, default) in [
                    ("name", "Synthetic Care Provider"),
                    ("address", "100 Synthetic Care Way"),
                    (
                        "tin",
                        "00-0000000", /* pii-ok: synthetic test fixture fake ein */
                    ),
                ] {
                    let key = format!("id.provider.{i}.{suffix}");
                    if !identity.contains_key(&key) {
                        session
                            .set_fact(t4a_session::SetFactRequest {
                                id: key.clone(),
                                value: Some(serde_json::Value::String(default.to_string())),
                            })
                            .map_err(|e| format!("identity field {key}: {e}"))?;
                    }
                }
            }
            let qp_prefix = format!("us.dcare.qp.{i}.");
            if scenario.facts.keys().any(|k| k.starts_with(&qp_prefix)) {
                for (suffix, default) in [
                    ("first", "Synthetic"),
                    ("last", "Careperson"),
                    ("ssn", "000000000"), /* pii-ok: synthetic test fixture fake ssn */
                ] {
                    let key = format!("id.careperson.{i}.{suffix}");
                    if !identity.contains_key(&key) {
                        session
                            .set_fact(t4a_session::SetFactRequest {
                                id: key.clone(),
                                value: Some(serde_json::Value::String(default.to_string())),
                            })
                            .map_err(|e| format!("identity field {key}: {e}"))?;
                    }
                }
            }
        }
    }
    if has_edu {
        for i in 0..5 {
            let s_prefix = format!("us.edu.student.{i}.");
            if scenario.facts.keys().any(|k| k.starts_with(&s_prefix)) {
                for (suffix, default) in [
                    ("name", "Synthetic Student"),
                    ("name.first", "Synthetic"),
                    ("name.last", "Student"),
                    ("ssn", "000000000"), /* pii-ok: synthetic test fixture fake ssn */
                ] {
                    let key = format!("id.edu.student.{i}.{suffix}");
                    if !identity.contains_key(&key) {
                        session
                            .set_fact(t4a_session::SetFactRequest {
                                id: key.clone(),
                                value: Some(serde_json::Value::String(default.to_string())),
                            })
                            .map_err(|e| format!("identity field {key}: {e}"))?;
                    }
                }
                for j in 0..2 {
                    let inst_prefix = format!("us.edu.student.{i}.institution.{j}.");
                    if j == 0 || scenario.facts.keys().any(|k| k.starts_with(&inst_prefix)) {
                        for (suffix, default) in [
                            ("name", "Synthetic University"),
                            ("address", "200 Synthetic College Ave"),
                            (
                                "ein",
                                "000000000", /* pii-ok: synthetic test fixture fake ein */
                            ),
                        ] {
                            let key = format!("id.edu.student.{i}.institution.{j}.{suffix}");
                            if !identity.contains_key(&key) {
                                session
                                    .set_fact(t4a_session::SetFactRequest {
                                        id: key.clone(),
                                        value: Some(serde_json::Value::String(default.to_string())),
                                    })
                                    .map_err(|e| format!("identity field {key}: {e}"))?;
                            }
                        }
                    }
                }
            }
        }
    }
    for (key, value) in identity {
        session
            .set_fact(t4a_session::SetFactRequest {
                id: key.clone(),
                value: Some(serde_json::Value::String(value.clone())),
            })
            .map_err(|e| format!("identity field {key}: {e}"))?;
    }
    Ok(session)
}

/// Prints our return through the same export the app uses, then reads it back.
fn our_printout(scenario: &Scenario, identity: &BTreeMap<String, String>) -> OursSide {
    let session = session_with_identity(scenario, identity)?;
    let path = std::env::temp_dir().join(format!(
        "t4a-parity-{}-{}.pdf",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    let exported = session.export_pdf(t4a_session::ExportPdfRequest {
        path: path.display().to_string(),
    });
    let result = exported
        .map_err(|e| e.to_string())
        .and_then(|resp| match extract_file(&path) {
            Ok(out) => Ok((out, resp.forms)),
            Err(e) => Err(format!("reading our printout failed: {e}")),
        });
    let _ = std::fs::remove_file(&path);
    result
}

/// Runs one synthetic scenario against an oracle printout.
pub fn run_parity(
    scenario_path: &Path,
    oracle_pdf: &Path,
    identity: Option<&Path>,
) -> Result<ParityReport, ParityError> {
    let (scenario, graph, diagnostics) = crate::run_scenario(scenario_path)?;
    let provenance = scenario.meta.provenance.as_str();
    if !matches!(provenance, "synthetic" | "parity-oracle") {
        return Err(ParityError::NotSynthetic(provenance.to_string()));
    }
    let identity = identity.map(load_identity).transpose()?.unwrap_or_default();
    let readable =
        readable_line_ids(READABLE_INSTANCES).map_err(|e| ParityError::Oracle(e.to_string()))?;
    let oracle = extract_file(oracle_pdf).map_err(|e| ParityError::Oracle(e.to_string()))?;
    let blockers = diagnostics
        .iter()
        .filter(|d| matches!(d.severity, Severity::Error | Severity::Unsupported))
        .map(|d| format!("[{:?}] {} {:?}", d.severity, d.message, d.ids))
        .collect();
    let ours = our_printout(&scenario, &identity);
    let oracle_name = oracle_pdf
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    Ok(compare(
        &scenario.meta.id,
        &oracle_name,
        blockers,
        &engine_lines(&graph, &readable),
        &readable,
        &oracle,
        &ours,
    ))
}

/// Writes the report to a new file outside any repository. Refusing existing paths means the
/// scenario, the oracle PDF or an earlier report can never be overwritten, whatever the alias.
pub fn write_report(report: &ParityReport, out: &Path) -> Result<PathBuf, ParityError> {
    if is_inside_repo(out) {
        return Err(ParityError::ReportInRepo);
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(out)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => ParityError::ReportExists,
            _ => ParityError::ReportIo(e.to_string()),
        })?;
    file.write_all(report.to_markdown().as_bytes())
        .map_err(|e| ParityError::ReportIo(e.to_string()))?;
    Ok(out.to_path_buf())
}

//! Engine session coordinating the graph, state modules, documents, and API commands.

use std::fs;
use std::path::Path;

use t4a_graph::{Diagnostic, Explanation, Graph, Value};
use t4a_model::{Document, GroupCounts, InterviewPage, InterviewRegistry, RepeatError, SaveFile};
use t4a_money::Money;
use t4a_state::{StateFormMeta, StateMeta, StateRegistry};

const FEDERAL_FORMS: &[(&str, &str)] = &[
    ("us.f1040", "Form 1040 — U.S. Individual Income Tax Return"),
    (
        "us.sch1",
        "Schedule 1 — Additional Income and Adjustments to Income",
    ),
    ("us.sch2", "Schedule 2 — Additional Taxes"),
    ("us.sch3", "Schedule 3 — Additional Credits and Payments"),
    ("us.scha", "Schedule A (Form 1040) — Itemized Deductions"),
    (
        "us.schb",
        "Schedule B (Form 1040) — Interest and Ordinary Dividends",
    ),
    (
        "us.schc",
        "Schedule C (Form 1040) — Profit or Loss From Business",
    ),
    (
        "us.schd",
        "Schedule D (Form 1040) — Capital Gains and Losses",
    ),
    (
        "us.sche",
        "Schedule E (Form 1040) — Supplemental Income and Loss",
    ),
    (
        "us.k1",
        "Schedule K-1 — Partner / Shareholder / Beneficiary Pass-Through Income",
    ),
    ("us.f8889", "Form 8889 — Health Savings Accounts (HSAs)"),
    ("us.f8606", "Form 8606 — Nondeductible IRAs"),
    ("us.f8959", "Form 8959 — Additional Medicare Tax"),
    ("us.f8960", "Form 8960 — Net Investment Income Tax"),
    ("us.f8582", "Form 8582 — Passive Activity Loss Limitations"),
    ("us.f4562", "Form 4562 — Depreciation and Amortization"),
    ("us.f8283", "Form 8283 — Noncash Charitable Contributions"),
    (
        "us.f8829",
        "Form 8829 — Expenses for Business Use of Your Home",
    ),
    (
        "us.schh",
        "Schedule H (Form 1040) — Household Employment Taxes",
    ),
    (
        "us.f5695",
        "Form 5695 — Carryforward of Residential Energy Credit",
    ),
    ("us.f4797", "Form 4797 — Sales of Business Property"),
    ("us.f8839", "Form 8839 — Qualified Adoption Expenses"),
    ("us.f461", "Form 461 — Limitation on Business Losses"),
    (
        "us.f8814",
        "Form 8814 — Parents' Election To Report Child's Interest and Dividends",
    ),
    (
        "us.f8995a",
        "Form 8995-A — Qualified Business Income Deduction",
    ),
    (
        "us.f8615",
        "Form 8615 — Tax for Certain Children Who Have Unearned Income",
    ),
    ("us.f2555", "Form 2555 — Foreign Earned Income"),
    ("us.f8962", "Form 8962 — Premium Tax Credit (PTC)"),
    ("us.f1116", "Form 1116 — Foreign Tax Credit"),
];

use crate::crypto::{self, CryptoError, SaveProtection};
use crate::types::{
    AddDocumentRequest, AddGroupInstanceRequest, ChangedLine, Delta, ExportPdfRequest,
    ExportPdfResponse, FormLineView, FormView, GetFormRequest, GetInterviewRequest, GroupChange,
    JurisdictionSummary, NewReturnRequest, OpenReturnRequest, RemoveDocumentRequest,
    RemoveGroupInstanceRequest, ReturnHandle, SaveReturnRequest, SetFactRequest, Summary,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    #[error("no implemented rule set for {jurisdiction} tax year {tax_year}")]
    UnsupportedJurisdiction { jurisdiction: String, tax_year: u32 },
    #[error("file error at {0}: {1}")]
    Io(String, String),
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("encryption error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("graph error: {0}")]
    Graph(String),
    #[error("form {0:?} not found")]
    FormNotFound(String),
    #[error("document {0:?} not found")]
    DocumentNotFound(String),
    #[error("line {0:?} not found")]
    LineNotFound(String),
    #[error("no rule reads {0:?}, so it cannot change this return")]
    UnknownFact(String),
    #[error("{0}")]
    RepeatGroup(#[from] RepeatError),
}

/// Active user session holding tax return state.
pub struct Session {
    handle: ReturnHandle,
    graph: Graph,
    save_file: SaveFile,
    state_registry: std::sync::Arc<StateRegistry>,
    interview_registry: std::sync::Arc<InterviewRegistry>,
    last_doc_expansion: (usize, usize),
    last_diagnostics: Vec<Diagnostic>,
    forms_root: Option<std::path::PathBuf>,
    forms_cache_dir: Option<std::path::PathBuf>,
    history_dir: Option<std::path::PathBuf>,
    return_key: String,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

impl Session {
    pub fn new() -> Self {
        let state_reg = crate::shared_state_registry();

        Self {
            handle: ReturnHandle {
                id: "return-0".to_string(),
                tax_year: 2025,
                states: Vec::new(),
                resume: None,
            },
            graph: Graph::new(),
            save_file: SaveFile::new(2025, vec!["us".to_string()]),
            state_registry: state_reg,
            interview_registry: std::sync::Arc::new(InterviewRegistry::new()),
            last_doc_expansion: (0, 0),
            last_diagnostics: Vec::new(),
            forms_root: None,
            forms_cache_dir: None,
            history_dir: None,
            return_key: crate::history::generate_return_key(),
        }
    }

    /// Initializes a brand new return.
    pub fn new_return(&mut self, req: NewReturnRequest) -> Result<ReturnHandle, SessionError> {
        self.return_key = crate::history::generate_return_key();
        let mut jurisdictions = vec!["us".to_string()];
        jurisdictions.extend(req.states.iter().cloned());

        self.handle = ReturnHandle {
            id: format!("return-{}", req.tax_year),
            tax_year: req.tax_year,
            states: req.states.clone(),
            resume: None,
        };

        self.save_file = SaveFile::new(req.tax_year, jurisdictions);
        self.init_graph_and_rules()?;
        self.last_diagnostics = self.diagnostics();

        Ok(self.handle.clone())
    }

    /// Opens an existing return file, decrypting if encrypted with a passphrase.
    pub fn open_return(&mut self, req: OpenReturnRequest) -> Result<ReturnHandle, SessionError> {
        let p = Path::new(&req.path);
        let raw_bytes =
            fs::read(p).map_err(|e| SessionError::Io(req.path.clone(), e.to_string()))?;
        let handle = self.open_return_bytes(&raw_bytes, req.passphrase.as_deref())?;
        self.return_key = crate::history::return_key_for_path(&req.path);
        Ok(handle)
    }

    /// Loads a return from serialized (and optionally encrypted) bytes in memory.
    pub fn open_return_bytes(
        &mut self,
        raw_bytes: &[u8],
        passphrase: Option<&str>,
    ) -> Result<ReturnHandle, SessionError> {
        let decrypted = crypto::CodecRegistry::default_registry().decode(raw_bytes, passphrase)?;

        let loaded: SaveFile = serde_json::from_slice(&decrypted)
            .map_err(|e| SessionError::Serialization(e.to_string()))?;

        let states: Vec<String> = loaded
            .jurisdictions
            .iter()
            .filter(|&j| j != "us")
            .cloned()
            .collect();

        let resume = loaded
            .metadata
            .as_ref()
            .and_then(|meta| meta.resume.clone());

        self.handle = ReturnHandle {
            id: format!("return-{}", loaded.tax_year),
            tax_year: loaded.tax_year,
            states,
            resume,
        };
        self.save_file = loaded;

        self.init_graph_and_rules()?;
        self.interview_registry
            .validate_stored(&self.save_file.groups)?;
        if let Some(id) = self
            .save_file
            .facts
            .keys()
            .find(|id| self.graph.derived_defs().contains_key(*id))
        {
            return Err(SessionError::Graph(format!(
                "{id} is a computed line, not an input fact"
            )));
        }
        self.save_file.populate_graph_incremental(&mut self.graph);
        self.last_diagnostics = self.diagnostics();

        Ok(self.handle.clone())
    }

    /// Updates the persisted navigation resume state on the active session and save file metadata.
    pub fn set_resume_state(&mut self, resume: Option<t4a_model::ResumeState>) {
        self.handle.resume = resume.clone();
        match resume {
            Some(next) => {
                let meta = self
                    .save_file
                    .metadata
                    .get_or_insert_with(t4a_model::SaveMetadata::default);
                meta.resume = Some(next);
            }
            None => {
                if let Some(meta) = self.save_file.metadata.as_mut() {
                    meta.resume = None;
                    if meta.title.is_none()
                        && meta.created_at.is_none()
                        && meta.updated_at.is_none()
                    {
                        self.save_file.metadata = None;
                    }
                }
            }
        }
    }

    /// Returns the persisted multi-year carryover and digital-assets context for this return.
    pub fn carryover_history(&self) -> Option<&t4a_model::CarryoverHistory> {
        self.save_file.carryover_history.as_ref()
    }

    /// Updates the persisted multi-year carryover and digital-assets context stored in `.t4a`.
    pub fn set_carryover_history(&mut self, history: Option<t4a_model::CarryoverHistory>) {
        self.save_file.carryover_history = history.filter(|h| !h.is_empty());
    }

    /// Read-only access to the underlying stored documents (used by PDF export and carryover extraction).
    pub fn stored_documents(&self) -> &[Document] {
        &self.save_file.documents
    }

    /// Saves the current return to disk, using app-envelope encryption by default or
    /// passphrase encryption when a non-empty passphrase is provided.
    pub fn save_return(&self, req: SaveReturnRequest) -> Result<(), SessionError> {
        let output_bytes = self.save_return_bytes(req.passphrase.as_deref())?;
        fs::write(&req.path, output_bytes)
            .map_err(|e| SessionError::Io(req.path.clone(), e.to_string()))?;
        Ok(())
    }

    /// Serializes and encrypts the current return in `T4A_ENC_02` format.
    pub fn save_return_bytes(&self, passphrase: Option<&str>) -> Result<Vec<u8>, SessionError> {
        let protection = match passphrase.filter(|s| !s.is_empty()) {
            Some(pw) => SaveProtection::Passphrase(pw.to_string()),
            None => SaveProtection::AppEncrypted,
        };
        self.save_return_bytes_with_protection(protection)
    }

    /// Serializes the current return using an explicit [`SaveProtection`] mode.
    pub fn save_return_bytes_with_protection(
        &self,
        protection: SaveProtection,
    ) -> Result<Vec<u8>, SessionError> {
        let json_bytes = self
            .save_file
            .to_json_bytes()
            .map_err(|e| SessionError::Serialization(e.to_string()))?;

        match protection {
            SaveProtection::AppEncrypted => Ok(crypto::encrypt_envelope_v2(&json_bytes, None)?),
            SaveProtection::Passphrase(pw) => {
                Ok(crypto::encrypt_envelope_v2(&json_bytes, Some(&pw))?)
            }
            SaveProtection::PlaintextJson => Ok(json_bytes),
        }
    }

    /// Mutates an input fact and returns the recompute delta.
    pub fn set_fact(&mut self, req: SetFactRequest) -> Result<Delta, SessionError> {
        if self.graph.derived_defs().contains_key(&req.id) {
            return Err(SessionError::Graph(format!(
                "{} is a computed line, not an input fact",
                req.id
            )));
        }
        if !self.interview_registry.is_known_fact(&self.graph, &req.id) {
            return Err(SessionError::UnknownFact(req.id));
        }
        // Identifiers are text, even when all characters are digits. Parsing them
        // as money would discard leading zeroes before filling split SSN/EIN fields.
        // Note: Idaho state facts also use the "id." prefix, so only facts not read
        // by any graph rule are forced to remain text.
        let val = if req.id.starts_with("id.") && !self.graph.reads(&req.id) {
            match req.value {
                None | Some(serde_json::Value::Null) => Value::Absent,
                Some(serde_json::Value::String(s)) => Value::Text(s),
                _ => return Err(SessionError::Graph("Identity fields require text".into())),
            }
        } else if let Some(serde_json::Value::String(ref s)) = req.value
            && self.interview_registry.is_choice_value(&req.id, s)
        {
            Value::Enum(s.clone())
        } else if let Some(serde_json::Value::String(ref s)) = req.value
            && self.interview_registry.is_text_question(&req.id)
        {
            Value::Text(s.clone())
        } else {
            parse_json_value_to_graph_value(req.value)
        };
        if !val.is_absent() {
            self.interview_registry
                .validate_fact_value(&req.id, &val)
                .map_err(SessionError::Graph)?;
            // A person's, student's, business's or vehicle's answers need that entry added first,
            // so no hidden instance can carry taxable inputs.
            let counts = self.group_counts();
            self.interview_registry
                .check_fact_active(&req.id, &counts)?;
            for (path, index) in self.interview_registry.owning_instances(&req.id) {
                let current = counts.get(&path).copied().unwrap_or(0);
                self.save_file.groups.insert(path, current.max(index + 1));
            }
        }

        self.graph.register_input(req.id.clone(), req.id.clone());
        let changed_ids = self.graph.set_value(req.id.clone(), val.clone());
        self.save_file.facts.insert(req.id, val);

        Ok(self.build_delta(changed_ids))
    }

    /// Validates and applies a batch of input facts atomically, running a single recompute.
    pub fn apply_facts(
        &mut self,
        facts: std::collections::BTreeMap<String, Value>,
    ) -> Result<Delta, SessionError> {
        let counts = self.group_counts();
        let mut group_updates = std::collections::BTreeMap::<String, usize>::new();
        for (id, val) in &facts {
            if self.graph.derived_defs().contains_key(id) {
                return Err(SessionError::Graph(format!(
                    "{id} is a computed line, not an input fact"
                )));
            }
            if !self.interview_registry.is_known_fact(&self.graph, id) {
                return Err(SessionError::UnknownFact(id.clone()));
            }
            if !val.is_absent() {
                self.interview_registry
                    .validate_fact_value(id, val)
                    .map_err(SessionError::Graph)?;
                self.interview_registry.check_fact_active(id, &counts)?;
                for (path, index) in self.interview_registry.owning_instances(id) {
                    let current = group_updates
                        .get(&path)
                        .copied()
                        .unwrap_or_else(|| counts.get(&path).copied().unwrap_or(0));
                    group_updates.insert(path, current.max(index + 1));
                }
            }
        }

        for (path, count) in group_updates {
            self.save_file.groups.insert(path, count);
        }
        let mut changed_ids = Vec::with_capacity(facts.len());
        for (id, val) in facts {
            self.graph.register_input(id.clone(), id.clone());
            if self.graph.set_input_deferred(id.clone(), val.clone()) {
                changed_ids.push(id.clone());
            }
            self.save_file.facts.insert(id, val);
        }
        if self.graph.is_evaluated() {
            changed_ids = self.graph.propagate_inputs(&changed_ids);
        } else {
            changed_ids.extend(self.graph.recompute_all());
        }
        changed_ids.sort();
        changed_ids.dedup();
        Ok(self.build_delta(changed_ids))
    }

    /// Adds a source document and updates the graph.
    pub fn add_document(&mut self, req: AddDocumentRequest) -> Result<Delta, SessionError> {
        let doc_id = (0..)
            .map(|n| format!("doc-{n}"))
            .find(|id| !self.save_file.documents.iter().any(|doc| &doc.id == id))
            .ok_or_else(|| SessionError::Graph("document identifiers exhausted".into()))?;
        let mut doc = Document::new(doc_id, req.kind, req.owner);

        let doc_kind = doc.kind.clone();
        for (k, v) in req.boxes {
            if !v.trim().is_empty() {
                let value = t4a_model::document::parse_doc_box_value(&doc_kind, &k, &v);
                doc = doc.with_box(k, value);
            }
        }

        let mut old_doc_facts = std::collections::BTreeMap::new();
        let old_counts = t4a_model::document::populate_documents_graph_facts(
            &self.save_file.documents,
            self.save_file.tax_year,
            &self.save_file.facts,
            &mut old_doc_facts,
        );

        let needs_expansion_refresh =
            doc.kind.eq_ignore_ascii_case("1099-nec") || doc.kind.eq_ignore_ascii_case("1099-k");
        self.save_file.documents.push(doc);

        if needs_expansion_refresh {
            let nec_count = self
                .save_file
                .documents
                .iter()
                .filter(|d| d.kind.eq_ignore_ascii_case("1099-nec"))
                .count();
            let k_count = self
                .save_file
                .documents
                .iter()
                .filter(|d| d.kind.eq_ignore_ascii_case("1099-k"))
                .count();
            if (nec_count, k_count) != self.last_doc_expansion {
                if std::sync::Arc::ptr_eq(&self.state_registry, &crate::shared_state_registry()) {
                    let base =
                        crate::cached_session_interview(self.handle.tax_year, &self.handle.states)?;
                    let mut expanded = (*base).clone();
                    expanded.expand_many_question_instances(&[
                        ("us.1099-nec.*.schc", nec_count),
                        ("us.1099-k.*.schc", k_count),
                    ]);
                    self.interview_registry = std::sync::Arc::new(expanded);
                    self.last_doc_expansion = (nec_count, k_count);
                } else {
                    return self.reload_and_recompute_all();
                }
            }
        }

        self.sync_documents_incremental(old_doc_facts, old_counts)
    }

    /// Lists persisted source document boxes for the editor.
    pub fn get_documents(&self) -> Vec<crate::DocumentView> {
        let mut kind_counts: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        self.save_file
            .documents
            .iter()
            .map(|doc| {
                let kind_lower = doc.kind.to_ascii_lowercase();
                let idx = *kind_counts.entry(kind_lower.clone()).or_insert(0);
                kind_counts.insert(kind_lower.clone(), idx + 1);

                let mut data: std::collections::BTreeMap<String, String> = doc
                    .boxes
                    .iter()
                    .filter_map(|(key, value)| {
                        t4a_model::document::normalize_doc_box_value(&doc.kind, key, value)
                            .to_display_string()
                            .map(|value| (key.clone(), value))
                    })
                    .collect();

                if matches!(kind_lower.as_str(), "1099-div" | "1099-int") {
                    for key in t4a_model::document::DIRECT_STATEMENT_FOREIGN_TAX_KEYS {
                        if data.contains_key(key) {
                            continue;
                        }
                        let fact_id = format!("us.{kind_lower}.{idx}.{key}");
                        if let Some(display) = self
                            .save_file
                            .facts
                            .get(&fact_id)
                            .and_then(|v| v.to_display_string())
                        {
                            data.insert(key.to_string(), display);
                        }
                    }
                }

                crate::DocumentView {
                    id: doc.id.clone(),
                    kind: doc.kind.clone(),
                    owner: doc.owner.clone(),
                    data,
                }
            })
            .collect()
    }

    /// Replaces boxes and optionally updates the document owner (`taxpayer`, `spouse`, or `joint`),
    /// then recomputes the tax graph.
    pub fn update_document_with_owner(
        &mut self,
        id: &str,
        data: std::collections::BTreeMap<String, String>,
        owner: Option<String>,
    ) -> Result<Delta, SessionError> {
        self.update_document_inner(id, data, owner)
    }

    /// Replaces boxes while preserving the document identity and owner.
    pub fn update_document(
        &mut self,
        id: &str,
        data: std::collections::BTreeMap<String, String>,
    ) -> Result<Delta, SessionError> {
        self.update_document_with_owner(id, data, None)
    }

    fn update_document_inner(
        &mut self,
        id: &str,
        data: std::collections::BTreeMap<String, String>,
        owner: Option<String>,
    ) -> Result<Delta, SessionError> {
        let normalized_owner = match owner {
            Some(raw) => {
                let norm = raw.trim().to_ascii_lowercase();
                if norm.is_empty() {
                    None
                } else if matches!(norm.as_str(), "taxpayer" | "spouse" | "joint") {
                    Some(norm)
                } else {
                    return Err(SessionError::Graph(format!(
                        "invalid document owner {raw:?} (expected taxpayer, spouse, or joint)"
                    )));
                }
            }
            None => None,
        };
        let pos = self
            .save_file
            .documents
            .iter()
            .position(|doc| doc.id == id)
            .ok_or_else(|| SessionError::DocumentNotFound(id.into()))?;

        let mut old_doc_facts = std::collections::BTreeMap::new();
        let old_counts = t4a_model::document::populate_documents_graph_facts(
            &self.save_file.documents,
            self.save_file.tax_year,
            &self.save_file.facts,
            &mut old_doc_facts,
        );

        let doc_kind_lower = self.save_file.documents[pos].kind.to_ascii_lowercase();
        let doc_idx = self.save_file.documents[..pos]
            .iter()
            .filter(|d| d.kind.eq_ignore_ascii_case(&doc_kind_lower))
            .count();

        let mut cleared_shadow_facts = false;
        if matches!(doc_kind_lower.as_str(), "1099-div" | "1099-int") {
            for key in t4a_model::document::DIRECT_STATEMENT_FOREIGN_TAX_KEYS {
                let fact_id = format!("us.{doc_kind_lower}.{doc_idx}.{key}");
                if self.save_file.facts.remove(&fact_id).is_some() {
                    cleared_shadow_facts = true;
                }
            }
        }

        let doc = &mut self.save_file.documents[pos];
        if let Some(next_owner) = normalized_owner {
            doc.owner = next_owner;
        }
        let doc_kind = doc.kind.clone();
        doc.boxes = data
            .into_iter()
            .filter(|(_, value)| !value.trim().is_empty())
            .map(|(key, value)| {
                let parsed = t4a_model::document::parse_doc_box_value(&doc_kind, &key, &value);
                (key, parsed)
            })
            .collect();
        if cleared_shadow_facts {
            self.reload_and_recompute_all()
        } else {
            self.sync_documents_incremental(old_doc_facts, old_counts)
        }
    }

    /// Removes a document by id and updates the graph.
    pub fn remove_document(&mut self, req: RemoveDocumentRequest) -> Result<Delta, SessionError> {
        let position = self
            .save_file
            .documents
            .iter()
            .position(|d| d.id == req.doc_id)
            .ok_or_else(|| SessionError::DocumentNotFound(req.doc_id.clone()))?;
        let kind = self.save_file.documents[position].kind.to_ascii_lowercase();
        // Facts entered against a document (`us.1099-nec.<n>.schc`) follow its position
        // among documents of the same kind, so later documents keep their own answers.
        // Multi-line Form 1099-B documents expand to multiple sequential `us.1099-b.<idx>.*` lots.
        let (index, lot_count) = if kind == "1099-b" {
            let start: usize = self.save_file.documents[..position]
                .iter()
                .filter(|d| d.kind.eq_ignore_ascii_case("1099-b"))
                .map(t4a_model::document::count_1099b_lots)
                .sum();
            let count = t4a_model::document::count_1099b_lots(&self.save_file.documents[position]);
            (start, count)
        } else {
            let start = self.save_file.documents[..position]
                .iter()
                .filter(|d| d.kind.eq_ignore_ascii_case(&kind))
                .count();
            (start, 1)
        };
        self.save_file.documents.remove(position);
        for _ in 0..lot_count {
            t4a_model::remove_indexed_facts(
                &mut self.save_file.facts,
                &format!("us.{kind}.{{i}}."),
                index,
            );
        }

        self.reload_and_recompute_all()
    }

    /// Returns interview page for a given section.
    pub fn get_interview(&self, req: GetInterviewRequest) -> Result<InterviewPage, SessionError> {
        self.interview_registry
            .get_page_with_groups(req.section.as_deref(), &self.graph, &self.group_counts())
            .ok_or_else(|| SessionError::FormNotFound("interview".to_string()))
    }

    /// Adds an empty student, business or vehicle at the end of a repeatable group.
    pub fn add_group_instance(
        &mut self,
        req: AddGroupInstanceRequest,
    ) -> Result<GroupChange, SessionError> {
        let index = self.interview_registry.add_instance(
            &req.group,
            &mut self.save_file.groups,
            &self.graph,
        )?;
        Ok(GroupChange {
            group: req.group,
            index,
            delta: self.reload_and_recompute_all()?,
        })
    }

    /// Removes one instance with all of its answers and nested entries; later
    /// instances move down one index, and so do documents assigned to them.
    pub fn remove_group_instance(
        &mut self,
        req: RemoveGroupInstanceRequest,
    ) -> Result<GroupChange, SessionError> {
        self.interview_registry.remove_instance(
            &req.group,
            req.index,
            &mut self.save_file.facts,
            &mut self.save_file.groups,
            &self.graph,
        )?;
        if req.group == "us.rental.property"
            && let Some(ref mut hist) = self.save_file.carryover_history
        {
            hist.rental_assets
                .retain(|entry| entry.property_index != req.index);
            for entry in &mut hist.rental_assets {
                if entry.property_index > req.index {
                    entry.property_index -= 1;
                }
            }
            if hist.is_empty() {
                self.save_file.carryover_history = None;
            }
        }
        Ok(GroupChange {
            group: req.group,
            index: req.index,
            delta: self.reload_and_recompute_all()?,
        })
    }

    /// Active instance counts of every repeatable group.
    pub fn group_counts(&self) -> GroupCounts {
        self.interview_registry
            .active_groups(&self.save_file.groups, &self.graph)
    }

    /// Lists all state/territory jurisdictions registered for `tax_year`, sorted by display name.
    pub fn list_jurisdictions(&self, tax_year: u32) -> Vec<StateMeta> {
        self.state_registry.available_state_meta(tax_year)
    }

    /// Lists available forms for the active return: Federal forms registered in the active
    /// year's graph followed by active states' forms.
    pub fn list_forms(&self) -> Vec<StateFormMeta> {
        let mut out: Vec<StateFormMeta> = FEDERAL_FORMS
            .iter()
            .filter(|&&(id, _)| {
                let prefix = format!("{id}.");
                self.graph
                    .derived_defs()
                    .keys()
                    .any(|k| k.starts_with(&prefix))
            })
            .map(|&(id, label)| StateFormMeta::new(id, label))
            .collect();
        for state_code in &self.handle.states {
            if let Some(state_mod) = self.state_registry.get(state_code, self.handle.tax_year) {
                out.extend(state_mod.forms());
            }
        }
        out
    }

    /// Returns lines for a form view.
    pub fn get_form(&self, req: GetFormRequest) -> Result<FormView, SessionError> {
        let (prefixes, exact_ids) = form_line_selectors(&req.form);
        let matches_form =
            |id: &str| prefixes.iter().any(|p| id.starts_with(p)) || exact_ids.contains(&id);
        let mut lines = Vec::new();

        // 1. Inputs belonging to this form
        for (id, val) in self.graph.values() {
            if matches_form(id) && !self.graph.derived_defs().contains_key(id) {
                let raw_label = self.graph.get_label(id).unwrap_or(id.as_str());
                let label = crate::form_descriptions::enrich_form_line_label(id, raw_label);
                lines.push(FormLineView {
                    id: id.clone(),
                    label,
                    value: val.to_display_string(),
                    computed: false,
                });
            }
        }

        // 2. Derived lines belonging to this form
        for (id, def) in self.graph.derived_defs() {
            if matches_form(id) {
                let val = self.graph.get_value(id);
                let label = crate::form_descriptions::enrich_form_line_label(id, &def.label);
                lines.push(FormLineView {
                    id: id.clone(),
                    label,
                    value: val.to_display_string(),
                    computed: true,
                });
            }
        }

        if lines.is_empty() {
            return Err(SessionError::FormNotFound(req.form));
        }

        lines.sort_by(|a, b| a.id.cmp(&b.id));

        Ok(FormView {
            form: req.form.clone(),
            title: self.resolve_form_title(&req.form),
            lines,
        })
    }

    fn resolve_form_title(&self, form: &str) -> String {
        if let Some(&(_, label)) = FEDERAL_FORMS.iter().find(|&&(id, _)| id == form) {
            return label.to_string();
        }
        let lookup_id = match form {
            "ca.ftb3801" => "ca.f3801",
            "ca.ftb3885a" => "ca.f3885a",
            other => other,
        };
        for state_code in &self.handle.states {
            if let Some(state_mod) = self.state_registry.get(state_code, self.handle.tax_year)
                && let Some(meta) = state_mod.forms().into_iter().find(|f| f.id == lookup_id)
            {
                return meta.label;
            }
        }
        format!("Form {form}")
    }

    /// Explains a line or fact.
    pub fn explain(&self, line_id: &str) -> Result<Explanation, SessionError> {
        self.graph
            .explain(line_id)
            .ok_or_else(|| SessionError::LineNotFound(line_id.to_string()))
    }

    /// Returns summary across all jurisdictions.
    pub fn get_summary(&self) -> Result<Summary, SessionError> {
        Ok(self.compute_summary())
    }

    /// Returns current diagnostics.
    pub fn get_diagnostics(&self) -> Result<Vec<Diagnostic>, SessionError> {
        Ok(self.diagnostics())
    }

    /// Lists all official forms that will be included in the exported PDF package,
    /// in statutory attachment-sequence order.
    pub fn list_export_forms(&self) -> Vec<crate::types::ExportFormPreview> {
        crate::export::list_export_forms_impl(self)
    }

    /// Export filled official tax forms PDF package (verification & reference).
    pub fn export_pdf(&self, req: ExportPdfRequest) -> Result<ExportPdfResponse, SessionError> {
        crate::export::export_pdf_impl(self, req)
    }

    /// Directory holding `forms/2025` and `forms/official/2025`. A packaged app sets this
    /// to its bundled resources; otherwise the export looks for a source checkout.
    pub fn set_forms_root(&mut self, root: std::path::PathBuf) {
        self.forms_root = Some(root);
    }

    pub fn forms_root(&self) -> Option<&Path> {
        self.forms_root.as_deref()
    }

    /// Directory holding on-demand SHA-256-verified official state blank PDFs.
    pub fn set_forms_cache_dir(&mut self, cache_dir: std::path::PathBuf) {
        self.forms_cache_dir = Some(cache_dir);
    }

    pub fn forms_cache_dir(&self) -> Option<&Path> {
        self.forms_cache_dir.as_deref()
    }

    /// Configures the directory storing encrypted auto-save settings and version history.
    pub fn set_history_dir(&mut self, history_dir: impl Into<std::path::PathBuf>) {
        self.history_dir = Some(history_dir.into());
    }

    pub fn history_dir(&self) -> Option<&Path> {
        self.history_dir.as_deref()
    }

    fn history_store(&self) -> crate::history::HistoryStore {
        let dir = self
            .history_dir
            .clone()
            .unwrap_or_else(crate::history::default_history_dir);
        crate::history::HistoryStore::new(dir)
    }

    /// Loads encrypted auto-save configuration.
    pub fn get_autosave_settings(&self) -> Result<crate::history::AutoSaveSettings, SessionError> {
        self.history_store().load_settings()
    }

    /// Updates auto-save configuration and enforces the new retention bounds.
    pub fn update_autosave_settings(
        &self,
        update: crate::history::AutoSaveSettingsUpdate,
    ) -> Result<crate::history::AutoSaveSettingsUpdateResult, SessionError> {
        self.history_store()
            .update_settings_at(update, crate::history::current_epoch_ms())
    }

    /// Records a history snapshot for the current session state.
    pub fn record_history_snapshot(
        &self,
        trigger: crate::history::HistoryTrigger,
        source_path: Option<&str>,
        passphrase: Option<&str>,
        force: bool,
    ) -> Result<crate::history::HistorySaveOutcome, SessionError> {
        let pass = passphrase.filter(|s| !s.is_empty());
        let bytes = self.save_return_bytes(pass)?;
        let key = source_path
            .map(crate::history::return_key_for_path)
            .unwrap_or_else(|| self.return_key.clone());
        self.history_store().record_snapshot_at(
            &self.save_file,
            &bytes,
            trigger,
            &key,
            source_path,
            pass.is_some(),
            force,
            crate::history::current_epoch_ms(),
        )
    }

    /// Records a history snapshot only when `history_dir` has been configured on the session.
    pub fn record_history_if_configured(
        &self,
        trigger: crate::history::HistoryTrigger,
        source_path: Option<&str>,
        passphrase: Option<&str>,
    ) {
        if self.history_dir.is_some() {
            let _ = self.record_history_snapshot(trigger, source_path, passphrase, false);
        }
    }

    /// Auto-saves to the active `.t4a` file (if provided) and/or records an encrypted history snapshot.
    pub fn autosave_return(
        &mut self,
        path: Option<&str>,
        passphrase: Option<&str>,
        force: bool,
    ) -> Result<crate::history::AutoSaveResult, SessionError> {
        let now_ms = crate::history::current_epoch_ms();
        let settings = self.get_autosave_settings()?;
        if !settings.enabled && !force {
            return Ok(crate::history::AutoSaveResult {
                saved_to_file: false,
                history_saved: false,
                snapshot: None,
                pruned_count: 0,
                autosaved_at_ms: now_ms,
            });
        }

        let target_path = path.map(str::trim).filter(|s| !s.is_empty());
        if let Some(p) = target_path {
            self.save_return(SaveReturnRequest {
                path: p.to_string(),
                passphrase: passphrase.map(str::to_string),
            })?;
            self.return_key = crate::history::return_key_for_path(p);
        }

        let outcome = self.record_history_snapshot(
            crate::history::HistoryTrigger::Auto,
            target_path,
            passphrase,
            force,
        )?;
        Ok(crate::history::AutoSaveResult {
            saved_to_file: target_path.is_some(),
            history_saved: outcome.saved,
            snapshot: outcome.snapshot,
            pruned_count: outcome.pruned_count,
            autosaved_at_ms: now_ms,
        })
    }

    /// Lists retained snapshots newest-first, pruning expired/excess entries first.
    pub fn list_history_snapshots(
        &self,
    ) -> Result<Vec<crate::history::HistorySnapshotMeta>, SessionError> {
        self.history_store()
            .list_snapshots_at(crate::history::current_epoch_ms())
    }

    /// Restores a saved snapshot by ID, decrypting it and loading it into the active session.
    pub fn restore_history_snapshot(
        &mut self,
        id: &str,
        passphrase: Option<&str>,
    ) -> Result<crate::history::RestoredHistoryResult, SessionError> {
        let (meta, bytes) = self.history_store().load_snapshot_bytes(id)?;
        let handle = self.open_return_bytes(&bytes, passphrase)?;
        self.return_key = meta.return_key.clone();
        Ok(crate::history::RestoredHistoryResult {
            handle,
            snapshot: meta,
        })
    }

    /// Deletes a single snapshot from history.
    pub fn delete_history_snapshot(&self, id: &str) -> Result<bool, SessionError> {
        self.history_store().delete_snapshot(id)
    }

    /// Deletes all snapshots from history.
    pub fn clear_history_snapshots(&self) -> Result<usize, SessionError> {
        self.history_store().clear_history()
    }

    /// Reference to return handle.
    pub fn handle(&self) -> &ReturnHandle {
        &self.handle
    }

    /// Reference to save file.
    pub fn save_file(&self) -> &SaveFile {
        &self.save_file
    }

    /// Loads a scenario into the session, setting up rules and populating facts.
    pub fn load_scenario(&mut self, scenario: &t4a_model::Scenario) -> Result<(), SessionError> {
        let mut jurisdictions = vec!["us".to_string()];
        jurisdictions.extend(
            scenario
                .meta
                .jurisdictions
                .iter()
                .filter(|&j| j != "us")
                .cloned(),
        );

        let states: Vec<String> = scenario
            .meta
            .jurisdictions
            .iter()
            .filter(|&j| j != "us")
            .cloned()
            .collect();

        self.handle = ReturnHandle {
            id: scenario.meta.id.clone(),
            tax_year: scenario.meta.tax_year,
            states,
            resume: None,
        };

        self.save_file = SaveFile::new(scenario.meta.tax_year, jurisdictions);
        self.save_file.facts = scenario.to_graph_facts();
        self.save_file.required_forms = scenario
            .meta
            .required_forms
            .iter()
            .map(|form| (form.clone(), scenario.meta.source.clone()))
            .collect();

        self.init_graph_and_rules()?;
        self.save_file.populate_graph_incremental(&mut self.graph);
        self.last_diagnostics = self.diagnostics();

        Ok(())
    }

    /// Reference to internal graph.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Mutable reference to internal graph.
    pub fn graph_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }

    /// Reference to state registry.
    pub fn state_registry(&self) -> &StateRegistry {
        &self.state_registry
    }

    /// Mutable reference to state registry.
    pub fn state_registry_mut(&mut self) -> &mut StateRegistry {
        std::sync::Arc::make_mut(&mut self.state_registry)
    }

    /// Registers an additional state module into this session's registry.
    pub fn register_state_module(&mut self, module: std::sync::Arc<dyn t4a_state::StateModule>) {
        std::sync::Arc::make_mut(&mut self.state_registry).register(module);
    }

    /// Reference to interview registry.
    pub fn interview_registry(&self) -> &InterviewRegistry {
        &self.interview_registry
    }

    fn init_graph_and_rules(&mut self) -> Result<(), SessionError> {
        let (graph, mut interview_registry) =
            if std::sync::Arc::ptr_eq(&self.state_registry, &crate::shared_state_registry()) {
                crate::cached_session_graph_and_interview(
                    self.handle.tax_year,
                    &self.handle.states,
                )?
            } else {
                let (graph, mut interview) = crate::build_base_graph_and_interview(
                    self.handle.tax_year,
                    &self.handle.states,
                    &self.state_registry,
                )?;
                crate::expand_household_questions(&mut interview);
                (graph, std::sync::Arc::new(interview))
            };

        // These selectors may not have an answer yet. Expand against documents,
        // not existing facts, or the UI renders an unusable literal '*' input.
        let nec_count = self
            .save_file
            .documents
            .iter()
            .filter(|doc| doc.kind.eq_ignore_ascii_case("1099-nec"))
            .count();
        let k_count = self
            .save_file
            .documents
            .iter()
            .filter(|doc| doc.kind.eq_ignore_ascii_case("1099-k"))
            .count();
        if nec_count > 0 || k_count > 0 {
            std::sync::Arc::make_mut(&mut interview_registry).expand_many_question_instances(&[
                ("us.1099-nec.*.schc", nec_count),
                ("us.1099-k.*.schc", k_count),
            ]);
        }

        self.graph = graph;
        self.interview_registry = interview_registry;
        self.last_doc_expansion = (nec_count, k_count);
        Ok(())
    }

    fn sync_documents_incremental(
        &mut self,
        old_doc_facts: std::collections::BTreeMap<String, Value>,
        old_counts: std::collections::BTreeMap<String, usize>,
    ) -> Result<Delta, SessionError> {
        let mut new_doc_facts = std::collections::BTreeMap::new();
        let new_counts = t4a_model::document::populate_documents_graph_facts(
            &self.save_file.documents,
            self.save_file.tax_year,
            &self.save_file.facts,
            &mut new_doc_facts,
        );

        let mut changed_inputs = Vec::new();
        for k in old_doc_facts.keys() {
            if self.save_file.facts.contains_key(k) {
                continue;
            }
            if !new_doc_facts.contains_key(k) && self.graph.remove_input_deferred(k) {
                changed_inputs.push(k.clone());
            }
        }
        for (k, new_v) in new_doc_facts {
            if self.save_file.facts.contains_key(&k) {
                continue;
            }
            if old_doc_facts.get(&k) != Some(&new_v) {
                self.graph.register_input(k.clone(), k.clone());
                self.graph.set_input_deferred(k.clone(), new_v);
                changed_inputs.push(k);
            }
        }

        for kind in old_counts.keys() {
            if !new_counts.contains_key(kind) {
                let id = format!("us.{kind}.count");
                if self.graph.remove_input_deferred(&id) {
                    changed_inputs.push(id);
                }
            }
        }
        for (kind, new_c) in new_counts {
            if old_counts.get(&kind) != Some(&new_c) {
                let id = format!("us.{kind}.count");
                self.graph.register_input(id.clone(), id.clone());
                self.graph
                    .set_input_deferred(id.clone(), Value::Integer(new_c as i64));
                changed_inputs.push(id);
            }
        }

        let mut changed = self.graph.propagate_inputs(&changed_inputs);
        changed.sort();
        changed.dedup();
        Ok(self.build_delta(changed))
    }

    fn reload_and_recompute_all(&mut self) -> Result<Delta, SessionError> {
        let previous = self.graph.values().clone();
        let previous_diagnostics = self.last_diagnostics.clone();
        let nec_count = self
            .save_file
            .documents
            .iter()
            .filter(|doc| doc.kind.eq_ignore_ascii_case("1099-nec"))
            .count();
        let k_count = self
            .save_file
            .documents
            .iter()
            .filter(|doc| doc.kind.eq_ignore_ascii_case("1099-k"))
            .count();
        if std::sync::Arc::ptr_eq(&self.state_registry, &crate::shared_state_registry())
            && (nec_count, k_count) == self.last_doc_expansion
        {
            self.graph = crate::cached_base_graph(self.handle.tax_year, &self.handle.states)?;
        } else {
            self.init_graph_and_rules()?;
        }
        self.save_file.populate_graph(&mut self.graph);
        let current = self.graph.values();
        let mut changed_ids = Vec::new();
        for (id, new_val) in current {
            if previous.get(id).unwrap_or(&Value::Absent) != new_val {
                changed_ids.push(id.clone());
            }
        }
        for (id, old_val) in &previous {
            if *old_val != Value::Absent && !current.contains_key(id) {
                changed_ids.push(id.clone());
            }
        }
        changed_ids.sort();
        self.last_diagnostics = previous_diagnostics;
        Ok(self.build_delta(changed_ids))
    }

    /// Rule diagnostics plus one error per saved fact that no rule reads, which a save
    /// file written by an older build or edited by hand can carry.
    fn diagnostics(&self) -> Vec<Diagnostic> {
        let mut diagnostics = self.graph.get_diagnostics();
        diagnostics.extend(
            self.interview_registry
                .unread_fact_errors(&self.graph, self.save_file.facts.keys()),
        );
        for (form, source) in &self.save_file.required_forms {
            let prefix = format!("{form}.");
            if !self
                .graph
                .derived_defs()
                .keys()
                .any(|id| id.starts_with(&prefix))
            {
                diagnostics.push(Diagnostic::unsupported(
                    format!("Source package requires {form}; no rules registered for this form"),
                    vec![form.clone()],
                    Some(source.clone()),
                ));
            }
        }
        let filing_status_absent = self.graph.get_value("us.filing_status").is_absent();
        let is_ty2025_or_earlier = self.save_file.tax_year <= 2025;
        let itemizes = matches!(self.graph.get_value("us.f1040.itemizes"), Value::Bool(true));
        let scha_total = match self.graph.get_value("us.scha.l17") {
            Value::Money(m) => *m,
            _ => Money::ZERO,
        };
        let std_ded = match self.graph.get_value("us.std_deduction.total") {
            Value::Money(m) => *m,
            _ => Money::ZERO,
        };
        let w2_docs: Vec<&Document> = self
            .save_file
            .documents
            .iter()
            .filter(|doc| doc.kind.eq_ignore_ascii_case("w2"))
            .collect();

        let mut normalized = Vec::with_capacity(diagnostics.len());
        for mut d in diagnostics {
            if filing_status_absent
                && d.message
                    .contains("Selected filing status does not meet the supplied eligibility facts")
            {
                continue;
            }
            if is_ty2025_or_earlier
                && d.severity == t4a_graph::Severity::Unsupported
                && let Some(w2_idx) = d.ids.iter().find_map(|id| {
                    let rest = id.strip_prefix("us.w2.")?;
                    let (idx_str, field) = rest.split_once('.')?;
                    (field == "box14").then(|| idx_str.parse::<usize>().ok())?
                })
            {
                let _ = (w2_idx, &w2_docs, itemizes, std_ded, scha_total);
                d.message =
                    "W-2 Box 14 item requires manual review — unrecognized description in TY2025."
                        .to_string();
            }
            if is_ty2025_or_earlier
                && d.severity == t4a_graph::Severity::Unsupported
                && d.citation
                    .as_deref()
                    .is_some_and(|c| c.contains("irs.f1098.2025"))
                && let Some(field) = d.ids.iter().find_map(|id| {
                    let rest = id.strip_prefix("us.1098.")?;
                    let (_idx_str, field) = rest.split_once('.')?;
                    Some(field)
                })
            {
                // Immutable `t4a-fed-2025/src/rules/documents.rs` unconditionally flags Form 1098
                // boxes 1, 4, 6, and 10, even though `scha.rs` already computes Schedule A Lines
                // 8a/8c from `us.1098.*.box1` and enforces all real Pub. 936 eligibility, average
                // balance, and points-allocation guards (removed in `t4a-fed-2026`).
                match field {
                    "box1" | "box6" => continue,
                    "box10" => {
                        d.severity = t4a_graph::Severity::Info;
                        d.message = "Form 1098 Box 10 is informational (not furnished to the IRS) — if it shows real estate taxes paid from escrow, enter them under Real Estate Taxes in Home Mortgage & Property Taxes (Schedule A, Line 5b).".to_string();
                    }
                    "box4" => {
                        d.message = "Form 1098 Box 4 (refund of overpaid prior-year interest) requires a Pub. 525 tax-benefit recovery calculation on Schedule 1 Line 8z, which is not yet automated.".to_string();
                    }
                    _ => {}
                }
            }
            if self.handle.tax_year == 2025
                && d.severity == t4a_graph::Severity::Unsupported
                && d.citation
                    .as_deref()
                    .is_some_and(|c| c.contains("i1040sb (2025)"))
                && let Some(base) = d
                    .ids
                    .iter()
                    .find(|id| {
                        id.strip_prefix("us.1099-int.")
                            .is_some_and(|rest| rest.chars().all(|ch| ch.is_ascii_digit()))
                    })
                    .map(String::as_str)
                && self
                    .graph
                    .get_value(&format!("{base}.box5"))
                    .as_money()
                    .unwrap_or(t4a_money::Money::ZERO)
                    .is_zero()
                && !self
                    .graph
                    .get_value(&format!("{base}.box6"))
                    .as_money()
                    .unwrap_or(t4a_money::Money::ZERO)
                    .is_zero()
            {
                // Immutable `t4a-fed-2025/src/rules/schb.rs` unconditionally flags 1099-INT Box 6
                // (foreign tax paid), even though `foreign_tax_credit.rs` and `f1116.rs` enforce
                // real creditability checks and compute the Foreign Tax Credit. Still retain when
                // Box 5 (investment expenses) is non-zero.
                continue;
            }
            if d.severity == t4a_graph::Severity::Unsupported {
                if d.ids.iter().any(|id| id == "us.scha.mortgage.total_average") {
                    d.message = "Enter your average mortgage balance in Home Mortgage & Property Taxes (Schedule A) so the federal $750,000 / $1,000,000 debt limit can be checked (Pub. 936 Table 1).".to_string();
                } else if d.ids.iter().any(|id| id == "us.scha.mortgage")
                    && d.message.contains(
                        "Confirm eligibility, allocation, payment and substantiation before claiming this deduction",
                    )
                {
                    d.message = "Confirm in Home Mortgage & Property Taxes (Schedule A) that your mortgage is qualified acquisition debt (used to buy, build, or substantially improve your home).".to_string();
                } else if d.ids.iter().any(|id| id == "us.1098.*.box6")
                    && d.citation
                        .as_deref()
                        .is_some_and(|c| c.contains("irs.p936.2025"))
                {
                    d.message = "Confirm your Form 1098 Box 6 points in Home Mortgage & Property Taxes → Mortgage & Refinance Points to determine whether they are immediately deductible or spread over the loan term (Pub. 936 pp. 8–9).".to_string();
                } else if d
                    .citation
                    .as_deref()
                    .is_some_and(|c| c.contains("same-lender refinancing"))
                {
                    d.message = "Points on a mortgage refinanced with the same lender cannot be deducted all at once — spread the remaining unamortized points over the new loan term (Pub. 936 p. 9).".to_string();
                }
            }
            normalized.push(d);
        }

        // Deduplicate identical diagnostics by (severity, message, citation), merging `ids` so
        // jump targets remain complete without flooding Review & Audit with duplicate rows.
        let mut deduped: Vec<Diagnostic> = Vec::with_capacity(normalized.len());
        let mut index_by_key: std::collections::HashMap<
            (t4a_graph::Severity, String, Option<String>),
            usize,
        > = std::collections::HashMap::with_capacity(normalized.len());
        for d in normalized {
            let key = (d.severity, d.message.clone(), d.citation.clone());
            if let Some(&pos) = index_by_key.get(&key) {
                for id in d.ids {
                    if !deduped[pos].ids.contains(&id) {
                        deduped[pos].ids.push(id);
                    }
                }
            } else {
                index_by_key.insert(key, deduped.len());
                deduped.push(d);
            }
        }
        deduped
    }

    fn build_delta(&mut self, changed_ids: Vec<String>) -> Delta {
        let changed = changed_ids
            .into_iter()
            .map(|id| {
                let val_str = self.graph.get_value(&id).to_display_string();
                ChangedLine { id, value: val_str }
            })
            .collect();

        let new_diags = self.diagnostics();
        let diagnostics_changed = new_diags != self.last_diagnostics;
        self.last_diagnostics = new_diags;

        Delta {
            changed,
            summary: self.compute_summary(),
            diagnostics_changed,
        }
    }

    fn compute_summary(&self) -> Summary {
        let mut jurisdictions = Vec::new();

        // 1. Federal ("us")
        let fed_tax = self
            .graph
            .get_value("us.f1040.l24")
            .as_money()
            .unwrap_or(Money::ZERO);
        let fed_refund_owed = self
            .graph
            .get_value("us.f1040.l35a")
            .as_money()
            .unwrap_or(Money::ZERO)
            - self
                .graph
                .get_value("us.f1040.l37")
                .as_money()
                .unwrap_or(Money::ZERO);
        let fed_agi = self
            .graph
            .get_value("us.f1040.l11a")
            .as_money()
            .unwrap_or(Money::ZERO);

        let refund_str = if fed_refund_owed.is_negative() {
            fed_refund_owed.to_string()
        } else {
            format!("+{}", fed_refund_owed)
        };

        jurisdictions.push(JurisdictionSummary {
            id: "us".to_string(),
            label: "United States (Federal)".to_string(),
            refund_or_owed: refund_str,
            total_tax: fed_tax.to_string(),
            agi: Some(fed_agi.to_string()),
        });

        // 2. States
        for state_code in &self.handle.states {
            if let Some(state_mod) = self.state_registry.get(state_code, self.handle.tax_year) {
                let config = state_mod.summary_config();

                let tax = config
                    .total_tax_line
                    .as_deref()
                    .and_then(|id| self.graph.get_value(id).as_money())
                    .unwrap_or(Money::ZERO);

                let refund_owed = config
                    .refund_or_owed_line
                    .as_deref()
                    .and_then(|id| self.graph.get_value(id).as_money())
                    .unwrap_or(Money::ZERO);

                let agi = config
                    .agi_line
                    .as_deref()
                    .and_then(|id| self.graph.get_value(id).as_money());

                let refund_str = if refund_owed.is_negative() {
                    refund_owed.to_string()
                } else {
                    format!("+{}", refund_owed)
                };

                jurisdictions.push(JurisdictionSummary {
                    id: state_code.clone(),
                    label: state_mod.display_name().to_string(),
                    refund_or_owed: refund_str,
                    total_tax: tax.to_string(),
                    agi: agi.map(|m| m.to_string()),
                });
            }
        }

        Summary { jurisdictions }
    }
}

fn form_line_selectors(form: &str) -> (Vec<String>, &'static [&'static str]) {
    match form {
        "us.sche" => (vec!["us.sche.".into(), "us.rental.".into()], &[]),
        "ca.f3801" | "ca.ftb3801" => (
            vec![
                "ca.f3801.".into(),
                "ca.ftb3801.".into(),
                "ca.rental.property.".into(),
            ],
            &[],
        ),
        "ca.f3885a" | "ca.ftb3885a" => (vec!["ca.f3885a.".into(), "ca.ftb3885a.".into()], &[]),
        "al.schds" => (
            vec!["al.schds.".into()],
            &["al.f40.part3.l1", "al.f40.part3.l2", "al.f40.l14"],
        ),
        "az.f140py" => (vec!["az.f140py.".into(), "az.nr.".into()], &[]),
        "az.f140nr" => (vec!["az.f140nr.".into(), "az.nr.".into()], &[]),
        "de.sch1" => (
            vec![
                "de.sch1.".into(),
                "de.pitres.l28.".into(),
                "de.pitnon.l45.".into(),
                "de.ostc.".into(),
            ],
            &[],
        ),
        "de.pitrss" => (vec!["de.pitrss.".into()], &["de.pitres.l34"]),
        "ga.f500.sch1" => (vec!["ga.f500.sch1.".into(), "ga.sch1.".into()], &[]),
        "ga.f500.sch3" => (vec!["ga.f500.sch3.".into(), "ga.sch3.".into()], &[]),
        "hi.schcr" => (vec!["hi.schcr.".into(), "hi.ostc.".into()], &[]),
        "ia.ia1040" => (vec!["ia.ia1040.".into(), "ia.step3.".into()], &[]),
        "ia.ia130" => (vec!["ia.ia130.".into(), "ia.ostc.".into()], &[]),
        "ky.f740npr" => (
            vec!["ky.f740npr.".into(), "ky.f740np.".into()],
            &["ky.f740.l31a", "ky.f740.l41"],
        ),
        "ky.schp" => (vec!["ky.schp.".into()], &["ky.schm.l9"]),
        "ky.schitc" => (
            vec!["ky.schitc.".into(), "ky.ostc.".into()],
            &[
                "ky.f740.l15",
                "ky.f740.l17",
                "ky.f740.l20",
                "ky.f740.l21",
                "ky.f740.l23",
                "ky.f740.l24",
            ],
        ),
        "ky.sch_itc" => (vec!["ky.sch_itc.".into(), "ky.ostc.".into()], &[]),
        "mi.f4884" => (
            vec!["mi.f4884.".into(), "mi.retirement.".into()],
            &["mi.sch1.l25", "mi.sch1.l26", "mi.sch1.l27", "mi.sch1.l28"],
        ),
        "mi.schedulew" => (vec!["mi.schedulew.".into()], &["mi.mi1040.l31"]),
        "mn.m1w" => (vec!["mn.m1w.".into()], &["mn.m1.l20"]),
        "mo.mowftc" => (vec!["mo.mowftc.".into()], &["mo.f1040.l44"]),
        "ms.f80107" => (
            vec!["ms.f80107.".into()],
            &["ms.f80105.l24", "ms.f80105.l38a"],
        ),
        "ms.f80160" => (vec!["ms.f80160.".into(), "ms.ostc.".into()], &[]),
        "nc.d400schpn" => (
            vec!["nc.d400schpn.".into(), "nc.schpn.".into(), "nc.pn.".into()],
            &[],
        ),
        "ne.sch2" => (vec!["ne.sch2.".into(), "ne.ostc.".into()], &[]),
        "nj.sch_njdop" => (vec!["nj.sch_njdop.".into()], &["nj.nj1040.l19"]),
        "ok.sch511f" => (
            vec!["ok.sch511f.".into(), "ok.f511.sch511f.".into()],
            &["ok.f511.l15"],
        ),
        "ok.f538s" => (vec!["ok.f538s.".into()], &["ok.f511.l25"]),
        "ok.f511eic" => (
            vec!["ok.f511eic.".into(), "ok.eic.".into()],
            &["ok.f511.l28"],
        ),
        "pa40" => (vec!["pa40.".into(), "pa.pa40.".into()], &[]),
        "pa40a" => (vec!["pa40a.".into()], &["pa.pa40.l2"]),
        "pa40b" => (vec!["pa40b.".into()], &["pa.pa40.l3"]),
        "pa40d" => (vec!["pa40d.".into()], &["pa.pa40.l5"]),
        "pa40sp" => (
            vec!["pa40sp.".into(), "pa.pa40sp.".into(), "pa.sp.".into()],
            &[],
        ),
        "pr.sch_c" => (vec!["pr.sch_c.".into(), "pr.ostc.".into()], &[]),
        "ri.ri1040nr_sch2" => (
            vec!["ri.ri1040nr_sch2.".into(), "ri.ri1040nr.sch2.".into()],
            &[],
        ),
        "ri.ri1040nr_sch3" => (
            vec!["ri.ri1040nr_sch3.".into(), "ri.ri1040nr.sch3.".into()],
            &[],
        ),
        "ri.sche" => (vec!["ri.sche.".into(), "ri.ri1040.sche.".into()], &[]),
        "ri.schi" => (vec!["ri.schi.".into(), "ri.ri1040.schi.".into()], &[]),
        "ri.scheic" => (
            vec![
                "ri.scheic.".into(),
                "ri.ri1040.scheic.".into(),
                "ri.ri1040nr.scheic.".into(),
            ],
            &[],
        ),
        "ri.schw" => (vec!["ri.schw.".into(), "ri.ri1040.schw.".into()], &[]),
        "ri.sch2" => (vec!["ri.sch2.".into(), "ri.ostc.".into()], &[]),
        "ut.tc150" => (
            vec!["ut.tc150.".into()],
            &[
                "ut.tc40a.an001",
                "ut.tc40a.an002",
                "ut.tc40a.an003",
                "ut.tc40a.an004",
                "ut.tc40a.an005",
                "ut.tc40.l21",
                "ut.tc40.l28",
            ],
        ),
        "ut.tc40w" => (vec!["ut.tc40w.".into()], &["ut.tc40.l30a", "ut.tc40.l30b"]),
        "vt.in117" => (vec!["vt.in117.".into(), "vt.ostc.".into()], &[]),
        "wi.sch2" => (
            vec!["wi.sch2.".into(), "wi.form1.l19.sch2_".into()],
            &["wi.form1.l19"],
        ),
        "wv.sch_e" => (vec!["wv.sch_e.".into(), "wv.ostc.".into()], &[]),
        _ => (vec![format!("{form}.")], &[]),
    }
}

fn parse_json_value_to_graph_value(opt: Option<serde_json::Value>) -> Value {
    match opt {
        None | Some(serde_json::Value::Null) => Value::Absent,
        Some(serde_json::Value::Bool(b)) => Value::Bool(b),
        Some(serde_json::Value::Number(num)) => {
            if let Some(i) = num.as_i64() {
                Value::Integer(i)
            } else {
                Value::Absent
            }
        }
        Some(serde_json::Value::String(s)) => parse_string_to_value(&s),
        Some(serde_json::Value::Object(map)) => {
            if let Some(serde_json::Value::String(d_str)) = map.get("date") {
                if let Ok(d) = d_str.parse() {
                    return Value::Date(d);
                }
            }
            Value::Absent
        }
        _ => Value::Absent,
    }
}

fn parse_string_to_value(s: &str) -> Value {
    let trimmed = s.trim();
    if trimmed.len() == 10
        && trimmed.chars().nth(4) == Some('-')
        && trimmed.chars().nth(7) == Some('-')
    {
        if let Ok(d) = trimmed.parse() {
            return Value::Date(d);
        }
    }
    if trimmed == "true" {
        return Value::Bool(true);
    }
    if trimmed == "false" {
        return Value::Bool(false);
    }
    if let Ok(m) = trimmed.parse::<Money>() {
        return Value::Money(m);
    }
    Value::Enum(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use t4a_graph::{Citation, DerivedNodeDef, GraphError};
    use t4a_model::ResidencyKind;
    use t4a_state::{StateModule, StateTaxRegime};

    struct CustomStateModule;

    impl StateModule for CustomStateModule {
        fn state_code(&self) -> &str {
            "ma"
        }
        fn display_name(&self) -> &str {
            "Massachusetts"
        }
        fn tax_year(&self) -> u32 {
            2025
        }
        fn supported_residency_kinds(&self) -> &[ResidencyKind] {
            &[ResidencyKind::FullYearResident]
        }
        fn tax_regime(&self) -> StateTaxRegime {
            StateTaxRegime::Flat
        }
        fn primary_form(&self) -> Option<&str> {
            Some("ma.form1")
        }
        fn forms(&self) -> Vec<StateFormMeta> {
            vec![StateFormMeta::new(
                "ma.form1",
                "Form 1 — Massachusetts Resident Income Tax Return",
            )]
        }
        fn register_rules(&self, graph: &mut Graph) -> Result<(), GraphError> {
            graph.register_derived(DerivedNodeDef::new(
                "ma.form1.l1",
                "Total Income",
                "test",
                vec![Citation::new("MA Form 1")],
                vec![],
                |_| Value::Money(Money::ZERO),
            ))
        }
    }

    #[test]
    fn list_jurisdictions_list_forms_and_dynamic_get_form_title() {
        let mut session = Session::new();
        let jurs = session.list_jurisdictions(2025);
        assert!(jurs.iter().any(|j| j.code == "ca"));
        assert!(jurs.iter().any(|j| j.code == "ny"));

        session.register_state_module(Arc::new(CustomStateModule));
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into(), "ma".into()],
            })
            .unwrap();

        let forms = session.list_forms();
        let fed_count = forms.iter().filter(|f| f.id.starts_with("us.")).count();
        assert_eq!(fed_count, 29);
        assert_eq!(forms[0].id, "us.f1040");
        assert_eq!(forms[fed_count].id, "ca.f540");
        assert!(forms.iter().any(|f| f.id == "ma.form1"));

        let ma_view = session
            .get_form(GetFormRequest {
                form: "ma.form1".into(),
            })
            .unwrap();
        assert_eq!(
            ma_view.title,
            "Form 1 — Massachusetts Resident Income Tax Return"
        );
    }

    #[test]
    fn apply_facts_updates_atomically_and_rejects_invalid_facts() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();

        let err = session
            .apply_facts(std::collections::BTreeMap::from([
                ("us.filing_status".to_string(), Value::Enum("single".into())),
                (
                    "us.nonexistent_bogus_fact".to_string(),
                    Value::Money(Money::from_dollars(100)),
                ),
            ]))
            .unwrap_err();
        assert!(matches!(err, SessionError::UnknownFact(_)));
        assert!(session.graph().get_value("us.filing_status").is_absent());

        let err_derived = session
            .apply_facts(std::collections::BTreeMap::from([(
                "us.f1040.l11a".to_string(),
                Value::Money(Money::from_dollars(100)),
            )]))
            .unwrap_err();
        assert!(matches!(err_derived, SessionError::Graph(_)));

        let delta = session
            .apply_facts(std::collections::BTreeMap::from([
                ("us.filing_status".to_string(), Value::Enum("single".into())),
                (
                    "us.capital_loss.prior.taxable_income".to_string(),
                    Value::Money(Money::from_dollars(25_000)),
                ),
                (
                    "us.capital_loss.prior.schd_l7".to_string(),
                    Value::Money(Money::from_dollars(-5_500)),
                ),
                (
                    "us.capital_loss.prior.schd_l15".to_string(),
                    Value::Money(Money::ZERO),
                ),
                (
                    "us.capital_loss.prior.schd_l16".to_string(),
                    Value::Money(Money::from_dollars(-5_500)),
                ),
                (
                    "us.capital_loss.prior.schd_l21".to_string(),
                    Value::Money(Money::from_dollars(-3_000)),
                ),
            ]))
            .unwrap();
        assert!(!delta.changed.is_empty());
        assert_eq!(
            session.graph().get_value("us.f1040.l7a"),
            &Value::Money(Money::from_dollars(-2500))
        );
    }

    #[test]
    fn save_and_open_v2_envelope_v1_legacy_and_plaintext_json() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();

        // 1. Default save_return_bytes(None) and Some("") emit T4A_ENC_02 mode 0x01
        let app_enc = session.save_return_bytes(None).unwrap();
        assert_eq!(&app_enc[..10], crypto::MAGIC_HEADER_V2);
        assert_eq!(app_enc[10], crypto::MODE_APP_ENVELOPE);
        assert!(!crypto::requires_passphrase(&app_enc));

        let app_enc_empty = session.save_return_bytes(Some("")).unwrap();
        assert_eq!(&app_enc_empty[..10], crypto::MAGIC_HEADER_V2);
        assert_eq!(app_enc_empty[10], crypto::MODE_APP_ENVELOPE);
        assert!(!crypto::requires_passphrase(&app_enc_empty));

        let mut reopened = Session::new();
        reopened.open_return_bytes(&app_enc, None).unwrap();
        assert_eq!(
            reopened.graph().get_value("us.filing_status"),
            &Value::Enum("single".into())
        );

        // 2. Passphrase save_return_bytes(Some(pw)) emits T4A_ENC_02 mode 0x02
        let pw = "session-v2-secret";
        let pw_enc = session.save_return_bytes(Some(pw)).unwrap();
        assert_eq!(&pw_enc[..10], crypto::MAGIC_HEADER_V2);
        assert_eq!(pw_enc[10], crypto::MODE_PASSPHRASE);
        assert!(crypto::requires_passphrase(&pw_enc));

        let mut cold = Session::new();
        assert_eq!(
            cold.open_return_bytes(&pw_enc, None),
            Err(SessionError::Crypto(CryptoError::PassphraseRequired))
        );
        assert_eq!(
            cold.open_return_bytes(&pw_enc, Some("")),
            Err(SessionError::Crypto(CryptoError::PassphraseRequired))
        );
        assert_eq!(
            cold.open_return_bytes(&pw_enc, Some("wrong")),
            Err(SessionError::Crypto(CryptoError::DecryptionFailed))
        );
        cold.open_return_bytes(&pw_enc, Some(pw)).unwrap();
        assert_eq!(
            cold.graph().get_value("us.filing_status"),
            &Value::Enum("single".into())
        );

        // 3. Explicit SaveProtection::PlaintextJson opens cleanly, and legacy T4A_ENC_01 still opens
        let plain_json = session
            .save_return_bytes_with_protection(SaveProtection::PlaintextJson)
            .unwrap();
        assert!(plain_json.starts_with(b"{"));
        assert!(!crypto::requires_passphrase(&plain_json));
        let mut from_json = Session::new();
        from_json.open_return_bytes(&plain_json, None).unwrap();
        assert_eq!(
            from_json.graph().get_value("us.filing_status"),
            &Value::Enum("single".into())
        );

        let v1_enc = crypto::encrypt_with_passphrase(&plain_json, pw).unwrap();
        assert!(crypto::requires_passphrase(&v1_enc));
        let mut from_v1 = Session::new();
        from_v1.open_return_bytes(&v1_enc, Some(pw)).unwrap();
        assert_eq!(
            from_v1.graph().get_value("us.filing_status"),
            &Value::Enum("single".into())
        );

        // 4. Explicit SaveProtection::AppEncrypted and Passphrase
        let via_enum = session
            .save_return_bytes_with_protection(SaveProtection::AppEncrypted)
            .unwrap();
        assert_eq!(via_enum[10], crypto::MODE_APP_ENVELOPE);
        let via_enum_pw = session
            .save_return_bytes_with_protection(SaveProtection::Passphrase(pw.into()))
            .unwrap();
        assert_eq!(via_enum_pw[10], crypto::MODE_PASSPHRASE);
    }

    #[test]
    fn blank_us_ca_return_deduplicates_repeated_ca_filing_status_diagnostics() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        let diags = session.get_diagnostics().unwrap();
        let ca_status_count = diags
            .iter()
            .filter(|d| {
                d.message
                    .contains("Select a valid California filing status")
            })
            .count();
        assert_eq!(ca_status_count, 1);

        let mut unique = std::collections::HashSet::new();
        for d in &diags {
            assert!(
                unique.insert((
                    d.severity,
                    d.message.clone(),
                    d.ids.clone(),
                    d.citation.clone(),
                )),
                "duplicate diagnostic remained: {d:?}"
            );
        }
        assert!(
            diags.len() < 15,
            "expected deduplicated blank diagnostics (<15), got {}",
            diags.len()
        );
    }

    #[test]
    fn session_rejects_out_of_range_months_lived_with_taxpayer() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.person".into(),
            })
            .unwrap();

        session
            .set_fact(SetFactRequest {
                id: "us.person.0.months_lived_with_taxpayer".into(),
                value: Some(serde_json::json!(12)),
            })
            .unwrap();

        for bad in [13, -1] {
            let err = session
                .set_fact(SetFactRequest {
                    id: "us.person.0.months_lived_with_taxpayer".into(),
                    value: Some(serde_json::json!(bad)),
                })
                .unwrap_err();
            assert!(
                matches!(err, SessionError::Graph(_))
                    && err.to_string().contains("between 0 and 12"),
                "unexpected error for {bad}: {err}"
            );
        }
    }

    #[test]
    fn resume_state_roundtrips_and_legacy_saves_open_with_none() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        assert_eq!(session.handle().resume, None);

        let resume = t4a_model::ResumeState {
            screen: Some("interview".into()),
            interview_section: Some("federal".into()),
            guided_stage: Some("personal".into()),
            personal_step: Some(2),
            topic: None,
            documents_section: Some("income".into()),
            form: Some("us.f1040".into()),
            selected_instances: std::collections::BTreeMap::from([("us.person".into(), 1)]),
            completed_sections: vec!["docs:income".into()],
            skipped_topics: vec!["federal:education".into()],
        };
        session.set_resume_state(Some(resume.clone()));
        assert_eq!(session.handle().resume.as_ref(), Some(&resume));

        let app_bytes = session.save_return_bytes(None).unwrap();
        let mut reopened_app = Session::new();
        let handle_app = reopened_app.open_return_bytes(&app_bytes, None).unwrap();
        assert_eq!(handle_app.resume.as_ref(), Some(&resume));

        let pw_bytes = session.save_return_bytes(Some("resume-pw")).unwrap();
        let mut reopened_pw = Session::new();
        let handle_pw = reopened_pw
            .open_return_bytes(&pw_bytes, Some("resume-pw"))
            .unwrap();
        assert_eq!(handle_pw.resume.as_ref(), Some(&resume));

        session.set_resume_state(None);
        assert_eq!(session.save_file().metadata, None);
        let legacy_json = session
            .save_return_bytes_with_protection(SaveProtection::PlaintextJson)
            .unwrap();
        let mut reopened_legacy = Session::new();
        let handle_legacy = reopened_legacy
            .open_return_bytes(&legacy_json, None)
            .unwrap();
        assert_eq!(handle_legacy.resume, None);
    }

    #[test]
    fn w2_update_document_preserves_box12_13_14_and_omits_blank_values() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1".into(), "100000.00".into()),
                    ("2".into(), "15000.00".into()),
                    ("12a.code".into(), "C".into()),
                    ("12a.amount".into(), "250.00".into()),
                    ("12b.code".into(), "D".into()),
                    ("12b.amount".into(), "23500.00".into()),
                    ("12c.code".into(), "DD".into()),
                    ("12c.amount".into(), "14000.00".into()),
                    ("12d.code".into(), "W".into()),
                    ("12d.amount".into(), "4300.00".into()),
                    ("13.retirement".into(), "true".into()),
                    ("14.0.label".into(), "VPDI".into()),
                    ("14.0.amount".into(), "1500.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "100000.00".into()),
                    ("17".into(), "5000.00".into()),
                    ("8".into(), "".into()),
                ]),
            })
            .unwrap();

        // Blank box 8 was omitted, Code W feeds CA Schedule CA Line 1h, and California VPDI is
        // accepted as informational ($0 federal/CA impact, zero box14 diagnostics) while preserved
        // on the saved W-2 document and across `.t4a` save/reopen.
        assert!(session.graph().get_value("us.w2.0.box8").is_absent());
        assert_eq!(
            session.graph().get_value("ca.schca.l1h.c"),
            &Value::Money(t4a_money::Money::from_dollars(4300))
        );
        assert!(
            !session
                .diagnostics()
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.w2.0.box14")),
            "California VPDI must not emit us.w2.0.box14 diagnostic: {:?}",
            session.diagnostics()
        );
        let docs = session.get_documents();
        assert_eq!(
            docs[0].data.get("14.0.label").map(String::as_str),
            Some("VPDI")
        );
        assert_eq!(
            docs[0].data.get("14.0.amount").map(String::as_str),
            Some("1500.00")
        );

        let saved_bytes = session.save_return_bytes(None).unwrap();
        let mut reopened = Session::new();
        reopened.open_return_bytes(&saved_bytes, None).unwrap();
        assert!(
            !reopened
                .diagnostics()
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.w2.0.box14"))
        );
        assert_eq!(
            reopened.get_documents()[0]
                .data
                .get("14.0.label")
                .map(String::as_str),
            Some("VPDI")
        );

        // Adding an unrecognized Box 14 item ("Union dues") flags us.w2.0.box14 Unsupported.
        session
            .update_document(
                "doc-0",
                std::collections::BTreeMap::from([
                    ("1".into(), "100000.00".into()),
                    ("2".into(), "15000.00".into()),
                    ("12a.code".into(), "C".into()),
                    ("12a.amount".into(), "250.00".into()),
                    ("12b.code".into(), "D".into()),
                    ("12b.amount".into(), "23500.00".into()),
                    ("12c.code".into(), "DD".into()),
                    ("12c.amount".into(), "14000.00".into()),
                    ("12d.code".into(), "W".into()),
                    ("12d.amount".into(), "4300.00".into()),
                    ("13.retirement".into(), "true".into()),
                    ("14.0.label".into(), "VPDI".into()),
                    ("14.0.amount".into(), "1500.00".into()),
                    ("14.1.label".into(), "Union dues".into()),
                    ("14.1.amount".into(), "300.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "100000.00".into()),
                    ("17".into(), "5000.00".into()),
                ]),
            )
            .unwrap();
        assert!(
            session
                .diagnostics()
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.w2.0.box14"))
        );

        // Clearing the unrecognized Box 14 item while keeping VPDI removes the box14 diagnostic.
        session
            .update_document(
                "doc-0",
                std::collections::BTreeMap::from([
                    ("1".into(), "100000.00".into()),
                    ("2".into(), "15000.00".into()),
                    ("12a.code".into(), "C".into()),
                    ("12a.amount".into(), "250.00".into()),
                    ("12b.code".into(), "D".into()),
                    ("12b.amount".into(), "23500.00".into()),
                    ("12c.code".into(), "DD".into()),
                    ("12c.amount".into(), "14000.00".into()),
                    ("12d.code".into(), "W".into()),
                    ("12d.amount".into(), "4300.00".into()),
                    ("13.retirement".into(), "true".into()),
                    ("14.0.label".into(), "VPDI".into()),
                    ("14.0.amount".into(), "1500.00".into()),
                    ("14.1.label".into(), "   ".into()),
                    ("14.1.amount".into(), "".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "100000.00".into()),
                    ("17".into(), "5000.00".into()),
                ]),
            )
            .unwrap();
        assert!(
            session
                .graph()
                .get_value("us.w2.0.box14.1.label")
                .is_absent()
        );
        assert!(
            !session
                .diagnostics()
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.w2.0.box14"))
        );
        assert_eq!(
            session.get_documents()[0]
                .data
                .get("14.0.label")
                .map(String::as_str),
            Some("VPDI")
        );
    }

    #[test]
    fn ty2026_w2_box14_vpdi_is_informational_and_ca_sdi_feeds_us_scha_and_ca_schca_subtraction() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec!["ca".into()],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.scha.itemize_election".into(),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1".into(), "150000.00".into()),
                    ("2".into(), "24000.00".into()),
                    ("14.0.label".into(), "VPDI".into()),
                    ("14.0.amount".into(), "1450.00".into()),
                    ("14.1.label".into(), "CA SDI".into()),
                    ("14.1.amount".into(), "1650.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "150000.00".into()),
                    ("17".into(), "7000.00".into()),
                ]),
            })
            .unwrap();

        assert!(
            !session
                .diagnostics()
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.w2.0.box14")),
            "unexpected box14 diagnostics: {:?}",
            session.diagnostics()
        );
        // Schedule A Line 5a includes W-2 Box 17 ($7,000) + mandatory CA SDI ($1,650) = $8,650
        // (excluding nondeductible VPDI $1,450), and CA Schedule CA Line 5a col B subtracts $8,650.
        assert_eq!(
            session.graph().get_value("us.scha.l5a"),
            &Value::Money(t4a_money::Money::from_dollars(8650))
        );
        assert_eq!(
            session.graph().get_value("ca.schca.s2.l5a.b"),
            &Value::Money(t4a_money::Money::from_dollars(8650))
        );
    }

    #[test]
    fn ty2025_w2_with_more_than_four_box12_items_feeds_fed_and_ca_without_double_counting() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "12-3456789".into()), // pii-ok: synthetic test EIN
                    ("1".into(), "120000.00".into()),
                    ("2".into(), "18000.00".into()),
                    ("12a.code".into(), "C".into()),
                    ("12a.amount".into(), "320.00".into()),
                    ("12b.code".into(), "D".into()),
                    ("12b.amount".into(), "23500.00".into()),
                    ("12c.code".into(), "DD".into()),
                    ("12c.amount".into(), "14200.00".into()),
                    ("12d.code".into(), "V".into()),
                    ("12d.amount".into(), "5000.00".into()),
                    ("12.4.code".into(), "W".into()),
                    ("12.4.amount".into(), "4300.00".into()),
                    ("12.5.code".into(), "Q".into()),
                    ("12.5.amount".into(), "2500.00".into()),
                ]),
            })
            .unwrap();

        assert_eq!(
            session.graph().get_value("ca.schca.l1h.c"),
            &Value::Money(t4a_money::Money::from_dollars(4300))
        );
        assert_eq!(
            session
                .graph()
                .get_value("us.hsa.taxpayer.employer_contributions"),
            &Value::Money(t4a_money::Money::from_dollars(4300))
        );
        assert_eq!(
            session.graph().get_value("us.documents.combat_pay"),
            &Value::Money(t4a_money::Money::from_dollars(2500))
        );
        assert_eq!(session.graph().get_value("us.w2.count"), &Value::Integer(1));
    }

    #[test]
    fn w2_box_b_ein_groups_employers_for_schedule3_excess_ss_tax() {
        // Same employer EIN across two W-2s -> no Schedule 3 Line 11 excess SS credit; emits warning.
        let mut same_emp = Session::new();
        same_emp
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        same_emp
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        same_emp
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "12-3456789".into()), // pii-ok: synthetic test EIN
                    ("1".into(), "120000.00".into()),
                    ("4".into(), "7000.00".into()),
                ]),
            })
            .unwrap();
        same_emp
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "123456789".into()), // pii-ok: synthetic test EIN
                    ("1".into(), "120000.00".into()),
                    ("4".into(), "7000.00".into()),
                ]),
            })
            .unwrap();
        assert_eq!(
            same_emp.graph().get_value("us.sch3.l11"),
            &Value::Money(t4a_money::Money::ZERO)
        );
        assert!(
            same_emp
                .diagnostics()
                .iter()
                .any(|d| d.message.contains("overwithheld Social Security tax"))
        );

        // Distinct employer EINs -> excess over annual cap is claimed on Schedule 3 Line 11.
        let mut diff_emp = Session::new();
        diff_emp
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        diff_emp
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        diff_emp
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "12-3456789".into()), // pii-ok: synthetic test EIN
                    ("1".into(), "120000.00".into()),
                    ("4".into(), "7000.00".into()),
                ]),
            })
            .unwrap();
        diff_emp
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "98-7654321".into()), // pii-ok: synthetic test EIN
                    ("1".into(), "120000.00".into()),
                    ("4".into(), "7000.00".into()),
                ]),
            })
            .unwrap();
        let credit = diff_emp
            .graph()
            .get_value("us.sch3.l11")
            .as_money()
            .unwrap();
        assert!(credit > t4a_money::Money::ZERO);
    }

    #[test]
    fn resolve_identity_field_falls_back_to_w2_employer_ein_and_name() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ny".into()],
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "041234567".into()), // pii-ok: synthetic test EIN
                    ("c".into(), "Acme Corp".into()),
                    ("1".into(), "85000.00".into()),
                ]),
            })
            .unwrap();

        assert!(matches!(
            crate::export::resolve_identity_field(&session, "id.w2.0.employer.ein"),
            Some(t4a_pdf::Value::Text(ref s)) if s == "04-1234567" // pii-ok: synthetic test EIN
        ));
        assert!(matches!(
            crate::export::resolve_identity_field(&session, "id.w2.0.employer.name"),
            Some(t4a_pdf::Value::Text(ref s)) if s == "Acme Corp"
        ));

        session
            .set_fact(SetFactRequest {
                id: "id.w2.0.employer.ein".into(),
                value: Some(serde_json::json!("99-9999999")), // pii-ok: synthetic test EIN
            })
            .unwrap();
        assert!(matches!(
            crate::export::resolve_identity_field(&session, "id.w2.0.employer.ein"),
            Some(t4a_pdf::Value::Text(ref s)) if s == "99-9999999" // pii-ok: synthetic test EIN
        ));
    }

    #[test]
    fn ty2026_w2_with_overflow_box12_computes_directly_through_session() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2026,
                states: vec!["pa".into()],
            })
            .unwrap();
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            ("us.taxpayer.dob", serde_json::json!("1985-05-05")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("pa.residency", serde_json::json!("full_year_resident")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "12-3456789".into()), // pii-ok: synthetic test EIN
                    ("1".into(), "90000.00".into()),
                    ("2".into(), "12000.00".into()),
                    ("15".into(), "NY".into()),
                    ("12a.code".into(), "C".into()),
                    ("12a.amount".into(), "200.00".into()),
                    ("12b.code".into(), "D".into()),
                    ("12b.amount".into(), "2000.00".into()),
                    ("12c.code".into(), "DD".into()),
                    ("12c.amount".into(), "12000.00".into()),
                    ("12d.code".into(), "Q".into()),
                    ("12d.amount".into(), "1000.00".into()),
                    ("12.4.code".into(), "TP".into()),
                    ("12.4.amount".into(), "4000.00".into()),
                    ("12.5.code".into(), "TT".into()),
                    ("12.5.amount".into(), "2500.00".into()),
                    ("12.6.code".into(), "E".into()),
                    ("12.6.amount".into(), "1500.00".into()),
                ]),
            })
            .unwrap();

        assert_eq!(session.graph().get_value("us.w2.count"), &Value::Integer(1));
        assert!(session.graph().get_value("us.w2.1.owner").is_absent());
        assert_eq!(
            session.graph().get_value("us.documents.w2_qualified_tips"),
            &Value::Money(t4a_money::Money::from_dollars(4000))
        );
        assert_eq!(
            session
                .graph()
                .get_value("us.documents.w2_qualified_overtime"),
            &Value::Money(t4a_money::Money::from_dollars(2500))
        );
        assert_eq!(
            session.graph().get_value("us.documents.elective_deferrals"),
            &Value::Money(t4a_money::Money::from_dollars(3500))
        );
        assert_eq!(
            session.graph().get_value("pa.pa40.l1a"),
            &Value::Money(t4a_money::Money::from_dollars(93500))
        );
    }

    #[test]
    fn form_1099r_numeric_distribution_code_preserves_enum_and_display_string() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();

        session
            .add_document(AddDocumentRequest {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("payer".into(), "VANGUARD FIDUCIARY TRUST COMPANY".into()),
                    ("1".into(), "7003.27".into()),
                    ("2a".into(), "7003.27".into()),
                    ("7".into(), "2".into()),
                    ("7.ira_sep_simple".into(), "true".into()),
                ]),
            })
            .unwrap();

        assert_eq!(
            session.graph().get_value("us.1099-r.0.box7"),
            &Value::Enum("2".into())
        );

        let docs = session.get_documents();
        assert_eq!(docs.len(), 1);
        assert_eq!(docs[0].data.get("7").map(String::as_str), Some("2"));
        assert_eq!(
            docs[0].data.get("7.ira_sep_simple").map(String::as_str),
            Some("true")
        );

        // Update preserving numeric code "2" and changing to "1" must also stay a code string.
        let doc_id = docs[0].id.clone();
        session
            .update_document(
                &doc_id,
                std::collections::BTreeMap::from([
                    ("1".into(), "7003.27".into()),
                    ("2a".into(), "7003.27".into()),
                    ("7".into(), "1".into()),
                    ("7.ira_sep_simple".into(), "true".into()),
                ]),
            )
            .unwrap();
        let updated = session.get_documents();
        assert_eq!(updated[0].data.get("7").map(String::as_str), Some("1"));
        assert_eq!(
            session.graph().get_value("us.1099-r.0.box7"),
            &Value::Enum("1".into())
        );

        // Legacy saved documents that stored numeric code as Money($2.00) still normalize to "2".
        session.save_file.documents[0]
            .boxes
            .insert("7".into(), Value::Money(t4a_money::Money::from_dollars(2)));
        let legacy_docs = session.get_documents();
        assert_eq!(legacy_docs[0].data.get("7").map(String::as_str), Some("2"));
    }

    #[test]
    fn update_document_with_owner_rebinds_mfj_1099r_to_spouse_and_rejects_invalid_owner() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([("1".into(), "12000.00".into())]),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([("1".into(), "8500.00".into())]),
            })
            .unwrap();

        let docs = session.get_documents();
        assert_eq!(docs.len(), 2);
        let second_id = docs[1].id.clone();

        session
            .update_document_with_owner(
                &second_id,
                std::collections::BTreeMap::from([("1".into(), "8500.00".into())]),
                Some("spouse".into()),
            )
            .unwrap();

        let updated = session.get_documents();
        assert_eq!(updated[0].owner, "taxpayer");
        assert_eq!(updated[1].owner, "spouse");
        assert_eq!(
            session.graph().get_value("us.1099-r.0.owner").as_str(),
            Some("taxpayer")
        );
        assert_eq!(
            session.graph().get_value("us.1099-r.1.owner").as_str(),
            Some("spouse")
        );

        let err = session
            .update_document_with_owner(
                &second_id,
                std::collections::BTreeMap::new(),
                Some("invalid_owner".into()),
            )
            .unwrap_err();
        assert!(err.to_string().contains("invalid document owner"));
    }

    #[test]
    fn div_1099_zero_box2c_save_reload_is_clean_and_positive_box2c_is_unsupported() {
        for year in [2025, 2026] {
            let mut session = Session::new();
            session
                .new_return(NewReturnRequest {
                    tax_year: year,
                    states: vec![],
                })
                .unwrap();
            for (id, val) in [
                ("us.filing_status", serde_json::json!("single")),
                (
                    "us.taxpayer.marital_status_dec31",
                    serde_json::json!("never_married"),
                ),
                ("us.taxpayer.dob", serde_json::json!("1988-05-20")),
                (
                    "us.taxpayer.ssn_valid_for_employment",
                    serde_json::json!(true),
                ),
                ("us.eic.opt_out", serde_json::json!(true)),
            ] {
                session
                    .set_fact(SetFactRequest {
                        id: id.into(),
                        value: Some(val),
                    })
                    .unwrap();
            }

            // Simulate a brokerage-imported 1099-DIV with explicit "0.00" in Box 2c and Box 7.
            session
                .add_document(AddDocumentRequest {
                    kind: "1099-div".into(),
                    owner: "taxpayer".into(),
                    boxes: std::collections::BTreeMap::from([
                        ("payer".into(), "Synthetic Brokerage LLC".into()),
                        ("1a".into(), "5200.00".into()),
                        ("1b".into(), "4100.00".into()),
                        ("2a".into(), "0.00".into()),
                        ("2b".into(), "0.00".into()),
                        ("2c".into(), "0.00".into()),
                        ("2d".into(), "0.00".into()),
                        ("4".into(), "0.00".into()),
                        ("5".into(), "180.00".into()),
                        ("7".into(), "0.00".into()),
                    ]),
                })
                .unwrap();

            // Round-trip through encrypted .t4a bytes (covers reopening previously saved returns).
            let bytes = session.save_return_bytes(None).unwrap();
            let mut reopened = Session::new();
            reopened.open_return_bytes(&bytes, None).unwrap();

            let diags = reopened.get_diagnostics().unwrap();
            assert!(
                !diags.iter().any(|d| d
                    .ids
                    .iter()
                    .any(|id| id.contains("box2c") || id.contains("foreign_tax"))),
                "TY{year}: unexpected box2c/foreign_tax diagnostic for $0.00 boxes: {diags:?}"
            );

            // Setting positive Box 2c must emit Unsupported targeting us.1099-div.0.box2c.
            let doc_id = reopened.get_documents()[0].id.clone();
            reopened
                .update_document(
                    &doc_id,
                    std::collections::BTreeMap::from([
                        ("1a".into(), "5200.00".into()),
                        ("2a".into(), "500.00".into()),
                        ("2c".into(), "125.00".into()),
                    ]),
                )
                .unwrap();
            let pos_diags = reopened.get_diagnostics().unwrap();
            assert!(
                pos_diags.iter().any(|d| {
                    d.severity == t4a_graph::Severity::Unsupported
                        && d.ids.iter().any(|id| id == "us.1099-div.0.box2c")
                }),
                "TY{year}: expected Unsupported diagnostic for positive Box 2c, got: {pos_diags:?}"
            );

            // Clearing Box 2c back to 0.00 immediately clears the Unsupported diagnostic.
            reopened
                .update_document(
                    &doc_id,
                    std::collections::BTreeMap::from([
                        ("1a".into(), "5200.00".into()),
                        ("2a".into(), "500.00".into()),
                        ("2c".into(), "0.00".into()),
                    ]),
                )
                .unwrap();
            let cleared_diags = reopened.get_diagnostics().unwrap();
            assert!(
                !cleared_diags
                    .iter()
                    .any(|d| d.ids.iter().any(|id| id.contains("box2c"))),
                "TY{year}: expected box2c diagnostic to clear at $0.00, got: {cleared_diags:?}"
            );
        }
    }

    #[test]
    fn document_foreign_tax_creditability_clears_statement_diagnostic_and_persists() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("single"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1990-04-15")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }

        // 1099-DIV with positive Box 7 requires per-statement creditability confirmation.
        session
            .add_document(AddDocumentRequest {
                kind: "1099-div".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("payer".into(), "Synthetic Brokerage LLC".into()),
                    ("1a".into(), "3000.00".into()),
                    ("1b".into(), "2500.00".into()),
                    ("7".into(), "24.50".into()),
                ]),
            })
            .unwrap();

        let before = session.get_diagnostics().unwrap();
        assert!(
            before.iter().any(|d| {
                d.severity == t4a_graph::Severity::Unsupported
                    && d.ids
                        .iter()
                        .any(|id| id == "us.1099-div.0.foreign_tax.is_eligible")
            }),
            "expected per-statement foreign_tax creditability diagnostic, got: {before:?}"
        );

        // Confirm creditability and explicit $0.00 disallowances directly on the document.
        let div_id = session.get_documents()[0].id.clone();
        let delta = session
            .update_document(
                &div_id,
                std::collections::BTreeMap::from([
                    ("payer".into(), "Synthetic Brokerage LLC".into()),
                    ("1a".into(), "3000.00".into()),
                    ("1b".into(), "2500.00".into()),
                    ("7".into(), "24.50".into()),
                    ("foreign_tax.is_eligible".into(), "true".into()),
                    ("foreign_tax.refundable_excess".into(), "0.00".into()),
                    ("foreign_tax.related_payment_tax".into(), "0.00".into()),
                ]),
            )
            .unwrap();
        assert!(delta.diagnostics_changed);

        let after = session.get_diagnostics().unwrap();
        assert!(
            !after.iter().any(|d| d
                .ids
                .iter()
                .any(|id| id.starts_with("us.1099-div.0.foreign_tax."))),
            "expected statement foreign_tax diagnostic to clear, got: {after:?}"
        );
        assert_eq!(
            session.graph().get_value("us.f1116.ws.election.l1"),
            &Value::Money(Money::from_dollars(25))
        );

        // Round-trip through .t4a bytes preserves confirmation and zero statement diagnostics.
        let bytes = session.save_return_bytes(None).unwrap();
        let mut reopened = Session::new();
        reopened.open_return_bytes(&bytes, None).unwrap();
        let docs = reopened.get_documents();
        assert_eq!(
            docs[0]
                .data
                .get("foreign_tax.is_eligible")
                .map(String::as_str),
            Some("true")
        );
        assert_eq!(
            docs[0]
                .data
                .get("foreign_tax.refundable_excess")
                .map(String::as_str),
            Some("0.00")
        );
        assert!(
            !reopened.get_diagnostics().unwrap().iter().any(|d| d
                .ids
                .iter()
                .any(|id| id.starts_with("us.1099-div.0.foreign_tax."))),
            "expected statement foreign_tax diagnostic to stay cleared after reopen"
        );

        // Legacy save_file.facts shadowing a 1099-INT statement is exposed in get_documents()
        // and superseded cleanly when updated through update_document().
        reopened
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("payer".into(), "Synthetic Bank".into()),
                    ("1".into(), "400.00".into()),
                    ("6".into(), "12.00".into()),
                ]),
            })
            .unwrap();
        reopened
            .set_fact(SetFactRequest {
                id: "us.1099-int.0.foreign_tax.is_eligible".into(),
                value: Some(serde_json::json!(false)),
            })
            .unwrap();
        let int_view = reopened
            .get_documents()
            .into_iter()
            .find(|d| d.kind == "1099-int")
            .unwrap();
        assert_eq!(
            int_view
                .data
                .get("foreign_tax.is_eligible")
                .map(String::as_str),
            Some("false")
        );
        reopened
            .update_document(
                &int_view.id,
                std::collections::BTreeMap::from([
                    ("payer".into(), "Synthetic Bank".into()),
                    ("1".into(), "400.00".into()),
                    ("6".into(), "12.00".into()),
                    ("foreign_tax.is_eligible".into(), "true".into()),
                    ("foreign_tax.refundable_excess".into(), "2.00".into()),
                    ("foreign_tax.related_payment_tax".into(), "0.00".into()),
                ]),
            )
            .unwrap();
        assert!(
            !reopened.get_diagnostics().unwrap().iter().any(|d| d
                .ids
                .iter()
                .any(|id| id.starts_with("us.1099-int.0.foreign_tax."))),
            "expected 1099-INT statement diagnostic to clear after overriding shadowed fact"
        );
        assert_eq!(
            reopened.graph().get_value("us.f1116.ws.election.l1"),
            &Value::Money(Money::from_dollars(35))
        );
    }

    #[test]
    fn schedule_c_interview_enriches_owner_plain_labels_and_routes_spouse_se_tax() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("mfj")),
            })
            .unwrap();
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.schc".into(),
            })
            .unwrap();

        let page = session
            .get_interview(GetInterviewRequest {
                section: Some("federal".into()),
            })
            .unwrap();
        let schc = page
            .groups
            .iter()
            .find(|g| g.kind == "us.schc")
            .expect("us.schc group");
        let qs = &schc.instances[0].questions;

        let owner_q = qs
            .iter()
            .find(|q| q.fact == "us.schc.0.owner")
            .expect("owner question");
        assert_eq!(owner_q.kind, t4a_model::QuestionKind::Choice);
        let choice_vals: Vec<&str> = owner_q
            .choices
            .as_ref()
            .unwrap()
            .iter()
            .map(|c| c.value.as_str())
            .collect();
        assert_eq!(choice_vals, vec!["taxpayer", "spouse"]);

        let l19_q = qs
            .iter()
            .find(|q| q.fact == "us.schc.0.exp.l19")
            .expect("exp.l19 question");
        assert_eq!(l19_q.label, "Pension and profit-sharing plans (Line 19)");

        let l22_q = qs
            .iter()
            .find(|q| q.fact == "us.schc.0.exp.l22")
            .expect("exp.l22 question");
        assert!(l22_q.label.contains("Supplies"));

        let acct_q = qs
            .iter()
            .find(|q| q.fact == "us.schc.0.accounting_method")
            .expect("accounting_method question");
        assert_eq!(acct_q.kind, t4a_model::QuestionKind::Choice);

        let mat_q = qs
            .iter()
            .find(|q| q.fact == "us.schc.0.materially_participated")
            .expect("materially_participated question");
        assert_eq!(mat_q.kind, t4a_model::QuestionKind::Bool);

        // Assign spouse private music instruction business with NAICS code "611000" (stays Text!),
        // $12,000 tuition receipts, and $850 supplies/textbooks.
        for (id, value) in [
            ("us.schc.0.owner", serde_json::json!("spouse")),
            (
                "us.schc.0.l0.business.activity",
                serde_json::json!("Private music instruction"),
            ),
            ("us.schc.0.l0.business.code", serde_json::json!("611000")),
            ("us.schc.0.gross_receipts", serde_json::json!("12000.00")),
            ("us.schc.0.exp.l22", serde_json::json!("850.00")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }

        assert_eq!(
            session.graph().get_value("us.schc.0.owner").as_str(),
            Some("spouse")
        );
        assert_eq!(
            session
                .graph()
                .get_value("us.schc.0.l0.business.code")
                .as_str(),
            Some("611000")
        );
        assert_eq!(
            session.graph().get_value("us.schc.0.l31"),
            &Value::Money(Money::from_dollars(11_150))
        );
        // Spouse Schedule SE receives the profit, not taxpayer Schedule SE.
        assert_eq!(
            session.graph().get_value("us.schse.taxpayer.l2"),
            &Value::Money(Money::ZERO)
        );
        assert_eq!(
            session.graph().get_value("us.schse.spouse.l2"),
            &Value::Money(Money::from_dollars(11_150))
        );
    }

    #[test]
    fn cross_form_interview_enrichment_fixes_types_plain_labels_and_hides_rental_derived_outputs() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("married_filing_jointly")),
            })
            .unwrap();

        // Add business + nested vehicle, student, dependent, and rental property
        for group in [
            "us.schc",
            "us.schc.0.vehicle",
            "us.edu.student",
            "us.person",
            "us.rental.property",
        ] {
            session
                .add_group_instance(AddGroupInstanceRequest {
                    group: group.into(),
                })
                .unwrap();
        }

        let page = session
            .get_interview(GetInterviewRequest {
                section: Some("federal".into()),
            })
            .unwrap();

        // 1. Schedule C nested vehicle: miles_business is Count (not Money) and computes mileage deduction
        let schc = page.groups.iter().find(|g| g.kind == "us.schc").unwrap();
        let vehicle = schc.instances[0]
            .groups
            .iter()
            .find(|g| g.kind == "us.schc.vehicle")
            .unwrap();
        let vqs = &vehicle.instances[0].questions;
        let miles_q = vqs
            .iter()
            .find(|q| q.fact == "us.schc.0.vehicle.0.miles_business")
            .expect("miles_business question");
        assert_eq!(miles_q.kind, t4a_model::QuestionKind::Count);
        assert!(miles_q.label.contains("Business miles driven"));

        let actual_q = vqs
            .iter()
            .find(|q| q.fact == "us.schc.0.vehicle.0.used_actual_first_year")
            .expect("used_actual_first_year question");
        assert_eq!(actual_q.kind, t4a_model::QuestionKind::Bool);

        // Entering 1000 business miles must compute real mileage deduction (1000 * $0.70 = $700)
        session
            .set_fact(SetFactRequest {
                id: "us.schc.0.gross_receipts".into(),
                value: Some(serde_json::json!("5000.00")),
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.schc.0.vehicle.0.miles_business".into(),
                value: Some(serde_json::json!(1000)),
            })
            .unwrap();
        assert_eq!(
            session.graph().get_value("us.schc.0.l9"),
            &Value::Money(Money::from_dollars(700))
        );

        // 2. Dependent tiebreaker max_eligible_parent_agi is Money (was broken Bool)
        let persons = page.groups.iter().find(|g| g.kind == "us.person").unwrap();
        let max_agi_q = persons.instances[0]
            .questions
            .iter()
            .find(|q| q.fact == "us.person.0.max_eligible_parent_agi")
            .expect("max_eligible_parent_agi question");
        assert_eq!(max_agi_q.kind, t4a_model::QuestionKind::Money);

        // 3. Education student QEE and academic periods have distinct plain labels
        let students = page
            .groups
            .iter()
            .find(|g| g.kind == "us.edu.student")
            .unwrap();
        let qee_q = students.instances[0]
            .questions
            .iter()
            .find(|q| q.fact == "us.edu.student.0.qee_paid_2025")
            .expect("qee_paid_2025 question");
        assert!(qee_q.label.contains("Qualified education expenses"));
        let p1_q = students.instances[0]
            .questions
            .iter()
            .find(|q| q.fact == "us.edu.student.0.period.0.qee_paid_2025")
            .expect("period 0 question");
        assert!(p1_q.label.contains("Academic period 1"));

        // 4. Rental property excludes computed derived outputs (l18, l20, l21, l22, FTB 3885A l6..l8b)
        let rentals = page
            .groups
            .iter()
            .find(|g| g.kind == "us.rental.property")
            .unwrap();
        let rqs = &rentals.instances[0].questions;
        assert!(rqs.iter().any(|q| q.fact == "us.rental.property.0.l3"));
        assert!(
            rqs.iter()
                .any(|q| q.fact == "us.rental.property.0.l18_user")
        );
        for computed in [
            "us.rental.property.0.l18",
            "us.rental.property.0.l20",
            "us.rental.property.0.l21",
            "us.rental.property.0.l22",
            "us.rental.property.0.unallowed_loss_carryforward",
            "ca.ftb3885a.0.l6",
        ] {
            assert!(
                !rqs.iter().any(|q| q.fact == computed),
                "computed line {computed} must not appear as an editable interview input"
            );
        }

        // Rental group header & every key rental question carry plain-English help with concrete examples
        assert!(
            rentals.help.contains("Example:") && rentals.help.contains("foreign"),
            "us.rental.property group help should explain U.S./foreign rentals with Example:"
        );
        let loc_q = rqs
            .iter()
            .find(|q| q.fact == "us.rental.property.0.is_foreign")
            .expect("is_foreign question");
        assert_eq!(loc_q.label, "Where is this rental property located?");
        for q in rqs {
            assert!(
                !q.label.starts_with("Rental property ")
                    && !q.label.starts_with("Rental Property "),
                "rental question {} should omit redundant property prefix, got {:?}",
                q.fact,
                q.label
            );
        }
        assert_eq!(
            rqs.iter()
                .find(|q| q.fact == "us.rental.property.0.l3")
                .unwrap()
                .label,
            "Rents received (Line 3)"
        );
        assert_eq!(
            rqs.iter()
                .find(|q| q.fact == "us.rental.property.0.l14")
                .unwrap()
                .label,
            "Repairs (Line 14)"
        );
        for suffix in [
            "us.rental.property.0.is_foreign",
            "us.rental.property.0.property_type",
            "us.rental.property.0.fair_rental_days",
            "us.rental.property.0.personal_use_days",
            "us.rental.property.0.qjv",
            "us.rental.property.0.active_participation",
            "us.rental.property.0.l3",
            "us.rental.property.0.l4",
            "us.rental.property.0.l5",
            "us.rental.property.0.l6",
            "us.rental.property.0.l7",
            "us.rental.property.0.l8",
            "us.rental.property.0.l9",
            "us.rental.property.0.l10",
            "us.rental.property.0.l11",
            "us.rental.property.0.l12",
            "us.rental.property.0.l13",
            "us.rental.property.0.l14",
            "us.rental.property.0.l15",
            "us.rental.property.0.l16",
            "us.rental.property.0.l17",
            "us.rental.property.0.l18_user",
            "us.rental.property.0.l19",
            "us.rental.property.0.building_basis",
            "us.rental.property.0.placed_in_service_year",
            "us.rental.property.0.placed_in_service_month",
            "us.rental.property.0.prior_depreciation",
            "ca.rental.property.0.prior_unallowed_loss",
            "ca.rental.property.0.ca_depreciation_override",
            "ca.rental.property.0.ca_basis_depreciation",
            "ca.rental.property.0.ca_recovery_period_years",
            "ca.rental.property.0.bonus_depreciation",
            "ca.rental.property.0.section_179",
        ] {
            let q = rqs
                .iter()
                .find(|q| q.fact == suffix)
                .unwrap_or_else(|| panic!("missing rental question {suffix}"));
            let help = q
                .help
                .as_deref()
                .unwrap_or_else(|| panic!("missing help on {suffix}"));
            assert!(
                help.contains("Example:") && help.len() >= 80,
                "expected plain-English help with Example: on {suffix}, got: {help:?}"
            );
        }

        // 5. Top-level Form 8283, Prior-Year Safe Harbor, Capital Loss, Schedule A taxes, Car Loan
        let f8283_donee = page
            .questions
            .iter()
            .find(|q| q.fact == "us.f8283.a.l1.0.donee")
            .expect("f8283 donee");
        assert!(f8283_donee.label.contains("Charity / donee"));

        let prior_12m = page
            .questions
            .iter()
            .find(|q| q.fact == "us.prior.return_filed_12_months")
            .expect("prior.return_filed_12_months");
        assert_eq!(prior_12m.kind, t4a_model::QuestionKind::Bool);

        let schd_l7 = page
            .questions
            .iter()
            .find(|q| q.fact == "us.capital_loss.prior.schd_l7")
            .expect("schd_l7");
        assert!(schd_l7.label.contains("Schedule D Line 7"));

        let scha_re = page
            .questions
            .iter()
            .find(|q| q.fact == "us.scha.taxes.real_estate")
            .expect("scha.taxes.real_estate");
        assert!(scha_re.label.contains("real estate"));

        let car_loan = page
            .questions
            .iter()
            .find(|q| q.fact == "us.car_loan.0.interest_paid")
            .expect("car_loan.0.interest_paid");
        assert!(car_loan.label.contains("Vehicle 1"));

        // 6. Schedule E Question B is conditioned on Question A == true
        let has_line_b = |s: &Session| {
            s.get_interview(GetInterviewRequest {
                section: Some("federal".into()),
            })
            .unwrap()
            .questions
            .iter()
            .any(|q| q.fact == "us.sche.line_b_1099_filed")
        };
        assert!(
            !has_line_b(&session),
            "Schedule E Question B must stay hidden before Question A is answered"
        );
        session
            .set_fact(SetFactRequest {
                id: "us.sche.line_a_1099_required".into(),
                value: Some(serde_json::json!(false)),
            })
            .unwrap();
        assert!(
            !has_line_b(&session),
            "Schedule E Question B must stay hidden when Question A is No"
        );
        session
            .set_fact(SetFactRequest {
                id: "us.sche.line_a_1099_required".into(),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();
        assert!(
            has_line_b(&session),
            "Schedule E Question B must appear once Question A is Yes"
        );
        session
            .set_fact(SetFactRequest {
                id: "us.sche.line_a_1099_required".into(),
                value: Some(serde_json::json!(false)),
            })
            .unwrap();
        assert!(
            !has_line_b(&session),
            "Schedule E Question B must disappear again when Question A changes back to No"
        );
    }

    #[test]
    fn remove_rental_property_drops_and_renumbers_rental_depreciation_history() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.rental.property".into(),
            })
            .unwrap();
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.rental.property".into(),
            })
            .unwrap();
        session.set_carryover_history(Some(t4a_model::CarryoverHistory {
            rental_assets: vec![
                t4a_model::RentalDepreciationHistory {
                    property_index: 0,
                    purchase_price: t4a_money::Money::from_dollars(300_000),
                    land_value: t4a_money::Money::from_dollars(100_000),
                    building_basis: t4a_money::Money::from_dollars(200_000),
                    ..Default::default()
                },
                t4a_model::RentalDepreciationHistory {
                    property_index: 1,
                    purchase_price: t4a_money::Money::from_dollars(500_000),
                    land_value: t4a_money::Money::from_dollars(150_000),
                    building_basis: t4a_money::Money::from_dollars(350_000),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }));

        session
            .remove_group_instance(RemoveGroupInstanceRequest {
                group: "us.rental.property".into(),
                index: 0,
            })
            .unwrap();

        let assets = &session.carryover_history().unwrap().rental_assets;
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].property_index, 0);
        assert_eq!(
            assets[0].purchase_price,
            t4a_money::Money::from_dollars(500_000)
        );
        assert_eq!(
            assets[0].building_basis,
            t4a_money::Money::from_dollars(350_000)
        );

        session
            .remove_group_instance(RemoveGroupInstanceRequest {
                group: "us.rental.property".into(),
                index: 0,
            })
            .unwrap();
        assert!(session.carryover_history().is_none());
    }

    #[test]
    fn joint_1099_div_is_supported_on_mfj_ty2025_and_refused_on_single() {
        let mut mfj = Session::new();
        mfj.new_return(NewReturnRequest {
            tax_year: 2025,
            states: vec![],
        })
        .unwrap();
        mfj.set_fact(SetFactRequest {
            id: "us.filing_status".into(),
            value: Some(serde_json::json!("mfj")),
        })
        .unwrap();
        mfj.add_document(AddDocumentRequest {
            kind: "1099-div".into(),
            owner: "joint".into(),
            boxes: std::collections::BTreeMap::from([
                ("payer_name".into(), "Pacific Index Brokerage".into()),
                ("1a".into(), "2450.00".into()),
            ]),
        })
        .unwrap();
        let mfj_diags = mfj.get_diagnostics().unwrap();
        assert!(
            !mfj_diags
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.1099-div.0.owner")),
            "unexpected owner diagnostic on MFJ joint 1099-DIV: {mfj_diags:?}"
        );
        assert_eq!(mfj.get_documents()[0].owner, "joint");

        let mut single = Session::new();
        single
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        single
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        single
            .add_document(AddDocumentRequest {
                kind: "1099-div".into(),
                owner: "joint".into(),
                boxes: std::collections::BTreeMap::from([("1a".into(), "500.00".into())]),
            })
            .unwrap();
        let single_diags = single.get_diagnostics().unwrap();
        assert!(
            single_diags
                .iter()
                .any(|d| d.ids.iter().any(|id| id == "us.1099-div.0.owner")),
            "expected owner diagnostic on Single joint 1099-DIV: {single_diags:?}"
        );
    }

    #[test]
    fn ty2025_w2_box14_ca_sdi_suppressed_on_std_deduction_and_unrecognized_is_humanized() {
        let mut sdi_session = Session::new();
        sdi_session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        sdi_session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        sdi_session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1".into(), "54200.00".into()),
                    ("2".into(), "5100.00".into()),
                    ("14.0.label".into(), "CA SDI".into()),
                    ("14.0.amount".into(), "596.20".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "54200.00".into()),
                    ("17".into(), "2180.00".into()),
                ]),
            })
            .unwrap();
        let sdi_diags = sdi_session.get_diagnostics().unwrap();
        assert!(
            !sdi_diags
                .iter()
                .any(|d| d.ids.iter().any(|id| id.ends_with(".box14"))),
            "CA SDI should not emit blocking Box 14 diagnostic on standard-deduction TY2025 return: {sdi_diags:?}"
        );
        // CA SDI flows natively into Federal Schedule A Line 5a (2180.00 + 596.20 = 2776.20,
        // rounded to whole dollars: 2776.00) and California Schedule CA Part II Line 5a Column B subtraction.
        assert_eq!(
            sdi_session.explain("us.scha.l5a").unwrap().value.as_deref(),
            Some("2776.00")
        );
        assert_eq!(
            sdi_session
                .explain("ca.schca.s2.l5a.b")
                .unwrap()
                .value
                .as_deref(),
            Some("2776.00")
        );
        // Itemizing still keeps zero Box 14 Unsupported diagnostics.
        sdi_session
            .set_fact(SetFactRequest {
                id: "us.scha.taxes.real_estate".into(),
                value: Some(serde_json::json!("10000.00")),
            })
            .unwrap();
        sdi_session
            .set_fact(SetFactRequest {
                id: "us.scha.charity.cash_first.0.amount".into(),
                value: Some(serde_json::json!("10000.00")),
            })
            .unwrap();
        let itemized_sdi_diags = sdi_session.get_diagnostics().unwrap();
        assert!(
            !itemized_sdi_diags
                .iter()
                .any(|d| d.ids.iter().any(|id| id.ends_with(".box14"))),
            "CA SDI should not emit blocking Box 14 diagnostic on itemized TY2025 return: {itemized_sdi_diags:?}"
        );

        let mut union_session = Session::new();
        union_session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        union_session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        union_session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1".into(), "54200.00".into()),
                    ("14.0.label".into(), "Union dues".into()),
                    ("14.0.amount".into(), "120.00".into()),
                    ("15".into(), "CA".into()),
                ]),
            })
            .unwrap();
        let union_diags = union_session.get_diagnostics().unwrap();
        let box14_diag = union_diags
            .iter()
            .find(|d| d.ids.iter().any(|id| id.ends_with(".box14")))
            .expect("unrecognized Box 14 should remain blocking");
        assert!(
            !box14_diag.message.contains("us.w2."),
            "diagnostic message must not leak raw fact ID: {}",
            box14_diag.message
        );
    }

    #[test]
    fn duplicate_foreign_tax_diagnostics_merge_ids_into_single_row() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-div".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1a".into(), "1000.00".into()),
                    ("7".into(), "25.00".into()),
                ]),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-int".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1".into(), "500.00".into()),
                    ("6".into(), "15.00".into()),
                ]),
            })
            .unwrap();
        let diags = session.get_diagnostics().unwrap();
        let mut seen = std::collections::HashSet::new();
        for d in &diags {
            assert!(
                seen.insert((d.severity, d.message.clone(), d.citation.clone())),
                "duplicate diagnostic message/citation remained: {d:?}"
            );
        }
    }

    #[test]
    fn ty2025_f8995a_and_ca_schp_and_5498sa_compute_cleanly_end_to_end() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("mfj")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1988-04-15")),
            ("us.spouse.dob", serde_json::json!("1989-07-20")),
            ("ca.residency", serde_json::json!("full_year_resident")),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("ca.itemized.property_taxes", serde_json::json!("12000.00")),
            (
                "ca.itemized.mortgage_interest",
                serde_json::json!("20000.00"),
            ),
            (
                "ca.itemized.mortgage_eligibility_confirmed",
                serde_json::json!(true),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("b".into(), "00-0000001".into()), // pii-ok: synthetic EIN
                    ("c".into(), "Synthetic Tech Corp".into()),
                    ("1".into(), "625000.00".into()),
                    ("2".into(), "140000.00".into()),
                    ("15".into(), "CA".into()),
                    ("16".into(), "625000.00".into()),
                    ("17".into(), "52000.00".into()),
                ]),
            })
            .unwrap();
        // Form 5498-SA with omitted Box 6 defaults cleanly to HSA.
        session
            .add_document(AddDocumentRequest {
                kind: "5498-sa".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("2".into(), "4300.00".into()),
                    ("5".into(), "12500.00".into()),
                ]),
            })
            .unwrap();
        // Form 1099-DIV with Box 5 qualified REIT dividends ($1,000 -> 20% = $200 QBI).
        session
            .add_document(AddDocumentRequest {
                kind: "1099-div".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1a".into(), "1000.00".into()),
                    ("5".into(), "1000.00".into()),
                ]),
            })
            .unwrap();
        // Small Schedule C business with $0 W-2 wages and $0 UBIA.
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.schc".into(),
            })
            .unwrap();
        for (id, val) in [
            ("us.schc.0.owner", serde_json::json!("spouse")),
            (
                "us.schc.0.l0.business.activity",
                serde_json::json!("Piano Private Tutoring"),
            ),
            ("us.schc.0.gross_receipts", serde_json::json!("2100.00")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }

        let diags = session.get_diagnostics().unwrap();
        assert!(
            !diags.iter().any(|d| matches!(
                d.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )),
            "expected zero blocking diagnostics: {diags:?}"
        );
        // Form 8995-A computes 20% * $1,000 REIT dividends = $200 on Form 1040 Line 13a.
        assert_eq!(
            session.explain("us.f1040.l13a").unwrap().value.as_deref(),
            Some("200.00")
        );
        assert_eq!(
            session.explain("ca.f540.l61").unwrap().value.as_deref(),
            Some("0.00")
        );

        // Save/reopen roundtrip preserves clean state and legacy confirmation fact loads harmlessly.
        session
            .set_fact(SetFactRequest {
                id: crate::schc_interview::QBI_F8995A_ZERO_CONFIRMED_FACT.into(),
                value: Some(serde_json::json!(true)),
            })
            .unwrap();
        let dir = std::env::temp_dir().join(format!("t4a_qbi_f8995a_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let save_path = dir.join("f8995a.t4a");
        session
            .save_return(SaveReturnRequest {
                path: save_path.to_string_lossy().into_owned(),
                passphrase: None,
            })
            .unwrap();
        let mut reopened = Session::new();
        reopened
            .open_return(OpenReturnRequest {
                path: save_path.to_string_lossy().into_owned(),
                passphrase: None,
            })
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let reopened_diags = reopened.get_diagnostics().unwrap();
        assert!(
            !reopened_diags.iter().any(|d| matches!(
                d.severity,
                t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
            )),
            "expected zero blocking diagnostics after reopen: {reopened_diags:?}"
        );
        assert_eq!(
            reopened.explain("us.f1040.l13a").unwrap().value.as_deref(),
            Some("200.00")
        );
    }

    #[test]
    fn ty2025_qcd_and_form_1116_end_to_end_session_and_form_view() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.taxpayer.dob".into(),
                value: Some(serde_json::json!("1954-04-10")),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([("1".into(), "85000.00".into())]),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-r".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1".into(), "20000.00".into()),
                    ("2a".into(), "20000.00".into()),
                    ("7".into(), "7".into()),
                    ("7.ira_sep_simple".into(), "true".into()),
                    ("has_qcd".into(), "true".into()),
                    ("qcd_amount".into(), "8000.00".into()),
                ]),
            })
            .unwrap();
        session
            .add_document(AddDocumentRequest {
                kind: "1099-div".into(),
                owner: "taxpayer".into(),
                boxes: std::collections::BTreeMap::from([
                    ("1a".into(), "12000.00".into()),
                    ("7".into(), "450.00".into()),
                    ("foreign_tax.is_eligible".into(), "true".into()),
                    ("foreign_tax.refundable_excess".into(), "0.00".into()),
                    ("foreign_tax.related_payment_tax".into(), "0.00".into()),
                ]),
            })
            .unwrap();
        session
            .set_fact(SetFactRequest {
                id: "us.f1116.passive.gross_foreign_income".into(),
                value: Some(serde_json::json!("4500.00")),
            })
            .unwrap();
        assert_eq!(
            session
                .explain("us.ira.taxpayer.qcd_excluded")
                .unwrap()
                .value
                .as_deref(),
            Some("8000.00")
        );
        assert_eq!(
            session.explain("us.f1040.l4b").unwrap().value.as_deref(),
            Some("12000.00")
        );
        assert!(
            session
                .list_forms()
                .iter()
                .any(|f| f.id == "us.f1116" && f.label.contains("1116"))
        );
        let form = session
            .get_form(GetFormRequest {
                form: "us.f1116".into(),
            })
            .unwrap();
        assert!(form.lines.iter().any(|l| l.id == "us.f1116.l35"));
        let l35 = session.explain("us.f1116.l35").unwrap().value.unwrap();
        assert_ne!(l35, "0.00");
        assert_eq!(
            session.explain("us.sch3.l1").unwrap().value.as_deref(),
            Some(l35.as_str())
        );
    }

    #[test]
    fn ty2025_us_ca_k1_and_f8962_session_zero_blocking_diagnostics() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec!["ca".into()],
            })
            .unwrap();
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-04-10")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.taxpayer.state", serde_json::json!("CA")),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("ca.residency", serde_json::json!("full_year")),
            ("ca.health_coverage.full_year", serde_json::json!(true)),
            ("us.k1.0.entity_type", serde_json::json!("1065")),
            ("us.k1.0.materially_participated", serde_json::json!(true)),
            ("us.k1.0.ordinary_income", serde_json::json!("25000.00")),
            ("us.k1.0.amt_items", serde_json::json!("0.00")),
            ("us.1095a.0.annual.a", serde_json::json!("8000.00")),
            ("us.1095a.0.annual.b", serde_json::json!("7200.00")),
            ("us.1095a.0.annual.c", serde_json::json!("4000.00")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }

        let diags = session.diagnostics();
        let blocking: Vec<_> = diags
            .iter()
            .filter(|d| {
                matches!(
                    d.severity,
                    t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
                )
            })
            .collect();
        assert!(
            blocking.is_empty(),
            "unexpected blocking diagnostics on TY2025 US+CA K-1 + 8962 return: {blocking:?}"
        );

        let forms = session.list_forms();
        assert!(forms.iter().any(|f| f.id == "us.k1"));
        assert!(forms.iter().any(|f| f.id == "us.f8962"));

        let k1_form = session
            .get_form(GetFormRequest {
                form: "us.k1".into(),
            })
            .unwrap();
        assert!(
            k1_form
                .lines
                .iter()
                .any(|l| l.id == "us.k1.part2.nonpassive_income")
        );
        let f8962_form = session
            .get_form(GetFormRequest {
                form: "us.f8962".into(),
            })
            .unwrap();
        assert!(f8962_form.lines.iter().any(|l| l.id == "us.f8962.l26"));
        assert_eq!(
            session.explain("us.f8962.l6").unwrap().value.as_deref(),
            Some("false")
        );
    }

    #[test]
    fn ty2025_batch3_forms_4797_8829_461_schh_session_and_forms_view() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        session
            .add_group_instance(AddGroupInstanceRequest {
                group: "us.schc".into(),
            })
            .unwrap();
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1982-05-12")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            // Schedule C business using Form 8829 actual expenses (10% of home)
            ("us.schc.0.owner", serde_json::json!("taxpayer")),
            ("us.schc.0.gross_receipts", serde_json::json!("40000.00")),
            ("us.schc.0.home.method", serde_json::json!("form8829")),
            ("us.f8829.0.schc_idx", serde_json::json!(0)),
            ("us.f8829.0.business_sqft", serde_json::json!(200)),
            ("us.f8829.0.total_sqft", serde_json::json!(2000)),
            ("us.f8829.0.utilities_b", serde_json::json!("3000.00")),
            // Form 4797 Section 1245 sale
            (
                "us.f4797.sale.0.property_type",
                serde_json::json!("sec1245"),
            ),
            ("us.f4797.sale.0.held_over_1_year", serde_json::json!(true)),
            (
                "us.f4797.sale.0.gross_sales_price",
                serde_json::json!("10000.00"),
            ),
            ("us.f4797.sale.0.cost_basis", serde_json::json!("8000.00")),
            (
                "us.f4797.sale.0.depreciation_allowed",
                serde_json::json!("3000.00"),
            ),
            // Schedule H household employee over $2,800 threshold
            (
                "us.schh.taxpayer.employees.0.cash_wages",
                serde_json::json!("4000.00"),
            ),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }
        let diags = session.diagnostics();
        let blocking: Vec<_> = diags
            .iter()
            .filter(|d| {
                matches!(
                    d.severity,
                    t4a_graph::Severity::Error | t4a_graph::Severity::Unsupported
                )
            })
            .collect();
        assert!(
            blocking.is_empty(),
            "unexpected blocking diags: {blocking:?}"
        );

        let form_ids: Vec<_> = session.list_forms().into_iter().map(|f| f.id).collect();
        for fid in ["us.f4797", "us.f8829", "us.f461", "us.schh"] {
            assert!(
                form_ids.iter().any(|id| id == fid),
                "missing {fid} in {form_ids:?}"
            );
            let view = session
                .get_form(GetFormRequest { form: fid.into() })
                .unwrap();
            assert!(!view.lines.is_empty(), "empty lines for {fid}");
        }
        assert_eq!(
            session.explain("us.f8829.0.l36").unwrap().value.as_deref(),
            Some("300.00")
        );
        assert_eq!(
            session.explain("us.f4797.l18b").unwrap().value.as_deref(),
            Some("3000.00")
        );
        assert_eq!(
            session.explain("us.schh.l26").unwrap().value.as_deref(),
            Some("612.00")
        );
        assert_eq!(
            session.explain("us.sch2.l9").unwrap().value.as_deref(),
            Some("612.00")
        );
    }

    #[test]
    fn ty2025_batch4_forms_5695_8839_8814_8615_2555_session_and_forms_view() {
        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, value) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-04-10")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            // Form 5695 Part I (§ 25D) + Part II (§ 25C)
            ("us.f5695.solar_electric", serde_json::json!("10000.00")),
            ("us.f5695.insulation", serde_json::json!("2000.00")),
            // Form 8839 adoption credit ($5,000 refundable)
            (
                "us.f8839.child.0.qualified_expenses",
                serde_json::json!("10000.00"),
            ),
            ("us.f8839.child.0.final_in_2025", serde_json::json!(true)),
            // Form 8814 electing child (gross $4,000 -> $1,300 over $2,700, $135 max tax)
            ("us.f8814.parent_qualifies", serde_json::json!(true)),
            ("us.f8814.child.0.elected", serde_json::json!(true)),
            ("us.f8814.child.0.age_eligible", serde_json::json!(true)),
            ("us.f8814.child.0.not_joint_return", serde_json::json!(true)),
            (
                "us.f8814.child.0.no_withholding_or_est_tax",
                serde_json::json!(true),
            ),
            ("us.f8814.child.0.l1a", serde_json::json!("4000.00")),
            // Form 2555 foreign wages ($150,000, full year 365 days -> $130,000 exclusion)
            ("us.f2555.elected", serde_json::json!(true)),
            ("us.f2555.qualifies_test", serde_json::json!(true)),
            ("us.f2555.qualifying_days", serde_json::json!(365)),
            ("us.f2555.l19", serde_json::json!("150000.00")),
        ] {
            session
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(value),
                })
                .unwrap();
        }
        let form_ids: Vec<_> = session.list_forms().into_iter().map(|f| f.id).collect();
        for fid in ["us.f5695", "us.f8839", "us.f8814", "us.f8615", "us.f2555"] {
            assert!(
                form_ids.iter().any(|id| id == fid),
                "missing {fid} in {form_ids:?}"
            );
            let view = session
                .get_form(GetFormRequest { form: fid.into() })
                .unwrap();
            assert!(!view.lines.is_empty(), "empty lines for {fid}");
        }
        assert_eq!(
            session.explain("us.f5695.l13").unwrap().value.as_deref(),
            Some("3000.00")
        );
        assert_eq!(
            session.explain("us.f5695.l20b").unwrap().value.as_deref(),
            Some("0.00")
        );
        assert_eq!(
            session.explain("us.f8839.l13").unwrap().value.as_deref(),
            Some("5000.00")
        );
        assert_eq!(
            session.explain("us.f1040.l30").unwrap().value.as_deref(),
            Some("5000.00")
        );
        assert_eq!(
            session
                .explain("us.f8814.total_l12")
                .unwrap()
                .value
                .as_deref(),
            Some("1300.00")
        );
        assert_eq!(
            session
                .explain("us.f8814.total_l15")
                .unwrap()
                .value
                .as_deref(),
            Some("135.00")
        );
        assert_eq!(
            session.explain("us.f2555.l45").unwrap().value.as_deref(),
            Some("130000.00")
        );
        assert_eq!(
            session.explain("us.sch1.l8d").unwrap().value.as_deref(),
            Some("-130000.00")
        );
    }
}

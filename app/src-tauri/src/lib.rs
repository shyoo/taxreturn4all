use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use t4a_session::*;
use tauri::{Emitter, Manager};

mod updater;

type EngineState<'a> = tauri::State<'a, Mutex<Session>>;

#[derive(Default)]
struct CloseGuardState {
    has_unsaved_changes: AtomicBool,
    allow_close: AtomicBool,
}

fn should_prevent_close(guard: &CloseGuardState) -> bool {
    !guard.allow_close.load(Ordering::SeqCst) && guard.has_unsaved_changes.load(Ordering::SeqCst)
}

#[derive(Debug, serde::Serialize)]
struct CommandError {
    code: &'static str,
    message: String,
}

impl From<SessionError> for CommandError {
    fn from(error: SessionError) -> Self {
        let code = match &error {
            SessionError::UnsupportedJurisdiction { .. } => "unsupported",
            SessionError::Io(..) => "io",
            SessionError::Serialization(..) => "invalid_data",
            SessionError::Crypto(..) => "crypto",
            SessionError::Graph(..) | SessionError::UnknownFact(..) => "invalid_fact",
            SessionError::RepeatGroup(..) => "invalid_group",
            SessionError::FormNotFound(..)
            | SessionError::DocumentNotFound(..)
            | SessionError::LineNotFound(..) => "not_found",
        };
        Self {
            code,
            message: error.to_string(),
        }
    }
}

impl From<t4a_import::ImportError> for CommandError {
    fn from(error: t4a_import::ImportError) -> Self {
        match error {
            t4a_import::ImportError::Io { .. } => Self {
                code: "io",
                message: error.to_string(),
            },
            t4a_import::ImportError::CsvParse { .. }
            | t4a_import::ImportError::EmptyCsv
            | t4a_import::ImportError::NoRecognizedColumns
            | t4a_import::ImportError::Pdf(..)
            | t4a_import::ImportError::Serialization(..) => Self {
                code: "invalid_data",
                message: error.to_string(),
            },
            t4a_import::ImportError::PassphraseRequired => Self {
                code: "crypto",
                message: error.to_string(),
            },
            t4a_import::ImportError::Session(err) => Self::from(err),
        }
    }
}

impl From<t4a_agent::AgentError> for CommandError {
    fn from(error: t4a_agent::AgentError) -> Self {
        match error {
            t4a_agent::AgentError::Io(..) => Self {
                code: "io",
                message: error.to_string(),
            },
            t4a_agent::AgentError::Serialization(..) | t4a_agent::AgentError::Validation(..) => {
                Self {
                    code: "invalid_data",
                    message: error.to_string(),
                }
            }
            t4a_agent::AgentError::Crypto(err) => Self::from(SessionError::from(err)),
            t4a_agent::AgentError::Session(err) => Self::from(err),
            t4a_agent::AgentError::Provider(..) => Self {
                code: "provider",
                message: error.to_string(),
            },
            t4a_agent::AgentError::Tool(..) => Self {
                code: "tool",
                message: error.to_string(),
            },
            t4a_agent::AgentError::Unsupported(..) => Self {
                code: "unsupported",
                message: error.to_string(),
            },
        }
    }
}

#[derive(Debug, serde::Serialize)]
struct ExportPdfBytesResponse {
    bytes_base64: String,
    pages: u32,
    forms: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
struct AgentAttachmentPayload {
    filename: String,
    mime_type: String,
    bytes_base64: String,
}

fn decode_base64_payload(label: &str, encoded: &str) -> Result<Vec<u8>, CommandError> {
    BASE64_STANDARD
        .decode(encoded.trim())
        .map_err(|e| CommandError {
            code: "invalid_data",
            message: format!("invalid base64 {label}: {e}"),
        })
}

#[derive(Debug, serde::Serialize)]
struct Import1099bCsvResponse {
    imported_lots: usize,
    facts_applied: usize,
    skipped_facts: Vec<String>,
    warnings: Vec<t4a_import::ImportWarning>,
    delta: Delta,
}

#[derive(Debug, serde::Serialize)]
struct ImportPriorReturnResponse {
    prior_tax_year: u32,
    facts_applied: usize,
    skipped_facts: Vec<String>,
    capital_loss: Option<t4a_import::CapitalLossCarryover>,
    charitable_count: usize,
    rental_passive_count: usize,
    asset_count: usize,
    carryover_history: Option<t4a_session::CarryoverHistory>,
    warnings: Vec<t4a_import::ImportWarning>,
    delta: Delta,
}

fn partition_known_facts(
    session: &Session,
    facts: BTreeMap<String, t4a_graph::Value>,
) -> (BTreeMap<String, t4a_graph::Value>, Vec<String>) {
    let registry = session.interview_registry();
    let graph = session.graph();
    let mut known = BTreeMap::new();
    let mut skipped = Vec::new();
    for (id, value) in facts {
        if registry.is_known_fact(graph, &id) {
            known.insert(id, value);
        } else {
            skipped.push(id);
        }
    }
    (known, skipped)
}

fn apply_import_1099b_csv(
    session: &mut Session,
    path: String,
    start_index: Option<usize>,
    wash_sale_reviewed: Option<bool>,
) -> Result<Import1099bCsvResponse, CommandError> {
    let result = t4a_import::import_1099b_csv_file(
        &path,
        t4a_import::CsvImportOptions {
            start_index: start_index.unwrap_or(0),
            wash_sale_reviewed: wash_sale_reviewed.unwrap_or(false),
        },
    )?;
    let imported_lots = result.lots.len();
    let (applicable, skipped_facts) = partition_known_facts(session, result.facts);
    let facts_applied = applicable.len();
    let delta = session.apply_facts(applicable)?;
    Ok(Import1099bCsvResponse {
        imported_lots,
        facts_applied,
        skipped_facts,
        warnings: result.warnings,
        delta,
    })
}

fn apply_import_1099b_csv_str(
    session: &mut Session,
    csv_text: &str,
    start_index: Option<usize>,
    wash_sale_reviewed: Option<bool>,
) -> Result<Import1099bCsvResponse, CommandError> {
    let result = t4a_import::import_1099b_csv(
        csv_text,
        t4a_import::CsvImportOptions {
            start_index: start_index.unwrap_or(0),
            wash_sale_reviewed: wash_sale_reviewed.unwrap_or(false),
        },
    )?;
    let imported_lots = result.lots.len();
    let (applicable, skipped_facts) = partition_known_facts(session, result.facts);
    let facts_applied = applicable.len();
    let delta = session.apply_facts(applicable)?;
    Ok(Import1099bCsvResponse {
        imported_lots,
        facts_applied,
        skipped_facts,
        warnings: result.warnings,
        delta,
    })
}

fn apply_import_prior_return_bundle(
    session: &mut Session,
    bundle: t4a_import::CarryoverBundle,
) -> Result<ImportPriorReturnResponse, CommandError> {
    let (applicable, skipped_facts) = partition_known_facts(session, bundle.facts);
    let facts_applied = applicable.len();
    let delta = session.apply_facts(applicable)?;
    if let Some(imported_history) = bundle.carryover_history.clone() {
        let mut merged = session.carryover_history().cloned().unwrap_or_default();
        if imported_history.capital_loss.is_some() {
            merged.capital_loss = imported_history.capital_loss;
        }
        if !imported_history.charitable.is_empty() {
            merged.charitable = imported_history.charitable;
        }
        if !imported_history.rental_assets.is_empty() {
            merged.rental_assets = imported_history.rental_assets;
        }
        if !imported_history.mortgage_points.is_empty() {
            merged.mortgage_points = imported_history.mortgage_points;
        }
        session.set_carryover_history(Some(merged));
    }
    let carryover_history = session.carryover_history().cloned();
    Ok(ImportPriorReturnResponse {
        prior_tax_year: bundle.source_tax_year,
        facts_applied,
        skipped_facts,
        capital_loss: bundle.capital_loss,
        charitable_count: bundle.charitable_carryovers.len(),
        rental_passive_count: bundle.rental_passive_carryovers.len(),
        asset_count: bundle.depreciable_assets.len(),
        carryover_history,
        warnings: bundle.warnings,
        delta,
    })
}

fn apply_import_prior_return(
    session: &mut Session,
    path: String,
    passphrase: Option<String>,
) -> Result<ImportPriorReturnResponse, CommandError> {
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    let bundle = t4a_import::extract_carryovers_from_file(&path, pass)?;
    apply_import_prior_return_bundle(session, bundle)
}

fn lock<'a>(state: &'a EngineState<'_>) -> Result<MutexGuard<'a, Session>, CommandError> {
    state.lock().map_err(|_| CommandError {
        code: "session_unavailable",
        message: "The return session is unavailable. Reopen the application.".into(),
    })
}

#[tauri::command(rename_all = "snake_case")]
fn new_return(
    state: EngineState<'_>,
    tax_year: u32,
    states: Vec<String>,
) -> Result<ReturnHandle, CommandError> {
    Ok(lock(&state)?.new_return(NewReturnRequest { tax_year, states })?)
}

#[tauri::command(rename_all = "snake_case")]
fn open_return(
    state: EngineState<'_>,
    path: String,
    passphrase: Option<String>,
) -> Result<ReturnHandle, CommandError> {
    Ok(lock(&state)?.open_return(OpenReturnRequest { path, passphrase })?)
}

#[tauri::command(rename_all = "snake_case")]
fn save_return(
    state: EngineState<'_>,
    path: String,
    passphrase: Option<String>,
    resume: Option<t4a_session::ResumeState>,
) -> Result<serde_json::Value, CommandError> {
    let mut session = lock(&state)?;
    if resume.is_some() {
        session.set_resume_state(resume);
    }
    session.save_return(SaveReturnRequest {
        path: path.clone(),
        passphrase: passphrase.clone(),
    })?;
    session.record_history_if_configured(
        t4a_session::HistoryTrigger::Manual,
        Some(&path),
        passphrase.as_deref(),
    );
    Ok(serde_json::json!({}))
}

#[tauri::command(rename_all = "snake_case")]
fn set_fact(
    state: EngineState<'_>,
    id: String,
    value: Option<serde_json::Value>,
) -> Result<Delta, CommandError> {
    Ok(lock(&state)?.set_fact(SetFactRequest { id, value })?)
}

#[tauri::command(rename_all = "snake_case")]
fn add_document(
    state: EngineState<'_>,
    kind: String,
    owner: Option<String>,
    data: BTreeMap<String, String>,
) -> Result<Delta, CommandError> {
    Ok(lock(&state)?.add_document(AddDocumentRequest {
        kind,
        owner: owner.unwrap_or_else(|| "taxpayer".into()),
        boxes: data,
    })?)
}

#[tauri::command(rename_all = "snake_case")]
fn remove_document(state: EngineState<'_>, doc_id: String) -> Result<Delta, CommandError> {
    Ok(lock(&state)?.remove_document(RemoveDocumentRequest { doc_id })?)
}

#[tauri::command(rename_all = "snake_case")]
fn get_interview(
    state: EngineState<'_>,
    section: Option<String>,
) -> Result<t4a_model::InterviewPage, CommandError> {
    Ok(lock(&state)?.get_interview(GetInterviewRequest { section })?)
}

#[tauri::command(rename_all = "snake_case")]
fn get_form(state: EngineState<'_>, form: String) -> Result<FormView, CommandError> {
    Ok(lock(&state)?.get_form(GetFormRequest { form })?)
}

#[tauri::command(rename_all = "snake_case")]
fn explain(state: EngineState<'_>, id: String) -> Result<t4a_graph::Explanation, CommandError> {
    Ok(lock(&state)?.explain(&id)?)
}

#[tauri::command(rename_all = "snake_case")]
fn get_summary(state: EngineState<'_>) -> Result<Summary, CommandError> {
    Ok(lock(&state)?.get_summary()?)
}

#[tauri::command(rename_all = "snake_case")]
fn get_diagnostics(state: EngineState<'_>) -> Result<DiagnosticsResponse, CommandError> {
    Ok(lock(&state)?.get_diagnostics()?)
}

#[tauri::command(rename_all = "snake_case")]
fn export_pdf(state: EngineState<'_>, path: String) -> Result<ExportPdfResponse, CommandError> {
    Ok(lock(&state)?.export_pdf(ExportPdfRequest { path })?)
}

#[tauri::command(rename_all = "snake_case")]
fn get_documents(state: EngineState<'_>) -> Result<Vec<DocumentView>, CommandError> {
    Ok(lock(&state)?.get_documents())
}

#[tauri::command(rename_all = "snake_case")]
fn update_document(
    state: EngineState<'_>,
    doc_id: String,
    data: BTreeMap<String, String>,
    owner: Option<String>,
) -> Result<Delta, CommandError> {
    Ok(lock(&state)?.update_document_with_owner(&doc_id, data, owner)?)
}

#[tauri::command(rename_all = "snake_case")]
fn add_group_instance(state: EngineState<'_>, group: String) -> Result<GroupChange, CommandError> {
    Ok(lock(&state)?.add_group_instance(AddGroupInstanceRequest { group })?)
}

#[tauri::command(rename_all = "snake_case")]
fn remove_group_instance(
    state: EngineState<'_>,
    group: String,
    index: usize,
) -> Result<GroupChange, CommandError> {
    Ok(lock(&state)?.remove_group_instance(RemoveGroupInstanceRequest { group, index })?)
}

#[tauri::command(rename_all = "snake_case")]
fn list_jurisdictions(
    state: EngineState<'_>,
    tax_year: Option<u32>,
) -> Result<Vec<t4a_state::StateMeta>, CommandError> {
    let session = lock(&state)?;
    let year = tax_year.unwrap_or_else(|| session.handle().tax_year);
    Ok(session.list_jurisdictions(year))
}

#[tauri::command(rename_all = "snake_case")]
fn list_forms(state: EngineState<'_>) -> Result<Vec<t4a_state::StateFormMeta>, CommandError> {
    Ok(lock(&state)?.list_forms())
}

#[tauri::command(rename_all = "snake_case")]
fn import_1099b_csv(
    state: EngineState<'_>,
    path: String,
    start_index: Option<usize>,
    wash_sale_reviewed: Option<bool>,
) -> Result<Import1099bCsvResponse, CommandError> {
    let mut session = lock(&state)?;
    apply_import_1099b_csv(&mut session, path, start_index, wash_sale_reviewed)
}

#[tauri::command(rename_all = "snake_case")]
fn import_prior_return(
    state: EngineState<'_>,
    path: String,
    passphrase: Option<String>,
) -> Result<ImportPriorReturnResponse, CommandError> {
    let mut session = lock(&state)?;
    apply_import_prior_return(&mut session, path, passphrase)
}

#[tauri::command(rename_all = "snake_case")]
fn get_carryover_history(
    state: EngineState<'_>,
) -> Result<Option<t4a_session::CarryoverHistory>, CommandError> {
    Ok(lock(&state)?.carryover_history().cloned())
}

#[tauri::command(rename_all = "snake_case")]
fn set_carryover_history(
    state: EngineState<'_>,
    history: Option<t4a_session::CarryoverHistory>,
) -> Result<Option<t4a_session::CarryoverHistory>, CommandError> {
    let mut session = lock(&state)?;
    session.set_carryover_history(history);
    Ok(session.carryover_history().cloned())
}

#[tauri::command(rename_all = "snake_case")]
fn compare_prior_return(
    state: EngineState<'_>,
    path: String,
    passphrase: Option<String>,
) -> Result<t4a_import::YearOverYearComparison, CommandError> {
    let session = lock(&state)?;
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    Ok(t4a_import::compare_with_prior_file(
        std::path::Path::new(&path),
        pass,
        &session,
    )?)
}

#[tauri::command(rename_all = "snake_case")]
fn preview_pdf_documents(
    path: String,
) -> Result<t4a_import::PdfDocumentPreviewResult, CommandError> {
    Ok(t4a_import::extract_tax_documents_from_pdf_file(&path)?)
}

#[tauri::command(rename_all = "snake_case")]
fn open_return_bytes(
    state: EngineState<'_>,
    bytes_base64: String,
    passphrase: Option<String>,
) -> Result<ReturnHandle, CommandError> {
    let raw = decode_base64_payload("return archive", &bytes_base64)?;
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    Ok(lock(&state)?.open_return_bytes(&raw, pass)?)
}

#[tauri::command(rename_all = "snake_case")]
fn save_return_bytes(
    state: EngineState<'_>,
    passphrase: Option<String>,
    resume: Option<t4a_session::ResumeState>,
) -> Result<String, CommandError> {
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    let mut session = lock(&state)?;
    if resume.is_some() {
        session.set_resume_state(resume);
    }
    let bytes = session.save_return_bytes(pass)?;
    session.record_history_if_configured(t4a_session::HistoryTrigger::Manual, None, pass);
    Ok(BASE64_STANDARD.encode(bytes))
}

#[tauri::command(rename_all = "snake_case")]
fn import_1099b_csv_bytes(
    state: EngineState<'_>,
    bytes_base64: String,
    start_index: Option<usize>,
    wash_sale_reviewed: Option<bool>,
) -> Result<Import1099bCsvResponse, CommandError> {
    let raw = decode_base64_payload("1099-B CSV", &bytes_base64)?;
    let csv_text = String::from_utf8(raw).map_err(|e| CommandError {
        code: "invalid_data",
        message: format!("1099-B CSV bytes are not valid UTF-8: {e}"),
    })?;
    let mut session = lock(&state)?;
    apply_import_1099b_csv_str(&mut session, &csv_text, start_index, wash_sale_reviewed)
}

#[tauri::command(rename_all = "snake_case")]
fn import_prior_return_bytes(
    state: EngineState<'_>,
    bytes_base64: String,
    filename: Option<String>,
    passphrase: Option<String>,
) -> Result<ImportPriorReturnResponse, CommandError> {
    let raw = decode_base64_payload("prior return", &bytes_base64)?;
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    let bundle = t4a_import::extract_carryovers_from_bytes(&raw, filename.as_deref(), pass)?;
    let mut session = lock(&state)?;
    apply_import_prior_return_bundle(&mut session, bundle)
}

#[tauri::command(rename_all = "snake_case")]
fn preview_pdf_documents_bytes(
    bytes_base64: String,
) -> Result<t4a_import::PdfDocumentPreviewResult, CommandError> {
    let raw = decode_base64_payload("PDF", &bytes_base64)?;
    Ok(t4a_import::extract_tax_documents_from_pdf_bytes(&raw)?)
}

#[tauri::command(rename_all = "snake_case")]
fn list_export_forms(state: EngineState<'_>) -> Result<Vec<ExportFormPreview>, CommandError> {
    Ok(lock(&state)?.list_export_forms())
}

#[tauri::command(rename_all = "snake_case")]
fn export_pdf_bytes(state: EngineState<'_>) -> Result<ExportPdfBytesResponse, CommandError> {
    let (bytes, resp) = lock(&state)?.export_pdf_bytes()?;
    Ok(ExportPdfBytesResponse {
        bytes_base64: BASE64_STANDARD.encode(bytes),
        pages: resp.pages,
        forms: resp.forms,
    })
}

fn open_original_session_path(
    path: String,
    passphrase: Option<String>,
) -> Result<Session, CommandError> {
    let mut orig = Session::new();
    orig.open_return(OpenReturnRequest { path, passphrase })?;
    Ok(orig)
}

fn open_original_session_bytes(
    bytes_base64: &str,
    passphrase: Option<String>,
) -> Result<Session, CommandError> {
    let raw = decode_base64_payload("original return archive", bytes_base64)?;
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    let mut orig = Session::new();
    orig.open_return_bytes(&raw, pass)?;
    Ok(orig)
}

#[tauri::command(rename_all = "snake_case")]
fn compute_amendment(
    state: EngineState<'_>,
    original_path: String,
    original_passphrase: Option<String>,
    inputs: t4a_session::AmendInputs,
) -> Result<t4a_session::AmendReturnView, CommandError> {
    let orig = open_original_session_path(original_path, original_passphrase)?;
    Ok(lock(&state)?.compute_amendment(&orig, &inputs)?)
}

#[tauri::command(rename_all = "snake_case")]
fn compute_amendment_bytes(
    state: EngineState<'_>,
    original_bytes_base64: String,
    original_passphrase: Option<String>,
    inputs: t4a_session::AmendInputs,
) -> Result<t4a_session::AmendReturnView, CommandError> {
    let orig = open_original_session_bytes(&original_bytes_base64, original_passphrase)?;
    Ok(lock(&state)?.compute_amendment(&orig, &inputs)?)
}

#[tauri::command(rename_all = "snake_case")]
fn export_amendment_pdf(
    state: EngineState<'_>,
    original_path: String,
    original_passphrase: Option<String>,
    inputs: t4a_session::AmendInputs,
    path: String,
) -> Result<ExportPdfResponse, CommandError> {
    let orig = open_original_session_path(original_path, original_passphrase)?;
    Ok(lock(&state)?.export_amendment_pdf(&orig, &inputs, ExportPdfRequest { path })?)
}

#[tauri::command(rename_all = "snake_case")]
fn export_amendment_pdf_bytes(
    state: EngineState<'_>,
    original_bytes_base64: String,
    original_passphrase: Option<String>,
    inputs: t4a_session::AmendInputs,
) -> Result<ExportPdfBytesResponse, CommandError> {
    let orig = open_original_session_bytes(&original_bytes_base64, original_passphrase)?;
    let (bytes, resp) = lock(&state)?.export_amendment_pdf_bytes(&orig, &inputs)?;
    Ok(ExportPdfBytesResponse {
        bytes_base64: BASE64_STANDARD.encode(bytes),
        pages: resp.pages,
        forms: resp.forms,
    })
}

fn collect_session_names_for_pseudonymizer(session: &Session) -> Vec<String> {
    let mut names = Vec::new();
    for id in [
        "id.taxpayer.first_name",
        "id.taxpayer.last_name",
        "id.spouse.first_name",
        "id.spouse.last_name",
    ] {
        if let Some(val) = session.graph().get_value(id).as_str() {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                names.push(trimmed.to_string());
            }
        }
    }
    names
}

#[tauri::command(rename_all = "snake_case")]
async fn list_agent_providers() -> Result<Vec<t4a_agent::ProviderMeta>, CommandError> {
    tauri::async_runtime::spawn_blocking(|| {
        let settings = t4a_agent::load_settings(&t4a_agent::default_settings_path()).ok();
        let reg = t4a_agent::ProviderRegistry::default_registry(Some(
            &t4a_agent::default_extensions_dir(),
        ));
        reg.list_with_live_models(settings.as_ref())
    })
    .await
    .map_err(|e| CommandError {
        code: "internal",
        message: format!("provider discovery task failed: {e}"),
    })
}

#[tauri::command(rename_all = "snake_case")]
fn get_agent_settings() -> Result<t4a_agent::PublicAgentSettings, CommandError> {
    let settings = t4a_agent::load_settings(&t4a_agent::default_settings_path())?;
    Ok(settings.to_public())
}

#[tauri::command(rename_all = "snake_case")]
fn save_agent_settings(
    update: t4a_agent::SettingsUpdate,
) -> Result<t4a_agent::PublicAgentSettings, CommandError> {
    let path = t4a_agent::default_settings_path();
    let mut settings = t4a_agent::load_settings(&path)?;
    settings.apply_update(update);
    t4a_agent::save_settings(&path, &settings)?;
    Ok(settings.to_public())
}

#[tauri::command(rename_all = "snake_case")]
async fn extract_document_with_agent(
    app: tauri::AppHandle,
    state: EngineState<'_>,
    provider_id: Option<String>,
    prompt_note: Option<String>,
    attachments: Vec<AgentAttachmentPayload>,
    run_id: Option<String>,
) -> Result<t4a_agent::ExtractOutcome, CommandError> {
    let (tax_year, names) = {
        let session = lock(&state)?;
        (
            session.handle().tax_year,
            collect_session_names_for_pseudonymizer(&session),
        )
    };
    let settings = t4a_agent::load_settings(&t4a_agent::default_settings_path())?;
    let target_provider_id = provider_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&settings.provider_id)
        .to_string();

    let mut decoded_attachments = Vec::with_capacity(attachments.len());
    for att in attachments {
        let bytes = decode_base64_payload(&att.filename, &att.bytes_base64)?;
        decoded_attachments.push(t4a_agent::ExtractAttachment {
            filename: att.filename,
            mime_type: att.mime_type,
            bytes,
        });
    }

    let pseudonymizer = if settings.pseudonymize_pii {
        t4a_agent::Pseudonymizer::new(&names)
    } else {
        t4a_agent::Pseudonymizer::disabled()
    };

    let req = t4a_agent::ExtractRequest {
        tax_year,
        prompt_note,
        attachments: decoded_attachments,
        pseudonymizer,
    };
    let effective_run_id = run_id.unwrap_or_default();

    tauri::async_runtime::spawn_blocking(move || {
        let registry = t4a_agent::ProviderRegistry::default_registry(Some(
            &t4a_agent::default_extensions_dir(),
        ));
        let provider = registry
            .get(&target_provider_id)
            .ok_or_else(|| CommandError {
                code: "not_found",
                message: format!("unknown agent provider {target_provider_id:?}"),
            })?;
        provider
            .extract_staged_with_progress(&req, &settings, &|mut event| {
                if event.run_id.is_empty() {
                    event.run_id = effective_run_id.clone();
                }
                let _ = app.emit("t4a://agent-progress", &event);
            })
            .map_err(CommandError::from)
    })
    .await
    .map_err(|e| CommandError {
        code: "internal",
        message: format!("agent extraction task failed: {e}"),
    })?
}

#[tauri::command(rename_all = "snake_case")]
fn validate_staged_intake(
    state: EngineState<'_>,
    intake: t4a_agent::StagedIntake,
) -> Result<t4a_agent::ValidationReport, CommandError> {
    let session = lock(&state)?;
    Ok(t4a_agent::validate_staged_intake(&intake, &session))
}

#[tauri::command(rename_all = "snake_case")]
fn apply_staged_intake(
    state: EngineState<'_>,
    intake: t4a_agent::StagedIntake,
) -> Result<t4a_agent::ApplyIntakeResult, CommandError> {
    let mut session = lock(&state)?;
    Ok(t4a_agent::apply_staged_intake(&mut session, &intake)?)
}

fn resolve_forms_cache_dir(session: &Session) -> std::path::PathBuf {
    session
        .forms_cache_dir()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| t4a_agent::default_data_dir().join("official_forms"))
}

fn resolve_bundled_official_dir(session: &Session) -> Option<std::path::PathBuf> {
    session
        .forms_root()
        .map(|root| root.join("forms/official/2025"))
}

#[tauri::command(rename_all = "snake_case")]
fn list_state_form_blanks(
    state: EngineState<'_>,
    jurisdiction: String,
) -> Result<Vec<t4a_agent::BlankCacheEntry>, CommandError> {
    let (cache_dir, bundled_dir) = {
        let session = lock(&state)?;
        (
            resolve_forms_cache_dir(&session),
            resolve_bundled_official_dir(&session),
        )
    };
    Ok(t4a_agent::list_blank_cache_status_with_bundled(
        &jurisdiction,
        &cache_dir,
        bundled_dir.as_deref(),
    ))
}

#[tauri::command(rename_all = "snake_case")]
fn download_state_form_blank(
    state: EngineState<'_>,
    source_id: String,
) -> Result<t4a_agent::BlankCacheEntry, CommandError> {
    let (cache_dir, bundled_dir) = {
        let session = lock(&state)?;
        (
            resolve_forms_cache_dir(&session),
            resolve_bundled_official_dir(&session),
        )
    };
    let spec = t4a_agent::find_blank_spec(&source_id).ok_or_else(|| CommandError {
        code: "not_found",
        message: format!("unknown official blank {source_id:?}"),
    })?;
    if let Some(entry) = t4a_agent::list_blank_cache_status_with_bundled(
        spec.jurisdiction,
        &cache_dir,
        bundled_dir.as_deref(),
    )
    .into_iter()
    .find(|entry| entry.source_id == source_id && entry.cached && entry.verified)
    {
        return Ok(entry);
    }
    t4a_agent::download_official_blank(&source_id, &cache_dir)?;
    t4a_agent::list_blank_cache_status_with_bundled(
        spec.jurisdiction,
        &cache_dir,
        bundled_dir.as_deref(),
    )
    .into_iter()
    .find(|entry| entry.source_id == source_id)
    .ok_or_else(|| CommandError {
        code: "not_found",
        message: format!("downloaded blank {source_id:?} not found in cache"),
    })
}

#[tauri::command(rename_all = "snake_case")]
fn set_unsaved_changes(guard: tauri::State<'_, CloseGuardState>, dirty: bool) {
    guard.has_unsaved_changes.store(dirty, Ordering::SeqCst);
    if dirty {
        guard.allow_close.store(false, Ordering::SeqCst);
    }
}

#[tauri::command(rename_all = "snake_case")]
fn confirm_close_window(app: tauri::AppHandle, guard: tauri::State<'_, CloseGuardState>) {
    guard.allow_close.store(true, Ordering::SeqCst);
    guard.has_unsaved_changes.store(false, Ordering::SeqCst);
    #[cfg(desktop)]
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.destroy();
    }
    #[cfg(not(desktop))]
    let _ = app;
}

#[tauri::command(rename_all = "snake_case")]
fn get_autosave_settings(
    state: EngineState<'_>,
) -> Result<t4a_session::AutoSaveSettings, CommandError> {
    Ok(lock(&state)?.get_autosave_settings()?)
}

#[tauri::command(rename_all = "snake_case")]
fn save_autosave_settings(
    state: EngineState<'_>,
    update: t4a_session::AutoSaveSettingsUpdate,
) -> Result<t4a_session::AutoSaveSettingsUpdateResult, CommandError> {
    Ok(lock(&state)?.update_autosave_settings(update)?)
}

#[tauri::command(rename_all = "snake_case")]
fn autosave_return(
    state: EngineState<'_>,
    path: Option<String>,
    passphrase: Option<String>,
    resume: Option<t4a_session::ResumeState>,
    force: Option<bool>,
) -> Result<t4a_session::AutoSaveResult, CommandError> {
    let mut session = lock(&state)?;
    if resume.is_some() {
        session.set_resume_state(resume);
    }
    Ok(session.autosave_return(
        path.as_deref(),
        passphrase.as_deref(),
        force.unwrap_or(false),
    )?)
}

#[tauri::command(rename_all = "snake_case")]
fn list_history_snapshots(
    state: EngineState<'_>,
) -> Result<Vec<t4a_session::HistorySnapshotMeta>, CommandError> {
    Ok(lock(&state)?.list_history_snapshots()?)
}

#[tauri::command(rename_all = "snake_case")]
fn restore_history_snapshot(
    state: EngineState<'_>,
    id: String,
    passphrase: Option<String>,
) -> Result<t4a_session::RestoredHistoryResult, CommandError> {
    let pass = passphrase.as_deref().filter(|s| !s.is_empty());
    Ok(lock(&state)?.restore_history_snapshot(&id, pass)?)
}

#[tauri::command(rename_all = "snake_case")]
fn delete_history_snapshot(
    state: EngineState<'_>,
    id: String,
) -> Result<serde_json::Value, CommandError> {
    let deleted = lock(&state)?.delete_history_snapshot(&id)?;
    Ok(serde_json::json!({ "deleted": deleted }))
}

#[tauri::command(rename_all = "snake_case")]
fn clear_history_snapshots(state: EngineState<'_>) -> Result<serde_json::Value, CommandError> {
    let deleted_count = lock(&state)?.clear_history_snapshots()?;
    Ok(serde_json::json!({ "deleted_count": deleted_count }))
}

fn resolve_default_save_dir(document_dir: Option<std::path::PathBuf>) -> std::path::PathBuf {
    document_dir
        .map(|p| p.join("Tax Return 4 All"))
        .unwrap_or_else(t4a_agent::default_data_dir)
}

#[tauri::command(rename_all = "snake_case")]
fn get_default_save_dir(app: tauri::AppHandle) -> Result<String, CommandError> {
    let dir = resolve_default_save_dir(app.path().document_dir().ok());
    let _ = std::fs::create_dir_all(&dir);
    Ok(dir.to_string_lossy().into_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(Session::new()))
        .manage(CloseGuardState::default())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // The installed app has no source checkout; its field maps and blank IRS/FTB
            // forms ship as bundle resources (tauri.conf.json bundle.resources).
            // Always configure this root, even when resources are missing. Otherwise
            // export can silently fall back to a checkout and hide a broken bundle.
            let dir = app.path().resource_dir()?;
            let cache_dir = Some(t4a_agent::default_data_dir().join("official_forms"));
            let history_dir = Some(t4a_session::history::default_history_dir());
            let state = app.state::<Mutex<Session>>();
            {
                let mut session = state.lock().map_err(|_| "session lock poisoned")?;
                session.set_forms_root(dir);
                if let Some(cache) = cache_dir {
                    session.set_forms_cache_dir(cache);
                }
                if let Some(hdir) = history_dir {
                    session.set_history_dir(hdir);
                }
            }
            #[cfg(desktop)]
            if let Some(win) = app.get_webview_window("main")
                && let Ok(Some(monitor)) = win.current_monitor()
            {
                let work = monitor
                    .work_area()
                    .size
                    .to_logical::<f64>(monitor.scale_factor());
                let target_w = 1480.0_f64.min((work.width * 0.94).max(960.0));
                let target_h = 960.0_f64.min((work.height * 0.94).max(680.0));
                let _ = win.set_size(tauri::LogicalSize::new(target_w, target_h));
                let _ = win.center();
            }
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let guard = window.state::<CloseGuardState>();
                if should_prevent_close(&guard) {
                    api.prevent_close();
                    let _ = window.emit("t4a://close-requested", ());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            new_return,
            open_return,
            open_return_bytes,
            save_return,
            save_return_bytes,
            get_default_save_dir,
            get_autosave_settings,
            save_autosave_settings,
            autosave_return,
            list_history_snapshots,
            restore_history_snapshot,
            delete_history_snapshot,
            clear_history_snapshots,
            set_unsaved_changes,
            confirm_close_window,
            set_fact,
            add_document,
            remove_document,
            get_interview,
            get_form,
            explain,
            get_summary,
            get_diagnostics,
            list_export_forms,
            export_pdf,
            export_pdf_bytes,
            compute_amendment,
            compute_amendment_bytes,
            export_amendment_pdf,
            export_amendment_pdf_bytes,
            get_documents,
            update_document,
            add_group_instance,
            remove_group_instance,
            list_jurisdictions,
            list_forms,
            import_1099b_csv,
            import_1099b_csv_bytes,
            import_prior_return,
            import_prior_return_bytes,
            get_carryover_history,
            set_carryover_history,
            compare_prior_return,
            preview_pdf_documents,
            preview_pdf_documents_bytes,
            list_agent_providers,
            get_agent_settings,
            save_agent_settings,
            extract_document_with_agent,
            validate_staged_intake,
            apply_staged_intake,
            list_state_form_blanks,
            download_state_form_blank,
            updater::get_update_settings,
            updater::save_update_settings,
            updater::check_for_updates,
            updater::install_update,
            updater::open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod import_tests {
    use super::*;
    use t4a_money::Money;
    use tauri::Manager;

    #[test]
    fn import_1099b_csv_applies_known_facts_and_preserves_missing_basis() {
        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = || app.state::<Mutex<Session>>();
        new_return(state(), 2025, vec![]).unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-05-05")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            set_fact(state(), id.into(), Some(val)).unwrap();
        }

        let dir = tempfile::tempdir().unwrap();
        let csv_path = dir.path().join("lots.csv");
        std::fs::write(
            &csv_path,
            concat!(
                "Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered\n",
                "SYNTHETIC GAIN ETF,2025-02-01,2025-09-15,$6000.00,$4500.00,Short,Yes\n",
                "SYNTHETIC MISSING BASIS,2024-01-10,2025-10-01,$2000.00,,Long,No\n"
            ),
        )
        .unwrap();

        let resp = import_1099b_csv(
            state(),
            csv_path.to_string_lossy().into_owned(),
            None,
            Some(false),
        )
        .unwrap();

        assert_eq!(resp.imported_lots, 2);
        assert!(resp.facts_applied > 0);
        assert!(resp.skipped_facts.is_empty());
        assert!(
            resp.warnings
                .iter()
                .any(|w| w.kind == t4a_import::WarningKind::MissingBasis)
        );
        assert!(
            resp.warnings
                .iter()
                .any(|w| w.kind == t4a_import::WarningKind::WashSaleReviewRequired)
        );

        let guard = state();
        let session = guard.lock().unwrap();
        assert!(session.graph().get_value("us.1099-b.1.box1e").is_absent());
        assert_eq!(
            session.graph().get_value("us.1099-b.0.box1e").as_money(),
            Some(Money::from_dollars(4500))
        );
        drop(session);

        // With wash_sale_reviewed=true on complete lot, Form 1040 line 7a reflects gain
        let complete_csv = dir.path().join("complete.csv");
        std::fs::write(
            &complete_csv,
            concat!(
                "Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered\n",
                "SYNTHETIC GAIN ETF,2025-02-01,2025-09-15,$6000.00,$4500.00,Short,Yes\n"
            ),
        )
        .unwrap();
        let reviewed_resp = import_1099b_csv(
            state(),
            complete_csv.to_string_lossy().into_owned(),
            Some(2),
            Some(true),
        )
        .unwrap();
        assert_eq!(reviewed_resp.imported_lots, 1);
        let guard = state();
        let session = guard.lock().unwrap();
        assert_eq!(
            session.graph().get_value("us.f1040.l7a").as_money(),
            Some(Money::from_dollars(1500))
        );
    }

    #[test]
    fn import_prior_return_requires_passphrase_and_applies_capital_loss_carryover() {
        let dir = tempfile::tempdir().unwrap();
        let prior_path = dir.path().join("prior.t4a");
        let passphrase = "synthetic-prior-passphrase";

        // Build an encrypted prior-year return with a $9,000 long-term capital loss carryover.
        let mut prior = Session::new();
        prior
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-05-05")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
            ("us.w2.0.box1", serde_json::json!("100000")),
            ("us.1099-b.0.box1d", serde_json::json!("8000")),
            ("us.1099-b.0.box1e", serde_json::json!("20000")),
            ("us.1099-b.0.box2", serde_json::json!("long")),
            ("us.1099-b.0.box12", serde_json::json!(true)),
            ("us.1099-b.0.records_complete", serde_json::json!(true)),
            ("us.1099-b.0.wash_sale_reviewed", serde_json::json!(true)),
        ] {
            prior
                .set_fact(SetFactRequest {
                    id: id.into(),
                    value: Some(val),
                })
                .unwrap();
        }
        prior
            .save_return(SaveReturnRequest {
                path: prior_path.to_string_lossy().into_owned(),
                passphrase: Some(passphrase.into()),
            })
            .unwrap();

        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = || app.state::<Mutex<Session>>();
        new_return(state(), 2025, vec![]).unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-05-05")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            set_fact(state(), id.into(), Some(val)).unwrap();
        }

        let missing_err =
            import_prior_return(state(), prior_path.to_string_lossy().into_owned(), None)
                .unwrap_err();
        assert_eq!(missing_err.code, "crypto");

        let wrong_err = import_prior_return(
            state(),
            prior_path.to_string_lossy().into_owned(),
            Some("wrong".into()),
        )
        .unwrap_err();
        assert_eq!(wrong_err.code, "crypto");

        let resp = import_prior_return(
            state(),
            prior_path.to_string_lossy().into_owned(),
            Some(passphrase.into()),
        )
        .unwrap();

        assert_eq!(resp.prior_tax_year, 2025);
        assert_eq!(resp.facts_applied, 5);
        assert!(resp.skipped_facts.is_empty());
        let cap = resp.capital_loss.expect("capital loss carryover");
        assert_eq!(cap.short_term_carryover, Money::ZERO);
        assert_eq!(cap.long_term_carryover, Money::from_dollars(9000));

        let guard = state();
        let session = guard.lock().unwrap();
        assert_eq!(
            session.graph().get_value("us.f1040.l7a").as_money(),
            Some(Money::from_dollars(-3000))
        );
    }

    #[test]
    fn compare_prior_return_handles_encrypted_t4a_and_computes_yoy() {
        let dir = std::env::temp_dir().join(format!("t4a-tauri-yoy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let prior_path = dir.join("prior-2025.t4a");
        let passphrase = "synthetic-tauri-yoy-pw";

        let mut prior = Session::new();
        prior
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();
        prior
            .set_fact(SetFactRequest {
                id: "us.filing_status".into(),
                value: Some(serde_json::json!("single")),
            })
            .unwrap();
        prior
            .add_document(AddDocumentRequest {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([("1".into(), "70000.00".into())]),
            })
            .unwrap();
        prior
            .save_return(SaveReturnRequest {
                path: prior_path.to_string_lossy().into_owned(),
                passphrase: Some(passphrase.into()),
            })
            .unwrap();

        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = || app.state::<Mutex<Session>>();
        new_return(state(), 2026, vec![]).unwrap();
        set_fact(
            state(),
            "us.filing_status".into(),
            Some(serde_json::json!("single")),
        )
        .unwrap();
        add_document(
            state(),
            "w2".into(),
            Some("taxpayer".into()),
            BTreeMap::from([("1".into(), "85000.00".into())]),
        )
        .unwrap();

        let missing_err =
            compare_prior_return(state(), prior_path.to_string_lossy().into_owned(), None)
                .unwrap_err();
        assert_eq!(missing_err.code, "crypto");
        assert!(
            missing_err
                .message
                .to_ascii_lowercase()
                .contains("passphrase is required")
        );

        let cmp = compare_prior_return(
            state(),
            prior_path.to_string_lossy().into_owned(),
            Some(passphrase.into()),
        )
        .unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(cmp.prior_tax_year, 2025);
        assert_eq!(cmp.current_tax_year, 2026);
        let wages = cmp
            .lines
            .iter()
            .find(|line| line.id == "us.f1040.l1a")
            .expect("us.f1040.l1a YoY line");
        assert_eq!(wages.delta.as_deref(), Some("15000.00"));
    }

    #[test]
    fn preview_pdf_documents_scans_synthetic_w2_and_masks_ssn() {
        let dir = std::env::temp_dir().join(format!("t4a-tauri-pdf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pdf_path = dir.join("synthetic-w2.pdf");

        let stream_body = concat!(
            "BT /F1 10 Tf ",
            "1 0 0 1 50 750 Tm (Form W-2 Wage and Tax Statement) Tj ",
            "1 0 0 1 50 720 Tm (d Employee's social security number) Tj ",
            "1 0 0 1 50 705 Tm (900-00-0000) Tj ", // pii-ok: synthetic test SSN
            "1 0 0 1 50 675 Tm (1 Wages, tips, other compensation) Tj ",
            "1 0 0 1 250 675 Tm (82,000.00) Tj ",
            "1 0 0 1 50 650 Tm (2 Federal income tax withheld) Tj ",
            "1 0 0 1 250 650 Tm (11,500.00) Tj ",
            "ET"
        );
        let obj1 = b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec();
        let obj2 = b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec();
        let obj3 = b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n".to_vec();
        let obj4 =
            b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_vec();
        let obj5 = format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{stream_body}\nendstream\nendobj\n",
            stream_body.len()
        )
        .into_bytes();

        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::new();
        for obj in [&obj1, &obj2, &obj3, &obj4, &obj5] {
            offsets.push(pdf.len());
            pdf.extend_from_slice(obj);
        }
        let xref_offset = pdf.len();
        pdf.extend_from_slice(b"xref\n0 6\n0000000000 65535 f \n");
        for off in offsets {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n")
                .as_bytes(),
        );
        std::fs::write(&pdf_path, &pdf).unwrap();

        let preview = preview_pdf_documents(pdf_path.to_string_lossy().into_owned()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(preview.documents.len(), 1);
        assert_eq!(preview.documents[0].kind, "w2");
        assert_eq!(
            preview.documents[0].boxes.get("1").map(String::as_str),
            Some("82000.00")
        );
        assert_eq!(
            preview.documents[0].boxes.get("2").map(String::as_str),
            Some("11500.00")
        );
        assert!(
            preview
                .warnings
                .iter()
                .any(|w| w.kind == t4a_import::WarningKind::PiiColumnStripped)
        );
    }

    #[test]
    fn import_prior_return_supports_2024_flattened_pdf_carryover() {
        let dir = tempfile::tempdir().unwrap();
        let pdf_path = dir.path().join("prior-2024.pdf");

        let pages = [
            concat!(
                "BT /F1 8 Tf ",
                "1 0 0 1 36 760 Tm (Form 1040 Individual Income Tax Return) Tj ",
                "1 0 0 1 36 740 Tm (OMB No. 1545-0074 2024) Tj ",
                "1 0 0 1 430 10 Tm (Form 1040 \\(2024\\)) Tj ",
                "1 0 0 1 40 688 Tm (Jordan Synthetic) Tj ",
                "1 0 0 1 510 116 Tm (82,000) Tj ",
                "1 0 0 1 510 80 Tm (14,600) Tj ",
                "1 0 0 1 510 68 Tm (67,400) Tj ",
                "ET"
            ),
            concat!(
                "BT /F1 8 Tf ",
                "1 0 0 1 36 760 Tm (Form 1040 \\(2024\\) Page 2 Amount from line 11 Total Tax) Tj ",
                "1 0 0 1 430 10 Tm (Form 1040 \\(2024\\)) Tj ",
                "1 0 0 1 510 650 Tm (9,200) Tj ",
                "ET"
            ),
            concat!(
                "BT /F1 8 Tf ",
                "1 0 0 1 36 760 Tm (Schedule D \\(Form 1040\\) Capital Gains and Losses) Tj ",
                "1 0 0 1 36 740 Tm (OMB No. 1545-0074 2024) Tj ",
                "1 0 0 1 430 10 Tm (Schedule D \\(Form 1040\\) 2024) Tj ",
                "1 0 0 1 510 363 Tm (-4,000) Tj ",
                "1 0 0 1 510 63 Tm (-8,000) Tj ",
                "ET"
            ),
            concat!(
                "BT /F1 8 Tf ",
                "1 0 0 1 36 760 Tm (Schedule D \\(Form 1040\\) 2024 Page 2 Part III Combine lines 7 and 15) Tj ",
                "1 0 0 1 430 10 Tm (Schedule D \\(Form 1040\\) 2024) Tj ",
                "1 0 0 1 496 699 Tm (-12,000) Tj ",
                "1 0 0 1 496 363 Tm (-3,000) Tj ",
                "ET"
            ),
        ];

        // Object IDs: 1=Catalog, 2=Pages, 3=Font, 4..=Page/Content pairs
        let page_refs = "4 0 R 6 0 R 8 0 R 10 0 R";
        let mut objs = vec![
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
            format!("2 0 obj\n<< /Type /Pages /Kids [{page_refs}] /Count 4 >>\nendobj\n")
                .into_bytes(),
            b"3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_vec(),
        ];
        for (idx, body) in pages.iter().enumerate() {
            let page_id = 4 + idx * 2;
            let content_id = page_id + 1;
            objs.push(
                format!(
                    "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents {content_id} 0 R >>\nendobj\n"
                )
                .into_bytes(),
            );
            objs.push(
                format!(
                    "{content_id} 0 obj\n<< /Length {} >>\nstream\n{body}\nendstream\nendobj\n",
                    body.len()
                )
                .into_bytes(),
            );
        }

        let mut pdf = b"%PDF-1.4\n".to_vec();
        let mut offsets = Vec::with_capacity(objs.len());
        for obj in &objs {
            offsets.push(pdf.len());
            pdf.extend_from_slice(obj);
        }
        let xref_offset = pdf.len();
        pdf.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes(),
        );
        for off in offsets {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
                objs.len() + 1
            )
            .as_bytes(),
        );
        std::fs::write(&pdf_path, &pdf).unwrap();

        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = || app.state::<Mutex<Session>>();
        new_return(state(), 2026, vec![]).unwrap();
        set_fact(
            state(),
            "us.filing_status".into(),
            Some(serde_json::json!("single")),
        )
        .unwrap();

        let resp = import_prior_return(state(), pdf_path.to_string_lossy().into_owned(), None)
            .expect("prior PDF carryover import should succeed");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(resp.prior_tax_year, 2024);
        assert_eq!(resp.facts_applied, 5);
        assert!(resp.skipped_facts.is_empty());
        let cap = resp.capital_loss.expect("capital loss carryover");
        assert_eq!(cap.short_term_carryover, Money::from_dollars(1000));
        assert_eq!(cap.long_term_carryover, Money::from_dollars(8000));

        let guard = state();
        let session = guard.lock().unwrap();
        assert_eq!(
            session.graph().get_value("us.f1040.l7a").as_money(),
            Some(Money::from_dollars(-3000))
        );
    }

    #[test]
    fn passwordless_save_and_bytes_ipc_roundtrip_and_byoa_stage_apply() {
        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = || app.state::<Mutex<Session>>();

        new_return(state(), 2025, vec![]).unwrap();
        for (id, val) in [
            ("us.filing_status", serde_json::json!("single")),
            (
                "us.taxpayer.marital_status_dec31",
                serde_json::json!("never_married"),
            ),
            ("us.taxpayer.dob", serde_json::json!("1985-05-05")),
            (
                "us.taxpayer.ssn_valid_for_employment",
                serde_json::json!(true),
            ),
            ("us.eic.opt_out", serde_json::json!(true)),
        ] {
            set_fact(state(), id.into(), Some(val)).unwrap();
        }

        let intake = t4a_agent::StagedIntake {
            schema_version: 1,
            tax_year: 2025,
            source_provider: "free:chatgpt".into(),
            documents: vec![t4a_agent::StagedDocument {
                kind: "w2".into(),
                owner: "taxpayer".into(),
                boxes: BTreeMap::from([
                    ("1".into(), "64000.00".into()),
                    ("2".into(), "8200.00".into()),
                ]),
                confidence_notes: vec![],
            }],
            facts: BTreeMap::new(),
            notes: vec![],
            warnings: vec![],
        };

        let report = validate_staged_intake(state(), intake.clone()).unwrap();
        assert!(report.valid);
        let applied = apply_staged_intake(state(), report.sanitized).unwrap();
        assert_eq!(applied.documents_added, 1);

        // Save passwordless (T4A_ENC_02 mode 0x01) as bytes and reopen in fresh session.
        let encoded = save_return_bytes(state(), None, None).unwrap();
        let raw = BASE64_STANDARD.decode(&encoded).unwrap();
        assert_eq!(&raw[..10], t4a_session::MAGIC_HEADER_V2);
        assert_eq!(raw[10], t4a_session::crypto::MODE_APP_ENVELOPE);

        new_return(state(), 2025, vec![]).unwrap();
        let reopened = open_return_bytes(state(), encoded, None).unwrap();
        assert_eq!(reopened.tax_year, 2025);
        assert_eq!(
            get_summary(state()).unwrap().jurisdictions[0]
                .agi
                .as_deref(),
            Some("64000.00")
        );

        let pdf_res = export_pdf_bytes(state()).unwrap();
        let pdf_bytes = BASE64_STANDARD.decode(&pdf_res.bytes_base64).unwrap();
        assert!(pdf_bytes.starts_with(b"%PDF-"));
        assert!(pdf_res.pages > 0);
    }

    #[test]
    fn list_state_form_blanks_reports_pinned_catalog_entries() {
        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = app.state::<Mutex<Session>>();
        let dir = tempfile::tempdir().unwrap();
        state
            .lock()
            .unwrap()
            .set_forms_cache_dir(dir.path().to_path_buf());

        let il = list_state_form_blanks(state.clone(), "IL".into()).unwrap();
        assert_eq!(il.len(), 1);
        assert_eq!(il[0].source_id, "ildor.il1040.2025");
        assert!(!il[0].cached);
        assert!(!il[0].verified);

        let ny = list_state_form_blanks(state, "ny".into()).unwrap();
        assert_eq!(ny.len(), 21);
    }

    #[test]
    fn list_state_form_blanks_recognizes_bundled_official_pdfs() {
        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = app.state::<Mutex<Session>>();
        let dir = tempfile::tempdir().unwrap();
        let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        {
            let mut session = state.lock().unwrap();
            session.set_forms_root(repo_root);
            session.set_forms_cache_dir(dir.path().to_path_buf());
        }

        let il = list_state_form_blanks(state.clone(), "IL".into()).unwrap();
        assert_eq!(il.len(), 1);
        assert!(il[0].cached && il[0].verified);

        let ma = list_state_form_blanks(state.clone(), "MA".into()).unwrap();
        assert_eq!(ma.len(), 1);
        assert!(ma[0].cached && ma[0].verified);

        // download_state_form_blank short-circuits offline when bundled and verified.
        let downloaded = download_state_form_blank(state, "ma-dor.form1.2025".into()).unwrap();
        assert!(downloaded.cached && downloaded.verified);
    }

    #[test]
    fn save_and_open_bytes_preserves_resume_state() {
        let app = tauri::test::mock_app();
        app.manage(Mutex::new(Session::new()));
        let state = app.state::<Mutex<Session>>();

        new_return(state.clone(), 2025, vec!["ca".into()]).unwrap();
        let resume = t4a_session::ResumeState {
            screen: Some("interview".into()),
            interview_section: Some("federal".into()),
            guided_stage: Some("deductions".into()),
            personal_step: Some(2),
            topic: Some("education".into()),
            documents_section: Some("deductions".into()),
            form: Some("us.f1040".into()),
            selected_instances: BTreeMap::from([("us.edu.student".into(), 0)]),
            completed_sections: vec!["docs:income".into()],
            skipped_topics: vec!["federal:education".into()],
        };
        let encoded = save_return_bytes(state.clone(), None, Some(resume.clone())).unwrap();

        new_return(state.clone(), 2025, vec![]).unwrap();
        let reopened = open_return_bytes(state, encoded, None).unwrap();
        assert_eq!(reopened.resume.as_ref(), Some(&resume));
    }

    #[test]
    fn resolve_default_save_dir_uses_documents_subfolder_or_data_dir_fallback() {
        let synthetic_docs = std::path::PathBuf::from("C:\\Users\\Synthetic\\Documents");
        assert_eq!(
            resolve_default_save_dir(Some(synthetic_docs.clone())),
            synthetic_docs.join("Tax Return 4 All")
        );
        assert_eq!(
            resolve_default_save_dir(None),
            t4a_agent::default_data_dir()
        );
    }
}

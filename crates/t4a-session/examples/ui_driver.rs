//! Test-only JSON-lines adapter for browser scenarios. No network listener or app backdoor.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};
use t4a_session::*;

#[derive(serde::Serialize)]
struct Import1099bCsvResponse {
    imported_lots: usize,
    facts_applied: usize,
    skipped_facts: Vec<String>,
    warnings: Vec<t4a_import::ImportWarning>,
    delta: Delta,
}

#[derive(serde::Serialize)]
struct ImportPriorReturnResponse {
    prior_tax_year: u32,
    facts_applied: usize,
    skipped_facts: Vec<String>,
    capital_loss: Option<t4a_import::CapitalLossCarryover>,
    charitable_count: usize,
    rental_passive_count: usize,
    asset_count: usize,
    carryover_history: Option<CarryoverHistory>,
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

fn args<T: DeserializeOwned>(value: Value) -> Result<T, Box<dyn std::error::Error>> {
    Ok(serde_json::from_value(value)?)
}

fn dispatch(
    session: &mut Session,
    command: &str,
    value: Value,
    out: &mut Vec<u8>,
) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        "new_return" => serde_json::to_writer(&mut *out, &session.new_return(args(value)?)?)?,
        "open_return" => serde_json::to_writer(&mut *out, &session.open_return(args(value)?)?)?,
        "open_return_bytes" => {
            #[derive(serde::Deserialize)]
            struct OpenBytesArgs {
                bytes_base64: String,
                passphrase: Option<String>,
            }
            let req: OpenBytesArgs = args(value)?;
            let raw = STANDARD.decode(&req.bytes_base64)?;
            let pass = req.passphrase.as_deref().filter(|s| !s.is_empty());
            serde_json::to_writer(&mut *out, &session.open_return_bytes(&raw, pass)?)?
        }
        "save_return" => {
            #[derive(serde::Deserialize)]
            struct SaveArgs {
                path: String,
                passphrase: Option<String>,
                #[serde(default)]
                resume: Option<ResumeState>,
            }
            let req: SaveArgs = args(value)?;
            if req.resume.is_some() {
                session.set_resume_state(req.resume);
            }
            session.save_return(SaveReturnRequest {
                path: req.path.clone(),
                passphrase: req.passphrase.clone(),
            })?;
            session.record_history_if_configured(
                HistoryTrigger::Manual,
                Some(&req.path),
                req.passphrase.as_deref(),
            );
            out.extend_from_slice(b"null");
        }
        "save_return_bytes" => {
            #[derive(serde::Deserialize)]
            struct SaveBytesArgs {
                passphrase: Option<String>,
                #[serde(default)]
                resume: Option<ResumeState>,
            }
            let req: SaveBytesArgs = if value.is_null() {
                SaveBytesArgs {
                    passphrase: None,
                    resume: None,
                }
            } else {
                args(value)?
            };
            if req.resume.is_some() {
                session.set_resume_state(req.resume);
            }
            let pass = req.passphrase.as_deref().filter(|s| !s.is_empty());
            let bytes = session.save_return_bytes(pass)?;
            session.record_history_if_configured(HistoryTrigger::Manual, None, pass);
            serde_json::to_writer(&mut *out, &STANDARD.encode(&bytes))?
        }
        "set_fact" => serde_json::to_writer(&mut *out, &session.set_fact(args(value)?)?)?,
        "add_document" => serde_json::to_writer(&mut *out, &session.add_document(args(value)?)?)?,
        "remove_document" => {
            serde_json::to_writer(&mut *out, &session.remove_document(args(value)?)?)?
        }
        "get_documents" => serde_json::to_writer(&mut *out, &session.get_documents())?,
        "update_document" => {
            #[derive(serde::Deserialize)]
            struct Update {
                doc_id: String,
                data: std::collections::BTreeMap<String, String>,
                #[serde(default)]
                owner: Option<String>,
            }
            let update: Update = args(value)?;
            serde_json::to_writer(
                &mut *out,
                &session.update_document_with_owner(&update.doc_id, update.data, update.owner)?,
            )?
        }
        "add_group_instance" => {
            serde_json::to_writer(&mut *out, &session.add_group_instance(args(value)?)?)?
        }
        "remove_group_instance" => {
            serde_json::to_writer(&mut *out, &session.remove_group_instance(args(value)?)?)?
        }
        "get_interview" => serde_json::to_writer(&mut *out, &session.get_interview(args(value)?)?)?,
        "list_jurisdictions" => {
            let tax_year = if value.is_null() {
                session.handle().tax_year
            } else {
                let req: ListJurisdictionsRequest = args(value)?;
                req.tax_year.unwrap_or_else(|| session.handle().tax_year)
            };
            serde_json::to_writer(&mut *out, &session.list_jurisdictions(tax_year))?
        }
        "list_forms" => serde_json::to_writer(&mut *out, &session.list_forms())?,
        "get_form" => serde_json::to_writer(&mut *out, &session.get_form(args(value)?)?)?,
        "get_summary" => serde_json::to_writer(&mut *out, &session.get_summary()?)?,
        "get_diagnostics" => serde_json::to_writer(&mut *out, &session.get_diagnostics()?)?,
        "explain" => {
            let request: ExplainRequest = args(value)?;
            serde_json::to_writer(&mut *out, &session.explain(&request.id)?)?
        }
        "list_export_forms" => serde_json::to_writer(&mut *out, &session.list_export_forms())?,
        "export_pdf" => serde_json::to_writer(&mut *out, &session.export_pdf(args(value)?)?)?,
        "export_pdf_bytes" => {
            let (bytes, resp) = session.export_pdf_bytes()?;
            serde_json::to_writer(
                &mut *out,
                &json!({
                    "bytes_base64": STANDARD.encode(&bytes),
                    "pages": resp.pages,
                    "forms": resp.forms,
                }),
            )?
        }
        "compute_amendment" => {
            #[derive(serde::Deserialize)]
            struct AmendPathArgs {
                original_path: String,
                original_passphrase: Option<String>,
                inputs: t4a_session::AmendInputs,
            }
            let req: AmendPathArgs = args(value)?;
            let mut orig = Session::new();
            orig.open_return(OpenReturnRequest {
                path: req.original_path,
                passphrase: req.original_passphrase,
            })?;
            serde_json::to_writer(&mut *out, &session.compute_amendment(&orig, &req.inputs)?)?
        }
        "compute_amendment_bytes" => {
            #[derive(serde::Deserialize)]
            struct AmendBytesArgs {
                original_bytes_base64: String,
                original_passphrase: Option<String>,
                inputs: t4a_session::AmendInputs,
            }
            let req: AmendBytesArgs = args(value)?;
            let raw = STANDARD.decode(req.original_bytes_base64.trim())?;
            let pass = req.original_passphrase.as_deref().filter(|s| !s.is_empty());
            let mut orig = Session::new();
            orig.open_return_bytes(&raw, pass)?;
            serde_json::to_writer(&mut *out, &session.compute_amendment(&orig, &req.inputs)?)?
        }
        "export_amendment_pdf" => {
            #[derive(serde::Deserialize)]
            struct ExportAmendPathArgs {
                original_path: String,
                original_passphrase: Option<String>,
                inputs: t4a_session::AmendInputs,
                path: String,
            }
            let req: ExportAmendPathArgs = args(value)?;
            let mut orig = Session::new();
            orig.open_return(OpenReturnRequest {
                path: req.original_path,
                passphrase: req.original_passphrase,
            })?;
            serde_json::to_writer(
                &mut *out,
                &session.export_amendment_pdf(
                    &orig,
                    &req.inputs,
                    ExportPdfRequest { path: req.path },
                )?,
            )?
        }
        "export_amendment_pdf_bytes" => {
            #[derive(serde::Deserialize)]
            struct ExportAmendBytesArgs {
                original_bytes_base64: String,
                original_passphrase: Option<String>,
                inputs: t4a_session::AmendInputs,
            }
            let req: ExportAmendBytesArgs = args(value)?;
            let raw = STANDARD.decode(req.original_bytes_base64.trim())?;
            let pass = req.original_passphrase.as_deref().filter(|s| !s.is_empty());
            let mut orig = Session::new();
            orig.open_return_bytes(&raw, pass)?;
            let (bytes, resp) = session.export_amendment_pdf_bytes(&orig, &req.inputs)?;
            serde_json::to_writer(
                &mut *out,
                &json!({
                    "bytes_base64": STANDARD.encode(&bytes),
                    "pages": resp.pages,
                    "forms": resp.forms,
                }),
            )?
        }
        "import_1099b_csv" => {
            #[derive(serde::Deserialize)]
            struct ImportCsvArgs {
                path: String,
                start_index: Option<usize>,
                wash_sale_reviewed: Option<bool>,
            }
            let req: ImportCsvArgs = args(value)?;
            let result = t4a_import::import_1099b_csv_file(
                &req.path,
                t4a_import::CsvImportOptions {
                    start_index: req.start_index.unwrap_or(0),
                    wash_sale_reviewed: req.wash_sale_reviewed.unwrap_or(false),
                },
            )?;
            let imported_lots = result.lots.len();
            let (applicable, skipped_facts) = partition_known_facts(session, result.facts);
            let facts_applied = applicable.len();
            let delta = session.apply_facts(applicable)?;
            serde_json::to_writer(
                &mut *out,
                &Import1099bCsvResponse {
                    imported_lots,
                    facts_applied,
                    skipped_facts,
                    warnings: result.warnings,
                    delta,
                },
            )?
        }
        "import_prior_return" => {
            #[derive(serde::Deserialize)]
            struct ImportPriorArgs {
                path: String,
                passphrase: Option<String>,
            }
            let req: ImportPriorArgs = args(value)?;
            let pass = req.passphrase.as_deref().filter(|s| !s.is_empty());
            let bundle = t4a_import::extract_carryovers_from_file(&req.path, pass)?;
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
            serde_json::to_writer(
                &mut *out,
                &ImportPriorReturnResponse {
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
                },
            )?
        }
        "get_carryover_history" => serde_json::to_writer(&mut *out, &session.carryover_history())?,
        "set_carryover_history" => {
            #[derive(serde::Deserialize)]
            struct SetHistoryArgs {
                #[serde(default)]
                history: Option<CarryoverHistory>,
            }
            let req: SetHistoryArgs = args(value)?;
            session.set_carryover_history(req.history);
            serde_json::to_writer(&mut *out, &session.carryover_history())?
        }
        "compare_prior_return" => {
            #[derive(serde::Deserialize)]
            struct ComparePriorArgs {
                path: String,
                passphrase: Option<String>,
            }
            let req: ComparePriorArgs = args(value)?;
            let pass = req.passphrase.as_deref().filter(|s| !s.is_empty());
            serde_json::to_writer(
                &mut *out,
                &t4a_import::compare_with_prior_file(
                    std::path::Path::new(&req.path),
                    pass,
                    session,
                )?,
            )?
        }
        "set_history_dir" => {
            #[derive(serde::Deserialize)]
            struct DirArgs {
                path: String,
            }
            let req: DirArgs = args(value)?;
            session.set_history_dir(req.path);
            out.extend_from_slice(b"null");
        }
        "get_autosave_settings" => {
            serde_json::to_writer(&mut *out, &session.get_autosave_settings()?)?
        }
        "save_autosave_settings" => {
            #[derive(serde::Deserialize)]
            struct UpdateArgs {
                update: AutoSaveSettingsUpdate,
            }
            let req: UpdateArgs = args(value)?;
            serde_json::to_writer(&mut *out, &session.update_autosave_settings(req.update)?)?
        }
        "autosave_return" => {
            #[derive(serde::Deserialize, Default)]
            struct AutoSaveArgs {
                #[serde(default)]
                path: Option<String>,
                #[serde(default)]
                passphrase: Option<String>,
                #[serde(default)]
                resume: Option<ResumeState>,
                #[serde(default)]
                force: Option<bool>,
            }
            let req: AutoSaveArgs = if value.is_null() {
                AutoSaveArgs::default()
            } else {
                args(value)?
            };
            if req.resume.is_some() {
                session.set_resume_state(req.resume);
            }
            serde_json::to_writer(
                &mut *out,
                &session.autosave_return(
                    req.path.as_deref(),
                    req.passphrase.as_deref(),
                    req.force.unwrap_or(false),
                )?,
            )?
        }
        "list_history_snapshots" => {
            serde_json::to_writer(&mut *out, &session.list_history_snapshots()?)?
        }
        "restore_history_snapshot" => {
            #[derive(serde::Deserialize)]
            struct RestoreArgs {
                id: String,
                #[serde(default)]
                passphrase: Option<String>,
            }
            let req: RestoreArgs = args(value)?;
            let pass = req.passphrase.as_deref().filter(|s| !s.is_empty());
            serde_json::to_writer(&mut *out, &session.restore_history_snapshot(&req.id, pass)?)?
        }
        "delete_history_snapshot" => {
            #[derive(serde::Deserialize)]
            struct DeleteArgs {
                id: String,
            }
            let req: DeleteArgs = args(value)?;
            let deleted = session.delete_history_snapshot(&req.id)?;
            serde_json::to_writer(&mut *out, &json!({ "deleted": deleted }))?
        }
        "clear_history_snapshots" => {
            let deleted_count = session.clear_history_snapshots()?;
            serde_json::to_writer(&mut *out, &json!({ "deleted_count": deleted_count }))?
        }
        "reset_session" => {
            *session = Session::new();
            out.extend_from_slice(b"null");
        }
        "preview_pdf_documents" => {
            #[derive(serde::Deserialize)]
            struct PreviewPdfArgs {
                path: String,
            }
            let req: PreviewPdfArgs = args(value)?;
            serde_json::to_writer(
                &mut *out,
                &t4a_import::extract_tax_documents_from_pdf_file(&req.path)?,
            )?
        }
        _ => return Err(format!("Unknown UI driver command: {command}").into()),
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Session::new();
    let mut output = io::stdout().lock();
    let mut result_buf = Vec::with_capacity(64 * 1024);
    for line in io::stdin().lock().lines() {
        result_buf.clear();
        let res = (|| -> Result<(), Box<dyn std::error::Error>> {
            let request: Value = serde_json::from_str(&line?)?;
            let command = request["command"].as_str().ok_or("Missing command")?;
            dispatch(
                &mut session,
                command,
                request["args"].clone(),
                &mut result_buf,
            )
        })();
        match res {
            Ok(()) => {
                output.write_all(b"{\"result\":")?;
                output.write_all(&result_buf)?;
                output.write_all(b"}\n")?;
            }
            Err(error) => {
                let err_json = json!({ "error": { "message": error.to_string() } });
                serde_json::to_writer(&mut output, &err_json)?;
                output.write_all(b"\n")?;
            }
        }
        output.flush()?;
    }
    Ok(())
}

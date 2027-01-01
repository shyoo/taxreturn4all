use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use t4a_cli::{
    check_diagnostics, check_expected, compute_lines, entry_sheet, explain_line, fbar, parity,
    run_scenario,
};

#[derive(Parser)]
#[command(name = "t4a", about = "Tax Return 4 All CLI engine runner", version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Computes a scenario and prints all derived lines.
    Compute {
        /// Path to the scenario TOML file.
        scenario: PathBuf,
        /// Format output as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Diffs computed values against `[expected]` in the scenario file.
    Check {
        /// Path to the scenario TOML file.
        scenario: PathBuf,
    },
    /// Explains the computation trace and citations for a specific line.
    Explain {
        /// Path to the scenario TOML file.
        scenario: PathBuf,
        /// The line or fact ID to explain (e.g. us.f1040.l15).
        line_id: String,
    },
    /// Extracts non-PII line values and amounts from a flattened tax return PDF.
    Extract {
        /// Input flattened tax return PDF file.
        input: PathBuf,
        /// Output path for extracted values (JSON or TOML scenario).
        #[arg(long)]
        out: PathBuf,
        /// Emit scenario TOML [expected] table format for `t4a check`.
        #[arg(long)]
        as_scenario: bool,
    },
    /// Compares a synthetic scenario with an oracle printout of the same return, line by line.
    ///
    /// Reads official-form lines from the oracle PDF and from our own printout and diffs them
    /// with each other and with the engine. See fixtures/parity/README.md and docs/CLEANROOM.md.
    Parity {
        /// Path to the synthetic scenario TOML file.
        scenario: PathBuf,
        /// The oracle's printed return, saved as PDF outside the repository.
        #[arg(long)]
        oracle: PathBuf,
        /// Fictitious identity typed into the oracle (`"id.*" = "..."` entries), so our printout
        /// can include forms that need names and SSNs.
        #[arg(long)]
        identity: Option<PathBuf>,
        /// New file for the full Markdown report; never overwrites an existing file.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Prints a Markdown entry sheet (or JSON with `--json`) for entering a synthetic scenario into the oracle.
    EntrySheet {
        /// Path to the scenario TOML file.
        scenario: PathBuf,
        /// Emit machine-readable JSON for scripted oracle entry.
        #[arg(long)]
        json: bool,
        /// Optional fictitious identity TOML file (`"id.*" = "..."`) to include in `--json` output.
        #[arg(long)]
        identity: Option<PathBuf>,
    },
    /// Prints the FBAR (FinCEN Report 114) worksheet: per filer, whether an FBAR is required
    /// and every item to enter at FinCEN's BSA E-Filing System. It never files the FBAR.
    Fbar {
        /// Path to the scenario TOML file.
        scenario: PathBuf,
        /// Emit machine-readable JSON.
        #[arg(long)]
        json: bool,
        /// Identity file (`"id.*" = "..."`) with institution names, addresses and account
        /// numbers (`id.foreign_account.<n>.*`), kept outside the repository.
        #[arg(long)]
        identity: Option<PathBuf>,
    },
    /// Exports filled official tax forms PDF package for a scenario (verification & reference).
    Pdf {
        /// Path to the scenario TOML file.
        scenario: PathBuf,
        /// Output path for the generated PDF package.
        #[arg(long)]
        out: PathBuf,
        /// Identity file (`"id.*" = "..."` entries) for forms that need names and SSNs.
        #[arg(long)]
        identity: Option<PathBuf>,
    },
    /// Imports brokerage Form 1099-B transactions from a CSV file.
    ImportCsv {
        /// Input Form 1099-B CSV file.
        input: PathBuf,
        /// Output path for imported lots and facts (`.json` or `.toml`).
        #[arg(long)]
        out: PathBuf,
        /// Starting index for `us.1099-b.<n>.*` facts.
        #[arg(long, default_value_t = 0)]
        start_index: usize,
        /// Mark imported lots as having completed cross-account/spouse/IRA wash-sale review.
        #[arg(long)]
        wash_sale_reviewed: bool,
    },
    /// Extracts carryovers and depreciable asset roll-forwards from a prior-year `.t4a` or `.pdf` file.
    ImportPrior {
        /// Prior-year `.t4a` save file (plaintext JSON or encrypted) or flattened return `.pdf`.
        prior: PathBuf,
        /// Output path for the extracted carryover bundle JSON.
        #[arg(long)]
        out: PathBuf,
        /// Passphrase for decrypting an encrypted `.t4a` save file.
        #[arg(long)]
        passphrase: Option<String>,
    },
    /// Scans a local text-based W-2 / 1099 PDF and emits redacted preview JSON.
    ImportPdf {
        /// Input local W-2 / 1099 PDF file.
        input: PathBuf,
        /// Optional output path for preview JSON (defaults to stdout).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Reconciles an amended `.t4a` return against the original `.t4a` return (Form 1040-X)
    /// and optionally exports the filled TY2025 Form 1040-X PDF package.
    Amend {
        /// Original (or previously IRS-adjusted) `.t4a` save file.
        #[arg(long)]
        original: PathBuf,
        /// Corrected/amended `.t4a` save file.
        #[arg(long)]
        amended: PathBuf,
        /// Passphrase for an encrypted original `.t4a` file.
        #[arg(long)]
        original_passphrase: Option<String>,
        /// Passphrase for an encrypted amended `.t4a` file.
        #[arg(long)]
        amended_passphrase: Option<String>,
        /// Tax paid with the original return (Line 16, excluding penalties/interest).
        #[arg(long, default_value = "0.00")]
        paid_with_original: String,
        /// Additional tax paid after filing the original return (Line 16).
        #[arg(long, default_value = "0.00")]
        additional_paid: String,
        /// Override Line 18 overpayment shown on the original return (defaults to original Form 1040 line 34).
        #[arg(long)]
        prior_overpayment: Option<String>,
        /// Amount of Line 21 overpayment to apply to next year's estimated tax (Line 23).
        #[arg(long, default_value = "0.00")]
        apply_est: String,
        /// Part II Explanation of Changes.
        #[arg(long, default_value = "")]
        explanation: String,
        /// Optional path to write the filled, flattened TY2025 Form 1040-X PDF.
        #[arg(long)]
        output_pdf: Option<PathBuf>,
        /// Emit machine-readable JSON to stdout.
        #[arg(long)]
        json: bool,
    },
    /// Runs the stdio JSON-RPC 2.0 MCP server (opt-in via settings or --allow-mcp).
    Mcp {
        /// Optional `.t4a` return file to inspect or stage drafts against.
        #[arg(long = "return")]
        return_path: Option<PathBuf>,
        /// Passphrase for an encrypted `.t4a` return file.
        #[arg(long)]
        passphrase: Option<String>,
        /// Explicitly allow MCP tool calls without enabling it in persisted settings.
        #[arg(long)]
        allow_mcp: bool,
        /// Optional path to encrypted agent settings file.
        #[arg(long)]
        settings: Option<PathBuf>,
        /// Optional directory for staged intake drafts.
        #[arg(long)]
        staging_dir: Option<PathBuf>,
    },
    /// AI intake schema, validation, staging, and return-application commands.
    Intake {
        #[command(subcommand)]
        subcommand: IntakeCommands,
    },
    /// Invokes one canonical AI assistant tool directly and prints JSON to stdout.
    Tool {
        /// Canonical tool name (e.g. get_intake_schema, get_return_summary).
        name: String,
        /// JSON object string of tool arguments (defaults to `{}`).
        #[arg(long)]
        args: Option<String>,
        /// Optional `.t4a` return file to load before running the tool.
        #[arg(long = "return")]
        return_path: Option<PathBuf>,
        /// Passphrase for an encrypted `.t4a` return file.
        #[arg(long)]
        passphrase: Option<String>,
    },
}

#[derive(Subcommand)]
enum IntakeCommands {
    /// Prints the strict JSON Schema for StagedIntake payloads.
    Schema,
    /// Validates a StagedIntake JSON file against the engine without modifying any return.
    Validate {
        /// Path to the StagedIntake JSON file.
        json: PathBuf,
        /// Optional `.t4a` return file to validate against.
        #[arg(long = "return")]
        return_path: Option<PathBuf>,
        /// Passphrase for an encrypted `.t4a` return file.
        #[arg(long)]
        passphrase: Option<String>,
    },
    /// Validates and writes a sanitized StagedIntake draft JSON file.
    Stage {
        /// Input raw or pasted StagedIntake JSON file (markdown fences supported).
        json: PathBuf,
        /// Output path for the sanitized staged draft JSON.
        #[arg(long)]
        out: PathBuf,
        /// Optional `.t4a` return file to validate against.
        #[arg(long = "return")]
        return_path: Option<PathBuf>,
        /// Passphrase for an encrypted `.t4a` return file.
        #[arg(long)]
        passphrase: Option<String>,
    },
    /// Applies a validated StagedIntake draft JSON file to a `.t4a` return.
    Apply {
        /// Input `.t4a` return file.
        #[arg(long = "return")]
        return_path: PathBuf,
        /// StagedIntake JSON file to apply.
        #[arg(long)]
        staged: PathBuf,
        /// Optional output `.t4a` path (defaults to updating `--return` in place).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Passphrase for opening and saving an encrypted `.t4a` return file.
        #[arg(long)]
        passphrase: Option<String>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Compute { scenario, json } => match run_scenario(&scenario) {
            Ok((_, graph, diags)) => {
                let lines = compute_lines(&graph);
                if json {
                    let out = serde_json::json!({
                        "lines": lines,
                        "diagnostics": diags,
                    });
                    println!("{}", serde_json::to_string_pretty(&out).unwrap());
                } else {
                    for (id, val) in &lines {
                        println!("{id} = {val}");
                    }
                    if !diags.is_empty() {
                        eprintln!("\nDiagnostics ({}):", diags.len());
                        for d in &diags {
                            eprintln!("  [{:?}] {}: {:?}", d.severity, d.message, d.ids);
                        }
                    }
                }
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Error computing scenario: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Check { scenario } => match run_scenario(&scenario) {
            Ok((scen, graph, diagnostics)) => {
                let mut mismatches = check_expected(&scen, &graph);
                mismatches.extend(check_diagnostics(&scen, &diagnostics));
                if mismatches.is_empty() {
                    println!(
                        "OK: all {} expected lines matched in {}",
                        scen.expected.len(),
                        scenario.display()
                    );
                    if !scen.meta.expected_unsupported.is_empty() {
                        println!(
                            "Expected unsupported boundaries matched; this is not a filing-ready return."
                        );
                    }
                    ExitCode::SUCCESS
                } else {
                    eprintln!(
                        "FAILED: {} mismatch(es) in {}:",
                        mismatches.len(),
                        scenario.display()
                    );
                    for m in &mismatches {
                        eprintln!("  - {m}");
                    }
                    ExitCode::FAILURE
                }
            }
            Err(e) => {
                eprintln!("Error running check: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Explain { scenario, line_id } => match run_scenario(&scenario) {
            Ok((_, graph, _)) => match explain_line(&graph, &line_id) {
                Ok(exp) => {
                    println!("Line:     {} ({})", exp.id, exp.label);
                    println!("Value:    {}", exp.value.as_deref().unwrap_or("<absent>"));
                    println!("Formula:  {}", exp.formula);
                    if !exp.citations.is_empty() {
                        println!("Citations:");
                        for c in &exp.citations {
                            if let Some(ref url) = c.url {
                                println!("  - {} ({})", c.text, url);
                            } else {
                                println!("  - {}", c.text);
                            }
                        }
                    }
                    if !exp.inputs.is_empty() {
                        println!("Inputs:");
                        for i in &exp.inputs {
                            println!(
                                "  - {}: {} ({})",
                                i.id,
                                i.value.as_deref().unwrap_or("<absent>"),
                                i.label
                            );
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("Error explaining line: {e}");
                    ExitCode::FAILURE
                }
            },
            Err(e) => {
                eprintln!("Error running scenario: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Extract {
            input,
            out,
            as_scenario,
        } => match t4a_extract::extract_and_write(&input, &out, as_scenario) {
            Ok(summary) => {
                println!(
                    "OK: extracted {} values across {} recognized pages ({} total pages, {} unmatched amounts, {} duplicate pages skipped)",
                    summary.values.len(),
                    summary.pages_recognised,
                    summary.pages_total,
                    summary.unmatched_amount_count,
                    summary.duplicate_pages_skipped
                );
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Error during extraction: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::Parity {
            scenario,
            oracle,
            identity,
            out,
        } => match parity::run_parity(&scenario, &oracle, identity.as_deref()) {
            Ok(report) => {
                print!("{}", report.summary());
                if let Some(out) = out {
                    match parity::write_report(&report, &out) {
                        Ok(path) => println!("Report written to {}", path.display()),
                        Err(e) => {
                            eprintln!("Error writing report: {e}");
                            return ExitCode::FAILURE;
                        }
                    }
                }
                if report.verdict() == parity::Verdict::MatchOnComparedLines {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(e) => {
                eprintln!("Error running parity: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::EntrySheet {
            scenario,
            json,
            identity,
        } => {
            let id_map = match identity.as_deref().map(parity::load_identity).transpose() {
                Ok(id) => id.unwrap_or_default(),
                Err(e) => {
                    eprintln!("Error reading identity: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match t4a_model::Scenario::from_file(&scenario)
                .map_err(t4a_cli::CliError::from)
                .and_then(|sc| {
                    if json {
                        entry_sheet::entry_sheet_json(&sc, &id_map)
                    } else {
                        entry_sheet::entry_sheet(&sc)
                    }
                }) {
                Ok(sheet) => {
                    if json {
                        println!("{sheet}");
                    } else {
                        print!("{sheet}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("Error writing entry sheet: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Fbar {
            scenario,
            json,
            identity,
        } => {
            let id_map = match identity.as_deref().map(parity::load_identity).transpose() {
                Ok(id) => id.unwrap_or_default(),
                Err(e) => {
                    eprintln!("Error reading identity: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let report = t4a_model::Scenario::from_file(&scenario)
                .map_err(t4a_cli::CliError::from)
                .and_then(|sc| fbar::fbar_report(&sc, &id_map));
            match report.and_then(|r| {
                if json {
                    fbar::render_json(&r)
                } else {
                    Ok(fbar::render_markdown(&r))
                }
            }) {
                Ok(text) => {
                    print!("{text}");
                    if json {
                        println!();
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("Error writing FBAR worksheet: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Pdf {
            scenario,
            out,
            identity,
        } => {
            let sc = match t4a_model::Scenario::from_file(&scenario) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Error reading scenario: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let identity = match identity.as_deref().map(parity::load_identity).transpose() {
                Ok(identity) => identity.unwrap_or_default(),
                Err(e) => {
                    eprintln!("Error reading identity: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let session = match parity::session_with_identity(&sc, &identity) {
                Ok(session) => session,
                Err(e) => {
                    eprintln!("Error loading scenario: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match session.export_pdf(t4a_session::ExportPdfRequest {
                path: out.display().to_string(),
            }) {
                Ok(resp) => {
                    println!(
                        "OK: exported {} pages for forms {:?} to {}",
                        resp.pages,
                        resp.forms,
                        out.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("Error exporting PDF: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::ImportCsv {
            input,
            out,
            start_index,
            wash_sale_reviewed,
        } => {
            let options = t4a_import::CsvImportOptions {
                start_index,
                wash_sale_reviewed,
            };
            match t4a_import::import_1099b_csv_file(&input, options) {
                Ok(result) => {
                    let is_toml = out
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("toml"));
                    let serialized = if is_toml {
                        Ok(format_csv_result_as_toml(&result))
                    } else {
                        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())
                    };
                    match serialized.and_then(|text| write_output_file(&out, &text)) {
                        Ok(()) => {
                            for w in &result.warnings {
                                eprintln!("Warning [{:?}]: {}", w.kind, w.message);
                            }
                            println!(
                                "OK: imported {} lot(s) ({} fact(s), {} warning(s), {} PII column(s) stripped) to {}",
                                result.lots.len(),
                                result.facts.len(),
                                result.warnings.len(),
                                result.stripped_pii_columns.len(),
                                out.display()
                            );
                            ExitCode::SUCCESS
                        }
                        Err(e) => {
                            eprintln!("Error writing imported CSV output: {e}");
                            ExitCode::FAILURE
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error importing CSV: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::ImportPrior {
            prior,
            out,
            passphrase,
        } => match t4a_import::extract_carryovers_from_file(&prior, passphrase.as_deref()) {
            Ok(bundle) => {
                match serde_json::to_string_pretty(&bundle)
                    .map_err(|e| e.to_string())
                    .and_then(|text| write_output_file(&out, &text))
                {
                    Ok(()) => {
                        for w in &bundle.warnings {
                            eprintln!("Warning [{:?}]: {}", w.kind, w.message);
                        }
                        println!(
                            "OK: extracted TY{} carryovers ({} fact(s), {} charitable, {} rental, {} depreciable asset(s)) to {}",
                            bundle.source_tax_year,
                            bundle.facts.len(),
                            bundle.charitable_carryovers.len(),
                            bundle.rental_passive_carryovers.len(),
                            bundle.depreciable_assets.len(),
                            out.display()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("Error writing carryover bundle: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
            Err(e) => {
                eprintln!("Error importing prior-year return: {e}");
                ExitCode::FAILURE
            }
        },
        Commands::ImportPdf { input, out } => {
            match t4a_import::extract_tax_documents_from_pdf_file(&input) {
                Ok(preview) => {
                    for w in &preview.warnings {
                        eprintln!("Warning [{:?}]: {}", w.kind, w.message);
                    }
                    match serde_json::to_string_pretty(&preview) {
                        Ok(json) => {
                            if let Some(out_path) = out {
                                match write_output_file(&out_path, &json) {
                                    Ok(()) => {
                                        println!(
                                            "OK: extracted {} document candidate(s) and {} warning(s) to {}",
                                            preview.documents.len(),
                                            preview.warnings.len(),
                                            out_path.display()
                                        );
                                        ExitCode::SUCCESS
                                    }
                                    Err(e) => {
                                        eprintln!("Error writing PDF preview output: {e}");
                                        ExitCode::FAILURE
                                    }
                                }
                            } else {
                                println!("{json}");
                                ExitCode::SUCCESS
                            }
                        }
                        Err(e) => {
                            eprintln!("Error serializing PDF preview: {e}");
                            ExitCode::FAILURE
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error scanning PDF: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Commands::Amend {
            original,
            amended,
            original_passphrase,
            amended_passphrase,
            paid_with_original,
            additional_paid,
            prior_overpayment,
            apply_est,
            explanation,
            output_pdf,
            json,
        } => {
            let parse_m = |label: &str, s: &str| -> Result<t4a_money::Money, String> {
                s.parse::<t4a_money::Money>()
                    .map_err(|e| format!("Invalid {label} amount {s:?}: {e}"))
            };
            let inputs = t4a_session::AmendInputs {
                tax_paid_with_original: match parse_m("paid-with-original", &paid_with_original) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                additional_tax_paid: match parse_m("additional-paid", &additional_paid) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                extension_payment: None,
                prior_overpayment_received: match prior_overpayment
                    .as_deref()
                    .map(|s| parse_m("prior-overpayment", s))
                    .transpose()
                {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                apply_to_next_year_est: match parse_m("apply-est", &apply_est) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{e}");
                        return ExitCode::FAILURE;
                    }
                },
                explanation,
                qualifying_name: None,
            };
            let orig_session = match open_cli_session(&original, original_passphrase.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Error opening original return: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let amend_session = match open_cli_session(&amended, amended_passphrase.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Error opening amended return: {e}");
                    return ExitCode::FAILURE;
                }
            };
            let view = match amend_session.compute_amendment(&orig_session, &inputs) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("Error computing Form 1040-X: {e}");
                    return ExitCode::FAILURE;
                }
            };
            if let Some(pdf_out) = &output_pdf {
                if let Err(e) = amend_session.export_amendment_pdf(
                    &orig_session,
                    &inputs,
                    t4a_session::ExportPdfRequest {
                        path: pdf_out.display().to_string(),
                    },
                ) {
                    eprintln!("Error exporting Form 1040-X PDF: {e}");
                    return ExitCode::FAILURE;
                }
            }
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&view).unwrap_or_default()
                );
            } else {
                println!("Form 1040-X (Tax Year {})", view.tax_year);
                for l in &view.lines {
                    println!(
                        "Line {:>4} | {:<52} | A={:<10} | B={:<10} | C={}",
                        l.line,
                        l.label,
                        l.col_a.map_or_else(|| "-".into(), |m| m.to_string()),
                        l.col_b.map_or_else(|| "-".into(), |m| m.to_string()),
                        l.col_c
                    );
                }
                println!(
                    "Amount You Owe (Line 20): {} | Refund (Line 22): {} | Est Tax (Line 23): {}",
                    view.amount_you_owe, view.refund, view.applied_to_estimated_tax
                );
                if let Some(pdf_out) = output_pdf {
                    println!("Exported Form 1040-X PDF to {}", pdf_out.display());
                }
            }
            ExitCode::SUCCESS
        }
        Commands::Mcp {
            return_path,
            passphrase,
            allow_mcp,
            settings,
            staging_dir,
        } => {
            let session = match return_path.as_deref() {
                Some(path) => match open_cli_session(path, passphrase.as_deref()) {
                    Ok(s) => Some(s),
                    Err(e) => {
                        eprintln!("Error opening return: {e}");
                        return ExitCode::FAILURE;
                    }
                },
                None => None,
            };
            let settings_path = settings.unwrap_or_else(t4a_agent::default_settings_path);
            let staging = staging_dir.unwrap_or_else(t4a_agent::default_staging_dir);
            let mut server = t4a_agent::McpServer::new(
                session.as_ref(),
                Some(settings_path),
                staging,
                allow_mcp,
            );
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            if let Err(e) = server.serve(stdin.lock(), stdout.lock()) {
                eprintln!("MCP server error: {e}");
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Commands::Intake { subcommand } => match subcommand {
            IntakeCommands::Schema => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&t4a_agent::intake_json_schema())
                        .unwrap_or_default()
                );
                ExitCode::SUCCESS
            }
            IntakeCommands::Validate {
                json,
                return_path,
                passphrase,
            } => {
                let intake = match load_staged_intake(&json) {
                    Ok(i) => i,
                    Err(e) => {
                        eprintln!("Error reading staged intake JSON: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                let session = match session_for_intake(
                    return_path.as_deref(),
                    passphrase.as_deref(),
                    intake.tax_year,
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("Error initializing session: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                let report = t4a_agent::validate_staged_intake(&intake, &session);
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report).unwrap_or_default()
                );
                if report.valid {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            IntakeCommands::Stage {
                json,
                out,
                return_path,
                passphrase,
            } => {
                let intake = match load_staged_intake(&json) {
                    Ok(i) => i,
                    Err(e) => {
                        eprintln!("Error reading staged intake JSON: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                let session = match session_for_intake(
                    return_path.as_deref(),
                    passphrase.as_deref(),
                    intake.tax_year,
                ) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("Error initializing session: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                let report = t4a_agent::validate_staged_intake(&intake, &session);
                if !report.valid {
                    eprintln!(
                        "Validation failed: {}",
                        serde_json::to_string_pretty(&report.issues).unwrap_or_default()
                    );
                    return ExitCode::FAILURE;
                }
                let text = serde_json::to_string_pretty(&report.sanitized).unwrap_or_default();
                match write_output_file(&out, &text) {
                    Ok(()) => {
                        println!(
                            "OK: staged {} document(s) and {} fact(s) to {}",
                            report.accepted_documents.len(),
                            report.accepted_facts.len(),
                            out.display()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("Error writing staged intake file: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
            IntakeCommands::Apply {
                return_path,
                staged,
                out,
                passphrase,
            } => {
                let intake = match load_staged_intake(&staged) {
                    Ok(i) => i,
                    Err(e) => {
                        eprintln!("Error reading staged intake JSON: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                let mut session = match open_cli_session(&return_path, passphrase.as_deref()) {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("Error opening return: {e}");
                        return ExitCode::FAILURE;
                    }
                };
                match t4a_agent::apply_staged_intake(&mut session, &intake) {
                    Ok(res) => {
                        let dest = out.as_deref().unwrap_or(&return_path);
                        if let Err(e) = session.save_return(t4a_session::SaveReturnRequest {
                            path: dest.display().to_string(),
                            passphrase,
                        }) {
                            eprintln!("Error saving return: {e}");
                            return ExitCode::FAILURE;
                        }
                        println!(
                            "OK: applied {} document(s) and {} fact(s) to {}",
                            res.documents_added,
                            res.facts_applied,
                            dest.display()
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("Error applying staged intake: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
        },
        Commands::Tool {
            name,
            args,
            return_path,
            passphrase,
        } => {
            let args_val: serde_json::Value = match args.as_deref() {
                Some(raw) => match serde_json::from_str(raw) {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("Invalid JSON for --args: {e}");
                        return ExitCode::FAILURE;
                    }
                },
                None => serde_json::json!({}),
            };
            let session = match return_path.as_deref() {
                Some(path) => match open_cli_session(path, passphrase.as_deref()) {
                    Ok(s) => Some(s),
                    Err(e) => {
                        eprintln!("Error opening return: {e}");
                        return ExitCode::FAILURE;
                    }
                },
                None => None,
            };
            let mut ctx =
                t4a_agent::ToolContext::new(session.as_ref(), t4a_agent::default_staging_dir());
            match t4a_agent::call_tool(&name, &args_val, &mut ctx) {
                Ok(out) => {
                    println!("{}", serde_json::to_string_pretty(&out).unwrap_or_default());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("Tool error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}

fn open_cli_session(
    path: &std::path::Path,
    passphrase: Option<&str>,
) -> Result<t4a_session::Session, String> {
    let mut session = t4a_session::Session::new();
    session
        .open_return(t4a_session::OpenReturnRequest {
            path: path.display().to_string(),
            passphrase: passphrase.map(ToOwned::to_owned),
        })
        .map_err(|e| e.to_string())?;
    Ok(session)
}

fn session_for_intake(
    return_path: Option<&std::path::Path>,
    passphrase: Option<&str>,
    tax_year: u32,
) -> Result<t4a_session::Session, String> {
    if let Some(path) = return_path {
        return open_cli_session(path, passphrase);
    }
    let mut session = t4a_session::Session::new();
    session
        .new_return(t4a_session::NewReturnRequest {
            tax_year,
            states: Vec::new(),
        })
        .map_err(|e| e.to_string())?;
    Ok(session)
}

fn load_staged_intake(path: &std::path::Path) -> Result<t4a_agent::StagedIntake, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    t4a_agent::parse_pasted_staged_intake(&raw).map_err(|e| e.to_string())
}

fn write_output_file(path: &std::path::Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(path, contents).map_err(|e| e.to_string())
}

fn format_csv_result_as_toml(result: &t4a_import::CsvImportResult) -> String {
    let mut facts_table = toml::map::Map::new();
    for (k, v) in &result.facts {
        let tv = match v {
            t4a_graph::Value::Bool(b) => toml::Value::Boolean(*b),
            t4a_graph::Value::Integer(i) => toml::Value::Integer(*i),
            t4a_graph::Value::Money(m) => toml::Value::String(m.to_string()),
            t4a_graph::Value::Rate(r) => toml::Value::String(r.to_string()),
            t4a_graph::Value::Date(d) => toml::Value::String(d.to_string()),
            t4a_graph::Value::Enum(s) | t4a_graph::Value::Text(s) => toml::Value::String(s.clone()),
            t4a_graph::Value::Absent => continue,
        };
        facts_table.insert(k.clone(), tv);
    }

    let mut meta = toml::map::Map::new();
    meta.insert("id".into(), toml::Value::String("imported-1099b".into()));
    meta.insert("tax_year".into(), toml::Value::Integer(2025));
    meta.insert(
        "jurisdictions".into(),
        toml::Value::Array(vec![toml::Value::String("us".into())]),
    );
    meta.insert(
        "provenance".into(),
        toml::Value::String("imported-csv".into()),
    );

    let mut root = toml::map::Map::new();
    root.insert("meta".into(), toml::Value::Table(meta));
    root.insert("facts".into(), toml::Value::Table(facts_table));

    let mut out = String::new();
    out.push_str("# Form 1099-B lots imported by t4a import-csv\n");
    if !result.stripped_pii_columns.is_empty() {
        out.push_str(&format!(
            "# Stripped PII columns: {}\n",
            result.stripped_pii_columns.join(", ")
        ));
    }
    for w in &result.warnings {
        out.push_str(&format!("# Warning [{:?}]: {}\n", w.kind, w.message));
    }
    out.push_str(&toml::to_string_pretty(&toml::Value::Table(root)).unwrap_or_default());
    out
}

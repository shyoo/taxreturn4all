//! Open-Closed AI provider registry for document intake extraction.
//!
//! Supports:
//! - Direct HTTP APIs (`openai`, `anthropic`, `gemini`, `openai_compatible`)
//! - Free Web Prompt copy/paste mode (`free:chatgpt`, `free:claude`, `free:gemini`)
//! - Local subscription CLIs (`cli:claude`, `cli:codex`, `cli:agy`) on desktop targets
//! - Declarative external CLI manifests (`<extensions_dir>/adapters/*.json`)

#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub mod cli;
pub mod external;
pub mod http;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::AgentError;
use crate::privacy::Pseudonymizer;
use crate::settings::AgentSettings;
use crate::staged::{StagedIntake, intake_json_schema};

/// How an adapter accepts image attachments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageInputMode {
    Inline,
    SpawnFlag,
    None,
}

/// How a CLI or provider accepts prompts on a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamPromptsMode {
    Conversation,
    Once,
}

/// Category of an AI provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    HttpApi,
    CliSubscription,
    FreeWebPrompt,
    ExternalCli,
}

/// Capability table declared by each provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub image_input: ImageInputMode,
    pub stream_prompts: StreamPromptsMode,
    pub supports_json_schema: bool,
    pub supports_tools: bool,
}

/// Curated model choice offered in the AI Settings dropdown for a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelOption {
    pub id: String,
    pub label: String,
}

impl ModelOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// Descriptive metadata for a provider shown in the UI and CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderMeta {
    pub id: String,
    pub display_name: String,
    pub kind: ProviderKind,
    pub default_model: String,
    #[serde(default)]
    pub recommended_models: Vec<ModelOption>,
    pub requires_api_key: bool,
    pub supports_base_url: bool,
}

/// An attached document image or file sent for extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractAttachment {
    pub filename: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
}

/// Request sent to [`AgentProvider::extract_staged`].
#[derive(Debug, Clone)]
pub struct ExtractRequest {
    pub tax_year: u32,
    pub prompt_note: Option<String>,
    pub attachments: Vec<ExtractAttachment>,
    pub pseudonymizer: Pseudonymizer,
}

/// Outcome of an extraction request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ExtractOutcome {
    Staged {
        intake: StagedIntake,
        raw_text: String,
    },
    PromptForUser {
        prompt: String,
        schema_json: String,
        target_url: String,
    },
}

/// Category of a live progress/thinking event emitted during AI extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentProgressKind {
    Status,
    Thinking,
    Output,
    Completed,
    Error,
}

/// Live progress or intermediate-output event emitted while an AI provider runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentProgressEvent {
    #[serde(default)]
    pub run_id: String,
    pub kind: AgentProgressKind,
    pub phase: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl AgentProgressEvent {
    pub fn new(
        kind: AgentProgressKind,
        phase: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            run_id: String::new(),
            kind,
            phase: phase.into(),
            message: message.into(),
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// Extensible provider trait.
pub trait AgentProvider: Send + Sync {
    fn meta(&self) -> ProviderMeta;
    fn capabilities(&self) -> ProviderCapabilities;
    fn extract_staged(
        &self,
        req: &ExtractRequest,
        settings: &AgentSettings,
    ) -> Result<ExtractOutcome, AgentError>;

    /// Runs [`Self::extract_staged`] while emitting live progress and intermediate-output events.
    fn extract_staged_with_progress(
        &self,
        req: &ExtractRequest,
        settings: &AgentSettings,
        on_progress: &(dyn Fn(AgentProgressEvent) + Send + Sync),
    ) -> Result<ExtractOutcome, AgentError> {
        let meta = self.meta();
        on_progress(AgentProgressEvent::new(
            AgentProgressKind::Thinking,
            "invoke",
            format!("Running {}…", meta.display_name),
        ));
        match self.extract_staged(req, settings) {
            Ok(outcome) => {
                on_progress(AgentProgressEvent::new(
                    AgentProgressKind::Completed,
                    "done",
                    format!("{} finished.", meta.display_name),
                ));
                Ok(outcome)
            }
            Err(err) => {
                on_progress(AgentProgressEvent::new(
                    AgentProgressKind::Error,
                    "error",
                    err.to_string(),
                ));
                Err(err)
            }
        }
    }
}

/// Redacts any occurrence of an API key (length >= 4) from error messages.
pub fn redact_secret(text: &str, secret: Option<&str>) -> String {
    let Some(raw) = secret else {
        return text.to_string();
    };
    let trimmed = raw.trim();
    if trimmed.len() < 4 {
        return text.to_string();
    }
    text.replace(trimmed, "***")
}

/// Builds the shared extraction instruction prompt, pseudonymized via `req.pseudonymizer`.
pub fn build_extraction_prompt(req: &ExtractRequest, provider_id: &str) -> String {
    let schema = serde_json::to_string_pretty(&intake_json_schema()).unwrap_or_default();
    let note = req
        .prompt_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|n| format!("\nUser note: {}\n", req.pseudonymizer.mask(n)))
        .unwrap_or_default();

    let raw = format!(
        "You are extracting tax form fields into a strict JSON draft for Tax Return 4 All (tax year {year}).\n\
         Rules:\n\
         1. Return ONLY a single valid JSON object matching the schema below (no prose outside JSON).\n\
         2. Set \"schema_version\": 1, \"tax_year\": {year}, \"source_provider\": \"{provider_id}\".\n\
         3. NEVER include SSNs, ITINs, EINs, or taxpayer street addresses anywhere in the JSON.\n\
         4. Use exact decimal strings for dollar amounts (e.g. \"1234.56\") and \"true\"/\"false\" for booleans.\n\
         5. Do NOT compute tax totals or Form 1040 derived lines — extract only source document boxes and known input facts.\n\
         6. If a box or field is unclear or missing, omit it and explain in \"confidence_notes\". Omit optional or unused boxes that are blank, unchecked, or 0.00 (for example, 1099-DIV boxes 2b-2f, 3, 6, 7, 9, 10, 12, 13 when 0.00 or box 11 when unchecked, 1099-INT box 6 when 0.00, 1099-B boxes 1f, 1g, 4, 16 when 0.00, and Form 1098 boxes 4, 5, 6, 10 when 0.00 or blank). For Form 1098, extract \"payer\", \"1\" (mortgage interest), \"2\" (outstanding principal), \"3\" (origination date as YYYY-MM-DD), \"11\" (acquisition date as YYYY-MM-DD if transferred/acquired mid-year), and any nonzero \"4\", \"5\", \"6\", \"9\", or \"10\". For Form 5498-SA, extract \"payer\", \"2\" (total contributions), \"3\" (prior-year contributions made next year), \"4\" (rollovers), \"5\" (year-end FMV), and \"6.hsa\": \"true\" when HSA is checked (or \"6.archer_msa\"/\"6.ma_msa\": \"true\"), omitting 0.00 boxes 1, 3, and 4. For Form 1099-SA, extract \"5.hsa\": \"true\" when HSA is checked (or \"5.archer_msa\"/\"5.ma_msa\": \"true\"), omitting 0.00 boxes 2 and 4. For Form 1099-R checkboxes, use canonical box keys \"2b.taxable_not_determined\", \"2b.total_distribution\", and \"7.ira_sep_simple\" (omitting unchecked ones).\n\
         7. For consolidated brokerage 1099 statements (e.g. Robinhood, Fidelity, Schwab, Vanguard, E*TRADE, Morgan Stanley at Work), extract EVERY form section with nonzero activity into separate entries in \"documents\" in a single response:\n\
            - \"kind\": \"1099-int\" — extract \"payer\" and any nonzero interest boxes (\"1\", \"3\", \"4\", \"6\", \"8\", \"11\", \"12\", \"13\", \"15\", \"17\"), omitting $0.00 optional boxes.\n\
            - \"kind\": \"1099-div\" — extract \"payer\" and any nonzero dividend boxes (\"1a\", \"1b\", \"2a\", \"4\", \"5\", \"7\", \"12\", \"14\", \"16\"), omitting $0.00 optional boxes.\n\
            - \"kind\": \"1099-b\" — by default, when transaction detail rows are present (unless the User note requests category summary totals), put ALL sale rows from the same broker/account into ONE \"1099-b\" entry with statement-level \"payer\" and numbered line keys \"lines.0.*\", \"lines.1.*\", ... using \"lines.0.entry_mode\": \"individual\" (or flat \"entry_mode\": \"individual\" with \"1a\", \"1b\", \"1c\" for a single sale or per-row entries sharing identical \"payer\", which the app groups automatically): \"lines.0.1a\" (description of property, e.g. \"100 sh AAPL\"), \"lines.0.1b\" (date acquired as \"YYYY-MM-DD\" or \"Various\"), \"lines.0.1c\" (date sold or disposed as \"YYYY-MM-DD\"), \"lines.0.1d\" (proceeds), \"lines.0.1e\" (IRS-reported basis for covered lots only), \"lines.0.correct_basis\" (informational/substantiated basis for noncovered lots), \"lines.0.1f\" (accrued market discount, omit if 0.00), \"lines.0.1g\" (wash sale disallowed, omit if 0.00), \"lines.0.2\" (\"short\" or \"long\"), \"lines.0.4\" (federal tax withheld, omit if 0.00), \"lines.0.5\" (\"true\" if noncovered), \"lines.0.12\" (\"true\" if basis reported to IRS), and \"lines.0.16\" (state tax withheld, omit if 0.00). Only use separate \"1099-b\" entries for different brokers/accounts or different owners. When the User note asks for category summaries OR the PDF only contains summary pages, emit one \"1099-b\" entry per broker (or summary line using \"lines.<n>.*\") with \"entry_mode\": \"summary\" per Form 8949 / 1099-B summary category with nonzero activity (e.g. Short-Term Covered with \"2\": \"short\", \"12\": \"true\"; Short-Term Noncovered with \"2\": \"short\", \"12\": \"false\", \"5\": \"true\"; Long-Term Covered with \"2\": \"long\", \"12\": \"true\"; Long-Term Noncovered with \"2\": \"long\", \"12\": \"false\", \"5\": \"true\") and note in top-level \"notes\" that IRS Form 8949 Exception 2 requires attaching the broker's original 1099-B transaction detail statement for non-direct sales. Put IRS-reported cost basis in \"1e\" ONLY for covered securities (\"12\": \"true\"). For noncovered securities (\"5\": \"true\", \"12\": \"false\", Form 8949 Box B/E — including stock-plan / RSU / ESPP statements where the consolidated summary lists $0.00 for covered basis and the detail pages print informational cost basis), OMIT \"1e\" (never put $0.00 or broker-informational noncovered basis in \"1e\"); instead, if the statement prints an informational cost basis for those noncovered lots, put it in \"correct_basis\" and note in \"confidence_notes\" that it is unreported informational basis (and for equity compensation shares, to verify against W-2 income). Never invent \"0.00\" for a missing cost basis; omit both \"1e\" and \"correct_basis\" if no basis is shown.\n\
            - \"kind\": \"1099-misc\" — extract \"payer\" and any nonzero miscellaneous boxes (\"1\", \"2\", \"3\", \"4\", \"8\" substitute payments in lieu of dividends or interest, \"16\", \"17\"), omitting $0.00 optional boxes.\n\
            Omit any form section on a consolidated statement whose amounts are all $0.00 or blank, and briefly list skipped $0.00 sections in top-level \"notes\". Only restrict extraction to a single form when the User note explicitly asks for ONLY that specific form (e.g. \"Extract ONLY Form 1099-B\"); in that case, extract only that form and list which other forms with nonzero activity appear on the statement in \"notes\".{note}\n\n\
         JSON Schema:\n{schema}",
        year = req.tax_year,
    );
    req.pseudonymizer.mask(&raw)
}

/// Parses a pasted LLM reply (optionally wrapped in markdown code fences) into [`StagedIntake`].
pub fn parse_pasted_staged_intake(raw_text: &str) -> Result<StagedIntake, AgentError> {
    let trimmed = raw_text.trim();
    if trimmed.is_empty() {
        return Err(AgentError::Validation("pasted intake text is empty".into()));
    }

    let stripped = strip_markdown_fences(trimmed);
    if let Ok(parsed) = serde_json::from_str::<StagedIntake>(stripped) {
        return Ok(parsed);
    }

    if let (Some(start), Some(end)) = (stripped.find('{'), stripped.rfind('}'))
        && start < end
    {
        let slice = &stripped[start..=end];
        if let Ok(parsed) = serde_json::from_str::<StagedIntake>(slice) {
            return Ok(parsed);
        }
    }

    serde_json::from_str::<StagedIntake>(stripped)
        .map_err(|e| AgentError::Serialization(format!("failed to parse StagedIntake JSON: {e}")))
}

fn strip_markdown_fences(input: &str) -> &str {
    let trimmed = input.trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        let body = match after_open.find('\n') {
            Some(nl) => &after_open[nl + 1..],
            None => after_open,
        };
        if let Some(before_close) = body.rfind("```") {
            return body[..before_close].trim();
        }
        return body.trim();
    }
    trimmed
}

/// Free web prompt provider (`free:chatgpt`, `free:claude`, `free:gemini`) performing zero network I/O.
pub struct FreeWebPromptProvider {
    id: &'static str,
    display_name: &'static str,
    target_url: &'static str,
}

impl FreeWebPromptProvider {
    pub const fn new(
        id: &'static str,
        display_name: &'static str,
        target_url: &'static str,
    ) -> Self {
        Self {
            id,
            display_name,
            target_url,
        }
    }
}

impl AgentProvider for FreeWebPromptProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: self.id.to_string(),
            display_name: self.display_name.to_string(),
            kind: ProviderKind::FreeWebPrompt,
            default_model: String::new(),
            recommended_models: Vec::new(),
            requires_api_key: false,
            supports_base_url: false,
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            image_input: ImageInputMode::None,
            stream_prompts: StreamPromptsMode::Once,
            supports_json_schema: true,
            supports_tools: false,
        }
    }

    fn extract_staged(
        &self,
        req: &ExtractRequest,
        _settings: &AgentSettings,
    ) -> Result<ExtractOutcome, AgentError> {
        let prompt = build_extraction_prompt(req, self.id);
        let schema_json = serde_json::to_string_pretty(&intake_json_schema())
            .map_err(|e| AgentError::Serialization(e.to_string()))?;
        Ok(ExtractOutcome::PromptForUser {
            prompt,
            schema_json,
            target_url: self.target_url.to_string(),
        })
    }
}

/// Registry of all built-in and declarative external AI providers.
#[derive(Default)]
pub struct ProviderRegistry {
    providers: Vec<Box<dyn AgentProvider>>,
    pub diagnostics: Vec<String>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers all built-in HTTP API, Free Web Prompt, desktop CLI, and valid external adapters.
    pub fn default_registry(extensions_dir: Option<&Path>) -> Self {
        let mut reg = Self::new();

        // Free web prompt modes (default, zero setup, zero network I/O)
        reg.register(FreeWebPromptProvider::new(
            "free:chatgpt",
            "ChatGPT Web (Free Copy/Paste)",
            "https://chatgpt.com/",
        ));
        reg.register(FreeWebPromptProvider::new(
            "free:claude",
            "Claude Web (Free Copy/Paste)",
            "https://claude.ai/",
        ));
        reg.register(FreeWebPromptProvider::new(
            "free:gemini",
            "Gemini Web (Free Copy/Paste)",
            "https://gemini.google.com/",
        ));

        // Direct BYOK HTTP APIs
        reg.register(http::HttpProvider::openai());
        reg.register(http::HttpProvider::anthropic());
        reg.register(http::HttpProvider::gemini());
        reg.register(http::HttpProvider::openai_compatible());

        // Subscription CLIs (desktop platforms only)
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            reg.register(cli::CliAdapter::claude());
            reg.register(cli::CliAdapter::codex());
            reg.register(cli::CliAdapter::agy());
        }

        // Declarative external JSON adapters
        if let Some(dir) = extensions_dir {
            let adapters_dir = dir.join("adapters");
            let loaded = external::load_external_providers(&adapters_dir, &reg);
            for adapter in loaded.providers {
                reg.register_boxed(adapter);
            }
            reg.diagnostics.extend(loaded.diagnostics);
        }

        reg
    }

    pub fn register<P>(&mut self, provider: P)
    where
        P: AgentProvider + 'static,
    {
        self.register_boxed(Box::new(provider));
    }

    pub fn register_boxed(&mut self, provider: Box<dyn AgentProvider>) {
        let id = provider.meta().id;
        if let Some(idx) = self.providers.iter().position(|p| p.meta().id == id) {
            self.providers[idx] = provider;
        } else {
            self.providers.push(provider);
        }
    }

    pub fn list(&self) -> Vec<ProviderMeta> {
        self.providers.iter().map(|p| p.meta()).collect()
    }

    /// Lists providers while enriching subscription CLI entries with live local model discovery.
    pub fn list_with_live_models(&self, settings: Option<&AgentSettings>) -> Vec<ProviderMeta> {
        #[allow(unused_mut)]
        let mut list = self.list();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            for meta in &mut list {
                if meta.kind == ProviderKind::CliSubscription
                    && let Some(live) = cli::discover_live_models(&meta.id, settings, false)
                    && !live.is_empty()
                {
                    meta.recommended_models = live;
                }
            }
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        let _ = settings;
        list
    }

    pub fn get(&self, id: &str) -> Option<&dyn AgentProvider> {
        self.providers
            .iter()
            .find(|p| p.meta().id == id)
            .map(|p| p.as_ref())
    }

    pub fn contains_id(&self, id: &str) -> bool {
        self.providers.iter().any(|p| p.meta().id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_web_prompt_returns_prompt_without_network_io() {
        let reg = ProviderRegistry::default_registry(None);
        let provider = reg.get("free:chatgpt").unwrap();
        let req = ExtractRequest {
            tax_year: 2025,
            prompt_note: Some("Extract W-2 for Alice Taxpayer 900-12-3456".into()), // pii-ok: synthetic test SSN
            attachments: vec![],
            pseudonymizer: Pseudonymizer::new(&["Alice Taxpayer".into()]),
        };
        let outcome = provider
            .extract_staged(&req, &AgentSettings::default())
            .unwrap();
        match outcome {
            ExtractOutcome::PromptForUser {
                prompt,
                schema_json,
                target_url,
            } => {
                assert!(target_url.contains("chatgpt.com"));
                assert!(prompt.contains("Person A"));
                assert!(!prompt.contains("Alice Taxpayer"));
                assert!(!prompt.contains("900-12-3456")); // pii-ok: synthetic SSN assertion
                assert!(schema_json.contains("\"schema_version\""));
            }
            ExtractOutcome::Staged { .. } => panic!("expected PromptForUser"),
        }
    }

    #[test]
    fn parse_pasted_staged_intake_strips_markdown_code_fences() {
        let pasted = r#"Here is the extracted return draft:
```json
{
  "schema_version": 1,
  "tax_year": 2025,
  "source_provider": "free:claude",
  "documents": [
    {
      "kind": "1099-int",
      "owner": "taxpayer",
      "boxes": { "1": "125.50" }
    }
  ],
  "facts": {}
}
```
Please review carefully."#;

        let staged = parse_pasted_staged_intake(pasted).unwrap();
        assert_eq!(staged.tax_year, 2025);
        assert_eq!(staged.source_provider, "free:claude");
        assert_eq!(staged.documents.len(), 1);
        assert_eq!(staged.documents[0].boxes.get("1").unwrap(), "125.50");
    }

    #[test]
    fn redact_secret_masks_api_key_in_messages() {
        let key = "sk-live-secret-987654";
        let msg = format!("Authorization failed for Bearer {key} at upstream");
        let safe = redact_secret(&msg, Some(key));
        assert!(!safe.contains(key));
        assert!(safe.contains("***"));
    }

    #[test]
    fn builtin_non_free_providers_expose_unique_recommended_models() {
        let reg = ProviderRegistry::default_registry(None);
        for meta in reg.list() {
            if meta.kind == ProviderKind::FreeWebPrompt {
                assert!(meta.recommended_models.is_empty());
                continue;
            }
            assert!(
                !meta.recommended_models.is_empty(),
                "provider {} should expose recommended_models for the model dropdown",
                meta.id
            );
            let mut seen = std::collections::BTreeSet::new();
            for opt in &meta.recommended_models {
                assert!(!opt.id.trim().is_empty(), "empty model id in {}", meta.id);
                assert!(
                    !opt.label.trim().is_empty(),
                    "empty model label in {}",
                    meta.id
                );
                assert!(
                    seen.insert(opt.id.clone()),
                    "duplicate model id {} in {}",
                    opt.id,
                    meta.id
                );
            }
            if !meta.default_model.is_empty() {
                assert!(
                    seen.contains(&meta.default_model),
                    "provider {} default_model {:?} missing from recommended_models",
                    meta.id,
                    meta.default_model
                );
            }
        }
    }

    #[test]
    fn extraction_prompt_guides_multi_form_consolidated_1099_and_single_form_override() {
        let base_req = ExtractRequest {
            tax_year: 2025,
            prompt_note: None,
            attachments: vec![],
            pseudonymizer: Pseudonymizer::disabled(),
        };
        let prompt = build_extraction_prompt(&base_req, "free:chatgpt");
        assert!(prompt.contains("EVERY form section with nonzero activity"));
        assert!(prompt.contains("\"kind\": \"1099-int\""));
        assert!(prompt.contains("\"kind\": \"1099-div\""));
        assert!(prompt.contains("\"kind\": \"1099-b\""));
        assert!(prompt.contains("\"kind\": \"1099-misc\""));
        assert!(prompt.contains("substitute payments in lieu of dividends or interest"));
        assert!(prompt.contains(
            "Omit any form section on a consolidated statement whose amounts are all $0.00"
        ));
        assert!(prompt.contains("Extract ONLY Form 1099-B"));

        let scoped_req = ExtractRequest {
            tax_year: 2025,
            prompt_note: Some("Extract ONLY Form 1099-B".into()),
            attachments: vec![],
            pseudonymizer: Pseudonymizer::disabled(),
        };
        let scoped_prompt = build_extraction_prompt(&scoped_req, "free:chatgpt");
        assert!(scoped_prompt.contains("User note: Extract ONLY Form 1099-B"));
        assert!(scoped_prompt.contains("\"entry_mode\": \"individual\""));
        assert!(scoped_prompt.contains("\"1a\""));
        assert!(scoped_prompt.contains("\"1b\""));
        assert!(scoped_prompt.contains("\"1c\""));
        assert!(scoped_prompt.contains("\"entry_mode\": \"summary\""));
        assert!(scoped_prompt.contains("Exception 2"));
    }
}

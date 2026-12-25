//! Bring-Your-Own-AI (BYOA) document intake, privacy pseudonymization, encrypted provider
//! settings, provider adapters, canonical assistant tools, and stdio MCP server.
//!
//! Design invariants:
//! - No tax math is ever computed in agent code; every extracted document or fact is strictly
//!   validated against [`t4a_session::Session`] and parsed with exact integer-cent [`t4a_money::Money`].
//! - API keys are stored encrypted via [`t4a_session::crypto`] and never returned in public settings
//!   or error strings.
//! - Nothing writes to stdout during normal library or MCP operation so stdio JSON-RPC stays clean.

pub mod blank_fetch;
pub mod mcp;
pub mod privacy;
pub mod providers;
pub mod settings;
pub mod staged;
pub mod tools;

use thiserror::Error;

pub use blank_fetch::{
    BlankCacheEntry, OFFICIAL_BLANKS, OfficialBlankSpec, catalog_for_jurisdiction,
    download_official_blank, find_blank_spec, list_blank_cache_status,
    list_blank_cache_status_with_bundled,
};

pub use mcp::{DISABLED_MESSAGE, McpServer, SERVER_NAME};
pub use privacy::Pseudonymizer;
pub use providers::{
    AgentProgressEvent, AgentProgressKind, AgentProvider, ExtractAttachment, ExtractOutcome,
    ExtractRequest, ImageInputMode, ModelOption, ProviderCapabilities, ProviderKind, ProviderMeta,
    ProviderRegistry, StreamPromptsMode, parse_pasted_staged_intake, redact_secret,
};
pub use settings::{
    AgentSettings, PublicAgentSettings, SettingsUpdate, default_data_dir, default_extensions_dir,
    default_settings_path, default_staging_dir, load_settings, save_settings,
};
pub use staged::{
    ApplyIntakeResult, IssueSeverity, RejectedDocument, RejectedFact, StagedDocument, StagedIntake,
    ValidationIssue, ValidationReport, apply_staged_intake, intake_json_schema,
    validate_staged_intake,
};
pub use tools::{ToolContext, ToolDef, ToolError, call_tool, tool_definitions};

/// Top-level error type for `t4a-agent`.
#[derive(Debug, Error)]
pub enum AgentError {
    #[error("I/O error: {0}")]
    Io(String),
    #[error("serialization error: {0}")]
    Serialization(String),
    #[error("crypto error: {0}")]
    Crypto(#[from] t4a_session::CryptoError),
    #[error("session error: {0}")]
    Session(#[from] t4a_session::SessionError),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("provider error: {0}")]
    Provider(String),
    #[error("tool error: {0}")]
    Tool(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
}

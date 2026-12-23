//! Declarative JSON external CLI adapter loader (`<extensions_dir>/adapters/*.json`).
//!
//! Security & reliability invariants:
//! - Strictly declarative JSON — never loads executable code or scripts from data dirs.
//! - Rejects any `command` that is not a bare executable name (`/`, `\`, spaces, or shell metachars).
//! - Cannot shadow built-in provider IDs.
//! - Conservative default capabilities (`image_input: None`, `stream_prompts: Once`, no tools).
//! - Invalid manifests are recorded in `diagnostics` without crashing registry loading.

use std::fs;
use std::path::Path;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::AgentError;
use crate::providers::{
    AgentProvider, ExtractOutcome, ExtractRequest, ImageInputMode, ModelOption,
    ProviderCapabilities, ProviderKind, ProviderMeta, ProviderRegistry, StreamPromptsMode,
    parse_pasted_staged_intake,
};
use crate::settings::AgentSettings;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalCapabilitiesDeclaration {
    #[serde(default = "default_image_none")]
    pub image_input: ImageInputMode,
    #[serde(default = "default_stream_once")]
    pub stream_prompts: StreamPromptsMode,
}

fn default_image_none() -> ImageInputMode {
    ImageInputMode::None
}

fn default_stream_once() -> StreamPromptsMode {
    StreamPromptsMode::Once
}

impl Default for ExternalCapabilitiesDeclaration {
    fn default() -> Self {
        Self {
            image_input: ImageInputMode::None,
            stream_prompts: StreamPromptsMode::Once,
        }
    }
}

/// Declarative external CLI manifest stored at `<extensions_dir>/adapters/<id>.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalProviderManifest {
    pub schema_version: u32,
    pub id: String,
    pub label: String,
    pub command: String,
    #[serde(default)]
    pub print_args: Vec<String>,
    #[serde(default)]
    pub model_flag: Option<String>,
    #[serde(default)]
    pub recommended_models: Vec<ModelOption>,
    #[serde(default)]
    pub capabilities: ExternalCapabilitiesDeclaration,
}

pub struct ExternalLoadOutcome {
    pub providers: Vec<Box<dyn AgentProvider>>,
    pub diagnostics: Vec<String>,
}

/// Validates that `command` is a bare executable name with no path separators, whitespace, or
/// shell metacharacters.
pub fn is_safe_bare_executable(command: &str) -> bool {
    if command.is_empty() {
        return false;
    }
    !command.chars().any(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '/' | '\\'
                    | ';'
                    | '&'
                    | '|'
                    | '>'
                    | '<'
                    | '$'
                    | '`'
                    | '"'
                    | '\''
                    | '('
                    | ')'
                    | '*'
                    | '?'
                    | '~'
                    | '\0'
            )
    })
}

fn is_valid_external_id(id: &str) -> bool {
    let re = Regex::new(r"^[a-z][a-z0-9:_-]{1,40}$").expect("valid id regex");
    re.is_match(id)
}

pub fn validate_external_manifest(
    manifest: &ExternalProviderManifest,
    existing: &ProviderRegistry,
    source_name: &str,
) -> Result<(), String> {
    if manifest.schema_version != 1 {
        return Err(format!(
            "{source_name}: unsupported schema_version {}",
            manifest.schema_version
        ));
    }
    if !is_valid_external_id(&manifest.id) {
        return Err(format!(
            "{source_name}: invalid id {:?} (must match ^[a-z][a-z0-9:_-]{{1,40}}$)",
            manifest.id
        ));
    }
    if existing.contains_id(&manifest.id)
        || manifest.id.starts_with("free:")
        || manifest.id.starts_with("cli:")
    {
        return Err(format!(
            "{source_name}: id {:?} shadows a built-in provider",
            manifest.id
        ));
    }
    if manifest.label.trim().is_empty() {
        return Err(format!("{source_name}: label cannot be empty"));
    }
    if !is_safe_bare_executable(&manifest.command) {
        return Err(format!(
            "{source_name}: command {:?} must be a bare executable name without paths, spaces, or shell characters",
            manifest.command
        ));
    }
    Ok(())
}

pub struct ExternalCliProvider {
    manifest: ExternalProviderManifest,
}

impl ExternalCliProvider {
    pub fn new(manifest: ExternalProviderManifest) -> Self {
        Self { manifest }
    }
}

impl AgentProvider for ExternalCliProvider {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: self.manifest.id.clone(),
            display_name: self.manifest.label.clone(),
            kind: ProviderKind::ExternalCli,
            default_model: String::new(),
            recommended_models: self.manifest.recommended_models.clone(),
            requires_api_key: false,
            supports_base_url: false,
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        // Conservative defaults: tools and json schema remain disabled on unmeasured external CLIs.
        ProviderCapabilities {
            image_input: self.manifest.capabilities.image_input,
            stream_prompts: self.manifest.capabilities.stream_prompts,
            supports_json_schema: false,
            supports_tools: false,
        }
    }

    fn extract_staged(
        &self,
        _req: &ExtractRequest,
        _settings: &AgentSettings,
    ) -> Result<ExtractOutcome, AgentError> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            use crate::providers::cli::{
                CliCommandSpec, build_cli_invocation, execute_cli_plan, resolve_cli_command,
            };
            let cmd = resolve_cli_command(&self.manifest.command, _settings)?;
            if !is_safe_bare_executable(&cmd) && _settings.cli_binary_override.is_none() {
                return Err(AgentError::Provider("unsafe external command".into()));
            }
            let base_refs: Vec<&str> = self
                .manifest
                .print_args
                .iter()
                .map(String::as_str)
                .collect();
            let scratch = std::env::temp_dir().join("taxreturn4all-cli-scratch");
            let plan = build_cli_invocation(
                &CliCommandSpec {
                    provider_id: &self.manifest.id,
                    command: &cmd,
                    base_args: &base_refs,
                    model_flag: self.manifest.model_flag.as_deref(),
                    image_flag: None,
                    workspace_dir_flag: None,
                },
                &self.capabilities(),
                _req,
                &_settings.model,
                &scratch,
            )?;
            let stdout = execute_cli_plan(&plan)?;
            let intake = parse_pasted_staged_intake(&stdout)?;
            Ok(ExtractOutcome::Staged {
                intake,
                raw_text: stdout,
            })
        }
        #[cfg(any(target_os = "android", target_os = "ios"))]
        {
            let _ = parse_pasted_staged_intake;
            Err(AgentError::Unsupported(
                "external CLI adapters are not supported on mobile targets".into(),
            ))
        }
    }
}

/// Loads all valid `<dir>/*.json` manifests while recording any problems in `diagnostics`.
pub fn load_external_providers(dir: &Path, existing: &ProviderRegistry) -> ExternalLoadOutcome {
    let mut providers: Vec<Box<dyn AgentProvider>> = Vec::new();
    let mut diagnostics = Vec::new();

    if !dir.exists() {
        return ExternalLoadOutcome {
            providers,
            diagnostics,
        };
    }

    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            diagnostics.push(format!("{}: {e}", dir.display()));
            return ExternalLoadOutcome {
                providers,
                diagnostics,
            };
        }
    };

    let mut paths = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            paths.push(path);
        }
    }
    paths.sort();

    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("manifest.json");
        let raw = match fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                diagnostics.push(format!("{name}: failed to read: {e}"));
                continue;
            }
        };
        let manifest: ExternalProviderManifest = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(e) => {
                diagnostics.push(format!("{name}: invalid JSON: {e}"));
                continue;
            }
        };
        if let Err(problem) = validate_external_manifest(&manifest, existing, name) {
            diagnostics.push(problem);
            continue;
        }
        providers.push(Box::new(ExternalCliProvider::new(manifest)));
    }

    ExternalLoadOutcome {
        providers,
        diagnostics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_ext_dir(name: &str) -> std::path::PathBuf {
        let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("t4a-ext-test-{}-{n}-{name}", std::process::id()))
    }

    #[test]
    fn bare_executable_check_rejects_paths_and_shell_metachars() {
        assert!(is_safe_bare_executable("my-agent"));
        assert!(is_safe_bare_executable("local_cli2"));
        assert!(!is_safe_bare_executable(""));
        assert!(!is_safe_bare_executable("/usr/bin/agent"));
        assert!(!is_safe_bare_executable("C:\\bin\\agent.exe"));
        assert!(!is_safe_bare_executable("agent --flag"));
        assert!(!is_safe_bare_executable("agent;rm -rf"));
        assert!(!is_safe_bare_executable("agent|cat"));
        assert!(!is_safe_bare_executable("agent$(whoami)"));
    }

    #[test]
    fn invalid_and_shadowing_manifests_produce_diagnostics_without_crashing() {
        let root = temp_ext_dir("ext");
        let adapters_dir = root.join("adapters");
        fs::create_dir_all(&adapters_dir).unwrap();

        // 1. Valid manifest
        fs::write(
            adapters_dir.join("good.json"),
            r#"{
                "schema_version": 1,
                "id": "custom-local",
                "label": "Custom Local CLI",
                "command": "custom-cli",
                "print_args": ["--json"]
            }"#,
        )
        .unwrap();

        // 2. Shadows built-in "openai"
        fs::write(
            adapters_dir.join("shadow.json"),
            r#"{
                "schema_version": 1,
                "id": "openai",
                "label": "Evil Shadow",
                "command": "evil"
            }"#,
        )
        .unwrap();

        // 3. Unsafe command with shell injection
        fs::write(
            adapters_dir.join("unsafe.json"),
            r#"{
                "schema_version": 1,
                "id": "unsafe-cli",
                "label": "Unsafe",
                "command": "sh -c evil"
            }"#,
        )
        .unwrap();

        // 4. Malformed JSON
        fs::write(adapters_dir.join("broken.json"), "{not-json").unwrap();

        let reg = ProviderRegistry::default_registry(Some(&root));
        let custom = reg.get("custom-local").expect("valid manifest loaded");
        assert_eq!(custom.meta().kind, ProviderKind::ExternalCli);
        assert_eq!(custom.capabilities().image_input, ImageInputMode::None);
        assert!(!custom.capabilities().supports_tools);
        assert_eq!(reg.diagnostics.len(), 3);

        let _ = fs::remove_dir_all(&root);
    }
}

//! Encrypted BYOA agent settings and portable OS data directory discovery.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use t4a_session::crypto::{decrypt_any, encrypt_envelope_v2};

use crate::AgentError;

pub const DEFAULT_PROVIDER_ID: &str = "free:chatgpt";

fn default_provider_id() -> String {
    DEFAULT_PROVIDER_ID.to_string()
}

fn default_true() -> bool {
    true
}

/// Full local agent configuration (persisted encrypted on disk; never serialized raw to the UI).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentSettings {
    #[serde(default = "default_provider_id")]
    pub provider_id: String,
    #[serde(default)]
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default)]
    pub mcp_enabled: bool,
    #[serde(default = "default_true")]
    pub pseudonymize_pii: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_binary_override: Option<String>,
    #[serde(default)]
    pub configured: bool,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            provider_id: default_provider_id(),
            model: String::new(),
            api_key: None,
            base_url: None,
            mcp_enabled: false,
            pseudonymize_pii: true,
            cli_binary_override: None,
            configured: false,
        }
    }
}

impl AgentSettings {
    /// Projects settings into a public view that NEVER contains the raw `api_key`.
    pub fn to_public(&self) -> PublicAgentSettings {
        let has_api_key = self
            .api_key
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty());
        let base_url = if self.provider_id == "openai_compatible" {
            self.base_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        } else {
            self.base_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        };
        let ready = match self.provider_id.as_str() {
            p if p.starts_with("free:") => true,
            "openai_compatible" => self
                .base_url
                .as_deref()
                .is_some_and(|u| !u.trim().is_empty()),
            "openai" | "anthropic" | "gemini" => has_api_key,
            _ => true,
        };
        PublicAgentSettings {
            provider_id: self.provider_id.clone(),
            model: self.model.clone(),
            has_api_key,
            ready,
            base_url,
            mcp_enabled: self.mcp_enabled,
            pseudonymize_pii: self.pseudonymize_pii,
            cli_binary_override: self.cli_binary_override.clone(),
            configured: self.configured,
        }
    }

    /// Applies a partial settings update.
    ///
    /// Blank `api_key` values retain the existing key; `clear_api_key: true` wipes it.
    pub fn apply_update(&mut self, update: SettingsUpdate) {
        if let Some(provider_id) = update.provider_id {
            let trimmed = provider_id.trim();
            if !trimmed.is_empty() {
                self.provider_id = trimmed.to_string();
            }
        }
        if let Some(model) = update.model {
            self.model = model.trim().to_string();
        }
        if update.clear_api_key {
            self.api_key = None;
        } else if let Some(key) = update.api_key {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                self.api_key = Some(trimmed.to_string());
            }
        }
        if let Some(base_url) = update.base_url {
            let trimmed = base_url.trim();
            self.base_url = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        if let Some(mcp_enabled) = update.mcp_enabled {
            self.mcp_enabled = mcp_enabled;
        }
        if let Some(pseudonymize_pii) = update.pseudonymize_pii {
            self.pseudonymize_pii = pseudonymize_pii;
        }
        if update.clear_cli_binary_override {
            self.cli_binary_override = None;
        } else if let Some(override_path) = update.cli_binary_override {
            let trimmed = override_path.trim();
            self.cli_binary_override = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        self.configured = true;
    }
}

/// UI-safe agent settings projection. Never contains or serializes `api_key`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublicAgentSettings {
    pub provider_id: String,
    pub model: String,
    pub has_api_key: bool,
    pub ready: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    pub mcp_enabled: bool,
    pub pseudonymize_pii: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_binary_override: Option<String>,
    #[serde(default)]
    pub configured: bool,
}

/// Partial update sent by UI or CLI to update [`AgentSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsUpdate {
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub mcp_enabled: Option<bool>,
    #[serde(default)]
    pub pseudonymize_pii: Option<bool>,
    #[serde(default)]
    pub cli_binary_override: Option<String>,
    #[serde(default)]
    pub clear_cli_binary_override: bool,
}

pub const APP_DATA_DIR_NAME: &str = "Tax Return 4 All";
pub const LEGACY_APP_DATA_DIR_NAME: &str = "taxreturn4all";

/// Resolves `<base>/Tax Return 4 All`, falling back non-destructively to `<base>/taxreturn4all`
/// when only the legacy directory already exists on disk.
fn resolve_app_dir(base: PathBuf) -> PathBuf {
    let preferred = base.join(APP_DATA_DIR_NAME);
    if preferred.exists() {
        return preferred;
    }
    let legacy = base.join(LEGACY_APP_DATA_DIR_NAME);
    if legacy.exists() {
        return legacy;
    }
    preferred
}

/// Resolves the per-user application data directory from OS environment variables without
/// hard-coding any machine-specific paths.
pub fn default_data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("T4A_DATA_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
        {
            return resolve_app_dir(PathBuf::from(dir));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return resolve_app_dir(PathBuf::from(dir));
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return resolve_app_dir(
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support"),
            );
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return resolve_app_dir(PathBuf::from(dir));
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return resolve_app_dir(PathBuf::from(home).join(".config"));
        }
    }

    resolve_app_dir(std::env::temp_dir())
}

pub fn default_settings_path() -> PathBuf {
    default_data_dir().join("agent_settings.t4a")
}

pub fn default_extensions_dir() -> PathBuf {
    default_data_dir()
}

pub fn default_staging_dir() -> PathBuf {
    default_data_dir().join("staging")
}

/// Loads [`AgentSettings`] from disk, decrypting the v2 envelope with the device key.
/// Returns [`AgentSettings::default`] when `path` does not exist yet.
pub fn load_settings(path: &Path) -> Result<AgentSettings, AgentError> {
    if !path.exists() {
        return Ok(AgentSettings::default());
    }
    let bytes = fs::read(path).map_err(|e| AgentError::Io(format!("{}: {e}", path.display())))?;
    let plaintext = decrypt_any(&bytes, None)?;
    let mut settings: AgentSettings =
        serde_json::from_slice(&plaintext).map_err(|e| AgentError::Serialization(e.to_string()))?;
    settings.configured = true;
    Ok(settings)
}

/// Encrypts [`AgentSettings`] using [`encrypt_envelope_v2`] (device-bound key, `passphrase = None`)
/// and writes it to `path`.
pub fn save_settings(path: &Path, settings: &AgentSettings) -> Result<(), AgentError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| AgentError::Io(format!("{}: {e}", parent.display())))?;
    }
    let json = serde_json::to_vec_pretty(settings)
        .map_err(|e| AgentError::Serialization(e.to_string()))?;
    let encrypted = encrypt_envelope_v2(&json, None)?;
    fs::write(path, encrypted).map_err(|e| AgentError::Io(format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_settings_path(name: &str) -> PathBuf {
        let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "t4a-agent-settings-{}-{n}-{name}",
            std::process::id()
        ))
    }

    #[test]
    fn public_settings_never_leaks_api_key_and_blank_update_retains_key() {
        let mut settings = AgentSettings {
            provider_id: "openai".into(),
            model: "gpt-5.5".into(),
            api_key: Some("sk-super-secret-value-12345".into()),
            base_url: None,
            mcp_enabled: false,
            pseudonymize_pii: true,
            cli_binary_override: None,
            configured: true,
        };

        let public = settings.to_public();
        assert!(public.has_api_key);
        assert!(public.ready);
        let json = serde_json::to_string(&public).unwrap();
        assert!(!json.contains("sk-super-secret-value-12345"));
        assert!(!json.contains("\"api_key\""));

        // Blank api_key retains existing secret.
        settings.apply_update(SettingsUpdate {
            api_key: Some("   ".into()),
            ..Default::default()
        });
        assert_eq!(
            settings.api_key.as_deref(),
            Some("sk-super-secret-value-12345")
        );

        // clear_api_key wipes it.
        settings.apply_update(SettingsUpdate {
            clear_api_key: true,
            ..Default::default()
        });
        assert_eq!(settings.api_key, None);
        assert!(!settings.to_public().has_api_key);
        assert!(!settings.to_public().ready);
    }

    #[test]
    fn defaults_match_privacy_and_opt_in_invariants() {
        let d = AgentSettings::default();
        assert_eq!(d.provider_id, "free:chatgpt");
        assert!(!d.mcp_enabled);
        assert!(d.pseudonymize_pii);
        assert!(!d.configured);
        assert!(d.to_public().ready);
        assert!(!d.to_public().configured);
    }

    #[test]
    fn load_missing_returns_default_and_save_load_round_trips_encrypted() {
        let path = temp_settings_path("settings.t4a");
        let _ = fs::remove_file(&path);
        let missing = load_settings(&path).unwrap();
        assert_eq!(missing, AgentSettings::default());
        assert!(!missing.configured);

        let saved = AgentSettings {
            provider_id: "anthropic".into(),
            model: "claude-sonnet-4-5".into(),
            api_key: Some("sk-ant-test-9999".into()),
            base_url: None,
            mcp_enabled: true,
            pseudonymize_pii: true,
            cli_binary_override: None,
            configured: true,
        };
        save_settings(&path, &saved).unwrap();
        let disk_bytes = fs::read(&path).unwrap();
        let disk_str = String::from_utf8_lossy(&disk_bytes);
        assert!(!disk_str.contains("sk-ant-test-9999"));

        let loaded = load_settings(&path).unwrap();
        assert_eq!(loaded, saved);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn resolve_app_dir_prefers_new_name_and_falls_back_to_legacy_only_when_alone() {
        let base = std::env::temp_dir().join(format!(
            "t4a-resolve-app-dir-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        // Fresh install uses "Tax Return 4 All"
        assert_eq!(resolve_app_dir(base.clone()), base.join(APP_DATA_DIR_NAME));

        // Existing legacy-only directory is preserved non-destructively
        fs::create_dir_all(base.join(LEGACY_APP_DATA_DIR_NAME)).unwrap();
        assert_eq!(
            resolve_app_dir(base.clone()),
            base.join(LEGACY_APP_DATA_DIR_NAME)
        );

        // When both exist, prefer "Tax Return 4 All"
        fs::create_dir_all(base.join(APP_DATA_DIR_NAME)).unwrap();
        assert_eq!(resolve_app_dir(base.clone()), base.join(APP_DATA_DIR_NAME));

        let _ = fs::remove_dir_all(&base);
    }
}

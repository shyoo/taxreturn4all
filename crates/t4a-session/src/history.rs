//! Encrypted auto-save settings and versioned return snapshot history.
//!
//! All history settings, index metadata, and snapshot payloads are stored encrypted at rest
//! using `T4A_ENC_02` (device app-envelope encryption by default, or user passphrase when set).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use t4a_model::SaveFile;

use crate::{ReturnHandle, SessionError, crypto};

pub const DEFAULT_AUTOSAVE_ENABLED: bool = true;
pub const DEFAULT_AUTOSAVE_INTERVAL_SECS: u64 = 15;
pub const DEFAULT_HISTORY_MAX_AGE_DAYS: u32 = 14;
pub const DEFAULT_HISTORY_MAX_SNAPSHOTS: usize = 50;

const MIN_INTERVAL_SECS: u64 = 5;
const MAX_INTERVAL_SECS: u64 = 3600;
const MIN_MAX_AGE_DAYS: u32 = 1;
const MAX_MAX_AGE_DAYS: u32 = 365;
const MIN_MAX_SNAPSHOTS: usize = 1;
const MAX_MAX_SNAPSHOTS: usize = 500;
const MS_PER_DAY: u64 = 86_400_000;

const SETTINGS_FILE_NAME: &str = "autosave_settings.t4a";
const INDEX_FILE_NAME: &str = "history_index.t4a";
const SNAPSHOTS_DIR_NAME: &str = "snapshots";

/// What triggered a saved snapshot in history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryTrigger {
    Auto,
    Manual,
}

/// Persistent user configuration for auto-save timing and snapshot retention.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSaveSettings {
    pub enabled: bool,
    pub interval_secs: u64,
    pub max_age_days: u32,
    pub max_snapshots: usize,
}

impl Default for AutoSaveSettings {
    fn default() -> Self {
        Self {
            enabled: DEFAULT_AUTOSAVE_ENABLED,
            interval_secs: DEFAULT_AUTOSAVE_INTERVAL_SECS,
            max_age_days: DEFAULT_HISTORY_MAX_AGE_DAYS,
            max_snapshots: DEFAULT_HISTORY_MAX_SNAPSHOTS,
        }
    }
}

impl AutoSaveSettings {
    /// Clamps user-supplied values to safe operational bounds.
    pub fn normalize(&mut self) {
        self.interval_secs = self
            .interval_secs
            .clamp(MIN_INTERVAL_SECS, MAX_INTERVAL_SECS);
        self.max_age_days = self.max_age_days.clamp(MIN_MAX_AGE_DAYS, MAX_MAX_AGE_DAYS);
        self.max_snapshots = self
            .max_snapshots
            .clamp(MIN_MAX_SNAPSHOTS, MAX_MAX_SNAPSHOTS);
    }

    pub fn apply_update(&mut self, update: AutoSaveSettingsUpdate) {
        if let Some(enabled) = update.enabled {
            self.enabled = enabled;
        }
        if let Some(interval_secs) = update.interval_secs {
            self.interval_secs = interval_secs;
        }
        if let Some(max_age_days) = update.max_age_days {
            self.max_age_days = max_age_days;
        }
        if let Some(max_snapshots) = update.max_snapshots {
            self.max_snapshots = max_snapshots;
        }
        self.normalize();
    }
}

/// Partial update payload for [`AutoSaveSettings`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AutoSaveSettingsUpdate {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub interval_secs: Option<u64>,
    #[serde(default)]
    pub max_age_days: Option<u32>,
    #[serde(default)]
    pub max_snapshots: Option<usize>,
}

/// Response returned after updating [`AutoSaveSettings`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSaveSettingsUpdateResult {
    pub settings: AutoSaveSettings,
    pub pruned_count: usize,
}

/// Encrypted metadata describing one saved snapshot in version history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySnapshotMeta {
    pub id: String,
    pub created_at_ms: u64,
    pub trigger: HistoryTrigger,
    pub tax_year: u32,
    pub jurisdictions: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    pub return_key: String,
    pub encrypted_with_passphrase: bool,
    pub size_bytes: usize,
    pub content_sha256: String,
    pub file_name: String,
    pub fact_count: usize,
    pub document_count: usize,
}

/// Result returned by recording an auto-save or manual snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySaveOutcome {
    pub saved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<HistorySnapshotMeta>,
    pub pruned_count: usize,
}

/// Result returned by `autosave_return`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSaveResult {
    pub saved_to_file: bool,
    pub history_saved: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<HistorySnapshotMeta>,
    pub pruned_count: usize,
    pub autosaved_at_ms: u64,
}

/// Result returned by `restore_history_snapshot`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestoredHistoryResult {
    pub handle: ReturnHandle,
    pub snapshot: HistorySnapshotMeta,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
struct HistoryIndex {
    #[serde(default)]
    entries: Vec<HistorySnapshotMeta>,
}

pub const APP_DATA_DIR_NAME: &str = "Tax Return 4 All";
pub const LEGACY_APP_DATA_DIR_NAME: &str = "taxreturn4all";

/// Resolves `<base>/Tax Return 4 All/history`, falling back non-destructively to
/// `<base>/taxreturn4all/history` when only the legacy directory already exists on disk.
fn resolve_history_dir(base: PathBuf) -> PathBuf {
    let preferred = base.join(APP_DATA_DIR_NAME).join("history");
    if preferred.exists() {
        return preferred;
    }
    let legacy = base.join(LEGACY_APP_DATA_DIR_NAME).join("history");
    if legacy.exists() {
        return legacy;
    }
    preferred
}

/// Returns the default OS-local directory for encrypted return history and auto-save settings.
pub fn default_history_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("T4A_HISTORY_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::var_os("T4A_DATA_DIR").filter(|v| !v.is_empty()) {
        return PathBuf::from(dir).join("history");
    }

    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
        return resolve_history_dir(PathBuf::from(appdata));
    }

    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return resolve_history_dir(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support"),
        );
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return resolve_history_dir(PathBuf::from(dir));
        }
        if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
            return resolve_history_dir(PathBuf::from(home).join(".config"));
        }
    }

    resolve_history_dir(std::env::temp_dir())
}

/// Generates a random opaque return key used to group unsaved draft snapshots for one return.
pub fn generate_return_key() -> String {
    let mut buf = [0u8; 8];
    if getrandom::fill(&mut buf).is_ok() {
        format!("draft-{}", hex_lower(&buf))
    } else {
        format!("draft-{}", current_epoch_ms())
    }
}

/// Derives a deterministic return key for a filesystem path.
pub fn return_key_for_path(path: &str) -> String {
    let mut hasher = Sha256::new();
    #[cfg(target_os = "windows")]
    hasher.update(path.to_ascii_lowercase().as_bytes());
    #[cfg(not(target_os = "windows"))]
    hasher.update(path.as_bytes());
    let digest = hasher.finalize();
    format!("file-{}", hex_lower(&digest[..8]))
}

pub fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_lower(&hasher.finalize())
}

fn is_valid_snapshot_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Encrypted history & auto-save store rooted at a single directory.
#[derive(Debug, Clone)]
pub struct HistoryStore {
    base_dir: PathBuf,
}

impl HistoryStore {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    fn settings_path(&self) -> PathBuf {
        self.base_dir.join(SETTINGS_FILE_NAME)
    }

    fn index_path(&self) -> PathBuf {
        self.base_dir.join(INDEX_FILE_NAME)
    }

    fn snapshots_dir(&self) -> PathBuf {
        self.base_dir.join(SNAPSHOTS_DIR_NAME)
    }

    fn ensure_dirs(&self) -> Result<(), SessionError> {
        let snaps = self.snapshots_dir();
        fs::create_dir_all(&snaps)
            .map_err(|e| SessionError::Io(snaps.display().to_string(), e.to_string()))
    }

    fn write_encrypted_json<T: Serialize>(
        &self,
        path: &Path,
        value: &T,
    ) -> Result<(), SessionError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| SessionError::Io(parent.display().to_string(), e.to_string()))?;
        }
        let json = serde_json::to_vec_pretty(value)
            .map_err(|e| SessionError::Serialization(e.to_string()))?;
        let encrypted = crypto::encrypt_envelope_v2(&json, None)?;
        fs::write(path, encrypted)
            .map_err(|e| SessionError::Io(path.display().to_string(), e.to_string()))
    }

    fn read_encrypted_json<T: for<'de> Deserialize<'de>>(
        &self,
        path: &Path,
    ) -> Result<Option<T>, SessionError> {
        if !path.exists() {
            return Ok(None);
        }
        let raw = fs::read(path)
            .map_err(|e| SessionError::Io(path.display().to_string(), e.to_string()))?;
        let plaintext = crypto::CodecRegistry::default_registry().decode(&raw, None)?;
        let parsed = serde_json::from_slice(&plaintext)
            .map_err(|e| SessionError::Serialization(e.to_string()))?;
        Ok(Some(parsed))
    }

    /// Loads encrypted auto-save settings, returning defaults when none exist yet.
    pub fn load_settings(&self) -> Result<AutoSaveSettings, SessionError> {
        let mut settings: AutoSaveSettings = self
            .read_encrypted_json(&self.settings_path())?
            .unwrap_or_default();
        settings.normalize();
        Ok(settings)
    }

    /// Saves normalized auto-save settings and prunes history against updated retention rules.
    pub fn update_settings_at(
        &self,
        update: AutoSaveSettingsUpdate,
        now_ms: u64,
    ) -> Result<AutoSaveSettingsUpdateResult, SessionError> {
        let mut settings = self.load_settings()?;
        settings.apply_update(update);
        self.ensure_dirs()?;
        self.write_encrypted_json(&self.settings_path(), &settings)?;

        let mut index = self.load_index()?;
        let pruned_count = self.prune_entries(&mut index.entries, &settings, now_ms);
        if pruned_count > 0 || self.index_path().exists() {
            self.write_encrypted_json(&self.index_path(), &index)?;
        }

        Ok(AutoSaveSettingsUpdateResult {
            settings,
            pruned_count,
        })
    }

    fn load_index(&self) -> Result<HistoryIndex, SessionError> {
        let mut index: HistoryIndex = self
            .read_encrypted_json(&self.index_path())?
            .unwrap_or_default();
        index.entries.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(index)
    }

    fn prune_entries(
        &self,
        entries: &mut Vec<HistorySnapshotMeta>,
        settings: &AutoSaveSettings,
        now_ms: u64,
    ) -> usize {
        entries.sort_by(|a, b| {
            b.created_at_ms
                .cmp(&a.created_at_ms)
                .then_with(|| b.id.cmp(&a.id))
        });

        let max_age_ms = u64::from(settings.max_age_days).saturating_mul(MS_PER_DAY);
        let snaps_dir = self.snapshots_dir();

        let mut kept = Vec::with_capacity(entries.len());
        let mut removed = Vec::new();
        for entry in entries.drain(..) {
            let within_age = now_ms.saturating_sub(entry.created_at_ms) <= max_age_ms;
            let file_exists = snaps_dir.join(&entry.file_name).exists();
            if within_age && file_exists && kept.len() < settings.max_snapshots {
                kept.push(entry);
            } else {
                removed.push(entry);
            }
        }
        *entries = kept;

        for entry in &removed {
            let file_path = snaps_dir.join(&entry.file_name);
            let _ = fs::remove_file(file_path);
        }

        removed.len()
    }

    /// Lists retained snapshots newest-first, pruning any expired or excess snapshots.
    pub fn list_snapshots_at(&self, now_ms: u64) -> Result<Vec<HistorySnapshotMeta>, SessionError> {
        let settings = self.load_settings()?;
        let mut index = self.load_index()?;
        let pruned = self.prune_entries(&mut index.entries, &settings, now_ms);
        if pruned > 0 {
            self.write_encrypted_json(&self.index_path(), &index)?;
        }
        Ok(index.entries)
    }

    /// Records an encrypted snapshot if content/path/protection changed since the latest snapshot
    /// for the same `return_key`, or when `force` is true, and enforces age/count retention.
    #[allow(clippy::too_many_arguments)]
    pub fn record_snapshot_at(
        &self,
        save_file: &SaveFile,
        payload_bytes: &[u8],
        trigger: HistoryTrigger,
        return_key: &str,
        source_path: Option<&str>,
        encrypted_with_passphrase: bool,
        force: bool,
        now_ms: u64,
    ) -> Result<HistorySaveOutcome, SessionError> {
        self.ensure_dirs()?;
        let settings = self.load_settings()?;
        let mut index = self.load_index()?;
        let mut pruned_count = self.prune_entries(&mut index.entries, &settings, now_ms);

        let canonical_json = save_file
            .to_json_bytes()
            .map_err(|e| SessionError::Serialization(e.to_string()))?;
        let content_sha256 = sha256_hex(&canonical_json);

        let normalized_source = source_path.map(str::to_string);
        if !force
            && let Some(latest_for_return) =
                index.entries.iter().find(|e| e.return_key == return_key)
            && latest_for_return.content_sha256 == content_sha256
            && latest_for_return.encrypted_with_passphrase == encrypted_with_passphrase
            && latest_for_return.source_path == normalized_source
        {
            if pruned_count > 0 {
                self.write_encrypted_json(&self.index_path(), &index)?;
            }
            return Ok(HistorySaveOutcome {
                saved: false,
                snapshot: Some(latest_for_return.clone()),
                pruned_count,
            });
        }

        let id = self.next_unique_id(&index.entries, &content_sha256, now_ms);
        let file_name = format!("{id}.t4a");
        let snapshot_path = self.snapshots_dir().join(&file_name);
        fs::write(&snapshot_path, payload_bytes)
            .map_err(|e| SessionError::Io(snapshot_path.display().to_string(), e.to_string()))?;

        let meta = HistorySnapshotMeta {
            id,
            created_at_ms: now_ms,
            trigger,
            tax_year: save_file.tax_year,
            jurisdictions: save_file.jurisdictions.clone(),
            source_path: normalized_source,
            return_key: return_key.to_string(),
            encrypted_with_passphrase,
            size_bytes: payload_bytes.len(),
            content_sha256,
            file_name,
            fact_count: save_file.facts.len(),
            document_count: save_file.documents.len(),
        };

        index.entries.insert(0, meta.clone());
        pruned_count += self.prune_entries(&mut index.entries, &settings, now_ms);
        self.write_encrypted_json(&self.index_path(), &index)?;

        let retained_meta = index.entries.iter().find(|e| e.id == meta.id).cloned();
        Ok(HistorySaveOutcome {
            saved: true,
            snapshot: retained_meta,
            pruned_count,
        })
    }

    fn next_unique_id(
        &self,
        existing: &[HistorySnapshotMeta],
        content_sha256: &str,
        now_ms: u64,
    ) -> String {
        let existing_ids: HashSet<&str> = existing.iter().map(|e| e.id.as_str()).collect();
        let short_hash = &content_sha256[..8.min(content_sha256.len())];
        for seq in 0u64..10_000 {
            let candidate = format!("{now_ms:013}-{seq:04}-{short_hash}");
            if !existing_ids.contains(candidate.as_str()) {
                return candidate;
            }
        }
        format!("{now_ms:013}-ff-{short_hash}")
    }

    /// Reads encrypted `.t4a` payload bytes and metadata for one snapshot ID.
    pub fn load_snapshot_bytes(
        &self,
        id: &str,
    ) -> Result<(HistorySnapshotMeta, Vec<u8>), SessionError> {
        if !is_valid_snapshot_id(id) {
            return Err(SessionError::Io(
                id.into(),
                "invalid snapshot identifier".into(),
            ));
        }
        let index = self.load_index()?;
        let meta = index
            .entries
            .into_iter()
            .find(|e| e.id == id)
            .ok_or_else(|| SessionError::Io(id.into(), "history snapshot not found".into()))?;
        let path = self.snapshots_dir().join(&meta.file_name);
        let bytes = fs::read(&path)
            .map_err(|e| SessionError::Io(path.display().to_string(), e.to_string()))?;
        Ok((meta, bytes))
    }

    /// Deletes one snapshot from index and disk.
    pub fn delete_snapshot(&self, id: &str) -> Result<bool, SessionError> {
        if !is_valid_snapshot_id(id) {
            return Err(SessionError::Io(
                id.into(),
                "invalid snapshot identifier".into(),
            ));
        }
        let mut index = self.load_index()?;
        let Some(pos) = index.entries.iter().position(|e| e.id == id) else {
            return Ok(false);
        };
        let removed = index.entries.remove(pos);
        let path = self.snapshots_dir().join(&removed.file_name);
        if path.exists() {
            let _ = fs::remove_file(path);
        }
        self.write_encrypted_json(&self.index_path(), &index)?;
        Ok(true)
    }

    /// Deletes all snapshots in history while preserving [`AutoSaveSettings`].
    pub fn clear_history(&self) -> Result<usize, SessionError> {
        let index = self.load_index()?;
        let count = index.entries.len();
        let snaps_dir = self.snapshots_dir();
        for entry in &index.entries {
            let path = snaps_dir.join(&entry.file_name);
            if path.exists() {
                let _ = fs::remove_file(path);
            }
        }
        if self.index_path().exists() {
            self.write_encrypted_json(&self.index_path(), &HistoryIndex::default())?;
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Value;

    fn sample_save_file(wages: &str) -> SaveFile {
        let mut sf = SaveFile::new(2025, vec!["us".into(), "ca".into()]);
        sf.facts
            .insert("us.wages".into(), Value::Text(wages.into()));
        sf
    }

    fn temp_dir(name: &str) -> PathBuf {
        let mut dir = std::env::temp_dir();
        let mut rand = [0u8; 6];
        let _ = getrandom::fill(&mut rand);
        dir.push(format!("t4a-history-test-{name}-{}", hex_lower(&rand)));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn settings_persist_encrypted_and_clamp_bounds() {
        let dir = temp_dir("settings");
        let store = HistoryStore::new(&dir);

        assert_eq!(store.load_settings().unwrap(), AutoSaveSettings::default());

        let updated = store
            .update_settings_at(
                AutoSaveSettingsUpdate {
                    enabled: Some(false),
                    interval_secs: Some(1),   // below min -> clamps to 5
                    max_age_days: Some(9999), // above max -> clamps to 365
                    max_snapshots: Some(0),   // below min -> clamps to 1
                },
                1_000_000,
            )
            .unwrap();
        assert_eq!(
            updated.settings,
            AutoSaveSettings {
                enabled: false,
                interval_secs: 5,
                max_age_days: 365,
                max_snapshots: 1,
            }
        );

        let raw_settings = fs::read(dir.join(SETTINGS_FILE_NAME)).unwrap();
        assert!(raw_settings.starts_with(crypto::MAGIC_HEADER_V2));
        assert!(serde_json::from_slice::<serde_json::Value>(&raw_settings).is_err());

        assert_eq!(store.load_settings().unwrap(), updated.settings);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn deduplicates_unchanged_saves_and_tracks_changes() {
        let dir = temp_dir("dedup");
        let store = HistoryStore::new(&dir);
        let sf1 = sample_save_file("50000");
        let enc1 = crypto::encrypt_envelope_v2(&sf1.to_json_bytes().unwrap(), None).unwrap();

        let first = store
            .record_snapshot_at(
                &sf1,
                &enc1,
                HistoryTrigger::Auto,
                "k1",
                None,
                false,
                false,
                10_000,
            )
            .unwrap();
        assert!(first.saved);

        let dup = store
            .record_snapshot_at(
                &sf1,
                &enc1,
                HistoryTrigger::Auto,
                "k1",
                None,
                false,
                false,
                20_000,
            )
            .unwrap();
        assert!(!dup.saved);
        assert_eq!(store.list_snapshots_at(20_000).unwrap().len(), 1);

        let sf2 = sample_save_file("65000");
        let enc2 = crypto::encrypt_envelope_v2(&sf2.to_json_bytes().unwrap(), None).unwrap();
        let second = store
            .record_snapshot_at(
                &sf2,
                &enc2,
                HistoryTrigger::Manual,
                "k1",
                Some("C:\\ret.t4a"),
                true,
                false,
                30_000,
            )
            .unwrap();
        assert!(second.saved);
        let listed = store.list_snapshots_at(30_000).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].trigger, HistoryTrigger::Manual);
        assert!(listed[0].encrypted_with_passphrase);
        assert_eq!(listed[0].source_path.as_deref(), Some("C:\\ret.t4a"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn enforces_max_age_days_two_weeks_and_max_snapshots_count() {
        let dir = temp_dir("retention");
        let store = HistoryStore::new(&dir);
        store
            .update_settings_at(
                AutoSaveSettingsUpdate {
                    max_age_days: Some(14),
                    max_snapshots: Some(3),
                    ..Default::default()
                },
                100 * MS_PER_DAY,
            )
            .unwrap();

        let base_day = 100 * MS_PER_DAY;
        // Record 4 snapshots on day 80 (older than 14 days when listed on day 100)
        // and 4 recent snapshots on days 95..=98.
        for (i, offset_days) in [20u64, 15, 5, 4, 3, 2].into_iter().enumerate() {
            let wages = format!("{}", 40_000 + i * 1_000);
            let sf = sample_save_file(&wages);
            let enc = crypto::encrypt_envelope_v2(&sf.to_json_bytes().unwrap(), None).unwrap();
            let ts = base_day - offset_days * MS_PER_DAY;
            store
                .record_snapshot_at(
                    &sf,
                    &enc,
                    HistoryTrigger::Auto,
                    "k-ret",
                    None,
                    false,
                    false,
                    ts,
                )
                .unwrap();
        }

        // At day 100: offsets 20 and 15 exceed 14 days (pruned by age); of remaining 4 (5,4,3,2 days ago),
        // max_snapshots=3 retains only offsets 2, 3, 4!
        let retained = store.list_snapshots_at(base_day).unwrap();
        assert_eq!(retained.len(), 3);
        let retained_ts: Vec<u64> = retained.iter().map(|e| e.created_at_ms).collect();
        assert_eq!(
            retained_ts,
            vec![
                base_day - 2 * MS_PER_DAY,
                base_day - 3 * MS_PER_DAY,
                base_day - 4 * MS_PER_DAY,
            ]
        );

        let snap_files: Vec<_> = fs::read_dir(dir.join(SNAPSHOTS_DIR_NAME))
            .unwrap()
            .filter_map(Result::ok)
            .collect();
        assert_eq!(snap_files.len(), 3);

        // Delete one, then clear remaining.
        assert!(store.delete_snapshot(&retained[1].id).unwrap());
        assert_eq!(store.list_snapshots_at(base_day).unwrap().len(), 2);
        assert_eq!(store.clear_history().unwrap(), 2);
        assert!(store.list_snapshots_at(base_day).unwrap().is_empty());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn guards_against_path_traversal_snapshot_ids() {
        let dir = temp_dir("guard");
        let store = HistoryStore::new(&dir);
        assert!(store.load_snapshot_bytes("../secret").is_err());
        assert!(store.delete_snapshot("..\\secret").is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn resolve_history_dir_prefers_new_name_and_falls_back_to_legacy_only_when_alone() {
        let base = temp_dir("resolve-history");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        assert_eq!(
            resolve_history_dir(base.clone()),
            base.join(APP_DATA_DIR_NAME).join("history")
        );

        let legacy_hist = base.join(LEGACY_APP_DATA_DIR_NAME).join("history");
        fs::create_dir_all(&legacy_hist).unwrap();
        assert_eq!(resolve_history_dir(base.clone()), legacy_hist);

        let new_hist = base.join(APP_DATA_DIR_NAME).join("history");
        fs::create_dir_all(&new_hist).unwrap();
        assert_eq!(resolve_history_dir(base.clone()), new_hist);

        let _ = fs::remove_dir_all(&base);
    }
}

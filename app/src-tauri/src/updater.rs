use std::cmp::Ordering;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
#[cfg(any(target_os = "windows", target_os = "macos"))]
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};
#[cfg(any(test, target_os = "windows", target_os = "macos"))]
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "windows", target_os = "macos"))]
use tauri::Emitter;

use crate::CommandError;

pub const GITHUB_REPO: &str = "shyoo/taxreturn4all";
pub const RELEASES_LATEST_API: &str =
    "https://api.github.com/repos/shyoo/taxreturn4all/releases/latest";
const ALLOWED_RELEASE_PREFIX: &str = "https://github.com/shyoo/taxreturn4all/releases/";
const ALLOWED_REPO_PREFIX: &str = "https://github.com/shyoo/taxreturn4all/";
#[cfg(any(target_os = "windows", target_os = "macos"))]
const MAX_UPDATE_BYTES: u64 = 250 * 1024 * 1024;
const MAX_SHA256SUMS_BYTES: u64 = 1024 * 1024;
const SETTINGS_FILENAME: &str = "updater_settings.json";

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UpdateSettings {
    pub auto_check: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { auto_check: true }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InstallKind {
    PerUserNsis,
    Portable,
    SystemReadOnly,
    MacosApp,
    MacosReadonly,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub release_notes: String,
    pub published_at: Option<String>,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    pub asset_sha256: Option<String>,
    pub install_kind: InstallKind,
    pub can_auto_install_no_uac: bool,
    pub install_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub struct UpdateInstallProgress {
    pub stage: String,
    pub percent: Option<u8>,
    pub message: String,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: Option<u64>,
}

pub fn current_app_version() -> &'static str {
    option_env!("T4A_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

/// Returns true when `raw` carries non-empty semver `+build` metadata (e.g. `0.1.4+2.gdda281b`,
/// `1.4.2+2`, `0.1.4+dirty`, `0.1.4-rc.1+2`), marking a local or development build.
pub fn is_dev_version(raw: &str) -> bool {
    raw.trim()
        .split_once('+')
        .is_some_and(|(_, meta)| !meta.trim().is_empty())
}

pub fn update_available_for(current: &str, latest: &str) -> bool {
    !is_dev_version(current) && is_newer_version(current, latest)
}

fn settings_path() -> PathBuf {
    t4a_agent::default_data_dir().join(SETTINGS_FILENAME)
}

fn load_settings_from(path: &Path) -> UpdateSettings {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<UpdateSettings>(&raw).ok())
        .unwrap_or_default()
}

fn save_settings_to(path: &Path, settings: &UpdateSettings) -> Result<(), CommandError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| CommandError {
            code: "io",
            message: format!("failed to create updater settings directory: {e}"),
        })?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| CommandError {
        code: "io",
        message: format!("failed to serialize updater settings: {e}"),
    })?;
    fs::write(path, json).map_err(|e| CommandError {
        code: "io",
        message: format!("failed to write updater settings: {e}"),
    })?;
    Ok(())
}

/// Parse a semver string into `(major, minor, patch, prerelease)`, stripping a leading `v`
/// and any `+build` metadata.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64, Option<String>)> {
    let trimmed = raw.trim().trim_start_matches('v');
    let without_build = trimmed.split('+').next()?.trim();
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => {
            if p.is_empty() {
                return None;
            }
            (c, Some(p.to_string()))
        }
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch, pre))
}

fn compare_prerelease(a: &str, b: &str) -> Ordering {
    let mut a_parts = a.split('.');
    let mut b_parts = b.split('.');
    loop {
        match (a_parts.next(), b_parts.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ap), Some(bp)) if ap == bp => continue,
            (Some(ap), Some(bp)) => {
                let an = ap.parse::<u64>().ok();
                let bn = bp.parse::<u64>().ok();
                return match (an, bn) {
                    (Some(x), Some(y)) => x.cmp(&y),
                    (Some(_), None) => Ordering::Less,
                    (None, Some(_)) => Ordering::Greater,
                    (None, None) => ap.cmp(bp),
                };
            }
        }
    }
}

pub fn compare_semver(a: &str, b: &str) -> Option<Ordering> {
    let (am, an, ap, apre) = parse_semver(a)?;
    let (bm, bn, bp, bpre) = parse_semver(b)?;
    let core_ord = (am, an, ap).cmp(&(bm, bn, bp));
    if core_ord != Ordering::Equal {
        return Some(core_ord);
    }
    let pre_ord = match (apre.as_deref(), bpre.as_deref()) {
        (None, None) => Ordering::Equal,
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (Some(x), Some(y)) => compare_prerelease(x, y),
    };
    Some(pre_ord)
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    compare_semver(current, candidate) == Some(Ordering::Less)
}

pub fn parse_sha256sums(contents: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in contents.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut split = trimmed.splitn(2, |c: char| c.is_ascii_whitespace());
        let (Some(hash_part), Some(rest)) = (split.next(), split.next()) else {
            continue;
        };
        if hash_part.len() != 64 || !hash_part.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let filename = rest.trim().trim_start_matches('*').trim();
        if !filename.is_empty() {
            map.insert(filename.to_string(), hash_part.to_ascii_lowercase());
        }
    }
    map
}

pub fn validate_release_url(url: &str) -> bool {
    url.starts_with(ALLOWED_RELEASE_PREFIX)
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

pub fn validate_repo_url(url: &str) -> bool {
    (url == "https://github.com/shyoo/taxreturn4all" || url.starts_with(ALLOWED_REPO_PREFIX))
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn is_valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".t4a-write-probe-{}", std::process::id()));
    match File::create(&probe) {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn find_macos_app_bundle(exe_path: &Path) -> Option<PathBuf> {
    exe_path
        .ancestors()
        .find(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
        .map(Path::to_path_buf)
}

pub fn detect_install_kind_for_exe(exe_path: &Path) -> InstallKind {
    detect_install_kind_for_os(exe_path, std::env::consts::OS)
}

fn detect_install_kind_for_os(exe_path: &Path, target_os: &str) -> InstallKind {
    match target_os {
        "windows" => {
            let Some(dir) = exe_path.parent() else {
                return InstallKind::Unsupported;
            };
            if dir_is_writable(dir) {
                if dir.join("uninstall.exe").exists() {
                    InstallKind::PerUserNsis
                } else {
                    InstallKind::Portable
                }
            } else {
                InstallKind::SystemReadOnly
            }
        }
        "macos" => {
            if let Some(app_bundle) = find_macos_app_bundle(exe_path)
                && let Some(parent) = app_bundle.parent()
            {
                if dir_is_writable(parent) {
                    InstallKind::MacosApp
                } else {
                    InstallKind::MacosReadonly
                }
            } else {
                InstallKind::Unsupported
            }
        }
        _ => InstallKind::Unsupported,
    }
}

pub fn select_asset_for_platform<'a>(
    assets: &'a [GitHubAsset],
    install_kind: InstallKind,
    target_os: &str,
    target_arch: &str,
) -> Option<&'a GitHubAsset> {
    match target_os {
        "windows" => match install_kind {
            InstallKind::Portable => assets
                .iter()
                .find(|a| a.name.ends_with("-portable.zip"))
                .or_else(|| assets.iter().find(|a| a.name.ends_with("-setup.exe"))),
            InstallKind::PerUserNsis | InstallKind::SystemReadOnly => {
                assets.iter().find(|a| a.name.ends_with("-setup.exe"))
            }
            _ => assets.iter().find(|a| a.name.ends_with("-setup.exe")),
        },
        "macos" => {
            let suffix = if target_arch == "aarch64" {
                "_aarch64.dmg"
            } else {
                "_x64.dmg"
            };
            assets.iter().find(|a| a.name.ends_with(suffix))
        }
        _ => None,
    }
}

fn install_note_for(install_kind: InstallKind) -> (bool, String) {
    match install_kind {
        InstallKind::PerUserNsis => (
            true,
            "Per-user install · Updates automatically with no UAC admin prompt.".to_string(),
        ),
        InstallKind::Portable => (
            true,
            "Portable install · Updates files in place with no UAC admin prompt.".to_string(),
        ),
        InstallKind::SystemReadOnly => (
            true,
            "Installed in a protected folder (e.g. Program Files). Clicking Update & Restart installs a per-user copy under %LOCALAPPDATA% with no UAC prompt; you can optionally uninstall the old machine-wide copy later.".to_string(),
        ),
        InstallKind::MacosApp => (
            true,
            "macOS app bundle · Updates in place and relaunches without sudo.".to_string(),
        ),
        InstallKind::MacosReadonly => (
            false,
            "App folder is read-only. Download & open the verified DMG to drag the new version into Applications.".to_string(),
        ),
        InstallKind::Unsupported => (
            false,
            "Download the latest release manually from GitHub Releases.".to_string(),
        ),
    }
}

fn build_http_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .timeout_connect(Some(Duration::from_secs(10)))
        .build();
    ureq::Agent::new_with_config(config)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn build_download_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(300)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .build();
    ureq::Agent::new_with_config(config)
}

#[cfg(test)]
fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex_lower(&digest)
}

#[cfg(any(test, target_os = "windows", target_os = "macos"))]
fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn fetch_sha256sums(agent: &ureq::Agent, url: &str, user_agent: &str) -> HashMap<String, String> {
    if !validate_release_url(url) {
        return HashMap::new();
    }
    let Ok(resp) = agent.get(url).header("User-Agent", user_agent).call() else {
        return HashMap::new();
    };
    let mut text = String::new();
    if resp
        .into_body()
        .into_reader()
        .take(MAX_SHA256SUMS_BYTES)
        .read_to_string(&mut text)
        .is_err()
    {
        return HashMap::new();
    }
    parse_sha256sums(&text)
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn emit_progress(app: &tauri::AppHandle, stage: &str, percent: Option<u8>, message: &str) {
    let _ = app.emit(
        "t4a://update-progress",
        UpdateInstallProgress {
            stage: stage.to_string(),
            percent,
            message: message.to_string(),
        },
    );
}

#[cfg(target_os = "windows")]
fn ps_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

#[cfg(target_os = "windows")]
fn launch_windows_nsis_update(
    installer_path: &Path,
    temp_dir: &Path,
    current_pid: u32,
) -> Result<(), CommandError> {
    let script_path = temp_dir.join("apply-update.ps1");
    let script = format!(
        r#"$ErrorActionPreference = 'SilentlyContinue'
$pidToWait = {current_pid}
while (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue) {{
    Start-Sleep -Milliseconds 300
}}
$installer = {installer}
$proc = Start-Process -FilePath $installer -ArgumentList '/S' -Wait -PassThru
$localExe = Join-Path $env:LOCALAPPDATA 'Tax Return 4 All\taxreturn4all.exe'
$altExe = Join-Path $env:LOCALAPPDATA 'Programs\Tax Return 4 All\taxreturn4all.exe'
if (Test-Path -LiteralPath $localExe) {{
    Start-Process -FilePath $localExe
}} elseif (Test-Path -LiteralPath $altExe) {{
    Start-Process -FilePath $altExe
}}
Remove-Item -LiteralPath {temp_dir} -Recurse -Force -ErrorAction SilentlyContinue
"#,
        current_pid = current_pid,
        installer = ps_single_quote(&installer_path.to_string_lossy()),
        temp_dir = ps_single_quote(&temp_dir.to_string_lossy()),
    );
    fs::write(&script_path, script).map_err(|e| CommandError {
        code: "io",
        message: format!("failed to write Windows update script: {e}"),
    })?;
    use std::os::windows::process::CommandExt;
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| CommandError {
            code: "io",
            message: format!("failed to start Windows update helper: {e}"),
        })?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn launch_windows_portable_update(
    zip_path: &Path,
    exe_path: &Path,
    temp_dir: &Path,
    current_pid: u32,
) -> Result<(), CommandError> {
    let exe_dir = exe_path.parent().ok_or_else(|| CommandError {
        code: "io",
        message: "executable has no parent directory".to_string(),
    })?;
    let script_path = temp_dir.join("apply-portable-update.ps1");
    let extract_dir = temp_dir.join("extracted");
    let script = format!(
        r#"$ErrorActionPreference = 'Stop'
$pidToWait = {current_pid}
while (Get-Process -Id $pidToWait -ErrorAction SilentlyContinue) {{
    Start-Sleep -Milliseconds 300
}}
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (Test-Path -LiteralPath {extract_dir}) {{
    Remove-Item -LiteralPath {extract_dir} -Recurse -Force
}}
[System.IO.Compression.ZipFile]::ExtractToDirectory({zip_path}, {extract_dir})
Copy-Item -Path (Join-Path {extract_dir} '*') -Destination {exe_dir} -Recurse -Force
Start-Process -FilePath {exe_path}
Remove-Item -LiteralPath {temp_dir} -Recurse -Force -ErrorAction SilentlyContinue
"#,
        current_pid = current_pid,
        zip_path = ps_single_quote(&zip_path.to_string_lossy()),
        extract_dir = ps_single_quote(&extract_dir.to_string_lossy()),
        exe_dir = ps_single_quote(&exe_dir.to_string_lossy()),
        exe_path = ps_single_quote(&exe_path.to_string_lossy()),
        temp_dir = ps_single_quote(&temp_dir.to_string_lossy()),
    );
    fs::write(&script_path, script).map_err(|e| CommandError {
        code: "io",
        message: format!("failed to write portable update script: {e}"),
    })?;
    use std::os::windows::process::CommandExt;
    Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| CommandError {
            code: "io",
            message: format!("failed to start portable update helper: {e}"),
        })?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn sh_single_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(target_os = "macos")]
fn launch_macos_dmg_update(
    dmg_path: &Path,
    app_bundle: &Path,
    temp_dir: &Path,
    current_pid: u32,
) -> Result<(), CommandError> {
    let mount_point = temp_dir.join("dmg-mount");
    let script_path = temp_dir.join("apply-macos-update.sh");
    let script = format!(
        r#"#!/bin/sh
set -eu
PID_TO_WAIT={current_pid}
while kill -0 "$PID_TO_WAIT" 2>/dev/null; do
  sleep 0.3
done
DMG={dmg}
MOUNT={mount}
APP={app}
TMP={temp_dir}
mkdir -p "$MOUNT"
hdiutil attach -nobrowse -readonly -mountpoint "$MOUNT" "$DMG" >/dev/null
cleanup() {{
  hdiutil detach "$MOUNT" -quiet >/dev/null 2>&1 || true
  rm -rf "$TMP"
}}
trap cleanup EXIT
SRC_APP="$(find "$MOUNT" -maxdepth 1 -name '*.app' -print -quit)"
if [ -n "$SRC_APP" ]; then
  rm -rf "$APP"
  ditto "$SRC_APP" "$APP"
  open -a "$APP"
fi
"#,
        current_pid = current_pid,
        dmg = sh_single_quote(&dmg_path.to_string_lossy()),
        mount = sh_single_quote(&mount_point.to_string_lossy()),
        app = sh_single_quote(&app_bundle.to_string_lossy()),
        temp_dir = sh_single_quote(&temp_dir.to_string_lossy()),
    );
    fs::write(&script_path, script).map_err(|e| CommandError {
        code: "io",
        message: format!("failed to write macOS update script: {e}"),
    })?;
    Command::new("/bin/sh")
        .arg(&script_path)
        .spawn()
        .map_err(|e| CommandError {
            code: "io",
            message: format!("failed to start macOS update helper: {e}"),
        })?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub fn get_update_settings() -> UpdateSettings {
    load_settings_from(&settings_path())
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_update_settings(settings: UpdateSettings) -> Result<UpdateSettings, CommandError> {
    save_settings_to(&settings_path(), &settings)?;
    Ok(settings)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_for_updates(
    current_version_override: Option<String>,
) -> Result<UpdateCheckResult, CommandError> {
    tauri::async_runtime::spawn_blocking(move || {
        let current = current_version_override
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| current_app_version().to_string());
        let install_kind = std::env::current_exe()
            .map(|p| detect_install_kind_for_exe(&p))
            .unwrap_or(InstallKind::Unsupported);
        let (can_auto_install_no_uac, install_note) = install_note_for(install_kind);

        if std::env::var("T4A_DISABLE_UPDATE_CHECK").as_deref() == Ok("1") {
            return Ok(UpdateCheckResult {
                current_version: current.clone(),
                latest_version: current,
                update_available: false,
                release_url: format!("https://github.com/{GITHUB_REPO}/releases"),
                release_notes: String::new(),
                published_at: None,
                asset_name: None,
                asset_url: None,
                asset_size: None,
                asset_sha256: None,
                install_kind,
                can_auto_install_no_uac,
                install_note,
            });
        }

        let agent = build_http_agent();
        let user_agent = format!("TaxReturn4All/{current}");
        let response = agent
            .get(RELEASES_LATEST_API)
            .header("User-Agent", &user_agent)
            .header("Accept", "application/vnd.github+json")
            .call()
            .map_err(|e| CommandError {
                code: "network",
                message: format!("Could not check GitHub Releases for updates: {e}"),
            })?;

        let mut body = String::new();
        response
            .into_body()
            .into_reader()
            .take(MAX_SHA256SUMS_BYTES)
            .read_to_string(&mut body)
            .map_err(|e| CommandError {
                code: "network",
                message: format!("Failed to read GitHub release metadata: {e}"),
            })?;

        let release: GitHubRelease = serde_json::from_str(&body).map_err(|e| CommandError {
            code: "network",
            message: format!("Failed to parse GitHub release metadata: {e}"),
        })?;

        if release.draft || release.prerelease {
            return Ok(UpdateCheckResult {
                current_version: current.clone(),
                latest_version: current,
                update_available: false,
                release_url: format!("https://github.com/{GITHUB_REPO}/releases"),
                release_notes: String::new(),
                published_at: release.published_at,
                asset_name: None,
                asset_url: None,
                asset_size: None,
                asset_sha256: None,
                install_kind,
                can_auto_install_no_uac,
                install_note,
            });
        }

        let latest = release.tag_name.trim_start_matches('v').to_string();
        let update_available = update_available_for(&current, &latest);

        let selected = select_asset_for_platform(
            &release.assets,
            install_kind,
            std::env::consts::OS,
            std::env::consts::ARCH,
        );

        let mut asset_sha256 = None;
        if update_available
            && let Some(asset) = selected
            && let Some(sums_asset) = release.assets.iter().find(|a| a.name == "SHA256SUMS.txt")
        {
            let sums = fetch_sha256sums(&agent, &sums_asset.browser_download_url, &user_agent);
            asset_sha256 = sums.get(&asset.name).cloned();
        }

        let effective_can_install = can_auto_install_no_uac
            && selected.is_some()
            && (!update_available || asset_sha256.is_some());

        Ok(UpdateCheckResult {
            current_version: current,
            latest_version: latest,
            update_available,
            release_url: if validate_release_url(&release.html_url) {
                release.html_url
            } else {
                format!("https://github.com/{GITHUB_REPO}/releases")
            },
            release_notes: release.body,
            published_at: release.published_at,
            asset_name: selected.map(|a| a.name.clone()),
            asset_url: selected.map(|a| a.browser_download_url.clone()),
            asset_size: selected.and_then(|a| a.size),
            asset_sha256,
            install_kind,
            can_auto_install_no_uac: effective_can_install,
            install_note,
        })
    })
    .await
    .map_err(|e| CommandError {
        code: "internal",
        message: format!("update check task failed: {e}"),
    })?
}

#[tauri::command(rename_all = "snake_case")]
pub async fn install_update(
    app: tauri::AppHandle,
    asset_name: String,
    asset_url: String,
    expected_sha256: String,
    install_kind: InstallKind,
) -> Result<(), CommandError> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        install_update_on_desktop(app, asset_name, asset_url, expected_sha256, install_kind).await
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (app, asset_name, asset_url, expected_sha256, install_kind);
        Err(CommandError {
            code: "unsupported",
            message: "Automatic installation is not supported on this platform.".to_string(),
        })
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
async fn install_update_on_desktop(
    app: tauri::AppHandle,
    asset_name: String,
    asset_url: String,
    expected_sha256: String,
    install_kind: InstallKind,
) -> Result<(), CommandError> {
    if !validate_release_url(&asset_url) {
        return Err(CommandError {
            code: "validation",
            message: "Refusing to download update from an untrusted URL.".to_string(),
        });
    }
    if asset_name.contains(['/', '\\']) || asset_name.contains("..") || asset_name.trim().is_empty()
    {
        return Err(CommandError {
            code: "validation",
            message: "Invalid update asset filename.".to_string(),
        });
    }
    let expected = expected_sha256.trim().to_ascii_lowercase();
    if !is_valid_sha256_hex(&expected) {
        return Err(CommandError {
            code: "validation",
            message:
                "Update checksum is missing or invalid; refusing to install unverified binary."
                    .to_string(),
        });
    }

    let app_handle = app.clone();
    let (temp_dir, downloaded_path) = tauri::async_runtime::spawn_blocking(move || {
        emit_progress(
            &app_handle,
            "downloading",
            Some(0),
            &format!("Downloading {asset_name}..."),
        );

        let temp_dir = std::env::temp_dir().join(format!("t4a-update-{}", std::process::id()));
        if temp_dir.exists() {
            let _ = fs::remove_dir_all(&temp_dir);
        }
        fs::create_dir_all(&temp_dir).map_err(|e| CommandError {
            code: "io",
            message: format!("failed to create temp update directory: {e}"),
        })?;
        let dest = temp_dir.join(&asset_name);

        let agent = build_download_agent();
        let response = agent
            .get(&asset_url)
            .header(
                "User-Agent",
                &format!("TaxReturn4All/{}", current_app_version()),
            )
            .call()
            .map_err(|e| CommandError {
                code: "network",
                message: format!("Failed to download update: {e}"),
            })?;

        let total = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);

        let mut reader = response
            .into_body()
            .into_reader()
            .take(MAX_UPDATE_BYTES + 1);
        let mut out = File::create(&dest).map_err(|e| CommandError {
            code: "io",
            message: format!("failed to create temp update file: {e}"),
        })?;

        let mut hasher = Sha256::new();
        let mut buf = [0_u8; 64 * 1024];
        let mut downloaded: u64 = 0;
        let mut last_pct: u8 = 0;

        loop {
            let n = reader.read(&mut buf).map_err(|e| CommandError {
                code: "network",
                message: format!("error reading update download stream: {e}"),
            })?;
            if n == 0 {
                break;
            }
            downloaded += n as u64;
            if downloaded > MAX_UPDATE_BYTES {
                drop(out);
                let _ = fs::remove_dir_all(&temp_dir);
                return Err(CommandError {
                    code: "validation",
                    message: "Update file exceeds maximum allowed size (250 MB).".to_string(),
                });
            }
            hasher.update(&buf[..n]);
            out.write_all(&buf[..n]).map_err(|e| CommandError {
                code: "io",
                message: format!("failed to write update chunk: {e}"),
            })?;
            if let Some(raw_pct) = downloaded.saturating_mul(85).checked_div(total) {
                let pct = raw_pct.min(85) as u8;
                if pct >= last_pct.saturating_add(5) || pct == 85 {
                    last_pct = pct;
                    emit_progress(
                        &app_handle,
                        "downloading",
                        Some(pct),
                        &format!("Downloading {asset_name}... ({pct}%)"),
                    );
                }
            }
        }
        out.flush().map_err(|e| CommandError {
            code: "io",
            message: format!("failed to flush update file: {e}"),
        })?;
        drop(out);

        emit_progress(
            &app_handle,
            "verifying",
            Some(90),
            "Verifying SHA-256 checksum...",
        );
        let actual = hex_lower(&hasher.finalize());
        if actual != expected {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(CommandError {
                code: "validation",
                message: format!(
                    "SHA-256 verification failed for {asset_name}. Expected {expected}, got {actual}."
                ),
            });
        }

        Ok::<(PathBuf, PathBuf), CommandError>((temp_dir, dest))
    })
    .await
    .map_err(|e| CommandError {
        code: "internal",
        message: format!("update download task failed: {e}"),
    })??;

    emit_progress(
        &app,
        "installing",
        Some(95),
        "Launching installer and restarting...",
    );

    let pid = std::process::id();
    let should_exit = match install_kind {
        #[cfg(target_os = "windows")]
        InstallKind::PerUserNsis | InstallKind::SystemReadOnly => {
            launch_windows_nsis_update(&downloaded_path, &temp_dir, pid)?;
            true
        }
        #[cfg(target_os = "windows")]
        InstallKind::Portable => {
            let exe = std::env::current_exe().map_err(|e| CommandError {
                code: "io",
                message: format!("failed to locate current executable: {e}"),
            })?;
            launch_windows_portable_update(&downloaded_path, &exe, &temp_dir, pid)?;
            true
        }
        #[cfg(target_os = "macos")]
        InstallKind::MacosApp => {
            let exe = std::env::current_exe().map_err(|e| CommandError {
                code: "io",
                message: format!("failed to locate current executable: {e}"),
            })?;
            let app_bundle = find_macos_app_bundle(&exe).ok_or_else(|| CommandError {
                code: "io",
                message: "Could not locate enclosing .app bundle.".to_string(),
            })?;
            launch_macos_dmg_update(&downloaded_path, &app_bundle, &temp_dir, pid)?;
            true
        }
        #[cfg(target_os = "macos")]
        InstallKind::MacosReadonly => {
            Command::new("open")
                .arg(&downloaded_path)
                .spawn()
                .map_err(|e| CommandError {
                    code: "io",
                    message: format!("failed to open verified DMG: {e}"),
                })?;
            false
        }
        _ => {
            let _ = fs::remove_dir_all(&temp_dir);
            return Err(CommandError {
                code: "unsupported",
                message: "Automatic installation is not supported for this install type."
                    .to_string(),
            });
        }
    };

    if should_exit {
        app.exit(0);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_external_url(url: String) -> Result<(), CommandError> {
    if !validate_repo_url(&url) {
        return Err(CommandError {
            code: "validation",
            message: "Refusing to open non-repository external URL.".to_string(),
        });
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| CommandError {
                code: "io",
                message: format!("failed to open browser: {e}"),
            })?;
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| CommandError {
                code: "io",
                message: format!("failed to open browser: {e}"),
            })?;
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| CommandError {
                code: "io",
                message: format!("failed to open browser: {e}"),
            })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn semver_ordering_handles_v_prefix_build_meta_and_prereleases() {
        assert!(is_newer_version("0.1.1-rc.4", "0.1.1"));
        assert!(is_newer_version("0.1.1-rc.4+gabc1234", "0.1.1"));
        assert!(is_newer_version("0.1.1", "0.1.2-rc.1"));
        assert!(is_newer_version("0.1.1", "0.1.2"));
        assert!(is_newer_version("v0.1.1-rc.2", "v0.1.1-rc.10"));
        assert!(!is_newer_version("0.1.1", "0.1.1"));
        assert!(!is_newer_version("0.1.1+3.gabc1234", "0.1.1"));
        assert!(!is_newer_version("0.1.2", "0.1.1"));
        assert!(!is_newer_version("0.1.1", "0.1.1-rc.4"));
        assert_eq!(parse_semver("not-a-version"), None);
    }

    #[test]
    fn dev_versions_never_report_update_available() {
        assert!(is_dev_version("0.1.4+2.gdda281b"));
        assert!(is_dev_version("1.4.2+2"));
        assert!(is_dev_version("0.1.4+dirty"));
        assert!(is_dev_version("0.1.4-rc.1+2"));
        assert!(!is_dev_version("0.1.4"));
        assert!(!is_dev_version("v0.1.4"));
        assert!(!is_dev_version("0.1.4-rc.1"));
        assert!(!is_dev_version("0.1.4+"));
        assert!(!is_dev_version("0.1.4+   "));

        assert!(!update_available_for("0.1.4+2.gdda281b", "0.1.4"));
        assert!(!update_available_for("0.1.4+2.gdda281b", "0.1.5"));
        assert!(!update_available_for("1.4.2+2", "2.0.0"));
        assert!(update_available_for("0.1.3", "0.1.4"));
        assert!(update_available_for("0.1.4-rc.1", "0.1.4"));
    }

    #[test]
    fn parse_sha256sums_handles_lf_crlf_and_binary_star() {
        let h1 = "09b3964636fd8d2baf9eb13c522d0f689faebafd8a854f91c13c098a36b36810";
        let h2 = "111ff57088fa40a0d34048731884b7f8f66d0eaf0f3b3acaa0f3d5331f8ad7ed";
        let input = format!(
            "{h1}  Tax-Return-4-All_0.1.1_aarch64.dmg\r\n{h2} *Tax-Return-4-All_0.1.1_x64-setup.exe\nbadline\n"
        );
        let parsed = parse_sha256sums(&input);
        assert_eq!(parsed.len(), 2);
        assert_eq!(
            parsed
                .get("Tax-Return-4-All_0.1.1_aarch64.dmg")
                .map(String::as_str),
            Some(h1)
        );
        assert_eq!(
            parsed
                .get("Tax-Return-4-All_0.1.1_x64-setup.exe")
                .map(String::as_str),
            Some(h2)
        );
    }

    #[test]
    fn validate_urls_restrict_to_official_repo_releases() {
        assert!(validate_release_url(
            "https://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/app-setup.exe"
        ));
        assert!(!validate_release_url(
            "https://github.com/other/repo/releases/download/v0.1.2/app.exe"
        ));
        assert!(!validate_release_url(
            "http://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/app.exe"
        ));
        assert!(!validate_release_url("https://evil.example/app.exe"));
        assert!(validate_repo_url("https://github.com/shyoo/taxreturn4all"));
        assert!(validate_repo_url(
            "https://github.com/shyoo/taxreturn4all/releases/tag/v0.1.2"
        ));
        assert!(!validate_repo_url("https://evil.example/"));
    }

    #[test]
    fn select_asset_matches_platform_and_install_kind() {
        let assets = vec![
            GitHubAsset {
                name: "Tax-Return-4-All_0.1.2_x64-setup.exe".into(),
                browser_download_url: "https://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/Tax-Return-4-All_0.1.2_x64-setup.exe".into(),
                size: Some(10),
            },
            GitHubAsset {
                name: "Tax-Return-4-All_0.1.2_x64-portable.zip".into(),
                browser_download_url: "https://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/Tax-Return-4-All_0.1.2_x64-portable.zip".into(),
                size: Some(20),
            },
            GitHubAsset {
                name: "Tax-Return-4-All_0.1.2_aarch64.dmg".into(),
                browser_download_url: "https://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/Tax-Return-4-All_0.1.2_aarch64.dmg".into(),
                size: Some(30),
            },
            GitHubAsset {
                name: "Tax-Return-4-All_0.1.2_x64.dmg".into(),
                browser_download_url: "https://github.com/shyoo/taxreturn4all/releases/download/v0.1.2/Tax-Return-4-All_0.1.2_x64.dmg".into(),
                size: Some(40),
            },
        ];

        assert_eq!(
            select_asset_for_platform(&assets, InstallKind::PerUserNsis, "windows", "x86_64")
                .map(|a| a.name.as_str()),
            Some("Tax-Return-4-All_0.1.2_x64-setup.exe")
        );
        assert_eq!(
            select_asset_for_platform(&assets, InstallKind::SystemReadOnly, "windows", "x86_64")
                .map(|a| a.name.as_str()),
            Some("Tax-Return-4-All_0.1.2_x64-setup.exe")
        );
        assert_eq!(
            select_asset_for_platform(&assets, InstallKind::Portable, "windows", "x86_64")
                .map(|a| a.name.as_str()),
            Some("Tax-Return-4-All_0.1.2_x64-portable.zip")
        );
        assert_eq!(
            select_asset_for_platform(&assets, InstallKind::MacosApp, "macos", "aarch64")
                .map(|a| a.name.as_str()),
            Some("Tax-Return-4-All_0.1.2_aarch64.dmg")
        );
        assert_eq!(
            select_asset_for_platform(&assets, InstallKind::MacosApp, "macos", "x86_64")
                .map(|a| a.name.as_str()),
            Some("Tax-Return-4-All_0.1.2_x64.dmg")
        );
    }

    #[test]
    fn detect_install_kind_distinguishes_nsis_and_portable() {
        let dir = tempdir().unwrap();
        let exe = dir.path().join("taxreturn4all.exe");
        fs::write(&exe, b"exe").unwrap();
        assert_eq!(
            detect_install_kind_for_os(&exe, "windows"),
            InstallKind::Portable
        );

        fs::write(dir.path().join("uninstall.exe"), b"uninst").unwrap();
        assert_eq!(
            detect_install_kind_for_os(&exe, "windows"),
            InstallKind::PerUserNsis
        );
    }

    #[test]
    fn update_settings_round_trip_and_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("updater_settings.json");
        assert!(load_settings_from(&path).auto_check);

        save_settings_to(&path, &UpdateSettings { auto_check: false }).unwrap();
        assert!(!load_settings_from(&path).auto_check);
    }

    #[test]
    fn sha256_hex_matches_known_digest() {
        assert_eq!(
            sha256_hex(b"hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}

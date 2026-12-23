//! Subscription CLI adapters (`cli:claude`, `cli:codex`, `cli:agy`) for desktop targets.
//!
//! Dispatches strictly on declared [`ProviderCapabilities`] (`image_input` + `stream_prompts`)
//! rather than branching on adapter names, and strips host assistant credentials from the child
//! environment via [`spawn_env`].

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

use crate::AgentError;
use crate::providers::{
    AgentProgressEvent, AgentProgressKind, AgentProvider, ExtractOutcome, ExtractRequest,
    ImageInputMode, ModelOption, ProviderCapabilities, ProviderKind, ProviderMeta,
    StreamPromptsMode, build_extraction_prompt, parse_pasted_staged_intake,
};
use crate::settings::AgentSettings;

#[derive(Debug, Clone)]
struct CliSpec {
    id: &'static str,
    display_name: &'static str,
    default_command: &'static str,
    base_args: &'static [&'static str],
    model_flag: Option<&'static str>,
    image_flag: Option<&'static str>,
    workspace_dir_flag: Option<&'static str>,
    recommended_models: &'static [(&'static str, &'static str)],
    capabilities: ProviderCapabilities,
}

/// Declarative subscription CLI provider adapter.
pub struct CliAdapter {
    spec: CliSpec,
}

impl CliAdapter {
    pub const fn claude() -> Self {
        Self {
            spec: CliSpec {
                id: "cli:claude",
                display_name: "Claude Code CLI",
                default_command: "claude",
                base_args: &["-p", "--output-format", "text"],
                model_flag: Some("--model"),
                image_flag: None,
                workspace_dir_flag: None,
                recommended_models: &[
                    ("sonnet", "Claude Sonnet (Alias — latest)"),
                    ("opus", "Claude Opus (Alias — latest)"),
                    ("haiku", "Claude Haiku (Alias — fast)"),
                    ("claude-sonnet-5-5", "Claude Sonnet 5.5"),
                    ("claude-opus-5-5", "Claude Opus 5.5"),
                    ("claude-haiku-5-5", "Claude Haiku 5.5"),
                ],
                capabilities: ProviderCapabilities {
                    image_input: ImageInputMode::Inline,
                    stream_prompts: StreamPromptsMode::Conversation,
                    supports_json_schema: true,
                    supports_tools: false,
                },
            },
        }
    }

    pub const fn codex() -> Self {
        Self {
            spec: CliSpec {
                id: "cli:codex",
                display_name: "OpenAI Codex CLI",
                default_command: "codex",
                base_args: &["exec"],
                model_flag: Some("--model"),
                image_flag: Some("-i"),
                workspace_dir_flag: None,
                recommended_models: &[
                    ("gpt-6.1-sol", "GPT-6.1 Sol (Recommended)"),
                    ("gpt-6.1-terra", "GPT-6.1 Terra"),
                    ("gpt-6-astra", "GPT-6 Astra"),
                    ("gpt-6-sol", "GPT-6 Sol"),
                    ("gpt-6-luna", "GPT-6 Luna (Fast)"),
                    ("gpt-5.6-terra", "GPT-5.6 Terra"),
                ],
                capabilities: ProviderCapabilities {
                    image_input: ImageInputMode::SpawnFlag,
                    stream_prompts: StreamPromptsMode::Once,
                    supports_json_schema: false,
                    supports_tools: false,
                },
            },
        }
    }

    pub const fn agy() -> Self {
        Self {
            spec: CliSpec {
                id: "cli:agy",
                display_name: "Antigravity CLI (agy)",
                default_command: "agy",
                // `agy` runs in non-interactive print mode automatically when stdin is piped.
                // Passing `--print=` fails with "empty prompt" because `--print` requires a value.
                base_args: &["--disable-slash-commands", "--output-format", "text"],
                model_flag: Some("--model"),
                image_flag: None,
                workspace_dir_flag: Some("--add-dir"),
                recommended_models: &[
                    ("gemini-4-neon-high", "Gemini 4 Neon (High)"),
                    ("gemini-4-neon-medium", "Gemini 4 Neon (Medium)"),
                    ("gemini-4-carbon-high", "Gemini 4 Carbon (High)"),
                    ("gemini-4-carbon-medium", "Gemini 4 Carbon (Medium)"),
                    ("gemini-4-hydrogen-high", "Gemini 4 Hydrogen (High)"),
                    ("gemini-4-hydrogen-medium", "Gemini 4 Hydrogen (Medium)"),
                    ("gemini-pro-orchestrator-neon", "Orchestrator (Neon)"),
                    ("gemini-pro-orchestrator", "Orchestrator (Carbon)"),
                    ("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
                    ("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)"),
                    ("claude-sonnet-5-5-high", "Claude Sonnet 5.5 (High)"),
                    ("claude-sonnet-5-5-medium", "Claude Sonnet 5.5 (Medium)"),
                ],
                capabilities: ProviderCapabilities {
                    image_input: ImageInputMode::None,
                    stream_prompts: StreamPromptsMode::Conversation,
                    supports_json_schema: false,
                    supports_tools: false,
                },
            },
        }
    }
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const AGY_DISCOVERY_TTL: Duration = Duration::from_secs(3600);
const AGY_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);

type AgyCacheMap = HashMap<String, (Instant, Vec<ModelOption>)>;
static AGY_MODELS_CACHE: OnceLock<Mutex<AgyCacheMap>> = OnceLock::new();

/// Returns a sanitized child environment map removing `CLAUDE*`, `ANTHROPIC_*`, `OPENAI_*`,
/// `GEMINI_*`, `GOOGLE_API_KEY`, and `GOOGLE_GEMINI_BASE_URL`, and disabling `agy`'s
/// auto-updater so headless spawns never flash a Windows console window.
pub fn spawn_env() -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = std::env::vars()
        .filter(|(k, _)| {
            let upper = k.to_ascii_uppercase();
            !(upper.starts_with("CLAUDE")
                || upper.starts_with("ANTHROPIC_")
                || upper.starts_with("OPENAI_")
                || upper.starts_with("GEMINI_")
                || upper == "GOOGLE_API_KEY"
                || upper == "GOOGLE_GEMINI_BASE_URL")
        })
        .collect();
    env.insert("AGY_CLI_DISABLE_AUTO_UPDATE".into(), "true".into());
    env
}

fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Resolves the `agy` executable path from `override_cmd`, `PATH`, or standard install paths.
pub fn resolve_agy_command(override_cmd: Option<&str>) -> String {
    if let Some(cmd) = override_cmd.map(str::trim).filter(|s| !s.is_empty()) {
        return cmd.to_string();
    }

    #[cfg(windows)]
    let path_names = ["agy.exe", "agy.cmd", "agy.bat", "agy"];
    #[cfg(not(windows))]
    let path_names = ["agy"];

    if let Some(found) = find_in_path(&path_names) {
        return found.display().to_string();
    }

    let mut fallbacks = Vec::new();
    if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
        let base = PathBuf::from(local_app_data).join("agy").join("bin");
        fallbacks.push(base.join("agy.exe"));
        fallbacks.push(base.join("agy"));
    }
    if let Some(home) = user_home_dir() {
        fallbacks.push(home.join(".agy").join("bin").join("agy.exe"));
        fallbacks.push(home.join(".agy").join("bin").join("agy"));
        fallbacks.push(home.join(".local").join("bin").join("agy"));
    }
    fallbacks.push(PathBuf::from("/opt/homebrew/bin/agy"));
    fallbacks.push(PathBuf::from("/usr/local/bin/agy"));

    for path in fallbacks {
        if path.is_file() {
            return path.display().to_string();
        }
    }

    "agy".to_string()
}

/// Resolves the command binary path/name from `settings.cli_binary_override` or `default_command`.
pub fn resolve_cli_command(
    default_command: &str,
    settings: &AgentSettings,
) -> Result<String, AgentError> {
    if default_command == "agy" {
        return Ok(resolve_agy_command(settings.cli_binary_override.as_deref()));
    }
    if let Some(override_cmd) = settings
        .cli_binary_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(override_cmd.to_string());
    }
    Ok(default_command.to_string())
}

/// Parses `agy models` stdout (`<id>\t<Display Label>`) into deduplicated [`ModelOption`]s.
pub fn parse_agy_models_output(stdout: &str) -> Vec<ModelOption> {
    let mut models = Vec::new();
    let mut seen = HashSet::new();

    for raw in stdout.lines() {
        let line = raw.trim_end_matches('\r');
        let Some((raw_id, raw_label)) = line.split_once('\t') else {
            continue;
        };
        let id = raw_id.trim();
        let label = raw_label.trim();
        if id.is_empty() {
            continue;
        }
        let mut chars = id.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        if !first.is_ascii_alphanumeric()
            || !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        {
            continue;
        }
        if !seen.insert(id.to_string()) {
            continue;
        }
        let display = if label.is_empty() { id } else { label };
        models.push(ModelOption::new(id, display));
    }

    models
}

/// Parses Codex CLI's `models_cache.json`, returning visible (`visibility == "list"`) models.
pub fn parse_codex_models_cache(json: &str) -> Vec<ModelOption> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(items) = val.get("models").and_then(|m| m.as_array()) else {
        return Vec::new();
    };

    let mut models = Vec::new();
    let mut seen = HashSet::new();
    for item in items {
        let visibility = item.get("visibility").and_then(|v| v.as_str());
        if visibility != Some("list") {
            continue;
        }
        let Some(slug) = item
            .get("slug")
            .and_then(|s| s.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if !seen.insert(slug.to_string()) {
            continue;
        }
        let display = item
            .get("display_name")
            .and_then(|d| d.as_str())
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .unwrap_or(slug);
        models.push(ModelOption::new(slug, display));
    }

    models
}

/// Queries the installed `agy` CLI (`agy models`, cached for 1 hour) without spending any turn.
pub fn discover_agy_models(
    override_cmd: Option<&str>,
    force_refresh: bool,
) -> Option<Vec<ModelOption>> {
    let cmd_str = resolve_agy_command(override_cmd);
    let cache = AGY_MODELS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let stale_fallback = if let Ok(guard) = cache.lock() {
        if let Some((at, models)) = guard.get(&cmd_str) {
            if !force_refresh && at.elapsed() < AGY_DISCOVERY_TTL {
                return Some(models.clone());
            }
            Some(models.clone())
        } else {
            None
        }
    } else {
        None
    };

    let mut cmd = Command::new(&cmd_str);
    cmd.arg("models")
        .env_clear()
        .envs(spawn_env())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let Ok(mut child) = cmd.spawn() else {
        return stale_fallback;
    };

    let stdout_handle = child.stdout.take().map(|mut out| {
        std::thread::spawn(move || {
            let mut buf = String::new();
            let _ = out.read_to_string(&mut buf);
            buf
        })
    });
    let stderr_handle = child.stderr.take().map(|mut err| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = err.read_to_end(&mut buf);
        })
    });

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if started.elapsed() < AGY_DISCOVERY_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };

    let stdout = stdout_handle
        .and_then(|h| h.join().ok())
        .unwrap_or_default();
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }

    let Some(exit_status) = status else {
        return stale_fallback;
    };
    if !exit_status.success() {
        return stale_fallback;
    }

    let models = parse_agy_models_output(&stdout);
    if models.is_empty() {
        return stale_fallback;
    }

    if let Ok(mut guard) = cache.lock() {
        guard.insert(cmd_str, (Instant::now(), models.clone()));
    }
    Some(models)
}

/// Reads visible models from Codex CLI's `$CODEX_HOME/models_cache.json` (or `~/.codex`).
pub fn discover_codex_models(codex_home_override: Option<&Path>) -> Option<Vec<ModelOption>> {
    let codex_dir = codex_home_override
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("CODEX_HOME")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| user_home_dir().map(|h| h.join(".codex")))?;

    let cache_path = codex_dir.join("models_cache.json");
    let raw = fs::read_to_string(cache_path).ok()?;
    let models = parse_codex_models_cache(&raw);
    if models.is_empty() {
        None
    } else {
        Some(models)
    }
}

/// Discovers live models for subscription CLI providers when available on the local machine.
pub fn discover_live_models(
    provider_id: &str,
    settings: Option<&AgentSettings>,
    force_refresh: bool,
) -> Option<Vec<ModelOption>> {
    match provider_id {
        "cli:agy" => {
            let override_cmd = settings
                .filter(|s| s.provider_id == "cli:agy")
                .and_then(|s| s.cli_binary_override.as_deref());
            discover_agy_models(override_cmd, force_refresh)
        }
        "cli:codex" => discover_codex_models(None),
        _ => None,
    }
}

/// Declarative command parameters passed to [`build_cli_invocation`].
#[derive(Debug, Clone, Copy)]
pub struct CliCommandSpec<'a> {
    pub provider_id: &'a str,
    pub command: &'a str,
    pub base_args: &'a [&'a str],
    pub model_flag: Option<&'a str>,
    pub image_flag: Option<&'a str>,
    pub workspace_dir_flag: Option<&'a str>,
}

/// Planned invocation assembled solely from [`ProviderCapabilities`] and declarative flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliInvocationPlan {
    pub command: String,
    pub args: Vec<String>,
    pub stdin_payload: String,
    pub temp_files: Vec<PathBuf>,
    pub temp_dirs: Vec<PathBuf>,
}

fn is_pdf_attachment(filename: &str, mime_type: &str) -> bool {
    mime_type.eq_ignore_ascii_case("application/pdf")
        || filename.to_ascii_lowercase().ends_with(".pdf")
}

fn safe_temp_filename(filename: &str, idx: usize, default_ext: &str) -> String {
    let ext = filename
        .rsplit_once('.')
        .map(|(_, e)| e)
        .filter(|e| !e.is_empty() && e.len() <= 10 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or(default_ext);
    format!("attachment-{idx}.{ext}")
}

/// Builds argv and stdin payload purely from `caps` and `spec` (no provider-ID branching).
pub fn build_cli_invocation(
    spec: &CliCommandSpec<'_>,
    caps: &ProviderCapabilities,
    req: &ExtractRequest,
    model: &str,
    scratch_dir: &Path,
) -> Result<CliInvocationPlan, AgentError> {
    let mut args: Vec<String> = spec.base_args.iter().map(|s| (*s).to_string()).collect();
    if let Some(flag) = spec.model_flag
        && !model.trim().is_empty()
    {
        args.push(flag.to_string());
        args.push(model.trim().to_string());
    }

    let mut prompt = build_extraction_prompt(req, spec.provider_id);
    let mut temp_files = Vec::new();
    let mut temp_dirs = Vec::new();
    let mut run_workspace_dir: Option<PathBuf> = None;

    let mut stage_in_workspace = |filename: &str,
                                  idx: usize,
                                  default_ext: &str,
                                  bytes: &[u8],
                                  args: &mut Vec<String>,
                                  temp_dirs: &mut Vec<PathBuf>|
     -> Result<Option<PathBuf>, AgentError> {
        let Some(dir_flag) = spec.workspace_dir_flag else {
            return Ok(None);
        };
        let dir = match &run_workspace_dir {
            Some(existing) => existing.clone(),
            None => {
                let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
                let created = scratch_dir.join(format!("t4a-cli-run-{}-{seq}", std::process::id()));
                fs::create_dir_all(&created).map_err(|e| AgentError::Io(e.to_string()))?;
                args.push(dir_flag.to_string());
                args.push(created.display().to_string());
                temp_dirs.push(created.clone());
                run_workspace_dir = Some(created.clone());
                created
            }
        };
        let path = dir.join(safe_temp_filename(filename, idx, default_ext));
        fs::write(&path, bytes).map_err(|e| AgentError::Io(e.to_string()))?;
        Ok(Some(path))
    };

    for (idx, att) in req.attachments.iter().enumerate() {
        if att.mime_type.starts_with("text/")
            && let Ok(txt) = std::str::from_utf8(&att.bytes)
        {
            let masked = req.pseudonymizer.mask(txt);
            prompt.push_str(&format!("\n\nAttachment {}:\n{}", att.filename, masked));
            continue;
        }
        if is_pdf_attachment(&att.filename, &att.mime_type) {
            if let Ok(pdf_text) = t4a_import::extract_pdf_plain_text(&att.bytes)
                && !pdf_text.trim().is_empty()
            {
                let masked = req.pseudonymizer.mask(&pdf_text);
                prompt.push_str(&format!(
                    "\n\nAttachment {} (extracted PDF text):\n{}",
                    att.filename, masked
                ));
                continue;
            }
            if let Some(staged_path) = stage_in_workspace(
                &att.filename,
                idx,
                "pdf",
                &att.bytes,
                &mut args,
                &mut temp_dirs,
            )? {
                prompt.push_str(&format!(
                    "\n\nAttached PDF file ({}) saved locally at: {}\nRead this file with your file-reading tool before producing the JSON.",
                    att.filename,
                    staged_path.display()
                ));
            }
            continue;
        }
        if att.mime_type.starts_with("image/") {
            match caps.image_input {
                ImageInputMode::Inline => {
                    let b64 = STANDARD.encode(&att.bytes);
                    prompt.push_str(&format!(
                        "\n\n[Image Attachment {}: data:{};base64,{}]",
                        att.filename, att.mime_type, b64
                    ));
                }
                ImageInputMode::SpawnFlag => {
                    if let Some(flag) = spec.image_flag {
                        fs::create_dir_all(scratch_dir)
                            .map_err(|e| AgentError::Io(e.to_string()))?;
                        let ext = att
                            .filename
                            .rsplit_once('.')
                            .map(|(_, e)| e)
                            .unwrap_or("png");
                        let img_path = scratch_dir
                            .join(format!("t4a-cli-img-{}-{idx}.{ext}", std::process::id()));
                        fs::write(&img_path, &att.bytes)
                            .map_err(|e| AgentError::Io(e.to_string()))?;
                        args.push(flag.to_string());
                        args.push(img_path.display().to_string());
                        temp_files.push(img_path);
                    }
                }
                ImageInputMode::None => {
                    if let Some(staged_path) = stage_in_workspace(
                        &att.filename,
                        idx,
                        "png",
                        &att.bytes,
                        &mut args,
                        &mut temp_dirs,
                    )? {
                        prompt.push_str(&format!(
                            "\n\nAttached image file ({}) saved locally at: {}\nInspect this image with your file-reading tool before producing the JSON.",
                            att.filename,
                            staged_path.display()
                        ));
                    }
                }
            }
        }
    }

    let stdin_payload = match caps.stream_prompts {
        StreamPromptsMode::Conversation | StreamPromptsMode::Once => prompt,
    };

    Ok(CliInvocationPlan {
        command: spec.command.to_string(),
        args,
        stdin_payload,
        temp_files,
        temp_dirs,
    })
}

fn cleanup_plan_temps(plan: &CliInvocationPlan) {
    for f in &plan.temp_files {
        let _ = fs::remove_file(f);
    }
    for d in &plan.temp_dirs {
        let _ = fs::remove_dir_all(d);
    }
}

pub fn execute_cli_plan(plan: &CliInvocationPlan) -> Result<String, AgentError> {
    execute_cli_plan_with_progress(plan, &|_| {})
}

pub fn execute_cli_plan_with_progress(
    plan: &CliInvocationPlan,
    on_progress: &(dyn Fn(AgentProgressEvent) + Send + Sync),
) -> Result<String, AgentError> {
    let env = spawn_env();
    let mut cmd = Command::new(&plan.command);
    cmd.args(&plan.args)
        .env_clear()
        .envs(env)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let mut child = cmd.spawn().map_err(|e| {
        cleanup_plan_temps(plan);
        AgentError::Provider(format!("failed to spawn CLI {:?}: {e}", plan.command))
    })?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(plan.stdin_payload.as_bytes());
    }

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    let (stdout, stderr) = std::thread::scope(|s| {
        let out_handle = s.spawn(move || {
            let mut acc = String::new();
            if let Some(out) = stdout_pipe {
                let reader = BufReader::new(out);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        on_progress(AgentProgressEvent::new(
                            AgentProgressKind::Output,
                            "cli_stdout",
                            trimmed.chars().take(240).collect::<String>(),
                        ));
                    }
                    acc.push_str(&line);
                    acc.push('\n');
                }
            }
            acc
        });

        let err_handle = s.spawn(move || {
            let mut acc = String::new();
            if let Some(err) = stderr_pipe {
                let reader = BufReader::new(err);
                for line in reader.lines().map_while(Result::ok) {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        on_progress(AgentProgressEvent::new(
                            AgentProgressKind::Thinking,
                            "cli_stderr",
                            trimmed.chars().take(240).collect::<String>(),
                        ));
                    }
                    acc.push_str(&line);
                    acc.push('\n');
                }
            }
            acc
        });

        let out_str = out_handle.join().unwrap_or_default();
        let err_str = err_handle.join().unwrap_or_default();
        (out_str, err_str)
    });

    let status = child.wait().map_err(|e| {
        cleanup_plan_temps(plan);
        AgentError::Provider(format!("CLI {:?} wait failed: {e}", plan.command))
    })?;

    cleanup_plan_temps(plan);

    if !status.success() {
        let fallback = if stderr.trim().is_empty() {
            stdout.as_str()
        } else {
            stderr.as_str()
        };
        let snippet: String = fallback.trim().chars().take(240).collect();
        return Err(AgentError::Provider(format!(
            "CLI {:?} exited with {}: {}",
            plan.command, status, snippet
        )));
    }

    Ok(stdout)
}

impl AgentProvider for CliAdapter {
    fn meta(&self) -> ProviderMeta {
        ProviderMeta {
            id: self.spec.id.to_string(),
            display_name: self.spec.display_name.to_string(),
            kind: ProviderKind::CliSubscription,
            default_model: String::new(),
            recommended_models: self
                .spec
                .recommended_models
                .iter()
                .map(|(id, label)| ModelOption::new(*id, *label))
                .collect(),
            requires_api_key: false,
            supports_base_url: false,
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        self.spec.capabilities.clone()
    }

    fn extract_staged(
        &self,
        req: &ExtractRequest,
        settings: &AgentSettings,
    ) -> Result<ExtractOutcome, AgentError> {
        self.extract_staged_with_progress(req, settings, &|_| {})
    }

    fn extract_staged_with_progress(
        &self,
        req: &ExtractRequest,
        settings: &AgentSettings,
        on_progress: &(dyn Fn(AgentProgressEvent) + Send + Sync),
    ) -> Result<ExtractOutcome, AgentError> {
        let file_names: Vec<&str> = req
            .attachments
            .iter()
            .map(|a| a.filename.as_str())
            .collect();
        let att_summary = if file_names.is_empty() {
            "Preparing extraction prompt (no files attached)…".to_string()
        } else {
            format!(
                "Preparing {} attachment(s): {}…",
                file_names.len(),
                file_names.join(", ")
            )
        };
        on_progress(AgentProgressEvent::new(
            AgentProgressKind::Status,
            "prepare",
            att_summary,
        ));

        let cmd = resolve_cli_command(self.spec.default_command, settings)?;
        let scratch = std::env::temp_dir().join("taxreturn4all-cli-scratch");
        let plan = build_cli_invocation(
            &CliCommandSpec {
                provider_id: self.spec.id,
                command: &cmd,
                base_args: self.spec.base_args,
                model_flag: self.spec.model_flag,
                image_flag: self.spec.image_flag,
                workspace_dir_flag: self.spec.workspace_dir_flag,
            },
            &self.spec.capabilities,
            req,
            &settings.model,
            &scratch,
        )?;

        if !plan.temp_dirs.is_empty() || !plan.temp_files.is_empty() {
            on_progress(AgentProgressEvent::new(
                AgentProgressKind::Status,
                "prepare",
                "Staged binary PDF/image attachment in temporary workspace for CLI inspection.",
            ));
        } else if !req.attachments.is_empty() {
            on_progress(AgentProgressEvent::new(
                AgentProgressKind::Status,
                "prepare",
                format!(
                    "Extracted text locally ({} prompt chars, PII masking: {}).",
                    plan.stdin_payload.len(),
                    if settings.pseudonymize_pii {
                        "ON"
                    } else {
                        "OFF"
                    }
                ),
            ));
        }

        let model_label = if settings.model.trim().is_empty() {
            "default".to_string()
        } else {
            settings.model.trim().to_string()
        };
        on_progress(AgentProgressEvent::new(
            AgentProgressKind::Thinking,
            "invoke",
            format!(
                "Running {} (model: {}) — waiting for agent response…",
                self.spec.display_name, model_label
            ),
        ));

        let stdout = match execute_cli_plan_with_progress(&plan, &|mut ev| {
            ev.message = req.pseudonymizer.mask(&ev.message);
            on_progress(ev);
        }) {
            Ok(out) => out,
            Err(err) => {
                on_progress(AgentProgressEvent::new(
                    AgentProgressKind::Error,
                    "error",
                    err.to_string(),
                ));
                return Err(err);
            }
        };

        on_progress(
            AgentProgressEvent::new(
                AgentProgressKind::Status,
                "parse",
                format!(
                    "Received {} chars from {} — parsing extracted JSON draft…",
                    stdout.trim().len(),
                    self.spec.display_name
                ),
            )
            .with_detail(stdout.clone()),
        );

        let intake = match parse_pasted_staged_intake(&stdout) {
            Ok(parsed) => parsed,
            Err(err) => {
                on_progress(
                    AgentProgressEvent::new(AgentProgressKind::Error, "parse", err.to_string())
                        .with_detail(stdout),
                );
                return Err(err);
            }
        };

        let box_count: usize = intake.documents.iter().map(|d| d.boxes.len()).sum();
        on_progress(AgentProgressEvent::new(
            AgentProgressKind::Completed,
            "done",
            format!(
                "Extracted {} document(s) ({} boxes) and {} fact(s). Ready for review.",
                intake.documents.len(),
                box_count,
                intake.facts.len()
            ),
        ));

        Ok(ExtractOutcome::Staged {
            intake,
            raw_text: stdout,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::Pseudonymizer;
    use crate::providers::ExtractAttachment;

    #[test]
    fn spawn_env_strips_vendor_secret_prefixes() {
        let env = spawn_env();
        for key in env.keys() {
            let up = key.to_ascii_uppercase();
            assert!(!up.starts_with("CLAUDE"));
            assert!(!up.starts_with("ANTHROPIC_"));
            assert!(!up.starts_with("OPENAI_"));
            assert!(!up.starts_with("GEMINI_"));
            assert_ne!(up, "GOOGLE_API_KEY");
            assert_ne!(up, "GOOGLE_GEMINI_BASE_URL");
        }
        assert_eq!(
            env.get("AGY_CLI_DISABLE_AUTO_UPDATE").map(String::as_str),
            Some("true")
        );
    }

    #[test]
    fn parses_agy_models_output_skipping_banner_and_duplicates() {
        let sample = "\
Fetching available models...
gemini-4-neon-high\tGemini 4 Neon (High)
gemini-4-neon-high\tGemini 4 Neon (High)
gemini-pro-orchestrator-neon\tOrchestrator (Neon)
claude-opus-5-5-medium\tClaude Opus 5.5 (Medium)
bad id with spaces\tIgnored
\tMissing id
";
        let parsed = parse_agy_models_output(sample);
        assert_eq!(
            parsed,
            vec![
                ModelOption::new("gemini-4-neon-high", "Gemini 4 Neon (High)"),
                ModelOption::new("gemini-pro-orchestrator-neon", "Orchestrator (Neon)"),
                ModelOption::new("claude-opus-5-5-medium", "Claude Opus 5.5 (Medium)"),
            ]
        );
    }

    #[test]
    fn parses_codex_models_cache_filtering_hidden_and_invalid() {
        let cache = r#"{
            "models": [
                { "slug": "gpt-6.1-sol", "display_name": "GPT-6.1 Sol", "visibility": "list" },
                { "slug": "gpt-reserve", "display_name": "Reserve", "visibility": "hide" },
                { "slug": "gpt-6-luna", "visibility": "list" },
                { "slug": "gpt-6.1-sol", "display_name": "Duplicate", "visibility": "list" }
            ]
        }"#;
        assert_eq!(
            parse_codex_models_cache(cache),
            vec![
                ModelOption::new("gpt-6.1-sol", "GPT-6.1 Sol"),
                ModelOption::new("gpt-6-luna", "gpt-6-luna"),
            ]
        );
        assert!(parse_codex_models_cache("not-json").is_empty());
        assert!(parse_codex_models_cache(r#"{"models":[]}"#).is_empty());
    }

    #[test]
    fn capability_driven_plan_respects_image_input_modes() {
        let req = ExtractRequest {
            tax_year: 2025,
            prompt_note: None,
            attachments: vec![ExtractAttachment {
                filename: "w2.png".into(),
                mime_type: "image/png".into(),
                bytes: vec![1, 2, 3, 4],
            }],
            pseudonymizer: Pseudonymizer::default(),
        };
        let scratch = std::env::temp_dir().join("t4a-cli-plan-test");

        let codex = CliAdapter::codex();
        let codex_plan = build_cli_invocation(
            &CliCommandSpec {
                provider_id: "cli:codex",
                command: "codex",
                base_args: codex.spec.base_args,
                model_flag: codex.spec.model_flag,
                image_flag: codex.spec.image_flag,
                workspace_dir_flag: codex.spec.workspace_dir_flag,
            },
            &codex.capabilities(),
            &req,
            "",
            &scratch,
        )
        .unwrap();
        assert!(codex_plan.args.contains(&"-i".to_string()));
        assert_eq!(codex_plan.temp_files.len(), 1);
        cleanup_plan_temps(&codex_plan);

        let agy = CliAdapter::agy();
        let agy_plan = build_cli_invocation(
            &CliCommandSpec {
                provider_id: "cli:agy",
                command: "agy",
                base_args: agy.spec.base_args,
                model_flag: agy.spec.model_flag,
                image_flag: agy.spec.image_flag,
                workspace_dir_flag: agy.spec.workspace_dir_flag,
            },
            &agy.capabilities(),
            &req,
            "",
            &scratch,
        )
        .unwrap();
        assert!(
            !agy_plan.args.iter().any(|a| a.starts_with("--print")),
            "agy must not pass empty --print= when piping prompt via stdin: {:?}",
            agy_plan.args
        );
        assert!(
            agy_plan
                .args
                .contains(&"--disable-slash-commands".to_string())
        );
        assert!(agy_plan.args.contains(&"--output-format".to_string()));
        assert!(agy_plan.args.contains(&"--add-dir".to_string()));
        assert!(!agy_plan.stdin_payload.contains("data:image/png;base64"));
        assert!(agy_plan.stdin_payload.contains("attachment-0.png"));
        assert_eq!(agy_plan.temp_dirs.len(), 1);
        assert!(agy_plan.temp_dirs[0].join("attachment-0.png").exists());
        cleanup_plan_temps(&agy_plan);
        assert!(!agy_plan.temp_dirs[0].exists());

        let claude = CliAdapter::claude();
        let claude_plan = build_cli_invocation(
            &CliCommandSpec {
                provider_id: "cli:claude",
                command: "claude",
                base_args: claude.spec.base_args,
                model_flag: claude.spec.model_flag,
                image_flag: claude.spec.image_flag,
                workspace_dir_flag: claude.spec.workspace_dir_flag,
            },
            &claude.capabilities(),
            &req,
            "",
            &scratch,
        )
        .unwrap();
        assert!(claude_plan.stdin_payload.contains("data:image/png;base64"));
    }

    fn build_minimal_text_pdf(lines: &[&str]) -> Vec<u8> {
        use lopdf::content::{Content, Operation};
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![72.into(), 720.into()]),
        ];
        for (i, line) in lines.iter().enumerate() {
            if i > 0 {
                ops.push(Operation::new("Td", vec![0.into(), (-16).into()]));
            }
            ops.push(Operation::new("Tj", vec![Object::string_literal(*line)]));
        }
        ops.push(Operation::new("ET", vec![]));
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            Content { operations: ops }.encode().unwrap(),
        ));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn agy_extracts_and_masks_text_pdf_and_stages_scanned_pdf_fallback() {
        let scratch = std::env::temp_dir().join("t4a-cli-pdf-test");
        let agy = CliAdapter::agy();
        let spec = CliCommandSpec {
            provider_id: "cli:agy",
            command: "agy",
            base_args: agy.spec.base_args,
            model_flag: agy.spec.model_flag,
            image_flag: agy.spec.image_flag,
            workspace_dir_flag: agy.spec.workspace_dir_flag,
        };

        // 1. Text-based W-2 PDF: extracted locally and PII-masked before sending on stdin.
        let pdf_bytes = build_minimal_text_pdf(&[
            "Form W-2 Wage and Tax Statement 2025",
            "Employee SSN 900-00-0000", // pii-ok: synthetic test SSN
            "Box 1 Wages, tips, other compensation: 95000.00",
            "Box 2 Federal income tax withheld: 14200.00",
        ]);
        let req = ExtractRequest {
            tax_year: 2025,
            prompt_note: None,
            attachments: vec![ExtractAttachment {
                filename: "synthetic-w2.pdf".into(),
                mime_type: "application/pdf".into(),
                bytes: pdf_bytes,
            }],
            pseudonymizer: Pseudonymizer::default(),
        };
        let plan = build_cli_invocation(&spec, &agy.capabilities(), &req, "", &scratch).unwrap();
        assert!(plan.stdin_payload.contains("95000.00"));
        assert!(plan.stdin_payload.contains("14200.00"));
        assert!(
            !plan.stdin_payload.contains("900-00-0000"), // pii-ok: negative assertion against synthetic SSN
            "unexpected unmasked SSN in payload:\n{}",
            plan.stdin_payload
        );
        assert!(plan.temp_dirs.is_empty());

        // 2. Scanned/unextractable PDF: falls back to staging in a workspace dir passed via --add-dir.
        let scanned_req = ExtractRequest {
            tax_year: 2025,
            prompt_note: None,
            attachments: vec![ExtractAttachment {
                filename: "scanned-w2.pdf".into(),
                mime_type: "application/pdf".into(),
                bytes: b"%PDF-1.4\n% binary-only placeholder".to_vec(),
            }],
            pseudonymizer: Pseudonymizer::default(),
        };
        let scanned_plan =
            build_cli_invocation(&spec, &agy.capabilities(), &scanned_req, "", &scratch).unwrap();
        assert!(scanned_plan.args.contains(&"--add-dir".to_string()));
        assert_eq!(scanned_plan.temp_dirs.len(), 1);
        assert!(scanned_plan.temp_dirs[0].join("attachment-0.pdf").exists());
        assert!(scanned_plan.stdin_payload.contains("attachment-0.pdf"));
        cleanup_plan_temps(&scanned_plan);
        assert!(!scanned_plan.temp_dirs[0].exists());
    }
}

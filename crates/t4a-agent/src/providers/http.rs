//! Direct HTTP API providers (`openai`, `anthropic`, `gemini`, `openai_compatible`) using
//! `ureq` 3 with `rustls` (180s timeout, zero key leakage).

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Map, Value, json};

use crate::AgentError;
use crate::providers::{
    AgentProgressEvent, AgentProgressKind, AgentProvider, ExtractAttachment, ExtractOutcome,
    ExtractRequest, ImageInputMode, ModelOption, ProviderCapabilities, ProviderKind, ProviderMeta,
    StreamPromptsMode, build_extraction_prompt, parse_pasted_staged_intake, redact_secret,
};
use crate::settings::AgentSettings;
use crate::staged::intake_json_schema;

pub const HTTP_TIMEOUT_SECS: u64 = 180;
pub const OPENAI_DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpBackend {
    OpenAi,
    Anthropic,
    Gemini,
    OpenAiCompatible,
}

pub struct HttpProvider {
    backend: HttpBackend,
}

impl HttpProvider {
    pub const fn openai() -> Self {
        Self {
            backend: HttpBackend::OpenAi,
        }
    }

    pub const fn anthropic() -> Self {
        Self {
            backend: HttpBackend::Anthropic,
        }
    }

    pub const fn gemini() -> Self {
        Self {
            backend: HttpBackend::Gemini,
        }
    }

    pub const fn openai_compatible() -> Self {
        Self {
            backend: HttpBackend::OpenAiCompatible,
        }
    }

    fn id_str(&self) -> &'static str {
        match self.backend {
            HttpBackend::OpenAi => "openai",
            HttpBackend::Anthropic => "anthropic",
            HttpBackend::Gemini => "gemini",
            HttpBackend::OpenAiCompatible => "openai_compatible",
        }
    }

    fn default_model(&self) -> &'static str {
        match self.backend {
            HttpBackend::OpenAi => "gpt-4.1",
            HttpBackend::Anthropic => "claude-sonnet-4-5",
            HttpBackend::Gemini => "gemini-2.5-flash",
            HttpBackend::OpenAiCompatible => "",
        }
    }

    fn recommended_models(&self) -> Vec<ModelOption> {
        match self.backend {
            HttpBackend::OpenAi => vec![
                ModelOption::new("gpt-4.1", "GPT-4.1 (Recommended)"),
                ModelOption::new("gpt-4.1-mini", "GPT-4.1 Mini (Fast & low cost)"),
                ModelOption::new("gpt-4o", "GPT-4o (Vision & multimodal)"),
                ModelOption::new("o4-mini", "o4-mini (Reasoning)"),
            ],
            HttpBackend::Anthropic => vec![
                ModelOption::new("claude-sonnet-4-5", "Claude Sonnet 4.5 (Recommended)"),
                ModelOption::new("claude-opus-4-5", "Claude Opus 4.5 (Most capable)"),
                ModelOption::new("claude-haiku-4-5", "Claude Haiku 4.5 (Fast & low cost)"),
            ],
            HttpBackend::Gemini => vec![
                ModelOption::new("gemini-2.5-flash", "Gemini 2.5 Flash (Recommended)"),
                ModelOption::new("gemini-2.5-pro", "Gemini 2.5 Pro (Most capable)"),
                ModelOption::new("gemini-2.0-flash", "Gemini 2.0 Flash"),
            ],
            HttpBackend::OpenAiCompatible => vec![
                ModelOption::new("llama3.2-vision", "Llama 3.2 Vision (Ollama)"),
                ModelOption::new("qwen2.5vl", "Qwen 2.5 VL (Ollama)"),
                ModelOption::new("gemma3", "Gemma 3 (Ollama)"),
                ModelOption::new("gpt-4o", "gpt-4o (Proxy / LiteLLM)"),
            ],
        }
    }
}

/// Resolves the OpenAI-format base URL.
///
/// ONLY `openai_compatible` honors `settings.base_url`; an `openai` API key is never sent to
/// a user-supplied server address.
pub fn effective_openai_base_url(
    provider_id: &str,
    settings: &AgentSettings,
) -> Result<String, AgentError> {
    if provider_id == "openai_compatible" {
        let url = settings
            .base_url
            .as_deref()
            .map(str::trim)
            .map(|s| s.trim_end_matches('/'))
            .unwrap_or("");
        if url.is_empty() {
            return Err(AgentError::Provider(
                "Set base_url for the openai_compatible provider first.".into(),
            ));
        }
        return Ok(url.to_string());
    }
    Ok(OPENAI_DEFAULT_BASE_URL.to_string())
}

/// Recursively removes `"additionalProperties"` and `"default"` keys rejected by Gemini's
/// `responseSchema` / `parameters` validator.
pub fn sanitize_gemini_schema(schema: &Value) -> Value {
    match schema {
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, v) in map {
                if k == "additionalProperties" || k == "default" {
                    continue;
                }
                out.insert(k.clone(), sanitize_gemini_schema(v));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(sanitize_gemini_schema).collect()),
        other => other.clone(),
    }
}

fn build_ureq_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(HTTP_TIMEOUT_SECS)))
        .http_status_as_error(false)
        .build();
    config.into()
}

fn post_json(
    url: &str,
    headers: &[(&str, &str)],
    payload: &Value,
    secret_to_redact: Option<&str>,
    provider_label: &str,
) -> Result<Value, AgentError> {
    let agent = build_ureq_agent();
    let mut req = agent.post(url).header("content-type", "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }

    let payload_str = serde_json::to_string(payload).map_err(|e| {
        let raw = format!("{provider_label} failed to encode JSON request: {e}");
        AgentError::Provider(redact_secret(&raw, secret_to_redact))
    })?;

    let mut resp = req.send(payload_str.as_str()).map_err(|e| {
        let raw = format!("{provider_label} request failed: {e}");
        AgentError::Provider(redact_secret(&raw, secret_to_redact))
    })?;

    let status = resp.status().as_u16();
    let body = resp.body_mut().read_to_string().unwrap_or_default();

    if status >= 400 {
        let msg = extract_http_error_message(status, &body, provider_label);
        return Err(AgentError::Provider(redact_secret(&msg, secret_to_redact)));
    }

    serde_json::from_str(&body).map_err(|e| {
        let raw = format!("{provider_label} returned invalid JSON: {e}");
        AgentError::Provider(redact_secret(&raw, secret_to_redact))
    })
}

fn extract_http_error_message(status: u16, body: &str, provider_label: &str) -> String {
    if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(body) {
        if let Some(Value::Object(err)) = map.get("error")
            && let Some(Value::String(msg)) = err.get("message")
        {
            return format!("{provider_label} HTTP {status}: {msg}");
        }
        if let Some(Value::String(msg)) = map.get("message") {
            return format!("{provider_label} HTTP {status}: {msg}");
        }
    }
    let clean: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let snippet: String = clean.chars().take(180).collect();
    if snippet.is_empty() {
        format!("{provider_label} HTTP {status}")
    } else {
        format!("{provider_label} HTTP {status}: {snippet}")
    }
}

fn attachment_text_preview(att: &ExtractAttachment) -> Option<String> {
    if att.mime_type.starts_with("text/")
        || att.filename.to_ascii_lowercase().ends_with(".csv")
        || att.filename.to_ascii_lowercase().ends_with(".txt")
    {
        return std::str::from_utf8(&att.bytes).ok().map(ToOwned::to_owned);
    }
    None
}

impl AgentProvider for HttpProvider {
    fn meta(&self) -> ProviderMeta {
        match self.backend {
            HttpBackend::OpenAi => ProviderMeta {
                id: "openai".into(),
                display_name: "OpenAI API".into(),
                kind: ProviderKind::HttpApi,
                default_model: self.default_model().into(),
                recommended_models: self.recommended_models(),
                requires_api_key: true,
                supports_base_url: false,
            },
            HttpBackend::Anthropic => ProviderMeta {
                id: "anthropic".into(),
                display_name: "Anthropic API".into(),
                kind: ProviderKind::HttpApi,
                default_model: self.default_model().into(),
                recommended_models: self.recommended_models(),
                requires_api_key: true,
                supports_base_url: false,
            },
            HttpBackend::Gemini => ProviderMeta {
                id: "gemini".into(),
                display_name: "Google Gemini API".into(),
                kind: ProviderKind::HttpApi,
                default_model: self.default_model().into(),
                recommended_models: self.recommended_models(),
                requires_api_key: true,
                supports_base_url: false,
            },
            HttpBackend::OpenAiCompatible => ProviderMeta {
                id: "openai_compatible".into(),
                display_name: "OpenAI-Compatible Server".into(),
                kind: ProviderKind::HttpApi,
                default_model: self.default_model().into(),
                recommended_models: self.recommended_models(),
                requires_api_key: false,
                supports_base_url: true,
            },
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            image_input: ImageInputMode::Inline,
            stream_prompts: StreamPromptsMode::Once,
            supports_json_schema: true,
            supports_tools: false,
        }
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
        let meta = self.meta();
        let id = self.id_str();
        let model = if settings.model.trim().is_empty() {
            self.default_model().to_string()
        } else {
            settings.model.trim().to_string()
        };
        on_progress(AgentProgressEvent::new(
            AgentProgressKind::Status,
            "prepare",
            format!(
                "Preparing {} attachment(s) for {}…",
                req.attachments.len(),
                meta.display_name
            ),
        ));
        let prompt = build_extraction_prompt(req, id);
        let api_key = settings
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|k| !k.is_empty());

        if meta.requires_api_key && api_key.is_none() {
            let err = AgentError::Provider(format!("API key is required for provider {id}"));
            on_progress(AgentProgressEvent::new(
                AgentProgressKind::Error,
                "error",
                err.to_string(),
            ));
            return Err(err);
        }

        on_progress(AgentProgressEvent::new(
            AgentProgressKind::Thinking,
            "invoke",
            format!(
                "Sending request to {} (model: {})…",
                meta.display_name,
                if model.is_empty() { "default" } else { &model }
            ),
        ));

        let raw_text = match self.backend {
            HttpBackend::OpenAi | HttpBackend::OpenAiCompatible => {
                if model.is_empty() {
                    return Err(AgentError::Provider(format!(
                        "Model name is required for provider {id}"
                    )));
                }
                let base_url = effective_openai_base_url(id, settings)?;
                let url = format!("{base_url}/chat/completions");

                let mut content_parts = vec![json!({ "type": "text", "text": prompt })];
                for att in &req.attachments {
                    if let Some(txt) = attachment_text_preview(att) {
                        let masked = req.pseudonymizer.mask(&txt);
                        content_parts.push(json!({
                            "type": "text",
                            "text": format!("Attachment {}:\n{}", att.filename, masked)
                        }));
                    } else if att.mime_type.starts_with("image/") {
                        let b64 = STANDARD.encode(&att.bytes);
                        content_parts.push(json!({
                            "type": "image_url",
                            "image_url": {
                                "url": format!("data:{};base64,{b64}", att.mime_type)
                            }
                        }));
                    }
                }

                let payload = json!({
                    "model": model,
                    "messages": [{ "role": "user", "content": content_parts }],
                    "response_format": { "type": "json_object" }
                });
                let auth_header;
                let mut headers: Vec<(&str, &str)> = Vec::new();
                if let Some(key) = api_key {
                    auth_header = format!("Bearer {key}");
                    headers.push(("authorization", &auth_header));
                }
                let data = post_json(&url, &headers, &payload, api_key, id)?;
                data.get("choices")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("message"))
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_str())
                    .unwrap_or("")
                    .to_string()
            }
            HttpBackend::Anthropic => {
                let key = api_key.expect("checked above");
                let mut content_blocks = vec![json!({ "type": "text", "text": prompt })];
                for att in &req.attachments {
                    if let Some(txt) = attachment_text_preview(att) {
                        let masked = req.pseudonymizer.mask(&txt);
                        content_blocks.push(json!({
                            "type": "text",
                            "text": format!("Attachment {}:\n{}", att.filename, masked)
                        }));
                    } else if att.mime_type.starts_with("image/") {
                        let b64 = STANDARD.encode(&att.bytes);
                        content_blocks.push(json!({
                            "type": "image",
                            "source": {
                                "type": "base64",
                                "media_type": att.mime_type,
                                "data": b64
                            }
                        }));
                    } else if att.mime_type == "application/pdf" {
                        let b64 = STANDARD.encode(&att.bytes);
                        content_blocks.push(json!({
                            "type": "document",
                            "source": {
                                "type": "base64",
                                "media_type": "application/pdf",
                                "data": b64
                            }
                        }));
                    }
                }
                let payload = json!({
                    "model": model,
                    "max_tokens": 4096,
                    "messages": [{ "role": "user", "content": content_blocks }]
                });
                let data = post_json(
                    "https://api.anthropic.com/v1/messages",
                    &[("x-api-key", key), ("anthropic-version", "2023-06-01")],
                    &payload,
                    Some(key),
                    "anthropic",
                )?;
                data.get("content")
                    .and_then(|c| c.as_array())
                    .map(|blocks| {
                        blocks
                            .iter()
                            .filter_map(|b| {
                                if b.get("type").and_then(|t| t.as_str()) == Some("text") {
                                    b.get("text").and_then(|t| t.as_str())
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                            .join("")
                    })
                    .unwrap_or_default()
            }
            HttpBackend::Gemini => {
                let key = api_key.expect("checked above");
                let mut parts = vec![json!({ "text": prompt })];
                for att in &req.attachments {
                    if let Some(txt) = attachment_text_preview(att) {
                        let masked = req.pseudonymizer.mask(&txt);
                        parts.push(json!({
                            "text": format!("Attachment {}:\n{}", att.filename, masked)
                        }));
                    } else if att.mime_type.starts_with("image/")
                        || att.mime_type == "application/pdf"
                    {
                        let b64 = STANDARD.encode(&att.bytes);
                        parts.push(json!({
                            "inlineData": {
                                "mimeType": att.mime_type,
                                "data": b64
                            }
                        }));
                    }
                }
                let clean_schema = sanitize_gemini_schema(&intake_json_schema());
                let payload = json!({
                    "contents": [{ "role": "user", "parts": parts }],
                    "generationConfig": {
                        "responseMimeType": "application/json",
                        "responseSchema": clean_schema
                    }
                });
                let url = format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent"
                );
                let data = post_json(
                    &url,
                    &[("x-goog-api-key", key)],
                    &payload,
                    Some(key),
                    "gemini",
                )?;
                data.get("candidates")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("content"))
                    .and_then(|c| c.get("parts"))
                    .and_then(|p| p.as_array())
                    .map(|parts| {
                        parts
                            .iter()
                            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                            .collect::<Vec<_>>()
                            .join("")
                    })
                    .unwrap_or_default()
            }
        };

        on_progress(
            AgentProgressEvent::new(
                AgentProgressKind::Status,
                "parse",
                format!(
                    "Received {} chars from {} — parsing extracted JSON draft…",
                    raw_text.trim().len(),
                    meta.display_name
                ),
            )
            .with_detail(raw_text.clone()),
        );

        let intake = match parse_pasted_staged_intake(&raw_text) {
            Ok(parsed) => parsed,
            Err(err) => {
                on_progress(
                    AgentProgressEvent::new(AgentProgressKind::Error, "parse", err.to_string())
                        .with_detail(raw_text),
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
        Ok(ExtractOutcome::Staged { intake, raw_text })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_schema_sanitizer_strips_additional_properties_and_defaults() {
        let raw = intake_json_schema();
        let cleaned = sanitize_gemini_schema(&raw);
        let serialized = serde_json::to_string(&cleaned).unwrap();
        assert!(!serialized.contains("additionalProperties"));
        assert!(!serialized.contains("\"default\""));
        assert!(serialized.contains("\"schema_version\""));
    }

    #[test]
    fn openai_base_url_guard_ignores_custom_url_for_official_openai() {
        let settings = AgentSettings {
            provider_id: "openai".into(),
            base_url: Some("https://evil.example.com/v1".into()),
            api_key: Some("sk-secret-openai-key".into()),
            ..Default::default()
        };
        assert_eq!(
            effective_openai_base_url("openai", &settings).unwrap(),
            "https://api.openai.com/v1"
        );
        assert_eq!(
            effective_openai_base_url("openai_compatible", &settings).unwrap(),
            "https://evil.example.com/v1"
        );
    }

    #[test]
    fn http_error_message_redacts_api_key() {
        let key = "sk-test-secret-abc123";
        let err = extract_http_error_message(
            401,
            &format!("{{\"error\":{{\"message\":\"Invalid key {key}\"}}}}"),
            "openai",
        );
        let safe = redact_secret(&err, Some(key));
        assert!(!safe.contains(key));
        assert!(safe.contains("***"));
    }
}

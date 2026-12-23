//! Minimal stdio JSON-RPC 2.0 Model Context Protocol (MCP) server.
//!
//! Framing: newline-delimited UTF-8 JSON (`\n`).
//! Opt-in gate: EVERY `tools/call` checks `mcp_enabled` (live reload from encrypted settings
//! or explicit `--allow-mcp` override) and refuses with [`DISABLED_MESSAGE`] unless enabled.

use std::io::{BufRead, Write};
use std::path::PathBuf;

use serde_json::{Value, json};
use t4a_session::Session;

use crate::privacy::Pseudonymizer;
use crate::settings::load_settings;
use crate::tools::{ToolContext, call_tool, tool_definitions};

pub const SERVER_NAME: &str = "taxreturn4all";
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
pub const INSTRUCTIONS: &str = "Assist with Tax Return 4 All document intake staging and read-only return inspection. \
    Returns staged drafts only; never mutates a live tax return without explicit human approval. \
    Identity fields, SSNs, EINs, and addresses are never exposed.";

pub const DISABLED_MESSAGE: &str = "AI assistant access (MCP) is turned off in Tax Return 4 All. \
    To enable it, turn on \"Allow AI assistant MCP access\" in AI Intake Settings \
    (or pass --allow-mcp) and try again.";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

pub struct McpServer<'a> {
    pub session: Option<&'a Session>,
    pub settings_path: Option<PathBuf>,
    pub staging_dir: PathBuf,
    pub allow_mcp: bool,
    pub version: String,
    pub pseudonymizer: Pseudonymizer,
}

impl<'a> McpServer<'a> {
    pub fn new(
        session: Option<&'a Session>,
        settings_path: Option<PathBuf>,
        staging_dir: PathBuf,
        allow_mcp: bool,
    ) -> Self {
        Self {
            session,
            settings_path,
            staging_dir,
            allow_mcp,
            version: env!("CARGO_PKG_VERSION").to_string(),
            pseudonymizer: Pseudonymizer::default(),
        }
    }

    /// Evaluates whether MCP tool calls are currently permitted.
    ///
    /// Re-reads the encrypted settings file on every `tools/call` so toggling access takes
    /// effect immediately without restarting the server.
    pub fn access_enabled(&self) -> bool {
        if self.allow_mcp {
            return true;
        }
        let Some(ref path) = self.settings_path else {
            return false;
        };
        load_settings(path).is_ok_and(|s| s.mcp_enabled)
    }

    /// Handles a single decoded JSON-RPC 2.0 message. Returns `None` for notifications.
    pub fn handle_message(&mut self, msg: &Value) -> Option<Value> {
        let Some(obj) = msg.as_object() else {
            return Some(jsonrpc_error(
                Value::Null,
                INVALID_REQUEST,
                "Invalid request",
            ));
        };
        if obj.get("jsonrpc").and_then(|v| v.as_str()) != Some("2.0") {
            let id = obj.get("id").cloned().unwrap_or(Value::Null);
            return Some(jsonrpc_error(
                id,
                INVALID_REQUEST,
                "Invalid jsonrpc version",
            ));
        }
        let Some(method) = obj.get("method").and_then(|v| v.as_str()) else {
            let id = obj.get("id").cloned().unwrap_or(Value::Null);
            return Some(jsonrpc_error(id, INVALID_REQUEST, "Missing method"));
        };

        let Some(id) = obj.get("id").cloned() else {
            // Notification (e.g. notifications/initialized, notifications/cancelled): no response.
            return None;
        };

        let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));
        if !params.is_object() {
            return Some(jsonrpc_error(
                id,
                INVALID_PARAMS,
                "params must be an object",
            ));
        }

        match method {
            "initialize" => Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": self.handle_initialize(&params),
            })),
            "ping" => Some(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {},
            })),
            "tools/list" => {
                let tools: Vec<Value> = tool_definitions()
                    .into_iter()
                    .map(|t| {
                        json!({
                            "name": t.name,
                            "description": t.description,
                            "inputSchema": t.input_schema,
                            "annotations": {
                                "readOnlyHint": t.read_only,
                                "openWorldHint": false
                            }
                        })
                    })
                    .collect();
                Some(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "tools": tools },
                }))
            }
            "tools/call" => Some(self.handle_tools_call(id, &params)),
            other => Some(jsonrpc_error(
                id,
                METHOD_NOT_FOUND,
                &format!("Method not found: {other}"),
            )),
        }
    }

    fn handle_initialize(&self, params: &Value) -> Value {
        let requested = params.get("protocolVersion").and_then(|v| v.as_str());
        let version = requested
            .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
            .unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0]);
        json!({
            "protocolVersion": version,
            "capabilities": {
                "tools": { "listChanged": false }
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "title": "Tax Return 4 All",
                "version": self.version
            },
            "instructions": INSTRUCTIONS
        })
    }

    fn handle_tools_call(&mut self, id: Value, params: &Value) -> Value {
        let Some(name) = params.get("name").and_then(|v| v.as_str()) else {
            return jsonrpc_error(id, INVALID_PARAMS, "Missing tool name");
        };
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !args.is_object() {
            return jsonrpc_error(id, INVALID_PARAMS, "arguments must be an object");
        }
        if !tool_definitions().iter().any(|t| t.name == name) {
            return jsonrpc_error(id, INVALID_PARAMS, &format!("Unknown tool: {name}"));
        }

        if !self.access_enabled() {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": DISABLED_MESSAGE }],
                    "isError": true
                }
            });
        }

        let mut ctx = ToolContext::new(self.session, self.staging_dir.clone())
            .with_pseudonymizer(self.pseudonymizer.clone());

        match call_tool(name, &args, &mut ctx) {
            Ok(data) => {
                let text = serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string());
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "structuredContent": data,
                        "isError": false
                    }
                })
            }
            Err(err) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "content": [{ "type": "text", "text": err.to_string() }],
                    "isError": true
                }
            }),
        }
    }

    /// Runs the blocking UTF-8 newline-delimited JSON-RPC 2.0 loop over `reader` and `writer`.
    pub fn serve<R: BufRead, W: Write>(&mut self, reader: R, mut writer: W) -> std::io::Result<()> {
        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let response = match serde_json::from_str::<Value>(trimmed) {
                Ok(msg) => self.handle_message(&msg),
                Err(_) => Some(jsonrpc_error(Value::Null, PARSE_ERROR, "Parse error")),
            };
            if let Some(resp) = response {
                let encoded = serde_json::to_string(&resp).unwrap_or_default();
                writer.write_all(encoded.as_bytes())?;
                writer.write_all(b"\n")?;
                writer.flush()?;
            }
        }
        Ok(())
    }
}

fn jsonrpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use t4a_session::NewReturnRequest;

    use crate::settings::{AgentSettings, save_settings};

    static TMP_SEQ: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let n = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!("t4a-mcp-test-{}-{n}-{name}", std::process::id()))
    }

    #[test]
    fn mcp_stdio_roundtrip_enforces_opt_in_and_live_reload() {
        let dir = temp_dir("mcp");
        fs::create_dir_all(&dir).unwrap();
        let settings_path = dir.join("agent_settings.t4a");
        let staging_dir = dir.join("staging");

        let mut session = Session::new();
        session
            .new_return(NewReturnRequest {
                tax_year: 2025,
                states: vec![],
            })
            .unwrap();

        // 1. Disabled by default (settings file missing -> mcp_enabled = false)
        let mut server = McpServer::new(
            Some(&session),
            Some(settings_path.clone()),
            staging_dir.clone(),
            false,
        );
        let input = concat!(
            "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\"}}\n",
            "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
            "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"get_intake_schema\",\"arguments\":{}}}\n"
        );
        let mut output = Vec::new();
        server.serve(Cursor::new(input), &mut output).unwrap();
        let out_str = String::from_utf8(output).unwrap();
        let lines: Vec<Value> = out_str
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 3); // notification produced no response
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], SERVER_NAME);
        assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 6);
        assert_eq!(lines[2]["result"]["isError"], true);
        assert_eq!(lines[2]["result"]["content"][0]["text"], DISABLED_MESSAGE);

        // 2. Enable in encrypted settings -> immediate tools/call success without restarting server
        save_settings(
            &settings_path,
            &AgentSettings {
                mcp_enabled: true,
                ..Default::default()
            },
        )
        .unwrap();

        let call_req = "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"get_return_summary\",\"arguments\":{}}}\n";
        let mut output2 = Vec::new();
        server.serve(Cursor::new(call_req), &mut output2).unwrap();
        let resp: Value = serde_json::from_slice(&output2).unwrap();
        assert_eq!(resp["result"]["isError"], false);
        assert_eq!(resp["result"]["structuredContent"]["tax_year"], 2025);

        let _ = fs::remove_dir_all(&dir);
    }
}

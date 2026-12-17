//! JSON-RPC 2.0 and MCP message shapes over newline-delimited stdio (`#324` T4 / S11).
//!
//! Kept intentionally small and dependency-free beyond `serde` / `serde_json` (ADR-0010 Decision
//! #2). Batch arrays, HTTP transport, prompts, sampling, and logging are deliberately unimplemented
//! and answered with standard JSON-RPC error codes rather than silently ignored.

use std::io::{self, BufRead, Write};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::auth::{ElicitationAnswer, parse_elicitation_response};

/// JSON-RPC version string required on every request and response.
pub const JSONRPC_VERSION: &str = "2.0";

/// MCP protocol version advertised by this server during `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2025-06-18";

/// Server resource URI exposing server identity, driven CLI version, and conformance matrix.
pub const SERVER_INFO_URI: &str = "cutver://server/info";

/// Standard JSON-RPC 2.0 error codes plus MCP's resource-not-found code.
pub mod error_code {
    pub const PARSE_ERROR: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL_ERROR: i64 = -32603;
    pub const RESOURCE_NOT_FOUND: i64 = -32002;
}

/// Incoming JSON-RPC 2.0 message (request when `id` is `Some`, notification when `id` is `None`).
#[derive(Debug, Deserialize)]
pub struct RpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Option<Value>,
}

/// Outgoing server-to-client JSON-RPC 2.0 request (used for `elicitation/create`).
#[derive(Debug, Serialize)]
pub struct RpcServerRequest {
    pub jsonrpc: &'static str,
    pub id: Value,
    pub method: &'static str,
    pub params: Value,
}

impl RpcServerRequest {
    pub fn new(id: Value, method: &'static str, params: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            method,
            params,
        }
    }
}

/// Outgoing JSON-RPC 2.0 response envelope.
#[derive(Debug, Serialize)]
pub struct RpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

/// Outgoing JSON-RPC 2.0 error object.
#[derive(Debug, Serialize)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

impl RpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i64, message: impl Into<String>, data: Option<Value>) -> Self {
        Self {
            jsonrpc: JSONRPC_VERSION,
            id,
            result: None,
            error: Some(RpcError {
                code,
                message: message.into(),
                data,
            }),
        }
    }
}

/// Builds the `initialize` response carrying server version and the driven `cutver --version`
/// (`#324` S10: version skew is reported explicitly, never guessed).
pub fn initialize_result(server_version: &str, cli_version: Option<&str>, cli_probe_error: Option<&str>) -> Value {
    let mut server_info = json!({
        "name": "cutver-mcp",
        "version": server_version,
        "cutverVersion": cli_version,
    });
    if let Some(err) = cli_probe_error
        && let Some(obj) = server_info.as_object_mut()
    {
        obj.insert("cutverProbeError".to_string(), Value::String(err.to_string()));
    }
    json!({
        "protocolVersion": MCP_PROTOCOL_VERSION,
        "capabilities": {
            "tools": { "listChanged": false },
            "resources": { "subscribe": false, "listChanged": false }
        },
        "serverInfo": server_info,
        "instructions": "Cutver MCP adapter over stdio. Every tool call requires an explicit workspace `root` path; the server never changes its working directory. Mutating tools require human approval via `elicitation/create` and refuse clients without `capabilities.elicitation`."
    })
}

/// Lists the static server resources exposed by `resources/list`.
pub fn resources_list_result() -> Value {
    json!({
        "resources": [
            {
                "uri": SERVER_INFO_URI,
                "name": "Cutver MCP Server Info",
                "description": "Server version, driven `cutver --version`, and MCP conformance summary.",
                "mimeType": "application/json"
            }
        ]
    })
}

/// Builds the `resources/read` payload for [`SERVER_INFO_URI`].
pub fn server_info_resource(server_version: &str, cli_version: Option<&str>, cli_probe_error: Option<&str>) -> Value {
    let payload = json!({
        "server": {
            "name": "cutver-mcp",
            "version": server_version,
            "protocolVersion": MCP_PROTOCOL_VERSION,
        },
        "cutver": {
            "version": cli_version,
            "probeError": cli_probe_error,
        },
        "conformance": {
            "implemented": [
                "initialize",
                "notifications/initialized",
                "ping",
                "tools/list",
                "tools/call",
                "elicitation/create",
                "resources/list",
                "resources/read"
            ],
            "notImplemented": [
                "http-transport",
                "json-rpc-batching",
                "prompts/*",
                "sampling/*",
                "logging/*"
            ]
        }
    });
    let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string());
    json!({
        "contents": [
            {
                "uri": SERVER_INFO_URI,
                "mimeType": "application/json",
                "text": text
            }
        ]
    })
}

/// Serializes one JSON-RPC message as a single newline-delimited frame and flushes `writer`.
pub fn write_json_line<W: Write, T: Serialize>(writer: &mut W, value: &T) -> io::Result<()> {
    let encoded = serde_json::to_string(value).map_err(io::Error::other)?;
    writeln!(writer, "{encoded}")?;
    writer.flush()
}

/// Sends a server-to-client `elicitation/create` request over stdio and waits for the client's
/// matching JSON-RPC response, failing closed on EOF, malformed frames, or mismatched IDs.
pub fn send_elicitation<R: BufRead, W: Write>(
    req_id: Value,
    params: Value,
    reader: &mut R,
    writer: &mut W,
) -> ElicitationAnswer {
    let request = RpcServerRequest::new(req_id.clone(), "elicitation/create", params);
    if let Err(err) = write_json_line(writer, &request) {
        return ElicitationAnswer::ProtocolError(format!("failed to write elicitation/create: {err}"));
    }

    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => {
                return ElicitationAnswer::ProtocolError(
                    "client closed stdio stream while awaiting elicitation/create response".to_string(),
                );
            }
            Ok(_) => {}
            Err(err) => {
                return ElicitationAnswer::ProtocolError(format!("failed to read elicitation/create response: {err}"));
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(val) => val,
            Err(err) => {
                return ElicitationAnswer::ProtocolError(format!(
                    "invalid JSON while awaiting elicitation/create response: {err}"
                ));
            }
        };
        if let Some(method) = msg.get("method").and_then(Value::as_str) {
            match msg.get("id") {
                None => {
                    if method == "notifications/cancelled" {
                        return ElicitationAnswer::Cancelled;
                    }
                    continue;
                }
                Some(client_req_id) => {
                    let reply = if method == "ping" {
                        RpcResponse::ok(client_req_id.clone(), json!({}))
                    } else {
                        RpcResponse::err(
                            client_req_id.clone(),
                            error_code::INTERNAL_ERROR,
                            "cannot process concurrent requests while awaiting elicitation/create",
                            None,
                        )
                    };
                    if let Err(err) = write_json_line(writer, &reply) {
                        return ElicitationAnswer::ProtocolError(format!("failed writing interleaved reply: {err}"));
                    }
                    continue;
                }
            }
        }
        if msg.get("id") != Some(&req_id) {
            return ElicitationAnswer::ProtocolError(format!(
                "mismatched elicitation/create response id: expected {req_id}, got {:?}",
                msg.get("id")
            ));
        }
        return parse_elicitation_response(&msg);
    }
}

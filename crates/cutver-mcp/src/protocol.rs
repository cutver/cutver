//! JSON-RPC 2.0 and MCP message shapes over newline-delimited stdio (`#324` T4 / S11).
//!
//! Kept intentionally small and dependency-free beyond `serde` / `serde_json` (ADR-0010 Decision
//! #2). Batch arrays, HTTP transport, prompts, sampling, and logging are deliberately unimplemented
//! and answered with standard JSON-RPC error codes rather than silently ignored.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
        "instructions": "Read-only cutver MCP adapter. Every tool call requires an explicit workspace `root` path; the server never changes its working directory."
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
                "resources/list",
                "resources/read"
            ],
            "notImplemented": [
                "http-transport",
                "json-rpc-batching",
                "prompts/*",
                "sampling/*",
                "logging/*",
                "mutating-tools (planned in T5 with elicitation/create)"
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

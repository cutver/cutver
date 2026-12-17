//! JSON-RPC 2.0 and MCP message shapes over newline-delimited stdio (`#324` T4 / S11).
//!
//! Kept intentionally small and dependency-free beyond `serde` / `serde_json` (ADR-0010 Decision
//! #2). Batch arrays, HTTP transport, prompts, sampling, and logging are deliberately unimplemented
//! and answered with standard JSON-RPC error codes rather than silently ignored.

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::{Mutex, mpsc};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::auth::ElicitationAnswer;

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

/// Decoded incoming JSON-RPC 2.0 frame on stdio.
pub enum IncomingFrame {
    /// Client response to a pending server-to-client request (`elicitation/create`).
    ClientResponse(Value),
    /// Client notification (no `id`; never emits a response).
    Notification { method: String, params: Option<Value> },
    /// Client request expecting a response with `id`.
    Request {
        id: Value,
        method: String,
        params: Option<Value>,
    },
    /// Protocol-level error response to send back immediately.
    Error(RpcResponse),
}

/// Parses one trimmed JSON-RPC line into an [`IncomingFrame`].
pub fn parse_incoming_line(line: &str) -> IncomingFrame {
    let raw_value: Value = match serde_json::from_str(line) {
        Ok(value) => value,
        Err(err) => {
            return IncomingFrame::Error(RpcResponse::err(
                Value::Null,
                error_code::PARSE_ERROR,
                format!("invalid JSON: {err}"),
                None,
            ));
        }
    };
    if raw_value.is_array() {
        return IncomingFrame::Error(RpcResponse::err(
            Value::Null,
            error_code::INVALID_REQUEST,
            "JSON-RPC batching is not supported by cutver-mcp",
            None,
        ));
    }
    if raw_value.get("method").is_none() && raw_value.get("id").is_some() {
        return IncomingFrame::ClientResponse(raw_value);
    }
    let req: RpcRequest = match serde_json::from_value(raw_value) {
        Ok(req) => req,
        Err(err) => {
            return IncomingFrame::Error(RpcResponse::err(
                Value::Null,
                error_code::INVALID_REQUEST,
                format!("invalid JSON-RPC request: {err}"),
                None,
            ));
        }
    };
    if req.jsonrpc != JSONRPC_VERSION {
        return match req.id {
            Some(id) => IncomingFrame::Error(RpcResponse::err(
                id,
                error_code::INVALID_REQUEST,
                format!("unsupported jsonrpc version '{}'", req.jsonrpc),
                None,
            )),
            None => IncomingFrame::Notification {
                method: String::new(),
                params: None,
            },
        };
    }
    match req.id {
        Some(id) => IncomingFrame::Request {
            id,
            method: req.method,
            params: req.params,
        },
        None => IncomingFrame::Notification {
            method: req.method,
            params: req.params,
        },
    }
}

/// Serializes one JSON-RPC message as a single newline-delimited frame under a shared writer lock.
pub fn write_json_line_locked<W: Write, T: Serialize>(writer: &Mutex<&mut W>, value: &T) -> io::Result<()> {
    let encoded = serde_json::to_string(value).map_err(io::Error::other)?;
    let mut guard = writer.lock().unwrap_or_else(|p| p.into_inner());
    writeln!(guard, "{encoded}")?;
    guard.flush()
}

#[derive(Default)]
struct ElicitationState {
    closed: bool,
    pending: HashMap<String, mpsc::Sender<ElicitationAnswer>>,
}

/// Correlates concurrent server-to-client `elicitation/create` requests across worker threads
/// sharing a single stdio transport (`#324` T6).
#[derive(Default)]
pub struct ElicitationHub {
    state: Mutex<ElicitationState>,
}

impl ElicitationHub {
    /// Registers a pending elicitation ID before emitting the request frame.
    pub fn register(&self, req_id: String) -> Result<mpsc::Receiver<ElicitationAnswer>, ElicitationAnswer> {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if state.closed {
            return Err(ElicitationAnswer::ProtocolError(
                "client closed stdio stream while awaiting elicitation/create response".to_string(),
            ));
        }
        let (tx, rx) = mpsc::channel();
        state.pending.insert(req_id, tx);
        Ok(rx)
    }

    /// Delivers a client response matching `req_id` to its waiting worker thread.
    pub fn resolve(&self, req_id: &str, answer: ElicitationAnswer) -> bool {
        let tx = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            state.pending.remove(req_id)
        };
        if let Some(sender) = tx {
            let _ = sender.send(answer);
            true
        } else {
            false
        }
    }

    /// Cancels one pending elicitation (when `req_id` is `Some`) or all pending elicitations.
    pub fn cancel(&self, req_id: Option<&str>) {
        let targets: Vec<mpsc::Sender<ElicitationAnswer>> = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            match req_id {
                Some(id) => state.pending.remove(id).into_iter().collect(),
                None => state.pending.drain().map(|(_, tx)| tx).collect(),
            }
        };
        for tx in targets {
            let _ = tx.send(ElicitationAnswer::Cancelled);
        }
    }

    /// Removes a pending registration if writing the request frame failed.
    pub fn discard(&self, req_id: &str) {
        let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
        state.pending.remove(req_id);
    }

    /// Marks the stdio input closed and fails closed every waiting worker thread.
    pub fn close_all(&self) {
        let waiting: Vec<mpsc::Sender<ElicitationAnswer>> = {
            let mut state = self.state.lock().unwrap_or_else(|p| p.into_inner());
            state.closed = true;
            state.pending.drain().map(|(_, tx)| tx).collect()
        };
        for tx in waiting {
            let _ = tx.send(ElicitationAnswer::ProtocolError(
                "client closed stdio stream while awaiting elicitation/create response".to_string(),
            ));
        }
    }
}

/// Emits an `elicitation/create` request over the shared writer and blocks only the calling worker
/// thread until the reader thread routes the matching JSON-RPC response (or EOF).
pub fn request_elicitation<W: Write>(
    hub: &ElicitationHub,
    writer: &Mutex<&mut W>,
    req_id: String,
    params: Value,
) -> ElicitationAnswer {
    let rx = match hub.register(req_id.clone()) {
        Ok(rx) => rx,
        Err(err) => return err,
    };
    let request = RpcServerRequest::new(Value::String(req_id.clone()), "elicitation/create", params);
    if let Err(err) = write_json_line_locked(writer, &request) {
        hub.discard(&req_id);
        return ElicitationAnswer::ProtocolError(format!("failed to write elicitation/create: {err}"));
    }
    match rx.recv() {
        Ok(answer) => answer,
        Err(_) => ElicitationAnswer::ProtocolError(
            "client closed stdio stream while awaiting elicitation/create response".to_string(),
        ),
    }
}

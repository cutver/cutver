//! Typed adapters between `cutver-mcp`'s tool/authorization model and the official `rmcp` SDK
//! (ADR-0020, `#531`).
//!
//! All JSON-RPC framing, version negotiation, `server/discover`, `resultType`, cache hints, and
//! bidirectional elicitation correlation are delegated to `rmcp`.

use std::sync::Arc;

use rmcp::model::{
    CallToolResult, ContentBlock, ElicitRequestParams, ElicitResult, ElicitationAction, ElicitationSchema, JsonObject,
    Resource, Tool, ToolAnnotations,
};
use serde_json::{Value, json};

use crate::auth::{ElicitationAnswer, Planned};
use crate::runner::RunOutcome;
use crate::tools;

/// Latest MCP protocol revision supported by this server (`2026-07-28`, stateless `_meta` + MRTR).
pub const MCP_PROTOCOL_VERSION: &str = "2026-07-28";

/// Server resource URI exposing server identity, driven CLI version, and conformance matrix.
pub const SERVER_INFO_URI: &str = "cutver://server/info";

/// All protocol versions advertised by `server/discover`, newest first.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2026-07-28", "2025-11-25", "2025-06-18"];

/// Standard JSON-RPC 2.0 and MCP error codes (mirrors `rmcp::model::ErrorCode`).
pub mod error_code {
    pub const PARSE_ERROR: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL_ERROR: i64 = -32603;
    pub const RESOURCE_NOT_FOUND: i64 = -32002;
    pub const MISSING_REQUIRED_CLIENT_CAPABILITY: i64 = -32021;
    pub const UNSUPPORTED_PROTOCOL_VERSION: i64 = -32022;
}

/// Converts the static read-only + mutating tool catalog into typed `rmcp::model::Tool` values,
/// preserving exact JSON schemas (`additionalProperties: false`) and annotations.
pub fn build_rmcp_tools() -> Vec<Tool> {
    let raw = tools::tools_list_result();
    let Some(items) = raw.get("tools").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name").and_then(Value::as_str)?.to_string();
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let schema_map: JsonObject = item
                .get("inputSchema")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let mut tool = Tool::new(name, description, Arc::new(schema_map));
            if let Some(ann) = item.get("annotations").and_then(Value::as_object) {
                tool = tool.with_annotations(ToolAnnotations::from_raw(
                    ann.get("title").and_then(Value::as_str).map(String::from),
                    ann.get("readOnlyHint").and_then(Value::as_bool),
                    ann.get("destructiveHint").and_then(Value::as_bool),
                    ann.get("idempotentHint").and_then(Value::as_bool),
                    ann.get("openWorldHint").and_then(Value::as_bool),
                ));
            }
            Some(tool)
        })
        .collect()
}

/// Builds the static `resources/list` entries exposed by `cutver-mcp`.
pub fn build_rmcp_resources() -> Vec<Resource> {
    let mut resource = Resource::new(SERVER_INFO_URI, "Cutver MCP Server Info");
    resource.description = Some("Server version, driven `cutver --version`, and MCP conformance summary.".to_string());
    resource.mime_type = Some("application/json".to_string());
    vec![resource]
}

/// Serializes the JSON payload served by `resources/read` for [`SERVER_INFO_URI`].
pub fn server_info_json(server_version: &str, cli_version: Option<&str>, cli_probe_error: Option<&str>) -> String {
    let payload = json!({
        "server": {
            "name": "cutver-mcp",
            "version": server_version,
            "sdk": format!("rmcp {}", env!("CARGO_PKG_VERSION")),
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "supportedProtocolVersions": SUPPORTED_PROTOCOL_VERSIONS,
        },
        "cutver": {
            "version": cli_version,
            "probeError": cli_probe_error,
        },
        "conformance": {
            "implemented": [
                "server/discover",
                "initialize",
                "notifications/initialized",
                "notifications/cancelled",
                "ping (legacy 2025-11-25/2025-06-18)",
                "tools/list",
                "tools/call",
                "mrtr (input_required)",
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
    serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".to_string())
}

/// Converts a CLI [`RunOutcome`] into an `rmcp` [`CallToolResult`], preserving `content`,
/// `structuredContent`, and `isError`.
pub fn outcome_to_call_tool_result(outcome: RunOutcome) -> CallToolResult {
    match outcome {
        RunOutcome::Json { exit_code, payload } => CallToolResult::structured(json!({
            "exitCode": exit_code,
            "data": payload,
        })),
        RunOutcome::Text { exit_code, text, field } => {
            let mut obj = serde_json::Map::new();
            obj.insert("exitCode".to_string(), json!(exit_code));
            obj.insert(field.to_string(), Value::String(text.clone()));
            let mut result = CallToolResult::structured(Value::Object(obj));
            result.content = vec![ContentBlock::text(text)];
            result
        }
        RunOutcome::Failure(err) => {
            let err_json = serde_json::to_value(&err).unwrap_or_else(|_| json!({ "message": err.message }));
            let mut result = CallToolResult::structured_error(json!({ "error": err_json }));
            result.content = vec![ContentBlock::text(
                serde_json::to_string(&err_json).unwrap_or(err.message),
            )];
            result
        }
    }
}

/// Converts a [`Planned`] mutation into typed form-mode [`ElicitRequestParams`].
pub fn planned_to_elicit_params(planned: &Planned) -> ElicitRequestParams {
    let raw = planned.elicitation_params();
    let message = raw
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("Authorize cutver mutation")
        .to_string();
    let requested_schema = ElicitationSchema::builder()
        .required_bool_with("approved", |s| {
            s.title("Approve this cutver mutation")
                .description("Confirm that you reviewed the plan above and authorize cutver to execute it.")
        })
        .build()
        .expect("static approval elicitation schema is valid");
    ElicitRequestParams::FormElicitationParams {
        meta: None,
        message,
        requested_schema,
    }
}

/// Maps an `rmcp` [`ElicitResult`] into our internal [`ElicitationAnswer`].
pub fn elicit_result_to_answer(result: &ElicitResult) -> ElicitationAnswer {
    match result.action {
        ElicitationAction::Accept => {
            let approved = result
                .content
                .as_ref()
                .and_then(|c| c.get("approved"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            ElicitationAnswer::Accepted { approved }
        }
        ElicitationAction::Decline => ElicitationAnswer::Declined,
        ElicitationAction::Cancel => ElicitationAnswer::Cancelled,
        _ => ElicitationAnswer::ProtocolError("unsupported elicitation action".to_string()),
    }
}

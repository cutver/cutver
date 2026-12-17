//! `cutver-mcp`: stdio Model Context Protocol adapter for the installed `cutver` CLI (ADR-0010, #324).
//!
//! ## Architectural boundary
//!
//! This crate links neither `cutver-core` nor `clap` nor an async runtime (`tests/engine_surface.rs`
//! enforces this). Every tool call executes the installed `cutver` binary via `--root <PATH> --no-ci`
//! and decodes its versioned JSON machine contract (`schemaVersion: 1`).
//!
//! ## MCP Conformance (`#324` S11)
//!
//! **Implemented (stdio, newline-delimited JSON-RPC 2.0):**
//! - `initialize` (reports `cutver-mcp` version and driven `cutver --version`, S10)
//! - `notifications/initialized` (notification; no response emitted)
//! - `ping`
//! - `tools/list` and `tools/call` for the 9 read-only tools (`release_plan`, `doctor`,
//!   `changelog_latest`, `changelog_show`, `gate_list`, `plugin_list`, `plugin_info`,
//!   `plugin_search`, `repo_url`)
//! - `resources/list` and `resources/read` (`cutver://server/info`)
//!
//! **Deliberately not implemented (answered with JSON-RPC `-32601` Method Not Found):**
//! - HTTP/SSE transport
//! - JSON-RPC batch arrays (answered with `-32600` Invalid Request)
//! - `prompts/*`, `sampling/*`, `logging/*`
//! - Mutating tools + `elicitation/create` authorization (planned in T5)
//! - External `cutver-<name>` subcommands and browser-launching `open` commands (S8)

pub mod protocol;
pub mod runner;
pub mod tools;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde_json::{Map, Value, json};

use crate::protocol::{JSONRPC_VERSION, RpcRequest, RpcResponse, SERVER_INFO_URI, error_code};
use crate::runner::CutverRunner;

/// Server version reported during `initialize` and in `cutver://server/info`.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Stateful stdio MCP server holding the configured `cutver` runner and probed CLI version.
pub struct Server {
    runner: CutverRunner,
    cli_version: Option<String>,
    cli_probe_error: Option<String>,
}

impl Server {
    /// Constructs a server driving `cutver_binary` (or `"cutver"` from `PATH` when `None`).
    pub fn new(cutver_binary: Option<PathBuf>) -> Self {
        let runner = CutverRunner::new(cutver_binary);
        let (cli_version, cli_probe_error) = match runner.probe_version() {
            Ok(version) => (Some(version), None),
            Err(err) => (None, Some(err)),
        };
        Self {
            runner,
            cli_version,
            cli_probe_error,
        }
    }

    /// Runs the newline-delimited JSON-RPC loop over `reader` and `writer` until EOF.
    pub fn run_loop<R: BufRead, W: Write>(&self, reader: R, mut writer: W) -> io::Result<()> {
        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_raw_line(trimmed) {
                let encoded = serde_json::to_string(&response).map_err(io::Error::other)?;
                writeln!(writer, "{encoded}")?;
                writer.flush()?;
            }
        }
        Ok(())
    }

    /// Parses and dispatches one JSON-RPC line. Returns `None` for notifications (no `id`).
    pub fn handle_raw_line(&self, line: &str) -> Option<RpcResponse> {
        let raw_value: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(err) => {
                return Some(RpcResponse::err(
                    Value::Null,
                    error_code::PARSE_ERROR,
                    format!("invalid JSON: {err}"),
                    None,
                ));
            }
        };
        if raw_value.is_array() {
            return Some(RpcResponse::err(
                Value::Null,
                error_code::INVALID_REQUEST,
                "JSON-RPC batching is not supported by cutver-mcp",
                None,
            ));
        }
        let req: RpcRequest = match serde_json::from_value(raw_value) {
            Ok(req) => req,
            Err(err) => {
                return Some(RpcResponse::err(
                    Value::Null,
                    error_code::INVALID_REQUEST,
                    format!("invalid JSON-RPC request: {err}"),
                    None,
                ));
            }
        };
        if req.jsonrpc != JSONRPC_VERSION {
            return req.id.map(|id| {
                RpcResponse::err(
                    id,
                    error_code::INVALID_REQUEST,
                    format!("unsupported jsonrpc version '{}'", req.jsonrpc),
                    None,
                )
            });
        }
        // JSON-RPC 2.0 notifications carry no `id` and must never receive a response.
        let id = req.id?;
        Some(self.dispatch(id, &req.method, req.params.as_ref()))
    }

    fn dispatch(&self, id: Value, method: &str, params: Option<&Value>) -> RpcResponse {
        match method {
            "initialize" => RpcResponse::ok(
                id,
                protocol::initialize_result(
                    SERVER_VERSION,
                    self.cli_version.as_deref(),
                    self.cli_probe_error.as_deref(),
                ),
            ),
            "ping" => RpcResponse::ok(id, json!({})),
            "tools/list" => RpcResponse::ok(id, tools::tools_list_result()),
            "tools/call" => self.handle_tool_call(id, params),
            "resources/list" => RpcResponse::ok(id, protocol::resources_list_result()),
            "resources/read" => self.handle_resource_read(id, params),
            other => RpcResponse::err(
                id,
                error_code::METHOD_NOT_FOUND,
                format!("method '{other}' is not implemented by cutver-mcp"),
                None,
            ),
        }
    }

    fn handle_tool_call(&self, id: Value, params: Option<&Value>) -> RpcResponse {
        let Some(obj) = params.and_then(Value::as_object) else {
            return RpcResponse::err(
                id,
                error_code::INVALID_PARAMS,
                "tools/call requires an object params payload",
                None,
            );
        };
        let Some(name) = obj.get("name").and_then(Value::as_str) else {
            return RpcResponse::err(
                id,
                error_code::INVALID_PARAMS,
                "tools/call requires a string `name`",
                None,
            );
        };
        let empty = Map::new();
        let arguments = match obj.get("arguments") {
            None | Some(Value::Null) => &empty,
            Some(Value::Object(map)) => map,
            Some(_) => {
                return RpcResponse::err(
                    id,
                    error_code::INVALID_PARAMS,
                    "tools/call `arguments` must be an object",
                    None,
                );
            }
        };
        match tools::call_tool(&self.runner, name, arguments) {
            Ok(result) => RpcResponse::ok(id, result),
            Err((code, message)) => RpcResponse::err(id, code, message, None),
        }
    }

    fn handle_resource_read(&self, id: Value, params: Option<&Value>) -> RpcResponse {
        let Some(uri) = params
            .and_then(Value::as_object)
            .and_then(|obj| obj.get("uri"))
            .and_then(Value::as_str)
        else {
            return RpcResponse::err(
                id,
                error_code::INVALID_PARAMS,
                "resources/read requires a string `uri`",
                None,
            );
        };
        if uri == SERVER_INFO_URI {
            RpcResponse::ok(
                id,
                protocol::server_info_resource(
                    SERVER_VERSION,
                    self.cli_version.as_deref(),
                    self.cli_probe_error.as_deref(),
                ),
            )
        } else {
            RpcResponse::err(
                id,
                error_code::RESOURCE_NOT_FOUND,
                format!("unknown resource URI '{uri}'"),
                None,
            )
        }
    }
}

/// Runs the server on the current process's stdin/stdout.
pub fn run_stdio(cutver_binary: Option<PathBuf>) -> io::Result<()> {
    let server = Server::new(cutver_binary);
    let stdin = io::stdin();
    let stdout = io::stdout();
    server.run_loop(stdin.lock(), stdout.lock())
}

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
//! - `initialize` (reports `cutver-mcp` version and driven `cutver --version`, S10; captures client
//!   `capabilities.elicitation` for fail-closed authorization, S5)
//! - `notifications/initialized` (notification; no response emitted)
//! - `ping`
//! - `tools/list` and `tools/call` for all 9 read-only tools (`release_plan`, `doctor`,
//!   `changelog_latest`, `changelog_show`, `gate_list`, `plugin_list`, `plugin_info`,
//!   `plugin_search`, `repo_url`) and all 10 mutating tools (`release_bump`, `release_publish`,
//!   `config_init`, `gate_attest`, `gate_add`, `gate_remove`, `plugin_add`, `plugin_update`,
//!   `plugin_remove`, `plugin_restore`)
//! - Server-to-client `elicitation/create` enforcing `Planned -> Authorized -> Applied` with a
//!   bound, single-use, expiring nonce (S2, S4, S4a, S5)
//! - `resources/list` and `resources/read` (`cutver://server/info`)
//!
//! **Deliberately not implemented (answered with JSON-RPC `-32601` Method Not Found):**
//! - HTTP/SSE transport
//! - JSON-RPC batch arrays (answered with `-32600` Invalid Request)
//! - `prompts/*`, `sampling/*`, `logging/*`
//! - External `cutver-<name>` subcommands and browser-launching `open` commands (S8)

pub mod args;
pub mod auth;
pub mod mutating;
pub mod protocol;
pub mod runner;
pub mod tools;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Map, Value, json};

use crate::auth::{AuthRefusal, NonceLedger};
use crate::protocol::{
    JSONRPC_VERSION, RpcRequest, RpcResponse, SERVER_INFO_URI, error_code, send_elicitation, write_json_line,
};
use crate::runner::{CutverRunner, RunOutcome, outcome_to_tool_result};

/// Server version reported during `initialize` and in `cutver://server/info`.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Stateful stdio MCP server holding the configured `cutver` runner, probed CLI version, client
/// elicitation capability, and single-use authorization nonce ledger.
pub struct Server {
    runner: CutverRunner,
    cli_version: Option<String>,
    cli_probe_error: Option<String>,
    client_supports_elicitation: bool,
    next_server_req_id: u64,
    ledger: NonceLedger,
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
            client_supports_elicitation: false,
            next_server_req_id: 0,
            ledger: NonceLedger::default(),
        }
    }

    /// Runs the bidirectional newline-delimited JSON-RPC loop over `reader` and `writer` until EOF.
    pub fn run_loop<R: BufRead, W: Write>(&mut self, mut reader: R, mut writer: W) -> io::Result<()> {
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(response) = self.handle_line_with_io(trimmed, &mut reader, &mut writer) {
                write_json_line(&mut writer, &response)?;
            }
        }
        Ok(())
    }

    /// Parses and dispatches one JSON-RPC line without bidirectional I/O (suitable for unit tests
    /// exercising non-eliciting requests).
    pub fn handle_raw_line(&mut self, line: &str) -> Option<RpcResponse> {
        let mut empty = io::empty();
        let mut sink = io::sink();
        self.handle_line_with_io(line, &mut empty, &mut sink)
    }

    fn handle_line_with_io<R: BufRead, W: Write>(
        &mut self,
        line: &str,
        reader: &mut R,
        writer: &mut W,
    ) -> Option<RpcResponse> {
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
        Some(self.dispatch(id, &req.method, req.params.as_ref(), reader, writer))
    }

    fn dispatch<R: BufRead, W: Write>(
        &mut self,
        id: Value,
        method: &str,
        params: Option<&Value>,
        reader: &mut R,
        writer: &mut W,
    ) -> RpcResponse {
        match method {
            "initialize" => {
                self.client_supports_elicitation = params
                    .and_then(|p| p.get("capabilities"))
                    .and_then(|c| c.get("elicitation"))
                    .is_some_and(|v| matches!(v, Value::Object(_) | Value::Bool(true)));
                RpcResponse::ok(
                    id,
                    protocol::initialize_result(
                        SERVER_VERSION,
                        self.cli_version.as_deref(),
                        self.cli_probe_error.as_deref(),
                    ),
                )
            }
            "ping" => RpcResponse::ok(id, json!({})),
            "tools/list" => RpcResponse::ok(id, tools::tools_list_result()),
            "tools/call" => self.handle_tool_call(id, params, reader, writer),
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

    fn handle_tool_call<R: BufRead, W: Write>(
        &mut self,
        id: Value,
        params: Option<&Value>,
        reader: &mut R,
        writer: &mut W,
    ) -> RpcResponse {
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

        if tools::is_read_only_tool(name) {
            return match tools::call_tool(&self.runner, name, arguments) {
                Ok(result) => RpcResponse::ok(id, result),
                Err((code, message)) => RpcResponse::err(id, code, message, None),
            };
        }
        if mutating::is_mutating_tool(name) {
            return self.handle_mutating_tool_call(id, name, arguments, reader, writer);
        }
        RpcResponse::err(id, error_code::INVALID_PARAMS, format!("unknown tool '{name}'"), None)
    }

    fn handle_mutating_tool_call<R: BufRead, W: Write>(
        &mut self,
        id: Value,
        name: &str,
        arguments: &Map<String, Value>,
        reader: &mut R,
        writer: &mut W,
    ) -> RpcResponse {
        // S2: reject unknown keys (e.g. forged `approved` or `token`) before touching any state.
        if let Err((code, message)) = mutating::validate_keys(name, arguments) {
            return RpcResponse::err(id, code, message, None);
        }
        // S5: fail closed before spawning any subprocess when the client lacks elicitation.
        if !self.client_supports_elicitation {
            let err = AuthRefusal::ElicitationUnsupported { tool: name.to_string() }.into_contract_error();
            return RpcResponse::ok(id, outcome_to_tool_result(RunOutcome::Failure(err)));
        }

        let planned = match mutating::build_plan(&self.runner, name, arguments) {
            Ok(Ok(plan)) => plan,
            Ok(Err(err)) => return RpcResponse::ok(id, outcome_to_tool_result(RunOutcome::Failure(err))),
            Err((code, message)) => return RpcResponse::err(id, code, message, None),
        };

        let supports = self.client_supports_elicitation;
        let authorized = match planned.authorize(supports, &mut self.ledger, Instant::now(), |elicit_params| {
            self.next_server_req_id = self.next_server_req_id.wrapping_add(1);
            let req_id = Value::String(format!("cutver-elicit-{}", self.next_server_req_id));
            send_elicitation(req_id, elicit_params, reader, writer)
        }) {
            Ok(auth) => auth,
            Err(refusal) => {
                return RpcResponse::ok(
                    id,
                    outcome_to_tool_result(RunOutcome::Failure(refusal.into_contract_error())),
                );
            }
        };

        match authorized.apply(&self.runner, &mut self.ledger, Instant::now()) {
            Ok(applied) => RpcResponse::ok(id, outcome_to_tool_result(applied.outcome)),
            Err(refusal) => RpcResponse::ok(
                id,
                outcome_to_tool_result(RunOutcome::Failure(refusal.into_contract_error())),
            ),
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
    let mut server = Server::new(cutver_binary);
    let stdin = io::stdin();
    let stdout = io::stdout();
    server.run_loop(stdin.lock(), stdout.lock())
}

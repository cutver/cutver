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
//! - `notifications/initialized` and `notifications/cancelled` (notifications; no response emitted)
//! - `ping`
//! - `tools/list` and concurrent `tools/call` dispatch for all 9 read-only tools (`release_plan`,
//!   `doctor`, `changelog_latest`, `changelog_show`, `gate_list`, `plugin_list`, `plugin_info`,
//!   `plugin_search`, `repo_url`) and all 11 mutating tools (`release_bump`, `release_promote`, `release_publish`,
//!   `config_init`, `gate_attest`, `gate_add`, `gate_remove`, `plugin_add`, `plugin_update`,
//!   `plugin_remove`, `plugin_restore`)
//! - Per-root non-blocking mutation locking (`S6`): distinct canonical roots run in parallel while
//!   a second mutating call on the same repository (within this server or in another `cutver-mcp`
//!   process) answers `busy` immediately without queueing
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
pub mod locks;
pub mod mutating;
pub mod protocol;
pub mod runner;
pub mod tools;

use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use serde_json::{Map, Value, json};

use crate::args::require_str;
use crate::auth::{AuthRefusal, NonceLedger, parse_elicitation_response};
use crate::locks::RootLocks;
use crate::protocol::{
    ElicitationHub, IncomingFrame, RpcResponse, SERVER_INFO_URI, error_code, parse_incoming_line, request_elicitation,
    write_json_line_locked,
};
use crate::runner::{CutverRunner, RunOutcome, outcome_to_tool_result};

/// Server version reported during `initialize` and in `cutver://server/info`.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Stateful stdio MCP server holding the configured `cutver` runner, probed CLI version, client
/// elicitation capability, single-use authorization nonce ledger, and per-root lock table.
pub struct Server {
    runner: CutverRunner,
    cli_version: Option<String>,
    cli_probe_error: Option<String>,
    client_supports_elicitation: AtomicBool,
    next_server_req_id: AtomicU64,
    ledger: NonceLedger,
    locks: RootLocks,
}

impl Server {
    /// Constructs a server driving `cutver_binary` (or `"cutver"` from `PATH` when `None`).
    pub fn new(cutver_binary: Option<PathBuf>) -> Self {
        Self::with_locks(cutver_binary, RootLocks::default())
    }

    /// Constructs a server sharing an explicit [`RootLocks`] table (useful across sessions or tests).
    pub fn with_locks(cutver_binary: Option<PathBuf>, locks: RootLocks) -> Self {
        let runner = CutverRunner::new(cutver_binary);
        let (cli_version, cli_probe_error) = match runner.probe_version() {
            Ok(version) => (Some(version), None),
            Err(err) => (None, Some(err)),
        };
        Self {
            runner,
            cli_version,
            cli_probe_error,
            client_supports_elicitation: AtomicBool::new(false),
            next_server_req_id: AtomicU64::new(0),
            ledger: NonceLedger::default(),
            locks,
        }
    }

    /// Returns a handle to the server's per-root lock table.
    pub fn locks(&self) -> &RootLocks {
        &self.locks
    }

    /// Runs the concurrent bidirectional newline-delimited JSON-RPC loop over `reader` and
    /// `writer` until EOF. `tools/call` requests run on scoped worker threads so distinct
    /// repositories execute in parallel while same-root mutations answer `busy` immediately (S6).
    pub fn run_loop<R: BufRead, W: Write + Send>(&mut self, mut reader: R, mut writer: W) -> io::Result<()> {
        let writer = Mutex::new(&mut writer);
        let hub = ElicitationHub::default();
        let this: &Server = self;

        std::thread::scope(|scope| {
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => {
                        hub.close_all();
                        return Ok(());
                    }
                    Ok(_) => {}
                    Err(err) => {
                        hub.close_all();
                        return Err(err);
                    }
                }
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match parse_incoming_line(trimmed) {
                    IncomingFrame::Error(resp) => write_json_line_locked(&writer, &resp)?,
                    IncomingFrame::ClientResponse(val) => {
                        if let Some(req_id) = val.get("id").and_then(Value::as_str) {
                            hub.resolve(req_id, parse_elicitation_response(&val));
                        }
                    }
                    IncomingFrame::Notification { method, params } => {
                        if method == "notifications/cancelled" {
                            let target = params.as_ref().and_then(|p| p.get("requestId")).and_then(Value::as_str);
                            hub.cancel(target);
                        }
                    }
                    IncomingFrame::Request { id, method, params } => {
                        if method == "tools/call" {
                            let writer_ref = &writer;
                            let hub_ref = &hub;
                            scope.spawn(move || {
                                let response = this.handle_tool_call(id, params.as_ref(), hub_ref, writer_ref);
                                let _ = write_json_line_locked(writer_ref, &response);
                            });
                        } else {
                            let response = this.dispatch_sync(id, &method, params.as_ref());
                            write_json_line_locked(&writer, &response)?;
                        }
                    }
                }
            }
        })
    }

    /// Parses and dispatches one JSON-RPC line synchronously without bidirectional I/O.
    pub fn handle_raw_line(&mut self, line: &str) -> Option<RpcResponse> {
        match parse_incoming_line(line) {
            IncomingFrame::Error(resp) => Some(resp),
            IncomingFrame::ClientResponse(_) | IncomingFrame::Notification { .. } => None,
            IncomingFrame::Request { id, method, params } => {
                if method == "tools/call" {
                    let hub = ElicitationHub::default();
                    hub.close_all();
                    let mut sink = io::sink();
                    let writer = Mutex::new(&mut sink);
                    Some(self.handle_tool_call(id, params.as_ref(), &hub, &writer))
                } else {
                    Some(self.dispatch_sync(id, &method, params.as_ref()))
                }
            }
        }
    }

    fn dispatch_sync(&self, id: Value, method: &str, params: Option<&Value>) -> RpcResponse {
        match method {
            "initialize" => {
                let supports = params
                    .and_then(|p| p.get("capabilities"))
                    .and_then(|c| c.get("elicitation"))
                    .is_some_and(|v| matches!(v, Value::Object(_) | Value::Bool(true)));
                self.client_supports_elicitation.store(supports, Ordering::Release);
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

    fn handle_tool_call<W: Write>(
        &self,
        id: Value,
        params: Option<&Value>,
        hub: &ElicitationHub,
        writer: &Mutex<&mut W>,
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
            return self.handle_mutating_tool_call(id, name, arguments, hub, writer);
        }
        RpcResponse::err(id, error_code::INVALID_PARAMS, format!("unknown tool '{name}'"), None)
    }

    fn handle_mutating_tool_call<W: Write>(
        &self,
        id: Value,
        name: &str,
        arguments: &Map<String, Value>,
        hub: &ElicitationHub,
        writer: &Mutex<&mut W>,
    ) -> RpcResponse {
        // S2: reject unknown keys (e.g. forged `approved` or `token`) before touching any state.
        if let Err((code, message)) = mutating::validate_keys(name, arguments) {
            return RpcResponse::err(id, code, message, None);
        }
        // S5: fail closed before spawning any subprocess when the client lacks elicitation.
        let supports = self.client_supports_elicitation.load(Ordering::Acquire);
        if !supports {
            let err = AuthRefusal::ElicitationUnsupported { tool: name.to_string() }.into_contract_error();
            return RpcResponse::ok(id, outcome_to_tool_result(RunOutcome::Failure(err)));
        }
        // S6: canonicalize `root` once and take a non-blocking per-root lock before planning,
        // elicitation, or apply so same-root calls answer `busy` instead of queueing.
        let raw_root = match require_str(arguments, "root") {
            Ok(root) => root,
            Err((code, message)) => return RpcResponse::err(id, code, message, None),
        };
        let canonical_root = match CutverRunner::canonicalize_root(raw_root) {
            Ok(path) => path,
            Err(err) => return RpcResponse::ok(id, outcome_to_tool_result(RunOutcome::Failure(err))),
        };
        let _root_guard = match self.locks.try_acquire(canonical_root, name) {
            Ok(guard) => guard,
            Err(busy) => return RpcResponse::ok(id, outcome_to_tool_result(RunOutcome::Failure(busy))),
        };

        let planned = match mutating::build_plan(&self.runner, name, arguments) {
            Ok(Ok(plan)) => plan,
            Ok(Err(err)) => return RpcResponse::ok(id, outcome_to_tool_result(RunOutcome::Failure(err))),
            Err((code, message)) => return RpcResponse::err(id, code, message, None),
        };

        let authorized = match planned.authorize(supports, &self.ledger, Instant::now(), |elicit_params| {
            let seq = self.next_server_req_id.fetch_add(1, Ordering::Relaxed) + 1;
            let req_id = format!("cutver-elicit-{seq}");
            request_elicitation(hub, writer, req_id, elicit_params)
        }) {
            Ok(auth) => auth,
            Err(refusal) => {
                return RpcResponse::ok(
                    id,
                    outcome_to_tool_result(RunOutcome::Failure(refusal.into_contract_error())),
                );
            }
        };

        match authorized.apply(&self.runner, &self.ledger, Instant::now()) {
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
    server.run_loop(stdin.lock(), io::stdout())
}

//! `rmcp::ServerHandler` implementation for `cutver-mcp` (ADR-0020, `#531`).
//!
//! Serves both modern stateless MCP (`2026-07-28`, `server/discover`, MRTR `InputRequiredResult`)
//! and legacy handshake MCP (`2025-11-25` / `2025-06-18`, `initialize`, server-initiated
//! `elicitation/create`) through the official Rust SDK while keeping all authorization and
//! per-root locking invariants server-owned.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::time::Instant;

use rmcp::ErrorData as McpError;
use rmcp::ServerHandler;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, ClientCapabilities, DiscoverResult, ElicitRequest, ElicitResult,
    ElicitationCapability, FormElicitationCapability, Implementation, InputRequest, InputRequiredResult,
    ListResourcesResult, ListToolsResult, PaginatedRequestParams, ProtocolVersion, ReadResourceRequestParams,
    ReadResourceResponse, ReadResourceResult, ResourceContents, ServerCapabilities, ServerConfig,
};
use rmcp::service::{ElicitationMode, RequestContext, RoleServer, ServiceError};
use serde_json::{Map, Value};

use crate::auth::{AuthRefusal, ElicitationAnswer, digest_arguments, parse_mrtr_elicitation_result};
use crate::protocol::{
    SERVER_INFO_URI, build_rmcp_resources, build_rmcp_tools, elicit_result_to_answer, outcome_to_call_tool_result,
    planned_to_elicit_params, server_info_json,
};
use crate::runner::{CutverRunner, RunOutcome};
use crate::{SERVER_VERSION, Server, mutating, tools};

const SUPPORTED_VERSIONS: &[ProtocolVersion] = &[
    ProtocolVersion::V_2026_07_28,
    ProtocolVersion::V_2025_11_25,
    ProtocolVersion::V_2025_06_18,
];

const SERVER_INSTRUCTIONS: &str = "Cutver MCP adapter over stdio. Every tool call requires an explicit workspace `root` path; the server never changes its working directory. Mutating tools require human approval via form-mode elicitation (MRTR `input_required` in 2026-07-28, server-initiated `elicitation/create` in 2025-11-25/2025-06-18) and refuse clients without form-mode `capabilities.elicitation`.";

impl ServerHandler for Server {
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(SUPPORTED_VERSIONS)
    }

    fn get_info(&self) -> ServerConfig {
        let mut info = Implementation::new("cutver-mcp", SERVER_VERSION);
        info.description = Some(match (&self.inner.cli_version, &self.inner.cli_probe_error) {
            (Some(ver), _) => format!("Cutver MCP server driving {ver}"),
            (None, Some(err)) => format!("Cutver MCP server (cutver probe failed: {err})"),
            (None, None) => "Cutver MCP server".to_string(),
        });
        let capabilities = ServerCapabilities::builder().enable_tools().enable_resources().build();
        ServerConfig::new(capabilities)
            .with_server_info(info)
            .with_protocol_version(ProtocolVersion::V_2026_07_28)
            .with_instructions(SERVER_INSTRUCTIONS)
    }

    async fn discover(&self, _context: RequestContext<RoleServer>) -> Result<DiscoverResult, McpError> {
        Ok(DiscoverResult::from_server_info(
            SUPPORTED_VERSIONS.to_vec(),
            self.get_info(),
        ))
    }

    async fn ping(&self, context: RequestContext<RoleServer>) -> Result<(), McpError> {
        if is_modern_request(&context) {
            return Err(McpError::method_not_found::<rmcp::model::PingRequestMethod>());
        }
        Ok(())
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(build_rmcp_tools()))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        Ok(ListResourcesResult::with_all_items(build_rmcp_resources()))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        if request.uri == SERVER_INFO_URI {
            let text = server_info_json(
                SERVER_VERSION,
                self.inner.cli_version.as_deref(),
                self.inner.cli_probe_error.as_deref(),
            );
            let contents = ResourceContents::text(text, SERVER_INFO_URI).with_mime_type("application/json");
            Ok(ReadResourceResponse::Complete(ReadResourceResult::new(vec![contents])))
        } else {
            // `rmcp` automatically upgrades `-32002` to `-32602` for `2026-07-28+` peers (SEP-2164).
            Err(McpError::resource_not_found(
                format!("unknown resource URI '{}'", request.uri),
                None,
            ))
        }
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.as_ref().to_string();
        let arguments: Map<String, Value> = request.arguments.clone().unwrap_or_default();

        if tools::is_read_only_tool(&name) {
            let runner = self.inner.runner.clone();
            let tool_name = name.clone();
            let result = tokio::task::spawn_blocking(move || tools::call_tool(&runner, &tool_name, &arguments))
                .await
                .map_err(|err| McpError::internal_error(format!("read-only tool task failed: {err}"), None))?;
            return match result {
                Ok(val) => Ok(CallToolResponse::Complete(json_to_call_tool_result(val))),
                Err((code, message)) => Err(McpError::new(rmcp::model::ErrorCode(code as i32), message, None)),
            };
        }

        if mutating::is_mutating_tool(&name) {
            if is_modern_request(&context) {
                return self.handle_modern_mutation(request, &name, &arguments, &context).await;
            }
            return self.handle_legacy_mutation(&name, &arguments, &context).await;
        }

        Err(McpError::invalid_params(format!("unknown tool '{name}'"), None))
    }
}

impl Server {
    async fn handle_modern_mutation(
        &self,
        request: CallToolRequestParams,
        name: &str,
        arguments: &Map<String, Value>,
        context: &RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        // S2: reject unknown keys (e.g. forged `approved` or `token`) before touching any state.
        if let Err((code, message)) = mutating::validate_keys(name, arguments) {
            return Err(McpError::new(rmcp::model::ErrorCode(code as i32), message, None));
        }

        // Per-request capability check for MCP 2026-07-28: fail closed with `-32021`.
        let has_form_elicit = context.client_capabilities().is_some_and(|caps| {
            caps.elicitation
                .as_ref()
                .is_some_and(ElicitationCapability::supports_form)
        });
        if !has_form_elicit {
            let mut required = ClientCapabilities::default();
            required.elicitation = Some(ElicitationCapability::new().with_form(FormElicitationCapability::new()));
            return Err(McpError::missing_required_client_capability(required));
        }

        let raw_root = require_root(arguments)?;
        let canonical_root = match CutverRunner::canonicalize_root(raw_root) {
            Ok(path) => path,
            Err(err) => return Ok(CallToolResponse::Complete(failure_result(err))),
        };
        let args_digest = digest_arguments(arguments);
        let is_round_2 = request.request_state.is_some() || request.input_responses.is_some();

        if !is_round_2 {
            let server = self.clone();
            let tool_name = name.to_string();
            let args = arguments.clone();
            let planned = tokio::task::spawn_blocking(move || {
                // Hold the root lock only during planning so an abandoned MRTR request never leaks.
                let _probe_guard = match server.inner.locks.try_acquire(canonical_root, &tool_name) {
                    Ok(guard) => guard,
                    Err(busy) => return Ok(Err(busy)),
                };
                match mutating::build_plan(&server.inner.runner, &tool_name, &args) {
                    Ok(Ok(plan)) => Ok(Ok(plan)),
                    Ok(Err(err)) => Ok(Err(err)),
                    Err((code, message)) => Err((code, message)),
                }
            })
            .await
            .map_err(|err| McpError::internal_error(format!("plan task failed: {err}"), None))?;

            let plan = match planned {
                Ok(Ok(plan)) => plan,
                Ok(Err(err)) => return Ok(CallToolResponse::Complete(failure_result(err))),
                Err((code, message)) => return Err(McpError::new(rmcp::model::ErrorCode(code as i32), message, None)),
            };

            let elicit_params = planned_to_elicit_params(&plan);
            let (request_state, _) = plan.into_mrtr_pending(&self.inner.ledger, args_digest, Instant::now());
            let mut input_requests = BTreeMap::new();
            input_requests.insert(
                "approval".to_string(),
                InputRequest::Elicitation(ElicitRequest::new(elicit_params)),
            );
            return Ok(CallToolResponse::InputRequired(InputRequiredResult::new(
                Some(input_requests),
                Some(request_state),
            )));
        }

        // Round 2: validate `requestState` + `inputResponses.approval` and execute under lock.
        let Some(request_state) = request.request_state else {
            let err = AuthRefusal::InvalidNonce {
                detail: "MRTR retry requires string `requestState`".to_string(),
            }
            .into_contract_error();
            return Ok(CallToolResponse::Complete(failure_result(err)));
        };
        let Some(approval_val) = request.input_responses.as_ref().and_then(|map| map.get("approval")) else {
            let err = AuthRefusal::InvalidNonce {
                detail: "MRTR retry requires `inputResponses.approval`".to_string(),
            }
            .into_contract_error();
            return Ok(CallToolResponse::Complete(failure_result(err)));
        };
        let answer = match serde_json::from_value::<ElicitResult>(approval_val.clone()) {
            Ok(res) => elicit_result_to_answer(&res),
            Err(_) => parse_mrtr_elicitation_result(approval_val),
        };

        let server = self.clone();
        let tool_name = name.to_string();
        let outcome = tokio::task::spawn_blocking(move || {
            let _root_guard = if matches!(answer, ElicitationAnswer::Accepted { approved: true }) {
                match server.inner.locks.try_acquire(canonical_root.clone(), &tool_name) {
                    Ok(guard) => Some(guard),
                    Err(busy) => return RunOutcome::Failure(busy),
                }
            } else {
                None
            };
            let authorized = match server.inner.ledger.resolve_mrtr(
                &request_state,
                &tool_name,
                &canonical_root,
                &args_digest,
                answer,
                Instant::now(),
            ) {
                Ok(auth) => auth,
                Err(refusal) => return RunOutcome::Failure(refusal.into_contract_error()),
            };
            match authorized.apply(&server.inner.runner, &server.inner.ledger, Instant::now()) {
                Ok(applied) => applied.outcome,
                Err(refusal) => RunOutcome::Failure(refusal.into_contract_error()),
            }
        })
        .await
        .map_err(|err| McpError::internal_error(format!("apply task failed: {err}"), None))?;

        Ok(CallToolResponse::Complete(outcome_to_call_tool_result(outcome)))
    }

    async fn handle_legacy_mutation(
        &self,
        name: &str,
        arguments: &Map<String, Value>,
        context: &RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        if let Err((code, message)) = mutating::validate_keys(name, arguments) {
            return Err(McpError::new(rmcp::model::ErrorCode(code as i32), message, None));
        }

        // S5: fail closed when the legacy client did not declare form-mode elicitation.
        let supports = context
            .peer
            .supported_elicitation_modes()
            .contains(&ElicitationMode::Form);
        if !supports {
            let err = AuthRefusal::ElicitationUnsupported { tool: name.to_string() }.into_contract_error();
            return Ok(CallToolResponse::Complete(failure_result(err)));
        }

        let raw_root = require_root(arguments)?;
        let canonical_root = match CutverRunner::canonicalize_root(raw_root) {
            Ok(path) => path,
            Err(err) => return Ok(CallToolResponse::Complete(failure_result(err))),
        };
        let root_guard = match self.inner.locks.try_acquire(canonical_root, name) {
            Ok(guard) => guard,
            Err(busy) => return Ok(CallToolResponse::Complete(failure_result(busy))),
        };

        let server = self.clone();
        let tool_name = name.to_string();
        let args = arguments.clone();
        let planned =
            tokio::task::spawn_blocking(move || mutating::build_plan(&server.inner.runner, &tool_name, &args))
                .await
                .map_err(|err| McpError::internal_error(format!("plan task failed: {err}"), None))?;
        let plan = match planned {
            Ok(Ok(plan)) => plan,
            Ok(Err(err)) => return Ok(CallToolResponse::Complete(failure_result(err))),
            Err((code, message)) => return Err(McpError::new(rmcp::model::ErrorCode(code as i32), message, None)),
        };

        let elicit_params = planned_to_elicit_params(&plan);
        let answer = match context.peer.create_elicitation(elicit_params).await {
            Ok(res) => elicit_result_to_answer(&res),
            Err(ServiceError::Cancelled { .. }) => ElicitationAnswer::Cancelled,
            Err(err) => ElicitationAnswer::ProtocolError(format!("elicitation/create failed: {err}")),
        };
        let authorized = match plan.authorize(true, &self.inner.ledger, Instant::now(), |_| answer) {
            Ok(auth) => auth,
            Err(refusal) => {
                return Ok(CallToolResponse::Complete(failure_result(
                    refusal.into_contract_error(),
                )));
            }
        };

        let server = self.clone();
        let outcome = tokio::task::spawn_blocking(move || {
            let _guard = root_guard;
            match authorized.apply(&server.inner.runner, &server.inner.ledger, Instant::now()) {
                Ok(applied) => applied.outcome,
                Err(refusal) => RunOutcome::Failure(refusal.into_contract_error()),
            }
        })
        .await
        .map_err(|err| McpError::internal_error(format!("apply task failed: {err}"), None))?;

        Ok(CallToolResponse::Complete(outcome_to_call_tool_result(outcome)))
    }
}

fn is_modern_request(context: &RequestContext<RoleServer>) -> bool {
    if let Some(version) = context.meta.protocol_version() {
        return version.as_str() >= ProtocolVersion::V_2026_07_28.as_str();
    }
    context.peer.peer_info().is_none()
}

fn require_root(arguments: &Map<String, Value>) -> Result<&str, McpError> {
    crate::args::require_str(arguments, "root")
        .map_err(|(code, message)| McpError::new(rmcp::model::ErrorCode(code as i32), message, None))
}

fn failure_result(err: crate::runner::ContractError) -> rmcp::model::CallToolResult {
    outcome_to_call_tool_result(RunOutcome::Failure(err))
}

fn json_to_call_tool_result(val: Value) -> rmcp::model::CallToolResult {
    serde_json::from_value(val.clone()).unwrap_or_else(|_| rmcp::model::CallToolResult::structured(val))
}

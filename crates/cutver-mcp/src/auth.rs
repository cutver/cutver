//! Human authorization type-state (`Planned -> Authorized -> Applied`) for mutating tools (`#324` S2, S4, S5).
//!
//! Structural invariant (CONTRACT.md Pillar V.5, ADR-0010 Decision #3):
//! - A mutating tool never accepts an approval flag, token, or environment override.
//! - [`Planned`] can only transition to [`Authorized`] via [`Planned::authorize`], which requires a
//!   client that declared `capabilities.elicitation` and a positive human answer (`action == "accept"`
//!   with `content.approved == true`) to an `elicitation/create` request carrying the rendered plan.
//! - [`Authorized`] carries a single-use, time-bounded [`Nonce`] bound to `(tool, canonical_root,
//!   plan_digest)` and is consumed by value in [`Authorized::apply`], verified against [`NonceLedger`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::runner::{ContractError, CutverRunner, RunOutcome};

/// How long a minted authorization nonce stays valid before expiring.
pub const NONCE_TTL: Duration = Duration::from_secs(60);

/// How a mutating CLI command emits its stdout once authorized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecMode {
    Json,
    Text,
}

/// Human decision returned by the MCP client in response to `elicitation/create`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElicitationAnswer {
    Accepted { approved: bool },
    Declined,
    Cancelled,
    ProtocolError(String),
}

/// Typed refusal returned when authorization does not complete (never a silent fallback, S5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthRefusal {
    ElicitationUnsupported { tool: String },
    Declined { tool: String },
    Cancelled { tool: String },
    ProtocolError { tool: String, detail: String },
    InvalidNonce { detail: String },
}

impl AuthRefusal {
    pub fn into_contract_error(self) -> ContractError {
        match self {
            Self::ElicitationUnsupported { tool } => ContractError {
                code: "elicitation_unsupported".to_string(),
                exit_code: 1,
                message: format!(
                    "mutating tool '{tool}' refused: the MCP client did not declare `capabilities.elicitation` during `initialize`. cutver-mcp requires explicit human authorization via `elicitation/create` and provides no flag, environment variable, or token fallback."
                ),
            },
            Self::Declined { tool } => ContractError {
                code: "authorization_declined".to_string(),
                exit_code: 1,
                message: format!("mutating tool '{tool}' was declined by the human reviewer; nothing was modified."),
            },
            Self::Cancelled { tool } => ContractError {
                code: "authorization_cancelled".to_string(),
                exit_code: 1,
                message: format!(
                    "mutating tool '{tool}' authorization was cancelled before approval; nothing was modified."
                ),
            },
            Self::ProtocolError { tool, detail } => ContractError {
                code: "elicitation_failed".to_string(),
                exit_code: 1,
                message: format!("mutating tool '{tool}' failed during elicitation: {detail}"),
            },
            Self::InvalidNonce { detail } => ContractError {
                code: "authorization_invalid".to_string(),
                exit_code: 1,
                message: format!("authorization check refused execution: {detail}"),
            },
        }
    }
}

/// Single-use authorization nonce bound to one `(tool, root, plan_digest)` and expiry.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Nonce(String);

struct NonceRecord {
    tool: String,
    root: PathBuf,
    plan_digest: String,
    expires_at: Instant,
    used: bool,
}

#[derive(Default)]
struct LedgerInner {
    seq: u64,
    records: HashMap<Nonce, NonceRecord>,
}

/// Thread-safe server-owned ledger that mints and verifies single-use authorization nonces without
/// holding any lock across elicitation I/O or subprocess execution.
#[derive(Default)]
pub struct NonceLedger {
    inner: Mutex<LedgerInner>,
}

impl NonceLedger {
    fn mint(&self, tool: &str, root: &Path, plan_digest: &str, now: Instant) -> Nonce {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.seq = guard.seq.wrapping_add(1);
        let nonce = Nonce(format!("elicit-{}-{plan_digest}", guard.seq));
        guard.records.insert(
            nonce.clone(),
            NonceRecord {
                tool: tool.to_string(),
                root: root.to_path_buf(),
                plan_digest: plan_digest.to_string(),
                expires_at: now + NONCE_TTL,
                used: false,
            },
        );
        nonce
    }

    fn consume(
        &self,
        nonce: &Nonce,
        tool: &str,
        root: &Path,
        plan_digest: &str,
        now: Instant,
    ) -> Result<(), AuthRefusal> {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        let Some(rec) = guard.records.get_mut(nonce) else {
            return Err(AuthRefusal::InvalidNonce {
                detail: "unknown authorization nonce".to_string(),
            });
        };
        if rec.used {
            return Err(AuthRefusal::InvalidNonce {
                detail: "authorization nonce has already been consumed".to_string(),
            });
        }
        if now > rec.expires_at {
            return Err(AuthRefusal::InvalidNonce {
                detail: "authorization nonce expired before execution".to_string(),
            });
        }
        if rec.tool != tool || rec.root != root || rec.plan_digest != plan_digest {
            return Err(AuthRefusal::InvalidNonce {
                detail: "authorization nonce binding mismatch (tool, root, or plan digest changed)".to_string(),
            });
        }
        rec.used = true;
        Ok(())
    }
}

/// Stage 1 of the authorization type-state: a read-only plan has been computed and digested, but no
/// mutation is permitted yet.
#[derive(Debug, Clone)]
pub struct Planned {
    tool: String,
    root: PathBuf,
    plan_summary: String,
    plan_digest: String,
    argv: Vec<String>,
    mode: ExecMode,
}

/// Stage 2 of the authorization type-state: a human accepted the rendered plan through
/// `elicitation/create` and a bound single-use nonce was minted.
#[derive(Debug)]
pub struct Authorized {
    tool: String,
    root: PathBuf,
    plan_digest: String,
    nonce: Nonce,
    argv: Vec<String>,
    mode: ExecMode,
}

/// Stage 3 of the authorization type-state: the authorized CLI mutation ran once.
#[derive(Debug)]
pub struct Applied {
    pub outcome: RunOutcome,
}

impl Planned {
    pub fn new(
        tool: impl Into<String>,
        root: PathBuf,
        plan_summary: impl Into<String>,
        argv: Vec<String>,
        mode: ExecMode,
    ) -> Self {
        let tool = tool.into();
        let plan_summary = plan_summary.into();
        let plan_digest = digest_plan(&tool, &root, &plan_summary, &argv);
        Self {
            tool,
            root,
            plan_summary,
            plan_digest,
            argv,
            mode,
        }
    }

    /// Builds the MCP `elicitation/create` `params` payload presenting the plan to the human.
    pub fn elicitation_params(&self) -> Value {
        let message = format!(
            "Authorize cutver mutating tool `{}`\nRepository: {}\nPlan digest: {}\n\n{}",
            self.tool,
            self.root.display(),
            self.plan_digest,
            self.plan_summary
        );
        json!({
            "message": message,
            "requestedSchema": {
                "type": "object",
                "required": ["approved"],
                "properties": {
                    "approved": {
                        "type": "boolean",
                        "title": "Approve this cutver mutation",
                        "description": "Confirm that you reviewed the plan above and authorize cutver to execute it."
                    }
                }
            }
        })
    }

    /// Transitions `Planned -> Authorized` only when the client supports elicitation and the human
    /// explicitly accepts the rendered plan.
    pub fn authorize<F>(
        self,
        client_supports_elicitation: bool,
        ledger: &NonceLedger,
        now: Instant,
        elicit: F,
    ) -> Result<Authorized, AuthRefusal>
    where
        F: FnOnce(Value) -> ElicitationAnswer,
    {
        if !client_supports_elicitation {
            return Err(AuthRefusal::ElicitationUnsupported { tool: self.tool });
        }
        let params = self.elicitation_params();
        match elicit(params) {
            ElicitationAnswer::Accepted { approved: true } => {
                let nonce = ledger.mint(&self.tool, &self.root, &self.plan_digest, now);
                Ok(Authorized {
                    tool: self.tool,
                    root: self.root,
                    plan_digest: self.plan_digest,
                    nonce,
                    argv: self.argv,
                    mode: self.mode,
                })
            }
            ElicitationAnswer::Accepted { approved: false } | ElicitationAnswer::Declined => {
                Err(AuthRefusal::Declined { tool: self.tool })
            }
            ElicitationAnswer::Cancelled => Err(AuthRefusal::Cancelled { tool: self.tool }),
            ElicitationAnswer::ProtocolError(detail) => Err(AuthRefusal::ProtocolError {
                tool: self.tool,
                detail,
            }),
        }
    }
}

impl Authorized {
    /// Transitions `Authorized -> Applied` by consuming `self` and the bound single-use nonce.
    pub fn apply(self, runner: &CutverRunner, ledger: &NonceLedger, now: Instant) -> Result<Applied, AuthRefusal> {
        ledger.consume(&self.nonce, &self.tool, &self.root, &self.plan_digest, now)?;
        let outcome = match self.mode {
            ExecMode::Json => runner.run_json(&self.root, &self.argv, false),
            ExecMode::Text => runner.run_text(&self.root, &self.argv),
        };
        Ok(Applied { outcome })
    }
}

/// Parses an MCP client's JSON-RPC response to `elicitation/create`.
pub fn parse_elicitation_response(response: &Value) -> ElicitationAnswer {
    if let Some(err) = response.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("client returned an error for elicitation/create");
        return ElicitationAnswer::ProtocolError(msg.to_string());
    }
    let Some(result) = response.get("result") else {
        return ElicitationAnswer::ProtocolError("missing `result` in elicitation/create response".to_string());
    };
    match result.get("action").and_then(Value::as_str) {
        Some("accept") => {
            let approved = result
                .get("content")
                .and_then(|c| c.get("approved"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            ElicitationAnswer::Accepted { approved }
        }
        Some("decline") => ElicitationAnswer::Declined,
        Some("cancel") => ElicitationAnswer::Cancelled,
        other => ElicitationAnswer::ProtocolError(format!("unexpected elicitation action {other:?}")),
    }
}

/// Deterministic 128-bit FNV-1a hex digest binding the nonce to tool, canonical root, plan text,
/// and exact CLI argv (zero extra dependencies).
fn digest_plan(tool: &str, root: &Path, summary: &str, argv: &[String]) -> String {
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u128::from(b);
            hash = hash.wrapping_mul(PRIME);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(PRIME);
    };
    feed(tool.as_bytes());
    feed(root.to_string_lossy().as_bytes());
    feed(summary.as_bytes());
    for arg in argv {
        feed(arg.as_bytes());
    }
    format!("{hash:032x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nonce_is_single_use_and_bound_to_tool_root_digest_and_ttl() {
        let ledger = NonceLedger::default();
        let now = Instant::now();
        let root = PathBuf::from("/repo");
        let nonce = ledger.mint("release_bump", &root, "abc123", now);

        // Wrong tool, root, or digest is refused without consuming the nonce.
        assert!(matches!(
            ledger.consume(&nonce, "release_publish", &root, "abc123", now),
            Err(AuthRefusal::InvalidNonce { .. })
        ));
        assert!(matches!(
            ledger.consume(&nonce, "release_bump", Path::new("/other"), "abc123", now),
            Err(AuthRefusal::InvalidNonce { .. })
        ));
        assert!(matches!(
            ledger.consume(&nonce, "release_bump", &root, "tampered", now),
            Err(AuthRefusal::InvalidNonce { .. })
        ));

        // Expired nonce is refused.
        let expired = now + NONCE_TTL + Duration::from_secs(1);
        assert!(matches!(
            ledger.consume(&nonce, "release_bump", &root, "abc123", expired),
            Err(AuthRefusal::InvalidNonce { .. })
        ));

        // Valid consumption succeeds once, then replay is refused.
        assert!(ledger.consume(&nonce, "release_bump", &root, "abc123", now).is_ok());
        assert!(matches!(
            ledger.consume(&nonce, "release_bump", &root, "abc123", now),
            Err(AuthRefusal::InvalidNonce { .. })
        ));
    }

    #[test]
    fn client_without_elicitation_is_refused_without_invoking_callback() {
        let ledger = NonceLedger::default();
        let planned = Planned::new(
            "release_bump",
            PathBuf::from("/repo"),
            "plan",
            vec!["release".into()],
            ExecMode::Json,
        );
        let result = planned.authorize(false, &ledger, Instant::now(), |_| {
            panic!("elicitor must not be called when client lacks elicitation capability");
        });
        assert!(matches!(result, Err(AuthRefusal::ElicitationUnsupported { .. })));
    }
}

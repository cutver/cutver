//! MCP `2026-07-28` Multi Round-Trip Request (MRTR) pending-plan authorization helpers (`#531`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Map, Value};

use super::{AuthRefusal, Authorized, ElicitationAnswer, ExecMode, NONCE_TTL, NonceLedger, Planned};

pub(super) struct MrtrPendingRecord {
    pub(super) tool: String,
    pub(super) root: PathBuf,
    pub(super) args_digest: String,
    pub(super) plan_digest: String,
    pub(super) argv: Vec<String>,
    pub(super) mode: ExecMode,
    pub(super) expires_at: Instant,
    pub(super) used: bool,
}

impl NonceLedger {
    pub(super) fn mint_mrtr_pending(&self, planned: Planned, args_digest: String, now: Instant) -> String {
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.seq = guard.seq.wrapping_add(1);
        let state = format!("mrtr-{}-{}", guard.seq, planned.plan_digest);
        guard.mrtr_pending.insert(
            state.clone(),
            MrtrPendingRecord {
                tool: planned.tool,
                root: planned.root,
                args_digest,
                plan_digest: planned.plan_digest,
                argv: planned.argv,
                mode: planned.mode,
                expires_at: now + NONCE_TTL,
                used: false,
            },
        );
        state
    }

    /// Consumes a single-use MRTR `requestState` and transitions to [`Authorized`] when the
    /// binding matches and the human approved the request.
    pub fn resolve_mrtr(
        &self,
        request_state: &str,
        tool: &str,
        root: &Path,
        args_digest: &str,
        answer: ElicitationAnswer,
        now: Instant,
    ) -> Result<Authorized, AuthRefusal> {
        let (plan_digest, argv, mode) = {
            let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            let Some(rec) = guard.mrtr_pending.get_mut(request_state) else {
                return Err(AuthRefusal::InvalidNonce {
                    detail: "unknown MRTR requestState".to_string(),
                });
            };
            if rec.used {
                return Err(AuthRefusal::InvalidNonce {
                    detail: "MRTR requestState has already been consumed".to_string(),
                });
            }
            if now > rec.expires_at {
                return Err(AuthRefusal::InvalidNonce {
                    detail: "MRTR requestState expired before retry".to_string(),
                });
            }
            // Mark single-use before checking binding or outcome so a tampered, declined, or
            // cancelled token can never be replayed.
            rec.used = true;
            if rec.tool != tool || rec.root != root || rec.args_digest != args_digest {
                return Err(AuthRefusal::InvalidNonce {
                    detail: "MRTR requestState binding mismatch (tool, root, or arguments changed)".to_string(),
                });
            }
            (rec.plan_digest.clone(), rec.argv.clone(), rec.mode)
        };

        match answer {
            ElicitationAnswer::Accepted { approved: true } => {
                let nonce = self.mint(tool, root, &plan_digest, now);
                Ok(Authorized {
                    tool: tool.to_string(),
                    root: root.to_path_buf(),
                    plan_digest,
                    nonce,
                    argv,
                    mode,
                })
            }
            ElicitationAnswer::Accepted { approved: false } | ElicitationAnswer::Declined => {
                Err(AuthRefusal::Declined { tool: tool.to_string() })
            }
            ElicitationAnswer::Cancelled => Err(AuthRefusal::Cancelled { tool: tool.to_string() }),
            ElicitationAnswer::ProtocolError(detail) => Err(AuthRefusal::ProtocolError {
                tool: tool.to_string(),
                detail,
            }),
        }
    }
}

impl Planned {
    /// Registers this plan inside `ledger` for a `2026-07-28` MRTR round trip and returns the
    /// opaque single-use `requestState` paired with its form-mode elicitation parameters.
    pub fn into_mrtr_pending(self, ledger: &NonceLedger, args_digest: String, now: Instant) -> (String, Value) {
        let params = self.elicitation_params();
        let state = ledger.mint_mrtr_pending(self, args_digest, now);
        (state, params)
    }
}

/// Parses a direct `ElicitResult` object carried in `2026-07-28` `params.inputResponses`.
pub fn parse_mrtr_elicitation_result(result: &Value) -> ElicitationAnswer {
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

/// Computes a deterministic 128-bit FNV-1a hex digest over tool arguments (sorted object keys).
pub fn digest_arguments(arguments: &Map<String, Value>) -> String {
    let canonical = canonicalize_json(&Value::Object(arguments.clone()));
    let encoded = serde_json::to_string(&canonical).unwrap_or_default();
    let mut hash: u128 = 0x6c62272e07bb014262b821756295c58d;
    const PRIME: u128 = 0x0000000001000000000000000000013b;
    for &b in encoded.as_bytes() {
        hash ^= u128::from(b);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:032x}")
}

fn canonicalize_json(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let sorted: BTreeMap<String, Value> = map.iter().map(|(k, v)| (k.clone(), canonicalize_json(v))).collect();
            let mut out = Map::with_capacity(sorted.len());
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize_json).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn mrtr_pending_state_is_single_use_ttl_bound_and_detects_argument_tampering() {
        let ledger = NonceLedger::default();
        let now = Instant::now();
        let root = PathBuf::from("/repo");

        let make_state = || {
            let planned = Planned::new(
                "gate_add",
                root.clone(),
                "plan",
                vec!["gate".into(), "add".into()],
                ExecMode::Json,
            );
            planned.into_mrtr_pending(&ledger, "args-a".to_string(), now).0
        };

        // Expired state is refused.
        let expired_state = make_state();
        let later = now + NONCE_TTL + Duration::from_secs(1);
        assert!(matches!(
            ledger.resolve_mrtr(
                &expired_state,
                "gate_add",
                &root,
                "args-a",
                ElicitationAnswer::Accepted { approved: true },
                later
            ),
            Err(AuthRefusal::InvalidNonce { .. })
        ));

        // Tampered arguments are refused and burn the state.
        let tampered_state = make_state();
        assert!(matches!(
            ledger.resolve_mrtr(
                &tampered_state,
                "gate_add",
                &root,
                "args-evil",
                ElicitationAnswer::Accepted { approved: true },
                now
            ),
            Err(AuthRefusal::InvalidNonce { .. })
        ));
        assert!(matches!(
            ledger.resolve_mrtr(
                &tampered_state,
                "gate_add",
                &root,
                "args-a",
                ElicitationAnswer::Accepted { approved: true },
                now
            ),
            Err(AuthRefusal::InvalidNonce { .. })
        ));

        // Valid accept succeeds once and replay is refused.
        let ok_state = make_state();
        assert!(
            ledger
                .resolve_mrtr(
                    &ok_state,
                    "gate_add",
                    &root,
                    "args-a",
                    ElicitationAnswer::Accepted { approved: true },
                    now
                )
                .is_ok()
        );
        assert!(matches!(
            ledger.resolve_mrtr(
                &ok_state,
                "gate_add",
                &root,
                "args-a",
                ElicitationAnswer::Accepted { approved: true },
                now
            ),
            Err(AuthRefusal::InvalidNonce { .. })
        ));
    }
}

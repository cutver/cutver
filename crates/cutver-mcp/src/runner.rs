//! Spawning and contract-decoding layer for the installed `cutver` CLI (`#324` S1, S6, S9, S10).
//!
//! `CutverRunner` never changes the server's current directory, never injects ambient secrets, and
//! detaches stdin on every child invocation. Every non-zero failure from `cutver` is mapped to the
//! documented `{code, exitCode, message}` contract shape.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Typed contract failure returned by `cutver --json` on stderr, or synthesized when the binary
/// cannot be spawned or emits an unparseable response (S10).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContractError {
    pub code: String,
    #[serde(rename = "exitCode")]
    pub exit_code: i32,
    pub message: String,
}

/// Decoded outcome of one CLI invocation.
#[derive(Debug, Clone)]
pub enum RunOutcome {
    /// Structured JSON document returned on stdout (exit `0`, or exit `2` for `doctor` drift).
    Json { exit_code: i32, payload: Value },
    /// Plain-text stdout result (`field` names the structuredContent key, e.g. `"url"` or `"output"`).
    Text {
        exit_code: i32,
        text: String,
        field: &'static str,
    },
    /// Typed failure envelope parsed from stderr (or synthesized on spawn/parse failure).
    Failure(ContractError),
}

/// Drives an installed `cutver` binary without linking `cutver-core` or `clap`.
#[derive(Debug, Clone)]
pub struct CutverRunner {
    binary: PathBuf,
}

impl CutverRunner {
    /// Creates a runner pointing at an explicit binary path or `"cutver"` resolved via `PATH`.
    pub fn new(binary: Option<PathBuf>) -> Self {
        Self {
            binary: binary.unwrap_or_else(|| PathBuf::from("cutver")),
        }
    }

    /// Probes `cutver --version` for `initialize` skew reporting (`#324` S10).
    pub fn probe_version(&self) -> Result<String, String> {
        let output = Command::new(&self.binary)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|err| format!("failed to execute '{} --version': {err}", self.binary.display()))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(format!(
                "'{} --version' exited with {}: {stderr}",
                self.binary.display(),
                output.status
            ));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    /// Canonicalizes a caller-supplied repository root without modifying the server's CWD (S6).
    pub fn canonicalize_root(raw: &str) -> Result<PathBuf, ContractError> {
        if raw.trim().is_empty() {
            return Err(ContractError {
                code: "invalid_root".to_string(),
                exit_code: 1,
                message: "workspace `root` must be a non-empty directory path".to_string(),
            });
        }
        let canonical = std::fs::canonicalize(Path::new(raw)).map_err(|err| ContractError {
            code: "invalid_root".to_string(),
            exit_code: 1,
            message: format!("could not resolve workspace root '{raw}': {err}"),
        })?;
        if !canonical.is_dir() {
            return Err(ContractError {
                code: "invalid_root".to_string(),
                exit_code: 1,
                message: format!("workspace root '{}' is not a directory", canonical.display()),
            });
        }
        Ok(canonical)
    }

    /// Executes a `--json` command against `root` and parses its stdout object (or stderr error
    /// envelope). `accept_exit_2` is enabled for `doctor --json`, where exit `2` reports drift as
    /// valid JSON data rather than an error envelope.
    pub fn run_json(&self, root: &Path, args: &[String], accept_exit_2: bool) -> RunOutcome {
        let output = match self.spawn(root, args) {
            Ok(out) => out,
            Err(err) => return RunOutcome::Failure(err),
        };
        let exit_code = output.status.code().unwrap_or(1);
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        if exit_code == 0 || (accept_exit_2 && exit_code == 2) {
            match serde_json::from_str::<Value>(&stdout) {
                Ok(payload) => RunOutcome::Json { exit_code, payload },
                Err(err) => RunOutcome::Failure(ContractError {
                    code: "contract_parse".to_string(),
                    exit_code: 1,
                    message: format!(
                        "could not parse JSON from `{}` (exit {exit_code}): {err}; stdout={stdout:?}",
                        args.join(" ")
                    ),
                }),
            }
        } else {
            RunOutcome::Failure(parse_stderr_error(&stderr, exit_code))
        }
    }

    /// Executes a plain-text command returning `structuredContent.output`.
    pub fn run_text(&self, root: &Path, args: &[String]) -> RunOutcome {
        self.run_text_field(root, args, "output")
    }

    /// Executes a plain-text URL command (`repo open --print-url`) returning `structuredContent.url`.
    pub fn run_url(&self, root: &Path, args: &[String]) -> RunOutcome {
        self.run_text_field(root, args, "url")
    }

    fn run_text_field(&self, root: &Path, args: &[String], field: &'static str) -> RunOutcome {
        let output = match self.spawn(root, args) {
            Ok(out) => out,
            Err(err) => return RunOutcome::Failure(err),
        };
        let exit_code = output.status.code().unwrap_or(1);
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        if exit_code == 0 {
            RunOutcome::Text {
                exit_code,
                text: stdout,
                field,
            }
        } else {
            RunOutcome::Failure(parse_stderr_error(&stderr, exit_code))
        }
    }

    fn spawn(&self, root: &Path, args: &[String]) -> Result<std::process::Output, ContractError> {
        // `--no-ci` ensures CI environment variables inherited from a runner never divert output
        // or annotations while the MCP server drives the CLI.
        Command::new(&self.binary)
            .arg("--root")
            .arg(root)
            .arg("--no-ci")
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|err| ContractError {
                code: "spawn".to_string(),
                exit_code: 1,
                message: format!("failed to execute '{}': {err}", self.binary.display()),
            })
    }
}

/// Decodes cutver's documented stderr JSON error envelope (`{"schemaVersion":1,"error":{...}}`)
/// and falls back to a synthesized contract error when a command does not emit JSON stderr.
fn parse_stderr_error(stderr: &str, exit_code: i32) -> ContractError {
    if let Ok(parsed) = serde_json::from_str::<Value>(stderr)
        && let Some(err) = parsed.get("error")
        && let (Some(code), Some(message)) = (
            err.get("code").and_then(Value::as_str),
            err.get("message").and_then(Value::as_str),
        )
    {
        let reported_exit = err
            .get("exitCode")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(exit_code);
        return ContractError {
            code: code.to_string(),
            exit_code: reported_exit,
            message: message.to_string(),
        };
    }
    ContractError {
        code: "cli".to_string(),
        exit_code,
        message: if stderr.is_empty() {
            format!("cutver exited with code {exit_code} and wrote nothing to stderr")
        } else {
            stderr.to_string()
        },
    }
}

/// Converts a [`RunOutcome`] into an MCP `tools/call` result object (`content` + `structuredContent`
/// + `isError`).
pub fn outcome_to_tool_result(outcome: RunOutcome) -> Value {
    match outcome {
        RunOutcome::Json { exit_code, payload } => {
            let text = serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
            json!({
                "content": [{ "type": "text", "text": text }],
                "structuredContent": {
                    "exitCode": exit_code,
                    "data": payload
                },
                "isError": false
            })
        }
        RunOutcome::Text { exit_code, text, field } => {
            let mut structured = serde_json::Map::new();
            structured.insert("exitCode".to_string(), json!(exit_code));
            structured.insert(field.to_string(), Value::String(text.clone()));
            json!({
                "content": [{ "type": "text", "text": text }],
                "structuredContent": Value::Object(structured),
                "isError": false
            })
        }
        RunOutcome::Failure(err) => {
            let text = serde_json::to_string(&err).unwrap_or_else(|_| err.message.clone());
            json!({
                "content": [{ "type": "text", "text": text }],
                "structuredContent": {
                    "error": err
                },
                "isError": true
            })
        }
    }
}

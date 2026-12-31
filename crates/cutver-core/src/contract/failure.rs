//! The canonical failure envelope shared by CLI, MCP, and `cutver-app` (#498, ADR-0023).

use serde::Serialize;

use super::Versioned;

/// The class a failure belongs to. `code` is a stable machine string, not a message: it names the
/// subsystem, so a consumer can branch without matching prose, and it grows additively.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureCode {
    Attest,
    Bump,
    Changelog,
    ChangelogCheck,
    Config,
    Doctor,
    External,
    Init,
    NotesSync,
    Open,
    Plan,
    Plugin,
    Promote,
    Publish,
    Report,
}

impl FailureCode {
    /// The stable, lowercase snake_case string the envelope carries in `error.code`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Attest => "attest",
            Self::Bump => "bump",
            Self::Changelog => "changelog",
            Self::ChangelogCheck => "changelog_check",
            Self::Config => "config",
            Self::Doctor => "doctor",
            Self::External => "external",
            Self::Init => "init",
            Self::NotesSync => "notes_sync",
            Self::Open => "open",
            Self::Plan => "plan",
            Self::Plugin => "plugin",
            Self::Promote => "promote",
            Self::Publish => "publish",
            Self::Report => "report",
        }
    }

    /// The process exit code this failure produces, which the envelope repeats as `exitCode`.
    ///
    /// It is always `1`: `2` is drift, and drift is an outcome `doctor` reports as data rather than
    /// a failure, while a usage error never reaches this module because clap exits first.
    pub fn exit_code(self) -> u8 {
        1
    }
}

/// The envelope's `error` key. Field order is part of the contract: `code`, `exitCode`, `message`.
#[derive(Serialize)]
struct FailureJson<'a> {
    error: FailureBody<'a>,
}

#[derive(Serialize)]
struct FailureBody<'a> {
    code: &'a str,
    #[serde(rename = "exitCode")]
    exit_code: u8,
    message: &'a str,
}

/// Renders the compact envelope:
/// `{"schemaVersion":1,"error":{"code":"…","exitCode":1,"message":"…"}}`.
pub fn render_failure(code: FailureCode, message: &str) -> Result<String, serde_json::Error> {
    let payload = FailureJson {
        error: FailureBody {
            code: code.as_str(),
            exit_code: code.exit_code(),
            message,
        },
    };
    serde_json::to_string(&Versioned::new(&payload))
}

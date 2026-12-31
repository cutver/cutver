//! Supervised process execution port with explicit environment allowlists and cancellation.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::contract::{CancellationToken, EventSink};

/// Specification for executing an external command under explicit directory and env boundaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env_allowlist: BTreeMap<String, String>,
    pub timeout: Option<Duration>,
}

/// Captured result of running a [`ProcessSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

/// Internal command type routed through the `ports::process` chokepoint.
pub(crate) type HostCommand = Command;

/// Constructs a [`HostCommand`] through the `ports::process` chokepoint.
pub(crate) fn build_command(program: impl AsRef<std::ffi::OsStr>) -> HostCommand {
    Command::new(program)
}

/// Hexagonal boundary for executing external hooks, preflight checks, and publish commands.
pub trait ProcessExecutor: Send + Sync {
    /// Runs `spec`, honoring optional cooperative cancellation and streaming sink.
    fn run(
        &self,
        spec: &ProcessSpec,
        cancel: Option<&CancellationToken>,
        sink: Option<&dyn EventSink>,
    ) -> io::Result<ProcessResult>;
}

/// Default OS adapter executing commands with `.env_clear()` and explicit env allowlists.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsProcessExecutor;

impl ProcessExecutor for OsProcessExecutor {
    fn run(
        &self,
        spec: &ProcessSpec,
        cancel: Option<&CancellationToken>,
        _sink: Option<&dyn EventSink>,
    ) -> io::Result<ProcessResult> {
        if cancel.is_some_and(CancellationToken::is_cancelled) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "process execution cancelled before spawn",
            ));
        }
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .current_dir(&spec.cwd)
            .env_clear()
            .envs(&spec.env_allowlist)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let output = cmd.output()?;
        Ok(ProcessResult {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            timed_out: false,
        })
    }
}

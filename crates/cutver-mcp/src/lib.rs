//! `cutver-mcp`: stdio Model Context Protocol adapter for the installed `cutver` CLI
//! (ADR-0010, ADR-0020, `#324`, `#531`).
//!
//! ## Architectural boundary
//!
//! This crate links neither `cutver-core` nor `clap` (`tests/engine_surface.rs` enforces this).
//! Protocol framing, dual-era version negotiation (`2026-07-28` + `2025-11-25` / `2025-06-18`),
//! `server/discover`, MRTR `input_required`, and legacy server-initiated `elicitation/create` are
//! powered by the official `rmcp` Rust SDK over stdio only (ADR-0020).
//!
//! Every tool call executes the installed `cutver` binary via `--root <PATH> --no-ci` and decodes
//! its versioned JSON machine contract (`schemaVersion: 1`).
//!
//! ## MCP Conformance (`#324` S11, `#531`)
//!
//! **Implemented (stdio, newline-delimited JSON-RPC 2.0 via `rmcp 3.17.1`):**
//! - Modern `2026-07-28` stateless mode (`_meta["io.modelcontextprotocol/protocolVersion"]`,
//!   `server/discover`, `resultType`, `ttlMs`/`cacheScope`, `_meta["io.modelcontextprotocol/serverInfo"]`,
//!   MRTR `input_required` human approval, `-32021`/`-32022`/`-32602` error codes)
//! - Legacy `2025-11-25` and `2025-06-18` handshake mode (`initialize`, `notifications/initialized`,
//!   `notifications/cancelled`, `ping`, server-initiated `elicitation/create`, `-32002` resource-not-found)
//! - `tools/list` and concurrent `tools/call` dispatch for all 9 read-only tools and 11 mutating tools
//! - Per-root non-blocking mutation locking (`S6`): distinct canonical roots run in parallel while
//!   a second mutating call on the same repository (within this server or in another `cutver-mcp`
//!   process) answers `busy` immediately without queueing
//! - `resources/list` and `resources/read` (`cutver://server/info`)
//!
//! **Deliberately not implemented:**
//! - HTTP/SSE transport
//! - JSON-RPC batch arrays
//! - `prompts/*`, `sampling/*`, `logging/*`
//! - External `cutver-<name>` subcommands and browser-launching `open` commands (S8)

pub mod args;
pub mod auth;
mod handler;
pub mod locks;
pub mod mutating;
pub mod protocol;
pub mod runner;
pub mod tools;

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use rmcp::ServiceExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::auth::NonceLedger;
use crate::locks::RootLocks;
use crate::runner::CutverRunner;

/// Server version reported during `initialize` / `server/discover` and in `cutver://server/info`.
pub const SERVER_VERSION: &str = env!("CARGO_PKG_VERSION");

struct ServerInner {
    runner: CutverRunner,
    cli_version: Option<String>,
    cli_probe_error: Option<String>,
    ledger: NonceLedger,
    locks: RootLocks,
}

/// Shareable stdio MCP server implementing `rmcp::ServerHandler` with server-owned authorization
/// and per-root locking state.
#[derive(Clone)]
pub struct Server {
    inner: Arc<ServerInner>,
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
            inner: Arc::new(ServerInner {
                runner,
                cli_version,
                cli_probe_error,
                ledger: NonceLedger::default(),
                locks,
            }),
        }
    }

    /// Returns a handle to the server's per-root lock table.
    pub fn locks(&self) -> &RootLocks {
        &self.inner.locks
    }

    /// Serves MCP over the current process's stdin/stdout using `rmcp`'s stdio transport.
    pub async fn serve_stdio(self) -> io::Result<()> {
        let running = self
            .serve(rmcp::transport::io::stdio())
            .await
            .map_err(io::Error::other)?;
        running.waiting().await.map_err(io::Error::other)?;
        Ok(())
    }

    /// Bridges synchronous `reader` and `writer` streams onto an in-memory duplex transport driven
    /// by `rmcp`. Used by wire-level integration tests.
    pub fn run_loop<R: Read + Send, W: Write + Send>(&mut self, mut reader: R, mut writer: W) -> io::Result<()> {
        let server = self.clone();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let handle = rt.handle().clone();
        let (server_io, client_io) = tokio::io::duplex(64 * 1024);
        let (mut client_read, mut client_write) = tokio::io::split(client_io);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();

        std::thread::scope(|scope| {
            let reader_thread = scope.spawn(move || -> io::Result<()> {
                let mut buf = [0u8; 8192];
                loop {
                    let n = reader.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    handle.block_on(client_write.write_all(&buf[..n]))?;
                }
                let _ = handle.block_on(client_write.shutdown());
                Ok(())
            });

            let writer_thread = scope.spawn(move || -> io::Result<()> {
                while let Some(chunk) = rx.blocking_recv() {
                    writer.write_all(&chunk)?;
                    writer.flush()?;
                }
                Ok(())
            });

            rt.block_on(async move {
                let read_task = tokio::spawn(async move {
                    let mut buf = [0u8; 8192];
                    loop {
                        match client_read.read(&mut buf).await {
                            Ok(0) => break,
                            Ok(n) => {
                                if tx.send(buf[..n].to_vec()).is_err() {
                                    break;
                                }
                            }
                            Err(err) => return Err(err),
                        }
                    }
                    Ok::<(), io::Error>(())
                });

                match server.serve(server_io).await {
                    Ok(running) => {
                        let _ = running.waiting().await;
                    }
                    Err(err) => {
                        // A client closing stdin right after a bootstrap `server/discover` probe
                        // ends the pre-lifecycle loop cleanly rather than failing the I/O bridge.
                        if !matches!(err, rmcp::service::ServerInitializeError::ConnectionClosed(_)) {
                            return Err(io::Error::other(err));
                        }
                    }
                }
                let _ = read_task.await;
                Ok::<(), io::Error>(())
            })?;

            let _ = reader_thread.join();
            let _ = writer_thread.join();
            Ok(())
        })
    }
}

/// Runs the server on the current process's stdin/stdout inside a Tokio runtime.
pub fn run_stdio(cutver_binary: Option<PathBuf>) -> io::Result<()> {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(Server::new(cutver_binary).serve_stdio())
}

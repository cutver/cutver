//! Dual-era MCP `2026-07-28` protocol conformance and backward-compatibility tests for `cutver-mcp`.
//!
//! Verifies stateless per-request `_meta`, mandatory `server/discover`, `resultType`,
//! `CacheableResult` (`ttlMs` / `cacheScope`), updated error codes (`-32021`, `-32022`, `-32602`),
//! Multi Round-Trip Requests (MRTR) human authorization flow (including tamper, decline, cancel,
//! and replay refusals), and full backward compatibility with legacy `2025-11-25` and `2025-06-18`
//! handshake-based clients.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;

use cutver_mcp::Server;
use cutver_mcp::protocol::{SERVER_INFO_URI, error_code};
use serde_json::{Value, json};

static SEQ: AtomicU64 = AtomicU64::new(0);

const MODERN_VERSION: &str = "2026-07-28";
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CLIENT_CAPS: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER_INFO: &str = "io.modelcontextprotocol/serverInfo";

fn cutver_binary() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    let exe = if cfg!(windows) { "cutver.exe" } else { "cutver" };
    let candidate = path.join("target").join("debug").join(exe);
    assert!(candidate.is_file(), "missing cutver binary at {}", candidate.display());
    candidate
}

fn modern_meta(version: &str, client_caps: Value) -> Value {
    json!({
        META_VERSION: version,
        META_CLIENT_CAPS: client_caps,
        "io.modelcontextprotocol/clientInfo": {
            "name": "modern-test-client",
            "version": "1.0.0"
        }
    })
}

struct ChanWriter(mpsc::Sender<Vec<u8>>);

impl Write for ChanWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0
            .send(buf.to_vec())
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "channel closed"))?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct ChanReader {
    rx: mpsc::Receiver<Vec<u8>>,
    buf: VecDeque<u8>,
}

impl Read for ChanReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.buf.is_empty() {
            match self.rx.recv() {
                Ok(chunk) => self.buf.extend(chunk),
                Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.buf.len());
        for slot in out.iter_mut().take(n) {
            *slot = self.buf.pop_front().unwrap_or_default();
        }
        Ok(n)
    }
}

fn round_trip(server: &mut Server, requests: &[Value]) -> Vec<Value> {
    let (c2s_tx, c2s_rx) = mpsc::channel::<Vec<u8>>();
    let (s2c_tx, s2c_rx) = mpsc::channel::<Vec<u8>>();
    let mut client_in = ChanWriter(c2s_tx);
    let server_in = ChanReader {
        rx: c2s_rx,
        buf: VecDeque::new(),
    };
    let server_out = ChanWriter(s2c_tx);
    let mut client_out = BufReader::new(ChanReader {
        rx: s2c_rx,
        buf: VecDeque::new(),
    });
    let mut server_clone = server.clone();

    std::thread::scope(|scope| {
        let handle = scope.spawn(move || server_clone.run_loop(server_in, server_out));
        let mut responses = Vec::new();
        for req in requests {
            let mut line = serde_json::to_string(req).expect("serialize request");
            line.push('\n');
            if client_in.write_all(line.as_bytes()).is_err() {
                break;
            }
            if req.get("id").is_some() {
                let mut resp_line = String::new();
                match client_out.read_line(&mut resp_line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        responses.push(serde_json::from_str::<Value>(resp_line.trim()).expect("valid JSON-RPC line"));
                    }
                }
            }
        }
        drop(client_in);
        let mut trailing = String::new();
        while matches!(client_out.read_line(&mut trailing), Ok(n) if n > 0) {
            if !trailing.trim().is_empty() {
                responses.push(serde_json::from_str::<Value>(trailing.trim()).expect("valid JSON-RPC line"));
            }
            trailing.clear();
        }
        handle.join().expect("server thread panicked").expect("run_loop");
        responses
    })
}

fn by_id(responses: &[Value], id: i64) -> &Value {
    responses
        .iter()
        .find(|resp| resp["id"] == id)
        .unwrap_or_else(|| panic!("missing response for id {id}: {responses:?}"))
}

struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(label: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cutver-mcp-2026-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let repo = Self { dir };
        repo.init();
        repo
    }

    fn write(&self, rel: &str, content: &str) {
        std::fs::write(self.dir.join(rel), content).expect("write");
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).expect("read")
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(&self.dir)
            .args(args)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn init(&self) {
        self.write(
            "package.json",
            "{\n  \"name\": \"demo\",\n  \"version\": \"1.0.0\"\n}\n",
        );
        self.write(
            "cutver.toml",
            r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[git]
tag_prefix = "v"
require_clean_tree = true

[gates]
require = ["smoke"]
"#,
        );
        self.git(&["init", "-q"]);
        self.git(&["config", "user.email", "test@example.com"]);
        self.git(&["config", "user.name", "Test User"]);
        self.git(&["checkout", "-B", "main"]);
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", "chore: init"]);
    }

    fn root_str(&self) -> String {
        self.dir.to_string_lossy().to_string()
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn server_discover_advertises_dual_era_versions_and_cache_metadata() {
    let mut server = Server::new(Some(cutver_binary()));
    let responses = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "server/discover",
            "params": { "_meta": modern_meta(MODERN_VERSION, json!({})) }
        })],
    );
    assert_eq!(responses.len(), 1);
    let result = &responses[0]["result"];
    assert_eq!(result["resultType"], "complete", "discover: {responses:?}");
    assert_eq!(
        result["supportedVersions"],
        json!(["2026-07-28", "2025-11-25", "2025-06-18"])
    );
    assert!(result["capabilities"]["tools"].is_object());
    assert!(result["capabilities"]["resources"].is_object());
    assert!(result["ttlMs"].is_u64(), "ttlMs must be unsigned integer: {result}");
    assert!(result["cacheScope"].is_string(), "cacheScope must be set: {result}");
    assert_eq!(result["_meta"][META_SERVER_INFO]["name"], "cutver-mcp");
}

#[test]
fn modern_unsupported_version_returns_32022_and_removed_ping_returns_32601() {
    let mut server = Server::new(Some(cutver_binary()));
    let responses = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "server/discover",
                "params": { "_meta": modern_meta("1900-01-01", json!({})) }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list",
                "params": { "_meta": modern_meta("1900-01-01", json!({})) }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 10,
                "method": "tools/list",
                "params": { "_meta": modern_meta(MODERN_VERSION, json!({})) }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "ping",
                "params": { "_meta": modern_meta(MODERN_VERSION, json!({})) }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "resources/read",
                "params": {
                    "uri": "cutver://missing",
                    "_meta": modern_meta(MODERN_VERSION, json!({}))
                }
            }),
        ],
    );

    let disc_err = &by_id(&responses, 1)["error"];
    assert_eq!(disc_err["code"], -32022, "discover unsupported: {disc_err}");
    assert_eq!(disc_err["data"]["requested"], "1900-01-01");
    assert_eq!(
        disc_err["data"]["supported"],
        json!(["2026-07-28", "2025-11-25", "2025-06-18"])
    );

    let list_err = &by_id(&responses, 2)["error"];
    assert_eq!(list_err["code"], -32022, "tools/list unsupported: {list_err}");
    assert_eq!(list_err["data"]["requested"], "1900-01-01");

    let ping_err = &by_id(&responses, 3)["error"];
    assert_eq!(
        ping_err["code"],
        error_code::METHOD_NOT_FOUND,
        "modern ping: {ping_err}"
    );

    let missing_err = &by_id(&responses, 4)["error"];
    assert_eq!(
        missing_err["code"],
        error_code::INVALID_PARAMS,
        "modern missing resource must return -32602: {missing_err}"
    );
}

#[test]
fn modern_stateless_list_read_and_read_only_tool_calls_include_result_type_and_cache_fields() {
    let repo = TempRepo::new("stateless");
    let mut server = Server::new(Some(cutver_binary()));
    let meta = modern_meta(MODERN_VERSION, json!({}));

    let responses = round_trip(
        &mut server,
        &[
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": { "_meta": meta } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/list", "params": { "_meta": meta } }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "resources/read",
                "params": { "uri": SERVER_INFO_URI, "_meta": meta }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "gate_list",
                    "arguments": { "root": repo.root_str() },
                    "_meta": meta
                }
            }),
        ],
    );

    for id in [1, 2, 3, 4] {
        let result = &by_id(&responses, id)["result"];
        assert_eq!(result["resultType"], "complete", "id {id}: {result}");
    }
    for id in [1, 2, 3] {
        let result = &by_id(&responses, id)["result"];
        assert!(result["ttlMs"].is_u64(), "id {id} missing ttlMs: {result}");
        assert!(result["cacheScope"].is_string(), "id {id} missing cacheScope: {result}");
    }
    let tool_res = &by_id(&responses, 4)["result"];
    assert_eq!(tool_res["isError"], false, "gate_list: {tool_res}");
}

#[test]
fn modern_mutating_tool_requires_form_elicitation_capability_32021() {
    let repo = TempRepo::new("caps");
    let mut server = Server::new(Some(cutver_binary()));

    let responses = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {
                    "name": "gate_add",
                    "arguments": { "root": repo.root_str(), "name": "no-elicit" },
                    "_meta": modern_meta(MODERN_VERSION, json!({}))
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "gate_add",
                    "arguments": { "root": repo.root_str(), "name": "url-only" },
                    "_meta": modern_meta(MODERN_VERSION, json!({ "elicitation": { "url": {} } }))
                }
            }),
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": {
                    "name": "gate_add",
                    "arguments": { "root": repo.root_str(), "name": "empty-shorthand" },
                    "_meta": modern_meta(MODERN_VERSION, json!({ "elicitation": {} }))
                }
            }),
        ],
    );

    for id in [1, 2] {
        let err = &by_id(&responses, id)["error"];
        assert_eq!(err["code"], -32021, "id {id}: {err}");
        assert!(
            err["data"]["requiredCapabilities"]["elicitation"]["form"].is_object(),
            "id {id} missing requiredCapabilities.elicitation.form: {err}"
        );
    }

    let ok_shorthand = &by_id(&responses, 3)["result"];
    assert_eq!(
        ok_shorthand["resultType"], "input_required",
        "empty elicitation object implies form mode: {ok_shorthand}"
    );
    assert!(repo.read("cutver.toml").contains("\"smoke\""));
    assert!(!repo.read("cutver.toml").contains("no-elicit"));
    assert!(!repo.read("cutver.toml").contains("url-only"));
}

#[test]
fn modern_mrtr_round_trip_accept_decline_cancel_replay_and_argument_tamper() {
    let repo = TempRepo::new("mrtr");
    let mut server = Server::new(Some(cutver_binary()));
    let meta = modern_meta(MODERN_VERSION, json!({ "elicitation": { "form": {} } }));

    // 1. Round 1 for `lint` -> returns InputRequiredResult with no server-initiated frame on stdout.
    let r1 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "lint" },
                "_meta": meta
            }
        })],
    );
    assert_eq!(r1.len(), 1, "MRTR must not emit extra server-initiated frames: {r1:?}");
    let res1 = &r1[0]["result"];
    assert_eq!(res1["resultType"], "input_required", "round 1: {res1}");
    assert_eq!(res1["inputRequests"]["approval"]["method"], "elicitation/create");
    assert_eq!(res1["inputRequests"]["approval"]["params"]["mode"], "form");
    let state_lint = res1["requestState"]
        .as_str()
        .expect("requestState must be a string")
        .to_string();
    assert!(!state_lint.is_empty());

    // 2. Tamper test: reuse state_lint with modified argument `evil`.
    let tamper = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "evil" },
                "requestState": state_lint,
                "inputResponses": { "approval": { "action": "accept", "content": { "approved": true } } },
                "_meta": meta
            }
        })],
    );
    assert_eq!(tamper[0]["result"]["isError"], true);
    assert_eq!(
        tamper[0]["result"]["structuredContent"]["error"]["code"], "authorization_invalid",
        "tampered args must fail closed: {tamper:?}"
    );
    assert!(!repo.read("cutver.toml").contains("evil"));

    // 3. Decline flow.
    let d1 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "declined" },
                "_meta": meta
            }
        })],
    );
    let state_decline = d1[0]["result"]["requestState"].as_str().expect("state").to_string();
    let d2 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "declined" },
                "requestState": state_decline,
                "inputResponses": { "approval": { "action": "decline" } },
                "_meta": meta
            }
        })],
    );
    assert_eq!(
        d2[0]["result"]["structuredContent"]["error"]["code"], "authorization_declined",
        "decline: {d2:?}"
    );
    assert!(!repo.read("cutver.toml").contains("declined"));

    // 4. Cancel flow.
    let c1 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "cancelled" },
                "_meta": meta
            }
        })],
    );
    let state_cancel = c1[0]["result"]["requestState"].as_str().expect("state").to_string();
    let c2 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "cancelled" },
                "requestState": state_cancel,
                "inputResponses": { "approval": { "action": "cancel" } },
                "_meta": meta
            }
        })],
    );
    assert_eq!(
        c2[0]["result"]["structuredContent"]["error"]["code"], "authorization_cancelled",
        "cancel: {c2:?}"
    );
    assert!(!repo.read("cutver.toml").contains("cancelled"));

    // 5. Accept flow (fresh Round 1 because tampered Round 2 consumed state_lint).
    let a1 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "lint" },
                "_meta": meta
            }
        })],
    );
    let state_ok = a1[0]["result"]["requestState"].as_str().expect("state").to_string();
    let a2 = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "lint" },
                "requestState": state_ok,
                "inputResponses": { "approval": { "action": "accept", "content": { "approved": true } } },
                "_meta": meta
            }
        })],
    );
    assert_eq!(a2[0]["result"]["resultType"], "complete", "accept: {a2:?}");
    assert_eq!(a2[0]["result"]["isError"], false, "accept: {a2:?}");
    assert!(repo.read("cutver.toml").contains("\"lint\""));

    // 6. Replay test: reusing state_ok must fail closed with authorization_invalid.
    let replay = round_trip(
        &mut server,
        &[json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {
                "name": "gate_add",
                "arguments": { "root": repo.root_str(), "name": "lint" },
                "requestState": state_ok,
                "inputResponses": { "approval": { "action": "accept", "content": { "approved": true } } },
                "_meta": meta
            }
        })],
    );
    assert_eq!(replay[0]["result"]["isError"], true);
    assert_eq!(
        replay[0]["result"]["structuredContent"]["error"]["code"], "authorization_invalid",
        "replay must fail closed: {replay:?}"
    );
}

#[test]
fn legacy_initialize_negotiates_2025_06_18_and_2025_11_25_with_full_compat() {
    let mut server = Server::new(Some(cutver_binary()));
    let responses = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "legacy-test", "version": "1.0.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "ping" }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/read", "params": { "uri": "cutver://missing" } }),
        ],
    );
    assert_eq!(by_id(&responses, 1)["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(by_id(&responses, 4)["result"], json!({}));
    assert_eq!(by_id(&responses, 5)["error"]["code"], error_code::RESOURCE_NOT_FOUND);

    let mut server_11 = Server::new(Some(cutver_binary()));
    let r_11 = round_trip(
        &mut server_11,
        &[json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-11-25",
                "capabilities": {},
                "clientInfo": { "name": "legacy-test", "version": "1.0.0" }
            }
        })],
    );
    assert_eq!(by_id(&r_11, 2)["result"]["protocolVersion"], "2025-11-25");

    let mut server_old = Server::new(Some(cutver_binary()));
    let r_old = round_trip(
        &mut server_old,
        &[json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "legacy-test", "version": "1.0.0" }
            }
        })],
    );
    assert_eq!(by_id(&r_old, 3)["result"]["protocolVersion"], "2025-11-25");
}

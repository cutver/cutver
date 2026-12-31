//! End-to-end protocol and read-only tool tests for `cutver-mcp` (`#324` T4, S1, S6, S8, S10, S11).
//!
//! Drives the real `cutver` workspace binary against isolated temporary git repositories through
//! `Server::run_loop` over in-memory byte buffers so every JSON-RPC frame, version probe, tool
//! call, drift exit code, and error envelope is verified without touching the ambient repo.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;

use cutver_mcp::Server;
use cutver_mcp::protocol::{SERVER_INFO_URI, error_code};
use serde_json::{Value, json};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn cutver_binary() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop(); // crates/
    path.pop(); // workspace root
    let exe = if cfg!(windows) { "cutver.exe" } else { "cutver" };
    let candidate = path.join("target").join("debug").join(exe);
    assert!(
        candidate.is_file(),
        "expected compiled cutver binary at {} (run `cargo build --bin cutver` or `cargo test --workspace`)",
        candidate.display()
    );
    candidate
}

struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(label: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cutver-mcp-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        Self { dir }
    }

    fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(&path, content).expect("write fixture file");
    }

    fn git(&self, args: &[&str]) {
        let status = Command::new("git")
            .current_dir(&self.dir)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            status.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&status.stderr)
        );
    }

    fn init_cutver_repo(&self) {
        self.write(
            "package.json",
            "{\n  \"name\": \"demo\",\n  \"version\": \"1.2.3\"\n}\n",
        );
        self.write(
            "CHANGELOG.md",
            "# Changelog\n\n## [1.2.3] - 2026-01-01\n\n### Features\n\n- Initial release\n",
        );
        self.write(
            "cutver.toml",
            r#"[version]
current_source = "package.json"

[[manifest]]
path = "package.json"
kind = "json"
field = "version"

[changelog]
path = "CHANGELOG.md"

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
        self.git(&["commit", "-q", "-m", "chore: initial commit"]);
        self.git(&["tag", "-a", "v1.2.3", "-m", "Release 1.2.3"]);
        self.git(&["remote", "add", "origin", "https://github.com/example/demo.git"]);
        self.write("README.md", "hello\n");
        self.git(&["add", "README.md"]);
        self.git(&["commit", "-q", "-m", "feat(core): add greeting"]);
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

#[test]
fn initialize_conformance_resources_and_unsupported_methods() {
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
                    "clientInfo": { "name": "test", "version": "1.0.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "prompts/list" }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "sampling/createMessage" }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/list" }),
            json!({ "jsonrpc": "2.0", "id": 6, "method": "resources/read", "params": { "uri": SERVER_INFO_URI } }),
            json!({ "jsonrpc": "2.0", "id": 7, "method": "resources/read", "params": { "uri": "cutver://missing" } }),
        ],
    );

    // Notification produced no response, so 8 input lines -> 7 responses.
    assert_eq!(responses.len(), 7, "notifications must emit no response");

    // S10: initialize reports server identity and driven `cutver --version` in description.
    let init = &by_id(&responses, 1)["result"];
    assert_eq!(init["serverInfo"]["name"], "cutver-mcp");
    let desc = init["serverInfo"]["description"]
        .as_str()
        .expect("serverInfo description present");
    assert!(
        desc.contains("cutver "),
        "expected driven `cutver <ver>` in description, got {desc:?}"
    );

    // Ping succeeds.
    assert!(by_id(&responses, 2)["result"].is_object());

    // S11: unsupported methods answer JSON-RPC -32601 rather than being ignored.
    assert_eq!(by_id(&responses, 3)["error"]["code"], error_code::METHOD_NOT_FOUND);
    assert_eq!(by_id(&responses, 4)["error"]["code"], error_code::METHOD_NOT_FOUND);

    // Resources list and read.
    let listed = by_id(&responses, 5)["result"]["resources"]
        .as_array()
        .expect("resources array");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0]["uri"], SERVER_INFO_URI);

    let read_text = by_id(&responses, 6)["result"]["contents"][0]["text"]
        .as_str()
        .expect("resource text");
    let parsed_info: Value = serde_json::from_str(read_text).expect("valid info JSON");
    let cli_ver = parsed_info["cutver"]["version"].as_str().expect("cutver version");
    assert!(
        cli_ver.starts_with("cutver ") && desc.contains(cli_ver),
        "expected `{cli_ver}` in description `{desc}`"
    );
    assert_eq!(by_id(&responses, 7)["error"]["code"], error_code::RESOURCE_NOT_FOUND);
}

#[test]
fn tools_list_exposes_read_only_and_mutating_surface_with_strict_schemas() {
    let mut server = Server::new(Some(cutver_binary()));
    let responses = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1.0.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
        ],
    );
    let tools = by_id(&responses, 1)["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().expect("tool name")).collect();
    let expected_read_only = [
        "release_plan",
        "doctor",
        "changelog_latest",
        "changelog_show",
        "gate_list",
        "plugin_list",
        "plugin_info",
        "plugin_search",
        "repo_url",
        "workspace_list",
        "workspace_graph",
        "workspace_affected",
        "manifest_list",
        "manifest_check",
        "manifest_diff",
        "release_status",
        "release_commits",
        "release_verify",
        "gate_verify",
        "gate_inspect",
        "gate_trust",
        "config_show",
        "config_validate",
        "config_schema",
        "config_migrate",
        "changelog_render",
        "repo_info",
        "plugin_verify",
        "plugin_check",
    ];
    let expected_mutating = [
        "release_bump",
        "release_promote",
        "release_publish",
        "release_notes_sync",
        "config_init",
        "gate_attest",
        "gate_add",
        "gate_remove",
        "plugin_add",
        "plugin_update",
        "plugin_remove",
        "plugin_restore",
        "doctor_fix",
        "manifest_set",
        "release_rollback",
    ];
    let mut expected_all = Vec::new();
    expected_all.extend_from_slice(&expected_read_only);
    expected_all.extend_from_slice(&expected_mutating);
    assert_eq!(names, expected_all);

    for tool in tools {
        let name = tool["name"].as_str().expect("tool name");
        let schema = &tool["inputSchema"];
        assert_eq!(
            schema["additionalProperties"], false,
            "tool {name} must forbid unknown properties"
        );
        let props = schema["properties"].as_object().expect("properties object");
        assert!(
            !props.contains_key("approved") && !props.contains_key("token") && !props.contains_key("confirm"),
            "S2: tool {name} must never accept an approval or token parameter"
        );
        if expected_read_only.contains(&name) {
            assert_eq!(tool["annotations"]["readOnlyHint"], true, "{name}");
            assert_eq!(tool["annotations"]["destructiveHint"], false, "{name}");
        } else {
            assert_eq!(tool["annotations"]["readOnlyHint"], false, "{name}");
        }
    }
    let doctor = tools.iter().find(|t| t["name"] == "doctor").expect("doctor tool");
    let desc = doctor["description"].as_str().unwrap_or_default();
    assert!(
        desc.contains("plugins"),
        "P6: doctor description must declare that it may invoke configured plugins: {desc}"
    );

    // T8 doc-parity: every tool advertised by `tools/list` must have its own row in
    // `docs/reference/mcp-tools.md` so the reference never drifts from the binary.
    let mut ref_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    ref_path.pop();
    ref_path.pop();
    ref_path.push("docs");
    ref_path.push("reference");
    ref_path.push("mcp-tools.md");
    let ref_doc = std::fs::read_to_string(&ref_path).expect("read docs/reference/mcp-tools.md");
    for name in &names {
        let row_marker = format!("| `{name}` |");
        assert!(
            ref_doc.contains(&row_marker),
            "docs/reference/mcp-tools.md is missing a row for tool `{name}`"
        );
    }
}

#[test]
fn read_only_tools_drive_real_cutver_binary_and_map_errors_and_drift() {
    let repo = TempRepo::new("readonly");
    repo.init_cutver_repo();
    let empty_dir = TempRepo::new("no-config");

    let mut server = Server::new(Some(cutver_binary()));
    let root = repo.root_str();
    let empty_root = empty_dir.root_str();

    let responses = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1.0.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "release_plan", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "doctor", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "changelog_show", "arguments": { "root": root, "version": "1.2.3" } } }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "gate_list", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "plugin_list", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": { "name": "repo_url", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "doctor", "arguments": { "root": empty_root } } }),
        ],
    );

    // 1. release_plan -> 1.2.3 -> 1.3.0
    let r1 = by_id(&responses, 1);
    assert_eq!(r1["result"]["isError"], false, "plan: {r1:?}");
    assert_eq!(r1["result"]["structuredContent"]["data"]["next_version"], "1.3.0");
    assert_eq!(r1["result"]["structuredContent"]["data"]["read_only"], true);

    // 2. doctor clean -> exitCode 0
    let r2 = by_id(&responses, 2);
    assert_eq!(r2["result"]["isError"], false, "doctor: {r2:?}");
    assert_eq!(r2["result"]["structuredContent"]["exitCode"], 0);

    // 3. changelog_show 1.2.3
    let r3 = by_id(&responses, 3);
    assert_eq!(r3["result"]["isError"], false, "changelog_show: {r3:?}");
    assert_eq!(r3["result"]["structuredContent"]["data"]["version"], "1.2.3");

    // 4. gate_list -> ["smoke"]
    let r4 = by_id(&responses, 4);
    assert_eq!(r4["result"]["isError"], false, "gate_list: {r4:?}");
    assert_eq!(r4["result"]["structuredContent"]["data"]["gates"][0]["name"], "smoke");

    // 5. plugin_list -> structured list on plugin-enabled builds, or ADR-0010 Decision #6 typed
    //    `plugin` refusal on lean builds compiled without `--features plugins`.
    let r5 = by_id(&responses, 5);
    if r5["result"]["isError"] == false {
        assert_eq!(r5["result"]["structuredContent"]["data"]["schemaVersion"], 1);
    } else {
        assert_eq!(
            r5["result"]["structuredContent"]["error"]["code"], "plugin",
            "lean build must fail closed with typed `plugin` error: {r5:?}"
        );
        assert_eq!(r5["result"]["structuredContent"]["error"]["exitCode"], 1);
    }

    // 6. repo_url -> https://github.com/example/demo
    let r6 = by_id(&responses, 6);
    assert_eq!(r6["result"]["isError"], false, "repo_url: {r6:?}");
    assert_eq!(
        r6["result"]["structuredContent"]["url"],
        "https://github.com/example/demo"
    );

    // 7. Missing cutver.toml -> typed contract error `{code: "config", exitCode: 1, message}`
    let r7 = by_id(&responses, 7);
    assert_eq!(r7["result"]["isError"], true, "no-config: {r7:?}");
    assert_eq!(r7["result"]["structuredContent"]["error"]["code"], "config");
    assert_eq!(r7["result"]["structuredContent"]["error"]["exitCode"], 1);
    assert!(
        !r7["result"]["structuredContent"]["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );

    // 8. Induce changelog drift (orphan tag v1.2.4) -> doctor exitCode 2 returned as data, not error.
    repo.git(&["tag", "-a", "v1.2.4", "-m", "Release 1.2.4"]);
    let drift_resp = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1.0.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({
                "jsonrpc": "2.0",
                "id": 8,
                "method": "tools/call",
                "params": { "name": "doctor", "arguments": { "root": Path::new(&root).to_string_lossy(), "check_changelog": true } }
            }),
        ],
    );
    let r8 = by_id(&drift_resp, 8);
    assert_eq!(r8["result"]["isError"], false, "drift: {r8:?}");
    assert_eq!(r8["result"]["structuredContent"]["exitCode"], 2);
}

#[test]
fn platform_read_only_tools_drive_real_cutver_binary() {
    let repo = TempRepo::new("platform-ro");
    repo.init_cutver_repo();
    let root = repo.root_str();

    let mut server = Server::new(Some(cutver_binary()));
    let responses = round_trip(
        &mut server,
        &[
            json!({
                "jsonrpc": "2.0",
                "id": 0,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1.0.0" }
                }
            }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "workspace_list", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "manifest_list", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "manifest_diff", "arguments": { "root": root, "version": "1.3.0" } } }),
            json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "release_status", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "config_validate", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 6, "method": "tools/call", "params": { "name": "config_schema", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": { "name": "repo_info", "arguments": { "root": root } } }),
            json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "changelog_render", "arguments": { "root": root, "version": "1.3.0" } } }),
        ],
    );

    for id in 1..=8 {
        let resp = by_id(&responses, id);
        assert_eq!(resp["result"]["isError"], false, "tool id={id} failed: {resp:?}");
    }
    assert_eq!(
        by_id(&responses, 3)["result"]["structuredContent"]["data"]["target"],
        "1.3.0"
    );
    assert_eq!(
        by_id(&responses, 4)["result"]["structuredContent"]["data"]["version"],
        "1.2.3"
    );
    assert_eq!(by_id(&responses, 5)["result"]["structuredContent"]["data"]["ok"], true);
    assert!(by_id(&responses, 6)["result"]["structuredContent"]["data"]["$defs"]["EventEnvelope"].is_object());
    assert_eq!(
        by_id(&responses, 7)["result"]["structuredContent"]["data"]["branch"],
        "main"
    );
    assert_eq!(
        by_id(&responses, 8)["result"]["structuredContent"]["data"]["commit_count"],
        1
    );
}

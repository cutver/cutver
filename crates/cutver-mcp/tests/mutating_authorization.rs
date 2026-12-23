//! End-to-end adversarial and happy-path authorization tests for mutating MCP tools (`#324` T5,
//! S2, S4, S4a, S5, S7).
//!
//! Uses an in-memory bidirectional pipe to drive the real `Server::run_loop` against the compiled
//! `cutver` binary in isolated temporary git repositories, verifying:
//! - fail-closed refusal when the client lacks `capabilities.elicitation` (S5)
//! - rejection of forged approval/token parameters (`-32602`, S2)
//! - zero mutations on `decline`, `cancel`, `accept { approved: false }`, and mid-elicitation EOF (S4)
//! - rendered `release plan --json` notes presented in `elicitation/create` for `release_bump` (S4a)
//! - full two-phase release (`release_bump --defer-publish` -> `gate_attest` -> `release_publish`)
//! - `gate_add`, `gate_remove`, `config_init`, and `--notes-file -` refusal through MCP (S7)

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use cutver_mcp::Server;
use cutver_mcp::protocol::error_code;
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
        "expected compiled cutver binary at {} (run `cargo build --bin cutver`)",
        candidate.display()
    );
    candidate
}

// --- In-memory bidirectional stdio pipe (zero external dependencies) ---

struct PipeInner {
    buf: VecDeque<u8>,
    closed: bool,
}

#[derive(Clone)]
struct PipeHandle(Arc<(Mutex<PipeInner>, Condvar)>);

struct PipeReader(PipeHandle);
struct PipeWriter(PipeHandle);

fn pipe() -> (PipeWriter, PipeReader) {
    let handle = PipeHandle(Arc::new((
        Mutex::new(PipeInner {
            buf: VecDeque::new(),
            closed: false,
        }),
        Condvar::new(),
    )));
    (PipeWriter(handle.clone()), PipeReader(handle))
}

impl Read for PipeReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let (lock, cv) = &*self.0.0;
        let mut inner = lock.lock().expect("pipe lock");
        while inner.buf.is_empty() && !inner.closed {
            inner = cv.wait(inner).expect("pipe wait");
        }
        let mut count = 0;
        while count < out.len() {
            let Some(byte) = inner.buf.pop_front() else {
                break;
            };
            out[count] = byte;
            count += 1;
        }
        Ok(count)
    }
}

impl Write for PipeWriter {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let (lock, cv) = &*self.0.0;
        let mut inner = lock.lock().expect("pipe lock");
        if inner.closed {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"));
        }
        inner.buf.extend(data);
        cv.notify_all();
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for PipeWriter {
    fn drop(&mut self) {
        let (lock, cv) = &*self.0.0;
        let mut inner = lock.lock().expect("pipe lock");
        inner.closed = true;
        cv.notify_all();
    }
}

struct McpHarness {
    tx: Option<PipeWriter>,
    rx: BufReader<PipeReader>,
    handle: Option<JoinHandle<io::Result<()>>>,
}

impl McpHarness {
    fn spawn() -> Self {
        let (c2s_tx, c2s_rx) = pipe();
        let (s2c_tx, s2c_rx) = pipe();
        let bin = cutver_binary();
        let handle = thread::spawn(move || {
            let mut server = Server::new(Some(bin));
            server.run_loop(BufReader::new(c2s_rx), s2c_tx)
        });
        Self {
            tx: Some(c2s_tx),
            rx: BufReader::new(s2c_rx),
            handle: Some(handle),
        }
    }

    fn send(&mut self, msg: &Value) {
        let tx = self.tx.as_mut().expect("harness input open");
        let encoded = serde_json::to_string(msg).expect("encode json");
        writeln!(tx, "{encoded}").expect("write json line");
        tx.flush().expect("flush");
    }

    fn recv(&mut self) -> Value {
        let mut line = String::new();
        let n = self.rx.read_line(&mut line).expect("read json line");
        assert!(n > 0, "unexpected EOF from server");
        serde_json::from_str(line.trim()).expect("valid JSON-RPC frame")
    }

    fn initialize(&mut self, with_elicitation: bool) {
        let capabilities = if with_elicitation {
            json!({ "elicitation": {} })
        } else {
            json!({})
        };
        self.send(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": capabilities,
                "clientInfo": { "name": "test-client", "version": "1.0.0" }
            }
        }));
        let init_resp = self.recv();
        assert_eq!(init_resp["id"], 0);
        assert!(init_resp["result"].is_object());
        self.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    }

    fn close_input(&mut self) {
        self.tx.take();
    }
}

impl Drop for McpHarness {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

// --- Fixture repository with local bare remote ---

struct TempRepo {
    dir: PathBuf,
    remote: PathBuf,
}

impl TempRepo {
    fn new(label: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("cutver-mcp-t5-{label}-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("work");
        let remote = base.join("origin.git");
        std::fs::create_dir_all(&dir).expect("create work dir");
        std::fs::create_dir_all(&remote).expect("create remote dir");
        Self { dir, remote }
    }

    fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(&path, content).expect("write file");
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).expect("read file")
    }

    fn git_in(&self, cwd: &PathBuf, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(cwd)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(
            out.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn git(&self, args: &[&str]) -> String {
        self.git_in(&self.dir, args)
    }

    fn init_cutver_repo(&self) {
        self.git_in(&self.remote, &["init", "--bare", "-q"]);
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

[publish]
push = true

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
        self.git(&["remote", "add", "origin", &self.remote.to_string_lossy()]);
        self.git(&["push", "-q", "-u", "origin", "main", "--tags"]);
        self.write("README.md", "hello\n");
        self.git(&["add", "README.md"]);
        self.git(&[
            "commit",
            "-q",
            "-m",
            "feat(core): add greeting",
            "-m",
            "NO-BREAKING-CHANGE: additive greeting file",
        ]);
        self.git(&["push", "-q", "origin", "main"]);
    }

    fn root_str(&self) -> String {
        self.dir.to_string_lossy().to_string()
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        if let Some(base) = self.dir.parent() {
            let _ = std::fs::remove_dir_all(base);
        }
    }
}

#[test]
fn client_without_elicitation_is_refused_closed_with_zero_mutations() {
    let repo = TempRepo::new("no-elicit");
    repo.init_cutver_repo();
    let head_before = repo.git(&["rev-parse", "HEAD"]);
    let config_before = repo.read("cutver.toml");

    let mut mcp = McpHarness::spawn();
    mcp.initialize(false);

    for (id, tool, args) in [
        (
            1,
            "release_bump",
            json!({ "root": repo.root_str(), "defer_publish": true }),
        ),
        (2, "gate_add", json!({ "root": repo.root_str(), "name": "ci" })),
    ] {
        mcp.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": tool, "arguments": args }
        }));
        let resp = mcp.recv();
        assert_eq!(resp["id"], id);
        assert_eq!(resp["result"]["isError"], true, "{tool}: {resp}");
        assert_eq!(
            resp["result"]["structuredContent"]["error"]["code"], "elicitation_unsupported",
            "S5 refusal code for {tool}: {resp}"
        );
    }

    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head_before);
    assert_eq!(repo.read("cutver.toml"), config_before);
}

#[test]
fn forged_approval_or_token_arguments_are_rejected_as_invalid_params() {
    let repo = TempRepo::new("forged-args");
    repo.init_cutver_repo();
    let head_before = repo.git(&["rev-parse", "HEAD"]);

    let mut mcp = McpHarness::spawn();
    mcp.initialize(true);

    for (id, forged_key, forged_val) in [(1, "approved", json!(true)), (2, "token", json!("elicit-1-deadbeef"))] {
        let mut args = serde_json::Map::new();
        args.insert("root".into(), json!(repo.root_str()));
        args.insert(forged_key.into(), forged_val);
        mcp.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": "release_bump", "arguments": Value::Object(args) }
        }));
        let resp = mcp.recv();
        assert_eq!(resp["id"], id);
        assert_eq!(
            resp["error"]["code"],
            error_code::INVALID_PARAMS,
            "S2: forged `{forged_key}` must fail with -32602 without elicitation: {resp}"
        );
    }

    assert_eq!(repo.git(&["rev-parse", "HEAD"]), head_before);
}

#[test]
fn declined_cancelled_and_unapproved_elicitations_leave_repo_untouched() {
    let repo = TempRepo::new("decline-cancel");
    repo.init_cutver_repo();
    let config_before = repo.read("cutver.toml");

    let mut mcp = McpHarness::spawn();
    mcp.initialize(true);

    let cases = [
        (1, json!({ "action": "decline" }), "authorization_declined"),
        (2, json!({ "action": "cancel" }), "authorization_cancelled"),
        (
            3,
            json!({ "action": "accept", "content": { "approved": false } }),
            "authorization_declined",
        ),
    ];

    for (id, client_result, expected_code) in cases {
        mcp.send(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": "gate_add", "arguments": { "root": repo.root_str(), "name": "security" } }
        }));
        let elicit = mcp.recv();
        assert_eq!(elicit["method"], "elicitation/create");
        let elicit_id = elicit["id"].clone();
        mcp.send(&json!({
            "jsonrpc": "2.0",
            "id": elicit_id,
            "result": client_result
        }));
        let resp = mcp.recv();
        assert_eq!(resp["id"], id);
        assert_eq!(resp["result"]["isError"], true, "{resp}");
        assert_eq!(resp["result"]["structuredContent"]["error"]["code"], expected_code);
    }

    assert_eq!(repo.read("cutver.toml"), config_before);
}

#[test]
fn eof_during_elicitation_fails_closed_without_mutating() {
    let repo = TempRepo::new("eof-elicit");
    repo.init_cutver_repo();
    let config_before = repo.read("cutver.toml");

    let mut mcp = McpHarness::spawn();
    mcp.initialize(true);

    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo.root_str(), "name": "lint" } }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create");
    mcp.close_input();

    let resp = mcp.recv();
    assert_eq!(resp["id"], 1);
    assert_eq!(resp["result"]["isError"], true);
    assert_eq!(
        resp["result"]["structuredContent"]["error"]["code"],
        "elicitation_failed"
    );
    assert_eq!(repo.read("cutver.toml"), config_before);
}

#[test]
fn approved_gate_and_config_mutations_and_two_phase_release_succeed() {
    let repo = TempRepo::new("two-phase");
    repo.init_cutver_repo();

    let mut mcp = McpHarness::spawn();
    mcp.initialize(true);

    // 1. gate_add + gate_remove (approved)
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo.root_str(), "name": "lint" } }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create");
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let resp = mcp.recv();
    assert_eq!(resp["result"]["isError"], false, "gate_add: {resp}");
    assert!(repo.read("cutver.toml").contains("\"lint\""));

    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 11,
        "method": "tools/call",
        "params": { "name": "gate_remove", "arguments": { "root": repo.root_str(), "name": "lint" } }
    }));
    let elicit = mcp.recv();
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let resp = mcp.recv();
    assert_eq!(resp["result"]["isError"], false, "gate_remove: {resp}");
    assert!(!repo.read("cutver.toml").contains("\"lint\""));

    // 2. Phase 1: release_bump with defer_publish = true (S4a: elicitation carries rendered plan notes)
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 20,
        "method": "tools/call",
        "params": {
            "name": "release_bump",
            "arguments": { "root": repo.root_str(), "level": "minor", "defer_publish": true }
        }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create");
    let message = elicit["params"]["message"].as_str().expect("elicitation message");
    assert!(message.contains("1.3.0"), "plan must show next version: {message}");
    assert!(
        message.contains("add greeting"),
        "S4a: elicitation must render changelog notes from `release plan --json`: {message}"
    );
    assert!(message.contains("defer_publish=true"), "options visible: {message}");

    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let bump_resp = mcp.recv();
    assert_eq!(bump_resp["id"], 20);
    assert_eq!(bump_resp["result"]["isError"], false, "release_bump: {bump_resp}");
    assert!(repo.read("package.json").contains("\"1.3.0\""));
    let changelog = repo.read("CHANGELOG.md");
    assert!(
        changelog.contains("## [v1.3.0]"),
        "changelog missing v1.3.0 heading:\n{changelog}"
    );
    assert!(
        changelog.contains("add greeting"),
        "changelog missing entry:\n{changelog}"
    );
    assert!(
        !repo.git(&["tag", "--list", "v1.3.0"]).contains("v1.3.0"),
        "deferred bump must not create tag yet"
    );

    // Push the release commit so publish sees it on origin, then attest the required `smoke` gate.
    repo.git(&["push", "-q", "origin", "main"]);
    let release_sha = repo.git(&["rev-parse", "HEAD"]);

    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 30,
        "method": "tools/call",
        "params": {
            "name": "gate_attest",
            "arguments": {
                "root": repo.root_str(),
                "gate": "smoke",
                "commit": release_sha,
                "conclusion": "success"
            }
        }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create");
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let attest_resp = mcp.recv();
    assert_eq!(attest_resp["result"]["isError"], false, "gate_attest: {attest_resp}");

    // 3. S7: release_publish with `--notes-file -` is refused before elicitation.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 35,
        "method": "tools/call",
        "params": {
            "name": "release_publish",
            "arguments": { "root": repo.root_str(), "tag": "v1.3.0", "notes_file": "-" }
        }
    }));
    let notes_err = mcp.recv();
    assert_eq!(notes_err["id"], 35, "must fail before sending elicitation/create");
    assert_eq!(notes_err["result"]["isError"], true);
    assert_eq!(notes_err["result"]["structuredContent"]["error"]["code"], "publish");

    // 4. Phase 2: release_publish creates and pushes annotated tag v1.3.0.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 40,
        "method": "tools/call",
        "params": {
            "name": "release_publish",
            "arguments": { "root": repo.root_str(), "tag": "v1.3.0" }
        }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create");
    assert!(
        elicit["params"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("v1.3.0")
    );
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let pub_resp = mcp.recv();
    assert_eq!(pub_resp["id"], 40);
    assert_eq!(pub_resp["result"]["isError"], false, "release_publish: {pub_resp}");
    assert_eq!(repo.git(&["tag", "--list", "v1.3.0"]), "v1.3.0");
    assert_eq!(repo.git_in(&repo.remote, &["tag", "--list", "v1.3.0"]), "v1.3.0");

    // 5. config_init in an unconfigured repo creates cutver.toml once approved.
    let fresh = TempRepo::new("config-init");
    fresh.write(
        "package.json",
        "{\n  \"name\": \"fresh\",\n  \"version\": \"0.1.0\"\n}\n",
    );
    fresh.git(&["init", "-q"]);
    fresh.git(&["config", "user.email", "test@example.com"]);
    fresh.git(&["config", "user.name", "Test User"]);
    fresh.git(&["add", "."]);
    fresh.git(&["commit", "-q", "-m", "chore: init"]);

    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 50,
        "method": "tools/call",
        "params": { "name": "config_init", "arguments": { "root": fresh.root_str() } }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create");
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let init_resp = mcp.recv();
    assert_eq!(init_resp["result"]["isError"], false, "config_init: {init_resp}");
    assert!(fresh.dir.join("cutver.toml").is_file());
}

#[test]
fn release_bump_no_push_creates_local_deferred_commit_and_refuses_without_defer_publish() {
    let repo = TempRepo::new("no-push");
    repo.init_cutver_repo();
    let remote_head_before = repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]);
    let local_head_before = repo.git(&["rev-parse", "HEAD"]);

    let mut mcp = McpHarness::spawn();
    mcp.initialize(true);

    // 1. Passing `no_push: true` without `defer_publish: true` fails closed BEFORE elicitation
    // with the CLI's own typed bump error (S9).
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": {
            "name": "release_bump",
            "arguments": { "root": repo.root_str(), "level": "minor", "no_push": true }
        }
    }));
    let refused = mcp.recv();
    assert_eq!(
        refused["id"], 10,
        "must fail before sending elicitation/create: {refused}"
    );
    assert_eq!(refused["result"]["isError"], true, "must report tool error: {refused}");
    assert_eq!(
        refused["result"]["structuredContent"]["error"]["code"], "bump",
        "expected CLI bump refusal: {refused}"
    );
    assert_eq!(repo.git(&["rev-parse", "HEAD"]), local_head_before);

    // 2. Passing `defer_publish: true` + `no_push: true` surfaces `no_push=true` in elicitation,
    // commits locally on approval, and leaves origin/main and tags untouched.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 20,
        "method": "tools/call",
        "params": {
            "name": "release_bump",
            "arguments": {
                "root": repo.root_str(),
                "level": "minor",
                "defer_publish": true,
                "no_push": true
            }
        }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create", "expected elicitation: {elicit}");
    let message = elicit["params"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("defer_publish=true"), "options visible: {message}");
    assert!(
        message.contains("no_push=true"),
        "no_push visible in elicitation: {message}"
    );

    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let bump_resp = mcp.recv();
    assert_eq!(bump_resp["id"], 20);
    assert_eq!(bump_resp["result"]["isError"], false, "release_bump: {bump_resp}");
    assert_eq!(bump_resp["result"]["structuredContent"]["data"]["deferred"], true);
    assert_eq!(bump_resp["result"]["structuredContent"]["data"]["tag"], "v1.3.0");

    assert_ne!(
        repo.git(&["rev-parse", "HEAD"]),
        local_head_before,
        "local release commit must exist"
    );
    assert_eq!(
        repo.git_in(&repo.remote, &["rev-parse", "refs/heads/main"]),
        remote_head_before,
        "origin/main must remain untouched under no_push"
    );
    assert_eq!(repo.git(&["tag", "--list", "v1.3.0"]), "");
    assert_eq!(repo.git_in(&repo.remote, &["tag", "--list", "v1.3.0"]), "");
}

#[test]
fn release_promote_fails_on_stable_and_promotes_custom_canary_channel() {
    let repo = TempRepo::new("promote-channel");
    repo.init_cutver_repo();

    let mut mcp = McpHarness::spawn();
    mcp.initialize(true);

    // 1. Calling `release_promote` on a stable version (`1.2.3`) fails closed BEFORE
    // elicitation with the CLI's typed `promote` error code.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 100,
        "method": "tools/call",
        "params": {
            "name": "release_promote",
            "arguments": { "root": repo.root_str() }
        }
    }));
    let refused = mcp.recv();
    assert_eq!(refused["id"], 100, "must fail before elicitation/create: {refused}");
    assert_eq!(refused["result"]["isError"], true, "must report tool error: {refused}");
    assert_eq!(
        refused["result"]["structuredContent"]["error"]["code"], "promote",
        "expected CLI promote refusal: {refused}"
    );

    // 2. Cutting a custom `canary` prerelease via `release_bump` succeeds on approval.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 101,
        "method": "tools/call",
        "params": {
            "name": "release_bump",
            "arguments": { "root": repo.root_str(), "level": "minor", "channel": "canary" }
        }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create", "expected elicitation: {elicit}");
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let bump_resp = mcp.recv();
    assert_eq!(bump_resp["id"], 101);
    assert_eq!(
        bump_resp["result"]["isError"], false,
        "release_bump canary: {bump_resp}"
    );
    assert_eq!(
        bump_resp["result"]["structuredContent"]["data"]["version"],
        "1.3.0-canary.1"
    );

    // 3. Promoting `1.3.0-canary.1` to default `stable` via `release_promote` advances to `1.3.0`.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 102,
        "method": "tools/call",
        "params": {
            "name": "release_promote",
            "arguments": { "root": repo.root_str() }
        }
    }));
    let elicit = mcp.recv();
    assert_eq!(elicit["method"], "elicitation/create", "expected elicitation: {elicit}");
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let promote_resp = mcp.recv();
    assert_eq!(promote_resp["id"], 102);
    assert_eq!(
        promote_resp["result"]["isError"], false,
        "release_promote: {promote_resp}"
    );
    assert_eq!(promote_resp["result"]["structuredContent"]["data"]["version"], "1.3.0");
}

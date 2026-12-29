//! End-to-end concurrency and per-root locking tests for `cutver-mcp` (`#324` T6, S6, Pillar I.3).
//!
//! Proves over the real concurrent `Server::run_loop` and compiled `cutver` binary that:
//! 1. A second mutating call targeting the same canonical repository root (even spelled differently,
//!    e.g. `<root>/.`) answers `busy` immediately without queueing while the first mutation is active.
//! 2. Two mutating calls targeting distinct repositories proceed genuinely in parallel (both emit
//!    `elicitation/create` concurrently and can complete in any order).
//! 3. Read-only tools are never blocked by an active mutating lock on the same root.
//! 4. Completing or declining a mutation releases the per-root lock cleanly.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use cutver_mcp::Server;
use serde_json::{Value, json};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn cutver_binary() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.pop();
    path.pop();
    let exe = if cfg!(windows) { "cutver.exe" } else { "cutver" };
    let candidate = path.join("target").join("debug").join(exe);
    assert!(candidate.is_file(), "missing cutver binary at {}", candidate.display());
    candidate
}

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

struct Harness {
    tx: Option<PipeWriter>,
    rx: BufReader<PipeReader>,
    handle: Option<JoinHandle<io::Result<()>>>,
}

impl Harness {
    fn spawn() -> Self {
        let (c2s_tx, c2s_rx) = pipe();
        let (s2c_tx, s2c_rx) = pipe();
        let bin = cutver_binary();
        let handle = thread::spawn(move || {
            let mut server = Server::new(Some(bin));
            server.run_loop(BufReader::new(c2s_rx), s2c_tx)
        });
        let mut h = Self {
            tx: Some(c2s_tx),
            rx: BufReader::new(s2c_rx),
            handle: Some(handle),
        };
        h.send(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": { "elicitation": {} },
                "clientInfo": { "name": "lock-test", "version": "1.0.0" }
            }
        }));
        let init = h.recv();
        assert_eq!(init["id"], 0);
        h.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        h
    }

    fn send(&mut self, msg: &Value) {
        let tx = self.tx.as_mut().expect("input open");
        writeln!(tx, "{}", serde_json::to_string(msg).expect("json")).expect("write");
        tx.flush().expect("flush");
    }

    fn recv(&mut self) -> Value {
        let mut line = String::new();
        let n = self.rx.read_line(&mut line).expect("read");
        assert!(n > 0, "unexpected EOF from server");
        serde_json::from_str(line.trim()).expect("valid JSON-RPC line")
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

struct TempRepo {
    dir: PathBuf,
}

impl TempRepo {
    fn new(label: &str) -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("cutver-mcp-t6-{label}-{}-{id}", std::process::id()));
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
fn same_root_mutation_answers_busy_immediately_without_queueing_and_releases_on_finish() {
    let repo = TempRepo::new("same-root");
    let mut mcp = Harness::spawn();

    // 1. Start first mutating call on repo; wait until it holds the lock and requests elicitation.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo.root_str(), "name": "lint" } }
    }));
    let elicit_1 = mcp.recv();
    assert_eq!(elicit_1["method"], "elicitation/create");

    // 2. While call #1 holds the lock, send a second mutating call using a non-canonical spelling
    //    (`<root>/.`) to prove canonicalization catches aliases and returns `busy` without queueing.
    let alias_root = repo.dir.join(".").to_string_lossy().to_string();
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": alias_root, "name": "sec" } }
    }));
    let busy_resp = mcp.recv();
    assert_eq!(busy_resp["id"], 2, "second call must answer immediately, not queue");
    assert_eq!(busy_resp["result"]["isError"], true);
    assert_eq!(busy_resp["result"]["structuredContent"]["error"]["code"], "busy");

    // 3. Read-only calls on the same locked root still proceed immediately.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": "gate_list", "arguments": { "root": repo.root_str() } }
    }));
    let ro_resp = mcp.recv();
    assert_eq!(ro_resp["id"], 3);
    assert_eq!(ro_resp["result"]["isError"], false);

    // 4. Decline call #1 -> lock is released cleanly.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit_1["id"],
        "result": { "action": "decline" }
    }));
    let declined_resp = mcp.recv();
    assert_eq!(declined_resp["id"], 1);
    assert_eq!(
        declined_resp["result"]["structuredContent"]["error"]["code"],
        "authorization_declined"
    );

    // 5. Subsequent mutating call on the same root now acquires the lock and succeeds.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo.root_str(), "name": "lint" } }
    }));
    let elicit_4 = mcp.recv();
    assert_eq!(elicit_4["method"], "elicitation/create");
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit_4["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let ok_resp = mcp.recv();
    assert_eq!(ok_resp["id"], 4);
    assert_eq!(ok_resp["result"]["isError"], false, "post-release mutation: {ok_resp}");
    assert!(repo.read("cutver.toml").contains("\"lint\""));
}

#[test]
fn two_distinct_roots_run_in_parallel_and_complete_independently() {
    let repo_a = TempRepo::new("parallel-a");
    let repo_b = TempRepo::new("parallel-b");
    let mut mcp = Harness::spawn();

    // Send mutating calls for repo A and repo B back-to-back without answering either first.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo_a.root_str(), "name": "alpha" } }
    }));
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": 20,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo_b.root_str(), "name": "beta" } }
    }));

    // Both repositories must reach `elicitation/create` concurrently (neither queues behind the other).
    let f1 = mcp.recv();
    let f2 = mcp.recv();
    assert_eq!(f1["method"], "elicitation/create", "frame 1: {f1}");
    assert_eq!(f2["method"], "elicitation/create", "frame 2: {f2}");

    let (elicit_a, elicit_b) = if f1["params"]["message"].as_str().unwrap_or_default().contains("alpha") {
        (f1, f2)
    } else {
        (f2, f1)
    };
    assert!(
        elicit_a["params"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("alpha")
    );
    assert!(
        elicit_b["params"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("beta")
    );

    // Approve repo B FIRST while repo A is still waiting on human elicitation!
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit_b["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let resp_b = mcp.recv();
    assert_eq!(resp_b["id"], 20, "repo B must complete while repo A is still pending");
    assert_eq!(resp_b["result"]["isError"], false, "repo B: {resp_b}");
    assert!(repo_b.read("cutver.toml").contains("\"beta\""));
    assert!(
        !repo_a.read("cutver.toml").contains("\"alpha\""),
        "repo A must still be untouched while awaiting approval"
    );

    // Now approve repo A.
    mcp.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit_a["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let resp_a = mcp.recv();
    assert_eq!(resp_a["id"], 10);
    assert_eq!(resp_a["result"]["isError"], false, "repo A: {resp_a}");
    assert!(repo_a.read("cutver.toml").contains("\"alpha\""));
}

struct ProcessHarness {
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl ProcessHarness {
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cutver-mcp"))
            .arg("--cutver")
            .arg(cutver_binary())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("spawn cutver-mcp");
        let stdin = child.stdin.take().expect("child stdin");
        let stdout = BufReader::new(child.stdout.take().expect("child stdout"));
        let mut h = Self {
            child: Some(child),
            stdin: Some(stdin),
            stdout,
        };
        h.send(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": { "elicitation": {} },
                "clientInfo": { "name": "cross-process-lock-test", "version": "1.0.0" }
            }
        }));
        let init = h.recv();
        assert_eq!(init["id"], 0);
        h.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        h
    }

    fn send(&mut self, msg: &Value) {
        let stdin = self.stdin.as_mut().expect("child stdin open");
        writeln!(stdin, "{}", serde_json::to_string(msg).expect("json")).expect("write");
        stdin.flush().expect("flush");
    }

    fn recv(&mut self) -> Value {
        let mut line = String::new();
        let n = self.stdout.read_line(&mut line).expect("read");
        assert!(n > 0, "unexpected EOF from cutver-mcp child process");
        serde_json::from_str(line.trim()).expect("valid JSON-RPC line")
    }

    fn kill_and_wait(&mut self) {
        self.stdin.take();
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for ProcessHarness {
    fn drop(&mut self) {
        self.stdin.take();
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[test]
fn separate_mcp_processes_enforce_cross_process_lock_and_recover_after_crash() {
    let repo_a = TempRepo::new("xproc-a");
    let repo_b = TempRepo::new("xproc-b");
    let mut proc1 = ProcessHarness::spawn();
    let mut proc2 = ProcessHarness::spawn();

    // 1. Process 1 starts a mutating call on repo_a and blocks on elicitation while holding the lock.
    proc1.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo_a.root_str(), "name": "lint" } }
    }));
    let elicit_1 = proc1.recv();
    assert_eq!(elicit_1["method"], "elicitation/create", "proc1 elicit: {elicit_1}");

    // 2. Process 2 attempts a mutating call on repo_a using an alias spelling (`<root>/.`).
    //    It must refuse immediately with `busy` instead of racing or queueing.
    let alias_a = repo_a.dir.join(".").to_string_lossy().to_string();
    proc2.send(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": alias_a, "name": "sec" } }
    }));
    let busy_resp = proc2.recv();
    assert_eq!(
        busy_resp["id"], 2,
        "proc2 must answer busy immediately, got: {busy_resp}"
    );
    assert_eq!(
        busy_resp["result"]["isError"], true,
        "proc2 must return an error, got: {busy_resp}"
    );
    assert_eq!(
        busy_resp["result"]["structuredContent"]["error"]["code"], "busy",
        "proc2 must return typed `busy` refusal, got: {busy_resp}"
    );

    // 3. Read-only calls on repo_a from process 2 remain non-blocking.
    proc2.send(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": { "name": "gate_list", "arguments": { "root": repo_a.root_str() } }
    }));
    let ro_resp = proc2.recv();
    assert_eq!(ro_resp["id"], 3);
    assert_eq!(ro_resp["result"]["isError"], false, "read-only call: {ro_resp}");

    // 4. Process 2 mutating a distinct repository (repo_b) proceeds concurrently.
    proc2.send(&json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo_b.root_str(), "name": "beta" } }
    }));
    let elicit_b = proc2.recv();
    assert_eq!(elicit_b["method"], "elicitation/create", "repo_b elicit: {elicit_b}");
    proc2.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit_b["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let resp_b = proc2.recv();
    assert_eq!(resp_b["id"], 4);
    assert_eq!(resp_b["result"]["isError"], false, "repo_b mutation: {resp_b}");
    assert!(repo_b.read("cutver.toml").contains("\"beta\""));

    // 5. No lockfile is created inside the repository working tree.
    let status = Command::new("git")
        .current_dir(&repo_a.dir)
        .args(["status", "--porcelain"])
        .output()
        .expect("git status");
    assert!(status.status.success());
    assert!(
        String::from_utf8_lossy(&status.stdout).trim().is_empty(),
        "repo_a working tree must stay clean while locked: {}",
        String::from_utf8_lossy(&status.stdout)
    );

    // 6. Abruptly kill process 1 while it still holds the lock; OS must release the lock automatically.
    proc1.kill_and_wait();

    // 7. Process 2 can now acquire the lock on repo_a and complete the mutation.
    proc2.send(&json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": { "name": "gate_add", "arguments": { "root": repo_a.root_str(), "name": "lint" } }
    }));
    let elicit_5 = proc2.recv();
    assert_eq!(
        elicit_5["method"], "elicitation/create",
        "post-crash lock must be free: {elicit_5}"
    );
    proc2.send(&json!({
        "jsonrpc": "2.0",
        "id": elicit_5["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let ok_resp = proc2.recv();
    assert_eq!(ok_resp["id"], 5);
    assert_eq!(ok_resp["result"]["isError"], false, "post-crash mutation: {ok_resp}");
    assert!(repo_a.read("cutver.toml").contains("\"lint\""));
}

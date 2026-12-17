//! End-to-end binary-level release-cut proof for `cutver-mcp` (`#324` T9).
//!
//! Spawns the real compiled `cutver-mcp` binary over OS stdin/stdout pipes driving the real compiled
//! `cutver` binary against an isolated fixture repository with a local bare remote. Simulates a
//! human answering every `elicitation/create` prompt and asserts:
//! - the annotated release tag exists locally and on `origin`
//! - the rendered changelog entry landed in `CHANGELOG.md`
//! - the gate attestation file exists under `.cutver/attestations/` and is reported by `gate_list`
//! - every JSON envelope received by the MCP host matches the documented machine contract
//! - `doctor --check-changelog` reports exit code `0` after the release
//! - the `cutver-mcp` child exits `0` with empty stderr when stdin closes

use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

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

struct ChildMcpHost {
    child: Child,
    stdin: Option<ChildStdin>,
    stdout: BufReader<ChildStdout>,
}

impl ChildMcpHost {
    fn spawn() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_cutver-mcp"))
            .arg("--cutver")
            .arg(cutver_binary())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn cutver-mcp binary");
        let stdin = child.stdin.take().expect("child stdin");
        let stdout = BufReader::new(child.stdout.take().expect("child stdout"));
        Self {
            child,
            stdin: Some(stdin),
            stdout,
        }
    }

    fn send(&mut self, msg: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin still open");
        let line = serde_json::to_string(msg).expect("serialize JSON-RPC");
        writeln!(stdin, "{line}").expect("write JSON-RPC line to cutver-mcp");
        stdin.flush().expect("flush child stdin");
    }

    fn recv(&mut self) -> Value {
        let mut line = String::new();
        let n = self.stdout.read_line(&mut line).expect("read line from cutver-mcp");
        assert!(n > 0, "unexpected EOF reading from cutver-mcp stdout");
        serde_json::from_str(line.trim()).expect("valid JSON-RPC frame from cutver-mcp")
    }

    fn shutdown_and_assert_clean(mut self) {
        self.stdin.take(); // close stdin so the server exits its run_loop cleanly
        let output = self.child.wait_with_output().expect("wait for cutver-mcp exit");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "cutver-mcp exited with {}; stderr={stderr}",
            output.status
        );
        assert!(
            stderr.trim().is_empty(),
            "cutver-mcp must emit nothing on stderr during a clean session; got: {stderr}"
        );
    }
}

struct FixtureRepo {
    dir: PathBuf,
    remote: PathBuf,
}

impl FixtureRepo {
    fn new() -> Self {
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("cutver-mcp-t9-e2e-{}-{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("work");
        let remote = base.join("origin.git");
        std::fs::create_dir_all(&dir).expect("create work dir");
        std::fs::create_dir_all(&remote).expect("create bare remote");
        let repo = Self { dir, remote };
        repo.init();
        repo
    }

    fn write(&self, rel: &str, content: &str) {
        let path = self.dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        std::fs::write(path, content).expect("write fixture file");
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.dir.join(rel)).expect("read fixture file")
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

    fn init(&self) {
        self.git_in(&self.remote, &["init", "--bare", "-q"]);
        self.write(
            "package.json",
            "{\n  \"name\": \"mcp-e2e-demo\",\n  \"version\": \"1.2.3\"\n}\n",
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
dir = ".cutver/attestations"
require = ["smoke"]
"#,
        );
        self.git(&["init", "-q"]);
        self.git(&["config", "user.email", "release@example.com"]);
        self.git(&["config", "user.name", "Release Bot"]);
        self.git(&["checkout", "-B", "main"]);
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", "chore: initial commit"]);
        self.git(&["tag", "-a", "v1.2.3", "-m", "Release 1.2.3"]);
        self.git(&["remote", "add", "origin", &self.remote.to_string_lossy()]);
        self.git(&["push", "-q", "-u", "origin", "main", "--tags"]);

        self.write("src/status.txt", "ok\n");
        self.git(&["add", "src/status.txt"]);
        self.git(&[
            "commit",
            "-q",
            "-m",
            "feat(api): add status endpoint",
            "-m",
            "NO-BREAKING-CHANGE: additive status endpoint",
        ]);
        self.git(&["push", "-q", "origin", "main"]);
    }

    fn root_str(&self) -> String {
        self.dir.to_string_lossy().to_string()
    }
}

impl Drop for FixtureRepo {
    fn drop(&mut self) {
        if let Some(base) = self.dir.parent() {
            let _ = std::fs::remove_dir_all(base);
        }
    }
}

#[test]
fn release_is_cut_end_to_end_through_cutver_mcp_binary_with_human_elicitation() {
    let repo = FixtureRepo::new();
    let root = repo.root_str();
    let mut host = ChildMcpHost::spawn();

    // 1. Initialize handshake declaring `capabilities.elicitation`.
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-06-18",
            "capabilities": { "elicitation": {} },
            "clientInfo": { "name": "e2e-host", "version": "1.0.0" }
        }
    }));
    let init = host.recv();
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "cutver-mcp");
    assert!(
        init["result"]["serverInfo"]["cutverVersion"]
            .as_str()
            .unwrap_or_default()
            .starts_with("cutver ")
    );
    host.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    // 2. Read-only `release_plan` previews 1.2.3 -> 1.3.0 with rendered changelog notes.
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": { "name": "release_plan", "arguments": { "root": root } }
    }));
    let plan_resp = host.recv();
    assert_eq!(plan_resp["id"], 2);
    assert_eq!(plan_resp["result"]["isError"], false, "plan: {plan_resp}");
    assert_eq!(plan_resp["result"]["structuredContent"]["exitCode"], 0);
    let plan_data = &plan_resp["result"]["structuredContent"]["data"];
    assert_eq!(plan_data["next_version"], "1.3.0");
    assert_eq!(plan_data["read_only"], true);
    assert!(
        plan_data["notes"]
            .as_str()
            .unwrap_or_default()
            .contains("add status endpoint")
    );

    // 3. Phase 1: `release_bump` (`defer_publish: true`) with human approval over `release plan --json`.
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 3,
        "method": "tools/call",
        "params": {
            "name": "release_bump",
            "arguments": { "root": root, "level": "minor", "defer_publish": true }
        }
    }));
    let bump_elicit = host.recv();
    assert_eq!(bump_elicit["method"], "elicitation/create");
    let elicit_msg = bump_elicit["params"]["message"].as_str().unwrap_or_default();
    assert!(
        elicit_msg.contains("1.3.0"),
        "missing version in elicitation: {elicit_msg}"
    );
    assert!(
        elicit_msg.contains("add status endpoint"),
        "S4a: missing changelog entry in elicitation: {elicit_msg}"
    );
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": bump_elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let bump_resp = host.recv();
    assert_eq!(bump_resp["id"], 3);
    assert_eq!(bump_resp["result"]["isError"], false, "bump: {bump_resp}");
    assert_eq!(bump_resp["result"]["structuredContent"]["exitCode"], 0);
    let bump_data = &bump_resp["result"]["structuredContent"]["data"];
    assert_eq!(bump_data["schemaVersion"], 1);
    assert_eq!(bump_data["released"], true);
    assert_eq!(bump_data["deferred"], true);
    assert_eq!(bump_data["version"], "1.3.0");
    assert_eq!(bump_data["tag"], "v1.3.0");
    assert_eq!(bump_data["manifests"][0]["from"], "1.2.3");
    assert_eq!(bump_data["manifests"][0]["to"], "1.3.0");
    assert_eq!(bump_data["changelog_path"], "CHANGELOG.md");

    // Verify changelog entry and manifest on disk, no tag yet, and push branch to origin.
    assert!(repo.read("package.json").contains("\"1.3.0\""));
    let changelog = repo.read("CHANGELOG.md");
    assert!(changelog.contains("## [v1.3.0]"), "changelog:\n{changelog}");
    assert!(changelog.contains("add status endpoint"), "changelog:\n{changelog}");
    assert!(repo.git(&["tag", "--list", "v1.3.0"]).is_empty());
    repo.git(&["push", "-q", "origin", "main"]);
    let release_sha = repo.git(&["rev-parse", "HEAD"]);

    // 4. Attest required `smoke` gate through MCP and verify attestation file + `gate_list`.
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 4,
        "method": "tools/call",
        "params": {
            "name": "gate_attest",
            "arguments": {
                "root": root,
                "gate": "smoke",
                "commit": release_sha,
                "conclusion": "success",
                "run": "https://ci.example/runs/42"
            }
        }
    }));
    let attest_elicit = host.recv();
    assert_eq!(attest_elicit["method"], "elicitation/create");
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": attest_elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let attest_resp = host.recv();
    assert_eq!(attest_resp["id"], 4);
    assert_eq!(attest_resp["result"]["isError"], false, "attest: {attest_resp}");
    assert_eq!(attest_resp["result"]["structuredContent"]["data"]["schemaVersion"], 1);

    let attestation_file = repo.read(".cutver/attestations/smoke.json");
    assert!(attestation_file.contains(&release_sha));
    assert!(attestation_file.contains("\"success\""));

    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 5,
        "method": "tools/call",
        "params": { "name": "gate_list", "arguments": { "root": root, "commit": release_sha } }
    }));
    let gate_list_resp = host.recv();
    assert_eq!(gate_list_resp["id"], 5);
    assert_eq!(
        gate_list_resp["result"]["isError"], false,
        "gate_list: {gate_list_resp}"
    );
    assert_eq!(
        gate_list_resp["result"]["structuredContent"]["data"]["gates"][0]["name"],
        "smoke"
    );
    assert_eq!(
        gate_list_resp["result"]["structuredContent"]["data"]["gates"][0]["attested"],
        true
    );

    // 5. Phase 2: `release_publish` with human approval creates and pushes annotated tag `v1.3.0`.
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 6,
        "method": "tools/call",
        "params": { "name": "release_publish", "arguments": { "root": root, "tag": "v1.3.0" } }
    }));
    let pub_elicit = host.recv();
    assert_eq!(pub_elicit["method"], "elicitation/create");
    assert!(
        pub_elicit["params"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("v1.3.0")
    );
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": pub_elicit["id"],
        "result": { "action": "accept", "content": { "approved": true } }
    }));
    let pub_resp = host.recv();
    assert_eq!(pub_resp["id"], 6);
    assert_eq!(pub_resp["result"]["isError"], false, "publish: {pub_resp}");
    assert_eq!(pub_resp["result"]["structuredContent"]["exitCode"], 0);
    let pub_data = &pub_resp["result"]["structuredContent"]["data"];
    assert_eq!(pub_data["schemaVersion"], 1);
    assert_eq!(pub_data["tag"], "v1.3.0");
    assert_eq!(pub_data["commit"], release_sha);

    // Verify annotated tag exists both locally and on `origin`.
    assert_eq!(repo.git(&["tag", "--list", "v1.3.0"]), "v1.3.0");
    assert_eq!(repo.git(&["cat-file", "-t", "v1.3.0"]), "tag");
    assert_eq!(repo.git_in(&repo.remote, &["tag", "--list", "v1.3.0"]), "v1.3.0");

    // 6. Post-release `doctor --check-changelog` reports clean exit 0.
    host.send(&json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "tools/call",
        "params": { "name": "doctor", "arguments": { "root": root, "check_changelog": true } }
    }));
    let doctor_resp = host.recv();
    assert_eq!(doctor_resp["id"], 7);
    assert_eq!(doctor_resp["result"]["isError"], false, "doctor: {doctor_resp}");
    assert_eq!(doctor_resp["result"]["structuredContent"]["exitCode"], 0);

    // 7. Close stdin and confirm clean process shutdown with empty stderr.
    host.shutdown_and_assert_clean();
}

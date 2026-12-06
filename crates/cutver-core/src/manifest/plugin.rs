use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

use semver::Version;

use crate::manifest::{Error, ManifestEditor};
use crate::plugin::dto::{ManifestReadRequest, ManifestWriteRequest};
use crate::plugin::manager::PluginManager;
use crate::plugin::types::PluginName;

/// Manifest editor implementation backed by a plugin implementing capability `manifest.v1`.
#[derive(Debug)]
pub struct PluginManifestEditor {
    plugin_name: PluginName,
    path: String,
    manager: Arc<PluginManager>,
    /// Who answers for `plugin_name`, captured when the editor is built: the identity half of a
    /// [`ReadKey`], never something the plugin is asked.
    identity: String,
}

impl PluginManifestEditor {
    pub fn new(plugin_name: PluginName, path: String, manager: Arc<PluginManager>) -> Self {
        let identity = answering_program(&manager, &plugin_name);
        Self {
            plugin_name,
            path,
            manager,
            identity,
        }
    }
}

impl ManifestEditor for PluginManifestEditor {
    fn read_version(&self, content: &str) -> Result<Version, Error> {
        let key = ReadKey {
            identity: self.identity.clone(),
            path: self.path.clone(),
            content: content.to_string(),
        };
        if let Some(version) = answered_read(&key) {
            return Ok(version);
        }

        let req = ManifestReadRequest {
            path: self.path.clone(),
            content: content.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_read(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;

        let version = Version::parse(&res.version).map_err(|e| Error::InvalidVersion(res.version, e))?;
        record_answer(key, version.clone());
        Ok(version)
    }

    fn write_version(&self, content: &str, version: &Version) -> Result<String, Error> {
        let current_version = self.read_version(content)?.to_string();
        let req = ManifestWriteRequest {
            path: self.path.clone(),
            content: content.to_string(),
            current_version,
            next_version: version.to_string(),
        };
        let res = self
            .manager
            .dispatch_manifest_write(&self.plugin_name, &req)
            .map_err(Error::Plugin)?;

        Ok(res.content)
    }
}

/// One `read` question, as `manifest.v1` defines it: the request carries `path` and `content` and
/// nothing else (`docs/guides/plugin-capabilities.md`), so those two fields plus *who is asked* are
/// the whole input an answer depends on.
///
/// `identity` is not part of the question. It is there so two declared plugins offered the same
/// document never exchange answers: the memo must never be able to say "this document was already
/// read" about a different program.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct ReadKey {
    identity: String,
    path: String,
    content: String,
}

/// The `read` answers this process has already paid an invocation for.
///
/// S6 (#381): `cutver doctor` asks for the version of the document it reports on twice — once to
/// check every manifest for drift, once to print the dashboard row — and, before this memo, that was
/// two `runtime = "process"` children for one answer the run already had. The question is a pure
/// function of the bytes it hands over, so asking it once per document per process is the whole
/// contract; a second invocation buys nothing but the plugin's startup cost, doubled against the
/// per-call timeout.
///
/// Deliberately *not* a substitute for reading a document that changed: `content` is part of the
/// key, so different bytes are a different question and always reach the plugin.
static ANSWERED_READS: LazyLock<Mutex<HashMap<ReadKey, Version>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// How many documents are remembered. A `cutver` process is one command, and no command reads more
/// documents than a workspace has manifests; past this the memo restarts instead of growing with a
/// long-lived host that embeds the engine.
const MAX_ANSWERED_READS: usize = 64;

/// The answer this process already has, if this exact question was asked before.
fn answered_read(key: &ReadKey) -> Option<Version> {
    // A poisoned memo is a lost cache, never a wrong answer: fall through to a real invocation.
    ANSWERED_READS.lock().ok()?.get(key).cloned()
}

/// Remembers one successful answer. Failures are not remembered: a timeout or a refused call is not
/// an answer, and the next question deserves a real one.
fn record_answer(key: ReadKey, version: Version) {
    let Ok(mut reads) = ANSWERED_READS.lock() else { return };
    if reads.len() >= MAX_ANSWERED_READS {
        reads.clear();
    }
    reads.insert(key, version);
}

/// Who answers for `plugin_name`: its runtime and the artifact or command it runs.
///
/// A declaration the manager does not know yields no identity, which is the same condition that
/// makes the read itself fail; the memo simply never matches it.
fn answering_program(manager: &PluginManager, plugin_name: &PluginName) -> String {
    let Some(config) = manager.config(plugin_name) else {
        return String::new();
    };
    format!(
        "{}|{}|{}|{}",
        config.runtime.as_str(),
        config.command.as_deref().unwrap_or_default(),
        config.source.as_deref().unwrap_or_default(),
        config.hash.as_deref().unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::driver::PluginDriver;
    use crate::plugin::dto::{ManifestReadResponse, ManifestWriteResponse, PluginInvocation};
    use crate::plugin::types::{Capability, PluginConfig, PluginOperation, RuntimeKind};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Debug)]
    struct MockManifestDriver {
        name: PluginName,
    }

    impl PluginDriver for MockManifestDriver {
        fn name(&self) -> &PluginName {
            &self.name
        }

        fn invoke(&self, invocation: &PluginInvocation) -> Result<Vec<u8>, crate::plugin::PluginError> {
            assert_eq!(invocation.capability, Capability::ManifestV1);
            let payload = serde_json::to_vec(&invocation.payload).unwrap();
            if let Ok(req) = serde_json::from_slice::<ManifestWriteRequest>(&payload) {
                assert_eq!(invocation.operation, PluginOperation::Write);
                let replaced = req.content.replace(
                    &format!("version = {}", req.current_version),
                    &format!("version = {}", req.next_version),
                );
                let resp = ManifestWriteResponse { content: replaced };
                return Ok(serde_json::to_vec(&resp).unwrap());
            }

            if let Ok(req) = serde_json::from_slice::<ManifestReadRequest>(&payload) {
                assert_eq!(invocation.operation, PluginOperation::Read);
                // Mock parse logic: e.g. line starts with "version = "
                let ver = req
                    .content
                    .lines()
                    .find_map(|l| l.strip_prefix("version = "))
                    .unwrap_or("0.0.0");
                let resp = ManifestReadResponse {
                    version: ver.to_string(),
                };
                return Ok(serde_json::to_vec(&resp).unwrap());
            }

            panic!("unknown payload");
        }
    }

    #[test]
    fn test_plugin_manifest_editor_read_and_write() {
        let p_name = PluginName::new("mock-manifest").unwrap();
        let mut drivers: HashMap<PluginName, Box<dyn PluginDriver>> = HashMap::new();
        drivers.insert(p_name.clone(), Box::new(MockManifestDriver { name: p_name.clone() }));

        let mut configs = HashMap::new();
        configs.insert(
            p_name.clone(),
            PluginConfig {
                runtime: RuntimeKind::Process,
                source: None,
                hash: None,
                command: Some("mock".into()),
                capabilities: vec![Capability::ManifestV1],
                events: vec![],
                manifest_match: vec!["custom.manifest".into()],
                permissions: Default::default(),
                timeout_seconds: None,
                config: None,
            },
        );

        let manager = Arc::new(PluginManager::new(drivers, configs));
        let editor = PluginManifestEditor::new(p_name, "custom.manifest".into(), manager);

        let content = "name = foo\nversion = 1.2.3\n";
        let v = editor.read_version(content).unwrap();
        assert_eq!(v, Version::parse("1.2.3").unwrap());

        let next = Version::parse("1.2.4").unwrap();
        let new_content = editor.write_version(content, &next).unwrap();
        assert_eq!(new_content, "name = foo\nversion = 1.2.4\n");
    }

    /// A driver that answers `read` from the content it was handed and counts every invocation, so a
    /// test can see a spawn that produced no new information.
    #[derive(Debug)]
    struct CountingReadDriver {
        name: PluginName,
        calls: Arc<AtomicUsize>,
    }

    impl PluginDriver for CountingReadDriver {
        fn name(&self) -> &PluginName {
            &self.name
        }

        fn invoke(&self, invocation: &PluginInvocation) -> Result<Vec<u8>, crate::plugin::PluginError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            assert_eq!(invocation.capability, Capability::ManifestV1);
            let payload = serde_json::to_vec(&invocation.payload).unwrap();
            let req: ManifestReadRequest = serde_json::from_slice(&payload).unwrap();
            let version = req
                .content
                .lines()
                .find_map(|line| line.strip_prefix("version = "))
                .unwrap_or("0.0.0");
            let resp = ManifestReadResponse {
                version: version.to_string(),
            };
            Ok(serde_json::to_vec(&resp).unwrap())
        }
    }

    /// A manager with one plugin, answered by [`CountingReadDriver`]. `command` is the identity that
    /// tells two plugins apart, so each test states its own.
    fn counting_manager(name: &str, command: &str, calls: Arc<AtomicUsize>) -> (Arc<PluginManager>, PluginName) {
        let plugin = PluginName::new(name).unwrap();
        let mut drivers: HashMap<PluginName, Box<dyn PluginDriver>> = HashMap::new();
        drivers.insert(
            plugin.clone(),
            Box::new(CountingReadDriver {
                name: plugin.clone(),
                calls,
            }),
        );
        let mut configs = HashMap::new();
        configs.insert(
            plugin.clone(),
            PluginConfig {
                runtime: RuntimeKind::Process,
                source: None,
                hash: None,
                command: Some(command.into()),
                capabilities: vec![Capability::ManifestV1],
                events: vec![],
                manifest_match: vec![],
                permissions: Default::default(),
                timeout_seconds: None,
                config: None,
            },
        );
        (Arc::new(PluginManager::new(drivers, configs)), plugin)
    }

    /// S6 (#381): the second read of the same document is answered from what this process already
    /// paid for, because `read` is a function of `path` and `content` and nothing else. The two
    /// editors are built exactly as `cutver doctor` builds them — the drift check and the dashboard
    /// row each get their own, and neither knows about the other.
    #[test]
    fn a_second_read_of_the_same_document_is_answered_without_a_second_invocation() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (manager, plugin) = counting_manager("memo-probe", "memo-probe-program", Arc::clone(&calls));
        let content = "name = foo\nversion = 7.1.2\n";
        let drift = PluginManifestEditor::new(plugin.clone(), "memo/Chart.yaml".into(), Arc::clone(&manager));
        let dashboard = PluginManifestEditor::new(plugin, "memo/Chart.yaml".into(), Arc::clone(&manager));

        let first = drift.read_version(content).expect("the plugin answers the read");
        assert_eq!(first, Version::parse("7.1.2").unwrap());
        let second = dashboard.read_version(content).expect("the repeat read is answered");
        assert_eq!(second, first, "the document decides the answer, not which editor asked");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "one document read twice in one run is one invocation, not two processes"
        );

        // A memo, not a stale answer: different bytes are a different question and reach the plugin.
        dashboard
            .read_version("name = foo\nversion = 7.2.0\n")
            .expect("a changed document is read again");
        assert_eq!(
            calls.load(Ordering::SeqCst),
            2,
            "a document that changed under the run is never served an answer for its old bytes"
        );
    }

    /// The memo is keyed on who answers as well as what it is asked: two declared plugins offered the
    /// same document are two questions, so neither can inherit the other's answer.
    #[test]
    fn the_memo_never_hands_one_plugins_answer_to_another() {
        let first_calls = Arc::new(AtomicUsize::new(0));
        let second_calls = Arc::new(AtomicUsize::new(0));
        let (first_manager, first_plugin) = counting_manager("memo-a", "program-a", Arc::clone(&first_calls));
        let (second_manager, second_plugin) = counting_manager("memo-b", "program-b", Arc::clone(&second_calls));
        let content = "name = foo\nversion = 9.9.9\n";

        let a = PluginManifestEditor::new(first_plugin, "shared/Chart.yaml".into(), first_manager);
        let b = PluginManifestEditor::new(second_plugin, "shared/Chart.yaml".into(), second_manager);
        a.read_version(content).expect("the first plugin answers");
        b.read_version(content).expect("the second plugin answers for itself");

        assert_eq!(
            (first_calls.load(Ordering::SeqCst), second_calls.load(Ordering::SeqCst)),
            (1, 1),
            "the same document offered to two plugins is two questions, not one"
        );
    }
}

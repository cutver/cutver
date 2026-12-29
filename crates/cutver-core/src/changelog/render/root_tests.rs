//! S8: a plugin render advertises the root the invocation resolved, not the process directory.
//!
//! `--root <PATH>` (#346 block 3) moves the repository away from the process working directory, so the
//! root a plugin request carries has to travel with the call instead of being read back from the
//! process: the sandbox mounts come from `Config::root_dir`, and a request that advertised a different
//! directory would describe a workspace the plugin cannot open.
//!
//! This file exists beside `tests.rs` rather than inside it because that file is at its recorded cap in
//! `tests/source_line_budget.rs`, and the cap may only shrink.

use crate::changelog::build_context;
use crate::changelog::render::body::{render_body_with_plugin, render_body_with_plugin_at};
use crate::config::Changelog;
use crate::conventional::ConventionalCommit;
use crate::plugin::PluginManager;
use crate::plugin::types::{Capability, PluginConfig, PluginName, RuntimeKind};
use std::collections::HashMap;
use std::path::PathBuf;

/// The body the mock plugin answers, so a passing render is recognisable.
const BODY: &str = "### Custom Notes\n* Handled by mock plugin";

/// A driver that answers [`BODY`] and records the `root_dir` of the request it receives.
///
/// Local to this file on purpose: the mock in `tests.rs` answers a render and holds nothing, and a
/// shared fixture whose only extra field exists for one test is a fixture two tests have to keep
/// agreeing about.
#[derive(Debug)]
struct RootRecordingDriver {
    name: PluginName,
    advertised_root: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl crate::plugin::driver::PluginDriver for RootRecordingDriver {
    fn name(&self) -> &PluginName {
        &self.name
    }

    fn invoke(&self, invocation: &crate::plugin::dto::PluginInvocation) -> Result<Vec<u8>, crate::plugin::PluginError> {
        assert_eq!(invocation.capability, Capability::ChangelogV1);
        assert_eq!(invocation.operation, crate::plugin::types::PluginOperation::Render);
        let req: crate::plugin::dto::ChangelogRenderRequest =
            serde_json::from_value(invocation.payload.clone()).expect("valid changelog request payload");
        *self.advertised_root.lock().expect("the observed root lock poisoned") = Some(req.root_dir.clone());
        let res = crate::plugin::dto::ChangelogRenderResponse { body: BODY.to_string() };
        Ok(serde_json::to_vec(&res).unwrap())
    }
}

#[test]
fn a_plugin_render_advertises_the_root_it_was_given_instead_of_the_process_directory() {
    let named_root = if cfg!(windows) {
        PathBuf::from(r"C:\work\repo")
    } else {
        PathBuf::from("/work/repo")
    };
    let process_dir = std::env::current_dir().expect("this test needs a working directory");
    assert_ne!(
        named_root, process_dir,
        "the fixture root must differ from the process directory, or this test proves nothing"
    );

    let p_name = PluginName::new("mock-formatter").unwrap();
    let advertised = std::sync::Arc::new(std::sync::Mutex::new(None));
    let driver = Box::new(RootRecordingDriver {
        name: p_name.clone(),
        advertised_root: advertised.clone(),
    });
    let mut drivers = HashMap::new();
    drivers.insert(p_name.clone(), driver as Box<dyn crate::plugin::driver::PluginDriver>);
    let mut configs = HashMap::new();
    configs.insert(
        p_name.clone(),
        PluginConfig {
            runtime: RuntimeKind::Process,
            source: None,
            hash: None,
            command: Some("mock".into()),
            capabilities: vec![Capability::ChangelogV1],
            events: vec![],
            manifest_match: vec![],
            permissions: Default::default(),
            timeout_seconds: None,
            config: None,
            ..Default::default()
        },
    );
    let manager = PluginManager::new(drivers, configs);

    let changelog_cfg = Changelog {
        format: "plugin".into(),
        plugin: Some("mock-formatter".into()),
        ..Default::default()
    };
    let commits = vec![ConventionalCommit::parse("feat: add mock feature").unwrap()];
    let ctx = build_context(
        "1.0.0",
        None,
        "v1.0.0",
        None,
        "2026-04-10",
        None,
        &commits,
        vec![],
        true,
        "fallback",
    );

    let body = render_body_with_plugin_at(&changelog_cfg, &commits, &ctx, Some(&manager), &named_root)
        .expect("the mock plugin renders");
    assert_eq!(body, BODY);
    assert_eq!(
        advertised.lock().unwrap().clone(),
        Some(named_root.to_string_lossy().to_string()),
        "the request must advertise the root the caller named"
    );

    // The entry point that names no root keeps the behaviour it always had: the process directory.
    render_body_with_plugin(&changelog_cfg, &commits, &ctx, Some(&manager)).expect("the mock plugin renders");
    assert_eq!(
        advertised.lock().unwrap().clone(),
        Some(process_dir.to_string_lossy().to_string()),
        "without a named root, the advertised root stays the process directory"
    );
}

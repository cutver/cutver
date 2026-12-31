//! `cutver plugin verify|check`: verify artifact digests and driver health (ADR-0023).

use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cli::machine::FailureCode;
use crate::contract::Versioned;
use crate::plugin::manage::{self, DigestState, PluginStatus};
use crate::plugin::types::RuntimeKind;
use crate::plugin::{PluginCacheRoot, PluginManager};
use crate::warnings::WarningSink;

use super::super::dispatch::print_error;
use super::super::loading::load_config;

#[derive(Serialize)]
struct VerifyIssue {
    plugin: String,
    reason: String,
}

#[derive(Serialize)]
struct PluginVerifyDoc {
    ok: bool,
    checked: usize,
    driver_error: Option<String>,
    issues: Vec<VerifyIssue>,
}

pub(super) fn run_verify(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    json: bool,
) -> i32 {
    run_common(warnings, root, config_override, false, json)
}

pub(super) fn run_check(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    json: bool,
) -> i32 {
    run_common(warnings, root, config_override, true, json)
}

fn run_common(
    warnings: &WarningSink,
    root: Option<&Path>,
    config_override: Option<PathBuf>,
    check_drivers: bool,
    json: bool,
) -> i32 {
    let config = match load_config(warnings, root, config_override) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let cache = match PluginCacheRoot::resolve() {
        Ok(c) => c,
        Err(err) => {
            print_error(FailureCode::Plugin, err);
            return 1;
        }
    };
    let statuses = manage::list_statuses(&config, &cache);
    let mut issues = collect_status_issues(&statuses);
    let driver_error = if check_drivers {
        PluginManager::from_config(&config.plugins, &config.root_dir)
            .err()
            .map(|e| e.to_string())
    } else {
        None
    };
    if let Some(ref err) = driver_error {
        issues.push(VerifyIssue {
            plugin: "*".to_string(),
            reason: err.clone(),
        });
    }
    let ok = issues.is_empty();
    let doc = PluginVerifyDoc {
        ok,
        checked: statuses.len(),
        driver_error,
        issues,
    };
    if json {
        let code = print_json(&doc);
        return if code != 0 { code } else { if ok { 0 } else { 1 } };
    }
    if ok {
        println!("verified {} plugin(s): ok", doc.checked);
        return 0;
    }
    for issue in &doc.issues {
        println!("{}: {}", issue.plugin, issue.reason);
    }
    1
}

fn collect_status_issues(statuses: &[PluginStatus]) -> Vec<VerifyIssue> {
    let mut issues = Vec::new();
    for status in statuses {
        if status.runtime != RuntimeKind::Wasm {
            continue;
        }
        if !status.installed {
            issues.push(VerifyIssue {
                plugin: status.name.to_string(),
                reason: "artifact is not installed in cache".to_string(),
            });
            continue;
        }
        if status.digest == DigestState::Mismatched {
            issues.push(VerifyIssue {
                plugin: status.name.to_string(),
                reason: "cached artifact SHA-256 digest mismatches cutver.toml".to_string(),
            });
        }
    }
    issues
}

fn print_json<T: Serialize>(doc: &T) -> i32 {
    match serde_json::to_string(&Versioned::new(doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Plugin, format!("failed to render plugin JSON: {err}"));
            1
        }
    }
}

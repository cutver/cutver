//! `cutver config show|validate`: inspect and validate resolved `cutver.toml` (ADR-0023).

use serde::Serialize;

use crate::cli::machine::FailureCode;
use crate::cli::path::relativize_path;
use crate::config::Config;
use crate::contract::Versioned;

use super::dispatch::print_error;

#[derive(Serialize)]
struct ConfigShowDoc {
    root_dir: String,
    primary_source: String,
    manifest_count: usize,
    tag_prefix: String,
    require_branch: Option<String>,
    require_clean_tree: bool,
    gates_dir: String,
    required_gates: Vec<String>,
    publish_push: bool,
    warnings: Vec<String>,
}

#[derive(Serialize)]
struct ConfigValidateDoc {
    ok: bool,
    primary_source: String,
    manifest_count: usize,
    warnings: Vec<String>,
}

pub fn run_config_show(config: &Config, json: bool) -> i32 {
    let doc = ConfigShowDoc {
        root_dir: config.root_dir.to_string_lossy().replace('\\', "/"),
        primary_source: relativize_path(&config.version.current_source, Some(&config.root_dir)),
        manifest_count: config.manifest.len(),
        tag_prefix: config.git.tag_prefix.to_string(),
        require_branch: config.git.require_branch.clone(),
        require_clean_tree: config.git.require_clean_tree,
        gates_dir: config.gates.dir.clone(),
        required_gates: config.gates.require.iter().map(ToString::to_string).collect(),
        publish_push: config.publish.push,
        warnings: config.deprecations.iter().map(|d| d.message()).collect(),
    };
    if json {
        return print_json(doc);
    }
    println!("root_dir: {}", doc.root_dir);
    println!("primary_source: {}", doc.primary_source);
    println!("manifests: {}", doc.manifest_count);
    println!("tag_prefix: {}", doc.tag_prefix);
    println!("require_branch: {}", doc.require_branch.as_deref().unwrap_or("none"));
    println!("require_clean_tree: {}", doc.require_clean_tree);
    println!("gates_dir: {}", doc.gates_dir);
    println!("publish_push: {}", doc.publish_push);
    0
}

pub fn run_config_validate(config: &Config, json: bool) -> i32 {
    let warnings: Vec<String> = config.deprecations.iter().map(|d| d.message()).collect();
    let doc = ConfigValidateDoc {
        ok: true,
        primary_source: relativize_path(&config.version.current_source, Some(&config.root_dir)),
        manifest_count: config.manifest.len(),
        warnings,
    };
    if json {
        return print_json(doc);
    }
    println!(
        "cutver.toml is valid ({} manifest(s), primary: {})",
        doc.manifest_count, doc.primary_source
    );
    for warning in &doc.warnings {
        eprintln!("warning: {warning}");
    }
    0
}

pub fn run_config_schema() -> i32 {
    match serde_json::to_string_pretty(&crate::contract::machine_contract_schema()) {
        Ok(text) => {
            println!("{text}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Config, format!("failed to render schema JSON: {err}"));
            1
        }
    }
}

#[derive(Serialize)]
struct MigrationItem {
    message: String,
    removal_version: String,
}

#[derive(Serialize)]
struct ConfigMigrateDoc {
    clean: bool,
    dry_run: bool,
    deprecations: Vec<MigrationItem>,
}

pub fn run_config_migrate(config: &Config, dry_run: bool, json: bool) -> i32 {
    let deprecations: Vec<MigrationItem> = config
        .deprecations
        .iter()
        .map(|d| MigrationItem {
            message: d.message(),
            removal_version: crate::config::REMOVAL_VERSION.to_string(),
        })
        .collect();
    let doc = ConfigMigrateDoc {
        clean: deprecations.is_empty(),
        dry_run,
        deprecations,
    };
    if json {
        return print_json(doc);
    }
    if doc.clean {
        println!("cutver.toml uses no deprecated keys");
        return 0;
    }
    for item in &doc.deprecations {
        println!("[remove in {}] {}", item.removal_version, item.message);
    }
    0
}

fn print_json<T: Serialize>(doc: T) -> i32 {
    match serde_json::to_string(&Versioned::new(&doc)) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(err) => {
            print_error(FailureCode::Config, format!("failed to render config JSON: {err}"));
            1
        }
    }
}

//! `cutver repo info`: structured repository metadata (ADR-0023).

use serde::Serialize;

use crate::cli::machine::FailureCode;
use crate::config::Config;
use crate::contract::Versioned;
use crate::git;

use super::dispatch::print_error;

#[derive(Serialize)]
struct RepoInfoDoc {
    root_dir: String,
    branch: String,
    head: Option<String>,
    remote_url: Option<String>,
    has_origin: bool,
    clean: bool,
    latest_tag: Option<String>,
}

pub fn run_repo_info(config: &Config, json: bool) -> i32 {
    let doc = RepoInfoDoc {
        root_dir: config.root_dir.to_string_lossy().replace('\\', "/"),
        branch: git::current_branch(&config.root_dir).unwrap_or_else(|_| "detached".to_string()),
        head: git::rev_parse(&config.root_dir, "HEAD").ok(),
        remote_url: git::remote_url(&config.root_dir),
        has_origin: git::has_remote(&config.root_dir, "origin"),
        clean: git::status_files(&config.root_dir)
            .map(|f| f.is_empty())
            .unwrap_or(false),
        latest_tag: git::latest_tag(&config.root_dir, Some(&config.git.tag_prefix))
            .ok()
            .flatten(),
    };
    if json {
        return match serde_json::to_string(&Versioned::new(&doc)) {
            Ok(line) => {
                println!("{line}");
                0
            }
            Err(err) => {
                print_error(FailureCode::Open, format!("failed to render repo info JSON: {err}"));
                1
            }
        };
    }
    println!("root_dir: {}", doc.root_dir);
    println!("branch: {}", doc.branch);
    println!("head: {}", doc.head.as_deref().unwrap_or("none"));
    println!("remote_url: {}", doc.remote_url.as_deref().unwrap_or("none"));
    println!("clean: {}", doc.clean);
    println!("latest_tag: {}", doc.latest_tag.as_deref().unwrap_or("none"));
    0
}

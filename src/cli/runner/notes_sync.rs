//! `cutver release notes-sync`: synchronizes published release notes through a `forge.v1` plugin.

use crate::bump::{self, NotesSyncRequest};
use crate::cli::machine::FailureCode;
use crate::config;
use crate::contract::Versioned;

use super::dispatch::print_error;

pub fn run_notes_sync(config: &config::Config, request: &NotesSyncRequest, json: bool) -> i32 {
    match bump::run_notes_sync(config, request) {
        Ok(summary) => {
            if json {
                match serde_json::to_string(&Versioned::new(&summary)) {
                    Ok(text) => println!("{text}"),
                    Err(e) => {
                        print_error(FailureCode::Report, e);
                        return 1;
                    }
                }
            } else if summary.dry_run {
                println!(
                    "Dry run: would sync release notes for '{}' (source '{}', commit {}) via plugin '{}'.",
                    summary.tag, summary.source, summary.commit, summary.plugin
                );
            } else {
                let state = if summary.changed { "updated" } else { "unchanged" };
                println!(
                    "Synced release notes for '{}' ({state}, source '{}') via plugin '{}'.",
                    summary.tag, summary.source, summary.plugin
                );
                if let Some(url) = &summary.release_url {
                    println!("Release: {url}");
                }
            }
            0
        }
        Err(e) => {
            print_error(FailureCode::NotesSync, e);
            1
        }
    }
}

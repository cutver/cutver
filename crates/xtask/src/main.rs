//! Development-only codegen CLI emitting single-source Cutver contract artifacts (ADR-0024).

#![forbid(unsafe_code)]

mod codegen;
mod typescript;

use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "codegen" => run(false),
        [cmd, flag] if cmd == "codegen" && flag == "--check" => run(true),
        _ => {
            eprintln!("usage: cargo run --locked -p xtask -- codegen [--check]");
            ExitCode::FAILURE
        }
    }
}

fn run(check_only: bool) -> ExitCode {
    let root = repo_root();
    match codegen::run(&root, check_only) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("xtask error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

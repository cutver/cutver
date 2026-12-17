//! Thin entry point for `cutver-mcp` (zero `clap`, ADR-0010 Decision #1).

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    match parse_args(std::env::args().skip(1)) {
        Ok(Action::Run(binary)) => match cutver_mcp::run_stdio(binary) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("cutver-mcp: I/O error: {err}");
                ExitCode::FAILURE
            }
        },
        Ok(Action::Version) => {
            println!("cutver-mcp {}", cutver_mcp::SERVER_VERSION);
            ExitCode::SUCCESS
        }
        Ok(Action::Help) => {
            println!(
                "cutver-mcp {}\n\nUsage: cutver-mcp [--cutver <PATH>] [--version] [--help]",
                cutver_mcp::SERVER_VERSION
            );
            ExitCode::SUCCESS
        }
        Err(msg) => {
            eprintln!("cutver-mcp: {msg}");
            ExitCode::from(2)
        }
    }
}

enum Action {
    Run(Option<PathBuf>),
    Version,
    Help,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Result<Action, String> {
    let mut binary = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" | "-V" => return Ok(Action::Version),
            "--help" | "-h" => return Ok(Action::Help),
            "--cutver" => {
                let value = args
                    .next()
                    .ok_or_else(|| "flag `--cutver` requires a path argument".to_string())?;
                binary = Some(PathBuf::from(value));
            }
            other => return Err(format!("unknown argument '{other}' (try `--help`)")),
        }
    }
    Ok(Action::Run(binary))
}

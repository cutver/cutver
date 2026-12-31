//! Pure-Rust shell completion generator derived directly from `Cli::command()` (zero extra deps).

use std::fmt::Write;

use clap::CommandFactory;

use crate::cli::args::{Cli, ShellKind};

/// Writes a shell completion script for `shell` to stdout.
pub fn run_config_completions(shell: ShellKind) -> i32 {
    let root = Cli::command();
    let script = match shell {
        ShellKind::Bash => render_bash(&root),
        ShellKind::Zsh => render_zsh(&root),
        ShellKind::Fish => render_fish(&root),
        ShellKind::Powershell => render_powershell(&root),
    };
    print!("{script}");
    0
}

fn subcommands_of(cmd: &clap::Command) -> Vec<(String, Vec<String>)> {
    cmd.get_subcommands()
        .filter(|sub| !sub.is_hide_set() && !sub.get_name().eq_ignore_ascii_case("external"))
        .map(|sub| {
            let children = sub
                .get_subcommands()
                .filter(|c| !c.is_hide_set())
                .map(|c| c.get_name().to_string())
                .collect();
            (sub.get_name().to_string(), children)
        })
        .collect()
}

fn render_bash(root: &clap::Command) -> String {
    let subs = subcommands_of(root);
    let top: Vec<&str> = subs.iter().map(|(n, _)| n.as_str()).collect();
    let mut out = String::new();
    writeln!(out, "_cutver() {{").unwrap();
    writeln!(out, "  local cur prev").unwrap();
    writeln!(out, "  cur=\"${{COMP_WORDS[COMP_CWORD]}}\"").unwrap();
    writeln!(out, "  prev=\"${{COMP_WORDS[COMP_CWORD-1]}}\"").unwrap();
    writeln!(out, "  if [[ $COMP_CWORD -eq 1 ]]; then").unwrap();
    writeln!(out, "    COMPREPLY=( $(compgen -W \"{}\" -- \"$cur\") )", top.join(" ")).unwrap();
    writeln!(out, "    return").unwrap();
    writeln!(out, "  fi").unwrap();
    writeln!(out, "  case \"$prev\" in").unwrap();
    for (name, children) in &subs {
        if children.is_empty() {
            continue;
        }
        writeln!(
            out,
            "    {name}) COMPREPLY=( $(compgen -W \"{}\" -- \"$cur\") ) ;;",
            children.join(" ")
        )
        .unwrap();
    }
    writeln!(out, "  esac").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "complete -F _cutver cutver").unwrap();
    out
}

fn render_zsh(root: &clap::Command) -> String {
    let subs = subcommands_of(root);
    let top: Vec<&str> = subs.iter().map(|(n, _)| n.as_str()).collect();
    let mut out = String::new();
    writeln!(out, "#compdef cutver").unwrap();
    writeln!(out, "_cutver() {{").unwrap();
    writeln!(out, "  local -a commands").unwrap();
    writeln!(out, "  commands=({})", top.join(" ")).unwrap();
    writeln!(out, "  if (( CURRENT == 2 )); then").unwrap();
    writeln!(out, "    _describe 'command' commands").unwrap();
    writeln!(out, "    return").unwrap();
    writeln!(out, "  fi").unwrap();
    writeln!(out, "  case $words[2] in").unwrap();
    for (name, children) in &subs {
        if children.is_empty() {
            continue;
        }
        writeln!(out, "    {name}) compadd -- {} ;;", children.join(" ")).unwrap();
    }
    writeln!(out, "  esac").unwrap();
    writeln!(out, "}}").unwrap();
    writeln!(out, "_cutver \"$@\"").unwrap();
    out
}

fn render_fish(root: &clap::Command) -> String {
    let subs = subcommands_of(root);
    let mut out = String::new();
    for (name, children) in &subs {
        writeln!(out, "complete -c cutver -n '__fish_use_subcommand' -a '{name}'").unwrap();
        for child in children {
            writeln!(
                out,
                "complete -c cutver -n '__fish_seen_subcommand_from {name}' -a '{child}'"
            )
            .unwrap();
        }
    }
    out
}

fn render_powershell(root: &clap::Command) -> String {
    let subs = subcommands_of(root);
    let top: Vec<String> = subs.iter().map(|(n, _)| format!("'{n}'")).collect();
    let mut out = String::new();
    writeln!(
        out,
        "Register-ArgumentCompleter -Native -CommandName cutver -ScriptBlock {{"
    )
    .unwrap();
    writeln!(out, "  param($wordToComplete, $commandAst, $cursorPosition)").unwrap();
    writeln!(
        out,
        "  $tokens = @($commandAst.CommandElements | ForEach-Object {{ $_.ToString() }})"
    )
    .unwrap();
    writeln!(out, "  $choices = switch ($tokens.Count) {{").unwrap();
    writeln!(out, "    1 {{ @({}) }}", top.join(", ")).unwrap();
    writeln!(out, "    default {{").unwrap();
    writeln!(out, "      switch ($tokens[1]) {{").unwrap();
    for (name, children) in &subs {
        if children.is_empty() {
            continue;
        }
        let quoted: Vec<String> = children.iter().map(|c| format!("'{c}'")).collect();
        writeln!(out, "        '{name}' {{ @({}) }}", quoted.join(", ")).unwrap();
    }
    writeln!(out, "        default {{ @() }}").unwrap();
    writeln!(out, "      }}").unwrap();
    writeln!(out, "    }}").unwrap();
    writeln!(out, "  }}").unwrap();
    writeln!(
        out,
        "  $choices | Where-Object {{ $_ -like \"$wordToComplete*\" }} | ForEach-Object {{"
    )
    .unwrap();
    writeln!(
        out,
        "    [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_)"
    )
    .unwrap();
    writeln!(out, "  }}").unwrap();
    writeln!(out, "}}").unwrap();
    out
}

//! Differential equivalence tests between `GitCliAdapter` and `GixReadAdapter` (ADR-0022, #563).

#![cfg(feature = "git-gix")]

use std::fs;
use std::path::Path;
use std::process::Command;

use cutver::git::{GitCliAdapter, GitReader, GitWriter, GixReadAdapter, HybridGitAdapter};

fn run_git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .expect("git must be installed");
    assert!(status.success(), "git {args:?} failed with {status}");
}

fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn setup_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run_git(root, &["init", "-b", "main", "-q"]);
    run_git(root, &["config", "user.name", "Alice"]);
    run_git(root, &["config", "user.email", "alice@example.com"]);
    run_git(root, &["remote", "add", "origin", "git@github.com:cutver/demo.git"]);

    write_file(
        root,
        ".mailmap",
        "Alice Canonical <alice@canonical.dev> <alice@old.dev>\n",
    );
    write_file(
        root,
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/a\", \"crates/a/sub\", \"crates/b\"]\n",
    );
    write_file(
        root,
        "crates/a/Cargo.toml",
        "[package]\nname = \"a\"\nversion = \"1.0.0\"\n",
    );
    write_file(
        root,
        "crates/a/sub/Cargo.toml",
        "[package]\nname = \"sub\"\nversion = \"1.0.0\"\n",
    );
    write_file(
        root,
        "crates/b/Cargo.toml",
        "[package]\nname = \"b\"\nversion = \"1.0.0\"\n",
    );
    run_git(root, &["add", "."]);
    run_git(
        root,
        &[
            "commit",
            "-m",
            "chore: initial workspace",
            "--author=Alice Old <alice@old.dev>",
            "-q",
        ],
    );
    run_git(root, &["tag", "-a", "v1.0.0", "-m", "Release 1.0.0"]);
    run_git(root, &["tag", "-f", "-a", "v1", "-m", "v1"]);

    write_file(root, "crates/a/lib.rs", "pub fn a() {}\n");
    run_git(root, &["add", "crates/a/lib.rs"]);
    run_git(
        root,
        &[
            "commit",
            "-m",
            "feat(a): add helper",
            "--author=Bob <123+bob-handle@users.noreply.github.com>",
            "-q",
        ],
    );

    write_file(root, "crates/a/sub/lib.rs", "pub fn sub() {}\n");
    run_git(root, &["add", "crates/a/sub/lib.rs"]);
    run_git(
        root,
        &[
            "commit",
            "-m",
            "feat(sub): nested change",
            "--author=Carol <carol@example.com>",
            "-q",
        ],
    );

    write_file(root, "crates/a/shared.rs", "pub fn shared_a() {}\n");
    write_file(root, "crates/b/shared.rs", "pub fn shared_b() {}\n");
    run_git(root, &["add", "."]);
    run_git(
        root,
        &[
            "commit",
            "-m",
            "fix: update both a and b",
            "--author=cutver-release[bot] <bot@example.com>",
            "-q",
        ],
    );

    run_git(root, &["commit", "--allow-empty", "-m", "chore: empty trigger", "-q"]);
    run_git(root, &["tag", "-a", "v1.1.0", "-m", "Release 1.1.0"]);
    run_git(root, &["tag", "-f", "-a", "v1", "-m", "v1"]);

    write_file(root, "docs/note.md", "post-release doc\n");
    run_git(root, &["add", "docs/note.md"]);
    run_git(
        root,
        &[
            "commit",
            "-m",
            "docs: add note",
            "--author=Alice Old <alice@old.dev>",
            "-q",
        ],
    );

    dir
}

#[test]
fn gix_adapter_matches_cli_on_refs_tags_and_remotes() {
    let dir = setup_repo();
    let root = dir.path();
    let cli = GitCliAdapter;
    let gix = GixReadAdapter::new();

    assert_eq!(
        gix.rev_parse(root, "HEAD").unwrap(),
        cli.rev_parse(root, "HEAD").unwrap()
    );
    assert_eq!(gix.current_branch(root).unwrap(), cli.current_branch(root).unwrap());
    assert!(gix.require_branch(root, Some("main")).is_ok());
    assert!(gix.require_branch(root, Some("develop")).is_err());
    assert_eq!(gix.remote_url(root), cli.remote_url(root));
    assert_eq!(gix.has_remote(root, "origin"), cli.has_remote(root, "origin"));
    assert_eq!(gix.has_remote(root, "missing"), cli.has_remote(root, "missing"));
    assert_eq!(
        gix.tag_exists(root, "v1.1.0").unwrap(),
        cli.tag_exists(root, "v1.1.0").unwrap()
    );
    assert_eq!(
        gix.tag_exists(root, "v9.9.9").unwrap(),
        cli.tag_exists(root, "v9.9.9").unwrap()
    );

    let mut cli_tags = cli.list_tags(root, Some("v")).unwrap();
    let mut gix_tags = gix.list_tags(root, Some("v")).unwrap();
    cli_tags.sort();
    gix_tags.sort();
    assert_eq!(gix_tags, cli_tags);

    assert_eq!(
        gix.latest_tag(root, Some("v")).unwrap(),
        cli.latest_tag(root, Some("v")).unwrap()
    );
}

#[test]
fn gix_adapter_matches_cli_on_commits_mailmap_authors_and_packages() {
    let dir = setup_repo();
    let root = dir.path();
    let cli = GitCliAdapter;
    let gix = GixReadAdapter::new();

    let cli_commits = cli.raw_commits_between(root, Some("v1.0.0"), "v1.1.0").unwrap();
    let gix_commits = gix.raw_commits_between(root, Some("v1.0.0"), "v1.1.0").unwrap();
    assert_eq!(gix_commits, cli_commits);

    let packages = [
        ("a", Path::new("crates/a/Cargo.toml")),
        ("sub", Path::new("crates/a/sub/Cargo.toml")),
        ("b", Path::new("crates/b/Cargo.toml")),
    ];
    let cli_sel = cli
        .commits_by_package_with_range(root, Some("v1.0.0"), "v1.1.0", &packages, Some(&cli_commits))
        .unwrap();
    let gix_sel = gix
        .commits_by_package_with_range(root, Some("v1.0.0"), "v1.1.0", &packages, Some(&gix_commits))
        .unwrap();
    assert_eq!(gix_sel, cli_sel);

    assert_eq!(
        gix.list_authors_between(root, Some("v1.0.0"), "v1.1.0").unwrap(),
        cli.list_authors_between(root, Some("v1.0.0"), "v1.1.0").unwrap()
    );
    assert_eq!(
        gix.list_authors_before(root, "v1.0.0").unwrap(),
        cli.list_authors_before(root, "v1.0.0").unwrap()
    );

    let candidates = vec![
        "Alice Canonical".to_string(),
        "bob-handle".to_string(),
        "Carol".to_string(),
    ];
    assert_eq!(
        gix.first_time_contributors(root, Some("v1.0.0"), &candidates).unwrap(),
        cli.first_time_contributors(root, Some("v1.0.0"), &candidates).unwrap()
    );
}

#[test]
fn hybrid_adapter_combines_gix_reads_with_cli_writes() {
    let dir = setup_repo();
    let root = dir.path();
    let hybrid: HybridGitAdapter<GixReadAdapter, GitCliAdapter> = GixReadAdapter::hybrid();

    assert_eq!(hybrid.current_branch(root).unwrap(), "main");
    write_file(root, "hybrid.txt", "ok\n");
    assert!(hybrid.stage(root, &["hybrid.txt".to_string()], false).is_ok());
    assert!(hybrid.commit_ext(root, "chore: hybrid write", false, false).is_ok());

    let head = hybrid.rev_parse(root, "HEAD").unwrap();
    let cli_head = GitCliAdapter.rev_parse(root, "HEAD").unwrap();
    assert_eq!(head, cli_head);
}

#[test]
fn gix_adapter_handles_packed_refs_and_unsupported_extensions_fallback() {
    let dir = setup_repo();
    let root = dir.path();
    run_git(root, &["pack-refs", "--all"]);
    let gix = GixReadAdapter::new();
    let cli = GitCliAdapter;
    assert_eq!(gix.tag_exists(root, "v1.1.0").unwrap(), true);
    assert_eq!(
        gix.latest_tag(root, Some("v")).unwrap(),
        cli.latest_tag(root, Some("v")).unwrap()
    );

    // Simulate an unsupported extension (`reftable`): gix falls back transparently to GitCliAdapter.
    run_git(root, &["config", "extensions.refStorage", "reftable"]);
    let gix_err = gix
        .current_branch(root)
        .expect_err("invalid reftable config should fall back to GitCliAdapter and surface git's status error");
    let cli_err = cli.current_branch(root).expect_err("cli git rejects unknown extension");
    assert_eq!(gix_err.to_string(), cli_err.to_string());
}

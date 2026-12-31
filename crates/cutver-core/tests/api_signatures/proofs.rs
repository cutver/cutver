//! The proofs: every red below is a throwaway crate this file mutates on purpose.
//!
//! `odd/tasks/ecosystem-gates.md` S5: "a gate that has never been red is a claim, not a check". The
//! control test at the top keeps them honest — a gate that failed on everything would pass the rest.

use std::path::Path;

use crate::surface::{REFRESH, SNAPSHOT, gate, refresh};

// ---------------------------------------------------------------------------------------------
// The proofs: every red below is a fixture this file mutates on purpose (`ecosystem-gates.md` S5)
// ---------------------------------------------------------------------------------------------

const CONTROL: &str = "pub fn run(request: u8) -> u8 {\n    request\n}\n";

fn fixture(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for (relative, content) in files {
        let path = dir.path().join(relative);
        std::fs::create_dir_all(path.parent().expect("every fixture path has a parent"))
            .expect("create the fixture directories");
        std::fs::write(&path, content).unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
    }
    dir
}

/// A crate with exactly one module and a manifest that declares the version under test.
fn crate_at(version: &str, lib: &str) -> tempfile::TempDir {
    let manifest = format!("[package]\nname = \"engine\"\nversion = \"{version}\"\n");
    fixture(&[("Cargo.toml", &manifest), ("src/lib.rs", lib)])
}

fn pinned(version: &str, lib: &str) -> tempfile::TempDir {
    let dir = crate_at(version, lib);
    refresh(dir.path()).expect("a first snapshot");
    dir
}

fn write_lib(dir: &Path, lib: &str) {
    std::fs::write(dir.join("src/lib.rs"), lib).expect("rewrite the fixture module");
}

fn assert_names(problem: &str, expected: &[&str]) {
    for needle in expected {
        assert!(
            problem.contains(needle),
            "the failure must name `{needle}` so the reader does not diff the artifact by hand; it said:\n{problem}"
        );
    }
}

/// The control that keeps every red below honest: a gate that failed on everything would pass this
/// file without this test.
#[test]
fn an_unchanged_surface_at_an_unchanged_version_passes() {
    let dir = pinned("0.5.0", CONTROL);
    gate(dir.path()).expect("an unchanged surface at an unchanged version must pass");
}

/// S5's central claim: a body is not a contract. If this test went red, every bug fix in a `pub`
/// function would demand a version move and the gate would be switched off within a week.
#[test]
fn a_body_change_does_not_move_the_snapshot() {
    let dir = pinned("0.5.0", CONTROL);
    write_lib(dir.path(), "pub fn run(request: u8) -> u8 {\n    request + 1\n}\n");
    gate(dir.path()).expect("a body change must not move the pinned surface");
}

/// Attributes — doc comments, lints, derives — are stripped for the same reason.
#[test]
fn a_doc_comment_does_not_move_the_snapshot() {
    let dir = pinned("0.5.0", CONTROL);
    write_lib(
        dir.path(),
        "/// Documented after the fact.\n#[must_use]\npub fn run(request: u8) -> u8 {\n    request\n}\n",
    );
    gate(dir.path()).expect("an attribute must not move the pinned surface");
}

/// A const's value is behaviour, like a body: `init::scaffold::templates::STARTER_CHANGELOG` is a
/// `pub const &str` whose whole purpose is to carry text, and a wording fix there must not demand a
/// version move.
#[test]
fn a_const_value_does_not_move_the_snapshot() {
    let dir = pinned("0.5.0", "pub const STARTER: &str = \"one\";\n");
    write_lib(dir.path(), "pub const STARTER: &str = \"two\";\n");
    gate(dir.path()).expect("a const value must not move the pinned surface");
    let written = std::fs::read_to_string(dir.path().join(SNAPSHOT)).expect("the snapshot");
    assert!(
        written.contains("pub const STARTER: &str"),
        "the snapshot must still pin the const's declaration:\n{written}"
    );
}

/// S1's own case, and the incident it was written for: 0.4.0 and 0.5.0 inside one hour.
#[test]
fn a_signature_change_without_a_version_move_goes_red() {
    let dir = pinned("0.5.0", CONTROL);
    write_lib(dir.path(), "pub fn run(request: u16) -> u16 {\n    request\n}\n");
    let problem = gate(dir.path()).expect_err("a changed signature at an unmoved version must fail");
    assert_names(&problem, &["run", "u8", "u16", "0.5.0", REFRESH, "removed:", "added:"]);
}

/// An addition is the other half: the CLI can start depending on something the version never named.
#[test]
fn a_new_public_function_goes_red() {
    let dir = pinned("0.5.0", CONTROL);
    write_lib(dir.path(), &format!("{CONTROL}\npub fn extra() -> u8 {{\n    0\n}}\n"));
    let problem = gate(dir.path()).expect_err("a new public item at an unmoved version must fail");
    assert_names(&problem, &["extra", "added:"]);
}

/// A `pub use` line is the path a consumer imports. Moving it is a breaking change even when the
/// definition never moves, which is why the re-export is pinned as well as the declaration.
#[test]
fn a_removed_re_export_goes_red() {
    let dir = fixture(&[
        ("Cargo.toml", "[package]\nname = \"engine\"\nversion = \"0.5.0\"\n"),
        ("src/lib.rs", "pub mod inner;\n\npub use inner::Thing;\n"),
        ("src/inner.rs", "pub struct Thing {\n    pub field: u8,\n}\n"),
    ]);
    refresh(dir.path()).expect("a first snapshot");
    std::fs::write(dir.path().join("src/lib.rs"), "pub mod inner;\n").expect("drop the re-export");

    let problem = gate(dir.path()).expect_err("a removed re-export must fail the gate");
    assert_names(&problem, &["pub use inner::Thing", "removed:"]);
}

/// S4 from the other side: the refresh is the escape hatch, so it must refuse to be one.
#[test]
fn a_refresh_while_the_version_stands_still_is_refused() {
    let dir = pinned("0.5.0", CONTROL);
    write_lib(dir.path(), "pub fn run(request: u16) -> u16 {\n    request\n}\n");
    let problem = refresh(dir.path()).expect_err("a refresh must be refused while the version stands still");
    assert_names(&problem, &["0.5.0", "version"]);
    gate(dir.path()).expect_err("the refused refresh must not have written the snapshot");
}

/// And once the version moved, the refresh works — otherwise S4 would be a wall, not a rule.
#[test]
fn a_refresh_after_the_version_moved_writes_the_new_surface() {
    let dir = pinned("0.5.0", CONTROL);
    let manifest = "[package]\nname = \"engine\"\nversion = \"0.6.0\"\n";
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("move the version");
    write_lib(dir.path(), "pub fn run(request: u16) -> u16 {\n    request\n}\n");
    refresh(dir.path()).expect("a refresh after the version moved must write");
    gate(dir.path()).expect("the refreshed snapshot must pass");
}

/// A version that moved without a refresh is the same drift seen from the other end, and it is a red
/// because a snapshot that trails the manifest cannot catch the next change.
#[test]
fn a_version_that_moved_without_a_refresh_goes_red() {
    let dir = pinned("0.5.0", CONTROL);
    let manifest = "[package]\nname = \"engine\"\nversion = \"0.6.0\"\n";
    std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("move the version");

    let problem = gate(dir.path()).expect_err("a stale snapshot must fail the gate");
    assert_names(&problem, &["0.5.0", "0.6.0", REFRESH, "stale"]);
}

/// S5's exclusions, proven by mutating exactly what must not be pinned: a red here would mean the
/// gate demands a version move for internal code, which is the noise that gets a gate disabled.
#[test]
fn internal_and_test_only_items_are_not_pinned() {
    let lib = "\
pub fn pinned() {}
pub(crate) fn internal() {}
fn private() {}

#[cfg(test)]
pub fn only_for_tests() {}

#[cfg(test)]
mod tests {
    pub struct Helper;

    pub fn helper() {}
}
";
    let dir = pinned("0.5.0", lib);
    let written = std::fs::read_to_string(dir.path().join(SNAPSHOT)).expect("the snapshot");
    assert!(
        written.contains("pub fn pinned"),
        "the snapshot must pin the public item:\n{written}"
    );
    for absent in ["internal", "private", "only_for_tests", "Helper", "helper"] {
        assert!(
            !written.contains(absent),
            "the snapshot must not pin `{absent}`:\n{written}"
        );
    }

    let mutated = lib
        .replace(
            "pub(crate) fn internal() {}",
            "pub(crate) fn internal() -> u8 {\n    0\n}",
        )
        .replace("fn private() {}", "fn private() -> u8 {\n    0\n}")
        .replace(
            "pub fn only_for_tests() {}",
            "pub fn only_for_tests() -> u8 {\n    0\n}",
        );
    write_lib(dir.path(), &mutated);
    gate(dir.path()).expect("internal and test-only items must not move the pinned surface");
}

/// `pub` inherent methods are surface: `PublishCommand::new` is what a consumer calls.
#[test]
fn a_changed_impl_method_goes_red() {
    let lib = "pub struct Thing;\n\nimpl Thing {\n    pub fn new() -> Thing {\n        Thing\n    }\n}\n";
    let dir = pinned("0.5.0", lib);
    write_lib(
        dir.path(),
        "pub struct Thing;\n\nimpl Thing {\n    pub fn new(extra: u8) -> Thing {\n        let _ = extra;\n        Thing\n    }\n}\n",
    );
    let problem = gate(dir.path()).expect_err("a changed inherent method must fail the gate");
    assert_names(&problem, &["impl Thing", "extra"]);
}

/// #500: deleting a trait implementation is a breaking change for consumers.
#[test]
fn a_removed_trait_impl_goes_red() {
    let lib = "\
pub struct Thing;

impl core::fmt::Display for Thing {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(\"thing\")
    }
}
";
    let dir = pinned("0.5.0", lib);
    write_lib(dir.path(), "pub struct Thing;\n");
    let problem = gate(dir.path()).expect_err("a removed trait impl must fail the gate");
    assert_names(&problem, &["removed:", "Display", "Thing"]);
}

/// #500: adding a trait implementation changes the crate's public surface.
#[test]
fn an_added_trait_impl_goes_red() {
    let dir = pinned("0.5.0", "pub struct Thing;\n");
    write_lib(
        dir.path(),
        "pub struct Thing;\n\nimpl Default for Thing {\n    fn default() -> Self { Self }\n}\n",
    );
    let problem = gate(dir.path()).expect_err("an added trait impl must fail the gate");
    assert_names(&problem, &["added:", "Default", "Thing"]);
}

/// #500: changing only a trait impl body must not demand a version move.
#[test]
fn a_trait_impl_body_change_does_not_move_the_snapshot() {
    let lib = "\
pub struct Thing;

impl core::fmt::Display for Thing {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(\"one\")
    }
}
";
    let dir = pinned("0.5.0", lib);
    write_lib(dir.path(), &lib.replace("\"one\"", "\"two\""));
    gate(dir.path()).expect("a trait impl body change must not move the pinned surface");
}

/// #500: `macro_rules!` and item-position macro invocations fail closed instead of hiding API items.
#[test]
fn a_macro_rules_definition_goes_red() {
    let dir = pinned("0.5.0", CONTROL);
    write_lib(
        dir.path(),
        &format!("{CONTROL}\nmacro_rules! hidden {{ () => {{ pub fn secret() {{}} }}; }}\nhidden!();\n"),
    );
    let problem = gate(dir.path()).expect_err("macro_rules! must fail the gate");
    assert_names(&problem, &["macro_rules!", "#500"]);
}

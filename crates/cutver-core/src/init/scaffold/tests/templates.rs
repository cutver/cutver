//! The template `cutver init` writes, held to the one this repository releases with.
//!
//! A sibling of `crates/cutver-core/src/init/scaffold/tests.rs` rather than a block inside it: that file sits at the
//! repository's line ceiling (`CONTRACT.md:174`), and these two tests are about the template the
//! scaffold writes, not about the flow that writes it.

use super::TestDir;
use super::quiet;
use crate::init::scaffold::run_init;

/// The template `cutver init` writes and the one this repository releases with must stay the same
/// file. They were byte-identical before this test existed, and nothing stopped them from drifting:
/// an improvement to one would silently skip the other.
///
/// The repository's copy is read at run time, not with `include_str!`: it lives outside this crate,
/// so a compile-time embedding would make `cargo package` ship a crate whose own tests cannot build
/// (ADR-0007, Implementation §6). Reading it here keeps the pin without exporting the path.
#[test]
fn shipped_release_template_matches_the_repository_one() {
    let shipped = crate::init::scaffold::DEFAULT_RELEASE_TEMPLATE;
    let in_repo = std::fs::read_to_string(repository_template())
        .expect("this repository's own copy of the release template must be readable");
    // Git checks the template out with CRLF on Windows, while the constant in the source is LF.
    // Line endings are a checkout setting, not content drift, so normalise before comparing.
    let normalise = |text: &str| text.replace("\r\n", "\n").trim().to_string();
    assert_eq!(
        normalise(shipped),
        normalise(&in_repo),
        "DEFAULT_RELEASE_TEMPLATE and .github/templates/cutver/RELEASE.md have drifted apart"
    );
}

/// `.github/templates/cutver/RELEASE.md` relative to this crate, which sits one directory down.
fn repository_template() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/templates/cutver/RELEASE.md")
}

/// A scaffolded project without the template uses the built-in renderer, which omits first-time
/// contributors unless asked. With the template, the option would be inert, so it must not appear.
#[test]
fn new_contributors_is_enabled_only_for_the_builtin_renderer() {
    let with_template = TestDir::new("scaffold-tpl");
    with_template.write("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
    run_init(&quiet(), Some(with_template.path.clone()), false, false, false, false).unwrap();
    assert!(
        !with_template.read("cutver.toml").contains("new_contributors"),
        "the template renders contributors itself, so the key would be inert"
    );

    let without_template = TestDir::new("scaffold-no-tpl");
    without_template.write("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n");
    run_init(&quiet(), Some(without_template.path.clone()), false, false, true, false).unwrap();
    let config = without_template.read("cutver.toml");
    assert!(
        config.contains("new_contributors = true"),
        "the built-in renderer needs the key to surface first-time contributors: {config}"
    );
}

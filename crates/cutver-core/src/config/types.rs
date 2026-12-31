use serde::Deserialize;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use thiserror::Error;

pub use super::path::{ManifestPath, PackageName};
use super::{
    artifact::Artifact, gates::Gates, git::Git, hooks::Hooks, needs::Needs, publish::Publish,
    release_notes::ReleaseNotes,
};

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file: {0}")]
    Read(#[from] io::Error),
    #[error("failed to parse config file: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("failed to parse config document: {0}")]
    DocumentParse(#[from] toml_edit::TomlError),
    #[error("{0}")]
    Workspace(#[from] super::workspace::WorkspaceConfigError),
    #[error(
        "plugin '{plugin}' grants filesystem entry '{grant}', which resolves to '{resolved}' — outside the workspace root '{root}'.\n  A sandboxed plugin may only reach the workspace: declare a path inside it, or drop the grant."
    )]
    GrantOutsideWorkspace {
        plugin: String,
        grant: String,
        resolved: String,
        root: String,
    },
    #[error("manifest path must not be empty")]
    EmptyManifestPath,
    #[error("duplicate manifest path: {0}")]
    DuplicateManifestPath(String),
    #[error("package name must not be empty")]
    EmptyPackageName,
    #[error("invalid package name '{0}': must be a slug without whitespace or path separators")]
    InvalidPackageName(String),
    #[error("duplicate package name '{0}': package names must be unique across manifests")]
    DuplicatePackage(String),
    #[error("current_source '{0}' is not declared as a manifest path")]
    CurrentSourceNotFound(String),
    #[error("preflight step '{0}' must be a string or inline table")]
    PreflightNotString(String),
    #[error("preflight step '{0}' is missing a string 'command' field")]
    PreflightMissingCommand(String),
    #[error("preflight timeout for '{0}' must be a positive integer")]
    PreflightInvalidTimeout(String),
    #[error("hooks timeout for '{0}' must be a positive integer")]
    HooksInvalidTimeout(String),
    #[error(
        "no cutver.toml found in '{0}' or any parent directory.\n  Get started by running:\n    cutver config init"
    )]
    NotFound(String),
    #[error("no manifests declared: at least one [[manifest]] entry is required")]
    NoManifestsDeclared,
    #[error("multiple manifests are marked with primary = true: only one manifest may be primary")]
    MultiplePrimaryManifests,
    #[error("conflicting primary manifest: [version] specifies '{0}' but '{1}' is marked as primary")]
    ConflictingPrimaryManifest(String, String),
    #[error(
        "manifest '{path}' uses kind = \"template\" with template = \"{path}\": a template sink cannot render over itself"
    )]
    TemplateRendersOverItself { path: String },
    #[error(
        "manifest '{path}' uses kind = \"template\" as the version source: a template sink generates from the version, it cannot supply it"
    )]
    TemplateAsCurrentSource { path: String },
    #[error(
        "manifest '{path}' sets template = \"{template}\": a template path must be repository-relative, without a drive, a leading separator or '..'"
    )]
    TemplatePathInvalid { path: String, template: String },
    #[error(
        "the 'template' key only applies to kind = \"template\"; manifest '{path}' declares it on another kind, where it would be ignored"
    )]
    TemplateKeyOnOtherKind { path: String },
    #[error("unknown configuration key '{key}' in [{table}] table in cutver.toml")]
    UnknownKey { table: String, key: String },
    #[error("unknown table [{table}] in cutver.toml")]
    UnknownTable { table: String },
    #[error(
        "unknown phase '{phase}' in the [needs] table in cutver.toml: a phase is one of \"bump\", \"push\" or \"publish\""
    )]
    NeedsUnknownPhase { phase: String },
    #[error("unknown top-level key '{key}' in cutver.toml")]
    UnknownRootKey { key: String },
    #[error(
        "invalid `[gates] dir = \"{dir}\"` in cutver.toml: {reason}\n  Fix: declare a workspace-relative directory that stays inside the workspace, such as the default `.cutver/attestations`. A directory that names the workspace root or walks upwards would exempt the whole tree from the clean-tree guard."
    )]
    GatesDirInvalid { dir: String, reason: String },
    #[error("{0}")]
    ReleaseNotes(#[from] super::release_notes::ReleaseNotesConfigError),
}

impl ConfigError {
    /// Error for a grant outside the workspace root (#268 S3, S4).
    pub(crate) fn grant_outside_workspace(plugin: &str, grant: &str, real: &Path, root: &Path) -> Self {
        Self::GrantOutsideWorkspace {
            plugin: plugin.to_string(),
            grant: grant.to_string(),
            resolved: real.to_string_lossy().replace('\\', "/"),
            root: root.to_string_lossy().replace('\\', "/"),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct Config {
    #[serde(skip)]
    pub root_dir: PathBuf,
    #[serde(default)]
    pub version: VersionSection,
    #[serde(default)]
    pub workspace: super::workspace::Workspace,
    #[serde(default)]
    pub manifest: Vec<Manifest>,
    /// Declared release assets verified by `publish` before its first irreversible step (#326 S1).
    #[serde(default)]
    pub artifact: Vec<Artifact>,
    /// The attestation channel: where gate attestations live and required release gates (#326 S8, S11).
    #[serde(default)]
    pub gates: Gates,
    /// Optional per-phase needs reported by `doctor` and `plan` (#326 gap 8).
    #[serde(default)]
    pub needs: Needs,
    #[serde(skip)]
    pub preflight: PreflightSteps,
    #[serde(skip)]
    pub preflight_default_timeout: Option<u64>,
    /// Deprecated spellings found at load, reported by `doctor --json` (#272).
    #[serde(skip)]
    pub deprecations: Vec<&'static super::deprecations::Deprecation>,
    #[serde(default)]
    pub changelog: Changelog,
    #[serde(default)]
    pub git: Git,
    /// Where the notes for a tag live, and the floor above which the notes gate holds tags (#S4).
    #[serde(default)]
    pub release_notes: ReleaseNotes,
    #[serde(default)]
    pub hooks: Hooks,
    #[serde(default)]
    pub publish: Publish,
    #[serde(default)]
    pub plugins: HashMap<crate::plugin::PluginName, crate::plugin::PluginConfig>,
}

impl Config {
    /// Returns the primary manifest according to `version.current_source`,
    /// falling back to the first configured manifest.
    pub fn primary_manifest(&self) -> Option<&Manifest> {
        self.manifest
            .iter()
            .find(|m| m.path == self.version.current_source)
            .or_else(|| self.manifest.first())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct VersionSection {
    #[serde(default)]
    pub current_source: String,
    #[serde(default = "default_strategy")]
    pub strategy: String,
    #[serde(default)]
    pub plugin: Option<String>,
}

pub(crate) fn default_strategy() -> String {
    "manual".into()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ManifestKind {
    Json {
        field: String,
    },
    CargoPackage,
    GoModule,
    Gradle {
        version_name_field: String,
        version_code_field: String,
    },
    Regex {
        pattern: String,
        replacement: String,
    },
    Pyproject {
        #[serde(default)]
        table: Option<String>,
    },
    Plugin {
        #[serde(default)]
        plugin: Option<String>,
    },
    Template {
        #[serde(default)]
        template: Option<String>,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub path: ManifestPath,
    #[serde(default)]
    pub package: Option<PackageName>,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub versioning: Option<super::workspace::VersioningMode>,
    #[serde(default)]
    pub changelog: Option<String>,
    #[serde(flatten)]
    pub kind: ManifestKind,
}

#[derive(Debug, Clone)]
pub struct PreflightCommand {
    pub command: String,
    pub timeout: Option<u64>,
}

/// Ordered `[preflight]` steps as declared in `cutver.toml`.
pub type PreflightSteps = Vec<(String, PreflightCommand)>;
/// Global `[preflight] default_timeout`.
pub type PreflightDefault = Option<u64>;

/// Alias for `Changelog` configuration section.
pub type ChangelogConfig = Changelog;

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Changelog {
    #[serde(default = "default_changelog_path")]
    pub path: Option<ManifestPath>,
    #[serde(default = "default_changelog_format")]
    pub format: String,
    #[serde(default = "default_changelog_mode")]
    pub mode: String,
    #[serde(default)]
    pub entry_template: String,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub template_file: Option<String>,
    #[serde(default)]
    pub full_template: bool,
    #[serde(default)]
    pub header_template: Option<String>,
    #[serde(default = "default_true")]
    pub include_scopes: bool,
    #[serde(default = "default_fallback_entry")]
    pub fallback_entry: String,
    #[serde(default = "default_true")]
    pub ignore_release_commits: bool,
    #[serde(default)]
    pub ignore_scopes: Vec<String>,
    #[serde(default)]
    pub plugin: Option<String>,
    #[serde(default)]
    pub new_contributors: bool,
}

impl Default for Changelog {
    fn default() -> Self {
        Self {
            path: default_changelog_path(),
            format: default_changelog_format(),
            mode: default_changelog_mode(),
            entry_template: String::new(),
            template: None,
            template_file: None,
            full_template: false,
            header_template: None,
            include_scopes: default_true(),
            fallback_entry: default_fallback_entry(),
            ignore_release_commits: default_true(),
            ignore_scopes: Vec::new(),
            plugin: None,
            new_contributors: false,
        }
    }
}

fn default_changelog_path() -> Option<ManifestPath> {
    None
}

fn default_changelog_format() -> String {
    "keep-a-changelog".into()
}

fn default_changelog_mode() -> String {
    "conventional".into()
}

fn default_true() -> bool {
    true
}

fn default_fallback_entry() -> String {
    "Maintenance and updates.".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(kind: &str, extra: &str) -> String {
        format!("[version]\ncurrent_source = \"a\"\n\n[[manifest]]\npath = \"a\"\nkind = \"{kind}\"\n{extra}")
    }

    fn load_str(s: &str) -> Result<Config, ConfigError> {
        let mut c: Config = toml::from_str(s).map_err(ConfigError::Parse)?;
        super::super::validation::reject_unknown_keys(s)?;
        let (p, d) = super::super::preflight::parse_preflight(s)?;
        c.preflight = p;
        c.preflight_default_timeout = d;
        c.root_dir = std::env::current_dir().unwrap();
        super::super::validation::deduce_current_source(&mut c)?;
        super::super::validation::validate(&c)?;
        Ok(c)
    }

    #[test]
    fn changelog_defaults_and_custom_config() {
        let default_cl = Changelog::default();
        assert_eq!(default_cl.format, "keep-a-changelog");
        assert_eq!(default_cl.entry_template, "");
        assert_eq!(default_cl.mode, "conventional");
        assert!(default_cl.include_scopes);
        assert_eq!(default_cl.fallback_entry, "Maintenance and updates.");
        assert_eq!(default_cl.template, None);
        assert_eq!(default_cl.template_file, None);
        assert!(default_cl.ignore_release_commits);
        assert!(default_cl.ignore_scopes.is_empty());

        let toml = r####"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
path = "CHANGELOG.md"
mode = "template"
template = "### Release {{ version }}"
template_file = "templates/release.j2"
include_scopes = false
fallback_entry = "Custom fallback notes."
ignore_release_commits = false
ignore_scopes = ["internal", "wip"]
"####;
        let c = load_str(toml).unwrap();
        assert_eq!(c.changelog.mode, "template");
        assert_eq!(c.changelog.template.as_deref(), Some("### Release {{ version }}"));
        assert_eq!(c.changelog.template_file.as_deref(), Some("templates/release.j2"));
        assert!(!c.changelog.include_scopes);
        assert_eq!(c.changelog.fallback_entry, "Custom fallback notes.");
        assert!(!c.changelog.ignore_release_commits);
        assert_eq!(c.changelog.ignore_scopes, vec!["internal", "wip"]);
        assert_eq!(c.changelog.plugin, None);
    }

    #[test]
    fn changelog_plugin_format_and_plugin_field() {
        let toml = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
format = "plugin"
plugin = "custom-changelog"
"#;
        let c = load_str(toml).unwrap();
        assert_eq!(c.changelog.format, "plugin");
        assert_eq!(c.changelog.plugin.as_deref(), Some("custom-changelog"));

        let toml_auto = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[changelog]
format = "plugin"
"#;
        let c_auto = load_str(toml_auto).unwrap();
        assert_eq!(c_auto.changelog.format, "plugin");
        assert_eq!(c_auto.changelog.plugin, None);
    }

    #[test]
    fn hooks_and_publish_parsing_and_defaults() {
        let toml = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[hooks]
pre_bump = "echo pre"
post_bump = "cargo check"
default_timeout = 2

[publish]
push = true
commands = ["cargo publish", "gh release create v{version}"]
default_timeout = 60
"#;
        let c = load_str(toml).unwrap();
        fn first(h: &Option<crate::config::HookSpec>) -> Option<&str> {
            h.as_ref().and_then(crate::config::HookSpec::first_command)
        }
        assert_eq!(first(&c.hooks.pre_bump), Some("echo pre"));
        assert_eq!(first(&c.hooks.post_bump), Some("cargo check"));
        // Same unit and opt-in default as `[preflight]` and `[publish]`.
        assert_eq!(c.hooks.default_timeout, Some(2));
        assert!(c.publish.push);
        assert_eq!(
            c.publish.commands,
            vec!["cargo publish", "gh release create v{version}"]
        );
        assert_eq!(c.publish.default_timeout, Some(60));

        let default_cfg = load_str(&manifest("cargo-package", "")).unwrap();
        assert_eq!(default_cfg.hooks.pre_bump, None);
        assert_eq!(default_cfg.hooks.post_bump, None);
        assert_eq!(default_cfg.hooks.default_timeout, None);
        assert!(!default_cfg.publish.push);
        assert!(default_cfg.publish.commands.is_empty());
        assert_eq!(default_cfg.publish.default_timeout, None);
    }

    /// A zero-second bound can never let a hook run, so it is rejected the way a zero `[preflight]`
    /// timeout is, instead of killing every hook the moment it starts.
    #[test]
    fn hooks_default_timeout_must_be_positive() {
        let rejected =
            "[hooks]\ndefault_timeout = 0\n\n[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n";
        match load_str(rejected) {
            Err(ConfigError::HooksInvalidTimeout(key)) => assert_eq!(key, "default_timeout"),
            other => panic!("expected the zero hooks timeout to be rejected, got: {other:?}"),
        }

        let accepted =
            "[hooks]\ndefault_timeout = 1\n\n[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n";
        assert_eq!(load_str(accepted).unwrap().hooks.default_timeout, Some(1));
    }

    #[test]
    fn pyproject_manifest_config_parsing() {
        let cfg = load_str(&manifest("pyproject", "")).unwrap();
        assert_eq!(cfg.manifest[0].kind, ManifestKind::Pyproject { table: None });
    }

    #[test]
    fn pyproject_manifest_with_table() {
        let cfg = load_str(&manifest("pyproject", "table = \"tool.poetry\"\n")).unwrap();
        assert_eq!(
            cfg.manifest[0].kind,
            ManifestKind::Pyproject {
                table: Some("tool.poetry".to_string()),
            }
        );
    }

    /// The two legacy `kind` aliases are gone in 1.0.0: the values are refused by the tag dispatch
    /// instead of being mapped onto `cargo-package` and `pyproject`.
    #[test]
    fn the_removed_manifest_kind_aliases_are_refused() {
        for kind in ["toml", "pyproject-toml"] {
            assert!(
                matches!(load_str(&manifest(kind, "")), Err(ConfigError::Parse(_))),
                "kind = {kind:?} was accepted"
            );
        }
    }

    #[test]
    fn plugin_manifest_config_parsing() {
        let cfg = load_str(&manifest("plugin", "")).unwrap();
        assert_eq!(cfg.manifest[0].kind, ManifestKind::Plugin { plugin: None });

        let cfg_with_plugin = load_str(&manifest("plugin", "plugin = \"custom-adapter\"\n")).unwrap();
        assert_eq!(
            cfg_with_plugin.manifest[0].kind,
            ManifestKind::Plugin {
                plugin: Some("custom-adapter".to_string()),
            }
        );
    }

    #[test]
    fn git_floating_major_tag_parsing() {
        let toml = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[git]
floating_major_tag = true
"#;
        let c = load_str(toml).unwrap();
        assert!(c.git.floating_major_tag);

        let default_cfg = load_str(&manifest("cargo-package", "")).unwrap();
        assert!(!default_cfg.git.floating_major_tag);
    }

    /// 1.0.0 removed `[project]`: its one key was parsed and read by nothing, and the project name
    /// comes from the repository. The table is refused as an unknown key, before anything could warn
    /// about it — the removal the deprecation row announced (`docs/reference/configuration.md`).
    #[test]
    fn the_removed_project_table_is_an_unknown_key() {
        match load_str(
            &manifest("cargo-package", "").replace("[[manifest]]", "[project]\nname = \"x\"\n\n[[manifest]]"),
        ) {
            Err(ConfigError::UnknownKey { table, key }) => {
                assert_eq!((table.as_str(), key.as_str()), ("project", "name"));
            }
            other => panic!("`[project] name` must be an unknown key, got: {other:?}"),
        }
        // With no key inside it, the table itself is what the answer names.
        match load_str("[project]\n\n[[manifest]]\npath = \"a\"\nkind = \"cargo-package\"\n") {
            Err(ConfigError::UnknownRootKey { key }) => assert_eq!(key, "project"),
            other => panic!("an empty `[project]` must be an unknown top-level key, got: {other:?}"),
        }
    }

    #[test]
    fn primary_manifest_resolution() {
        let mut cfg = Config::default();
        assert!(cfg.primary_manifest().is_none());

        cfg.manifest.push(Manifest {
            path: ManifestPath::parse("Cargo.toml").unwrap(),
            package: None,
            primary: false,
            versioning: None,
            changelog: None,
            kind: ManifestKind::CargoPackage,
        });
        cfg.manifest.push(Manifest {
            path: ManifestPath::parse("package.json").unwrap(),
            package: None,
            primary: false,
            versioning: None,
            changelog: None,
            kind: ManifestKind::Json {
                field: "version".into(),
            },
        });

        // When current_source is empty, falls back to first manifest
        assert_eq!(cfg.primary_manifest().map(|m| m.path.as_str()), Some("Cargo.toml"));

        // When current_source matches a manifest, finds that manifest
        cfg.version.current_source = "package.json".into();
        assert_eq!(cfg.primary_manifest().map(|m| m.path.as_str()), Some("package.json"));

        // When current_source does not match any manifest, falls back to first manifest
        cfg.version.current_source = "nonexistent.json".into();
        assert_eq!(cfg.primary_manifest().map(|m| m.path.as_str()), Some("Cargo.toml"));
    }

    #[test]
    fn plugins_table_parsing_and_defaults() {
        let toml = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[plugins.helm-adapter]
runtime = "process"
command = "helm-plugin"
capabilities = ["manifest.v1", "lifecycle.v1"]
timeout_seconds = 15
"#;
        let c = load_str(toml).unwrap();
        assert_eq!(c.plugins.len(), 1);
        let helm_name = crate::plugin::PluginName::new("helm-adapter").unwrap();
        let plugin_cfg = c.plugins.get(&helm_name).expect("plugin found");
        assert_eq!(plugin_cfg.runtime, crate::plugin::RuntimeKind::Process);
        assert_eq!(plugin_cfg.command.as_deref(), Some("helm-plugin"));
        assert_eq!(plugin_cfg.timeout_seconds, Some(15));
        assert_eq!(
            plugin_cfg.capabilities,
            vec![
                crate::plugin::Capability::ManifestV1,
                crate::plugin::Capability::LifecycleV1
            ]
        );

        let default_cfg = load_str(&manifest("cargo-package", "")).unwrap();
        assert!(default_cfg.plugins.is_empty());
    }

    #[test]
    fn version_section_plugin_strategy_parsing() {
        let toml_explicit = r#"
[version]
strategy = "plugin"
plugin = "custom-semver"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
"#;
        let cfg = load_str(toml_explicit).unwrap();
        assert_eq!(cfg.version.strategy, "plugin");
        assert_eq!(cfg.version.plugin.as_deref(), Some("custom-semver"));

        let toml_auto = r#"
[version]
strategy = "plugin"

[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"
"#;
        let cfg_auto = load_str(toml_auto).unwrap();
        assert_eq!(cfg_auto.version.strategy, "plugin");
        assert_eq!(cfg_auto.version.plugin, None);
    }

    /// S1: `[[artifact]]` declares a file set a release must produce. `glob` is required,
    /// `at_least` defaults to `1`, and `description` is optional.
    #[test]
    fn artifact_table_parsing_and_defaults() {
        let toml = r#"
[[manifest]]
path = "Cargo.toml"
kind = "cargo-package"

[[artifact]]
glob = "dist/*.tar.gz"
at_least = 8
description = "lean binaries"

[[artifact]]
glob = "target/*.zip"
"#;
        let c = load_str(toml).unwrap();
        assert_eq!(c.artifact.len(), 2);
        assert_eq!(c.artifact[0].glob, "dist/*.tar.gz");
        assert_eq!(c.artifact[0].at_least, 8);
        assert_eq!(c.artifact[0].description.as_deref(), Some("lean binaries"));
        assert_eq!(c.artifact[1].glob, "target/*.zip");
        assert_eq!(c.artifact[1].at_least, 1, "`at_least` defaults to 1");
        assert_eq!(c.artifact[1].description, None);

        let default_cfg = load_str(&manifest("cargo-package", "")).unwrap();
        assert!(default_cfg.artifact.is_empty());
    }

    #[test]
    fn artifact_table_requires_a_glob() {
        let toml = "[[manifest]]\npath = \"Cargo.toml\"\nkind = \"cargo-package\"\n\n[[artifact]]\nat_least = 2";
        assert!(matches!(load_str(toml), Err(ConfigError::Parse(_))));
    }
}

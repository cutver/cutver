//! Single-source platform operation and error catalogs (ADR-0024).

#![forbid(unsafe_code)]

use serde::Serialize;

use super::FailureCode;

/// Declarative metadata describing one Cutver platform operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct OperationSpec {
    pub id: &'static str,
    pub noun: &'static str,
    pub verb: &'static str,
    pub mutating: bool,
    pub requires_authorization: bool,
    pub feature_gate: Option<&'static str>,
}

impl OperationSpec {
    /// Builds an [`OperationSpec`] from the tuple constant emitted by `#[cutver_op]`.
    pub const fn from_meta(
        meta: (
            &'static str,
            &'static str,
            &'static str,
            bool,
            bool,
            Option<&'static str>,
        ),
    ) -> Self {
        Self {
            id: meta.0,
            noun: meta.1,
            verb: meta.2,
            mutating: meta.3,
            requires_authorization: meta.4,
            feature_gate: meta.5,
        }
    }
}

const fn ro(
    id: &'static str,
    noun: &'static str,
    verb: &'static str,
    feature_gate: Option<&'static str>,
) -> OperationSpec {
    OperationSpec {
        id,
        noun,
        verb,
        mutating: false,
        requires_authorization: false,
        feature_gate,
    }
}

const fn rw(
    id: &'static str,
    noun: &'static str,
    verb: &'static str,
    feature_gate: Option<&'static str>,
) -> OperationSpec {
    OperationSpec {
        id,
        noun,
        verb,
        mutating: true,
        requires_authorization: true,
        feature_gate,
    }
}

/// Declarative metadata describing one canonical [`FailureCode`] entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ErrorSpec {
    pub code: &'static str,
    pub exit_code: u8,
    pub summary: &'static str,
}

const fn err(code: FailureCode, summary: &'static str) -> ErrorSpec {
    ErrorSpec {
        code: code.as_str(),
        exit_code: 1,
        summary,
    }
}

/// Canonical catalog of Cutver platform operations projected into MCP, host, and TypeScript.
pub const OPERATION_CATALOG: &[OperationSpec] = &[
    ro("release.plan", "release", "plan", None),
    rw("release.bump", "release", "bump", None),
    rw("release.apply", "release", "apply", None),
    rw("release.promote", "release", "promote", None),
    rw("release.publish", "release", "publish", None),
    rw("release.notes_sync", "release", "notes-sync", None),
    ro("release.status", "release", "status", None),
    ro("release.commits", "release", "commits", None),
    rw("release.rollback", "release", "rollback", None),
    ro("release.verify", "release", "verify", None),
    ro("doctor.check", "doctor", "check", None),
    rw("doctor.fix", "doctor", "fix", None),
    ro("workspace.list", "workspace", "list", None),
    ro("workspace.graph", "workspace", "graph", None),
    ro("workspace.affected", "workspace", "affected", None),
    ro("manifest.list", "manifest", "list", None),
    ro("manifest.check", "manifest", "check", None),
    rw("manifest.set", "manifest", "set", None),
    ro("manifest.diff", "manifest", "diff", None),
    ro("gate.list", "gate", "list", None),
    rw("gate.add", "gate", "add", None),
    rw("gate.remove", "gate", "remove", None),
    rw("gate.attest", "gate", "attest", None),
    ro("gate.verify", "gate", "verify", Some("attest-verify")),
    ro("gate.inspect", "gate", "inspect", None),
    ro("gate.trust", "gate", "trust", None),
    ro("config.show", "config", "show", None),
    ro("config.validate", "config", "validate", None),
    ro("config.schema", "config", "schema", None),
    ro("config.migrate", "config", "migrate", None),
    ro("config.completions", "config", "completions", None),
    ro("changelog.render", "changelog", "render", None),
    ro("plugin.verify", "plugin", "verify", Some("plugins")),
    ro("plugin.check", "plugin", "check", Some("plugins")),
    ro("repo.info", "repo", "info", None),
];

/// Canonical catalog of every [`FailureCode`] exported to schemas and `@cutver/contract`.
pub const ERROR_CATALOG: &[ErrorSpec] = &[
    err(FailureCode::Attest, "gate attestation signing or verification failed"),
    err(FailureCode::Bump, "release bump, promote, or rollback failed"),
    err(FailureCode::Changelog, "changelog extraction or rendering failed"),
    err(FailureCode::ChangelogCheck, "changelog drift check failed"),
    err(FailureCode::Config, "configuration loading or validation failed"),
    err(FailureCode::Doctor, "workspace doctor execution failed"),
    err(FailureCode::External, "external subcommand execution failed"),
    err(FailureCode::Init, "configuration initialization failed"),
    err(FailureCode::NotesSync, "release notes synchronization failed"),
    err(FailureCode::Open, "repository URL resolution or open failed"),
    err(FailureCode::Plan, "release plan computation failed"),
    err(FailureCode::Plugin, "plugin discovery, grant, or invocation failed"),
    err(FailureCode::Promote, "channel promotion failed"),
    err(FailureCode::Publish, "release publish phase failed"),
    err(FailureCode::Report, "report rendering or file write failed"),
];

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn operation_catalog_has_unique_ids_and_guards_every_mutation() {
        let mut seen = BTreeSet::new();
        for op in OPERATION_CATALOG {
            assert!(seen.insert(op.id), "duplicate operation id: {}", op.id);
            if op.mutating {
                assert!(
                    op.requires_authorization,
                    "mutating op must require authorization: {}",
                    op.id
                );
            }
        }
    }

    #[test]
    fn error_catalog_covers_every_failure_code_once() {
        let codes = [
            FailureCode::Attest,
            FailureCode::Bump,
            FailureCode::Changelog,
            FailureCode::ChangelogCheck,
            FailureCode::Config,
            FailureCode::Doctor,
            FailureCode::External,
            FailureCode::Init,
            FailureCode::NotesSync,
            FailureCode::Open,
            FailureCode::Plan,
            FailureCode::Plugin,
            FailureCode::Promote,
            FailureCode::Publish,
            FailureCode::Report,
        ];
        let catalog_codes: BTreeSet<&str> = ERROR_CATALOG.iter().map(|e| e.code).collect();
        assert_eq!(catalog_codes.len(), ERROR_CATALOG.len());
        assert_eq!(ERROR_CATALOG.len(), codes.len());
        for code in codes {
            assert!(
                catalog_codes.contains(code.as_str()),
                "missing error catalog entry: {}",
                code.as_str()
            );
        }
    }
}

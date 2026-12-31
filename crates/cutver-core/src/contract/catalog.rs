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

/// Declarative metadata describing one canonical [`FailureCode`] entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ErrorSpec {
    pub code: &'static str,
    pub exit_code: u8,
    pub summary: &'static str,
}

/// Canonical catalog of Cutver platform operations projected into MCP, host, and TypeScript.
pub const OPERATION_CATALOG: &[OperationSpec] = &[
    OperationSpec {
        id: "release.plan",
        noun: "release",
        verb: "plan",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.bump",
        noun: "release",
        verb: "bump",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.apply",
        noun: "release",
        verb: "apply",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.promote",
        noun: "release",
        verb: "promote",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.publish",
        noun: "release",
        verb: "publish",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.notes_sync",
        noun: "release",
        verb: "notes-sync",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.status",
        noun: "release",
        verb: "status",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.commits",
        noun: "release",
        verb: "commits",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "release.rollback",
        noun: "release",
        verb: "rollback",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "doctor.check",
        noun: "doctor",
        verb: "check",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "doctor.fix",
        noun: "doctor",
        verb: "fix",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "workspace.list",
        noun: "workspace",
        verb: "list",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "workspace.graph",
        noun: "workspace",
        verb: "graph",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "workspace.affected",
        noun: "workspace",
        verb: "affected",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "manifest.list",
        noun: "manifest",
        verb: "list",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "manifest.check",
        noun: "manifest",
        verb: "check",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "manifest.set",
        noun: "manifest",
        verb: "set",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "manifest.diff",
        noun: "manifest",
        verb: "diff",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "gate.list",
        noun: "gate",
        verb: "list",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "gate.add",
        noun: "gate",
        verb: "add",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "gate.remove",
        noun: "gate",
        verb: "remove",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "gate.attest",
        noun: "gate",
        verb: "attest",
        mutating: true,
        requires_authorization: true,
        feature_gate: None,
    },
    OperationSpec {
        id: "gate.verify",
        noun: "gate",
        verb: "verify",
        mutating: false,
        requires_authorization: false,
        feature_gate: Some("attest-verify"),
    },
    OperationSpec {
        id: "config.show",
        noun: "config",
        verb: "show",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "config.validate",
        noun: "config",
        verb: "validate",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
    OperationSpec {
        id: "repo.info",
        noun: "repo",
        verb: "info",
        mutating: false,
        requires_authorization: false,
        feature_gate: None,
    },
];

/// Canonical catalog of every [`FailureCode`] exported to schemas and `@cutver/contract`.
pub const ERROR_CATALOG: &[ErrorSpec] = &[
    ErrorSpec {
        code: FailureCode::Attest.as_str(),
        exit_code: 1,
        summary: "gate attestation signing or verification failed",
    },
    ErrorSpec {
        code: FailureCode::Bump.as_str(),
        exit_code: 1,
        summary: "release bump, promote, or rollback failed",
    },
    ErrorSpec {
        code: FailureCode::Changelog.as_str(),
        exit_code: 1,
        summary: "changelog extraction or rendering failed",
    },
    ErrorSpec {
        code: FailureCode::ChangelogCheck.as_str(),
        exit_code: 1,
        summary: "changelog drift check failed",
    },
    ErrorSpec {
        code: FailureCode::Config.as_str(),
        exit_code: 1,
        summary: "configuration loading or validation failed",
    },
    ErrorSpec {
        code: FailureCode::Doctor.as_str(),
        exit_code: 1,
        summary: "workspace doctor execution failed",
    },
    ErrorSpec {
        code: FailureCode::External.as_str(),
        exit_code: 1,
        summary: "external subcommand execution failed",
    },
    ErrorSpec {
        code: FailureCode::Init.as_str(),
        exit_code: 1,
        summary: "configuration initialization failed",
    },
    ErrorSpec {
        code: FailureCode::NotesSync.as_str(),
        exit_code: 1,
        summary: "release notes synchronization failed",
    },
    ErrorSpec {
        code: FailureCode::Open.as_str(),
        exit_code: 1,
        summary: "repository URL resolution or open failed",
    },
    ErrorSpec {
        code: FailureCode::Plan.as_str(),
        exit_code: 1,
        summary: "release plan computation failed",
    },
    ErrorSpec {
        code: FailureCode::Plugin.as_str(),
        exit_code: 1,
        summary: "plugin discovery, grant, or invocation failed",
    },
    ErrorSpec {
        code: FailureCode::Promote.as_str(),
        exit_code: 1,
        summary: "channel promotion failed",
    },
    ErrorSpec {
        code: FailureCode::Publish.as_str(),
        exit_code: 1,
        summary: "release publish phase failed",
    },
    ErrorSpec {
        code: FailureCode::Report.as_str(),
        exit_code: 1,
        summary: "report rendering or file write failed",
    },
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
        let codes: Vec<FailureCode> = [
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
        ]
        .into_iter()
        .collect();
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

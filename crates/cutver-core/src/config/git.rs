//! The `[git]` table: tag prefix, release commit message, and the tree/branch preconditions a bump
//! checks before it writes anything.

use crate::git::TagPrefix;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Git {
    #[serde(default = "default_tag_prefix")]
    pub tag_prefix: TagPrefix,
    #[serde(default = "default_commit_message")]
    pub commit_message: String,
    #[serde(default = "default_require_clean_tree")]
    pub require_clean_tree: bool,
    pub require_branch: Option<String>,
    #[serde(default)]
    pub floating_major_tag: bool,
}

impl Default for Git {
    fn default() -> Self {
        Self {
            tag_prefix: default_tag_prefix(),
            commit_message: default_commit_message(),
            require_clean_tree: default_require_clean_tree(),
            require_branch: None,
            floating_major_tag: false,
        }
    }
}

fn default_tag_prefix() -> TagPrefix {
    TagPrefix::new("v")
}

fn default_commit_message() -> String {
    "chore(release): v{version}".into()
}

fn default_require_clean_tree() -> bool {
    true
}

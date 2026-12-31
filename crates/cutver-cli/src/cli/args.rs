mod commands;
mod config;
mod gate;
mod global;
mod normalize;
mod release;
mod repo;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use commands::{BumpLevel, ChangelogCommands, Channel, Cli, Commands};
pub use config::ConfigCommands;
pub use gate::GateCommands;
pub use global::GlobalArgs;
pub use normalize::{MOVED, Moved, normalize_args};
pub use plugin::{
    PluginAddArgs, PluginCommands, PluginInfoArgs, PluginRestoreArgs, PluginSearchArgs, PluginUpdateArgs,
};
pub use release::ReleaseCommands;
pub use repo::RepoCommands;

mod plugin;

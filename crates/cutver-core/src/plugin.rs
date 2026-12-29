pub mod cache;
pub mod diag;
pub mod driver;
pub mod dto;
pub mod error;
#[cfg(feature = "plugins")]
pub mod install;
#[cfg(feature = "plugins")]
pub mod manage;
pub mod manager;
#[cfg(feature = "plugins")]
pub mod registry;
#[cfg(feature = "plugins")]
pub mod schema;
pub mod types;

pub use cache::PluginCacheRoot;
pub use driver::PluginDriver;
pub use error::PluginError;
pub use manager::PluginManager;
pub use types::{Capability, PermissionsConfig, PluginCall, PluginConfig, PluginName, PluginOperation, RuntimeKind};

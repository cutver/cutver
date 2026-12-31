//! Human rendering for the plugin half of `doctor`, over DTOs owned by `cutver-core::contract`.

use std::sync::Arc;

use super::render_grid_row;
use crate::config::Config;
pub use crate::contract::{EnvGrantJson, GrantEffect, GrantJson, PluginJson};
use crate::plugin::driver::DeclaredEnvGrants;
use crate::plugin::{PluginManager, PluginName};

fn effect_note(effect: GrantEffect) -> Option<&'static str> {
    match effect {
        GrantEffect::Applied => None,
        GrantEffect::Ignored => Some("inert: runtime = \"process\" applies only permissions.env"),
    }
}

fn location_note(location: &str) -> &'static str {
    match location {
        "inside" => "inside the workspace",
        "outside" => "OUTSIDE the workspace",
        _ => "unresolved (the directory does not exist yet)",
    }
}

/// The plugin half of the diagnosis as data: what `cutver.toml` declares and, when it could not be
/// built, why (D1).
pub fn plugin_section(config: &Config) -> (Vec<PluginJson>, Option<String>) {
    (plugin_records(config), build_manager(config).err())
}

fn plugin_records(config: &Config) -> Vec<PluginJson> {
    let mut names: Vec<&PluginName> = config.plugins.keys().collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let plugin = &config.plugins[name];
            let env_grants = DeclaredEnvGrants::from_env(plugin.permissions.env.clone());
            PluginJson {
                name: name.to_string(),
                runtime: plugin.runtime,
                capabilities: plugin.capabilities.iter().map(|c| c.as_str().to_string()).collect(),
                grants: plugin
                    .permissions
                    .filesystem_grants
                    .iter()
                    .map(|grant| GrantJson::from_grant(grant, &config.root_dir, plugin.runtime))
                    .collect(),
                env_grants: plugin
                    .permissions
                    .env
                    .iter()
                    .map(|key| EnvGrantJson {
                        key: key.clone(),
                        set: env_grants.is_set(key),
                    })
                    .collect(),
            }
        })
        .collect()
}

pub(super) fn build_manager(config: &Config) -> Result<Arc<PluginManager>, String> {
    PluginManager::from_config(&config.plugins, &config.root_dir)
        .map(Arc::new)
        .map_err(|error| error.to_string())
}

pub(super) fn render_plugin_rows(
    out: &mut String,
    config: &Config,
    load_error: Option<&str>,
    theme: &crate::cli::style::Theme,
) {
    let plugins = plugin_records(config);
    let declared = plugins.len();
    let summary = match load_error {
        Some(error) => format!("{declared} declared, could not load: {error}"),
        None => {
            let sets: Vec<String> = plugins
                .iter()
                .map(|plugin| format!("{}: {}", plugin.name, plugin.capabilities.join(", ")))
                .collect();
            if sets.is_empty() {
                "0 declared".to_string()
            } else {
                format!("{declared} declared ({})", sets.join(", "))
            }
        }
    };
    render_grid_row(out, "Plugins", &summary, theme);
    for plugin in &plugins {
        for grant in &plugin.grants {
            render_grid_row(out, "Grant", &format_grant_row(plugin, grant), theme);
        }
        for grant in &plugin.env_grants {
            render_grid_row(out, "Grant", &format_env_grant_row(plugin, grant), theme);
        }
    }
}

fn format_env_grant_row(plugin: &PluginJson, grant: &EnvGrantJson) -> String {
    let state = match grant.set {
        true => "set (granted at invocation)",
        false => "unset (invoking the plugin will fail)",
    };
    format!(
        "{} [{}]: env \"{}\" -> {state}",
        plugin.name,
        plugin.capabilities.join(", "),
        grant.key
    )
}

fn format_grant_row(plugin: &PluginJson, grant: &GrantJson) -> String {
    let host = match &grant.canonical {
        Some(canonical) => format!("{canonical} ({})", location_note(grant.location)),
        None => location_note(grant.location).to_string(),
    };
    let row = format!(
        "{} [{}]: \"{}\" -> {} -> {host}",
        plugin.name,
        plugin.capabilities.join(", "),
        grant.declared,
        grant.resolved
    );
    match effect_note(grant.effect) {
        Some(note) => format!("{row} -> {note}"),
        None => row,
    }
}

//! The `config` interface (docs/plugins/interfaces/config.md): a plugin
//! loads and saves its own settings in the workspace or on this device
//! without any capability, the service's answers reach it unchanged, and
//! `config-events` tells it when its settings changed from outside.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use crate::support;
use plugin_host::{ConfigError, ConfigScope, PluginConfig, Services};
use support::plugins;

/// Settings in memory, by scope, and the scopes whose next save finds
/// them changed.
#[derive(Default)]
struct Memory {
    saved: Mutex<HashMap<bool, String>>,
    changed: Mutex<Vec<bool>>,
}

fn key(scope: ConfigScope) -> bool {
    matches!(scope, ConfigScope::Workspace)
}

impl PluginConfig for Memory {
    fn load(&self, scope: ConfigScope) -> Result<Option<String>, ConfigError> {
        Ok(self.saved.lock().unwrap().get(&key(scope)).cloned())
    }

    fn save(&self, scope: ConfigScope, json: &str) -> Result<(), ConfigError> {
        let mut changed = self.changed.lock().unwrap();
        if let Some(at) = changed.iter().position(|held| *held == key(scope)) {
            changed.remove(at);
            return Err(ConfigError::SettingsChanged);
        }
        if !json.starts_with('{') {
            return Err(ConfigError::SettingsInvalid("not an object".into()));
        }
        self.saved
            .lock()
            .unwrap()
            .insert(key(scope), json.to_owned());
        Ok(())
    }
}

fn line(plugin: &plugin_host::RunningPlugin, page: &str) -> String {
    plugins::texts(&plugin.render(page).unwrap()).join("\n")
}

#[test]
fn a_plugin_without_capabilities_loads_and_saves_each_scope_apart() {
    let Some(component) = plugins::built("probe_plugin") else {
        return;
    };
    let memory = Arc::new(Memory::default());
    let (plugin, _folders) = plugins::running_as(
        "probe",
        &component,
        &["name = \"views\""],
        Services {
            config: Some(memory.clone()),
            ..Services::default()
        },
    );
    assert_eq!(line(&plugin, "config:workspace:load"), "none");
    assert_eq!(
        line(&plugin, r#"config:workspace:save:{"hidden":["a"]}"#),
        "saved"
    );
    assert_eq!(
        line(&plugin, "config:workspace:load"),
        r#"{"hidden":["a"]}"#
    );
    assert_eq!(line(&plugin, "config:device:load"), "none");
    assert_eq!(
        line(&plugin, r#"config:device:save:{"paste":"typing"}"#),
        "saved"
    );
    assert_eq!(
        line(&plugin, "config:workspace:load"),
        r#"{"hidden":["a"]}"#
    );

    memory.changed.lock().unwrap().push(true);
    assert_eq!(
        line(&plugin, r#"config:workspace:save:{"hidden":[]}"#),
        "ConfigError::SettingsChanged"
    );
    assert_eq!(
        line(&plugin, "config:device:save:[1]"),
        r#"ConfigError::SettingsInvalid("not an object")"#
    );
}

#[test]
fn without_a_service_every_call_fails_and_nothing_traps() {
    let Some(component) = plugins::built("probe_plugin") else {
        return;
    };
    let (plugin, _folders) = plugins::running(&component, &["name = \"views\""], None);
    assert_eq!(
        line(&plugin, "config:workspace:load"),
        r#"ConfigError::Failed("Noura can't keep settings here.")"#
    );
    assert_eq!(plugin.health().recent_failures, 0);
}

#[test]
fn the_plugin_hears_that_its_settings_changed() {
    let Some(component) = plugins::built("probe_plugin") else {
        return;
    };
    let (plugin, _folders) = plugins::running(&component, &["name = \"views\""], None);
    plugin.config_changed(ConfigScope::Workspace).unwrap();
    plugin.config_changed(ConfigScope::Device).unwrap();
    let events = line(&plugin, "events");
    assert!(
        events.contains("config changed Scope::Workspace")
            && events.contains("config changed Scope::Device"),
        "{events}"
    );
}

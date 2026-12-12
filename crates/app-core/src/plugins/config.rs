//! Each plugin's own settings, which it reaches through `config` without
//! naming a path (docs/workspace-format/v1.md, Plugin settings). The
//! workspace's live in `.noura/settings/<plugin-id>.yaml`, which syncs; this
//! device's live in the app data folder, as `plugin-settings/<plugin-id>.yaml`,
//! and stay the same in every workspace. Both hold a YAML mapping that the
//! plugin exchanges as a JSON object.
//!
//! A save checks that the file still holds what the plugin last loaded or
//! saved, so an edit in another app, another device's change through sync
//! or another Noura process is never overwritten: the plugin hears
//! `settings-changed` and loads again. A file Noura can't read stays as it
//! is until the plugin saves over it.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use local_core::{SyncedExpect, write_device_settings};
use plugin_host::{ConfigError, ConfigScope, PluginConfig};
use workspace_format::{
    PLUGIN_SETTINGS_MAX_BYTES, PluginSettingsError, parse_plugin_settings,
    plugin_settings_file_name, plugin_settings_from_json, plugin_settings_to_json,
    serialize_plugin_settings,
};

use crate::Workspace;

/// The folder in the app data that holds this device's plugin settings.
pub(crate) const DEVICE_SETTINGS_FOLDER: &str = "plugin-settings";

/// Device settings writes from this process go one at a time, so a check
/// and the write after it see the same file.
static DEVICE_WRITES: Mutex<()> = Mutex::new(());

/// What the plugin last saw of the settings in one scope.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Seen {
    Absent,
    Revision(String),
}

/// A settings file's bytes and revision.
struct Stored {
    bytes: Vec<u8>,
    revision: String,
}

/// The settings of one running plugin.
pub(crate) struct PluginSettings {
    plugin: String,
    workspace: Arc<Workspace>,
    device_folder: PathBuf,
    seen: Mutex<HashMap<bool, Seen>>,
}

impl PluginSettings {
    pub(crate) fn new(plugin: &str, workspace: Arc<Workspace>, app_data: &Path) -> Self {
        Self {
            plugin: plugin.to_owned(),
            workspace,
            device_folder: app_data.join(DEVICE_SETTINGS_FOLDER),
            seen: Mutex::new(HashMap::new()),
        }
    }

    /// The file that holds the plugin's settings on this device.
    fn device_file(&self) -> Result<PathBuf, ConfigError> {
        let name = plugin_settings_file_name(&self.plugin).map_err(format_error)?;
        Ok(self.device_folder.join(name))
    }

    fn read(&self, scope: ConfigScope) -> Result<Option<Stored>, ConfigError> {
        match scope {
            ConfigScope::Workspace => self
                .workspace
                .engine()
                .read_plugin_settings(&self.plugin)
                .map(|file| {
                    file.map(|file| Stored {
                        bytes: file.bytes,
                        revision: file.revision,
                    })
                })
                .map_err(core_error),
            ConfigScope::Device => read_device(&self.device_file()?),
        }
    }

    fn remember(&self, scope: ConfigScope, seen: Seen) {
        self.seen
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .insert(is_workspace(scope), seen);
    }

    fn last_seen(&self, scope: ConfigScope) -> Option<Seen> {
        self.seen
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .get(&is_workspace(scope))
            .cloned()
    }

    /// Whether the settings in `scope` are still the ones the plugin last
    /// loaded or saved. A plugin that never did hears nothing.
    pub(crate) fn changed_since_seen(&self, scope: ConfigScope) -> bool {
        let Some(seen) = self.last_seen(scope) else {
            return false;
        };
        let now = match self.read(scope) {
            Ok(Some(stored)) => Seen::Revision(stored.revision),
            Ok(None) => Seen::Absent,
            Err(_) => return true,
        };
        now != seen
    }
}

impl PluginConfig for PluginSettings {
    fn load(&self, scope: ConfigScope) -> Result<Option<String>, ConfigError> {
        let stored = self.read(scope)?;
        let Some(stored) = stored else {
            self.remember(scope, Seen::Absent);
            return Ok(None);
        };
        // A file the plugin can't read still counts as seen, so the plugin
        // may save over it once you change a setting.
        self.remember(scope, Seen::Revision(stored.revision));
        let settings = parse_plugin_settings(&stored.bytes).map_err(format_error)?;
        Ok(Some(plugin_settings_to_json(&settings)))
    }

    fn save(&self, scope: ConfigScope, json: &str) -> Result<(), ConfigError> {
        let settings = plugin_settings_from_json(json).map_err(format_error)?;
        let bytes = serialize_plugin_settings(&settings).map_err(format_error)?;
        let expected = match self.last_seen(scope) {
            Some(seen) => seen,
            None => match self.read(scope) {
                Ok(Some(stored)) => Seen::Revision(stored.revision),
                Ok(None) => Seen::Absent,
                Err(error) => return Err(error),
            },
        };
        let revision = match scope {
            ConfigScope::Workspace => {
                let expect = match &expected {
                    Seen::Absent => SyncedExpect::Absent,
                    Seen::Revision(revision) => SyncedExpect::Revision(revision.clone()),
                };
                self.workspace
                    .engine()
                    .write_plugin_settings(&self.plugin, &bytes, &expect)
                    .map_err(core_error)?
            }
            ConfigScope::Device => write_device(&self.device_file()?, &bytes, &expected)?,
        };
        self.remember(scope, Seen::Revision(revision));
        Ok(())
    }
}

fn is_workspace(scope: ConfigScope) -> bool {
    matches!(scope, ConfigScope::Workspace)
}

/// The settings file at `path` on this device, or `None` when there is
/// none.
fn read_device(path: &Path) -> Result<Option<Stored>, ConfigError> {
    match std::fs::metadata(path) {
        Ok(metadata) if metadata.len() > PLUGIN_SETTINGS_MAX_BYTES as u64 => {
            return Err(ConfigError::TooLarge);
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(io_error(&error)),
    }
    match std::fs::read(path) {
        Ok(bytes) => {
            let revision = workspace_format::revision(&bytes);
            Ok(Some(Stored { bytes, revision }))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error(&error)),
    }
}

/// Write `bytes` to `path` on this device when the file still holds
/// `expected`, and return their revision once they are on disk.
fn write_device(path: &Path, bytes: &[u8], expected: &Seen) -> Result<String, ConfigError> {
    let _writing = DEVICE_WRITES
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let now = match read_device(path) {
        Ok(Some(stored)) => Seen::Revision(stored.revision),
        Ok(None) => Seen::Absent,
        Err(ConfigError::TooLarge) => Seen::Revision(String::new()),
        Err(error) => return Err(error),
    };
    if &now != expected {
        return Err(ConfigError::SettingsChanged);
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| io_error(&error))?;
    }
    write_device_settings(path, bytes).map_err(|error| io_error(&error))?;
    Ok(workspace_format::revision(bytes))
}

fn format_error(error: PluginSettingsError) -> ConfigError {
    match error {
        PluginSettingsError::TooLarge => ConfigError::TooLarge,
        PluginSettingsError::Invalid(problem) => ConfigError::SettingsInvalid(problem),
        PluginSettingsError::InvalidPluginId => ConfigError::Failed(error.to_string()),
    }
}

fn core_error(error: local_core::CoreError) -> ConfigError {
    match error.code.as_str() {
        "revision_conflict" => ConfigError::SettingsChanged,
        "plugin_settings_too_large" => ConfigError::TooLarge,
        "file_not_downloaded" => {
            ConfigError::Failed("The settings file hasn't downloaded yet.".to_owned())
        }
        _ => {
            tracing::warn!(code = %error.code, "a plugin's workspace settings failed");
            ConfigError::Failed("Noura couldn't read or write the settings.".to_owned())
        }
    }
}

fn io_error(error: &std::io::Error) -> ConfigError {
    tracing::warn!(%error, "a plugin's device settings failed");
    ConfigError::Failed("Noura couldn't read or write the settings.".to_owned())
}

/// `current` with what `other` adds: each key it lacks, and each list item
/// it lacks in a list both hold. A value `current` holds stays. Also
/// returns the keys where `other` held a value that `current` kept over
/// it, so the caller can say so.
pub(crate) fn merge_settings(
    mut current: serde_json::Map<String, serde_json::Value>,
    other: &serde_json::Map<String, serde_json::Value>,
) -> (serde_json::Map<String, serde_json::Value>, Vec<String>) {
    use serde_json::Value;
    let mut kept = Vec::new();
    for (key, value) in other {
        match (current.get_mut(key), value) {
            (None, value) => {
                current.insert(key.clone(), value.clone());
            }
            (Some(Value::Array(items)), Value::Array(more)) => {
                for item in more {
                    if !items.contains(item) {
                        items.push(item.clone());
                    }
                }
            }
            (Some(held), value) if held != value => kept.push(key.clone()),
            (Some(_), _) => {}
        }
    }
    (current, kept)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use plugin_host::{ConfigError, ConfigScope, PluginConfig};

    use super::PluginSettings;
    use crate::{Workspace, WorkspaceService};

    struct Setup {
        app_data: tempfile::TempDir,
        folder: tempfile::TempDir,
        workspace: Arc<Workspace>,
    }

    fn setup() -> Setup {
        let app_data = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let workspace = Arc::new(
            WorkspaceService::new(app_data.path())
                .create(folder.path())
                .unwrap(),
        );
        Setup {
            app_data,
            folder,
            workspace,
        }
    }

    impl Setup {
        fn settings(&self, plugin: &str) -> PluginSettings {
            PluginSettings::new(plugin, self.workspace.clone(), self.app_data.path())
        }

        fn file(&self, relative: &str) -> Option<String> {
            std::fs::read_to_string(self.folder.path().join(relative)).ok()
        }
    }

    #[test]
    fn workspace_settings_land_in_the_hidden_folder_and_read_back() {
        let setup = setup();
        let calendar = setup.settings("calendar");
        assert_eq!(calendar.load(ConfigScope::Workspace).unwrap(), None);
        calendar
            .save(
                ConfigScope::Workspace,
                r#"{"hidden_types":["task"],"hidden_calendars":[]}"#,
            )
            .unwrap();
        // On disk once the save returns, in the canonical form.
        assert_eq!(
            setup.file(".noura/settings/calendar.yaml").as_deref(),
            Some("hidden_calendars: []\nhidden_types:\n- task\n")
        );
        assert_eq!(
            calendar.load(ConfigScope::Workspace).unwrap().as_deref(),
            Some(r#"{"hidden_calendars":[],"hidden_types":["task"]}"#)
        );
        // Nothing lands among your files or in this device's settings.
        let entries = setup.workspace.engine().list_workspace_entries().unwrap();
        assert!(entries.is_empty(), "{entries:?}");
        assert!(!setup.app_data.path().join("plugin-settings").exists());
        // Another plugin reads its own settings only.
        assert_eq!(
            setup
                .settings("tasks")
                .load(ConfigScope::Workspace)
                .unwrap(),
            None
        );
    }

    #[test]
    fn an_edit_in_another_app_wins_over_a_save_from_an_older_load() {
        let setup = setup();
        let calendar = setup.settings("calendar");
        calendar
            .save(ConfigScope::Workspace, r#"{"hidden_types":[]}"#)
            .unwrap();
        assert!(!calendar.changed_since_seen(ConfigScope::Workspace));
        std::fs::write(
            setup.folder.path().join(".noura/settings/calendar.yaml"),
            "hidden_types: [project] # by hand\n",
        )
        .unwrap();
        assert!(calendar.changed_since_seen(ConfigScope::Workspace));
        assert_eq!(
            calendar.save(ConfigScope::Workspace, r#"{"hidden_types":["task"]}"#),
            Err(ConfigError::SettingsChanged)
        );
        assert_eq!(
            setup.file(".noura/settings/calendar.yaml").as_deref(),
            Some("hidden_types: [project] # by hand\n")
        );
        assert_eq!(
            calendar.load(ConfigScope::Workspace).unwrap().as_deref(),
            Some(r#"{"hidden_types":["project"]}"#)
        );
        assert!(!calendar.changed_since_seen(ConfigScope::Workspace));
        calendar
            .save(ConfigScope::Workspace, r#"{"hidden_types":["task"]}"#)
            .unwrap();

        // A file that appears after the plugin saw none is news too.
        let tasks = setup.settings("tasks");
        assert_eq!(tasks.load(ConfigScope::Workspace).unwrap(), None);
        std::fs::write(
            setup.folder.path().join(".noura/settings/tasks.yaml"),
            "sort: due\n",
        )
        .unwrap();
        assert_eq!(
            tasks.save(ConfigScope::Workspace, "{}"),
            Err(ConfigError::SettingsChanged)
        );
    }

    #[test]
    fn a_file_noura_cant_read_stays_until_the_plugin_saves_over_it() {
        let setup = setup();
        let path = setup.folder.path().join(".noura/settings/calendar.yaml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "hidden_types: [task\n").unwrap();
        let calendar = setup.settings("calendar");
        assert!(matches!(
            calendar.load(ConfigScope::Workspace),
            Err(ConfigError::SettingsInvalid(_))
        ));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "hidden_types: [task\n"
        );
        assert!(matches!(
            calendar.save(ConfigScope::Workspace, "[1]"),
            Err(ConfigError::SettingsInvalid(_))
        ));
        let large = format!(r#"{{"a":"{}"}}"#, "x".repeat(1 << 20));
        assert_eq!(
            calendar.save(ConfigScope::Workspace, &large),
            Err(ConfigError::TooLarge)
        );
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "hidden_types: [task\n"
        );
        calendar
            .save(ConfigScope::Workspace, r#"{"hidden_types":["task"]}"#)
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "hidden_types:\n- task\n"
        );
    }

    #[test]
    fn device_settings_stay_in_the_app_data_and_follow_you_across_workspaces() {
        let setup = setup();
        let dictation = setup.settings("dictation");
        dictation
            .save(ConfigScope::Device, r#"{"words":["Noura"]}"#)
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(setup.app_data.path().join("plugin-settings/dictation.yaml"))
                .unwrap(),
            "words:\n- Noura\n"
        );
        assert!(!setup.folder.path().join(".noura/settings").exists());

        let other_folder = tempfile::tempdir().unwrap();
        let other = Arc::new(
            WorkspaceService::new(setup.app_data.path())
                .create(other_folder.path())
                .unwrap(),
        );
        let elsewhere = PluginSettings::new("dictation", other, setup.app_data.path());
        assert_eq!(
            elsewhere.load(ConfigScope::Device).unwrap().as_deref(),
            Some(r#"{"words":["Noura"]}"#)
        );
        elsewhere
            .save(ConfigScope::Device, r#"{"words":["Noura","Ada"]}"#)
            .unwrap();
        // The first workspace's plugin loaded the older settings.
        assert_eq!(
            dictation.save(ConfigScope::Device, r#"{"words":[]}"#),
            Err(ConfigError::SettingsChanged)
        );
        assert_eq!(
            dictation.load(ConfigScope::Device).unwrap().as_deref(),
            Some(r#"{"words":["Noura","Ada"]}"#)
        );
    }

    #[test]
    fn a_plugin_id_that_isnt_one_reaches_no_file() {
        let setup = setup();
        for id in ["../escape", "Calendar", "a/b", ""] {
            let settings = setup.settings(id);
            assert!(
                matches!(
                    settings.save(ConfigScope::Workspace, "{}"),
                    Err(ConfigError::Failed(_))
                ),
                "{id}"
            );
            assert!(
                matches!(
                    settings.save(ConfigScope::Device, "{}"),
                    Err(ConfigError::Failed(_))
                ),
                "{id}"
            );
        }
        assert!(!setup.folder.path().join(".noura/settings").exists());
        assert!(!setup.app_data.path().join("plugin-settings").exists());
        assert!(
            !setup
                .folder
                .path()
                .parent()
                .unwrap()
                .join("escape.yaml")
                .exists()
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_the_settings_folder_is_refused() {
        let setup = setup();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), setup.folder.path().join(".noura/settings"))
            .unwrap();
        let calendar = setup.settings("calendar");
        assert!(calendar.load(ConfigScope::Workspace).is_err());
        assert!(calendar.save(ConfigScope::Workspace, "{}").is_err());
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn rebuilding_the_index_leaves_the_settings_alone() {
        let setup = setup();
        std::fs::write(setup.folder.path().join("Note.md"), "# Note\n").unwrap();
        let calendar = setup.settings("calendar");
        calendar
            .save(ConfigScope::Workspace, r#"{"hidden_types":["task"]}"#)
            .unwrap();
        let engine = setup.workspace.engine();
        engine.rebuild_index().unwrap();
        let paths: Vec<String> = engine
            .list_workspace_entries()
            .unwrap()
            .into_iter()
            .map(|entry| entry.relative_path)
            .collect();
        assert_eq!(paths, ["Note.md"]);
        assert_eq!(
            calendar.load(ConfigScope::Workspace).unwrap().as_deref(),
            Some(r#"{"hidden_types":["task"]}"#)
        );
    }
}

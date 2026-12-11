//! Moves the settings files that Noura 0.4 wrote among your own files into
//! the places plugins keep settings now (docs/workspace-format/v1.md,
//! Plugin settings). Dictation's become this device's, since Dictation
//! works across the whole computer; Calendar's and Transcription's become
//! the workspace's, in `.noura/settings`.
//!
//! Noura runs this each time it opens a workspace. A file moves only when
//! it is the plugin's settings object, of the plugin's type at the path
//! Noura gave it. The values join what the new place holds without
//! replacing any of them: a key the new place lacks takes the old value,
//! and a list takes the old list's items it lacks, so no custom word is
//! lost. The old file then goes to the trash, if nobody changed it
//! meanwhile, and so does the `Settings` folder Dictation made, once
//! nothing else is in it. Each step checks what it read, so running it
//! again, or on two devices at once, changes nothing more.

use std::{path::Path, sync::Arc};

use local_core::ParsedMarkdown;
use plugin_host::{ConfigError, ConfigScope, PluginConfig};
use serde_json::{Map, Value};

use super::config::PluginSettings;
use crate::Workspace;

/// A settings file Noura 0.4 wrote.
struct Legacy {
    plugin: &'static str,
    path: &'static str,
    object_type: &'static str,
    scope: ConfigScope,
    /// The key that takes the file's body, when the body held a setting.
    body: Option<&'static str>,
}

const LEGACY: [Legacy; 3] = [
    Legacy {
        plugin: "dictation",
        path: "Settings/Dictation.md",
        object_type: "dictation-settings",
        scope: ConfigScope::Device,
        body: None,
    },
    Legacy {
        plugin: "calendar",
        path: "Calendars/Calendar settings.md",
        object_type: "calendar-settings",
        scope: ConfigScope::Workspace,
        body: None,
    },
    Legacy {
        plugin: "transcription",
        path: "Meetings/Transcription settings.md",
        object_type: "transcription-settings",
        scope: ConfigScope::Workspace,
        // The Summary's prompt.
        body: Some("prompt"),
    },
];

/// The folder Dictation made for its settings file.
const SETTINGS_FOLDER: &str = "Settings";

/// The largest legacy settings file Noura reads.
const MAX_LEGACY_BYTES: u64 = 1 << 20;

/// Move every legacy settings file of `workspace`. Returns the plugins
/// whose settings moved.
pub(crate) fn migrate(workspace: &Arc<Workspace>, app_data: &Path) -> Vec<&'static str> {
    let mut moved = Vec::new();
    for legacy in &LEGACY {
        match migrate_one(workspace, app_data, legacy) {
            Ok(true) => moved.push(legacy.plugin),
            Ok(false) => {}
            Err(problem) => {
                tracing::warn!(
                    plugin = legacy.plugin,
                    problem,
                    "old settings stayed where they are"
                );
            }
        }
    }
    let engine = workspace.engine();
    if moved.contains(&"dictation")
        && engine.list_workspace_entries().is_ok_and(|entries| {
            !entries.iter().any(|entry| {
                entry
                    .relative_path
                    .strip_prefix(SETTINGS_FOLDER)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
        })
    {
        // Fails, and keeps the folder, when anything is left in it, a
        // hidden file included.
        let _ = engine.remove_empty_folder(SETTINGS_FOLDER);
    }
    moved
}

/// Move one legacy file. Returns whether it moved; `Ok(false)` when there
/// is nothing to move.
fn migrate_one(
    workspace: &Arc<Workspace>,
    app_data: &Path,
    legacy: &Legacy,
) -> Result<bool, &'static str> {
    let engine = workspace.engine();
    let Ok((bytes, revision)) = engine.read_file(legacy.path, MAX_LEGACY_BYTES) else {
        return Ok(false);
    };
    let ParsedMarkdown::Managed(object) = local_core::parse_markdown(legacy.path, &bytes) else {
        return Ok(false);
    };
    if object.object_type != legacy.object_type {
        return Ok(false);
    }
    let mut old: Map<String, Value> = object.properties.into_iter().collect();
    if let Some(key) = legacy.body {
        let body = object.body.trim();
        if !body.is_empty() {
            old.insert(key.to_owned(), Value::String(body.to_owned()));
        }
    }
    let settings = PluginSettings::new(legacy.plugin, workspace.clone(), app_data);
    let mut attempts = 0;
    loop {
        attempts += 1;
        let current = match settings.load(legacy.scope) {
            Ok(Some(json)) => match serde_json::from_str::<Value>(&json) {
                Ok(Value::Object(current)) => current,
                _ => return Err("the new settings didn't read"),
            },
            Ok(None) => Map::new(),
            // A file you broke by hand stays as you left it.
            Err(_) => return Err("the new settings didn't read"),
        };
        let merged = merge(current.clone(), &old);
        if merged == current {
            break;
        }
        let json = Value::Object(merged).to_string();
        match settings.save(legacy.scope, &json) {
            Ok(()) => break,
            Err(ConfigError::SettingsChanged) if attempts < 3 => continue,
            Err(_) => return Err("the new settings didn't save"),
        }
    }
    engine
        .trash_file_if_unchanged(legacy.path, &revision)
        .map_err(|_| "the old file changed or couldn't go to the trash")?;
    Ok(true)
}

/// `current` with what `old` adds: each key it lacks, and each list item
/// it lacks in a list both hold. A value `current` holds stays.
fn merge(mut current: Map<String, Value>, old: &Map<String, Value>) -> Map<String, Value> {
    for (key, value) in old {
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
            (Some(_), _) => {}
        }
    }
    current
}

#[cfg(test)]
mod tests {
    use std::{path::Path, sync::Arc};

    use serde_json::json;

    use super::{merge, migrate};
    use crate::{Workspace, WorkspaceService};

    const DICTATION: &str = "---\nid: dictation-settings_01jbcdefghjkmnpqrstvwxyz0a\n\
        type: dictation-settings\nwords:\n- Noura\n- Ada\nactivation: toggle\npaste: typing\n\
        created: 2026-11-16T10:00:00Z\nupdated: 2026-11-16T10:00:00Z\n---\n";
    const CALENDAR: &str = "---\nid: calendar-settings_01jbcdefghjkmnpqrstvwxyz0a\n\
        type: calendar-settings\nhidden_calendars:\n- calendar_01jbcdefghjkmnpqrstvwxyz0b\n\
        hidden_types:\n- task\nfuture: kept\n---\n";
    const TRANSCRIPTION: &str = "---\nid: transcription-settings_01jbcdefghjkmnpqrstvwxyz0a\n\
        type: transcription-settings\nfolder: meetings\naudio: device\naudio_days: 7\n\
        provider: null\n---\nWrite a short narrative.\n";

    struct Setup {
        app_data: tempfile::TempDir,
        folder: tempfile::TempDir,
        workspace: Arc<Workspace>,
    }

    fn setup(files: &[(&str, &str)]) -> Setup {
        let app_data = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = folder.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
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
        fn migrate(&self) -> Vec<&'static str> {
            migrate(&self.workspace, self.app_data.path())
        }

        fn read(&self, relative: &str) -> Option<String> {
            std::fs::read_to_string(self.folder.path().join(relative)).ok()
        }

        fn device(&self, plugin: &str) -> Option<String> {
            std::fs::read_to_string(
                self.app_data
                    .path()
                    .join(format!("plugin-settings/{plugin}.yaml")),
            )
            .ok()
        }

        fn exists(&self, relative: &str) -> bool {
            self.folder.path().join(relative).exists()
        }
    }

    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn the_three_settings_files_move_and_the_settings_folder_goes() {
        let setup = setup(&[
            ("Settings/Dictation.md", DICTATION),
            ("Calendars/Calendar settings.md", CALENDAR),
            (
                "Calendars/Home.md",
                "---\nid: calendar_01jbcdefghjkmnpqrstvwxyz0b\ntype: calendar\n---\n",
            ),
            ("Meetings/Transcription settings.md", TRANSCRIPTION),
        ]);
        assert_eq!(setup.migrate(), ["dictation", "calendar", "transcription"]);
        assert_eq!(
            setup.device("dictation").as_deref(),
            Some("activation: toggle\npaste: typing\nwords:\n- Noura\n- Ada\n")
        );
        assert_eq!(
            setup.read(".noura/settings/calendar.yaml").as_deref(),
            Some(
                "future: kept\nhidden_calendars:\n- calendar_01jbcdefghjkmnpqrstvwxyz0b\n\
                 hidden_types:\n- task\n"
            )
        );
        assert_eq!(
            setup.read(".noura/settings/transcription.yaml").as_deref(),
            Some(
                "audio: device\naudio_days: 7\nfolder: meetings\nprompt: Write a short narrative.\n\
                 provider: null\n"
            )
        );
        for gone in [
            "Settings/Dictation.md",
            "Settings",
            "Calendars/Calendar settings.md",
            "Meetings/Transcription settings.md",
        ] {
            assert!(!setup.exists(gone), "{gone}");
        }
        // A folder that held more than the settings file stays.
        assert!(setup.exists("Calendars/Home.md"));
        // Dictation's settings belong to the device, not the workspace.
        assert!(!setup.exists(".noura/settings/dictation.yaml"));

        // Once moved, nothing moves again.
        assert!(setup.migrate().is_empty());
    }

    #[test]
    fn files_that_arent_the_plugins_settings_stay() {
        let setup = setup(&[
            (
                "Settings/Dictation.md",
                "# Dictation\n\nMy notes about dictation.\n",
            ),
            ("Settings/Other.md", "notes\n"),
            (
                "Calendars/Calendar settings.md",
                "---\nid: task_01jbcdefghjkmnpqrstvwxyz0a\ntype: task\n---\n",
            ),
            (
                "Meetings/Transcription settings.md",
                "---\nid: [broken\n---\n",
            ),
        ]);
        assert!(setup.migrate().is_empty());
        for kept in [
            "Settings/Dictation.md",
            "Settings/Other.md",
            "Calendars/Calendar settings.md",
            "Meetings/Transcription settings.md",
        ] {
            assert!(setup.exists(kept), "{kept}");
        }
        assert!(!setup.exists(".noura/settings"));
        assert_eq!(setup.device("dictation"), None);
    }

    #[test]
    fn the_settings_folder_stays_while_something_else_is_in_it() {
        let setup = setup(&[
            ("Settings/Dictation.md", DICTATION),
            ("Settings/Keyboard.md", "my shortcuts\n"),
        ]);
        assert_eq!(setup.migrate(), ["dictation"]);
        assert!(!setup.exists("Settings/Dictation.md"));
        assert_eq!(
            setup.read("Settings/Keyboard.md").as_deref(),
            Some("my shortcuts\n")
        );
    }

    #[test]
    fn values_already_in_the_new_place_stay_and_the_old_file_adds_what_they_lack() {
        let setup = setup(&[("Calendars/Calendar settings.md", CALENDAR)]);
        write(
            setup.folder.path(),
            ".noura/settings/calendar.yaml",
            "hidden_types: [project]\n",
        );
        // Dictation's custom words from another workspace stay, and this
        // workspace's join them.
        write(
            setup.app_data.path(),
            "plugin-settings/dictation.yaml",
            "words: [Grace, Noura]\npaste: clipboard\n",
        );
        write(setup.folder.path(), "Settings/Dictation.md", DICTATION);
        assert_eq!(setup.migrate(), ["dictation", "calendar"]);
        assert_eq!(
            setup.read(".noura/settings/calendar.yaml").as_deref(),
            Some(
                "future: kept\nhidden_calendars:\n- calendar_01jbcdefghjkmnpqrstvwxyz0b\n\
                 hidden_types:\n- project\n- task\n"
            )
        );
        assert_eq!(
            setup.device("dictation").as_deref(),
            Some("activation: toggle\npaste: clipboard\nwords:\n- Grace\n- Noura\n- Ada\n")
        );
    }

    #[test]
    fn new_settings_noura_cant_read_keep_the_old_file() {
        let setup = setup(&[("Calendars/Calendar settings.md", CALENDAR)]);
        write(
            setup.folder.path(),
            ".noura/settings/calendar.yaml",
            "hidden_types: [\n",
        );
        assert!(setup.migrate().is_empty());
        assert_eq!(
            setup.read("Calendars/Calendar settings.md").as_deref(),
            Some(CALENDAR)
        );
        assert_eq!(
            setup.read(".noura/settings/calendar.yaml").as_deref(),
            Some("hidden_types: [\n")
        );
    }

    #[test]
    fn merging_keeps_every_value_and_adds_what_is_missing() {
        let current = json!({"words": ["Noura", "Ada"], "paste": "typing"});
        let old = json!({"words": ["Ada", "Grace"], "paste": "clipboard", "activation": "toggle"});
        let merged = merge(
            current.as_object().unwrap().clone(),
            old.as_object().unwrap(),
        );
        assert_eq!(
            serde_json::Value::Object(merged),
            json!({"words": ["Noura", "Ada", "Grace"], "paste": "typing", "activation": "toggle"})
        );
    }
}

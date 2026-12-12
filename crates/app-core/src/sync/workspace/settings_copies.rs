//! The copies of a plugin's workspace settings that sync leaves when two
//! devices each create `.noura/settings/<plugin-id>.yaml` before either
//! syncs (docs/workspace-format/sync-v2.md §16; v1.md, Plugin settings).
//! The plugin reads only its own file, so the device merges each copy into
//! it, by the rules that moving the settings of Noura 0.4 follows: a key
//! the file lacks takes the copy's value, a list gains the copy's items it
//! lacks, and a value the file holds stays. The copy then goes to the
//! trash, which keeps any value the file held over it, and the next
//! capture signs both changes.
//!
//! A device merges a copy only once the copy's move is signed or received,
//! so its synced path names the copy: a delete signed before that would
//! race the move that its author signs. Each device that holds the same
//! two files writes the same bytes, which sync takes as one state.

use local_core::SyncedExpect;
use workspace_format::{
    PLUGIN_SETTINGS_EXTENSION, PLUGIN_SETTINGS_FOLDER, parse_plugin_settings, plugin_settings_path,
    serialize_plugin_settings,
};

use super::WorkspaceSync;

/// The plugin and the number of the copy at `path`, a name such as
/// `.noura/settings/calendar (2).yaml` that sync gives a yielding file.
pub(super) fn settings_copy(path: &str) -> Option<(&str, u64)> {
    let name = path
        .strip_prefix(PLUGIN_SETTINGS_FOLDER)?
        .strip_prefix('/')?
        .strip_suffix(PLUGIN_SETTINGS_EXTENSION)?
        .strip_suffix(").")?;
    let (plugin, number) = name.rsplit_once(" (")?;
    let number: u64 = number.parse().ok()?;
    let canonical = number >= 2 && name.ends_with(&format!(" ({number}"));
    (canonical && plugin_settings_path(plugin).is_ok()).then_some((plugin, number))
}

impl WorkspaceSync {
    /// Merges each settled copy of a plugin's settings into the plugin's
    /// file and moves the copy to the trash. A copy that doesn't read as
    /// settings, or whose plugin's file doesn't, stays as it is.
    pub(super) fn merge_settings_copies(&mut self) {
        let mut copies: Vec<(String, u64, String)> = self
            .state
            .objects
            .iter()
            .filter_map(|(rid, object)| {
                let local = object.local.as_ref()?;
                let (plugin, number) = settings_copy(&local.path)?;
                let settled = self.synced_path_of(rid).as_deref() == Some(local.path.as_str())
                    && self.live_states(rid).len() == 1;
                settled.then(|| (plugin.to_owned(), number, local.path.clone()))
            })
            .collect();
        copies.sort();
        for (plugin, _, path) in copies {
            if let Err(problem) = self.merge_settings_copy(&plugin, &path) {
                tracing::warn!(plugin, problem, "a copy of plugin settings stayed");
            }
        }
    }

    fn merge_settings_copy(&self, plugin: &str, copy: &str) -> Result<(), &'static str> {
        let target = plugin_settings_path(plugin).map_err(|_| "the plugin ID isn't valid")?;
        // The plugin's own file waits for its conflict to settle first.
        let unsettled = self.state.objects.iter().any(|(rid, object)| {
            object
                .local
                .as_ref()
                .is_some_and(|local| local.path == target)
                && self.live_states(rid).len() > 1
        });
        if unsettled {
            return Err("the plugin's settings are in conflict");
        }
        let file = self
            .engine
            .read_settings_folder_file(copy)
            .map_err(|_| "the copy didn't read")?;
        let theirs =
            parse_plugin_settings(&file.bytes).map_err(|_| "the copy isn't valid settings")?;
        let (expected, ours) = match self
            .engine
            .read_plugin_settings(plugin)
            .map_err(|_| "the plugin's settings didn't read")?
        {
            Some(file) => (
                SyncedExpect::Revision(file.revision),
                parse_plugin_settings(&file.bytes)
                    .map_err(|_| "the plugin's settings aren't valid")?,
            ),
            None => (SyncedExpect::Absent, serde_json::Map::new()),
        };
        let (merged, kept) = crate::plugins::config::merge_settings(ours.clone(), &theirs);
        if !kept.is_empty() {
            tracing::warn!(
                plugin,
                ?kept,
                "the plugin's settings kept their own values over a copy's; the trash keeps the copy"
            );
        }
        if merged != ours {
            let bytes =
                serialize_plugin_settings(&merged).map_err(|_| "the merged settings didn't fit")?;
            self.engine
                .write_plugin_settings(plugin, &bytes, &expected)
                .map_err(|_| "the plugin's settings changed meanwhile")?;
        }
        self.engine
            .trash_settings_folder_file(copy, &file.revision)
            .map_err(|_| "the copy changed or couldn't go to the trash")
    }
}

#[cfg(test)]
mod tests {
    use super::settings_copy;

    #[test]
    fn a_copy_names_its_plugin_and_number() {
        assert_eq!(
            settings_copy(".noura/settings/calendar (2).yaml"),
            Some(("calendar", 2))
        );
        assert_eq!(
            settings_copy(".noura/settings/my-plugin (12).yaml"),
            Some(("my-plugin", 12))
        );
        for other in [
            ".noura/settings/calendar.yaml",
            ".noura/settings/calendar (1).yaml",
            ".noura/settings/calendar (02).yaml",
            ".noura/settings/calendar (x).yaml",
            ".noura/settings/Calendar (2).yaml",
            ".noura/settings/calendar (2).yml",
            ".noura/calendar (2).yaml",
            "Notes/calendar (2).yaml",
        ] {
            assert_eq!(settings_copy(other), None, "{other}");
        }
    }
}

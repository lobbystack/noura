//! Each plugin's workspace settings file, `.noura/settings/<plugin-id>.yaml`
//! (docs/workspace-format/v1.md, Plugin settings). The plugin host reads
//! and writes it for the plugin, which never names a path. A write checks
//! that the file still holds the bytes the caller last saw, so an edit in
//! another app or from sync is never overwritten, and it is durable before
//! it returns. Sync carries the folder like any workspace file.

use super::*;
use workspace_format::{PLUGIN_SETTINGS_MAX_BYTES, plugin_settings_path};

/// The operation name the reads and writes report.
const OPERATION: &str = "plugin_settings";

/// A plugin's settings file as it is on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginSettingsFile {
    pub bytes: Vec<u8>,
    /// The BLAKE3 revision of the bytes.
    pub revision: String,
}

impl WorkspaceEngine {
    /// The workspace settings file of the plugin `plugin_id`, or `None` when
    /// there is none. A file above 1 MiB fails with
    /// `plugin_settings_too_large`, and one that lives only in the cloud
    /// with `file_not_downloaded`.
    pub fn read_plugin_settings(&self, plugin_id: &str) -> Result<Option<PluginSettingsFile>> {
        let relative = settings_path(plugin_id)?;
        let path = resolve_for_write(&self.root, &relative, OPERATION)?;
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                if metadata.len() > PLUGIN_SETTINGS_MAX_BYTES as u64 {
                    return Err(too_large());
                }
                let bytes = read_downloaded(&path, &relative, OPERATION)?;
                if bytes.len() > PLUGIN_SETTINGS_MAX_BYTES {
                    return Err(too_large());
                }
                let revision = markdown::revision(&bytes);
                Ok(Some(PluginSettingsFile { bytes, revision }))
            }
            Ok(_) => Err(CoreError::validation(
                "plugin_settings_not_a_file",
                "The plugin's settings path holds something other than a file",
                OPERATION,
            )),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                ensure_downloaded(&path, &relative, OPERATION)?;
                Ok(None)
            }
            Err(error) => Err(CoreError::io(error, OPERATION, Some(&relative))),
        }
    }

    /// Writes `bytes` as the plugin `plugin_id`'s workspace settings when
    /// the file still holds `expected`: the revision the caller last read,
    /// or nothing. Otherwise it fails with `revision_conflict` and leaves
    /// the file alone. Returns the new revision once the bytes and the
    /// folders they land in are on disk.
    pub fn write_plugin_settings(
        &self,
        plugin_id: &str,
        bytes: &[u8],
        expected: &SyncedExpect,
    ) -> Result<String> {
        if bytes.len() > PLUGIN_SETTINGS_MAX_BYTES {
            return Err(too_large());
        }
        let relative = settings_path(plugin_id)?;
        let path = resolve_for_write(&self.root, &relative, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        let revision = markdown::revision(bytes);
        self.expect_own_write(&relative, Some(&revision));
        let written = match expected {
            SyncedExpect::Revision(expected) => atomic_write_checked(
                &self.root,
                Path::new(&relative),
                bytes,
                Some(expected),
                OPERATION,
            ),
            SyncedExpect::Absent => synced::write_new(&path, &relative, bytes),
        };
        if let Err(error) = written {
            self.forget_own_write(&relative);
            return Err(error);
        }
        drop(guard);
        self.emit(
            "file:changed",
            EventSource::Application,
            serde_json::json!({ "paths": [relative] }),
        );
        Ok(revision)
    }
}

fn settings_path(plugin_id: &str) -> Result<String> {
    plugin_settings_path(plugin_id)
        .map_err(|error| CoreError::validation("invalid_plugin_id", &error.to_string(), OPERATION))
}

fn too_large() -> CoreError {
    CoreError::validation(
        "plugin_settings_too_large",
        "Plugin settings are limited to 1 MiB",
        OPERATION,
    )
}

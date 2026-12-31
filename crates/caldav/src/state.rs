//! Device-local CalDAV sync state stored atomically at `<app_data>/caldav/state.json`.
//!
//! Passwords are never stored here; they live exclusively in the OS credential
//! store under `ServiceKind::CalDav`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::CalDavError;

const VERSION: u32 = 1;

/// Mapping for one synced calendar event (`uid` is the map key).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedEventState {
    pub object_id: String,
    pub href: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
    pub last_synced_hash: String,
    /// Remote ETag for which a `(server copy)` conflict file has already been
    /// saved, preventing duplicate copies on subsequent syncs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflict_etag: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Sync metadata for one remote calendar or task list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncedCalendarState {
    pub href: String,
    pub display_name: String,
    pub color: String,
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub supports_events: bool,
    #[serde(default)]
    pub supports_tasks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_calendar_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ctag: Option<String>,
    #[serde(default)]
    pub events: BTreeMap<String, SyncedEventState>,
    #[serde(default)]
    pub tasks: BTreeMap<String, SyncedEventState>,
}

/// A connected CalDAV account (no password is ever persisted here).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalDavAccount {
    pub id: String,
    pub server_url: String,
    pub username: String,
    pub credential_ref: String,
    pub workspace_id: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_synced: Option<String>,
    #[serde(default)]
    pub calendars: Vec<SyncedCalendarState>,
}

/// Contents of `<app_data>/caldav/state.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalDavState {
    pub version: u32,
    pub accounts: Vec<CalDavAccount>,
}

impl Default for CalDavState {
    fn default() -> Self {
        Self {
            version: VERSION,
            accounts: Vec::new(),
        }
    }
}

/// Atomic reader/writer for `<app_data>/caldav/state.json`.
pub struct StateFile {
    path: PathBuf,
}

impl StateFile {
    pub fn new(caldav_dir: &Path) -> Self {
        Self {
            path: caldav_dir.join("state.json"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read state from disk. An unreadable file moves aside to `.json.unreadable`
    /// and a newer schema version is left untouched in read-only mode.
    pub fn read(&self) -> (CalDavState, bool) {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(_) => return (CalDavState::default(), true),
        };
        match serde_json::from_slice::<CalDavState>(&bytes) {
            Ok(state) if state.version == VERSION => (state, true),
            Ok(state) if state.version > VERSION => {
                tracing::warn!(version = state.version, "caldav state from a newer Noura");
                (CalDavState::default(), false)
            }
            _ => {
                let aside = self.path.with_extension("json.unreadable");
                if let Err(error) = std::fs::rename(&self.path, &aside) {
                    tracing::warn!(%error, "unreadable caldav state could not move aside");
                }
                (CalDavState::default(), true)
            }
        }
    }

    /// Atomically persist `state` to disk with `fsync`.
    pub fn write(&self, state: &CalDavState) -> Result<(), CalDavError> {
        let dir = self.path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir).map_err(|_| CalDavError::StateIo)?;
        let bytes = serde_json::to_vec_pretty(state).map_err(|_| CalDavError::StateIo)?;
        write_atomic(&self.path, &bytes)
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CalDavError> {
    let mut file =
        atomic_write_file::AtomicWriteFile::open(path).map_err(|_| CalDavError::StateIo)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| CalDavError::StateIo)?;
    file.commit().map_err(|_| CalDavError::StateIo)
}

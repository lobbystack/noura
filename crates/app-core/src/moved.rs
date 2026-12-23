//! Following the app's own folder when the system moves it.
//!
//! iOS gives an app's container a new path when the app updates or a backup
//! is restored, and its files move along. The recent list and the synced
//! folder registry store whole paths, so both need the new one before the
//! app launches. Otherwise the last workspace looks missing and its sync
//! looks disconnected.

use std::path::Path;

use crate::{recents::RecentStore, sync::registry::Registry};

/// Point the saved folder paths in `app_data` at their new places. `moved`
/// answers a saved path with its new one, or `None` when it still holds.
/// No workspace folder is read or changed.
pub fn relocate_folders(app_data: &Path, moved: &dyn Fn(&str) -> Option<String>) {
    if let Err(error) = RecentStore::new(app_data).relocate(moved) {
        tracing::warn!(%error, "the recent workspaces kept their old paths");
    }
    match Registry::open(app_data).and_then(|mut registry| registry.relocate(moved)) {
        Ok(()) => {}
        Err(error) => tracing::warn!(%error, "the synced folders kept their old paths"),
    }
}

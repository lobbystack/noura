//! Following the app's own folder when the system moves it.
//!
//! iOS gives an app's container a new path when the app updates or a backup
//! is restored, and its files move along. The recent list and the synced
//! folder registry store whole paths, so both need the new one before the
//! app launches. Otherwise the last workspace looks missing and its sync
//! looks disconnected.

use std::path::Path;

use crate::{recents::RecentStore, sync::registry::Registry};

/// The person chose `folder` for a workspace this device already knows at a
/// path that no longer holds it. Its saved paths follow, so its sync goes on.
pub fn relocate_to(app_data: &Path, folder: &Path) {
    let manifest = |folder: &Path| {
        let bytes = std::fs::read(folder.join(local_core::WORKSPACE_MANIFEST_PATH)).ok()?;
        workspace_format::parse_workspace_manifest(&bytes).ok()
    };
    let (Some(chosen), Some(to)) = (manifest(folder), folder.to_str()) else {
        return;
    };
    let left: Vec<String> = RecentStore::new(app_data)
        .load()
        .into_iter()
        .filter(|recent| recent.workspace_id == chosen.id)
        .filter(|recent| manifest(Path::new(&recent.path)).is_none())
        .map(|recent| recent.path)
        .collect();
    if !left.is_empty() {
        relocate_folders(app_data, &|saved| {
            left.iter().any(|path| path == saved).then(|| to.to_owned())
        });
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use sync_protocol::types::Id;

    #[test]
    fn a_folder_chosen_again_keeps_its_sync() {
        let (parent, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (old, new) = (parent.path().join("Garden"), parent.path().join("Yard"));
        std::fs::create_dir(&old).unwrap();
        let service = crate::WorkspaceService::new(data.path());
        let old = std::path::PathBuf::from(service.create(&old).unwrap().root());
        let mut registry = Registry::open(data.path()).unwrap();
        let workspace = Id([2; 16]);
        registry
            .connect("https://sync.example", Id([1; 16]), workspace, &old)
            .unwrap();

        // A copy isn't the workspace that moved.
        let copy = parent.path().join("Copy");
        std::fs::create_dir_all(copy.join(".noura")).unwrap();
        let manifest = local_core::WORKSPACE_MANIFEST_PATH;
        std::fs::copy(old.join(manifest), copy.join(manifest)).unwrap();
        relocate_to(data.path(), &copy);
        assert!(
            Registry::open(data.path())
                .unwrap()
                .of_folder(&old)
                .is_some()
        );

        std::fs::rename(&old, &new).unwrap();
        relocate_to(data.path(), &new);
        let entry = Registry::open(data.path())
            .unwrap()
            .of_folder(&new)
            .cloned();
        assert_eq!(entry.unwrap().workspace, workspace);
        assert_eq!(
            Path::new(&RecentStore::new(data.path()).load()[0].path),
            new
        );
    }
}

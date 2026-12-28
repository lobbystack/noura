//! The registry of synced folders (docs/workspace-format/sync-v2.md §15):
//! in the app's application data, outside every workspace, it maps each
//! account and remote workspace to one folder and a random replica ID,
//! which the folder's journal also stores. A folder whose journal holds
//! another replica ID, such as a copy you made in Finder or a folder
//! another Mac opened through a cloud drive, doesn't sync until you connect
//! it. The registry also keeps whether you paused sync, so a pause holds
//! across relaunch, and whether you turned it off.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sync_protocol::types::Id;

use super::SyncError;
use super::journal::durable_write;

/// The registry's file in the app's application data folder.
pub const REGISTRY_FILE: &str = "sync-folders.json";

/// One synced folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncedFolder {
    /// The sync server's address.
    pub server: String,
    /// The account.
    pub account: Id,
    /// The remote workspace.
    pub workspace: Id,
    /// The folder on this computer.
    pub folder: PathBuf,
    /// The random replica ID its journal stores.
    pub replica: Id,
    /// Whether you paused sync.
    #[serde(default)]
    pub paused: bool,
    /// Whether sync is on. Turning it off keeps the entry, and its journal,
    /// so turning it on again continues the same remote workspace.
    #[serde(default = "on")]
    pub on: bool,
    /// Whether this device's account owns the workspace, as far as it knows,
    /// so Settings can offer to delete its synced copy after sync is off.
    #[serde(default)]
    pub owner: bool,
    /// Whether the workspace's synced copy was deleted from the server. The
    /// entry keeps its workspace, folder and replica so the folder is known
    /// as a deleted copy and turning sync on starts a new workspace.
    #[serde(default)]
    pub deleted: bool,
    /// The local ID of the workspace in the folder, from its
    /// `.noura/workspace.yaml`: another workspace in the same place isn't
    /// this one. None in an entry that Noura 0.8.1 or earlier wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<String>,
}

impl SyncedFolder {
    /// Whether its folder holds another workspace now.
    pub fn is_replaced(&self) -> bool {
        let here = local_id(&self.folder);
        self.local.is_some() && here.is_some() && self.local != here
    }
}

/// The ID in the settings file of the workspace in `folder`, when it reads.
fn local_id(folder: &Path) -> Option<String> {
    let manifest = local_core::WorkspaceEngine::read_manifest_at(folder).ok()?;
    Some(manifest?.id)
}

fn on() -> bool {
    true
}

/// The registry.
#[derive(Debug)]
pub struct Registry {
    path: PathBuf,
    folders: Vec<SyncedFolder>,
}

#[derive(Default, Serialize, Deserialize)]
struct Stored {
    folders: Vec<SyncedFolder>,
}

fn failed(error: impl std::fmt::Display) -> SyncError {
    super::local_failure("Noura can't use its list of synced folders.", error)
}

impl Registry {
    /// Opens the registry in `app_data`.
    pub fn open(app_data: &Path) -> Result<Self, SyncError> {
        let path = app_data.join(REGISTRY_FILE);
        let stored: Stored = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(failed)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Stored::default(),
            Err(error) => return Err(failed(error)),
        };
        Ok(Self {
            path,
            folders: stored.folders,
        })
    }

    /// Every synced folder.
    pub fn folders(&self) -> &[SyncedFolder] {
        &self.folders
    }

    /// The entry of `workspace` for `account` on `server`.
    pub fn of_workspace(
        &self,
        server: &str,
        account: &Id,
        workspace: &Id,
    ) -> Option<&SyncedFolder> {
        self.folders
            .iter()
            .find(|f| f.server == server && f.account == *account && f.workspace == *workspace)
    }

    /// The entry of the folder at `folder`, whichever workspace it syncs,
    /// unless another workspace took its place.
    pub fn of_folder(&self, folder: &Path) -> Option<&SyncedFolder> {
        let wanted = canonical(folder);
        // One that moved here may share its path with one that was here.
        self.folders
            .iter()
            .find(|f| canonical(&f.folder) == wanted && !f.is_replaced())
    }

    /// Records that `folder` syncs `workspace`, with a new replica ID, in
    /// place of any earlier entry for that workspace or that folder, and
    /// returns the replica ID.
    pub fn connect(
        &mut self,
        server: &str,
        account: Id,
        workspace: Id,
        folder: &Path,
    ) -> Result<Id, SyncError> {
        let replica =
            Id::random().map_err(|e| SyncError::Invalid(format!("no randomness: {e}")))?;
        let wanted = canonical(folder);
        self.folders.retain(|f| {
            !(f.server == server && f.account == account && f.workspace == workspace)
                && canonical(&f.folder) != wanted
        });
        self.folders.push(SyncedFolder {
            server: server.to_owned(),
            account,
            workspace,
            folder: folder.to_owned(),
            replica,
            paused: false,
            on: true,
            owner: false,
            deleted: false,
            local: local_id(folder),
        });
        self.save()?;
        Ok(replica)
    }

    /// Changes the entry of `workspace` with `change`, then saves.
    pub fn update(
        &mut self,
        server: &str,
        account: &Id,
        workspace: &Id,
        change: impl FnOnce(&mut SyncedFolder),
    ) -> Result<(), SyncError> {
        let entry = self
            .folders
            .iter_mut()
            .find(|f| f.server == server && f.account == *account && f.workspace == *workspace)
            .ok_or_else(|| SyncError::Invalid("this workspace doesn't sync here".into()))?;
        change(entry);
        self.save()
    }

    /// Points each entry `moved` answers at its folder's new path, then
    /// saves when any changed. The replica ID stays, since the folder is
    /// the same one.
    pub fn relocate(&mut self, moved: &dyn Fn(&str) -> Option<String>) -> Result<(), SyncError> {
        let mut changed = false;
        for entry in &mut self.folders {
            if let Some(folder) = entry.folder.to_str().and_then(moved) {
                entry.folder = PathBuf::from(folder);
                changed = true;
            }
        }
        if changed { self.save() } else { Ok(()) }
    }

    /// Notes that the entry's folder synced the workspace `local`, for one
    /// written before Noura kept that. The caller's sync names it, since the
    /// folder may hold another workspace by now.
    pub fn note_local(&mut self, entry: &SyncedFolder, local: String) -> Result<(), SyncError> {
        if entry.local.is_some() {
            return Ok(());
        }
        self.update(&entry.server, &entry.account, &entry.workspace, |entry| {
            entry.local = Some(local);
        })
    }

    /// Drops the entry of `workspace`.
    pub fn remove(&mut self, server: &str, account: &Id, workspace: &Id) -> Result<(), SyncError> {
        self.folders.retain(|f| {
            !(f.server == server && f.account == *account && f.workspace == *workspace)
        });
        self.save()
    }

    fn save(&self) -> Result<(), SyncError> {
        let bytes = serde_json::to_vec_pretty(&Stored {
            folders: self.folders.clone(),
        })
        .map_err(failed)?;
        durable_write(&self.path, &bytes).map_err(failed)
    }
}

fn canonical(folder: &Path) -> PathBuf {
    folder.canonicalize().unwrap_or_else(|_| folder.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_syncs_one_workspace_and_a_workspace_one_folder() {
        let data = tempfile::tempdir().unwrap();
        let folder = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let mut registry = Registry::open(data.path()).unwrap();
        let account = Id([1; 16]);
        let first = registry
            .connect("https://sync.example", account, Id([2; 16]), folder.path())
            .unwrap();
        let again = registry
            .connect("https://sync.example", account, Id([3; 16]), folder.path())
            .unwrap();
        assert_ne!(first, again);
        assert_eq!(
            registry.folders().len(),
            1,
            "the folder now syncs the other"
        );
        registry
            .connect("https://sync.example", account, Id([3; 16]), other.path())
            .unwrap();
        assert_eq!(registry.folders().len(), 1);
        registry
            .update("https://sync.example", &account, &Id([3; 16]), |f| {
                f.paused = true
            })
            .unwrap();
        let reopened = Registry::open(data.path()).unwrap();
        let entry = reopened.of_folder(other.path()).unwrap();
        assert!(entry.paused, "a pause holds across relaunch");
        assert_eq!(entry.workspace, Id([3; 16]));
        assert!(reopened.of_folder(folder.path()).is_none());
    }

    /// Noura 0.8.1 didn't note which workspace synced. When Noura does, a new
    /// one may have taken the folder's place.
    #[test]
    fn an_old_entry_takes_the_workspace_that_synced_and_not_a_new_one() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("Garden");
        let make = || {
            std::fs::create_dir(&folder).unwrap();
            local_core::WorkspaceEngine::create_with_app_data(&folder, data.path()).unwrap()
        };
        let synced = make().manifest().id;
        let mut registry = Registry::open(data.path()).unwrap();
        registry
            .connect("https://sync.example", Id([1; 16]), Id([2; 16]), &folder)
            .unwrap();
        registry.folders[0].local = None;
        std::fs::remove_dir_all(&folder).unwrap();
        make();

        let entry = registry.folders()[0].clone();
        registry.note_local(&entry, synced).unwrap();

        assert!(registry.of_folder(&folder).is_none());
    }

    /// A synced folder that moved to where another one synced goes on there.
    #[test]
    fn a_folder_that_moved_to_a_replaced_ones_place_keeps_its_sync() {
        let data = tempfile::tempdir().unwrap();
        let place = |name: &str| data.path().join(name);
        let mut registry = Registry::open(data.path()).unwrap();
        for (n, name) in [(1, "Garden"), (2, "Yard")] {
            std::fs::create_dir(place(name)).unwrap();
            local_core::WorkspaceEngine::create_with_app_data(place(name), data.path()).unwrap();
            registry
                .connect(
                    "https://sync.example",
                    Id([9; 16]),
                    Id([n; 16]),
                    &place(name),
                )
                .unwrap();
        }
        std::fs::remove_dir_all(place("Garden")).unwrap();
        std::fs::rename(place("Yard"), place("Garden")).unwrap();
        let (yard, garden) = (place("Yard"), place("Garden"));
        registry
            .relocate(&|path| {
                (path == yard.to_str().unwrap()).then(|| garden.to_str().unwrap().to_owned())
            })
            .unwrap();
        let entry = registry.of_folder(&place("Garden"));
        assert_eq!(entry.map(|entry| entry.workspace), Some(Id([2; 16])));
    }

    #[test]
    fn an_old_registry_entry_loads_without_owner_or_deleted() {
        let data = tempfile::tempdir().unwrap();
        let account = Id([1; 16]);
        let workspace = Id([2; 16]);
        let replica = Id([3; 16]);
        let stored = serde_json::json!({
            "folders": [{
                "server": "https://sync.example",
                "account": account.to_hex(),
                "workspace": workspace.to_hex(),
                "folder": "/tmp/Field notes",
                "replica": replica.to_hex(),
                "paused": false,
                "on": true
            }]
        });
        std::fs::write(
            data.path().join(REGISTRY_FILE),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();
        let registry = Registry::open(data.path()).unwrap();
        let entry = &registry.folders()[0];
        assert!(!entry.owner);
        assert!(!entry.deleted);
        assert!(entry.on);
    }
}

//! The files the v2 sync client carries (docs/workspace-format/sync-v2.md
//! §9, §15): one walk that lists every file the workspace scanner reports,
//! with what sync needs to notice a change or a move without reading it,
//! and the entries sync leaves out, and the writes that apply another
//! device's changes. Each write checks that the file still holds the bytes
//! the caller expects, so an outside edit that lands meanwhile is never
//! overwritten, and is durable before it returns.

use super::*;
use workspace_format::grants::{
    APPROVALS_FOLDER, GRANTS_FOLDER, is_consent_file, is_consent_folder,
};
use workspace_format::skill::{SKILLS_FOLDER, is_synced_skill_file};
use workspace_format::{PLUGIN_SETTINGS_FOLDER, is_in_plugin_settings_folder};

/// The operation name the writes report.
const OPERATION: &str = "sync_apply";

/// How long [`WorkspaceEngine::synced_move`] knows a move.
const MOVE_KEPT: std::time::Duration = std::time::Duration::from_secs(60);

/// A file the workspace scanner reports, as sync sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncedFile {
    /// The workspace-relative path, with `/` between components.
    pub relative_path: String,
    /// The size in bytes.
    pub size: u64,
    /// The modification time in nanoseconds since the Unix epoch.
    pub modified_ns: i64,
    /// The operating system's file ID where the platform reports one.
    pub file_id: Option<u64>,
}

/// Why sync leaves a workspace entry out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkipReason {
    /// A symbolic link, which sync never follows.
    Symlink,
    /// A name with no UTF-8 form; the entry names the folder that holds it.
    UnsupportedName,
    /// The file or folder can't be read.
    Unreadable,
    /// The file's content lives only in the cloud for now.
    NotDownloaded,
}

/// An entry sync leaves out, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedEntry {
    /// The workspace-relative path, or the folder that holds an entry whose
    /// name has no UTF-8 form, or `None` at the workspace's top.
    pub relative_path: Option<String>,
    /// Why.
    pub reason: SkipReason,
}

/// What one walk found for sync.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncedListing {
    /// Every file sync may carry, sorted by path.
    pub files: Vec<SyncedFile>,
    /// The entries it leaves out.
    pub skipped: Vec<SkippedEntry>,
    /// Those of them whose bytes live only in the cloud.
    pub offline: Vec<SyncedFile>,
    /// Whether the walk saw the whole workspace. When it didn't, a file
    /// missing from `files` may still exist, so sync must not read it as
    /// deleted.
    pub complete: bool,
}

impl SyncedListing {
    /// Whether it lists a file sync may carry, on this device or only in the
    /// cloud.
    fn holds_a_file(&self) -> bool {
        !self.files.is_empty()
            || self
                .skipped
                .iter()
                .any(|entry| entry.reason == SkipReason::NotDownloaded)
    }

    /// Notes that `folder` didn't open, or not all of it: what is missing in
    /// it may still be there, and the rest of the walk stands.
    fn closed(&mut self, folder: &str) {
        let entry = SkippedEntry {
            relative_path: Some(folder.to_owned()),
            reason: SkipReason::Unreadable,
        };
        if !self.skipped.contains(&entry) {
            self.skipped.push(entry);
        }
    }
}

/// What one path holds for sync, without a walk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncedEntry {
    /// A regular file whose bytes are on this device.
    File(SyncedFile),
    /// Nothing.
    Absent,
    /// Something only a walk can judge: a folder, a link, a file that lives
    /// only in the cloud, or a path that can't be resolved.
    Other,
}

/// What a sync write expects to find where it writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SyncedExpect {
    /// Nothing at the path.
    Absent,
    /// A file whose bytes have this revision.
    Revision(String),
}

impl WorkspaceEngine {
    /// Lists every file the workspace scanner reports, with its size,
    /// modification time and file ID, and the entries sync leaves out:
    /// symbolic links, names with no UTF-8 form, entries it can't read and
    /// files that live only in the cloud. Ignore patterns, dot entries and
    /// empty folders never show up, as in the scanner, except the plugins'
    /// workspace settings in `.noura/settings`, the consent records and the
    /// skills in `.agents/skills`, which sync carries too.
    pub fn synced_listing(&self) -> Result<SyncedListing> {
        self.walk_synced(false)
    }

    /// Whether the workspace holds a file sync may carry, on this device or
    /// only in the cloud. The walk ends at the first one, so a caller can ask
    /// often.
    pub fn holds_synced_files(&self) -> Result<bool> {
        Ok(self.walk_synced(true)?.holds_a_file())
    }

    /// [`Self::synced_listing`], which ends at the first file with
    /// `first_only`.
    fn walk_synced(&self, first_only: bool) -> Result<SyncedListing> {
        let _changes = self.hold_changes();
        let mut listing = SyncedListing {
            complete: self.is_there(),
            ..SyncedListing::default()
        };
        for entry in index_walker(&self.root, &self.current_ignore())? {
            if first_only && listing.holds_a_file() {
                return Ok(listing);
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    let mut scan = WorkspaceScan::default();
                    record_walk_error(&self.root, &error, &mut scan);
                    listing.complete &= !scan.incomplete;
                    listing.skipped.push(SkippedEntry {
                        relative_path: scan.unreadable_folders.pop().or_else(|| {
                            scan.diagnostics
                                .iter()
                                .find_map(|d| d.relative_path.clone())
                        }),
                        reason: SkipReason::Unreadable,
                    });
                    continue;
                }
            };
            if entry.path() == self.root {
                continue;
            }
            let Some(kind) = entry.file_type() else {
                continue;
            };
            let Ok(local_relative) =
                normalized_relative_path(&self.root, entry.path(), "sync_list")
            else {
                let folder = entry
                    .path()
                    .parent()
                    .and_then(|parent| {
                        normalized_relative_path(&self.root, parent, "sync_list")
                            .ok()
                            .and_then(|folder| self.sync_canonical_path(&folder))
                    })
                    .filter(|folder| !folder.is_empty());
                listing.skipped.push(SkippedEntry {
                    relative_path: folder,
                    reason: SkipReason::UnsupportedName,
                });
                continue;
            };
            let Some(relative) = self.sync_canonical_path(&local_relative) else {
                let folder = local_relative
                    .rsplit_once('/')
                    .map(|(folder, _)| folder)
                    .and_then(|folder| self.sync_canonical_path(folder))
                    .filter(|folder| !folder.is_empty());
                listing.skipped.push(SkippedEntry {
                    relative_path: folder,
                    reason: SkipReason::UnsupportedName,
                });
                continue;
            };
            if kind.is_symlink() {
                listing.skipped.push(SkippedEntry {
                    relative_path: Some(relative),
                    reason: SkipReason::Symlink,
                });
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            #[cfg(any(test, feature = "test-hooks"))]
            if let Some(hook) = self.file_ids.on_listed.lock().unwrap().as_mut() {
                hook(&relative);
            }
            let name = entry.file_name().to_string_lossy();
            if let Some(real) = placeholder_target(&name) {
                let real = self
                    .sync_canonical_path(real)
                    .unwrap_or_else(|| real.to_owned());
                let real = match relative.rsplit_once('/') {
                    Some((parent, _)) => format!("{parent}/{real}"),
                    None => real,
                };
                listing.skipped.push(SkippedEntry {
                    relative_path: Some(real),
                    reason: SkipReason::NotDownloaded,
                });
                continue;
            }
            match entry.metadata() {
                Ok(metadata) if is_dataless(&metadata) => {
                    self.list_offline(&mut listing, relative, entry.path(), &metadata);
                }
                Ok(metadata) => listing.files.push(SyncedFile {
                    relative_path: relative,
                    size: metadata.len(),
                    modified_ns: modified_ns(&metadata),
                    file_id: self.file_id(entry.path(), &metadata),
                }),
                Err(_) => listing.skipped.push(SkippedEntry {
                    relative_path: Some(relative),
                    reason: SkipReason::Unreadable,
                }),
            }
        }
        self.list_plugin_settings(&mut listing);
        listing.complete &= self.is_there();
        listing
            .files
            .sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        Ok(listing)
    }

    /// Whether the folder still is this workspace. One that is gone isn't,
    /// nor is one without the workspace's settings or with another's: someone
    /// moved or renamed the folder, or its drive went away, and another one
    /// may sit in its place. What such a folder lacks isn't deleted, and what
    /// it holds isn't this workspace's.
    pub fn is_there(&self) -> bool {
        let settings = self.root.join(WORKSPACE_MANIFEST_PATH);
        match std::fs::symlink_metadata(&settings) {
            // Reading it would start a download.
            Ok(metadata) if is_dataless(&metadata) => true,
            // Settings nobody can read right now say nothing of another
            // workspace.
            Ok(_) => std::fs::read(&settings)
                .ok()
                .and_then(|bytes| workspace_format::parse_workspace_manifest(&bytes).ok())
                .is_none_or(|settings| settings.id == self.manifest().id),
            Err(_) => icloud_placeholder(&settings).exists(),
        }
    }

    /// Whether nothing is at `path`, a full path in the workspace. What a
    /// cloud service hasn't downloaded, or keeps in a folder it hasn't
    /// downloaded, isn't gone, and neither is anything while the workspace's
    /// folder [isn't there](Self::is_there).
    pub fn is_gone(&self, path: &Path) -> bool {
        use std::io::ErrorKind::{NotADirectory, NotFound};
        std::fs::symlink_metadata(path)
            .is_err_and(|error| matches!(error.kind(), NotFound | NotADirectory))
            && !self.is_in_the_cloud(path)
            && self.is_there()
    }

    /// Whether a placeholder stands in for `path`, or for the folder above
    /// it that isn't there.
    fn is_in_the_cloud(&self, path: &Path) -> bool {
        path.ancestors()
            .take_while(|above| *above != self.root && std::fs::symlink_metadata(above).is_err())
            .any(|above| icloud_placeholder(above).exists())
    }

    /// Fails while a missing file at `path` may still exist
    /// ([`Self::is_gone`]), so that sync doesn't take it for deleted.
    fn ensure_known(&self, path: &Path, relative: &str) -> Result<()> {
        if self.is_in_the_cloud(path) {
            return Err(not_downloaded(relative, OPERATION));
        }
        self.ensure_there()
    }

    /// Fails with `workspace_folder_missing` unless the folder
    /// [is there](Self::is_there), so that sync neither takes a file for
    /// deleted nor makes the folder again.
    pub(super) fn ensure_there(&self) -> Result<()> {
        if self.is_there() {
            return Ok(());
        }
        Err(CoreError::new(
            "workspace_folder_missing",
            ErrorCategory::Filesystem,
            "Noura can't find this workspace's folder.",
            OPERATION,
        ))
    }

    /// Adds the files directly in `.noura/settings` (v1.md, Plugin
    /// settings) and the consent records one folder down in
    /// `.noura/grants` and `.noura/approvals` (v1.md, Grants): the folders
    /// under `.noura` that sync carries.
    fn list_plugin_settings(&self, listing: &mut SyncedListing) {
        self.list_flat(
            listing,
            PLUGIN_SETTINGS_FOLDER,
            is_in_plugin_settings_folder,
        );
        self.list_skills(listing);
        for parent in [GRANTS_FOLDER, APPROVALS_FOLDER] {
            if !self.real_folder(listing, parent) {
                continue;
            }
            let entries = match std::fs::read_dir(self.root.join(parent)) {
                Ok(entries) => entries,
                Err(_) => {
                    listing.closed(parent);
                    continue;
                }
            };
            let mut owners: Vec<String> = entries
                .filter_map(|entry| entry.map_err(|_| listing.closed(parent)).ok())
                .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
                .filter(|name| !name.starts_with('.'))
                .filter_map(|name| self.sync_canonical_path(&name))
                .map(|name| format!("{parent}/{name}"))
                .filter(|folder| is_consent_folder(folder))
                .collect();
            owners.sort();
            for owner in owners {
                self.list_flat(listing, &owner, is_consent_file);
            }
        }
    }

    /// Adds the files of the skills in `.agents/skills` (v1.md, Skills):
    /// every file at any depth in each of its folders, the files a skill's
    /// hash covers, so a skill keeps its hash on another device. The folders
    /// must have exactly that spelling, which a file system that ignores
    /// case doesn't check by itself.
    fn list_skills(&self, listing: &mut SyncedListing) {
        let mut cursor = self.root.clone();
        for part in SKILLS_FOLDER.split('/') {
            let local_part = self.sync_local_path(part);
            let spelled = std::fs::read_dir(&cursor).ok().is_some_and(|entries| {
                entries
                    .flatten()
                    .any(|entry| entry.file_name().to_str() == Some(local_part.as_str()))
            });
            if !spelled {
                return;
            }
            cursor.push(local_part);
        }
        if !self.real_folder(listing, SKILLS_FOLDER) {
            return;
        }
        let mut folders = vec![SKILLS_FOLDER.to_owned()];
        while let Some(folder) = folders.pop() {
            let local_folder = self.sync_local_path(&folder);
            let entries = match std::fs::read_dir(self.root.join(&local_folder)) {
                Ok(entries) => entries,
                Err(_) => {
                    listing.closed(&folder);
                    continue;
                }
            };
            for entry in entries {
                let Ok(entry) = entry else {
                    listing.closed(&folder);
                    continue;
                };
                let Some(local_name) = entry.file_name().to_str().map(str::to_owned) else {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(folder.clone()),
                        reason: SkipReason::UnsupportedName,
                    });
                    continue;
                };
                let Some(name) = self.sync_canonical_path(&local_name) else {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(folder.clone()),
                        reason: SkipReason::UnsupportedName,
                    });
                    continue;
                };
                let relative = format!("{folder}/{name}");
                let Ok(metadata) = std::fs::symlink_metadata(entry.path()) else {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(relative),
                        reason: SkipReason::Unreadable,
                    });
                    continue;
                };
                if metadata.is_dir() {
                    // A skill's folder, or a folder inside one.
                    if folder != SKILLS_FOLDER || !name.starts_with('.') {
                        folders.push(relative);
                    }
                    continue;
                }
                if let Some(real) = placeholder_target(&local_name) {
                    let Some(real) = self.sync_canonical_path(real) else {
                        continue;
                    };
                    let real = format!("{folder}/{real}");
                    if is_synced_skill_file(&real) {
                        listing.skipped.push(SkippedEntry {
                            relative_path: Some(real),
                            reason: SkipReason::NotDownloaded,
                        });
                    }
                    continue;
                }
                if !is_synced_skill_file(&relative) {
                    continue;
                }
                if metadata.file_type().is_symlink() {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(relative),
                        reason: SkipReason::Symlink,
                    });
                    continue;
                }
                if !metadata.is_file() {
                    continue;
                }
                if is_dataless(&metadata) {
                    self.list_offline(listing, relative, &entry.path(), &metadata);
                } else {
                    listing.files.push(SyncedFile {
                        relative_path: relative,
                        size: metadata.len(),
                        modified_ns: modified_ns(&metadata),
                        file_id: self.file_id(&entry.path(), &metadata),
                    });
                }
            }
        }
    }

    /// Lists a file whose bytes live only in the cloud.
    fn list_offline(
        &self,
        listing: &mut SyncedListing,
        relative: String,
        path: &Path,
        metadata: &std::fs::Metadata,
    ) {
        listing.skipped.push(SkippedEntry {
            relative_path: Some(relative.clone()),
            reason: SkipReason::NotDownloaded,
        });
        listing.offline.push(SyncedFile {
            relative_path: relative,
            size: metadata.len(),
            modified_ns: modified_ns(metadata),
            file_id: self.file_id(path, metadata),
        });
    }

    /// Whether `folder` and each folder above it under the root is a real
    /// folder. A link in place of any of them leads elsewhere, so nothing
    /// behind it is listed, and the listing says so.
    fn real_folder(&self, listing: &mut SyncedListing, folder: &str) -> bool {
        let mut cursor = self.root.clone();
        for part in folder.split('/') {
            cursor.push(self.sync_local_path(part));
            match std::fs::symlink_metadata(&cursor) {
                Ok(metadata) if metadata.is_dir() => {}
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(folder.to_owned()),
                        reason: SkipReason::Symlink,
                    });
                    return false;
                }
                _ => return false,
            }
        }
        true
    }

    /// Adds the files directly in `folder`, a folder under `.noura` that
    /// sync carries, whose paths `carried` accepts. Dot files stay out, as
    /// everywhere, and so do folders.
    fn list_flat(&self, listing: &mut SyncedListing, folder: &str, carried: fn(&str) -> bool) {
        if !self.real_folder(listing, folder) {
            return;
        }
        let local_folder = self.sync_local_path(folder);
        let entries = match std::fs::read_dir(self.root.join(&local_folder)) {
            Ok(entries) => entries,
            Err(_) => {
                listing.closed(folder);
                return;
            }
        };
        for entry in entries {
            let Ok(entry) = entry else {
                listing.closed(folder);
                continue;
            };
            let Some(local_name) = entry.file_name().to_str().map(str::to_owned) else {
                listing.skipped.push(SkippedEntry {
                    relative_path: Some(folder.to_owned()),
                    reason: SkipReason::UnsupportedName,
                });
                continue;
            };
            let Some(name) = self.sync_canonical_path(&local_name) else {
                listing.skipped.push(SkippedEntry {
                    relative_path: Some(folder.to_owned()),
                    reason: SkipReason::UnsupportedName,
                });
                continue;
            };
            if let Some(real) = placeholder_target(&local_name) {
                let Some(real) = self.sync_canonical_path(real) else {
                    continue;
                };
                let real = format!("{folder}/{real}");
                if carried(&real) {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(real),
                        reason: SkipReason::NotDownloaded,
                    });
                }
                continue;
            }
            let relative = format!("{folder}/{name}");
            if !carried(&relative) {
                continue;
            }
            match std::fs::symlink_metadata(entry.path()) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    listing.skipped.push(SkippedEntry {
                        relative_path: Some(relative),
                        reason: SkipReason::Symlink,
                    });
                }
                Ok(metadata) if !metadata.is_file() => {}
                Ok(metadata) if is_dataless(&metadata) => {
                    self.list_offline(listing, relative, &entry.path(), &metadata);
                }
                Ok(metadata) => listing.files.push(SyncedFile {
                    relative_path: relative,
                    size: metadata.len(),
                    modified_ns: modified_ns(&metadata),
                    file_id: self.file_id(&entry.path(), &metadata),
                }),
                Err(_) => listing.skipped.push(SkippedEntry {
                    relative_path: Some(relative),
                    reason: SkipReason::Unreadable,
                }),
            }
        }
    }

    /// What the path `relative` holds, as [`Self::synced_listing`] would
    /// report it, for a caller that knows which path changed.
    pub fn synced_entry(&self, relative: &str) -> SyncedEntry {
        let Ok(local) = self.sync_local_path_checked(relative, OPERATION) else {
            return SyncedEntry::Other;
        };
        let Ok(path) = resolve_for_write(&self.root, &local, OPERATION) else {
            return SyncedEntry::Other;
        };
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() && !is_dataless(&metadata) => {
                SyncedEntry::File(SyncedFile {
                    relative_path: relative.to_owned(),
                    size: metadata.len(),
                    modified_ns: modified_ns(&metadata),
                    file_id: self.file_id(&path, &metadata),
                })
            }
            Ok(_) => SyncedEntry::Other,
            Err(_) if self.is_gone(&path) => SyncedEntry::Absent,
            Err(_) => SyncedEntry::Other,
        }
    }

    /// The bytes of the file at `relative`, or `None` when nothing is
    /// there. A path that leaves the workspace or crosses a link fails, and
    /// a file that lives only in the cloud fails with `file_not_downloaded`.
    pub fn read_synced(&self, relative: &str) -> Result<Option<Vec<u8>>> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        #[cfg(any(test, feature = "test-hooks"))]
        if self.file_ids.online_only.lock().unwrap().as_deref() == Some(relative) {
            return Err(not_downloaded(relative, OPERATION));
        }
        let path = resolve_for_write(&self.root, &local, OPERATION)?;
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                read_downloaded(&path, &local, OPERATION).map(Some)
            }
            Ok(_) => Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.ensure_known(&path, &local)?;
                Ok(None)
            }
            Err(error) => Err(CoreError::io(error, OPERATION, Some(&local))),
        }
    }

    /// Writes another device's `bytes` to `relative` when the file there is
    /// still as `expected`, else fails with `revision_conflict` and leaves it
    /// alone. The bytes and the folders they land in are on disk before this
    /// returns, the index follows, and the views hear of the change.
    pub fn write_synced(
        &self,
        relative: &str,
        bytes: &[u8],
        expected: &SyncedExpect,
    ) -> Result<()> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        let path = resolve_for_write(&self.root, &local, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        self.ensure_there()?;
        let revision = markdown::revision(bytes);
        self.expect_own_write(&local, Some(&revision));
        let written = match expected {
            SyncedExpect::Revision(expected) => atomic_write_checked(
                &self.root,
                Path::new(&local),
                bytes,
                Some(expected),
                OPERATION,
            ),
            SyncedExpect::Absent => write_new(&path, &local, bytes),
        };
        if let Err(error) = written {
            self.forget_own_write(&local);
            return Err(error);
        }
        self.came_from_sync(&local, bytes);
        drop(guard);
        self.follow_sync_change(&[&local]);
        Ok(())
    }

    /// Announces that the text another device types reached the note at
    /// `relative`, whose file [`Self::write_synced`] just wrote.
    pub fn note_synced_typing(&self, relative: &str) -> Result<()> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        self.emit(
            "note:typed",
            EventSource::Sync,
            serde_json::json!({ "paths": [local] }),
        );
        Ok(())
    }

    /// The revision of the file at `relative`, hashed as it streams from
    /// disk, or `None` when nothing is there. The checks match
    /// [`Self::read_synced`]'s.
    pub fn hash_synced(&self, relative: &str) -> Result<Option<String>> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        let path = resolve_for_write(&self.root, &local, OPERATION)?;
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                revision_of_file(&path, &local, OPERATION).map(Some)
            }
            Ok(_) => Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.ensure_known(&path, &local)?;
                Ok(None)
            }
            Err(error) => Err(CoreError::io(error, OPERATION, Some(&local))),
        }
    }

    /// Opens the file at `relative` for reading, or `None` when nothing is
    /// there, so a caller can stream a large file. The checks match
    /// [`Self::read_synced`]'s.
    pub fn open_synced(&self, relative: &str) -> Result<Option<std::fs::File>> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        let path = resolve_for_write(&self.root, &local, OPERATION)?;
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {
                ensure_downloaded(&path, &local, OPERATION)?;
                File::open(&path)
                    .map(Some)
                    .map_err(|error| CoreError::io(error, OPERATION, Some(&local)))
            }
            Ok(_) => Ok(None),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.ensure_known(&path, &local)?;
                Ok(None)
            }
            Err(error) => Err(CoreError::io(error, OPERATION, Some(&local))),
        }
    }

    /// Like [`Self::write_synced`], with the bytes streamed from `source`,
    /// a file outside the workspace such as a downloaded attachment, so a
    /// large file never sits in memory. The bytes must hash to `revision`
    /// as they stream, else the write fails with `sync_source_changed` and
    /// leaves the destination alone.
    pub fn write_synced_from(
        &self,
        relative: &str,
        source: &Path,
        revision: &str,
        expected: &SyncedExpect,
    ) -> Result<()> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        let path = resolve_for_write(&self.root, &local, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        self.ensure_there()?;
        self.expect_own_write(&local, Some(revision));
        let copy = |file: &mut atomic_write_file::AtomicWriteFile| -> Result<()> {
            let source =
                File::open(source).map_err(|error| CoreError::io(error, OPERATION, None))?;
            let mut hashing = HashingReader {
                inner: source,
                hasher: blake3::Hasher::new(),
            };
            std::io::copy(&mut hashing, file)
                .map_err(|error| CoreError::io(error, OPERATION, Some(&local)))?;
            if hashing.hasher.finalize().to_hex().as_str() != revision {
                return Err(CoreError::new(
                    "sync_source_changed",
                    ErrorCategory::Conflict,
                    "The file to write changed before sync wrote it",
                    OPERATION,
                ));
            }
            Ok(())
        };
        let written = match expected {
            SyncedExpect::Revision(expected) => atomic_write_checked_with(
                &self.root,
                Path::new(&local),
                copy,
                Some(expected),
                OPERATION,
            ),
            SyncedExpect::Absent => write_new_with(&path, &local, copy),
        };
        if let Err(error) = written {
            self.forget_own_write(&local);
            return Err(error);
        }
        drop(guard);
        self.follow_sync_change(&[&local]);
        Ok(())
    }

    /// Remembers a move before it happens, so whoever finds the file gone
    /// from `from` can always ask [`Self::synced_move`] where it went.
    fn note_synced_move(&self, from: &str, to: &str) {
        let mut moves = self
            .synced_moves
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        moves.retain(|(at, old, _)| at.elapsed() < MOVE_KEPT && old != from);
        moves.push((std::time::Instant::now(), from.to_owned(), to.to_owned()));
    }

    /// Remembers that the note at `from` goes on as the file at `to`, which
    /// sync wrote on its own. Call it before [`Self::delete_synced`] takes
    /// `from` away, so what shows the note follows it.
    pub fn goes_on_at(&self, from: &str, to: &str) {
        let local = |path| self.sync_local_path_checked(path, OPERATION);
        if let (Ok(from), Ok(to)) = (local(from), local(to)) {
            self.note_synced_move(&from, &to);
        }
    }

    /// Where sync moved the file that was at `path`, for a file without an
    /// ID to follow. A move is known for a minute, while the views catch up.
    pub fn synced_move(&self, path: &str) -> Option<String> {
        let moves = self
            .synced_moves
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut now = None;
        // Oldest first, so a file that moved twice is followed all the way.
        for (at, from, to) in moves.iter() {
            if at.elapsed() < MOVE_KEPT && from == now.as_deref().unwrap_or(path) {
                now = Some(to.clone());
            }
        }
        now
    }

    /// Moves the file at `from`, whose bytes must still have
    /// `expected_revision`, to `to`, where nothing may be, except the file
    /// itself after a case-only rename. Folders the move empties go too.
    /// The move is durable before this returns.
    pub fn move_synced(&self, from: &str, to: &str, expected_revision: &str) -> Result<()> {
        let local_from = self.sync_local_path_checked(from, OPERATION)?;
        let local_to = self.sync_local_path_checked(to, OPERATION)?;
        let source = resolve_for_write(&self.root, &local_from, OPERATION)?;
        let destination = resolve_for_write(&self.root, &local_to, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        self.ensure_there()?;
        let current = revision_of_file(&source, &local_from, OPERATION)?;
        revision_matches(current, expected_revision, OPERATION)?;
        if std::fs::symlink_metadata(&destination).is_ok() && !same_file(&source, &destination) {
            return Err(CoreError::new(
                "path_exists",
                ErrorCategory::Conflict,
                "A file already exists at the destination",
                OPERATION,
            ));
        }
        self.note_synced_move(&local_from, &local_to);
        self.move_item(&source, &destination, OPERATION)?;
        self.remove_emptied_folders(&source);
        drop(guard);
        self.follow_sync_change(&[&local_from, &local_to]);
        Ok(())
    }

    /// Moves the file at `relative` to the trash when its bytes still have
    /// `expected_revision`, and removes the folders that leaves empty. The
    /// removal is durable before this returns; the trash keeps the bytes.
    pub fn delete_synced(&self, relative: &str, expected_revision: &str) -> Result<()> {
        let local = self.sync_local_path_checked(relative, OPERATION)?;
        let source = resolve_for_write(&self.root, &local, OPERATION)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(OPERATION)?;
        self.ensure_there()?;
        let current = revision_of_file(&source, &local, OPERATION)?;
        revision_matches(current, expected_revision, OPERATION)?;
        let noted = self.expect_own_move(&local, None);
        if let Err(error) = self.discard(&source, &local, OPERATION) {
            if std::fs::symlink_metadata(&source).is_ok() {
                self.forget_own_writes(&noted);
            }
            return Err(error);
        }
        self.remove_emptied_folders(&source);
        drop(guard);
        self.follow_sync_change(&[&local]);
        Ok(())
    }

    /// Removes each folder above `left`, which a sync move or delete just
    /// took away, that the change left empty, up to the workspace's top.
    fn remove_emptied_folders(&self, left: &Path) {
        let mut folder = left.parent();
        while let Some(current) = folder {
            if current == self.root || !current.starts_with(&self.root) {
                break;
            }
            if std::fs::remove_dir(current).is_err() {
                break;
            }
            let _ = sync_parent(current, OPERATION);
            folder = current.parent();
        }
    }

    /// Brings the index up to date with a sync change at `paths` and tells
    /// the views, which list the workspace again. An index that can't follow
    /// catches up on the next read.
    fn follow_sync_change(&self, paths: &[&str]) {
        let indexed: Vec<String> = paths
            .iter()
            .filter(|path| {
                is_index_candidate(Path::new(path))
                    && !is_in_plugin_settings_folder(path)
                    && !is_consent_file(path)
                    && !is_synced_skill_file(path)
            })
            .map(|path| (*path).to_owned())
            .collect();
        if let Err(error) = self.reconcile_paths(&indexed, EventSource::Sync) {
            tracing::warn!(code = %error.code, "the index couldn't follow a synced change");
            self.dirty.store(true, Ordering::SeqCst);
        }
        self.emit(
            "file:changed",
            EventSource::Sync,
            serde_json::json!({ "paths": paths }),
        );
    }
}

/// Writes `bytes` to a new file at `path` through a temporary file, once
/// nothing is there, then syncs the file and its folder.
pub(super) fn write_new(path: &Path, relative: &str, bytes: &[u8]) -> Result<()> {
    write_new_with(path, relative, |file| {
        file.write_all(bytes)
            .map_err(|error| CoreError::io(error, OPERATION, Some(relative)))
    })
}

/// Like [`write_new`], with the bytes `write` puts into the temporary file.
fn write_new_with(
    path: &Path,
    relative: &str,
    write: impl FnOnce(&mut atomic_write_file::AtomicWriteFile) -> Result<()>,
) -> Result<()> {
    if let Some(parent) = path.parent() {
        create_folders(parent, OPERATION)?;
    }
    let mut file = atomic_write_file::AtomicWriteFile::open(path)
        .map_err(|error| CoreError::io(error, OPERATION, Some(relative)))?;
    write(&mut file)?;
    if std::fs::symlink_metadata(path).is_ok() {
        return Err(CoreError::new(
            "revision_conflict",
            ErrorCategory::Conflict,
            "A file appeared at this path since sync looked",
            OPERATION,
        ));
    }
    file.commit()
        .map_err(|error| CoreError::io(error, OPERATION, Some(relative)))?;
    sync_parent(path, OPERATION)
}

/// A reader that hashes what passes through it.
struct HashingReader<R> {
    inner: R,
    hasher: blake3::Hasher,
}

impl<R: std::io::Read> std::io::Read for HashingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(windows))]
    fn a_folder_that_took_a_moved_workspaces_place_deletes_nothing() {
        let (parent, app_data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = parent.path().join("Garden");
        std::fs::create_dir(&root).unwrap();
        let engine = WorkspaceEngine::create_with_app_data(&root, app_data.path()).unwrap();
        std::fs::write(root.join("Plan.md"), "# Plan\n").unwrap();
        assert!(engine.synced_listing().unwrap().complete);

        std::fs::rename(&root, parent.path().join("Yard")).unwrap();
        assert!(!engine.synced_listing().unwrap().complete);
        std::fs::create_dir_all(root.join("Inbox")).unwrap();
        assert!(!engine.synced_listing().unwrap().complete);

        // Nothing is said to be deleted, and nothing lands there.
        assert_eq!(engine.synced_entry("Plan.md"), SyncedEntry::Other);
        assert!(engine.read_synced("Plan.md").is_err());
        assert!(engine.hash_synced("Plan.md").is_err());
        assert!(engine.open_synced("Plan.md").is_err());
        let written = engine.write_synced("New/Plan.md", b"# Plan\n", &SyncedExpect::Absent);
        assert_eq!(written.unwrap_err().code, "workspace_folder_missing");
        assert!(!root.join("New").exists());
    }

    #[test]
    fn a_file_or_folder_only_in_the_cloud_is_not_gone() {
        let (folder, app_data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let root = folder.path();
        let engine = WorkspaceEngine::create_with_app_data(root, app_data.path()).unwrap();
        std::fs::write(root.join(".Plan.md.icloud"), "").unwrap();
        std::fs::write(root.join(".Notes.icloud"), "").unwrap();
        for path in ["Plan.md", "Notes/Soup.md", "Notes/Deep/Soup.md"] {
            assert_eq!(engine.synced_entry(path), SyncedEntry::Other, "{path}");
            let read = engine.read_synced(path).unwrap_err();
            assert_eq!(read.code, "file_not_downloaded", "{path}");
        }
        assert_eq!(engine.synced_entry("Bread.md"), SyncedEntry::Absent);
        assert_eq!(engine.read_synced("Bread.md").unwrap(), None);
    }
}

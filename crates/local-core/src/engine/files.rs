//! Folders and ordinary files: listings, moves, trash, and local assets
//! referenced from notes.

use super::*;

impl WorkspaceEngine {
    /// Read one non-Markdown file (image or other asset) for inline preview.
    /// Workspace containment is validated; total size is capped by the caller.
    pub fn read_local_asset(
        &self,
        source_relative_path: &str,
        target: &str,
        max_bytes: i64,
    ) -> Result<(String, Vec<u8>)> {
        let operation = "raw_asset_read";
        let (relative_path, path, metadata) =
            self.local_asset(source_relative_path, target, operation)?;
        if metadata.len() as i64 > max_bytes {
            return Err(CoreError::validation(
                "asset_too_large",
                "The local asset exceeds the preview size limit",
                operation,
            ));
        }
        let bytes = std::fs::read(&path)
            .map_err(|error| CoreError::io(error, operation, Some(&relative_path)))?;
        Ok((relative_path, bytes))
    }

    /// The size in bytes and the modification time of the local asset that
    /// `target` names from the note at `source_relative_path`, after the
    /// checks [`Self::read_local_asset`] makes, without reading the file. A
    /// note compares them with an earlier answer to tell whether the asset
    /// changed since it read it.
    pub fn local_asset_version(
        &self,
        source_relative_path: &str,
        target: &str,
    ) -> Result<(String, u64, Option<std::time::SystemTime>)> {
        let operation = "raw_asset_version";
        let (relative_path, _, metadata) =
            self.local_asset(source_relative_path, target, operation)?;
        if !metadata.is_file() {
            return Err(CoreError::validation(
                "invalid_asset_path",
                "The local asset is not a file",
                operation,
            ));
        }
        Ok((relative_path, metadata.len(), metadata.modified().ok()))
    }

    /// The workspace path, the path on disk and the metadata of the local
    /// asset that `target` names from the note at `source_relative_path`.
    /// The asset must stay inside the workspace, off links, and be
    /// downloaded, and Markdown is no asset.
    fn local_asset(
        &self,
        source_relative_path: &str,
        target: &str,
        operation: &'static str,
    ) -> Result<(String, PathBuf, std::fs::Metadata)> {
        let relative_path = resolve_markdown_target(source_relative_path, target, false)?;
        if relative_path.to_ascii_lowercase().ends_with(".md") {
            return Err(CoreError::validation(
                "invalid_asset_path",
                "Markdown content is read through raw Markdown operations",
                operation,
            ));
        }
        let path = resolve_for_write(&self.root, &relative_path, operation)?;
        ensure_downloaded(&path, &relative_path, operation)?;
        let metadata = std::fs::metadata(&path)
            .map_err(|error| CoreError::io(error, operation, Some(&relative_path)))?;
        Ok((relative_path, path, metadata))
    }

    /// Create a folder and the folders above it. Every new folder's entry is
    /// durable before this returns.
    pub fn create_folder(&self, relative_path: &str) -> Result<()> {
        let operation = "folder_create";
        let path = resolve_for_write(&self.root, relative_path, operation)?;
        let relative = normalized_relative_path(&self.root, &path, operation)?;
        // Held until the change is announced, so no walk lists the folder
        // before then and takes it for another app's.
        let _guard = self.write_lock(operation)?;
        self.expect_own_folder(&relative);
        create_folders(&path, operation).inspect_err(|_| self.forget_own_write(&relative))?;
        self.announce_own_change(&[&relative]);
        Ok(())
    }

    /// Whether the file tree and search show the file at `relative_path`:
    /// it sits in no dot folder or folder Noura always leaves out, such as
    /// `.noura`, and neither it nor a folder above it matches the
    /// workspace's Ignored files list. Says nothing about whether the file
    /// exists. A path that leaves the workspace fails.
    pub fn is_visible_file(&self, relative_path: &str) -> Result<bool> {
        let relative = crate::path::validate_relative(relative_path, "visibility_check")?;
        let ignores = self.workspace_ignores()?;
        Ok(is_index_candidate(&relative) && is_visible_workspace_path(&relative, false, &ignores))
    }

    /// Every visible file and folder with its index status, from one walk.
    /// The walk also reconciles when the watcher reported changes. The
    /// files are canonical, so when the index can't be updated the listing
    /// still shows them, with what the index last knew about each.
    pub fn list_workspace_entries(&self) -> Result<Vec<WorkspaceEntry>> {
        self.list_workspace_entries_counting_unsupported()
            .map(|(entries, _)| entries)
    }

    /// [`Self::list_workspace_entries`], and how many files and folders it
    /// left out because their names can't be represented as UTF-8.
    pub fn list_workspace_entries_counting_unsupported(
        &self,
    ) -> Result<(Vec<WorkspaceEntry>, usize)> {
        // The walk and the index read below see each write of ours either
        // before it starts or after its index update, never in between.
        let _changes = self.hold_changes();
        let scan = if self.needs_reconcile() {
            match self.reconcile_walk(&HashSet::new(), EventSource::Reconciliation, true) {
                Ok(scan) => scan,
                Err(error) if matches!(error.category, ErrorCategory::Index) => {
                    tracing::warn!(code = %error.code, "listing files the index couldn't follow");
                    self.dirty.store(true, Ordering::SeqCst);
                    scan_workspace(&self.root, &self.current_ignore(), None, true)?
                }
                Err(error) => return Err(error),
            }
        } else {
            self.recover_pending_chat_mutations()?;
            scan_workspace(&self.root, &self.current_ignore(), None, true)?
        };
        let mut metadata = self
            .index
            .lock()
            .map_err(|_| lock_error("files_list"))?
            .workspace_entry_metadata()?;
        let mut unindexed = scan
            .entries
            .iter()
            .filter(|entry| {
                !entry.is_folder
                    && !entry.not_downloaded
                    && is_markdown_path(&entry.relative_path)
                    && !metadata.contains_key(&entry.relative_path)
            })
            .map(|entry| entry.relative_path.clone())
            .collect::<Vec<_>>();
        // A file left before its watcher event arrived, or the watcher
        // missed it. When it moved, its ID would otherwise show at both
        // paths until the next full walk.
        unindexed.extend(scan.removed(metadata.keys()));
        if !unindexed.is_empty() {
            // A file appeared or left before its watcher event arrived.
            // Index just those files instead of failing the listing.
            match self.reconcile_paths(&unindexed, EventSource::Reconciliation) {
                Ok(()) => {
                    metadata = self
                        .index
                        .lock()
                        .map_err(|_| lock_error("files_list"))?
                        .workspace_entry_metadata()?;
                }
                Err(error) if matches!(error.category, ErrorCategory::Index) => {
                    tracing::warn!(code = %error.code, "listing files the index couldn't add");
                    self.dirty.store(true, Ordering::SeqCst);
                }
                Err(error) => return Err(error),
            }
        }
        let unsupported = scan
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "unsupported_path")
            .count();
        let mut entries = scan
            .entries
            .into_iter()
            .map(|entry| {
                if entry.is_folder {
                    return WorkspaceEntry {
                        relative_path: entry.relative_path,
                        name: entry.name,
                        kind: WorkspaceEntryKind::Folder,
                        parse_status: None,
                        object_id: None,
                        object_type: None,
                        revision: None,
                        not_downloaded: false,
                    };
                }
                let indexed = metadata.get(&entry.relative_path);
                let markdown = is_markdown_path(&entry.relative_path);
                WorkspaceEntry {
                    parse_status: match indexed {
                        Some(value) => Some(value.parse_status),
                        None if markdown => None,
                        None => Some(ParseStatus::Binary),
                    },
                    object_id: indexed.and_then(|value| value.object_id.clone()),
                    object_type: indexed.and_then(|value| value.object_type.clone()),
                    revision: indexed.map(|value| value.revision.clone()),
                    relative_path: entry.relative_path,
                    name: entry.name,
                    kind: WorkspaceEntryKind::File,
                    not_downloaded: entry.not_downloaded,
                }
            })
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        entries.dedup_by(|right, left| left.relative_path == right.relative_path);
        Ok((entries, unsupported))
    }

    /// The bytes of the file at `relative_path` and the revision of those
    /// bytes, for a reader such as a plugin. The path must stay inside the
    /// workspace, out of the folders Noura keeps to itself and off links.
    /// A file larger than `max_bytes` is refused, and a file that lives only
    /// in the cloud fails with `file_not_downloaded` and is never read.
    pub fn read_file(&self, relative_path: &str, max_bytes: u64) -> Result<(Vec<u8>, String)> {
        let bytes = self.read_file_bytes(relative_path, max_bytes)?;
        let revision = markdown::revision(&bytes);
        Ok((bytes, revision))
    }

    /// The bytes of the file at `relative_path`, after the checks
    /// [`Self::read_file`] makes, without the revision, which hashes every
    /// byte: for a viewer that reads a large file and keeps no revision.
    pub fn read_file_bytes(&self, relative_path: &str, max_bytes: u64) -> Result<Vec<u8>> {
        let operation = "file_read";
        let path = resolve_for_write(&self.root, relative_path, operation)?;
        ensure_downloaded(&path, relative_path, operation)?;
        let not_found = || file_not_found(relative_path, operation);
        let metadata = match std::fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => metadata,
            Ok(_) => return Err(not_found()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(not_found()),
            Err(error) => return Err(CoreError::io(error, operation, Some(relative_path))),
        };
        if metadata.len() > max_bytes {
            return Err(CoreError::validation(
                "file_too_large",
                "The file is larger than the reader accepts",
                operation,
            ));
        }
        std::fs::read(&path).map_err(|error| CoreError::io(error, operation, Some(relative_path)))
    }

    /// The size in bytes and the modification time of the file at
    /// `relative_path`, after the checks [`Self::read_file`] makes, without
    /// reading it. A viewer compares them with an earlier answer to tell
    /// whether another app replaced the file since it read it.
    pub fn file_version(
        &self,
        relative_path: &str,
    ) -> Result<(u64, Option<std::time::SystemTime>)> {
        let operation = "file_version";
        let path = resolve_for_write(&self.root, relative_path, operation)?;
        ensure_downloaded(&path, relative_path, operation)?;
        match std::fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => Ok((metadata.len(), metadata.modified().ok())),
            Ok(_) => Err(file_not_found(relative_path, operation)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                Err(file_not_found(relative_path, operation))
            }
            Err(error) => Err(CoreError::io(error, operation, Some(relative_path))),
        }
    }

    /// Write `bytes` as a new file at `relative_path`, such as a recording's
    /// audio beside its Transcription. Returns once the bytes are durably
    /// on disk. Refuses a path that holds something already.
    pub fn create_file(&self, relative_path: &str, bytes: &[u8]) -> Result<()> {
        const OPERATION: &str = "file_create";
        let path = resolve_for_write(&self.root, relative_path, OPERATION)?;
        let guard = self.write_lock(OPERATION)?;
        if std::fs::symlink_metadata(&path).is_ok() {
            return Err(CoreError::new(
                "path_exists",
                crate::ErrorCategory::Conflict,
                "A file or folder already exists at that path",
                OPERATION,
            ));
        }
        self.expect_own_write(relative_path, None);
        atomic_write_checked(&self.root, Path::new(relative_path), bytes, None, OPERATION)
            .inspect_err(|_| self.forget_own_write(relative_path))?;
        drop(guard);
        let created = normalized_relative_path(&self.root, &path, OPERATION)
            .unwrap_or_else(|_| relative_path.to_owned());
        self.reconcile_after_change(OPERATION, Some(&[created]));
        self.announce_own_change(&[relative_path]);
        Ok(())
    }

    /// Rename or move a folder with everything in it, as
    /// [`Self::move_file`] does for a file.
    pub fn move_folder(&self, from: &str, to: &str) -> Result<()> {
        let source = resolve_for_write(&self.root, from, "folder_move")?;
        let destination = resolve_for_write(&self.root, to, "folder_move")?;
        // Held until the walk below has indexed the move.
        let _changes = self.hold_changes();
        let guard = self.write_lock("folder_move")?;
        if !source.is_dir() {
            return Err(CoreError::validation(
                "folder_not_found",
                "The source folder does not exist",
                "folder_move",
            ));
        }
        // A case-only rename names the same folder on case-insensitive volumes.
        if std::fs::symlink_metadata(&destination).is_ok() && !same_file(&source, &destination) {
            return Err(CoreError::new(
                "path_exists",
                ErrorCategory::Conflict,
                "A folder already exists at the destination",
                "folder_move",
            ));
        }
        let moved = self.move_item(&source, &destination, "folder_move")?;
        drop(guard);
        self.reconcile_after_change("folder_move", Some(&moved));
        self.announce_own_change(&[from, to]);
        self.note_moved_folder(from, to);
        self.follow_moved_links();
        Ok(())
    }

    /// Rename or move one file inside the workspace. A managed object keeps
    /// its stable ID because the ID lives in the file. The move is durable
    /// before this returns; an index that can't follow catches up on the
    /// next read instead of failing the move.
    pub fn move_file(&self, from: &str, to: &str) -> Result<()> {
        let operation = "file_move";
        let source = resolve_for_write(&self.root, from, operation)?;
        let destination = resolve_for_write(&self.root, to, operation)?;
        // Held until the walk below has indexed the move.
        let _changes = self.hold_changes();
        let guard = self.write_lock(operation)?;
        let metadata = std::fs::symlink_metadata(&source)
            .map_err(|error| CoreError::io(error, operation, Some(from)))?;
        if !metadata.is_file() {
            return Err(CoreError::validation(
                "file_not_found",
                "The source is not a file in this workspace",
                operation,
            ));
        }
        if std::fs::symlink_metadata(&destination).is_ok() && !same_file(&source, &destination) {
            return Err(CoreError::new(
                "path_exists",
                ErrorCategory::Conflict,
                "A file already exists at the destination",
                operation,
            ));
        }
        let moved = self.move_item(&source, &destination, operation)?;
        drop(guard);
        self.reconcile_after_change(operation, Some(&moved));
        self.announce_own_change(&[from, to]);
        self.note_moved_links([(from.to_owned(), to.to_owned())]);
        self.follow_moved_links();
        Ok(())
    }

    /// Move the file or folder at `source` to `destination`, creating the
    /// folders it lands in, once the watcher's reports of the move are
    /// expected as this engine's own. The caller holds the write lock.
    /// Returns both paths, workspace-relative.
    pub(super) fn move_item(
        &self,
        source: &Path,
        destination: &Path,
        operation: &str,
    ) -> Result<[String; 2]> {
        let from = normalized_relative_path(&self.root, source, operation)?;
        let to = normalized_relative_path(&self.root, destination, operation)?;
        let noted = self.expect_own_move(&from, Some(&to));
        let moved = destination
            .parent()
            .map_or(Ok(()), |parent| create_folders(parent, operation))
            .and_then(|()| {
                std::fs::rename(source, destination)
                    .map_err(|error| CoreError::io(error, operation, Some(&to)))
            });
        if let Err(error) = moved {
            self.forget_own_writes(&noted);
            return Err(error);
        }
        sync_rename_parents(source, destination, operation)?;
        Ok([from, to])
    }

    /// Move a file or folder to the trash. Returns the `.noura/trash` path
    /// when it went there instead of the system trash. As with
    /// [`Self::move_file`], an index that can't follow doesn't fail it.
    pub fn trash_path(&self, relative_path: &str) -> Result<Option<String>> {
        let operation = "file_trash";
        let source = resolve_for_write(&self.root, relative_path, operation)?;
        if source == self.root {
            return Err(CoreError::validation(
                "invalid_path",
                "The workspace folder itself can't be deleted",
                operation,
            ));
        }
        // Held until the walk below has indexed the removal.
        let _changes = self.hold_changes();
        let guard = self.write_lock(operation)?;
        std::fs::symlink_metadata(&source)
            .map_err(|error| CoreError::io(error, operation, Some(relative_path)))?;
        let relative = normalized_relative_path(&self.root, &source, operation)?;
        let noted = self.expect_own_move(&relative, None);
        let trashed = self
            .discard(&source, relative_path, operation)
            .inspect_err(|_| {
                // A failed move that still took the item away keeps the
                // entries: the item is gone as expected.
                if std::fs::symlink_metadata(&source).is_ok() {
                    self.forget_own_writes(&noted);
                }
            })?;
        drop(guard);
        self.reconcile_after_change(operation, Some(std::slice::from_ref(&relative)));
        self.announce_own_change(&[&relative]);
        Ok(trashed)
    }

    /// Move the file at `relative_path` to the trash when its bytes still
    /// have `expected_revision`, else fail with `revision_conflict` and
    /// leave it. Unlike [`Self::trash_path`], it leaves the folders around
    /// it alone.
    pub fn trash_file_if_unchanged(
        &self,
        relative_path: &str,
        expected_revision: &str,
    ) -> Result<()> {
        let operation = "file_trash";
        let source = resolve_for_write(&self.root, relative_path, operation)?;
        let _changes = self.hold_changes();
        let guard = self.write_lock(operation)?;
        let bytes = read_downloaded(&source, relative_path, operation)?;
        check_revision(&bytes, expected_revision, operation)?;
        let relative = normalized_relative_path(&self.root, &source, operation)?;
        let noted = self.expect_own_move(&relative, None);
        self.discard(&source, relative_path, operation)
            .inspect_err(|_| {
                if std::fs::symlink_metadata(&source).is_ok() {
                    self.forget_own_writes(&noted);
                }
            })?;
        drop(guard);
        self.reconcile_after_change(operation, Some(std::slice::from_ref(&relative)));
        self.announce_own_change(&[&relative]);
        Ok(())
    }

    pub fn remove_empty_folder(&self, relative_path: &str) -> Result<()> {
        let path = resolve_for_write(&self.root, relative_path, "folder_remove")?;
        let _guard = self.write_lock("folder_remove")?;
        std::fs::remove_dir(path)
            .map_err(|error| CoreError::io(error, "folder_remove", Some(relative_path)))
    }
}

/// The error for a read of `relative_path` that finds no file there.
fn file_not_found(relative_path: &str, operation: &str) -> CoreError {
    let mut error = CoreError::new(
        "file_not_found",
        ErrorCategory::Filesystem,
        "The file doesn't exist",
        operation,
    );
    error.path = Some(relative_path.to_owned());
    error
}

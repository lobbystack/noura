//! Folders and ordinary files: listings, moves, trash, and local assets
//! referenced from notes.

use super::*;
use crate::ScopedEntries;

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
        let relative_path =
            resolve_markdown_target_with(source_relative_path, target, false, |part| {
                let canonical = self
                    .sync_canonical_path(part)
                    .unwrap_or_else(|| part.to_owned());
                self.sync_local_path(&canonical)
            })?;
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
        #[cfg(any(test, feature = "test-hooks"))]
        self.chat_recovery_probe
            .listings
            .fetch_add(1, Ordering::SeqCst);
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
            .map(|entry| workspace_entry(entry, &metadata))
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        entries.dedup_by(|right, left| left.relative_path == right.relative_path);
        Ok((entries, unsupported))
    }

    /// What [`Self::list_workspace_entries`] shows at `paths` and under
    /// them, and of the folders that hold them, from a walk of those paths
    /// alone. A view that listed everything once follows a change at a few
    /// paths with this. `None` when only a full listing can say: the
    /// watcher saw a change nobody reconciled yet, a path couldn't be
    /// checked, a name there has no UTF-8 form, or the index doesn't hold
    /// the Markdown files there as they are.
    pub fn list_workspace_entries_at(&self, paths: &[String]) -> Result<Option<ScopedEntries>> {
        // As in a full listing, each write of ours lands before the walk
        // and the index read or after both.
        let _changes = self.hold_changes();
        if self.needs_reconcile() {
            return Ok(None);
        }
        let ignores = self.workspace_ignores()?;
        let mut requested = paths.to_vec();
        // A folder that went with everything in it may be reported only by
        // what it held: its entry goes too.
        requested.extend(
            paths
                .iter()
                .filter_map(|path| gone_folder(&self.root, path)),
        );
        let scope = resolve_scope(&self.root, &ignores, &requested);
        let Some(scan) = list_scope(&self.root, ignores.clone(), &scope)? else {
            return Ok(None);
        };
        let metadata = self
            .index
            .lock()
            .map_err(|_| lock_error("files_list"))?
            .workspace_entry_metadata_under(&scope.paths)?;
        let unindexed = scan.entries.iter().any(|entry| {
            !entry.is_folder
                && !entry.not_downloaded
                && !metadata.contains_key(&entry.relative_path)
        });
        if unindexed || !scan.removed(metadata.keys()).is_empty() {
            return Ok(None);
        }
        let mut entries = Vec::new();
        // The folders that hold the covered paths, which a full listing
        // shows as long as they're there.
        for path in &scope.paths {
            let Some((above, _)) = path.rsplit_once('/') else {
                continue;
            };
            let mut folder = String::new();
            for name in above.split('/') {
                if !folder.is_empty() {
                    folder.push('/');
                }
                folder.push_str(name);
                let absolute = self.root.join(&folder);
                let relative = Path::new(&folder);
                let shown = std::fs::symlink_metadata(&absolute).is_ok_and(|m| m.is_dir())
                    && is_index_candidate(relative)
                    && is_visible_workspace_path(relative, true, &ignores);
                if !shown {
                    break;
                }
                // A path named by another case than the folder's own.
                if on_disk_path(&self.root, &absolute).as_deref() != Some(folder.as_str()) {
                    return Ok(None);
                }
                entries.push(WorkspaceEntry {
                    relative_path: folder.clone(),
                    name: name.to_owned(),
                    kind: WorkspaceEntryKind::Folder,
                    parse_status: None,
                    object_id: None,
                    object_type: None,
                    revision: None,
                    not_downloaded: false,
                });
            }
        }
        entries.extend(
            scan.entries
                .into_iter()
                .map(|entry| workspace_entry(entry, &metadata)),
        );
        entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        entries.dedup_by(|right, left| left.relative_path == right.relative_path);
        Ok(Some(ScopedEntries {
            covered: scope.paths,
            entries,
        }))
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
        let path = self.validated_file_path(relative_path, max_bytes)?;
        std::fs::read(&path).map_err(|error| CoreError::io(error, "file_read", Some(relative_path)))
    }

    /// Validate that `relative_path` names a downloaded regular file inside
    /// the workspace, outside reserved folders and off links, no larger than
    /// `max_bytes`, and return its path on disk.
    pub fn validated_file_path(&self, relative_path: &str, max_bytes: u64) -> Result<PathBuf> {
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
        Ok(path)
    }

    /// The text of the instructions file at `relative_path`, such as an
    /// `AGENTS.md`, for a run's prompt, or `None` when no file is there.
    /// The path must stay inside the workspace, out of the folders Noura
    /// keeps to itself and off links, at every level: a symlink fails
    /// with `symlink_escape`. A file larger than `max_bytes` fails with
    /// `file_too_large`, one that isn't UTF-8 with `not_utf8`, and one
    /// that lives only in the cloud with `file_not_downloaded`.
    pub fn read_instructions_file(
        &self,
        relative_path: &str,
        max_bytes: u64,
    ) -> Result<Option<String>> {
        let operation = "instructions_read";
        let path = resolve_for_write(&self.root, relative_path, operation)?;
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                ensure_downloaded(&path, relative_path, operation)?;
                return Ok(None);
            }
            Err(error) => return Err(CoreError::io(error, operation, Some(relative_path))),
        };
        if metadata.file_type().is_symlink() {
            return Err(CoreError::validation(
                "symlink_escape",
                "Instructions are never read through a symlink",
                operation,
            ));
        }
        if !metadata.is_file() {
            return Ok(None);
        }
        ensure_downloaded(&path, relative_path, operation)?;
        if metadata.len() > max_bytes {
            return Err(CoreError::validation(
                "file_too_large",
                "The instructions file is larger than Noura reads",
                operation,
            ));
        }
        let bytes = std::fs::read(&path)
            .map_err(|error| CoreError::io(error, operation, Some(relative_path)))?;
        String::from_utf8(bytes).map(Some).map_err(|_| {
            CoreError::validation(
                "not_utf8",
                "The instructions file isn't UTF-8 text",
                operation,
            )
        })
    }

    /// The folders in `.agents/skills`, by name, sorted. A symlink, a file
    /// and a name that isn't UTF-8 stay out; no folder means no skills.
    pub fn list_skill_folders(&self) -> Result<Vec<String>> {
        let operation = "skills_list";
        let folder = resolve_for_write(
            &self.root,
            workspace_format::skill::SKILLS_FOLDER,
            operation,
        )?;
        let entries = match std::fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(CoreError::io(error, operation, None)),
        };
        if std::fs::symlink_metadata(&folder).is_ok_and(|metadata| !metadata.is_dir()) {
            return Ok(Vec::new());
        }
        let mut names: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !name.starts_with('.'))
            .collect();
        names.sort();
        Ok(names)
    }

    /// Every file of the skill in `.agents/skills/<name>`, as its path in
    /// the skill's folder, with `/` between folders, and its bytes, in
    /// byte order of the paths. Files that operating systems leave, such
    /// as `.DS_Store`, stay out. A symlink anywhere in the folder fails
    /// with `symlink_escape`, and a skill past 500 files or 20 MiB with
    /// `skill_too_large`.
    pub fn read_skill_files(&self, name: &str) -> Result<Vec<(String, Vec<u8>)>> {
        const MAX_FILES: usize = 500;
        const MAX_BYTES: u64 = 20 * 1024 * 1024;
        let operation = "skill_read";
        if !workspace_format::skill::valid_skill_name(name) {
            return Err(CoreError::validation(
                "skill_name_invalid",
                "A skill's folder name uses lowercase letters, digits and hyphens",
                operation,
            ));
        }
        let relative = format!("{}/{name}", workspace_format::skill::SKILLS_FOLDER);
        let local_relative = self.sync_local_path(&relative);
        let root = resolve_for_write(&self.root, &local_relative, operation)?;
        let too_large = || {
            CoreError::validation(
                "skill_too_large",
                "The skill holds more files than Noura reads",
                operation,
            )
        };
        let mut files = Vec::new();
        let mut total = 0u64;
        let mut folders = vec![(root, String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            let entries = std::fs::read_dir(&folder)
                .map_err(|error| CoreError::io(error, operation, Some(&relative)))?;
            for entry in entries {
                let entry =
                    entry.map_err(|error| CoreError::io(error, operation, Some(&relative)))?;
                let kind = entry
                    .file_type()
                    .map_err(|error| CoreError::io(error, operation, Some(&relative)))?;
                let Ok(file_name) = entry.file_name().into_string() else {
                    return Err(CoreError::validation(
                        "unsupported_path",
                        "A file in the skill has a name that isn't UTF-8",
                        operation,
                    ));
                };
                let canonical_name = self
                    .sync_canonical_path(&file_name)
                    .unwrap_or_else(|| file_name.clone());
                if matches!(
                    canonical_name.as_str(),
                    ".DS_Store" | "Thumbs.db" | "desktop.ini"
                ) {
                    continue;
                }
                let path = format!("{prefix}{canonical_name}");
                if kind.is_symlink() {
                    return Err(CoreError::validation(
                        "symlink_escape",
                        "A skill never holds a symlink",
                        operation,
                    ));
                }
                if kind.is_dir() {
                    folders.push((entry.path(), format!("{path}/")));
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                ensure_downloaded(&entry.path(), &path, operation)?;
                let bytes = std::fs::read(entry.path())
                    .map_err(|error| CoreError::io(error, operation, Some(&relative)))?;
                total += bytes.len() as u64;
                files.push((path, bytes));
                if files.len() > MAX_FILES || total > MAX_BYTES {
                    return Err(too_large());
                }
            }
        }
        files.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
        Ok(files)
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
        let logged = self.log_change(relative_path, None, Some(bytes))?;
        self.expect_own_write(relative_path, Some(&markdown::revision(bytes)));
        atomic_write_checked(&self.root, Path::new(relative_path), bytes, None, OPERATION)
            .inspect_err(|_| {
                self.forget_own_write(relative_path);
                self.unlog_change(logged);
            })?;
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
        self.trash_if_unchanged(relative_path, expected_revision, "file_trash")
    }

    /// [`Self::trash_file_if_unchanged`] under `operation`, which decides
    /// the folders the path may reach.
    pub(super) fn trash_if_unchanged(
        &self,
        relative_path: &str,
        expected_revision: &str,
        operation: &str,
    ) -> Result<()> {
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
pub(super) fn file_not_found(relative_path: &str, operation: &str) -> CoreError {
    let mut error = CoreError::new(
        "file_not_found",
        ErrorCategory::Filesystem,
        "The file doesn't exist",
        operation,
    );
    error.path = Some(relative_path.to_owned());
    error
}

/// The listing's entry for `entry`, with what the index holds of the file.
fn workspace_entry(
    entry: ScannedEntry,
    metadata: &HashMap<String, crate::index::IndexedFileMetadata>,
) -> WorkspaceEntry {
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
        revision: indexed.and_then(|value| value.revision.clone()),
        relative_path: entry.relative_path,
        name: entry.name,
        kind: WorkspaceEntryKind::File,
        not_downloaded: entry.not_downloaded,
    }
}

/// The outermost folder above `path` that isn't there anymore, if one.
fn gone_folder(root: &Path, path: &str) -> Option<String> {
    let (above, _) = path.rsplit_once('/')?;
    let mut folder = String::new();
    for name in above.split('/') {
        if !folder.is_empty() {
            folder.push('/');
        }
        folder.push_str(name);
        if std::fs::symlink_metadata(root.join(&folder)).is_err() {
            return Some(folder);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn put(engine: &WorkspaceEngine, path: &str, text: &str) {
        let path = engine.root().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// After each change, the entries a walk of the changed paths finds,
    /// put in place of what the earlier listing showed there, make the
    /// listing a walk of everything makes. The watcher reports each change
    /// first, as the thread that lists does.
    #[test]
    fn a_listing_of_the_changed_paths_matches_a_full_listing() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let mut engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        // The native watcher's own reports can't mark the index stale: the
        // test hands the engine each report itself.
        engine.watched = Arc::new(AtomicBool::new(false));
        for (path, text) in [
            ("Plan.md", "# Plan\n"),
            ("scan.pdf", "%PDF-1.7\n"),
            ("Docs/Spec.md", "# Spec\n"),
            ("Docs/Photos/cat.jpg", "jpg"),
            ("Kitchen/Recipes.md", "# Recipes\n"),
        ] {
            put(&engine, path, text);
        }
        engine.reconcile().unwrap();
        let mut listing = engine.list_workspace_entries().unwrap();
        let root = engine.root().to_owned();
        let mut changed = |reported: &[&str]| {
            engine
                .process_external_changes(reported.iter().map(|path| root.join(path)).collect())
                .unwrap();
            let paths: Vec<String> = reported.iter().map(|path| (*path).to_owned()).collect();
            let scoped = engine
                .list_workspace_entries_at(&paths)
                .unwrap()
                .unwrap_or_else(|| panic!("{reported:?} listed alone"));
            listing = scoped.applied_to(&listing);
            assert_eq!(
                listing,
                engine.list_workspace_entries().unwrap(),
                "{reported:?}"
            );
        };

        // A note in new folders, reported by itself.
        put(&engine, "Garden/Beds/North.md", "# North\n");
        changed(&["Garden/Beds/North.md"]);
        // A picture, and an edit that gives a note an ID.
        put(&engine, "photo.png", "png");
        put(
            &engine,
            "Plan.md",
            &format!(
                "---\nid: {}\ntype: note\n---\n# Plan\n",
                new_object_id("note")
            ),
        );
        changed(&["photo.png", "Plan.md"]);
        // A folder that went with everything in it, reported by its files.
        std::fs::remove_dir_all(engine.root().join("Docs")).unwrap();
        changed(&["Docs/Spec.md", "Docs/Photos/cat.jpg"]);
        // A folder renamed.
        std::fs::rename(engine.root().join("Garden"), engine.root().join("Yard")).unwrap();
        changed(&["Garden", "Yard"]);
        // A note renamed with another case, reported by its old name.
        std::fs::rename(
            engine.root().join("Kitchen/Recipes.md"),
            engine.root().join("Kitchen/recipes tmp.md"),
        )
        .unwrap();
        std::fs::rename(
            engine.root().join("Kitchen/recipes tmp.md"),
            engine.root().join("Kitchen/RECIPES.md"),
        )
        .unwrap();
        changed(&["Kitchen/Recipes.md", "Kitchen/RECIPES.md"]);
        // A note iCloud takes back to the cloud.
        std::fs::rename(
            engine.root().join("Yard/Beds/North.md"),
            engine.root().join("Yard/Beds/.North.md.icloud"),
        )
        .unwrap();
        changed(&["Yard/Beds/.North.md.icloud"]);
        // Files a listing doesn't show.
        put(&engine, ".hidden/Secret.md", "# Secret\n");
        put(&engine, ".noura/notes.md", "# Kept\n");
        changed(&[".hidden/Secret.md", ".noura/notes.md"]);
        // A note deleted.
        std::fs::remove_file(engine.root().join("photo.png")).unwrap();
        changed(&["photo.png"]);
    }

    /// A Markdown file the index doesn't hold as it is, as when the watcher
    /// hasn't reported it yet, leaves the listing to a full walk, which
    /// indexes it.
    #[test]
    fn a_change_the_index_hasn_t_followed_is_left_to_a_full_listing() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let mut engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.watched = Arc::new(AtomicBool::new(false));
        put(&engine, "Plan.md", "# Plan\n");
        engine.reconcile().unwrap();
        put(&engine, "New.md", "# New\n");
        assert_eq!(
            engine
                .list_workspace_entries_at(&["New.md".to_owned()])
                .unwrap(),
            None
        );
        std::fs::remove_file(engine.root().join("Plan.md")).unwrap();
        assert_eq!(
            engine
                .list_workspace_entries_at(&["Plan.md".to_owned()])
                .unwrap(),
            None
        );
        let paths: Vec<String> = engine
            .list_workspace_entries()
            .unwrap()
            .into_iter()
            .map(|entry| entry.relative_path)
            .collect();
        assert_eq!(paths, ["New.md"]);
    }
}

//! Reconciliation keeps the index in step with the files: full walks,
//! watcher-reported paths, and the object events that follow.

use super::*;

/// Whether `bytes`, read as `parsed`, make a malformed file: frontmatter
/// that doesn't parse, or nothing but a start of the opening `---` line, as
/// in an empty file. Another app that rewrites a file in place leaves it
/// like that for a moment.
pub(super) fn reads_malformed(bytes: &[u8], parsed: &ParsedMarkdown) -> bool {
    matches!(parsed, ParsedMarkdown::Malformed { .. }) || cut_short(bytes)
}

/// How long a read that finds the file of an object cut short waits for
/// another app's in-place rewrite to finish.
const REWRITE_GRACE: std::time::Duration = std::time::Duration::from_millis(100);

/// How often that read looks again.
const REWRITE_LOOK: std::time::Duration = std::time::Duration::from_millis(5);

/// Whether `bytes` are what an in-place rewrite leaves for a moment: nothing,
/// or no more than the start of the opening `---` line.
fn cut_short(bytes: &[u8]) -> bool {
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    b"---\n".starts_with(text) || b"---\r\n".starts_with(text)
}

/// Whether `bytes` are an in-place rewrite that hasn't landed all its
/// bytes yet: nothing or the start of the opening marker, or frontmatter
/// that hasn't closed yet. Another app that writes a file in place can
/// leave any of these for a moment.
fn mid_rewrite(bytes: &[u8]) -> bool {
    if cut_short(bytes) {
        return true;
    }
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if !text.starts_with(b"---\n") && !text.starts_with(b"---\r\n") {
        return false;
    }
    let Ok(text) = std::str::from_utf8(text) else {
        return true;
    };
    let text = if text.contains("\r\n") {
        text.replace("\r\n", "\n")
    } else {
        text.to_owned()
    };
    workspace_format::frontmatter_end(&text).is_none()
}

/// Test hook: runs with a file's path when a read finds it mid-rewrite and
/// waits for another app's rewrite.
#[cfg(any(test, feature = "test-hooks"))]
pub type RewriteWaitHook = Box<dyn Fn(&Path) + Send + Sync>;

/// `bytes`, which the file at `path` held, or what it holds once another
/// app's in-place rewrite finishes. Another app that truncates a file or
/// writes it a piece at a time leaves it empty, cut short, or with its
/// frontmatter unclosed for a moment, so a read that finds the file of an
/// object like that reads it again for up to 100 ms. A file that stays
/// mid-rewrite counts as read. Each time the file is found mid-rewrite
/// again, `found` runs: the test hook lands another app's write. The file
/// is read again before sleeping, since the bytes may land as soon as the
/// hook runs.
fn after_rewrite(path: &Path, mut bytes: Vec<u8>, mut found: impl FnMut(&Path)) -> Vec<u8> {
    let until = std::time::Instant::now() + REWRITE_GRACE;
    loop {
        if !mid_rewrite(&bytes) {
            return bytes;
        }
        found(path);
        match std::fs::read(path) {
            Ok(again) => bytes = again,
            Err(_) => return bytes,
        }
        if !mid_rewrite(&bytes) {
            return bytes;
        }
        if std::time::Instant::now() >= until {
            return bytes;
        }
        std::thread::sleep(REWRITE_LOOK);
        match std::fs::read(path) {
            Ok(again) => bytes = again,
            Err(_) => return bytes,
        }
    }
}

/// Whether `relative` is `.agents`, `.agents/skills` or a path inside it,
/// where sync carries the skills' files.
fn in_skills_tree(relative: &str) -> bool {
    let folder = workspace_format::skill::SKILLS_FOLDER;
    relative == ".agents"
        || relative == folder
        || relative
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The files sync carries in the folder at `path`, whose workspace path is
/// `relative`, with their paths on disk. Links aren't followed.
fn skill_files_under(path: &Path, relative: &str) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut folders = vec![(relative.to_owned(), path.to_owned())];
    while let Some((folder, path)) = folders.pop() {
        for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let inside = format!("{folder}/{name}");
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push((inside, entry.path())),
                Ok(kind)
                    if kind.is_file() && workspace_format::skill::is_synced_skill_file(&inside) =>
                {
                    found.push((inside, entry.path()));
                }
                _ => {}
            }
        }
    }
    found
}

/// More object changes than this in one reconciliation go out as a single
/// `objects:changed` event, so bulk edits cannot flood the event channel.
pub(super) const OBJECT_EVENT_BATCH_LIMIT: usize = 32;

/// Counts the polls of the native watcher, so a test can wait for one
/// that starts after it changed the watcher.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Default)]
pub(super) struct WatchPolls {
    started: AtomicU64,
    /// The highest number of a poll that finished. Polls are numbered from
    /// 1 as they start.
    finished: Arc<AtomicU64>,
}

#[cfg(any(test, feature = "test-hooks"))]
impl WatchPolls {
    /// Number a poll that starts now. It counts as finished when the
    /// returned guard drops, whether or not it succeeded.
    fn start(&self) -> impl Drop {
        struct Finish(Arc<AtomicU64>, u64);
        impl Drop for Finish {
            fn drop(&mut self) {
                self.0.fetch_max(self.1, Ordering::SeqCst);
            }
        }
        let number = self.started.fetch_add(1, Ordering::SeqCst) + 1;
        Finish(self.finished.clone(), number)
    }

    fn wait_for_next(&self, timeout: std::time::Duration) -> bool {
        let before = self.started.load(Ordering::SeqCst);
        let deadline = std::time::Instant::now() + timeout;
        while self.finished.load(Ordering::SeqCst) <= before {
            if std::time::Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        true
    }
}

impl WorkspaceEngine {
    /// [`after_rewrite`], with the test hook.
    pub(super) fn after_rewrite(&self, path: &Path, bytes: Vec<u8>) -> Vec<u8> {
        if !mid_rewrite(&bytes) {
            return bytes;
        }
        #[cfg(any(test, feature = "test-hooks"))]
        let found = |path: &Path| {
            if let Ok(hook) = self.rewrite_wait_hook.lock()
                && let Some(hook) = hook.as_ref()
            {
                hook(path);
            }
        };
        #[cfg(not(any(test, feature = "test-hooks")))]
        let found = |_: &Path| {};
        after_rewrite(path, bytes, found)
    }

    /// Test hook: run `hook` with a file's path whenever a read that waits
    /// finds the file mid-rewrite, as that app's write would land.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn set_rewrite_wait_hook(&self, hook: Option<RewriteWaitHook>) {
        if let Ok(mut slot) = self.rewrite_wait_hook.lock() {
            *slot = hook;
        }
    }

    pub fn rebuild_index(&self) -> Result<()> {
        // A write that lands mid-rebuild would update the index this
        // replaces and be lost.
        let _changes = self.hold_changes();
        self.emit(
            "workspace:rebuilding",
            EventSource::Application,
            serde_json::json!({}),
        );
        // A rebuild that stopped midway may have left a partial database
        // and its journal behind.
        let next = self.index_path.with_extension("sqlite.next");
        super::remove_index_files(&next, "index_rebuild")?;
        let mut replacement = IndexStore::open(&next)?;
        let malformed = scan_into(&self.root, &self.current_ignore(), &mut replacement)?;
        // Copy the new index into the live database rather than renaming
        // it into place, so connections other processes hold stay valid
        // (`IndexStore::replace_with`). Until the copy commits, `.next`
        // marks the rebuild unfinished and the next open runs it again.
        let mut index = self.index.lock().map_err(|_| lock_error("index_rebuild"))?;
        // A new store, so caches keyed on the store see the change.
        *index = IndexStore::replace_with(&self.index_path, &replacement)?;
        self.drop_kept_listing();
        // The new index read every file, so it remembers only the files
        // it found malformed, under its lock as every index change does.
        self.keep_malformed_objects(&malformed)?;
        drop(index);
        drop(replacement);
        let _ = super::remove_index_files(&next, "index_rebuild");
        // Older versions renamed the index aside here and may have left it.
        let previous = self.index_path.with_extension("sqlite.previous");
        let _ = super::remove_index_files(&previous, "index_rebuild");
        self.emit(
            "workspace:ready",
            EventSource::Application,
            serde_json::json!({ "rebuilt": true }),
        );
        Ok(())
    }

    /// Walk the whole workspace and bring the index in line with the files.
    pub fn reconcile(&self) -> Result<()> {
        self.reconcile_forced_with_source(&HashSet::new(), EventSource::Reconciliation)?;
        self.follow_moved_links();
        Ok(())
    }

    /// Take in what other apps did to the files at `paths`, which the index
    /// holds, before the watcher reports it. A file nobody changed costs one
    /// look at its metadata. Only one that's gone costs a look through the
    /// folders, for where another app moved it.
    pub fn look_at(&self, paths: &[String]) -> Result<()> {
        // A write of ours finishes first, so it never reads as another app's.
        let _changes = self.hold_changes();
        let indexed = self
            .index
            .lock()
            .map_err(|_| lock_error("workspace_look"))?
            .file_metadata_under(paths)?;
        let changed: Vec<PathBuf> = paths
            .iter()
            .filter(|path| {
                let now = std::fs::symlink_metadata(self.root.join(path)).ok();
                indexed.get(*path) != now.as_ref().map(file_stamp).as_ref()
            })
            .map(|path| self.root.join(path))
            .collect();
        if !changed.is_empty() {
            self.process_external_changes(changed)?;
        }
        Ok(())
    }

    /// Whether the native watcher reports changes. When it doesn't, callers
    /// must rescan the workspace to see changes other apps make.
    pub fn is_watching(&self) -> bool {
        self.watcher.is_available()
    }

    /// Test hook: make the native watcher fail from now on.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn force_watch_fault(&self, fault: crate::WatchFault) {
        self.watcher.force_fault(fault);
    }

    /// Test hook: deliver one native watcher event naming `paths`, which
    /// may lie anywhere, as the platform would.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn inject_watch_event(&self, paths: Vec<PathBuf>) {
        self.watcher.inject(paths);
    }

    /// Test hook: [`Self::inject_watch_event`], also marking the index
    /// stale at once unless the paths are this engine's own writes, as the
    /// platform's events do when they arrive.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn report_watch_event(&self, paths: Vec<PathBuf>) {
        self.watcher.report(paths);
    }

    /// Test hook: deliver one native watcher event that asks for a full
    /// rescan, as the platform would.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn inject_watch_rescan_request(&self) {
        self.watcher.inject_rescan_request();
    }

    /// Bring the index in line after a file change this app made and
    /// finished durably: at `paths` and under them, or everywhere for
    /// `None`. The events read as the app's own changes. The files are
    /// canonical, so an index that can't follow doesn't fail the change:
    /// the index is marked stale and the next read walks the workspace
    /// again.
    pub(super) fn reconcile_after_change(&self, operation: &str, paths: Option<&[String]>) {
        let reconciled = match paths {
            Some(paths) => self
                .reconcile_scope(
                    paths,
                    &paths.iter().cloned().collect(),
                    EventSource::Application,
                )
                .map(|_| ()),
            None => self.reconcile_forced_with_source(&HashSet::new(), EventSource::Application),
        };
        if let Err(error) = reconciled {
            tracing::warn!(
                code = %error.code,
                operation,
                "the index couldn't follow a file change; it will catch up on the next read"
            );
            self.dirty.store(true, Ordering::SeqCst);
            self.emit(
                "workspace:index-stale",
                EventSource::Application,
                serde_json::json!({ "repairScheduled": true }),
            );
        }
    }

    /// Whether a read must walk the workspace before trusting the index:
    /// the watcher is down, or it saw a change nobody reconciled yet.
    pub(super) fn needs_reconcile(&self) -> bool {
        self.watcher.is_down()
            || self.dirty.load(Ordering::SeqCst)
            || self.watched.load(Ordering::SeqCst)
    }

    /// Reconcile only when the watcher reported a change since the last
    /// walk, or a chat change a crash or a failed write cut off completes
    /// here and leaves files the index never recorded. Reads use this;
    /// mutations that move files walk unconditionally.
    ///
    /// A walk clears the stale mark when it starts and sets it again when
    /// the index refuses its changes, so the mark reads clean while a walk
    /// on another thread is still under way. Waiting for the change gate
    /// first means the read sees the mark as that walk left it.
    pub(super) fn reconcile_if_needed(&self) -> Result<()> {
        let _changes = self.hold_changes();
        self.reindex_stale_records();
        if !self.needs_reconcile() {
            self.recover_pending_chat_mutations()?;
        }
        if self.needs_reconcile() {
            self.reconcile()
        } else {
            Ok(())
        }
    }

    pub(crate) fn reconcile_forced_with_source(
        &self,
        forced: &HashSet<String>,
        source: EventSource,
    ) -> Result<()> {
        // Held until the walk is kept, so no other listing lands between.
        let _changes = self.hold_changes();
        let scan = self.reconcile_walk(forced, source, true)?;
        self.keep_walk(scan);
        Ok(())
    }

    /// One walk that updates the index, records what could not be read, and
    /// optionally lists every visible entry for the file browser.
    pub(super) fn reconcile_walk(
        &self,
        forced: &HashSet<String>,
        source: EventSource,
        list_entries: bool,
    ) -> Result<WorkspaceScan> {
        // A write of ours never lands mid-walk, so the walk can't index it
        // as another app's.
        let _changes = self.hold_changes();
        self.work.walks.fetch_add(1, Ordering::Relaxed);
        self.recover_pending_chat_mutations()?;
        self.listing_walk_starts();
        // Clear before walking: a change that lands mid-walk marks it again.
        // Reads wait for the walk only when it found a mark to clear.
        let catching_up = self.catch_up();
        let dirty = self.dirty.swap(false, Ordering::SeqCst);
        let watched = self.watched.swap(false, Ordering::SeqCst);
        let _catching_up = (dirty || watched).then_some(catching_up);
        let metadata = self
            .index
            .lock()
            .map_err(|_| lock_error("workspace_reconcile"))?
            .file_metadata()?;
        let mut scan = scan_workspace(
            &self.root,
            &self.current_ignore(),
            Some((&metadata, forced)),
            list_entries,
        )?;
        let removed = scan.removed(metadata.keys());
        self.store_scan_state(&scan);
        self.drop_touched(&mut scan, &metadata, forced);
        let changed = std::mem::take(&mut scan.changed);
        let changed_files = std::mem::take(&mut scan.changed_files);
        scan.touched = changed
            .iter()
            .map(|(path, ..)| path.clone())
            .chain(changed_files.iter().map(|(path, ..)| path.clone()))
            .chain(removed.iter().cloned())
            .collect();
        if let Err(error) = self.apply_index_changes(changed, changed_files, removed, source) {
            self.dirty.store(true, Ordering::SeqCst);
            return Err(error);
        }
        Ok(scan)
    }

    fn store_scan_state(&self, scan: &WorkspaceScan) {
        if let Ok(mut state) = self.scan_state.lock() {
            state.diagnostics = scan.diagnostics.clone();
            state.not_downloaded = scan.not_downloaded.clone();
        }
    }

    /// Walk only `paths`, each a file or a folder with everything in it,
    /// and update the index rows at and under them, as a full walk would.
    /// The files at `forced` are read again even when their size and time
    /// look unchanged. Returns the Markdown paths whose rows changed.
    pub(super) fn reconcile_scope(
        &self,
        paths: &[String],
        forced: &HashSet<String>,
        source: EventSource,
    ) -> Result<Vec<String>> {
        // As in a full walk, a write of ours never lands mid-walk.
        let _changes = self.hold_changes();
        self.recover_pending_chat_mutations()?;
        let ignores = self.workspace_ignores()?;
        let mut requested = paths.to_vec();
        let mut searched = source != EventSource::External;
        let (scope, metadata, mut scan) = loop {
            let scope = resolve_scope(&self.root, &ignores, &requested);
            let metadata = self
                .index
                .lock()
                .map_err(|_| lock_error("workspace_reconcile"))?
                .file_metadata_under(&scope.paths)?;
            let scan = scan_scope(&self.root, ignores.clone(), &scope, (&metadata, forced));
            // A file another app moved may be reported at its new path
            // before its old one. The index still holds its ID at the old
            // path, so check that path too, or the ID would show twice.
            let ids = scan
                .changed
                .iter()
                .filter_map(|(_, _, _, parsed)| match parsed {
                    ParsedMarkdown::Managed(object) => Some(object.id.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            let covered = |path: &str| {
                scope.paths.iter().any(|covered| {
                    path.strip_prefix(covered.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                })
            };
            let elsewhere = self
                .index
                .lock()
                .map_err(|_| lock_error("workspace_reconcile"))?
                .paths_of_ids(&ids)?
                .into_iter()
                .filter(|path| !covered(path))
                .collect::<Vec<_>>();
            // A file another app took from its path may have gone to one no
            // report names yet. Find it now, so it never leaves the index
            // on the way.
            if !searched && !scan.removed(metadata.keys()).is_empty() {
                searched = true;
                let new = self.unindexed_files()?;
                requested.extend(elsewhere);
                requested.extend(new);
                continue;
            }
            // Each pass covers more paths, so this ends.
            if elsewhere.is_empty() {
                break (scope, metadata, scan);
            }
            requested.extend(elsewhere);
        };
        let removed = scan.removed(metadata.keys());
        self.merge_scan_state(&scope.paths, &scan);
        self.drop_touched(&mut scan, &metadata, forced);
        let changed = std::mem::take(&mut scan.changed);
        let changed_files = std::mem::take(&mut scan.changed_files);
        let touched = changed
            .iter()
            .map(|(path, ..)| path.clone())
            .chain(changed_files.iter().map(|(path, ..)| path.clone()))
            .chain(removed.iter().cloned())
            .collect();
        if let Err(error) = self.apply_index_changes(changed, changed_files, removed, source) {
            self.dirty.store(true, Ordering::SeqCst);
            return Err(error);
        }
        Ok(touched)
    }

    /// Take out of `scan` the files that hold what the index read, where
    /// something changed only their metadata, as iCloud does once it has a
    /// file. Their new stamps are kept, and nobody hears of a change. One
    /// the index couldn't compare stays, as a change.
    fn drop_touched(
        &self,
        scan: &mut WorkspaceScan,
        indexed: &HashMap<String, FileStamp>,
        forced: &HashSet<String>,
    ) {
        let touched = |path: &str, stamp: &FileStamp| {
            indexed
                .get(path)
                .filter(|indexed| !forced.contains(path) && indexed.may_be_untouched(stamp))
        };
        scan.changed.retain(|(path, bytes, stamp, _)| {
            touched(path, stamp).is_none()
                || !self.keeps_revision(path, bytes, *stamp).unwrap_or(false)
        });
        scan.changed_files.retain(|(path, stamp)| {
            // Only an index from an older version holds no inode.
            let unknown = touched(path, stamp)
                .is_some_and(|indexed| indexed.inode == 0 && indexed.changed == 0);
            !unknown
                || self
                    .index
                    .lock()
                    .map_err(|_| lock_error("workspace_reconcile"))
                    .and_then(|index| index.restamp(path, *stamp))
                    .is_err()
        });
    }

    /// Whether `bytes`, which the Markdown file at `path` holds, are what
    /// the index read. `stamp`, which the file has now, is kept then.
    pub(super) fn keeps_revision(
        &self,
        path: &str,
        bytes: &[u8],
        stamp: FileStamp,
    ) -> Result<bool> {
        let index = self
            .index
            .lock()
            .map_err(|_| lock_error("workspace_reconcile"))?;
        if index.revision_at(path)? != Some(markdown::revision(bytes)) {
            return Ok(false);
        }
        index.restamp(path, stamp)?;
        Ok(true)
    }

    /// The files on this disk the index doesn't hold. This looks at each
    /// folder and reads no file.
    fn unindexed_files(&self) -> Result<Vec<String>> {
        let scan = scan_workspace(&self.root, &self.current_ignore(), None, true)?;
        let indexed = self
            .index
            .lock()
            .map_err(|_| lock_error("workspace_reconcile"))?
            .file_metadata()?;
        Ok(scan
            .entries
            .into_iter()
            .filter(|entry| entry.stamp.is_some() && !indexed.contains_key(&entry.relative_path))
            .map(|entry| entry.relative_path)
            .collect())
    }

    /// Replace what the walks found at and under `paths` with what `scan`
    /// found there.
    fn merge_scan_state(&self, paths: &[String], scan: &WorkspaceScan) {
        let within = |path: &str| {
            paths.iter().any(|covered| {
                path.strip_prefix(covered.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };
        if let Ok(mut state) = self.scan_state.lock() {
            state
                .diagnostics
                .retain(|diagnostic| !diagnostic.relative_path.as_deref().is_some_and(within));
            state.diagnostics.extend(scan.diagnostics.iter().cloned());
            state.not_downloaded.retain(|path| !within(path));
            state
                .not_downloaded
                .extend(scan.not_downloaded.iter().cloned());
        }
    }

    /// Re-read specific files and update only their index rows.
    /// A missing file counts as removed unless iCloud still holds it.
    pub(super) fn reconcile_paths(&self, paths: &[String], source: EventSource) -> Result<()> {
        let _changes = self.hold_changes();
        let mut changed = Vec::new();
        let mut changed_files = Vec::new();
        let mut removed = Vec::new();
        for relative in paths {
            let path = self.root.join(relative);
            match std::fs::symlink_metadata(&path) {
                Ok(metadata) if metadata.is_file() => {
                    if is_dataless(&metadata) {
                        continue;
                    }
                    if !is_markdown_path(relative) {
                        changed_files.push((relative.clone(), file_stamp(&metadata)));
                        continue;
                    }
                    match std::fs::read(&path) {
                        Ok(bytes) => {
                            let parsed = markdown::parse_markdown(relative, &bytes);
                            changed.push((relative.clone(), bytes, file_stamp(&metadata), parsed));
                        }
                        Err(error) => {
                            tracing::warn!(path = ?relative, %error, "a Markdown file could not be read");
                        }
                    }
                }
                Ok(_) => removed.push(relative.clone()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    if !icloud_placeholder(&path).exists() {
                        removed.push(relative.clone());
                    }
                }
                Err(error) => {
                    tracing::warn!(path = ?relative, %error, "a workspace file could not be inspected");
                }
            }
        }
        self.apply_index_changes(changed, changed_files, removed, source)
    }

    /// Write scanned changes into the index and announce the objects whose
    /// identity, location, or revision changed. Only the touched stable IDs
    /// are compared, so a small change costs the same in a large workspace.
    pub(super) fn apply_index_changes(
        &self,
        changed: Vec<MarkdownIndexEntry>,
        changed_files: Vec<OtherFileIndexEntry>,
        removed: Vec<String>,
        source: EventSource,
    ) -> Result<()> {
        // A run record the index refused to follow catches up on its own
        // (see `reindex_stale_records`), so a walk that meets it, as a
        // watcher's report of its folder starts, doesn't fail for it.
        let stale_records = self.stale_record_paths();
        let mut changed = changed;
        self.wait_out_rewrites(&mut changed)?;
        if !stale_records.is_empty() {
            changed.retain(|(path, ..)| !stale_records.contains(path));
        }
        if changed.is_empty() && changed_files.is_empty() && removed.is_empty() {
            return Ok(());
        }
        let mut index = self
            .index
            .lock()
            .map_err(|_| lock_error("workspace_reconcile"))?;
        let touched = changed
            .iter()
            .map(|(path, ..)| path.clone())
            .chain(changed_files.iter().map(|(path, ..)| path.clone()))
            .chain(removed.iter().cloned())
            .collect::<Vec<_>>();
        let mut ids = index.stable_ids_at_paths(&touched)?;
        ids.extend(changed.iter().filter_map(|(_, _, _, parsed)| match parsed {
            ParsedMarkdown::Managed(object) => Some(object.id.clone()),
            _ => None,
        }));
        let before = index.object_heads(&ids)?;
        index.reconcile_files(&changed, &changed_files, &removed)?;
        let after = index.object_heads(&ids)?;
        // Under the index lock, so the files remembered change in the
        // order the index does: `read_canonical_file` updates the index
        // outside the change gate.
        self.note_malformed_objects(&before, &after, &changed, &removed)?;
        drop(index);
        // Sync brings the rewrites the device that moved the file made, so
        // only this device's moves and other apps' move links here.
        if source != EventSource::Sync {
            self.note_moved_links(after.iter().filter_map(|(id, head)| {
                let previous = before.get(id)?;
                (previous.relative_path != head.relative_path)
                    .then(|| (previous.relative_path.clone(), head.relative_path.clone()))
            }));
        }
        self.emit_object_changes(&before, &after, source);
        self.emit(
            "search:index-updated",
            source,
            serde_json::json!({ "paths": touched }),
        );
        Ok(())
    }

    /// Read again each file in `changed` that came out mid-rewrite where
    /// the index holds an object, in case another app is rewriting it in
    /// place, so the object doesn't leave the index for that moment. A file
    /// that stays mid-rewrite counts as read.
    fn wait_out_rewrites(&self, changed: &mut [MarkdownIndexEntry]) -> Result<()> {
        let mid: Vec<String> = changed
            .iter()
            .filter(|(_, bytes, ..)| mid_rewrite(bytes))
            .map(|(relative, ..)| relative.clone())
            .collect();
        if mid.is_empty() {
            return Ok(());
        }
        let held = {
            let index = self
                .index
                .lock()
                .map_err(|_| lock_error("workspace_reconcile"))?;
            let mut held = HashSet::new();
            for relative in mid {
                if !index
                    .stable_ids_at_paths(std::slice::from_ref(&relative))?
                    .is_empty()
                {
                    held.insert(relative);
                }
            }
            held
        };
        for (relative, bytes, stamp, parsed) in changed.iter_mut() {
            if !held.contains(relative.as_str()) {
                continue;
            }
            let path = self.root.join(relative.as_str());
            let settled = self.after_rewrite(&path, std::mem::take(bytes));
            *parsed = markdown::parse_markdown(relative, &settled);
            if let Ok(metadata) = std::fs::symlink_metadata(&path) {
                *stamp = file_stamp(&metadata);
            }
            *bytes = settled;
        }
        Ok(())
    }

    /// Remember each file whose object just left the index because the
    /// index found the file malformed, and forget a file once a read finds
    /// it well formed or gone.
    fn note_malformed_objects(
        &self,
        before: &HashMap<String, crate::index::ObjectHead>,
        after: &HashMap<String, crate::index::ObjectHead>,
        changed: &[MarkdownIndexEntry],
        removed: &[String],
    ) -> Result<()> {
        let mut remembered = self
            .malformed_objects
            .lock()
            .map_err(|_| lock_error("workspace_reconcile"))?;
        let mut malformed = HashSet::new();
        for (path, bytes, _, parsed) in changed {
            if reads_malformed(bytes, parsed) {
                malformed.insert(path.as_str());
            } else {
                remembered.remove(path);
            }
        }
        for path in removed {
            remembered.remove(path);
        }
        for (id, head) in before {
            if !after.contains_key(id) && malformed.contains(head.relative_path.as_str()) {
                remembered.insert(head.relative_path.clone(), head.object_type.clone());
            }
        }
        Ok(())
    }

    /// After a rebuild that found the files in `malformed` malformed,
    /// forget every other file: the rebuild read it well formed, or it's
    /// gone.
    pub(super) fn keep_malformed_objects(&self, malformed: &HashSet<String>) -> Result<()> {
        self.malformed_objects
            .lock()
            .map_err(|_| lock_error("index_rebuild"))?
            .retain(|path, _| malformed.contains(path));
        Ok(())
    }

    /// The files of `object_type` objects that the index last found
    /// malformed.
    pub(super) fn malformed_object_files(&self, object_type: &str) -> Result<Vec<String>> {
        let remembered = self
            .malformed_objects
            .lock()
            .map_err(|_| lock_error(LIST_OPERATION))?;
        let mut paths: Vec<String> = remembered
            .iter()
            .filter(|(_, kind)| *kind == object_type)
            .map(|(path, _)| path.clone())
            .collect();
        paths.sort();
        Ok(paths)
    }

    /// Wait up to `wait` for the native watcher and reconcile what it
    /// reports. Returns the workspace paths another app changed.
    pub fn poll_external_changes(&self, wait: std::time::Duration) -> Result<Vec<String>> {
        self.poll_watcher(wait).map(|poll| poll.changed)
    }

    /// [`Self::poll_external_changes`], also saying whether the watcher
    /// lost events and a full rescan ran instead.
    pub fn poll_watcher(&self, wait: std::time::Duration) -> Result<WatchPoll> {
        #[cfg(any(test, feature = "test-hooks"))]
        let _poll = self.watch_polls.start();
        self.drain_and_apply_watcher(wait)
    }

    /// Test hook: wait until a poll of the native watcher that starts
    /// after this call finishes, so everything the watcher queued before
    /// the call is applied. Returns false when none finishes within
    /// `timeout`, as when nothing polls the watcher.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn wait_for_watch_poll(&self, timeout: std::time::Duration) -> bool {
        self.watch_polls.wait_for_next(timeout)
    }

    fn drain_and_apply_watcher(&self, wait: std::time::Duration) -> Result<WatchPoll> {
        let mut paths = self.watcher.drain_coalesced(wait)?;
        // Our writes finish before these reports are checked against the
        // journal, so a write caught between its journal entry and its
        // disk change never reads as another app's.
        let _changes = self.hold_changes();
        let catching_up = self.catch_up();
        // A read waits for the change gate before it trusts the marks, so
        // it never finds this one cleared before the reports behind it are
        // applied. The reports queued since the drain above come along.
        let watched = self.watched.swap(false, Ordering::SeqCst);
        let _catching_up = watched.then_some(catching_up);
        let applied = self.watcher.drain_queued().and_then(|queued| {
            paths.extend(queued);
            paths.sort();
            paths.dedup();
            self.apply_watcher_paths(paths)
        });
        if applied.is_err() {
            self.watched.store(true, Ordering::SeqCst);
        }
        applied
    }

    /// Apply the paths one poll took from the watcher. The caller holds
    /// the change gate.
    fn apply_watcher_paths(&self, paths: Vec<PathBuf>) -> Result<WatchPoll> {
        if self.watcher.take_overflow() {
            return Ok(WatchPoll {
                changed: self.walk_lost_events()?,
                rescanned: true,
            });
        }
        Ok(WatchPoll {
            changed: self.process_external_changes(paths)?,
            rescanned: false,
        })
    }

    /// Events were lost, so nobody can name every changed path: walk
    /// everything. The caller holds the change gate. Returns the paths whose
    /// index rows changed.
    pub(super) fn walk_lost_events(&self) -> Result<Vec<String>> {
        self.sync_external_manifest(&[self.root.join(WORKSPACE_MANIFEST_PATH)])?;
        let mut scan = self.reconcile_walk(&HashSet::new(), EventSource::External, true)?;
        let touched = std::mem::take(&mut scan.touched);
        self.keep_walk(scan);
        // A burst of our own writes is the usual reason events are lost.
        // A walk that finds nothing new then announces nothing, or those
        // writes would read as another app's. The journal stays, for
        // the reports of them that arrive after the walk.
        if !touched.is_empty() {
            self.emit(
                "file:changed",
                EventSource::External,
                serde_json::json!({ "paths": touched, "rescanned": true }),
            );
        }
        self.follow_moved_links();
        Ok(touched)
    }

    pub(super) fn process_external_changes(&self, paths: Vec<PathBuf>) -> Result<Vec<String>> {
        // The manifest sits outside the indexed workspace (it is never a
        // workspace object), so watcher events for `.noura/workspace.yaml` are
        // reconciled directly against the in-memory snapshot instead of
        // `file:changed`. This must run before the ignore set is compiled:
        // an external edit to `ignore` scopes the very scan below.
        self.sync_external_manifest(&paths)?;
        let ignores = self.workspace_ignores()?;
        // Every reported path the index could hold, ours included: the
        // journal decides who made a change, and the index follows the
        // files either way.
        let mut reported = Vec::new();
        let mut external = Vec::new();
        // A name with no UTF-8 form can't be indexed or reported by path. The
        // walk below records it as a problem and handles the rest.
        let mut unrepresentable = false;
        // Plugins' workspace settings sit under `.noura`, outside the index,
        // and only their own report tells the app another app changed one.
        let mut settings = Vec::new();
        let mut journal = self
            .self_writes
            .lock()
            .map_err(|_| lock_error("watcher_poll"))?;
        let now = std::time::Instant::now();
        for path in paths {
            let Ok(relative) = path.strip_prefix(&self.root) else {
                continue;
            };
            if relative.as_os_str().is_empty() {
                // The watcher can report the workspace root itself, which is not
                // an object and must never surface as an external change.
                continue;
            }
            if let Some(relative) = relative
                .to_str()
                .map(|value| value.replace('\\', "/"))
                .filter(|value| {
                    workspace_format::is_in_plugin_settings_folder(value)
                        || workspace_format::grants::is_consent_file(value)
                })
            {
                if !journal.reported(&relative, &path, now) {
                    settings.push(relative);
                }
                continue;
            }
            // A watcher that reports a new folder watches it only from then
            // on, so a file written into the settings folder as it appeared
            // may go unreported: every file in it counts as changed.
            if relative == Path::new(workspace_format::PLUGIN_SETTINGS_FOLDER) {
                for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                    let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    let inside = format!("{}/{name}", workspace_format::PLUGIN_SETTINGS_FOLDER);
                    if workspace_format::is_in_plugin_settings_folder(&inside)
                        && !journal.reported(&inside, &entry.path(), now)
                    {
                        settings.push(inside);
                    }
                }
                continue;
            }
            // The same holds for an Orb's or a run's new folder of consent
            // records, and for the folders that hold them.
            if let Some(folder) = relative
                .to_str()
                .map(|value| value.replace('\\', "/"))
                .filter(|value| workspace_format::grants::is_consent_folder(value))
            {
                let mut folders = vec![(folder, path.clone())];
                while let Some((folder, path)) = folders.pop() {
                    for entry in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                            continue;
                        };
                        let inside = format!("{folder}/{name}");
                        if workspace_format::grants::is_consent_folder(&inside) {
                            folders.push((inside, entry.path()));
                        } else if workspace_format::grants::is_consent_file(&inside)
                            && !journal.reported(&inside, &entry.path(), now)
                        {
                            settings.push(inside);
                        }
                    }
                }
                continue;
            }
            // Sync carries the skills in `.agents/skills`, outside the index
            // too. A new folder there counts as every file in it changed,
            // and a path that's gone may be a folder whose files went too.
            if let Some(value) = relative
                .to_str()
                .map(|value| value.replace('\\', "/"))
                .filter(|value| in_skills_tree(value))
            {
                if path.is_dir() {
                    for (inside, file) in skill_files_under(&path, &value) {
                        if !journal.reported(&inside, &file, now) {
                            settings.push(inside);
                        }
                    }
                } else if (workspace_format::skill::is_synced_skill_file(&value)
                    || std::fs::symlink_metadata(&path).is_err())
                    && !journal.reported(&value, &path, now)
                {
                    settings.push(value);
                }
                continue;
            }
            // Dot paths (.DS_Store, .obsidian/workspace.json, editor swap
            // files) are not workspace content; only iCloud placeholders for
            // Markdown files matter.
            if !is_index_candidate(relative)
                || !is_visible_workspace_path(relative, path.is_dir(), &ignores)
            {
                continue;
            }
            let Some(relative) = relative.to_str().map(|value| value.replace('\\', "/")) else {
                unrepresentable = true;
                continue;
            };
            // A report of a path that still shows our recent write is our
            // own. One that went online-only meanwhile is outside, and
            // the check never reads it.
            reported.push(relative.clone());
            if journal.reported(&relative, &path, now) {
                continue;
            }
            external.push(relative);
        }
        drop(journal);
        settings.sort();
        settings.dedup();
        if !settings.is_empty() {
            self.emit(
                "file:changed",
                EventSource::External,
                serde_json::json!({ "paths": settings }),
            );
        }
        external.sort();
        external.dedup();
        if unrepresentable {
            // Only a walk can find and report a name Noura can't represent.
            self.reconcile_forced_with_source(
                &external.iter().cloned().collect(),
                EventSource::External,
            )?;
        } else if !reported.is_empty() {
            reported.sort();
            reported.dedup();
            let touched = self.reconcile_scope(
                &reported,
                &external.iter().cloned().collect(),
                EventSource::External,
            )?;
            // Where a file that left a reported path went.
            let inside_reported = |path: &str| {
                reported.iter().any(|reported| {
                    path.strip_prefix(reported.as_str())
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
                })
            };
            external.extend(touched.into_iter().filter(|path| !inside_reported(path)));
            external.sort();
            external.dedup();
        }
        if !external.is_empty() || unrepresentable {
            self.emit(
                "file:changed",
                EventSource::External,
                serde_json::json!({ "paths": external }),
            );
            self.follow_moved_links();
        }
        Ok(external)
    }

    /// Announce object changes found by reconciliation. A handful go out as
    /// individual `object:*` events; a bulk change (a sync pull, a git
    /// checkout, a first index) goes out as one `objects:changed` event whose
    /// `changes` list carries the same payloads plus their `event` type.
    fn emit_object_changes(
        &self,
        before: &HashMap<String, crate::index::ObjectHead>,
        after: &HashMap<String, crate::index::ObjectHead>,
        source: EventSource,
    ) {
        let mut changes = Vec::new();
        for (id, head) in after {
            match before.get(id) {
                None => changes.push(("object:created", head, None)),
                Some(previous) if previous.relative_path != head.relative_path => {
                    changes.push(("object:moved", head, Some(previous.relative_path.as_str())))
                }
                Some(previous) if previous.revision != head.revision => {
                    changes.push(("object:updated", head, None));
                }
                Some(_) => {}
            }
        }
        for (id, head) in before {
            if !after.contains_key(id) {
                changes.push(("object:deleted", head, None));
            }
        }
        changes.sort_by(|left, right| left.1.id.cmp(&right.1.id));
        let payload = |head: &crate::index::ObjectHead, previous_path: Option<&str>| {
            serde_json::json!({
                "id": head.id,
                "type": head.object_type,
                "path": head.relative_path,
                "previousPath": previous_path,
                "revision": head.revision,
            })
        };
        if changes.len() <= OBJECT_EVENT_BATCH_LIMIT {
            for (event_type, head, previous_path) in changes {
                self.emit(event_type, source, payload(head, previous_path));
            }
            return;
        }
        let changes = changes
            .into_iter()
            .map(|(event_type, head, previous_path)| {
                let mut value = payload(head, previous_path);
                value["event"] = serde_json::Value::String(event_type.into());
                value
            })
            .collect::<Vec<_>>();
        self.emit(
            "objects:changed",
            source,
            serde_json::json!({ "changes": changes }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn invalid_ignore_pattern_keeps_library_text_out_of_the_message() {
        let workspace = tempdir().unwrap();
        let error =
            compile_workspace_ignores(workspace.path(), &["notes/{a,b".into()]).unwrap_err();
        assert_eq!(error.code, "invalid_ignore_pattern");
        assert_eq!(error.message, "A workspace ignore pattern is invalid");
        assert_eq!(
            error.details,
            Some(serde_json::json!({ "pattern": "notes/{a,b" }))
        );
    }

    #[test]
    fn scanner_uses_manifest_ignore_instead_of_gitignore() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        drop(engine);
        let manifest_path = workspace.path().join(WORKSPACE_MANIFEST_PATH);
        let manifest = std::fs::read_to_string(&manifest_path)
            .unwrap()
            .replace("ignore: []", "ignore:\n- ignored/**");
        std::fs::write(&manifest_path, manifest).unwrap();
        std::fs::write(workspace.path().join(".gitignore"), "visible.md\n").unwrap();
        std::fs::create_dir(workspace.path().join("ignored")).unwrap();
        std::fs::write(
            workspace.path().join("visible.md"),
            "# Visible\n\nneedle-visible",
        )
        .unwrap();
        std::fs::write(
            workspace.path().join("ignored/hidden.md"),
            "# Hidden\n\nneedle-hidden",
        )
        .unwrap();
        let engine =
            WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
        assert_eq!(
            engine
                .search(&SearchInput {
                    query: "needle-visible".into(),
                    ..Default::default()
                })
                .unwrap()
                .len(),
            1
        );
        assert!(
            engine
                .search(&SearchInput {
                    query: "needle-hidden".into(),
                    ..Default::default()
                })
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_write_of_ours_the_platform_reports_twice_never_reads_as_an_outside_change() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine
            .create_object(CreateObjectInput {
                object_type: "note".into(),
                title: "Ours".into(),
                body: "Body".into(),
                relative_path: Some("ours.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        let path = engine.root().join("ours.md");

        let first = engine.process_external_changes(vec![path.clone()]).unwrap();
        let second = engine.process_external_changes(vec![path.clone()]).unwrap();
        std::fs::write(&path, "# Theirs\n").unwrap();
        let third = engine.process_external_changes(vec![path]).unwrap();

        assert_eq!(
            (first, second, third),
            (Vec::new(), Vec::new(), vec!["ours.md".to_owned()])
        );
    }

    #[test]
    fn reports_of_the_folders_a_write_of_ours_creates_never_read_as_an_outside_change() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let mut events = engine.subscribe();
        engine
            .create_object(CreateObjectInput {
                object_type: "note".into(),
                title: "Ours".into(),
                body: "Body".into(),
                relative_path: Some("Inbox/Deep/ours.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        let root = engine.root().to_owned();

        let ours = engine
            .process_external_changes(vec![
                root.join("Inbox"),
                root.join("Inbox/Deep"),
                root.join("Inbox/Deep/ours.md"),
            ])
            .unwrap();
        std::fs::create_dir(root.join("Inbox/Theirs")).unwrap();
        let theirs = engine
            .process_external_changes(vec![root.join("Inbox"), root.join("Inbox/Theirs")])
            .unwrap();

        let outside = std::iter::from_fn(|| events.try_recv().ok())
            .filter(|event| event.source == EventSource::External)
            .map(|event| event.event_type)
            .collect::<Vec<_>>();
        assert_eq!(
            (ours, theirs, outside),
            (
                Vec::new(),
                vec!["Inbox/Theirs".to_owned()],
                vec!["file:changed".to_owned()]
            )
        );
    }

    /// A workspace with a note, a PDF, and a folder holding a note and a
    /// folder with a picture, all indexed.
    fn tree_fixture() -> (tempfile::TempDir, tempfile::TempDir, WorkspaceEngine) {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        for (path, bytes) in [
            ("Plan.md", "# Plan\n"),
            ("scan.pdf", "%PDF-1.7\n"),
            ("Docs/Spec.md", "# Spec\n"),
            ("Docs/Photos/cat.jpg", "jpg"),
        ] {
            let path = engine.root().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }
        engine.reconcile().unwrap();
        (workspace, app_data, engine)
    }

    /// Hand the engine one watcher batch naming `paths`, and return the
    /// ones it took for another app's changes.
    fn report(engine: &WorkspaceEngine, paths: &[&str]) -> Vec<String> {
        let root = engine.root().to_owned();
        engine
            .process_external_changes(paths.iter().map(|path| root.join(path)).collect())
            .unwrap()
    }

    /// The tree operations note what they change before they touch the
    /// disk, so the watcher's reports of every path they create, move or
    /// remove, inside the item and above it, read as Noura's own.
    #[test]
    fn reports_of_the_paths_noura_s_tree_operations_change_never_read_as_outside_changes() {
        let (_workspace, _app_data, engine) = tree_fixture();
        let outside = tempdir().unwrap();
        std::fs::write(outside.path().join("notes.txt"), "notes").unwrap();
        std::fs::create_dir(outside.path().join("Album")).unwrap();
        std::fs::write(outside.path().join("Album/dog.jpg"), "dog").unwrap();
        std::fs::write(outside.path().join("Album/Idea.md"), "# Idea\n").unwrap();

        engine.create_folder("New/Deep").unwrap();
        let created = report(&engine, &["New", "New/Deep"]);
        engine.move_file("Plan.md", "Later/Plan.md").unwrap();
        let moved_note = report(&engine, &["Plan.md", "Later", "Later/Plan.md"]);
        engine.move_file("scan.pdf", "New/scan.pdf").unwrap();
        let moved_pdf = report(&engine, &["scan.pdf", "New", "New/scan.pdf"]);
        engine.move_folder("Docs", "Archive/Docs").unwrap();
        let moved_folder = report(
            &engine,
            &[
                "Docs",
                "Docs/Spec.md",
                "Docs/Photos",
                "Docs/Photos/cat.jpg",
                "Archive",
                "Archive/Docs",
                "Archive/Docs/Spec.md",
                "Archive/Docs/Photos",
                "Archive/Docs/Photos/cat.jpg",
            ],
        );
        engine.copy_file("New/scan.pdf", "New/scan 1.pdf").unwrap();
        let copied = report(&engine, &["New", "New/scan 1.pdf"]);
        engine.trash_path("Archive").unwrap();
        let trashed = report(
            &engine,
            &[
                "Archive",
                "Archive/Docs",
                "Archive/Docs/Spec.md",
                "Archive/Docs/Photos",
                "Archive/Docs/Photos/cat.jpg",
            ],
        );
        engine
            .import_external(
                &[
                    outside.path().join("notes.txt"),
                    outside.path().join("Album"),
                ],
                "New",
            )
            .unwrap();
        let imported = report(
            &engine,
            &[
                "New",
                "New/notes.txt",
                "New/Album",
                "New/Album/dog.jpg",
                "New/Album/Idea.md",
            ],
        );

        assert_eq!(
            [
                created,
                moved_note,
                moved_pdf,
                moved_folder,
                copied,
                trashed,
                imported
            ],
            <[Vec<String>; 7]>::default()
        );
    }

    /// On a case-insensitive volume both names show the renamed item, and
    /// on a case-sensitive one the old name is gone. Either way the
    /// reports read as Noura's own.
    #[test]
    fn reports_of_a_case_only_rename_never_read_as_outside_changes() {
        let (_workspace, _app_data, engine) = tree_fixture();

        engine.move_file("Plan.md", "plan.md").unwrap();
        let file = report(&engine, &["Plan.md", "plan.md"]);
        engine.move_folder("Docs", "docs").unwrap();
        let folder = report(
            &engine,
            &[
                "Docs",
                "docs",
                "Docs/Spec.md",
                "docs/Spec.md",
                "docs/Photos/cat.jpg",
            ],
        );

        assert_eq!((file, folder), (Vec::new(), Vec::new()));
    }

    /// Another app's change to a path a tree operation just moved, copied
    /// or emptied still reads as outside.
    #[test]
    fn another_app_s_change_right_after_a_tree_operation_still_reads_as_outside() {
        let (_workspace, _app_data, engine) = tree_fixture();
        let root = engine.root().to_owned();
        engine.move_file("Plan.md", "Later/Plan.md").unwrap();
        engine.move_file("scan.pdf", "Later/scan.pdf").unwrap();
        engine
            .copy_file("Later/scan.pdf", "Later/scan 1.pdf")
            .unwrap();
        engine.create_folder("New").unwrap();

        std::fs::write(root.join("Later/Plan.md"), "# Theirs\n").unwrap();
        std::fs::write(root.join("Later/scan.pdf"), "%PDF-1.7 theirs\n").unwrap();
        std::fs::write(root.join("Later/scan 1.pdf"), "%PDF-1.7 theirs\n").unwrap();
        std::fs::write(root.join("Plan.md"), "# Back\n").unwrap();
        std::fs::remove_dir(root.join("New")).unwrap();

        assert_eq!(
            report(
                &engine,
                &[
                    "Later/Plan.md",
                    "Later/scan.pdf",
                    "Later/scan 1.pdf",
                    "Plan.md",
                    "New"
                ]
            ),
            [
                "Later/Plan.md",
                "Later/scan 1.pdf",
                "Later/scan.pdf",
                "New",
                "Plan.md"
            ]
        );
    }

    /// The tree operations announce their changes as Noura's own, even
    /// the ones that change no index entry: a new folder, or a moved,
    /// copied, trashed or imported picture.
    #[test]
    fn noura_s_tree_operations_announce_their_changes_as_its_own() {
        let (_workspace, _app_data, engine) = tree_fixture();
        let outside = tempdir().unwrap();
        std::fs::write(outside.path().join("dog.jpg"), "dog").unwrap();
        let operations: [(&str, &dyn Fn()); 6] = [
            ("new folder", &|| engine.create_folder("New").unwrap()),
            ("move", &|| {
                engine.move_file("scan.pdf", "New/scan.pdf").unwrap()
            }),
            ("folder move", &|| {
                engine.move_folder("Docs/Photos", "New/Photos").unwrap()
            }),
            ("copy", &|| {
                engine.copy_file("New/scan.pdf", "New/scan 1.pdf").unwrap()
            }),
            ("trash", &|| {
                engine.trash_path("New/Photos").unwrap();
            }),
            ("import", &|| {
                engine
                    .import_external(&[outside.path().join("dog.jpg")], "New")
                    .unwrap();
            }),
        ];

        let silent = operations
            .iter()
            .filter_map(|(name, operation)| {
                let before = engine.change_counts();
                operation();
                let after = engine.change_counts();
                (after.own == before.own || after.outside != before.outside).then_some(*name)
            })
            .collect::<Vec<_>>();

        assert_eq!(silent, Vec::<&str>::new());
    }

    /// A burst of Noura's own writes is the usual reason the watcher loses
    /// events. The full rescan that follows then finds nothing new and
    /// announces no outside change, but still tells the caller it ran, so
    /// a view lists the workspace again.
    #[test]
    fn a_rescan_after_lost_events_announces_only_the_outside_changes_it_finds() {
        let (_workspace, _app_data, engine) = tree_fixture();
        let quiet = || std::time::Duration::from_millis(1);
        let before = engine.change_counts();

        engine.watcher.simulate_overflow();
        let nothing_new = engine.poll_watcher(quiet()).unwrap();
        let after_nothing = engine.change_counts();
        std::fs::write(engine.root().join("Theirs.md"), "# Theirs\n").unwrap();
        engine.watcher.simulate_overflow();
        let theirs = engine.poll_watcher(quiet()).unwrap();

        assert_eq!(
            (nothing_new.rescanned, nothing_new.changed),
            (true, Vec::new())
        );
        assert_eq!(after_nothing.outside, before.outside);
        assert_eq!(
            (theirs.rescanned, theirs.changed),
            (true, vec!["Theirs.md".to_owned()])
        );
        assert!(engine.change_counts().outside > after_nothing.outside);
    }

    /// While the platform is slow to start its watcher, reads answer from
    /// what the opening found, without a walk each. Once it runs, they show
    /// what changed meanwhile.
    #[test]
    fn a_watcher_that_starts_late_costs_no_walk_and_misses_no_edit() {
        let workspace = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let mut engine = WorkspaceEngine::open_or_initialize_with_app_data(
            workspace.path(),
            None,
            app_data.path(),
        )
        .unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let (go, gate) = std::sync::mpsc::channel::<()>();
        let stale = engine.dirty.clone();
        engine.watcher = crate::WatchCoordinator::start_within(
            &engine.root,
            |_| {},
            move || stale.store(true, Ordering::SeqCst),
            Some(std::time::Duration::from_millis(1)),
            move |_, handler| {
                gate.recv().unwrap();
                // Watch another folder, so no event reports the edit.
                crate::watcher::watch(elsewhere.path(), handler)
            },
        );
        engine.dirty.store(false, Ordering::SeqCst);
        engine.watched.store(false, Ordering::SeqCst);
        let walks = || engine.work.walks.load(Ordering::Relaxed);
        let before = walks();
        std::fs::write(workspace.path().join("Meanwhile.md"), "Text.\n").unwrap();
        for _ in 0..3 {
            engine.reconcile_if_needed().unwrap();
        }
        assert_eq!(walks(), before);

        go.send(()).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !engine.is_watching() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        engine.reconcile_if_needed().unwrap();
        let listed = engine.list_workspace_entries().unwrap();
        assert!(
            listed
                .iter()
                .any(|entry| entry.relative_path == "Meanwhile.md")
        );
        assert_eq!(walks(), before + 1);
    }

    #[test]
    fn a_read_waits_for_a_walk_under_way_before_it_trusts_the_index() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.reconcile().unwrap();
        std::fs::write(workspace.path().join("late.md"), "# Late\n").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !engine.watched.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(engine.watched.load(Ordering::SeqCst));
        // Let the watcher's reports of the write settle, so none marks the
        // index stale while the walk below holds the mark clear.
        std::thread::sleep(std::time::Duration::from_millis(300));

        // A walk on another thread clears the stale mark as it starts, then
        // sets it again when the index refuses its changes.
        let (started, walking) = std::sync::mpsc::channel();
        let files = std::thread::scope(|scope| {
            let walk = scope.spawn(|| {
                let _changes = engine.hold_changes();
                engine.dirty.store(false, Ordering::SeqCst);
                engine.watched.store(false, Ordering::SeqCst);
                started.send(()).unwrap();
                std::thread::sleep(std::time::Duration::from_millis(200));
                engine.dirty.store(true, Ordering::SeqCst);
            });
            walking.recv().unwrap();
            let targets = engine.link_targets().unwrap();
            walk.join().unwrap();
            targets
        });

        assert!(files.contains("late.md"));
    }

    /// A walk on another thread finds a task's file malformed: in one hold
    /// of the index lock it drops the task from the index and remembers the
    /// file. A listing that started meanwhile still finds the task in its
    /// file, which is whole on disk. The pause gives the listing time to
    /// reach the index before the walk changes it; the listing must find
    /// the task however long that takes.
    #[test]
    fn a_listing_finds_an_object_a_walk_drops_from_the_index_meanwhile() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.force_watch_fault(crate::WatchFault::Silent);
        let created = engine
            .create_object(CreateObjectInput {
                object_type: "task".into(),
                title: "Weed".into(),
                body: String::new(),
                relative_path: Some("Weed.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();

        let listed = std::thread::scope(|scope| {
            let mut index = engine.index.lock().unwrap();
            let listing = scope.spawn(|| engine.list_objects("task").unwrap());
            std::thread::sleep(std::time::Duration::from_millis(200));
            let empty = markdown::parse_markdown("Weed.md", b"");
            index
                .reconcile_markdown(
                    &[(
                        "Weed.md".to_owned(),
                        Vec::new(),
                        FileStamp::default(),
                        empty,
                    )],
                    &[],
                )
                .unwrap();
            engine
                .malformed_objects
                .lock()
                .unwrap()
                .insert("Weed.md".to_owned(), "task".to_owned());
            drop(index);
            listing.join().unwrap()
        });

        assert_eq!(
            listed
                .iter()
                .map(|object| object.id.as_str())
                .collect::<Vec<_>>(),
            [created.value.id.as_str()]
        );
    }

    #[test]
    fn change_counts_keep_every_change_and_its_origin_when_listeners_fall_behind() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        // A listener that never reads falls behind once the channel fills.
        let mut events = engine.subscribe();
        let before = engine.change_counts();
        for note in 0..300 {
            engine
                .create_object(CreateObjectInput {
                    object_type: "note".into(),
                    title: "Ours".into(),
                    body: String::new(),
                    relative_path: Some(format!("{note}.md")),
                    properties: BTreeMap::new(),
                })
                .unwrap();
        }
        let ours = engine.change_counts();
        std::fs::write(engine.root().join("theirs.md"), "# Theirs\n").unwrap();
        engine.reconcile().unwrap();
        let theirs = engine.change_counts();

        assert!(matches!(
            events.try_recv(),
            Err(tokio::sync::broadcast::error::TryRecvError::Lagged(_))
        ));
        assert_eq!(
            (ours.own - before.own, ours.outside - before.outside),
            (300, 0)
        );
        assert_eq!(theirs.own, ours.own);
        assert!(theirs.outside > ours.outside);
    }

    #[test]
    fn external_change_event_is_emitted_after_markdown_reconciliation() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let path = engine.root().join("watched.md");
        let mut events = engine.subscribe();
        std::fs::write(&path, "# Watched\n\nBody\n").unwrap();

        let changes = engine.process_external_changes(vec![path]).unwrap();
        let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        let event = received
            .iter()
            .find(|event| event.event_type == "file:changed");

        assert_eq!(
            (
                changes,
                event.map(|value| value.payload["paths"].clone()),
                engine
                    .index
                    .lock()
                    .unwrap()
                    .workspace_entry_metadata()
                    .unwrap()
                    .contains_key("watched.md"),
            ),
            (
                vec!["watched.md".to_owned()],
                Some(serde_json::json!(["watched.md"])),
                true,
            )
        );
    }

    #[test]
    fn external_managed_changes_emit_semantic_object_events() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let created = engine
            .create_object(CreateObjectInput {
                object_type: "note".into(),
                title: "Watched".into(),
                body: "before".into(),
                relative_path: Some("watched-managed.md".into()),
                properties: BTreeMap::new(),
            })
            .unwrap();
        let path = engine.root().join("watched-managed.md");
        let external = std::fs::read_to_string(&path)
            .unwrap()
            .replace("before", "after");
        std::fs::write(&path, external).unwrap();
        let mut events = engine.subscribe();

        engine.process_external_changes(vec![path]).unwrap();

        let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        let updated = received
            .iter()
            .find(|event| event.event_type == "object:updated")
            .unwrap();
        assert_eq!(updated.source, EventSource::External);
        assert_eq!(updated.payload["id"], created.value.id);
    }

    #[test]
    fn external_task_priority_edit_reconciles_before_emitting_the_object_event() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let created = engine
            .create_object(CreateObjectInput {
                object_type: "task".into(),
                title: "Ship beta".into(),
                body: String::new(),
                relative_path: Some("tasks/ship-beta.md".into()),
                properties: BTreeMap::from([
                    ("status".into(), serde_json::json!("todo")),
                    ("priority".into(), serde_json::json!("medium")),
                ]),
            })
            .unwrap();
        let path = engine.root().join(&created.value.relative_path);
        let bytes = std::fs::read_to_string(&path)
            .unwrap()
            .replace("priority: medium", "priority: high");
        std::fs::write(&path, bytes).unwrap();
        let mut events = engine.subscribe();

        engine.process_external_changes(vec![path]).unwrap();

        let current = engine.get_object(&created.value.id).unwrap().unwrap();
        assert_eq!(current.properties["priority"], serde_json::json!("high"));
        let received = std::iter::from_fn(|| events.try_recv().ok()).collect::<Vec<_>>();
        let updated = received
            .iter()
            .find(|event| event.event_type == "object:updated")
            .unwrap();
        assert_eq!(updated.source, EventSource::External);
        assert_eq!(updated.payload["id"], created.value.id);
    }

    /// What the engine's index holds, and what a fresh index of the same
    /// files holds.
    fn index_and_rebuild(engine: &WorkspaceEngine) -> (Vec<String>, Vec<String>) {
        let kept = engine.index.lock().unwrap().derived_rows();
        let mut fresh = IndexStore::in_memory().unwrap();
        scan_into(engine.root(), &engine.current_ignore(), &mut fresh).unwrap();
        (kept, fresh.derived_rows())
    }

    fn put(engine: &WorkspaceEngine, path: &str, text: &str) {
        let path = engine.root().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The index each change keeps up only where it changed holds what a
    /// rebuild from the files holds, through Noura's own changes and other
    /// apps', duplicate IDs, case-only renames, hidden and ignored paths
    /// and iCloud placeholders.
    #[test]
    fn an_index_kept_up_change_by_change_matches_a_rebuild() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let id = new_object_id("note");
        put(
            &engine,
            "Garden/Plan.md",
            &format!(
                "---\nid: {id}\ntype: note\naliases: [Plot]\ntags: [green]\n---\n# Plan\n\n[[Seeds]]\n"
            ),
        );
        put(&engine, "Garden/Seeds.md", "# Seeds\n\nSee [[Plan]].\n");
        put(
            &engine,
            "Garden/Beds/North.md",
            "---\nstatus: open\n---\nNorth bed\n",
        );
        put(&engine, "Kitchen/Recipes.md", "# Recipes\n\n[[Plot]]\n");
        put(&engine, "Kitchen/Broken.md", "---\nid: [\n# Broken\n");
        put(&engine, "photo.jpg", "jpg");
        engine.reconcile().unwrap();
        let walks = engine.workspace_walks_for_testing();

        // Noura's own changes.
        engine
            .create_file("Garden/New.md", b"# New\n\n[[Seeds]]\n")
            .unwrap();
        engine
            .move_file("Garden/Seeds.md", "Kitchen/Seeds.md")
            .unwrap();
        engine.move_folder("Garden/Beds", "Yard/Beds").unwrap();
        engine
            .copy_file("Kitchen/Recipes.md", "Kitchen/Recipes copy.md")
            .unwrap();
        engine
            .copy_file("Garden/Plan.md", "Yard/Plan copy.md")
            .unwrap();
        engine.trash_path("Kitchen/Broken.md").unwrap();
        engine.trash_path("Yard/Beds").unwrap();
        let outside = tempdir().unwrap();
        std::fs::create_dir(outside.path().join("Shelf")).unwrap();
        std::fs::write(outside.path().join("Shelf/Jar.md"), "# Jar\n").unwrap();
        engine
            .import_external(&[outside.path().join("Shelf")], "Kitchen")
            .unwrap();
        assert_eq!(engine.workspace_walks_for_testing(), walks);
        let (kept, fresh) = index_and_rebuild(&engine);
        assert_eq!(kept, fresh);

        // Other apps' changes, as the watcher reports them.
        put(
            &engine,
            "Garden/Plan.md",
            &format!("---\nid: {id}\ntype: note\n---\n# Plan\n\nEdited\n"),
        );
        report(&engine, &["Garden/Plan.md"]);
        put(&engine, "Attic/Box/Old.md", "# Old\n\n[[Plan]]\n");
        report(&engine, &["Attic"]);
        std::fs::rename(engine.root().join("Attic"), engine.root().join("Loft")).unwrap();
        report(&engine, &["Attic", "Loft"]);
        // Another app copies a note, ID and all.
        std::fs::copy(
            engine.root().join("Garden/Plan.md"),
            engine.root().join("Loft/Plan.md"),
        )
        .unwrap();
        report(&engine, &["Loft/Plan.md"]);
        std::fs::remove_file(engine.root().join("Kitchen/Recipes copy.md")).unwrap();
        report(&engine, &["Kitchen/Recipes copy.md"]);
        std::fs::create_dir(engine.root().join(".hidden")).unwrap();
        std::fs::rename(
            engine.root().join("Garden/New.md"),
            engine.root().join(".hidden/New.md"),
        )
        .unwrap();
        report(&engine, &["Garden/New.md", ".hidden/New.md"]);
        // Only the file's own name, with another case.
        std::fs::rename(
            engine.root().join("Kitchen/Seeds.md"),
            engine.root().join("Kitchen/seeds tmp.md"),
        )
        .unwrap();
        std::fs::rename(
            engine.root().join("Kitchen/seeds tmp.md"),
            engine.root().join("Kitchen/SEEDS.md"),
        )
        .unwrap();
        report(
            &engine,
            &["Kitchen/Seeds.md", "Kitchen/seeds.md", "Kitchen/SEEDS.md"],
        );
        // iCloud takes a note's content back to the cloud.
        std::fs::rename(
            engine.root().join("Kitchen/Recipes.md"),
            engine.root().join("Kitchen/.Recipes.md.icloud"),
        )
        .unwrap();
        report(&engine, &["Kitchen/.Recipes.md.icloud"]);
        assert!(
            engine
                .scan_state
                .lock()
                .unwrap()
                .not_downloaded
                .contains("Kitchen/Recipes.md")
        );
        assert_eq!(engine.workspace_walks_for_testing(), walks);
        let (kept, fresh_rows) = index_and_rebuild(&engine);
        // The placeholder keeps the note's last index rows, which a fresh
        // index can't read.
        let kept = kept
            .into_iter()
            .filter(|row| !row.contains("Kitchen/Recipes.md"))
            .collect::<Vec<_>>();
        assert_eq!(kept, fresh_rows);

        // A report of an ignored folder holds nothing.
        let mut manifest = engine.manifest();
        manifest.ignore = vec!["Loft/**".into()];
        engine
            .manifest_update(ManifestUpdateInput {
                ignore: Some(manifest.ignore),
                expected_updated: Some(manifest.updated),
                ..Default::default()
            })
            .unwrap();
        put(&engine, "Loft/Box/New.md", "# New\n");
        report(&engine, &["Loft/Box/New.md", "Loft"]);
        std::fs::rename(
            engine.root().join("Kitchen/.Recipes.md.icloud"),
            engine.root().join("Kitchen/Recipes.md"),
        )
        .unwrap();
        put(&engine, "Kitchen/Recipes.md", "# Recipes\n\nBack\n");
        report(
            &engine,
            &["Kitchen/Recipes.md", "Kitchen/.Recipes.md.icloud"],
        );
        assert!(engine.scan_state.lock().unwrap().not_downloaded.is_empty());
        let (kept, fresh) = index_and_rebuild(&engine);
        assert_eq!(kept, fresh);
    }

    /// A poll that takes the watcher's report of an outside edit updates
    /// that file, and the next read trusts the index instead of walking
    /// the workspace.
    #[test]
    fn a_polled_outside_edit_leaves_nothing_for_a_read_to_walk() {
        let (workspace, _app_data, engine) = tree_fixture();
        // The fixture's own files come first.
        while !engine
            .poll_external_changes(std::time::Duration::from_millis(500))
            .unwrap()
            .is_empty()
        {}
        let walks = engine.workspace_walks_for_testing();
        // FSEvents can still report the fixture's files after a quiet half
        // second, as on a loaded runner; a report of them comes along here.
        let fixture = [
            "Docs",
            "Docs/Photos",
            "Docs/Photos/cat.jpg",
            "Docs/Spec.md",
            "scan.pdf",
        ];
        engine.inject_watch_event(
            fixture
                .iter()
                .map(|path| engine.root().join(path))
                .collect(),
        );
        std::fs::write(workspace.path().join("Plan.md"), "# Plan\n\nEdited\n").unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut changed = Vec::new();
        while !changed.iter().any(|path| path == "Plan.md") && std::time::Instant::now() < deadline
        {
            changed.extend(
                engine
                    .poll_external_changes(std::time::Duration::from_millis(100))
                    .unwrap(),
            );
        }
        assert!(changed.iter().any(|path| path == "Plan.md"), "{changed:?}");
        assert!(
            changed
                .iter()
                .all(|path| path == "Plan.md" || fixture.contains(&path.as_str())),
            "{changed:?}"
        );
        // Later reports of the same edit may still arrive; take them too.
        while !engine
            .poll_external_changes(std::time::Duration::from_millis(300))
            .unwrap()
            .is_empty()
        {}
        assert!(!engine.needs_reconcile());
        assert_eq!(engine.workspace_walks_for_testing(), walks);
        let (kept, fresh) = index_and_rebuild(&engine);
        assert_eq!(kept, fresh);
    }

    /// A rebuild writes its rows in batches, and finds a stable ID that
    /// files in different batches share as it would in one.
    #[test]
    fn a_rebuild_in_batches_matches_one_transaction_and_survives_an_interrupted_one() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let id = new_object_id("note");
        let shared = format!("---\nid: {id}\ntype: note\n---\n# Shared\n");
        put(&engine, "A/0000.md", &shared);
        for index in 1..(super::super::scan::REBUILD_BATCH * 2 + 10) {
            put(
                &engine,
                &format!("A/{index:04}.md"),
                &format!("# {index}\n\n[[0000]]\n"),
            );
        }
        put(&engine, "Z/last.md", &shared);
        // A rebuild that stopped midway left its database behind.
        std::fs::write(
            engine.index_path().with_extension("sqlite.next"),
            b"partial",
        )
        .unwrap();

        engine.rebuild_index().unwrap();

        let rebuilt = engine.index.lock().unwrap().derived_rows();
        let mut single = IndexStore::in_memory().unwrap();
        let scan = scan_workspace(
            engine.root(),
            &[],
            Some((&HashMap::new(), &HashSet::new())),
            false,
        )
        .unwrap();
        single.replace_markdown(&scan.changed).unwrap();
        assert_eq!(rebuilt, single.derived_rows());
        let conflicts = rebuilt
            .iter()
            .filter(|row| {
                row.starts_with("Text(\"object\")") && row.ends_with("Text(\"conflict\")")
            })
            .count();
        assert_eq!(conflicts, 2);
        assert!(!engine.index_path().with_extension("sqlite.next").exists());
    }

    /// The paths another connection's index holds.
    fn indexed_paths(index: &IndexStore) -> BTreeSet<String> {
        index.file_metadata().unwrap().into_keys().collect()
    }

    /// Another process, such as the MCP server, keeps the index open
    /// through a rebuild. Its write-ahead log holds rows no file backs,
    /// and neither it nor any later connection sees them after the
    /// rebuild.
    #[test]
    fn a_rebuild_with_another_connection_open_brings_back_no_rows() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.create_file("Garden.md", b"# Garden\n").unwrap();
        let mut other = IndexStore::open(engine.index_path()).unwrap();
        let bytes = b"# Shed\n";
        other
            .upsert_markdown(
                "Shed.md",
                bytes,
                FileStamp::default(),
                &crate::markdown::parse_markdown("Shed.md", bytes),
            )
            .unwrap();
        assert!(indexed_paths(&other).contains("Shed.md"));

        engine.rebuild_index().unwrap();

        let expected = BTreeSet::from(["Garden.md".to_owned()]);
        assert_eq!(indexed_paths(&engine.index.lock().unwrap()), expected);
        assert_eq!(engine.resolve_link(None, "Shed").unwrap(), None);
        let (kept, fresh) = index_and_rebuild(&engine);
        assert_eq!(kept, fresh);
        assert_eq!(indexed_paths(&other), expected);
        assert_eq!(
            indexed_paths(&IndexStore::open(engine.index_path()).unwrap()),
            expected
        );
        // The other connection writes again, and the app opens the index
        // again while it stays open.
        engine.create_file("Seeds.md", b"# Seeds\n").unwrap();
        drop(engine);
        let engine =
            WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
        let expected = BTreeSet::from(["Garden.md".to_owned(), "Seeds.md".to_owned()]);
        assert_eq!(indexed_paths(&engine.index.lock().unwrap()), expected);
        assert_eq!(indexed_paths(&other), expected);
    }

    /// A rebuild that can't take the index's write lock, as when another
    /// process holds it past the busy timeout, leaves the index as it was,
    /// and the next open runs the rebuild again.
    #[test]
    fn a_rebuild_that_can_t_replace_the_index_leaves_it_whole_and_runs_again_at_open() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        engine.create_file("Garden.md", b"# Garden\n").unwrap();
        let mut other = IndexStore::open(engine.index_path()).unwrap();
        let bytes = b"# Shed\n";
        other
            .upsert_markdown(
                "Shed.md",
                bytes,
                FileStamp::default(),
                &crate::markdown::parse_markdown("Shed.md", bytes),
            )
            .unwrap();
        let before = BTreeSet::from(["Garden.md".to_owned(), "Shed.md".to_owned()]);
        other.hold_write_lock_for_testing();

        let error = engine.rebuild_index().unwrap_err();

        assert_eq!(error.code, "index_error");
        assert_eq!(indexed_paths(&engine.index.lock().unwrap()), before);
        assert!(engine.index_path().with_extension("sqlite.next").exists());
        drop(other);
        drop(engine);
        let engine =
            WorkspaceEngine::open_with_app_data(workspace.path(), app_data.path()).unwrap();
        assert_eq!(
            indexed_paths(&engine.index.lock().unwrap()),
            BTreeSet::from(["Garden.md".to_owned()])
        );
        assert!(!engine.index_path().with_extension("sqlite.next").exists());
    }

    /// Another app's move can reach the engine as a report of the new path
    /// alone, with the old one in a later batch or never. The ID still
    /// shows at one path only.
    #[test]
    fn a_move_reported_only_at_its_new_path_keeps_one_path_for_the_id() {
        let workspace = tempdir().unwrap();
        let app_data = tempdir().unwrap();
        let engine =
            WorkspaceEngine::create_with_app_data(workspace.path(), app_data.path()).unwrap();
        let id = new_object_id("task");
        put(
            &engine,
            "Tasks/ship.md",
            &format!("---\nid: {id}\ntype: task\n---\n# Ship\n"),
        );
        engine.reconcile().unwrap();
        std::fs::create_dir(engine.root().join("Done")).unwrap();
        std::fs::rename(
            engine.root().join("Tasks/ship.md"),
            engine.root().join("Done/ship.md"),
        )
        .unwrap();
        let walks = engine.workspace_walks_for_testing();

        report(&engine, &["Done/ship.md"]);

        assert_eq!(engine.workspace_walks_for_testing(), walks);
        assert_eq!(
            engine.read_object(&id).unwrap().relative_path,
            "Done/ship.md"
        );
        let (kept, fresh) = index_and_rebuild(&engine);
        assert_eq!(kept, fresh);
    }
}

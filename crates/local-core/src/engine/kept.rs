//! The listing of the workspace the engine keeps between walks, so a
//! reader that asks again while nothing changed walks no folder.
//!
//! The files stay canonical. The kept listing answers only while the
//! watcher runs, no report waits, and every change since it was made is
//! known by path. Changed paths are listed again on their own. Anything
//! else walks the workspace: lost watcher events, a change that names no
//! path, an index that couldn't follow, or a file another app took from a
//! path, which may have gone to one no report names yet. A full rescan,
//! which finds what the watcher missed, replaces the listing.

use super::*;

/// More changed paths than this list the whole workspace again.
const PATHS_LIMIT: usize = 256;

/// What a listing of the whole workspace shows.
#[derive(Debug, PartialEq, Eq)]
pub struct EntryListing {
    /// Every visible file and folder, by path.
    pub entries: Vec<WorkspaceEntry>,
    /// How many files and folders have names UTF-8 can't hold.
    pub unsupported: usize,
}

impl EntryListing {
    fn holds(&self, path: &str) -> bool {
        holds(&self.entries, path)
    }
}

fn holds(entries: &[WorkspaceEntry], path: &str) -> bool {
    entries
        .binary_search_by(|entry| entry.relative_path.as_str().cmp(path))
        .is_ok()
}

/// What the kept listing starts from.
enum Base {
    /// A walk nobody asked a listing of yet.
    Walked(Box<WorkspaceScan>),
    Listed(Arc<EntryListing>),
}

/// A path that changed since the base was made.
struct ChangedPath {
    /// When it changed last, by [`KeptListing::noted`].
    at: u64,
    /// Another app, a walk or sync changed it.
    outside: bool,
}

/// The kept listing and what changed since.
#[derive(Default)]
pub(super) struct KeptListing {
    base: Option<Base>,
    /// The last listing made, to tell when a walk finds what nobody
    /// announced.
    last: Option<Arc<EntryListing>>,
    changed: BTreeMap<String, ChangedPath>,
    /// When a change that names no path came last.
    unnamed: Option<u64>,
    /// Counts the changes noted.
    noted: u64,
    /// `noted` when the last listing was current, if it still was when the
    /// walk that replaces it started.
    quiet_at: Option<u64>,
}

impl KeptListing {
    fn is_current(&self) -> bool {
        self.changed.is_empty() && self.unnamed.is_none()
    }

    /// A walk of the whole workspace starts, whose result replaces this.
    fn walk_starts(&mut self) {
        let quiet = self.is_current() && self.last.is_some();
        // A second walk of the same quiet spell compares with the same
        // listing.
        if !quiet {
            self.quiet_at = None;
        } else if self.quiet_at.is_none() {
            self.quiet_at = Some(self.noted);
        }
        self.base = None;
    }

    /// Forget the changes noted up to `noted`, which the base shows.
    fn settle(&mut self, noted: u64) {
        self.changed.retain(|_, path| path.at > noted);
        self.unnamed = self.unnamed.filter(|at| *at > noted);
    }
}

/// Counts the walks and reports being applied that found the index stale,
/// so a read doesn't trust the marks they cleared before they finish.
pub(super) struct CatchingUp<'a>(&'a AtomicU64);

impl Drop for CatchingUp<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl WorkspaceEngine {
    fn kept(&self) -> std::sync::MutexGuard<'_, KeptListing> {
        self.kept_listing
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// Hold readers off the marks until the guard drops. Take it before
    /// clearing one.
    pub(super) fn catch_up(&self) -> CatchingUp<'_> {
        self.catching_up.fetch_add(1, Ordering::SeqCst);
        CatchingUp(&self.catching_up)
    }

    /// Whether what this engine announced is all that changed, as far as it
    /// can tell: the watcher runs, and no report of it waits. While this
    /// holds and [`Self::files_version`] stays the same, so do the files.
    pub fn files_settled(&self) -> bool {
        // The marks first: a walk that starts after they read clean found
        // them clean.
        self.catching_up.load(Ordering::SeqCst) == 0
            && !self.needs_reconcile()
            && self.catching_up.load(Ordering::SeqCst) == 0
    }

    /// A number that grows whenever a file or folder may have changed.
    pub fn files_version(&self) -> u64 {
        let counts = self.change_counts();
        counts
            .own
            .wrapping_add(counts.outside)
            .wrapping_add(self.unannounced_changes.load(Ordering::SeqCst))
    }

    /// [`Self::files_version`], once the index follows every change
    /// reported so far, or `None` when nobody can tell whether files
    /// changed: the watcher is down, or the index can't follow. What was
    /// read after one call answers again while a later call gives the same
    /// number.
    pub fn settled_files_version(&self) -> Option<u64> {
        if !self.watcher.is_available() {
            return None;
        }
        // Completes a chat change a crash cut off, which marks the index.
        self.recover_pending_chat_mutations().ok()?;
        if !self.files_settled()
            && let Err(error) = self.reconcile_if_needed()
        {
            tracing::debug!(code = %error.code, "the index couldn't follow the files");
            return None;
        }
        // The watcher may have missed what the last walk found, which only
        // comparing the listings tells.
        if self.kept().quiet_at.is_some()
            && let Err(error) = self.current_entries()
        {
            tracing::debug!(code = %error.code, "the walk's listing couldn't be made");
            return None;
        }
        // The number first: a change that lands in between is counted
        // after it, so what is read next never passes for older.
        let version = self.files_version();
        self.files_settled().then_some(version)
    }

    /// Note a change this engine is about to count, so the kept listing
    /// never reads as current once [`Self::files_version`] grew.
    pub(super) fn note_listing_change(&self, source: EventSource, payload: &serde_json::Value) {
        // The walk this follows is the base already.
        if payload["rescanned"] == true {
            return;
        }
        let mut kept = self.kept();
        kept.noted += 1;
        let at = kept.noted;
        let paths = crate::model::named_paths(payload);
        if paths.is_empty() {
            kept.unnamed = Some(at);
            return;
        }
        let outside = source != EventSource::Application;
        for path in paths {
            let changed = kept
                .changed
                .entry(path)
                .or_insert(ChangedPath { at, outside });
            changed.at = at;
            changed.outside |= outside;
        }
    }

    /// Count a write of this engine that no event names, as a chat's, so
    /// readers list its paths again. Call it once the index holds them.
    pub(super) fn note_silent_write(&self, relative_paths: &[&str]) {
        self.note_listing_change(
            EventSource::Application,
            &serde_json::json!({ "paths": relative_paths }),
        );
        self.unannounced_changes.fetch_add(1, Ordering::SeqCst);
    }

    /// A walk just made shows every change noted so far. The caller has
    /// held the change gate since it started.
    pub(super) fn walk_shows_changes(&self) {
        let mut kept = self.kept();
        let noted = kept.noted;
        kept.settle(noted);
    }

    /// Forget the kept listing, as when the index was replaced.
    pub(super) fn drop_kept_listing(&self) {
        self.kept().base = None;
    }

    /// A walk of the whole workspace starts. The caller holds the change
    /// gate until it hands over what the walk found.
    pub(super) fn listing_walk_starts(&self) {
        self.kept().walk_starts();
    }

    /// Keep what a walk found, for the next listing. The caller has held
    /// the change gate since the walk started.
    pub(super) fn keep_walk(&self, scan: WorkspaceScan) {
        let mut kept = self.kept();
        // Files and folders come and go only under the gate, and the index
        // is read when somebody asks for the listing.
        let noted = kept.noted;
        kept.settle(noted);
        kept.base = Some(Base::Walked(Box::new(scan)));
    }

    /// Keep `listing`, made from a walk and the index as it was once
    /// `noted` changes were noted.
    fn keep_listing(&self, listing: Arc<EntryListing>, noted: u64) {
        let mut kept = self.kept();
        // The walk found a difference nobody announced, such as an empty
        // folder the watcher missed.
        let unannounced = kept.quiet_at.take() == Some(noted)
            && kept.last.as_ref().is_some_and(|last| *last != listing);
        kept.settle(noted);
        kept.base = Some(Base::Listed(listing.clone()));
        kept.last = Some(listing);
        if unannounced {
            self.unannounced_changes.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// The listing `scan` and the index make, kept for the next reader. The
    /// caller has held the change gate since the walk started.
    pub(super) fn listing_of(&self, scan: WorkspaceScan) -> Result<Arc<EntryListing>> {
        let read_index = || -> Result<(u64, HashMap<String, crate::index::IndexedFileMetadata>)> {
            // Before the index, so a change recorded meanwhile stays noted.
            let noted = self.kept().noted;
            let metadata = self
                .index
                .lock()
                .map_err(|_| lock_error("files_list"))?
                .workspace_entry_metadata()?;
            Ok((noted, metadata))
        };
        let (mut noted, mut metadata) = read_index()?;
        // What changed since a kept walk is listed on its own.
        let changed: Vec<String> = self.kept().changed.keys().cloned().collect();
        let changed_since = |path: &str| {
            changed.iter().any(|changed| {
                path.strip_prefix(changed.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };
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
        unindexed.retain(|path| !changed_since(path));
        if !unindexed.is_empty() {
            // A file appeared or left before its watcher event arrived.
            // Index just those files instead of failing the listing.
            match self.reconcile_paths(&unindexed, EventSource::Reconciliation) {
                Ok(()) => (noted, metadata) = read_index()?,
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
            .map(|entry| super::files::workspace_entry(entry, &metadata))
            .collect::<Vec<_>>();
        entries.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
        entries.dedup_by(|right, left| left.relative_path == right.relative_path);
        let listing = Arc::new(EntryListing {
            entries,
            unsupported,
        });
        if changed.is_empty() {
            self.keep_listing(listing.clone(), noted);
        } else {
            // Its changed paths still wait.
            let mut kept = self.kept();
            kept.quiet_at = None;
            kept.base = Some(Base::Listed(listing.clone()));
        }
        Ok(listing)
    }

    /// Every visible file and folder with its index status, as
    /// [`Self::list_workspace_entries`] lists them, without walking the
    /// workspace while nothing changed. A change the watcher hasn't
    /// reported yet shows once it does, or with the next full rescan. Use
    /// the walking listing before a change that needs the folder as it is
    /// on disk now, such as moving one to the trash.
    pub fn current_entries(&self) -> Result<Arc<EntryListing>> {
        if let Some(listing) = self.kept_if_current()? {
            return Ok(listing);
        }
        let _changes = self.hold_changes();
        if let Some(listing) = self.kept_if_current()? {
            return Ok(listing);
        }
        if !self.needs_reconcile()
            && let Some(listing) = self.follow_kept()?
        {
            return Ok(listing);
        }
        self.walked_entries()
    }

    /// The kept listing, when nothing changed since it was made.
    fn kept_if_current(&self) -> Result<Option<Arc<EntryListing>>> {
        // A chat change a crash cut off finishes here, as in a walk, and
        // marks the index stale. This reads one folder.
        self.recover_pending_chat_mutations()?;
        if !self.files_settled() {
            return Ok(None);
        }
        let kept = self.kept();
        Ok(match &kept.base {
            Some(Base::Listed(listing)) if kept.is_current() => Some(listing.clone()),
            _ => None,
        })
    }

    /// The kept listing with the paths that changed listed again. `None`
    /// when only a walk can say what the workspace holds. The caller holds
    /// the change gate.
    fn follow_kept(&self) -> Result<Option<Arc<EntryListing>>> {
        let walked = {
            let mut kept = self.kept();
            if kept.unnamed.is_some() || kept.changed.len() > PATHS_LIMIT {
                return Ok(None);
            }
            match kept.base.take() {
                None => return Ok(None),
                Some(Base::Listed(listing)) => {
                    kept.base = Some(Base::Listed(listing.clone()));
                    Err(listing)
                }
                Some(Base::Walked(scan)) => Ok(scan),
            }
        };
        let listing = match walked {
            Ok(scan) => self.listing_of(*scan)?,
            Err(listing) => listing,
        };
        let (noted, changed) = {
            let kept = self.kept();
            if kept.is_current() {
                return Ok(Some(listing));
            }
            let changed: Vec<(String, bool)> = kept
                .changed
                .iter()
                .map(|(path, changed)| (path.clone(), changed.outside))
                .collect();
            (kept.noted, changed)
        };
        // Which of the unsupported names a change took along is unknown.
        if listing.unsupported > 0 {
            return Ok(None);
        }
        let paths: Vec<String> = changed.iter().map(|(path, _)| path.clone()).collect();
        let Some(scoped) = self.list_workspace_entries_at(&paths)? else {
            return Ok(None);
        };
        // A file another app took from a path may have gone to one no
        // report names yet, which only a walk finds.
        let taken = changed.iter().any(|(path, outside)| {
            *outside && listing.holds(path) && !holds(&scoped.entries, path)
        });
        if taken {
            return Ok(None);
        }
        let listing = Arc::new(EntryListing {
            entries: scoped.applied_to(&listing.entries),
            unsupported: 0,
        });
        let mut kept = self.kept();
        kept.settle(noted);
        kept.quiet_at = None;
        kept.base = Some(Base::Listed(listing.clone()));
        kept.last = Some(listing.clone());
        Ok(Some(listing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CreateChatInput, WatchFault};
    use tempfile::{TempDir, tempdir};

    fn put(engine: &WorkspaceEngine, path: &str, text: &str) {
        let path = engine.root().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// An engine over a few files, whose native watcher can't mark the
    /// index stale by itself, so a test hands it each report.
    fn engine() -> (WorkspaceEngine, [TempDir; 2]) {
        let folders = [tempdir().unwrap(), tempdir().unwrap()];
        let mut engine =
            WorkspaceEngine::create_with_app_data(folders[0].path(), folders[1].path()).unwrap();
        engine.watched = Arc::new(AtomicBool::new(false));
        for (path, text) in [
            ("Plan.md", "# Plan\n"),
            ("scan.pdf", "%PDF-1.7\n"),
            ("Docs/Spec.md", "# Spec\n"),
            ("Docs/Photos/cat.jpg", "jpg"),
        ] {
            put(&engine, path, text);
        }
        engine.reconcile().unwrap();
        engine.current_entries().unwrap();
        (engine, folders)
    }

    /// What the engine read while `act` ran.
    fn work<R>(engine: &WorkspaceEngine, act: impl FnOnce() -> R) -> (R, crate::WorkCounts) {
        let before = engine.work_counts();
        let result = act();
        (result, engine.work_counts().since(before))
    }

    /// The kept listing shows what a walk shows, which it is compared with
    /// after it answered.
    #[track_caller]
    fn matches_a_walk(engine: &WorkspaceEngine) {
        let kept = engine.current_entries().unwrap();
        assert_eq!(kept.entries, engine.list_workspace_entries().unwrap());
    }

    fn report(engine: &WorkspaceEngine, paths: &[&str]) {
        let root = engine.root().to_owned();
        engine
            .process_external_changes(paths.iter().map(|path| root.join(path)).collect())
            .unwrap();
    }

    #[test]
    fn listing_again_while_nothing_changed_walks_nothing() {
        let (engine, _folders) = engine();
        let ((), cost) = work(&engine, || {
            for _ in 0..5 {
                assert_eq!(engine.current_entries().unwrap().entries.len(), 6);
                assert!(engine.settled_files_version().is_some());
            }
        });
        assert_eq!(cost, crate::WorkCounts::default());
        matches_a_walk(&engine);
    }

    #[test]
    fn a_change_lists_its_own_paths_without_a_walk() {
        let (engine, _folders) = engine();
        type Change = fn(&WorkspaceEngine);
        let changes: [(&str, Change); 7] = [
            ("a note in new folders", |engine| {
                engine
                    .create_file("Garden/Beds/North.md", b"# North\n")
                    .unwrap();
            }),
            ("a folder", |engine| engine.create_folder("Empty").unwrap()),
            ("a move", |engine| {
                engine.move_file("Plan.md", "Garden/Plan.md").unwrap();
            }),
            ("a folder move", |engine| {
                engine.move_folder("Garden", "Yard").unwrap();
            }),
            ("a folder trashed", |engine| {
                engine.trash_path("Docs").unwrap();
            }),
            ("another app's note", |engine| {
                put(engine, "Attic/Old.md", "# Old\n");
                report(engine, &["Attic"]);
            }),
            ("another app's edit", |engine| {
                put(engine, "Attic/Old.md", "# Old\n\nMore.\n");
                report(engine, &["Attic/Old.md"]);
            }),
        ];
        for (what, change) in changes {
            let before = engine.files_version();
            change(&engine);
            assert_ne!(engine.files_version(), before, "{what}");
            let (_, cost) = work(&engine, || engine.current_entries().unwrap());
            assert_eq!(cost, crate::WorkCounts::default(), "{what}");
            matches_a_walk(&engine);
        }
    }

    /// A file another app took from a path may have gone where no report
    /// says yet.
    #[test]
    fn a_file_another_app_took_away_walks_once() {
        let (engine, _folders) = engine();
        std::fs::rename(
            engine.root().join("Plan.md"),
            engine.root().join("Moved.md"),
        )
        .unwrap();
        report(&engine, &["Plan.md"]);
        let (listing, cost) = work(&engine, || engine.current_entries().unwrap());
        assert_eq!(cost.listings, 1);
        assert!(listing.holds("Moved.md") && !listing.holds("Plan.md"));
        let (_, cost) = work(&engine, || engine.current_entries().unwrap());
        assert_eq!(cost.listings, 0);
    }

    /// A report nobody applied yet marks the index, and the next listing
    /// catches up before it answers.
    #[test]
    fn a_report_that_waits_is_applied_before_the_listing_answers() {
        let (engine, _folders) = engine();
        let version = engine.settled_files_version();
        put(&engine, "New.md", "# New\n");
        engine.watched.store(true, Ordering::SeqCst);
        assert!(!engine.files_settled());
        assert!(engine.current_entries().unwrap().holds("New.md"));
        assert!(engine.files_settled());
        let after = engine.settled_files_version();
        assert!(after.is_some() && after != version);
    }

    /// A change the watcher missed shows with the next rescan, whose walk
    /// is the only one, and the version tells readers to look.
    #[test]
    fn a_rescan_finds_what_the_watcher_missed_with_one_walk() {
        let (engine, _folders) = engine();
        for (path, folder) in [("Quiet.md", false), ("Quiet folder", true)] {
            let version = engine.settled_files_version().unwrap();
            if folder {
                std::fs::create_dir(engine.root().join(path)).unwrap();
            } else {
                put(&engine, path, "# Quiet\n");
            }
            assert!(!engine.current_entries().unwrap().holds(path));
            let (listing, cost) = work(&engine, || {
                engine.reconcile().unwrap();
                engine.current_entries().unwrap()
            });
            assert!(listing.holds(path), "{path}");
            assert_eq!((cost.walks, cost.listings), (1, 0), "{path}");
            assert_ne!(engine.settled_files_version(), Some(version), "{path}");
        }
    }

    /// The version alone tells, for a reader that asks for no listing while
    /// it stays the same.
    #[test]
    fn the_version_tells_what_only_a_walk_found() {
        let (engine, _folders) = engine();
        let version = engine.settled_files_version();
        std::fs::create_dir(engine.root().join("Quiet folder")).unwrap();
        engine.reconcile().unwrap();
        assert_ne!(engine.settled_files_version(), version);
    }

    #[test]
    fn a_chat_and_a_removed_folder_show_in_the_next_listing() {
        let (engine, _folders) = engine();
        let version = engine.settled_files_version();
        let chat = engine
            .create_chat(CreateChatInput {
                title: "Seeds".into(),
                retention: None,
                retention_days: None,
            })
            .unwrap()
            .value;
        let created = engine.settled_files_version();
        assert_ne!(created, version);
        let listing = engine.current_entries().unwrap();
        assert!(listing.holds(&chat.relative_path));
        matches_a_walk(&engine);

        engine.create_folder("Bare").unwrap();
        assert!(engine.current_entries().unwrap().holds("Bare"));
        let version = engine.settled_files_version();
        engine.remove_empty_folder("Bare").unwrap();
        assert_ne!(engine.settled_files_version(), version);
        assert!(!engine.current_entries().unwrap().holds("Bare"));
    }

    #[test]
    fn a_rescan_that_finds_nothing_leaves_the_version_alone() {
        let (engine, _folders) = engine();
        let version = engine.settled_files_version();
        assert!(version.is_some());
        for _ in 0..2 {
            engine.reconcile().unwrap();
            assert_eq!(engine.settled_files_version(), version);
            engine.current_entries().unwrap();
            assert_eq!(engine.settled_files_version(), version);
        }
    }

    #[test]
    fn every_listing_walks_while_nothing_watches_the_folder() {
        let (engine, _folders) = engine();
        engine.watcher.force_fault(WatchFault::Unavailable);
        assert_eq!(engine.settled_files_version(), None);
        put(&engine, "Unseen.md", "# Unseen\n");
        assert!(engine.current_entries().unwrap().holds("Unseen.md"));
        let (_, cost) = work(&engine, || engine.current_entries().unwrap());
        assert_eq!(cost.listings, 1);
    }

    #[test]
    fn a_file_that_went_to_the_cloud_shows_as_not_downloaded() {
        let (engine, _folders) = engine();
        std::fs::rename(
            engine.root().join("Docs/Spec.md"),
            engine.root().join("Docs/.Spec.md.icloud"),
        )
        .unwrap();
        report(&engine, &["Docs/.Spec.md.icloud"]);
        let listing = engine.current_entries().unwrap();
        let spec = listing
            .entries
            .iter()
            .find(|entry| entry.relative_path == "Docs/Spec.md")
            .unwrap();
        assert!(spec.not_downloaded);
        matches_a_walk(&engine);
    }

    #[test]
    fn new_ignored_files_and_a_rebuilt_index_list_everything_again() {
        let (engine, _folders) = engine();
        engine.rebuild_index().unwrap();
        let (listing, cost) = work(&engine, || engine.current_entries().unwrap());
        assert_eq!(cost.listings, 1);
        assert_eq!(listing.entries, engine.list_workspace_entries().unwrap());
        put(
            &engine,
            WORKSPACE_MANIFEST_PATH,
            &std::fs::read_to_string(engine.root().join(WORKSPACE_MANIFEST_PATH))
                .unwrap()
                .replace("ignore: []", "ignore: [Docs]"),
        );
        report(&engine, &[WORKSPACE_MANIFEST_PATH]);
        matches_a_walk(&engine);
    }

    /// A change that lands while a listing is being made is never lost:
    /// the listing after it shows it.
    #[test]
    fn changes_on_other_threads_always_show_in_the_next_listing() {
        let (engine, _folders) = engine();
        std::thread::scope(|scope| {
            for thread in 0..3 {
                let engine = &engine;
                scope.spawn(move || {
                    for number in 0..15 {
                        let path = format!("Made/{thread}-{number}.md");
                        engine.create_file(&path, b"# Made\n").unwrap();
                        assert!(engine.current_entries().unwrap().holds(&path), "{path}");
                    }
                });
            }
        });
        matches_a_walk(&engine);
    }
}

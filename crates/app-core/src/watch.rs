//! Keeps an open workspace in step with its folder.
//!
//! A background thread drives `local-core`'s watcher and its full rescans,
//! so the UI thread never walks the folder. Whenever the files change, the
//! thread lists again the paths the changes name, or the whole workspace
//! after a rescan, and hands the new view to the session every window
//! shares, which tells the windows who made the change: Noura or another
//! app.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use local_core::{ChangeCounts, CoreEvent, EventSource, WorkspaceEngine, WorkspaceEntry};
use tokio::sync::broadcast::{Receiver, error::TryRecvError};

use crate::{
    AppError, FileTree, Problem,
    app::Origin,
    error::Access,
    inbox::{GALLERY_NOTES, KeptFiles, RECENT_NOTES, RecentEntry},
    problems,
};

/// How long one wait on the native watcher lasts. The thread notices that
/// the workspace closed within this time.
const POLL_WAIT: Duration = Duration::from_millis(100);

/// The least time between two checks for changes the watcher missed.
const CHECK_GAP: Duration = Duration::from_secs(3);

/// How often Noura walks the whole workspace on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rescans {
    /// A full rescan runs this often even while the native watcher works,
    /// in case it missed a change.
    pub periodic: Duration,
    /// A full rescan runs this often while the native watcher can't run.
    pub without_watcher: Duration,
}

impl Default for Rescans {
    fn default() -> Self {
        Self {
            periodic: Duration::from_secs(60),
            without_watcher: Duration::from_secs(5),
        }
    }
}

/// What the views show of the workspace's files at one moment. Copies
/// share the entries, which a large workspace holds many of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub(crate) entries: Arc<[WorkspaceEntry]>,
    pub(crate) problems: Vec<Problem>,
    /// The notes changed last, newest first, for Search and `Inbox::recent`.
    pub(crate) recent: Vec<RecentEntry>,
    /// The workspace files changed last, newest first, for the Files gallery.
    pub(crate) gallery: Vec<RecentEntry>,
}

impl Snapshot {
    /// List the workspace, its problems and the notes changed last, with
    /// the engine's change counts at that moment. The listing reconciles
    /// the index first when the watcher saw a change nobody reconciled
    /// yet. No change lands while it lists, so the counts tell exactly
    /// which changes it shows.
    pub(crate) fn of(
        engine: &WorkspaceEngine,
        root: &str,
    ) -> Result<(Self, ChangeCounts), AppError> {
        let (snapshot, counts) = engine.read_settled(|| Self::list(engine, root, None, false));
        Ok((snapshot?, counts))
    }

    /// This listing, made at `counts`, after the changes the engine
    /// announced since then, and the change counts it shows. Only the paths
    /// the changes name are listed again, from `events`, which hears every
    /// change the counts count. The whole workspace is listed again when
    /// `everything` asks for it, as after a full rescan, when `events`
    /// missed a change, a change names no path, or only a full listing can
    /// say what changed.
    pub(crate) fn after(
        &self,
        counts: ChangeCounts,
        engine: &WorkspaceEngine,
        root: &str,
        events: &mut Receiver<CoreEvent>,
        everything: bool,
    ) -> Result<(Self, ChangeCounts), AppError> {
        let (listed, _) = engine.read_settled(|| {
            // Read while no change of ours lands, so `now` counts each
            // change the paths hold. Another app's change can still land
            // after the events are taken: its event waits for the next
            // round, which lists its paths again.
            let changed = changed_paths(events);
            let now = engine.change_counts();
            let heard = changed.as_ref().map(|(_, announced)| *announced);
            let changed =
                changed.filter(|_| !everything && heard == Some(changes_between(counts, now)));
            Self::list(
                engine,
                root,
                changed.as_ref().map(|(changed, _)| (self, changed)),
                everything,
            )
            .map(|snapshot| (snapshot, now))
        });
        listed
    }

    /// List the workspace, or with `since`, only the paths that changed
    /// since that listing, when the engine can list those alone. A full
    /// listing walks the disk, so it also shows what the watcher missed,
    /// unless a rescan just walked it.
    fn list(
        engine: &WorkspaceEngine,
        root: &str,
        since: Option<(&Self, &Changed)>,
        just_walked: bool,
    ) -> Result<Self, AppError> {
        let failed = |error| AppError::from_core(error, root, Access::ReadWorkspace);
        let scoped = match since {
            Some((_, changed)) => engine
                .list_workspace_entries_at(&changed.paths)
                .map_err(failed)?
                // A file another app took from a path may have gone to one
                // no report names yet, which only a full walk finds.
                .filter(|scoped| {
                    changed.outside.iter().all(|path| {
                        scoped
                            .entries
                            .binary_search_by(|entry| entry.relative_path.as_str().cmp(path))
                            .is_ok()
                    })
                }),
            None => None,
        };
        let entries: Arc<[WorkspaceEntry]> = match (since, scoped) {
            (Some((before, _)), Some(scoped)) => scoped.applied_to(&before.entries).into(),
            _ if just_walked => engine
                .current_entries()
                .map_err(failed)?
                .entries
                .as_slice()
                .into(),
            _ => engine.list_workspace_entries().map_err(failed)?.into(),
        };
        let kept = KeptFiles::of(engine, root)?;
        let problems = problems::collect(engine, root, &kept)?;
        let recent = kept.yours(RECENT_NOTES, |limit| {
            let notes = engine.recent_note_summaries(limit).map_err(failed)?;
            Ok(notes
                .into_iter()
                .map(RecentEntry::from_note_summary)
                .collect())
        })?;
        let gallery = kept.yours(GALLERY_NOTES, |limit| {
            let files = engine.recent_file_summaries(limit).map_err(failed)?;
            Ok(files
                .into_iter()
                .map(RecentEntry::from_file_summary)
                .collect())
        })?;
        Ok(Self {
            entries,
            problems,
            recent,
            gallery,
        })
    }
}

/// At most this many changed paths list again on their own; more list the
/// whole workspace, as after a bulk change.
const PATHS_LIMIT: usize = 256;

/// The paths the announced file changes name.
#[derive(Debug)]
pub(crate) struct Changed {
    pub(crate) paths: Vec<String>,
    /// The paths among them that another app, a walk or sync changed.
    outside: Vec<String>,
}

/// The paths the announced file changes in `events` name, and how many
/// changes they announce. `None` when one names none, or `events` missed
/// some, so only a full listing can say what changed.
pub(crate) fn changed_paths(events: &mut Receiver<CoreEvent>) -> Option<(Changed, u64)> {
    let mut paths = Vec::new();
    let mut outside = Vec::new();
    let mut announced = 0_u64;
    let mut complete = true;
    loop {
        let event = match events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            Err(TryRecvError::Lagged(_)) => {
                complete = false;
                continue;
            }
        };
        // The events the engine counts as changes. A manifest update names
        // no path, since a new ignore list can hide or show any file, so
        // it lists everything.
        let kind = event.event_type.as_str();
        let counted = ["file:", "object:", "objects:"]
            .iter()
            .any(|prefix| kind.starts_with(prefix))
            || matches!(kind, "search:index-updated" | "workspace:manifest-updated");
        if !counted {
            continue;
        }
        announced += 1;
        let payload = &event.payload;
        if payload["rescanned"] == true {
            complete = false;
        }
        let before = paths.len();
        paths.extend(local_core::named_paths(payload));
        complete &= paths.len() > before;
        if event.source != EventSource::Application {
            outside.extend_from_slice(&paths[before..]);
        }
    }
    paths.sort();
    paths.dedup();
    outside.sort();
    outside.dedup();
    (complete && paths.len() <= PATHS_LIMIT).then_some((Changed { paths, outside }, announced))
}

/// How many changes `later` counts that `earlier` doesn't.
fn changes_between(earlier: ChangeCounts, later: ChangeCounts) -> u64 {
    later.own.saturating_sub(earlier.own) + later.outside.saturating_sub(earlier.outside)
}

/// A new view of the files, and who changed them.
pub(crate) struct Update {
    pub(crate) snapshot: Snapshot,
    pub(crate) tree: FileTree,
    pub(crate) origins: Vec<Origin>,
    /// The engine's change counts when the snapshot was listed.
    pub(crate) counts: ChangeCounts,
}

/// A listing of the files and the change counts it shows.
type Listing = (Snapshot, ChangeCounts);

/// Hands an update to the views. Returns false once nobody shows the
/// workspace anymore, which stops the thread.
pub(crate) type Publish = Box<dyn Fn(Update) -> bool + Send>;

/// The background thread that watches one open workspace. Dropping it
/// tells the thread to stop.
pub(crate) struct Watch {
    stop: Arc<AtomicBool>,
    /// The windows' own newest listing, waiting for the thread.
    listed: Arc<Mutex<Option<Listing>>>,
    /// Someone came back to Noura since the last check.
    check: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    /// Start watching. `current` is what the views show now, listed when
    /// the engine's change counts were `counts`, so only later changes
    /// produce updates, which go to `publish`.
    pub(crate) fn start(
        engine: Arc<WorkspaceEngine>,
        root: String,
        current: Snapshot,
        counts: ChangeCounts,
        rescans: Rescans,
        publish: Publish,
    ) -> Option<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let listed = Arc::new(Mutex::new(None));
        let check = Arc::new(AtomicBool::new(false));
        let worker = Worker {
            events: engine.subscribe(),
            engine,
            root,
            seen: current.clone(),
            heard: counts,
            shown: (current, counts),
            listed: listed.clone(),
            check: check.clone(),
            next_check: Instant::now(),
            rescans,
            stop: stop.clone(),
            publish,
        };
        let spawned = std::thread::Builder::new()
            .name("workspace-watch".into())
            .spawn(move || worker.run());
        match spawned {
            Ok(thread) => Some(Self {
                stop,
                listed,
                check,
                thread: Some(thread),
            }),
            Err(error) => {
                tracing::error!(%error, "could not start the workspace watch thread");
                None
            }
        }
    }

    /// Tell the thread the views now show a listing a window made itself,
    /// after one of its own changes. The thread compares later listings
    /// with it, so a change another app makes right after, back to what
    /// the thread listed before, still reaches the views.
    pub(crate) fn show(&self, snapshot: &Snapshot, counts: ChangeCounts) {
        let mut listed = self
            .listed
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *listed = Some((snapshot.clone(), counts));
    }

    /// Ask the thread to look soon for changes the watcher missed. Asking
    /// again before it looked asks once.
    pub(crate) fn check_soon(&self) {
        self.check.store(true, Ordering::SeqCst);
    }

    /// Stop the thread and wait for it, so the workspace's files and index
    /// are free once this returns. On the thread itself, as when its
    /// update outlived every window, it only asks the thread to stop.
    pub(crate) fn finish(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take()
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

struct Worker {
    engine: Arc<WorkspaceEngine>,
    /// The engine's announcements since the thread started, which name the
    /// paths each change touched.
    events: Receiver<CoreEvent>,
    root: String,
    /// The thread's own last listing, which the change stream follows.
    seen: Snapshot,
    /// The change counts that listing shows.
    heard: ChangeCounts,
    /// What the views show, or will once the app takes the last update:
    /// the newer of that update and the app's own last listing.
    shown: Listing,
    listed: Arc<Mutex<Option<Listing>>>,
    check: Arc<AtomicBool>,
    /// When the next check may run.
    next_check: Instant,
    rescans: Rescans,
    stop: Arc<AtomicBool>,
    publish: Publish,
}

impl Worker {
    fn run(mut self) {
        let mut last_rescan = Instant::now();
        while !self.stop.load(Ordering::SeqCst) {
            let rescanned = self.wait_and_rescan(&mut last_rescan);
            if rescanned {
                // It found what a check would.
                self.check.store(false, Ordering::SeqCst);
            }
            self.check_if_asked();
            if !rescanned && self.engine.change_counts() == self.heard {
                continue;
            }
            // A rescan may change what no announcement names.
            let listed = self.seen.after(
                self.heard,
                &self.engine,
                &self.root,
                &mut self.events,
                rescanned,
            );
            let (snapshot, counts) = match listed {
                Ok(listing) => listing,
                Err(error) => {
                    tracing::warn!(code = %error.code, "could not list the workspace");
                    continue;
                }
            };
            if !self.show(snapshot, counts) {
                return;
            }
        }
    }

    /// Look for changes the watcher missed, if someone asked and the last
    /// look was long enough ago. The changes it finds are announced as the
    /// watcher's are.
    fn check_if_asked(&mut self) {
        if Instant::now() < self.next_check || !self.check.swap(false, Ordering::SeqCst) {
            return;
        }
        let started = Instant::now();
        let found = self.engine.check_outside_changes();
        let took = started.elapsed();
        // On a slow disk, checks take at most a tenth of the time.
        self.next_check = Instant::now() + CHECK_GAP.max(took * 10);
        match found {
            Ok(changed) => tracing::debug!(
                changed = changed.len(),
                ms = took.as_millis() as u64,
                "checked for outside changes"
            ),
            Err(error) => {
                tracing::warn!(code = %error.code, "could not check for outside changes");
            }
        }
    }

    /// Hand the views `snapshot`, listed at `counts`, and who made the
    /// changes it shows. Returns false once nobody shows the workspace.
    fn show(&mut self, snapshot: Snapshot, counts: ChangeCounts) -> bool {
        self.take_app_listing();
        // The app listed the files after this listing, so the views show
        // a newer state. Its listing doesn't say who made the changes, so
        // the views still hear that from this one, and the changes since
        // then make the next round list again.
        if counts.is_before(self.shown.1) {
            let origins = origins_between(self.heard, counts);
            self.seen = snapshot.clone();
            self.heard = counts;
            if origins.is_empty() {
                return true;
            }
            let tree = FileTree::from_entries(&snapshot.entries);
            return (self.publish)(Update {
                snapshot,
                tree,
                origins,
                counts,
            });
        }
        // Compared with what the views show too: after the app lists the
        // files itself, another app can put them back the way this thread
        // saw them last.
        let stale = snapshot != self.shown.0;
        let mut origins = origins_between(self.heard, counts);
        // Another app's edit of a file outside the index, such as a
        // plain-text file, leaves the listing as it was. The views still
        // hear of it, so an open file shows the edit.
        if snapshot == self.seen && !stale && !origins.contains(&Origin::Outside) {
            self.heard = counts;
            return true;
        }
        // Only another app changes files without a count, so a listing
        // that differs with nothing counted in between shows its change.
        let unannounced = stale && origins_between(self.shown.1, counts).is_empty();
        if (origins.is_empty() || unannounced) && !origins.contains(&Origin::Outside) {
            origins.push(Origin::Outside);
        }
        let tree = FileTree::from_entries(&snapshot.entries);
        self.seen = snapshot.clone();
        self.heard = counts;
        self.shown = (snapshot.clone(), counts);
        (self.publish)(Update {
            snapshot,
            tree,
            origins,
            counts,
        })
    }

    /// Take the app's newest own listing, unless the views will show a
    /// newer one.
    fn take_app_listing(&mut self) {
        let listed = self
            .listed
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        if let Some(listed) = listed
            && !listed.1.is_before(self.shown.1)
        {
            self.shown = listed;
        }
    }

    /// Wait for the native watcher and reconcile what it reports, or sleep
    /// while it can't run. Returns whether a full rescan ran, including the
    /// one that follows events the watcher lost.
    fn wait_and_rescan(&self, last_rescan: &mut Instant) -> bool {
        let watching = self.engine.is_watching();
        let interval = if watching {
            match self.engine.poll_watcher(POLL_WAIT) {
                Ok(poll) if poll.rescanned => {
                    *last_rescan = Instant::now();
                    return true;
                }
                Ok(_) => {}
                Err(error) => {
                    tracing::warn!(code = %error.code, "could not apply outside changes");
                }
            }
            self.rescans.periodic
        } else {
            let left = self
                .rescans
                .without_watcher
                .saturating_sub(last_rescan.elapsed());
            std::thread::sleep(left.min(POLL_WAIT));
            self.rescans.without_watcher
        };
        if last_rescan.elapsed() < interval {
            return false;
        }
        // Without the watcher, the listing that follows walks and
        // reconciles the whole workspace by itself.
        if watching && let Err(error) = self.engine.reconcile() {
            tracing::warn!(code = %error.code, "the full rescan failed");
        }
        *last_rescan = Instant::now();
        true
    }
}

/// Who made the changes counted in `later` and not in `earlier`.
fn origins_between(earlier: ChangeCounts, later: ChangeCounts) -> Vec<Origin> {
    let mut origins = Vec::new();
    if later.own != earlier.own {
        origins.push(Origin::Noura);
    }
    if later.outside != earlier.outside {
        origins.push(Origin::Outside);
    }
    origins
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the disk shows now, from a walk of the whole workspace.
    fn walked(engine: &WorkspaceEngine, root: &str) -> Snapshot {
        engine.list_workspace_entries().unwrap();
        Snapshot::of(engine, root).unwrap().0
    }

    /// The thread lists the files after another app's change, and the app
    /// lists them again after a change of its own before the thread shows
    /// its listing. The views keep the app's newer listing, and still hear
    /// that another app changed the files.
    #[test]
    fn the_views_hear_of_another_app_s_change_the_app_listed_first() {
        let folder = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine = Arc::new(
            WorkspaceEngine::create_with_app_data(folder.path(), app_data.path()).unwrap(),
        );
        let root = engine.root().to_string_lossy().into_owned();
        let (snapshot, counts) = Snapshot::of(&engine, &root).unwrap();
        let published = Arc::new(Mutex::new(Vec::new()));
        let publishing = published.clone();
        let listed = Arc::new(Mutex::new(None));
        let mut worker = Worker {
            events: engine.subscribe(),
            engine: engine.clone(),
            root: root.clone(),
            seen: snapshot.clone(),
            heard: counts,
            shown: (snapshot, counts),
            listed: listed.clone(),
            check: Arc::default(),
            next_check: Instant::now(),
            rescans: Rescans::default(),
            stop: Arc::default(),
            publish: Box::new(move |update: Update| {
                publishing
                    .lock()
                    .unwrap()
                    .push((update.origins, update.counts));
                true
            }),
        };
        let fresh = engine.root().join("Fresh.md");
        std::fs::write(&fresh, "# Fresh\n").unwrap();
        engine.inject_watch_event(vec![fresh]);
        let changed = engine
            .poll_external_changes(Duration::from_millis(100))
            .unwrap();
        assert!(changed.contains(&"Fresh.md".to_owned()), "{changed:?}");
        let (thread_s, thread_counts) = worker
            .seen
            .after(worker.heard, &engine, &root, &mut worker.events, false)
            .unwrap();
        engine.create_file("Own.md", b"# Own\n").unwrap();
        *listed.lock().unwrap() = Some(Snapshot::of(&engine, &root).unwrap());

        assert!(worker.show(thread_s, thread_counts));

        assert_eq!(
            *published.lock().unwrap(),
            [(vec![Origin::Outside], thread_counts)]
        );
    }

    /// After each of Noura's own changes, the listing that follows lists
    /// only the paths the change names, and shows what a full listing
    /// shows. A change no announcement names a path for lists everything.
    #[test]
    fn a_listing_follows_each_change_from_the_paths_it_names() {
        let folder = tempfile::tempdir().unwrap();
        let app_data = tempfile::tempdir().unwrap();
        let engine = WorkspaceEngine::create_with_app_data(folder.path(), app_data.path()).unwrap();
        let root = engine.root().to_string_lossy().into_owned();
        engine.create_file("Plan.md", b"# Plan\n").unwrap();
        engine.create_file("Docs/Spec.md", b"# Spec\n").unwrap();
        let mut events = engine.subscribe();
        let (mut snapshot, mut counts) = Snapshot::of(&engine, &root).unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("photo.png"), b"png").unwrap();
        type Change<'a> = (&'a str, Box<dyn Fn(&WorkspaceEngine) + 'a>);
        let changes: Vec<Change> = vec![
            (
                "a note in a new folder",
                Box::new(|engine| {
                    engine
                        .create_file("Garden/Beds/North.md", b"# North\n")
                        .unwrap();
                }),
            ),
            (
                "a folder",
                Box::new(|engine| engine.create_folder("Empty").unwrap()),
            ),
            (
                "a move",
                Box::new(|engine| engine.move_file("Plan.md", "Garden/Plan.md").unwrap()),
            ),
            (
                "a folder move",
                Box::new(|engine| engine.move_folder("Garden", "Yard").unwrap()),
            ),
            (
                "a copy",
                Box::new(|engine| {
                    engine
                        .copy_file("Docs/Spec.md", "Docs/Spec copy.md")
                        .unwrap()
                }),
            ),
            (
                "an import",
                Box::new(|engine| {
                    engine
                        .import_external(&[outside.path().join("photo.png")], "Docs")
                        .unwrap();
                }),
            ),
            (
                "a trashed folder",
                Box::new(|engine| {
                    engine.trash_path("Docs").unwrap();
                }),
            ),
        ];
        for (what, change) in changes {
            change(&engine);
            let full = engine.full_listings_for_testing();
            (snapshot, counts) = snapshot
                .after(counts, &engine, &root, &mut events, false)
                .unwrap();
            assert_eq!(
                engine.full_listings_for_testing(),
                full,
                "{what} listed everything"
            );
            assert_eq!(snapshot, walked(&engine, &root), "{what}");
        }

        // A rescan shows a file the watcher missed. The rescan walked the
        // workspace, so the listing doesn't again. The platform may still
        // report the file after the rescan, and then the listing walks to be
        // safe, so another file gets a turn.
        let mut listed_once = false;
        for turn in 0..10 {
            let missed = format!("Missed {turn}.md");
            std::fs::write(engine.root().join(missed), "# Missed\n").unwrap();
            engine.reconcile().unwrap();
            let full = engine.full_listings_for_testing();
            (snapshot, counts) = snapshot
                .after(counts, &engine, &root, &mut events, true)
                .unwrap();
            listed_once = engine.full_listings_for_testing() == full;
            assert_eq!(snapshot, walked(&engine, &root));
            if listed_once {
                break;
            }
        }
        assert!(listed_once, "each listing after a rescan walked again");

        // A change whose paths `events` missed walks.
        let mut late = engine.subscribe();
        engine.create_file("Late.md", b"# Late\n").unwrap();
        while late.try_recv().is_ok() {}
        let mut events = late;
        engine.create_file("Later.md", b"# Later\n").unwrap();
        let full = engine.full_listings_for_testing();
        let (snapshot, _) = snapshot
            .after(counts, &engine, &root, &mut events, false)
            .unwrap();
        assert_eq!(engine.full_listings_for_testing(), full + 1);
        assert_eq!(snapshot, walked(&engine, &root));
    }
}

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

use notify::event::{AccessKind, AccessMode, ModifyKind};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::{CoreError, ErrorCategory, Result};

/// Capacity of the queue between the native watcher thread and the poller.
const QUEUE_CAPACITY: usize = 1024;

/// A drain that finds this many events queued at once takes it for a
/// burst, such as a git checkout or a cloud download, and waits for it to
/// settle. Fewer events return at once, so the views follow a single edit
/// without delay.
const BURST_EVENTS: usize = 32;

/// How a drain waits for a burst to settle.
#[derive(Clone, Copy, Debug)]
struct Settle {
    /// A burst has settled when no event arrives for this long.
    quiet: Duration,
    /// The longest a drain keeps taking events once a burst shows.
    max: Duration,
    /// How long a drain that ends on one name of a renamed file waits for
    /// the other, which macOS reports on its own.
    other_name: Duration,
}

const SETTLE: Settle = Settle {
    quiet: Duration::from_millis(150),
    max: Duration::from_secs(1),
    other_name: Duration::from_millis(50),
};

/// More distinct paths than this in one batch cost more to check one by
/// one than a full rescan, so the batch counts as lost.
const MAX_BATCH_PATHS: usize = 1024;

/// How long opening a workspace waits for the native watcher. macOS starts
/// one in a few milliseconds, or in seconds while its event service is busy.
const START_WAIT: Duration = Duration::from_millis(100);

/// Whether [`WatchCoordinator::start`] gives up waiting after
/// [`START_WAIT`]. Tests wait for the watcher, so a busy computer doesn't
/// change what they count, unless a test asks for the app's own limit.
#[cfg(any(test, feature = "test-hooks"))]
static LIMIT_START_WAIT: AtomicBool = AtomicBool::new(false);

/// Test hook: wait for native watchers no longer than the app does, in the
/// whole process.
#[cfg(feature = "test-hooks")]
pub fn limit_watch_start_wait() {
    LIMIT_START_WAIT.store(true, Ordering::SeqCst);
}

/// A failure tests can force on the native watcher, to check that callers
/// fall back to full rescans.
#[cfg(any(test, feature = "test-hooks"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchFault {
    /// The watcher stops, as when the platform can't start one.
    Unavailable,
    /// Every native event is lost and reported as an overflow, as when the
    /// queue fills or the platform asks for a rescan.
    Overflow,
    /// Every native event is lost without a report.
    Silent,
}

#[cfg(any(test, feature = "test-hooks"))]
const NO_FAULT: u8 = 0;
#[cfg(any(test, feature = "test-hooks"))]
const LOSE_AND_REPORT: u8 = 1;
#[cfg(any(test, feature = "test-hooks"))]
const LOSE_SILENTLY: u8 = 2;

/// Watches the workspace and hands coalesced paths to the reconciler.
///
/// Watching is an optimization: the periodic full rescan stays authoritative.
/// When the native watcher cannot start (for example when inotify runs out of
/// watches) the coordinator runs in reduced mode and callers rescan instead.
/// When the queue overflows or the platform asks for a rescan, the
/// coordinator records it so the next poll reconciles the whole workspace
/// instead of silently losing changes.
pub struct WatchCoordinator {
    native: Arc<Mutex<Native>>,
    receiver: Mutex<mpsc::Receiver<notify::Result<Event>>>,
    overflowed: Arc<AtomicBool>,
    available: Arc<AtomicBool>,
    /// The platform hasn't said yet whether its watcher runs.
    starting: Arc<AtomicBool>,
    settle: Settle,
    #[cfg(any(test, feature = "test-hooks"))]
    fault: Arc<std::sync::atomic::AtomicU8>,
    #[cfg(any(test, feature = "test-hooks"))]
    injector: mpsc::SyncSender<notify::Result<Event>>,
    #[cfg(any(test, feature = "test-hooks"))]
    on_event: Arc<dyn Fn(&Event) + Send + Sync>,
}

/// What a native watcher calls for each event.
type Handler = Box<dyn FnMut(notify::Result<Event>) + Send>;

/// Watch `root` with the platform's own watcher.
///
/// notify's kqueue watcher opens one file descriptor per watched file and
/// folder, and iOS keeps a soft limit near 256 descriptors for the whole
/// app. No watcher runs there: periodic rescans and the host's file
/// presenter notice changes.
pub(crate) fn watch(root: &Path, handler: Handler) -> notify::Result<RecommendedWatcher> {
    if cfg!(target_os = "ios") {
        return Err(notify::Error::generic("iOS runs no watcher"));
    }
    let mut watcher = RecommendedWatcher::new(BoxedHandler(handler), Config::default())?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

struct BoxedHandler(Handler);

impl notify::EventHandler for BoxedHandler {
    fn handle_event(&mut self, event: notify::Result<Event>) {
        (self.0)(event);
    }
}

/// The platform's watcher, which its own thread starts.
#[derive(Default)]
struct Native {
    watcher: Option<RecommendedWatcher>,
    /// The coordinator went away, so a watcher that starts now stops.
    closed: bool,
}

impl Drop for WatchCoordinator {
    fn drop(&mut self) {
        let watcher = {
            let mut native = self.native.lock().unwrap_or_else(|held| held.into_inner());
            native.closed = true;
            native.watcher.take()
        };
        drop(watcher);
    }
}

impl WatchCoordinator {
    /// Start watching `root`, and wait until the platform does. `on_event` runs on the watcher thread for every
    /// native event before it is queued; it must be cheap and must not block.
    pub fn new(root: &Path, on_event: impl Fn(&Event) + Send + Sync + 'static) -> Self {
        Self::start_within(root, on_event, || {}, None, watch)
    }

    /// Start watching `root`, but wait for the platform only briefly. Until
    /// its watcher runs, [`Self::is_available`] says no. Nobody saw what
    /// changed before a late start, so it counts as lost events, and
    /// `on_late` runs before the watcher shows as available.
    pub(crate) fn start(
        root: &Path,
        on_event: impl Fn(&Event) + Send + Sync + 'static,
        on_late: impl FnOnce() + Send + 'static,
    ) -> Self {
        #[cfg(any(test, feature = "test-hooks"))]
        let wait = LIMIT_START_WAIT
            .load(Ordering::SeqCst)
            .then_some(START_WAIT);
        #[cfg(not(any(test, feature = "test-hooks")))]
        let wait = Some(START_WAIT);
        Self::start_within(root, on_event, on_late, wait, watch)
    }

    /// [`Self::start`], waiting at most `wait` for `open`, or until it
    /// returns for `None`.
    pub(crate) fn start_within(
        root: &Path,
        on_event: impl Fn(&Event) + Send + Sync + 'static,
        on_late: impl FnOnce() + Send + 'static,
        wait: Option<Duration>,
        open: impl FnOnce(&Path, Handler) -> notify::Result<RecommendedWatcher> + Send + 'static,
    ) -> Self {
        let (sender, receiver) = mpsc::sync_channel(QUEUE_CAPACITY);
        let overflowed = Arc::new(AtomicBool::new(false));
        let flag = overflowed.clone();
        #[cfg(any(test, feature = "test-hooks"))]
        let on_event = Arc::new(on_event);
        #[cfg(any(test, feature = "test-hooks"))]
        let reported = on_event.clone();
        #[cfg(any(test, feature = "test-hooks"))]
        let injector = sender.clone();
        #[cfg(any(test, feature = "test-hooks"))]
        let fault = Arc::new(std::sync::atomic::AtomicU8::new(NO_FAULT));
        #[cfg(any(test, feature = "test-hooks"))]
        let forced = fault.clone();
        let handler: Handler = Box::new(move |event: notify::Result<Event>| {
            #[cfg(any(test, feature = "test-hooks"))]
            match forced.load(Ordering::SeqCst) {
                LOSE_AND_REPORT => return flag.store(true, Ordering::SeqCst),
                LOSE_SILENTLY => return,
                _ => {}
            }
            if event.as_ref().is_ok_and(only_read) {
                return;
            }
            // A rescan request is noticed when the poller drains it.
            match &event {
                Ok(event) => on_event(event),
                Err(_) => flag.store(true, Ordering::SeqCst),
            }
            if sender.try_send(event).is_err() {
                flag.store(true, Ordering::SeqCst);
            }
        });

        let native = Arc::new(Mutex::new(Native::default()));
        let available = Arc::new(AtomicBool::new(false));
        let starting = Arc::new(AtomicBool::new(true));
        // Set by whoever comes first: the opening that stops waiting, or
        // the watcher that started in time.
        let decided = Arc::new(AtomicBool::new(false));
        let (started, start) = mpsc::sync_channel(1);
        let opening = {
            let (root, native, available) = (root.to_owned(), native.clone(), available.clone());
            let (overflowed, decided) = (overflowed.clone(), decided.clone());
            let starting = starting.clone();
            #[cfg(any(test, feature = "test-hooks"))]
            let fault = fault.clone();
            move || {
                let watcher = open(&root, handler).inspect_err(|error| {
                    tracing::warn!(
                        %error,
                        "filesystem watcher unavailable; relying on periodic rescans"
                    );
                });
                if let Ok(watcher) = watcher {
                    let mut native = native.lock().unwrap_or_else(|held| held.into_inner());
                    if native.closed {
                        drop(native);
                        drop(watcher);
                        return;
                    }
                    native.watcher = Some(watcher);
                    if decided.swap(true, Ordering::SeqCst) {
                        overflowed.store(true, Ordering::SeqCst);
                        on_late();
                    }
                    // A fault a test forced meanwhile stays.
                    #[cfg(any(test, feature = "test-hooks"))]
                    let runs = fault.load(Ordering::SeqCst) == NO_FAULT;
                    #[cfg(not(any(test, feature = "test-hooks")))]
                    let runs = true;
                    if runs {
                        available.store(true, Ordering::SeqCst);
                    }
                }
                starting.store(false, Ordering::SeqCst);
                let _ = started.send(());
            }
        };
        let thread = std::thread::Builder::new().name("watch-start".to_owned());
        match thread.spawn(opening) {
            Ok(_) => {
                let in_time = match wait {
                    Some(wait) => start.recv_timeout(wait).is_ok(),
                    None => start.recv().is_ok(),
                };
                // A watcher that started just now still came in time.
                if !in_time && !decided.swap(true, Ordering::SeqCst) {
                    tracing::info!("the filesystem watcher starts late; rescanning until it runs");
                }
            }
            Err(error) => {
                starting.store(false, Ordering::SeqCst);
                tracing::warn!(%error, "no thread to start the filesystem watcher");
            }
        }
        Self {
            native,
            available,
            starting,
            settle: SETTLE,
            receiver: Mutex::new(receiver),
            overflowed,
            #[cfg(any(test, feature = "test-hooks"))]
            fault,
            #[cfg(any(test, feature = "test-hooks"))]
            injector,
            #[cfg(any(test, feature = "test-hooks"))]
            on_event: reported,
        }
    }

    /// Whether native change notifications are flowing. When false, readers
    /// must rescan instead of trusting that the index is current.
    pub fn is_available(&self) -> bool {
        self.available.load(Ordering::SeqCst)
    }

    /// Whether the native watcher can't run, rather than not running yet.
    /// While it starts, what the opening read stays good enough to show:
    /// once it runs, everything is checked again.
    pub(crate) fn is_down(&self) -> bool {
        // Read in this order: a start sets `available` before it ends.
        !self.starting.load(Ordering::SeqCst) && !self.is_available()
    }

    /// Test hook: make the native watcher fail from now on.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn force_fault(&self, fault: WatchFault) {
        let (available, effect) = match fault {
            WatchFault::Unavailable => (false, LOSE_SILENTLY),
            WatchFault::Overflow => (true, LOSE_AND_REPORT),
            WatchFault::Silent => (true, LOSE_SILENTLY),
        };
        self.fault.store(effect, Ordering::SeqCst);
        self.starting.store(false, Ordering::SeqCst);
        self.available.store(available, Ordering::SeqCst);
    }

    /// Test hook: queue one native event that names `paths`, as the
    /// platform would.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn inject(&self, paths: Vec<PathBuf>) {
        let event = paths
            .into_iter()
            .fold(Event::new(notify::EventKind::Any), Event::add_path);
        if self.injector.try_send(Ok(event)).is_err() {
            self.overflowed.store(true, Ordering::SeqCst);
        }
    }

    /// Test hook: [`Self::inject`] an event after running the callback that
    /// a native one runs as it arrives, before any drain.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn report(&self, paths: Vec<PathBuf>) {
        let event = paths
            .iter()
            .cloned()
            .fold(Event::new(notify::EventKind::Any), Event::add_path);
        (self.on_event)(&event);
        self.inject(paths);
    }

    /// Test hook: queue one native event that asks for a full rescan, as
    /// the platform does when it lost track of changes.
    #[cfg(any(test, feature = "test-hooks"))]
    pub fn inject_rescan_request(&self) {
        let event = Event::new(notify::EventKind::Other).set_flag(notify::event::Flag::Rescan);
        if self.injector.try_send(Ok(event)).is_err() {
            self.overflowed.store(true, Ordering::SeqCst);
        }
    }

    /// Report and clear a lost-event condition (queue overflow, a native
    /// rescan request, or a watcher error) since the last call.
    pub fn take_overflow(&self) -> bool {
        self.overflowed.swap(false, Ordering::SeqCst)
    }

    /// Wait up to `wait` for the first event, then take every queued event.
    /// When that makes a burst of [`BURST_EVENTS`] or more, keep taking
    /// events until none arrives for 150 ms, for at most a second. Returns the distinct paths in sorted order. A batch
    /// of more than [`MAX_BATCH_PATHS`] paths returns none and counts as an
    /// overflow.
    pub fn drain_coalesced(&self, wait: Duration) -> Result<Vec<PathBuf>> {
        let receiver = self.receiver.lock().map_err(|_| {
            CoreError::new(
                "watcher_lock_unavailable",
                ErrorCategory::Transient,
                "The filesystem watcher is unavailable",
                "watcher_poll",
            )
        })?;
        if !self.is_available() {
            drop(receiver);
            std::thread::sleep(wait);
            return Ok(Vec::new());
        }
        let mut paths = BTreeSet::new();
        let first_by = Instant::now() + wait;
        let mut events = 0;
        // Set once a burst shows. Events that arrive after this limit wait
        // for the next drain.
        let mut settle_by: Option<Instant> = None;
        // The last event named one side of a rename whose other side hasn't
        // come.
        let mut half_renamed = false;
        loop {
            let event = match (events, settle_by) {
                (0, _) => receiver.recv_timeout(first_by.saturating_duration_since(Instant::now())),
                (count, None) if count >= BURST_EVENTS => {
                    settle_by = Some(Instant::now() + self.settle.max);
                    continue;
                }
                (_, None) => match receiver.try_recv() {
                    Ok(event) => Ok(event),
                    Err(_) if half_renamed => receiver.recv_timeout(self.settle.other_name),
                    Err(_) => break,
                },
                (_, Some(limit)) => {
                    let now = Instant::now();
                    if now >= limit {
                        break;
                    }
                    receiver.recv_timeout(self.settle.quiet.min(limit - now))
                }
            };
            let Ok(event) = event else {
                break;
            };
            events += 1;
            half_renamed = event.as_ref().is_ok_and(one_name) && !half_renamed;
            self.take(event, &mut paths);
        }
        Ok(self.batch(paths))
    }

    /// Take the events already queued, without waiting.
    pub fn drain_queued(&self) -> Result<Vec<PathBuf>> {
        let receiver = self.receiver.lock().map_err(|_| {
            CoreError::new(
                "watcher_lock_unavailable",
                ErrorCategory::Transient,
                "The filesystem watcher is unavailable",
                "watcher_poll",
            )
        })?;
        let mut paths = BTreeSet::new();
        while let Ok(event) = receiver.try_recv() {
            self.take(event, &mut paths);
        }
        Ok(self.batch(paths))
    }

    fn take(&self, event: notify::Result<Event>, paths: &mut BTreeSet<PathBuf>) {
        match event {
            Ok(event) => {
                // The platform lost track of changes and asks for a full
                // rescan.
                if event.need_rescan() {
                    self.overflowed.store(true, Ordering::SeqCst);
                }
                paths.extend(event.paths);
            }
            // An unreadable event loses paths; reconcile everything.
            Err(_) => self.overflowed.store(true, Ordering::SeqCst),
        }
    }

    /// `paths` in order, or none when there are too many to check one by
    /// one.
    fn batch(&self, paths: BTreeSet<PathBuf>) -> Vec<PathBuf> {
        if paths.len() > MAX_BATCH_PATHS {
            self.overflowed.store(true, Ordering::SeqCst);
            return Vec::new();
        }
        paths.into_iter().collect()
    }

    /// Test hook: behave as if the native queue overflowed.
    #[cfg(test)]
    pub(crate) fn simulate_overflow(&self) {
        self.overflowed.store(true, Ordering::SeqCst);
    }

    #[cfg(test)]
    fn from_receiver(receiver: mpsc::Receiver<notify::Result<Event>>) -> Self {
        Self::settling(receiver, SETTLE)
    }

    /// A coordinator over `receiver` that waits for bursts as `settle`
    /// says, so a test can make the wait longer than any thread's delay.
    #[cfg(test)]
    fn settling(receiver: mpsc::Receiver<notify::Result<Event>>, settle: Settle) -> Self {
        Self {
            native: Arc::default(),
            starting: Arc::default(),
            receiver: Mutex::new(receiver),
            overflowed: Arc::new(AtomicBool::new(false)),
            available: Arc::new(AtomicBool::new(true)),
            settle,
            fault: Arc::new(std::sync::atomic::AtomicU8::new(NO_FAULT)),
            injector: mpsc::sync_channel(1).0,
            on_event: Arc::new(|_| {}),
        }
    }
}

/// Whether `event` names only one side of a rename.
fn one_name(event: &Event) -> bool {
    matches!(event.kind, EventKind::Modify(ModifyKind::Name(_))) && event.paths.len() == 1
}

/// Whether `event` only says something opened or read a file. Linux reports
/// each open, and treating Noura's own reads as changes would rescan forever.
fn only_read(event: &Event) -> bool {
    matches!(event.kind, EventKind::Access(access) if access != AccessKind::Close(AccessMode::Write))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn watcher_starts_for_a_workspace() {
        let root = tempdir().unwrap();
        assert!(WatchCoordinator::new(root.path(), |_| {}).is_available());
    }

    #[test]
    fn a_missing_root_runs_in_reduced_mode_instead_of_failing() {
        let root = tempdir().unwrap();
        let watcher = WatchCoordinator::new(&root.path().join("missing"), |_| {});
        assert!(!watcher.is_available());
        assert!(watcher.is_down());
        assert!(
            watcher
                .drain_coalesced(Duration::from_millis(1))
                .unwrap()
                .is_empty()
        );
    }

    /// Opening goes on while the platform is slow to start its watcher, and
    /// what changed meanwhile counts as lost once it runs.
    #[test]
    fn a_late_start_holds_nothing_up_and_counts_as_lost_events() {
        let root = tempdir().unwrap();
        let (go, gate) = mpsc::channel::<()>();
        let (told, late) = mpsc::channel();
        let watcher = WatchCoordinator::start_within(
            root.path(),
            |_| {},
            move || told.send(()).unwrap(),
            Some(Duration::from_millis(1)),
            move |root, handler| {
                gate.recv().unwrap();
                watch(root, handler)
            },
        );
        assert!(!watcher.is_available());
        assert!(!watcher.is_down());
        assert!(!watcher.take_overflow());

        go.send(()).unwrap();
        late.recv_timeout(Duration::from_secs(60)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(60);
        while !watcher.is_available() {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(watcher.take_overflow());
    }

    /// A watcher that starts after its workspace closed stops again.
    #[test]
    fn a_start_that_ends_after_closing_keeps_no_watcher() {
        let root = tempdir().unwrap();
        let (go, gate) = mpsc::channel::<()>();
        let watcher = WatchCoordinator::start_within(
            root.path(),
            |_| {},
            || {},
            Some(Duration::from_millis(1)),
            move |root, handler| {
                gate.recv().unwrap();
                watch(root, handler)
            },
        );
        let native = watcher.native.clone();
        drop(watcher);
        go.send(()).unwrap();
        // The starting thread lets go of its half once it is done.
        let deadline = Instant::now() + Duration::from_secs(60);
        while Arc::strong_count(&native) > 1 {
            assert!(Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(native.lock().unwrap().watcher.is_none());
    }

    #[test]
    fn reading_a_file_is_no_change() {
        let root = tempdir().unwrap();
        let file = root.path().join("Note.md");
        let watcher = WatchCoordinator::new(root.path(), |_| {});
        std::fs::write(&file, "text").unwrap();
        // Wait for the setup write's events (FSEvents on macOS can deliver
        // them after 300 ms under load), then drain until quiet.
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut saw_write = false;
        while Instant::now() < deadline {
            if watcher
                .drain_coalesced(Duration::from_millis(300))
                .unwrap()
                .is_empty()
            {
                if saw_write || !watcher.is_available() {
                    break;
                }
            } else {
                saw_write = true;
            }
        }

        std::fs::read(&file).unwrap();

        assert!(
            watcher
                .drain_coalesced(Duration::from_millis(300))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn only_reads_are_left_out_and_a_finished_write_stays() {
        let event = |access| Event::new(EventKind::Access(access));
        assert!(only_read(&event(AccessKind::Open(AccessMode::Any))));
        assert!(only_read(&event(AccessKind::Read)));
        assert!(only_read(&event(AccessKind::Close(AccessMode::Read))));
        assert!(!only_read(&event(AccessKind::Close(AccessMode::Write))));
        assert!(!only_read(&Event::new(EventKind::Any)));
    }

    #[test]
    fn watcher_coalesces_duplicate_and_editor_replacement_events() {
        let (sender, receiver) = mpsc::sync_channel(16);
        let temporary = PathBuf::from("/workspace/.note.md.tmp");
        let destination = PathBuf::from("/workspace/note.md");
        sender
            .send(Ok(Event::new(EventKind::Any).add_path(temporary.clone())))
            .unwrap();
        sender
            .send(Ok(Event::new(EventKind::Any).add_path(temporary.clone())))
            .unwrap();
        sender
            .send(Ok(Event::new(EventKind::Any).add_path(destination.clone())))
            .unwrap();
        drop(sender);

        let watcher = WatchCoordinator::from_receiver(receiver);
        let paths = watcher.drain_coalesced(Duration::from_secs(1)).unwrap();
        assert_eq!(paths, vec![temporary, destination]);
        assert!(!watcher.take_overflow());
    }

    fn path_event(path: &str) -> notify::Result<Event> {
        Ok(Event::new(EventKind::Any).add_path(PathBuf::from(path)))
    }

    /// A settle wait no thread's delay outlasts, so a test that ends the
    /// burst by dropping its sender never waits for it.
    const PATIENT: Settle = Settle {
        quiet: Duration::from_secs(60),
        max: Duration::from_secs(120),
        other_name: Duration::from_secs(60),
    };

    #[test]
    fn a_burst_with_short_pauses_comes_out_as_one_batch() {
        let (sender, receiver) = mpsc::sync_channel(BURST_EVENTS * 4);
        for index in 0..BURST_EVENTS {
            sender.send(path_event(&format!("/w/{index}.md"))).unwrap();
        }
        // A pause well inside the quiet time, however late this thread
        // runs. Dropping the sender then ends the drain.
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            sender.send(path_event("/w/late.md")).unwrap();
        });
        let watcher = WatchCoordinator::settling(receiver, PATIENT);
        let paths = watcher.drain_coalesced(Duration::from_secs(1)).unwrap();
        writer.join().unwrap();
        assert_eq!(paths.len(), BURST_EVENTS + 1);
        assert!(paths.contains(&PathBuf::from("/w/late.md")));
    }

    fn rename_event(path: &str) -> notify::Result<Event> {
        let kind = EventKind::Modify(ModifyKind::Name(notify::event::RenameMode::Any));
        Ok(Event::new(kind).add_path(PathBuf::from(path)))
    }

    /// macOS reports the two names of a renamed file on their own. A drain
    /// that starts between them returns both, and stops waiting once it
    /// has them.
    #[test]
    fn both_names_of_a_rename_come_out_together() {
        let (sender, receiver) = mpsc::sync_channel(4);
        sender.send(rename_event("/w/old.md")).unwrap();
        let writer = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            sender.send(rename_event("/w/new.md")).unwrap();
            sender
        });
        let watcher = WatchCoordinator::settling(receiver, PATIENT);
        let started = Instant::now();
        let paths = watcher.drain_coalesced(Duration::from_secs(1)).unwrap();
        assert_eq!(
            paths,
            [PathBuf::from("/w/new.md"), PathBuf::from("/w/old.md")]
        );
        assert!(started.elapsed() < PATIENT.other_name / 2);
        drop(writer.join().unwrap());
    }

    #[test]
    fn a_single_edit_comes_out_without_waiting_for_quiet() {
        let (sender, receiver) = mpsc::sync_channel(4);
        sender.send(path_event("/w/a.md")).unwrap();
        let watcher = WatchCoordinator::settling(receiver, PATIENT);
        let started = Instant::now();
        let paths = watcher.drain_coalesced(Duration::from_secs(1)).unwrap();
        assert_eq!(paths, [PathBuf::from("/w/a.md")]);
        assert!(
            started.elapsed() < PATIENT.quiet / 2,
            "{:?}",
            started.elapsed()
        );
        drop(sender);
    }

    #[test]
    fn an_endless_burst_still_ends_the_drain_at_the_settle_limit() {
        let (sender, receiver) = mpsc::sync_channel(BURST_EVENTS * 4);
        for index in 0..BURST_EVENTS {
            sender
                .send(path_event(&format!("/w/first {index}.md")))
                .unwrap();
        }
        let stop = Arc::new(AtomicBool::new(false));
        let writer = std::thread::spawn({
            let stop = stop.clone();
            move || {
                let mut index = 0;
                while !stop.load(Ordering::SeqCst) {
                    let _ = sender.try_send(path_event(&format!("/w/{index}.md")));
                    index += 1;
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        });
        // Events never pause for the quiet time, so only the limit ends
        // the drain.
        let settle = Settle {
            quiet: Duration::from_secs(60),
            max: Duration::from_millis(300),
            other_name: Duration::ZERO,
        };
        let watcher = WatchCoordinator::settling(receiver, settle);
        let started = Instant::now();
        let paths = watcher.drain_coalesced(Duration::from_secs(1)).unwrap();
        let took = started.elapsed();
        stop.store(true, Ordering::SeqCst);
        writer.join().unwrap();
        assert!(!paths.is_empty());
        assert!(took >= settle.max, "{took:?}");
        assert!(took < settle.quiet / 2, "{took:?}");
    }

    #[test]
    fn a_batch_of_too_many_paths_requests_a_full_reconcile() {
        let (sender, receiver) = mpsc::sync_channel(MAX_BATCH_PATHS + 1);
        for index in 0..=MAX_BATCH_PATHS {
            sender.send(path_event(&format!("/w/{index}.md"))).unwrap();
        }
        drop(sender);
        let watcher = WatchCoordinator::from_receiver(receiver);
        assert!(
            watcher
                .drain_coalesced(Duration::from_millis(10))
                .unwrap()
                .is_empty()
        );
        assert!(watcher.take_overflow());
    }

    #[test]
    fn an_event_error_requests_a_full_reconcile() {
        let (sender, receiver) = mpsc::sync_channel(4);
        sender
            .send(Err(notify::Error::generic("queue overflow")))
            .unwrap();
        drop(sender);
        let watcher = WatchCoordinator::from_receiver(receiver);
        assert!(
            watcher
                .drain_coalesced(Duration::from_millis(10))
                .unwrap()
                .is_empty()
        );
        assert!(watcher.take_overflow());
        assert!(!watcher.take_overflow());
    }

    #[test]
    fn a_platform_rescan_request_requests_a_full_reconcile() {
        let (sender, receiver) = mpsc::sync_channel(4);
        sender
            .send(Ok(
                Event::new(EventKind::Other).set_flag(notify::event::Flag::Rescan)
            ))
            .unwrap();
        drop(sender);
        let watcher = WatchCoordinator::from_receiver(receiver);
        watcher.drain_coalesced(Duration::from_millis(10)).unwrap();
        assert!(watcher.take_overflow());
        assert!(!watcher.take_overflow());
    }

    #[test]
    fn a_full_queue_sets_the_overflow_flag() {
        let root = tempdir().unwrap();
        let watcher = WatchCoordinator::new(root.path(), |_| {});
        // Fill well past the queue capacity without draining it.
        for index in 0..(QUEUE_CAPACITY + 200) {
            std::fs::write(root.path().join(format!("{index}.md")), b"x").unwrap();
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while !watcher.overflowed.load(Ordering::SeqCst) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(watcher.take_overflow());
    }
}

//! What starts Orbs without you, while Noura is open on this device:
//! schedule triggers, the events plugins emit, and the runs a quit left
//! `running`. A thread of its own checks every 30 seconds, and at once
//! when an event arrives.
//!
//! The design borrows from IronClaw's and ZeroClaw's schedulers (see
//! `docs/provenance/orbs-design.md`): a key names each firing, so a run
//! starts once for it whatever restarts or rebuilt indexes come between;
//! one run at a time works per Orb; and the schedules missed while Noura
//! was closed catch up as one run, at the last time they missed. Noura
//! keeps the keys in run records, which are workspace files, so a deleted
//! index rebuilds them.
//!
//! When you haven't used Noura for [`INACTIVE_AFTER`], Noura holds every
//! Orb's triggers until you say whether to keep them running, as Grok Bot
//! does. The hold and the time you were last active are this device's, in
//! its app data.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet, VecDeque},
    path::Path,
    sync::{Arc, Condvar, Mutex, Weak},
    time::{Duration, Instant, SystemTime},
};

use jiff::{SignedDuration, Timestamp};
use plugin_host::{EventDeclaration, PluginEvents, ServiceError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use workspace_format::{
    orb::{self, StartedBy, Trigger},
    run_log::{ChangeState, RunLog},
};

use super::{
    INTERRUPTED, Listed, ORBS_PLUGIN, OrbJob, Start, decide_record, list, runs,
    stopped_while_queued, update_record,
};
use crate::ai::run::lease::{LeaseSite, Taken};
use crate::ai::run::turns::Turn;
use crate::ai::{
    Ai, Record, lock,
    run::machine::{Ending, Limits},
    service_error,
};
use crate::session::WindowKey;
use crate::store::JsonStore;
use workspace_format::grants::Executors;

/// How often the runner checks the triggers while Noura is open.
const TICK: Duration = Duration::from_secs(30);

/// How long after a workspace opens the runner waits before it takes up
/// the runs a quit left and catches up on schedules, so the plugins whose
/// tools those runs offer are running.
const STARTUP_GRACE: Duration = Duration::from_secs(10);

/// The same while Noura doesn't know yet which device this is, as before it
/// reached the sync server: the runs may be another device's.
const UNSURE_GRACE: Duration = Duration::from_secs(30);

/// How long without you before Noura holds every Orb's triggers.
pub(crate) const INACTIVE_AFTER: SignedDuration = SignedDuration::from_hours(7 * 24);

/// How long each rank among an Orb's executors waits before it takes a
/// trigger's run (sync-v2.md §34).
pub(crate) const RANK_WAIT: Duration = Duration::from_secs(5);

/// How often a device that waits its rank looks whether Noura is closing.
const RANK_LOOK: Duration = Duration::from_millis(100);

/// The most runs triggers start for one Orb in an hour.
const RUNS_PER_HOUR: usize = 20;

/// How long an event waits for an Orb that is still working.
const EVENT_WAIT: SignedDuration = SignedDuration::from_hours(1);

/// The most events that wait at once.
const MAX_EVENTS: usize = 64;

/// How long a changed file must hold still before it starts a run, so a
/// save that lands in pieces counts once.
const WATCH_SETTLE: Duration = Duration::from_secs(5);

/// How long nobody may type in a note before its change counts, unless
/// the note closes first: Noura saves as you type, so every pause looks
/// like a finished change.
const TYPING_PAUSE: SignedDuration = SignedDuration::from_mins(2);

/// The most changed files that wait at once.
const MAX_WATCHED: usize = 128;

/// How often Noura tries to write how a run ended, or to take up the runs
/// a quit left, while the disk refuses: about five minutes of checks.
pub(in crate::ai) const RECORD_TRIES: u32 = 10;

/// What stands for the content of a file that's gone.
const GONE: &str = "deleted";

/// The file in the app data folder that holds when you last used Noura
/// and whether Orbs' triggers are held.
const ACTIVITY_FILE: &str = "ai/orbs.json";

/// The file in the app data folder that holds the changed files that wait
/// for their Orbs, so a quit loses none.
const WAITING_FILE: &str = "ai/orb-watches.json";

/// The changed files that wait in each workspace, by workspace ID.
type WaitingFiles = BTreeMap<String, BTreeSet<String>>;

/// When you last used Noura on this device, and since when Noura holds the
/// Orbs' triggers, as RFC 3339 instants.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Activity {
    #[serde(default)]
    last_active: Option<String>,
    #[serde(default)]
    held_since: Option<String>,
}

/// An event a plugin emitted, waiting for the Orbs its triggers start.
#[derive(Debug, Clone)]
struct Pending {
    /// `<plugin>.<event>`.
    name: String,
    /// What happened, as the plugin's manifest says.
    title: String,
    object: Option<String>,
    at: Timestamp,
    /// The Orbs it started, or that can't take it.
    done: HashSet<String>,
}

/// What the disk shows at a watched path, without reading the file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Sight {
    File(u64, Option<SystemTime>),
    Gone,
}

/// A changed file, waiting for the Orbs that watch it.
#[derive(Debug, Clone)]
struct WatchedFile {
    /// When its first report came, or when the typing in it stopped.
    at: Timestamp,
    /// The last check found someone typing in it.
    typing: bool,
    /// What the last check saw, and since when.
    sight: Option<(Sight, Timestamp)>,
    /// The first 16 hex digits of its revision, or [`GONE`], once it held
    /// still.
    content: Option<String>,
    /// The Orbs that had their turn for this content.
    done: HashSet<String>,
}

/// A note someone types in.
#[derive(Debug)]
struct Typing {
    /// The window you type in, or `None` for another device.
    window: Option<WindowKey>,
    path: String,
    /// The paths the note had while you typed, before you renamed it.
    was: Vec<String>,
    last: Timestamp,
}

/// The runs a quit left `running`, and how far Noura is with them.
#[derive(Debug, Default)]
enum LeftRuns {
    /// Noura hasn't looked for them yet.
    #[default]
    Unknown,
    /// These still say `running`, as the disk refused a write or the
    /// records couldn't be listed (`None`). Noura tried `tries` times, and
    /// last at `last`.
    Refused {
        runs: Option<HashSet<String>>,
        tries: u32,
        last: Instant,
    },
    /// Noura took up the ones it could.
    Done,
}

impl LeftRuns {
    /// Whether the next check looks at them. A check that an event brought
    /// early leaves the disk its time.
    fn due(&self, early: bool) -> bool {
        match self {
            Self::Unknown => true,
            Self::Refused { last, .. } => !early || last.elapsed() >= TICK,
            Self::Done => false,
        }
    }
}

/// What the triggers keep between checks.
#[derive(Default)]
pub(crate) struct State {
    events: VecDeque<Pending>,
    /// The trigger keys this session started, as their records may not
    /// list yet.
    started: HashSet<String>,
    /// When triggers started each Orb's runs, for the hourly cap.
    recent: std::collections::HashMap<String, VecDeque<Timestamp>>,
    /// The changed files that wait for their `watch <glob>` triggers, by
    /// path.
    watched: BTreeMap<String, WatchedFile>,
    /// The files that are gone, each with an Orb that had its turn for
    /// that, until a file is back at the path.
    gone: HashSet<(String, String)>,
    /// The notes someone types in.
    typing: Vec<Typing>,
    /// The files that waited when the workspace last closed, until the
    /// startup grace ends.
    left: BTreeSet<String>,
    /// The files `waiting` holds for the open workspace.
    kept: BTreeSet<String>,
    /// The open workspace's ID.
    workspace: String,
    /// Where the files that wait live.
    waiting: Option<Arc<JsonStore<WaitingFiles>>>,
    /// Subscription to `local-core` `file:changed` watcher events.
    watch_rx: Option<tokio::sync::broadcast::Receiver<local_core::CoreEvent>>,
    /// When the open workspace opened, for the startup grace.
    opened: Option<Instant>,
    /// The runs a quit left that Noura has yet to take up.
    left_runs: LeftRuns,
    activity: Activity,
    /// Where `activity` lives.
    store: Option<JsonStore<Activity>>,
}

/// Wakes the runner thread, and tells it to stop.
#[derive(Default)]
pub(crate) struct Signal {
    state: Mutex<SignalState>,
    wake: Condvar,
}

#[derive(Default)]
struct SignalState {
    /// Counts the workspaces opened. A runner of an earlier one stops.
    generation: u64,
    stop: bool,
    nudged: bool,
}

impl Signal {
    /// Wake the runner now.
    pub(crate) fn nudge(&self) {
        lock(&self.state).nudged = true;
        self.wake.notify_all();
    }

    /// Whether the runners were told to stop.
    pub(crate) fn stopped(&self) -> bool {
        lock(&self.state).stop
    }

    /// Stop every runner.
    pub(crate) fn stop(&self) {
        lock(&self.state).stop = true;
        self.wake.notify_all();
    }

    fn next_generation(&self) -> u64 {
        let mut state = lock(&self.state);
        state.generation += 1;
        state.generation
    }

    /// Wait `tick` or until a nudge. Returns false once the runner of
    /// `generation` should stop.
    fn wait(&self, generation: u64, tick: Duration) -> bool {
        let mut state = lock(&self.state);
        if !state.nudged && !state.stop && state.generation == generation {
            state = self
                .wake
                .wait_timeout(state, tick)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        state.nudged = false;
        !state.stop && state.generation == generation
    }

    /// Whether the runner of `generation` still serves the open workspace.
    fn is_current(&self, generation: u64) -> bool {
        lock(&self.state).generation == generation
    }

    /// Retire the runner of the workspace that's about to close, so no
    /// check of its own reads the next one.
    pub(crate) fn retire(&self) {
        self.next_generation();
        self.wake.notify_all();
    }
}

impl State {
    /// The triggers' state, with the activity this device's app data holds.
    pub(crate) fn load(app_data: &Path) -> Self {
        let store = JsonStore::new(app_data.join(ACTIVITY_FILE), "when you last used Noura");
        Self {
            activity: store.load(),
            store: Some(store),
            waiting: Some(Arc::new(JsonStore::new(
                app_data.join(WAITING_FILE),
                "the changed files that wait for Orbs",
            ))),
            ..Self::default()
        }
    }

    /// Note that the file at `path` changed.
    fn watch(&mut self, path: &str, now: Timestamp) {
        if path.is_empty() || path.starts_with('.') || path.starts_with("Chats/") {
            return;
        }
        if !self.watched.contains_key(path) && self.watched.len() >= MAX_WATCHED {
            // A note someone types in would lose all they wrote.
            let oldest = self
                .watched
                .iter()
                .min_by_key(|(path, file)| (self.typing_left(path, now).is_some(), file.at));
            if let Some(oldest) = oldest.map(|(path, _)| path.clone()) {
                self.watched.remove(&oldest);
            }
        }
        self.watched
            .entry(path.to_owned())
            .or_insert_with(|| WatchedFile {
                at: now,
                typing: false,
                sight: None,
                content: None,
                done: HashSet::new(),
            });
    }

    /// Someone typed in the note at `path`: you, in `window`, or another
    /// device.
    fn typed(&mut self, window: Option<WindowKey>, path: &str, now: Timestamp) {
        let note = self
            .typing
            .iter_mut()
            .find(|note| note.window == window && note.path == path);
        if let Some(note) = note {
            note.last = now;
            return;
        }
        self.typing
            .retain(|note| typing_left(note.last, now).is_some());
        self.typing.push(Typing {
            window,
            path: path.to_owned(),
            was: Vec::new(),
            last: now,
        });
    }

    /// How long until nobody has typed in the note at `path` for
    /// [`TYPING_PAUSE`], or `None` once that's so.
    fn typing_left(&self, path: &str, now: Timestamp) -> Option<Duration> {
        self.typing
            .iter()
            .filter(|note| note.path == path || note.was.iter().any(|was| was == path))
            .filter_map(|note| typing_left(note.last, now))
            .max()
    }

    /// How long the runner waits for its next check: less while a changed
    /// file has yet to hold still, or typing in it is about to count as
    /// over.
    fn next_tick(&self, now: Timestamp) -> Duration {
        self.watched
            .iter()
            .filter(|(_, file)| file.content.is_none())
            .map(|(path, _)| self.typing_left(path, now).unwrap_or_default())
            .min()
            .map_or(TICK, |left| left.clamp(WATCH_SETTLE, TICK))
    }

    /// Take in the changes the engine reported.
    fn drain(&mut self, now: Timestamp) {
        use tokio::sync::broadcast::error::TryRecvError;
        let Some(rx) = self.watch_rx.as_mut() else {
            return;
        };
        let mut changed = Vec::new();
        let mut typed = Vec::new();
        loop {
            match rx.try_recv() {
                Ok(event) => {
                    let found = match event.event_type.as_str() {
                        "file:changed" => &mut changed,
                        "note:typed" => &mut typed,
                        _ => continue,
                    };
                    let paths = event.payload["paths"].as_array().into_iter().flatten();
                    found.extend(paths.filter_map(Value::as_str).map(str::to_owned));
                }
                Err(TryRecvError::Lagged(_)) => {}
                Err(TryRecvError::Empty | TryRecvError::Closed) => break,
            }
        }
        for path in typed {
            self.typed(None, &path, now);
        }
        for path in changed {
            self.watch(&path, now);
        }
    }

    /// Forget what happened up to `now`, while no trigger may fire, so it
    /// starts nothing once they may.
    fn discard(&mut self, now: Timestamp) {
        self.drain(now);
        self.events.clear();
        self.watched.clear();
    }

    /// The files to keep over a quit.
    fn waiting_files(&self) -> BTreeSet<String> {
        let mut paths = self.left.clone();
        paths.extend(self.watched.keys().cloned());
        paths
    }

    fn save_activity(&self) {
        let Some(store) = &self.store else {
            return;
        };
        if let Err(error) = store.save(&self.activity) {
            tracing::warn!(%error, "when you last used Noura wasn't saved");
        }
    }
}

/// Whether the Orbs plugin is on in the workspace.
fn orbs_enabled(engine: &local_core::WorkspaceEngine) -> bool {
    let manifest = engine.manifest();
    manifest.enabled_plugins.iter().any(|id| id == ORBS_PLUGIN)
}

/// How much of [`TYPING_PAUSE`] is left at `now` when the last typing was
/// at `last`, or `None` once it's over.
fn typing_left(last: Timestamp, now: Timestamp) -> Option<Duration> {
    let since = now.duration_since(last);
    let typing = since >= SignedDuration::ZERO && since < TYPING_PAUSE;
    typing.then(|| (TYPING_PAUSE - since).unsigned_abs())
}

/// What the disk shows at `path`, or `None` for what no watch counts: a
/// folder, a link, or a file that lives only in the cloud. A platform
/// reports a new folder beside the file in it, which is one change.
fn look(engine: &local_core::WorkspaceEngine, path: &str) -> Option<Sight> {
    match engine.validated_file_path(path, u64::MAX) {
        Ok(file) => {
            let metadata = std::fs::metadata(file).ok()?;
            Some(Sight::File(metadata.len(), metadata.modified().ok()))
        }
        Err(error) if error.code == "file_not_downloaded" => None,
        Err(_) => match std::fs::symlink_metadata(engine.root().join(path)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Some(Sight::Gone),
            _ => None,
        },
    }
}

/// The first 16 hex digits of the revision of the file at `path`, read in
/// pieces, as a watched folder can hold large files.
fn content_of(engine: &local_core::WorkspaceEngine, path: &str) -> Option<String> {
    let file = engine.validated_file_path(path, u64::MAX).ok()?;
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(std::fs::File::open(file).ok()?).ok()?;
    Some(short(hasher.finalize().to_hex().as_str()))
}

fn short(revision: &str) -> String {
    revision.chars().take(16).collect()
}

/// The content of `path` that an Orb knows from its `runs`, the newest
/// first: what the last run that changed the file left, or what the last
/// run the file started was for.
fn known_content(runs: &[orb::OrbRun], path: &str) -> Option<String> {
    runs.iter().find_map(|run| {
        let log = RunLog::parse(&run.log);
        let wrote = log.changes().rev().find(|change| change.path == path);
        if let Some(change) = wrote {
            let left = match change.state {
                ChangeState::Undone => &change.before,
                ChangeState::Done | ChangeState::Kept => &change.after,
            };
            return Some(left.as_deref().map_or_else(|| GONE.to_owned(), short));
        }
        let prefix = format!("{}|{}|{path}@", run.orb_id, run.trigger.as_deref()?);
        let content = run.trigger_key.as_deref()?.strip_prefix(&prefix)?;
        Some(content.split('#').next().unwrap_or(content).to_owned())
    })
}

/// What one plugin's events reach: the Orbs service.
struct Events {
    ai: Weak<Ai>,
    plugin: String,
    declared: Vec<EventDeclaration>,
}

impl PluginEvents for Events {
    fn emit(&self, event: &str, object: Option<&str>) -> Result<(), ServiceError> {
        let Some(declaration) = self.declared.iter().find(|known| known.id == event) else {
            return Err(ServiceError::Failed(format!(
                "The manifest declares no event \u{201c}{event}\u{201d}."
            )));
        };
        // An event during an Orb's tool call is that Orb's own doing, and
        // starts no Orb, so two Orbs can't start each other in a loop.
        if let Some(run) = super::current_cause() {
            tracing::info!(%run, event = %format!("{}.{event}", self.plugin), "an Orb's own event started no Orb");
            return Ok(());
        }
        if let Some(ai) = self.ai.upgrade() {
            ai.queue_event(
                format!("{}.{event}", self.plugin),
                declaration.title.clone(),
                object.map(str::to_owned),
            );
        }
        Ok(())
    }
}

impl Ai {
    /// What the plugin `plugin`, which declares `declared`, reaches through
    /// the `events` interface.
    pub(crate) fn orb_events(
        self: &Arc<Self>,
        plugin: &str,
        declared: Vec<EventDeclaration>,
    ) -> Arc<dyn PluginEvents> {
        Arc::new(Events {
            ai: Arc::downgrade(self),
            plugin: plugin.to_owned(),
            declared,
        })
    }

    /// The event `name` happened, about `object`: the Orbs whose triggers
    /// name it start at the runner's next check, which comes at once.
    fn queue_event(&self, name: String, title: String, object: Option<String>) {
        if self.orbs_held() {
            tracing::info!(%name, "Orbs' triggers are held, so the event started none");
            return;
        }
        {
            let mut state = lock(&self.orb_triggers);
            if state.events.len() >= MAX_EVENTS {
                state.events.pop_front();
            }
            state.events.push_back(Pending {
                name,
                title,
                object,
                at: self.system.now(),
                done: HashSet::new(),
            });
        }
        self.orb_signal.nudge();
    }

    /// Start the runner for the workspace that just opened, after Noura
    /// checks how long you were away. The runner of the workspace before
    /// stops.
    pub(crate) fn start_orb_runner(self: &Arc<Self>) {
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            return;
        }
        // The workspace before keeps what waits in it.
        self.keep_watched_files();
        {
            let engine = self.engine().ok();
            let mut state = lock(&self.orb_triggers);
            state.events.clear();
            state.started.clear();
            state.recent.clear();
            state.watched.clear();
            state.gone.clear();
            state.typing.clear();
            state.workspace = engine
                .as_ref()
                .map(|engine| engine.manifest().id.clone())
                .unwrap_or_default();
            let waiting = state.waiting.as_ref().map(|store| store.load());
            state.left = waiting
                .and_then(|mut waiting| waiting.remove(&state.workspace))
                .unwrap_or_default();
            state.kept = state.left.clone();
            state.watch_rx = engine.map(|engine| engine.subscribe());
            state.left_runs = LeftRuns::Unknown;
            state.opened = Some(Instant::now());
        }
        lock(&self.orb_threads).clear();
        self.check_inactivity();
        self.note_activity();
        let generation = self.orb_signal.next_generation();
        let signal = self.orb_signal.clone();
        let ai = Arc::downgrade(self);
        let started = std::thread::Builder::new()
            .name("orbs".to_owned())
            .spawn(move || {
                let mut tick = STARTUP_GRACE;
                while signal.wait(generation, tick) {
                    let Some(ai) = ai.upgrade() else {
                        return;
                    };
                    let grace = match ai.unsure_whose_runs() {
                        true => UNSURE_GRACE,
                        false => STARTUP_GRACE,
                    };
                    let grace = lock(&ai.orb_triggers)
                        .opened
                        .map(|opened| grace.saturating_sub(opened.elapsed()));
                    #[cfg(feature = "test-hooks")]
                    let grace = grace.filter(|_| !lock(&ai.hooks).hold_orb_checks);
                    let settled = grace == Some(Duration::ZERO);
                    ai.check_orbs_with(settled, Some(generation));
                    tick = lock(&ai.orb_triggers).next_tick(ai.system.now());
                    if let Some(grace) = grace.filter(|_| !settled) {
                        tick = tick.min(grace);
                    }
                }
            });
        match started {
            Ok(thread) => {
                let mut runner = lock(&self.orb_runner);
                runner.retain(|thread| !thread.is_finished());
                runner.push(thread);
            }
            Err(error) => tracing::warn!(%error, "the Orbs' runner didn't start"),
        }
    }

    /// Check every trigger now: take up the runs a quit left, catch up on
    /// missed schedules, and start the Orbs that waiting events name.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn check_orbs(self: &Arc<Self>) {
        self.check_orbs_with(true, None);
    }

    /// Check the triggers: only the waiting events, or everything once the
    /// plugins had time to start. `runner` is the generation of the runner
    /// that checks.
    fn check_orbs_with(self: &Arc<Self>, everything: bool, runner: Option<u64>) {
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            lock(&self.orb_triggers).events.clear();
            return;
        }
        let _checking = lock(&self.orb_checking);
        let Ok(engine) = self.engine() else {
            return;
        };
        // The workspace may have changed since the runner woke, and what
        // waits still belongs to the one before.
        if runner.is_some_and(|generation| !self.orb_signal.is_current(generation)) {
            return;
        }
        let orbs_enabled = orbs_enabled(&engine);
        if everything {
            self.settle_refused_records();
            if lock(&self.orb_triggers).left_runs.due(runner.is_some()) {
                self.recover_left_runs(&engine, orbs_enabled);
            }
            let now = self.system.now();
            let mut state = lock(&self.orb_triggers);
            for path in std::mem::take(&mut state.left) {
                // One that's gone may be the old name of a renamed file.
                if matches!(look(&engine, &path), Some(Sight::File(..))) {
                    state.watch(&path, now);
                }
            }
        }
        if !orbs_enabled {
            lock(&self.orb_triggers).discard(self.system.now());
            self.save_waiting_files(false);
            return;
        }
        self.check_inactivity();
        self.adopt_orbs(&engine);
        self.upgrade_synced_grants(&engine);
        let held = self.orbs_held();
        let orbs = match list(&engine) {
            Ok(orbs) => orbs,
            Err(error) => {
                tracing::warn!(code = %error.code, "Noura couldn't list the Orbs");
                return;
            }
        };
        let records = match runs(&engine, None) {
            Ok(records) => records,
            Err(error) => {
                tracing::warn!(code = %error.code, "Noura couldn't list the Orbs' runs");
                return;
            }
        };
        let keys: HashSet<String> = records
            .iter()
            .filter_map(|run| run.trigger_key.clone())
            .collect();
        let ready: Vec<(&orb::Orb, Option<&str>)> = orbs
            .iter()
            .filter_map(|listed| match listed {
                Listed::Orb(orb, changed) if !orb.paused && self.orb_granted(&engine, orb) => {
                    Some((orb.as_ref(), changed.as_deref()))
                }
                _ => None,
            })
            .collect();
        if !held {
            lock(&self.orb_triggers).drain(self.system.now());
            self.fire_events(&engine, &ready, &keys);
            self.fire_watches(&engine, &ready);
        } else {
            lock(&self.orb_triggers).discard(self.system.now());
        }
        self.save_waiting_files(false);
        if everything {
            self.claim_queued_runs(&engine, &ready, &records);
        }
        if everything && !held {
            self.fire_schedules(&engine, &ready, &records, &keys);
        }
    }

    /// Claim and start `orb-run` records with `status: queued` sent from a
    /// client device or targeting this device.
    fn claim_queued_runs(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        ready: &[(&orb::Orb, Option<&str>)],
        records: &[orb::OrbRun],
    ) {
        let here = self.executor_value();
        let here_str = here.as_str();
        for mut record in records
            .iter()
            .filter(|run| run.status == orb::RunStatus::Queued)
            .cloned()
        {
            if record.stop_requested {
                let finished = self.system.now().to_string();
                let _ = decide_record(engine, &record.id, Some(&record.relative_path), |_| {
                    stopped_while_queued(finished)
                });
                self.changed();
                continue;
            }
            if record.orb_id == orb::DEFAULT_ORB_ID {
                continue;
            }
            if lock(&self.state).runs.contains_key(&record.id)
                || self.orb_busy(&record.orb_id)
                || self.orb_busy_elsewhere(engine, &record.orb_id)
            {
                continue;
            }
            if let Some(target) = record.place.as_deref()
                && target != crate::ai::copy::THIS_DEVICE
                && here_str != Some(target)
                && !target
                    .strip_prefix("runner:")
                    .is_some_and(|runner| here_str == Some(runner))
            {
                continue;
            }
            let Some((orb, _)) = ready.iter().find(|(orb, _)| orb.id == record.orb_id) else {
                continue;
            };
            if let Some(site) = self.lease_site() {
                let (_, alone) = self.executor_rank(engine, orb, &record.id, &site);
                match self.take_lease(&record.id, false) {
                    Taken::Held | Taken::NoSync => {}
                    Taken::Owed if alone => {}
                    Taken::Owed | Taken::Lost(_) => continue,
                }
            }
            let epoch = self.lease_epoch(&record.id).unwrap_or(record.epoch);
            let place = here_str
                .map(str::to_owned)
                .unwrap_or_else(|| crate::ai::copy::THIS_DEVICE.to_owned());
            // You may have stopped it since it was listed, on this device or
            // another, so the file decides whether it's still there to claim.
            let finished = self.system.now().to_string();
            let mut claimed = false;
            let written = decide_record(engine, &record.id, Some(&record.relative_path), |now| {
                if now.status != orb::RunStatus::Queued {
                    return Vec::new();
                }
                if now.stop_requested {
                    return stopped_while_queued(finished);
                }
                claimed = true;
                vec![
                    (
                        "status",
                        Value::String(orb::RunStatus::Running.as_str().to_owned()),
                    ),
                    ("executor", here.clone()),
                    ("epoch", Value::from(epoch)),
                    ("place", Value::String(place.clone())),
                ]
            });
            if let Err(error) = written {
                tracing::warn!(code = %error.code, "a queued run wasn't claimed");
                self.drop_lease(&record.id);
                continue;
            }
            if !claimed {
                self.end_lease(&record.id, &Ending::Cancelled);
                self.changed();
                continue;
            }
            // It waited for any device, so this one can't vouch for it.
            self.yours.drop_run(&record.id);
            record.status = orb::RunStatus::Running;
            record.epoch = epoch;
            record.place = Some(place);
            if let Err(error) = self.restore_run(ORBS_PLUGIN, engine, &record, None) {
                tracing::warn!(?error, "a queued run couldn't be restored on this executor");
                self.drop_lease(&record.id);
                continue;
            }
            if let Some(run) = lock(&self.state).runs.get_mut(&record.id) {
                run.limits = crate::ai::run::budgets::limits_of(&record);
                run.record = Some(Record::of(&record));
            }
            let messages = engine
                .read_chat(&record.chat_id)
                .map(|read| read.messages)
                .unwrap_or_default();
            let continuing = record.step > 0 || record.budgets > 1;
            if let Err(error) = self.take_up(engine, &record, &messages, continuing) {
                tracing::warn!(code = %error.code, "a queued run didn't start");
                self.fail(&record.id, &error);
            }
            self.changed();
        }
    }

    /// Start the Orbs that the waiting events name.
    fn fire_events(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        orbs: &[(&orb::Orb, Option<&str>)],
        keys: &HashSet<String>,
    ) {
        let now = self.system.now();
        let events: Vec<Pending> = {
            let mut state = lock(&self.orb_triggers);
            state
                .events
                .retain(|event| now.duration_since(event.at) < EVENT_WAIT);
            state.events.iter().cloned().collect()
        };
        for event in events {
            let mut done = event.done.clone();
            let revision = event
                .object
                .as_deref()
                .and_then(|id| engine.read_object(id).ok())
                .map(|object| object.revision.chars().take(16).collect::<String>());
            let occurrence = match (&event.object, &revision) {
                (Some(object), Some(revision)) => format!("{object}@{revision}"),
                (Some(object), None) => object.clone(),
                (None, _) => event.at.to_string(),
            };
            for (orb, _) in orbs {
                if done.contains(&orb.id) {
                    continue;
                }
                let matching = orb
                    .routines
                    .iter()
                    .filter(|r| r.enabled)
                    .find_map(|r| {
                        matches!(&r.trigger, Trigger::Event(name) if name.to_string() == event.name)
                            .then(|| {
                                (
                                    r.trigger.clone(),
                                    Some(r.id.as_str()),
                                    r.task.as_deref(),
                                )
                            })
                    })
                    .or_else(|| {
                        orb.triggers.iter().find_map(|trigger| {
                            matches!(trigger, Trigger::Event(name) if name.to_string() == event.name)
                                .then(|| (trigger.clone(), None, None))
                        })
                    });
                let Some((trigger, routine_id, task)) = matching else {
                    done.insert(orb.id.clone());
                    continue;
                };
                let key = match routine_id {
                    Some(id) => orb::routine_trigger_key(&orb.id, id, &trigger, &occurrence),
                    None => orb::trigger_key(&orb.id, &trigger, &occurrence),
                };
                if keys.contains(&key) || lock(&self.orb_triggers).started.contains(&key) {
                    done.insert(orb.id.clone());
                    continue;
                }
                if self.orb_busy(&orb.id) || self.orb_busy_elsewhere(engine, &orb.id) {
                    // It takes the event once its run ends.
                    continue;
                }
                done.insert(orb.id.clone());
                let mut message =
                    super::event_message(engine, orb, &event.title, event.object.as_deref());
                if let Some(task) = task.filter(|t| !t.trim().is_empty()) {
                    message.push_str("\n\n");
                    message.push_str(task.trim());
                }
                self.fire(
                    engine,
                    Start {
                        orb: (*orb).clone(),
                        plugin: ORBS_PLUGIN.to_owned(),
                        started_by: StartedBy::Event,
                        trigger: Some(trigger.canonical()),
                        key: Some(key),
                        object_id: event.object.clone(),
                        slot: None,
                        ask: crate::ai::Ask::Message(message),
                        title: None,
                    },
                );
            }
            let mut state = lock(&self.orb_triggers);
            let everyone = orbs.iter().all(|(orb, _)| done.contains(&orb.id));
            state.events.retain_mut(|known| {
                if known.at != event.at || known.name != event.name || known.object != event.object
                {
                    return true;
                }
                known.done.clone_from(&done);
                !everyone
            });
        }
    }

    /// Queue workspace-relative file paths for `watch <glob>` triggers and
    /// wake the Orb runner.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn note_watched_files(self: &Arc<Self>, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let now = self.system.now();
        {
            let mut state = lock(&self.orb_triggers);
            for path in paths {
                state.watch(path, now);
            }
        }
        self.orb_signal.nudge();
    }

    /// Save which changed files wait for their Orbs, as the workspace
    /// closes. The last window does this itself: a background thread can
    /// outlive it with this service, past the end of the app.
    pub(crate) fn keep_watched_files(&self) {
        {
            let mut state = lock(&self.orb_triggers);
            if state.activity.held_since.is_none() {
                state.drain(self.system.now());
            }
        }
        self.save_waiting_files(true);
    }

    /// Save which changed files wait, when that changed. As the workspace
    /// closes, `closing`, this also waits for a save under way.
    fn save_waiting_files(&self, closing: bool) {
        let store = {
            let state = lock(&self.orb_triggers);
            if state.workspace.is_empty() || (!closing && state.waiting_files() == state.kept) {
                return;
            }
            state.waiting.clone()
        };
        let Some(store) = store else {
            return;
        };
        // The list is read under the store's lock, so the last save has the
        // newest one. The triggers' lock, which typing takes too, isn't
        // held while the file is written.
        let saved = store.update(|waiting| {
            let mut state = lock(&self.orb_triggers);
            let paths = state.waiting_files();
            state.kept.clone_from(&paths);
            let before = if paths.is_empty() {
                waiting.remove(&state.workspace)
            } else {
                waiting.insert(state.workspace.clone(), paths.clone())
            };
            before.unwrap_or_default() != paths
        });
        if let Err(error) = saved {
            tracing::warn!(%error, "the changed files that wait for Orbs weren't saved");
        }
    }

    /// You typed in the note at `path` in `window`, so its change waits
    /// until the note closes or nobody types in it for [`TYPING_PAUSE`].
    pub(crate) fn note_typed(&self, window: WindowKey, path: &str) {
        let now = self.system.now();
        lock(&self.orb_triggers).typed(Some(window), path, now);
    }

    /// The note you type in at `from` in `window` is at `to` now.
    pub(crate) fn typed_note_moved(&self, window: WindowKey, from: &str, to: &str) {
        for note in &mut lock(&self.orb_triggers).typing {
            if note.window == Some(window) && note.path == from {
                note.was
                    .push(std::mem::replace(&mut note.path, to.to_owned()));
            }
        }
    }

    /// `window` closed the note at `path`, or every note for `None`.
    pub(crate) fn typed_note_closed(&self, window: WindowKey, path: Option<&str>) {
        let now = self.system.now();
        let mut state = lock(&self.orb_triggers);
        let (closed, open): (Vec<_>, Vec<_>) = std::mem::take(&mut state.typing)
            .into_iter()
            .partition(|note| {
                note.window == Some(window) && path.is_none_or(|path| note.path == path)
            });
        state.typing = open;
        if closed.is_empty() {
            return;
        }
        // Noura may quit before the last save lands, so what you typed in
        // waits from now, not from the report of that save.
        if state.activity.held_since.is_none() {
            for note in &closed {
                state.watch(&note.path, now);
            }
        }
        self.orb_signal.nudge();
    }

    /// Start the Orbs that watch the changed files, each once per change:
    /// a file counts once it holds still and nobody types in it, by its
    /// content, so a report that comes late, twice or in pieces starts
    /// nothing more. An Orb that still works takes the change once its run
    /// ends, unless the file is gone, as at the old name of a renamed file.
    fn fire_watches(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        orbs: &[(&orb::Orb, Option<&str>)],
    ) {
        let now = self.system.now();
        let watches = |orb: &orb::Orb, path: &str| {
            let home = orb::orb_home(&orb.relative_path);
            let own = !home.is_empty() && path.starts_with(&format!("{home}/"));
            if own {
                return None;
            }
            orb.routines
                .iter()
                .filter(|r| r.enabled)
                .find_map(|r| {
                    r.trigger
                        .matches_watch(path)
                        .then(|| (r.trigger.clone(), Some(r.id.clone()), r.task.clone()))
                })
                .or_else(|| {
                    orb.triggers
                        .iter()
                        .find(|trigger| trigger.matches_watch(path))
                        .map(|trigger| (trigger.clone(), None, None))
                })
        };
        let waiting: Vec<(String, WatchedFile)> = {
            let mut state = lock(&self.orb_triggers);
            state.watched.retain(|path, file| {
                (file.typing || now.duration_since(file.at) < EVENT_WAIT)
                    && orbs.iter().any(|(orb, _)| watches(orb, path).is_some())
            });
            let files = state.watched.iter();
            files
                .map(|(path, file)| (path.clone(), file.clone()))
                .collect()
        };
        let mut still = Vec::new();
        for (path, mut file) in waiting {
            let Some(sight) = look(engine, &path) else {
                lock(&self.orb_triggers).watched.remove(&path);
                continue;
            };
            let typing = lock(&self.orb_triggers).typing_left(&path, now).is_some();
            if typing || file.typing {
                // The wait for an Orb that works starts once typing stops.
                file.at = now;
                file.typing = typing;
                file.content = None;
                file.done.clear();
            }
            let since = match &file.sight {
                Some((before, since)) if *before == sight && *since <= now => *since,
                _ => {
                    file.content = None;
                    file.done.clear();
                    now
                }
            };
            if !typing
                && file.content.is_none()
                && now.duration_since(since).unsigned_abs() >= WATCH_SETTLE
            {
                file.content = match &sight {
                    Sight::Gone => Some(GONE.to_owned()),
                    Sight::File(..) => content_of(engine, &path),
                };
            }
            if sight != Sight::Gone {
                lock(&self.orb_triggers)
                    .gone
                    .retain(|(_, gone)| *gone != path);
            }
            file.sight = Some((sight, since));
            still.push((path, file));
        }
        // The files that are there go first, so a renamed file starts the
        // Orb for its new name.
        still.sort_by_key(|(_, file)| file.content.as_deref() == Some(GONE));
        let mut fired = HashSet::new();
        for (path, mut file) in still {
            if let Some(content) = file.content.clone() {
                for (orb, _) in orbs {
                    let Some((trigger, routine_id, task)) = watches(orb, &path) else {
                        continue;
                    };
                    if file.done.contains(&orb.id) {
                        continue;
                    }
                    if content == GONE {
                        // It has its turn now or never.
                        file.done.insert(orb.id.clone());
                        let turn = (orb.id.clone(), path.clone());
                        if !lock(&self.orb_triggers).gone.insert(turn) {
                            continue;
                        }
                    }
                    if fired.contains(&orb.id)
                        || self.orb_busy(&orb.id)
                        || self.orb_busy_elsewhere(engine, &orb.id)
                        || self.orb_asks(&orb.id)
                    {
                        continue;
                    }
                    // Read now that no run of the Orb works, so the records
                    // hold everything its runs wrote.
                    let Ok(records) = runs(engine, Some(&orb.id)) else {
                        continue;
                    };
                    file.done.insert(orb.id.clone());
                    let Some(key) = self.watch_key(
                        orb,
                        routine_id.as_deref(),
                        &trigger,
                        &path,
                        &content,
                        &records,
                    ) else {
                        continue;
                    };
                    fired.insert(orb.id.clone());
                    let mut message = if super::may_read(engine, orb, &path) {
                        // The backticks mark the path as a file the chat
                        // names, which keeps a restricted one's chat here.
                        format!("Watched file changed · `{path}`")
                    } else {
                        "Watched file changed · outside your reads".to_owned()
                    };
                    if let Some(task) = task.as_deref().filter(|t| !t.trim().is_empty()) {
                        message.push_str("\n\n");
                        message.push_str(task.trim());
                    }
                    self.fire(
                        engine,
                        Start {
                            orb: (*orb).clone(),
                            plugin: ORBS_PLUGIN.to_owned(),
                            started_by: StartedBy::Event,
                            trigger: Some(trigger.canonical()),
                            key: Some(key),
                            object_id: None,
                            slot: None,
                            ask: crate::ai::Ask::Message(message),
                            title: None,
                        },
                    );
                }
            }
            let everyone = file.content.is_some()
                && orbs
                    .iter()
                    .all(|(orb, _)| file.done.contains(&orb.id) || watches(orb, &path).is_none());
            let mut state = lock(&self.orb_triggers);
            if everyone {
                state.watched.remove(&path);
            } else if state.watched.contains_key(&path) {
                state.watched.insert(path, file);
            }
        }
    }

    /// The key of the run that `content` at `path` starts for `orb`, or
    /// `None` when it's nothing new to the Orb, whose `records` are the
    /// newest first. A file that went back to what an earlier run was for
    /// did change, so its key gets a number. Where runs take leases, the
    /// records of another device can be ahead of this one's files, so
    /// nothing tells such a change from an old report, and it starts none.
    fn watch_key(
        &self,
        orb: &orb::Orb,
        routine_id: Option<&str>,
        trigger: &Trigger,
        path: &str,
        content: &str,
        records: &[orb::OrbRun],
    ) -> Option<String> {
        if known_content(records, path).as_deref() == Some(content) {
            return None;
        }
        let recorded = |key: &str| {
            records
                .iter()
                .any(|run| run.trigger_key.as_deref() == Some(key))
        };
        let occurrence = format!("{path}@{content}");
        let first = match routine_id {
            Some(id) => orb::routine_trigger_key(&orb.id, id, trigger, &occurrence),
            None => orb::trigger_key(&orb.id, trigger, &occurrence),
        };
        let mut key = first.clone();
        let mut count = 1;
        while recorded(&key) {
            if self.lease_site().is_some() {
                return None;
            }
            count += 1;
            key = format!("{first}#{count}");
        }
        (!lock(&self.orb_triggers).started.contains(&key)).then_some(key)
    }

    /// Start the schedules whose time came: each once for its last time
    /// since its previous run, or since its Orb's file last changed.
    fn fire_schedules(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        orbs: &[(&orb::Orb, Option<&str>)],
        records: &[orb::OrbRun],
        keys: &HashSet<String>,
    ) {
        let now = self.system.now();
        let zone = self.system.time_zone();
        for (orb, changed) in orbs {
            let entries = orb
                .routines
                .iter()
                .filter(|routine| routine.enabled)
                .map(|routine| {
                    (
                        &routine.trigger,
                        Some((
                            routine.id.as_str(),
                            routine.title.as_str(),
                            routine.task.as_deref(),
                        )),
                    )
                })
                .chain(orb.triggers.iter().map(|trigger| (trigger, None)));
            for (trigger, routine) in entries {
                let Trigger::Schedule(schedule) = trigger else {
                    continue;
                };
                if !schedule.in_active_hours(now, &zone) {
                    continue;
                }
                let canonical = trigger.canonical();
                let routine_prefix =
                    routine.map(|(id, _, _)| format!("{}|{id}|{canonical}|", orb.id));
                let last = records
                    .iter()
                    .filter(|run| {
                        run.orb_id == orb.id
                            && match &routine_prefix {
                                Some(prefix) => run
                                    .trigger_key
                                    .as_deref()
                                    .is_some_and(|key| key.starts_with(prefix)),
                                None => {
                                    run.trigger.as_deref() == Some(&canonical)
                                        && run.trigger_key.as_deref().is_none_or(|key| {
                                            key.starts_with(&format!("{}|{canonical}|", orb.id))
                                        })
                                }
                            }
                    })
                    .filter_map(|run| run.slot.as_deref()?.parse::<Timestamp>().ok())
                    .max();
                let changed = changed.and_then(|changed| changed.parse::<Timestamp>().ok());
                let since = last.max(changed).unwrap_or_else(|| {
                    now.checked_sub(SignedDuration::from_hours(1))
                        .unwrap_or(now)
                });
                let Some(slot) = schedule.missed(since, now, &zone) else {
                    continue;
                };
                let key = match routine {
                    Some((id, _, _)) => {
                        orb::routine_trigger_key(&orb.id, id, trigger, &slot.to_string())
                    }
                    None => orb::trigger_key(&orb.id, trigger, &slot.to_string()),
                };
                if keys.contains(&key)
                    || lock(&self.orb_triggers).started.contains(&key)
                    || self.orb_busy(&orb.id)
                    || self.orb_busy_elsewhere(engine, &orb.id)
                {
                    continue;
                }
                let local = slot
                    .to_zoned(zone.clone())
                    .strftime("%Y-%m-%d %H:%M")
                    .to_string();
                // Its first line shows in the thread as what started the run.
                let lang = self.lang();
                let when = crate::ai::copy::schedule_in(schedule.pattern(), lang);
                let routine_task = routine
                    .and_then(|(_, _, task)| task)
                    .map(str::trim)
                    .filter(|task| !task.is_empty());
                let message = if let Some(task) = routine_task {
                    let heading = routine.map_or(when.as_str(), |(_, title, _)| title);
                    format!("{heading} · {local}\n\n{task}")
                } else {
                    match super::heartbeat_status(engine, orb) {
                        super::Heartbeat::Empty => {
                            tracing::debug!(
                                orb = %orb.id,
                                "skipping scheduled run: empty Heartbeat.md"
                            );
                            lock(&self.orb_triggers).started.insert(key);
                            continue;
                        }
                        super::Heartbeat::Checklist(checklist) => {
                            format!("{when} · {local}\n\n{checklist}")
                        }
                        super::Heartbeat::Missing => {
                            let ask = lang.pick(
                                "Do what your instructions ask now.",
                                "Faites maintenant ce que demandent vos instructions.",
                                "Haz ahora lo que piden tus instrucciones.",
                            );
                            format!("{when} · {local}\n\n{ask}")
                        }
                    }
                };
                self.fire(
                    engine,
                    Start {
                        orb: (*orb).clone(),
                        plugin: ORBS_PLUGIN.to_owned(),
                        started_by: StartedBy::Schedule,
                        trigger: Some(canonical),
                        key: Some(key),
                        object_id: None,
                        slot: Some(slot.to_string()),
                        ask: crate::ai::Ask::Message(message),
                        title: None,
                    },
                );
            }
        }
    }

    /// Start a run a trigger fired, unless the Orb started its hourly
    /// share of them already.
    fn fire(self: &Arc<Self>, engine: &Arc<local_core::WorkspaceEngine>, start: Start) {
        let now = self.system.now();
        {
            let mut state = lock(&self.orb_triggers);
            let recent = state.recent.entry(start.orb.id.clone()).or_default();
            recent.retain(|at| now.duration_since(*at) < SignedDuration::from_hours(1));
            if recent.len() >= RUNS_PER_HOUR {
                tracing::warn!("an Orb's triggers started their hourly share of runs already");
                return;
            }
            recent.push_back(now);
            if let Some(key) = &start.key {
                state.started.insert(key.clone());
            }
        }
        // In a workspace that syncs, every executor of the Orb fires the
        // same run: each waits its rank, then writes the run lease's first
        // record, and only the device that wins starts it (§34).
        if let Some(key) = &start.key
            && let Some(site) = self.lease_site()
        {
            let run = orb::trigger_run_id(key);
            let (rank, alone) = self.executor_rank(engine, &start.orb, &run, &site);
            let wait = lock(&self.rank_wait).saturating_mul(rank);
            let ai = self.clone();
            let engine = engine.clone();
            let racing = std::thread::Builder::new()
                .name("orb-trigger".to_owned())
                .spawn(move || {
                    let until = std::time::Instant::now() + wait;
                    while std::time::Instant::now() < until {
                        if ai.orb_signal.stopped() {
                            return;
                        }
                        std::thread::sleep(RANK_LOOK.min(until - std::time::Instant::now()));
                    }
                    let starts = match ai.take_lease(&run, true) {
                        Taken::Held | Taken::NoSync => true,
                        // Offline, a device fires only what nobody else may.
                        Taken::Owed => alone,
                        Taken::Lost(_) => {
                            tracing::info!("another device fired this trigger");
                            false
                        }
                    };
                    if starts {
                        ai.start_in_turn(&engine, start, &run);
                    }
                });
            // The race may wait a while: the thread holds the service until
            // it ends, rather than holding up its close.
            if let Err(error) = racing {
                tracing::warn!(%error, "a trigger's run didn't start");
            }
            return;
        }
        if let Err(error) = self.start_orb_run(engine, start) {
            tracing::warn!(?error, "a trigger's run didn't start");
        }
    }

    /// Start the run `run` that a trigger fired once its Orb's thread is
    /// this device's: it waits for a run in it, here or on another device
    /// of yours, as a trigger always does.
    fn start_in_turn(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        start: Start,
        run: &str,
    ) {
        let orb = start.orb.id.clone();
        let mut chat;
        let mut tries = 0;
        loop {
            chat = self.thread_of(engine, &orb).ok().flatten();
            if self.orb_asks(&orb) {
                break;
            }
            if !self.orb_busy(&orb)
                && chat
                    .as_deref()
                    .is_none_or(|chat| self.take_turn(engine, chat) == Turn::Mine)
            {
                break;
            }
            self.rest_before_look(tries, || self.orb_signal.stopped());
            tries += 1;
            let open = self
                .engine()
                .is_ok_and(|current| Arc::ptr_eq(&current, engine));
            if self.orb_signal.stopped() || !open {
                self.drop_lease(run);
                return;
            }
        }
        if let Err(error) = self.start_orb_run(engine, start) {
            tracing::warn!(?error, "a trigger's run didn't start");
            if let Some(chat) = chat
                && !self.orb_busy(&orb)
            {
                self.end_turn(&chat);
            }
        }
    }

    /// This device's rank among the Orb `orb`'s executors for the run
    /// `run`, and whether it's the only one: by the order of its grant's
    /// `executors`, or, when any device of the account may run it, by
    /// `BLAKE3(run ID || device)` among the account's devices (§34).
    fn executor_rank(
        &self,
        engine: &local_core::WorkspaceEngine,
        orb: &orb::Orb,
        run: &str,
        site: &LeaseSite,
    ) -> (u32, bool) {
        if let Some((Executors::Devices(devices), me)) = self.grants.executors(engine, orb) {
            let rank = devices
                .iter()
                .position(|device| *device == me)
                .unwrap_or(devices.len());
            return (
                u32::try_from(rank).unwrap_or(u32::MAX),
                devices.as_slice() == [me],
            );
        }
        let me = site.device();
        let mut devices: Vec<_> = site.devices.keys().copied().collect();
        if !devices.contains(&me) {
            devices.push(me);
        }
        let order = |device: &sync_protocol::types::Id| {
            let mut input = run.as_bytes().to_vec();
            input.extend_from_slice(&device.0);
            *blake3::hash(&input).as_bytes()
        };
        devices.sort_by_key(order);
        let rank = devices.iter().position(|device| *device == me).unwrap_or(0);
        (u32::try_from(rank).unwrap_or(u32::MAX), false)
    }

    /// Look at the runs a quit left as each Orb's run starts, for a test.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn check_as_runs_start(&self) {
        lock(&self.hooks).check_as_runs_start = true;
    }

    /// Keep the runner from its full checks, for a test.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn hold_orb_checks(&self) {
        lock(&self.hooks).hold_orb_checks = true;
    }

    /// Whether the workspace has runs that name their device while Noura
    /// doesn't know which device this is.
    fn unsure_whose_runs(&self) -> bool {
        !self.executor_value().is_string()
            && self.engine().is_ok_and(|engine| {
                runs(&engine, None).is_ok_and(|runs| runs.iter().any(|run| run.executor.is_some()))
            })
    }

    /// Take up the runs that a quit left now, before the plugins had their
    /// time to start: you asked to go on with one. Does nothing while they
    /// may be another device's.
    pub(in crate::ai) fn take_up_left_runs(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
    ) {
        let _checking = lock(&self.orb_checking);
        let done = matches!(lock(&self.orb_triggers).left_runs, LeftRuns::Done);
        if !done && !self.unsure_whose_runs() {
            self.recover_left_runs(engine, orbs_enabled(engine));
        }
    }

    /// Take up the runs that a quit left, and keep the ones whose files
    /// the disk refused to write for the next check, until it refused them
    /// [`RECORD_TRIES`] times.
    fn recover_left_runs(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        orbs_enabled: bool,
    ) {
        let (only, tries) = match &lock(&self.orb_triggers).left_runs {
            LeftRuns::Refused { runs, tries, .. } => (runs.clone(), *tries),
            LeftRuns::Unknown | LeftRuns::Done => (None, 0),
        };
        let tries = tries + 1;
        let refused = self.recover_orb_runs(engine, orbs_enabled, only.as_ref());
        let worked = refused.as_ref().is_some_and(HashSet::is_empty);
        lock(&self.orb_triggers).left_runs = if worked {
            LeftRuns::Done
        } else if tries < RECORD_TRIES {
            LeftRuns::Refused {
                runs: refused,
                tries,
                last: Instant::now(),
            }
        } else {
            tracing::warn!("the runs a quit left wait for the next launch");
            lock(&self.state).recovering.clear();
            LeftRuns::Done
        };
    }

    /// Take up the runs that a quit left `running`, from their last
    /// checkpoint, each once, and only while the calls it left can't have
    /// changed anything twice (see [`Ai::take_up`]): an Orb's runs and a
    /// plain chat's alike, so a run can carry on wherever it stopped. A
    /// run that another device works on stays with that device. A
    /// run Noura already took up once, or one it can't, such as one whose
    /// Orb or provider went, becomes `interrupted`, and your next message
    /// goes on from there. With `only`, an earlier check took care of the rest.
    /// Returns the runs that still say `running` because the disk refused
    /// a write, or `None` when the records couldn't be listed.
    fn recover_orb_runs(
        self: &Arc<Self>,
        engine: &Arc<local_core::WorkspaceEngine>,
        orbs_enabled: bool,
        only: Option<&HashSet<String>>,
    ) -> Option<HashSet<String>> {
        let records = runs(engine, None)
            .inspect_err(|error| {
                tracing::warn!(code = %error.code, "Noura couldn't list the runs a quit left");
            })
            .ok()?;
        let mut refused = HashSet::new();
        // The chats of the refused runs that can still carry on.
        let mut waiting = HashSet::new();
        if orbs_enabled && only.is_none() {
            #[cfg(not(any(target_os = "ios", target_os = "android")))]
            self.tend_commands(engine, &records);
            self.load_questions(engine, &records);
        }
        for record in records
            .into_iter()
            .filter(|run| run.status == orb::RunStatus::Running)
            .filter(|run| only.is_none_or(|only| only.contains(&run.id)))
        {
            let plain = record.orb_id == orb::DEFAULT_ORB_ID;
            if !plain && !orbs_enabled {
                continue;
            }
            let ours = {
                let state = lock(&self.state);
                state.runs.contains_key(&record.id) || state.starting.contains_key(&record.id)
            };
            if ours {
                continue;
            }
            // Another device may still work on it. An Orb's run says so by
            // its lease, and a plain chat's has none to take over.
            if self.left_elsewhere(&record)
                && (plain || self.take_lease(&record.id, false) != Taken::Held)
            {
                lock(&self.state).recovering.remove(&record.chat_id);
                continue;
            }
            if self.left_elsewhere(&record) {
                self.yours.drop_run(&record.id);
            }
            let messages = engine
                .read_chat(&record.chat_id)
                .map(|read| read.messages)
                .unwrap_or_default();
            let orb = (!plain)
                .then(|| super::read(engine, &record.orb_id).ok())
                .flatten();
            // Another device took over while this one was away, and answered
            // what waited.
            if !self.left_elsewhere(&record)
                && self.take_turn(engine, &record.chat_id) == Turn::Elsewhere
                && self.turn_held_elsewhere(&record.chat_id)
            {
                if !self.settle_taken_over(engine, &record) {
                    refused.insert(record.id.clone());
                }
                lock(&self.state).recovering.remove(&record.chat_id);
                continue;
            }
            // An Orb that waits for review takes up nothing.
            let resumable = (plain
                || orb
                    .as_ref()
                    .is_some_and(|orb| self.orb_granted(engine, orb)))
                && record.resumed == 0
                && super::asked(&messages, &record.id);
            let mut interrupted = |ai: &Self| {
                let finished = ai.system.now().to_string();
                let written = update_record(
                    engine,
                    &record.id,
                    Some(&record.relative_path),
                    &[
                        (
                            "status",
                            Value::String(orb::RunStatus::Interrupted.as_str().to_owned()),
                        ),
                        ("error_code", Value::String(INTERRUPTED.to_owned())),
                        ("finished", Value::String(finished)),
                    ],
                );
                lock(&ai.state).recovering.remove(&record.chat_id);
                // Its messages read as the quit left them, unless you wrote
                // to the chat since and a run works there.
                if ai.works_in(&record.chat_id).is_none() {
                    let _ = engine.recover_interrupted_chat(&record.chat_id);
                }
                if let Err(error) = written {
                    tracing::warn!(code = %error.code, "an interrupted run kept its record");
                    refused.insert(record.id.clone());
                }
            };
            if !resumable {
                interrupted(self);
                continue;
            }
            let provider = match &orb {
                Some(orb) => self.orb_provider(orb),
                None => self.plain_provider(&messages, &record.id),
            };
            let Ok(provider) = provider else {
                interrupted(self);
                continue;
            };
            if let Err(error) = update_record(
                engine,
                &record.id,
                Some(&record.relative_path),
                &[("resumed", Value::from(record.resumed + 1))],
            ) {
                tracing::warn!(code = %error.code, "a run wasn't taken up");
                refused.insert(record.id.clone());
                waiting.insert(record.chat_id.clone());
                continue;
            }
            let saved = Record::of(&record);
            match orb {
                Some(orb) => {
                    let on_demand = !self.mcp.allowed_ids(Some(&orb)).is_empty()
                        || self.any_plugin_tool(Some(&orb));
                    let tools = super::allowed_tools(&orb, self.web_ready(), on_demand);
                    let job = OrbJob {
                        orb_id: orb.id.clone(),
                        title: orb.title.clone(),
                        model: orb.model.clone(),
                        effort: orb.effort,
                        avatar: orb.avatar.clone(),
                        color: orb.color.clone(),
                    };
                    self.add_orb_run(
                        &record.id,
                        (ORBS_PLUGIN, &record.chat_id, &provider),
                        true,
                        tools,
                        job,
                        saved,
                    );
                }
                None => {
                    let tools = self.plain_tools().unwrap_or_default();
                    self.add_plain_run(&record.id, &record.chat_id, &provider, tools, saved);
                }
            }
            lock(&self.state).recovering.remove(&record.chat_id);
            if let Some(run) = lock(&self.state).runs.get_mut(&record.id) {
                run.limits = Limits::run(record.started_by != StartedBy::You);
            }
            if let Err(error) = self.take_up(engine, &record, &messages, false) {
                tracing::warn!(code = %error.code, "a run wasn't taken up");
                self.fail(&record.id, &error);
            }
            self.changed();
        }
        lock(&self.state)
            .recovering
            .retain(|chat| waiting.contains(chat));
        self.answer_left(engine, orbs_enabled);
        if only.is_none() {
            self.tend_undo(engine);
        }
        Some(refused)
    }

    /// Whether Noura holds every Orb's triggers because you were away.
    pub(crate) fn orbs_held(&self) -> bool {
        lock(&self.orb_triggers).activity.held_since.is_some()
    }

    /// Hold every Orb's triggers when you haven't used Noura on this device
    /// for [`INACTIVE_AFTER`].
    fn check_inactivity(&self) {
        let now = self.system.now();
        let held = {
            let mut state = lock(&self.orb_triggers);
            if state.activity.held_since.is_some() {
                return;
            }
            let away = state
                .activity
                .last_active
                .as_deref()
                .and_then(|last| last.parse::<Timestamp>().ok())
                .is_some_and(|last| now.duration_since(last) >= INACTIVE_AFTER);
            if away {
                state.activity.held_since = Some(now.to_string());
                state.save_activity();
            }
            away
        };
        if held {
            tracing::info!("Orbs' triggers are held until you say whether to keep them running");
            self.changed();
        }
    }

    /// You used Noura now. Noura writes it down at most once a minute.
    pub(crate) fn note_activity(&self) {
        let now = self.system.now();
        let mut state = lock(&self.orb_triggers);
        let recent = state
            .activity
            .last_active
            .as_deref()
            .and_then(|last| last.parse::<Timestamp>().ok())
            .is_some_and(|last| {
                let since = now.duration_since(last);
                since >= SignedDuration::ZERO && since < SignedDuration::from_mins(1)
            });
        if !recent {
            state.activity.last_active = Some(now.to_string());
            state.save_activity();
        }
    }

    /// Your answer after a while away: keep the triggers running, so the
    /// schedules catch up, or pause every Orb that has triggers.
    pub(crate) fn keep_orbs_running(self: &Arc<Self>, keep: bool) -> Result<(), ServiceError> {
        if !keep {
            let engine = self.engine()?;
            for listed in list(&engine).map_err(service_error)? {
                let Listed::Orb(orb, _) = listed else {
                    continue;
                };
                if orb.paused || orb.triggers.is_empty() {
                    continue;
                }
                self.set_orb_paused(&orb.id, true, &orb.revision)?;
            }
        }
        {
            let mut state = lock(&self.orb_triggers);
            state.activity.held_since = None;
            state.activity.last_active = Some(self.system.now().to_string());
            state.save_activity();
        }
        self.changed();
        self.orb_signal.nudge();
        Ok(())
    }
}

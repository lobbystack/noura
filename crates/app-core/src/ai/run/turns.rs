//! One run at a time in a chat, across your devices (docs/workspace-format/
//! sync-v2.md §34, ADR 0013). In a workspace that syncs, a run takes its
//! chat's turn before it asks a model, with the lease that Orbs' runs
//! already take. A message you send while another of your devices has the
//! turn is on disk at once, `pending`, and that device's run takes it at its
//! next step, or a run of either device once that one ended.
//!
//! The lease's name holds how many runs the chat had. A run that ends
//! closes it, so the next run takes another, and a device whose files are
//! behind meets a closed lease instead of answering what's answered
//! already. A turn that ran nothing is released, and its name serves again.
//!
//! A device that goes away leaves its lease to lapse. The device where a
//! message waits then takes the turn over, and the one that went away stops
//! when it's back, before it asks the model again. The turn holds up nobody
//! without the server: a device that can't reach it answers by itself,
//! unless it knows that another one works.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use local_core::{ChatMessage, WorkspaceEngine};
use serde_json::Value;
use sync_protocol::records::LeaseState;
use sync_protocol::types::Id;
use workspace_format::orb::{self, OrbRun, RunStatus};

use super::lease::{LeaseSite, Probe, Taken};
use super::machine::Event;
use crate::ai::{Ai, lock, orbs};

/// The code of a run that ended because another of your devices took its
/// chat's turn over.
pub(crate) const TAKEN_OVER: &str = "run_taken_over";

/// How often the keeper of turns looks at the messages that wait.
const TICK: Duration = Duration::from_millis(250);

/// How long each look at a turn, and each wait for a sign of life, takes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pace {
    /// Between two tries for the turn, the first few times.
    retry: Duration,
    /// Between two tries once the first few failed.
    slow: Duration,
    /// How long a run elsewhere changes nothing before this device asks
    /// the server whether its device is still there.
    quiet: Duration,
    /// How long a run elsewhere without a lease, as Noura 0.8.0 and older
    /// leave one, whose lease is closed already, or that the server can't
    /// be asked about, changes nothing before it counts as gone.
    gone: Duration,
    /// How long a message of another device waits before this one answers.
    adopt: Duration,
    /// How long a closed turn waits for the files of the run that closed
    /// it.
    behind: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            retry: Duration::from_secs(1),
            slow: Duration::from_secs(5),
            quiet: Duration::from_secs(15),
            gone: Duration::from_secs(5 * 60),
            adopt: Duration::from_secs(10),
            behind: Duration::from_secs(30),
        }
    }
}

/// Who has a chat's turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    /// This device.
    Mine,
    /// Another device of yours, or a run whose files haven't arrived.
    Elsewhere,
}

/// Messages of a chat that wait while another device has the turn.
#[derive(Debug, Clone)]
struct Away {
    plugin: String,
    provider: String,
    orb: Option<String>,
    /// When to try for the turn again.
    next: Instant,
    tries: u32,
}

/// What this device knows of its chats' turns.
#[derive(Default)]
pub(crate) struct Turns {
    /// By chat: the name of the lease of the turn this device has.
    held: HashMap<String, String>,
    away: HashMap<String, Away>,
    /// By run of another device: what its files said last, and since when.
    seen: HashMap<String, (u64, Instant)>,
    /// By chat: since when a closed turn waits for its run's files.
    behind: HashMap<String, Instant>,
    /// The chats whose turn no run used at the last sweep.
    idle: HashSet<String>,
    swept: Option<Instant>,
    pace: Pace,
    keeping: bool,
}

/// Whether the ended run `record` had a turn of its own, which its lease's
/// name counts. One that did nothing, one that a new message ended while it
/// waited for you, and one taken over gave their turn to the next.
fn had_turn(record: &OrbRun) -> bool {
    match record.status {
        RunStatus::Succeeded | RunStatus::Failed => true,
        RunStatus::Interrupted => record.error_code.as_deref() != Some(TAKEN_OVER),
        RunStatus::Cancelled => record.step > 0 && record.limit.is_none(),
        RunStatus::Queued | RunStatus::Running | RunStatus::Waiting => false,
    }
}

fn turn_name(chat: &str, count: usize) -> String {
    format!("{chat}/turn/{count}")
}

impl Ai {
    /// Keep the turns of the chats where messages wait, from now on.
    pub(super) fn keep_turns(self: &Arc<Self>) {
        if std::mem::replace(&mut lock(&self.turns).keeping, true) {
            return;
        }
        let ai = Arc::downgrade(self);
        let keeper = std::thread::Builder::new()
            .name("chat-turns".to_owned())
            .spawn(move || keep(&ai));
        match keeper {
            Ok(thread) => lock(&self.orb_runner).push(thread),
            Err(error) => tracing::warn!(%error, "the keeper of chats' turns didn't start"),
        }
    }

    /// Wait `by` times less for other devices.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn hasten_turns(&self, by: u32) {
        let pace = Pace::default();
        lock(&self.turns).pace = Pace {
            retry: pace.retry / by,
            slow: pace.slow / by,
            quiet: pace.quiet / by,
            gone: pace.gone / by,
            adopt: pace.adopt / by,
            behind: pace.behind / by,
        };
    }

    /// Whether a device of the account at `site` ran `record`.
    fn ran_by_you(&self, record: &OrbRun, site: &LeaseSite) -> bool {
        self.ran_here(record)
            || record
                .executor
                .as_deref()
                .and_then(Id::from_hex)
                .is_some_and(|device| site.devices.contains_key(&device))
    }

    /// The run of another device of yours that works in `chat`, as far as
    /// its files say. A run of someone else you share the workspace with
    /// has its own turn, and its own bill.
    pub(in crate::ai) fn yours_elsewhere(
        &self,
        engine: &WorkspaceEngine,
        chat: &str,
    ) -> Option<OrbRun> {
        let site = self.lease_site()?;
        orbs::runs(engine, None).ok()?.into_iter().find(|run| {
            run.chat_id == chat
                && run.status == RunStatus::Running
                && !self.ran_here(run)
                && self.ran_by_you(run, &site)
        })
    }

    /// Whether another device of yours works for the Orb `orb`, and showed
    /// it lately.
    pub(in crate::ai) fn orb_busy_elsewhere(&self, engine: &WorkspaceEngine, orb: &str) -> bool {
        let Some(site) = self.lease_site() else {
            return false;
        };
        let working = orbs::runs(engine, Some(orb))
            .unwrap_or_default()
            .into_iter()
            .find(|run| {
                run.status == RunStatus::Running
                    && !self.ran_here(run)
                    && self.ran_by_you(run, &site)
            });
        let gone = lock(&self.turns).pace.gone;
        working.is_some_and(|run| self.quiet_for(engine, &run) < gone)
    }

    /// How long the files of `run`, which another device works on, have
    /// been as they are.
    fn quiet_for(&self, engine: &WorkspaceEngine, run: &OrbRun) -> Duration {
        let messages = engine
            .read_chat(&run.chat_id)
            .map(|read| read.messages)
            .unwrap_or_default();
        let mut hasher = std::hash::DefaultHasher::new();
        run.revision.hash(&mut hasher);
        for message in messages.iter().filter(|message| message.run_id == run.id) {
            message.revision.hash(&mut hasher);
        }
        let now_says = hasher.finish();
        let quiet = {
            let mut turns = lock(&self.turns);
            let seen = turns
                .seen
                .entry(run.id.clone())
                .or_insert((now_says, Instant::now()));
            if seen.0 != now_says {
                *seen = (now_says, Instant::now());
            }
            seen.1.elapsed()
        };
        // One left long ago, as by a computer that broke, doesn't start to
        // count when this device opens the chat.
        let last = messages
            .iter()
            .filter(|message| message.run_id == run.id)
            .map(|message| message.updated.as_str())
            .chain(run.started.as_deref())
            .filter_map(|time| time.parse::<jiff::Timestamp>().ok())
            .max();
        let age = last.map_or(0, |last| {
            self.system.now().duration_since(last).as_secs().max(0)
        });
        let age = Duration::from_secs(u64::try_from(age).unwrap_or(0));
        if age > 6 * Pace::default().gone {
            age
        } else {
            quiet
        }
    }

    /// Take the turn of `chat` for a run of this device, unless another
    /// device of yours has it. Without sync the turn is always this
    /// device's.
    pub(in crate::ai) fn take_turn(&self, engine: &WorkspaceEngine, chat: &str) -> Turn {
        let Some(site) = self.lease_site() else {
            return Turn::Mine;
        };
        if self.has_turn(chat) {
            return Turn::Mine;
        }
        if let Some(run) = self.yours_elsewhere(engine, chat) {
            let pace = lock(&self.turns).pace;
            let quiet = self.quiet_for(engine, &run);
            if quiet < pace.quiet {
                return Turn::Elsewhere;
            }
            let name = turn_name(chat, self.turns_had(engine, chat, &site));
            match self.probe_lease(&site, &name) {
                Probe::Lapsed => {
                    tracing::info!("the device that answered in a chat went away");
                    lock(&self.turns).held.insert(chat.to_owned(), name);
                    self.settle_gone(engine, chat, &site);
                    return Turn::Mine;
                }
                Probe::Alive => return Turn::Elsewhere,
                Probe::Closed | Probe::Unknown if quiet < pace.gone => return Turn::Elsewhere,
                Probe::Closed | Probe::Unknown => self.settle_gone(engine, chat, &site),
            }
        }
        let mut count = self.turns_had(engine, chat, &site);
        loop {
            let name = turn_name(chat, count);
            // Before the lease, so that losing it finds the chat.
            lock(&self.turns).held.insert(chat.to_owned(), name.clone());
            let Taken::Lost(record) = self.take_lease(&name, false) else {
                lock(&self.turns).behind.remove(chat);
                return Turn::Mine;
            };
            let mut turns = lock(&self.turns);
            turns.held.remove(chat);
            if record.is_none_or(|record| record.body.state != LeaseState::Closed) {
                return Turn::Elsewhere;
            }
            // A run this device's files don't show ended. They're behind,
            // or its record is gone for good.
            let wait = turns.pace.behind;
            let since = turns
                .behind
                .entry(chat.to_owned())
                .or_insert_with(Instant::now);
            if since.elapsed() < wait {
                return Turn::Elsewhere;
            }
            count += 1;
        }
    }

    /// How many runs of your devices had a turn in `chat`.
    fn turns_had(&self, engine: &WorkspaceEngine, chat: &str, site: &LeaseSite) -> usize {
        orbs::runs(engine, None)
            .unwrap_or_default()
            .iter()
            .filter(|run| run.chat_id == chat && had_turn(run) && self.ran_by_you(run, site))
            .count()
    }

    /// Say in their records that the runs other devices of yours left in
    /// `chat` are over: this device has the turn now.
    fn settle_gone(&self, engine: &WorkspaceEngine, chat: &str, site: &LeaseSite) {
        let finished = self.system.now().to_string();
        let left = orbs::runs(engine, None).unwrap_or_default();
        for run in left.into_iter().filter(|run| {
            run.chat_id == chat
                && run.status == RunStatus::Running
                && !self.ran_here(run)
                && self.ran_by_you(run, site)
        }) {
            lock(&self.turns).seen.remove(&run.id);
            let settled = orbs::decide_record(engine, &run.id, Some(&run.relative_path), |now| {
                match now.status {
                    RunStatus::Running => taken_over(&finished),
                    _ => Vec::new(),
                }
            });
            if let Err(error) = settled {
                tracing::warn!(code = %error.code, "a run a device left kept its record");
            }
        }
        self.changed();
    }

    /// Say in the record of this device's run `run` that another device
    /// took over from it. False when the disk refused.
    pub(in crate::ai) fn settle_taken_over(&self, engine: &WorkspaceEngine, run: &OrbRun) -> bool {
        let finished = self.system.now().to_string();
        let settled =
            orbs::decide_record(engine, &run.id, Some(&run.relative_path), |now| {
                match now.status {
                    RunStatus::Running => taken_over(&finished),
                    _ => Vec::new(),
                }
            });
        if let Err(error) = &settled {
            tracing::warn!(code = %error.code, "a run another device took over kept its record");
        }
        settled.is_ok()
    }

    /// Whether this device has the turn of `chat`.
    pub(in crate::ai) fn has_turn(&self, chat: &str) -> bool {
        lock(&self.turns).held.contains_key(chat)
    }

    /// Give up the turn of `chat`, which the run `run` had. The next run
    /// takes the next turn when it did something, else the same one.
    pub(in crate::ai) fn end_turn(&self, engine: &WorkspaceEngine, chat: &str, run: Option<&str>) {
        let Some(name) = lock(&self.turns).held.remove(chat) else {
            return;
        };
        let had = run
            .and_then(|run| engine.read_object(run).ok())
            .and_then(|object| orb::read_orb_run(&object).ok())
            .is_some_and(|record| had_turn(&record));
        let state = if had {
            LeaseState::Closed
        } else {
            LeaseState::Released
        };
        self.end_lease_as(&name, state);
    }

    /// Whether the run in `chat` may ask the model again. A device that
    /// was asleep, or offline, for a while first makes sure that no other
    /// one took over. Without the server it goes on, as nothing here needs
    /// it.
    pub(in crate::ai) fn keeps_turn(&self, chat: &str) -> bool {
        if self.lease_site().is_none() {
            return true;
        }
        let Some(name) = lock(&self.turns).held.get(chat).cloned() else {
            return false;
        };
        if !self.lease_fresh(&name) {
            self.renew_now(&name);
        }
        self.has_turn(chat)
    }

    /// Another device has the lease `name` now. When it was a chat's turn,
    /// end the run that had it, so it asks and pays for nothing more, and
    /// return true.
    pub(super) fn lost_turn(&self, name: &str) -> bool {
        let chat = {
            let mut turns = lock(&self.turns);
            let Some(chat) = turns
                .held
                .iter()
                .find(|(_, held)| *held == name)
                .map(|(chat, _)| chat.clone())
            else {
                return false;
            };
            turns.held.remove(&chat);
            chat
        };
        tracing::info!("another device took a chat's turn over");
        let mut streams = Vec::new();
        for run in lock(&self.state).runs.values() {
            if run.chat == chat && run.live() {
                run.tell(Event::Pause(TAKEN_OVER.to_owned()));
                streams.extend(run.operation.clone());
            }
        }
        if let Ok(store) = self.store() {
            for stream in streams {
                let _ = store.cancel_stream(&stream);
            }
        }
        true
    }

    /// The messages that wait in `chat` are for the device that has the
    /// turn. Look after them until a run took them, from a run of `plugin`
    /// that asks `provider`, of the Orb `orb` or a plain chat's.
    pub(in crate::ai) fn wait_for_turn(
        &self,
        plugin: &str,
        chat: &str,
        provider: &str,
        orb: Option<String>,
    ) {
        let mut turns = lock(&self.turns);
        let next = Instant::now() + turns.pace.retry;
        turns.away.insert(
            chat.to_owned(),
            Away {
                plugin: plugin.to_owned(),
                provider: provider.to_owned(),
                orb,
                next,
                tries: 0,
            },
        );
    }

    /// Whether the message `message` that waits is yours to answer, so
    /// nobody pays for what someone else asked. A message that just
    /// arrived in a shared workspace isn't until sync says who wrote it.
    pub(in crate::ai) fn asked_by_you(
        &self,
        engine: &WorkspaceEngine,
        message: &ChatMessage,
    ) -> bool {
        if !engine.shared_workspace() {
            return true;
        }
        let here = lock(&self.state)
            .pending
            .iter()
            .any(|known| known.id == message.id);
        let own = self.lease_site().map(|site| site.account.to_hex());
        here || matches!(
            engine.author_of(&message.relative_path, &message.revision),
            local_core::AuthorRecord::Known { account } if account == own
        )
    }

    /// Stop the answers that stream here and that you stopped on another
    /// device. Between two answers, a run looks for that itself.
    fn heed_stops(&self, engine: &WorkspaceEngine) {
        let streaming: Vec<String> = lock(&self.state)
            .runs
            .values()
            .filter(|run| run.live() && run.operation.is_some() && !run.stopping)
            .map(|run| run.id.clone())
            .collect();
        for run in streaming {
            if self.stop_requested_on_disk(&run, engine)
                && let Err(error) = self.stop(&run)
            {
                tracing::warn!(?error, "a run stopped on another device goes on");
            }
        }
    }

    /// One look at every message that waits for another device's turn.
    fn tend_turns(self: &Arc<Self>) {
        if self.lease_site().is_none() {
            return;
        }
        let Ok(engine) = self.engine() else {
            return;
        };
        self.heed_stops(&engine);
        self.adopt_waiting(&engine);
        let now = Instant::now();
        let due: Vec<(String, Away)> = lock(&self.turns)
            .away
            .iter()
            .filter(|(_, away)| away.next <= now)
            .map(|(chat, away)| (chat.clone(), away.clone()))
            .collect();
        for (chat, away) in due {
            self.tend_turn(&engine, &chat, &away);
        }
    }

    /// Answer what waits in `chat` once this device has the turn.
    fn tend_turn(self: &Arc<Self>, engine: &Arc<WorkspaceEngine>, chat: &str, away: &Away) {
        if !self.waits_for_you(engine, chat) {
            lock(&self.turns).away.remove(chat);
            return;
        }
        let pace = lock(&self.turns).pace;
        // A run here takes them, and a question waits for your answer first.
        let mut wait = pace.retry;
        if !self.works_here(chat)
            && self.question_in(chat).is_none()
            && self.take_turn(engine, chat) == Turn::Mine
        {
            // Without the server, another device may well be at work:
            // the message waits for it to come back.
            let offline = lock(&self.turns)
                .held
                .get(chat)
                .cloned()
                .is_some_and(|name| self.lease_owed_take(&name));
            let waited = pace.slow * away.tries >= pace.gone;
            if offline && !waited {
                self.end_turn(engine, chat, None);
            } else {
                self.answer_pending(
                    engine,
                    &away.plugin,
                    chat,
                    away.orb.as_deref(),
                    &away.provider,
                );
                if self.works_here(chat) {
                    lock(&self.turns).away.remove(chat);
                    return;
                }
                // It couldn't start, as without a provider here.
                self.end_turn(engine, chat, None);
                wait = pace.behind;
            }
        }
        if let Some(known) = lock(&self.turns).away.get_mut(chat) {
            known.tries += 1;
            if known.tries > 5 {
                wait = wait.max(pace.slow);
            }
            known.next = Instant::now() + wait;
        }
    }

    /// Look after messages that you sent on another device, when no device
    /// answers them: it may have gone away right after.
    fn adopt_waiting(&self, engine: &WorkspaceEngine) {
        let pace = {
            let mut turns = lock(&self.turns);
            let pace = turns.pace;
            if turns.swept.is_some_and(|swept| swept.elapsed() < pace.slow) {
                return;
            }
            turns.swept = Some(Instant::now());
            pace
        };
        self.end_idle(engine);
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            return;
        }
        for (chat, run) in engine.pending_chat_messages().unwrap_or_default() {
            if lock(&self.turns).away.contains_key(&chat)
                || lock(&self.state).runs.contains_key(&run)
                || self.works_here(&chat)
            {
                continue;
            }
            let record = engine
                .read_object(&run)
                .ok()
                .and_then(|object| orb::read_orb_run(&object).ok());
            // What a run of this device left has its own rules, and a chat
            // that was interrupted waits for Resume.
            if record.as_ref().is_some_and(|record| {
                self.ran_here(record)
                    || matches!(
                        record.status,
                        RunStatus::Queued | RunStatus::Waiting | RunStatus::Interrupted
                    )
            }) || !self.waits_for_you(engine, &chat)
            {
                continue;
            }
            let Ok(read) = engine.read_chat(&chat) else {
                continue;
            };
            let orb = read.chat.orb_id.filter(|orb| orb != orb::DEFAULT_ORB_ID);
            let (plugin, provider) = if orb.is_some() {
                (orbs::ORBS_PLUGIN, String::new())
            } else {
                match self.plain_provider(&read.messages, &run) {
                    Ok(provider) => (orbs::CHAT_PLUGIN, provider),
                    Err(_) => continue,
                }
            };
            self.wait_for_turn(plugin, &chat, &provider, orb);
            if let Some(away) = lock(&self.turns).away.get_mut(&chat) {
                away.next = Instant::now() + pace.adopt;
            }
        }
    }

    /// Give up the turns that no run uses, as when one couldn't start: the
    /// lease would hold up your other devices.
    fn end_idle(&self, engine: &WorkspaceEngine) {
        let held: Vec<String> = lock(&self.turns).held.keys().cloned().collect();
        let idle: HashSet<String> = held
            .into_iter()
            .filter(|chat| !self.works_here(chat))
            .collect();
        let before = std::mem::replace(&mut lock(&self.turns).idle, idle.clone());
        for chat in idle.intersection(&before) {
            self.end_turn(engine, chat, None);
        }
    }

    /// Whether a run of this session works in `chat`.
    fn works_here(&self, chat: &str) -> bool {
        lock(&self.state)
            .runs
            .values()
            .any(|run| run.chat == chat && (run.live() || run.ending))
    }

    /// The run `id` ended: give up its chat's turn.
    pub(in crate::ai) fn end_turn_of(&self, id: &str) {
        let Some(chat) = lock(&self.state).runs.get(id).map(|run| run.chat.clone()) else {
            return;
        };
        if let Ok(engine) = self.engine() {
            self.end_turn(&engine, &chat, Some(id));
        }
    }
}

/// What the record of a run that another device took over from says.
fn taken_over(finished: &str) -> Vec<(&'static str, Value)> {
    vec![
        (
            "status",
            Value::String(RunStatus::Interrupted.as_str().to_owned()),
        ),
        ("error_code", Value::String(TAKEN_OVER.to_owned())),
        ("stop_requested", Value::Bool(false)),
        ("finished", Value::String(finished.to_owned())),
    ]
}

/// The keeper's loop, until the service goes.
fn keep(ai: &Weak<Ai>) {
    loop {
        std::thread::sleep(TICK);
        let Some(ai) = ai.upgrade() else {
            return;
        };
        if ai.orb_signal.stopped() {
            return;
        }
        ai.tend_turns();
    }
}

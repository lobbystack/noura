//! One run at a time in a chat, across your devices (docs/workspace-format/
//! sync-v2.md §34, ADR 0013). In a workspace that syncs, a run takes its
//! chat's turn before it asks a model, with the lease that Orbs' runs
//! already take. A message you send while another of your devices has the
//! turn is on disk at once, `pending`, and that device's run takes it at its
//! next step, or a run of either device once that one ended.
//!
//! Two answers are a small nuisance, and an answer cut off or a message
//! that waits for good is not. So a device waits only while the server says
//! that another one has the turn, or said so within the last minute, plus a
//! few seconds for the files of a run that just ended. A run stops only when
//! another device took over the turn it had. Without the server, and while
//! sync is paused, every device answers by itself.
//!
//! The lease's name holds how many runs the chat had, and whoever has the
//! turn closes it at the end. A device whose files are behind meets a closed
//! lease and tries the next. A device that goes away leaves its lease to
//! lapse, and the server gives it to the next one that asks.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use local_core::{ChatMessage, WorkspaceEngine};
use serde_json::Value;
use sync_protocol::records::LeaseState;
use sync_protocol::types::Id;
use workspace_format::orb::{self, Limit, OrbRun, RunStatus};

use super::lease::{LeaseSite, Taken};
use super::machine::Event;
use crate::ai::{Ai, lock, orbs};

/// The code of a run that ended because another of your devices took its
/// chat's turn over.
pub(crate) const TAKEN_OVER: &str = "run_taken_over";

/// How often the keeper of turns looks at the messages that wait.
const TICK: Duration = Duration::from_millis(250);

/// How long the files of a run on another device may stay as they are
/// before they count as left behind, once the server says that nobody works
/// in the chat.
const STALE: Duration = Duration::from_secs(5 * 60);

/// How long a device waits for others.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pace {
    /// Between two tries for the turn, the first few times.
    retry: Duration,
    /// Between two tries once the first few failed.
    slow: Duration,
    /// How long the server's word that another device has the turn counts
    /// while the server can't be asked again. A lease nobody renews lapses
    /// in as long.
    trust: Duration,
    /// How long a turn waits for the files of the run that just ended, or
    /// for the server while the files say that another device works.
    behind: Duration,
    /// How long a message of another device waits before this one answers.
    adopt: Duration,
    /// How long a message waits once no run could start for it.
    stuck: Duration,
    /// How long a plain chat's outside call waits for a server that doesn't
    /// answer.
    offline: Duration,
    /// How long the server's word that a message has its answer counts.
    answered: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            retry: Duration::from_secs(1),
            slow: Duration::from_secs(5),
            trust: Duration::from_secs(60),
            behind: Duration::from_secs(10),
            adopt: Duration::from_secs(10),
            stuck: Duration::from_secs(5 * 60),
            offline: Duration::from_secs(10),
            answered: Duration::from_secs(60 * 60),
        }
    }
}

impl Pace {
    /// How long to wait after the try number `tries`.
    fn after(self, tries: u32) -> Duration {
        if tries > 5 { self.slow } else { self.retry }
    }
}

/// Says whether you paused the open workspace's sync.
pub(crate) type SyncPaused = Arc<dyn Fn() -> bool + Send + Sync>;

/// Who has a chat's turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Turn {
    /// This device.
    Mine,
    /// Another device of yours, or one whose files are on their way.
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

/// Why this device waits for a chat's turn, and until when at most.
#[derive(Debug, Clone, Copy)]
struct Wait {
    /// The device that had the turn when the server last said. None while
    /// the files of a run that ended are on their way, or the server
    /// doesn't answer.
    holder: Option<Id>,
    until: Instant,
}

/// What this device knows of its chats' turns.
#[derive(Default)]
pub(crate) struct Turns {
    /// By chat: the lease of the turn this device has, by name and count.
    held: HashMap<String, (String, usize)>,
    away: HashMap<String, Away>,
    /// By chat: why this device doesn't take the turn yet.
    waits: HashMap<String, Wait>,
    /// By chat: the count this device tries next, at least.
    next: HashMap<String, usize>,
    /// The messages that another device answered, as the server says, and
    /// until when that counts. Their files are on their way.
    answered: HashMap<String, Instant>,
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

/// The lease that is closed once the message `message` of `chat` has its
/// answer.
fn answer_name(chat: &str, message: &str) -> String {
    format!("{chat}/answer/{message}")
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

    /// Wait `by` times less for other devices, but not less before this one
    /// answers a message of theirs, which a slow test may still be writing.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn hasten_turns(&self, by: u32) {
        let pace = Pace::default();
        lock(&self.turns).pace = Pace {
            retry: pace.retry / by,
            slow: pace.slow / by,
            trust: pace.trust / by,
            behind: pace.behind / by,
            adopt: pace.adopt,
            stuck: pace.stuck / by,
            offline: pace.offline / by,
            answered: pace.answered / by,
        };
    }

    /// Learn from `paused` whether you paused the open workspace's sync:
    /// its files don't come or go then, so nobody can wait for them.
    pub(crate) fn set_sync_paused(&self, paused: SyncPaused) {
        *lock(&self.sync_paused) = Some(paused);
    }

    /// Where this device takes turns, or none while the workspace doesn't
    /// sync or you paused it.
    pub(in crate::ai) fn turn_site(&self) -> Option<LeaseSite> {
        let paused = lock(&self.sync_paused).clone();
        if paused.is_some_and(|paused| paused()) {
            return None;
        }
        self.lease_site()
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

    /// The runs that other devices of yours work on, as far as their files
    /// say. A run of someone else you share the workspace with has its own
    /// turn, and its own bill.
    fn yours_at_work(&self, engine: &WorkspaceEngine, orb: Option<&str>) -> Vec<OrbRun> {
        let Some(site) = self.turn_site() else {
            return Vec::new();
        };
        let mut runs = orbs::runs(engine, orb).unwrap_or_default();
        runs.retain(|run| {
            run.status == RunStatus::Running
                && !self.ran_here(run)
                && self.ran_by_you(run, &site)
                && !lock(&self.state).runs.contains_key(&run.id)
        });
        runs
    }

    /// The run of another device of yours that works in `chat`, as far as
    /// its files say.
    pub(in crate::ai) fn yours_elsewhere(
        &self,
        engine: &WorkspaceEngine,
        chat: &str,
    ) -> Option<OrbRun> {
        self.yours_in(engine, chat).pop()
    }

    /// The runs of other devices of yours that work in `chat`, as far as
    /// their files say.
    fn yours_in(&self, engine: &WorkspaceEngine, chat: &str) -> Vec<OrbRun> {
        let mut runs = self.yours_at_work(engine, None);
        runs.retain(|run| run.chat_id == chat);
        runs
    }

    /// Whether another device of yours works for the Orb `orb`, and wrote
    /// something lately.
    pub(in crate::ai) fn orb_busy_elsewhere(&self, engine: &WorkspaceEngine, orb: &str) -> bool {
        self.yours_at_work(engine, Some(orb))
            .iter()
            .any(|run| !self.stale(engine, run))
    }

    /// Whether the files of `run` say nothing new since [`STALE`].
    fn stale(&self, engine: &WorkspaceEngine, run: &OrbRun) -> bool {
        let messages = engine
            .read_chat(&run.chat_id)
            .map(|read| read.messages)
            .unwrap_or_default();
        let last = messages
            .iter()
            .filter(|message| message.run_id == run.id)
            .map(|message| message.updated.as_str())
            .chain(run.started.as_deref())
            .filter_map(|time| time.parse::<jiff::Timestamp>().ok())
            .max();
        last.is_none_or(|last| {
            self.system.now().duration_since(last).as_secs_f64() > STALE.as_secs_f64()
        })
    }

    /// Whether the run `record` in `chat` is another device's to go on
    /// with, and the messages under it too: not once this device has the
    /// turn, nor without the sync that would bring its answer.
    pub(in crate::ai) fn stays_elsewhere(&self, record: &OrbRun, chat: &str) -> bool {
        record.status == RunStatus::Running
            && !self.ran_here(record)
            && !self.has_turn(chat)
            && self
                .turn_site()
                .is_some_and(|site| self.ran_by_you(record, &site))
    }

    /// Take the turn of `chat` for a run of this device, unless another
    /// device of yours has it. Without sync the turn is always this
    /// device's.
    pub(in crate::ai) fn take_turn(&self, engine: &WorkspaceEngine, chat: &str) -> Turn {
        let Some(site) = self.turn_site() else {
            lock(&self.turns).waits.remove(chat);
            return Turn::Mine;
        };
        if self.has_turn(chat) {
            return Turn::Mine;
        }
        let at_work = self.yours_in(engine, chat);
        let elsewhere = !at_work.is_empty();
        // Their turns come first: this device is past them when it answered
        // by itself meanwhile.
        let mut theirs: Vec<usize> = at_work
            .iter()
            .filter_map(|run| usize::try_from(run.turn?).ok())
            .collect();
        theirs.sort_unstable_by(|left, right| right.cmp(left));
        let (next, waits) = {
            let turns = lock(&self.turns);
            let next = turns.next.get(chat).copied().unwrap_or(0);
            let waits = turns.waits.get(chat).map(|wait| wait.until);
            (
                next,
                waits.map_or(elsewhere, |until| Instant::now() < until),
            )
        };
        let next = next.max(self.turns_had(engine, chat, &site));
        let mut count = theirs.pop().unwrap_or(next);
        // The devices whose turn in the chat is over, as the server says.
        let mut over = Vec::new();
        loop {
            let name = turn_name(chat, count);
            // Before the lease, so that losing it finds the chat.
            lock(&self.turns)
                .held
                .insert(chat.to_owned(), (name.clone(), count));
            // A server that didn't answer a moment ago holds up no message
            // that nobody else is known to answer.
            let taken = if waits || !self.lease_server_away() {
                self.take_lease(&name, false)
            } else {
                self.owe_lease(&name, &site)
            };
            let (holder, closed) = match &taken {
                Taken::Lost(Some(record)) => (
                    record.body.holder,
                    (record.body.state == LeaseState::Closed).then_some(record.body.signer),
                ),
                _ => (None, None),
            };
            let asked = taken != Taken::Owed;
            let mine = matches!(taken, Taken::Held | Taken::NoSync | Taken::Lost(None));
            if !mine && self.waits_for(chat, &site, holder, asked, elsewhere) {
                lock(&self.turns).held.remove(chat);
                self.drop_lease(&name);
                return Turn::Elsewhere;
            }
            if let Some(signer) = closed {
                over.push(signer);
                count = theirs.pop().unwrap_or_else(|| next.max(count + 1));
                continue;
            }
            // Without an answer, the wait that's over stays, so the next
            // message doesn't start another.
            if asked {
                lock(&self.turns).waits.remove(chat);
            }
            if taken == Taken::Held {
                over.extend(self.lease_taken_from(&name));
                self.settle_gone(engine, chat, &over);
            }
            return Turn::Mine;
        }
    }

    /// Whether this device waits for the turn of `chat`: while `holder` has
    /// it, for a short while once it's closed or, when the server wasn't
    /// `asked`, as long as its last word counts.
    fn waits_for(
        &self,
        chat: &str,
        site: &LeaseSite,
        holder: Option<Id>,
        asked: bool,
        elsewhere: bool,
    ) -> bool {
        let now = Instant::now();
        let mut turns = lock(&self.turns);
        let known = turns.waits.get(chat).copied();
        let wait = match known {
            _ if holder.is_some() => Wait {
                holder,
                until: now + turns.pace.trust,
            },
            Some(known) if !asked || known.holder.is_none() || now >= known.until => {
                let member = known
                    .holder
                    .is_none_or(|holder| site.devices.contains_key(&holder));
                return member && now < known.until;
            }
            None if !elsewhere => return false,
            _ => Wait {
                holder: None,
                until: now + turns.pace.behind,
            },
        };
        turns.waits.insert(chat.to_owned(), wait);
        true
    }

    /// Whether the server said lately that another device of yours has the
    /// turn of `chat`.
    pub(in crate::ai) fn turn_held_elsewhere(&self, chat: &str) -> bool {
        lock(&self.turns)
            .waits
            .get(chat)
            .is_some_and(|wait| wait.holder.is_some() && Instant::now() < wait.until)
    }

    /// Sleep until the look number `tries` at a turn, or until `done`.
    pub(in crate::ai) fn rest_before_look(&self, tries: u32, done: impl Fn() -> bool) {
        let pace = lock(&self.turns).pace;
        let until = Instant::now() + pace.after(tries);
        while Instant::now() < until && !done() {
            std::thread::sleep(TICK.min(until.saturating_duration_since(Instant::now())));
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
    /// `chat` are over, now that the server gave this device the turn: the
    /// ones of the devices in `over`, whose turn ended, and the ones left
    /// long ago. A run that an older Noura works on takes no turn, so it
    /// isn't touched while it writes.
    fn settle_gone(&self, engine: &WorkspaceEngine, chat: &str, over: &[Id]) {
        for run in &self.yours_in(engine, chat) {
            let device = run.executor.as_deref().and_then(Id::from_hex);
            if device.is_some_and(|device| over.contains(&device)) || self.stale(engine, run) {
                self.settle_taken_over(engine, run);
            }
        }
        self.changed();
    }

    /// Say in the record of `run` that another device took over from it.
    /// False when the disk refused.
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

    /// The number of the turn of `chat` that this device has.
    pub(super) fn turn_number(&self, chat: &str) -> Option<u32> {
        let turns = lock(&self.turns);
        let (_, count) = turns.held.get(chat)?;
        u32::try_from(*count).ok()
    }

    /// Give up the turn of `chat`. The next run takes the next one.
    pub(in crate::ai) fn end_turn(&self, chat: &str) {
        let mut turns = lock(&self.turns);
        let Some((name, count)) = turns.held.remove(chat) else {
            return;
        };
        if self.lease_epoch(&name).is_some() {
            let next = turns.next.entry(chat.to_owned()).or_default();
            *next = (*next).max(count + 1);
        }
        drop(turns);
        // Closed, as the server keeps a released one for good.
        self.end_lease_as(&name, LeaseState::Closed);
    }

    /// Whether the run `id` in `chat` may ask the model again: not once
    /// another device took over the turn it had. A device that was asleep,
    /// or offline, for a while first makes sure of that. A run without a
    /// turn, as one that started before the workspace synced, takes it if
    /// it's free, and goes on either way: its messages are its own to
    /// answer.
    pub(in crate::ai) fn keeps_turn(&self, engine: &WorkspaceEngine, id: &str, chat: &str) -> bool {
        if self.turn_site().is_none() || self.taken_over(id) {
            return !self.taken_over(id);
        }
        let held = lock(&self.turns).held.get(chat).cloned();
        match held {
            Some((name, _)) if !self.lease_fresh(&name) => self.renew_now(&name),
            Some(_) => {}
            None if self.lease_server_away() => {}
            None => {
                self.take_turn(engine, chat);
            }
        }
        self.note_turn(engine, id, chat);
        !self.taken_over(id)
    }

    /// Write the turn of `chat` to the record of the run `id`, unless it
    /// says so, for the devices that ask who has it.
    fn note_turn(&self, engine: &WorkspaceEngine, id: &str, chat: &str) {
        let Some(turn) = self.turn_number(chat) else {
            return;
        };
        let step = lock(&self.state)
            .runs
            .get(id)
            .and_then(|run| run.record.as_ref())
            .filter(|record| record.turn != Some(turn))
            .map(|record| record.steps);
        if let Some(step) = step
            && let Err(error) = self.checkpoint(id, engine, step, None)
        {
            tracing::warn!(code = %error.code, "a run's record doesn't name its turn");
        }
    }

    /// Whether another device took over the turn of the run `id`.
    pub(in crate::ai) fn taken_over(&self, id: &str) -> bool {
        lock(&self.state)
            .runs
            .get(id)
            .is_some_and(|run| run.taken_over)
    }

    /// This device doesn't have the lease `name`. When it's a chat's turn,
    /// return true, and when another device `took` it over, end the run
    /// that had it, so it asks, sends and pays for nothing more.
    pub(super) fn lost_turn(&self, name: &str, took: bool) -> bool {
        let chat = lock(&self.turns)
            .held
            .iter()
            .find(|(_, (held, _))| held == name)
            .map(|(chat, _)| chat.clone());
        let Some(chat) = chat else {
            return false;
        };
        let (mut lost, mut streams) = (Vec::new(), Vec::new());
        if took {
            tracing::info!("another device took a chat's turn over");
            for run in lock(&self.state).runs.values_mut() {
                if run.chat == chat && run.live() {
                    run.taken_over = true;
                    run.let_go = true;
                    streams.extend(run.operation.clone());
                    lost.push(run.id.clone());
                }
            }
        }
        // In this order: without a turn, a run counts as one that takes none
        // and sends, and one that ends with its turn moves on to the next.
        self.drop_lease(name);
        lock(&self.turns).held.remove(&chat);
        for run in lost {
            self.let_go(&run);
            self.send_to_run(&run, Event::Pause(TAKEN_OVER.to_owned()));
        }
        if let Ok(store) = self.store() {
            for stream in streams {
                let _ = store.cancel_stream(&stream);
            }
        }
        true
    }

    /// Whether the last renewal of the turn that the run `run` works in is
    /// recent enough to send something, or it has none. A plain chat works
    /// on without a server, as its requests to the model do.
    pub(super) fn turn_fresh(&self, run: &str) -> bool {
        if self.turn_site().is_none() {
            return true;
        }
        let chat = lock(&self.state).runs.get(run).map(|run| run.chat.clone());
        let turn = chat.and_then(|chat| lock(&self.turns).held.get(&chat).cloned());
        let offline = lock(&self.turns).pace.offline;
        turn.is_none_or(|(name, _)| self.lease_fresh(&name))
            || (!self.leases_run(run) && self.no_server_for(offline))
    }

    /// The run `id` in `chat` ended, and the files say so: tell the server
    /// which messages it took, for your devices that get the files late.
    /// Called before the turn ends, as the next device looks once it has it.
    pub(super) fn mark_answered(&self, id: &str, chat: &str) {
        let others = |site: LeaseSite| site.devices.len() > 1;
        let (true, Ok(engine)) = (self.turn_site().is_some_and(others), self.engine()) else {
            return;
        };
        let messages = engine.read_chat(chat).map(|read| read.messages);
        for message in messages.unwrap_or_default() {
            let took = message.run_id == id && message.given().is_some();
            if took && !self.lease_server_away() {
                let name = answer_name(chat, &message.id);
                self.take_lease(&name, false);
                self.end_lease_as(&name, LeaseState::Closed);
            }
        }
    }

    /// Ask the server which of the messages that wait in `chat` another
    /// device answered. One you sent here needs no look, unless it waited
    /// for that device.
    pub(in crate::ai) fn note_answered(&self, engine: &WorkspaceEngine, chat: &str) {
        let waited = lock(&self.turns).away.contains_key(chat);
        for message in self.waiting_messages(engine, chat).unwrap_or_default() {
            let here = || {
                lock(&self.state)
                    .pending
                    .iter()
                    .any(|own| own.id == message.id)
            };
            if (waited || !here())
                && self.asked_by_you(engine, &message)
                && self.lease_closed(&answer_name(chat, &message.id))
            {
                let mut turns = lock(&self.turns);
                let until = Instant::now() + turns.pace.answered;
                turns.answered.insert(message.id, until);
            }
        }
    }

    /// Answer what waits in `chat` even when another device did.
    pub(in crate::ai) fn answer_again(&self, engine: &WorkspaceEngine, chat: &str) {
        for message in self.waiting_messages(engine, chat).unwrap_or_default() {
            lock(&self.turns).answered.remove(&message.id);
        }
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
        turns.away.insert(
            chat.to_owned(),
            Away {
                plugin: plugin.to_owned(),
                provider: provider.to_owned(),
                orb,
                next: Instant::now(),
                tries: 0,
            },
        );
    }

    /// Whether the message `message` that waits is yours to answer, so
    /// nobody pays for what someone else asked. A message that just
    /// arrived in a shared workspace isn't until sync says who wrote it.
    /// One that another device answered isn't either.
    pub(in crate::ai) fn asked_by_you(
        &self,
        engine: &WorkspaceEngine,
        message: &ChatMessage,
    ) -> bool {
        let answered = lock(&self.turns).answered.get(&message.id).copied();
        if answered.is_some_and(|until| Instant::now() < until) {
            return false;
        }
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
        let Ok(engine) = self.engine() else {
            return;
        };
        if self.turn_site().is_some() {
            self.heed_stops(&engine);
        }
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
            let mut turns = lock(&self.turns);
            turns.away.remove(chat);
            turns.waits.remove(chat);
            return;
        }
        let pace = lock(&self.turns).pace;
        let mut wait = pace.after(away.tries);
        // A run here takes them, and a question waits for your answer first.
        if !self.works_here(chat)
            && self.question_in(chat).is_none()
            && self.take_turn(engine, chat) == Turn::Mine
        {
            self.note_answered(engine, chat);
            let waits = self.waits_for_you(engine, chat);
            if waits {
                self.answer_pending(
                    engine,
                    &away.plugin,
                    chat,
                    away.orb.as_deref(),
                    &away.provider,
                );
            }
            let works = self.works_here(chat);
            if !works {
                self.end_turn(chat);
            }
            if works || !waits {
                lock(&self.turns).away.remove(chat);
                return;
            }
            // It couldn't start, as without a provider here.
            wait = pace.stuck;
        }
        if let Some(known) = lock(&self.turns).away.get_mut(chat) {
            known.tries += 1;
            known.next = Instant::now() + wait;
        }
    }

    /// Look after messages that you sent on another device, when no device
    /// answers them: it may have gone away right after, or the message got
    /// here once the run it was for had ended.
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
        self.end_idle();
        let syncs = self.turn_site().is_some();
        if self.executor_role() == crate::ExecutorRole::ClientOnly {
            return;
        }
        for (chat, run) in engine.pending_chat_messages().unwrap_or_default() {
            // Noura ended the run for good, so what waits under it stays.
            let stays = lock(&self.state)
                .runs
                .get(&run)
                .is_some_and(|run| run.held || run.interrupted);
            if stays || lock(&self.turns).away.contains_key(&chat) || self.works_here(&chat) {
                continue;
            }
            let record = engine
                .read_object(&run)
                .ok()
                .and_then(|object| orb::read_orb_run(&object).ok());
            // A run that a quit left is taken up, a question waits for your
            // answer, and a chat that was interrupted for your next message.
            let left = record.as_ref().is_some_and(|record| match record.status {
                RunStatus::Queued => true,
                RunStatus::Running => self.ran_here(record),
                RunStatus::Waiting => record.limit == Some(Limit::Question),
                RunStatus::Interrupted => {
                    record.orb_id == orb::DEFAULT_ORB_ID
                        && record.error_code.as_deref() != Some(TAKEN_OVER)
                }
                RunStatus::Succeeded | RunStatus::Failed | RunStatus::Cancelled => false,
            });
            // Without sync, another device may share the folder in some
            // other way, so the run has to be silent for a while.
            let alone = syncs
                || record
                    .as_ref()
                    .is_some_and(|record| self.stale(engine, record));
            if left || !alone || !self.waits_for_you(engine, &chat) {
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
            // A run that couldn't write to the chat would fail again.
            let failed = lock(&self.state)
                .runs
                .values()
                .any(|run| run.chat == chat && run.held);
            let wait = if failed { pace.stuck } else { pace.adopt };
            if let Some(away) = lock(&self.turns).away.get_mut(&chat) {
                away.next = Instant::now() + wait;
            }
        }
    }

    /// Give up the turns that no run uses, as when one couldn't start: the
    /// lease would hold up your other devices.
    fn end_idle(&self) {
        let held: Vec<String> = lock(&self.turns).held.keys().cloned().collect();
        let idle: HashSet<String> = held
            .into_iter()
            .filter(|chat| !self.works_here(chat))
            .collect();
        let before = std::mem::replace(&mut lock(&self.turns).idle, idle.clone());
        for chat in idle.intersection(&before) {
            self.end_turn(chat);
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
        self.end_turn(&chat);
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

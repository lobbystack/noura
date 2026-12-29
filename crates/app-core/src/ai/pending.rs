//! Messages you send while a run works in the chat. Noura writes each to
//! the chat at once, `pending`, and the run gives the model the ones that
//! wait just before it asks for its next answer, when every call of the
//! answer before has its result. When the run ends first, a new run answers
//! them.
//!
//! The run and the sender write the same chat, so both hold the chat's one
//! lock from reading its revision to writing. A run takes what waits, and
//! ends, under that lock: a message is either taken by the run or found by
//! the run that follows it, never both and never neither.
//!
//! What waits lives in the chat's files, so it outlasts a quit. A run taken
//! up after one takes it at its next step. When the run can't be taken up,
//! your next message answers it too.

use std::{collections::HashSet, sync::Arc, sync::Mutex};

use local_core::{
    AppendChatUserMessageInput, ChatMessage, CoreError, GiveChatMessageInput, WorkspaceEngine,
};
use plugin_host::{AiRequest, AiRun, ServiceError};
use serde_json::Value;
use workspace_format::orb::{self, Limit, OrbRun, RunStatus, StartedBy};

use super::{
    Ai, Ask, chat_error, chat_title, check_tools, lock, orbs,
    run::{lease::Taken, machine},
    service_error, yours,
};

/// How often a chat write that found the chat changed elsewhere tries, and
/// how long apart: another device's change may still be coming in.
const TRIES: u32 = 10;
const PAUSE: std::time::Duration = std::time::Duration::from_millis(100);

impl Ai {
    /// The lock that whoever writes to the chat `chat` holds from reading
    /// its revision until the write is done. Never take it while holding
    /// the service's state, or twice.
    pub(super) fn chat_writes(&self, chat: &str) -> Arc<Mutex<()>> {
        lock(&self.chat_locks)
            .entry(chat.to_owned())
            .or_default()
            .clone()
    }

    /// Send `request` as [`Ai::send`] does, or, while a run works in its
    /// chat, add the message to that run and return the run.
    pub(super) fn send_along(
        self: &Arc<Self>,
        plugin: &str,
        request: AiRequest,
    ) -> Result<AiRun, ServiceError> {
        if request.message.trim().is_empty() {
            return Err(ServiceError::Failed("The message is empty.".to_owned()));
        }
        self.clear_unread_divider(&request.chat);
        if let Ok(engine) = self.engine()
            && let Ok(read) = engine.read_chat(&request.chat)
            && let Some(orb_id) = read.chat.orb_id.as_deref()
        {
            self.clear_unread_divider(orb_id);
        }
        check_tools(&request.tools)?;
        let mut tries = 0;
        loop {
            tries += 1;
            // A message to a chat whose run asked a question answers it.
            if self.question_in(&request.chat).is_none()
                && let Some(run) = self.add_pending(plugin, &request)?
            {
                self.changed();
                self.redraw(plugin);
                return Ok(run);
            }
            match self.send(plugin, request.clone()) {
                // A run started in the chat since, as when the run that
                // follows another won the race: the message joins it.
                Err(_) if tries < TRIES && self.works_in(&request.chat).is_some() => {}
                sent => return sent,
            }
        }
    }

    /// The run that works in `chat`, if one does: a run of this session
    /// until it took its last look at what waits, or one a quit left that
    /// Noura is about to take up, which has no ID here yet.
    pub(super) fn works_in(&self, chat: &str) -> Option<Option<String>> {
        let state = lock(&self.state);
        let working = state
            .runs
            .values()
            .find(|run| run.chat == chat && (run.live() || run.ending))
            .map(|run| Some(run.id.clone()));
        let starts = || {
            let mut starting = state.starting.iter();
            starting
                .find(|(_, known)| *known == chat)
                .map(|(run, _)| Some(run.clone()))
        };
        let recovers = || {
            (state.recovering.contains(chat)
                && self.executor_role() != crate::ExecutorRole::ClientOnly)
                .then_some(None)
        };
        working.or_else(starts).or_else(recovers)
    }

    /// Write the message of `request`, which `plugin` sent, to its chat for
    /// the run that works there. None when none does.
    fn add_pending(
        &self,
        plugin: &str,
        request: &AiRequest,
    ) -> Result<Option<AiRun>, ServiceError> {
        let chat = &request.chat;
        let writes = self.chat_writes(chat);
        let _writing = lock(&writes);
        let engine = self.engine()?;
        let (run, elsewhere) = match self.works_in(chat) {
            Some(run) => (run, false),
            // Another device of yours answers: the message is for its run.
            None => match self.run_to_join(&engine, chat) {
                Some(run) => (Some(run), true),
                None => return Ok(None),
            },
        };
        let mut tries = 0;
        let (written, run) = loop {
            tries += 1;
            let read = engine
                .read_chat(chat)
                .map_err(|error| chat_error(error, chat))?;
            let run = run.clone().unwrap_or_else(|| {
                let last = read.messages.iter().rfind(|message| !message.pending());
                last.map_or_else(
                    || local_core::new_object_id(orb::ORB_RUN_TYPE),
                    |message| message.run_id.clone(),
                )
            });
            let written = engine.append_pending_chat_message(AppendChatUserMessageInput {
                chat_id: chat.clone(),
                run_id: run.clone(),
                content: request.message.clone(),
                epoch: None,
                expected_chat_revision: read.chat.revision,
            });
            match written {
                Ok(written) => break (written.value, run),
                Err(error) if error.code == "revision_conflict" && tries < TRIES => {
                    std::thread::sleep(PAUSE);
                }
                Err(error) => return Err(service_error(error)),
            }
        };
        // While the chat is locked, so no run takes the message before.
        if yours::types_for_you(plugin) {
            self.yours.add_message(&written.id);
        }
        let mut state = lock(&self.state);
        state.pending.push(written);
        if let Some(run) = state.runs.get_mut(&run) {
            run.next_provider = Some(request.provider.clone());
            return Ok(Some(run.public()));
        }
        drop(state);
        if elsewhere {
            let orb = engine
                .read_chat(chat)
                .ok()
                .and_then(|read| read.chat.orb_id)
                .filter(|orb| orb != orb::DEFAULT_ORB_ID);
            self.wait_for_turn(plugin, chat, &request.provider, orb);
        }
        Ok(Some(self.queued_ai_run(&run, chat, &request.provider)))
    }

    /// The run of another device of yours that a message to `chat` joins.
    /// A phone hands an Orb's messages to a computer in its own way.
    fn run_to_join(&self, engine: &WorkspaceEngine, chat: &str) -> Option<String> {
        let run = self.yours_elsewhere(engine, chat)?;
        (run.orb_id == orb::DEFAULT_ORB_ID
            || self.executor_role() != crate::ExecutorRole::ClientOnly)
            .then_some(run.id)
    }

    /// Write `message`, which the run `run` will answer, to `chat`, where it
    /// waits until that run, or another device's, takes it.
    pub(super) fn write_waiting(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        chat: &str,
        message: &str,
    ) -> Result<(), CoreError> {
        let writes = self.chat_writes(chat);
        let _writing = lock(&writes);
        let mut tries = 0;
        let written = loop {
            tries += 1;
            let read = engine.read_chat(chat)?;
            let written = engine.append_pending_chat_message(AppendChatUserMessageInput {
                chat_id: chat.to_owned(),
                run_id: run.to_owned(),
                content: message.to_owned(),
                epoch: None,
                expected_chat_revision: read.chat.revision,
            });
            match written {
                Ok(written) => break written.value,
                Err(error) if error.code == "revision_conflict" && tries < TRIES => {
                    std::thread::sleep(PAUSE);
                }
                Err(error) => return Err(error),
            }
        };
        let mut state = lock(&self.state);
        if let Some(run) = state.runs.get_mut(run) {
            run.message_waits = true;
            if yours::types_for_you(&run.plugin) {
                self.yours.add_message(&written.id);
            }
        }
        state.pending.push(written);
        Ok(())
    }

    /// Whether a message of yours waits in `chat`.
    pub(super) fn waits_for_you(&self, engine: &WorkspaceEngine, chat: &str) -> bool {
        self.waiting_messages(engine, chat)
            .unwrap_or_default()
            .iter()
            .any(|message| self.asked_by_you(engine, message))
    }

    /// The messages of `chat` that wait, oldest first, with the ones this
    /// session wrote that the index doesn't list yet.
    pub(super) fn waiting_messages(
        &self,
        engine: &WorkspaceEngine,
        chat: &str,
    ) -> Result<Vec<ChatMessage>, CoreError> {
        let read = engine.read_chat(chat)?;
        Ok(self.waiting_among(chat, &read.messages))
    }

    /// The messages of `chat` that wait, when its files hold `messages`.
    pub(super) fn waiting_among(&self, chat: &str, messages: &[ChatMessage]) -> Vec<ChatMessage> {
        let mut waiting = lock(&self.state).pending.clone();
        waiting.retain(|message| {
            message.chat_id == chat && !messages.iter().any(|known| known.id == message.id)
        });
        waiting.extend(messages.iter().filter(|known| known.pending()).cloned());
        waiting.sort_by(|left, right| left.place().cmp(&right.place()));
        waiting
    }

    /// The IDs of the messages of `chat` that no run gave the model yet,
    /// oldest first.
    pub(super) fn pending_messages(&self, chat: &str) -> Result<Vec<String>, ServiceError> {
        if lock(&self.state).new_chats.contains(chat) {
            return Ok(Vec::new());
        }
        let engine = self.engine()?;
        // Pages ask as they draw, and mostly nothing waits: the index says
        // so without a look at the chat's files.
        let known = lock(&self.state)
            .pending
            .iter()
            .any(|message| message.chat_id == chat);
        if !known
            && let Ok(listed) = engine.pending_chat_messages()
            && !listed.iter().any(|(listed, _)| listed == chat)
        {
            return Ok(Vec::new());
        }
        let waiting = match self.chat_to_draw(&engine, chat) {
            Some(read) => self.waiting_among(chat, &read.messages),
            None => return Ok(Vec::new()),
        };
        Ok(waiting.into_iter().map(|message| message.id).collect())
    }

    /// The messages of `chat` that wait and that the run `run` may take,
    /// and the runs another device queued for some of them. A message
    /// whose own run another device works on stays with that run, unless
    /// this device has the chat's turn or doesn't sync. One whose run is
    /// queued is free once this device holds that run's lease.
    fn free_messages(
        &self,
        engine: &WorkspaceEngine,
        chat: &str,
        run: &str,
    ) -> Result<(Vec<ChatMessage>, Vec<OrbRun>), CoreError> {
        let mut free = Vec::new();
        let mut queued: Vec<OrbRun> = Vec::new();
        for message in self.waiting_messages(engine, chat)? {
            if !self.asked_by_you(engine, &message) {
                continue;
            }
            let known = message.run_id == run
                || queued.iter().any(|record| record.id == message.run_id)
                || lock(&self.state).runs.contains_key(&message.run_id);
            let record = (!known)
                .then(|| record_of(engine, &message.run_id))
                .flatten();
            match record {
                Some(record) if record.status == RunStatus::Queued => {
                    if !matches!(
                        self.take_lease(&record.id, false),
                        Taken::Held | Taken::NoSync
                    ) {
                        continue;
                    }
                    queued.push(record);
                }
                Some(record) if self.stays_elsewhere(&record, chat) => continue,
                _ => {}
            }
            free.push(message);
        }
        Ok((free, queued))
    }

    /// Whether a device other than this one ran `record`. A device
    /// without an ID can't tell, so to it a run is its own.
    pub(super) fn left_elsewhere(&self, record: &OrbRun) -> bool {
        self.executor_value().is_string() && !self.ran_here(record)
    }

    /// Whether this device ran `record`, as far as the record says.
    pub(super) fn ran_here(&self, record: &OrbRun) -> bool {
        record.executor.is_none() || self.executor_value().as_str() == record.executor.as_deref()
    }

    /// Make every message that waits in `chat` one of the run `run`, in the
    /// order you sent them, and return them. Each is placed now, after
    /// everything the chat holds. With `look`, the ones that the server says
    /// another device answered keep waiting. Call it only between the run's
    /// steps, and without the chat's lock.
    pub(super) fn give_pending(
        &self,
        run: &str,
        engine: &WorkspaceEngine,
        chat: &str,
        look: bool,
    ) -> Result<Vec<ChatMessage>, CoreError> {
        // Taking a queued run's lease may ask the server, so it comes
        // before the lock. What you send from here on waits for the lock,
        // and for the run's next step.
        if look {
            self.note_answered(engine, chat);
        }
        let (free, queued) = self.free_messages(engine, chat, run)?;
        if free.is_empty() {
            return Ok(free);
        }
        let writes = self.chat_writes(chat);
        let mut given = Vec::new();
        for message in free {
            let _writing = lock(&writes);
            let mut tries = 0;
            let message = loop {
                tries += 1;
                let read = engine.read_chat(chat)?;
                let taken = engine.give_chat_message(GiveChatMessageInput {
                    chat_id: chat.to_owned(),
                    message_id: message.id.clone(),
                    run_id: run.to_owned(),
                    epoch: Some(self.run_epoch(run)),
                    expected_chat_revision: read.chat.revision,
                });
                match taken {
                    Ok(taken) => break Some(taken.value),
                    Err(error) if error.code == "revision_conflict" && tries < TRIES => {
                        std::thread::sleep(PAUSE);
                    }
                    // Gone, or given meanwhile, as by another device.
                    Err(error)
                        if matches!(
                            error.code.as_str(),
                            "chat_message_not_found" | "chat_message_not_pending"
                        ) =>
                    {
                        break None;
                    }
                    Err(error) => return Err(error),
                }
            };
            let mut state = lock(&self.state);
            if let Some(message) = message {
                state.pending.retain(|known| known.id != message.id);
                if let Some(run) = state.runs.get_mut(run) {
                    run.written.push(message.clone());
                }
                given.push(message);
            }
        }
        self.took_messages(run, &given);
        for record in queued {
            self.close_queued(engine, &record);
        }
        Ok(given)
    }

    /// The queued run `record`, whose message another run took, is over
    /// before it started.
    fn close_queued(&self, engine: &WorkspaceEngine, record: &OrbRun) {
        let finished = self.system.now().to_string();
        let changes = [
            (
                "status",
                Value::String(RunStatus::Cancelled.as_str().to_owned()),
            ),
            ("finished", Value::String(finished)),
        ];
        let path = Some(record.relative_path.as_str());
        if let Err(error) = orbs::update_record(engine, &record.id, path, &changes) {
            tracing::warn!(code = %error.code, "a queued run kept its record");
        }
        self.end_lease(&record.id, &machine::Ending::Cancelled);
    }

    /// The run `id` ended with `ending` and its record says so: take the
    /// last look at what waits in its chat, and start a run for it. A run
    /// that ended on a question waits for your answer first, and one that
    /// Noura or you ended with everything around it, as Stop all Orbs does,
    /// starts nothing.
    pub(super) fn follow_up(self: &Arc<Self>, id: &str, ending: &machine::Ending) {
        let (chat, plugin, provider, orb, held) = {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(id) else {
                return;
            };
            (
                run.chat.clone(),
                run.plugin.clone(),
                run.next_provider.clone().unwrap_or(run.provider.clone()),
                run.orb.as_ref().map(|job| job.orb_id.clone()),
                run.held || run.interrupted,
            )
        };
        let Ok(engine) = self.engine() else {
            return;
        };
        let waits = {
            let writes = self.chat_writes(&chat);
            let _writing = lock(&writes);
            let waits = self.any_waits(&engine, &chat);
            if let Some(run) = lock(&self.state).runs.get_mut(id) {
                run.ending = false;
            }
            waits
        };
        let stays = held
            || self.orb_signal.stopped()
            || matches!(
                ending,
                machine::Ending::Interrupted(_)
                    | machine::Ending::Waiting(machine::Limit::Question)
            );
        if waits && !stays {
            self.answer_pending(&engine, &plugin, &chat, orb.as_deref(), &provider);
        }
    }

    /// Whether a message waits in `chat` that no queued run will answer.
    fn any_waits(&self, engine: &WorkspaceEngine, chat: &str) -> bool {
        self.waiting_messages(engine, chat)
            .unwrap_or_default()
            .iter()
            .filter(|message| self.asked_by_you(engine, message))
            .any(|message| {
                lock(&self.state).runs.contains_key(&message.run_id)
                    || record_of(engine, &message.run_id).is_none_or(|record| {
                        record.status != RunStatus::Queued && !self.stays_elsewhere(&record, chat)
                    })
            })
    }

    /// Start a run that answers what waits in `chat`, of the Orb `orb` or
    /// a plain chat's that asks `provider`. When it can't start, the
    /// messages keep waiting.
    pub(super) fn answer_pending(
        self: &Arc<Self>,
        engine: &Arc<WorkspaceEngine>,
        plugin: &str,
        chat: &str,
        orb: Option<&str>,
        provider: &str,
    ) {
        let title = self
            .waiting_messages(engine, chat)
            .ok()
            .and_then(|waiting| Some(chat_title(&waiting.first()?.content)));
        let started = match orb {
            None => self.begin_run(plugin, chat, provider, Ask::Pending { typed: false }),
            Some(orb) => orbs::read(engine, orb).and_then(|orb| {
                self.start_orb_run(
                    engine,
                    orbs::Start {
                        orb,
                        plugin: plugin.to_owned(),
                        started_by: StartedBy::You,
                        trigger: None,
                        key: None,
                        object_id: None,
                        slot: None,
                        ask: Ask::Pending { typed: false },
                        title,
                    },
                )
            }),
        };
        match started {
            Ok(_) => self.redraw(plugin),
            Err(error) => tracing::warn!(?error, "a message that waits got no run yet"),
        }
    }

    /// Answer what a quit left waiting, once Noura took up the runs it
    /// could: a quit can fall between a run's end and the run that follows
    /// it. A plain chat whose run was interrupted keeps its message until you
    /// send another, and so does one whose run asked a question. What
    /// another device ran is that device's to answer.
    pub(super) fn answer_left(self: &Arc<Self>, engine: &Arc<WorkspaceEngine>, orbs_on: bool) {
        let left = match engine.pending_chat_messages() {
            Ok(left) => left,
            Err(error) => {
                tracing::warn!(code = %error.code, "Noura couldn't look for messages that wait");
                return;
            }
        };
        let mut seen = HashSet::new();
        for (chat, run) in left {
            if !seen.insert(chat.clone())
                || self.works_in(&chat).is_some()
                || self.question_in(&chat).is_some()
                || !self.any_waits(engine, &chat)
            {
                continue;
            }
            let orbs_on = orbs_on && !lock(&self.state).stopping_orbs;
            let Ok(read) = engine.read_chat(&chat) else {
                continue;
            };
            let orb = read.chat.orb_id.filter(|orb| orb != orb::DEFAULT_ORB_ID);
            let record = record_of(engine, &run);
            let elsewhere = record.as_ref().is_some_and(|record| !self.ran_here(record));
            let asks = record.as_ref().is_some_and(|record| {
                record.status == RunStatus::Waiting && record.limit == Some(Limit::Question)
            });
            let interrupted = record
                .as_ref()
                .is_some_and(|record| record.status == RunStatus::Interrupted);
            if elsewhere || asks || (orb.is_none() && interrupted) || (orb.is_some() && !orbs_on) {
                continue;
            }
            if orb.is_some() {
                self.answer_pending(engine, orbs::ORBS_PLUGIN, &chat, orb.as_deref(), "");
            } else if let Ok(provider) = self.plain_provider(&read.messages, &run) {
                self.answer_pending(engine, orbs::CHAT_PLUGIN, &chat, None, &provider);
            }
        }
    }
}

/// The record of the run `run`, when it has one.
fn record_of(engine: &WorkspaceEngine, run: &str) -> Option<OrbRun> {
    let object = engine.read_object(run).ok()?;
    orb::read_orb_run(&object).ok()
}

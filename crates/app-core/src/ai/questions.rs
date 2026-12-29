//! Questions a run asked with `noura__ask`. The run ends `waiting` with
//! `limit: question` in its record, and the question waits in
//! Waiting for you until you answer. Your answer is your next message in
//! the run's chat, under the same run ID: Noura writes it, sets the record
//! running again and takes the run up from its chat, as after a quit, so
//! an answer continues the run on any device and after a restart.
//!
//! The question's words live in the chat, as the `noura__ask` call's
//! arguments; this service keeps the open ones in memory and reads them
//! again from the run records when a workspace opens.

use std::sync::Arc;

use jiff::Timestamp;
use local_core::{ChatMessage, ChatMessageKind, WorkspaceEngine};
use plugin_host::{AiRun, AiRunStatus, ServiceError};
use serde_json::Value;
use workspace_format::orb::{self, Limit, OrbRun, RunStatus};

use super::{Ai, Record, files, lock, orbs, service_error, yours};

/// A question a run asked and waits on, newest first in Waiting for you.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiQuestion {
    /// The run that asked, which your answer continues.
    pub run: String,
    pub chat: String,
    /// The Orb that asked, by ID and name: the default Orb, Noura, for a
    /// plain chat.
    pub orb_id: String,
    pub orb: String,
    /// The chat's title.
    pub run_title: String,
    pub question: String,
    /// The answers it offers as buttons. Any other answer is a reply.
    pub choices: Vec<String>,
    /// When it asked.
    pub since: Timestamp,
}

/// The tool name of a question in a chat.
fn ask_tool() -> String {
    files::ASK.to_owned()
}

/// The last question the run `run` asked in `messages`.
fn last_question(messages: &[ChatMessage], run: &str) -> Option<files::Asked> {
    let tool = ask_tool();
    messages.iter().rev().find_map(|message| {
        if message.run_id != run
            || message.kind != ChatMessageKind::ToolCall
            || message.tool_name.as_deref() != Some(tool.as_str())
        {
            return None;
        }
        files::asked(&serde_json::from_str::<Value>(&message.content).ok()?)
    })
}

/// A past `ask` tool-call question whose user reply matched one of its
/// preset choices, rendered as a single settled card with no redundant user
/// bubble.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnsweredChoice {
    /// The `ask` tool-call message ID (its plugin markdown node is
    /// `"{ask_message_id}-question"`).
    pub ask_message_id: String,
    /// The following user message ID that picked the choice (hidden as a
    /// standalone bubble).
    pub user_message_id: String,
    /// The question text.
    pub question: String,
    /// Zero-based index of the chosen option (`0` -> `A`, `1` -> `B`, ...).
    pub choice_index: usize,
    /// The chosen option label.
    pub choice_label: String,
}

/// Match `ask` tool calls with preset choices against the immediately
/// following user message in `messages`.
fn match_answered_choices(messages: &[ChatMessage]) -> Vec<AnsweredChoice> {
    let tool = ask_tool();
    let mut answered = Vec::new();
    for (index, message) in messages.iter().enumerate() {
        if message.kind != ChatMessageKind::ToolCall
            || message.tool_name.as_deref() != Some(tool.as_str())
        {
            continue;
        }
        let Some(asked) = serde_json::from_str::<Value>(&message.content)
            .ok()
            .and_then(|value| files::asked(&value))
        else {
            continue;
        };
        if asked.choices.is_empty() {
            continue;
        }
        let Some(user) = messages[index + 1..]
            .iter()
            .find_map(|later| match later.kind {
                ChatMessageKind::ToolResult => None,
                ChatMessageKind::User => Some(Some(later)),
                _ => Some(None),
            })
            .flatten()
        else {
            continue;
        };
        let reply = user.content.trim();
        let Some((choice_index, choice_label)) = asked
            .choices
            .iter()
            .enumerate()
            .find(|(_, choice)| choice.trim() == reply)
        else {
            continue;
        };
        answered.push(AnsweredChoice {
            ask_message_id: message.id.clone(),
            user_message_id: user.id.clone(),
            question: asked.question,
            choice_index,
            choice_label: choice_label.clone(),
        });
    }
    answered
}

impl Ai {
    /// Answered preset-choice questions in the conversation `to` (a plain
    /// chat ID or custom Orb ID). Empty for new chats or when unavailable.
    pub(crate) fn answered_choices(&self, to: &str) -> Vec<AnsweredChoice> {
        if to == orb::DEFAULT_ORB_ID {
            return Vec::new();
        }
        let Ok(engine) = self.engine() else {
            return Vec::new();
        };
        let chat_id = if engine.read_chat(to).is_ok() {
            Some(to.to_owned())
        } else {
            self.thread_of(&engine, to).ok().flatten()
        };
        let Some(chat_id) = chat_id else {
            return Vec::new();
        };
        let Ok(read) = engine.read_chat(&chat_id) else {
            return Vec::new();
        };
        match_answered_choices(&read.messages)
    }

    /// The questions that wait for your answer, newest first.
    pub(crate) fn waiting_questions(&self) -> Vec<AiQuestion> {
        let mut questions = lock(&self.state).questions.clone();
        questions.sort_by_key(|question| std::cmp::Reverse(question.since));
        questions
    }

    /// The run whose question waits in the chat `chat`, if one does.
    pub(super) fn question_in(&self, chat: &str) -> Option<String> {
        lock(&self.state)
            .questions
            .iter()
            .find(|question| question.chat == chat)
            .map(|question| question.run.clone())
    }

    /// Show `question` in Waiting for you, for a test. No run file holds
    /// it, so it comes after the look at what a quit left, which reads the
    /// questions from those.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn add_question(self: &std::sync::Arc<Self>, question: AiQuestion) {
        if let Ok(engine) = self.engine() {
            self.take_up_left_runs(&engine);
        }
        let mut state = lock(&self.state);
        state.questions.retain(|known| known.run != question.run);
        state.questions.push(question);
        drop(state);
        self.changed();
    }

    /// Whether a run of the Orb `orb` waits for your answer.
    pub(super) fn orb_asks(&self, orb: &str) -> bool {
        lock(&self.state)
            .questions
            .iter()
            .any(|question| question.orb_id == orb)
    }

    /// Note the question the run `id` ended on, from its last answer's
    /// calls.
    pub(super) fn note_question(&self, id: &str) {
        let tool = ask_tool();
        let (chat, orb, asked) = {
            let state = lock(&self.state);
            let Some(run) = state.runs.get(id) else {
                return;
            };
            let asked = run
                .tool_calls
                .iter()
                .rev()
                .filter(|call| call.name == tool)
                .find_map(|call| {
                    files::asked(&serde_json::from_str::<Value>(&call.arguments).ok()?)
                });
            (run.chat.clone(), run.orb.clone(), asked)
        };
        let Some(asked) = asked else {
            return;
        };
        let run_title = self
            .engine()
            .ok()
            .and_then(|engine| engine.read_chat(&chat).ok())
            .map(|read| read.chat.title)
            .unwrap_or_default();
        let question = AiQuestion {
            run: id.to_owned(),
            chat,
            orb_id: orb
                .as_ref()
                .map_or_else(|| orb::DEFAULT_ORB_ID.to_owned(), |job| job.orb_id.clone()),
            orb: orb.map_or_else(|| orbs::DEFAULT_ORB_TITLE.to_owned(), |job| job.title),
            run_title,
            question: asked.question,
            choices: asked.choices,
            since: self.system.now(),
        };
        let mut state = lock(&self.state);
        state.questions.retain(|known| known.run != id);
        state.questions.push(question);
    }

    /// Read the questions that wait in the workspace from its run
    /// `records`, as when it opens.
    pub(super) fn load_questions(&self, engine: &WorkspaceEngine, records: &[OrbRun]) {
        let mut questions = Vec::new();
        for record in records.iter().filter(|record| {
            record.status == RunStatus::Waiting && record.limit == Some(Limit::Question)
        }) {
            let Ok(read) = engine.read_chat(&record.chat_id) else {
                continue;
            };
            let Some(asked) = last_question(&read.messages, &record.id) else {
                continue;
            };
            let orb = if record.orb_id == orb::DEFAULT_ORB_ID {
                orbs::DEFAULT_ORB_TITLE.to_owned()
            } else {
                match orbs::read(engine, &record.orb_id) {
                    Ok(orb) => orb.title,
                    Err(_) => continue,
                }
            };
            let since = record
                .finished
                .as_deref()
                .or(record.started.as_deref())
                .and_then(|time| time.parse::<Timestamp>().ok())
                .unwrap_or_else(|| self.system.now());
            questions.push(AiQuestion {
                run: record.id.clone(),
                chat: record.chat_id.clone(),
                orb_id: record.orb_id.clone(),
                orb,
                run_title: read.chat.title,
                question: asked.question,
                choices: asked.choices,
                since,
            });
        }
        lock(&self.state).questions = questions;
    }

    /// Answer the question the run `id` waits on with `answer`, and
    /// continue the run: your answer joins its chat under its ID, its
    /// record says `running` again, and Noura takes it up from its chat, as
    /// Continue does, without a new budget.
    pub(crate) fn answer_question(
        self: &Arc<Self>,
        plugin: &str,
        id: &str,
        answer: &str,
    ) -> Result<AiRun, ServiceError> {
        let answer = answer.trim();
        if answer.is_empty() {
            return Err(ServiceError::Failed("The answer is empty.".to_owned()));
        }
        let engine = self.engine()?;
        let gone = || ServiceError::Failed("This question was answered already.".to_owned());
        let Some(mut record) = engine
            .read_object(id)
            .ok()
            .and_then(|object| orb::read_orb_run(&object).ok())
            .filter(|record| {
                record.status == RunStatus::Waiting && record.limit == Some(Limit::Question)
            })
        else {
            lock(&self.state).questions.retain(|known| known.run != id);
            return Err(gone());
        };
        self.clear_unread_divider(&record.chat_id);
        if record.orb_id != orb::DEFAULT_ORB_ID {
            self.clear_unread_divider(&record.orb_id);
        }
        let (known, busy) = {
            let state = lock(&self.state);
            (
                state.runs.contains_key(id),
                state
                    .runs
                    .values()
                    .any(|run| run.chat == record.chat_id && run.live()),
            )
        };
        if busy {
            return Err(ServiceError::Failed(
                "This chat is still answering your last message.".to_owned(),
            ));
        }
        if record.orb_id != orb::DEFAULT_ORB_ID {
            let orb = orbs::read(&engine, &record.orb_id)?;
            if let Err(pause) = self.grants.check(&engine, &orb, self.system.now()) {
                return Err(ServiceError::Failed(format!(
                    "{} Review it before it runs.",
                    self.pause_words(&engine, &orb, pause)
                )));
            }
        }
        if self.executor_role() == crate::ExecutorRole::ClientOnly
            && record.orb_id != orb::DEFAULT_ORB_ID
        {
            if !self.can_queue_remotely(&engine) {
                return Err(ServiceError::Failed(orbs::CLIENT_ONLY_ORB_ERROR.to_owned()));
            }
            let writes = self.chat_writes(&record.chat_id);
            let _writing = lock(&writes);
            let read = engine.read_chat(&record.chat_id).map_err(service_error)?;
            engine
                .append_chat_user_message(local_core::AppendChatUserMessageInput {
                    chat_id: record.chat_id.clone(),
                    run_id: id.to_owned(),
                    content: answer.to_owned(),
                    epoch: Some(record.epoch),
                    expected_chat_revision: read.chat.revision,
                })
                .map_err(service_error)?;
            orbs::update_record(
                &engine,
                id,
                Some(&record.relative_path),
                &[
                    (
                        "status",
                        Value::String(RunStatus::Queued.as_str().to_owned()),
                    ),
                    ("limit", Value::Null),
                    ("finished", Value::Null),
                    ("executor", Value::Null),
                    ("stop_requested", Value::Bool(false)),
                ],
            )
            .map_err(service_error)?;
            lock(&self.state).questions.retain(|known| known.run != id);
            self.changed();
            return Ok(self.queued_ai_run(id, &record.chat_id, "remote"));
        }
        if !yours::types_for_you(plugin) {
            self.yours.drop_run(id);
        }
        if !known {
            self.restore_run(plugin, &engine, &record, None)?;
        }
        if !self.may_drive(id) {
            return Err(ServiceError::Failed(
                "Another device is running this run.".to_owned(),
            ));
        }
        let held = self.lease_epoch(id).unwrap_or(record.epoch);
        record.epoch = held;
        self.set_run_epoch(id, held);
        self.checkpoint(id, &engine, record.step, None)
            .map_err(service_error)?;
        self.write_message(id, &engine, &record.chat_id, answer)
            .map_err(service_error)?;
        record.limit = None;
        record.status = RunStatus::Running;
        orbs::update_record(
            &engine,
            id,
            Some(&record.relative_path),
            &[
                (
                    "status",
                    Value::String(RunStatus::Running.as_str().to_owned()),
                ),
                ("limit", Value::Null),
                ("finished", Value::Null),
            ],
        )
        .map_err(service_error)?;
        {
            let mut state = lock(&self.state);
            state.questions.retain(|known| known.run != id);
            if let Some(run) = state.runs.get_mut(id) {
                run.plugin = plugin.to_owned();
                run.status = AiRunStatus::Streaming;
                run.failure = None;
                run.waiting = None;
                run.interrupted = false;
                run.stop_requested = false;
                run.resumed = true;
                run.text.clear();
                run.message = None;
                run.tool_calls.clear();
                run.unask_all();
                run.usage = super::run::machine::Usage::default();
                run.record = Some(Record::of(&record));
            }
        }
        let messages = engine
            .read_chat(&record.chat_id)
            .map(|read| read.messages)
            .map_err(service_error)?;
        if let Err(error) = self.take_up(&engine, &record, &messages, true) {
            tracing::warn!(code = %error.code, "an answer didn't continue its run");
            self.fail(id, &error);
        }
        self.changed();
        self.redraw_run(id);
        self.read_run(id)
    }
}

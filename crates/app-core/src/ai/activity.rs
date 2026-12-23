//! What runs changed, and Undo run. Each run's record lists the files its
//! calls created, edited or deleted, and `local_core` keeps a copy of
//! what each change replaced (see `local_core`'s activity module). Here
//! the service reads those lists for the AI plugin, reverses a run's
//! changes when you ask, finishes an undo a quit cut short, and lets old
//! undo copies go.

use std::{sync::Arc, time::SystemTime};

use local_core::{CoreError, WorkspaceEngine};
use plugin_host::{AiChatRun, ServiceError};
use workspace_format::{
    orb::{OrbRun, RunStatus, UndoState},
    run_log::{ChangeState, RunLog},
};

use super::{Ai, orbs, service_error};

impl Ai {
    /// The runs in the chat `chat`, the oldest first, with what each
    /// changed.
    pub(crate) fn chat_runs(&self, chat: &str) -> Result<Vec<AiChatRun>, ServiceError> {
        let engine = self.engine()?;
        let mut runs: Vec<OrbRun> = orbs::runs(&engine, None)
            .map_err(service_error)?
            .into_iter()
            .filter(|run| run.chat_id == chat)
            .collect();
        runs.reverse();
        if runs.is_empty() {
            return Ok(Vec::new());
        }
        let read = self.chat_to_draw(&engine, chat);
        let messages = read.as_ref().map_or(&[][..], |read| &read.messages);
        Ok(runs
            .iter()
            .map(|run| {
                let last = messages
                    .iter()
                    .rev()
                    .find(|message| message.run_id == run.id)
                    .map(|message| message.id.clone());
                chat_run(&engine, run, last)
            })
            .collect())
    }

    /// Reverse the files the run `id` changed, remove the plugins it added,
    /// and say where it stands.
    pub(crate) fn undo_run(&self, id: &str) -> Result<AiChatRun, ServiceError> {
        let engine = self.engine()?;
        if lock_runs_live(self, id) {
            return Err(ServiceError::Failed(
                "This run is still working.".to_owned(),
            ));
        }
        let record = orbs::runs(&engine, None)
            .map_err(service_error)?
            .into_iter()
            .find(|run| run.id == id)
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))?;
        engine
            .undo_run(id, Some(&record.relative_path))
            .map_err(undo_error)?;
        let plugins = self.undo_plugins(id);
        self.changed();
        if let Err(error) = plugins {
            return Err(ServiceError::Failed(error.message));
        }
        let chat = record.chat_id.clone();
        self.chat_runs(&chat)?
            .into_iter()
            .find(|run| run.id == id)
            .ok_or_else(|| ServiceError::NotFound(id.to_owned()))
    }

    /// Finish the undos a quit cut short, then let undo copies past their
    /// time or the size limit go.
    pub(super) fn tend_undo(&self, engine: &Arc<WorkspaceEngine>) {
        for run in orbs::runs(engine, None).unwrap_or_default() {
            if run.undo != Some(UndoState::Undoing) {
                continue;
            }
            if let Err(error) = engine.undo_run(&run.id, Some(&run.relative_path)) {
                tracing::warn!(code = %error.code, "an undo a quit cut short didn't finish");
            }
        }
        let now = SystemTime::UNIX_EPOCH
            + std::time::Duration::from_secs(
                u64::try_from(self.system.now().as_second()).unwrap_or_default(),
            );
        match engine.expire_undo_folders(now) {
            Ok(expired) if !expired.is_empty() => {
                tracing::info!(count = expired.len(), "old undo copies went");
                self.changed();
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(code = %error.code, "old undo copies stayed"),
        }
    }
}

/// Whether the run `id` is still at work in this session.
fn lock_runs_live(ai: &Ai, id: &str) -> bool {
    super::lock(&ai.state)
        .runs
        .get(id)
        .is_some_and(super::Run::live)
}

/// The run `run` for the plugin, whose last message is `last`.
fn chat_run(engine: &WorkspaceEngine, run: &OrbRun, last: Option<String>) -> AiChatRun {
    let log = RunLog::parse(&run.log);
    let changes: Vec<_> = log.changes().collect();
    let open = changes
        .iter()
        .any(|change| change.state == ChangeState::Done);
    let can_undo = !log.is_malformed()
        && run.status != RunStatus::Running
        && !matches!(run.undo, Some(UndoState::Expired))
        && (open || run.undo == Some(UndoState::Undoing))
        && engine.has_undo_folder(&run.id);
    AiChatRun {
        id: run.id.clone(),
        status: orbs::public_status(run.status),
        last_message: last,
        changes: u32::try_from(changes.len()).unwrap_or(u32::MAX),
        can_undo,
        undone: run.undo == Some(UndoState::Undone),
        kept: changes
            .iter()
            .filter(|change| change.state == ChangeState::Kept)
            .map(|change| change.path.clone())
            .collect(),
    }
}

/// Why an undo failed, for the plugin.
fn undo_error(error: CoreError) -> ServiceError {
    ServiceError::Failed(
        match error.code.as_str() {
            "run_running" => "This run is still working.",
            "run_log_malformed" => {
                "This run's record has lines Noura can't read, so it can't be undone."
            }
            "run_undo_expired" => "This device no longer keeps what this run changed.",
            _ => "Noura couldn't undo this run.",
        }
        .to_owned(),
    )
}

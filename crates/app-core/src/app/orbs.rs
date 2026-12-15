//! Orbs, the workspace's personal agents, for kernel screens and tests.
//! Each call reaches the session's AI service, the same one the AI plugin
//! reaches through the `ai` interface, so no window holds Orb logic.

use plugin_host::{AiChatRun, AiModel, AiOrb, AiOrbChanges, AiOrbRun, AiRun};

use super::App;
use crate::AppError;

impl App {
    /// The default Orb, then the open workspace's Orbs by title.
    pub fn orbs(&self) -> Result<Vec<AiOrb>, AppError> {
        self.session.ai.orbs().map_err(orb_error)
    }

    /// What Orbs Home shows: the runs under way and those that ended this
    /// week, and where a run can start.
    pub fn orbs_home(&self) -> Result<crate::OrbsHome, AppError> {
        self.session.ai.orbs_home().map_err(orb_error)
    }

    /// The models of the providers you turned on, each provider's own
    /// first, with the efforts each takes.
    pub fn ai_models(&self) -> Result<Vec<AiModel>, AppError> {
        self.session.ai.models().map_err(orb_error)
    }

    /// Create an Orb named `title` in `Orbs/<title>/`.
    pub fn create_orb(&mut self, title: &str) -> Result<AiOrb, AppError> {
        self.session.ai.create_orb(title).map_err(orb_error)
    }

    /// The Orb `id`'s runs, the newest first, at most `limit`.
    pub fn orb_runs(&self, id: &str, limit: u32) -> Result<Vec<AiOrbRun>, AppError> {
        self.session.ai.orb_runs(id, limit).map_err(orb_error)
    }

    /// The runs in the chat `chat`, the oldest first, with what each
    /// changed.
    pub fn ai_chat_runs(&self, chat: &str) -> Result<Vec<AiChatRun>, AppError> {
        self.session.ai.chat_runs(chat).map_err(orb_error)
    }

    /// Reverse the files the run `run` changed, as Undo run does.
    pub fn undo_ai_run(&mut self, run: &str) -> Result<AiChatRun, AppError> {
        let undone = self.session.ai.undo_run(run).map_err(orb_error);
        self.ai_changed();
        undone
    }

    /// Send `message` to the Orb `id` in its thread. Its tool calls run
    /// without asking.
    pub fn send_to_orb(&mut self, id: &str, message: &str) -> Result<AiRun, AppError> {
        self.session
            .ai
            .send_to_orb(crate::ai::orbs::ORB_PLUGIN, id, message)
            .map_err(orb_error)
    }

    /// Change the Orb `id`'s file, when it still holds `expected_revision`.
    pub fn update_orb(
        &mut self,
        id: &str,
        changes: AiOrbChanges,
        expected_revision: &str,
    ) -> Result<AiOrb, AppError> {
        self.session
            .ai
            .update_orb(
                id,
                changes,
                expected_revision,
                &crate::ai::orbs::Editor::Kernel,
            )
            .map_err(orb_error)
    }

    /// Pause the Orb `id`'s triggers, or let them fire again.
    pub fn set_orb_paused(
        &mut self,
        id: &str,
        paused: bool,
        expected_revision: &str,
    ) -> Result<AiOrb, AppError> {
        self.session
            .ai
            .set_orb_paused(id, paused, expected_revision)
            .map_err(orb_error)
    }

    /// Check every Orb's triggers now: take up the runs a quit left,
    /// catch up on missed schedules, and start the Orbs that waiting events
    /// name. The runner checks by itself every 30 seconds.
    pub fn check_orbs(&mut self) {
        self.session.ai.check_orbs();
    }

    /// Take the open workspace's run leases at `site`, or take none, as the
    /// workspace's sync would say (sync-v2.md §34).
    #[cfg(feature = "test-hooks")]
    pub fn set_lease_site(&mut self, site: Option<crate::LeaseSite>) {
        self.session
            .ai
            .set_lease_sites(std::sync::Arc::new(move || site.clone()));
    }

    /// Wait `wait`, not 5 seconds, for each rank among an Orb's executors
    /// before taking a trigger's run.
    #[cfg(feature = "test-hooks")]
    pub fn set_trigger_rank_wait(&mut self, wait: std::time::Duration) {
        self.session.ai.set_rank_wait(wait);
    }

    /// The client errors that lease records from the sync server reported,
    /// such as `sync_lease_forged`.
    #[cfg(feature = "test-hooks")]
    pub fn lease_problems(&self) -> Vec<&'static str> {
        self.session.ai.lease_problems()
    }

    /// Hand the run `run`'s lease to the device `to`, as moving the run
    /// will.
    #[cfg(feature = "test-hooks")]
    pub fn hand_over_run(
        &mut self,
        run: &str,
        to: sync_protocol::types::Id,
    ) -> Result<(), crate::LeaseError> {
        self.session.ai.hand_over_lease(run, to)
    }

    /// Whether Noura holds every Orb's triggers because you haven't used
    /// Noura on this device in a while.
    pub fn orbs_held(&self) -> bool {
        self.session.ai.orbs_held()
    }

    /// Keep the Orbs' triggers running after a while away, or pause every
    /// Orb that has triggers.
    pub fn keep_orbs_running(&mut self, keep: bool) -> Result<(), AppError> {
        self.session.ai.keep_orbs_running(keep).map_err(orb_error)
    }
}

fn orb_error(error: plugin_host::ServiceError) -> AppError {
    use plugin_host::ServiceError;
    match error {
        ServiceError::NotFound(id) => {
            AppError::new("orb_not_found", format!("No Orb has the ID {id}."))
        }
        ServiceError::RevisionConflict(_) => AppError::new(
            "revision_conflict",
            "The Orb's file changed elsewhere. Showing the latest version.",
        ),
        ServiceError::IdentityConflict(_) => AppError::new(
            "identity_conflict",
            "More than one file holds this Orb's ID, so it doesn't run until only one does.",
        ),
        ServiceError::InvalidProperty(problem) => AppError::new(
            "invalid_property",
            format!(
                "The Orb's {} isn't valid: {}.",
                problem.property, problem.code
            ),
        ),
        ServiceError::AlreadyExists(path) => AppError::new(
            "already_exists",
            format!("{path} already exists. Choose another name."),
        ),
        ServiceError::Failed(message) => AppError::new("orb_failed", message),
        other => AppError::new("orb_failed", format!("{other:?}")),
    }
}

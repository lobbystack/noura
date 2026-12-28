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

    /// The levels of reasoning each of those models takes, without those
    /// that take none.
    pub fn ai_model_levels(&self) -> Result<Vec<crate::AiModelLevels>, AppError> {
        self.session.ai.levels().map_err(orb_error)
    }

    /// How hard the model of the Orb `id` reasons, as you chose it.
    pub fn orb_level(&self, id: &str) -> Result<Option<crate::AiEffortLevel>, AppError> {
        self.session.ai.orb_level(id).map_err(orb_error)
    }

    /// Set how hard the model of the Orb `id` reasons, or clear it.
    pub fn set_orb_level(
        &mut self,
        id: &str,
        level: Option<crate::AiEffortLevel>,
        expected_revision: &str,
    ) -> Result<AiOrb, AppError> {
        self.session
            .ai
            .set_orb_level(id, level, expected_revision)
            .map_err(orb_error)
    }

    /// Create an Orb named `title` in `Orbs/<title>/`.
    pub fn create_orb(&mut self, title: &str) -> Result<AiOrb, AppError> {
        self.session.ai.create_orb(title).map_err(orb_error)
    }

    /// Create an Orb named `title` from a starter template.
    pub fn create_orb_with_template(
        &mut self,
        title: &str,
        template: crate::OrbTemplate,
    ) -> Result<AiOrb, AppError> {
        self.session
            .ai
            .create_orb_with_template(title, template)
            .map_err(orb_error)
    }

    /// Store a secret in the OS keychain for an approved `env` binding on `id`.
    pub fn set_orb_env_secret(
        &mut self,
        id: &str,
        var_name: &str,
        value: &str,
    ) -> Result<(), AppError> {
        self.session
            .ai
            .set_orb_env_secret(id, var_name, value)
            .map_err(orb_error)
    }

    /// Remove a secret from the OS keychain for an `env` binding on `id`.
    pub fn delete_orb_env_secret(&mut self, id: &str, var_name: &str) -> Result<(), AppError> {
        self.session
            .ai
            .delete_orb_env_secret(id, var_name)
            .map_err(orb_error)
    }

    /// List each approved `env` binding on `id` and whether a secret is set.
    pub fn orb_env_configured(&self, id: &str) -> Result<Vec<(String, bool)>, AppError> {
        self.session.ai.orb_env_configured(id).map_err(orb_error)
    }

    /// Queue workspace file paths for `watch <glob>` triggers in tests.
    #[cfg(feature = "test-hooks")]
    pub fn note_watched_files(&mut self, paths: &[String]) {
        self.session.ai.note_watched_files(paths);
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

    /// Whether this device executes Orbs locally or only acts as a client.
    pub fn executor_role(&self) -> crate::ExecutorRole {
        self.session.ai.executor_role()
    }

    /// Change whether this device executes Orbs locally or acts only as a
    /// client (used on mobile hosts and tests).
    pub fn set_executor_role(&mut self, role: crate::ExecutorRole) {
        self.session.ai.set_executor_role(role);
    }

    /// Update the list of online desktop and runner executors heard over
    /// realtime presence for the open workspace.
    pub fn set_executor_presence(&mut self, entries: Vec<crate::ExecutorPresence>) {
        self.session.ai.set_executor_presence(entries);
    }

    /// Send `message` to the Orb `id` in its thread. Its tool calls run
    /// without asking.
    pub fn send_to_orb(&mut self, id: &str, message: &str) -> Result<AiRun, AppError> {
        self.session
            .ai
            .send_to_orb(crate::ai::orbs::ORBS_PLUGIN, id, message)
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
    #[cfg(feature = "test-hooks")]
    pub fn check_orbs(&mut self) {
        self.session.ai.check_orbs();
    }

    /// Call [`Self::check_orbs`] as each Orb's run starts, right after its
    /// record is on disk.
    #[cfg(feature = "test-hooks")]
    pub fn check_orbs_as_runs_start(&mut self) {
        self.session.ai.check_as_runs_start();
    }

    /// Leave the runs a quit left, and missed schedules, to
    /// [`Self::check_orbs`]: a slow computer takes longer to draw a window
    /// than Noura waits before it looks at them by itself.
    #[cfg(feature = "test-hooks")]
    pub fn hold_orb_checks(&mut self) {
        self.session.ai.hold_orb_checks();
    }

    /// Take the open workspace's run leases at `site`, or take none, as the
    /// workspace's sync would say (sync-v2.md §34).
    #[cfg(feature = "test-hooks")]
    pub fn set_lease_site(&mut self, site: Option<crate::LeaseSite>) {
        // Sync gives a device its ID and its leases together.
        self.set_device_id(site.as_ref().map(|site| site.keys.device().to_hex()));
        self.session
            .ai
            .set_lease_sites(std::sync::Arc::new(move || site.clone()));
    }

    /// This device's ID in hex, or none, as the workspace's sync would say.
    #[cfg(feature = "test-hooks")]
    pub fn set_device_id(&mut self, device: Option<String>) {
        self.session
            .ai
            .set_executor(std::sync::Arc::new(move || device.clone()));
    }

    /// Where the open workspace's run blobs and browser state go, or none,
    /// as the workspace's sync would say (sync-v2.md §35).
    #[cfg(feature = "test-hooks")]
    pub fn set_run_blob_site(&mut self, site: Option<crate::RunBlobSite>) {
        self.session
            .ai
            .set_run_blob_sites(std::sync::Arc::new(move || site.clone()));
    }

    /// Attempt the driver's checkpoint of `run` at `step` now, for a test
    /// of the lease fence.
    #[cfg(feature = "test-hooks")]
    pub fn checkpoint_run_at(&mut self, run: &str, step: u32) -> Result<(), AppError> {
        let engine = self
            .workspace_engine()
            .ok_or_else(|| AppError::new("no_workspace", "No workspace is open."))?;
        self.session
            .ai
            .checkpoint(run, &engine, step, None)
            .map_err(|error| AppError::new(&error.code, error.message))
    }

    /// The lease epoch this device holds for `run`, for a test.
    #[cfg(feature = "test-hooks")]
    pub fn lease_epoch(&self, run: &str) -> Option<u64> {
        self.session.ai.lease_epoch(run)
    }

    /// Wait `by` times less for your other devices in a chat.
    #[cfg(feature = "test-hooks")]
    pub fn hasten_chat_turns(&mut self, by: u32) {
        self.session.ai.hasten_turns(by);
    }

    /// Say whether you paused the open workspace's sync.
    #[cfg(feature = "test-hooks")]
    pub fn set_sync_paused(&mut self, paused: bool) {
        self.session
            .ai
            .set_sync_paused(std::sync::Arc::new(move || paused));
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

    /// The last live machine state of `run`, for the fencing test.
    #[cfg(feature = "test-hooks")]
    pub fn live_run_state(&self, run: &str) -> Option<crate::RunState> {
        self.session.ai.live_run_state(run)
    }

    /// Prepare `run` from its files as another engine that synced them
    /// would, and return the state `RunState::resumed` builds, advanced
    /// through `Start`.
    #[cfg(feature = "test-hooks")]
    pub fn resumed_run_state(&mut self, run: &str) -> Result<crate::RunState, AppError> {
        let engine = self
            .workspace_engine()
            .ok_or_else(|| AppError::new("no_workspace", "No workspace is open."))?;
        let object = engine
            .read_object(run)
            .map_err(|error| AppError::new(&error.code, error.message))?;
        let record = workspace_format::orb::read_orb_run(&object)
            .map_err(|error| AppError::new("invalid_run", error.to_string()))?;
        let messages = engine
            .read_chat(&record.chat_id)
            .map_err(|error| AppError::new(&error.code, error.message))?
            .messages;
        if !self.session.ai.holds_run_for_test(run) {
            self.session
                .ai
                .restore_run_for_test(crate::ai::orbs::ORBS_PLUGIN, &engine, &record)
                .map_err(orb_error)?;
        }
        self.session
            .ai
            .resumed_state_for_test(&engine, &record, &messages)
            .map_err(orb_error)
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

impl App {
    /// Whether this account's plan pays for Noura Cloud, which Keep Orbs
    /// running needs.
    pub fn plan_paid(&self) -> bool {
        matches!(
            &self.account().phase,
            crate::account::AccountPhase::SignedIn(view)
                if view.plan.as_ref().is_some_and(|plan| plan.paid)
        )
    }

    /// What the run `run` shows now: its run bar, Thread, Plan, Files and
    /// Sources.
    pub fn read_run_view(&self, run: &str) -> Result<crate::RunView, AppError> {
        self.session.ai.read_run_view(run).map_err(orb_error)
    }

    /// Whether Suggestions is on for the open workspace.
    pub fn ai_suggestions_on(&self) -> bool {
        self.session.ai.suggestions_enabled()
    }

    /// Turn Suggestions on or off for the open workspace.
    pub fn set_ai_suggestions(&mut self, on: bool) -> Result<(), AppError> {
        let changed = self.session.ai.set_suggestions(on).map_err(orb_error);
        self.ai_changed();
        changed
    }

    /// All visible suggestions from `Orbs/Suggested.md`.
    pub fn ai_suggestions(&self) -> Vec<crate::Suggestion> {
        self.session.ai.suggestion_list().0
    }

    /// Whether drawing Orbs Home may start the daily suggestions run, on
    /// unless a test turns it off, for tests that drive a scripted model
    /// one call at a time.
    #[cfg(feature = "test-hooks")]
    pub fn set_ai_suggestions_auto(&mut self, auto: bool) {
        self.session.ai.set_suggestions_auto(auto);
    }

    /// Note that Orbs Home drew, which may start the daily suggestions
    /// run, for tests that don't draw the plugin's page.
    #[cfg(feature = "test-hooks")]
    pub fn check_suggestions(&mut self) {
        self.session.ai.suggestions_due();
    }

    /// Start the default Orb on the suggestion `id`.
    pub fn start_ai_suggestion(&mut self, id: &str) -> Result<AiRun, AppError> {
        let started = self.session.ai.start_suggestion(id).map_err(orb_error);
        self.ai_changed();
        started
    }

    /// Hide the suggestion `id`.
    pub fn hide_ai_suggestion(&mut self, id: &str) -> Result<(), AppError> {
        let changed = self.session.ai.hide_suggestion(id).map_err(orb_error);
        self.ai_changed();
        changed
    }

    /// Whether Keep Orbs running is on for the open workspace.
    pub fn orbs_keep_running_on(&self) -> bool {
        self.session.ai.keep_running_enabled()
    }

    /// Turn Keep Orbs running on or off for the open workspace.
    pub fn set_orbs_keep_running(&mut self, on: bool) -> Result<(), AppError> {
        let changed = self.session.ai.set_keep_running(on).map_err(orb_error);
        self.ai_changed();
        changed
    }

    /// The location chip and Move menu of the run `run`.
    pub fn run_move_menu(&self, run: &str) -> Option<crate::MoveMenu> {
        self.session.ai.move_menu(run, self.plan_paid())
    }

    /// The location chip and menu on Home's composer.
    pub fn composer_move_menu(&self) -> crate::MoveMenu {
        self.session.ai.composer_menu(self.plan_paid())
    }

    /// Pick the place the next run from Home starts at.
    pub fn pick_composer_place(&mut self, place_id: &str) -> Result<(), AppError> {
        self.session
            .ai
            .choose_composer_place(place_id)
            .map_err(|message| AppError::new("place_unavailable", message))
    }

    /// Pick the place `place_id` from the run `run`'s Move menu: moves at
    /// once when nothing stays behind, or waits for Move to confirm.
    pub fn pick_run_place(&mut self, run: &str, place_id: &str) -> Result<(), AppError> {
        let picked = self
            .session
            .ai
            .pick_run_place(run, place_id, self.plan_paid())
            .map_err(|message| AppError::new("move_refused", message));
        self.ai_changed();
        picked
    }

    /// Cancel the move the run `run`'s menu held.
    pub fn cancel_run_move(&mut self, run: &str) {
        self.session.ai.cancel_run_move(run);
        self.ai_changed();
    }

    /// Send the move the menu held when you chose Move.
    pub fn confirm_run_move(&mut self, run: &str) -> Result<(), AppError> {
        let moved = self
            .session
            .ai
            .confirm_run_move(run, self.plan_paid())
            .map_err(|message| AppError::new("move_refused", message));
        self.ai_changed();
        moved
    }

    /// Make an Orb from a request and a schedule, as Repeat does. No run
    /// starts now.
    pub fn create_orb_from_request(
        &mut self,
        request: &str,
        schedule: &str,
    ) -> Result<AiOrb, AppError> {
        let created = self
            .session
            .ai
            .create_orb_from_request(request, schedule)
            .map_err(orb_error);
        self.ai_changed();
        created
    }

    /// Whether Noura offers to run Orbs away from your computers: Keep Orbs
    /// running, Runners and Noura Cloud.
    pub fn runs_orbs_on_servers(&self) -> bool {
        self.session.ai.runs_orbs_on_servers()
    }

    /// Offer to run Orbs away from your computers, for tests.
    #[cfg(feature = "test-hooks")]
    pub fn set_runs_orbs_on_servers(&mut self, on: bool) {
        self.session.ai.set_test_runs_on_servers(on);
        self.ai_changed();
    }

    /// The self-hosted runners paired with this account, by name.
    pub fn orbs_runners(&self) -> Vec<String> {
        self.session.ai.runners()
    }

    /// Set the runners the Orbs page lists, for tests.
    #[cfg(feature = "test-hooks")]
    pub fn set_orbs_runners(&mut self, runners: Vec<String>) {
        self.session.ai.set_test_runners(runners);
        self.ai_changed();
    }

    /// A computer is going to sleep or shut down: with Keep Orbs running
    /// on, move its running Orbs to Noura Cloud or a runner before it
    /// stops.
    pub fn handles_system_sleep(&mut self) -> usize {
        let moved = self
            .session
            .ai
            .system_sleep(self.session.ai.keep_running_enabled(), self.plan_paid());
        self.ai_changed();
        moved
    }

    /// Add places other than this device and Noura Cloud, for tests.
    #[cfg(feature = "test-hooks")]
    pub fn set_orb_places(&mut self, places: Vec<crate::TestPlace>) {
        self.session.ai.set_test_places(places);
    }

    /// Set what a run would leave behind and why it can't move, for
    /// tests.
    #[cfg(feature = "test-hooks")]
    pub fn set_run_move_facts(&mut self, run: &str, facts: crate::MoveFacts) {
        self.session.ai.set_test_move_facts(run, facts);
    }

    /// Show a move under way, for tests.
    #[cfg(feature = "test-hooks")]
    pub fn set_run_moving(&mut self, run: &str, to: Option<crate::RunLocation>) {
        self.session.ai.set_test_moving(run, to);
    }

    /// Note that another device took the run `run` over, for tests.
    #[cfg(feature = "test-hooks")]
    pub fn note_run_continued(&mut self, run: &str, place: crate::RunLocation) {
        self.session.ai.mark_continued(run, place);
        self.ai_changed();
    }
}

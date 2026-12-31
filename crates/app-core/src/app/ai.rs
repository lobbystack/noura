//! AI providers in Settings and the prompt that asks before a tool call
//! runs. Every window shares the session's AI service. Noura draws the
//! prompt itself, so no plugin can draw one that allows a call.

use super::{App, Change};
use crate::{
    AiKeyTry, AiProviderChoice, AiProviderInput, AiProviderModel, AiProviderRow, AiQuestion,
    AiToolPrompt, AppError, ChatGptStatus,
    ai::{chatgpt::CHATGPT_USAGE_URL, provider_choices},
};

impl App {
    /// Counts changes to AI providers, keys, prompts, and ChatGPT status.
    pub fn ai_version(&self) -> u64 {
        self.session.ai.version()
    }

    /// The AI providers set up on this device, with whether each has a
    /// key.
    pub fn ai_providers(&self) -> Vec<AiProviderRow> {
        self.session.ai.provider_rows()
    }

    /// The kinds of provider Noura connects to, each with the name
    /// Settings shows.
    #[cfg(feature = "test-hooks")]
    pub fn ai_provider_kinds(&self) -> &'static [(&'static str, &'static str)] {
        crate::ai::provider_kinds()
    }

    /// The providers you connect with only a key, from the models.dev
    /// catalog, sorted by name, each with whether it is connected.
    pub fn ai_provider_choices(&self) -> Vec<AiProviderChoice> {
        provider_choices(&self.ai_providers())
    }

    /// Connect the provider with catalog ID `id`, one of
    /// [`Self::ai_provider_choices`], with `key`: the key goes to this
    /// computer's credential store, and a provider you hadn't set up gets
    /// the catalog's kind, address and model, and turns on. A provider you had keeps its settings. Returns its ID.
    pub fn connect_ai_provider(&mut self, id: &str, key: &str) -> Result<String, AppError> {
        let input = self.session.ai.connection(id, key)?;
        self.save_ai_provider(input)
    }

    /// As [`Self::connect_ai_provider`], once the provider was asked about
    /// `key`, off this thread. A key it refuses isn't saved, and one it
    /// couldn't be asked about is saved and marked. [`Self::ai_key_try`]
    /// says how it goes.
    pub fn try_ai_provider_key(&mut self, id: &str, key: &str) -> Result<(), AppError> {
        self.session.ai.try_key(id, key)
    }

    /// The key you saved last with [`Self::try_ai_provider_key`], while it's
    /// checked or when it didn't go in.
    pub fn ai_key_try(&self) -> Option<AiKeyTry> {
        self.session.ai.key_try()
    }

    /// Forget that key: a check still under way saves nothing.
    pub fn drop_ai_key_try(&mut self) {
        self.session.ai.drop_key_try();
    }

    /// Check the saved key of the provider `id` again.
    pub fn check_ai_provider_key(&mut self, id: &str) {
        self.session.ai.check_saved_key(id);
    }

    /// Ask an LM Studio server at `endpoint` (with optional `key`) for its
    /// available models off this thread. [`Self::lm_studio_models`] reports
    /// the current state.
    pub fn fetch_lm_studio_models(&mut self, endpoint: &str, key: Option<&str>) {
        self.session.ai.fetch_lm_studio_models(endpoint, key);
        self.ai_changed();
    }

    /// The last LM Studio setup-form model probe, if any.
    pub fn lm_studio_models(&self) -> Option<crate::LmStudioModelsState> {
        self.session.ai.lm_studio_models()
    }

    /// Clear the setup-form LM Studio model probe.
    pub fn clear_lm_studio_models(&mut self) {
        self.session.ai.clear_lm_studio_models();
        self.ai_changed();
    }

    /// Refresh the live model list of a saved local provider (such as LM
    /// Studio) off this thread.
    pub fn refresh_ai_provider_models(&mut self, id: &str) {
        self.session.ai.refresh_provider_models(id);
    }

    /// How Continue with ChatGPT stands: signed in, waiting for the
    /// browser, or why the last try didn't work.
    pub fn chatgpt_status(&self) -> ChatGptStatus {
        self.session.ai.chatgpt_status()
    }

    /// Open the ChatGPT sign-in in the browser. Once you sign in there,
    /// requests to the ChatGPT provider use your ChatGPT plan, and its
    /// tokens stay in this computer's credential store.
    pub fn sign_in_with_chatgpt(&mut self) {
        self.session.ai.sign_in_with_chatgpt();
        self.ai_changed();
    }

    /// Stop waiting for the ChatGPT sign-in.
    pub fn cancel_chatgpt_sign_in(&mut self) {
        self.session.ai.cancel_chatgpt_sign_in();
        self.ai_changed();
    }

    /// Sign out of ChatGPT: OpenAI ends the session, and the provider and
    /// its tokens leave this computer.
    pub fn sign_out_chatgpt(&mut self) {
        self.session.ai.sign_out_chatgpt();
        self.ai_changed();
    }

    /// You saw that Noura now uses your ChatGPT plan.
    pub fn dismiss_chatgpt_notice(&mut self) {
        self.session.ai.dismiss_chatgpt_notice();
        self.ai_changed();
    }

    /// Open ChatGPT's usage settings, where you limit what Noura uses of
    /// your plan.
    pub fn open_chatgpt_usage(&mut self) {
        self.open_link(CHATGPT_USAGE_URL);
    }

    /// Sign in with ChatGPT at `endpoints` in place of OpenAI's. Tests
    /// point it at a fake on this computer.
    #[cfg(feature = "test-hooks")]
    pub fn set_chatgpt_endpoints(&mut self, endpoints: crate::ChatGptEndpoints) {
        self.session.ai.set_chatgpt_endpoints(endpoints);
    }

    /// The models the provider `id` offers, with whether the pickers show
    /// each: its
    /// own model first, then, for a provider from the catalog, the
    /// catalog's other models by name. A provider the catalog doesn't
    /// list offers its own model, and an Anthropic one also Anthropic's
    /// current models. Empty when there is no such provider.
    pub fn ai_provider_models(&self, id: &str) -> Vec<AiProviderModel> {
        self.session.ai.provider_models(id)
    }

    /// Show (`enabled`) or hide the model `model` of the provider
    /// `provider` in the plugins' model pickers. Until you choose, a
    /// provider from the catalog shows the current models that call tools
    /// and that many providers offer, and a small one all that call tools;
    /// `shown_at_first` in `ai/models.rs` has the rule. A provider outside
    /// the catalog shows every model it offers until you choose. The choice
    /// is kept even where it changes nothing yet, so a later catalog
    /// doesn't change it. The provider's own model always shows, so a
    /// picker always has one: choose another with
    /// [`Self::save_ai_provider`] before you hide it.
    pub fn set_ai_model_enabled(
        &mut self,
        provider: &str,
        model: &str,
        enabled: bool,
    ) -> Result<(), AppError> {
        let changed = self.session.ai.set_model_enabled(provider, model, enabled);
        self.ai_changed();
        changed
    }

    /// Show or hide the models `models` of the provider `provider` at
    /// once, as Turn all on and Turn all off do, by the rules of
    /// [`Self::set_ai_model_enabled`]. Hiding them passes over the
    /// provider's own model, which always shows.
    pub fn set_ai_models_enabled(
        &mut self,
        provider: &str,
        models: &[&str],
        enabled: bool,
    ) -> Result<(), AppError> {
        let changed = self
            .session
            .ai
            .set_models_enabled(provider, models, enabled);
        self.ai_changed();
        changed
    }

    /// Why Noura can't read its AI provider settings on this computer, if
    /// it can't.
    pub fn ai_settings_problem(&self) -> Option<String> {
        self.session.ai.problem()
    }

    /// Add a provider, or change one. Its key goes to this computer's
    /// credential store, and the settings stay in this device's app data.
    /// An endpoint must use HTTPS unless it points at this computer.
    /// Returns the provider's ID.
    pub fn save_ai_provider(&mut self, input: AiProviderInput) -> Result<String, AppError> {
        let is_lm_studio = input.kind.trim() == local_core::LM_STUDIO_KIND;
        let saved = self.session.ai.save_provider(input);
        if is_lm_studio && let Ok(id) = &saved {
            self.session.ai.refresh_local_models_if_due();
            let _ = id;
        }
        self.ai_changed();
        saved
    }

    /// Remove a provider and its key. Its running requests stop.
    pub fn remove_ai_provider(&mut self, id: &str) -> Result<(), AppError> {
        let removed = self.session.ai.remove_provider(id);
        self.ai_changed();
        removed
    }

    /// Disconnect a provider: the answers that use it stop, and it goes with
    /// its key. Nothing reaches it until you connect it again.
    pub fn disconnect_ai_provider(&mut self, id: &str) -> Result<(), AppError> {
        let removed = self.session.ai.disconnect_provider(id);
        self.ai_changed();
        removed
    }

    /// Remove a provider's key from the credential store.
    pub fn remove_ai_provider_key(&mut self, id: &str) -> Result<(), AppError> {
        let removed = self.session.ai.remove_key(id);
        self.ai_changed();
        removed
    }

    /// Whether a chat asks before each call to a tool that may change the
    /// workspace. On by default. A tool its plugin's manifest lists as
    /// read-only, and that you approved as one, never asks, and with this
    /// off no call asks.
    pub fn ai_asks_before_changes(&self) -> bool {
        self.session.ai.asks_before_changes()
    }

    /// Ask before each call to a tool that may change the workspace, or
    /// don't. This device keeps the choice in its app data.
    pub fn set_ai_asks_before_changes(&mut self, on: bool) -> Result<(), AppError> {
        let saved = self.session.ai.set_asks_before_changes(on);
        self.ai_changed();
        saved
    }

    /// The runs that reached one of their budgets and wait for you to let
    /// them continue, newest first.
    pub fn ai_waiting_runs(&self) -> Vec<crate::AiWaitingRun> {
        self.session.ai.waiting_runs()
    }

    /// Stop the run `run`: cancels it locally when it runs on this device,
    /// or writes `stop_requested: true` on the canonical run record when it
    /// runs on another device.
    pub fn stop_ai_run(&mut self, run: &str) -> Result<(), AppError> {
        let stopped = self.session.ai.stop(run).map_err(|error| match error {
            plugin_host::ServiceError::NotFound(_) => {
                AppError::new("ai_run_not_found", "Noura couldn't find that run.")
            }
            plugin_host::ServiceError::Failed(message) => AppError::new("ai_run_stop", message),
            _ => AppError::new("ai_run_stop", "Noura couldn't stop that run."),
        });
        self.ai_changed();
        stopped
    }

    /// Let the waiting run `run` continue with one more budget of each
    /// kind. It goes on in its chat, from where it stopped.
    pub fn continue_ai_run(&mut self, run: &str) -> Result<(), AppError> {
        let plugin = self.run_plugin(run);
        let continued = self
            .session
            .ai
            .continue_run(plugin, run, None)
            .map(|_| ())
            .map_err(|error| {
                let message = match error {
                    plugin_host::ServiceError::Failed(message) => message,
                    _ => "This run can't continue anymore.".to_owned(),
                };
                AppError::new("ai_run_not_continued", message)
            });
        self.ai_changed();
        continued
    }

    /// Every sign-in or payment a run waits for you to finish in its
    /// browser, the newest first: "Sign in to example.com" or "Pay on
    /// example.com". Taking over the run's browser and handing it back
    /// finishes it.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn ai_browser_waits(&self) -> Vec<crate::AiBrowserWait> {
        self.session.ai.browser_waits()
    }

    /// You finished the sign-in or payment the run `run` waits for, and
    /// it goes on.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn finish_ai_browser_wait(&mut self, run: &str) {
        self.session.ai.finish_browser_wait(run);
    }

    /// The Orb's browser the run `run` uses, for its live view and
    /// takeover, once the run used it.
    #[cfg(not(any(target_os = "ios", target_os = "android")))]
    pub fn ai_run_browser(
        &self,
        run: &str,
    ) -> Option<std::sync::Arc<orb_runtime::browser::OrbBrowser>> {
        self.session.ai.run_browser(run)
    }

    /// The tool call waiting for your answer, if one is: the model asked to
    /// run a plugin's tool with this input.
    pub fn ai_tool_prompt(&self) -> Option<AiToolPrompt> {
        self.session.ai.tool_prompt()
    }

    /// The call the approval sheet shows now, if one: the one you opened
    /// with Details, or a plain chat's call while Waiting for you doesn't
    /// show. An Orb's call waits in Waiting for you until you open it.
    pub fn approval_sheet(&self) -> Option<AiToolPrompt> {
        self.session.ai.sheet_prompt()
    }

    /// Answer the prompt about `prompt`'s tool call: run it once, or not.
    /// Noura writes the call's result to the chat either way, and an answer
    /// to a prompt that's no longer showing changes nothing.
    pub fn answer_ai_tool(&mut self, prompt: &AiToolPrompt, allow: bool) {
        self.session
            .ai
            .answer_tool(&prompt.run, &prompt.call, allow);
        self.ai_changed();
    }

    /// Answer the approval sheet about `prompt`'s call: allow it for
    /// `scope`, or deny it with none. Allowing writes a signed approval,
    /// or for Always widens the Orb's file and signs its grant; the call
    /// runs either way, and the error says what wasn't kept. Allowing a
    /// call that no longer waits runs nothing, and a notice says so.
    pub fn answer_ai_approval(
        &mut self,
        prompt: &AiToolPrompt,
        scope: Option<crate::approvals::ApprovalScope>,
    ) -> Result<(), AppError> {
        let answered = self
            .session
            .ai
            .answer_approval(&prompt.run, &prompt.call, scope);
        if let Err(error) = &answered
            && error.code == "approval_gone"
        {
            self.show_notice("Couldn't do that", error.clone(), None);
        }
        self.ai_changed();
        answered
    }

    /// Every tool call that waits for your answer, the newest first.
    pub fn ai_waiting_approvals(&self) -> Vec<AiToolPrompt> {
        self.session.ai.waiting_prompts()
    }

    /// Every question a run asked that waits for your answer, the newest
    /// first.
    pub fn ai_waiting_questions(&self) -> Vec<AiQuestion> {
        self.session.ai.waiting_questions()
    }

    /// Answer the question the run `run` waits on with `answer`, a choice
    /// or words of your own. The answer joins the run's chat and the same
    /// run goes on.
    pub fn answer_ai_question(&mut self, run: &str, answer: &str) -> Result<(), AppError> {
        let plugin = self.run_plugin(run);
        let answered = self
            .session
            .ai
            .answer_question(plugin, run, answer)
            .map(|_| ())
            .map_err(|error| match error {
                plugin_host::ServiceError::Failed(message) => AppError::new("ai_question", message),
                _ => AppError::new("ai_question", "Noura couldn't send your answer."),
            });
        if let Err(error) = &answered {
            self.show_notice("Answer not sent", error.clone(), None);
        }
        self.ai_changed();
        answered
    }

    /// The plugin that owns the run `run`: Chat for plain chats, Orbs for
    /// custom Orbs.
    fn run_plugin(&self, run: &str) -> &'static str {
        self.workspace()
            .map(crate::Workspace::shared_engine)
            .and_then(|engine| engine.read_object(run).ok())
            .and_then(|object| workspace_format::orb::read_orb_run(&object).ok())
            .map_or(crate::ai::orbs::ORBS_PLUGIN, |record| {
                crate::ai::orbs::plugin_for_orb(&record.orb_id)
            })
    }

    /// Plain chats in the open workspace (excluding Orb threads).
    pub fn plain_chats(&self) -> Result<Vec<plugin_host::AiChat>, AppError> {
        let chats = self
            .session
            .ai
            .access(crate::ai::orbs::CHAT_PLUGIN)
            .chats()
            .map_err(|error| AppError::new("ai_chat", format!("{error:?}")))?;
        Ok(chats
            .into_iter()
            .filter(|chat| {
                chat.orb
                    .as_deref()
                    .is_none_or(|orb| orb == workspace_format::orb::DEFAULT_ORB_ID)
            })
            .collect())
    }

    /// Messages of the plain chat `chat_id`.
    pub fn read_ai_chat(
        &self,
        chat_id: &str,
    ) -> Result<(plugin_host::AiChat, Vec<plugin_host::AiMessage>), AppError> {
        self.session
            .ai
            .access(crate::ai::orbs::CHAT_PLUGIN)
            .read_chat(chat_id)
            .map_err(|error| match error {
                plugin_host::ServiceError::Failed(message) => AppError::new("ai_chat", message),
                plugin_host::ServiceError::NotFound(_) => {
                    AppError::new("chat_not_found", "Noura couldn't find that chat.")
                }
                _ => AppError::new("ai_chat", "Noura couldn't open that chat."),
            })
    }

    /// Start a new plain chat (its file is created on disk when the first message sends).
    pub fn create_ai_chat(&mut self) -> Result<plugin_host::AiChat, AppError> {
        self.session
            .ai
            .access(crate::ai::orbs::CHAT_PLUGIN)
            .create_chat()
            .map_err(|error| match error {
                plugin_host::ServiceError::Failed(message) => AppError::new("ai_chat", message),
                _ => AppError::new("ai_chat", "Noura couldn't start a new chat."),
            })
    }

    /// Send `message` in the plain chat `chat_id` using the default configured AI provider.
    pub fn send_ai_chat_message(&mut self, chat_id: &str, message: &str) -> Result<(), AppError> {
        let provider = self
            .session
            .ai
            .default_provider()
            .map_err(|error| match error {
                plugin_host::ServiceError::Failed(message) => AppError::new("ai_provider", message),
                _ => AppError::new("ai_provider", "Set up a model first."),
            })?;
        self.session
            .ai
            .access(crate::ai::orbs::CHAT_PLUGIN)
            .send(plugin_host::AiRequest {
                chat: chat_id.to_owned(),
                provider,
                message: message.to_owned(),
                tools: Vec::new(),
            })
            .map(|_| ())
            .map_err(|error| match error {
                plugin_host::ServiceError::Failed(message) => AppError::new("ai_chat", message),
                plugin_host::ServiceError::NotFound(_) => {
                    AppError::new("ai_provider", "Set up a model first.")
                }
                _ => AppError::new("ai_chat", "Noura couldn't send that message."),
            })?;
        self.ai_changed();
        Ok(())
    }

    /// Show `prompt` as the approval sheet, as if a run had asked it,
    /// until you answer it.
    #[cfg(feature = "test-hooks")]
    pub fn show_ai_prompt(&mut self, prompt: AiToolPrompt) {
        self.session.ai.show_prompt(prompt);
        self.ai_changed();
    }

    /// Show `question` in Waiting for you as if a run had asked it.
    #[cfg(feature = "test-hooks")]
    pub fn add_ai_question(&mut self, question: AiQuestion) {
        self.session.ai.add_question(question);
        self.ai_changed();
    }

    /// Talk to AI providers through `client` from the next request on.
    /// Noura uses the `genai` client until a client sets another, as tests
    /// do with a fake provider.
    #[cfg(feature = "test-hooks")]
    pub fn set_ai_client(&mut self, client: std::sync::Arc<dyn local_core::AiStreamer>) {
        self.session.ai.set_client(client);
    }

    /// How many times the footers under finished answers read a run's
    /// record.
    #[cfg(feature = "test-hooks")]
    pub fn answer_record_reads(&self) -> usize {
        self.session.ai.answer_record_reads()
    }

    /// How many times chats drew, and how many times that read their files.
    #[cfg(feature = "test-hooks")]
    pub fn chat_draws(&self) -> (usize, usize) {
        self.session.ai.chat_draws()
    }

    /// Stop AI runs where `stop` says, as a quit would, from now on.
    #[cfg(feature = "test-hooks")]
    pub fn stop_ai_runs_at(&mut self, stop: Option<crate::AiRunStop>) {
        self.session.ai.stop_runs_at(stop);
    }

    /// Whether calls of the run `run` may still start on this device.
    #[cfg(feature = "test-hooks")]
    pub fn ai_run_works(&self, run: &str) -> bool {
        self.session.ai.run_works(run)
    }

    /// Call `gate` with each AI tool call's tool name, on the call's own
    /// thread, before it runs. An install calls it again with
    /// `install_plugin: trying` before each action of the trial, and at
    /// `install_plugin: checked` right before the build goes in.
    #[cfg(feature = "test-hooks")]
    pub fn set_ai_tool_gate(&mut self, gate: Option<crate::AiToolGate>) {
        self.session.ai.set_tool_gate(gate);
    }

    /// Call `gate` with the ID of each AI tool call you allow, before Noura
    /// saves the approval.
    #[cfg(feature = "test-hooks")]
    pub fn set_ai_approval_gate(&mut self, gate: Option<crate::AiToolGate>) {
        self.session.ai.set_approval_gate(gate);
    }

    /// Call `gate` with each AI tool call's arguments as JSON, on the call's own
    /// thread, before it runs.
    #[cfg(feature = "test-hooks")]
    pub fn set_ai_call_gate(&mut self, gate: Option<crate::AiToolGate>) {
        self.session.ai.set_call_gate(gate);
    }

    /// Call `gate` with what's typed after `@` in a message, on the thread
    /// that finds its files, before it looks, and with `found` before it
    /// hands them over.
    #[cfg(feature = "test-hooks")]
    pub fn set_chat_mention_gate(&mut self, gate: Option<crate::AiToolGate>) {
        self.session.ai.set_mention_gate(gate);
    }

    /// While `hold` is on, runs here leave a stop that another device wrote
    /// to their records where it is.
    #[cfg(feature = "test-hooks")]
    pub fn hold_remote_ai_stops(&mut self, hold: bool) {
        self.session.ai.hold_remote_stops(hold);
    }

    /// Call `answered` with each AI tool call's tool name, on the call's
    /// own thread, once it returns and before Noura writes how it ended.
    #[cfg(feature = "test-hooks")]
    pub fn set_ai_tool_answered(&mut self, answered: Option<crate::AiToolGate>) {
        self.session.ai.set_tool_answered(answered);
    }

    /// The open workspace's engine, for tests that change its files as a
    /// tool would.
    #[cfg(feature = "test-hooks")]
    pub fn workspace_engine(&self) -> Option<std::sync::Arc<local_core::WorkspaceEngine>> {
        self.workspace().map(crate::Workspace::shared_engine)
    }

    /// How many AI runs stopped where [`App::stop_ai_runs_at`] said.
    #[cfg(feature = "test-hooks")]
    pub fn ai_runs_stopped(&self) -> usize {
        self.session.ai.stopped_runs()
    }

    /// The `ai` interface calls that start work which the plugin `plugin`
    /// made, such as `send`, in order.
    #[cfg(feature = "test-hooks")]
    pub fn ai_plugin_starts(&self, plugin: &str) -> Vec<String> {
        self.session.ai.plugin_starts(plugin)
    }

    pub(super) fn ai_changed(&mut self) {
        self.ai_seen = self.session.ai.version();
        self.show_allowed_too_late();
        self.listeners.emit(Change::Ai);
    }

    /// Say that a call you allowed didn't run, once.
    fn show_allowed_too_late(&mut self) {
        if let Some(error) = self.session.ai.take_allowed_too_late() {
            self.show_notice("Couldn't do that", error, None);
        }
    }

    /// Show what changed in the AI service since this window looked. The
    /// open workspace's expired chats go to the trash once an hour.
    pub(super) fn poll_ai(&mut self) -> bool {
        self.session.ai.expire_chats_if_due();
        let plugins = self.session.plugins();
        self.session.ai.refresh_models_if_due(|| {
            plugins
                .rows()
                .iter()
                .any(|row| row.running && row.uses_ai())
        });
        self.session.ai.refresh_local_models_if_due();
        let version = self.session.ai.version();
        if version == self.ai_seen {
            return false;
        }
        self.ai_seen = version;
        self.show_allowed_too_late();
        self.listeners.emit(Change::Ai);
        true
    }
}

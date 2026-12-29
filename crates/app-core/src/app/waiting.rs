//! Waiting for you, as every screen shows it: Orbs Home, the Inbox and any
//! plugin page that places it, the menu bar and notifications all read
//! [`App::waiting`], and every button in it comes back through
//! [`App::act_on_waiting`], so no plugin answers for you.

use super::App;
use crate::{AppError, OpenAs, WaitingItem, WaitingKind, WaitingScope, approvals::ApprovalScope};

/// What you did to an item in Waiting for you.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitingAction {
    /// Run this call once.
    Allow,
    /// Add the call's target to the Orb's file and sign a grant for it.
    AlwaysAllow,
    Deny,
    /// Open the approval sheet, with the call's full arguments.
    Details,
    /// Answer a question with one of its choices.
    Choose(String),
    /// Open the run, with its message box ready for your words.
    Reply,
    /// Approve a paused Orb directly from its inline permission card.
    AllowOrb,
    /// Keep a paused Orb paused and dismiss its inline card for this session.
    DenyOrb,
    /// Retry reading this device's signing key from the credential store.
    RetryKey,
    /// Give a run that reached a limit another budget.
    Continue,
    /// Open the settings that connect a provider, which a run needs to go
    /// on.
    ConnectProvider,
    /// Take over the browser to sign in on the site.
    SignIn,
    /// Take over the browser to pay on the site.
    Pay,
    /// Apply a self-extension proposal and reload skills or Orbs live.
    ApproveProposal,
    /// Discard a self-extension proposal without writing it.
    DiscardProposal,
}

impl WaitingItem {
    /// The actions its buttons offer, in the order they show.
    pub fn actions(&self) -> Vec<WaitingAction> {
        match &self.kind {
            WaitingKind::Approval { prompt, .. } => {
                let mut actions = vec![WaitingAction::Deny, WaitingAction::Allow];
                if prompt.scopes.contains(&ApprovalScope::Always) {
                    actions.push(WaitingAction::AlwaysAllow);
                }
                actions.push(WaitingAction::Details);
                actions
            }
            WaitingKind::Question { choices, .. } => choices
                .iter()
                .cloned()
                .map(WaitingAction::Choose)
                .chain([WaitingAction::Reply])
                .collect(),
            WaitingKind::Review {
                key_unavailable: true,
                ..
            } => vec![WaitingAction::RetryKey],
            WaitingKind::Review {
                key_unavailable: false,
                ..
            } => vec![WaitingAction::AllowOrb, WaitingAction::DenyOrb],
            WaitingKind::Limit {
                no_provider: true, ..
            } => vec![WaitingAction::ConnectProvider],
            WaitingKind::Limit { .. } => vec![WaitingAction::Continue],
            WaitingKind::BrowserWait { pays, .. } => vec![if *pays {
                WaitingAction::Pay
            } else {
                WaitingAction::SignIn
            }],
            WaitingKind::Proposal { .. } => {
                vec![
                    WaitingAction::DiscardProposal,
                    WaitingAction::ApproveProposal,
                ]
            }
        }
    }
}

impl WaitingAction {
    /// Its button's label (English default).
    pub fn label(&self) -> &str {
        self.label_in(crate::i18n::Lang::En)
    }

    /// Its button's label, localized for `lang`.
    pub fn label_in(&self, lang: crate::i18n::Lang) -> &str {
        match self {
            Self::Allow => lang.pick("Allow", "Autoriser", "Permitir"),
            Self::AlwaysAllow => {
                lang.pick("Always allow", "Toujours autoriser", "Permitir siempre")
            }
            Self::Deny => lang.pick("Deny", "Refuser", "Denegar"),
            Self::Details => lang.pick("Details", "Détails", "Detalles"),
            Self::Choose(choice) => choice,
            Self::Reply => lang.pick("Reply", "Répondre", "Responder"),
            Self::AllowOrb => lang.pick("Allow", "Autoriser", "Permitir"),
            Self::DenyOrb => lang.pick("Don't allow", "Ne pas autoriser", "No permitir"),
            Self::RetryKey => lang.pick("Try again", "Réessayer", "Intentar de nuevo"),
            Self::Continue => lang.pick("Continue", "Continuer", "Continuar"),
            Self::ConnectProvider => lang.pick(
                "Connect a provider",
                "Connecter un fournisseur",
                "Conectar un proveedor",
            ),
            Self::SignIn => lang.pick("Sign in", "Se connecter", "Iniciar sesión"),
            Self::Pay => lang.pick("Pay", "Payer", "Pagar"),
            Self::ApproveProposal => lang.pick(
                "Approve & reload",
                "Approuver et recharger",
                "Aprobar y recargar",
            ),
            Self::DiscardProposal => lang.pick("Discard", "Abandonner", "Descartar"),
        }
    }
}

fn gone() -> AppError {
    AppError::new("waiting_gone", "This was answered already.")
}

fn proposal_error(error: plugin_host::ServiceError) -> AppError {
    match error {
        plugin_host::ServiceError::NotFound(_) => {
            AppError::new("waiting_gone", "This proposal is no longer waiting.")
        }
        plugin_host::ServiceError::Failed(message) => AppError::new("proposal_failed", message),
        other => AppError::new("proposal_failed", format!("{other:?}")),
    }
}

/// The AI service's version, the files' listing version, the calls and
/// questions that wait, and the active display language: what Waiting for
/// you follows.
pub(super) type Versions = (u64, u64, u64, crate::i18n::Lang);

/// Waiting for you as `versions` showed it.
pub(super) struct Seen {
    versions: Versions,
    items: Vec<WaitingItem>,
}

/// Cached answered preset-choice questions keyed by `(ai_version, listing_version)`.
#[derive(Default)]
pub(super) struct AnsweredCache {
    versions: (u64, u64),
    by_target: std::collections::HashMap<String, Vec<crate::AnsweredChoice>>,
}

impl App {
    /// Add a browser wait for a test, as a browser tool's sensitive field
    /// raises it.
    #[cfg(all(
        feature = "test-hooks",
        not(any(target_os = "ios", target_os = "android"))
    ))]
    pub fn add_browser_wait(&self, wait: crate::AiBrowserWait) {
        self.session.ai.add_test_browser_wait(wait);
    }

    /// Stage a self-extension proposal from a test, matching `propose_change`.
    #[cfg(feature = "test-hooks")]
    pub fn stage_test_proposal(&self, path: &str, content: &str) -> String {
        self.session.ai.stage_test_proposal(path, content)
    }

    /// Pending self-extension proposals waiting for review.
    pub fn proposals(&self) -> Vec<crate::SelfExtensionProposal> {
        self.session.ai.proposals()
    }

    /// Apply a staged self-extension proposal, hash-pin skills or sign Orb
    /// grants, and refresh state live.
    pub fn approve_proposal(&mut self, id: &str) -> Result<crate::SelfExtensionProposal, AppError> {
        self.session.ai.approve_proposal(id).map_err(proposal_error)
    }

    /// Discard a staged self-extension proposal without touching disk.
    pub fn discard_proposal(&mut self, id: &str) -> Result<(), AppError> {
        self.session.ai.discard_proposal(id).map_err(proposal_error)
    }

    /// Everything that waits for you in the open workspace, newest first.
    /// Reads the files only after the AI service or the files changed, so
    /// a window can draw it every frame, even while a save holds the
    /// workspace.
    pub fn waiting(&self) -> Vec<WaitingItem> {
        let versions = self.waiting_versions();
        let mut seen = self
            .waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(seen) = seen.as_ref().filter(|seen| seen.versions == versions) {
            return seen.items.clone();
        }
        let items = self.session.ai.waiting();
        *seen = Some(Seen {
            versions,
            items: items.clone(),
        });
        items
    }

    /// What Waiting for you lists on the rail page `page_id`: a page with a
    /// message box to a chat or an Orb lists only what waits in that one,
    /// and any other page lists everything.
    pub fn waiting_scope(&self, page_id: &str) -> WaitingScope {
        fn writes_to(app: &App, plugin: &str, nodes: &[crate::ViewNode]) -> Option<String> {
            nodes.iter().find_map(|node| match node.kind {
                crate::ViewKind::Composer { .. } => app.composer_attaches_to(plugin, &node.id),
                _ => writes_to(app, plugin, &node.children),
            })
        }
        let frame = self.plugin_frame();
        Self::plugin_of_page(page_id)
            .zip(frame.page(page_id).and_then(|view| view.as_ref().ok()))
            .and_then(|(plugin, view)| writes_to(self, plugin, &view.root().children))
            .map_or(WaitingScope::All, WaitingScope::In)
    }

    /// How many things wait for you on the rail page `page_id`: Chat's
    /// chats, or the Orbs you made.
    pub(super) fn waiting_on(&self, page_id: &str) -> usize {
        self.waiting()
            .iter()
            .filter(|item| crate::ai::orbs::page_for_orb(&item.orb.id) == page_id)
            .count()
    }

    /// What Waiting for you follows now.
    pub(super) fn waiting_versions(&self) -> Versions {
        (
            self.session.ai.version(),
            self.session.listing_version(),
            self.session.ai.waiting_fingerprint(),
            self.lang(),
        )
    }

    /// The second line of `item` now: the Orb, the run and how long ago
    /// it asked, or why it waits.
    pub fn waiting_detail(&self, item: &WaitingItem) -> String {
        item.detail_in(self.system.now(), self.lang())
    }

    /// Do `action` to `item`, as [`Self::act_on_waiting`] does, and say why
    /// when it fails. An item answered elsewhere only leaves the list, and
    /// an answer that didn't go out has said so itself.
    pub fn answer_waiting(&mut self, item: &WaitingItem, action: &WaitingAction) {
        if let Err(error) = self.act_on_waiting(item, action)
            && !["waiting_gone", "ai_question", "approval_gone"].contains(&error.code.as_str())
        {
            let title = match action {
                WaitingAction::Continue => "Couldn't continue",
                _ => "Couldn't do that",
            };
            self.show_notice(title, error, None);
        }
    }

    /// Do `action` to `item`, as its button in Waiting for you does.
    pub fn act_on_waiting(
        &mut self,
        item: &WaitingItem,
        action: &WaitingAction,
    ) -> Result<(), AppError> {
        if !item.actions().contains(action) {
            return Err(gone());
        }
        match (&item.kind, action) {
            (WaitingKind::Approval { prompt, .. }, WaitingAction::Details) => {
                if !self
                    .session
                    .ai
                    .open_approval_sheet(&prompt.run, &prompt.call)
                {
                    return Err(gone());
                }
                Ok(())
            }
            (WaitingKind::Approval { prompt, .. }, _) => {
                let scope = match action {
                    WaitingAction::Allow => Some(ApprovalScope::Once),
                    WaitingAction::AlwaysAllow => Some(ApprovalScope::Always),
                    _ => None,
                };
                self.answer_ai_approval(prompt, scope)
            }
            (WaitingKind::Question { .. }, WaitingAction::Choose(choice)) => {
                let run = item.run_id().ok_or_else(gone)?.to_owned();
                self.answer_ai_question(&run, choice)
            }
            (WaitingKind::Question { .. }, _) => {
                self.open_ai_run(&item.orb.id, item.run.as_ref(), true);
                Ok(())
            }
            (WaitingKind::Review { .. }, WaitingAction::AllowOrb) => {
                self.answer_orb_review(&item.orb.id, true)
            }
            (WaitingKind::Review { .. }, WaitingAction::DenyOrb) => {
                self.answer_orb_review(&item.orb.id, false)
            }
            (WaitingKind::Review { .. }, WaitingAction::RetryKey) => self.retry_orb_grant(),
            (WaitingKind::Review { .. }, _) => Err(gone()),
            (WaitingKind::Limit { .. }, WaitingAction::ConnectProvider) => {
                let plugin = crate::ai::orbs::plugin_for_orb(&item.orb.id);
                self.open_settings_at(&format!("{}{plugin}", crate::plugins::SETTINGS_PREFIX));
                Ok(())
            }
            (WaitingKind::Limit { .. }, _) => {
                let run = item.run_id().ok_or_else(gone)?.to_owned();
                self.continue_ai_run(&run)
            }
            (WaitingKind::BrowserWait { .. }, _) => {
                let run = item.run_id().ok_or_else(gone)?.to_owned();
                self.browser_take_over(&run)
            }
            (WaitingKind::Proposal { proposal }, WaitingAction::ApproveProposal) => {
                self.approve_proposal(&proposal.id).map(|_| ())
            }
            (WaitingKind::Proposal { proposal }, _) => self.discard_proposal(&proposal.id),
        }
    }

    /// Open the Chat or Orbs page on the run `run` of the Orb `orb`, and
    /// with `reply` get its message box ready for your words. The owning
    /// plugin hears which run to show; Noura opens the page.
    pub fn open_ai_run(&mut self, orb: &str, run: Option<&crate::RunRef>, reply: bool) {
        let plugin = crate::ai::orbs::plugin_for_orb(orb);
        let page = crate::ai::orbs::page_for_orb(orb);
        self.open_page(page, OpenAs::Kept);
        let Some(run) = run else {
            return;
        };
        let event = plugin_host::KernelEvent::RunOpened(plugin_host::RunOpening {
            run: run.run.clone(),
            chat: run.chat.clone(),
            orb: orb.to_owned(),
        });
        self.session
            .plugins()
            .send(crate::plugins::PluginInput::Kernel { plugin, event });
        if reply {
            self.composer_focus = Some(page.to_owned());
        }
    }

    /// Whether the composer of the plugin page `page` should take the
    /// keyboard now, as after Reply. Asking takes the request.
    pub fn take_composer_focus(&mut self, page: &str) -> bool {
        if self.composer_focus.as_deref() == Some(page) {
            self.composer_focus = None;
            return true;
        }
        false
    }

    /// The words Noura puts in the message box that sends to `to`, a chat
    /// or an Orb, as after Fix it. Asking takes them.
    pub fn take_composer_words(&mut self, to: &str) -> Option<String> {
        self.composer_words
            .take_if(|(chat, _)| chat == to)
            .map(|(_, words)| words)
    }

    /// Whether the AI built the plugin `plugin` in a chat that's still
    /// here, where [`Self::fix_plugin`] can ask for a fix.
    pub fn can_fix_plugin(&self, plugin: &str) -> bool {
        self.built_in_run(plugin).is_some()
    }

    /// Open the chat where the AI built `plugin`, with a message about
    /// `error`, which its page showed, ready to send.
    pub fn fix_plugin(&mut self, plugin: &str, error: &str) {
        let Some(run) = self.built_in_run(plugin) else {
            return;
        };
        let error = error.strip_prefix("The plugin failed: ").unwrap_or(error);
        let lang = self.lang();
        let frame = self.plugin_frame();
        let name = frame.plugin_name(plugin).unwrap_or(plugin).trim();
        let words = crate::format_in!(
            lang,
            "Fix {name}. Its page shows this error: {error}",
            "Corrige {name}. Sa page affiche cette erreur : {error}",
            "Corrige {name}. Su página muestra este error: {error}"
        );
        let to = if run.orb_id == workspace_format::orb::DEFAULT_ORB_ID {
            run.chat_id.clone()
        } else {
            run.orb_id.clone()
        };
        self.composer_words = Some((to, words));
        let opened = crate::RunRef {
            run: run.id,
            chat: run.chat_id,
            title: String::new(),
        };
        self.open_ai_run(&run.orb_id, Some(&opened), true);
    }

    /// The newest run that built `plugin`, while its chat is here.
    fn built_in_run(&self, plugin: &str) -> Option<workspace_format::orb::OrbRun> {
        let run = self.session.plugins().newest_build_run(plugin)?;
        let engine = self.workspace()?.shared_engine();
        let object = engine.read_object(&run).ok()?;
        let record = workspace_format::orb::read_orb_run(&object).ok()?;
        engine.read_object(&record.chat_id).ok()?;
        Some(record)
    }

    /// Note where a window you work in shows Waiting for you this frame.
    /// Nothing listed there sends a notification, and any unread finished
    /// badge for a conversation shown now clears.
    pub fn set_waiting_on_screen(&mut self, shown: Vec<WaitingScope>) {
        self.session.ai.set_waiting_on_screen(shown);
    }

    /// Whether the chat or Orb `id` on `page_id` has an unread finished turn.
    pub fn is_unread_finished(&self, page_id: &str, id: &str) -> bool {
        self.session.ai.is_unread_finished(page_id, id)
    }

    /// The first unread message ID for conversation `to` where the
    /// `——— Unread ———` divider should render, if any (in-memory, zero disk I/O).
    pub fn unread_divider(&self, to: &str) -> Option<String> {
        self.session.ai.unread_divider(to)
    }

    /// Mark `id` on `page_id` as finished unread (unless currently viewed),
    /// for tests.
    #[cfg(feature = "test-hooks")]
    pub fn mark_finished_unread(&mut self, page_id: &str, id: &str) {
        self.session.ai.mark_finished_unread(page_id, id, None);
    }

    /// Mark `id` on `page_id` as finished unread starting at `message_id`,
    /// for tests verifying the `——— Unread ———` divider.
    #[cfg(feature = "test-hooks")]
    pub fn mark_finished_unread_from(&mut self, page_id: &str, id: &str, message_id: &str) {
        self.session
            .ai
            .mark_finished_unread(page_id, id, Some(message_id.to_owned()));
    }

    /// Answered preset-choice questions in the conversation `to` (a plain
    /// chat ID or custom Orb ID), cached until the AI service or workspace
    /// files change so idle frames perform no disk I/O.
    pub fn answered_choices(&self, to: &str) -> Vec<crate::AnsweredChoice> {
        let versions = (self.session.ai.version(), self.session.listing_version());
        let mut cache = self
            .answered_choices_cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if cache.versions != versions {
            cache.versions = versions;
            cache.by_target.clear();
        }
        if let Some(hit) = cache.by_target.get(to) {
            return hit.clone();
        }
        let computed = self.session.ai.answered_choices(to);
        cache.by_target.insert(to.to_owned(), computed.clone());
        computed
    }

    /// Clear any unread finished badge for `id`, for tests.
    #[cfg(feature = "test-hooks")]
    pub fn clear_finished_unread(&mut self, id: &str) {
        self.session.ai.clear_finished_unread(id);
    }
}

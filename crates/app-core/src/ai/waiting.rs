//! Waiting for you: one list of everything a run or an Orb waits on you
//! for, newest first. Approvals, questions from `noura__ask`, Orbs that
//! wait for review and runs that reached a limit each come from their own
//! records here, and Orbs Home, the Inbox, the menu bar and notifications
//! all read this list, so each shows the same items with the same words.
//!
//! Each item's ID comes from its record: the run and the call for an
//! approval, the run for a question or a limit, the Orb for a review. It
//! stays the same across restarts and on every device, and an item
//! answered elsewhere leaves the list once sync brings the answer.

use jiff::Timestamp;
use plugin_host::{AiOrb, AiOrbState, Avatar};
use workspace_format::orb::{self, Limit};

#[cfg(not(any(target_os = "ios", target_os = "android")))]
use super::lock;
use super::{Ai, AiToolPrompt, orbs};

/// An Orb as an item names it: its name and its avatar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbBadge {
    pub id: String,
    pub name: String,
    pub avatar: Avatar,
}

impl OrbBadge {
    /// The badge of the Orb `id` named `name`, with the emoji or letters
    /// and color its file names (or no text for the default circular icon),
    /// as the AI plugin draws it.
    pub fn new(id: &str, name: &str, avatar: Option<&str>, color: Option<&str>) -> Self {
        Self {
            id: id.to_owned(),
            name: name.to_owned(),
            avatar: super::tools::orb_avatar(id, name, avatar, color),
        }
    }

    fn of(orb: &AiOrb) -> Self {
        Self::new(
            &orb.id,
            &orb.title,
            orb.avatar.as_deref(),
            orb.color.as_deref(),
        )
    }
}

/// The run an item waits in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRef {
    pub run: String,
    /// The chat or thread its messages are in.
    pub chat: String,
    /// The run's title: its chat's, or its own when its record has one.
    pub title: String,
}

/// Something that waits for you.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingItem {
    /// Stable across restarts and devices: `approval:<run>:<call>`,
    /// `question:<run>`, `review:<orb>` or `limit:<run>`.
    pub id: String,
    pub orb: OrbBadge,
    /// The run it waits in; none for a review.
    pub run: Option<RunRef>,
    pub since: Timestamp,
    pub kind: WaitingKind,
}

/// What an item waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitingKind {
    /// A call that asks before it runs. `action` is the kernel's words for
    /// it, never the model's, and `prompt` what its sheet shows.
    Approval {
        action: String,
        prompt: Box<AiToolPrompt>,
    },
    /// A question from `noura__ask`, with the answers it offers.
    Question { text: String, choices: Vec<String> },
    /// The Orb waits for review, for this reason.
    Review {
        reason: String,
        /// Capability additions/removals to display inline (empty when
        /// `key_unavailable` is true or nothing changed).
        changes: Vec<crate::grants::CapabilityChange>,
        /// True when this device's credential store could not be read
        /// (`Pause::KeyUnavailable`), so the card offers `Try again` instead
        /// of `Allow` / `Don't allow`.
        key_unavailable: bool,
    },
    /// The run reached the budget `limit`: where it stopped and what
    /// Continue gives it, in your language.
    /// With `no_provider`, no provider is connected to continue with.
    Limit {
        limit: Limit,
        line: String,
        no_provider: bool,
    },
    /// The Orb's browser waits for you to sign in or pay on `host` in the
    /// live view. `pays` is true for a payment field.
    BrowserWait { host: String, pays: bool },
    /// A staged self-extension proposal waiting for Approve & reload or Discard.
    Proposal {
        proposal: Box<super::proposals::SelfExtensionProposal>,
    },
}

impl WaitingItem {
    /// The item's first line (English default).
    pub fn line(&self) -> String {
        self.line_in(crate::i18n::Lang::En)
    }

    /// The item's first line, localized for `lang`.
    pub fn line_in(&self, lang: crate::i18n::Lang) -> String {
        match &self.kind {
            WaitingKind::Approval { action, .. } => lang.action(action).into_owned(),
            WaitingKind::Question { text, .. } => text.clone(),
            WaitingKind::Review {
                key_unavailable: true,
                ..
            } => match lang {
                crate::i18n::Lang::En => format!("{} is paused", self.orb.name),
                crate::i18n::Lang::Fr => format!("{} est en pause", self.orb.name),
                crate::i18n::Lang::Es => format!("{} está en pausa", self.orb.name),
            },
            WaitingKind::Review {
                key_unavailable: false,
                ..
            } => match lang {
                crate::i18n::Lang::En => format!("Allow {} to run?", self.orb.name),
                crate::i18n::Lang::Fr => format!("Autoriser {} à fonctionner ?", self.orb.name),
                crate::i18n::Lang::Es => format!("¿Permitir que {} se ejecute?", self.orb.name),
            },
            WaitingKind::Limit { .. } => self
                .run
                .as_ref()
                .map_or_else(|| self.orb.name.clone(), |run| run.title.clone()),
            WaitingKind::BrowserWait { host, pays } => match (pays, lang) {
                (true, crate::i18n::Lang::En) => format!("Pay on {host}"),
                (true, crate::i18n::Lang::Fr) => format!("Payer sur {host}"),
                (true, crate::i18n::Lang::Es) => format!("Pagar en {host}"),
                (false, crate::i18n::Lang::En) => format!("Sign in to {host}"),
                (false, crate::i18n::Lang::Fr) => format!("Se connecter à {host}"),
                (false, crate::i18n::Lang::Es) => format!("Iniciar sesión en {host}"),
            },
            WaitingKind::Proposal { proposal } => match lang {
                crate::i18n::Lang::En => format!("Change {}", proposal.path),
                crate::i18n::Lang::Fr => format!("Modifier {}", proposal.path),
                crate::i18n::Lang::Es => format!("Cambiar {}", proposal.path),
            },
        }
    }

    /// The item's second line at `now` (English default).
    pub fn detail(&self, now: Timestamp) -> String {
        self.detail_in(now, crate::i18n::Lang::En)
    }

    /// The item's second line at `now`, localized for `lang`.
    pub fn detail_in(&self, now: Timestamp, lang: crate::i18n::Lang) -> String {
        match &self.kind {
            WaitingKind::Approval { .. }
            | WaitingKind::Question { .. }
            | WaitingKind::BrowserWait { .. }
            | WaitingKind::Proposal { .. } => {
                let mut parts = vec![self.orb.name.clone()];
                if let Some(run) = &self.run
                    && !run.title.trim().is_empty()
                    && run.title != self.orb.name
                {
                    parts.push(run.title.clone());
                }
                parts.push(crate::inbox::ago_in(self.since, now, lang));
                parts.join(" \u{b7} ")
            }
            WaitingKind::Review { reason, .. } => reason.clone(),
            WaitingKind::Limit {
                no_provider: true, ..
            } => lang
                .pick(
                    "No provider connected",
                    "Aucun fournisseur connecté",
                    "Ningún proveedor conectado",
                )
                .to_owned(),
            WaitingKind::Limit { line, .. } => line.clone(),
        }
    }

    /// Whether it waits in `to`: a chat, or an Orb you made. New chats go
    /// by the default Orb's ID, and nothing waits in one yet.
    pub fn waits_in(&self, to: &str) -> bool {
        let chat = match &self.kind {
            WaitingKind::Proposal { proposal } => Some(proposal.chat_id.as_str()),
            _ => self.run.as_ref().map(|run| run.chat.as_str()),
        };
        chat == Some(to) || (self.orb.id == to && to != orb::DEFAULT_ORB_ID)
    }

    /// The run's ID, for the items that wait in one.
    pub fn run_id(&self) -> Option<&str> {
        self.run.as_ref().map(|run| run.run.as_str())
    }
}

/// What a place that shows Waiting for you lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitingScope {
    /// Everything that waits for you.
    All,
    /// Only what waits in this chat or Orb, where you're writing.
    In(String),
}

impl WaitingScope {
    /// Whether the place lists `item`.
    pub fn lists(&self, item: &WaitingItem) -> bool {
        match self {
            Self::All => true,
            Self::In(to) => item.waits_in(to),
        }
    }
}

/// When `time`, RFC 3339 text, was, or `fallback`.
fn parsed(time: Option<&str>, fallback: Timestamp) -> Timestamp {
    time.and_then(|time| time.parse().ok()).unwrap_or(fallback)
}

impl Ai {
    /// Everything that waits for you in the open workspace, newest first.
    pub(crate) fn waiting(&self) -> Vec<WaitingItem> {
        let now = self.system.now();
        let orbs_listed = self.orbs().unwrap_or_default();
        let badge = |id: &str, name: &str| {
            orbs_listed
                .iter()
                .find(|orb| orb.id == id)
                .map_or_else(|| OrbBadge::new(id, name, None, None), OrbBadge::of)
        };
        // A run's own title, as its record keeps it, names it better than
        // its chat's, which for an Orb is the Orb's thread.
        let engine = self.engine().ok();
        let title = |run: &str, chat_title: &str| {
            engine
                .as_ref()
                .and_then(|engine| engine.read_object(run).ok())
                .and_then(|object| orb::read_orb_run(&object).ok())
                .and_then(|record| record.title)
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| chat_title.to_owned())
        };
        let mut items = Vec::new();
        for prompt in self.waiting_prompts() {
            items.push(WaitingItem {
                id: format!("approval:{}:{}", prompt.run, prompt.call),
                orb: badge(&prompt.asked.orb, &prompt.orb),
                run: Some(RunRef {
                    run: prompt.run.clone(),
                    chat: prompt.chat.clone(),
                    title: title(&prompt.run, &prompt.run_title),
                }),
                since: prompt.since,
                kind: WaitingKind::Approval {
                    // A script would fill the card, so Details shows it.
                    action: if prompt.title.trim().contains('\n') {
                        prompt.heading.clone()
                    } else {
                        prompt.title.clone()
                    },
                    prompt: Box::new(prompt),
                },
            });
        }
        for question in self.waiting_questions() {
            items.push(WaitingItem {
                id: format!("question:{}", question.run),
                orb: badge(&question.orb_id, &question.orb),
                run: Some(RunRef {
                    run: question.run.clone(),
                    chat: question.chat.clone(),
                    title: title(&question.run, &question.run_title),
                }),
                since: question.since,
                kind: WaitingKind::Question {
                    text: question.question,
                    choices: question.choices,
                },
            });
        }
        if let Ok(engine) = self.orb_engine() {
            let lang = self.lang();
            let providers = self.providers().unwrap_or_default();
            let provider = |id: &str| {
                providers
                    .iter()
                    .find(|provider| provider.id == id)
                    .map_or_else(|| id.to_owned(), |provider| provider.name.clone())
            };
            let plugin_name = |plugin: &str| self.plugin_display_name(plugin);
            for listed in orbs_listed
                .iter()
                .filter(|orb| orb.state == AiOrbState::Review)
            {
                if self.is_review_dismissed(&listed.id, &listed.revision) {
                    continue;
                }
                let object = engine.read_object(&listed.id).ok();
                let since = object
                    .as_ref()
                    .map_or(now, |object| parsed(object.updated.as_deref(), now));
                let parsed_orb = object
                    .as_ref()
                    .and_then(|object| orb::read_orb(object).ok());
                let pause = parsed_orb
                    .as_ref()
                    .and_then(|orb| self.grants.check(&engine, orb, now).err());
                let key_unavailable = pause == Some(crate::grants::Pause::KeyUnavailable);
                let changes = match (key_unavailable, parsed_orb.as_ref()) {
                    (false, Some(orb)) => {
                        let allowed = self.grants.allowed(&engine, orb);
                        crate::grants::capability_changes(
                            &orb.capabilities(),
                            allowed.as_ref(),
                            &provider,
                            &plugin_name,
                            lang,
                        )
                    }
                    _ => Vec::new(),
                };
                let reason = match (pause, parsed_orb.as_ref()) {
                    (Some(pause), Some(orb)) => self.pause_words(&engine, orb, pause),
                    _ => listed.problem.clone().unwrap_or_default(),
                };
                items.push(WaitingItem {
                    id: format!("review:{}", listed.id),
                    orb: OrbBadge::of(listed),
                    run: None,
                    since,
                    kind: WaitingKind::Review {
                        reason,
                        changes,
                        key_unavailable,
                    },
                });
            }
        }
        for proposal in self.proposals() {
            // The Orb whose run asks for the change.
            let asks = engine
                .as_ref()
                .and_then(|engine| engine.read_object(&proposal.run_id).ok())
                .and_then(|object| orb::read_orb_run(&object).ok())
                .and_then(|record| orbs_listed.iter().find(|orb| orb.id == record.orb_id));
            items.push(WaitingItem {
                id: format!("proposal:{}", proposal.id),
                orb: asks.map_or_else(
                    || OrbBadge::new(orb::DEFAULT_ORB_ID, orbs::DEFAULT_ORB_TITLE, None, None),
                    OrbBadge::of,
                ),
                run: None,
                since: proposal.since,
                kind: WaitingKind::Proposal {
                    proposal: Box::new(proposal),
                },
            });
        }
        let no_provider = self.providers().is_ok_and(|providers| providers.is_empty());
        for waiting in self.waiting_runs() {
            let name = orbs_listed
                .iter()
                .find(|orb| orb.id == waiting.orb)
                .map_or(orbs::DEFAULT_ORB_TITLE, |orb| orb.title.as_str())
                .to_owned();
            let title = waiting.title.clone().unwrap_or_else(|| {
                self.engine()
                    .ok()
                    .and_then(|engine| engine.read_chat(&waiting.chat).ok())
                    .map_or_else(|| name.clone(), |read| read.chat.title)
            });
            items.push(WaitingItem {
                id: format!("limit:{}", waiting.run),
                orb: badge(&waiting.orb, &name),
                run: Some(RunRef {
                    run: waiting.run.clone(),
                    chat: waiting.chat.clone(),
                    title,
                }),
                since: parsed(waiting.since.as_deref(), now),
                kind: WaitingKind::Limit {
                    limit: waiting.limit,
                    line: waiting.line,
                    no_provider,
                },
            });
        }
        #[cfg(not(any(target_os = "ios", target_os = "android")))]
        for waiting in self.browser_waits() {
            let chat = lock(&self.state)
                .runs
                .get(&waiting.run)
                .map(|run| run.chat.clone())
                .unwrap_or_default();
            items.push(WaitingItem {
                id: format!("browser-wait:{}:{}", waiting.run, waiting.call),
                orb: badge(&waiting.orb, &waiting.orb_title),
                run: Some(RunRef {
                    run: waiting.run.clone(),
                    chat,
                    title: waiting.run_title.clone(),
                }),
                since: waiting.since,
                kind: WaitingKind::BrowserWait {
                    host: waiting.site.clone(),
                    pays: waiting.pays,
                },
            });
        }
        items.sort_by(|left, right| {
            right
                .since
                .cmp(&left.since)
                .then_with(|| left.id.cmp(&right.id))
        });
        items
    }
}

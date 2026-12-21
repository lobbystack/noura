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
    Review { reason: String },
    /// The run reached the budget `limit`: what ran out, such as "Ran for
    /// 30 minutes".
    Limit { limit: Limit, line: String },
    /// The Orb's browser waits for you to sign in or pay on `host` in the
    /// live view. `pays` is true for a payment field.
    BrowserWait { host: String, pays: bool },
    /// A staged self-extension proposal waiting for Approve & reload or Discard.
    Proposal {
        proposal: Box<super::proposals::SelfExtensionProposal>,
    },
    /// A validated plugin build waiting for Approve & install or Discard.
    PluginProposal {
        proposal: Box<super::plugin_proposals::PluginProposal>,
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
            WaitingKind::Approval { action, .. } => action.clone(),
            WaitingKind::Question { text, .. } => text.clone(),
            WaitingKind::Review { .. } => match lang {
                crate::i18n::Lang::En => format!("{} is paused", self.orb.name),
                crate::i18n::Lang::Fr => format!("{} est en pause", self.orb.name),
                crate::i18n::Lang::Es => format!("{} está en pausa", self.orb.name),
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
            WaitingKind::PluginProposal { proposal } => match lang {
                crate::i18n::Lang::En => format!("Install plugin {}", proposal.name),
                crate::i18n::Lang::Fr => format!("Installer l'extension {}", proposal.name),
                crate::i18n::Lang::Es => format!("Instalar el complemento {}", proposal.name),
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
            | WaitingKind::Proposal { .. }
            | WaitingKind::PluginProposal { .. } => {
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
            WaitingKind::Review { reason } => reason.clone(),
            WaitingKind::Limit { line, .. } => line.clone(),
        }
    }

    /// The run's ID, for the items that wait in one.
    pub fn run_id(&self) -> Option<&str> {
        self.run.as_ref().map(|run| run.run.as_str())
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
                    action: prompt.title.clone(),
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
            for listed in orbs_listed
                .iter()
                .filter(|orb| orb.state == AiOrbState::Review)
            {
                let since = engine
                    .read_object(&listed.id)
                    .ok()
                    .map_or(now, |object| parsed(object.updated.as_deref(), now));
                items.push(WaitingItem {
                    id: format!("review:{}", listed.id),
                    orb: OrbBadge::of(listed),
                    run: None,
                    since,
                    kind: WaitingKind::Review {
                        reason: listed.problem.clone().unwrap_or_default(),
                    },
                });
            }
        }
        for proposal in self.proposals() {
            items.push(WaitingItem {
                id: format!("proposal:{}", proposal.id),
                orb: OrbBadge::new(orb::DEFAULT_ORB_ID, orbs::DEFAULT_ORB_TITLE, None, None),
                run: None,
                since: proposal.since,
                kind: WaitingKind::Proposal {
                    proposal: Box::new(proposal),
                },
            });
        }
        for proposal in self.plugin_proposals() {
            items.push(WaitingItem {
                id: format!("plugin-proposal:{}", proposal.id),
                orb: OrbBadge::new(orb::DEFAULT_ORB_ID, orbs::DEFAULT_ORB_TITLE, None, None),
                run: None,
                since: proposal.since,
                kind: WaitingKind::PluginProposal {
                    proposal: Box::new(proposal),
                },
            });
        }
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

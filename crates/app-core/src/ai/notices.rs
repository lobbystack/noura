//! What Orbs tell you through the system's notifications: each new item
//! in Waiting for you, and each run that ended with something to say. The
//! title is the Orb's name and the body one line, as the notification
//! table of the Orbs interface design gives them. A triggered run that
//! found nothing new sends nothing, and a notification carries no button:
//! you answer an approval with its full arguments in view.

use jiff::Timestamp;
use local_core::ChatMessageKind;
use workspace_format::orb::{Limit, RunStatus, StartedBy};

use crate::{
    approvals::PLUGIN_TARGET,
    i18n::{Lang, messages::PLUGIN_WANTS},
};

use super::{
    Ai, lock, orbs,
    waiting::{OrbBadge, RunRef, WaitingItem, WaitingKind},
};

/// A notification about an Orb.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbNotice {
    /// Unique on this computer, so a later notice about the same thing
    /// takes its place: `orbs/` and the item's or the run's ID.
    pub key: String,
    /// The Orb's name.
    pub title: String,
    pub body: String,
    /// What a click opens.
    pub opens: NoticeTarget,
}

/// What a click on a notification opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeTarget {
    /// The item in Waiting for you: an approval's sheet, a paused Orb's
    /// review sheet, or the run a question or a limit waits in.
    Waiting(Box<WaitingItem>),
    /// A run that ended.
    Run { orb: OrbBadge, run: RunRef },
}

/// A run that ended, as a notification tells of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FinishedRun {
    pub orb: OrbBadge,
    pub run: RunRef,
    pub status: RunStatus,
    /// You started it, rather than one of its triggers.
    pub by_you: bool,
    /// It found nothing to report.
    pub quiet: bool,
    /// Its last answer.
    pub answer: Option<String>,
    /// Why it failed, in words, when Noura knows.
    pub failure: Option<String>,
    pub finished: Timestamp,
}

/// The longest a notification's body runs, in characters.
const BODY_CHARS: usize = 160;

/// The first sentence of `text`, on one line, cut to fit a notification.
fn first_sentence(text: &str) -> String {
    let line: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|letter| !matches!(letter, '*' | '`') && !letter.is_control())
        .collect();
    let line = line.trim_start_matches(['#', '>', '-', ' ']);
    let end = line
        .char_indices()
        .find(|(index, letter)| {
            matches!(letter, '.' | '!' | '?')
                && line[index + letter.len_utf8()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
        })
        .map_or(line.len(), |(index, letter)| index + letter.len_utf8());
    let sentence = &line[..end];
    if sentence.chars().count() <= BODY_CHARS {
        return sentence.to_owned();
    }
    let mut cut: String = sentence.chars().take(BODY_CHARS - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// `text` with its first letter in lower case, as it reads after
/// "Wants to".
fn lowered(text: &str) -> String {
    let mut letters = text.chars();
    letters
        .next()
        .map(|first| first.to_lowercase().chain(letters).collect())
        .unwrap_or_default()
}

/// What ran out, as a notification says it: `Stopped after 30 minutes`.
fn stopped(limit: Limit, line: &str) -> String {
    match limit {
        Limit::Time => format!(
            "Stopped after {}",
            line.strip_prefix("Ran for ").unwrap_or(line)
        ),
        Limit::Rounds => format!(
            "Stopped after {}",
            line.strip_prefix("Took ").unwrap_or(line)
        ),
        Limit::Money => format!(
            "Stopped after spending {}",
            line.strip_prefix("Spent ").unwrap_or(line)
        ),
        Limit::Tokens => "Stopped. It used its tokens.".to_owned(),
        Limit::Denials | Limit::Question => format!("Stopped. {line}."),
    }
}

/// The notification for `item`, new in Waiting for you.
pub fn waiting_notice(item: &WaitingItem, lang: Lang) -> OrbNotice {
    let body = match &item.kind {
        // The plugin is what wants it, as the line itself says.
        WaitingKind::Approval { action, prompt }
            if prompt.asked.target.starts_with(PLUGIN_TARGET) && action.contains(PLUGIN_WANTS) =>
        {
            item.line_in(lang)
        }
        WaitingKind::Approval { action, .. } => {
            let action = lowered(&lang.action(action));
            crate::format_in!(
                lang,
                "Wants to {action}",
                "Demande à {action}",
                "Quiere {action}"
            )
        }
        WaitingKind::Question { text, .. } => first_sentence(text),
        WaitingKind::Review { reason } => crate::format_in!(
            lang,
            "Paused. {reason}",
            "En pause. {reason}",
            "En pausa. {reason}"
        ),
        WaitingKind::Limit { limit, line } => lang.message(&stopped(*limit, line)).into_owned(),
        WaitingKind::BrowserWait { .. } | WaitingKind::Proposal { .. } => item.line_in(lang),
    };
    OrbNotice {
        key: format!("orbs/{}", item.id),
        title: item.orb.name.clone(),
        body,
        opens: NoticeTarget::Waiting(Box::new(item.clone())),
    }
}

/// The notification for `finished`, or none: a run you stopped, one that
/// Noura's quit stopped, and a triggered run that found nothing new send
/// nothing.
pub fn finished_notice(finished: &FinishedRun, lang: Lang) -> Option<OrbNotice> {
    let said = finished
        .answer
        .as_deref()
        .map(first_sentence)
        .filter(|sentence| !sentence.is_empty());
    let body = match finished.status {
        RunStatus::Succeeded if finished.by_you => match said {
            Some(said) => {
                crate::format_in!(lang, "Done. {said}", "Terminé. {said}", "Listo. {said}")
            }
            None => lang.pick("Done.", "Terminé.", "Listo.").to_owned(),
        },
        RunStatus::Succeeded if finished.quiet => return None,
        RunStatus::Succeeded => said?,
        RunStatus::Failed => match &finished.failure {
            Some(failure) => {
                let failure = first_sentence(&lang.message(failure));
                crate::format_in!(
                    lang,
                    "Failed. {failure}",
                    "Échec. {failure}",
                    "Falló. {failure}"
                )
            }
            None => lang.pick("Failed.", "Échec.", "Falló.").to_owned(),
        },
        _ => return None,
    };
    Some(OrbNotice {
        key: format!("orbs/run:{}", finished.run.run),
        title: finished.orb.name.clone(),
        body,
        opens: NoticeTarget::Run {
            orb: finished.orb.clone(),
            run: finished.run.clone(),
        },
    })
}

/// What notifications already went out, so each thing notifies once.
#[derive(Debug, Default)]
pub(crate) struct Sent {
    /// When Noura first looked: what waited or ended before then sends
    /// nothing.
    since: Option<Timestamp>,
    /// The items of Waiting for you as Noura last saw them.
    waiting: std::collections::BTreeSet<String>,
    /// The ended runs Noura already told of, or chose not to.
    runs: std::collections::BTreeSet<String>,
}

/// What a window you work in shows now, which needs no notification.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OnScreen {
    /// Waiting for you shows.
    pub waiting: bool,
    /// The Orbs page shows, where an Orb run's end shows in its thread.
    pub runs: bool,
    /// The Chat page shows, where a plain chat run's end shows in its thread.
    pub chats: bool,
}

impl Ai {
    /// The notifications to send now, and the keys of those to take away
    /// because their items no longer wait. Each item and each run
    /// notifies once; what `on_screen` shows notifies not at all.
    pub(crate) fn due_notices(
        &self,
        on_screen: OnScreen,
        waiting: &[WaitingItem],
    ) -> (Vec<OrbNotice>, Vec<String>) {
        let now = self.system.now();
        let mut sent = lock(&self.notices);
        let first = sent.since.is_none();
        let since = *sent.since.get_or_insert(now);
        let mut due = Vec::new();
        let ids: std::collections::BTreeSet<String> =
            waiting.iter().map(|item| item.id.clone()).collect();
        let gone: Vec<String> = sent
            .waiting
            .difference(&ids)
            .map(|id| format!("orbs/{id}"))
            .collect();
        if !first && !on_screen.waiting {
            due.extend(
                waiting
                    .iter()
                    .filter(|item| !sent.waiting.contains(&item.id))
                    .map(|item| waiting_notice(item, self.lang())),
            );
        }
        sent.waiting = ids;
        drop(sent);
        let finished = self.finished_runs(since);
        let mut sent = lock(&self.notices);
        for run in finished {
            let shown = if run.orb.id == workspace_format::orb::DEFAULT_ORB_ID {
                on_screen.chats
            } else {
                on_screen.runs
            };
            if !sent.runs.insert(run.run.run.clone()) || shown {
                continue;
            }
            due.extend(finished_notice(&run, self.lang()));
        }
        (due, gone)
    }

    /// The runs of the open workspace that ended at or after `since`,
    /// done or failed, the newest first.
    pub(crate) fn finished_runs(&self, since: Timestamp) -> Vec<FinishedRun> {
        let Ok(engine) = self.engine() else {
            return Vec::new();
        };
        let listed = self.orbs().unwrap_or_default();
        let records = orbs::runs(&engine, None).unwrap_or_default();
        let mut finished = Vec::new();
        for record in records {
            if !matches!(record.status, RunStatus::Succeeded | RunStatus::Failed) {
                continue;
            }
            let Some(ended) = record
                .finished
                .as_deref()
                .and_then(|ended| ended.parse::<Timestamp>().ok())
                .filter(|ended| *ended >= since)
            else {
                continue;
            };
            let orb = listed
                .iter()
                .find(|orb| orb.id == record.orb_id)
                .map_or_else(
                    || OrbBadge::new(&record.orb_id, orbs::DEFAULT_ORB_TITLE, None, None),
                    |orb| {
                        OrbBadge::new(
                            &orb.id,
                            &orb.title,
                            orb.avatar.as_deref(),
                            orb.color.as_deref(),
                        )
                    },
                );
            let chat = engine.read_chat(&record.chat_id).ok();
            let answer = chat.as_ref().and_then(|read| {
                read.messages
                    .iter()
                    .rev()
                    .find(|message| {
                        message.run_id == record.id && message.kind == ChatMessageKind::Assistant
                    })
                    .map(|message| message.content.clone())
            });
            let title = record
                .title
                .clone()
                .filter(|title| !title.trim().is_empty())
                .or_else(|| chat.as_ref().map(|read| read.chat.title.clone()))
                .unwrap_or_else(|| orb.name.clone());
            let failure = lock(&self.state)
                .runs
                .get(&record.id)
                .and_then(|run| run.failure.as_ref())
                .map(|failure| failure.message.clone());
            finished.push(FinishedRun {
                run: RunRef {
                    run: record.id.clone(),
                    chat: record.chat_id.clone(),
                    title,
                },
                orb,
                status: record.status,
                by_you: record.started_by == StartedBy::You,
                quiet: record.quiet,
                answer,
                failure,
                finished: ended,
            });
        }
        finished
    }

    /// Show `notice` through the system's notification center, calling
    /// `chosen` when you click it. Without a notification center, as in
    /// most tests, nothing shows.
    pub(crate) fn notify(&self, notice: &OrbNotice, chosen: crate::NotificationChosen) {
        let notifier = lock(&self.notifier).clone();
        let Some(notifier) = notifier else {
            return;
        };
        let shown = notifier.show(
            crate::SystemNotification {
                key: notice.key.clone(),
                title: notice.title.clone(),
                body: notice.body.clone(),
                actions: Vec::new(),
            },
            chosen,
        );
        if let Err(message) = shown {
            tracing::warn!(%message, "an Orb's notification didn't show");
        }
    }

    /// What a click on a notification about `target` calls: it keeps
    /// `target` for the next pass to open, and wakes the windows.
    pub(crate) fn notice_chooser(&self, target: NoticeTarget) -> crate::NotificationChosen {
        let chosen = self.chosen_notices.clone();
        let wake = lock(&self.wake).clone();
        std::sync::Arc::new(move |_action| {
            lock(&chosen).push(target.clone());
            if let Some(wake) = &wake {
                wake();
            }
        })
    }

    /// The notification you clicked first since the last pass, if any.
    pub(crate) fn take_chosen_notice(&self) -> Option<NoticeTarget> {
        let mut chosen = lock(&self.chosen_notices);
        (!chosen.is_empty()).then(|| chosen.remove(0))
    }

    /// Whether a window you work in shows Waiting for you now.
    pub(crate) fn waiting_shown(&self) -> bool {
        self.waiting_on_screen
            .load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Take away the notification `key`, as once you answered its item.
    pub(crate) fn withdraw_notice(&self, key: &str) {
        let notifier = lock(&self.notifier).clone();
        if let Some(notifier) = notifier {
            notifier.withdraw(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_is_the_first_sentence() {
        assert_eq!(
            first_sentence("Telnyx is cheapest for a mobile number in Italy. It needs an ID."),
            "Telnyx is cheapest for a mobile number in Italy."
        );
        assert_eq!(
            first_sentence("**Done**\n\nv1.2 shipped"),
            "Done v1.2 shipped"
        );
        assert_eq!(
            first_sentence(&"word ".repeat(100)).chars().count(),
            BODY_CHARS
        );
    }

    #[test]
    fn a_limit_says_what_stopped_the_run() {
        assert_eq!(
            stopped(Limit::Time, "Ran for 30 minutes"),
            "Stopped after 30 minutes"
        );
        assert_eq!(
            stopped(Limit::Rounds, "Took 50 steps"),
            "Stopped after 50 steps"
        );
        assert_eq!(
            stopped(Limit::Money, "Spent $5"),
            "Stopped after spending $5"
        );
        assert_eq!(
            stopped(Limit::Denials, "You denied 3 times"),
            "Stopped. You denied 3 times."
        );
    }
}

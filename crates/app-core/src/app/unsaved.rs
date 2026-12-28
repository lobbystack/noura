//! Text you typed in a plugin's field that wasn't saved when Noura ended
//! without asking, as when the system quits it. No window can offer to copy
//! it then, so it waits in the app data folder on this device, and the
//! notice offers it at the next start.

use serde::{Deserialize, Serialize};

mod phone;

use super::App;
use crate::{plugins::Opening, store::JsonStore, view_state::workspace_file};

/// Text you typed that wasn't saved.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct UnsavedText {
    pub(super) text: String,
    /// Whether the text you typed it over changed elsewhere. If not, its
    /// plugin didn't take it in time.
    #[serde(default)]
    pub(super) changed_elsewhere: bool,
}

impl UnsavedText {
    /// The text `opening` says wasn't saved.
    fn of(opening: &Opening) -> Option<Self> {
        let (typed, changed_elsewhere) = match opening {
            Opening::ChangedElsewhere { typed } => (typed, true),
            Opening::NotTaken { typed } => (typed, false),
            _ => return None,
        };
        (!typed.trim().is_empty()).then(|| Self {
            text: typed.clone(),
            changed_elsewhere,
        })
    }
}

/// The text that waits for the notice, or for the next start.
#[derive(Default)]
pub(super) struct UnsavedTexts {
    /// What the workspace's file still held when this window opened it,
    /// oldest first.
    kept: Vec<UnsavedText>,
    /// Whether the notice offers the first of `kept`.
    offered: bool,
    /// While Noura ends: what wasn't saved so far.
    ending: Option<Vec<UnsavedText>>,
}

impl App {
    /// Copy text and Dismiss close the notice with this. Text it offered from
    /// before this start is done then, and the next one shows. Anything else
    /// that takes the notice away leaves that text for the next start.
    pub fn close_notice(&mut self) {
        let done = self.unsaved.offered && !self.unsaved.kept.is_empty();
        self.dismiss_notice();
        if done {
            let text = self.unsaved.kept.remove(0);
            self.change_kept_texts(|kept| {
                let before = kept.len();
                kept.retain(|other| *other != text);
                kept.len() != before
            });
        }
        self.offer_kept_text();
    }

    /// Offer the text that waited for this start, once the workspace opened.
    pub(super) fn load_kept_texts(&mut self) {
        self.unsaved.kept = self
            .kept_texts()
            .map(|store| store.load())
            .unwrap_or_default();
        self.offer_kept_text();
    }

    fn offer_kept_text(&mut self) {
        if let Some(text) = self.unsaved.kept.first().cloned() {
            self.show_unsaved(text);
            self.unsaved.offered = true;
        }
    }

    /// Another notice shows, or none.
    pub(super) fn kept_text_left_notice(&mut self) {
        self.unsaved.offered = false;
    }

    /// Noura ends without asking: gather the text that isn't saved from now
    /// on, and what the notice still offers.
    pub(super) fn gather_unsaved(&mut self) {
        self.unsaved.ending = Some(self.notice_text.clone().into_iter().collect());
    }

    /// Add what `openings` say wasn't saved while Noura ends.
    pub(super) fn note_unsaved(&mut self, openings: &[Opening]) {
        if let Some(ending) = &mut self.unsaved.ending {
            ending.extend(openings.iter().filter_map(UnsavedText::of));
        }
    }

    /// Keep what was gathered for the next start.
    pub(super) fn keep_unsaved(&mut self) {
        let texts = self.unsaved.ending.take().unwrap_or_default();
        if texts.is_empty() {
            return;
        }
        self.change_kept_texts(|kept| {
            let before = kept.len();
            for text in texts {
                // The notice may offer one that waits already.
                if !kept.contains(&text) {
                    kept.push(text);
                }
            }
            kept.len() != before
        });
    }

    fn change_kept_texts(&self, change: impl FnOnce(&mut Vec<UnsavedText>) -> bool) {
        if let Some(store) = self.kept_texts()
            && let Err(error) = store.update(change)
        {
            tracing::error!(%error, "the text that wasn't saved couldn't be kept");
        }
    }

    fn kept_texts(&self) -> Option<JsonStore<Vec<UnsavedText>>> {
        let id = self.workspace.as_ref()?.id();
        workspace_file(&self.session.app_data, id, "unsaved-text.json")
            .map(|file| JsonStore::new(file, "text that wasn't saved"))
    }
}

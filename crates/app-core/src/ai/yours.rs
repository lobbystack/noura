//! The runs and the waiting messages that you started or wrote on this
//! device, by their IDs.
//!
//! A run's record is a workspace file, so it can't say this by itself. This
//! list lives in the app data folder, where no plugin and no sandboxed
//! command writes. Noura adds to it only when you send a message in Chat or
//! to an Orb. A run counts as yours when it's on the list and its record
//! says the same, so whatever is missing or unreadable counts as not yours.

use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::Mutex,
};

use local_core::{ChatMessage, ChatMessageKind, ChatMessageStatus, WorkspaceEngine};
use serde::{Deserialize, Serialize};
use workspace_format::orb::{self, StartedBy};

use super::{Ai, lock, orbs};
use crate::store::JsonStore;

const FILE: &str = "your-runs.json";

/// The most runs, and the most messages, that the list keeps. The oldest
/// leave first, and count as not yours from then on.
const MOST: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Listed {
    #[serde(default)]
    runs: VecDeque<String>,
    #[serde(default)]
    messages: VecDeque<String>,
}

/// The list. What's in memory decides while Noura runs, so a change to the
/// file counts at the next start at the earliest.
pub(super) struct Yours {
    path: PathBuf,
    store: JsonStore<Listed>,
    listed: Mutex<Listed>,
}

fn add(ids: &mut VecDeque<String>, id: &str) -> bool {
    if ids.iter().any(|known| known == id) {
        return false;
    }
    ids.push_back(id.to_owned());
    while ids.len() > MOST {
        ids.pop_front();
    }
    true
}

fn remove(ids: &mut VecDeque<String>, id: &str) -> bool {
    let before = ids.len();
    ids.retain(|known| known != id);
    ids.len() != before
}

impl Yours {
    pub(super) fn load(app_data: &Path) -> Self {
        let path = app_data.join(FILE);
        let store = JsonStore::new(path.clone(), "the runs you started");
        let listed = Mutex::new(store.load());
        Self {
            path,
            store,
            listed,
        }
    }

    /// Change the list in memory and in its file, which another process of
    /// Noura may have written since.
    fn change(&self, change: impl Fn(&mut Listed) -> bool) {
        change(&mut lock(&self.listed));
        if let Err(error) = self.store.update(change) {
            tracing::warn!(%error, "the runs you started weren't saved");
            // The file may still hold what just left the list.
            let _ = std::fs::remove_file(&self.path);
        }
    }

    fn add_run(&self, run: &str) {
        self.change(|listed| add(&mut listed.runs, run));
    }

    /// The run `run` took in words that aren't yours, or may have.
    pub(super) fn drop_run(&self, run: &str) {
        self.change(|listed| remove(&mut listed.runs, run));
    }

    pub(super) fn add_message(&self, message: &str) {
        self.change(|listed| add(&mut listed.messages, message));
    }

    fn holds_run(&self, run: &str) -> bool {
        lock(&self.listed).runs.iter().any(|known| known == run)
    }

    fn holds_all(&self, messages: &[ChatMessage]) -> bool {
        let listed = lock(&self.listed);
        messages
            .iter()
            .all(|message| listed.messages.contains(&message.id))
    }
}

/// Whether what `plugin` sends is what you typed: Chat's page and the Orbs
/// page send your words, and any other plugin its own.
pub(super) fn types_for_you(plugin: &str) -> bool {
    [orbs::CHAT_PLUGIN, orbs::ORBS_PLUGIN].contains(&plugin)
}

impl Ai {
    /// Whether you started the run `run`, by a message of yours in Chat or
    /// to an Orb, and nobody else's words joined it since.
    pub(super) fn run_is_yours(&self, run: &str, engine: &WorkspaceEngine) -> bool {
        self.yours.holds_run(run)
            && engine
                .read_object(run)
                .ok()
                .and_then(|object| orb::read_orb_run(&object).ok())
                .is_some_and(|record| record.started_by == StartedBy::You)
    }

    /// The run `run` starts with a message you typed.
    pub(super) fn starts_yours(&self, run: &str) {
        self.yours.add_run(run);
    }

    /// The run `run` answers your last message in `chat` again: it's yours
    /// when `plugin` sends for you and the run that answered it was.
    pub(super) fn retries_yours(
        &self,
        run: &str,
        plugin: &str,
        engine: &WorkspaceEngine,
        chat: &str,
    ) {
        let last = types_for_you(plugin)
            .then(|| engine.read_chat(chat).ok())
            .flatten()
            .and_then(|read| {
                read.messages
                    .into_iter()
                    .rfind(|message| {
                        message.kind == ChatMessageKind::User
                            && message.status == ChatMessageStatus::Completed
                    })
                    .map(|message| message.run_id)
            });
        if last.is_some_and(|last| self.run_is_yours(&last, engine)) {
            self.yours.add_run(run);
        }
    }

    /// The run `run` took the messages `given`, which waited. It stays
    /// yours only if you typed each of them.
    pub(super) fn took_messages(&self, run: &str, given: &[ChatMessage]) {
        if !self.yours.holds_all(given) {
            self.yours.drop_run(run);
        }
    }

    /// The run `run` starts for the messages `given`, which waited: it's
    /// yours if you typed each of them.
    pub(super) fn answers_yours(&self, run: &str, given: &[ChatMessage]) {
        if !given.is_empty() && self.yours.holds_all(given) {
            self.yours.add_run(run);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_outlasts_a_restart_and_drops_the_oldest() {
        let folder = tempfile::tempdir().unwrap();
        let yours = Yours::load(folder.path());
        for number in 0..=MOST {
            yours.add_run(&format!("run-{number}"));
        }
        yours.drop_run("run-7");
        let again = Yours::load(folder.path());
        assert!(!again.holds_run("run-0"), "the oldest left");
        assert!(!again.holds_run("run-7"));
        assert!(again.holds_run("run-1") && again.holds_run(&format!("run-{MOST}")));
    }

    #[test]
    fn an_unreadable_list_holds_nothing() {
        let folder = tempfile::tempdir().unwrap();
        Yours::load(folder.path()).add_run("run");
        std::fs::write(folder.path().join(FILE), "{").unwrap();
        assert!(!Yours::load(folder.path()).holds_run("run"));
    }

    #[test]
    fn only_chat_and_orbs_send_your_words() {
        assert!(types_for_you("chat") && types_for_you("orbs"));
        assert!(!types_for_you("tasks") && !types_for_you("orbs-2"));
    }
}

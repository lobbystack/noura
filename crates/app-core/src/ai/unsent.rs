//! The words you wrote in a message box and haven't sent. They stay on this
//! device, in `workspaces/<workspace ID>/unsent-messages.json` under the
//! app data folder, so quitting loses none: they're never in the workspace,
//! and never in a log.
//!
//! Each chat and each Orb has one unsent message, like its unsent
//! attachments, whichever window you write it in. A chat without files yet
//! shares the default Orb's, as nothing would lead back to its own.
//!
//! A thread writes the file a moment after you type, and the last window
//! writes what's left as it closes.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use local_core::WorkspaceEngine;
use workspace_format::orb;

use super::{Ai, lock};
use crate::store::JsonStore;

/// How long the thread waits for more typing before it writes.
const PAUSE: Duration = Duration::from_millis(400);

/// The words by the chat or the Orb they're for.
type Words = BTreeMap<String, String>;

#[derive(Default)]
struct State {
    /// Where the open workspace's words live.
    file: Option<Arc<JsonStore<Words>>>,
    words: Words,
    /// Goes up each time `words` changes.
    version: u64,
    /// The file doesn't hold `words` yet.
    unsaved: bool,
    /// A thread is about to write them.
    waits: bool,
}

/// The open workspace's unsent words.
pub(super) struct Unsent {
    app_data: PathBuf,
    state: Arc<Mutex<State>>,
    /// Held while the file is written, so the newest words land last.
    writing: Arc<Mutex<()>>,
}

impl Unsent {
    pub(super) fn new(app_data: &Path) -> Self {
        Self {
            app_data: app_data.to_owned(),
            state: Arc::default(),
            writing: Arc::default(),
        }
    }

    /// Keep the words of the workspace `id` from now on, or of none.
    pub(super) fn open(&self, id: Option<&str>) {
        self.save();
        let file = id
            .and_then(|id| crate::view_state::workspace_file(&self.app_data, id, FILE))
            .map(|file| Arc::new(JsonStore::new(file, "the messages you haven't sent")));
        let words = file.as_ref().map(|file| file.load()).unwrap_or_default();
        let mut state = lock(&self.state);
        state.file = file;
        state.words = words;
        state.version += 1;
        state.unsaved = false;
    }

    /// Write what the file doesn't hold yet, now.
    pub(super) fn save(&self) {
        save(&self.state, &self.writing);
    }

    /// Keep `words` for `to`, or nothing when they're blank.
    fn keep(&self, to: &str, words: &str) {
        {
            let mut state = lock(&self.state);
            let changed = if words.trim().is_empty() {
                state.words.remove(to).is_some()
            } else {
                state
                    .words
                    .insert(to.to_owned(), words.to_owned())
                    .as_deref()
                    != Some(words)
            };
            if !changed {
                return;
            }
            state.version += 1;
            state.unsaved = true;
            if std::mem::replace(&mut state.waits, true) {
                return;
            }
        }
        let (state, writing) = (self.state.clone(), self.writing.clone());
        let started = std::thread::Builder::new()
            .name("unsent-messages".to_owned())
            .spawn(move || {
                std::thread::sleep(PAUSE);
                lock(&state).waits = false;
                save(&state, &writing);
            });
        if started.is_err() {
            lock(&self.state).waits = false;
            self.save();
        }
    }
}

/// The file's name in the workspace's app data folder.
const FILE: &str = "unsent-messages.json";

fn save(state: &Mutex<State>, writing: &Mutex<()>) {
    let _writing = lock(writing);
    let (file, words) = {
        let mut state = lock(state);
        if !std::mem::take(&mut state.unsaved) {
            return;
        }
        (state.file.clone(), state.words.clone())
    };
    let Some(file) = file else {
        return;
    };
    if let Err(error) = file.save(&words) {
        tracing::warn!(%error, "the messages you haven't sent weren't saved");
        lock(state).unsaved = true;
    }
}

impl Ai {
    /// The name the words for `to`, a chat or an Orb, are kept under.
    pub(crate) fn unsent_key(&self, to: &str) -> String {
        if let Some((orb, _)) = self.new_thread(to) {
            return orb;
        }
        if lock(&self.state).new_chats.contains(to) {
            return orb::DEFAULT_ORB_ID.to_owned();
        }
        to.to_owned()
    }

    /// The words kept under `key`.
    pub(crate) fn unsent_words(&self, key: &str) -> Option<String> {
        lock(&self.unsent.state).words.get(key).cloned()
    }

    /// Goes up each time unsent words change.
    pub(crate) fn unsent_version(&self) -> u64 {
        lock(&self.unsent.state).version
    }

    /// Keep `words` under `key` until you send them, or forget what's there
    /// when they're blank.
    pub(crate) fn keep_unsent_words(&self, key: &str, words: &str) {
        self.unsent.keep(key, words);
    }

    /// Write the unsent words now, as the last window closes.
    pub(crate) fn save_unsent_words(&self) {
        self.unsent.save();
    }

    /// Forget the words for chats and Orbs that are gone, however they
    /// went: in Noura, in another app or on another device.
    pub(super) fn forget_unsent_words(&self, engine: &WorkspaceEngine) {
        let kept: Vec<String> = lock(&self.unsent.state).words.keys().cloned().collect();
        for key in kept.iter().filter(|key| *key != orb::DEFAULT_ORB_ID) {
            let gone = engine
                .read_object(key)
                .is_err_and(|error| error.code == "object_not_found");
            // Another workspace may have opened meanwhile.
            let same = self
                .engine()
                .is_ok_and(|open| open.manifest().id == engine.manifest().id);
            if gone && same {
                self.unsent.keep(key, "");
            }
        }
    }
}

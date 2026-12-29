//! What drawing a chat again needn't do again. A page asks for its chat,
//! then for its flow, its runs and the run at work, and it draws for each
//! piece of text that arrives. One read of the chat's files serves the
//! whole redraw, and a tool call that ended is parsed and worded once.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use local_core::{ChangeCounts, ChatRead, WorkspaceEngine};

use super::{Ai, flow::Ended, lock};

/// How long after its read a redraw may still use it. Change counts miss a
/// change by another app until the watcher sees it, so a page always
/// starts from a new read, and the read never outlives the redraw for long.
const ONE_REDRAW: Duration = Duration::from_secs(1);

/// The most chats whose ended calls Noura remembers.
const MOST_CHATS: usize = 4;

/// A plugin that a step in a chat installed or updated.
#[derive(Clone)]
pub(crate) struct Installed {
    pub(crate) plugin: String,
    pub(crate) name: String,
    /// What it can do, or what the update added, for the line under the
    /// step.
    pub(crate) can_do: Option<String>,
}

#[derive(Default)]
pub(super) struct Drawn {
    read: Option<Kept>,
    ended: HashMap<String, Ended>,
    /// What each step that installed a plugin put in.
    installs: HashMap<String, Installed>,
    /// Routine titles created by `suggest_routine` steps, keyed by step/group ID.
    routine_milestones: HashMap<String, String>,
    /// How many times a chat drew, and how many times that read its
    /// files, which tests count.
    #[cfg(feature = "test-hooks")]
    pub draws: usize,
    #[cfg(feature = "test-hooks")]
    pub reads: usize,
}

struct Kept {
    read: Arc<ChatRead>,
    /// The changes to the workspace's files before the read.
    changes: ChangeCounts,
    at: Instant,
}

impl Drawn {
    /// The calls that ended in `chat`, which [`Self::keep_ended`] gives
    /// back.
    pub fn take_ended(&mut self, chat: &str) -> Ended {
        self.ended.remove(chat).unwrap_or_default()
    }

    pub fn keep_installs(&mut self, installs: Vec<(String, Installed)>) {
        self.installs.extend(installs);
    }

    pub fn keep_routine_milestones(&mut self, milestones: Vec<(String, String)>) {
        self.routine_milestones.extend(milestones);
    }

    pub fn keep_ended(&mut self, chat: &str, ended: Ended) {
        if self.ended.len() >= MOST_CHATS {
            self.ended.clear();
        }
        self.ended.insert(chat.to_owned(), ended);
    }
}

impl Ai {
    /// The plugin that the step `step` installed.
    pub(crate) fn installed_in_step(&self, step: &str) -> Option<Installed> {
        lock(&self.drawn).installs.get(step).cloned()
    }

    /// The routine title created by `step` (for a quiet centered `Created
    /// routine` milestone line in the thread), if any.
    pub(crate) fn routine_milestone(&self, step: &str) -> Option<String> {
        lock(&self.drawn).routine_milestones.get(step).cloned()
    }

    /// Read a chat's files with `read`, for the rest of the redraw too.
    pub(super) fn read_to_draw(
        &self,
        engine: &WorkspaceEngine,
        read: impl FnOnce() -> local_core::Result<ChatRead>,
    ) -> local_core::Result<Arc<ChatRead>> {
        // They come before the read, so a write in between makes the next
        // ask read again.
        let changes = engine.change_counts();
        let read = Arc::new(read()?);
        // Reading a long chat takes a while itself, so the time starts now.
        let at = Instant::now();
        let mut drawn = lock(&self.drawn);
        #[cfg(feature = "test-hooks")]
        {
            drawn.reads += 1;
        }
        drawn.read = Some(Kept {
            read: read.clone(),
            changes,
            at,
        });
        Ok(read)
    }

    /// The chat `id` as this redraw read it, unless something changed.
    pub(super) fn already_read(&self, engine: &WorkspaceEngine, id: &str) -> Option<Arc<ChatRead>> {
        lock(&self.drawn)
            .read
            .as_ref()
            .filter(|kept| {
                kept.read.chat.id == id
                    && kept.at.elapsed() < ONE_REDRAW
                    && kept.changes == engine.change_counts()
            })
            .map(|kept| kept.read.clone())
    }

    /// The chat `id` as this redraw read it, or else as its files say now.
    pub(super) fn chat_to_draw(&self, engine: &WorkspaceEngine, id: &str) -> Option<Arc<ChatRead>> {
        self.already_read(engine, id).or_else(|| {
            #[cfg(feature = "test-hooks")]
            {
                lock(&self.drawn).reads += 1;
            }
            // Not kept: this read leaves the messages a crash left in
            // progress as they are.
            engine.read_chat(id).ok().map(Arc::new)
        })
    }

    /// How many times chats drew, and how many times that read their files.
    #[cfg(feature = "test-hooks")]
    pub(crate) fn chat_draws(&self) -> (usize, usize) {
        let drawn = lock(&self.drawn);
        (drawn.draws, drawn.reads)
    }
}

//! What the views read from the workspace: the tasks, the projects and the
//! lists. Noura tells whether a file changed since, and while none did, the
//! views draw from what they read last instead of reading it all again.

use std::sync::{Arc, Mutex};

use plugin_sdk::{
    Error,
    workspace::{self, Entry},
};

use crate::{settings, task::Task};

/// The workspace as the views last read it.
pub(crate) struct Read {
    /// Every task, or why they couldn't be listed.
    pub(crate) tasks: Result<Vec<Task>, Error>,
    /// Every project, as (stable ID, title), by title.
    pub(crate) projects: Vec<(String, String)>,
    /// The folder that holds the lists.
    pub(crate) root: String,
    /// The lists found under `root`.
    pub(crate) lists: Vec<String>,
}

static KEPT: Mutex<Option<(u64, Arc<Read>)>> = Mutex::new(None);

/// The workspace as it is now, read again only when something in it
/// changed or Noura can't tell.
pub(crate) fn read() -> Arc<Read> {
    // Before the reads, so a change that lands among them reads again.
    let revision = workspace::revision();
    let mut kept = KEPT.lock().unwrap_or_else(|error| error.into_inner());
    if let (Some(revision), Some((read_at, read))) = (revision, &*kept)
        && *read_at == revision
    {
        return read.clone();
    }
    // Let the old copy go first, so memory never holds both.
    *kept = None;
    let entries: Vec<Entry> = workspace::list_entries()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();
    let root = settings::root_folder(&entries);
    let read = Arc::new(Read {
        tasks: crate::tasks(),
        projects: crate::projects(&entries),
        lists: settings::list_names(&entries, &root),
        root,
    });
    if let Some(revision) = revision.filter(|_| read.tasks.is_ok()) {
        *kept = Some((revision, read.clone()));
    }
    read
}

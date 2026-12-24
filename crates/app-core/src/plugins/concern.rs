//! Whether a change to the files can change what a plugin shows, from what
//! the plugin has read. A plugin that read nothing the change touches keeps
//! the views it drew.

use std::{cmp::Ordering, sync::Arc};

use local_core::{CoreEvent, EntryListing, WorkspaceEntry, WorkspaceEntryKind};
use plugin_host::{ChangedFile, Reads, RunningPlugin};
use tokio::sync::broadcast::Receiver;

use crate::{Workspace, watch::changed_paths};

/// The files as they were when a plugin last heard of a change.
pub(super) struct Known {
    workspace: Arc<Workspace>,
    events: Receiver<CoreEvent>,
    listing: Option<Arc<EntryListing>>,
}

impl Known {
    pub(super) fn new(workspace: Arc<Workspace>) -> Self {
        Self {
            events: workspace.engine().subscribe(),
            workspace,
            listing: None,
        }
    }

    /// Whether what changed since the last call can concern `plugin`. Ask
    /// before it draws, so what it reads next is never older than the files
    /// the next call compares with.
    pub(super) fn concerns(&mut self, plugin: &RunningPlugin) -> bool {
        let reads = plugin.reads();
        let reported = changed_paths(&mut self.events);
        let failed = reads.take_failure();
        if reads.is_empty() {
            self.listing = None;
            return failed || plugin.drew_another_day();
        }
        let Ok(now) = self.workspace.engine().current_entries() else {
            self.listing = None;
            return true;
        };
        let Some(before) = self.listing.replace(now.clone()) else {
            return true;
        };
        failed
            || plugin.drew_another_day()
            || differ(&before.entries, &now.entries, reads)
            || match reported {
                None => reads.concern_unlisted(None),
                Some((changed, _)) => changed.paths.iter().any(|path| {
                    !tells_changes(&before.entries, path)
                        && !tells_changes(&now.entries, path)
                        && reads.concern_unlisted(Some(path))
                }),
            }
    }
}

/// Whether a listing that holds `path` shows each change to it: it's a
/// folder, or a file whose text has a revision.
fn tells_changes(entries: &[WorkspaceEntry], path: &str) -> bool {
    entries
        .binary_search_by(|entry| entry.relative_path.as_str().cmp(path))
        .is_ok_and(|at| {
            entries[at].revision.is_some() || entries[at].kind == WorkspaceEntryKind::Folder
        })
}

/// Whether a file that differs between the listings `before` and `now`,
/// both by path, concerns who read `reads`.
fn differ(before: &[WorkspaceEntry], now: &[WorkspaceEntry], reads: &Reads) -> bool {
    let concern = |entry: &WorkspaceEntry, renamed| {
        reads.concern(ChangedFile {
            path: &entry.relative_path,
            object_id: entry.object_id.as_deref(),
            object_type: entry.object_type.as_deref(),
            renamed,
        })
    };
    let (mut before, mut now) = (before.iter().peekable(), now.iter().peekable());
    loop {
        let order = match (before.peek(), now.peek()) {
            (None, None) => return false,
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (Some(old), Some(new)) => old.relative_path.cmp(&new.relative_path),
        };
        let old = before.next_if(|_| order.is_le());
        let new = now.next_if(|_| order.is_ge());
        if old == new {
            continue;
        }
        // Only the text differs when all but the revision is the same.
        let renamed = old.zip(new).is_none_or(|(old, new)| {
            WorkspaceEntry {
                revision: new.revision.clone(),
                ..old.clone()
            } != *new
        });
        if [old, new]
            .into_iter()
            .flatten()
            .any(|entry| concern(entry, renamed))
        {
            return true;
        }
    }
}
